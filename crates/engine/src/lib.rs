//! Pyr client engine: everything except the UI.
//!
//! The UI owns an [`Engine`], reads [`AppState`] every frame, and calls the command
//! methods. All networking runs on a tokio runtime; audio and video run on their own
//! threads.

pub mod afk;
pub mod audio;
pub mod backup;
pub mod bugs;
pub mod files;
pub mod songs;
pub mod forward;
pub mod call;
pub mod casino;
pub mod config;
pub mod dmfiles;
pub mod clip;
pub mod e2ee;
pub mod ear;
pub mod hotkey;
#[cfg(target_os = "linux")]
pub mod last_words;
#[cfg(target_os = "linux")]
mod desktop_note;
pub mod desk_window;
pub mod idle;
mod in_turn;
pub mod ink;
pub mod ink_text;
pub mod judge;
pub mod qos;
pub mod rest;
pub mod ring;
pub mod room;

/// Problems found where there's no app state at hand (saving settings, a background upload):
/// shown as error notices by the app (`take_errors`).
pub mod errors {
    use std::sync::Mutex;
    static PENDING: Mutex<Vec<String>> = Mutex::new(Vec::new());

    pub fn report(text: impl Into<String>) {
        let mut p = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        if p.len() < 20 {
            p.push(text.into());
        }
    }

    pub fn take() -> Vec<String> {
        std::mem::take(&mut *PENDING.lock().unwrap_or_else(|e| e.into_inner()))
    }
}
pub mod net;
pub mod notes;
pub mod play;
pub mod plugin_source;
pub mod plugins;
pub mod poker;
pub mod bands;
pub mod poker_sfx;
pub mod table_sfx;
pub mod sealed;
pub mod server;
pub mod sfx;
pub mod skins;
pub mod soundboard;
pub mod stage_sound;
pub mod state;
pub mod studio;
pub mod verify;
pub mod video;
#[cfg(target_os = "linux")]
mod wl;
pub mod whiteboard;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use anyhow::{Result, anyhow};
use pyr_proto::control::*;
use pyr_proto::crypto::{self, Identity};
use pyr_proto::invite::InviteLink;
use pyr_proto::media::track;
use parking_lot::{Mutex, RwLock, RwLockReadGuard};
use tracing::{debug, warn};

use crate::audio::{AudioEngine, AudioInput, AudioOutput};
use crate::call::{Call, CallEvent};
use crate::config::{Config, ServerEntry, Settings};
use crate::soundboard::SoundRef;
use crate::server::ServerHandle;
use crate::state::*;
use crate::video::{PublisherConfig, VideoStore};

/// Builds audio I/O for calls. Tests and bots use synthetic sources/sinks.
pub type AudioIoFactory = Box<dyn Fn(&Settings) -> (AudioInput, AudioOutput) + Send + Sync>;

/// Bitrate of screen-share sound (stereo Opus). Discord's free tier tops out at 96 kbps.
pub const STREAM_AUDIO_KBPS: u32 = 128;

/// What sound goes with a screen share of `source_id`, if we can capture it here.
pub fn stream_audio_source(source_id: &str) -> Option<audio::stream::StreamAudioSource> {
    use audio::stream::StreamAudioSource;
    // (The test pattern and the synthetic test screens, see video/testsrc.rs.)
    if source_id == video::capture::TEST_PATTERN_ID || source_id == video::testsrc::MOTION_ID || source_id == video::testsrc::TEXT_ID || source_id.starts_with(video::testsrc::FILM_ID) {
        return Some(StreamAudioSource::Synthetic);
    }
    #[cfg(windows)]
    {
        if source_id.starts_with("mon:") {
            return Some(StreamAudioSource::SystemExceptSelf);
        }
        if source_id.starts_with("win:") {
            return video::capture::window_process_id(source_id).map(StreamAudioSource::Process);
        }
    }
    None
}

/// Whether a screen share of `source_id` can include sound on this system.
pub fn can_share_sound(source_id: &str) -> bool {
    stream_audio_source(source_id).is_some()
}

#[derive(Default)]
pub struct CallCounters {
    pub audio_sent: AtomicU64,
    pub undecryptable: AtomicU64,
    pub video_sent: AtomicU64,
    pub video_bytes: AtomicU64,
    pub video_received: AtomicU64,
    /// Reports from the server on how our viewers are getting on (see `video::adapt`).
    pub video_feedback: AtomicU64,
}

impl CallCounters {
    fn reset(&self) {
        for c in [&self.audio_sent, &self.undecryptable, &self.video_sent, &self.video_bytes, &self.video_received, &self.video_feedback] {
            c.store(0, Ordering::Relaxed);
        }
    }
}

/// What's said when a casino table's gone (closed while I was away, say).
const TABLE_CLOSED: &str = "That table has closed: nobody had played at it or watched it for half an hour. Pick another, or make one.";

pub struct Shared {
    /// This copy of the engine is a bot's ([`EngineOptions::bot`]).
    pub bot: bool,
    /// What [`Engine::claude_connector`] last found, and when.
    claude_seen: Mutex<(Option<std::time::Instant>, Option<String>, usize)>,
    pub state: RwLock<AppState>,
    pub video: Arc<VideoStore>,
    /// Films' pictures (0.16.25: `clip::sent`), apart from a call's: they stay when a call ends.
    pub films: Arc<VideoStore>,
    pub repaint: Arc<dyn Fn() + Send + Sync>,
    pub identity: Identity,
    pub config_dir: PathBuf,
    pub config: Mutex<Config>,
    /// Puts them on the disk (see `save_config_locked`).
    saver: config::Saver,
    pub servers: Mutex<HashMap<String, ServerHandle>>,
    pub call: Mutex<Option<Call>>,
    pub call_events: Mutex<Option<(String, tokio::sync::mpsc::UnboundedSender<CallEvent>)>>,
    pub call_counters: CallCounters,
    pub endpoints: std::sync::Mutex<net::Endpoints>,
    pub rt: tokio::runtime::Handle,
    /// (server, channel) the user is looking at — messages there aren't "unread".
    pub active_view: Mutex<Option<(String, ChannelId)>>,
    pub voice_prefs: Mutex<(bool, bool)>,
    pub ptt_down: Arc<AtomicBool>,
    /// What calls play, for taking it back out of our screen share's sound.
    pub played: Arc<audio::PlayedTap>,
    audio_factory: Option<AudioIoFactory>,
    mic_test: Mutex<Option<AudioEngine>>,
    /// The screen share picker's live preview: (source, capture, its frames).
    screen_preview: Mutex<Option<(String, Option<video::CaptureHandle>, Arc<video::FrameSlot>)>>,
    last_video_bytes: Mutex<(std::time::Instant, u64)>,
    /// Images downloaded from servers (attachments and profile pictures), by file id. Kept
    /// in memory only, so nothing deleted on a server lingers on this PC.
    pub files: Mutex<files::FileCache>,
    /// Keeps files, the ones not wanted now off the PC's memory (0.16.24).
    pub keeper: files::Keeper,
    sfx: Option<sfx::Sfx>,
    /// Sound files played in conversations.
    pub(crate) songs: songs::Songs,
    /// The app's window is in front (messages in the open channel then make no sound and
    /// count as read). Set from the app's frames; see `focus_probe` for when there are none.
    pub window_focused: AtomicBool,
    /// One of Pyr's own boxes to type in has the keys (a key on its own that's a shortcut then
    /// just types; see `hotkey::going_off`). Set from the app's frames.
    pub typing: AtomicBool,
    /// The same of the app's other windows (0.17.3, a share that's out in one of its own): which of them it is, by its number, and 0
    /// for none. Whichever has the keys is in front, and Pyr's own isn't.
    typing_aside: AtomicU64,
    /// The conversation that's open is scrolled up to what's older (0.17.1): what comes in below isn't seen. Set from the app's frames.
    pub(crate) reading_older: AtomicBool,
    /// Asks the system directly whether the window is in front (`None`: it can't tell). The app
    /// only runs frames while its window is showing, so after it's hidden to the tray or
    /// minimized `window_focused` still says what the last frame saw.
    pub focus_probe: Mutex<Option<Box<dyn Fn() -> Option<bool> + Send + Sync>>>,
    /// Told of a Pyr newer than this one that a server said it runs (0.16.25; see `heard_of_pyr`): the
    /// app's updater, which looks for it then. And the newest heard of, for one who asks later.
    newer_pyr: Mutex<(Option<Box<dyn Fn(&str) + Send + Sync>>, Option<String>)>,
    /// A direct message conversation just opened with `open_dm` (or a group made with
    /// `create_group`), for the UI to show.
    pub opened_dm: Mutex<Option<(String, ChannelId)>>,
    /// A group just made to call in: (server, group, video, the conversation whose call moves
    /// there).
    call_group: Mutex<Option<(String, ChannelId, bool, Option<ChannelId>)>>,
    /// What our screen share is showing (to share it again after a reconnect).
    pub screen_source: Mutex<Option<String>>,
    /// Counts starts and stops of our [camera, screen share]: a start that's still opening when
    /// a newer start or a stop comes doesn't go live.
    video_gen: [AtomicU64; 2],
    /// The bitrate our last camera or screen share settled at on each server (server key,
    /// track): the next one starts there instead of finding it again (see `video::adapt`).
    pub(crate) video_rates: Arc<Mutex<std::collections::HashMap<(String, u8), u32>>>,
    /// AFK by the AFK key (see `afk`).
    pub(crate) afk: afk::Afk,
    /// The last shortcut that went off (see `anywhere_key`).
    last_press: Mutex<hotkey::LastPress>,
    /// Listens for noise around me in a call (see `ear`).
    ear: Mutex<Option<ear::Ear>>,
    /// What people draw on the call's screen shares, and my pen (see `ink`).
    pub ink: Arc<ink::Ink>,
    pub(crate) pen: Mutex<ink::Pen>,
    /// Who has a say in whether a message's ping is heard (0.17.0: the plugins that are on, by way of the app). Told of one
    /// it sees to the sound itself; false when it can't.
    #[allow(clippy::type_complexity)]
    pub ping_to: Mutex<Option<Box<dyn Fn(serde_json::Value, notes::Note) -> bool + Send + Sync>>>,
    /// Shows something on the desktop (0.17.1; see [`rings`](Shared::rings)): the app's.
    note_to: Mutex<Option<Box<dyn Fn(notes::Note) + Send + Sync>>>,
    /// The apps I have open that are played together, and who else has them open (see `play`).
    pub(crate) play: play::Play,
    /// The whiteboards of everyone in the call (see `whiteboard`).
    pub(crate) boards: whiteboard::Boards,
    pub(crate) next_line: std::sync::atomic::AtomicU32,
    /// Read marks changed that aren't saved yet (see `mark_read`).
    read_unsaved: AtomicBool,
    /// Soundboard sounds fetched so far.
    pub sounds: Mutex<soundboard::Cache>,
    /// Sound files known to be on a server: (server key, file id).
    sounds_on: Mutex<std::collections::HashSet<(String, String)>>,
    /// The soundboard's sounds started here lately (their samples, while something still plays them)
    /// and each one's own volume: turned as the soundboard's volume is (0.16.23).
    board_playing: Mutex<Vec<(std::sync::Weak<Vec<f32>>, f32)>>,
    /// The ringer is going (see `ring`).
    ringer: AtomicBool,
    /// Ringtones' sound files, here to play (see `ring::warm`), by `Ringtone::key`.
    pub(crate) ring_files: Mutex<HashMap<String, Arc<Vec<u8>>>>,
    /// Reports sent by themselves this run: (what, when) (see `bugs::auto_report`).
    pub auto_reports: Mutex<Vec<(String, std::time::Instant)>>,
    /// The call's microphone or speaker trouble: what it is, since when, and whether it's been
    /// said (see `audio_trouble_to_say`).
    audio_trouble: Mutex<Option<(String, std::time::Instant, bool)>>,
    /// When Pyr's window last had a key or the mouse (ms since 1970; see `idle`).
    pub last_activity_ms: std::sync::atomic::AtomicI64,
    /// When the PC last had a key or the mouse anywhere, as the system said at the idle
    /// thread's last look (ms since 1970; 0: the system can't say; see `idle::quiet_now`).
    pub last_input_ms: std::sync::atomic::AtomicI64,
    /// (Tests: `Engine::as_if_away_for`.) The PC's last key or mouse taken to be then, instead
    /// of asking the system (0: ask it).
    pub pretend_input_ms: std::sync::atomic::AtomicI64,
    /// The thread that works out whether you're idle (woken to look again at once).
    pub idle_thread: Mutex<Option<std::thread::Thread>>,
    /// Making sure of people: handshakes under way (see `verify`).
    pub(crate) verify: Mutex<verify::Book>,
    /// End-to-end encrypted messages: keys (see `sealed`).
    pub(crate) sealed: Mutex<sealed::Book>,
    /// (0.16.25) The last message in each conversation that's waiting to go (for its links' cards, or
    /// for one that is), done with once it's gone: what's written after it goes after it.
    pub(crate) leaving: Mutex<HashMap<(String, ChannelId), tokio::sync::oneshot::Receiver<()>>>,
    /// The same for messages being changed: each one's last edit, till it's gone. (One that waits for a link's
    /// card would come after a quicker one made later, and be what stays.)
    pub(crate) changing: Mutex<HashMap<(String, MessageId), tokio::sync::oneshot::Receiver<()>>>,
    /// And whose answer's taken in next, of what's been asked of each server's casino.
    pub(crate) in_turn: in_turn::InTurn,
}

/// What sound files are, to the file streams.
const SOUND_MIME: &str = "audio/x-pyr-sound";

/// The shortcuts that work anywhere, as the key watcher has them: the soundboard's keys, in
/// order, then the mute shortcut and the AFK key (0.16.22; an empty combination where there's
/// none).
fn anywhere_combos(settings: &Settings) -> Vec<String> {
    settings.sound_keys.iter().map(|(c, _)| c.clone()).chain([settings.mute_key.clone(), settings.afk_key.clone()]).collect()
}

/// The same for Hyprland, with what each is for.
#[cfg(target_os = "linux")]
fn anywhere_there(settings: &Settings) -> Vec<(String, hotkey::anywhere::What)> {
    use hotkey::anywhere::What;
    let sounds = settings.sound_keys.len();
    let what = |i: usize| if i < sounds { What::Sound } else if i == sounds { What::Mute } else { What::Afk };
    anywhere_combos(settings).into_iter().enumerate().map(|(i, c)| (c, what(i))).collect()
}

/// One of them went off: `i`, by its place in [`anywhere_combos`].
fn anywhere_key(shared: &Arc<Shared>, i: usize, by: hotkey::HeardBy) {
    if !shared.last_press.lock().is_new(i, by, std::time::Instant::now()) {
        return;
    }
    let (sound, mute, afk) = {
        let st = shared.state.read_recursive();
        let sound = st.settings.sound_keys.get(i).map(|(_, s)| s.clone());
        let after = st.settings.sound_keys.len();
        (sound, i == after, i == after + 1)
    };
    if afk {
        tracing::info!(?by, "the AFK key");
        afk::key(shared);
    } else if mute {
        tracing::info!(?by, "the mute shortcut");
        mute_shortcut(shared);
    // Only in a call: elsewhere the key is just a key.
    } else if let Some(sound) = sound.filter(|_| shared.call.lock().is_some()) {
        tracing::info!(?by, "a soundboard key");
        play_soundboard_on(shared, sound);
    }
}

/// Why nobody's heard in a server's AFK channel (0.16.23, Blue: "make it so the AFK channel in Pyr
/// functions just like it does in Discord. I don't want people to be able to talk in the AFK channel").
pub const AFK_QUIET: &str = "Nobody can talk in the AFK channel. Join another channel to talk.";
/// And why nobody hears anything in one that deafens them (0.16.24).
pub const AFK_DEAF: &str = "Everyone in this AFK channel is deafened. Join another channel to hear again.";
/// And why nothing's shared or played there.
pub const AFK_NOTHING: &str = "Cameras, screens and sounds are off in the AFK channel. Join another channel first.";

/// The mute shortcut went off: mute, or unmute, as the microphone button does (unmuting
/// undeafens; a moderator's mute stays, and says so), with a step down or up to tell which.
fn mute_shortcut(shared: &Arc<Shared>) {
    let (server_muted, afk) = {
        let st = shared.state.read_recursive();
        let muted = st.call.as_ref().and_then(|c| st.server(&c.server_key).and_then(|s| s.voice.get(&c.session))).is_some_and(|p| p.server_mute);
        (muted, st.in_afk_channel())
    };
    if server_muted {
        let why = if afk { AFK_QUIET } else { "A moderator server muted you here. Only a moderator can unmute you." };
        shared.state.write().toast(why, false);
        (shared.repaint)();
        return;
    }
    let muted = {
        let mut p = shared.voice_prefs.lock();
        let muted = !(p.0 || p.1);
        p.0 = muted;
        if !muted {
            p.1 = false;
        }
        muted
    };
    tracing::info!(muted, "muted or unmuted by it");
    shared.apply_voice_prefs();
    shared.play(if muted { sfx::Sound::Mute } else { sfx::Sound::Unmute });
}

/// Play `sound` in the call on server `key` (see `Engine::play_sound`).
/// Plays `sound` for everyone in our voice channel (and notes it in the recent sounds).
fn play_soundboard_on(shared: &Arc<Shared>, sound: SoundRef) {
    let Some(key) = shared.call.lock().as_ref().map(|c| c.server_key.clone()) else {
        shared.state.write().refused("Join a voice channel to play sounds.");
        (shared.repaint)();
        return;
    };
    if in_afk(shared) {
        return;
    }
    {
        let mut cfg = shared.config.lock();
        let recent = &mut cfg.settings.sound_recent;
        recent.retain(|s| !s.same(&sound));
        recent.insert(0, sound.clone());
        recent.truncate(12);
        let recent = recent.clone();
        shared.save_config_locked(&cfg);
        drop(cfg);
        shared.state.write().settings.sound_recent = recent;
    }
    let s2 = shared.clone();
    shared.rt.spawn(async move {
        if let Err(e) = play_sound_in_call(&s2, &key, &sound).await {
            // The server saying no (too many sounds too fast, say) isn't a bug to report:
            // bug reports 28 and 29 were "Easy on the sounds".
            if let Some(Refused(why)) = e.downcast_ref::<Refused>() {
                s2.state.write().refused(why.clone());
            } else {
                s2.state.write().toast(format!("{e:#}"), true);
            }
            (s2.repaint)();
        }
    });
}

/// The server said no to a request (a limit, a permission): shown, not reported as a bug.
#[derive(Debug)]
pub(crate) struct Refused(pub String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// Plays samples to us only: through the call when we're in one (in step with everything
/// else), otherwise on the notification sounds' own stream.
fn preview_pcm_on(shared: &Arc<Shared>, pcm: soundboard::Pcm, volume: f32) {
    let (volume, device) = {
        let st = shared.state.read_recursive();
        // (Asked for by name, so heard with the soundboard muted too.)
        (volume.clamp(0.0, 1.0) * st.settings.soundboard_volume.clamp(0.0, 2.0), st.settings.output_device.clone())
    };
    let call = shared.call.lock().as_ref().and_then(|c| c.audio.as_ref().map(|a| (a.mixer.clone(), c.session)));
    match (call, &shared.sfx) {
        (Some((mixer, me)), _) => mixer.lock().play_effect(pcm, volume, me),
        (None, Some(sfx)) => sfx.play_stereo(pcm, device, volume),
        (None, None) => {}
    }
}

async fn play_sound_in_call(shared: &Arc<Shared>, key: &str, sound: &SoundRef) -> Result<()> {
    let h = shared.servers.lock().get(key).cloned().ok_or_else(|| anyhow!("not connected to that server"))?;
    for attempt in 0..2 {
        let wire = if sound.is_builtin() || sound.server == key {
            sound.wire_id()
        } else {
            // From another server: sent to this one first. Sound files are named by their
            // content, so one this server has already isn't sent again.
            let file = shared.sound_file(&sound.server, &sound.id).await?;
            let id = pyr_proto::sound::sound_id(&file);
            let here = (key.to_string(), id.clone());
            if !shared.sounds_on.lock().contains(&here) {
                let conn = h.connection().ok_or_else(|| anyhow!("not connected to that server"))?;
                let got = net::file_put(&conn, FileKind::Sound, &sound.name, SOUND_MIME, &file).await?;
                shared.sounds_on.lock().insert((key.to_string(), got));
            }
            id
        };
        let req = Request::PlaySound { sound: wire.clone(), name: sound.name.clone(), emoji: sound.emoji.clone(), volume: sound.volume };
        match h.request(req).await.map_err(|_| anyhow!("connection lost"))? {
            // The server let go of a sound sent earlier: send it again.
            Event::Error { code: ErrorCode::NotFound, .. } if attempt == 0 && !sound.is_builtin() && sound.server != key => {
                shared.sounds_on.lock().remove(&(key.to_string(), wire));
            }
            Event::Error { message, .. } => return Err(Refused(message).into()),
            _ => return Ok(()),
        }
    }
    Ok(())
}

/// How often changed read marks for channels are saved.
const READ_MARKS_SAVED_EVERY: std::time::Duration = std::time::Duration::from_secs(15);

/// Drop something that can take a moment to let go (a capture, decoders) on a thread of its
/// own, so neither the UI nor whoever holds a lock waits for it.
pub(crate) fn drop_later<T: Send + 'static>(x: T) {
    let _ = std::thread::Builder::new().name("pyr-teardown".into()).spawn(move || drop(x));
}

/// How long a microphone or speaker problem lasts before it's said in a message (and so
/// reported by itself): a headset that drops out and comes back isn't an error (0.13.2). A
/// Bluetooth headset finding the PC again takes a few seconds; the call screen says what's
/// going on meanwhile.
const AUDIO_TROUBLE_SAY_AFTER: std::time::Duration = std::time::Duration::from_secs(15);

/// The call's sound trouble now (`err`), with what was kept of it: the trouble to say, once
/// it's been the same for `AUDIO_TROUBLE_SAY_AFTER` (and only once).
fn audio_trouble_to_say(kept: &mut Option<(String, std::time::Instant, bool)>, now: std::time::Instant, err: Option<&str>) -> Option<String> {
    let Some(err) = err else {
        *kept = None;
        return None;
    };
    match kept {
        Some((was, since, said)) if was == err => {
            if *said || now.duration_since(*since) < AUDIO_TROUBLE_SAY_AFTER {
                return None;
            }
            *said = true;
            Some(err.to_string())
        }
        _ => {
            *kept = Some((err.to_string(), now, false));
            None
        }
    }
}

impl Shared {
    /// Whether you can see Pyr right now: its window is in front, not hidden or minimized.
    pub fn window_in_front(&self) -> bool {
        if let Some(seen) = self.focus_probe.lock().as_ref().and_then(|p| p()) {
            return seen;
        }
        self.window_focused.load(Ordering::Relaxed)
    }

    /// Whether what's pressed now is being typed in Pyr. (Pyr's own box has the keys only while its window's in front.)
    pub fn typing_now(&self) -> bool {
        self.typing_aside.load(Ordering::Relaxed) != 0 || self.typing.load(Ordering::Relaxed) && self.window_in_front()
    }

    /// (0.16.25) A server said which Pyr it runs. One newer than this: the updater's told, the first time
    /// each one's heard of. (Only that it should look: what it does about it is its own to check.)
    pub(crate) fn heard_of_pyr(&self, version: &str) {
        let mut n = self.newer_pyr.lock();
        let known = n.1.as_deref().unwrap_or(env!("CARGO_PKG_VERSION"));
        // (What a server says is only text: a short one of digits and points, or it's passed over.)
        let sane = version.len() <= 20 && !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        if !sane || !pyr_proto::release::newer(version, known) {
            return;
        }
        tracing::info!("a server here runs Pyr {version}");
        n.1 = Some(version.to_string());
        if let Some(tell) = &n.0 {
            tell(version);
        }
    }

    /// Whether you're looking at this conversation right now (open, with the window in front).
    pub fn looking_at(&self, key: &str, channel_id: ChannelId) -> bool {
        let open = self.active_view.lock().as_ref().map(|(k, c)| k == key && *c == channel_id).unwrap_or(false);
        open && self.reads(self.state.read_recursive().at_the_pc())
    }

    /// Whether what comes in to the conversation that's open is seen as it comes: the window's in front, I'm there (`at_the_pc`), and it's at its newest.
    pub(crate) fn reads(&self, at_the_pc: bool) -> bool {
        at_the_pc && !self.reading_older.load(Ordering::Relaxed) && self.window_in_front()
    }

    /// Remember that you've read `channel_id` up to `id` (what comes after is unread after a
    /// restart). With `save` it's saved at once (direct messages); otherwise within
    /// `READ_MARKS_SAVED_EVERY`.
    pub(crate) fn mark_read(&self, key: &str, channel_id: ChannelId, id: MessageId, save: bool) {
        let mut cfg = self.config.lock();
        let entry = cfg.last_read.entry(key.to_string()).or_default();
        if entry.get(&channel_id).map(|seen| *seen < id).unwrap_or(true) {
            entry.insert(channel_id, id);
            if save {
                self.save_config_locked(&cfg);
            } else {
                self.read_unsaved.store(true, Ordering::Relaxed);
            }
        }
    }

    /// What I've read up to in a conversation, on this PC.
    pub(crate) fn read_upto(&self, key: &str, channel_id: ChannelId) -> Option<MessageId> {
        self.config.lock().last_read.get(key)?.get(&channel_id).copied()
    }

    /// A channel just got unread messages: if this PC has no read mark for it yet, everything
    /// before `id` counts as read (so the unread ones still show after a restart, instead of
    /// the channel starting out read then).
    pub(crate) fn mark_read_before(&self, key: &str, channel_id: ChannelId, id: MessageId) {
        let mut cfg = self.config.lock();
        let entry = cfg.last_read.entry(key.to_string()).or_default();
        if !entry.contains_key(&channel_id) {
            entry.insert(channel_id, id - 1);
            self.read_unsaved.store(true, Ordering::Relaxed);
        }
    }

    /// A sound file: built in, already here, or fetched from its server.
    pub(crate) async fn sound_file(self: &Arc<Self>, server: &str, id: &str) -> Result<Arc<Vec<u8>>> {
        // (One look at the cache: the lock is held to the end of an `if let`.)
        let here = self.sounds.lock().file(server, id);
        if let Some(f) = here {
            return Ok(f);
        }
        let conn = self
            .servers
            .lock()
            .get(server)
            .and_then(|h| h.connection())
            .ok_or_else(|| anyhow!("not connected to that sound's server"))?;
        let (_, bytes) = net::file_get(&conn, id).await?;
        if pyr_proto::sound::packets(&bytes).is_none() {
            return Err(anyhow!("not a Pyr sound"));
        }
        let file = Arc::new(bytes);
        self.sounds.lock().keep(server, id, file.clone());
        if !server.is_empty() {
            self.sounds_on.lock().insert((server.to_string(), id.to_string()));
        }
        Ok(file)
    }

    /// A sound's samples, to play it (fetching it first if need be).
    pub(crate) async fn sound_pcm(self: &Arc<Self>, server: &str, id: &str) -> Result<soundboard::Pcm> {
        let played = self.sounds.lock().played(server, id);
        if let Some(p) = played {
            return Ok(p);
        }
        let file = self.sound_file(server, id).await?;
        let pcm = Arc::new(tokio::task::spawn_blocking(move || soundboard::decode(&file)).await??);
        self.sounds.lock().play(server, id, pcm.clone());
        Ok(pcm)
    }

    /// Someone in a voice channel on server `key` played a sound: play it if that's our call
    /// (and they're not someone whose sounds we've muted), and show who played what.
    pub(crate) fn sound_played(self: &Arc<Self>, key: &str, session: SessionId, channel_id: ChannelId, sound: String, name: String, emoji: String, volume: f32) {
        let ours = self.call.lock().as_ref().is_some_and(|c| c.server_key == key && c.channel_id == channel_id);
        if !ours {
            return;
        }
        let (muted, gain) = {
            let mut st = self.state.write();
            let uid = st.server(key).and_then(|s| s.voice.get(&session)).map(|p| p.user_id.clone()).unwrap_or_default();
            let muted = st.settings.soundboard_muted.contains(&uid);
            let volume = volume.clamp(0.0, 1.0);
            let gain = volume * st.settings.soundboard_gain();
            if let Some(cv) = st.call.as_mut() {
                let now = std::time::Instant::now();
                cv.sounds.retain(|s| now.duration_since(s.at) < std::time::Duration::from_secs(4));
                cv.sounds.push(state::SoundShown { session, name, emoji, at: now });
            }
            (muted, gain)
        };
        (self.repaint)();
        let volume = volume.clamp(0.0, 1.0);
        if muted || gain <= 0.0 {
            return;
        }
        let (server, id) = match sound.strip_prefix(pyr_proto::sound::BUILTIN_PREFIX) {
            Some(b) => (String::new(), b.to_string()),
            None => (key.to_string(), sound),
        };
        let shared = self.clone();
        self.rt.spawn(async move {
            match shared.sound_pcm(&server, &id).await {
                Ok(pcm) => {
                    // (As loud as the soundboard is by now, and as it's turned while this plays:
                    // see `set_soundboard_volume`.)
                    let gain = volume * shared.state.read_recursive().settings.soundboard_gain();
                    {
                        let mut on = shared.board_playing.lock();
                        on.retain(|(p, _)| p.strong_count() > 0);
                        on.retain(|(p, _)| !std::sync::Weak::ptr_eq(p, &Arc::downgrade(&pcm)));
                        on.push((Arc::downgrade(&pcm), volume));
                        let extra = on.len().saturating_sub(16);
                        on.drain(..extra);
                    }
                    if let Some(a) = shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()) {
                        a.mixer.lock().play_effect(pcm, gain, session);
                    }
                }
                Err(e) => debug!("couldn't play a soundboard sound ({id}): {e:#}"),
            }
        });
    }

    /// Plays the ringtone or the ringback, if ringing is on (whatever the other sounds are).
    pub fn play_ring(&self, sound: sfx::Sound) {
        let Some(sfx) = &self.sfx else { return };
        let (on, ember, device, volume) = {
            let st = self.state.read_recursive();
            // (Do Not Disturb: calls coming in don't ring; my own call's ringback still plays.)
            let quiet = st.settings.dnd && sound == sfx::Sound::Ring;
            (st.settings.ring && !quiet, st.settings.ember_sounds(), st.settings.output_device.clone(), st.settings.sound_volume)
        };
        if on {
            sfx.play(sound, ember, device, volume);
        }
    }

    /// The ringtone for the call coming in (the caller's own, or the one for everyone), once.
    /// Returns how long to wait before it plays again: a ringtone longer than the usual ring
    /// plays out first.
    pub(crate) fn play_ringtone(self: &Arc<Self>) -> std::time::Duration {
        let tone = {
            let st = self.state.read_recursive();
            ring::ringtone_for(&st, st.incoming_calls.first().map(|c| c.from.as_str()))
        };
        if !tone.is_pyr_ring() {
            let t = tone;
            match ring::clip(self, &t) {
                Some(pcm) => {
                    let secs = pcm.len() as f32 / 96_000.0;
                    self.play_ring_clip(pcm, t.sound.as_ref().map(|s| s.volume).unwrap_or(1.0));
                    return ring::RING_EVERY.max(std::time::Duration::from_secs_f32(secs + 1.0));
                }
                // Not ready yet (a server's sound, or a file): Pyr's ring this time.
                None => ring::warm(self, &t),
            }
        }
        self.play_ring(sfx::Sound::Ring);
        ring::RING_EVERY
    }

    /// A ringtone's sound, if calls ring (and not in Do Not Disturb).
    fn play_ring_clip(&self, pcm: Arc<Vec<f32>>, gain: f32) {
        let Some(sfx) = &self.sfx else { return };
        let (on, device, volume) = {
            let st = self.state.read_recursive();
            (st.settings.ring && !st.settings.dnd, st.settings.output_device.clone(), st.settings.sound_volume)
        };
        if on {
            sfx.play_ring_clip(pcm, device, volume * gain.clamp(0.0, 1.0));
        }
    }

    /// Plays a notification sound, if they're on (not a message's, in Do Not Disturb).
    pub fn play(&self, sound: sfx::Sound) {
        let Some(sfx) = &self.sfx else { return };
        let (on, ember, device, volume) = {
            let st = self.state.read_recursive();
            let quiet = st.settings.dnd && sound == sfx::Sound::Message;
            (st.settings.sounds && !quiet, st.settings.ember_sounds(), st.settings.output_device.clone(), st.settings.sound_volume)
        };
        if on {
            sfx.play(sound, ember, device, volume);
        }
    }

    /// A message pings me: heard and shown, now or once those who have a say in it have had it.
    pub(crate) fn pinged(&self, p: serde_json::Value, note: notes::Note) {
        if !self.ping_to.lock().as_ref().is_some_and(|to| to(p, note.clone())) {
            self.rings(note);
        }
    }

    /// Something's there for me: its sound, and with Pyr's window behind another, minimized or by the clock a notice on the desktop. (That's neither in Do Not Disturb nor
    /// in streamer mode; and while I share my screen it says who and where alone, as others are looking.)
    pub fn rings(&self, note: notes::Note) {
        self.play(sfx::Sound::Message);
        let (shows, says) = {
            let st = self.state.read_recursive();
            let s = &st.settings;
            (s.notices && !s.dnd && !s.streamer_mode, s.notices_say && !st.call.as_ref().is_some_and(|c| c.screen_on))
        };
        if !shows || self.window_in_front() {
            return;
        }
        if let Some(to) = self.note_to.lock().as_ref() {
            to(if says { note } else { note.without_words() });
        }
    }

    /// Has the settings saved as they are (they're held as this is asked: it doesn't wait for the disk).
    pub fn save_config_locked(&self, cfg: &Config) {
        self.saver.save(cfg);
    }

    /// Mute and deafen as they are now (in `voice_prefs`): saved, so a restart (an update,
    /// say) brings you back the same way, and put into effect in the call.
    pub(crate) fn apply_voice_prefs(&self) {
        let (muted, deafened) = *self.voice_prefs.lock();
        {
            let mut cfg = self.config.lock();
            let now = Some(config::SelfVoice { muted, deafened });
            if cfg.self_voice != now {
                cfg.self_voice = now;
                self.save_config_locked(&cfg);
            }
        }
        if let Some(c) = self.call.lock().as_mut() {
            c.set_mute(muted, deafened);
        }
        if let Some(cv) = self.state.write().call.as_mut() {
            cv.muted = muted || deafened;
            cv.deafened = deafened;
        }
        (self.repaint)();
    }

    pub fn audio_io(&self) -> (AudioInput, AudioOutput) {
        let settings = self.state.read_recursive().settings.clone();
        match &self.audio_factory {
            Some(f) => f(&settings),
            None => call::default_audio_io(&settings),
        }
    }

    pub fn forward_call_event(&self, key: &str, ev: CallEvent) {
        if let Some((k, tx)) = self.call_events.lock().as_ref() {
            if k == key {
                let _ = tx.send(ev);
            }
        }
    }

    pub fn server_disconnected(&self, key: &str) {
        // (What the casino there showed me, and my bets: it may be another server that comes back.)
        if let Some(s) = self.state.write().server_mut(key) {
            s.poker.line_went();
        }
        self.forward_call_event(key, CallEvent::Disconnected);
    }

    /// The server connection dropped during a call: end it here quietly and remember it, so
    /// it's rejoined when the server is back (see `resume_voice`).
    pub fn call_lost(&self) {
        qos::set_video(false);
        let call = self.call.lock().take();
        if let Some(c) = call {
            c.shutdown(false);
            self.video.clear();
            let screen = self.screen_source.lock().clone();
            let mut st = self.state.write();
            if let Some(cv) = st.call.take() {
                st.voice_rejoin = Some(state::VoiceRejoin {
                    server_key: cv.server_key,
                    channel_id: cv.channel_id,
                    camera: cv.camera_on,
                    screen: screen.filter(|_| cv.screen_on),
                    since: std::time::Instant::now(),
                });
            }
        }
        *self.call_events.lock() = None;
        (self.repaint)();
    }

    /// Tear down the call without telling the server (it already knows, or is gone).
    pub fn end_call_local(&self, reason: &str) {
        whiteboard::clear(self);
        let call = self.call.lock().take();
        if let Some(c) = call {
            c.shutdown(false);
            self.video.clear();
            let mut st = self.state.write();
            st.call = None;
            st.resume_offer = None;
            st.toast(reason.to_string(), false);
        }
        *self.call_events.lock() = None;
        (self.repaint)();
    }

    /// Copy live call info (speaking, stats, E2EE status) into the UI state.
    pub fn refresh_call_view(self: &Arc<Self>) {
        let noise = self.mind_the_ear();
        let snapshot = {
            let guard = self.call.lock();
            let Some(c) = guard.as_ref() else { return };
            let (speaking, transmitting, mic_db, jitter, audio_err) = match &c.audio {
                Some(a) => {
                    let st = a.status.lock().clone();
                    let mix = a.mixer.lock().stats();
                    (
                        st.speaking,
                        a.controls.transmitting.load(Ordering::Relaxed),
                        a.controls.mic_level_db(),
                        Some(mix),
                        st.input_error.or(st.output_error),
                    )
                }
                None => (Vec::new(), false, -100.0, None, Some("audio not running".into())),
            };
            (
                c.session,
                speaking,
                transmitting,
                mic_db,
                jitter,
                audio_err,
                c.call_code(),
                c.e2ee_ready(),
                c.watching(),
                c.video_on(track::CAMERA),
                c.video_on(track::SCREEN),
                (c.stream_audio_on(), c.stream_muted),
                c.conn_rtt(),
                c.sending(),
            )
        };
        let (session, speaking, transmitting, mic_db, jitter, audio_err, code, ready, watching, cam, scr, (scr_audio, scr_muted), rtt, sending) = snapshot;
        let now = std::time::Instant::now();
        let video_bytes = self.call_counters.video_bytes.load(Ordering::Relaxed);
        let kbps = {
            let mut l = self.last_video_bytes.lock();
            let dt = now.duration_since(l.0).as_secs_f64();
            if dt >= 1.0 {
                let k = ((video_bytes.saturating_sub(l.1)) as f64 * 8.0 / 1000.0 / dt) as u32;
                *l = (now, video_bytes);
                Some(k)
            } else {
                None
            }
        };
        // (0.16.24) The window's told only when something it shows is another than it was: this is
        // asked eight times a second all through a call, and each time had the whole window laid out
        // twice. (The numbers, a ping among them, it looks at by itself a few times a second.)
        let mut news = false;
        let mut st = self.state.write();
        st.mic_level_db = mic_db;
        news |= std::mem::replace(&mut st.noise, noise) != noise;
        if let Some(cv) = st.call.as_mut() {
            fn put<T: PartialEq>(to: &mut T, now: T, news: &mut bool) {
                if *to != now {
                    *to = now;
                    *news = true;
                }
            }
            let mut sp: std::collections::HashSet<SessionId> = speaking.into_iter().collect();
            if transmitting && mic_db > SPEAKING_DB {
                sp.insert(session);
            }
            put(&mut cv.speaking, sp, &mut news);
            put(&mut cv.transmitting, transmitting, &mut news);
            put(&mut cv.call_code, code, &mut news);
            put(&mut cv.e2ee_ready, ready, &mut news);
            put(&mut cv.watching, watching, &mut news);
            put(&mut cv.camera_on, cam, &mut news);
            put(&mut cv.screen_on, scr, &mut news);
            qos::set_video(cam || scr);
            put(&mut cv.stream_audio_on, scr_audio, &mut news);
            put(&mut cv.stream_muted, scr_muted, &mut news);
            // A microphone or speaker problem: on the call screen at once, and said (once) if
            // it lasts.
            let trouble = audio_err.as_deref().filter(|e| *e != "audio not running");
            if let Some(e) = audio_trouble_to_say(&mut self.audio_trouble.lock(), now, trouble) {
                errors::report(format!("Sound problem in the call: {e}"));
            }
            put(&mut cv.audio_error, audio_err, &mut news);
            cv.stats.rtt_ms = rtt;
            cv.stats.audio_sent = self.call_counters.audio_sent.load(Ordering::Relaxed);
            cv.stats.undecryptable = self.call_counters.undecryptable.load(Ordering::Relaxed);
            cv.stats.video_frames_sent = self.call_counters.video_sent.load(Ordering::Relaxed);
            cv.stats.video_frames_received = self.call_counters.video_received.load(Ordering::Relaxed);
            if let Some(k) = kbps {
                cv.stats.video_send_kbps = k;
            }
            put(&mut cv.stats.sending, sending, &mut news);
            if let Some(j) = jitter {
                cv.stats.audio_received = j.received;
                cv.stats.audio_lost = j.lost;
                cv.stats.audio_concealed = j.concealed;
                cv.stats.audio_fec_recovered = j.fec_recovered;
                cv.stats.jitter_ms = j.jitter_ms;
                cv.stats.buffer_ms = j.target_ms;
            }
        }
        drop(st);
        if news {
            (self.repaint)();
        }
    }
}

/// My voice going out louder than this is me speaking (the ring round me, the icon by the clock).
const SPEAKING_DB: f32 = -55.0;

pub struct EngineOptions {
    /// Use a separate identity/config (lets you run two copies on one PC).
    pub profile: Option<String>,
    /// Override the config directory entirely.
    pub config_dir: Option<PathBuf>,
    /// Something the window shows has changed.
    pub repaint: Arc<dyn Fn() + Send + Sync>,
    /// A video in a call has its next frame, as big as the last: all that's new is a picture, so
    /// nothing has to be laid out for it (0.16.24; `None`: `repaint` is told).
    pub next_frame: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Audio I/O factory for tests/bots; `None` uses the sound card.
    pub audio: Option<AudioIoFactory>,
    /// Watch the global push-to-talk key.
    pub push_to_talk: bool,
    /// A bot ([`BOTS_FEATURE`], like the Claude connector's Claude): it joins with bot invites
    /// only, makes no sounds and is never idle.
    pub bot: bool,
}

impl Default for EngineOptions {
    fn default() -> Self {
        EngineOptions { profile: None, config_dir: None, repaint: Arc::new(|| {}), next_frame: None, audio: None, push_to_talk: true, bot: false }
    }
}

/// Where the Claude connector (`pyr-mcp`) keeps Claude's own identity and settings when it
/// runs Claude as a bot: next to Pyr's.
pub fn claude_dir(config_dir: &std::path::Path) -> PathBuf {
    config_dir.join("claude")
}

/// Bot invites waiting for the Claude connector: Pyr drops them here (Server Settings → Bots
/// → Add Claude) and the connector joins with them, and removes them.
pub fn claude_inbox(config_dir: &std::path::Path) -> PathBuf {
    claude_dir(config_dir).join("join")
}

/// Claude's member id, written by the connector in [`claude_dir`] (a public id: Pyr never
/// reads the connector's identity itself).
pub const CLAUDE_MEMBER_ID: &str = "member-id";

/// What came on a server's props since it was last asked ([`Engine::take_prop_news`]).
#[derive(Default)]
pub struct PropNews {
    /// Props I just opened (their message goes in their channel).
    pub opened: Vec<pyr_poker::props::PropView>,
    /// What happened to me on props: the prop, what to say, chips in or out.
    pub notes: Vec<(u64, String, i64)>,
    /// What the server said no to (Pyr has said it already).
    pub refused: Vec<String>,
}

pub struct Engine {
    pub shared: Arc<Shared>,
    _rt: Option<tokio::runtime::Runtime>,
    _ptt: Option<hotkey::PttWatcher>,
    /// Keys that play soundboard sounds.
    _keys: Option<hotkey::ComboWatcher>,
    /// The shortcuts that work anywhere through Hyprland (0.16.23; None elsewhere).
    #[cfg(target_os = "linux")]
    _there: Option<hotkey::anywhere::Shortcuts>,
    /// See [`Engine::hush_games`].
    games_hushed: AtomicBool,
}

impl Engine {
    pub fn start(opts: EngineOptions) -> Result<Engine> {
        let config_dir = opts.config_dir.clone().unwrap_or_else(|| config::config_dir(opts.profile.as_deref()));
        std::fs::create_dir_all(&config_dir)?;
        let identity = config::load_or_create_identity(&config_dir)?;
        let sealed_book = sealed::Book::new(&identity);
        let mut cfg = config::load_config(&config_dir);
        if cfg.display_name.is_empty() {
            cfg.display_name = std::env::var("USERNAME")
                .or_else(|_| std::env::var("USER"))
                .ok()
                .and_then(|n| clean_name(&n, 32))
                .unwrap_or_else(|| "Friend".into());
        }
        let (rt, handle) = match tokio::runtime::Handle::try_current() {
            Ok(h) => (None, h),
            Err(_) => {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .thread_name("pyr-net")
                    .enable_all()
                    .build()?;
                let h = rt.handle().clone();
                (Some(rt), h)
            }
        };
        let my_uid = identity.user_id();
        let state = AppState {
            safety_code: crypto::safety_code(&my_uid),
            my_idle: false,
            my_away: false,
            my_afk: false,
            my_uid,
            voice_rejoin: None,
            resume_offer: None,
            my_name: cfg.display_name.clone(),
            servers: cfg
                .servers
                .iter()
                .map(|e| ServerView::new(e.key.clone(), e.name.clone(), format!("{}:{}", e.host, e.port)))
                .collect(),
            call: None,
            noise: None,
            toasts: Vec::new(),
            bug_send: Default::default(),
            bug_sends_done: 0,
            backups: HashMap::new(),
            bugs: HashMap::new(),
            plugin_send: Default::default(),
            plugin_sends_done: 0,
            plugin_sent: None,
            submissions: HashMap::new(),
            submission_files: HashMap::new(),
            my_submissions: None,
            my_last_submissions: None,
            devices: DeviceLists::default(),
            settings: cfg.settings.clone(),
            user_volumes: cfg.user_volumes.clone(),
            stream_volumes: cfg.stream_volumes.clone(),
            mic_level_db: -100.0,
            mic_test: false,
            muted_servers: cfg.muted_servers.clone(),
            shown: cfg.shown.clone(),
            my_custom: cfg.custom_status.clone().filter(|c| c.stands(pyr_proto::now_ms())),
            my_custom_at: cfg.custom_status_at,
            blocked: cfg.blocked.clone(),
            verified: cfg.verified.clone(),
            vouched: HashMap::new(),
            sure_of_me: HashMap::new(),
            handshakes: Vec::new(),
            muted_channels: cfg.muted_channels.iter().flat_map(|(k, cs)| cs.iter().map(move |c| (k.clone(), *c))).collect(),
            incoming_calls: Vec::new(),
            outgoing_call: None,
            missed_calls: 0,
            last_missed_from: String::new(),
        };
        // Tests (which bring their own audio) and bots (which have none) stay quiet.
        let sfx = if opts.audio.is_none() && !opts.bot { Some(sfx::Sfx::start()) } else { None };
        let ptt_down = Arc::new(AtomicBool::new(false));
        let ptt_key = cfg.settings.ptt_key.clone();
        qos::set_enabled(cfg.settings.voice_priority);
        if cfg.settings.noise_suppression == config::NoiseSuppression::Isolation {
            // Unpacked in the background now, so joining voice doesn't wait for it.
            audio::dfn::preload();
        }
        let entries = cfg.servers.clone();
        let voice_prefs = cfg.self_voice.map(|v| (v.muted, v.deafened)).unwrap_or_default();
        let keeper = files::Keeper::new(if cfg!(windows) { std::env::temp_dir() } else { config_dir.clone() });
        let shared = Arc::new(Shared {
            bot: opts.bot,
            claude_seen: Mutex::new((None, None, 0)),
            state: RwLock::new(state),
            video: Arc::new(VideoStore::new(opts.repaint.clone(), opts.next_frame.clone().unwrap_or_else(|| opts.repaint.clone()))),
            films: Arc::new(VideoStore::new(opts.repaint.clone(), opts.next_frame.clone().unwrap_or_else(|| opts.repaint.clone()))),
            repaint: opts.repaint.clone(),
            identity,
            saver: config::Saver::new(config_dir.clone()),
            config_dir,
            config: Mutex::new(cfg),
            servers: Mutex::new(HashMap::new()),
            call: Mutex::new(None),
            call_events: Mutex::new(None),
            call_counters: CallCounters::default(),
            endpoints: std::sync::Mutex::new(net::Endpoints::default()),
            rt: handle,
            active_view: Mutex::new(None),
            opened_dm: Mutex::new(None),
            screen_source: Mutex::new(None),
            voice_prefs: Mutex::new(voice_prefs),
            ptt_down: ptt_down.clone(),
            played: Arc::default(),
            audio_factory: opts.audio,
            mic_test: Mutex::new(None),
            screen_preview: Mutex::new(None),
            last_video_bytes: Mutex::new((std::time::Instant::now(), 0)),
            files: Mutex::new(files::FileCache::new(keeper.clone())),
            keeper,
            sfx,
            songs: Default::default(),
            window_focused: AtomicBool::new(true),
            reading_older: AtomicBool::new(false),
            newer_pyr: Mutex::new((None, None)),
            typing: AtomicBool::new(false),
            typing_aside: AtomicU64::new(0),
            focus_probe: Mutex::new(None),
            video_gen: [AtomicU64::new(0), AtomicU64::new(0)],
            video_rates: Arc::default(),
            afk: Default::default(),
            last_press: Default::default(),
            ear: Mutex::default(),
            ink: Arc::default(),
            ping_to: Default::default(),
            note_to: Default::default(),
            play: Default::default(),
            boards: Default::default(),
            pen: Mutex::default(),
            next_line: Default::default(),
            read_unsaved: AtomicBool::new(false),
            sounds: Mutex::new(soundboard::Cache::default()),
            sounds_on: Mutex::new(Default::default()),
            board_playing: Mutex::new(Vec::new()),
            ringer: AtomicBool::new(false),
            ring_files: Mutex::new(HashMap::new()),
            auto_reports: Mutex::new(Vec::new()),
            audio_trouble: Mutex::new(None),
            call_group: Mutex::new(None),
            last_activity_ms: std::sync::atomic::AtomicI64::new(pyr_proto::now_ms()),
            last_input_ms: std::sync::atomic::AtomicI64::new(0),
            pretend_input_ms: std::sync::atomic::AtomicI64::new(0),
            idle_thread: Mutex::new(None),
            verify: Mutex::new(verify::Book::default()),
            sealed: Mutex::new(sealed_book),
            leaving: Mutex::new(HashMap::new()),
            changing: Mutex::new(HashMap::new()),
            in_turn: Default::default(),
        });
        // (A bot isn't at a keyboard: it's never idle.)
        if !opts.bot {
            idle::start(&shared);
        }
        // Read marks for channels are saved a few at a time (reading a busy channel moves them
        // with every message), so what you've read stays read after a restart or a crash.
        {
            let weak = Arc::downgrade(&shared);
            shared.rt.spawn(async move {
                let mut tick = tokio::time::interval(READ_MARKS_SAVED_EVERY);
                loop {
                    tick.tick().await;
                    let Some(shared) = weak.upgrade() else { break };
                    if shared.read_unsaved.swap(false, Ordering::Relaxed) {
                        let cfg = shared.config.lock();
                        shared.save_config_locked(&cfg);
                    }
                }
            });
        }
        for e in entries {
            server::spawn(shared.clone(), e.clone());
        }
        let ptt = if opts.push_to_talk {
            let on = shared.state.read_recursive().settings.input_mode == config::InputMode::PushToTalk;
            Some(hotkey::PttWatcher::start(ptt_key, on, ptt_down, Some(shared.rt.clone()), opts.profile.as_deref(), opts.repaint.clone()))
        } else {
            None
        };
        let s2 = shared.clone();
        let typing: Arc<dyn Fn() -> bool + Send + Sync> = Arc::new(move || s2.typing_now());
        let keys = if opts.push_to_talk {
            let combos = anywhere_combos(&shared.state.read_recursive().settings);
            let s2 = shared.clone();
            Some(hotkey::ComboWatcher::start(&combos, Arc::new(move |i| anywhere_key(&s2, i, hotkey::HeardBy::Keys)), opts.repaint.clone(), typing.clone()))
        } else {
            None
        };
        // (0.16.23) The same on Hyprland, passed on by it whatever program they're pressed in.
        #[cfg(target_os = "linux")]
        let there = keys.as_ref().and_then(|k| {
            let (s2, recording) = (shared.clone(), k.recording());
            let fire = move |i| {
                if !recording.now() {
                    anywhere_key(&s2, i, hotkey::HeardBy::Desktop);
                }
            };
            let ears = hotkey::anywhere::Ears { fire: Arc::new(fire), typing, on_change: opts.repaint.clone() };
            let there = hotkey::anywhere::Shortcuts::new(opts.profile.as_deref(), ears)?;
            *shared.afk.held.lock() = Some(there.held());
            there.set(anywhere_there(&shared.state.read_recursive().settings));
            Some(there)
        });
        // Bugs report themselves: crashes in any thread, and errors as they're shown.
        bugs::register(&shared);
        bugs::watch_errors(shared.clone());
        let engine = Engine {
            shared,
            _rt: rt,
            _ptt: ptt,
            _keys: keys,
            #[cfg(target_os = "linux")]
            _there: there,
            games_hushed: AtomicBool::new(false),
        };
        Ok(engine)
    }

    /// What went wrong the last time Pyr was open (a crash, or a freeze it never came out
    /// of), reported by itself (see `bugs::auto_report`). The app calls it once it's up.
    pub fn report_last_run_trouble(&self) {
        let log = std::fs::read_to_string(self.shared.config_dir.join("pyr.previous.log")).unwrap_or_default();
        if let Some((what, detail)) = bugs::last_run_trouble(&log) {
            bugs::auto_report(&self.shared, what, &format!("The last time Pyr was open: {detail}"));
        }
    }

    /// The shared state, for the UI to draw a frame from. Hold it only while drawing: engine
    /// methods called meanwhile read it again (never write it), which is why the engine's own
    /// reads are `read_recursive` — a plain read waits behind a waiting writer, and a thread
    /// that already holds a read would then wait for itself (Pyr froze that way when a voice
    /// chime played while voice state was being updated).
    pub fn state(&self) -> RwLockReadGuard<'_, AppState> {
        self.shared.state.read()
    }

    pub fn video_frame(&self, key: VideoKey) -> Option<SharedFrame> {
        if key.track == clip::TRACK { self.shared.films.get(key) } else { self.shared.video.get(key) }
    }

    /// The current call's packet and frame counts (for tests and diagnostics).
    pub fn call_counters(&self) -> &CallCounters {
        &self.shared.call_counters
    }

    fn toast(&self, text: impl Into<String>, error: bool) {
        self.shared.state.write().toast(text, error);
        (self.shared.repaint)();
    }

    fn refused(&self, text: impl Into<String>) {
        self.shared.state.write().refused(text);
        (self.shared.repaint)();
    }

    fn handle(&self, key: &str) -> Option<ServerHandle> {
        self.shared.servers.lock().get(key).cloned()
    }

    /// Send a request; show its error (if any) as a toast. `then` runs on success.
    fn request_then(&self, key: &str, req: Request, then: impl FnOnce(&Arc<Shared>, Event) + Send + 'static) {
        let Some(h) = self.handle(key) else { return };
        let shared = self.shared.clone();
        // Queued now (not in the task), so requests go in the order they're made: adding
        // someone to a group and then ringing them, say.
        let reply = h.request(req);
        self.shared.rt.spawn(async move {
            match reply.await {
                Ok(Event::Error { message, .. }) => {
                    shared.state.write().refused(message);
                    (shared.repaint)();
                }
                Ok(ev) => then(&shared, ev),
                Err(_) => {}
            }
        });
    }

    fn request(&self, key: &str, req: Request) {
        self.request_then(key, req, |_, _| {});
    }

    /// Changes a server's poker state later, off this thread: these are called while the
    /// app draws, holding the state to read (writing here would wait on itself).
    fn poker_later(&self, key: &str, f: impl FnOnce(&mut poker::PokerState) + Send + 'static) {
        let shared = self.shared.clone();
        let k = key.to_string();
        self.shared.rt.spawn(async move {
            if let Some(s) = shared.state.write().server_mut(&k) {
                f(&mut s.poker);
            }
            (shared.repaint)();
        });
    }

    /// Shows what's held back at poker tables and now due (an all-in's next street, say).
    pub fn poker_pump(&self, key: &str) {
        self.poker_later(key, |p| p.pump(std::time::Instant::now()));
    }

    /// The poker celebrations shown (experience, achievements, level-ups): forgotten.
    pub fn take_poker_gains(&self, key: &str, told: u64) {
        self.poker_later(key, move |p| p.gains.take(told));
    }

    /// The poker news shown (gifts, prize boxes won): forgotten.
    /// The casino's chat: say something; the lines kept (asked once); a line taken down; and
    /// what's come in looked at.
    pub fn casino_chat(&self, key: &str, text: &str) {
        self.chat_request(key, pyr_poker::net::ToServer::CasinoChat { text: text.to_string() });
    }

    pub fn casino_chat_log(&self, key: &str) {
        self.poker_later(key, |p| p.chat_loaded = true);
        self.chat_request(key, pyr_poker::net::ToServer::CasinoChatLog);
    }

    pub fn casino_chat_delete(&self, key: &str, id: u64) {
        self.chat_request(key, pyr_poker::net::ToServer::CasinoChatDelete { id });
    }

    /// (A no from the chat, too fast or a line gone, is a refusal: never reported as a bug.)
    fn chat_request(&self, key: &str, msg: pyr_poker::net::ToServer) {
        let k = key.to_string();
        self.request_then(key, Request::Poker { msg }, move |shared, ev| {
            if let Event::Poker { msg } = ev {
                if let Some(s) = shared.state.write().server_mut(&k) {
                    s.poker.apply(msg, std::time::Instant::now());
                }
                (shared.repaint)();
            }
        });
    }

    pub fn casino_chat_seen(&self, key: &str) {
        self.poker_later(key, |p| p.chat_unread = 0);
    }

    pub fn take_poker_notices(&self, key: &str, told: u64) {
        self.poker_later(key, move |p| p.notices.take(told));
    }

    /// The control room's "done" lines said (shown as toasts): forgotten.
    pub fn take_cms_done(&self, key: &str) {
        self.poker_later(key, |p| p.cms.done.clear());
    }

    /// Somebody of the casino's own, added to its cast from the control room (`who.key`: nobody's yet) or changed there (0.18.1). A new picture of theirs goes up first. What came of it is in
    /// `ServerView::poker`'s `cms.own`, under the number this gives. (Two may be on their way at once: one's picture takes longer than the other's.)
    pub fn cast_own(&self, key: &str, mut who: pyr_poker::roster::Own, picture: Option<Vec<u8>>) -> u64 {
        use pyr_poker::net::{CmsReq, ToServer};
        static ASKED: AtomicU64 = AtomicU64::new(0);
        let n = ASKED.fetch_add(1, Ordering::Relaxed) + 1;
        let shared = self.shared.clone();
        let key = key.to_string();
        self.shared.rt.clone().spawn(async move {
            let asked = async {
                let h = shared.servers.lock().get(&key).cloned();
                let Some((h, conn)) = h.and_then(|h| h.connection().map(|c| (h.clone(), c))) else { return Err("Not connected to that server right now.".to_string()) };
                if let Some(bytes) = picture {
                    who.pic = net::file_put(&conn, FileKind::Character, "character.jpg", "image/jpeg", &bytes).await.map_err(|e| format!("Their picture didn't go up: {e:#}"))?;
                    shared.files.lock().insert(who.pic.clone(), Arc::new(bytes));
                }
                match h.request(Request::Poker { msg: ToServer::Cms { req: CmsReq::Own { who } } }).await {
                    Ok(Event::Error { message, .. }) => Err(message),
                    Ok(Event::Poker { msg }) => Ok(Some(msg)),
                    Ok(_) => Ok(None),
                    Err(e) => Err(format!("{e:#}")),
                }
            };
            let heard = asked.await;
            if let Some(s) = shared.state.write().server_mut(&key) {
                if let Ok(Some(msg)) = &heard {
                    s.poker.apply(msg.clone(), std::time::Instant::now());
                }
                s.poker.cms.own.push((n, heard.map(|_| ())));
            }
            (shared.repaint)();
        });
        n
    }

    /// What came of that has been taken in.
    pub fn take_cast_own(&self, key: &str, n: u64) {
        self.poker_later(key, move |p| p.cms.own.retain(|(of, _)| *of != n));
    }

    /// A file from a server that didn't come is asked for anew the next time it's wanted.
    pub fn file_again(&self, id: &str) {
        self.shared.files.lock().forgets_failed(id);
    }

    /// The hand history window closed: its hand forgotten.
    pub fn clear_poker_history(&self, key: &str) {
        self.poker_later(key, |p| p.history = None);
    }

    /// Pyr Casino: opened (its state comes, and big wins while it's open) or closed.
    pub fn casino_open(&self, key: &str, open: bool) {
        use pyr_poker::net::{CasinoReq, ToServer};
        self.poker(key, ToServer::Casino { req: if open { CasinoReq::Open } else { CasinoReq::Close } });
        if open {
            self.game_master_cert(key);
        }
    }

    /// Game Masters (0.13.0 servers): at home, my certificate fetched (or forgotten, when I'm
    /// not one any more); anywhere else, the one I have shown.
    fn game_master_cert(&self, key: &str) {
        use pyr_poker::net::{HOME_SERVER, ToApp, ToServer};
        let v13 = self.shared.state.read_recursive().server(key).is_some_and(|s| s.has(pyr_proto::control::CASINO_013_FEATURE));
        if !v13 || HOME_SERVER.is_empty() {
            return;
        }
        if key == HOME_SERVER {
            self.request_then_or(key, Request::Poker { msg: ToServer::GmCertAsk }, |shared, r| {
                if let Ok(Event::Poker { msg: ToApp::GmCert { signed } }) = r {
                    let mut cfg = shared.config.lock();
                    if cfg.gm_cert != signed {
                        cfg.gm_cert = signed;
                        shared.save_config_locked(&cfg);
                    }
                }
            });
        } else if let Some(signed) = self.shared.config.lock().gm_cert.clone() {
            // (One run out, or not taken: nothing to say about it here.)
            let k = key.to_string();
            self.request_then_or(key, Request::Poker { msg: ToServer::GmProof { signed } }, move |shared, r| {
                if let Ok(Event::Poker { msg }) = r {
                    if let Some(s) = shared.state.write().server_mut(&k) {
                        s.poker.apply(msg, std::time::Instant::now());
                    }
                    (shared.repaint)();
                }
            });
        }
    }

    /// A game's statistics (by its statistics key), for its Info panel.
    pub fn casino_stats(&self, key: &str, game: &str) {
        use pyr_poker::net::{CasinoReq, ToServer};
        self.poker(key, ToServer::Casino { req: CasinoReq::Stats { key: game.to_string() } });
    }

    /// A casino round: `commit` is the house's fingerprint I was shown; this Pyr adds a seed of
    /// its own (fresh from the system) to the bet.
    pub fn casino_play(&self, key: &str, commit: [u8; 32], bet: pyr_poker::casino::Bet) {
        use pyr_poker::net::{CasinoReq, ToServer};
        let mut seed = [0u8; 32];
        let _ = getrandom::getrandom(&mut seed);
        self.poker_later(key, |p| p.casino.busy = true);
        self.poker(key, ToServer::Casino { req: CasinoReq::Play { commit, seed, bet } });
    }

    /// A slot round played from my own seed for the slot (`casino_seed`): the seed sent is made
    /// from it, the slot and the round's number (`casino::client_seed`), so the round can be
    /// played again from my seed, the house's and the number alone.
    pub fn casino_play_seeded(&self, key: &str, commit: [u8; 32], nonce: u64, slot: &str, bet: pyr_poker::casino::Bet) {
        use pyr_poker::net::{CasinoReq, ToServer};
        let seed = pyr_poker::casino::client_seed(&self.casino_seed(key, slot), slot, nonce);
        self.poker_later(key, |p| p.casino.busy = true);
        self.poker(key, ToServer::Casino { req: CasinoReq::Play { commit, seed, bet } });
    }

    /// The speakers of one of the new slots, for as long as it's kept.
    pub fn stage_sound(&self) -> stage_sound::StageSound {
        stage_sound::StageSound::new(self.shared.clone())
    }

    /// Which way my round on one of the new slots goes on: that one, by its fingerprint, after so many words of mine.
    pub fn casino_say(&self, key: &str, machine: u8, round: [u8; 32], after: u32, way: u8) {
        use pyr_poker::net::{CasinoReq, ToServer};
        self.poker_later(key, |p| p.casino.busy = true);
        self.poker(key, ToServer::Casino { req: CasinoReq::Say { machine, round, after, way } });
    }

    /// What's become of a round of mine there that isn't waiting any more, as far as I've heard.
    pub fn casino_stands(&self, key: &str, machine: u8, round: [u8; 32]) {
        use pyr_poker::net::{CasinoReq, ToServer};
        self.poker_later(key, |p| p.casino.busy = true);
        self.poker(key, ToServer::Casino { req: CasinoReq::Stands { machine, round } });
    }

    /// My seed for a slot on a server: one made up at random the first time (sixteen letters
    /// and digits), kept till I change it.
    pub fn casino_seed(&self, key: &str, slot: &str) -> String {
        let id = format!("{key} {slot}");
        let mut cfg = self.shared.config.lock();
        if let Some(s) = cfg.casino_seeds.get(&id) {
            return s.clone();
        }
        let s = random_seed_text();
        cfg.casino_seeds.insert(id, s.clone());
        self.shared.save_config_locked(&cfg);
        s
    }

    /// Poker: whether my hands that can't win are mucked at a showdown (kept across restarts).
    pub fn auto_muck(&self) -> bool {
        self.shared.config.lock().poker_auto_muck
    }

    pub fn set_auto_muck(&self, on: bool) {
        let mut cfg = self.shared.config.lock();
        cfg.poker_auto_muck = on;
        self.shared.save_config_locked(&cfg);
    }

    /// Poker: whether my stack is topped up to the table's most after every hand (0.13.22).
    pub fn auto_top_up(&self) -> bool {
        self.shared.config.lock().poker_auto_top_up
    }

    pub fn set_auto_top_up(&self, on: bool) {
        let mut cfg = self.shared.config.lock();
        cfg.poker_auto_top_up = on;
        self.shared.save_config_locked(&cfg);
    }

    /// Changes my seed for a slot (empty: a new one at random).
    pub fn set_casino_seed(&self, key: &str, slot: &str, seed: &str) -> String {
        let seed: String = seed.trim().chars().take(64).collect();
        let seed = if seed.is_empty() { random_seed_text() } else { seed };
        let mut cfg = self.shared.config.lock();
        cfg.casino_seeds.insert(format!("{key} {slot}"), seed.clone());
        self.shared.save_config_locked(&cfg);
        seed
    }

    pub fn casino_blackjack(&self, key: &str, action: pyr_poker::casino::blackjack::Action) {
        use pyr_poker::net::{CasinoReq, ToServer};
        self.poker_later(key, |p| p.casino.busy = true);
        self.poker(key, ToServer::Casino { req: CasinoReq::Blackjack { action } });
    }

    pub fn casino_craps_bets(&self, key: &str, bets: pyr_poker::casino::craps::Bets) {
        use pyr_poker::net::{CasinoReq, ToServer};
        self.poker_later(key, |p| p.casino.busy = true);
        self.poker(key, ToServer::Casino { req: CasinoReq::CrapsBets { bets } });
    }

    pub fn casino_craps_roll(&self, key: &str, commit: [u8; 32]) {
        use pyr_poker::net::{CasinoReq, ToServer};
        let mut seed = [0u8; 32];
        let _ = getrandom::getrandom(&mut seed);
        self.poker_later(key, |p| p.casino.busy = true);
        self.poker(key, ToServer::Casino { req: CasinoReq::CrapsRoll { commit, seed } });
    }

    /// A bet at a blackjack table for `round`, the coming one there (0 sits it out): this Pyr adds a seed of
    /// its own (fresh from the system) to the round's shuffle, and remembers it to check the
    /// round when it's over.
    pub fn bj_bet(&self, key: &str, table: u64, round: poker::Coming, chips: u64) {
        if chips == 0 {
            // (Sat out, there's no seed of mine in it.)
            return self.poker(key, pyr_poker::net::ToServer::BjBet { table, chips, seed: [0; 32] });
        }
        self.table_bets(key, poker::SeedAt::Blackjack, table, round, false, |seed| pyr_poker::net::ToServer::BjBet { table, chips, seed });
    }

    /// I've left one of the casino's tables: it's off the screen, and what the house still says of it stays off it (`PokerState::left_table`).
    pub fn table_left(&self, key: &str, at: poker::SeedAt, table: u64) {
        let click = poker::next_click();
        self.poker_later(key, move |p| p.left_table(at, table, click));
    }

    /// My bets at a craps table for roll `roll`, with this Pyr's own seed (fresh from the system)
    /// for the dice; the seed's remembered, to check the roll by, once the server's taken them.
    pub fn craps_bets(&self, key: &str, table: u64, roll: poker::Coming, bets: pyr_poker::casino::craps::Bets, ready: bool) {
        self.table_bets(key, poker::SeedAt::Craps, table, roll, bets.is_empty(), |seed| pyr_poker::net::ToServer::CrapsBets { table, roll: roll.no, bets, seed, ready });
    }

    /// My bets at a baccarat table for coup `coup` (as `craps_bets`).
    pub fn bac_bets(&self, key: &str, table: u64, coup: poker::Coming, bets: pyr_poker::casino::baccarat::Bets, ready: bool) {
        self.table_bets(key, poker::SeedAt::Baccarat, table, coup, false, |seed| pyr_poker::net::ToServer::BacBets { table, coup: coup.no, bets, seed, ready });
    }

    /// My chips at a roulette table for spin `spin` (as `craps_bets`).
    pub fn rl_bets(&self, key: &str, table: u64, spin: poker::Coming, chips: Vec<pyr_poker::casino::roulette::Chip>, ready: bool) {
        self.table_bets(key, poker::SeedAt::Roulette, table, spin, false, |seed| pyr_poker::net::ToServer::RlBets { table, spin: spin.no, chips, seed, ready });
    }

    /// Sends bets to a table, for `round` there (the coming one as I saw it), with a fresh seed of this Pyr's own. It's noted as it goes, with which bet it is of
    /// all sent, whether there's nothing down with it (`empty`), and what the house says of it when it does (see `poker::MySeeds`).
    fn table_bets(&self, key: &str, at: poker::SeedAt, table: u64, round: poker::Coming, empty: bool, bets: impl FnOnce([u8; 32]) -> pyr_poker::net::ToServer) {
        static SENT: AtomicU64 = AtomicU64::new(1);
        let Some(h) = self.handle(key) else {
            // (Not inline: the app calls this while drawing, holding the state. As `poker`.)
            self.poker_later(key, |p| p.error = Some("Not connected to that server right now.".into()));
            return;
        };
        let mut seed = [0u8; 32];
        let _ = getrandom::getrandom(&mut seed);
        let nth = SENT.fetch_add(1, Ordering::Relaxed);
        let (k, shared) = (key.to_string(), self.shared.clone());
        // (Sent from here, so they go in the order they were made; noted before the answer's looked for.)
        let answer = h.request(Request::Poker { msg: bets(seed) });
        self.shared.rt.spawn(async move {
            if let Some(s) = shared.state.write().server_mut(&k) {
                s.poker.bet_sent(at, table, round, nth, seed, empty);
            }
            let (said, error) = match answer.await {
                Ok(Event::Error { message, .. }) if message == server::LOST => (poker::Said::Unknown, Some(server::LOST.to_string())),
                Ok(Event::Error { message, .. }) => (poker::Said::Refused, Some(if message.contains("that table has closed") { TABLE_CLOSED.into() } else { message })),
                Ok(ev) => {
                    if let Event::Poker { msg } = ev
                        && let Some(s) = shared.state.write().server_mut(&k)
                    {
                        let _ = s.poker.apply(msg, std::time::Instant::now());
                    }
                    (poker::Said::Taken, None)
                }
                Err(_) => (poker::Said::Unknown, Some("The connection to the server dropped. Try again in a moment.".into())),
            };
            if let Some(s) = shared.state.write().server_mut(&k) {
                s.poker.bet_answered(at, table, nth, said, std::time::Instant::now());
                s.poker.error = error;
            }
            (shared.repaint)();
        });
    }

    /// In for the coming hand at a dominó table, `round`, putting up `chips` (the ante to eight times it):
    /// this Pyr adds a seed of its own (fresh from the system) to the hand's shuffle, and
    /// remembers it to check the hand when it's over.
    pub fn dom_ready(&self, key: &str, table: u64, round: poker::Coming, chips: u64) {
        self.table_bets(key, poker::SeedAt::Domino, table, round, false, |seed| pyr_poker::net::ToServer::DomReady { table, chips, seed });
    }

    pub fn clear_poker_player(&self, key: &str) {
        self.poker_later(key, |p| p.player = None);
    }

    pub fn clear_poker_error(&self, key: &str) {
        self.poker_later(key, |p| p.error = None);
    }

    /// Development only: sends `req` (a request's JSON, `{"op": …}`) to a server exactly as
    /// given, to see what it answers (with `PYR_DEV_FRAME_LOG` set, every answer is written
    /// down as it came). Nothing in Pyr itself uses it.
    #[doc(hidden)]
    pub fn dev_send_raw(&self, key: &str, req: String) {
        if let Some(h) = self.handle(key) {
            h.send_raw(req);
        }
    }

    /// Poker on a server: what the server answers goes into `ServerView::poker` (and a refusal
    /// into its `error`).
    pub fn poker(&self, key: &str, msg: pyr_poker::net::ToServer) {
        let k = key.to_string();
        let casino = matches!(msg, pyr_poker::net::ToServer::Casino { .. });
        let round = matches!(msg, pyr_poker::net::ToServer::Casino { req: pyr_poker::net::CasinoReq::Play { .. } | pyr_poker::net::CasinoReq::CrapsRoll { .. } });
        let Some(h) = self.handle(key) else {
            // (Not inline: the app calls this while drawing, holding the state. That's an answer too: a game's page waited ten seconds for one.)
            self.poker_later(key, move |p| {
                p.error = Some("Not connected to that server right now.".into());
                p.casino.answers += u64::from(casino);
                p.casino.turns += u64::from(round);
            });
            return;
        };
        let about = msg.table();
        // (One of the casino's tables opened: one I'd left, it may be. Heard before its answer's taken in, and again as that comes, whichever's first.)
        let opens = poker::SeedAt::opened(&msg).map(|(at, table)| (at, table, poker::next_click()));
        if let Some((at, table, click)) = opens {
            self.poker_later(key, move |p| p.back_at_table(at, table, click));
        }
        let taken = move |shared: &Arc<Shared>, r: Result<Event, String>| {
            let mut seed = None;
            let mut resync = false;
            {
                let mut st = shared.state.write();
                if let Some(s) = st.server_mut(&k) {
                    if let (Ok(_), Some((at, table, click))) = (&r, opens) {
                        s.poker.back_at_table(at, table, click);
                    }
                    match r {
                        Ok(Event::Poker { msg }) => {
                            s.poker.error = None;
                            seed = s.poker.apply(msg, std::time::Instant::now());
                        }
                        Ok(_) => s.poker.error = None,
                        // A table that's gone (closed while I was away, say): off my screen,
                        // back to the lobby, saying why.
                        Err(e) if e.contains("that table has closed") => {
                            if let Some(t) = about {
                                s.poker.forget_table(t);
                            }
                            s.poker.error = Some(TABLE_CLOSED.into());
                        }
                        Err(e) => {
                            s.poker.casino.busy = false;
                            if casino {
                                s.poker.casino.answers += 1;
                            }
                            // (Or there's something of mine there that I know nothing of: one of my other Pyrs may have begun it.)
                            if e.contains("out of step with the house") || e.contains("waiting on this machine") {
                                resync = true;
                            }
                            s.poker.error = Some(e);
                        }
                    }
                    s.poker.casino.turns += u64::from(round);
                }
            }
            if resync && let Some(h) = shared.servers.lock().get(&k).cloned() {
                // (Dec 29: and what it answers is taken in. That was let go of before, and the next round was as far out of step as this one.)
                let (at, open) = (k.clone(), Request::Poker { msg: pyr_poker::net::ToServer::Casino { req: pyr_poker::net::CasinoReq::Open } });
                ask_in_turn(shared, &k, &h, open, move |shared, r| {
                    if let Ok(Event::Poker { msg }) = r {
                        if let Some(s) = shared.state.write().server_mut(&at) {
                            s.poker.apply(msg, std::time::Instant::now());
                        }
                        (shared.repaint)();
                    }
                });
            }
            if let Some(sd) = seed
                && let Some(h) = shared.servers.lock().get(&k).cloned()
            {
                let _ = h.request(Request::Poker { msg: pyr_poker::net::ToServer::Seed { table: sd.table, hand: sd.hand, seed: sd.seed } });
            }
            (shared.repaint)();
        };
        // (Every answer of the casino's brings the word for the next round: they're taken in as they were asked for.)
        if casino { ask_in_turn(&self.shared, key, &h, Request::Poker { msg }, taken) } else { self.ask_here(&h, Request::Poker { msg }, taken) }
    }

    /// The casino's store: what I have there and what there is (`PokerState::store`).
    pub fn store_ask(&self, key: &str) {
        self.poker(key, pyr_poker::net::ToServer::Store);
    }

    /// One of its goods bought, as `v` shows it. This Pyr adds a seed of its own, fresh from the system, for what's opened with it, and when that's come opens it
    /// again itself, by what was shown and asked for (`pyr_poker::store::Asked`). The click's own number, by which what it was is known when it comes
    /// (`PokerState::store_opened`), or that nothing came of it (`store_no`).
    ///
    /// The house sells it as it was shown or not at all: if things have moved on (the server was started again, say), it's asked for once more as they are now,
    /// at the same price or not at all. And if the connection goes with the answer, it's asked for again till that's known: a click that's been seen to is
    /// answered with what it was, and not sold twice. (Until Dec 25 that said "The house says no", with the Lux gone; and pressed again, it was paid for again.)
    pub fn store_buy(&self, key: &str, good: pyr_poker::store::Good, v: &pyr_poker::store::StoreView) -> u64 {
        use pyr_poker::net::{ToApp, ToServer};
        use pyr_poker::store::{Asked, edition};
        let (mut seed, mut once) = ([0u8; 32], [0u8; 8]);
        let _ = getrandom::getrandom(&mut seed);
        let _ = getrandom::getrandom(&mut once);
        // (Whole in any reader of JSON.)
        let once = u64::from_le_bytes(once) >> 11;
        // (Not inline, whatever's wrong: the app calls this while drawing, holding the state.)
        let (Some(h), Some(mut asked)) = (self.handle(key), Asked::of(good, v, once, seed)) else {
            self.poker_later(key, move |p| p.store_refused(once, "Not connected to that server right now."));
            return once;
        };
        let buy = |a: &Asked| Request::Poker { msg: ToServer::StoreBuy { what: a.what.clone(), once: a.once, seed: a.mine, commit: a.commit, price: a.price, edition: edition(&a.people) } };
        let mut reply = h.request(buy(&asked));
        let (shared, k) = (self.shared.clone(), key.to_string());
        self.shared.rt.spawn(async move {
            let started = std::time::Instant::now();
            let (mut lost, mut moved) = (false, 0);
            loop {
                let answer = reply.await.unwrap_or_else(|_| Event::error(ErrorCode::Internal, server::LOST));
                let no = match answer {
                    Event::Poker { msg: ToApp::Store { view } } if view.stale == Some(once) => {
                        let now = (moved < 3).then(|| asked.again(&view)).flatten();
                        if let Some(s) = shared.state.write().server_mut(&k) {
                            s.poker.apply(ToApp::Store { view }, std::time::Instant::now());
                        }
                        moved += 1;
                        match now {
                            Some(now) => {
                                asked = now;
                                None
                            }
                            None => Some("the price has changed since: nothing's been taken, have another look".to_string()),
                        }
                    }
                    Event::Poker { msg: ToApp::Store { view } } => {
                        if let Some(s) = shared.state.write().server_mut(&k) {
                            s.poker.store_answered(view, &asked);
                        }
                        (shared.repaint)();
                        return;
                    }
                    Event::Error { message, .. } => {
                        lost |= message == server::LOST;
                        // (Never got there: nothing's been taken. Lost on the way back: that's not known till it's asked for again.)
                        let gone = server::only_lost(&message);
                        if !lost || !gone {
                            Some(message)
                        } else if started.elapsed() > std::time::Duration::from_secs(600) {
                            Some("the server went as you pressed it, and hasn't come back. If it was sold, it's among what you have".to_string())
                        } else {
                            tokio::time::sleep(std::time::Duration::from_millis(700)).await;
                            None
                        }
                    }
                    _ => Some("that server's store can't be used from this Pyr".to_string()),
                };
                let h = shared.servers.lock().get(&k).cloned();
                match (no, h) {
                    (None, Some(h)) => reply = h.request(buy(&asked)),
                    (no, _) => {
                        if let Some(s) = shared.state.write().server_mut(&k) {
                            s.poker.store_refused(once, &no.unwrap_or_default());
                        }
                        (shared.repaint)();
                        return;
                    }
                }
            }
        });
        once
    }

    // ---------------------------------------------------------------- prop bets

    /// A prop bets request (see `pyr_poker::props`): what comes back is kept (`PokerState`'s
    /// props); a refusal is said, in the server's words.
    fn prop_request(&self, key: &str, msg: pyr_poker::net::ToServer) {
        let k = key.to_string();
        self.request_then_or(key, Request::Poker { msg }, move |shared, r| {
            let mut st = shared.state.write();
            match r {
                Ok(Event::Poker { msg }) => {
                    if let Some(s) = st.server_mut(&k) {
                        s.poker.apply(msg, std::time::Instant::now());
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    // (Said in Pyr Prop Bets' own window too, as Pyr says it.)
                    if let Some(s) = st.server_mut(&k) {
                        s.poker.prop_refusals.push(e.clone());
                        let n = s.poker.prop_refusals.len();
                        s.poker.prop_refusals.drain(..n.saturating_sub(5));
                    }
                    st.refused(e)
                }
            }
            drop(st);
            (shared.repaint)();
        });
    }

    /// Opens a prop in a channel: a question, its outcomes (Yes and No when none), how deep
    /// (`pyr_poker::props::DEPTHS`), when betting closes (`CLOSES_IN`, seconds), and its
    /// category (`pyr_poker::props::CATEGORIES`; none: `community`. A server from before
    /// categories isn't told one).
    pub fn prop_open(&self, key: &str, channel_id: ChannelId, question: &str, outcomes: Vec<String>, depth: u64, closes_in: u64, category: &str) {
        let knows = self.shared.state.read_recursive().server(key).is_some_and(|s| s.has(pyr_proto::control::PROPS_HOUSE_FEATURE));
        let category = if knows { category.to_string() } else { String::new() };
        self.prop_request(key, pyr_poker::net::ToServer::PropOpen { channel_id, question: question.to_string(), outcomes, depth, closes_in, category });
    }

    /// Whether a server has the casino's own props at all (0.15 servers).
    fn props_house(&self, key: &str) -> bool {
        self.shared.state.read_recursive().server(key).is_some_and(|s| s.has(pyr_proto::control::PROPS_HOUSE_FEATURE))
    }

    /// Asks the server's best at props over `days` (0: since ever), and me among them: kept
    /// as `PokerState::prop_stats` when it comes. Quietly nothing on a server from before.
    pub fn prop_stats(&self, key: &str, days: u32) {
        if self.props_house(key) {
            self.prop_ask_later(key, pyr_poker::net::ToServer::PropStats { days });
        }
    }

    /// Asks how the casino's own props stand on a server (`PokerState::prop_auto` when it
    /// comes), or sets them (`set`: whoever manages the server; a refusal is said).
    pub fn prop_auto(&self, key: &str, set: Option<pyr_poker::props::PropAutoSet>) {
        if !self.props_house(key) {
            return;
        }
        match set {
            Some(_) => self.prop_request(key, pyr_poker::net::ToServer::PropAuto { set }),
            None => self.prop_ask_later(key, pyr_poker::net::ToServer::PropAuto { set: None }),
        }
    }

    /// A prop bets question asked on the connection as it is now and answered later, never at
    /// once (the app asks holding the state, which the answer takes); what comes back is kept,
    /// and a refusal only logged.
    fn prop_ask_later(&self, key: &str, msg: pyr_poker::net::ToServer) {
        let Some(h) = self.handle(key) else { return };
        let reply = h.request(Request::Poker { msg });
        let (shared, k) = (self.shared.clone(), key.to_string());
        self.shared.rt.spawn(async move {
            match reply.await {
                Ok(Event::Poker { msg }) => {
                    if let Some(s) = shared.state.write().server_mut(&k) {
                        s.poker.apply(msg, std::time::Instant::now());
                    }
                    (shared.repaint)();
                }
                Ok(Event::Error { message, .. }) => tracing::info!("a prop bets question wasn't answered: {message}"),
                _ => {}
            }
        });
    }

    /// Bets `chips` on an outcome (`min_shares`: what it was shown to pay, less a little).
    pub fn prop_bet(&self, key: &str, id: u64, outcome: usize, chips: u64, min_shares: f64) {
        self.prop_request(key, pyr_poker::net::ToServer::PropBet { id, outcome, chips, min_shares });
    }

    /// Places a parlay: `legs` (each prop and the outcome picked), `chips` on all of them at
    /// once (`min_pays`: what it was shown to pay, less a little).
    pub fn parlay_place(&self, key: &str, legs: Vec<(u64, usize)>, chips: u64, min_pays: f64) {
        self.prop_request(key, pyr_poker::net::ToServer::ParlayPlace { legs, chips, min_pays });
    }

    /// My parlays on a server that takes them (what changes after comes by itself).
    pub fn parlay_list(&self, key: &str) {
        if self.shared.state.read_recursive().server(key).is_some_and(|s| s.has(pyr_proto::control::PARLAYS_FEATURE)) {
            self.prop_ask_later(key, pyr_poker::net::ToServer::ParlayList);
        }
    }

    pub fn prop_cash_out(&self, key: &str, id: u64, outcome: usize) {
        self.prop_request(key, pyr_poker::net::ToServer::PropCashOut { id, outcome });
    }

    pub fn prop_settle(&self, key: &str, id: u64, outcome: usize) {
        self.prop_request(key, pyr_poker::net::ToServer::PropSettle { id, outcome });
    }

    pub fn prop_void(&self, key: &str, id: u64) {
        self.prop_request(key, pyr_poker::net::ToServer::PropVoid { id });
    }

    /// Every prop in the channels I can read (Pyr Prop Bets' own window; changes come by
    /// themselves after). A server from before that list (0.14.0 and 0.14.1) is asked each
    /// text channel's open ones instead, quietly (a channel it won't say isn't an error here).
    pub fn prop_list_all(&self, key: &str) {
        use pyr_proto::control::{ChannelKind, PROPS_FEATURE, PROPS_LIST_FEATURE};
        let (has, all, channels) = {
            let st = self.shared.state.read_recursive();
            match st.server(key) {
                Some(s) => (
                    s.has(PROPS_FEATURE),
                    s.has(PROPS_LIST_FEATURE),
                    s.channels.iter().filter(|c| c.kind == ChannelKind::Text).map(|c| c.id).take(40).collect::<Vec<_>>(),
                ),
                None => (false, false, Vec::new()),
            }
        };
        // Asked on the connection as it is now, and answered later, never at once: the app
        // calls this holding the state, which the answer takes. (Not connected: nothing to ask.)
        let Some(h) = self.handle(key).filter(|_| has) else { return };
        let asks = if all { vec![0] } else { channels };
        for channel_id in asks {
            let reply = h.request(Request::Poker { msg: pyr_poker::net::ToServer::PropList { channel_id } });
            let (shared, k) = (self.shared.clone(), key.to_string());
            self.shared.rt.spawn(async move {
                match reply.await {
                    Ok(Event::Poker { msg }) => {
                        if let Some(s) = shared.state.write().server_mut(&k) {
                            s.poker.apply(msg, std::time::Instant::now());
                        }
                        (shared.repaint)();
                    }
                    // (Quietly: a channel an older server won't say, say.)
                    Ok(Event::Error { message, .. }) => tracing::info!(channel_id, "props not listed: {message}"),
                    _ => {}
                }
            });
        }
    }

    /// Looks one prop up now, whenever it was last asked for: how its odds went comes with it
    /// (Pyr Prop Bets' window, showing one prop).
    pub fn prop_look(&self, key: &str, id: u64) {
        let has = self.shared.state.read_recursive().server(key).is_some_and(|s| s.has(pyr_proto::control::PROPS_FEATURE));
        if has {
            self.prop_ask_later(key, pyr_poker::net::ToServer::PropGet { ids: vec![id] });
        }
    }

    /// Looks props up (once every half a minute each at most: changes come by themselves).
    pub fn prop_get(&self, key: &str, ids: &[u64]) {
        let want: Vec<u64> = {
            let mut st = self.shared.state.write();
            let Some(s) = st.server_mut(key) else { return };
            if !s.has(pyr_proto::control::PROPS_FEATURE) {
                return;
            }
            let now = std::time::Instant::now();
            let want: Vec<u64> = ids.iter().copied().filter(|id| s.poker.props_asked.get(id).is_none_or(|t| now.duration_since(*t) > std::time::Duration::from_secs(30))).collect();
            for id in &want {
                s.poker.props_asked.insert(*id, now);
            }
            want
        };
        if !want.is_empty() {
            self.prop_request(key, pyr_poker::net::ToServer::PropGet { ids: want });
        }
    }

    /// Props I just opened (for their message in chat), what happened to me on props, and what
    /// the server said no to (Pyr has said that already: for Pyr Prop Bets' own window).
    pub fn take_prop_news(&self, key: &str) -> PropNews {
        let mut st = self.shared.state.write();
        match st.server_mut(key) {
            Some(s) => PropNews {
                opened: std::mem::take(&mut s.poker.props_opened),
                notes: std::mem::take(&mut s.poker.prop_notes),
                refused: std::mem::take(&mut s.poker.prop_refusals),
            },
            None => PropNews::default(),
        }
    }

    /// Send a request; `then` gets the answer, or the refusal in the server's words.
    fn request_then_or(&self, key: &str, req: Request, then: impl FnOnce(&Arc<Shared>, Result<Event, String>) + Send + 'static) {
        let Some(h) = self.handle(key) else {
            then(&self.shared, Err("Not connected to that server right now.".into()));
            return;
        };
        self.ask(&h, req, then);
    }

    /// The same, of a connection there is: `then` is never run from here (whoever asks while drawing has hold of the state).
    fn ask(&self, h: &server::ServerHandle, req: Request, then: impl FnOnce(&Arc<Shared>, Result<Event, String>) + Send + 'static) {
        let shared = self.shared.clone();
        let reply = h.request(req);
        self.shared.rt.spawn(async move { then(&shared, answer(reply.await)) });
    }

    /// The same, taken in where it comes in ([`server::ServerHandle::request_here`]): for what the server also tells of by itself. (By a task of its own an answer may
    /// be taken in after something newer: Dec 31, whoever had just been taken out of the casino was back in its lobby, by an answer from a moment before.)
    fn ask_here(&self, h: &server::ServerHandle, req: Request, then: impl FnOnce(&Arc<Shared>, Result<Event, String>) + Send + 'static) {
        let shared = self.shared.clone();
        h.request_here(&self.shared.rt, req, move |ev| then(&shared, answer(Ok(ev))));
    }

    /// Sends a request and waits for the server's answer, for up to `wait`: for bots (like the
    /// Claude connector), which answer for what they did. A refusal is an error, in the
    /// server's words. Not for the app's own thread (it blocks).
    pub fn request_wait(&self, key: &str, req: Request, wait: std::time::Duration) -> Result<Event> {
        let h = self.handle(key).ok_or_else(|| anyhow!("Not connected to that server."))?;
        let rx = h.request(req);
        let ev = self
            .shared
            .rt
            .block_on(async { tokio::time::timeout(wait, rx).await })
            .map_err(|_| anyhow!("The server didn't answer in time."))?
            .map_err(|_| anyhow!("The connection to the server closed."))?;
        match ev {
            Event::Error { message, .. } => Err(anyhow!(message)),
            ev => Ok(ev),
        }
    }

    /// Read up to `id` in a channel (a bot, which reads without a window): it isn't unread
    /// anymore, and the mark is kept.
    pub fn mark_read_upto(&self, key: &str, channel_id: ChannelId, id: MessageId) {
        {
            let mut st = self.shared.state.write();
            if let Some(s) = st.server_mut(key) {
                s.unread.remove(&channel_id);
                s.mentions.remove(&channel_id);
                s.new_since.remove(&channel_id);
            }
        }
        // (Saved before it goes on: the connector can be closed any moment, with Claude.)
        self.shared.mark_read(key, channel_id, id, true);
        self.settings_saved();
    }

    /// Waits till the settings are on the disk as they are now. (Twenty seconds at the most: a disk that busy may never say so,
    /// and what was saved before is still whole.)
    pub fn settings_saved(&self) -> bool {
        self.shared.saver.settled(std::time::Duration::from_secs(20))
    }

    /// How far I've read in a channel, on this PC.
    pub fn read_mark(&self, key: &str, channel_id: ChannelId) -> Option<MessageId> {
        self.shared.config.lock().last_read.get(key).and_then(|m| m.get(&channel_id)).copied()
    }

    // ------------------------------------------------------------- servers

    /// A short link only has the start of the server's fingerprint: use the full one of a
    /// server already joined at that address, or else ask the server (and check it matches).
    fn full_fingerprint(&self, link: &InviteLink) -> Result<[u8; 32]> {
        let known = self.shared.config.lock().servers.iter().find_map(|s| {
            let fp = pyr_proto::b64::decode_array::<32>(&s.key)?;
            (s.host == link.host && s.port == link.port && link.matches(&fp)).then_some(fp)
        });
        if let Some(fp) = known {
            return Ok(fp);
        }
        let (shared, link) = (self.shared.clone(), link.clone());
        // On its own thread so this works from inside or outside the runtime.
        std::thread::spawn(move || shared.rt.block_on(net::learn_fingerprint(&shared.endpoints, &link)))
            .join()
            .map_err(|_| anyhow::anyhow!("joining failed"))?
    }

    /// Join a server from an invite link.
    pub fn add_server(&self, invite: &str) -> Result<String> {
        let mut link = InviteLink::parse(invite)?;
        // A bot invite is for a bot, and a bot joins only with one.
        let bot_link = link.code.as_deref().is_some_and(|c| c.starts_with(BOT_INVITE_PREFIX));
        if bot_link && !self.shared.bot {
            anyhow::bail!("That link is for adding a bot (like Claude) to a server, not for joining it yourself. Ask for an invite link instead.");
        }
        if self.shared.bot && !bot_link && link.code.is_some() {
            anyhow::bail!("Bots join with a bot invite: in Pyr, Server Settings → Bots.");
        }
        if !link.is_full() {
            link.fingerprint = self.full_fingerprint(&link)?;
            link.fp_len = 32;
        }
        let key = pyr_proto::b64::encode(&link.fingerprint);
        // Already connected (or connecting) to this server at this address: nothing to redo,
        // and reconnecting would drop a call in progress.
        let same_address = self
            .shared
            .config
            .lock()
            .servers
            .iter()
            .any(|s| s.key == key && s.host == link.host && s.port == link.port);
        let live = self.shared.servers.lock().contains_key(&key)
            && self.shared.state.read_recursive().server(&key).map(|s| !matches!(s.status, ConnStatus::Failed(_))).unwrap_or(false);
        if same_address && live {
            return Ok(key);
        }
        let entry = ServerEntry {
            key: key.clone(),
            host: link.host.clone(),
            port: link.port,
            invite: link.code.clone(),
            name: link.host.clone(),
        };
        {
            let mut cfg = self.shared.config.lock();
            match cfg.servers.iter_mut().find(|s| s.key == key) {
                Some(existing) => {
                    existing.host = entry.host.clone();
                    existing.port = entry.port;
                    if entry.invite.is_some() {
                        existing.invite = entry.invite.clone();
                    }
                }
                None => cfg.servers.push(entry.clone()),
            }
            self.shared.save_config_locked(&cfg);
        }
        if let Some(old) = self.shared.servers.lock().remove(&key) {
            old.close();
        }
        {
            let mut st = self.shared.state.write();
            if st.server(&key).is_none() {
                st.servers.push(ServerView::new(key.clone(), link.host.clone(), link.authority()));
            } else if let Some(s) = st.server_mut(&key) {
                s.status = ConnStatus::Connecting;
            }
        }
        server::spawn(self.shared.clone(), entry);
        Ok(key)
    }

    pub fn retry_server(&self, key: &str) {
        let entry = self.shared.config.lock().servers.iter().find(|s| s.key == key).cloned();
        let Some(entry) = entry else { return };
        if let Some(old) = self.shared.servers.lock().remove(key) {
            old.close();
        }
        if let Some(s) = self.shared.state.write().server_mut(key) {
            s.status = ConnStatus::Connecting;
        }
        server::spawn(self.shared.clone(), entry);
    }

    pub fn remove_server(&self, key: &str) {
        if self.shared.state.read_recursive().call.as_ref().map(|c| c.server_key == key).unwrap_or(false) {
            self.leave_voice();
        }
        if let Some(h) = self.shared.servers.lock().remove(key) {
            h.close();
        }
        let mut cfg = self.shared.config.lock();
        cfg.servers.retain(|s| s.key != key);
        cfg.last_read.remove(key);
        self.shared.save_config_locked(&cfg);
        drop(cfg);
        let mut st = self.shared.state.write();
        st.servers.retain(|s| s.key != key);
        // (And what was said of its backups with it.)
        st.over(&backup::about(key));
        st.backups.remove(key);
        drop(st);
        (self.shared.repaint)();
    }

    // ---------------------------------------------------------------- text

    pub fn send_message(&self, key: &str, channel_id: ChannelId, content: &str, reply_to: Option<MessageId>) {
        self.send_message_with(key, channel_id, content, reply_to, Vec::new(), None);
    }

    /// A message with images (file name, bytes): they're uploaded first, then sent with it, and with
    /// the cards of its links once `cards` has made them.
    pub fn send_message_with(
        &self,
        key: &str,
        channel_id: ChannelId,
        content: &str,
        reply_to: Option<MessageId>,
        files: Vec<(String, Vec<u8>)>,
        cards: Option<sealed::Cards>,
    ) {
        self.put(key, channel_id, content, reply_to, files.into_iter().map(|(n, b)| (n, Arc::new(b))).collect(), cards, None);
    }

    /// Sends one that didn't go again, with all it had (and its links' cards made again, unless it was
    /// forwarded here: then it has them).
    pub fn send_again(&self, key: &str, channel_id: ChannelId, nonce: &str, cards: Option<sealed::Cards>) {
        let failed = self.shared.state.write().server_mut(key).and_then(|s| s.logs.get_mut(&channel_id)).and_then(|l| {
            let i = l.pending.iter().position(|p| p.nonce == nonce && p.failed.is_some())?;
            Some(l.pending.remove(i))
        });
        let Some(p) = failed else { return };
        let cards = cards.filter(|_| p.forward.is_none());
        self.put(key, channel_id, &p.content, p.reply_to, p.files, cards, p.forward);
    }

    #[allow(clippy::too_many_arguments)]
    fn put(
        &self,
        key: &str,
        channel_id: ChannelId,
        content: &str,
        reply_to: Option<MessageId>,
        files: Vec<(String, Arc<Vec<u8>>)>,
        cards: Option<sealed::Cards>,
        forward: Option<state::Onward>,
    ) {
        let content = content.trim();
        if content.is_empty() && files.is_empty() {
            return;
        }
        let nonce = pyr_proto::b64::encode(&crypto::random_bytes::<9>());
        {
            let mut st = self.shared.state.write();
            if let Some(s) = st.server_mut(key) {
                s.logs.entry(channel_id).or_default().pending.push(PendingMessage {
                    nonce: nonce.clone(),
                    content: content.to_string(),
                    reply_to,
                    created_at: pyr_proto::now_ms(),
                    failed: None,
                    files: files.clone(),
                    progress: (!files.is_empty()).then(|| "Uploading…".to_string()),
                    forward: forward.clone(),
                });
            }
        }
        let Some(h) = self.handle(key) else { return };
        let shared = self.shared.clone();
        let key = key.to_string();
        let content = content.to_string();
        // In the order they're written: after one that's waiting, and before any written while this is.
        let (mut before, mut gone) = (None, None);
        {
            let mut leaving = self.shared.leaving.lock();
            leaving.retain(|_, l| still_going(l));
            let place = (key.clone(), channel_id);
            if cards.is_some() || leaving.contains_key(&place) {
                let (tx, rx) = tokio::sync::oneshot::channel();
                before = leaving.insert(place, rx);
                gone = Some(tx);
            }
        }
        self.shared.rt.spawn(async move {
            let (of, had) = forward.map(|f| (f.of, f.cards)).unzip();
            let cards = match cards {
                Some(make) => tokio::task::spawn_blocking(make).await.unwrap_or_default(),
                None => had.unwrap_or_default(),
            };
            if let Some(before) = before {
                let _ = tokio::time::timeout(std::time::Duration::from_secs(10), before).await;
            }
            // (Pictures going up never held up what's written after them.)
            if !files.is_empty() {
                gone = None;
            }
            let set = |shared: &Arc<Shared>, progress: Option<String>, failed: Option<String>| {
                let mut st = shared.state.write();
                if let Some(s) = st.server_mut(&key) {
                    if let Some(p) = s.logs.entry(channel_id).or_default().pending.iter_mut().find(|p| p.nonce == nonce) {
                        p.progress = progress;
                        if failed.is_some() {
                            p.failed = failed;
                        }
                    }
                }
                drop(st);
                (shared.repaint)();
            };
            let progress = |p: Option<String>| set(&shared, p, None);
            if let Err(e) = sealed::send(&shared, &key, &h, channel_id, content, reply_to, nonce.clone(), files, cards, of, &progress).await {
                set(&shared, None, Some(e));
            }
            drop(gone);
        });
        (self.shared.repaint)();
    }

    /// Forwards a message of server `from` to up to five places (servers' keys, and where there), with a
    /// `note` after it (0.16.26, see `forward`).
    pub fn forward(&self, from: &str, message: Message, to: Vec<(String, forward::Place)>, note: &str) {
        forward::start(&self.shared, from, message, to, note);
    }

    // ---------------------------------------------------------------- files

    /// Sends the file at `path` in a direct message or group (0.13.13): its progress is in
    /// `ServerView::dm_sends`. Says why not, when it can't go.
    pub fn send_dm_file(&self, key: &str, channel_id: ChannelId, path: std::path::PathBuf) -> Result<u64, String> {
        let h = self.handle(key).ok_or("Not connected to that server.")?;
        dmfiles::send(&self.shared, key, h, channel_id, path)
    }

    /// Stops sending a file (or dismisses one that stopped).
    pub fn cancel_dm_file(&self, key: &str, id: u64) {
        dmfiles::cancel(&self.shared, key, id);
    }

    /// Saves a file from a direct message to `path`, as it comes: its progress is in
    /// `ServerView::dm_saves`.
    pub fn save_dm_file(&self, key: &str, file_id: &str, path: std::path::PathBuf) -> Result<(), String> {
        let h = self.handle(key).ok_or("Not connected to that server.")?;
        dmfiles::save(&self.shared, key, h, file_id, path)
    }

    /// Stops saving a file (what was written goes), or forgets one saved or that stopped.
    pub fn dismiss_dm_save(&self, key: &str, file_id: &str) {
        dmfiles::dismiss_save(&self.shared, key, file_id);
    }

    /// An image from a server, if it's here yet; starts downloading it otherwise.
    pub fn file(&self, key: &str, id: &str) -> files::FileState {
        let state = self.shared.files.lock().get(id);
        if !matches!(state, files::FileState::Missing) {
            return state;
        }
        let Some(conn) = self.handle(key).and_then(|h| h.connection()) else { return files::FileState::Missing };
        self.shared.files.lock().set_loading(id);
        let shared = self.shared.clone();
        let id = id.to_string();
        self.shared.rt.spawn(async move {
            // (An encrypted picture is opened, and checked to be one.)
            match net::file_get(&conn, &id).await.map_err(|e| format!("{e:#}")).and_then(|(_, bytes)| sealed::open_download(&shared, &id, bytes)) {
                Ok(bytes) => shared.files.lock().insert(id, Arc::new(bytes)),
                Err(e) => shared.files.lock().set_failed(&id, e),
            }
            (shared.repaint)();
        });
        files::FileState::Loading
    }

    // ---------------------------------------------------------------- roles

    pub fn create_role(&self, key: &str, name: &str, color: u32, perms: u64, hoist: bool) {
        self.request(key, Request::CreateRole { name: name.to_string(), color, perms, hoist });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_role(
        &self,
        key: &str,
        role_id: RoleId,
        name: Option<String>,
        color: Option<u32>,
        perms: Option<u64>,
        hoist: Option<bool>,
        shift: i32,
    ) {
        self.request(key, Request::UpdateRole { role_id, name, color, perms, hoist, shift });
    }

    pub fn delete_role(&self, key: &str, role_id: RoleId) {
        self.request(key, Request::DeleteRole { role_id });
    }

    pub fn set_member_roles(&self, key: &str, user_id: &str, roles: Vec<RoleId>) {
        self.request(key, Request::SetMemberRoles { user_id: user_id.to_string(), roles });
    }

    // -------------------------------------------------------------- avatar

    /// Your profile picture (a square PNG), or none. Saved on this PC and sent to every
    /// server you're in.
    pub fn set_avatar(&self, png: Option<Vec<u8>>) {
        let path = self.shared.config_dir.join(AVATAR_FILE);
        match &png {
            Some(b) => {
                if let Err(e) = std::fs::write(&path, b) {
                    self.toast(format!("Couldn't save your picture: {e}"), true);
                    return;
                }
            }
            None => {
                let _ = std::fs::remove_file(&path);
            }
        }
        if let Some(b) = png {
            let id = pyr_proto::control::avatar_id(&self.shared.identity.user_id(), &b);
            self.shared.files.lock().insert(id, Arc::new(b));
        }
        let keys: Vec<String> = self.shared.servers.lock().keys().cloned().collect();
        for k in keys {
            sync_avatar(self.shared.clone(), k);
        }
        (self.shared.repaint)();
    }

    /// Sets (or with none, removes) a server's icon: uploads the PNG, then asks the server.
    pub fn set_server_icon(&self, key: &str, png: Option<Vec<u8>>) {
        let shared = self.shared.clone();
        let key = key.to_string();
        self.shared.rt.clone().spawn(async move {
            let Some(h) = shared.servers.lock().get(&key).cloned() else { return };
            let file_id = match png {
                Some(bytes) => {
                    let Some(conn) = h.connection() else {
                        shared.state.write().refused("Not connected to that server right now.");
                        return;
                    };
                    match net::file_put(&conn, FileKind::Avatar, "icon.png", "image/png", &bytes).await {
                        Ok(id) => {
                            shared.files.lock().insert(id.clone(), Arc::new(bytes));
                            Some(id)
                        }
                        Err(e) => {
                            shared.state.write().toast(format!("Couldn't upload the icon: {e:#}"), true);
                            (shared.repaint)();
                            return;
                        }
                    }
                }
                None => None,
            };
            if let Ok(Event::Error { message, .. }) = h.request(Request::SetServerIcon { file_id }).await {
                shared.state.write().refused(message);
            }
            (shared.repaint)();
        });
    }

    /// Adds one of a server's own emoji: uploads the picture (PNG, or a GIF when animated),
    /// then names it.
    pub fn add_emoji(&self, key: &str, name: &str, bytes: Vec<u8>, animated: bool) {
        let shared = self.shared.clone();
        let (key, name) = (key.to_string(), name.to_string());
        self.shared.rt.clone().spawn(async move {
            let Some(h) = shared.servers.lock().get(&key).cloned() else { return };
            let Some(conn) = h.connection() else {
                shared.state.write().refused("Not connected to that server right now.");
                return;
            };
            let mime = if animated { "image/gif" } else { "image/png" };
            let file_id = match net::file_put(&conn, FileKind::Avatar, "emoji", mime, &bytes).await {
                Ok(id) => id,
                Err(e) => {
                    shared.state.write().toast(format!("Couldn't upload the emoji: {e:#}"), true);
                    (shared.repaint)();
                    return;
                }
            };
            shared.files.lock().insert(file_id.clone(), Arc::new(bytes));
            match h.request(Request::AddEmoji { name: name.clone(), file_id, animated }).await {
                Ok(Event::Error { message, .. }) => shared.state.write().refused(message),
                Ok(_) => shared.state.write().toast(format!("Added :{name}:"), false),
                Err(_) => {}
            }
            (shared.repaint)();
        });
    }

    pub fn remove_emoji(&self, key: &str, id: &str) {
        self.request(key, Request::RemoveEmoji { id: id.to_string() });
    }

    pub fn rename_emoji(&self, key: &str, id: &str, name: &str) {
        self.request(key, Request::RenameEmoji { id: id.to_string(), name: name.to_string() });
    }

    // ------------------------------------------------------------- server GIFs

    /// Adds a picture (a GIF, animated WebP or PNG, or a still one) as one of server `key`'s
    /// GIFs, for everyone there (`GIFS_FEATURE`; needs Manage emoji, GIFs and sounds). Under a name
    /// that's taken it's numbered: "pasted image 2" (0.16.29: every picture that's pasted is called
    /// "pasted image", and the second one was refused).
    pub fn add_server_gif(&self, key: &str, name: &str, bytes: Vec<u8>) {
        let shared = self.shared.clone();
        let (key, name) = (key.to_string(), name.trim().chars().take(pyr_proto::control::MAX_GIF_NAME).collect::<String>());
        self.shared.rt.clone().spawn(async move {
            let Some(h) = shared.servers.lock().get(&key).cloned() else { return };
            let Some(conn) = h.connection() else {
                shared.state.write().refused("Not connected to that server right now.");
                return;
            };
            let mime = pyr_proto::control::sniff_image(&bytes).unwrap_or("image/gif");
            let file_id = match net::file_put(&conn, FileKind::Attachment, &name, mime, &bytes).await {
                Ok(id) => id,
                Err(e) => {
                    shared.state.write().toast(format!("Couldn't upload the GIF: {e:#}"), true);
                    (shared.repaint)();
                    return;
                }
            };
            shared.files.lock().insert(file_id.clone(), Arc::new(bytes));
            let mut taken: Vec<String> = shared.state.read_recursive().server(&key).map(|s| s.info.gifs.iter().map(|g| g.name.clone()).collect()).unwrap_or_default();
            // (Another go or two: somebody may take the same name in the same moment.)
            for left in [2, 1, 0] {
                let name = free_name(&name, &taken, pyr_proto::control::MAX_GIF_NAME);
                match h.request(Request::AddGif { name: name.clone(), file_id: file_id.clone() }).await {
                    Ok(Event::Error { message, .. }) if left > 0 && message.starts_with("There's already a GIF called") => {
                        taken.push(name);
                        continue;
                    }
                    Ok(Event::Error { message, .. }) => shared.state.write().refused(message),
                    Ok(_) => shared.state.write().toast(format!("Added the GIF “{name}” for everyone here"), false),
                    Err(_) => {}
                }
                break;
            }
            (shared.repaint)();
        });
    }

    pub fn remove_server_gif(&self, key: &str, id: &str) {
        self.request(key, Request::RemoveGif { id: id.to_string() });
    }

    pub fn rename_server_gif(&self, key: &str, id: &str, name: &str) {
        self.request(key, Request::RenameGif { id: id.to_string(), name: name.to_string() });
    }

    // ------------------------------------------------------------- soundboard

    /// Play a sound for everyone in your voice channel. Any sound plays in any call: one from
    /// another server (or a built-in one) is sent to the call's server first, if it isn't
    /// there already.
    pub fn play_soundboard(&self, sound: SoundRef) {
        play_soundboard_on(&self.shared, sound);
    }

    /// Record the next key combination pressed, for a soundboard key (`take_recorded_sound_key`
    /// has it once it's pressed); `false` stops recording.
    pub fn record_sound_key(&self, on: bool) {
        if let Some(k) = &self._keys {
            k.record(on);
        }
    }

    pub fn take_recorded_sound_key(&self) -> Option<String> {
        self._keys.as_ref()?.take_recorded()
    }

    /// (0.16.23) A key pressed in Pyr's own window, with what's held with it ("LControl+F9"): on
    /// Wayland nothing else hears it there, unless Hyprland passes it on. A shortcut being recorded
    /// takes it, or it sets off the shortcuts that work anywhere.
    pub fn pressed_in_window(&self, combo: &str) {
        if self._keys.as_ref().is_some_and(|k| k.record_here(combo)) {
            return;
        }
        let combos = anywhere_combos(&self.shared.state.read_recursive().settings);
        for i in hotkey::going_off_here(&combos, combo, self.shared.typing.load(Ordering::Relaxed)) {
            anywhere_key(&self.shared, i, hotkey::HeardBy::Window);
        }
    }

    /// On Wayland, what the desktop does with a shortcut that works anywhere, for the settings (None
    /// elsewhere; `Without` and no why: no more than Pyr's own window and X11's programs).
    #[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
    pub fn anywhere_wayland_note(&self, combo: &str) -> Option<hotkey::WaylandNote> {
        #[cfg(target_os = "linux")]
        if hotkey::wayland::is_wayland() {
            return Some(self._there.as_ref().map_or(hotkey::WaylandNote::Without(String::new()), |s| s.note(combo).into()));
        }
        None
    }

    /// Whether soundboard keys and the mute shortcut work here (they need the keyboard's
    /// state, like push-to-talk).
    pub fn sound_keys_available(&self) -> bool {
        self._keys.is_some()
    }

    /// Hear sound samples yourself (the add-a-sound dialog trying out its cut).
    pub fn preview_pcm(&self, pcm: soundboard::Pcm, volume: f32) {
        preview_pcm_on(&self.shared, pcm, volume);
    }

    /// Hear a sound yourself, nobody else (trying it out).
    pub fn preview_sound(&self, sound: SoundRef) {
        let shared = self.shared.clone();
        self.shared.rt.spawn(async move {
            let (server, id) = (sound.server.clone(), sound.id.clone());
            let pcm = match shared.sound_pcm(&server, &id).await {
                Ok(p) => p,
                Err(e) => {
                    shared.state.write().toast(format!("Couldn't play {}: {e:#}", sound.name), true);
                    (shared.repaint)();
                    return;
                }
            };
            preview_pcm_on(&shared, pcm, sound.volume);
        });
    }

    /// Stop every soundboard sound playing here (anyone's).
    pub fn stop_sounds(&self) {
        if let Some(a) = self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()) {
            a.mixer.lock().stop_effects(None);
        }
        if let Some(sfx) = &self.shared.sfx {
            sfx.hush();
        }
    }

    /// Whether soundboard sounds are playing in the call.
    pub fn sounds_playing(&self) -> bool {
        self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()).is_some_and(|a| a.mixer.lock().effects_playing())
    }

    /// Add a sound to a server's soundboard: `file` is a sound file (see `soundboard::encode`).
    pub fn add_sound(&self, key: &str, name: &str, emoji: &str, volume: f32, file: Vec<u8>) {
        let shared = self.shared.clone();
        let (key, name, emoji) = (key.to_string(), name.to_string(), emoji.to_string());
        self.shared.rt.clone().spawn(async move {
            let Some(h) = shared.servers.lock().get(&key).cloned() else { return };
            let Some(conn) = h.connection() else {
                shared.state.write().refused("Not connected to that server right now.");
                return;
            };
            let file_id = match net::file_put(&conn, FileKind::Sound, &name, SOUND_MIME, &file).await {
                Ok(id) => id,
                Err(e) => {
                    shared.state.write().toast(format!("Couldn't upload the sound: {e:#}"), true);
                    (shared.repaint)();
                    return;
                }
            };
            shared.sounds.lock().keep(&key, &file_id, Arc::new(file));
            match h.request(Request::AddSound { file_id, name: name.clone(), emoji, volume }).await {
                Ok(Event::Error { message, .. }) => shared.state.write().refused(message),
                Ok(_) => shared.state.write().toast(format!("Added {name} to the soundboard."), false),
                Err(_) => {}
            }
            (shared.repaint)();
        });
    }

    /// Add a sound from samples picked in the add-a-sound dialog (48 kHz stereo): the part
    /// from `start` to `end` seconds is prepared (faded, evened out, cut to the limit) and
    /// encoded off the UI thread, then uploaded.
    #[allow(clippy::too_many_arguments)]
    pub fn add_sound_from(&self, key: &str, name: &str, emoji: &str, volume: f32, pcm: soundboard::Pcm, start: f32, end: f32) {
        let shared = self.shared.clone();
        let (key, name, emoji) = (key.to_string(), name.to_string(), emoji.to_string());
        let me = Engine {
            shared: self.shared.clone(),
            _rt: None,
            _ptt: None,
            _keys: None,
            #[cfg(target_os = "linux")]
            _there: None,
            games_hushed: AtomicBool::new(false),
        };
        self.shared.rt.spawn(async move {
            let made = tokio::task::spawn_blocking(move || soundboard::encode(&soundboard::prepare(&pcm, start, end))).await;
            match made {
                Ok(Ok(file)) => me.add_sound(&key, &name, &emoji, volume, file),
                Ok(Err(e)) => {
                    shared.state.write().toast(format!("Couldn't make the sound: {e:#}"), true);
                    (shared.repaint)();
                }
                Err(_) => {}
            }
        });
    }

    pub fn edit_sound(&self, key: &str, id: &str, name: Option<String>, emoji: Option<String>, volume: Option<f32>) {
        self.request(key, Request::EditSound { id: id.to_string(), name, emoji, volume });
    }

    pub fn remove_sound(&self, key: &str, id: &str) {
        self.request(key, Request::RemoveSound { id: id.to_string() });
    }

    /// Get a server's sounds ready to play (fetched in the background), so the first time one is
    /// played it plays at once.
    pub fn prefetch_sounds(&self, key: &str) {
        let ids: Vec<String> = {
            let st = self.shared.state.read_recursive();
            let Some(s) = st.server(key) else { return };
            let cache = self.shared.sounds.lock();
            s.info.sounds.iter().filter(|x| !cache.has(key, &x.id)).map(|x| x.id.clone()).collect()
        };
        if ids.is_empty() {
            return;
        }
        let shared = self.shared.clone();
        let key = key.to_string();
        self.shared.rt.spawn(async move {
            for id in ids {
                if let Err(e) = shared.sound_file(&key, &id).await {
                    debug!("couldn't fetch sound {id}: {e:#}");
                }
            }
        });
    }

    /// What the sender of a share says about it (0.16.24; `None`: an older Pyr's, which says nothing).
    pub fn video_note(&self, key: state::VideoKey) -> Option<video::note::Note> {
        self.shared.video.said(key)
    }

    /// Keeps files the app fetched itself (GIFs, YouTube's pictures) as the engine keeps servers'.
    pub fn keeper(&self) -> files::Keeper {
        self.shared.keeper.clone()
    }

    /// Whether a sound's here, ready to play at once.
    pub fn sound_here(&self, sound: &SoundRef) -> bool {
        self.shared.sounds.lock().has(&sound.server, &sound.id)
    }

    // ------------------------------------------------------------- friends

    /// Servers (connected, with friends) where we're both members; ones where something is
    /// already recorded between us first.
    fn shared_servers(&self, uid: &str) -> Vec<String> {
        let st = self.shared.state.read_recursive();
        let mut v: Vec<(bool, String)> = st
            .servers
            .iter()
            .filter(|s| s.has(FRIENDS_FEATURE) && s.status.is_connected() && s.members.contains_key(uid))
            .map(|s| (!s.relations.contains_key(uid), s.key.clone()))
            .collect();
        v.sort();
        v.into_iter().map(|x| x.1).collect()
    }

    /// Sends a friend request (or accepts theirs), through a server we share.
    pub fn add_friend(&self, uid: &str) {
        match self.shared_servers(uid).first() {
            Some(k) => self.request(k, Request::FriendRequest { user_id: uid.to_string() }),
            None => self.refused("You need to share a server with them (and be connected) to add them."),
        }
    }

    pub fn accept_friend(&self, uid: &str) {
        let keys: Vec<String> = {
            let st = self.shared.state.read_recursive();
            st.servers.iter().filter(|s| s.relations.get(uid) == Some(&RelationKind::Incoming)).map(|s| s.key.clone()).collect()
        };
        for k in keys {
            self.request(&k, Request::FriendAccept { user_id: uid.to_string() });
        }
    }

    /// Declines, cancels or unfriends, everywhere.
    pub fn remove_friend(&self, uid: &str) {
        let keys: Vec<String> = {
            let st = self.shared.state.read_recursive();
            st.servers
                .iter()
                .filter(|s| matches!(s.relations.get(uid), Some(RelationKind::Friend | RelationKind::Incoming | RelationKind::Outgoing)))
                .map(|s| s.key.clone())
                .collect()
        };
        for k in keys {
            self.request(&k, Request::FriendRemove { user_id: uid.to_string() });
        }
    }

    /// Blocks someone on every server we share (and on this PC: their messages fold away).
    pub fn block(&self, uid: &str) {
        self.set_blocked_locally(uid, true);
        for k in self.shared_servers(uid) {
            self.request(&k, Request::Block { user_id: uid.to_string() });
        }
    }

    pub fn unblock(&self, uid: &str) {
        self.set_blocked_locally(uid, false);
        let keys: Vec<String> = {
            let st = self.shared.state.read_recursive();
            st.servers.iter().filter(|s| s.has(FRIENDS_FEATURE) && s.status.is_connected()).map(|s| s.key.clone()).collect()
        };
        for k in keys {
            self.request(&k, Request::Unblock { user_id: uid.to_string() });
        }
    }

    fn set_blocked_locally(&self, uid: &str, on: bool) {
        {
            let mut cfg = self.shared.config.lock();
            if on {
                cfg.blocked.insert(uid.to_string());
            } else {
                cfg.blocked.remove(uid);
            }
            self.shared.save_config_locked(&cfg);
        }
        let mut st = self.shared.state.write();
        if on {
            st.blocked.insert(uid.to_string());
        } else {
            st.blocked.remove(uid);
        }
        drop(st);
        (self.shared.repaint)();
    }

    /// Your profile picture as saved on this PC.
    pub fn my_avatar(&self) -> Option<Vec<u8>> {
        std::fs::read(self.my_avatar_path()).ok()
    }

    /// Where my profile picture is kept on this PC.
    pub fn my_avatar_path(&self) -> std::path::PathBuf {
        self.shared.config_dir.join(AVATAR_FILE)
    }

    pub fn discard_pending(&self, key: &str, channel_id: ChannelId, nonce: &str) {
        if let Some(s) = self.shared.state.write().server_mut(key) {
            if let Some(l) = s.logs.get_mut(&channel_id) {
                l.pending.retain(|p| p.nonce != nonce);
            }
        }
    }

    pub fn edit_message(&self, key: &str, message_id: MessageId, content: &str, cards: Option<sealed::Cards>) {
        let Some(h) = self.handle(key) else { return };
        let (shared, key, content) = (self.shared.clone(), key.to_string(), content.trim().to_string());
        // In the order they're made, whatever one of them waits for.
        let (gone, rx) = tokio::sync::oneshot::channel::<()>();
        let before = {
            let mut changing = self.shared.changing.lock();
            changing.retain(|_, l| still_going(l));
            changing.insert((key.clone(), message_id), rx)
        };
        self.shared.rt.spawn(async move {
            let _gone = gone;
            let cards = match cards {
                Some(make) => tokio::task::spawn_blocking(make).await.unwrap_or_default(),
                None => Vec::new(),
            };
            if let Some(before) = before {
                let _ = tokio::time::timeout(std::time::Duration::from_secs(10), before).await;
            }
            if let Err(e) = sealed::edit(&shared, &key, &h, message_id, content, cards).await {
                shared.state.write().refused(format!("Couldn't change that message: {e}"));
                (shared.repaint)();
            }
        });
    }

    /// Sends a message and waits until the server has it (encrypted where the server
    /// encrypts): for bots, like the Claude connector. Not for the app's own thread.
    pub fn send_wait(&self, key: &str, channel_id: ChannelId, text: &str, reply_to: Option<MessageId>, wait: std::time::Duration) -> Result<()> {
        let h = self.handle(key).ok_or_else(|| anyhow!("Not connected to that server."))?;
        let nonce = pyr_proto::b64::encode(&crypto::random_bytes::<9>());
        let shared = self.shared.clone();
        self.shared
            .rt
            .block_on(async { tokio::time::timeout(wait, sealed::send(&shared, key, &h, channel_id, text.trim().to_string(), reply_to, nonce, Vec::new(), Vec::new(), None, &|_| {})).await })
            .map_err(|_| anyhow!("The server didn't answer in time."))?
            .map_err(|e| anyhow!(e))
    }

    /// Changes a message of mine and waits until the server has it (for bots).
    pub fn edit_wait(&self, key: &str, message_id: MessageId, text: &str, wait: std::time::Duration) -> Result<()> {
        let h = self.handle(key).ok_or_else(|| anyhow!("Not connected to that server."))?;
        let shared = self.shared.clone();
        self.shared
            .rt
            .block_on(async { tokio::time::timeout(wait, sealed::edit(&shared, key, &h, message_id, text.trim().to_string(), Vec::new())).await })
            .map_err(|_| anyhow!("The server didn't answer in time."))?
            .map_err(|e| anyhow!(e))
    }

    /// A page of history, opened (for bots): newest last, and whether there's nothing older.
    pub fn history_wait(&self, key: &str, channel_id: ChannelId, before: Option<MessageId>, limit: u32, wait: std::time::Duration) -> Result<(Vec<Message>, bool)> {
        let h = self.handle(key).ok_or_else(|| anyhow!("Not connected to that server."))?;
        let shared = self.shared.clone();
        self.shared
            .rt
            .block_on(async { tokio::time::timeout(wait, sealed::history(&shared, key, &h, channel_id, (before, 0), limit, wait / 2)).await })
            .map_err(|_| anyhow!("The server didn't answer in time."))?
            .map_err(|e| anyhow!(e))
    }

    pub fn delete_message(&self, key: &str, message_id: MessageId) {
        self.request(key, Request::DeleteMessage { message_id });
    }

    pub fn react(&self, key: &str, message_id: MessageId, emoji: &str, add: bool) {
        if self.handle(key).map(|h| h.connection().is_none()).unwrap_or(true) {
            self.refused("Couldn't react: not connected to that server right now.");
            return;
        }
        // Never silently: if the server says no, say why.
        self.request_then(key, Request::React { message_id, emoji: emoji.to_string(), add }, |shared, ev| {
            if let Event::Error { message, .. } = ev {
                shared.state.write().refused(format!("Couldn't react: {message}"));
            }
        });
    }

    /// Load the newest page (first open) or the next older page.
    pub fn load_history(&self, key: &str, channel_id: ChannelId, older: bool) {
        let before = {
            let mut st = self.shared.state.write();
            let Some(s) = st.server_mut(key) else { return };
            let log = s.logs.entry(channel_id).or_default();
            if log.loading || (older && log.complete) {
                return;
            }
            log.loading = true;
            if older { log.messages.first().map(|m| m.id) } else { None }
        };
        let k = key.to_string();
        let Some(h) = self.handle(key) else {
            if let Some(s) = self.shared.state.write().server_mut(key) {
                s.logs.entry(channel_id).or_default().loading = false;
            }
            return;
        };
        let shared = self.shared.clone();
        let reply = h.request(Request::FetchHistory { channel_id, before, limit: 50 });
        self.shared.rt.spawn(async move {
            let ev = reply.await.unwrap_or_else(|_| Event::error(ErrorCode::Internal, "not connected"));
            let mut st = shared.state.write();
            let mut newest = None;
            if let Event::Error { message, .. } = &ev {
                st.refused(message.clone());
            }
            if let Some(s) = st.server_mut(&k) {
                let dm = s.is_private(channel_id);
                let log = s.logs.entry(channel_id).or_default();
                // (Done, either way: a refusal mustn't leave it loading forever.)
                log.loading = false;
                if let Event::History { messages, complete, .. } = ev {
                    if !older {
                        log.messages.clear();
                        log.loaded = true;
                    }
                    if older || log.messages.is_empty() {
                        log.complete = complete;
                    }
                    for m in messages {
                        log.upsert(m);
                    }
                    if !older {
                        newest = log.messages.last().map(|m| (m.id, dm));
                    }
                }
            }
            drop(st);
            // (Keys that came while the page was on its way.)
            sealed::reopen(&shared, &k, channel_id);
            // Opened before its messages arrived: they're read now that you can see them.
            if let Some((id, dm)) = newest.filter(|_| shared.looking_at(&k, channel_id)) {
                shared.mark_read(&k, channel_id, id, dm);
            }
            (shared.repaint)();
        });
    }

    /// The games' sounds left out (`on`) till they aren't: a game beside the one I'm at is being drawn, and it's not that one I'm to hear. (All but what calls
    /// me there: it's my turn, my time's running out.)
    pub fn hush_games(&self, on: bool) {
        self.games_hushed.store(on, Ordering::Relaxed);
    }

    /// Whether they are just now.
    pub fn games_hushed(&self) -> bool {
        self.games_hushed.load(Ordering::Relaxed)
    }

    /// A poker table's sound (heard here only; through the call when in one), `pan` -1 to 1.
    pub fn play_poker(&self, cue: poker_sfx::Cue, pan: f32, volume: f32) {
        self.play_poker_after(cue, pan, volume, 0.0);
    }

    /// `play_poker`, the sound starting `delay` seconds from now (0.13.28's table puts a hand's
    /// sounds a little apart: the blinds' chips after the deal, an action's after the board's card).
    pub fn play_poker_after(&self, cue: poker_sfx::Cue, pan: f32, volume: f32, delay: f32) {
        if self.games_hushed.load(Ordering::Relaxed) && !cue.calls_me() {
            return;
        }
        let mut pcm = poker_sfx::render(cue, pan);
        let lead = (delay.clamp(0.0, 2.0) * 48_000.0) as usize * 2;
        if lead > 0 {
            pcm.splice(0..0, std::iter::repeat_n(0.0, lead));
        }
        let (games, device) = self.games_volume();
        self.play_poker_pcm(pcm, (games * volume).clamp(0.0, 1.0), device);
    }

    /// Several of a table's sounds at once, each `(cue, pan, volume, delay s)`, mixed into one
    /// clip so they keep their spacing to the sample: played one by one, the second waits behind
    /// the ~40 ms the speakers already hold of the first (an action's knock then came 44 ms after
    /// the board's card it brought, where 0.13.28 lands it with the card's click).
    pub fn play_poker_set(&self, cues: &[(poker_sfx::Cue, f32, f32, f32)]) {
        let hushed = self.games_hushed.load(Ordering::Relaxed);
        let (games, device) = self.games_volume();
        let mut mix: Vec<f32> = Vec::new();
        for &(cue, pan, volume, delay) in cues.iter().filter(|c| !hushed || c.0.calls_me()) {
            let pcm = poker_sfx::render(cue, pan);
            let lead = (delay.clamp(0.0, 2.0) * 48_000.0) as usize * 2;
            if mix.len() < lead + pcm.len() {
                mix.resize(lead + pcm.len(), 0.0);
            }
            let gain = (games * volume).clamp(0.0, 1.0);
            for (o, x) in mix[lead..].iter_mut().zip(pcm) {
                *o += x * gain;
            }
        }
        if !mix.is_empty() {
            self.play_poker_pcm(mix, 1.0, device);
        }
    }

    /// How loud the games are (Pyr's sounds' volume and the games' on top, as 0.13.28 has it),
    /// and where they play.
    fn games_volume(&self) -> (f32, Option<String>) {
        let st = self.shared.state.read_recursive();
        (st.settings.sound_volume * st.settings.games_volume.clamp(0.0, 1.0), st.settings.output_device.clone())
    }

    /// A rendered table sound (48 kHz stereo) at `gain`, heard here only, or through the call
    /// when in one.
    fn play_poker_pcm(&self, pcm: Vec<f32>, gain: f32, device: Option<String>) {
        let pcm: soundboard::Pcm = std::sync::Arc::new(pcm);
        let call = self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref().map(|a| (a.mixer.clone(), c.session)));
        match (call, &self.shared.sfx) {
            (Some((mixer, me)), _) => mixer.lock().play_effect(pcm, gain, me),
            (None, Some(sfx)) => sfx.play_stereo(pcm, device, gain),
            (None, None) => {}
        }
    }

    /// A small sound that comes many times a second (a big win's count ticking): played as
    /// `play_poker`, but in a call, whose mixer keeps six sounds at once and lets the oldest go,
    /// left out while four are playing, so it never pushes out one that matters.
    pub fn play_poker_tick(&self, cue: poker_sfx::Cue, pan: f32, volume: f32) {
        let busy = self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()).is_some_and(|a| a.mixer.lock().effects_count() >= 4);
        if !busy {
            self.play_poker(cue, pan, volume);
        }
    }

    pub fn play_sound(&self, sound: sfx::Sound) {
        self.shared.play(sound);
    }

    /// Plays a sound with these settings (the settings screen's Test button).
    pub fn play_sound_with(&self, sound: sfx::Sound, settings: &Settings) {
        if let Some(sfx) = &self.shared.sfx {
            sfx.play(sound, settings.ember_sounds(), settings.output_device.clone(), settings.sound_volume);
        }
    }

    /// Whether one of Pyr's own boxes to type in has the keys (see `Shared::typing`).
    pub fn set_typing(&self, typing: bool) {
        self.shared.typing.store(typing, Ordering::Relaxed);
    }

    /// The same of the app's `window`th other window, which has the keys (or hasn't any more: another may by now).
    pub fn set_typing_aside(&self, window: u64, typing: bool) {
        let aside = &self.shared.typing_aside;
        if typing {
            aside.store(window, Ordering::Relaxed);
        } else {
            let _ = aside.compare_exchange(window, 0, Ordering::Relaxed, Ordering::Relaxed);
        }
    }

    /// Push to talk's key held in Pyr's own window (the app says, each frame): heard on Wayland,
    /// where nothing else sees it there (see `hotkey::wayland`).
    pub fn set_window_ptt(&self, held: bool) {
        if let Some(p) = &self._ptt {
            p.window.store(held, Ordering::Relaxed);
        }
    }

    /// The program in front that keeps push to talk's key from Pyr, and since how long: it runs as administrator, and Windows lets nobody else hear keys there (0.17.2).
    pub fn ptt_kept(&self) -> Option<(String, std::time::Duration)> {
        self._ptt.as_ref().and_then(|p| p.kept())
    }

    /// On Wayland, what the desktop does with push to talk's key (for the settings); None
    /// elsewhere.
    pub fn ptt_wayland_note(&self) -> Option<hotkey::WaylandNote> {
        self._ptt.as_ref().and_then(|p| p.wayland_note())
    }

    /// Whether the window is in front (see `Shared::window_focused`).
    pub fn set_window_focused(&self, focused: bool) {
        self.shared.window_focused.store(focused, Ordering::Relaxed);
    }

    /// The conversation that's open is scrolled up, away from its newest messages (see `Shared::reading_older`).
    pub fn set_reading_older(&self, older: bool) {
        self.shared.reading_older.store(older, Ordering::Relaxed);
    }

    /// (0.17.1) How something's shown on the desktop (see `Shared::rings`): asked from the engine's own threads, so it shouldn't dawdle.
    pub fn on_note(&self, to: impl Fn(notes::Note) + Send + Sync + 'static) {
        *self.shared.note_to.lock() = Some(Box::new(to));
    }

    /// How to ask the system whether the window is in front, for when the app isn't running
    /// frames (see `Shared::focus_probe`).
    pub fn set_focus_probe(&self, probe: impl Fn() -> Option<bool> + Send + Sync + 'static) {
        *self.shared.focus_probe.lock() = Some(Box::new(probe));
    }

    /// (0.16.25) A notice from the desktop itself (Linux; Windows' come from the icon by the clock).
    #[cfg(target_os = "linux")]
    pub fn desktop_note(&self, title: &str, text: &str) {
        self.shared.rt.spawn(desktop_note::show(title.to_string(), text.to_string()));
    }

    /// (0.16.25) Tells `tell` of a Pyr newer than this one, as a server here says it runs it (from the
    /// engine's own threads: it shouldn't dawdle). At once, if one has been heard of already.
    pub fn on_newer_pyr(&self, tell: impl Fn(&str) + Send + Sync + 'static) {
        let mut n = self.shared.newer_pyr.lock();
        if let Some(v) = &n.1 {
            tell(v);
        }
        n.0 = Some(Box::new(tell));
    }

    /// (0.16.25) Changes how a server's shown on this PC, or what it pings me for; kept here.
    pub fn change_shown(&self, key: &str, change: impl FnOnce(&mut config::Shown)) {
        let shown = {
            let mut cfg = self.shared.config.lock();
            let s = cfg.shown.entry(key.to_string()).or_default();
            change(s);
            if *s == config::Shown::default() {
                cfg.shown.remove(key);
            }
            self.shared.save_config_locked(&cfg);
            cfg.shown.clone()
        };
        self.shared.state.write().shown = shown;
    }

    /// Mutes or unmutes a whole server (`channel` none) or one channel or conversation.
    pub fn set_muted(&self, key: &str, channel: Option<ChannelId>, muted: bool) {
        {
            let mut cfg = self.shared.config.lock();
            match channel {
                None if muted => {
                    cfg.muted_servers.insert(key.to_string());
                }
                None => {
                    cfg.muted_servers.remove(key);
                }
                Some(c) if muted => {
                    cfg.muted_channels.entry(key.to_string()).or_default().insert(c);
                }
                Some(c) => {
                    if let Some(set) = cfg.muted_channels.get_mut(key) {
                        set.remove(&c);
                    }
                }
            }
            self.shared.save_config_locked(&cfg);
        }
        let mut st = self.shared.state.write();
        match channel {
            None if muted => {
                st.muted_servers.insert(key.to_string());
            }
            None => {
                st.muted_servers.remove(key);
            }
            Some(c) if muted => {
                st.muted_channels.insert((key.to_string(), c));
            }
            Some(c) => {
                st.muted_channels.remove(&(key.to_string(), c));
            }
        }
        // (0.17.2) What was new there has nothing more to say, or its mark stayed on the server, the title and the taskbar, and with muted channels out of sight nothing in the list said
        // why. What's to me still does; and in a server that's muted, so do direct messages and groups.
        if muted && let Some(s) = st.server_mut(key) {
            let quiet: Vec<ChannelId> = channel.map_or_else(|| s.channels.iter().map(|c| c.id).collect(), |c| vec![c]);
            for c in quiet.into_iter().filter(|c| s.unread.contains(c) && !s.mentions.contains_key(c)).collect::<Vec<_>>() {
                s.nothing_new(c);
            }
        }
    }

    /// Opens (starting it if needed) the direct message conversation with a member of this
    /// server; `take_opened_dm` then says which to show.
    pub fn open_dm(&self, key: &str, user_id: &str) {
        let known = self.shared.state.read_recursive().server(key).and_then(|s| s.dm_with(user_id)).map(|d| d.id);
        if let Some(id) = known {
            *self.shared.opened_dm.lock() = Some((key.to_string(), id));
            (self.shared.repaint)();
            return;
        }
        let k = key.to_string();
        self.request_then(key, Request::OpenDm { user_id: user_id.to_string() }, move |shared, ev| {
            if let Event::DmOpened { dm } = ev {
                let id = dm.id;
                if let Some(s) = shared.state.write().server_mut(&k) {
                    s.upsert_dm(dm);
                }
                *shared.opened_dm.lock() = Some((k, id));
                (shared.repaint)();
            }
        });
    }

    /// Sends a friend `text` in our direct message (opened first if need be), on a server where
    /// we're friends and that's connected (else any connected server we share): for a game's
    /// invite (0.13.15). Never waits: `done` hears how it went, from the engine's own threads.
    pub fn message_friend(&self, uid: &str, text: String, done: impl FnOnce(Result<(), String>) + Send + 'static) {
        let pick = {
            let st = self.shared.state.read_recursive();
            let ok = |s: &&state::ServerView| s.status.is_connected() && s.has(pyr_proto::control::DMS_FEATURE) && s.members.contains_key(uid);
            st.servers.iter().filter(ok).find(|s| s.relations.get(uid) == Some(&RelationKind::Friend)).or_else(|| st.servers.iter().find(ok)).map(|s| (s.key.clone(), s.dm_with(uid).map(|d| d.id)))
        };
        let Some((key, dm)) = pick else {
            done(Err("they aren't on a server you're connected to".into()));
            return;
        };
        let Some(h) = self.handle(&key) else {
            done(Err("not connected".into()));
            return;
        };
        let shared = self.shared.clone();
        let uid = uid.to_string();
        self.shared.rt.spawn(async move {
            let r = async {
                let dm = match dm {
                    Some(id) => id,
                    None => forward::conversation_with(&shared, &key, &h, &uid).await?,
                };
                let nonce = pyr_proto::b64::encode(&crypto::random_bytes::<9>());
                sealed::send(&shared, &key, &h, dm, text, None, nonce, Vec::new(), Vec::new(), None, &|_| {}).await
            }
            .await;
            done(r);
            (shared.repaint)();
        });
    }

    /// Sends a friend the file at `path` in our direct message (0.17.0: something from the Studio to try), as `message_friend`
    /// does words.
    pub fn file_to_friend(&self, uid: &str, path: PathBuf, done: impl FnOnce(Result<(), String>) + Send + 'static) {
        let pick = {
            let st = self.shared.state.read_recursive();
            let ok = |s: &&state::ServerView| s.status.is_connected() && s.has(pyr_proto::control::DM_FILES_FEATURE) && s.members.contains_key(uid);
            st.servers.iter().filter(ok).find(|s| s.relations.get(uid) == Some(&RelationKind::Friend)).or_else(|| st.servers.iter().find(ok)).map(|s| (s.key.clone(), s.dm_with(uid).map(|d| d.id)))
        };
        let Some((key, dm, h)) = pick.and_then(|(k, dm)| self.handle(&k).map(|h| (k, dm, h))) else {
            // (Not from in here: whoever asked may have hold of the state.)
            self.shared.rt.spawn(async move { done(Err("they aren't on a server you're connected to".into())) });
            return;
        };
        let (shared, uid) = (self.shared.clone(), uid.to_string());
        self.shared.rt.spawn(async move {
            let r = async {
                let dm = match dm {
                    Some(id) => id,
                    None => forward::conversation_with(&shared, &key, &h, &uid).await?,
                };
                dmfiles::send(&shared, &key, h.clone(), dm, path).map(|_| ())
            }
            .await;
            done(r);
            (shared.repaint)();
        });
    }

    pub fn take_opened_dm(&self) -> Option<(String, ChannelId)> {
        self.shared.opened_dm.lock().take()
    }

    /// Nothing in particular is being looked at (the friends list, settings...).
    pub fn clear_active_channel(&self) {
        let left = self.shared.active_view.lock().take();
        if let Some((k, c)) = left {
            self.left_view(&k, c);
        }
    }

    /// Tell the engine what the user is looking at. Its unread markers clear once the window is
    /// in front: what comes in while you're in another window stays unread until you're back
    /// (and what comes while you're away from the PC, or have scrolled up, until you're there).
    pub fn set_active_channel(&self, key: &str, channel_id: ChannelId) {
        let here = (key.to_string(), channel_id);
        let left = self.shared.active_view.lock().replace(here.clone());
        if let Some((k, c)) = left.filter(|l| *l != here) {
            self.left_view(&k, c);
        }
        let there = self.shared.state.read_recursive().at_the_pc();
        if !self.shared.reads(there) {
            return;
        }
        let newest = {
            let mut st = self.shared.state.write();
            let Some(s) = st.server_mut(key) else { return };
            s.unread.remove(&channel_id);
            s.mentions.remove(&channel_id);
            s.logs.get(&channel_id).and_then(|l| l.messages.last().map(|m| m.id))
        };
        if let Some(id) = newest {
            // Saved now, so read messages don't come back as unread after a crash or an update
            // restart.
            self.shared.mark_read(key, channel_id, id, true);
        }
    }

    /// You moved on from a conversation: its "NEW" line goes, once what it marked was seen.
    fn left_view(&self, key: &str, channel_id: ChannelId) {
        let mut st = self.shared.state.write();
        if let Some(s) = st.server_mut(key) {
            if !s.unread.contains(&channel_id) && !s.mentions.contains_key(&channel_id) {
                s.new_since.remove(&channel_id);
            }
        }
    }

    pub fn typing(&self, key: &str, channel_id: ChannelId) {
        if let Some(h) = self.handle(key) {
            h.notify(Request::Typing { channel_id });
        }
    }

    /// A key or the mouse in Pyr's window (the app calls this as they come): you're here.
    /// Away until now, every server hears you're back right away (the moon goes, unless it's
    /// set by hand, and the AFK channel's clock stops).
    pub fn note_activity(&self) {
        self.shared.last_activity_ms.store(pyr_proto::now_ms(), Ordering::Relaxed);
        let st = self.shared.state.read_recursive();
        if st.my_away {
            drop(st);
            idle::wake(&self.shared);
        }
    }

    /// For tests: as if nothing had touched the keyboard or mouse (in Pyr's window, and on the
    /// PC where the system says) for `quiet`, and Pyr looks again now.
    #[doc(hidden)]
    pub fn as_if_away_for(&self, quiet: std::time::Duration) {
        let then = pyr_proto::now_ms() - quiet.as_millis() as i64;
        self.shared.last_activity_ms.store(then, Ordering::Relaxed);
        self.shared.pretend_input_ms.store(then, Ordering::Relaxed);
        idle::wake(&self.shared);
    }

    /// Make sure `uid` is who they say by comparing words with them (through server `key`).
    pub fn compare_words(&self, key: &str, uid: &str) {
        verify::compare_words(&self.shared, key, uid);
    }

    /// Make sure `uid` is who they say by asking them something only they'd know.
    pub fn ask_them(&self, key: &str, uid: &str, question: &str, answer: &str) {
        verify::ask(&self.shared, key, uid, question, answer);
    }

    /// Yes to comparing words someone asked for (handshake `sid`).
    pub fn accept_words(&self, sid: &str) {
        verify::accept_words(&self.shared, sid);
    }

    /// My answer to the question someone asked (handshake `sid`).
    pub fn answer_question(&self, sid: &str, answer: &str) {
        verify::answer(&self.shared, sid, answer);
    }

    /// The words matched (it's them), or they didn't.
    pub fn words_said(&self, sid: &str, matched: bool) {
        verify::words_said(&self.shared, sid, matched);
    }

    /// The answers to their question matched, and only they could know it: it's them.
    pub fn it_is_them(&self, sid: &str) {
        verify::it_is_them(&self.shared, sid);
    }

    /// Not now: the other end hears so.
    pub fn decline_handshake(&self, sid: &str) {
        verify::decline(&self.shared, sid);
    }

    /// Done with a finished handshake's card.
    pub fn dismiss_handshake(&self, sid: &str) {
        verify::dismiss(&self.shared, sid);
    }

    /// No longer count `uid` as made sure of.
    pub fn forget_verified(&self, uid: &str) {
        verify::forget(&self.shared, uid);
    }

    /// The vouches of the people I made sure of, fetched again from server `key` (when someone's
    /// profile opens, say: they may have made sure of more people since).
    pub fn refresh_vouches(&self, key: &str) {
        verify::fetch_vouches(&self.shared, key);
        verify::fetch_vouches_for_me(&self.shared, key);
    }

    /// The ringtone for everyone (`for_uid` none) or for someone, set to `tone` (none: Pyr's
    /// own ring, or for someone, the one for everyone again).
    pub fn set_ringtone(&self, for_uid: Option<&str>, tone: Option<config::Ringtone>) {
        set_ringtone_on(&self.shared, for_uid, tone);
    }

    /// A ringtone from a sound file's samples (48 kHz stereo): the part from `start` to `end`
    /// seconds, evened out in loudness like a soundboard sound and kept in the config folder,
    /// then set (for everyone, or for `for_uid`).
    pub fn add_ringtone_file(&self, for_uid: Option<String>, name: &str, pcm: Arc<Vec<f32>>, start: f32, end: f32) {
        let shared = self.shared.clone();
        let name = name.trim().chars().take(64).collect::<String>();
        self.shared.rt.spawn(async move {
            let dir = shared.config_dir.join(ring::RINGS_DIR);
            let made = tokio::task::spawn_blocking(move || -> anyhow::Result<String> {
                let cut = soundboard::prepare(&pcm, start, end);
                let file = soundboard::encode(&cut)?;
                std::fs::create_dir_all(&dir)?;
                let id = format!("{}.ings", &pyr_proto::release::sha256_hex(&file)[..16]);
                std::fs::write(dir.join(&id), &file)?;
                Ok(id)
            })
            .await;
            match made {
                Ok(Ok(file)) => {
                    let tone = config::Ringtone { name: name.clone(), sound: None, file };
                    set_ringtone_on(&shared, for_uid.as_deref(), Some(tone));
                    shared.state.write().toast(format!("Ringtone set: {name}"), false);
                }
                Ok(Err(e)) => shared.state.write().toast(format!("Couldn't make that a ringtone: {e:#}"), true),
                Err(e) => shared.state.write().toast(format!("Couldn't make that a ringtone: {e}"), true),
            }
            (shared.repaint)();
        });
    }

    /// Hear a ringtone once (none: the default, Sunrise), whatever Do Not Disturb says.
    pub fn preview_ringtone(&self, tone: Option<config::Ringtone>) {
        let Some(sfx) = self.shared.sfx.as_ref() else { return };
        let (ember, device, volume) = {
            let st = self.shared.state.read_recursive();
            (st.settings.ember_sounds(), st.settings.output_device.clone(), st.settings.sound_volume)
        };
        // (None: the default, Sunrise.)
        let t = tone.unwrap_or_else(ring::default_ringtone);
        if t.is_pyr_ring() {
            sfx.play(sfx::Sound::Ring, ember, device, volume);
            return;
        }
        if let Some(pcm) = ring::clip(&self.shared, &t) {
            sfx.play_ring_clip(pcm, device, volume * t.sound.as_ref().map(|s| s.volume).unwrap_or(1.0));
            return;
        }
        let shared = self.shared.clone();
        ring::warm(&shared, &t);
        self.shared.rt.spawn(async move {
            // (Fetched in a moment, the first time.)
            for _ in 0..40 {
                if let Some(pcm) = ring::clip(&shared, &t) {
                    if let Some(sfx) = shared.sfx.as_ref() {
                        sfx.play_ring_clip(pcm, device, volume * t.sound.as_ref().map(|s| s.volume).unwrap_or(1.0));
                    }
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
            shared.state.write().toast(format!("Couldn't play {}", t.name), true);
            (shared.repaint)();
        });
    }

    /// My status, from my status menu or the tray icon's (see `idle::Status`): Idle, Do Not
    /// Disturb and Invisible set together, so no server hears what's in between.
    pub fn set_status(&self, status: idle::Status) {
        use idle::Status;
        let (by_hand, dnd, invisible) = (status == Status::Idle, status == Status::Dnd, status == Status::Invisible);
        {
            let mut cfg = self.shared.config.lock();
            (cfg.settings.idle_by_hand, cfg.settings.dnd, cfg.settings.invisible) = (by_hand, dnd, invisible);
            self.shared.save_config_locked(&cfg);
        }
        {
            let mut st = self.shared.state.write();
            (st.settings.idle_by_hand, st.settings.dnd, st.settings.invisible) = (by_hand, dnd, invisible);
        }
        if !by_hand {
            // Choosing it was using Pyr.
            self.shared.last_activity_ms.store(pyr_proto::now_ms(), Ordering::Relaxed);
        }
        tracing::info!("status: {status:?}");
        idle::wake(&self.shared);
        (self.shared.repaint)();
    }

    /// (0.16.25) What I say is going on, shown to people by my name on every server that knows of it: some
    /// words and emoji, till `until` (ms since 1970; none: till I take it away), or nothing (none, or
    /// nothing left of it once it's cleaned). Kept, so it's there again the next time Pyr starts.
    pub fn say_custom_status(&self, text: Option<&str>, until: Option<i64>) {
        idle::set_custom(&self.shared, text.and_then(|t| CustomStatus::new(t, until)));
        idle::wake(&self.shared);
        (self.shared.repaint)();
    }

    /// My status (see `idle::Status`).
    pub fn status(&self) -> idle::Status {
        idle::Status::of(&self.shared.state.read_recursive().settings)
    }

    /// Do Not Disturb, on or off (it stays until you change it): see `Settings::dnd`.
    pub fn set_dnd(&self, on: bool) {
        {
            let mut cfg = self.shared.config.lock();
            cfg.settings.dnd = on;
            self.shared.save_config_locked(&cfg);
        }
        self.shared.state.write().settings.dnd = on;
        idle::wake(&self.shared);
        (self.shared.repaint)();
    }

    /// Say you're idle yourself (it stays until you say otherwise), or go back to Pyr
    /// working it out from the keyboard and mouse.
    pub fn set_idle_by_hand(&self, on: bool) {
        let settings = {
            let mut cfg = self.shared.config.lock();
            cfg.settings.idle_by_hand = on;
            self.shared.save_config_locked(&cfg);
            cfg.settings.clone()
        };
        self.shared.state.write().settings.idle_by_hand = settings.idle_by_hand;
        if !on {
            // Choosing it was using Pyr.
            self.shared.last_activity_ms.store(pyr_proto::now_ms(), Ordering::Relaxed);
        }
        idle::wake(&self.shared);
    }

    // --------------------------------------------------------------- admin

    pub fn create_channel(&self, key: &str, name: &str, kind: ChannelKind) {
        self.create_channel_with(key, name, kind, false, Vec::new());
    }

    /// A new channel, private from the start (only `view_roles`, admins and the owner see it)
    /// if `private`.
    pub fn create_channel_with(&self, key: &str, name: &str, kind: ChannelKind, private: bool, view_roles: Vec<RoleId>) {
        let view_roles = if private { view_roles } else { Vec::new() };
        self.request(key, Request::CreateChannel { name: name.to_string(), kind, private, view_roles });
    }

    /// Who can see a channel, and who can send messages in it (like Discord's channel
    /// permissions; needs Manage channels).
    pub fn set_channel_access(&self, key: &str, channel_id: ChannelId, private: bool, view_roles: Vec<RoleId>, read_only: bool, post_roles: Vec<RoleId>) {
        let view_roles = if private { view_roles } else { Vec::new() };
        let post_roles = if read_only { post_roles } else { Vec::new() };
        self.request(key, Request::SetChannelAccess { channel_id, private, view_roles, read_only, post_roles });
    }

    pub fn update_channel(&self, key: &str, channel_id: ChannelId, name: Option<String>, topic: Option<String>) {
        self.request(key, Request::UpdateChannel { channel_id, name, topic });
    }

    pub fn delete_channel(&self, key: &str, channel_id: ChannelId) {
        self.request(key, Request::DeleteChannel { channel_id });
    }

    /// Mutes (or unmutes) my screen share's sound from my end; the picture goes on.
    pub fn set_stream_muted(&self, muted: bool) {
        if let Some(c) = self.shared.call.lock().as_mut() {
            c.set_stream_muted(muted);
        }
        self.shared.refresh_call_view();
    }

    /// Drags a channel into place: just above `before`, or last (see `Request::MoveChannel`).
    /// It moves here at once, and stays there once the server says so.
    pub fn move_channel(&self, key: &str, channel_id: ChannelId, before: Option<ChannelId>) {
        if let Some(s) = self.shared.state.write().servers.iter_mut().find(|s| s.key == key) {
            if let Some(kind) = s.channels.iter().find(|c| c.id == channel_id).map(|c| c.kind) {
                let mut ids: Vec<ChannelId> = s.channels.iter().filter(|c| c.kind == kind && c.id != channel_id).map(|c| c.id).collect();
                let at = before.and_then(|b| ids.iter().position(|i| *i == b)).unwrap_or(ids.len());
                ids.insert(at, channel_id);
                for c in s.channels.iter_mut() {
                    if let Some(p) = ids.iter().position(|i| *i == c.id) {
                        c.position = p as i32;
                    }
                }
                s.channels.sort_by_key(|c| (matches!(c.kind, ChannelKind::Voice), c.position, c.id));
            }
        }
        self.request(key, Request::MoveChannel { channel_id, before });
    }

    /// An invite for the Invite dialog (`ServerView::invite`): one of mine with the same
    /// settings if it still works (servers since 0.8.0), else a new one. `expires_secs`: None
    /// never runs out; `max_uses`: None has no limit.
    pub fn create_invite(&self, key: &str, max_uses: Option<u32>, expires_secs: Option<u64>) {
        self.make_invite(key, max_uses, expires_secs, true);
    }

    /// Like [`Engine::create_invite`]; `reuse` false always makes a new one (Generate a new
    /// link).
    pub fn make_invite(&self, key: &str, max_uses: Option<u32>, expires_secs: Option<u64>, reuse: bool) {
        if let Some(s) = self.shared.state.write().server_mut(key) {
            s.invite = None;
            s.invite_error = None;
        }
        let k = key.to_string();
        self.request_then_or(key, Request::CreateInvite { max_uses, expires_secs, reuse }, move |shared, r| {
            if let Some(s) = shared.state.write().server_mut(&k) {
                match r {
                    Ok(Event::InviteCreated { code, link, short, short_problem, expires_at, max_uses: most, uses, vanity, vanity_link }) => {
                        s.invite = Some(MadeInvite {
                            code,
                            // (Servers before 0.3.0 hand out the long form.)
                            link: InviteLink::shorten(&link),
                            short,
                            short_problem,
                            expires_at,
                            max_uses: most,
                            uses,
                            asked: (max_uses, expires_secs),
                            vanity,
                            vanity_link: vanity_link.map(|l| InviteLink::shorten(&l)),
                            chosen: !reuse,
                        });
                    }
                    Ok(_) => {}
                    Err(e) => s.invite_error = Some(e),
                }
            }
            (shared.repaint)();
        });
    }

    /// The invites that still work, for Server Settings → Invites (`ServerView::invites`):
    /// everyone's if I can manage the server, else mine.
    pub fn list_invites(&self, key: &str) {
        let k = key.to_string();
        self.request_then_or(key, Request::ListInvites {}, move |shared, r| store_invites(shared, &k, r));
    }

    /// Server Settings → Audit log (`ServerView::audit`): the newest entries, only `by`'s or only
    /// `action`s if given; `older`, the next page after those shown.
    pub fn audit_log(&self, key: &str, by: Option<UserId>, action: Option<AuditAction>, older: bool) {
        let before = {
            let mut st = self.shared.state.write();
            let Some(s) = st.server_mut(key) else { return };
            let a = s.audit.get_or_insert_with(Default::default);
            let before = if older { a.entries.last().map(|e| e.id) } else { None };
            if older && (before.is_none() || a.by != by || a.action != action) {
                return;
            }
            if !older {
                // (Another filter: what was shown goes at once, so nothing reads as theirs.)
                if a.by != by || a.action != action {
                    a.entries.clear();
                    a.more = false;
                }
                a.by = by.clone();
                a.action = action;
            }
            a.loading = true;
            before
        };
        (self.shared.repaint)();
        let k = key.to_string();
        let asked = (by.clone(), action);
        self.request_then_or(key, Request::AuditLog { before, by, action }, move |shared, r| {
            if let Some(s) = shared.state.write().server_mut(&k) {
                let a = s.audit.get_or_insert_with(Default::default);
                // An answer for what's no longer shown is let go.
                let current = (a.by.clone(), a.action) == asked && (before.is_none() || a.entries.last().map(|e| e.id) == before);
                match r {
                    Ok(Event::AuditLog { entries, more }) if current => {
                        if before.is_some() {
                            a.entries.extend(entries);
                        } else {
                            a.entries = entries;
                        }
                        a.more = more;
                        a.loading = false;
                        s.audit_error = None;
                    }
                    Ok(_) => {}
                    Err(e) => {
                        a.loading = false;
                        s.audit_error = Some(e);
                    }
                }
            }
            (shared.repaint)();
        });
    }

    /// Takes an invite back (mine, or anyone's if I can manage the server).
    pub fn revoke_invite(&self, key: &str, code: &str) {
        let (k, c) = (key.to_string(), code.to_string());
        self.request_then_or(key, Request::RevokeInvite { code: code.to_string() }, move |shared, r| {
            if let Some(s) = shared.state.write().server_mut(&k) {
                match r {
                    Err(e) => s.invites_error = Some(e),
                    Ok(_) => {
                        s.invites_error = None;
                        if let Some(v) = s.invites.as_mut() {
                            v.invites.retain(|i| i.code != c);
                        }
                        // The Invite dialog makes a new one next time.
                        if s.invite.as_ref().is_some_and(|i| i.code == c) {
                            s.invite = None;
                        }
                    }
                }
            }
            (shared.repaint)();
        });
    }

    /// The community's own short link, `https://pyr.gg/<code>` (the owner; None takes it
    /// away). The answer (or why not) lands in `ServerView::invites` / `invites_error`.
    pub fn set_vanity(&self, key: &str, code: Option<String>) {
        let k = key.to_string();
        self.request_then_or(key, Request::SetVanity { code }, move |shared, r| store_invites(shared, &k, r));
    }

    /// Whether the server lists its invites at pyr.gg (the owner).
    pub fn set_short_links(&self, key: &str, on: bool) {
        let k = key.to_string();
        self.request_then_or(key, Request::SetShortLinks { on }, move |shared, r| store_invites(shared, &k, r));
    }

    /// The Claude connector on this PC ([`claude_dir`]): Claude's member id once it has run (it
    /// makes Claude's identity then, and writes the id in [`CLAUDE_MEMBER_ID`]), and how many
    /// invites wait for it to pick them up. Looked up at most every couple of seconds.
    pub fn claude_connector(&self) -> (Option<String>, usize) {
        let mut seen = self.shared.claude_seen.lock();
        if seen.0.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(2)) {
            let dir = claude_dir(&self.shared.config_dir);
            let uid = std::fs::read_to_string(dir.join(CLAUDE_MEMBER_ID))
                .ok()
                .map(|t| t.trim().to_string())
                .filter(|u| pyr_proto::b64::decode_array::<32>(u).is_some());
            let waiting = std::fs::read_dir(claude_inbox(&self.shared.config_dir))
                .map(|d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "link")).count())
                .unwrap_or(0);
            *seen = (Some(std::time::Instant::now()), uid, waiting);
        }
        (seen.1.clone(), seen.2)
    }

    /// A link that adds one bot ([`BOTS_FEATURE`]; needs Manage server), for Server Settings →
    /// Bots (`ServerView::last_bot_invite`).
    pub fn create_bot_invite(&self, key: &str) {
        let k = key.to_string();
        self.request_then(key, Request::CreateBotInvite {}, move |shared, ev| {
            if let Event::InviteCreated { link, .. } = ev {
                if let Some(s) = shared.state.write().server_mut(&k) {
                    s.last_bot_invite = Some(link);
                }
                (shared.repaint)();
            }
        });
    }

    /// Adds Claude to a server: a bot invite for the Claude connector on this PC
    /// ([`claude_inbox`]), which joins with it right away if it's running (the Claude app
    /// starts it), or the next time it runs.
    pub fn add_claude(&self, key: &str) {
        self.request_then(key, Request::CreateBotInvite {}, move |shared, ev| {
            if let Event::InviteCreated { link, code, .. } = ev {
                let inbox = claude_inbox(&shared.config_dir);
                let file = inbox.join(format!("{}.link", code.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>()));
                let mut st = shared.state.write();
                match std::fs::create_dir_all(&inbox).and_then(|_| std::fs::write(&file, link.as_bytes())) {
                    Ok(()) => st.toast("Claude is on its way: it joins as soon as the Claude connector runs (the Claude app starts it).", false),
                    Err(e) => st.toast(format!("Couldn't hand Claude its invite: {e}"), true),
                }
                drop(st);
                (shared.repaint)();
            }
        });
    }

    /// Server mute someone in voice, or unmute them (a moderator, `perm::MUTE_MEMBERS`).
    pub fn server_mute(&self, key: &str, user_id: &str, muted: bool) {
        self.request(key, Request::ServerMute { user_id: user_id.into(), muted });
    }

    /// Server deafen someone in voice, or undeafen them (`perm::DEAFEN_MEMBERS`).
    pub fn server_deafen(&self, key: &str, user_id: &str, deafened: bool) {
        self.request(key, Request::ServerDeafen { user_id: user_id.into(), deafened });
    }

    /// Move someone in voice to another voice channel (`perm::MOVE_MEMBERS`, `MOVE_FEATURE`).
    pub fn move_member(&self, key: &str, user_id: &str, channel_id: ChannelId) {
        self.request(key, Request::MoveMember { user_id: user_id.into(), channel_id });
    }

    /// The AFK channel, how long away before the move there and what it does to whoever's in it (None:
    /// off).
    pub fn set_afk(&self, key: &str, channel: Option<ChannelId>, minutes: u32, does: AfkDoes) {
        self.request(key, Request::SetAfk { channel_id: channel, minutes, does: Some(does) });
    }

    pub fn kick(&self, key: &str, user_id: &str, ban: bool) {
        let req = if ban { Request::Ban { user_id: user_id.into() } } else { Request::Kick { user_id: user_id.into() } };
        self.request(key, req);
    }

    pub fn set_role(&self, key: &str, user_id: &str, role: Role) {
        self.request(key, Request::SetRole { user_id: user_id.into(), role });
    }

    pub fn update_server(&self, key: &str, name: Option<String>, description: Option<String>) {
        self.request(key, Request::UpdateServer { name, description });
    }

    pub fn set_display_name(&self, name: &str) {
        let Some(name) = clean_name(name, 32) else { return };
        {
            let mut cfg = self.shared.config.lock();
            cfg.display_name = name.clone();
            self.shared.save_config_locked(&cfg);
        }
        self.shared.state.write().my_name = name.clone();
        let keys: Vec<String> = self.shared.servers.lock().keys().cloned().collect();
        for k in keys {
            self.request(&k, Request::UpdateProfile { name: name.clone() });
        }
    }

    // --------------------------------------------------------------- voice

    pub fn join_voice(&self, key: &str, channel_id: ChannelId) {
        self.join_voice_with(key, channel_id, AfterJoin::default());
    }

    /// Join a voice channel (or a direct message's call), then do `after`.
    fn join_voice_with(&self, key: &str, channel_id: ChannelId, after: AfterJoin) {
        if !self.in_call() {
            rest::before_a_call();
        }
        join_voice_on(&self.shared, key, channel_id, after);
    }

    /// The offer to turn the camera or screen share back on after a drop: done with (`camera`,
    /// `screen`: which part).
    pub fn settle_resume_offer(&self, camera: bool, screen: bool) {
        let mut st = self.shared.state.write();
        if let Some(o) = st.resume_offer.as_mut() {
            o.camera &= !camera;
            o.screen &= !screen;
            if !o.camera && !o.screen {
                st.resume_offer = None;
            }
        }
        drop(st);
        (self.shared.repaint)();
    }

    pub fn leave_voice(&self) {
        leave_voice_on(&self.shared);
    }

    // ------------------------------------------- calls in direct messages and groups

    /// Call the others in a direct message or group (see `DM_CALLS_FEATURE`): join its call
    /// and ring them (`video`: with the camera on). If someone's in the call already, this
    /// just joins them; if we're in it already, it rings them again.
    pub fn start_dm_call(&self, key: &str, channel_id: ChannelId, video: bool) {
        self.start_private_call(key, channel_id, video, None);
    }

    /// Starts a call (`moved_from`: carried over from that conversation's call).
    fn start_private_call(&self, key: &str, channel_id: ChannelId, video: bool, moved_from: Option<ChannelId>) {
        let (to, someone_in, in_it, camera_on) = {
            let st = self.shared.state.read_recursive();
            let Some(s) = st.server(key) else { return };
            let to = s.others_in(channel_id, &st.my_uid);
            if to.is_empty() {
                return;
            }
            let someone = s.voice_in(channel_id).iter().any(|p| to.contains(&p.user_id));
            let call = st.call.as_ref().filter(|c| c.server_key == key && c.channel_id == channel_id);
            (to, someone, call.is_some(), call.is_some_and(|c| c.camera_on))
        };
        let ring = !someone_in || moved_from.is_some();
        {
            let mut st = self.shared.state.write();
            // Their call ringing here: calling them back is answering it.
            st.incoming_calls.retain(|c| !(c.server_key == key && c.channel_id == channel_id));
            st.outgoing_call = (!someone_in).then(|| OutgoingCall {
                server_key: key.to_string(),
                channel_id,
                to,
                declined: Vec::new(),
                video,
                since: std::time::Instant::now(),
                state: RingState::Ringing,
            });
        }
        if in_it {
            if ring {
                self.request(key, Request::Ring { channel_id, video, moved_from });
            }
            if video && !camera_on {
                self.start_camera();
            }
        } else {
            self.join_voice_with(key, channel_id, AfterJoin { ring: ring.then_some(video), camera: video, moved_from });
        }
        if !someone_in {
            ring::ensure(&self.shared);
        }
        (self.shared.repaint)();
    }

    /// Ring them again, after they declined or didn't answer.
    pub fn ring_again(&self) {
        let o = {
            let mut st = self.shared.state.write();
            let Some(o) = st.outgoing_call.as_mut() else { return };
            o.state = RingState::Ringing;
            o.declined.clear();
            o.since = std::time::Instant::now();
            o.clone()
        };
        self.request(&o.server_key, Request::Ring { channel_id: o.channel_id, video: o.video, moved_from: None });
        ring::ensure(&self.shared);
        (self.shared.repaint)();
    }

    /// Answer a call ringing here, or join one going on in a conversation (`video`: with the
    /// camera on).
    pub fn answer_call(&self, key: &str, channel_id: ChannelId, video: bool) {
        self.shared.state.write().incoming_calls.retain(|c| !(c.server_key == key && c.channel_id == channel_id));
        self.join_voice_with(key, channel_id, AfterJoin { ring: None, camera: video, moved_from: None });
        (self.shared.repaint)();
    }

    /// Don't answer a call ringing here: it stops ringing (on your other devices too), and the
    /// caller sees you declined.
    /// Invite someone to the voice channel I'm in here (0.13.6): they get a card with Join.
    pub fn invite_to_voice(&self, key: &str, user_id: &str) {
        self.request(key, Request::InviteToVoice { user_id: user_id.to_string() });
    }

    /// Done with an invite to a voice channel (joined, or Not now).
    pub fn dismiss_voice_invite(&self, key: &str, channel_id: ChannelId, from: &str) {
        if let Some(s) = self.shared.state.write().server_mut(key) {
            s.voice_invites.retain(|i| !(i.0 == channel_id && i.1 == from));
        }
        (self.shared.repaint)();
    }

    /// An invite to a table answered (or gone): forgotten.
    pub fn dismiss_table_invite(&self, key: &str, table: pyr_poker::net::TableRef, from: &str) {
        if let Some(s) = self.shared.state.write().server_mut(key) {
            s.poker.table_invites.retain(|i| !(i.0 == table && i.1 == from));
        }
    }

    pub fn decline_call(&self, key: &str, channel_id: ChannelId) {
        self.shared.state.write().incoming_calls.retain(|c| !(c.server_key == key && c.channel_id == channel_id));
        self.request(key, Request::DeclineCall { channel_id });
        (self.shared.repaint)();
    }

    // ------------------------------------------------------------ groups

    /// Start a group with these people (see `GROUPS_FEATURE`); `take_opened_dm` then says to
    /// show it. `call`: and call them there, with video or not. Started from a direct
    /// message's call (`from`), that call moves to the group: we go, and so does whoever's
    /// still in it with us.
    pub fn create_group(&self, key: &str, members: Vec<UserId>, call: Option<bool>, from: Option<ChannelId>) {
        let k = key.to_string();
        let Some(h) = self.handle(key) else { return };
        let shared = self.shared.clone();
        self.shared.rt.spawn(async move {
            match h.request(Request::CreateGroup { members }).await {
                Ok(Event::GroupUpserted { group }) => {
                    let id = group.id;
                    if let Some(s) = shared.state.write().server_mut(&k) {
                        s.upsert_group(group);
                    }
                    *shared.opened_dm.lock() = Some((k.clone(), id));
                    if let Some(video) = call {
                        *shared.call_group.lock() = Some((k, id, video, from));
                    }
                    (shared.repaint)();
                }
                Ok(Event::Error { message, .. }) => {
                    shared.state.write().refused(message);
                    (shared.repaint)();
                }
                _ => {}
            }
        });
    }

    /// A group made by `create_group` to call in: the call starts (from the app's frames).
    pub fn take_group_call(&self) {
        let todo = self.shared.call_group.lock().take();
        if let Some((key, id, video, from)) = todo {
            self.start_private_call(&key, id, video, from);
        }
    }

    /// Adds people to a group; `ring`: we're in its call, so ring them into it (once they're
    /// in: if adding them is refused, nobody rings).
    pub fn add_to_group(&self, key: &str, channel_id: ChannelId, members: Vec<UserId>, ring: bool) {
        let Some(h) = self.handle(key) else { return };
        let (shared, k) = (self.shared.clone(), key.to_string());
        let added = h.request(Request::AddToGroup { channel_id, members: members.clone() });
        self.shared.rt.spawn(async move {
            match added.await {
                Ok(Event::Error { message, .. }) => {
                    shared.state.write().refused(message);
                    (shared.repaint)();
                    return;
                }
                Ok(_) => {}
                Err(_) => return,
            }
            if !ring || !shared.state.read_recursive().call.as_ref().is_some_and(|c| c.server_key == k && c.channel_id == channel_id) {
                return;
            }
            shared.state.write().outgoing_call = Some(OutgoingCall {
                server_key: k.clone(),
                channel_id,
                to: members,
                declined: Vec::new(),
                video: false,
                since: std::time::Instant::now(),
                state: RingState::Ringing,
            });
            ring::ensure(&shared);
            if let Ok(Event::Error { message, .. }) = h.request(Request::Ring { channel_id, video: false, moved_from: None }).await {
                let mut st = shared.state.write();
                st.refused(message);
                if st.outgoing_call.as_ref().is_some_and(|o| o.server_key == k && o.channel_id == channel_id) {
                    st.outgoing_call = None;
                }
            }
            (shared.repaint)();
        });
    }

    pub fn leave_group(&self, key: &str, channel_id: ChannelId) {
        // Out of its call first.
        let in_it = self.shared.state.read_recursive().call.as_ref().is_some_and(|c| c.server_key == key && c.channel_id == channel_id);
        if in_it {
            self.leave_voice();
        }
        self.request(key, Request::LeaveGroup { channel_id });
    }

    pub fn rename_group(&self, key: &str, channel_id: ChannelId, name: &str) {
        self.request(key, Request::RenameGroup { channel_id, name: name.to_string() });
    }

    pub fn set_mute(&self, muted: bool) {
        {
            let mut p = self.shared.voice_prefs.lock();
            p.0 = muted;
            if !muted {
                p.1 = false;
            }
        }
        self.shared.apply_voice_prefs();
    }

    pub fn set_deafen(&self, deafened: bool) {
        self.shared.voice_prefs.lock().1 = deafened;
        self.shared.apply_voice_prefs();
    }

    /// Back up a server I own now (see `backup.rs`); progress shows in `AppState::backups`.
    pub fn backup_now(&self, key: &str) {
        let (shared, key) = (self.shared.clone(), key.to_string());
        self.shared.rt.spawn(async move {
            match backup::run(shared.clone(), key.clone()).await {
                Ok(i) => {
                    let files = match i.files {
                        0 => String::new(),
                        1 => ", with the file on it".into(),
                        n => format!(", with the {n} files on it"),
                    };
                    shared.state.write().toast(format!("Backed up {}{files}.", i.name), false);
                }
                // (One's being made: it says how it goes.)
                Err(e) if e.is::<backup::Already>() => {}
                Err(e) => backup::say(&shared, &key, e).await,
            }
            (shared.repaint)();
        });
    }

    /// Looks at what there is of a server's backups; what's found is in `AppState::backups`. (The drive takes its time, some more
    /// than others: it's not waited for here.)
    pub fn look_at_backup(&self, key: &str) {
        let (shared, key) = (self.shared.clone(), key.to_string());
        self.shared.rt.spawn(async move {
            backup::look_again(&shared, &key).await;
        });
    }

    /// Where backups of this server go.
    pub fn backup_folder(&self, key: &str) -> std::path::PathBuf {
        let name = self.shared.state.read_recursive().server(key).map(|s| s.info.name.clone()).unwrap_or_default();
        backup::folder(&self.shared, key, &name)
    }

    /// Send a Pyr bug report (see `bugs.rs`). How it goes shows in `AppState::bug_send`, with
    /// a thank-you notice once it's sent; a report that doesn't go is logged, and the app keeps
    /// its text. `turn_on`: the bug server, when it's one of my servers and I'm its owner:
    /// switch collecting on there first.
    /// Sends an idea for Pyr (a feature request) to the same place bug reports go. One the same
    /// as an idea already there counts as one more asking for it, and says so.
    pub fn suggest_idea(&self, title: &str, body: &str) {
        let shared = self.shared.clone();
        let report = pyr_proto::control::BugReport {
            title: title.trim().to_string(),
            body: body.trim().to_string(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            os: bugs::os_name(),
            log: String::new(),
            kind: pyr_proto::control::ReportKind::Idea,
        };
        self.shared.rt.spawn(async move {
            let r = bugs::send_report(shared.clone(), report).await;
            let mut st = shared.state.write();
            match r {
                Ok(None) => st.toast("Thanks! Your idea was sent.", false),
                Ok(Some(title)) => st.toast(format!("Thanks! Someone had the same idea already (“{title}”), so yours was added to it: it now counts one more."), false),
                Err(e) => {
                    warn!("idea not sent: {e:#}");
                    st.toast(format!("Your idea wasn't sent: {e:#}"), true);
                }
            }
            drop(st);
            (shared.repaint)();
        });
    }

    pub fn report_bug(&self, title: &str, body: &str, include_log: bool, turn_on: Option<&str>) {
        let shared = self.shared.clone();
        let report = pyr_proto::control::BugReport {
            title: title.trim().to_string(),
            body: body.trim().to_string(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            os: bugs::os_name(),
            log: if include_log { bugs::log_tail(&shared, pyr_proto::control::BUG_LOG_MAX - 1000) } else { String::new() },
            kind: Default::default(),
        };
        let mine = turn_on.and_then(|k| self.handle(k));
        shared.state.write().bug_send = BugSend::Sending;
        self.shared.rt.spawn(async move {
            let r = async {
                if let Some(h) = mine {
                    let answer = tokio::time::timeout(std::time::Duration::from_secs(15), h.request(Request::SetBugReports { on: true })).await;
                    match answer {
                        Ok(Ok(Event::Ok)) => {}
                        Ok(Ok(Event::Error { message, .. })) => anyhow::bail!("couldn't switch on collecting: {message}"),
                        _ => anyhow::bail!("your server didn't answer when asked to collect bug reports"),
                    }
                }
                bugs::send(shared.clone(), report).await
            }
            .await;
            let mut st = shared.state.write();
            match r {
                Ok(()) => {
                    st.bug_send = BugSend::Sent;
                    st.toast("Thanks! Your bug report was sent.", false);
                }
                Err(e) => {
                    let message = format!("{e:#}");
                    warn!("bug report not sent: {message}");
                    st.bug_send = BugSend::Failed { not_collecting: bugs::is_not_collecting(&message), message };
                }
            }
            st.bug_sends_done += 1;
            drop(st);
            (shared.repaint)();
        });
    }

    /// Owner only: a server's bug reports, into `AppState::bugs`.
    pub fn list_bugs(&self, key: &str) {
        let k = key.to_string();
        self.request_then(key, Request::ListBugs, move |shared, ev| match ev {
            Event::Bugs { mut reports } => {
                bugs::sort(&mut reports);
                let name = shared.state.read().server(&k).map(|s| s.info.name.clone()).unwrap_or_default();
                bugs::save_approved(shared, &k, &name, &reports);
                shared.state.write().bugs.insert(k, reports);
            }
            Event::Error { message, .. } => shared.state.write().refused(message),
            _ => {}
        });
    }

    /// Owner only: approve (for fixing), reject or mark fixed.
    pub fn set_bug_status(&self, key: &str, id: i64, status: pyr_proto::control::BugStatus) {
        let changed = {
            let mut st = self.shared.state.write();
            let name = st.server(key).map(|s| s.info.name.clone()).unwrap_or_default();
            st.bugs.get_mut(key).map(|list| {
                if let Some(b) = list.iter_mut().find(|b| b.id == id) {
                    b.status = status;
                }
                (name, list.clone())
            })
        };
        // What's approved now, for Claude (see `bugs::save_approved`).
        if let Some((name, list)) = changed {
            bugs::save_approved(&self.shared, key, &name, &list);
        }
        self.request_then(key, Request::SetBugStatus { id, status }, move |shared, ev| {
            if let Event::Error { message, .. } = ev {
                shared.state.write().refused(format!("Couldn't change the report: {message}"));
            }
        });
    }

    /// Owner only: collect Pyr bug reports on this server, or stop.
    pub fn set_bug_reports(&self, key: &str, on: bool) {
        self.request_then(key, Request::SetBugReports { on }, move |shared, ev| {
            if let Event::Error { message, .. } = ev {
                shared.state.write().refused(message);
            }
        });
    }

    /// Send a plugin in for the Pyr Library (see `plugins.rs`). How it goes shows in
    /// `AppState::plugin_send`, like a bug report. `turn_on`: the library server, when it's
    /// mine: switch collecting on there first.
    pub fn submit_plugin(&self, mut submission: pyr_proto::control::PluginSubmission, turn_on: Option<&str>) {
        let shared = self.shared.clone();
        submission.app_version = env!("CARGO_PKG_VERSION").to_string();
        let what = if submission.kind == pyr_proto::control::SKIN_KIND { "skin" } else { "app" };
        let mine = turn_on.and_then(|k| self.handle(k));
        shared.state.write().plugin_send = BugSend::Sending;
        self.shared.rt.spawn(async move {
            let r = async {
                if let Some(h) = mine {
                    let answer = tokio::time::timeout(std::time::Duration::from_secs(15), h.request(Request::SetPluginSubmissions { on: true })).await;
                    match answer {
                        Ok(Ok(Event::Ok)) => {}
                        Ok(Ok(Event::Error { message, .. })) => anyhow::bail!("couldn't switch on collecting: {message}"),
                        _ => anyhow::bail!("your server didn't answer when asked to collect apps"),
                    }
                }
                plugins::send(shared.clone(), submission).await
            }
            .await;
            let mut st = shared.state.write();
            match r {
                Ok(id) => {
                    st.plugin_send = BugSend::Sent;
                    st.plugin_sent = (id > 0).then_some(id);
                    let number = if id > 0 { format!(" as #{id}") } else { String::new() };
                    st.toast(format!("Sent{number}! Your {what} will be looked at before it's listed."), false);
                }
                Err(e) => {
                    let message = format!("{e:#}");
                    warn!("app not sent: {message}");
                    st.plugin_send = BugSend::Failed { not_collecting: plugins::is_not_collecting(&message), message };
                }
            }
            st.plugin_sends_done += 1;
            drop(st);
            (shared.repaint)();
        });
    }

    /// Owner only: the plugins sent in to a server, into `AppState::submissions`.
    pub fn list_submissions(&self, key: &str) {
        let k = key.to_string();
        self.request_then(key, Request::ListPluginSubmissions, move |shared, ev| {
            if let Event::PluginSubmissions { mut list } = ev {
                plugins::sort(&mut list);
                shared.state.write().submissions.insert(k, list);
            }
        });
    }

    /// Owner only: one submission's files (all of them, a skin's bigger ones fetched one by
    /// one), into `AppState::submission_files` (to look at, or try a skin on).
    pub fn open_submission(&self, key: &str, id: i64) {
        let Some(h) = self.handle(key) else { return };
        let (shared, k) = (self.shared.clone(), key.to_string());
        self.shared.rt.spawn(async move {
            match plugins::fetch(&h, id).await {
                Ok((entry, files)) => {
                    shared.state.write().submission_files.insert((k, entry.id), files);
                }
                Err(e) => shared.state.write().toast(format!("Couldn't get it: {e:#}"), true),
            }
            (shared.repaint)();
        });
    }

    /// Owner only: approve (a plugin's source is saved to this PC for building, a skin's files
    /// for listing, see `plugins::save_approved`), reject, mark listed, or put back. `note`
    /// goes to the sender (they see it with their connector).
    pub fn set_submission_status(&self, key: &str, id: i64, status: pyr_proto::control::SubmissionStatus, note: String) {
        use pyr_proto::control::SubmissionStatus;
        let Some(h) = self.handle(key) else { return };
        let (shared, k) = (self.shared.clone(), key.to_string());
        let what = |kind: &str| if kind == pyr_proto::control::SKIN_KIND { "skin" } else { "app" };
        let kind = {
            let mut st = self.shared.state.write();
            let e = st.submissions.get_mut(key).and_then(|l| l.iter_mut().find(|e| e.id == id));
            let kind = e.as_ref().map(|e| e.kind.clone()).unwrap_or_default();
            if let Some(e) = e {
                e.status = status;
                e.note = note.clone();
            }
            kind
        };
        self.shared.rt.spawn(async move {
            let r = async {
                // Approved: saved here first (for building or listing), then said so to the server. (What's made in the
                // Studio is put up as it is, by the Keeper: nothing to save.)
                let made = pyr_proto::made::What::of_sent(&kind).is_some();
                if status == SubmissionStatus::Approved && !made {
                    let (entry, files) = plugins::fetch(&h, id).await?;
                    let dir = plugins::save_approved(&shared.config_dir, &k, &entry, &files)?;
                    tracing::info!("approved {} saved to {}", what(&entry.kind), dir.display());
                    let saved = if entry.kind == pyr_proto::control::SKIN_KIND { "Its files are saved for listing in" } else { "Its source is saved for building in" };
                    shared.state.write().toast(format!("Approved. {saved} {}", dir.display()), false);
                }
                match tokio::time::timeout(std::time::Duration::from_secs(15), h.request(Request::SetPluginSubmissionStatus { id, status, note })).await {
                    Ok(Ok(Event::Ok)) => {
                        if status == SubmissionStatus::Approved && made {
                            shared.state.write().toast("Approved. It'll be in the Pyr Library in a few minutes.", false);
                        }
                        Ok(())
                    }
                    Ok(Ok(Event::Error { message, .. })) => Err(anyhow::anyhow!("{message}")),
                    _ => Err(anyhow::anyhow!("the server didn't answer")),
                }
            }
            .await;
            if let Err(e) = r {
                shared.state.write().toast(format!("Couldn't change the {}: {e:#}", what(&kind)), true);
            }
            (shared.repaint)();
        });
    }

    /// What I sent in to the Pyr Library and where each stands, into
    /// `AppState::my_submissions`.
    pub fn my_submissions(&self) {
        let shared = self.shared.clone();
        self.shared.rt.spawn(async move {
            let r = match plugins::server() {
                None => Err("This copy of Pyr has nowhere to send apps.".to_string()),
                Some(server) => plugins::mine(&shared.endpoints, server, &shared.identity).await.map_err(|e| format!("{e:#}")),
            };
            {
                let mut st = shared.state.write();
                if let Ok(l) = &r {
                    st.my_last_submissions = Some(l.clone());
                }
                st.my_submissions = Some(r);
            }
            (shared.repaint)();
        });
    }

    /// A skin's sounds in place of Pyr's own (none: Pyr's own again).
    pub fn set_skin_sounds(&self, sounds: Vec<(sfx::Sound, Arc<Vec<f32>>)>) {
        if let Some(sfx) = &self.shared.sfx {
            sfx.set_overrides(sounds);
        }
    }

    /// Owner only: collect plugins for the Pyr Library on this server, or stop.
    pub fn set_plugin_submissions(&self, key: &str, on: bool) {
        self.request_then(key, Request::SetPluginSubmissions { on }, move |shared, ev| {
            if let Event::Error { message, .. } = ev {
                shared.state.write().refused(message);
            }
        });
    }

    /// Owner only: the GIPHY key everyone's GIF search on this server uses ("" turns it off).
    pub fn set_giphy_key(&self, key: &str, giphy_key: &str) {
        let on = !giphy_key.trim().is_empty();
        self.request_then(key, Request::SetGiphyKey { key: giphy_key.trim().to_string() }, move |shared, ev| match ev {
            Event::Error { message, .. } => shared.state.write().refused(format!("Couldn't set up GIF search: {message}")),
            _ => shared
                .state
                .write()
                .toast(if on { "GIF search is on for everyone in this server." } else { "GIF search is off on this server." }, false),
        });
    }

    /// Owner only: the KLIPY app key everyone's KLIPY GIF search on this server uses ("" turns
    /// it off).
    pub fn set_klipy_key(&self, key: &str, klipy_key: &str) {
        let on = !klipy_key.trim().is_empty();
        self.request_then(key, Request::SetKlipyKey { key: klipy_key.trim().to_string() }, move |shared, ev| match ev {
            Event::Error { message, .. } => shared.state.write().refused(format!("Couldn't set up KLIPY: {message}")),
            _ => shared
                .state
                .write()
                .toast(if on { "KLIPY GIF search is on for everyone in this server." } else { "KLIPY GIF search is off on this server." }, false),
        });
    }

    /// Where backups of servers I own go (`None`: "Pyr Server Backups" in Documents).
    pub fn set_backup_dir(&self, dir: Option<std::path::PathBuf>) {
        let mut cfg = self.shared.config.lock();
        cfg.backup_dir = dir;
        self.shared.save_config_locked(&cfg);
        drop(cfg);
        // (What there is now is what's in the new one.)
        let keys: Vec<String> = {
            let mut st = self.shared.state.write();
            st.backups.values_mut().for_each(|b| b.kept = None);
            st.backups.keys().cloned().collect()
        };
        keys.iter().for_each(|k| self.look_at_backup(k));
    }

    pub fn can_back_up(&self, key: &str) -> bool {
        backup::can_back_up(&self.shared, key)
    }

    pub fn voice_prefs(&self) -> (bool, bool) {
        *self.shared.voice_prefs.lock()
    }

    pub fn start_camera(&self) {
        start_camera_on(&self.shared);
    }

    /// AFK, or back, as the AFK key does it (0.16.22; see `afk`).
    pub fn afk_key(&self) {
        afk::key(&self.shared);
    }

    /// A key or a click came in Pyr's own window: it ends AFK (where nothing else hears them, on
    /// Wayland, it's all that does).
    pub fn heard_in_window(&self) {
        afk::heard_here(&self.shared);
    }

    /// I'm AFK: here, or said so on another PC of mine.
    pub fn is_afk(&self) -> bool {
        afk::afk_anywhere(&self.shared)
    }

    /// The pen down on `on`'s screen share, which I'm watching and whose sharer lets people draw
    /// (0.16.22), at `at` on the picture (0 to 1 across it, and down it).
    pub fn draw_start(&self, on: SessionId, nib: ink::Nib, at: (f32, f32)) {
        ink::start(&self.shared, on, nib, at);
    }

    /// A shape ([`ink::Shape::points`]) or words (their top left corner the one point) as they are now,
    /// until they're `done` (0.17.3).
    pub fn draw_whole(&self, on: SessionId, nib: ink::Nib, points: Vec<(f32, f32)>, text: Option<String>, done: bool) {
        ink::pull(&self.shared, on, nib, points, text, done);
    }

    /// What's in hand let go of, as if it had never been.
    pub fn draw_drop(&self) {
        ink::drop_it(&self.shared);
    }

    /// The last thing I drew there taken back for everyone, or all of it.
    pub fn draw_undo(&self, on: SessionId, all: bool) {
        if all { ink::clear_mine(&self.shared, on) } else { ink::undo(&self.shared, on) }
    }

    pub fn draw_to(&self, at: (f32, f32)) {
        ink::to(&self.shared, at);
    }

    /// The pen up.
    pub fn draw_end(&self) {
        ink::end(&self.shared);
    }

    /// An app of mine that's played together is open, or closed again (0.17.0, see `play`).
    pub fn play_open(&self, app: &str, open: bool) {
        if open { play::open(&self.shared, app) } else { play::close(&self.shared, app) }
    }

    /// Who's in it, me first.
    pub fn players(&self, app: &str) -> Vec<play::Player> {
        play::players(&self.shared, app)
    }

    /// It says something to the others', or to this one's (by user).
    pub fn play_say(&self, app: &str, data: &str, to: Option<&str>) {
        play::say(&self.shared, app, data, to);
    }

    /// What the others' have said to it since: who, by their session, and what.
    pub fn play_heard(&self, app: &str) -> Vec<(SessionId, String)> {
        play::heard(&self.shared, app)
    }

    /// The apps the others in my call have open.
    pub fn playing(&self) -> Vec<(SessionId, String)> {
        play::open_there(&self.shared)
    }

    /// Something done to `owner`'s whiteboard, one after another (0.17.3, see `whiteboard`).
    pub fn board_do(&self, owner: SessionId, all: Vec<whiteboard::Do>) {
        whiteboard::act(&self.shared, owner, all);
    }

    /// `owner`'s whiteboard, to look at; none while nothing's been put on it.
    pub fn board<R>(&self, owner: SessionId, f: impl FnOnce(&whiteboard::Board) -> R) -> Option<R> {
        whiteboard::look(&self.shared, owner, f)
    }

    /// Whether `who`'s Pyr has whiteboards (it's told mine so), and whose in the call has none: they can't see any.
    pub fn board_known(&self, who: SessionId) -> bool {
        whiteboard::known(&self.shared, who)
    }

    pub fn boards_unseen(&self) -> Vec<SessionId> {
        whiteboard::unseen(&self.shared)
    }

    /// A picture on a whiteboard: its bytes, or how much of it has come (0 to 1).
    pub fn board_picture(&self, id: pyr_proto::whiteboard::PicId) -> Result<Arc<Vec<u8>>, f32> {
        whiteboard::picture(&self.shared, id)
    }

    /// A number for something new of mine (`me`) on a whiteboard.
    pub fn board_id(&self, me: SessionId) -> pyr_proto::whiteboard::Id {
        whiteboard::new_id(&self.shared, me)
    }

    /// Each line drawn on `on`'s share now (see [`ink::Board::each`]); false when there are none.
    pub fn each_line(&self, on: SessionId, f: impl FnMut(&ink::Line, f32)) -> bool {
        self.shared.ink.board.lock().each(on, std::time::Instant::now(), f)
    }

    /// Ask `on` to let me draw on their screen share, which I'm watching (0.16.22): they get a
    /// card to answer, and their answer comes as a notice.
    pub fn ask_draw(&self, on: SessionId) {
        let Some(key) = self.shared.call.lock().as_ref().map(|c| c.server_key.clone()) else { return };
        let who = {
            let st = self.shared.state.read_recursive();
            st.server(&key).and_then(|s| s.voice.get(&on).map(|p| s.member_name(&p.user_id))).unwrap_or_default()
        };
        let k = key.clone();
        self.request_then_or(&key, Request::AskDraw { on }, move |shared, reply| {
            {
                let mut st = shared.state.write();
                match reply {
                    Ok(_) => st.toast(format!("Asked {who}. You can draw once they let you."), false),
                    Err(why) => {
                        if let Some(s) = st.server_mut(&k) {
                            s.draw_no = Some((on, std::time::Instant::now()));
                        }
                        st.refused(why);
                    }
                }
            }
            (shared.repaint)();
        });
    }

    /// Let `to` draw on my screen share, or not (or no longer: what they drew goes): for as long
    /// as we're both in this call.
    pub fn answer_draw(&self, to: SessionId, allow: bool) {
        let Some((key, me)) = self.shared.call.lock().as_ref().map(|c| (c.server_key.clone(), c.session)) else { return };
        if let Some(s) = self.shared.state.write().server_mut(&key) {
            s.draw_asks.retain(|a| a.0 != to);
        }
        if !allow {
            self.shared.ink.board.lock().forget(me, to);
            self.shared.ink.ring();
        }
        self.request(&key, Request::AnswerDraw { to, allow });
    }

    /// Someone's asking to draw on my share, gone unanswered: its card goes.
    pub fn forget_draw_ask(&self, key: &str, from: SessionId) {
        if let Some(s) = self.shared.state.write().server_mut(key) {
            s.draw_asks.retain(|a| a.0 != from);
        }
        (self.shared.repaint)();
    }

    /// My share, if I'm sharing: whether people may ask to draw on it, told to everyone (switched
    /// off, those let draw no longer are, and what's drawn goes at once).
    fn tell_share_draw(&self, on: bool) {
        let mine = {
            let st = self.shared.state.read_recursive();
            st.call.as_ref().and_then(|c| {
                let track = st.server(&c.server_key)?.voice.get(&c.session)?.tracks.iter().find(|t| t.id == track::SCREEN)?.clone();
                Some((c.server_key.clone(), c.session, track))
            })
        };
        let Some((key, me, track)) = mine else { return };
        if let Some(h) = self.shared.servers.lock().get(&key) {
            h.notify(Request::Publish { track: TrackInfo { draw: on, viewers: Vec::new(), draw_by: Vec::new(), ..track } });
        }
        if !on {
            self.shared.ink.clear(me);
        }
    }

    pub fn start_screen(&self, source_id: &str) {
        *self.shared.screen_source.lock() = Some(source_id.to_string());
        let preset = self.shared.state.read_recursive().settings.screen_preset;
        let (max_h, fps, bitrate) = preset.params();
        let cfg = PublisherConfig { screen: true, max_width: max_h * 16 / 9 + 8, max_height: max_h, fps, bitrate };
        self.start_video(track::SCREEN, source_id, cfg);
    }

    fn start_video(&self, track_id: u8, source: &str, cfg: PublisherConfig) {
        start_video_on(&self.shared, track_id, source, cfg);
    }

    pub fn stop_camera(&self) {
        self.stop_video(track::CAMERA);
    }

    pub fn stop_screen(&self) {
        self.stop_video(track::SCREEN);
    }

    /// Stop sending our camera or screen share. Quick on the calling (UI) thread: capture lets
    /// go on a thread of its own.
    fn stop_video(&self, track_id: u8) {
        stop_video_on(&self.shared, track_id, None);
    }

    pub fn watch(&self, session: SessionId, track_id: u8, on: bool) {
        if let Some(c) = self.shared.call.lock().as_mut() {
            c.watch(&self.shared, VideoKey { session, track: track_id }, on);
        }
        self.shared.refresh_call_view();
    }

    /// How each person in my call sounds right now (their level and bands, see
    /// `audio::Meter`), me too while I'm sending: for the voice meters, read every frame. Only
    /// those making a sound; empty outside a call.
    pub fn voice_meters(&self) -> Vec<(SessionId, audio::Meter)> {
        let guard = self.shared.call.lock();
        let Some(c) = guard.as_ref() else { return Vec::new() };
        let Some(a) = &c.audio else { return Vec::new() };
        let now = std::time::Instant::now();
        let mut v = a.status.lock().meters.clone();
        // Mine: my voice while it goes out, my screen's sound (my soundboard sounds are in
        // there already, under my session).
        for m in [a.controls.mic_meter.get(now), a.controls.screen_meter.get(now)].into_iter().flatten() {
            match v.iter_mut().find(|(s, _)| *s == c.session) {
                Some((_, e)) => e.merge(&m),
                None => v.push((c.session, m)),
            }
        }
        v
    }

    /// How loud I am while my voice is going out, 0 to 1 (`None`: it isn't, or I'm not in a call): by
    /// what lights the ring round me, for the icon by the clock (0.16.24). It only looks.
    pub fn my_voice(&self) -> Option<f32> {
        let call = self.shared.call.lock();
        let c = &call.as_ref()?.audio.as_ref()?.controls;
        let db = c.mic_level_db();
        (c.transmitting.load(Ordering::Relaxed) && db > SPEAKING_DB).then(|| ((db + 48.0) / 36.0).clamp(0.0, 1.0))
    }

    /// Whether I'm in a call.
    pub fn in_call(&self) -> bool {
        self.shared.call.lock().is_some()
    }

    /// Volume of someone's screen-share sound, separate from their voice.
    pub fn set_stream_volume(&self, user_id: &str, volume: f32) {
        self.person_volume(user_id, volume, true, true);
    }

    pub fn set_user_volume(&self, user_id: &str, volume: f32) {
        self.person_volume(user_id, volume, false, true);
    }

    /// Someone's volume for me, their voice's or (`stream`) their stream's: heard at once, and
    /// kept on this PC when `save` (the mixer's faders save once they're let go).
    pub fn person_volume(&self, user_id: &str, volume: f32, stream: bool, save: bool) {
        let volume = volume.clamp(0.0, 2.0);
        if save {
            let mut cfg = self.shared.config.lock();
            let map = if stream { &mut cfg.stream_volumes } else { &mut cfg.user_volumes };
            map.insert(user_id.to_string(), volume);
            self.shared.save_config_locked(&cfg);
        }
        {
            let mut st = self.shared.state.write();
            let map = if stream { &mut st.stream_volumes } else { &mut st.user_volumes };
            map.insert(user_id.to_string(), volume);
        }
        let sessions: Vec<SessionId> = {
            let st = self.shared.state.read_recursive();
            st.call
                .as_ref()
                .and_then(|c| st.server(&c.server_key))
                .map(|s| s.voice.values().filter(|p| p.user_id == user_id).map(|p| p.session).collect())
                .unwrap_or_default()
        };
        if let Some(c) = self.shared.call.lock().as_ref() {
            if let Some(a) = &c.audio {
                let mut m = a.mixer.lock();
                for s in sessions {
                    if stream {
                        m.set_stream_volume(s, volume);
                    } else {
                        m.set_volume(s, volume);
                    }
                }
            }
        }
    }

    /// How loud everything I hear is (`Settings::output_volume`, 0 to 2): heard at once, kept
    /// on this PC when `save`.
    pub fn set_output_volume(&self, volume: f32, save: bool) {
        let volume = volume.clamp(0.0, 2.0);
        if save {
            let mut cfg = self.shared.config.lock();
            cfg.settings.output_volume = volume;
            self.shared.save_config_locked(&cfg);
        }
        self.shared.state.write().settings.output_volume = volume;
        if let Some(a) = self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()) {
            a.mixer.lock().master = volume;
        }
        if let Some(a) = self.shared.mic_test.lock().as_ref() {
            a.mixer.lock().master = volume;
        }
    }

    /// How loud soundboard sounds play here (`Settings::soundboard_volume`, 0 to 2; 0.16.23): at
    /// once, the ones playing now too, kept on this PC when `save`. Turning it takes its mute off.
    pub fn set_soundboard_volume(&self, volume: f32, save: bool) {
        self.turn_soundboard(volume.clamp(0.0, 2.0), false, save);
    }

    /// The soundboard muted here, or not (`Settings::soundboard_off`, 0.16.23): anyone's sounds,
    /// the ones playing now too. Its volume stays where it was. (What I play, the others hear.)
    pub fn mute_soundboard_here(&self, off: bool) {
        let volume = self.shared.state.read_recursive().settings.soundboard_volume;
        self.turn_soundboard(volume, off, true);
    }

    fn turn_soundboard(&self, volume: f32, off: bool, save: bool) {
        if save {
            let mut cfg = self.shared.config.lock();
            (cfg.settings.soundboard_volume, cfg.settings.soundboard_off) = (volume, off);
            self.shared.save_config_locked(&cfg);
        }
        let gain = {
            let mut st = self.shared.state.write();
            (st.settings.soundboard_volume, st.settings.soundboard_off) = (volume, off);
            st.settings.soundboard_gain()
        };
        let on: Vec<_> = self.shared.board_playing.lock().iter().filter_map(|(p, v)| p.upgrade().map(|p| (p, *v))).collect();
        if let Some(a) = self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()) {
            let mut m = a.mixer.lock();
            for (pcm, v) in &on {
                m.turn_effect(pcm, v * gain);
            }
        }
    }

    /// How loud my microphone is sent (`Settings::input_gain`, 0 to 2): at once, kept on this
    /// PC when `save`.
    pub fn set_input_gain(&self, gain: f32, save: bool) {
        let gain = gain.clamp(0.0, 2.0);
        if save {
            let mut cfg = self.shared.config.lock();
            cfg.settings.input_gain = gain;
            self.shared.save_config_locked(&cfg);
        }
        self.shared.state.write().settings.input_gain = gain;
        if let Some(a) = self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()) {
            a.controls.input_gain.set(gain);
        }
        if let Some(a) = self.shared.mic_test.lock().as_ref() {
            a.controls.input_gain.set(gain);
        }
    }

    /// How loud each person's voice and stream sound are right now, as sent (session, track,
    /// dBFS), for the call's mixer.
    pub fn track_levels(&self) -> Vec<(SessionId, u8, f32)> {
        let guard = self.shared.call.lock();
        guard.as_ref().and_then(|c| c.audio.as_ref()).map(|a| a.status.lock().levels.clone()).unwrap_or_default()
    }

    /// How loud each person's voice and stream usually are, as sent (session, track, dBFS),
    /// for those heard long enough to tell: for the mixer's Even out.
    pub fn loudness(&self) -> Vec<(SessionId, u8, f32)> {
        let guard = self.shared.call.lock();
        guard.as_ref().and_then(|c| c.audio.as_ref()).map(|a| a.status.lock().loudness.clone()).unwrap_or_default()
    }

    /// Whether what's played reaches my microphone, and so whether echo cancellation is on,
    /// in words, while the sound runs (in a call or the mic test).
    pub fn mic_echo(&self) -> Option<String> {
        if let Some(a) = self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()) {
            return a.controls.echo.lock().clone();
        }
        self.shared.mic_test.lock().as_ref().and_then(|a| a.controls.echo.lock().clone())
    }

    /// My microphone right now in the call: its level (dBFS, after my input volume) and
    /// whether it's going out.
    pub fn my_mic_level(&self) -> Option<(f32, bool)> {
        let guard = self.shared.call.lock();
        let a = guard.as_ref()?.audio.as_ref()?;
        Some((a.controls.mic_level_db(), a.controls.transmitting.load(Ordering::Relaxed)))
    }

    /// The card about the noise around me (0.16.27, see `ear`): what it shows moving...
    pub fn noise_lanes(&self) -> Option<ear::Lanes> {
        self.shared.noise_lanes()
    }

    /// ... that it's there to see...
    pub fn noise_seen(&self) {
        self.shared.noise_seen();
    }

    /// ... Turn on Voice Isolation...
    pub fn noise_turn_on(&self) {
        let settings = self.shared.state.read_recursive().settings.clone();
        self.shared.noise_goes();
        self.update_settings(Settings { noise_suppression: config::NoiseSuppression::Isolation, ..settings });
    }

    /// ... and Not now.
    pub fn noise_not_now(&self) {
        self.shared.noise_not_now();
    }

    // ------------------------------------------------------------ settings

    /// The games' volume (0.13.4) as it's moved: heard at once; kept (in the settings file)
    /// when `keep` (let go).
    pub fn set_games_volume(&self, volume: f32, keep: bool) {
        let v = volume.clamp(0.0, 1.0);
        self.shared.state.write().settings.games_volume = v;
        if keep {
            let mut cfg = self.shared.config.lock();
            cfg.settings.games_volume = v;
            self.shared.save_config_locked(&cfg);
        }
    }

    pub fn update_settings(&self, settings: Settings) {
        let old = self.shared.state.read_recursive().settings.clone();
        if old == settings {
            return;
        }
        {
            let mut cfg = self.shared.config.lock();
            cfg.settings = settings.clone();
            self.shared.save_config_locked(&cfg);
        }
        self.shared.state.write().settings = settings.clone();
        qos::set_enabled(settings.voice_priority);
        if old.vouch != settings.vouch {
            verify::everywhere(&self.shared);
        }
        if old.share_draw != settings.share_draw {
            self.tell_share_draw(settings.share_draw);
        }
        if settings.noise_suppression == config::NoiseSuppression::Isolation && old.noise_suppression != settings.noise_suppression {
            audio::dfn::preload();
        }
        // (Voice isolation turned off by hand: Pyr doesn't recommend it to them any more.)
        if old.noise_suppression == config::NoiseSuppression::Isolation && old.noise_suppression != settings.noise_suppression {
            let mut cfg = self.shared.config.lock();
            cfg.noise_told.knows();
            self.shared.save_config_locked(&cfg);
        }
        // Restart audio so device/processing changes take effect.
        let audio_changed = old.input_device != settings.input_device
            || old.output_device != settings.output_device
            || old.noise_suppression != settings.noise_suppression
            || old.echo_cancellation != settings.echo_cancellation
            || old.auto_gain != settings.auto_gain;
        // These change as the sound flows (nobody hears a gap when the sensitivity's moved).
        let retune = old.voice_bitrate_kbps != settings.voice_bitrate_kbps
            || old.input_mode != settings.input_mode
            || old.vad_auto != settings.vad_auto
            || (old.vad_threshold_db - settings.vad_threshold_db).abs() > 0.01
            || old.ptt_key != settings.ptt_key
            || old.ptt_release_ms != settings.ptt_release_ms;
        if let Some(p) = self._ptt.as_ref() {
            p.set(&settings.ptt_key, settings.input_mode == config::InputMode::PushToTalk);
        }
        if old.sound_keys != settings.sound_keys || old.mute_key != settings.mute_key || old.afk_key != settings.afk_key {
            if let Some(k) = &self._keys {
                k.set_combos(&anywhere_combos(&settings));
            }
        }
        #[cfg(target_os = "linux")]
        if let Some(there) = &self._there {
            there.set(anywhere_there(&settings));
        }
        // Someone's soundboard just muted: their sounds playing now stop too.
        let newly_muted: Vec<&String> = settings.soundboard_muted.iter().filter(|u| !old.soundboard_muted.contains(u)).collect();
        if !newly_muted.is_empty() {
            let sessions: Vec<SessionId> = {
                let st = self.shared.state.read_recursive();
                st.call
                    .as_ref()
                    .and_then(|c| st.server(&c.server_key))
                    .map(|s| s.voice.values().filter(|p| newly_muted.contains(&&p.user_id)).map(|p| p.session).collect())
                    .unwrap_or_default()
            };
            if let Some(a) = self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()) {
                let mut mixer = a.mixer.lock();
                for s in sessions {
                    mixer.stop_effects(Some(s));
                }
            }
        }
        // The microphone's volume changes as it is (no restart).
        if (old.input_gain - settings.input_gain).abs() > 0.001 {
            if let Some(a) = self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()) {
                a.controls.input_gain.set(settings.input_gain);
            }
            if let Some(a) = self.shared.mic_test.lock().as_ref() {
                a.controls.input_gain.set(settings.input_gain);
            }
        }
        // Voice meters turned off (or back on): while they're off, nothing's measured for them.
        if old.voice_meters_on() != settings.voice_meters_on() {
            let on = settings.voice_meters_on();
            let set = |a: &AudioEngine| {
                a.controls.meters_off.store(!on, Ordering::Relaxed);
                a.mixer.lock().set_meters(on);
            };
            if let Some(a) = self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()) {
                set(a);
            }
            if let Some(a) = self.shared.mic_test.lock().as_ref() {
                set(a);
            }
        }
        if audio_changed {
            let (m, d) = *self.shared.voice_prefs.lock();
            if let Some(c) = self.shared.call.lock().as_mut() {
                c.start_audio(&self.shared, m, d);
            }
            if self.shared.mic_test.lock().is_some() {
                self.stop_mic_test();
                self.start_mic_test();
            }
        } else {
            let each = |f: &dyn Fn(&AudioEngine)| {
                if let Some(a) = self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()) {
                    f(a);
                }
                if let Some(a) = self.shared.mic_test.lock().as_ref() {
                    f(a);
                }
            };
            if retune {
                each(&|a| *a.controls.retune.lock() = Some(settings.clone()));
            }
            if (old.output_volume - settings.output_volume).abs() > 0.001 {
                each(&|a| a.mixer.lock().master = settings.output_volume);
            }
        }
        (self.shared.repaint)();
    }

    /// Settings → Voice & Video (0.16.18, Blue: "there should be either an input and output
    /// test button in pyr audio", then "or like when you drop the output volume bar you hear a
    /// slight beep you know where its at"): Test output's tune (`sfx::output_test`), or with
    /// `beep` the beep when Output volume is let go of (`sfx::volume_beep`), on my output device
    /// at my output volume, as people's voices come out. In a call, or while the mic test runs,
    /// it goes through that sound's mixer, as a soundboard sound tried out does: in step with
    /// the rest and in what the echo canceller hears, so it doesn't go out to the others through
    /// my microphone. Otherwise on the notification sounds' own stream.
    pub fn test_output(&self, beep: bool) {
        let pcm: soundboard::Pcm = Arc::new(if beep { sfx::volume_beep() } else { sfx::output_test() });
        // (Played as nobody's: no one's voice meter lights for it.)
        const NOBODY: SessionId = SessionId::MAX;
        let mixer = self.shared.call.lock().as_ref().and_then(|c| c.audio.as_ref().map(|a| a.mixer.clone()));
        let mixer = mixer.or_else(|| self.shared.mic_test.lock().as_ref().map(|a| a.mixer.clone()));
        if let Some(m) = mixer {
            // (The mixer's master is my output volume; it's heard from its next 10 ms or so.)
            m.lock().play_effect(pcm, 1.0, NOBODY);
            if !beep {
                sfx::set_test_play(sfx::TestPlay::Started(std::time::Instant::now() + std::time::Duration::from_millis(30)));
            }
            return;
        }
        let (device, volume) = {
            let st = self.shared.state.read_recursive();
            (st.settings.output_device.clone(), st.settings.output_volume)
        };
        match &self.shared.sfx {
            Some(sfx) if beep => sfx.play_stereo(pcm, device, volume),
            Some(sfx) => sfx.play_test(pcm, device, volume),
            None => sfx::set_test_play(sfx::TestPlay::Failed(std::time::Instant::now())),
        }
    }

    /// Hear yourself (with all processing applied) to check your microphone.
    pub fn start_mic_test(&self) {
        self.shared.state.write().mic_test = true;
        if let Some(c) = self.shared.call.lock().as_ref() {
            if let Some(a) = &c.audio {
                a.controls.monitor.store(true, Ordering::Relaxed);
            }
            return;
        }
        let settings = self.shared.state.read_recursive().settings.clone();
        let (input, output) = self.shared.audio_io();
        let engine = AudioEngine::start(settings, input, output, Box::new(|_, _, _| {}), self.shared.ptt_down.clone());
        engine.controls.monitor.store(true, Ordering::Relaxed);
        let controls = engine.controls.clone();
        *self.shared.mic_test.lock() = Some(engine);
        let shared = self.shared.clone();
        self.shared.rt.spawn(async move {
            while shared.mic_test.lock().is_some() {
                shared.state.write().mic_level_db = controls.mic_level_db();
                (shared.repaint)();
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        });
    }

    pub fn stop_mic_test(&self) {
        stop_mic_test_on(&self.shared);
    }

    /// A live preview of a screen or window in the share picker (`None` stops it). A few
    /// frames a second, without the "you're sharing" frame; nothing is sent anywhere.
    pub fn preview_screen(&self, source: Option<&str>) {
        let old = {
            let mut p = self.shared.screen_preview.lock();
            if p.as_ref().map(|x| x.0.as_str()) == source {
                return;
            }
            let old = p.take();
            if let Some(source) = source {
                let slot = Arc::new(video::FrameSlot::default().unframed());
                *p = Some((source.to_string(), None, slot.clone()));
                let (shared, source) = (self.shared.clone(), source.to_string());
                self.shared.rt.spawn_blocking(move || {
                    let cap = video::capture::start_screen(&source, 4, slot.clone());
                    let unwanted = {
                        let mut p = shared.screen_preview.lock();
                        match (p.as_mut(), cap) {
                            // Still the one wanted (this very request): keep it running.
                            (Some(x), Ok(c)) if Arc::ptr_eq(&x.2, &slot) && x.1.is_none() => {
                                x.1 = Some(c);
                                None
                            }
                            (_, Ok(c)) => Some(c),
                            (_, Err(e)) => {
                                tracing::info!("no preview of {source}: {e:#}");
                                None
                            }
                        }
                    };
                    // Stopping a capture waits for it: never while holding the preview.
                    drop(unwanted);
                    (shared.repaint)();
                });
            }
            old
        };
        // The one being replaced stops on a thread of its own (this is the UI thread).
        drop_later(old);
    }

    /// The preview's newest frame, scaled to at most `max_w` wide, as RGBA.
    pub fn preview_frame(&self, max_w: u32) -> Option<(u32, u32, Vec<u8>)> {
        let slot = self.shared.screen_preview.lock().as_ref().map(|x| x.2.clone())?;
        let f = slot.take_wait(std::time::Duration::ZERO)?;
        let bpp = f.bytes_per_pixel();
        if f.width == 0 || f.height == 0 || f.data.len() < (f.width * f.height) as usize * bpp {
            return None;
        }
        let step = f.width.div_ceil(max_w.max(1)).max(1);
        let (w, h) = (f.width / step, f.height / step);
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let i = (((y * step) * f.width + x * step) as usize) * bpp;
                let px = &f.data[i..i + bpp];
                match f.format {
                    video::codec::PixelFormat::Bgra => out.extend_from_slice(&[px[2], px[1], px[0], 255]),
                    video::codec::PixelFormat::Rgba => out.extend_from_slice(&[px[0], px[1], px[2], 255]),
                    video::codec::PixelFormat::Rgb => out.extend_from_slice(&[px[0], px[1], px[2], 255]),
                }
            }
        }
        Some((w, h, out))
    }

    /// Re-scan microphones, speakers, cameras and screens (in the background).
    pub fn refresh_devices(&self) {
        let shared = self.shared.clone();
        self.shared.rt.spawn_blocking(move || {
            let audio::device::Listed { inputs, outputs, default_input, default_output } = audio::device::list_devices();
            let cameras = video::list_cameras();
            let screens = video::list_screens();
            shared.state.write().devices = DeviceLists { inputs, outputs, default_input, default_output, cameras, screens };
            (shared.repaint)();
        });
    }

    pub fn identity_path(&self) -> PathBuf {
        self.shared.config_dir.join("identity.key")
    }

    /// Messages (and edits) that wait for a link's card before they go, or for its picture: gone before the
    /// connections are closed under them, `most` at the longest. (Mostly there are none, and it's over at once.)
    fn let_messages_go(&self, most: std::time::Duration) {
        let until = std::time::Instant::now() + most;
        loop {
            let going = {
                let (mut leaving, mut changing) = (self.shared.leaving.lock(), self.shared.changing.lock());
                leaving.values_mut().any(still_going) || changing.values_mut().any(still_going)
            };
            if !going || std::time::Instant::now() >= until {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }

    /// Save config (e.g. last-read markers) before quitting.
    pub fn shutdown(&self) {
        // (0.17.2) The keys the desktop passes on, before the next Pyr asks for them.
        if let Some(p) = &self._ptt {
            p.let_go();
        }
        #[cfg(target_os = "linux")]
        if let Some(t) = &self._there {
            t.let_go();
        }
        self.leave_voice();
        self.stop_mic_test();
        self.let_messages_go(std::time::Duration::from_secs(3));
        let cfg = self.shared.config.lock().clone();
        self.shared.save_config_locked(&cfg);
        // (That was the last of it: in an update this Pyr's still here for a while as the next one has its own to save.)
        self.shared.read_unsaved.store(false, Ordering::Relaxed);
        for h in self.shared.servers.lock().values() {
            h.close();
        }
        self.settings_saved();
    }
}

/// What came of something that was asked: the answer, or the refusal in the server's words.
fn answer(came: Result<Event, tokio::sync::oneshot::error::RecvError>) -> Result<Event, String> {
    match came {
        Ok(Event::Error { message, .. }) => Err(message),
        Ok(ev) => Ok(ev),
        Err(_) => Err("The connection to the server dropped. Try again in a moment.".into()),
    }
}

/// [`Engine::ask`], in line: what's asked of one server this way is taken in in the order it was asked for ([`in_turn`]).
fn ask_in_turn(shared: &Arc<Shared>, key: &str, h: &server::ServerHandle, req: Request, then: impl FnOnce(&Arc<Shared>, Result<Event, String>) + Send + 'static) {
    let (reply, turn) = shared.in_turn.asks(key, || h.request(req));
    let shared = shared.clone();
    shared.rt.clone().spawn(async move {
        let said = answer(reply.await);
        turn.takes(|| then(&shared, said)).await;
    });
}

/// Whether what `gone` tells the end of is still on its way.
fn still_going(gone: &mut tokio::sync::oneshot::Receiver<()>) -> bool {
    matches!(gone.try_recv(), Err(tokio::sync::oneshot::error::TryRecvError::Empty))
}

const AVATAR_FILE: &str = "avatar.png";

/// Make a server's copy of my profile picture match the one saved on this PC (after
/// connecting, and when it changes). Content-named ids mean nothing is re-sent needlessly.
/// People blocked on this PC are blocked on every server too (one joined later, say).
pub(crate) fn sync_blocks(shared: &Arc<Shared>, key: &str) {
    let todo: Vec<String> = {
        let st = shared.state.read_recursive();
        let Some(s) = st.server(key).filter(|s| s.has(FRIENDS_FEATURE)) else { return };
        st.blocked.iter().filter(|u| s.members.contains_key(*u) && s.relations.get(*u) != Some(&RelationKind::Blocked)).cloned().collect()
    };
    let Some(h) = shared.servers.lock().get(key).cloned() else { return };
    for u in todo {
        h.notify(Request::Block { user_id: u });
    }
}

/// Join a voice channel (or a private conversation's call), then do `after`.
pub(crate) fn join_voice_on(shared: &Arc<Shared>, key: &str, channel_id: ChannelId, after: AfterJoin) {
    let in_same = shared
        .state
        .read()
        .call
        .as_ref()
        .map(|c| c.server_key == key && c.channel_id == channel_id)
        .unwrap_or(false);
    if in_same {
        return;
    }
    // Out of any other call first (ringing someone in the one being joined goes on).
    let ringing = shared.state.read_recursive().outgoing_call.clone().filter(|o| o.server_key == key && o.channel_id == channel_id);
    leave_voice_on(shared);
    if ringing.is_some() {
        shared.state.write().outgoing_call = ringing;
    }
    stop_mic_test_on(shared);
    let rt = shared.rt.clone();
    let shared = shared.clone();
    let key = key.to_string();
    rt.spawn(async move {
        match Call::join(shared.clone(), key.clone(), channel_id).await {
            Err(e) => {
                {
                    let mut st = shared.state.write();
                    let what = if st.is_dm_call(&key, channel_id) { "Couldn't start the call" } else { "Couldn't join voice" };
                    st.toast(format!("{what}: {e:#}"), true);
                    // A call we started that couldn't start doesn't ring anyone.
                    if st.outgoing_call.as_ref().is_some_and(|o| o.server_key == key && o.channel_id == channel_id) {
                        st.outgoing_call = None;
                    }
                }
                if shared.call.lock().is_none() {
                    *shared.call_events.lock() = None;
                }
            }
            Ok(()) => {
                whiteboard::came(&shared);
                // A private conversation's call: ring the others.
                if let Some(video) = after.ring {
                    let h = shared.servers.lock().get(&key).cloned();
                    if let Some(h) = h {
                        if let Ok(Event::Error { message, .. }) = h.request(Request::Ring { channel_id, video, moved_from: after.moved_from }).await {
                            // Nobody's being rung after all: no "Calling…".
                            let mut st = shared.state.write();
                            st.refused(message);
                            if st.outgoing_call.as_ref().is_some_and(|o| o.server_key == key && o.channel_id == channel_id) {
                                st.outgoing_call = None;
                            }
                        }
                    }
                }
                // (Come into the AFK channel, mine or moved there: no camera, and no join sound.)
                let afk = shared.state.read_recursive().in_afk_channel();
                if after.camera && !afk {
                    start_camera_on(&shared);
                }
                // Your join sound, for everyone there (not when a call comes back after
                // the server restarted: that isn't joining).
                let join = shared.state.read_recursive().settings.join_sound.clone();
                let has = shared.state.read_recursive().server(&key).is_some_and(|s| s.has(SOUNDBOARD_FEATURE));
                if let Some(sound) = join.filter(|_| has && !afk) {
                    // A moment for the others to hear we're here (and get our keys).
                    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                    if let Err(e) = play_sound_in_call(&shared, &key, &sound).await {
                        debug!("join sound didn't play: {e:#}");
                    }
                }
            }
        }
        (shared.repaint)();
    });
}

/// Leave the call (hanging up stops ringing whoever we were calling).
pub(crate) fn leave_voice_on(shared: &Arc<Shared>) {
    qos::set_video(false);
    {
        let mut st = shared.state.write();
        st.voice_rejoin = None;
        st.resume_offer = None;
        // Hanging up stops ringing whoever we were calling.
        st.outgoing_call = None;
    }
    whiteboard::clear(shared);
    let call = shared.call.lock().take();
    if let Some(c) = call {
        c.shutdown(true);
    }
    *shared.call_events.lock() = None;
    shared.video.clear();
    shared.state.write().call = None;
    (shared.repaint)();
}

/// The microphone test stops (joining a call, say).
pub(crate) fn stop_mic_test_on(shared: &Arc<Shared>) {
    shared.state.write().mic_test = false;
    if let Some(c) = shared.call.lock().as_ref() {
        if let Some(a) = &c.audio {
            a.controls.monitor.store(false, Ordering::Relaxed);
        }
    }
    if let Some(mut e) = shared.mic_test.lock().take() {
        e.stop();
    }
}

/// What to do once a call is joined.
#[derive(Clone, Copy, Default)]
pub(crate) struct AfterJoin {
    /// Ring the others (a private conversation's call), saying whether it's a video call.
    ring: Option<bool>,
    /// Turn the camera on.
    camera: bool,
    /// The call moved here from this conversation's (people were added to it).
    moved_from: Option<ChannelId>,
}

/// What's said when something asks for the camera while it's chosen as Off (0.16.16).
pub const CAMERA_IS_OFF: &str = "Your camera is off: choose one in Settings, Voice & Video.";

/// In a server's AFK channel, where nothing's shared or played (said, if so).
fn in_afk(shared: &Arc<Shared>) -> bool {
    let afk = shared.state.read_recursive().in_afk_channel();
    if afk {
        shared.state.write().refused(AFK_NOTHING);
        (shared.repaint)();
    }
    afk
}

/// Turns the camera on in the call (the one chosen in Settings, or the first there is; none
/// while it's chosen as Off, 0.16.16).
fn start_camera_on(shared: &Arc<Shared>) {
    let settings = shared.state.read_recursive().settings.clone();
    if settings.camera_off() {
        shared.state.write().refused(CAMERA_IS_OFF);
        (shared.repaint)();
        return;
    }
    let device = settings.camera_device.clone().or_else(|| {
        let cams = video::list_cameras();
        cams.first().map(|c| c.0.clone())
    });
    let Some(device) = device else {
        shared.state.write().refused("No camera found.");
        (shared.repaint)();
        return;
    };
    let (w, h, fps, bitrate) = settings.camera_quality.params();
    let cfg = PublisherConfig { screen: false, max_width: w, max_height: h, fps, bitrate };
    start_video_on(shared, track::CAMERA, &device, cfg);
}

/// Starts sending a camera or a screen share in the call.
/// Stops our camera or screen share (`only`: only if it's still the one that start made, see
/// `Shared::video_gen`).
pub(crate) fn stop_video_on(shared: &Arc<Shared>, track_id: u8, only: Option<u64>) {
    let which = (track_id == track::SCREEN) as usize;
    if only.is_some_and(|g| shared.video_gen[which].load(Ordering::SeqCst) != g) {
        return;
    }
    // A start that's still opening doesn't go live after this.
    shared.video_gen[which].fetch_add(1, Ordering::SeqCst);
    let old = shared.call.lock().as_mut().map(|c| c.take_video(shared, track_id));
    drop_later(old);
    shared.refresh_call_view();
}

fn start_video_on(shared: &Arc<Shared>, track_id: u8, source: &str, cfg: PublisherConfig) {
    if in_afk(shared) {
        return;
    }
    let rt = shared.rt.clone();
    let shared = shared.clone();
    let source = source.to_string();
    let which = (track_id == track::SCREEN) as usize;
    // This start wins over any earlier one still opening.
    let generation = shared.video_gen[which].fetch_add(1, Ordering::SeqCst) + 1;
    // Opening a camera or a capture can take seconds: never on the UI thread, and never while
    // holding the call (the UI, voice and the network need it meanwhile).
    rt.spawn_blocking(move || {
        let current = || shared.video_gen[which].load(Ordering::SeqCst) == generation;
        // What's being sent now stops first (a camera can't be opened twice).
        let (ctx, old) = match shared.call.lock().as_mut() {
            Some(c) => (Some(c.video_ctx()), Some(c.take_video(&shared, track_id))),
            None => (None, None),
        };
        drop(old);
        let what = if track_id == track::SCREEN { "share your screen" } else { "start your camera" };
        let Some(ctx) = ctx else {
            shared.state.write().refused(format!("Couldn't {what}: join a voice channel first"));
            return;
        };
        if !current() {
            return;
        }
        // A start that fails is tried once more a moment later (Windows' capture can fail
        // while a game is changing the display); if it fails again, it's reported by itself.
        let started = match ctx.start(&shared, track_id, &source, cfg, generation) {
            Err(e) if current() && !format!("{e:#}").contains("was closed") => {
                tracing::warn!("couldn't {what} ({e:#}); trying again");
                std::thread::sleep(std::time::Duration::from_millis(1500));
                if !current() {
                    return;
                }
                ctx.start(&shared, track_id, &source, cfg, generation).inspect_err(|e| {
                    let kind = if track_id == track::SCREEN { "screen sharing didn't start" } else { "the camera didn't start" };
                    bugs::auto_report(&shared, kind, &format!("{e:#}"));
                })
            }
            r => r,
        };
        let installed = match started {
            Ok((out, info)) => {
                let mut call = shared.call.lock();
                match call.as_mut() {
                    // Still in the same call, and nobody pressed stop meanwhile.
                    Some(c) if c.session == ctx.session && current() => {
                        let replaced = c.install_video(track_id, out, info);
                        drop(call);
                        drop(replaced);
                        true
                    }
                    _ => {
                        drop(call);
                        drop(out);
                        false
                    }
                }
            }
            Err(e) => {
                if current() {
                    shared.state.write().toast(format!("Couldn't {what}: {e:#}"), true);
                }
                false
            }
        };
        if installed && track_id == track::SCREEN && shared.state.read_recursive().settings.share_audio {
            // Sound for the stream. Started without holding the call lock, since the
            // system can take a moment to set up capture.
            if let Some(src) = stream_audio_source(&source) {
                let sink = shared.call.lock().as_ref().map(|c| c.stream_audio_sink(&shared));
                if let Some(sink) = sink {
                    // The call is taken back out of the stream's sound, in case it gets in
                    // (not from the test pattern, which never has it).
                    let played = (src != audio::stream::StreamAudioSource::Synthetic).then(|| shared.played.clone());
                    // (What it sends shows on my own voice meter, unless voice meters are off.)
                    let meters_on = shared.state.read_recursive().settings.voice_meters_on();
                    let meter = shared.call.lock().as_ref().and_then(|c| c.audio.as_ref()).filter(|_| meters_on).map(|a| a.controls.screen_meter.clone());
                    match audio::stream::StreamAudio::start(src, STREAM_AUDIO_KBPS, sink, played, meter) {
                        Ok(sa) => {
                            let leftover = shared.call.lock().as_mut().map(|c| c.attach_stream_audio(sa));
                            drop(leftover);
                        }
                        Err(e) => {
                            tracing::warn!("stream audio unavailable: {e:#}");
                            shared.state.write().toast(format!("Sharing without sound: {e:#}"), true);
                        }
                    }
                }
            }
        }
        shared.refresh_call_view();
    });
}


/// The ringtone for everyone (`for_uid` none) or for someone, set to `tone` (see
/// `Engine::set_ringtone`). Sound files no ringtone uses any more are let go.
fn set_ringtone_on(shared: &Arc<Shared>, for_uid: Option<&str>, tone: Option<config::Ringtone>) {
    let settings = {
        let mut cfg = shared.config.lock();
        match (for_uid, tone.clone()) {
            (None, t) => cfg.settings.ringtone = t,
            (Some(u), Some(t)) => {
                cfg.settings.ringtones.insert(u.to_string(), t);
            }
            (Some(u), None) => {
                cfg.settings.ringtones.remove(u);
            }
        }
        shared.save_config_locked(&cfg);
        cfg.settings.clone()
    };
    {
        let mut st = shared.state.write();
        st.settings.ringtone = settings.ringtone.clone();
        st.settings.ringtones = settings.ringtones.clone();
    }
    if let Some(t) = &tone {
        ring::warm(shared, t);
    }
    let used: std::collections::HashSet<String> = settings.ringtone.iter().chain(settings.ringtones.values()).map(|t| t.file.clone()).filter(|f| !f.is_empty()).collect();
    if let Ok(dir) = std::fs::read_dir(shared.config_dir.join(ring::RINGS_DIR)) {
        for e in dir.flatten() {
            if !used.contains(&e.file_name().to_string_lossy().to_string()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    (shared.repaint)();
}

/// Back on a server after the connection dropped: follow the poker tables I had open again
/// (the server forgot I was watching when the connection went), each from a fresh snapshot,
/// or off my screen if it closed meanwhile.
pub(crate) fn rewatch_poker(shared: Arc<Shared>, key: String) {
    let tables: Vec<pyr_poker::net::TableId> = shared.state.read_recursive().servers.iter().find(|s| s.key == key).map(|s| s.poker.tables.keys().copied().collect()).unwrap_or_default();
    let Some(h) = shared.servers.lock().get(&key).cloned() else { return };
    for table in tables {
        let reply = h.request(Request::Poker { msg: pyr_poker::net::ToServer::Watch { table } });
        let (shared, key) = (shared.clone(), key.clone());
        shared.rt.clone().spawn(async move {
            let r = reply.await;
            {
                let mut st = shared.state.write();
                let Some(s) = st.server_mut(&key) else { return };
                match r {
                    Ok(Event::Poker { msg }) => {
                        let _ = s.poker.apply(msg, std::time::Instant::now());
                    }
                    Ok(Event::Error { .. }) => {
                        s.poker.forget_table(table);
                    }
                    _ => {}
                }
            }
            (shared.repaint)();
        });
    }
    // The store as it is now: the house's seeds are others once it's been started again.
    if shared.state.read_recursive().servers.iter().any(|s| s.key == key && s.poker.store.is_some()) {
        let reply = h.request(Request::Poker { msg: pyr_poker::net::ToServer::Store });
        let (shared, key) = (shared.clone(), key.clone());
        shared.rt.clone().spawn(async move {
            if let Ok(Event::Poker { msg }) = reply.await
                && let Some(s) = shared.state.write().server_mut(&key)
            {
                let _ = s.poker.apply(msg, std::time::Instant::now());
            }
            (shared.repaint)();
        });
    }
    // The casino's tables the same (blackjack, craps, baccarat, roulette): until now the one I
    // was at stayed on the screen as it was when the connection went, 0.13.28's too (a server
    // updated under a game left its table standing still till I went out and came back).
    use pyr_poker::net::ToServer;
    let (bj, craps, bac, rl, dom) = {
        let st = shared.state.read_recursive();
        let p = st.servers.iter().find(|s| s.key == key).map(|s| &s.poker);
        (p.and_then(|p| p.bj.as_ref().map(|b| b.view.id)), p.and_then(|p| p.craps.as_ref().map(|b| b.view.id)), p.and_then(|p| p.bac.as_ref().map(|b| b.view.id)), p.and_then(|p| p.rl.as_ref().map(|b| b.view.id)), p.and_then(|p| p.dom.as_ref().map(|b| b.view.id)))
    };
    let asks: [(Option<u64>, fn(u64) -> ToServer, fn(&mut poker::PokerState)); 5] = [
        (bj, |table| ToServer::BjWatch { table }, |p| p.bj = None),
        (craps, |table| ToServer::CrapsWatch { table }, |p| p.craps = None),
        (bac, |table| ToServer::BacWatch { table }, |p| p.bac = None),
        (rl, |table| ToServer::RlWatch { table }, |p| p.rl = None),
        // (0.16.32: dominó's too. That one stood still till I went out and came back.)
        (dom, |table| ToServer::DomWatch { table }, |p| p.dom = None),
    ];
    for (table, watch, forget) in asks {
        let Some(table) = table else { continue };
        let reply = h.request(Request::Poker { msg: watch(table) });
        let (shared, key) = (shared.clone(), key.clone());
        shared.rt.clone().spawn(async move {
            let r = reply.await;
            {
                let mut st = shared.state.write();
                let Some(s) = st.server_mut(&key) else { return };
                match r {
                    Ok(Event::Poker { msg }) => {
                        let _ = s.poker.apply(msg, std::time::Instant::now());
                    }
                    // (Closed meanwhile: off my screen, and the page finds another.)
                    Ok(Event::Error { .. }) => forget(&mut s.poker),
                    _ => {}
                }
            }
            (shared.repaint)();
        });
    }
}

/// Back on a server after the connection dropped mid-call: rejoin that call. A camera or
/// screen share that was on isn't turned back on by itself (the screens or windows may have
/// changed meanwhile, and you may have moved on): the app offers it (`AppState::resume_offer`).
pub(crate) fn resume_voice(shared: Arc<Shared>, key: String) {
    let r = {
        let mut st = shared.state.write();
        match &st.voice_rejoin {
            Some(r) if r.server_key == key && st.call.is_none() => {
                if r.since.elapsed() > VOICE_REJOIN_FOR {
                    st.voice_rejoin = None;
                    return;
                }
                r.clone()
            }
            _ => return,
        }
    };
    let rt = shared.rt.clone();
    rt.spawn(async move {
        // The channel may be gone, or the server may say no now.
        // (A voice channel, or a direct message's or group's call.)
        let exists = shared.state.read_recursive().server(&key).is_some_and(|s| s.channel(r.channel_id).is_some() || s.is_private(r.channel_id));
        let result = if exists { Call::join(shared.clone(), key.clone(), r.channel_id).await } else { Err(anyhow::anyhow!("the channel is gone")) };
        {
            let mut st = shared.state.write();
            // Only if nothing else happened meanwhile (the user leaving or joining elsewhere).
            if st.voice_rejoin.as_ref().map(|x| x.since) == Some(r.since) {
                st.voice_rejoin = None;
            }
            if let Err(e) = &result {
                st.toast(format!("Couldn't get back into voice: {e:#}"), true);
            }
        }
        if result.is_err() {
            if shared.call.lock().is_none() {
                *shared.call_events.lock() = None;
            }
            (shared.repaint)();
            return;
        }
        whiteboard::came(&shared);
        if r.camera || r.screen.is_some() {
            shared.state.write().resume_offer =
                Some(ResumeOffer { server_key: key.clone(), channel_id: r.channel_id, camera: r.camera, screen: r.screen.is_some() });
        }
        (shared.repaint)();
    });
}

pub(crate) fn sync_avatar(shared: Arc<Shared>, key: String) {
    let rt = shared.rt.clone();
    rt.spawn(async move {
        let (has_feature, current) = {
            let st = shared.state.read_recursive();
            match st.server(&key) {
                Some(s) => (s.has(pyr_proto::control::AVATARS_FEATURE), s.me.as_ref().and_then(|m| m.avatar.clone())),
                None => return,
            }
        };
        if !has_feature {
            return;
        }
        let Some(h) = shared.servers.lock().get(&key).cloned() else { return };
        let local = std::fs::read(shared.config_dir.join(AVATAR_FILE)).ok();
        let wanted = local.as_ref().map(|b| pyr_proto::control::avatar_id(&shared.identity.user_id(), b));
        if wanted == current {
            return;
        }
        let file_id = match local {
            Some(bytes) => {
                let Some(conn) = h.connection() else { return };
                let mime = pyr_proto::control::sniff_image(&bytes).unwrap_or("image/png");
                match net::file_put(&conn, FileKind::Avatar, "avatar.png", mime, &bytes).await {
                    Ok(id) => Some(id),
                    Err(e) => {
                        tracing::warn!("couldn't upload the profile picture: {e:#}");
                        errors::report(format!("Couldn't upload your profile picture: {e:#}"));
                        return;
                    }
                }
            }
            None => None,
        };
        if let Ok(Event::Error { message, .. }) = h.request(Request::SetAvatar { file_id }).await {
            tracing::warn!("couldn't set the profile picture: {message}");
            errors::report(format!("Couldn't set your profile picture: {message}"));
        }
    });
}

/// Server Settings → Invites, from a `ListInvites` (or `SetVanity`, `SetShortLinks`) answer.
fn store_invites(shared: &Arc<Shared>, key: &str, r: Result<Event, String>) {
    if let Some(s) = shared.state.write().server_mut(key) {
        match r {
            Ok(Event::Invites { invites, vanity, short_links, short_links_problem }) => {
                s.invites = Some(InvitesView { invites, vanity, short_links, short_links_problem });
                s.invites_error = None;
            }
            Ok(_) => {}
            Err(e) => s.invites_error = Some(e),
        }
    }
    (shared.repaint)();
}

/// A seed for a slot, made up at random: sixteen letters and digits.
pub fn random_seed_text() -> String {
    const ABC: &[u8] = b"abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut b = [0u8; 16];
    let _ = getrandom::getrandom(&mut b);
    b.iter().map(|x| ABC[*x as usize % ABC.len()] as char).collect()
}

/// `name`, or if that's taken (in any case), the first of "name 2", "name 3"... that isn't, no longer than `most` letters. One
/// that's numbered already goes on from there.
fn free_name(name: &str, taken: &[String], most: usize) -> String {
    let is_taken = |n: &str| taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    if !is_taken(name) {
        return name.to_string();
    }
    let base = name.rsplit_once(' ').filter(|(b, n)| !b.is_empty() && n.parse::<u32>().is_ok()).map_or(name, |(b, _)| b);
    (2u32..)
        .map(|n| {
            let tail = format!(" {n}");
            let room = most.saturating_sub(tail.chars().count());
            format!("{}{tail}", base.chars().take(room).collect::<String>().trim_end())
        })
        .find(|n| !is_taken(n))
        .unwrap_or_else(|| name.to_string())
}

#[cfg(test)]
mod free_name_tests {
    use super::free_name;

    /// (0.16.29) "There's already a GIF called pasted image": the second one's "pasted image 2", and so on.
    #[test]
    fn a_name_thats_taken_is_numbered() {
        let taken = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(free_name("pasted image", &taken(&["party cat"]), 40), "pasted image");
        assert_eq!(free_name("pasted image", &taken(&["Pasted Image"]), 40), "pasted image 2");
        assert_eq!(free_name("pasted image", &taken(&["pasted image", "pasted image 2", "pasted image 4"]), 40), "pasted image 3");
        assert_eq!(free_name("pasted image 2", &taken(&["pasted image", "pasted image 2"]), 40), "pasted image 3");
        assert_eq!(free_name("2", &taken(&["2"]), 40), "2 2");
        let long = "a".repeat(40);
        let n = free_name(&long, &taken(&[&long]), 40);
        assert_eq!((n.chars().count(), n.ends_with("a 2")), (40, true));
        assert_eq!(free_name("café", &taken(&["café"]), 5), "caf 2");
    }
}

#[cfg(test)]
mod audio_trouble_tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// A headset that drops out and comes back isn't said (or reported, 0.13.2); one that
    /// stays gone is, once.
    #[test]
    fn a_headset_that_comes_back_isnt_an_error() {
        let mut kept = None;
        let t0 = Instant::now();
        let down = "your microphone “Headset” stopped; reconnecting it…";
        assert_eq!(audio_trouble_to_say(&mut kept, t0, Some(down)), None);
        assert_eq!(audio_trouble_to_say(&mut kept, t0 + Duration::from_secs(9), Some(down)), None);
        // Back: nothing said.
        assert_eq!(audio_trouble_to_say(&mut kept, t0 + Duration::from_secs(10), None), None);
        assert_eq!(kept, None);
        // Gone again, and this time it stays gone.
        let t1 = t0 + Duration::from_secs(60);
        assert_eq!(audio_trouble_to_say(&mut kept, t1, Some(down)), None);
        assert_eq!(audio_trouble_to_say(&mut kept, t1 + AUDIO_TROUBLE_SAY_AFTER - Duration::from_millis(1), Some(down)), None);
        assert_eq!(audio_trouble_to_say(&mut kept, t1 + AUDIO_TROUBLE_SAY_AFTER, Some(down)).as_deref(), Some(down));
        assert_eq!(audio_trouble_to_say(&mut kept, t1 + AUDIO_TROUBLE_SAY_AFTER * 3, Some(down)), None, "said once");
        // Something else wrong: its own time.
        let other = "your speakers “Headset” stopped playing sound; reconnecting them…";
        let t2 = t1 + AUDIO_TROUBLE_SAY_AFTER * 4;
        assert_eq!(audio_trouble_to_say(&mut kept, t2, Some(other)), None);
        assert_eq!(audio_trouble_to_say(&mut kept, t2 + AUDIO_TROUBLE_SAY_AFTER, Some(other)).as_deref(), Some(other));
    }
}
