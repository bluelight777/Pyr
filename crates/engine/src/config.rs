//! Persisted client configuration and the local identity key.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use parking_lot::{Condvar, Mutex};
use pyr_proto::control::{ChannelId, ChannelKind, CustomStatus, MessageId, UserId};
use pyr_proto::crypto::Identity;
use pyr_proto::skin::Piece;
use pyr_proto::{APP_NAME, b64};
use serde::{Deserialize, Serialize};

pub use crate::soundboard::SoundRef;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ServerEntry {
    /// Server identity: base64url SHA-256 of its certificate.
    pub key: String,
    pub host: String,
    pub port: u16,
    /// Invite code used to join (only needed until the first successful login).
    #[serde(default)]
    pub invite: Option<String>,
    /// Last known name, shown while connecting.
    #[serde(default)]
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum InputMode {
    #[default]
    VoiceActivity,
    PushToTalk,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NoiseSuppression {
    Off,
    /// WebRTC's statistical noise suppressor (very cheap).
    Standard,
    /// RNNoise neural suppressor: removes keyboards, fans, dogs.
    #[default]
    Strong,
    /// Only your voice: DeepFilterNet3 cleans the sound (typing, clicks, fans and machines
    /// too), and only the close voice at the mic (yours) gets through: TVs, people talking in
    /// the room and sounds between your words are cut.
    Isolation,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CameraQuality {
    Low,
    #[default]
    Standard,
    High,
}

impl CameraQuality {
    /// (width, height, fps, bitrate bps)
    pub fn params(self) -> (u32, u32, u32, u32) {
        match self {
            CameraQuality::Low => (640, 360, 24, 500_000),
            CameraQuality::Standard => (1280, 720, 30, 1_500_000),
            CameraQuality::High => (1920, 1080, 30, 3_000_000),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            CameraQuality::Low => "360p",
            CameraQuality::Standard => "720p",
            CameraQuality::High => "1080p",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ScreenPreset {
    /// 720p30, ~2 Mbps — for slow connections.
    Saver,
    /// 1080p30, ~4 Mbps.
    Standard,
    /// 1080p60, ~6 Mbps — games and video.
    #[default]
    Smooth,
    /// 1440p30, ~8 Mbps — small text / code.
    Sharp,
}

impl ScreenPreset {
    /// (max height, fps, bitrate bps)
    pub fn params(self) -> (u32, u32, u32) {
        match self {
            ScreenPreset::Saver => (720, 30, 2_000_000),
            ScreenPreset::Standard => (1080, 30, 4_000_000),
            ScreenPreset::Smooth => (1080, 60, 6_000_000),
            ScreenPreset::Sharp => (1440, 30, 8_000_000),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            ScreenPreset::Saver => "720p 30fps (data saver)",
            ScreenPreset::Standard => "1080p 30fps",
            ScreenPreset::Smooth => "1080p 60fps (smooth)",
            ScreenPreset::Sharp => "1440p 30fps (sharp text)",
        }
    }
    pub const ALL: [ScreenPreset; 4] = [ScreenPreset::Saver, ScreenPreset::Standard, ScreenPreset::Smooth, ScreenPreset::Sharp];
}

/// What's changed about a skin, by piece.
pub type SkinChanges = BTreeMap<String, PieceChange>;

/// A piece of a skin turned off, or worn from another one.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct PieceChange {
    /// Pyr's own in its place. (Whose it was is kept, for when it's on again.)
    pub off: bool,
    /// The skin it's borrowed from (empty: the skin's own).
    pub from: String,
}

/// A look I put together and kept: a skin, and what's changed about it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct SkinMix {
    pub name: String,
    pub skin: String,
    pub changes: SkinChanges,
}

impl Settings {
    pub const CURSOR_SIZE: std::ops::RangeInclusive<u32> = 50..=300;

    /// What's changed about the skin in use.
    pub fn piece(&self, p: Piece) -> PieceChange {
        self.skin_changes.get(&self.skin).and_then(|c| c.get(p.key())).cloned().unwrap_or_default()
    }

    /// The skin each piece is worn from ("" for Pyr's own), in [`Piece::ALL`]'s order.
    pub fn outfit(&self) -> [String; Piece::ALL.len()] {
        let changes = self.skin_changes.get(&self.skin);
        Piece::ALL.map(|p| match changes.and_then(|c| c.get(p.key())) {
            _ if p == Piece::Cursor && self.own_cursor => String::new(),
            Some(c) if c.off => String::new(),
            Some(c) if !c.from.is_empty() => c.from.clone(),
            _ => self.skin.clone(),
        })
    }

    /// Changes a piece of the skin in use (nothing's kept of one that's as the skin has it).
    pub fn change_piece(&mut self, p: Piece, to: PieceChange) {
        let changes = self.skin_changes.entry(self.skin.clone()).or_default();
        if to == PieceChange::default() {
            changes.remove(p.key());
        } else {
            changes.insert(p.key().into(), to);
        }
        if changes.is_empty() {
            self.skin_changes.remove(&self.skin);
        }
    }

    /// Whether this is the look worn now.
    pub fn wearing_mix(&self, m: &SkinMix) -> bool {
        self.skin == m.skin && self.skin_changes.get(&self.skin).cloned().unwrap_or_default() == m.changes
    }

    pub fn wear_mix(&mut self, name: &str) {
        let Some(m) = self.skin_mixes.iter().find(|m| m.name == name).cloned() else { return };
        self.skin = m.skin.clone();
        if m.changes.is_empty() {
            self.skin_changes.remove(&m.skin);
        } else {
            self.skin_changes.insert(m.skin, m.changes);
        }
    }

    /// Keeps the look worn now under a name (in place of the one that had it).
    pub fn keep_mix(&mut self, name: &str) {
        let m = SkinMix { name: name.to_string(), skin: self.skin.clone(), changes: self.skin_changes.get(&self.skin).cloned().unwrap_or_default() };
        match self.skin_mixes.iter_mut().find(|q| q.name == m.name) {
            Some(q) => *q = m,
            None => self.skin_mixes.push(m),
        }
    }

    /// A skin's gone from this PC: off, with every piece borrowed from it. (Mixes are kept: they
    /// say what they miss, and work again once it's back.)
    pub fn forget_skin(&mut self, id: &str) {
        if self.skin == id {
            self.skin.clear();
        }
        self.skin_changes.remove(id);
        for c in self.skin_changes.values_mut() {
            c.retain(|_, p| p.from != id);
        }
        self.skin_changes.retain(|_, c| !c.is_empty());
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    pub input_mode: InputMode,
    /// Key name understood by `device_query` (e.g. "LControl", "CapsLock", "Grave", "F13"),
    /// or "Mouse4"/"Mouse5".
    pub ptt_key: String,
    pub ptt_release_ms: u32,
    /// Automatically decide when you're talking (otherwise use `vad_threshold_db`).
    pub vad_auto: bool,
    pub vad_threshold_db: f32,
    pub noise_suppression: NoiseSuppression,
    /// Pyr says so when it hears noise around you, and that voice isolation takes it out (0.16.27: see `ear`).
    pub noise_tips: bool,
    pub echo_cancellation: bool,
    pub auto_gain: bool,
    pub voice_bitrate_kbps: u32,
    /// Mark voice packets so routers and Wi-Fi send them first (Windows; like Discord's
    /// "Quality of Service High Packet Priority"). A few routers misbehave with it.
    pub voice_priority: bool,
    pub input_gain: f32,
    pub output_volume: f32,
    pub camera_device: Option<String>,
    pub camera_quality: CameraQuality,
    pub screen_preset: ScreenPreset,
    pub share_audio: bool,
    /// People watching my screen share may ask to draw on it (0.16.22; see `ink`): each waits for
    /// me to let them, in each call.
    pub share_draw: bool,
    /// The pen I last drew with: which of the colours (`ink::COLORS`; past them, my own), my own
    /// colour, the size (`ink::thick`), and what it draws (the app's `draw::Tool`).
    pub pen_color: u8,
    pub pen_rgb: [u8; 3],
    pub pen_size: u8,
    pub pen_tool: u8,
    /// The same for whiteboards (0.17.3; the app's `whiteboard`).
    pub board_color: u8,
    pub board_rgb: [u8; 3],
    pub board_size: u8,
    pub board_tool: u8,
    /// Open Pyr when Windows starts (like Discord), and then only in the tray.
    pub start_with_windows: bool,
    pub start_hidden: bool,
    /// No longer used: the close button always keeps Pyr running by the clock (Windows).
    pub close_to_tray: bool,
    /// The one-time notice that Pyr is still running by the clock has been shown.
    pub tray_note_seen: bool,
    /// A message that pings me shows on my desktop too while Pyr's window isn't in front (0.17.1; see `notes`), and whether what it says does.
    pub notices: bool,
    pub notices_say: bool,
    /// Notification sounds (messages, people joining voice, streams).
    pub sounds: bool,
    pub sound_volume: f32,
    /// Which sounds play for messages, voice, streams and ringing (0.13.2): "" for Classic, the
    /// chimes Pyr started with (everyone starts with them, 0.13.3), or "ember", Pyr's own. As
    /// 0.13.28 saves it.
    pub sound_profile: String,
    /// Ring when someone calls you in a direct message (and the ringback when you call),
    /// even with the other sounds off.
    pub ring: bool,
    /// Emoji picked most recently, newest first (the picker's "Frequently used").
    pub recent_emoji: Vec<String>,
    /// Skin tone for emoji that have them: 0 = default yellow, 1–5 light to dark.
    pub emoji_tone: u8,
    /// A GIPHY API key of your own (otherwise the one built into Pyr, if any).
    pub giphy_key: String,
    /// Underline misspelled words in the message box (right-click it to switch off).
    pub spellcheck: bool,
    /// (0.16.26) And offer corrections over one as it's typed (the same menu switches that off alone).
    pub spell_offers: bool,
    /// Its dictionary: "en-US", "en-GB", "es" or "fr".
    pub spell_language: String,
    /// Words added to the dictionary (right-click one → Add to dictionary).
    pub spell_words: Vec<String>,
    /// Ask before deleting a message (holding Shift when clicking Delete skips it anyway).
    pub confirm_delete: bool,
    /// How loud soundboard sounds play here, 0 to 2 (anyone's, yours included; to 1 before
    /// 0.16.23).
    pub soundboard_volume: f32,
    /// The soundboard muted here (0.16.23): none of its sounds are heard, anyone's, and its volume
    /// stays where it was for when it's not.
    pub soundboard_off: bool,
    /// How loud films in conversations play here, 0 to 1 (0.16.25).
    pub film_volume: f32,
    /// The soundboard's favorites (★), in the order they were starred.
    pub sound_favorites: Vec<SoundRef>,
    /// Sounds played most recently, newest first.
    pub sound_recent: Vec<SoundRef>,
    /// Played for everyone in the channel when you join voice.
    pub join_sound: Option<SoundRef>,
    /// People whose soundboard sounds you don't hear.
    pub soundboard_muted: Vec<UserId>,
    /// Keys that play a sound while you're in voice: ("LControl+Key1", sound).
    pub sound_keys: Vec<(String, SoundRef)>,
    /// The mute shortcut (0.13.20): keys ("LControl+LShift+M", or since 0.13.22 a key on its
    /// own, "M") that mute and unmute me from anywhere, a game in front or not (empty: none).
    pub mute_key: String,
    /// The AFK key (0.16.22; see `afk`): everyone sees I'm AFK until I press any key or click.
    /// Works anywhere, like the mute shortcut.
    pub afk_key: String,
    /// GIFs kept in the GIF picker's Favorites (the star on a GIF, like Discord's), newest first.
    pub gif_favorites: Vec<GifFavorite>,
    /// The skin in use: one installed from the Pyr Library, by its id (empty: Campfire,
    /// Pyr's own).
    pub skin: String,
    /// What I changed about the skins I wear: by skin ("" for Campfire), then by piece
    /// (`skin::Piece::key`).
    pub skin_changes: BTreeMap<String, SkinChanges>,
    /// Looks I put together from several skins and kept.
    pub skin_mixes: Vec<SkinMix>,
    /// My own mouse pointer, whatever the skin brings.
    pub own_cursor: bool,
    /// How big a skin's mouse pointer is, in percent of the size it comes in.
    pub cursor_size: u32,
    /// Plugins and skins starred in the Library (`skin:<id>` for a skin), oldest first.
    pub library_favorites: Vec<String>,
    /// How the Library is sorted: "name", "author", "newest" or "favorites".
    pub library_sort: String,
    /// Pyr Poker installed (from Plugins): only then is it in the channel list of the servers
    /// that have it.
    pub poker_installed: bool,
    /// Streamer mode: my cards at the poker table stay face down until I peek, the hand
    /// strength meter with them, and pop-ups don't show what messages say. (It also turns on by
    /// itself while I'm sharing my screen; see the app.)
    pub streamer_mode: bool,
    /// Streamer mode at a casino game or a poker table: room kept clear down one side of it for
    /// a camera and overlays ("", "left" or "right"), and whether the game fills Pyr's window
    /// (Pyr's server and channel lists put away while it's open).
    pub stream_room: String,
    pub stream_stage: bool,
    /// Send a report by itself when something goes wrong that Pyr can tell (screen sharing
    /// or the camera won't start or stops working, a crash or a freeze last time), so it gets
    /// fixed: what happened and Pyr's log, to the bug report server (see `bugs::auto_report`).
    pub auto_reports: bool,
    /// The one-time notice that a report was sent by itself has been shown.
    pub auto_report_told: bool,
    /// Idle by my own say-so (shown as a moon until I change it), instead of after five
    /// minutes away from the keyboard and mouse (see `idle`).
    pub idle_by_hand: bool,
    /// Vouch for the people I make sure of, on the servers we share: then people who made sure
    /// of me see them as vouched for (see `verify`).
    pub vouch: bool,
    /// How voice meters look: "bars", "spectrum", "wave", "dots", "glow" or "off" (empty: bars).
    pub voice_meter: String,
    /// Do Not Disturb, like Discord's: no message sounds, calls don't ring or pop up a Windows
    /// notice, and everyone sees a red dot on my picture (see `idle`, which tells servers).
    pub dnd: bool,
    /// Invisible, like Discord's: everyone sees me as offline, and I can still do everything
    /// (see `idle`, which tells servers; servers before 0.16.20 still show me online).
    pub invisible: bool,
    /// What calls ring with (none: the default, Sunrise, since 0.16.8: `ring::DEFAULT_RING`;
    /// Pyr's own ring is `Ringtone::pyr_ring`), and someone's own ringtone, by their id (in
    /// place of that).
    pub ringtone: Option<Ringtone>,
    pub ringtones: std::collections::BTreeMap<UserId, Ringtone>,
    /// When moving pictures in chat (GIFs, animated WebP and PNG) play: "" always, "hover"
    /// while pointed at, "never" (they show still, marked GIF).
    pub play_gifs: String,
    /// (0.16.5) YouTube links in chat show the video's preview (its picture, title and
    /// channel, from YouTube) under their message.
    pub youtube_previews: bool,
    /// (0.16.25) Pages linked in chat show their title, a few lines and a picture under the message:
    /// what they say of themselves for that (Open Graph), asked for by the Pyr of whoever writes the
    /// link, and sent in the message. Off: none are asked for here, and none shown.
    pub link_previews: bool,
    /// Pyr Casino's keys as changed from each move's own (0.13.26, 0.13.28's names): a move
    /// ("slots.spin", "bj.hit"...) and its keys ("Space", "Ctrl+Shift+W"), two at most, none
    /// for a move whose keys were taken off. A move left as it was isn't in it.
    #[serde(deserialize_with = "keys_leniently")]
    pub casino_keys: std::collections::BTreeMap<String, Vec<String>>,
    /// The games' volume (0.13.4, 0.13.28's `games_volume`): Pyr Casino's sounds, poker's too,
    /// as a share of `sound_volume` (tried on 0.13.28: Pyr's sounds at half and the games' at
    /// half, a game's sound plays at a quarter).
    pub games_volume: f32,
    /// (0.18) The new slots play no music here.
    pub casino_no_music: bool,
    /// The casino's games I was last at, by their statistics keys, the last one first (0.16.29: the lobby's Carry on).
    pub casino_recent: Vec<String>,
    /// How big the casino's drawn, in hundredths of its own size (0.16.29).
    pub casino_size: u16,
    /// The faces I see on every card (0.16.29): empty, the deck that's made for reading (0.16.31; the Four Houses' before); "classic", the ones there
    /// were before; "houses", the Four Houses', where I've won them.
    pub card_faces: String,
    /// The four-color deck: clubs green, diamonds blue (0.16.29: kept, where it was forgotten as Pyr closed).
    pub four_color: bool,
    /// (0.16.28) Compact mode: Pyr's window is a slim one, to keep beside a game (the app's `compact`).
    pub compact: bool,
    /// The slim window stays over other programs' windows.
    pub compact_on_top: bool,
    /// How big the slim window was last (none: as it comes), and where, in the screen's own pixels.
    pub compact_size: Option<[u32; 2]>,
    pub compact_at: Option<[i32; 2]>,
    /// My own visualizer over the call's buttons in the slim window, as the full one has it (0.16.29).
    pub compact_visualizer: bool,
    /// Shares I watch in compact mode open in a window of their own (0.17.3): as I last had one. Where that was and how big, in the screens' own
    /// pixels (left, top, width, height); which side of Pyr's own window it was up against (0 to 3: its left, top, right, bottom), how far along
    /// that, and whether that's from its far end; and whether those windows stay over other programs'.
    pub compact_popped: bool,
    pub popped_at: Option<[i32; 4]>,
    pub popped_on: Option<[i32; 3]>,
    pub popped_on_top: bool,
    /// The mini player, as I left it (none: as it comes): how wide its video is, and how far it is from the window's
    /// left and top; below zero, from its right and bottom (-1 is right at the edge).
    pub mini_player: Option<[i32; 3]>,
    /// How wide a YouTube video plays in the chat, once I've pulled it (none: as wide as its card comes) (0.16.29).
    pub video_width: Option<i32>,
    /// Settings this Pyr doesn't know (a newer one's, or 0.13.28's not rebuilt yet): kept as
    /// they are and written back, so going from one Pyr to another loses none.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// A ringtone: a soundboard sound (built in, or one of a server's), or a sound file from this
/// PC, kept in the config folder's `rings` as a Pyr sound (see `Engine::add_ringtone_file`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Ringtone {
    /// What it's called: the sound's name, or the file's.
    pub name: String,
    /// A soundboard sound.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sound: Option<SoundRef>,
    /// A sound file from this PC: its name in `rings`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
}

/// The camera chosen as Off (0.16.16, Blue: "under video settings it has Default, I want to be able
/// to select off. So my camera is off by default"; his pick, "Stays off"): no camera in any call,
/// whatever asks for it (the camera button, a video call, answering or joining with video, a call
/// coming back), until one is chosen again.
pub const CAMERA_OFF: &str = "off";

impl Settings {
    /// How loud soundboard sounds play here now (0: muted).
    pub fn soundboard_gain(&self) -> f32 {
        if self.soundboard_off { 0.0 } else { self.soundboard_volume.clamp(0.0, 2.0) }
    }

    /// Whether the camera is chosen as Off (`CAMERA_OFF`).
    pub fn camera_off(&self) -> bool {
        self.camera_device.as_deref() == Some(CAMERA_OFF)
    }
    /// The Ember sounds (`sound_profile`), not Classic.
    pub fn ember_sounds(&self) -> bool {
        self.sound_profile == "ember"
    }

    /// Whether voice meters show (`voice_meter` is "off", or "off:" and the look they had).
    pub fn voice_meters_on(&self) -> bool {
        !(self.voice_meter == "off" || self.voice_meter.starts_with("off:"))
    }
}

impl Ringtone {
    /// (0.16.8) Pyr's own ring (made in Pyr's code; it was what calls rang with until Sunrise
    /// became the default), chosen as a ringtone: no sound, no file.
    pub fn pyr_ring() -> Ringtone {
        Ringtone { name: "Pyr ring".into(), sound: None, file: String::new() }
    }

    /// Whether this is Pyr's own ring.
    pub fn is_pyr_ring(&self) -> bool {
        self.sound.is_none() && self.file.is_empty()
    }

    /// Which sound it is (two ringtones with the same key sound the same).
    pub fn key(&self) -> String {
        match &self.sound {
            Some(s) => format!("sound:{}:{}", s.server, s.id),
            None => format!("file:{}", self.file),
        }
    }
}

/// A favorite GIF: just its links (the GIF itself is fetched from GIPHY or KLIPY each time it's
/// shown, as they ask), so the picker can show it and send it again.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct GifFavorite {
    /// The link as posted in chat (with its size: GIPHY's after a `?`, KLIPY's after a `#`).
    pub url: String,
    /// A smaller moving picture for the picker's grid (empty: `url` itself).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub preview: String,
    /// The preview's size, to lay out the grid before it loads (0 when unknown).
    pub w: u16,
    pub h: u16,
    /// KLIPY's name for it, to tell KLIPY when it's shared (empty when unknown).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub slug: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// A picture from chat (a meme, say) kept as a copy of its own: the copy's name in the
    /// favorites folder (empty: a GIF from GIPHY or KLIPY, at `url`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            input_device: None,
            output_device: None,
            input_mode: InputMode::VoiceActivity,
            ptt_key: "Grave".into(),
            ptt_release_ms: 200,
            vad_auto: true,
            vad_threshold_db: -50.0,
            noise_suppression: NoiseSuppression::Strong,
            noise_tips: true,
            echo_cancellation: true,
            auto_gain: true,
            voice_bitrate_kbps: 64,
            voice_priority: true,
            input_gain: 1.0,
            output_volume: 1.0,
            camera_device: None,
            camera_quality: CameraQuality::Standard,
            screen_preset: ScreenPreset::Smooth,
            share_audio: true,
            share_draw: true,
            pen_color: 0,
            pen_rgb: [0xff, 0x7a, 0x1a],
            pen_size: 128,
            pen_tool: 0,
            board_color: 0,
            board_rgb: [0x34, 0x62, 0xff],
            board_size: 85,
            board_tool: 0,
            start_with_windows: true,
            start_hidden: true,
            close_to_tray: true,
            tray_note_seen: false,
            notices: true,
            notices_say: true,
            sounds: true,
            sound_volume: 0.7,
            games_volume: 1.0,
            casino_no_music: false,
            sound_profile: String::new(),
            ring: true,
            recent_emoji: Vec::new(),
            emoji_tone: 0,
            giphy_key: String::new(),
            spellcheck: true,
            spell_offers: true,
            spell_language: "en-US".into(),
            spell_words: Vec::new(),
            confirm_delete: true,
            soundboard_volume: 0.7,
            soundboard_off: false,
            film_volume: 0.8,
            sound_favorites: Vec::new(),
            sound_recent: Vec::new(),
            join_sound: None,
            soundboard_muted: Vec::new(),
            sound_keys: Vec::new(),
            gif_favorites: Vec::new(),
            skin: String::new(),
            skin_changes: BTreeMap::new(),
            skin_mixes: Vec::new(),
            own_cursor: false,
            cursor_size: 100,
            library_favorites: Vec::new(),
            library_sort: String::new(),
            poker_installed: false,
            streamer_mode: false,
            stream_room: String::new(),
            stream_stage: true,
            voice_meter: String::new(),
            dnd: false,
            invisible: false,
            ringtone: None,
            ringtones: Default::default(),
            play_gifs: String::new(),
            youtube_previews: true,
            link_previews: true,
            casino_keys: Default::default(),
            mute_key: String::new(),
            afk_key: String::new(),
            casino_recent: Vec::new(),
            casino_size: 100,
            card_faces: String::new(),
            four_color: false,
            compact: false,
            compact_on_top: false,
            compact_size: None,
            compact_at: None,
            compact_visualizer: true,
            compact_popped: false,
            popped_at: None,
            popped_on: None,
            popped_on_top: true,
            mini_player: None,
            video_width: None,
            extra: Default::default(),
            auto_reports: true,
            auto_report_told: false,
            idle_by_hand: false,
            vouch: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Config {
    pub display_name: String,
    pub servers: Vec<ServerEntry>,
    pub settings: Settings,
    pub user_volumes: HashMap<UserId, f32>,
    /// Volume of each person's stream audio (screen share sound).
    pub stream_volumes: HashMap<UserId, f32>,
    /// server key -> channel -> newest message id seen
    pub last_read: HashMap<String, HashMap<ChannelId, MessageId>>,
    /// Muted (no message sound, no unread dot): whole servers, and channels per server.
    pub muted_servers: std::collections::HashSet<String>,
    pub muted_channels: HashMap<String, std::collections::HashSet<ChannelId>>,
    /// How each server's shown on this PC, and what it pings me for, where that isn't as it comes
    /// (0.16.25).
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub shown: HashMap<String, Shown>,
    /// What I say is going on, shown to people by my name (0.16.25), and when I set it (ms since 1970).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_status: Option<CustomStatus>,
    #[serde(skip_serializing_if = "is_zero")]
    pub custom_status_at: i64,
    /// People I've blocked (their messages are hidden; servers keep them from contacting me).
    pub blocked: std::collections::HashSet<UserId>,
    /// Mute and deafen, kept across restarts and updates (like Discord) so nobody comes back
    /// from an update with their microphone on. `None` until this PC first saves them.
    pub self_voice: Option<SelfVoice>,
    /// Where backups of servers I own go (`None`: "Pyr Server Backups" in Documents).
    pub backup_dir: Option<PathBuf>,
    /// People I made sure are who they say, by id (see `verify`).
    pub verified: std::collections::BTreeMap<UserId, Verified>,
    /// My own seed for each slot on each server (Fairness): "<server key> <slot key>" -> seed.
    pub casino_seeds: std::collections::BTreeMap<String, String>,
    /// Poker: at a showdown my hands that can't win go in face down (auto-muck).
    pub poker_auto_muck: bool,
    /// Poker: my stack kept at the table's most, topped up after every hand (0.13.22's Auto
    /// top-up, kept as 0.13.28 keeps it).
    pub poker_auto_top_up: bool,
    /// My Game Master certificate from the home server (see `pyr_poker::net::HOME_SERVER`),
    /// shown to every other server's casino; renewed at home, gone when I'm no longer one.
    pub gm_cert: Option<pyr_poker::net::SignedGm>,
    /// What was answered when Pyr said there's noise around me (0.16.27).
    #[serde(skip_serializing_if = "is_plain")]
    pub noise_told: crate::ear::Told,
    /// What this Pyr doesn't know (a newer one's, or 0.13.28's not rebuilt yet): kept and
    /// written back as it was.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

fn is_plain<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// How a server's shown on this PC, and what it pings me for (0.16.25): the parts of its channel list
/// folded away (Blue: "allow channels to minimize/maximize like Discord"), and what the menu under its
/// name has (his picture of it): its muted channels hidden, its notifications.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Shown {
    pub text_folded: bool,
    pub voice_folded: bool,
    pub hide_muted: bool,
    pub pings: Pings,
}

/// What a server's messages ping me for (its direct messages apart: those are from people).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Pings {
    /// Only messages that mention me.
    Mentions,
    /// None of them.
    Nothing,
    /// Every new message, as it comes (and whatever a newer Pyr has here).
    #[default]
    #[serde(other)]
    All,
}

impl Pings {
    /// Whether a new message pings: `mention`, one that mentions me.
    pub fn for_message(self, mention: bool) -> bool {
        match self {
            Pings::All => true,
            Pings::Mentions => mention,
            Pings::Nothing => false,
        }
    }
}

impl Shown {
    pub fn folded(&self, kind: ChannelKind) -> bool {
        match kind {
            ChannelKind::Text => self.text_folded,
            ChannelKind::Voice => self.voice_folded,
        }
    }

    pub fn fold(&mut self, kind: ChannelKind, on: bool) {
        match kind {
            ChannelKind::Text => self.text_folded = on,
            ChannelKind::Voice => self.voice_folded = on,
        }
    }
}

/// Someone I made sure is who they say (see `verify`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Verified {
    /// Their name when I made sure of them: someone else showing up under it is flagged.
    pub name: String,
    pub how: VerifiedHow,
    /// When (ms since 1970).
    pub at_ms: i64,
}

/// How I made sure of someone.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VerifiedHow {
    /// We compared words.
    Words,
    /// I asked something only they'd know (or they asked me, and it could only be them).
    Question,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct SelfVoice {
    pub muted: bool,
    pub deafened: bool,
}

/// Where the config lives. `profile` lets several identities coexist on one PC (for testing).
pub fn config_dir(profile: Option<&str>) -> PathBuf {
    let profile = profile.filter(|p| valid_profile(p));
    if let Some(dir) = pyr_proto::env_var("HOME") {
        let base = PathBuf::from(dir);
        return match profile {
            Some(p) => base.join("profiles").join(p),
            None => base,
        };
    }
    let base = directories::ProjectDirs::from("", "", APP_NAME)
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(format!(".{}", pyr_proto::APP_ID)));
    match profile {
        Some(p) => base.join("profiles").join(p),
        None => base,
    }
}

pub fn load_or_create_identity(dir: &Path) -> Result<Identity> {
    let path = dir.join("identity.key");
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Some(seed) = b64::decode_array::<32>(text.trim()) {
            return Ok(Identity::from_seed(seed));
        }
        anyhow::bail!("{} is corrupted; move it away to create a new identity", path.display());
    }
    create_private_dir(dir)?;
    let id = Identity::generate();
    write_atomic(&path, b64::encode(&id.seed()).as_bytes())?;
    Ok(id)
}

/// `casino_keys` as written, whatever's in it: a key on its own is a list of one, anything else
/// is passed over. (A settings file that can't be read is lost whole: never over this.)
fn keys_leniently<'de, D: serde::Deserializer<'de>>(d: D) -> Result<std::collections::BTreeMap<String, Vec<String>>, D::Error> {
    let mut out = std::collections::BTreeMap::new();
    if let serde_json::Value::Object(m) = serde_json::Value::deserialize(d)? {
        for (k, v) in m {
            match v {
                serde_json::Value::String(s) => {
                    out.insert(k, vec![s]);
                }
                serde_json::Value::Array(a) => {
                    out.insert(k, a.into_iter().filter_map(|x| x.as_str().map(str::to_string)).collect());
                }
                _ => {}
            }
        }
    }
    Ok(out)
}

pub fn load_config(dir: &Path) -> Config {
    std::fs::read(dir.join("config.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save_config(dir: &Path, cfg: &Config) -> Result<()> {
    write_config(dir, &serde_json::to_vec_pretty(cfg)?)
}

fn write_config(dir: &Path, data: &[u8]) -> Result<()> {
    create_private_dir(dir)?;
    write_atomic(&dir.join("config.json"), data)
}

/// Puts the settings on the disk from a thread of its own (0.16.28), so that nobody waits for it. A disk that's busy (a game
/// going in, a big download) can take a second and more to say that something's on it, and that used to be waited for with
/// the settings held, by the two threads that everything from the network comes in on. In a call, nobody was heard for
/// that long, and then in skips till it had caught up (Blue, Dec 24: "skip, skip, skip, it's very bad sometimes. Then it
/// goes away").
pub struct Saver(Arc<Saving>);

struct Saving {
    dir: PathBuf,
    todo: Mutex<Todo>,
    /// All that was asked for is written.
    settled: Condvar,
}

#[derive(Default)]
struct Todo {
    /// The settings as they're to be on the disk (only ever the newest).
    next: Option<Vec<u8>>,
    /// Its thread's at it (it goes when there's nothing left to write).
    going: bool,
}

impl Saver {
    pub fn new(dir: PathBuf) -> Saver {
        Saver(Arc::new(Saving { dir, todo: Default::default(), settled: Condvar::new() }))
    }

    /// Has `cfg` written, as it is now: at once, but not here.
    pub fn save(&self, cfg: &Config) {
        let data = match serde_json::to_vec_pretty(cfg) {
            Ok(d) => d,
            Err(e) => return cant_save(&e.into()),
        };
        {
            let mut todo = self.0.todo.lock();
            todo.next = Some(data);
            if std::mem::replace(&mut todo.going, true) {
                return;
            }
        }
        let s = self.0.clone();
        // (No thread to be had: here, then.)
        if std::thread::Builder::new().name("pyr-save".into()).spawn(move || s.write()).is_err() {
            self.0.write();
        }
    }

    /// Waits till what was to be saved is on the disk, for `most` at the most: Pyr's closing, or something reads it there.
    pub fn settled(&self, most: Duration) -> bool {
        let till = Instant::now() + most;
        let mut todo = self.0.todo.lock();
        while todo.going {
            if self.0.settled.wait_until(&mut todo, till).timed_out() {
                return !todo.going;
            }
        }
        true
    }
}

impl Saving {
    fn write(&self) {
        loop {
            let data = {
                let mut todo = self.todo.lock();
                let Some(d) = todo.next.take() else {
                    todo.going = false;
                    self.settled.notify_all();
                    return;
                };
                d
            };
            if let Err(e) = write_config(&self.dir, &data) {
                cant_save(&e);
            }
        }
    }
}

fn cant_save(e: &anyhow::Error) {
    tracing::warn!("couldn't save settings: {e:#}");
    crate::errors::report(format!("Couldn't save your settings: {e:#}"));
}

/// For tests: how much longer every write takes to be on the disk (ms), as on a PC whose disk is busy.
#[doc(hidden)]
pub static SLOW_DISK_MS: AtomicU64 = AtomicU64::new(0);

/// Before something's written: takes that much longer, in a test.
pub(crate) fn slow_disk() {
    match SLOW_DISK_MS.load(Ordering::Relaxed) {
        0 => {}
        ms => std::thread::sleep(Duration::from_millis(ms)),
    }
}

/// Writes a file in one go (a new file renamed over the old), readable only by this user on
/// Linux from the moment it exists: the identity key is the user's whole identity, and the
/// config holds their servers and keys for services.
fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    let _ = std::fs::remove_file(&tmp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp).with_context(|| format!("writing {}", tmp.display()))?;
    f.write_all(data).with_context(|| format!("writing {}", tmp.display()))?;
    slow_disk();
    let _ = f.sync_all();
    drop(f);
    std::fs::rename(&tmp, path).with_context(|| format!("replacing {}", path.display()))?;
    Ok(())
}

/// Makes the config folder (only this user may open it, on Linux).
fn create_private_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// Pyr had another name before 0.8.0 (see `pyr_proto::legacy`). The first time Pyr starts, it
/// takes over the folders from then: the settings, the identity (so it's the same person on
/// every server), and test profiles are copied (the old folder stays as it was, as a backup), and the plugins and
/// installed skins, which can be big, are moved. The settings come over only while Pyr has
/// none of its own; the plugins and skins whenever Pyr has none (0.8.0 left the skins
/// behind, so a skin being worn "wasn't installed": they come over on the next start). Not
/// with `PYR_HOME` (test setups). Run before anything opens the config folder (the app, the
/// connector). Returns what it did, for the log.
pub fn migrate_from_old_name() -> Vec<String> {
    if pyr_proto::env_set("HOME") {
        return Vec::new();
    }
    let dirs = |name: &str| directories::ProjectDirs::from("", "", name);
    let (Some(new), Some(old)) = (dirs(APP_NAME), dirs(pyr_proto::legacy::APP_NAME)) else { return Vec::new() };
    migrate_folders(old.config_dir(), new.config_dir(), old.data_local_dir(), new.data_local_dir())
}

/// Files in the old folder that stay behind: a running copy's lock and hand-over, its logs
/// (`legacy::LOG_FILES`), and a half-finished update.
const LEFT_BEHIND: &[&str] = &["instance.lock", "handoff", "resume.json"];

fn left_behind(name: &std::ffi::OsStr) -> bool {
    LEFT_BEHIND.iter().chain(pyr_proto::legacy::LOG_FILES).any(|l| name == *l)
}

/// What a successful copy of the settings says (the app greets people who came over).
pub const COPIED_SETTINGS: &str = "copied the settings and identity from before the rename";

/// What's kept in the local (not roaming) data folder and comes over from the old one: the
/// plugins and the installed skins.
const DATA_FOLDERS: &[(&str, &str)] = &[("plugins", "plugins"), ("skins", "skins")];

/// `migrate_from_old_name` with the folders given (the config folders, and the data folders that
/// hold `plugins` and `skins`).
pub fn migrate_folders(old_config: &Path, new_config: &Path, old_data: &Path, new_data: &Path) -> Vec<String> {
    let mut did = Vec::new();
    let has_files = |d: &Path| std::fs::read_dir(d).map(|mut r| r.next().is_some()).unwrap_or(false);
    if has_files(old_config) && !has_files(new_config) {
        match copy_tree(old_config, new_config) {
            Ok(n) => {
                let _ = std::fs::write(new_config.join("copied-over.txt"), format!("Copied from {} by Pyr, from before the rename (0.8.0).\n", old_config.display()));
                did.push(format!("{COPIED_SETTINGS} ({n} files) from {} to {}", old_config.display(), new_config.display()));
            }
            Err(e) => did.push(format!("couldn't copy the settings from before the rename from {}: {e:#}", old_config.display())),
        }
    }
    // (Moved only into an empty place: Pyr's own plugins and skins are never mixed with the
    // old ones.)
    for (folder, what) in DATA_FOLDERS {
        let (from, to) = (old_data.join(folder), new_data.join(folder));
        if !has_files(&from) || has_files(&to) {
            continue;
        }
        let _ = std::fs::create_dir_all(new_data);
        let _ = std::fs::remove_dir(&to);
        let how = match std::fs::rename(&from, &to) {
            Ok(()) => Ok("moved"),
            // (Another drive, or a file in use: copied instead, the old ones left as they are.)
            Err(_) => copy_tree(&from, &to).map(|_| "copied"),
        };
        match how {
            Ok(how) => did.push(format!("{how} the {what} from before the rename from {} to {}", from.display(), to.display())),
            Err(e) => did.push(format!("couldn't bring the {what} from before the rename over from {}: {e:#}", from.display())),
        }
    }
    did
}

/// Copies a folder and everything in it (but `LEFT_BEHIND` and links), keeping it private;
/// how many files.
fn copy_tree(from: &Path, to: &Path) -> Result<usize> {
    create_private_dir(to)?;
    let mut n = 0;
    for entry in std::fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let entry = entry?;
        let name = entry.file_name();
        let kind = entry.file_type()?;
        if left_behind(&name) || kind.is_symlink() {
            continue;
        }
        let (src, dst) = (entry.path(), to.join(&name));
        if kind.is_dir() {
            n += copy_tree(&src, &dst)?;
        } else if kind.is_file() {
            std::fs::copy(&src, &dst).with_context(|| format!("copying {}", src.display()))?;
            n += 1;
        }
    }
    Ok(n)
}

/// A profile name is a plain word: never a path (which could point the config, and the
/// identity key, somewhere else, even a network share).
pub fn valid_profile(p: &str) -> bool {
    !p.is_empty() && p.len() <= 32 && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skins_pieces_are_mine_to_change() {
        let mut s = Settings { skin: "aurora".into(), ..Default::default() };
        assert_eq!(s.outfit(), std::array::from_fn(|_| "aurora".to_string()));
        s.change_piece(Piece::Cursor, PieceChange { off: false, from: "nebula".into() });
        s.change_piece(Piece::Sounds, PieceChange { off: true, from: String::new() });
        assert_eq!(s.outfit(), ["aurora", "aurora", "aurora", "", "aurora", "nebula", "aurora"].map(String::from));
        s.keep_mix("Night");
        assert!(s.wearing_mix(&s.skin_mixes[0]));
        // Each skin keeps its own changes, Campfire too.
        s.skin.clear();
        assert_eq!(s.outfit(), std::array::from_fn(|_| String::new()));
        s.change_piece(Piece::Cursor, PieceChange { off: false, from: "nebula".into() });
        assert_eq!(s.outfit()[5], "nebula");
        s.own_cursor = true;
        assert_eq!(s.outfit()[5], "");
        s.own_cursor = false;
        // As the skin has it: nothing's kept.
        s.change_piece(Piece::Cursor, PieceChange::default());
        assert!(!s.skin_changes.contains_key(""));
        // A mix comes back as it was, whatever's changed since.
        s.skin = "aurora".into();
        s.skin_changes.clear();
        s.wear_mix("Night");
        assert_eq!(s.outfit()[5], "nebula");
        // And over the settings file.
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        // A skin that's gone takes what was borrowed from it along.
        s.forget_skin("nebula");
        assert_eq!((s.skin.as_str(), s.outfit()[5].as_str(), s.outfit()[3].as_str()), ("aurora", "aurora", ""));
        s.forget_skin("aurora");
        assert!(s.skin.is_empty() && s.skin_changes.is_empty() && s.skin_mixes.len() == 1);
    }

    /// The folders from before the rename come over once: the settings and identity copied (the old ones kept),
    /// the plugins and skins moved, a running copy's lock and the logs left behind.
    #[test]
    fn old_folders_come_over_once() {
        let root = std::env::temp_dir().join(format!("pyr-migrate-{}-{}", std::process::id(), pyr_proto::now_ms()));
        let (old_cfg, new_cfg) = (root.join(pyr_proto::legacy::APP_NAME).join("config"), root.join("Pyr/config"));
        let (old_data, new_data) = (root.join(pyr_proto::legacy::APP_NAME).join("data"), root.join("Pyr/data"));
        std::fs::create_dir_all(old_cfg.join("profiles/b")).unwrap();
        std::fs::create_dir_all(old_data.join("plugins/chim")).unwrap();
        std::fs::create_dir_all(old_data.join("skins/blood-moon")).unwrap();
        for (f, t) in [("config.json", "{}"), ("identity.key", "seed"), ("instance.lock", ""), (pyr_proto::legacy::LOG_FILES[0], "log"), ("profiles/b/identity.key", "b")] {
            std::fs::write(old_cfg.join(f), t).unwrap();
        }
        std::fs::write(old_data.join("plugins/installed.json"), "[]").unwrap();
        std::fs::write(old_data.join("plugins/chim/chim.exe"), "exe").unwrap();
        std::fs::write(old_data.join("skins/installed.json"), "[]").unwrap();
        std::fs::write(old_data.join("skins/blood-moon/skin.json"), "{}").unwrap();
        let did = migrate_folders(&old_cfg, &new_cfg, &old_data, &new_data);
        assert_eq!(did.len(), 3, "{did:?}");
        assert_eq!(std::fs::read_to_string(new_cfg.join("identity.key")).unwrap(), "seed");
        assert_eq!(std::fs::read_to_string(new_cfg.join("profiles/b/identity.key")).unwrap(), "b");
        assert!(!new_cfg.join("instance.lock").exists() && !new_cfg.join(pyr_proto::legacy::LOG_FILES[0]).exists());
        assert!(old_cfg.join("identity.key").exists(), "the old copy stays");
        assert_eq!(std::fs::read_to_string(new_data.join("plugins/chim/chim.exe")).unwrap(), "exe");
        assert_eq!(std::fs::read_to_string(new_data.join("skins/blood-moon/skin.json")).unwrap(), "{}");
        // Once only: Pyr's own settings are never replaced.
        std::fs::write(new_cfg.join("config.json"), "{\"pyr\":1}").unwrap();
        assert!(migrate_folders(&old_cfg, &new_cfg, &old_data, &new_data).is_empty());
        assert_eq!(std::fs::read_to_string(new_cfg.join("config.json")).unwrap(), "{\"pyr\":1}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Someone who came over with 0.8.0 (settings and plugins moved, skins left in the old
    /// folder): the skins come over on the next start, and nothing else is touched.
    #[test]
    fn skins_left_behind_by_0_8_0_come_over() {
        let root = std::env::temp_dir().join(format!("pyr-migrate-skins-{}-{}", std::process::id(), pyr_proto::now_ms()));
        let (old_cfg, new_cfg) = (root.join(pyr_proto::legacy::APP_NAME).join("config"), root.join("Pyr/config"));
        let (old_data, new_data) = (root.join(pyr_proto::legacy::APP_NAME).join("data"), root.join("Pyr/data"));
        for d in [&old_cfg, &new_cfg, &new_data.join("plugins"), &old_data.join("skins/blood-moon")] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(old_cfg.join("config.json"), "{\"old\":1}").unwrap();
        std::fs::write(new_cfg.join("config.json"), "{\"skin\":\"blood-moon\"}").unwrap();
        std::fs::write(new_data.join("plugins/installed.json"), "[\"pyr\"]").unwrap();
        std::fs::write(old_data.join("skins/installed.json"), "[\"blood-moon\"]").unwrap();
        std::fs::write(old_data.join("skins/blood-moon/background.webp"), "moon").unwrap();
        let did = migrate_folders(&old_cfg, &new_cfg, &old_data, &new_data);
        assert_eq!(did.len(), 1, "{did:?}");
        assert!(did[0].contains("skins"), "{did:?}");
        assert_eq!(std::fs::read_to_string(new_data.join("skins/blood-moon/background.webp")).unwrap(), "moon");
        assert_eq!(std::fs::read_to_string(new_cfg.join("config.json")).unwrap(), "{\"skin\":\"blood-moon\"}");
        assert_eq!(std::fs::read_to_string(new_data.join("plugins/installed.json")).unwrap(), "[\"pyr\"]");
        assert!(migrate_folders(&old_cfg, &new_cfg, &old_data, &new_data).is_empty(), "once");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn identity_persists() {
        let dir = std::env::temp_dir().join(format!("pyr-test-{}", pyr_proto::now_ms()));
        let a = load_or_create_identity(&dir).unwrap();
        let b = load_or_create_identity(&dir).unwrap();
        assert_eq!(a.user_id(), b.user_id());
        let mut cfg = Config::default();
        cfg.display_name = "Blue".into();
        save_config(&dir, &cfg).unwrap();
        assert_eq!(load_config(&dir).display_name, "Blue");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for f in ["identity.key", "config.json"] {
                let mode = std::fs::metadata(dir.join(f)).unwrap().permissions().mode() & 0o777;
                assert_eq!(mode, 0o600, "{f} is readable by others");
            }
            assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn profiles_are_names_not_paths() {
        assert!(valid_profile("test-2"));
        for bad in ["", "..", "../x", "a/b", "C:\\x", "\\\\host\\share", "/etc", "x y"] {
            assert!(!valid_profile(bad), "{bad}");
        }
        let base = config_dir(None);
        assert_eq!(config_dir(Some("/etc")), base, "a path is ignored, not used");
        assert_eq!(config_dir(Some("p1")), base.join("profiles").join("p1"));
    }
}

#[cfg(test)]
mod from_0_13_28 {
    use super::*;

    /// A 0.13.28 config.json (every key it writes, from a test profile of it): read whole, the
    /// mute shortcut and the sound profile understood, and nothing lost when it's written back,
    /// settings this Pyr doesn't have yet included (the casino's keys, the games' volume, auto
    /// top-up).
    #[test]
    fn a_0_13_28_config_loses_nothing() {
        let old = r#"{"backup_dir": null, "blocked": [], "casino_seeds": {}, "display_name": "Mia", "gm_cert": null, "last_read": {}, "muted_channels": {}, "muted_servers": [], "poker_auto_muck": false, "poker_auto_top_up": true, "self_voice": {"deafened": false, "muted": false}, "servers": [{"host": "127.0.0.1", "invite": "abc", "key": "k", "name": "Test Camp", "port": 17778}], "settings": {"auto_gain": true, "auto_report_told": false, "auto_reports": false, "camera_device": null, "camera_quality": "Standard", "casino_keys": {"chip.bigger": ["Ctrl+Shift+W"]}, "close_to_tray": true, "confirm_delete": true, "dnd": false, "echo_cancellation": true, "emoji_tone": 0, "games_volume": 0.6, "gif_favorites": [], "giphy_key": "", "idle_by_hand": false, "input_device": null, "input_gain": 1.0, "input_mode": "VoiceActivity", "join_sound": null, "library_favorites": [], "library_sort": "", "mute_key": "Q", "noise_suppression": "Strong", "output_device": null, "output_volume": 1.0, "play_gifs": "", "poker_installed": true, "ptt_key": "Grave", "ptt_release_ms": 200, "recent_emoji": [], "ring": true, "ringtone": null, "ringtones": {}, "screen_preset": "Smooth", "share_audio": true, "skin": "", "sound_favorites": [], "sound_keys": [], "sound_profile": "ember", "sound_recent": [], "sound_volume": 0.7, "soundboard_muted": [], "soundboard_volume": 0.7, "sounds": true, "spell_language": "en-US", "spell_words": [], "spellcheck": true, "start_hidden": true, "start_with_windows": true, "stream_room": "", "stream_stage": true, "streamer_mode": false, "tray_note_seen": false, "vad_auto": true, "vad_threshold_db": -50.0, "voice_bitrate_kbps": 64, "voice_meter": "", "voice_priority": true, "vouch": true}, "stream_volumes": {}, "user_volumes": {}, "verified": {}}"#;
        let cfg: Config = serde_json::from_str(old).expect("0.13.28's config reads");
        assert_eq!(cfg.display_name, "Mia");
        assert_eq!(cfg.servers.len(), 1);
        assert_eq!(cfg.settings.mute_key, "Q");
        assert_eq!(cfg.settings.ptt_key, "Grave");
        assert!(cfg.settings.ember_sounds());
        assert!(!Settings::default().ember_sounds(), "everyone starts with Classic (0.13.3)");
        assert_eq!(cfg.settings.games_volume, 0.6);
        assert_eq!(cfg.settings.casino_keys["chip.bigger"], ["Ctrl+Shift+W"]);
        // (Keys written some other way don't cost the whole file: a test profile of the rebuild's
        // once had one on its own.)
        let odd = old.replace(r#"{"chip.bigger": ["Ctrl+Shift+W"]}"#, r#"{"blackjack": "LControl+B", "x": 3}"#);
        let cfg2: Config = serde_json::from_str(&odd).expect("still reads");
        assert_eq!(cfg2.settings.casino_keys.len(), 1);
        assert_eq!(cfg2.servers.len(), 1);
        assert_eq!(Settings::default().games_volume, 1.0);
        // YouTube previews (0.16.5): on, for a config from before them too.
        assert!(cfg.settings.youtube_previews && Settings::default().youtube_previews);
        // My visualizer in the compact window (0.16.29): the same.
        assert!(cfg.settings.compact_visualizer && Settings::default().compact_visualizer);
        // A share in a window of its own (0.17.3): over the others, and only once I've asked for one.
        assert!(cfg.settings.popped_on_top && !cfg.settings.compact_popped && cfg.settings.popped_at.is_none());
        // (As written to the file: an f32 as it was typed, 0.7 not 0.699999988.)
        let back: serde_json::Value = serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
        let old: serde_json::Value = serde_json::from_str(old).unwrap();
        for (k, v) in old.as_object().unwrap() {
            if k == "settings" {
                for (sk, sv) in v.as_object().unwrap() {
                    assert_eq!(back["settings"].get(sk), Some(sv), "settings.{sk}");
                }
            } else {
                assert_eq!(back.get(k), Some(v), "{k}");
            }
        }
    }

    /// (0.16.16) The camera chosen as Off is kept as that, and Default (none chosen) isn't it.
    #[test]
    fn a_camera_chosen_as_off_is_kept() {
        assert!(!Settings::default().camera_off(), "Default is no camera chosen, not Off");
        let mut s = Settings::default();
        s.camera_device = Some(CAMERA_OFF.into());
        let back: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert!(back.camera_off());
        s.camera_device = Some("cam:0".into());
        assert!(!s.camera_off());
    }
}
