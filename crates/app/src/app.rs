//! The main window: server rail, channel list, chat / call view, member list, dialogs.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Rect, RichText, Sense, Stroke, pos2, vec2};
use pyr_engine::Engine;
use pyr_engine::config::Settings;
use pyr_engine::files::Kept;
use pyr_engine::state::{AppState, ConnStatus, ServerView, SharedFrame, VideoKey};
use pyr_proto::control::{Attachment, ChannelId, ChannelKind, MessageId, Role, RoleId, SessionId, perm};
use pyr_proto::media::track;

use crate::trail::For;
use crate::{icons, theme};

pub enum Act {
    AddServer(String),
    /// An invite link from outside the app (a web page, a launch, a link in a message): ask
    /// first, unless it's a server already joined.
    OfferJoin(String),
    /// Join a server this app just set up, with its owner link (keeps the setup dialog open).
    JoinOwned(String),
    /// Show the "Join a server" dialog.
    OpenJoin,
    RemoveServer(String),
    Retry(String),
    /// (`cards`: its links' cards, being made: for what I wrote myself, never for what a plugin sends,
    /// or it could have any page asked.)
    Send { key: String, channel: ChannelId, text: String, reply_to: Option<MessageId>, files: Vec<(String, Vec<u8>)>, cards: Option<pyr_engine::sealed::Cards> },
    /// One of mine that didn't go, sent again as it was.
    SendAgain { key: String, channel: ChannelId, nonce: String, cards: Option<pyr_engine::sealed::Cards> },
    /// (0.16.26) A message sent on to other places, with a note after it (forward.rs).
    Forward { key: String, message: Arc<pyr_proto::control::Message>, to: Vec<(String, pyr_engine::forward::Place)>, note: String },
    Edit { key: String, id: MessageId, text: String, cards: Option<pyr_engine::sealed::Cards> },
    Delete { key: String, id: MessageId },
    React { key: String, id: MessageId, emoji: String, add: bool },
    LoadHistory { key: String, channel: ChannelId, older: bool },
    SetActive { key: String, channel: ChannelId },
    /// Not looking at any channel (the friends list).
    ClearActive,
    /// Mute or unmute a server (no channel) or a channel / conversation.
    MuteChat { key: String, channel: Option<ChannelId>, muted: bool },
    /// Fold a part of a server's channel list away, or open it again (0.16.25).
    Fold { key: String, kind: ChannelKind, on: bool },
    /// Leave the channels muted there out of a server's list, or list them again (0.16.25).
    HideMuted { key: String, on: bool },
    /// What a server pings me for (0.16.25).
    ServerPings { key: String, pings: pyr_engine::config::Pings },
    /// Set (or remove) a server's icon from part of an image: (bytes, cx, cy, frac).
    SetServerIcon { key: String, bytes: Option<(Arc<Vec<u8>>, f32, f32, f32)> },
    AddEmoji { key: String, name: String, bytes: Vec<u8> },
    ListBugs(String),
    SetBugStatus { key: String, id: i64, status: pyr_proto::control::BugStatus },
    SetBugReports { key: String, on: bool },
    /// Send a bug report; `turn_on`: the bug server is mine, so switch collecting on there first.
    ReportBug { title: String, body: String, include_log: bool, turn_on: Option<String> },
    /// The server's GIPHY key (owner only; "" turns GIF search off).
    SetGiphyKey { key: String, giphy: String },
    /// The server's KLIPY app key (owner only; "" turns KLIPY off).
    SetKlipyKey { key: String, klipy: String },
    /// The server's AFK channel and its minutes (None: off).
    SetAfk { key: String, channel: Option<pyr_proto::control::ChannelId>, minutes: u32, does: pyr_proto::control::AfkDoes },
    /// Quit for real (Settings → Quit Pyr).
    Quit,
    /// Look for a newer Pyr right away (Check for updates).
    CheckUpdates,
    /// Call the other person in a direct message (`video`: with the camera on).
    CallDm { key: String, channel: ChannelId, video: bool },
    /// Call someone (from a menu on their name): their conversation on that server, opened.
    CallPerson { key: String, uid: String, video: bool },
    /// Ring them again (they declined, or didn't answer).
    RingAgain,
    /// Answer a call ringing here (or join one going on in a conversation).
    AnswerCall { key: String, channel: ChannelId, video: bool },
    DeclineCall { key: String, channel: ChannelId },
    /// Show a direct message conversation.
    ShowDm { key: String, channel: ChannelId },
    /// Start a group with these people (`call`: and call them there; `from`: the direct
    /// message whose call moves there).
    CreateGroup { key: String, members: Vec<String>, call: Option<bool>, from: Option<ChannelId> },
    /// Add people to a group (`ring`: we're in its call, so ring them into it).
    AddToGroup { key: String, channel: ChannelId, members: Vec<String>, ring: bool },
    LeaveGroup { key: String, channel: ChannelId },
    RenameGroup { key: String, channel: ChannelId, name: String },
    /// Open an installed program (plugin).
    PluginOpen(String),
    /// Open an add-on's panel.
    AddonPanel(String),
    /// Fetches something from somebody's Studio that they sent me (a file in a direct message), to try.
    TryMade { key: String, id: String },
    /// Opens an app made in the Studio (0.17.0), by its id in the Library.
    OpenMade(String),
    /// "/name args" in a channel, for an add-on: its answer is sent there.
    AddonCommand { addon: String, name: String, args: String, key: String, channel: ChannelId, reply_to: Option<MessageId> },
    /// Send a plugin in for the Pyr Library (`turn_on`: the library server, when it's mine).
    SubmitPlugin { submission: pyr_proto::control::PluginSubmission, turn_on: Option<String> },
    /// The library owner: plugins sent in, one's files, and what becomes of one.
    ListSubmissions(String),
    OpenSubmission { key: String, id: i64 },
    /// `note` goes to the sender.
    SetSubmissionStatus { key: String, id: i64, status: pyr_proto::control::SubmissionStatus, note: String },
    SetPluginSubmissions { key: String, on: bool },
    /// Try a skin sent in (its files fetched with `OpenSubmission`) before approving it.
    TrySentInSkin { key: String, id: i64 },
    /// Run an app or a plugin made in the Studio that was sent in to the Library (its files here already), to see what it is.
    TrySentInMade { key: String, id: i64 },
    /// Back to the skin in use (stop trying one).
    StopTryingSkin,
    /// Wear an installed skin ("": Campfire, Pyr's own).
    WearSkin(String),
    /// A piece of the skin in use, turned off or worn from another skin.
    ChangePiece(pyr_proto::skin::Piece, pyr_engine::config::PieceChange),
    /// Every piece of the skin in use as the skin has it.
    ResetPieces,
    /// The look worn now, kept under a name; one kept, worn again; and one let go of.
    KeepMix(String),
    WearMix(String),
    DropMix(String),
    /// My own mouse pointer, whatever the skin (kept in the settings).
    OwnCursor(bool),
    /// How big a skin's mouse pointer is, in percent (kept in the settings).
    CursorSize(u32),
    /// Compact mode on or off, and its window kept over the others (kept in the settings: compact.rs).
    Compact(bool),
    CompactOnTop(bool),
    /// Someone's screen in a window of its own, or back in Pyr's (watched from now on, if it wasn't); and those windows kept over the others
    /// (kept in the settings: popped.rs).
    Popped { key: VideoKey, on: bool },
    PoppedOnTop(bool),
    /// My status: Online (idle worked out from the keyboard and mouse), Idle by my own say-so,
    /// Do Not Disturb, or Invisible.
    SetStatus(pyr_engine::idle::Status),
    /// What's going on with me, till `until` (ms since 1970; none: till I clear it), or nothing.
    SayCustom { text: Option<String>, until: Option<i64> },
    /// The ringtone for everyone (`uid` none) or someone (`tone` none: the default, Sunrise,
    /// or the same as everyone's).
    SetRingtone { uid: Option<String>, tone: Option<pyr_engine::config::Ringtone> },
    /// Hear a ringtone (none: the default, Sunrise).
    PreviewRingtone(Option<pyr_engine::config::Ringtone>),
    /// A picture added as one of a server's own GIFs, for everyone there.
    AddServerGif { key: String, name: String, bytes: Vec<u8> },
    RemoveServerGif { key: String, id: String },
    RenameServerGif { key: String, id: String, name: String },
    /// A ringtone cut from a sound file (seconds `start` to `end` of its 48 kHz stereo).
    AddRingtoneFile { uid: Option<String>, name: String, pcm: Arc<Vec<f32>>, start: f32, end: f32 },
    /// Make sure someone is who they say: compare words, or ask something only they'd know.
    CompareWords { key: String, uid: String },
    AskThem { key: String, uid: String, question: String, answer: String },
    /// Answering someone making sure of me (handshake ids).
    AcceptWords(String),
    AnswerQuestion { sid: String, answer: String },
    WordsSaid { sid: String, matched: bool },
    ItIsThem(String),
    DeclineHandshake(String),
    DismissHandshake(String),
    ForgetVerified(String),
    /// The vouches on this server, fetched again.
    RefreshVouches(String),
    InstallSkin(pyr_proto::library::SkinEntry),
    RemoveSkin(String),
    /// Star (or unstar) a plugin or skin in the Library (`skin:<id>` for a skin).
    ToggleFavorite(String),
    /// How the Library is sorted.
    SortLibrary(String),
    /// Pyr Poker installed or removed (see `Settings::poker_installed`).
    InstallPoker(bool),
    /// Streamer mode on or off (kept in the settings).
    StreamerMode(bool),
    /// Streamer mode's layout at a game: the room kept for a camera ("", "left", "right"), and
    /// whether the game fills Pyr's window.
    StreamLayout { room: Option<String>, stage: Option<bool> },
    /// What I sent in to the Pyr Library, and where it stands.
    MySubmissions,
    AddFriend(String),
    AcceptFriend(String),
    RemoveFriend(String),
    Block(String),
    Unblock(String),
    RemoveEmoji { key: String, id: String },
    RenameEmoji { key: String, id: String, name: String },
    /// Save part of an image as my profile picture (see `make_avatar_crop`).
    SetAvatarCropped { bytes: Arc<Vec<u8>>, cx: f32, cy: f32, frac: f32 },
    /// Play the message sound at this volume (settings).
    TestSound(f32),
    /// Open the direct message conversation with someone on this server.
    OpenDm { key: String, uid: String },
    Typing { key: String, channel: ChannelId },
    CreateChannel { key: String, name: String, kind: ChannelKind, private: bool, view_roles: Vec<RoleId> },
    SetChannelAccess { key: String, channel: ChannelId, access: ChannelAccess },
    UpdateChannel { key: String, channel: ChannelId, name: Option<String>, topic: Option<String> },
    DeleteChannel { key: String, channel: ChannelId },
    /// Send an idea for Pyr.
    SuggestIdea { title: String, body: String },
    /// My screen share's sound muted (or not) from my end.
    StreamMuted(bool),
    /// Drawing on a screen share (0.16.22; see `draw` and `pyr_engine::ink`): the pen down on
    /// `on`'s, where it goes, and up. Points are 0 to 1 across the picture and down it.
    DrawStart { on: pyr_proto::control::SessionId, nib: pyr_engine::ink::Nib, at: (f32, f32) },
    DrawTo(Vec<(f32, f32)>),
    DrawEnd,
    /// A shape or words there, as they are now (0.17.3); let go of; and taken back, the last of mine or all.
    DrawWhole { on: pyr_proto::control::SessionId, nib: pyr_engine::ink::Nib, points: Vec<(f32, f32)>, text: Option<String>, done: bool },
    DrawDrop,
    DrawUndo { on: pyr_proto::control::SessionId, all: bool },
    /// Things done to someone's whiteboard (0.17.3; see `whiteboard`).
    Board(pyr_proto::control::SessionId, Vec<pyr_engine::whiteboard::Do>),
    /// Ask someone to let me draw on their screen share.
    AskDraw(pyr_proto::control::SessionId),
    /// Let someone draw on mine, or not (or no longer).
    AnswerDraw { to: pyr_proto::control::SessionId, allow: bool },
    /// Someone's asking went unanswered for a minute: its card goes.
    ForgetDrawAsk { key: String, from: pyr_proto::control::SessionId },
    /// A channel dragged just above `before` (or last).
    MoveChannel { key: String, channel: ChannelId, before: Option<ChannelId> },
    /// Someone in voice dragged (or sent with Move to) into another voice channel.
    MoveMember { key: String, uid: String, channel: ChannelId },
    /// Invite someone to the voice channel I'm in (Invite to the channel).
    InviteToVoice { key: String, uid: String },
    /// An invite to a table answered (Join or Not now), or gone (see `corner_invites`).
    AnswerTableInvite { key: String, table: pyr_poker::net::TableRef, from: String, join: bool },
    /// Prop bets (see `props`): look props up, open one, bet, cash out, settle, call off, and
    /// the New prop bet window (prefilled from `/prop`).
    PropGet { key: String, ids: Vec<u64> },
    PropOpen { key: String, channel: ChannelId, question: String, outcomes: Vec<String>, depth: u64, closes_in: u64, category: String },
    PropBet { key: String, id: u64, outcome: usize, chips: u64, min_shares: f64 },
    PropCashOut { key: String, id: u64, outcome: usize },
    PropSettle { key: String, id: u64, outcome: usize },
    PropVoid { key: String, id: u64 },
    NewProp { key: String, channel: ChannelId, question: String, outcomes: Vec<String> },
    /// Join a game's room from its invite (`https://pyr.gg/<game>/<ROOM>`).
    PlayInvite { game: String, room: String },
    /// Open a program (in a room, from an invite or after an update).
    OpenProgram { id: String, room: Option<String> },
    /// Close an open program, update it and open it again (its card's Update while it runs).
    UpdateProgram(String),
    /// Send a file of any kind in a direct message or group (0.13.13).
    SendDmFile { key: String, channel: ChannelId, path: std::path::PathBuf },
    /// Stop sending one (or dismiss one that stopped).
    CancelDmFile { key: String, id: u64 },
    /// Save a file from a direct message there.
    SaveDmFile { key: String, id: String, path: std::path::PathBuf },
    /// Stop saving one, or forget one saved.
    DismissDmSave { key: String, id: String },
    /// An invite to a voice channel answered: Join (`join`) or Not now.
    AnswerVoiceInvite { key: String, channel: ChannelId, from: String, join: bool },
    /// An invite for the Invite dialog (one of mine with these settings, if it still works;
    /// `fresh`: a new one regardless, as Generate a new link makes).
    CreateInvite { key: String, max_uses: Option<u32>, expires_secs: Option<u64>, fresh: bool },
    /// Server Settings → Invites.
    ListInvites { key: String },
    /// Server Settings → Audit log: the newest entries (only `by`'s, only `action`s), or with
    /// `older` the next page.
    AuditLog { key: String, by: Option<String>, action: Option<pyr_proto::control::AuditAction>, older: bool },
    RevokeInvite { key: String, code: String },
    SetVanity { key: String, code: Option<String> },
    SetShortLinks { key: String, on: bool },
    /// A bot invite for the Claude connector on this PC (Server Settings → Bots).
    AddClaude { key: String },
    CreateBotInvite { key: String },
    /// After a dropped call came back: turn the camera back on (`camera`), or not, and done
    /// with the offer to share the screen again (`screen`).
    SettleResume { camera: bool, screen: bool, turn_on_camera: bool },
    Kick { key: String, uid: String, ban: bool },
    ServerMute { key: String, uid: String, muted: bool },
    ServerDeafen { key: String, uid: String, deafened: bool },
    SetRole { key: String, uid: String, role: Role },
    RenameServer { key: String, name: String },
    SetName(String),
    Join { key: String, channel: ChannelId },
    Leave,
    Mute(bool),
    Deafen(bool),
    Camera(bool),
    StartScreen(String),
    StopScreen,
    Watch { session: SessionId, track: u8, on: bool },
    Volume { uid: String, volume: f32 },
    StreamVolume { uid: String, volume: f32 },
    /// Someone's volume for me (their voice, or `stream`: their stream's sound) as a mixer
    /// fader moves: heard at once, kept on this PC when `save` (once it's let go).
    PersonVolume { uid: String, volume: f32, stream: bool, save: bool },
    /// Everything I hear (0 to 2), as the mixer's ALL fader moves.
    OutputVolume { volume: f32, save: bool },
    /// How loud the soundboard is for me (0 to 2), as its fader moves (0.16.23): heard at once, kept
    /// when `save`; and muted for me, or not.
    BoardVolume { volume: f32, save: bool },
    BoardMuted(bool),
    /// How loud I'm sent (0 to 2), as the mixer's MY MIC fader moves.
    InputGain { gain: f32, save: bool },
    Settings(Settings),
    /// What was answered to the card about the noise around me (0.16.27).
    Noise(crate::noise_card::Answer),
    MicTest(bool),
    /// Settings → Voice & Video's Test output (0.16.18), or with `beep` the beep when Output
    /// volume is let go of.
    TestOutput { beep: bool },
    RefreshDevices,
    DiscardPending { key: String, channel: ChannelId, nonce: String },
    Copy(String),
    CreateRole { key: String, name: String, color: u32, perms: u64, hoist: bool },
    UpdateRole { key: String, id: RoleId, name: Option<String>, color: Option<u32>, perms: Option<u64>, hoist: Option<bool>, shift: i32 },
    DeleteRole { key: String, id: RoleId },
    SetMemberRoles { key: String, uid: String, roles: Vec<RoleId> },
    /// A new profile picture (any image; it's cropped and resized), or none.
    SetAvatar(Option<Vec<u8>>),
    SaveImage { name: String, bytes: Arc<Vec<u8>> },
    /// Copy picture: onto the clipboard (see `images::copy_picture`).
    CopyPicture { name: String, bytes: Arc<Vec<u8>> },
    Toast(String, bool),
    /// Something asked for that can't be done (a limit, not there yet): shown like an error,
    /// but it's no bug, so it isn't reported by itself.
    Refused(String),
    /// Play a soundboard sound for everyone in the call (see `soundboard.rs`).
    PlaySound(pyr_engine::config::SoundRef),
    /// Hear a soundboard sound yourself, nobody else.
    PreviewSound(pyr_engine::config::SoundRef),
    /// Stop every soundboard sound playing here.
    StopSounds,
    /// Add part (`start` to `end` seconds) of a picked file to a server's soundboard.
    AddSound { key: String, name: String, emoji: String, volume: f32, pcm: Arc<Vec<f32>>, start: f32, end: f32 },
    EditSound { key: String, id: String, name: String, emoji: String, volume: f32 },
    RemoveSound { key: String, id: String },
    /// Don't play someone's soundboard sounds here (or do again).
    MuteSoundboard { uid: String, muted: bool },
}

/// The role being edited in server settings.
#[derive(Clone, Debug, PartialEq)]
pub struct RoleEdit {
    pub id: RoleId,
    pub name: String,
    pub color: [u8; 3],
    pub perms: u64,
    pub hoist: bool,
}

#[derive(Clone)]
pub enum Dialog {
    /// "Join a server" with an invite link.
    AddServer { link: String, error: Option<String> },
    /// "Join this server?" for a link that came from outside the app.
    ConfirmJoin { link: String },
    /// Create or join?
    AddChoice,
    /// The create-a-server wizard (its state is in `UiState::create`).
    Create,
    CreateChannel { key: String, kind: ChannelKind, name: String, access: ChannelAccess },
    /// What a server pings me for (its Notification settings, from the menu under its name).
    ServerPings { key: String },
    /// Forward to (forward.rs): the message, of which server, where it's to go, what's looked for and the note.
    Forward { key: String, message: Arc<pyr_proto::control::Message>, picked: Vec<(String, pyr_engine::forward::Place)>, search: String, note: String },
    /// Set a custom status (custom_status.rs): what's being typed, and how long it'll stay.
    CustomStatus { text: String, after: crate::custom_status::After },
    /// `before`: who could see and post in it when the dialog opened (to tell what changed). `afk`:
    /// whether it's the AFK channel, now and then too (None: it can't be, or that's not mine to say).
    EditChannel { key: String, channel: ChannelId, name: String, topic: String, access: ChannelAccess, before: ChannelAccess, afk: Option<[crate::dialogs::AfkEdit; 2]> },
    /// Invite People: `expire` and `uses` index `invites::EXPIRE` and `invites::USES`;
    /// `editing` shows those choices.
    Invite { key: String, expire: usize, uses: usize, editing: bool },
    /// Tab 0: overview; 1: roles; 2: emoji; 3: backups; 4: soundboard; 5: bots; 6: GIFs; 7: invites.
    ServerSettings { key: String, name: String, tab: u8 },
    LeaveServer { key: String, name: String },
    /// "Delete message?" (see `chat.rs`).
    DeleteMessage { key: String, channel: ChannelId, id: MessageId },
    Settings { tab: u8 },
    ScreenPicker { selected: Option<String> },
    /// Report a bug in Pyr (see the engine's `bugs.rs`).
    ReportBug { title: String, body: String, include_log: bool },
    /// An idea for Pyr (a feature request).
    SuggestIdea { title: String, body: String },
    /// The owner's inbox of Pyr bug reports for a server; `filter`: 0 new, 1 approved,
    /// 2 fixed, 3 rejected.
    BugReports { key: String, filter: u8 },
    /// The Pyr Library's owner: plugins sent in (filter: 0 new, 1 approved, 2 listed,
    /// 3 rejected), and which file is open (submission id, path).
    /// The library owner's plugins (or `skins`) sent in.
    PluginSubmissions { key: String, skins: bool, filter: u8, open_file: Option<(i64, String)> },
    /// Add or edit a soundboard sound (its state is in `UiState::sb`).
    SoundEditor,
    /// "Delete this sound?" (`from_settings`: go back to Server Settings after).
    RemoveSound { key: String, id: String, name: String, from_settings: bool },
    /// Pyr Casino's keys (0.13.26): every game's moves and their keys, to change.
    CasinoKeys(crate::casino::keys::KeysWindow),
    /// Pick people: for a new group (`channel` none), to add to a group, or to make a group
    /// with the other person in a direct message (see `calls.rs`).
    AddPeople { key: String, channel: Option<ChannelId>, picked: Vec<String>, search: String },
    RenameGroup { key: String, channel: ChannelId, name: String },
    LeaveGroup { key: String, channel: ChannelId, name: String },
    /// "Make sure it's really them": the question to ask, and the answer I expect.
    AskThem { key: String, uid: String, question: String, answer: String },
}

/// Who can see a channel and who can send messages in it (see `Channel::private`), as the
/// channel dialogs edit it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChannelAccess {
    pub private: bool,
    pub view_roles: Vec<RoleId>,
    pub read_only: bool,
    pub post_roles: Vec<RoleId>,
}

impl ChannelAccess {
    pub fn of(c: &pyr_proto::control::Channel) -> ChannelAccess {
        ChannelAccess { private: c.private, view_roles: c.view_roles.clone(), read_only: c.read_only, post_roles: c.post_roles.clone() }
    }
}

/// What the microphone buttons say when a moderator has server muted you.
pub(crate) const SERVER_MUTED: &str = "A moderator server muted you here. Only a moderator can unmute you.";
/// And the deafen buttons, server deafened.
pub(crate) const SERVER_DEAFENED: &str = "A moderator server deafened you here. Only a moderator can undeafen you.";
/// The height of a person's row under a voice channel (Discord's spacing).
const VOICE_MEMBER_H: f32 = 30.0;
/// The same, when what's by their name goes on a line under it.
const VOICE_MEMBER_TWO_H: f32 = 44.0;

/// How somebody in a voice channel is laid out on their row, `row_w` wide: how high it is, where their name's line is from its top and
/// what's under it, if anything is, and how wide their voice meter is, if there's room for it by their name.
///
/// (0.16.29) Blue: "Bongo's name doesn't line up". His name and the meter didn't quite fit on one line, so it went on one of its own
/// under the name, and there's nothing to see of it till he talks: a tall row, his name high in it and his picture in the middle. A
/// row's only tall for what's there to be seen now; the meter takes what the name leaves it, and where that's too little the light
/// round their picture moves with their voice instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VoiceRow {
    pub h: f32,
    pub name_y: f32,
    pub under: Option<f32>,
    pub meter: Option<f32>,
}

/// The room somebody's voice meter takes, its gaps with it; and the least there's any use in.
const METER: f32 = 36.0;
const LEAST_METER: f32 = 22.0;

/// (`name_w`: their name's, with the shield by it; `marks_w`: the marks' but the meter's; `live`: they're sharing, which always goes
/// under their name, so it's in the same place for everybody who is.)
pub(crate) fn voice_row(row_w: f32, name_w: f32, marks_w: f32, live: bool, meter_on: bool) -> VoiceRow {
    // (The name starts 78 in and stops 10 short of the right.)
    let room = row_w - 88.0;
    if marks_w > 0.0 && (live || name_w + 6.0 + marks_w > room) {
        // The name and what's under it, the two of them in the middle of the row as the picture is; the meter's under it too.
        return VoiceRow { h: VOICE_MEMBER_TWO_H, name_y: 13.5, under: Some(32.0), meter: meter_on.then_some(METER) };
    }
    let left = room - name_w - 6.0 - marks_w;
    VoiceRow { h: VOICE_MEMBER_H, name_y: VOICE_MEMBER_H / 2.0, under: None, meter: (meter_on && left >= LEAST_METER).then(|| left.min(METER)) }
}

/// What can show by someone's name under a voice channel.
#[derive(Clone, Copy)]
pub(crate) enum VoiceMark {
    /// They walked away (their AFK key).
    Afk,
    Live,
    Camera,
    Deaf(Color32),
    Mute(Color32),
}

/// What shows by the name of someone in a voice channel, from the right (after their voice meter: `voice_row`): that they're away,
/// LIVE, camera, deafened, muted.
pub(crate) fn voice_marks(s: &ServerView, p: &pyr_proto::control::VoiceParticipant) -> Vec<VoiceMark> {
    let mut marks: Vec<VoiceMark> = Vec::new();
    // (Walked away: the first thing to know, right by their name.)
    if s.members.get(&p.user_id).is_some_and(|m| m.afk) {
        marks.push(VoiceMark::Afk);
    }
    if p.tracks.iter().any(|t| t.id == pyr_proto::media::track::SCREEN) {
        marks.push(VoiceMark::Live);
    }
    if p.tracks.iter().any(|t| t.id == pyr_proto::media::track::CAMERA) {
        marks.push(VoiceMark::Camera);
    }
    // Deafened (red: by a moderator), and muted (red: by a moderator), like
    // Discord's; deafening yourself mutes you too, so that shows just the one.
    if p.server_deaf || p.self_deaf || p.afk_deaf {
        marks.push(VoiceMark::Deaf(if p.server_deaf { theme::LIVE() } else { theme::DIM() }));
    }
    // (Nobody's heard in the AFK channel: that's no moderator's doing. Where
    // it deafens them too, that shows just the one.)
    if p.afk_deaf {
    } else if p.server_mute {
        marks.push(VoiceMark::Mute(if p.afk { theme::DIM() } else { theme::LIVE() }));
    } else if p.self_mute && !p.self_deaf {
        marks.push(VoiceMark::Mute(theme::DIM()));
    }
    marks
}

impl VoiceMark {
    /// The room it takes, gap included.
    pub(crate) fn width(&self) -> f32 {
        match self {
            VoiceMark::Live | VoiceMark::Afk => 40.0,
            _ => 20.0,
        }
    }

    /// Drawn in its room, which starts at `at.x` (centered on `at.y`).
    pub(crate) fn paint(&self, p: &egui::Painter, at: egui::Pos2) {
        let y = at.y;
        let icon = |x: f32| Rect::from_center_size(pos2(x + 10.0, y), vec2(16.0, 16.0));
        match *self {
            VoiceMark::Afk => afk_tag(p, pos2(at.x + 3.0, y)),
            VoiceMark::Live => {
                let b = Rect::from_min_max(pos2(at.x + 3.0, y - 8.0), pos2(at.x + 37.0, y + 8.0));
                p.rect_filled(b, crate::theme::r(4), theme::LIVE());
                p.text(b.center(), egui::Align2::CENTER_CENTER, "LIVE", theme::bold_font(10.0), Color32::WHITE);
            }
            VoiceMark::Camera => icons::camera(p, icon(at.x), theme::DIM(), false),
            VoiceMark::Deaf(c) => icons::headphones(p, icon(at.x), c, true),
            VoiceMark::Mute(c) => icons::mic(p, icon(at.x), c, true),
        }
    }
}

/// The owner's Bug reports window with fewer waiting reports in its list than the server
/// counts: a report that comes in while the window is open brings the list again by itself,
/// and ones still missing after that are said to be.
#[derive(Clone, Copy)]
pub struct BugsShort {
    /// Since when it's been short.
    pub since: Instant,
    /// The server's count the list was last asked for again at, and when.
    pub asked: Option<(u64, Instant)>,
    /// It's been said that the list had no room for the rest (and stays said while that's so).
    pub said: bool,
}

impl UiState {
    /// Whether a picture's a moving one (its file's looked at once).
    pub fn picture_moves(&mut self, key: &str, file: &Kept) -> bool {
        if let Some(m) = self.moves.get(key) {
            return *m;
        }
        let Some(b) = file.bytes() else { return false };
        let m = crate::images::is_animated(&b);
        self.moves.insert(key.to_string(), m);
        m
    }
}

#[derive(Default)]
pub struct UiState {
    pub server: Option<String>,
    /// Someone's profile card, from clicking their name in a voice channel: (server, user, the
    /// name's row, which the card opens beside).
    pub profile_card: Option<(String, String, Rect)>,
    /// (0.16.21) A profile card opened from someone's big tile in a call: (the tile, where it
    /// was clicked). The card opens by the click, not beside the whole tile.
    pub profile_card_at: Option<(Rect, egui::Pos2)>,
    /// "Join and Watch" from someone's profile: once we're in their voice channel, watch
    /// their stream (server, channel, their session, when it was asked).
    pub watch_after_join: Option<(String, ChannelId, SessionId, Instant)>,
    pub channel: HashMap<String, ChannelId>,
    /// (0.16.26) A message to go to in a conversation, loading what's before it if need be; and the one last
    /// gone to, which lights up for a moment.
    pub go_to: Option<crate::chat::GoTo>,
    pub lit: Option<(MessageId, Instant)>,
    /// A channel being dragged into another place in the list: (server, channel).
    pub channel_drag: Option<(String, ChannelId)>,
    /// The menu under a server's name is open (which server's), and where the name is (0.16.25:
    /// server_menu.rs).
    pub server_menu: Option<String>,
    pub server_name_at: Option<Rect>,
    /// Someone in voice being dragged to another voice channel: (server, who, from where).
    pub member_drag: Option<(String, String, ChannelId)>,
    pub call_view: bool,
    pub drafts: HashMap<(String, ChannelId), String>,
    pub reply: Option<(MessageId, String)>,
    pub editing: Option<(MessageId, String)>,
    pub members_open: bool,
    pub call_chat_open: bool,
    /// The call's mixer is open (see `mixer`), and what it keeps between frames.
    pub mixer_open: bool,
    pub mixer: crate::mixer::MixerUi,
    pub focus: Option<VideoKey>,
    /// With nothing picked, the big tile follows whoever talks (like Discord): who it is now,
    /// and since when. `grid_view` turns that off (everyone the same size).
    pub speaker_focus: Option<(VideoKey, Instant)>,
    pub grid_view: bool,
    /// Volumes from before "Mute" in a tile's menu, to go back to on "Unmute".
    pub premute_volume: HashMap<(String, bool), f32>,
    /// Where moving pictures are in their loop (seconds): this clock only runs while Pyr's
    /// window is in front, so they wait while it's in the background (and use no power).
    pub anim_clock: f64,
    anim_last: Option<f64>,
    /// The window is in front (moving pictures play).
    pub anim_on: bool,
    /// When something last went on in it (0.16.29: a table at rest is drawn less often).
    pub stirred: crate::casino::pace::Stirred,
    /// When moving pictures in chat play (`Settings::play_gifs`), as of this frame.
    pub play_gifs: String,
    /// Which pictures move (by file id; known once looked at).
    pub moves: HashMap<String, bool>,
    /// A stream filling the whole screen, and whether the window is in full screen for it.
    pub fullscreen: Option<VideoKey>,
    pub fullscreen_on: bool,
    /// What Escape gets out of (0.17.3).
    pub esc: crate::esc::Out,
    /// Drawing on the screen shares in this window (0.16.22; see `draw`).
    pub pens: crate::draw::Pens,
    /// The whiteboard that's open, and what I'm doing on it (0.17.3).
    pub(crate) board: crate::whiteboard::BoardUi,
    /// How far in I've gone on each screen share I'm watching (0.16.24; see `zoom`).
    pub(crate) zooms: HashMap<VideoKey, crate::zoom::Zoom>,
    /// Streamer mode, as the settings have it (read each frame), and a change asked for, to
    /// save. It's on only when I turn it on (0.13.2; it used to come on by itself while I shared
    /// my screen).
    pub streamer_mode: bool,
    pub streamer_set: Option<bool>,
    /// Streamer mode's layout at a game (as the settings have it, read each frame).
    pub stream_room: String,
    pub stream_stage: bool,
    /// A click on a video tile, acted on once it's clearly not a double-click.
    pub pending_click: Option<(VideoKey, Instant)>,
    /// (0.18.1) The last click on the name of someone who's sharing their screen: two of them open that.
    pub name_click: Option<crate::by_name::Click>,
    /// The share picker's live preview: what it shows, and its picture (with when it came).
    pub preview_source: Option<String>,
    pub preview_tex: Option<(egui::TextureHandle, Instant)>,
    pub dialog: Option<Dialog>,
    /// Which dialog (and wizard page) was showing last frame, so a dialog that just opened, or
    /// the wizard's next page, starts at its top.
    pub dialog_shown: Option<(std::mem::Discriminant<Dialog>, u8)>,
    pub react_picker: Option<MessageId>,
    pub composer_emoji: bool,
    /// The GIF picker over the message box (the GIF button, or typing /giphy), its search
    /// words, and whether its search box should take the cursor.
    pub gif_picker: bool,
    pub gif_search: String,
    pub gif_focus: bool,
    /// Error notices closed with Dismiss, and the one just copied (for "Copied").
    pub toasts_dismissed: HashSet<u64>,
    /// Notices to show once the frame has let go of the state (see `PyrApp::toast`).
    pub toasts_waiting: Vec<(String, bool)>,
    pub noes_waiting: Vec<String>,
    /// A bug report's text from when Send was clicked until it has gone (a report that
    /// doesn't go is never lost), and the last finished send acted on.
    pub bug_draft: Option<(String, String, bool)>,
    pub bug_seen: u64,
    pub toast_copied: Option<(u64, Instant)>,
    pub last_typing: Option<Instant>,
    pub requested: HashSet<(String, ChannelId)>,
    /// Settings → My Account's name box, as typed (from your name when Settings opens).
    pub name_draft: Option<String>,
    /// Settings' search box (it narrows the pages listed down its left).
    pub settings_search: String,
    /// What the last Check for updates asked for here found, and when (Settings → About says).
    pub update_answer: Option<(crate::update::Checked, Instant)>,
    /// My profile picture as last read from its file: (when the file was changed and how big
    /// it is, its key in `images`, its bytes). See `PyrApp::my_avatar`.
    pub my_avatar: Option<((Option<std::time::SystemTime>, u64), String, Arc<Vec<u8>>)>,
    /// The welcome screen's name box, as typed (your name to start with, once: an empty box
    /// stays empty, so typing a new name never ends up in front of the old one).
    pub welcome_name: Option<String>,
    pub create: Option<crate::create::CreateState>,
    /// Images waiting to be sent, per channel: (file name, bytes).
    pub attach: HashMap<(String, ChannelId), Vec<crate::chat::Attached>>,
    /// An image open in the full-size viewer: (server key, the image), and how a moving one
    /// is playing there.
    pub viewer: Option<(String, Attachment)>,
    pub viewer_play: crate::chat::ViewerPlay,
    /// Scrolling with the middle button (see `glide.rs`).
    pub glide: crate::glide::Glide,
    /// Where each conversation is scrolled to, kept steady while things load (see `chat.rs`).
    pub chat_scroll: HashMap<(String, ChannelId), crate::chat::ChatScroll>,
    /// Each conversation's messages' heights as last laid out (see `chat::MsgHeight`).
    pub msg_heights: HashMap<(String, ChannelId), HashMap<pyr_proto::control::MessageId, crate::chat::MsgHeight>>,
    /// While drawing a conversation: pictures load only inside this (near the screen); `None`
    /// elsewhere, where they always load.
    pub load_rect: Option<Rect>,
    /// The messages' own part of the window, and the pass it was last drawn in.
    pub chat_area: Option<(u64, Rect)>,
    /// Where a YouTube video's mini player is and how big, while it's being moved or pulled (tube.rs), and by which of
    /// its edges, from what.
    pub tube_box: Option<[i32; 3]>,
    pub tube_pull: Option<crate::tube::Pull>,
    /// The video that plays in the chat, being pulled wider or narrower: how wide it is, till that's kept; and by what.
    pub tube_wide: Option<i32>,
    pub tube_wider: Option<crate::tube::Wider>,
    /// And where it's been put, since Pyr was opened, over what fills the screen and over a program (which are never kept).
    pub tube_else: [Option<[i32; 3]>; 2],
    /// YouTube stopped a video that played here: till Pyr's opened again, they play in the browser.
    pub tube_refused: bool,
    /// How big GIFs were, so their space is kept before they load.
    pub gif_sizes: crate::giphy::GifSizes,
    /// GIFs near the screen this frame whose size isn't known until they load.
    pub gifs_waiting: usize,
    pub role_edit: Option<RoleEdit>,
    /// Ctrl+V was down last frame (to catch an image paste once).
    pub paste_down: bool,
    /// The home screen (friends and direct messages) instead of a server.
    pub home: bool,
    /// The Plugins page is showing (instead of a server or home).
    pub plugins_open: bool,
    /// The direct message conversation open on the home screen: (server, conversation).
    pub dm: Option<(String, ChannelId)>,
    /// Friends list shows everyone, not just who's online.

    /// The (server, channel) last reported to the engine as being looked at.
    pub active_view: Option<(String, ChannelId)>,
    /// A conversation's been drawn on this pass, to be read (0.17.1), and whether it's scrolled up to what's older. None: nothing of the kind's on
    /// the page, so what comes in is unread, wherever it is.
    pub reads: Option<bool>,
    /// Highlighted row in the @mention list.
    pub mention_sel: usize,
    /// A new profile picture being framed (zoom and drag) before it's saved.
    pub avatar_crop: Option<crate::avatar_edit::AvatarCrop>,
    /// One that's been chosen, still being read.
    pub avatar_opens: Option<crate::avatar_edit::Opens>,
    /// The emoji picker's search and scroll.
    pub picker: crate::emoji_picker::PickerState,
    /// The GIF search panel.
    pub giphy: crate::giphy::GiphyUi,
    /// The KLIPY tab's search, and which tab the GIF picker is on.
    pub klipy: crate::giphy::GiphyUi,
    pub gif_provider: crate::giphy::Provider,
    /// The GIF picker is on its Favorites tab (and which favorite the arrow keys are on).
    pub gif_favs: bool,
    /// The GIF picker's tab of the server's own GIFs is open.
    pub gif_server: bool,
    pub gif_fav_sel: usize,
    /// The favorite link of pictures in chat that were pointed at (by server and file id), so
    /// their star knows whether they're favorites (worked out once each, from what's in them).
    pub picture_favs: HashMap<(String, String), String>,
    /// The picture in chat last right-clicked (its menu is about it), and whether its menu
    /// still has to open.
    pub menu_picture: Option<(String, bool)>,
    /// The message whose three dots (in the bar over it) are open.
    pub more_menu: Option<MessageId>,
    /// GIFs from GIPHY being shown.
    pub gifs: crate::giphy::Downloads,
    /// (0.16.5) YouTube links' previews being shown, and whether they're shown at all
    /// (`Settings::youtube_previews`, as of this frame).
    pub youtube: crate::youtube::Previews,
    pub youtube_previews: bool,
    /// The cards of other links I write, and whether there are any (`Settings::link_previews`, as of
    /// this frame).
    pub links: crate::links::Maker,
    pub link_previews: bool,
    #[cfg(feature = "shots")]
    pub shots: crate::shots::Shots,
    /// The name being typed for the look worn now (see `pieces`).
    pub mix_name: Option<String>,
    /// Folded runs of blocked messages that were opened (by their first message).
    pub shown_blocked: std::collections::HashSet<MessageId>,
    /// Friends page tab: 0 online, 1 all, 2 pending, 3 blocked, 4 add friend.
    pub friends_tab: u8,
    pub friend_search: String,
    /// Answers being typed to people making sure of me, by handshake id.
    pub handshake_answers: HashMap<String, String>,
    /// Whose profile the vouches were last fetched for (fetched again when another opens).
    pub vouches_for: Option<(String, String)>,
    /// Emoji names being edited in server settings, by emoji id.
    pub emoji_names: HashMap<String, String>,
    /// Spellcheck for the message box.
    pub spell: crate::spell::Speller,
    /// What the message box's right-click menu was opened on.
    pub composer_menu: Option<crate::chat::ComposerMenu>,
    /// (0.16.26) The corrections offered over a word in it, and what tells typing from moving about in it.
    pub offer: Option<crate::spell::Offer>,
    pub typed: crate::spell::Typed,
    /// The soundboard: its picker over the call buttons and the add-a-sound dialog.
    pub sb: crate::soundboard::SoundboardUi,
    /// A dialog to open once this frame's dialog is done with (one dialog opening another).
    pub next_dialog: Option<Dialog>,
    /// Call this person once their conversation (being started) opens: (server, them, video,
    /// when asked). Only for a moment: if it didn't open, a later Message doesn't ring them.
    pub call_when_open: Option<(String, String, bool, std::time::Instant)>,
    /// Where the program on show goes this frame (its page's area), if a program's page is
    /// showing.
    pub program_area: Option<Rect>,
    /// Programs being updated (0.13.27): closed, updated and opened again.
    pub program_updates: Vec<crate::game_bridge::ProgramUpdate>,
    /// A game invited to and being installed: opened in that room once it is (game, room).
    pub pending_play: Option<(String, String)>,
    /// What Pyr Prop Bets' own window was last told (`None`: nothing yet, since it opened): the
    /// server showing (`None`: none), its props' version, my chips and whether it has prop bets.
    /// It's told again when any of it changes.
    pub prop_bets_told: Option<Option<(String, u64, Option<u64>, bool)>>,
    /// How Pyr Prop Bets' window said it's told of props (`props_hello`: 2, only what changed each
    /// time; 0 until it says: every prop each time, as 0.14's window is), and when every prop
    /// was last asked of the server for it (asked again every few minutes while it's open: the
    /// server tells of the casino's own props as they change only for a while after).
    pub prop_bets_v: u32,
    pub prop_bets_listed: Option<Instant>,
    /// Pyr Prop Bets' window just said how it's told: it's told everything again, its way (what it
    /// was told before it said so was an older window's fill: no props of the casino's own).
    pub prop_bets_again: bool,
    /// My parlays as Pyr Prop Bets' window was last told them (the engine's `parlays_version`):
    /// they're told again whole when they change, not with every prop that does.
    pub prop_bets_parlays: u64,
    /// The owner's Bug reports window, while the server counts more reports waiting than its
    /// list has (None: the list has them all).
    pub bugs_short: Option<BugsShort>,
    /// When a prop's card in chat last asked how one of the casino's own props stands (those
    /// change without this Pyr hearing, unless Pyr Prop Bets' window is open).
    pub prop_card_asked: HashMap<(String, u64), Instant>,
    /// Prop bets: the bet being picked on a card, and the New prop bet window.
    pub prop_betting: Option<crate::props::Betting>,
    pub new_prop: Option<crate::props::NewProp>,
    /// The bar over that program, but for what's in it already: what's said in passing goes there. (With no program on show there's none.)
    pub program_bar: Option<Rect>,
    /// Where the next card under that bar goes: under the last one.
    pub under_bar: f32,
    /// What's drawn over everything this frame, a program that's open inside Pyr too (notices, a call ringing): it's seen through the program's window.
    pub over_program: Vec<crate::plugins::programs::Card>,
    /// How much of the window's foot to leave clear under the notices (0.16.29: a poker table's bets are there).
    pub notices_over: f32,
    /// Where the voice panel is, and the pass it was drawn in: the noise card stands on it.
    pub voice_panel: Option<(Rect, u64)>,
    /// The channels with something new in them, where the list has them.
    pub news_rows: crate::trail::Rows,
    /// The window's wide enough for a call and its chat beside each other (with the servers and the channels).
    pub wide: bool,
    /// Text selected in a conversation, and the messages' right-click menu.
    pub sel: crate::select::Selection,
    /// Settings opens this tab next frame (one tab sending you to another).
    pub settings_tab_next: Option<u8>,
    /// The mute shortcut being set (Settings → Voice & Video): what's said under it.
    pub mute_rec: Option<crate::settings::MuteRec>,
    /// When Test output was clicked (Settings → Voice & Video, 0.16.18): beside it, which part
    /// of its tune is playing.
    pub output_test: Option<Instant>,
    /// (0.16.18) Files are being dragged over the window on Wayland (see `images::wayland_drops`).
    pub wayland_drag: bool,
    /// (0.16.18) What's been seen of V and Ctrl (see `chat::paste_swallowed`), and whether the keys
    /// pasted the clipboard's files or picture already (on X11 and Windows).
    pub v_key: crate::chat::VKey,
    pub pasted_by_keys: bool,
    /// Test output's tune couldn't be played (its speakers didn't open): said under it.
    pub output_test_failed: bool,
    /// Settings → Claude: what's set up where.
    pub claude_setup: Option<crate::appearance::ClaudeSetup>,
    /// The library owner's notes to senders, by submission, being written.
    pub submission_notes: HashMap<i64, String>,
}

/// A video that's shown.
pub struct OnScreen {
    pub(crate) texture: eframe::video::Texture,
    pub(crate) generation: u64,
    pub(crate) size: (u32, u32),
    /// How big it's drawn in the frame that's being laid out (pixels), where it's to be made just that small (`None`: it's drawn as it comes).
    pub(crate) small: Option<[u32; 2]>,
}

impl OnScreen {
    /// One that's shown in a window of its own, beside Pyr's (0.17.3).
    pub(crate) fn aside() -> OnScreen {
        OnScreen { texture: eframe::video::Texture::aside(), generation: 0, size: (0, 0), small: None }
    }

    /// It's laid out: as big as it's drawn is as big as it's made.
    pub(crate) fn drawn(&mut self) {
        self.texture.shown(self.small.take());
    }

    /// The video's newest frame on it, if that isn't there yet. Whether it's a new one.
    pub(crate) fn put(&mut self, frame: &SharedFrame) -> bool {
        if self.generation == frame.generation {
            return false;
        }
        self.texture.put(Arc::new(ForCard(frame.clone())));
        (self.generation, self.size) = (frame.generation, (frame.width, frame.height));
        true
    }
}

/// Another frame of a video's shown: `fps` has when it was last counted, how many since, and how many a second there were.
pub(crate) fn count(fps: &mut (Instant, u32, f32)) {
    fps.1 += 1;
    let dt = fps.0.elapsed().as_secs_f32();
    if dt >= 1.0 {
        *fps = (Instant::now(), 0, fps.1 as f32 / dt);
    }
}

/// A video's frame, for the graphics card to make its picture of (see `eframe::video`).
struct ForCard(SharedFrame);

impl eframe::video::Frame for ForCard {
    fn picture(&self) -> eframe::video::Picture<'_> {
        let f = &self.0;
        let size = [f.width, f.height];
        match (&f.pixels, f.planes()) {
            (pyr_engine::state::Pixels::Rgba(pixels), _) => eframe::video::Picture::Rgba { size, pixels },
            (_, planes) => {
                let [y, u, v] = planes.unwrap_or_default();
                eframe::video::Picture::Planes(eframe::video::Planes { size, y, u, v, colors: eframe::video::Colors { hd: f.colors.hd, full: f.colors.full } })
            }
        }
    }

    fn rgba(&self) -> Vec<u8> {
        self.0.rgba()
    }
}

pub struct PyrApp {
    pub engine: Arc<Engine>,
    pub ui: UiState,
    /// The casino's games I was last at (`Settings::casino_recent`), as of this frame.
    pub(crate) casino_recent: Vec<String>,
    /// How big the casino's drawn (`Settings::casino_size`), the same way.
    pub(crate) casino_size: u16,
    /// The films in conversations that are open (films.rs).
    pub(crate) films: crate::films::Films,
    /// Where a song was played: it stops when that's left.
    pub(crate) song_place: Option<crate::songs::Place>,
    /// The YouTube video that's playing (tube.rs).
    pub(crate) tube: Option<crate::tube::Tube>,
    /// The videos shown: each one's texture, and which of its frames is on it.
    pub textures: HashMap<VideoKey, OnScreen>,
    /// Those of tiles that are gone, for one more frame.
    textures_gone: Vec<OnScreen>,
    /// Per video tile: (window start, frames in window, last measured fps)
    pub fps: HashMap<VideoKey, (Instant, u32, f32)>,
    started: Instant,
    /// Invite links handed over by later launches (e.g. clicking a pyr:// link).
    handoff: crate::instance::Handoff,
    /// Invite link the app was started with, joined on the first frame.
    initial_join: Option<String>,
    /// The icon by the clock (Windows); kept here so it goes away with the app.
    _tray: Option<crate::tray::Tray>,
    /// Showing the one-time note about the close button hiding Pyr to the tray.
    /// Decoded images and profile pictures.
    pub images: crate::images::Images,
    pub updater: crate::update::Updater,
    /// Plugins: the library, what's installed, running add-ons.
    pub plugins: crate::plugins::Plugins,
    /// The Studio: what's being made, and the project that's open there (0.17.0).
    pub(crate) studio: crate::studio::Studio,
    /// Apps made in the Studio that are open.
    pub(crate) apps: crate::studio::apps::Apps,
    /// What friends have sent me from their Studio, to try.
    pub(crate) tries: crate::studio::share::Tries,
    /// Plugins made in the Studio have who makes their sounds, and a say in pings now; and their column's hidden.
    pub(crate) hands_given: bool,
    pub(crate) pings_heard: bool,
    pub(crate) plugin_column_off: bool,
    /// Emoji to go under something a plugin has just had me send (a poll's numbers).
    pub(crate) to_react: Vec<crate::plugins::places::ToReact>,
    /// The update we last told the person about (pinged once per version).
    pub(crate) update_seen: Option<pyr_proto::release::Manifest>,
    /// Updating: the window shows "Updating Pyr" until the new Pyr's is up (see `updating`).
    pub(crate) updating: Option<crate::updating::Updating>,
    /// Frames drawn, up to the one that tells a Pyr that updated us that we're up.
    frames_shown: u8,
    /// The updater in the title strip: what checks asked for there said.
    update_chip: crate::update_chip::Chip,
    /// After an update: where to put the person back, and since when we've been trying.
    resume: Option<(crate::update::Resume, Instant)>,
    /// Join / leave / stream chimes.
    voice_sounds: crate::sounds::VoiceSounds,
    /// The window's title, and what it shows now (with what's unread, see `unread::Unread`).
    title: String,
    title_shown: String,
    news: crate::trail::Watch,
    /// The skin on now (or one being tried), its picture and fonts.
    pub looks: crate::looks::Looks,
    /// Everyone's voice meters in my call, eased for drawing, and how they look (Settings, as it was
    /// when the window was last laid out).
    pub meters: crate::meter::Meters,
    /// The card about the noise around me, while it's there.
    pub noise: Option<crate::noise_card::Card>,
    /// Whether that was drawn, the last time the window was laid out.
    pub noise_shows: bool,
    meter_style: crate::meter::Style,
    /// The videos in the window, as it was last laid out (see `paint_again`).
    videos_shown: Vec<VideoKey>,
    /// Whether anything in it was moving when it was last painted, and how many frames its videos had had by then.
    was_moving: bool,
    puts_painted: u64,
    /// What short invite links (pyr.gg/<code>) open.
    pub invite_lookups: crate::invites::Lookups,
    /// The poker room and table (when one's open).
    pub poker: crate::poker::PokerUi,
    /// The casino's other pages, when there's more than one of it.
    pub(crate) split: crate::casino::split::Split,
    /// Compact mode: the slim window, and what's open in it.
    pub(crate) compact: crate::compact::Compact,
    /// The shares that are out in windows of their own.
    pub(crate) popped: crate::popped::Popped,
    /// Where the window was left (see `place.rs`).
    pub(crate) place: crate::place::Keeper,
}

impl PyrApp {
    pub fn new(
        engine: Arc<Engine>,
        handoff: crate::instance::Handoff,
        initial_join: Option<String>,
        tray: Option<crate::tray::Tray>,
        updater: crate::update::Updater,
        plugins: crate::plugins::Plugins,
        title: String,
    ) -> PyrApp {
        engine.refresh_devices();
        // (What a video's browser kept, if Pyr was stopped while one played.)
        let _ = std::thread::Builder::new().name("pyr-tidy".into()).spawn(crate::webview::sweep);
        let resume = crate::update::take_resume(&engine.shared.config_dir).map(|r| (r, Instant::now()));
        let gif_sizes = crate::giphy::GifSizes::load(&engine.shared.config_dir);
        crate::giphy::set_favorites_dir(&engine.shared.config_dir);
        let ui = UiState { members_open: true, call_chat_open: false, gif_sizes, ..Default::default() };
        let looks = crate::looks::Looks::new(engine.shared.config_dir.clone());
        let studio = crate::studio::Studio::new(&engine.shared.config_dir);
        let updating = crate::updating::Updating::preview(engine.shared.config_dir.clone());
        let place = crate::place::Keeper::new(&engine.shared.config_dir);
        PyrApp {
            looks,
            engine,
            ui,
            textures: HashMap::new(),
            textures_gone: Vec::new(),
            fps: HashMap::new(),
            started: Instant::now(),
            handoff,
            initial_join,
            _tray: tray,
            images: crate::images::Images::default(),
            updater,
            plugins,
            studio,
            apps: Default::default(),
            tries: Default::default(),
            hands_given: false,
            pings_heard: false,
            plugin_column_off: false,
            to_react: Vec::new(),
            update_seen: None,
            updating,
            frames_shown: 0,
            update_chip: Default::default(),
            resume,
            voice_sounds: Default::default(),
            title_shown: title.clone(),
            news: Default::default(),
            title,
            meters: Default::default(),
            noise: None,
            noise_shows: false,
            meter_style: crate::meter::Style::Off,
            videos_shown: Vec::new(),
            was_moving: false,
            puts_painted: 0,
            casino_recent: Vec::new(),
            casino_size: 100,
            films: Default::default(),
            song_place: None,
            tube: None,
            invite_lookups: Default::default(),
            poker: Default::default(),
            split: Default::default(),
            compact: Default::default(),
            popped: Default::default(),
            place,
        }
    }

    pub(crate) fn apply(&mut self, a: Act, ctx: &egui::Context) {
        let e = &self.engine;
        match a {
            // A short link (pyr.gg/<code>): the dialog looks it up, then offers to join.
            Act::OfferJoin(link) if pyr_proto::directory::short_code(&link).is_some() => {
                self.ui.dialog = Some(Dialog::ConfirmJoin { link });
            }
            Act::AddServer(link) if pyr_proto::directory::short_code(&link).is_some() => {
                self.ui.dialog = Some(Dialog::ConfirmJoin { link });
            }
            Act::OfferJoin(link) => {
                let known = pyr_proto::invite::InviteLink::parse(&link).ok().and_then(|l| {
                    e.state().servers.iter().find(|s| {
                        pyr_proto::b64::decode_array::<32>(&s.key).map(|fp| l.matches(&fp)).unwrap_or(false)
                    }).map(|s| s.key.clone())
                });
                match known {
                    // Already a member there: just open it.
                    Some(key) => {
                        self.ui.home = false;

                        self.ui.plugins_open = false;
                        self.ui.server = Some(key);
                    }
                    None => self.ui.dialog = Some(Dialog::ConfirmJoin { link }),
                }
            }
            Act::AddServer(link) => match e.add_server(&link) {
                Ok(key) => {
                    self.ui.home = false;
                    self.ui.plugins_open = false;
                    self.ui.server = Some(key);
                    self.ui.dialog = None;
                }
                Err(err) => {
                    let error = Some(crate::invites::not_an_invite(&link, err.to_string()));
                    self.ui.dialog = Some(Dialog::AddServer { link, error });
                }
            },
            Act::JoinOwned(link) => match e.add_server(&link) {
                Ok(key) => {
                    self.ui.home = false;
                    self.ui.plugins_open = false;
                    self.ui.server = Some(key);
                    self.ui.call_view = false;
                }
                Err(err) => {
                    if let Some(c) = self.ui.create.as_mut() {
                        c.join_error = Some(err.to_string());
                    }
                }
            },
            Act::OpenJoin => self.ui.dialog = Some(Dialog::AddServer { link: String::new(), error: None }),
            Act::RemoveServer(k) => {
                e.remove_server(&k);
                if self.ui.server.as_deref() == Some(k.as_str()) {
                    self.ui.server = None;
                }
            }
            Act::Retry(k) => e.retry_server(&k),
            Act::Send { key, channel, text, reply_to, files, cards } => e.send_message_with(&key, channel, &text, reply_to, files, cards),
            Act::SendAgain { key, channel, nonce, cards } => e.send_again(&key, channel, &nonce, cards),
            Act::Forward { key, message, to, note } => e.forward(&key, Arc::unwrap_or_clone(message), to, &note),
            Act::Edit { key, id, text, cards } => e.edit_message(&key, id, &text, cards),
            Act::Delete { key, id } => e.delete_message(&key, id),
            Act::React { key, id, emoji, add } => e.react(&key, id, &emoji, add),
            Act::LoadHistory { key, channel, older } => e.load_history(&key, channel, older),
            Act::SetActive { key, channel } => e.set_active_channel(&key, channel),
            Act::ClearActive => {
                e.clear_active_channel();
                self.ui.active_view = None;
            }
            Act::OpenDm { key, uid } => e.open_dm(&key, &uid),
            Act::MuteChat { key, channel, muted } => e.set_muted(&key, channel, muted),
            Act::Fold { key, kind, on } => e.change_shown(&key, |s| s.fold(kind, on)),
            Act::HideMuted { key, on } => e.change_shown(&key, |s| s.hide_muted = on),
            Act::ServerPings { key, pings } => e.change_shown(&key, |s| s.pings = pings),
            Act::TestSound(v) => {
                let mut s = e.state().settings.clone();
                s.sounds = true;
                s.sound_volume = v;
                e.play_sound_with(pyr_engine::sfx::Sound::Message, &s);
            }
            Act::Typing { key, channel } => e.typing(&key, channel),
            Act::CreateChannel { key, name, kind, private, view_roles } => e.create_channel_with(&key, &name, kind, private, view_roles),
            Act::SetChannelAccess { key, channel, access } => {
                e.set_channel_access(&key, channel, access.private, access.view_roles, access.read_only, access.post_roles)
            }
            Act::UpdateChannel { key, channel, name, topic } => e.update_channel(&key, channel, name, topic),
            Act::DeleteChannel { key, channel } => e.delete_channel(&key, channel),
            Act::MoveChannel { key, channel, before } => e.move_channel(&key, channel, before),
            Act::MoveMember { key, uid, channel } => e.move_member(&key, &uid, channel),
            Act::InviteToVoice { key, uid } => e.invite_to_voice(&key, &uid),
            Act::SendDmFile { key, channel, path } => {
                if let Err(err) = e.send_dm_file(&key, channel, path) {
                    // (A file that can't go: not a bug.)
                    self.engine.shared.state.write().refused(err);
                }
            }
            Act::CancelDmFile { key, id } => e.cancel_dm_file(&key, id),
            Act::SaveDmFile { key, id, path } => {
                if let Err(err) = e.save_dm_file(&key, &id, path) {
                    self.engine.shared.state.write().refused(err);
                }
            }
            Act::DismissDmSave { key, id } => e.dismiss_dm_save(&key, &id),
            Act::AnswerVoiceInvite { key, channel, from, join } => {
                e.dismiss_voice_invite(&key, channel, &from);
                if join {
                    e.join_voice(&key, channel);
                }
            }
            Act::AnswerTableInvite { key, table, from, join } => {
                self.engine.dismiss_table_invite(&key, table, &from);
                if join {
                    self.go_to_table(&key, table);
                }
            }
            Act::SetAfk { key, channel, minutes, does } => e.set_afk(&key, channel, minutes, does),
            Act::StreamMuted(m) => e.set_stream_muted(m),
            a @ (Act::DrawStart { .. } | Act::DrawTo(_) | Act::DrawEnd | Act::DrawWhole { .. } | Act::DrawDrop | Act::DrawUndo { .. } | Act::AskDraw(_) | Act::PersonVolume { .. }) => {
                to_engine(e, a);
            }
            Act::Board(on, all) => e.board_do(on, all),
            Act::AnswerDraw { to, allow } => e.answer_draw(to, allow),
            Act::ForgetDrawAsk { key, from } => e.forget_draw_ask(&key, from),
            Act::SuggestIdea { title, body } => e.suggest_idea(&title, &body),
            Act::CreateInvite { key, max_uses, expires_secs, fresh } => e.make_invite(&key, max_uses, expires_secs, !fresh),
            Act::ListInvites { key } => e.list_invites(&key),
            Act::AuditLog { key, by, action, older } => e.audit_log(&key, by, action, older),
            Act::RevokeInvite { key, code } => e.revoke_invite(&key, &code),
            Act::SetVanity { key, code } => e.set_vanity(&key, code),
            Act::SetShortLinks { key, on } => e.set_short_links(&key, on),
            Act::AddClaude { key } => e.add_claude(&key),
            Act::CreateBotInvite { key } => e.create_bot_invite(&key),
            Act::SettleResume { camera, screen, turn_on_camera } => {
                e.settle_resume_offer(camera, screen);
                if turn_on_camera {
                    e.start_camera();
                }
            }
            Act::Kick { key, uid, ban } => e.kick(&key, &uid, ban),
            Act::ServerMute { key, uid, muted } => e.server_mute(&key, &uid, muted),
            Act::ServerDeafen { key, uid, deafened } => e.server_deafen(&key, &uid, deafened),
            Act::SetRole { key, uid, role } => e.set_role(&key, &uid, role),
            Act::RenameServer { key, name } => e.update_server(&key, Some(name), None),
            Act::SetName(n) => e.set_display_name(&n),
            Act::Join { key, channel } => {
                e.join_voice(&key, channel);
                self.ui.call_view = true;
            }
            Act::CallDm { key, channel, video } => {
                e.start_dm_call(&key, channel, video);
                self.show_dm(key, channel);
            }
            Act::CallPerson { key, uid, video } => {
                let known = e.state().server(&key).and_then(|s| s.dm_with(&uid)).map(|d| d.id);
                match known {
                    Some(channel) => {
                        e.start_dm_call(&key, channel, video);
                        self.show_dm(key, channel);
                    }
                    // Started first; the call follows once it's open (see `take_opened_dm`).
                    None => {
                        self.ui.call_when_open = Some((key.clone(), uid.clone(), video, std::time::Instant::now()));
                        e.open_dm(&key, &uid);
                    }
                }
            }
            Act::RingAgain => e.ring_again(),
            Act::AnswerCall { key, channel, video } => {
                e.answer_call(&key, channel, video);
                self.show_dm(key, channel);
            }
            Act::DeclineCall { key, channel } => e.decline_call(&key, channel),
            Act::ShowDm { key, channel } => self.show_dm(key, channel),
            Act::CreateGroup { key, members, call, from } => e.create_group(&key, members, call, from),
            Act::AddToGroup { key, channel, members, ring } => e.add_to_group(&key, channel, members, ring),
            Act::LeaveGroup { key, channel } => {
                e.leave_group(&key, channel);
                if self.ui.dm.as_ref() == Some(&(key, channel)) {
                    self.ui.dm = None;
                }
            }
            Act::RenameGroup { key, channel, name } => e.rename_group(&key, channel, &name),
            Act::Leave => {
                e.leave_voice();
                self.ui.call_view = false;
                self.ui.focus = None;
                self.ui.board = Default::default();
            }
            Act::Mute(m) => e.set_mute(m),
            Act::Deafen(d) => e.set_deafen(d),
            Act::Camera(on) => {
                if on {
                    e.settle_resume_offer(true, false);
                    e.start_camera()
                } else {
                    e.stop_camera()
                }
            }
            Act::StartScreen(src) => {
                e.settle_resume_offer(false, true);
                e.start_screen(&src)
            }
            Act::StopScreen => e.stop_screen(),
            Act::Watch { session, track, on } => {
                e.watch(session, track, on);
                if on {
                    self.ui.focus = Some(VideoKey { session, track });
                }
            }
            Act::Volume { uid, volume } => e.set_user_volume(&uid, volume),
            Act::StreamVolume { uid, volume } => e.set_stream_volume(&uid, volume),
            Act::OutputVolume { volume, save } => e.set_output_volume(volume, save),
            Act::InputGain { gain, save } => e.set_input_gain(gain, save),
            Act::BoardVolume { volume, save } => e.set_soundboard_volume(volume, save),
            Act::BoardMuted(off) => e.mute_soundboard_here(off),
            Act::Noise(what) => self.noise_answered(what),
            Act::Settings(s) => {
                if e.shared.config_dir == pyr_engine::config::config_dir(None) {
                    crate::autostart::apply(s.start_with_windows);
                }
                e.update_settings(s)
            }
            Act::MicTest(on) => {
                if on {
                    e.start_mic_test()
                } else {
                    e.stop_mic_test()
                }
            }
            Act::TestOutput { beep } => e.test_output(beep),
            Act::RefreshDevices => e.refresh_devices(),
            Act::DiscardPending { key, channel, nonce } => e.discard_pending(&key, channel, &nonce),
            Act::Copy(text) => ctx.copy_text(text),
            Act::CreateRole { key, name, color, perms, hoist } => e.create_role(&key, &name, color, perms, hoist),
            Act::UpdateRole { key, id, name, color, perms, hoist, shift } => e.update_role(&key, id, name, color, perms, hoist, shift),
            Act::DeleteRole { key, id } => e.delete_role(&key, id),
            Act::SetMemberRoles { key, uid, roles } => e.set_member_roles(&key, &uid, roles),
            // (A moving one takes a moment to make: off the window's thread.)
            Act::SetAvatarCropped { bytes, cx, cy, frac } if crate::images::is_animated(&bytes) => {
                let e = e.clone();
                std::thread::spawn(move || match crate::images::make_avatar_crop(&bytes, cx, cy, frac) {
                    Ok(gif) => e.set_avatar(Some(gif)),
                    Err(err) => e.shared.state.write().toast(err, true),
                });
            }
            Act::SetAvatarCropped { bytes, cx, cy, frac } => match crate::images::make_avatar_crop(&bytes, cx, cy, frac) {
                Ok(png) => e.set_avatar(Some(png)),
                Err(err) => self.toast(err, true),
            },
            Act::AddEmoji { key, name, bytes } => match crate::images::make_emoji(&bytes) {
                Ok((b, animated)) => e.add_emoji(&key, &name, b, animated),
                Err(err) => self.toast(err, true),
            },
            Act::RemoveEmoji { key, id } => e.remove_emoji(&key, &id),
            Act::Quit => {
                #[cfg(windows)]
                crate::tray::quit();
                #[cfg(not(windows))]
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Act::CheckUpdates => self.updater.check_now(crate::update::Asker::Window, || {}),
            Act::PluginOpen(id) => {
                let me = e.state().my_name.clone();
                let was_open = self.plugins.programs.get(&id).is_some();
                match self.open_program(&id, None, &me) {
                    // Inside Pyr (Windows): its page.
                    Ok(()) if cfg!(windows) => {
                        self.show_program(&id);
                        if !was_open {
                            self.scene_begins(&id);
                        }
                    }
                    Ok(()) => {}
                    // (What it says is for whoever's there to put right, and no bug of Pyr's: 0.16.29.)
                    Err(err) => self.engine.shared.state.write().refused(err),
                }
            }
            Act::OpenProgram { id, room } => {
                let me = e.state().my_name.clone();
                let was_open = self.plugins.programs.get(&id).is_some();
                match self.open_program(&id, room, &me) {
                    Ok(()) if cfg!(windows) => {
                        self.show_program(&id);
                        if !was_open {
                            self.scene_begins(&id);
                        }
                    }
                    Ok(()) => {}
                    // (What it says is for whoever's there to put right, and no bug of Pyr's: 0.16.29.)
                    Err(err) => self.engine.shared.state.write().refused(err),
                }
            }
            Act::PlayInvite { game, room } => {
                let mut more = Vec::new();
                self.play_invite(&game, &room, &mut more);
                for a in more {
                    self.apply(a, ctx);
                }
            }
            Act::UpdateProgram(id) => self.update_program(&id, None),
            Act::PropGet { key, ids } => e.prop_get(&key, &ids),
            Act::PropOpen { key, channel, question, outcomes, depth, closes_in, category } => e.prop_open(&key, channel, &question, outcomes, depth, closes_in, &category),
            Act::PropBet { key, id, outcome, chips, min_shares } => e.prop_bet(&key, id, outcome, chips, min_shares),
            Act::PropCashOut { key, id, outcome } => e.prop_cash_out(&key, id, outcome),
            Act::PropSettle { key, id, outcome } => e.prop_settle(&key, id, outcome),
            Act::PropVoid { key, id } => e.prop_void(&key, id),
            Act::NewProp { key, channel, question, outcomes } => {
                // (My chips, for the cards' All in: the casino's record.)
                e.poker(&key, pyr_poker::net::ToServer::Lobby);
                self.ui.new_prop = Some(crate::props::NewProp::new(key, channel, question, outcomes));
            }
            Act::AddonPanel(id) => {
                let (place, here) = {
                    let st = e.state();
                    self.addon_place(&st)
                };
                self.plugins.open_panel(&id, place, here);
            }
            Act::TryMade { key, id } => self.fetch_try(&key, &id),
            Act::OpenMade(id) => {
                let engine = self.engine.clone();
                let r = self.open_made(ctx, &engine.state(), &id);
                if let Err(e) = r {
                    self.no(e);
                }
            }
            Act::AddonCommand { addon, name, args, key, channel, reply_to } => {
                let place = {
                    let st = e.state();
                    let s = st.server(&key);
                    crate::plugins::addon::Place {
                        me: st.my_name.clone(),
                        server: s.map(|s| s.info.name.clone()).unwrap_or_default(),
                        channel: s.and_then(|s| s.channel(channel)).map(|c| c.name.clone()).unwrap_or_default(),
                    }
                };
                self.plugins.run_command(&addon, &name, &args, place, key, channel, reply_to);
            }
            Act::SubmitPlugin { submission, turn_on } => e.submit_plugin(submission, turn_on.as_deref()),
            Act::ListSubmissions(key) => e.list_submissions(&key),
            Act::OpenSubmission { key, id } => e.open_submission(&key, id),
            Act::SetSubmissionStatus { key, id, status, note } => e.set_submission_status(&key, id, status, note),
            Act::TrySentInSkin { key, id } => {
                let found = e.state().submission_files.get(&(key.clone(), id)).cloned();
                let name = e.state().submissions.get(&key).and_then(|l| l.iter().find(|s| s.id == id)).map(|s| s.name.clone()).unwrap_or_default();
                match found {
                    Some(files) => {
                        let files: Vec<(String, Vec<u8>)> = files.into_iter().map(|f| (f.path, pyr_proto::b64::decode(&f.data).unwrap_or_default())).collect();
                        self.looks.try_on(crate::looks::Trial::SentIn { key, id }, name, files);
                    }
                    None => e.shared.state.write().refused("Open it first, so its files are here."),
                }
            }
            Act::TrySentInMade { key, id } => {
                let found = e.state().submission_files.get(&(key.clone(), id)).cloned();
                match found {
                    Some(files) => self.tries.sent_in(&key, id, files.into_iter().map(|f| (f.path, pyr_proto::b64::decode(&f.data).unwrap_or_default())).collect()),
                    None => e.shared.state.write().refused("Open it first, so its files are here."),
                }
            }
            Act::StopTryingSkin => self.looks.stop_trying(),
            Act::WearSkin(id) => {
                let settings = e.state().settings.clone();
                e.update_settings(pyr_engine::config::Settings { skin: id, ..settings });
            }
            Act::ChangePiece(piece, to) => {
                let mut settings = e.state().settings.clone();
                settings.change_piece(piece, to);
                e.update_settings(settings);
            }
            Act::ResetPieces => {
                let mut settings = e.state().settings.clone();
                settings.skin_changes.remove(&settings.skin);
                e.update_settings(settings);
            }
            Act::KeepMix(name) => {
                let mut settings = e.state().settings.clone();
                settings.keep_mix(&name);
                e.update_settings(settings);
                self.toast(format!("{name} is kept: it's with your skins."), false);
            }
            Act::WearMix(name) => {
                let mut settings = e.state().settings.clone();
                settings.wear_mix(&name);
                e.update_settings(settings);
            }
            Act::DropMix(name) => {
                let mut settings = e.state().settings.clone();
                settings.skin_mixes.retain(|m| m.name != name);
                e.update_settings(settings);
            }
            Act::OwnCursor(own_cursor) => {
                let settings = e.state().settings.clone();
                e.update_settings(pyr_engine::config::Settings { own_cursor, ..settings });
            }
            Act::Compact(compact) => {
                let settings = e.state().settings.clone();
                e.update_settings(pyr_engine::config::Settings { compact, ..settings });
            }
            Act::CompactOnTop(compact_on_top) => {
                let settings = e.state().settings.clone();
                e.update_settings(pyr_engine::config::Settings { compact_on_top, ..settings });
            }
            Act::Popped { key, on } => {
                let there = e.state().call.as_ref().is_some_and(|c| c.watching.contains(&key));
                if on && !there {
                    e.watch(key.session, key.track, true);
                    self.ui.focus = Some(key);
                }
                self.popped.wishes(key, on);
                if !on {
                    // (Back into a window that's minimized, or by the clock: nobody would know where it went.)
                    #[cfg(windows)]
                    crate::tray::unhide();
                    #[cfg(not(windows))]
                    if ctx.input(|i| i.viewport().minimized == Some(true)) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    }
                }
                let settings = e.state().settings.clone();
                if settings.compact_popped != on {
                    e.update_settings(pyr_engine::config::Settings { compact_popped: on, ..settings });
                }
            }
            Act::PoppedOnTop(popped_on_top) => {
                let settings = e.state().settings.clone();
                e.update_settings(pyr_engine::config::Settings { popped_on_top, ..settings });
            }
            Act::CursorSize(cursor_size) => {
                let settings = e.state().settings.clone();
                e.update_settings(pyr_engine::config::Settings { cursor_size, ..settings });
            }
            Act::SetStatus(status) => e.set_status(status),
            Act::SayCustom { text, until } => e.say_custom_status(text.as_deref(), until),
            Act::SetRingtone { uid, tone } => e.set_ringtone(uid.as_deref(), tone),
            Act::AddServerGif { key, name, bytes } => {
                let limit = e.state().server(&key).map(crate::images::upload_limit).unwrap_or(pyr_proto::control::OLD_MAX_ATTACHMENT_BYTES);
                if crate::images::can_shrink(&bytes, limit) {
                    // Too big: made smaller to fit first, off the window's thread.
                    let e = e.clone();
                    self.toast(format!("{name} is over {} MB: making it smaller to fit…", limit >> 20), false);
                    std::thread::spawn(move || match crate::images::shrink_to_fit(&bytes, limit) {
                        Ok((small, _)) => e.add_server_gif(&key, &name, small),
                        Err(err) => e.shared.state.write().toast(format!("{name}: {err}"), true),
                    });
                } else {
                    match crate::images::check_attachment(&name, &bytes, limit) {
                        Ok(()) => e.add_server_gif(&key, &name, bytes),
                        Err(err) => self.toast(err, true),
                    }
                }
            }
            Act::RemoveServerGif { key, id } => e.remove_server_gif(&key, &id),
            Act::RenameServerGif { key, id, name } => e.rename_server_gif(&key, &id, &name),
            Act::PreviewRingtone(tone) => e.preview_ringtone(tone),
            Act::AddRingtoneFile { uid, name, pcm, start, end } => e.add_ringtone_file(uid, &name, pcm, start, end),
            Act::CompareWords { key, uid } => e.compare_words(&key, &uid),
            Act::AskThem { key, uid, question, answer } => e.ask_them(&key, &uid, &question, &answer),
            Act::AcceptWords(sid) => e.accept_words(&sid),
            Act::AnswerQuestion { sid, answer } => {
                self.ui.handshake_answers.remove(&sid);
                e.answer_question(&sid, &answer);
            }
            Act::WordsSaid { sid, matched } => e.words_said(&sid, matched),
            Act::ItIsThem(sid) => e.it_is_them(&sid),
            Act::DeclineHandshake(sid) => {
                self.ui.handshake_answers.remove(&sid);
                e.decline_handshake(&sid);
            }
            Act::DismissHandshake(sid) => {
                self.ui.handshake_answers.remove(&sid);
                e.dismiss_handshake(&sid);
            }
            Act::ForgetVerified(uid) => e.forget_verified(&uid),
            Act::RefreshVouches(key) => e.refresh_vouches(&key),
            Act::InstallSkin(entry) => self.plugins.install_skin(&entry),
            Act::RemoveSkin(id) => {
                let before = e.state().settings.clone();
                let mut settings = before.clone();
                settings.forget_skin(&id);
                if settings != before {
                    e.update_settings(settings);
                }
                if let Err(err) = self.plugins.uninstall_skin(&id) {
                    e.shared.state.write().toast(err, true);
                }
            }
            Act::ToggleFavorite(id) => {
                let mut settings = e.state().settings.clone();
                if settings.library_favorites.contains(&id) {
                    settings.library_favorites.retain(|f| f != &id);
                } else {
                    settings.library_favorites.push(id);
                }
                e.update_settings(settings);
            }
            Act::StreamerMode(on) => {
                let mut settings = e.state().settings.clone();
                settings.streamer_mode = on;
                e.update_settings(settings);
            }
            Act::StreamLayout { room, stage } => {
                let mut settings = e.state().settings.clone();
                if let Some(r) = room {
                    settings.stream_room = r;
                }
                if let Some(s) = stage {
                    settings.stream_stage = s;
                }
                e.update_settings(settings);
            }
            Act::InstallPoker(on) => {
                let mut settings = e.state().settings.clone();
                settings.poker_installed = on;
                e.update_settings(settings);
                if !on {
                    self.close_poker();
                }
            }
            Act::SortLibrary(by) => {
                let settings = e.state().settings.clone();
                e.update_settings(pyr_engine::config::Settings { library_sort: by, ..settings });
            }
            Act::MySubmissions => e.my_submissions(),
            Act::SetPluginSubmissions { key, on } => e.set_plugin_submissions(&key, on),
            Act::AddFriend(uid) => e.add_friend(&uid),
            Act::AcceptFriend(uid) => e.accept_friend(&uid),
            Act::RemoveFriend(uid) => e.remove_friend(&uid),
            Act::Block(uid) => e.block(&uid),
            Act::Unblock(uid) => e.unblock(&uid),
            Act::RenameEmoji { key, id, name } => e.rename_emoji(&key, &id, &name),
            Act::SetGiphyKey { key, giphy } => e.set_giphy_key(&key, &giphy),
            Act::SetKlipyKey { key, klipy } => e.set_klipy_key(&key, &klipy),
            Act::ListBugs(key) => e.list_bugs(&key),
            Act::SetBugStatus { key, id, status } => e.set_bug_status(&key, id, status),
            Act::SetBugReports { key, on } => e.set_bug_reports(&key, on),
            Act::ReportBug { title, body, include_log, turn_on } => e.report_bug(&title, &body, include_log, turn_on.as_deref()),
            Act::SetServerIcon { key, bytes } => match bytes {
                None => e.set_server_icon(&key, None),
                Some((b, cx, cy, frac)) if crate::images::is_animated(&b) => {
                    let e = e.clone();
                    std::thread::spawn(move || match crate::images::make_avatar_crop(&b, cx, cy, frac) {
                        Ok(gif) => e.set_server_icon(&key, Some(gif)),
                        Err(err) => e.shared.state.write().toast(err, true),
                    });
                }
                Some((b, cx, cy, frac)) => match crate::images::make_avatar_crop(&b, cx, cy, frac) {
                    Ok(png) => e.set_server_icon(&key, Some(png)),
                    Err(err) => self.toast(err, true),
                },
            },
            Act::SetAvatar(bytes) => match bytes.map(|b| crate::images::make_avatar(&b)).transpose() {
                Ok(png) => e.set_avatar(png),
                Err(err) => self.toast(err, true),
            },
            Act::SaveImage { name, bytes } => {
                // (Between frames: nothing holds the shared state while the dialog is open.)
                if let Err(err) = crate::images::save_as(&name, &bytes) {
                    self.toast(format!("Couldn't save the image: {err}"), true);
                }
                ctx.input_mut(|i| i.keys_down.clear());
            }
            // (Off the window's thread: a big picture takes a moment to read and put there.)
            Act::CopyPicture { name, bytes } => {
                let e = e.clone();
                let _ = std::thread::Builder::new().name("pyr-copy-picture".into()).spawn(move || {
                    match crate::images::copy_picture(&name, &bytes) {
                        Ok(()) => e.shared.state.write().toast("Picture copied.", false),
                        // (A busy clipboard, say: not a bug to report.)
                        Err(err) => e.shared.state.write().refused(format!("Couldn't copy the picture: {err}")),
                    }
                    (e.shared.repaint)();
                });
            }
            Act::Toast(text, error) => self.toast(text, error),
            Act::Refused(text) => {
                self.engine.shared.state.write().refused(text);
            }
            Act::PlaySound(sound) => e.play_soundboard(sound),
            Act::PreviewSound(sound) => e.preview_sound(sound),
            Act::StopSounds => e.stop_sounds(),
            Act::AddSound { key, name, emoji, volume, pcm, start, end } => e.add_sound_from(&key, &name, &emoji, volume, pcm, start, end),
            Act::EditSound { key, id, name, emoji, volume } => e.edit_sound(&key, &id, Some(name), Some(emoji), Some(volume)),
            Act::RemoveSound { key, id } => e.remove_sound(&key, &id),
            Act::MuteSoundboard { uid, muted } => {
                let mut s = e.state().settings.clone();
                s.soundboard_muted.retain(|u| *u != uid);
                if muted {
                    s.soundboard_muted.push(uid);
                }
                e.update_settings(s);
            }
        }
    }

    /// A notice: shown once the frame has let go of the state (`toasts_waiting`). Taking the
    /// state to write while the frame still reads it would wait on itself for ever: what froze
    /// Pyr at roulette, baccarat and craps when bets were set to fit a table (0.13.0's; "Playing
    /// craps no longer makes Pyr stop responding", 0.13.2).
    pub(crate) fn toast(&mut self, text: impl Into<String>, error: bool) {
        self.ui.toasts_waiting.push((text.into(), error));
    }

    /// Something asked for that can't be done, and why (`AppState::refused`): shown as an error is, and it's nobody's fault, so nobody's told of it.
    pub(crate) fn no(&mut self, why: impl Into<String>) {
        self.ui.noes_waiting.push(why.into());
    }

    /// The notices waiting (see `toast`), shown now: never while the frame reads the state.
    fn show_waiting_toasts(&mut self) {
        if self.ui.toasts_waiting.is_empty() && self.ui.noes_waiting.is_empty() {
            return;
        }
        let mut st = self.engine.shared.state.write();
        for why in self.ui.noes_waiting.drain(..) {
            st.refused(why);
        }
        for (text, error) in self.ui.toasts_waiting.drain(..) {
            st.toast(text, error);
        }
    }

    /// Someone's profile picture as a texture, if they have one and it's loaded (still: a
    /// moving one shows its first frame, see `face_moving`).
    pub fn face(&mut self, ctx: &egui::Context, s: &ServerView, uid: &str) -> Option<egui::TextureId> {
        self.face_moving(ctx, s, uid, false)
    }

    /// Someone's profile picture, moving if it's a moving one and `moving` (they're talking,
    /// it's pointed at, or their profile's open), like Discord's.
    pub fn face_moving(&mut self, ctx: &egui::Context, s: &ServerView, uid: &str, moving: bool) -> Option<egui::TextureId> {
        let id = s.members.get(uid)?.avatar.clone()?;
        let bytes = match self.engine.file(&s.key, &id) {
            pyr_engine::files::FileState::Ready(b) => Some(b),
            _ => None,
        };
        self.picture(ctx, &format!("av:{id}"), bytes, moving)
    }

    /// The colors of someone's call tile (top, bottom): their profile picture's own (see
    /// `theme::tile_tint`), or their initial's when they have no picture; `None` while their
    /// picture's on its way.
    pub fn tile_tint(&mut self, s: &ServerView, uid: &str) -> Option<(Color32, Color32)> {
        match s.members.get(uid).and_then(|m| m.avatar.clone()) {
            Some(id) => self.images.accent(&format!("av:{id}")).or_else(|| self.images.accent(&format!("av:{id}#moving"))).map(theme::tile_tint),
            None => Some(theme::tile_tint(theme::avatar_color(uid))),
        }
    }

    /// A picture that moves only now and then (a profile picture, a server's icon): its first
    /// frame, or while `moving`, the frame for now (its frames decoded when first needed).
    fn picture(&mut self, ctx: &egui::Context, key: &str, bytes: Option<Kept>, moving: bool) -> Option<egui::TextureId> {
        let moves = match &bytes {
            Some(b) => self.ui.picture_moves(key, b),
            None => self.ui.moves.get(key).is_some_and(|m| *m),
        };
        if moving && moves && self.ui.anim_on {
            let t = self.ui.anim_clock;
            if let Some((tex, _)) = self.images.get(ctx, &format!("{key}#moving"), bytes.clone(), 256).frame(t) {
                return Some(tex);
            }
        }
        self.images.get_still(ctx, key, bytes, 256).frame(0.0).map(|f| f.0)
    }

    /// A server emoji's picture (animated ones play), once downloaded.
    pub fn custom_emoji_tex(&mut self, ctx: &egui::Context, key: &str, id: &str) -> Option<egui::TextureId> {
        let bytes = match self.engine.file(key, id) {
            pyr_engine::files::FileState::Ready(b) => Some(b),
            _ => None,
        };
        // (By the moving pictures' clock: they wait while Pyr's in the background.)
        let (t, plays) = (self.ui.anim_clock, self.ui.anim_on);
        let tex = self.images.get(ctx, &format!("emoji:{id}"), bytes, 128);
        if plays { tex.frame(t) } else { tex.stopped_at(t) }.map(|f| f.0)
    }

    /// A server's icon, once downloaded (still).
    pub fn server_icon(&mut self, ctx: &egui::Context, s: &ServerView) -> Option<egui::TextureId> {
        self.server_icon_moving(ctx, s, false)
    }

    /// A server's icon, moving if it's a moving one and `moving` (pointed at, like Discord's).
    pub fn server_icon_moving(&mut self, ctx: &egui::Context, s: &ServerView, moving: bool) -> Option<egui::TextureId> {
        let id = s.info.icon.clone()?;
        let bytes = match self.engine.file(&s.key, &id) {
            pyr_engine::files::FileState::Ready(b) => Some(b),
            _ => None,
        };
        self.picture(ctx, &format!("icon:{id}"), bytes, moving)
    }

    /// My profile picture, moving while `moving` (if it's a moving one).
    pub fn my_face_moving(&mut self, ctx: &egui::Context, moving: bool) -> Option<egui::TextureId> {
        let (key, bytes) = self.my_avatar()?;
        self.picture(ctx, &key, Some(bytes.into()), moving)
    }

    /// My profile picture's key (in `images`) and bytes. Its file is read (and hashed) again
    /// only when it changes, not every frame: a moving one can be megabytes.
    pub fn my_avatar(&mut self) -> Option<(String, Arc<Vec<u8>>)> {
        let meta = std::fs::metadata(self.engine.my_avatar_path()).ok();
        let Some(meta) = meta else {
            self.ui.my_avatar = None;
            return None;
        };
        let stamp = (meta.modified().ok(), meta.len());
        if self.ui.my_avatar.as_ref().is_none_or(|(s, _, _)| *s != stamp) {
            let bytes = self.engine.my_avatar()?;
            let key = format!("av:me:{}", pyr_proto::release::sha256_hex(&bytes));
            self.ui.my_avatar = Some((stamp, key, Arc::new(bytes)));
        }
        self.ui.my_avatar.as_ref().map(|(_, k, b)| (k.clone(), b.clone()))
    }

    /// A video's texture for its tile, with its newest frame on it, and how big it is.
    pub fn texture(&mut self, key: VideoKey) -> Option<(egui::TextureId, egui::Vec2)> {
        let frame = self.engine.video_frame(key)?;
        self.new_picture(key, &frame);
        if !self.videos_shown.contains(&key) {
            self.videos_shown.push(key);
        }
        Some((self.textures.get(&key)?.texture.id(), vec2(frame.width as f32, frame.height as f32)))
    }

    /// Puts a video's new frame on its texture, if it isn't on it yet.
    fn new_picture(&mut self, key: VideoKey, frame: &SharedFrame) {
        let new = || OnScreen { texture: Default::default(), generation: 0, size: (0, 0), small: None };
        if self.textures.entry(key).or_insert_with(new).put(frame) {
            #[cfg(debug_assertions)]
            crate::dev_times::picture(&format!("{:?} in Pyr's own window", key.track));
            count(self.fps.entry(key).or_insert((Instant::now(), 0, 0.0)));
        }
    }

    /// Voice meters: how everyone in my call sounds, eased for drawing; and the window painted again
    /// while any of them moves. (Not while the state's held: it takes the call's lock, see
    /// Engine::state.) Whether they do.
    fn move_meters(&mut self) -> bool {
        let readings = if self.meter_style == crate::meter::Style::Off { Vec::new() } else { self.engine.voice_meters() };
        let moving = self.meters.update(readings, crate::images::clock());
        if moving {
            eframe::again::at(crate::images::next_beat(Duration::from_millis(12)));
        }
        moving
    }

    /// And the noise card's fire.
    fn move_noise(&self) -> bool {
        let moving = self.noise_moves();
        if moving {
            eframe::again::at(crate::images::next_beat(Duration::from_millis(12)));
        }
        moving
    }

    /// Moves the pictures that play in the window on (`pass`: when it was last laid out), and has it
    /// painted again when the next of them has another frame. Whether any has another now.
    fn play_pictures(&mut self, pass: u64) -> bool {
        let (left, mut gone_on) = self.images.play_on(pass);
        if let Some(left) = left {
            eframe::again::at(crate::images::next_beat(left));
        }
        if crate::casino::emotes::shown(pass) {
            gone_on = true;
            // (The casino's emotes have another on every beat. With another window in front they go by the page's own thirty a second: a game that's played has better use for the rest.)
            if self.ui.anim_on {
                eframe::again::at(crate::images::next_beat(Duration::from_millis(1)));
            }
        }
        gone_on
    }
}

/// What the engine does by itself, whichever window it was asked in: done. The rest is given back.
pub(crate) fn to_engine(e: &Engine, a: Act) -> Option<Act> {
    match a {
        Act::DrawStart { on, nib, at } => e.draw_start(on, nib, at),
        Act::DrawTo(points) => points.into_iter().for_each(|at| e.draw_to(at)),
        Act::DrawEnd => e.draw_end(),
        Act::DrawWhole { on, nib, points, text, done } => e.draw_whole(on, nib, points, text, done),
        Act::DrawDrop => e.draw_drop(),
        Act::DrawUndo { on, all } => e.draw_undo(on, all),
        Act::AskDraw(on) => e.ask_draw(on),
        Act::PersonVolume { uid, volume, stream, save } => e.person_volume(&uid, volume, stream, save),
        a => return Some(a),
    }
    None
}

impl eframe::App for PyrApp {
    /// (0.16.24) The window's painted again with what's new in the pictures it shows (videos' frames,
    /// moving pictures') and in its voice meters, and nothing's laid out: see `eframe::again`. Before,
    /// each of those had the whole window laid out twice.
    ///
    /// (0.17.3) And every share that's out in a window of its own is (popped.rs), by itself: with nothing new in Pyr's own, that
    /// one's left as it is.
    fn paint_again(&mut self, ctx: &egui::Context, window: egui::ViewportId) -> eframe::Again {
        use eframe::Again;
        if window != egui::ViewportId::ROOT {
            return self.popped_again(ctx, window);
        }
        if self.updating.is_some() {
            return Again::LayOut;
        }
        for i in 0..self.videos_shown.len() {
            let key = self.videos_shown[i];
            // (Gone, or another size than its place was made for: laid out.)
            let Some(frame) = self.engine.video_frame(key) else { return Again::LayOut };
            if self.textures.get(&key).is_none_or(|on| on.size != (frame.width, frame.height)) {
                return Again::LayOut;
            }
            self.new_picture(key, &frame);
        }
        let moving = self.move_meters() | self.move_noise();
        let laid_out = ctx.cumulative_pass_nr().wrapping_sub(1);
        crate::casino::emotes::play_on(laid_out);
        let playing = self.play_pictures(laid_out);
        // (What moved the last time as well: it's to be seen come to rest. And any video's new frame, YouTube's and the apps' too.)
        let puts = eframe::video::puts();
        // (And the light along its edges, as something catches it: popped.rs.)
        let new = self.popped.lit() | moving | playing | self.was_moving | (puts != self.puts_painted);
        (self.was_moving, self.puts_painted) = (moving, puts);
        if !new {
            return Again::Rest;
        }
        #[cfg(debug_assertions)]
        crate::dev_times::count("painted again");
        #[cfg(debug_assertions)]
        crate::dev_times::beat("painted again");
        Again::Paint
    }

    /// (0.16.24) The graphics card went away under the window: its driver was restarted, Windows took it
    /// back, or it had no memory left. eframe opens it again on the same window (see vendor/eframe's
    /// `away.rs`), and nothing else notices: the call, a screen share and what's typed carry on. Before,
    /// Pyr closed and started again, out of the call and back, and the fourth time it stayed closed
    /// (gorpnostic, Dec 23: "keeps cutting out", more when he shared his screen).
    fn card_gone(&mut self, why: &str) {
        crate::watchdog::reopening(true);
        let memory = crate::watchdog::pc_memory_in_use().map(|m| format!(", the PC's memory {m}% in use")).unwrap_or_default();
        tracing::warn!("the graphics card went away under the window ({why}{memory}); opening it again");
        // (Not a trace of it may be left: see `Painter::close`.)
        crate::the_cards_queue(None);
    }

    fn card_back(&mut self, ctx: &egui::Context, card: &eframe::egui_wgpu::RenderState) {
        crate::the_cards_queue(Some(card.queue.clone()));
        // There's nothing on it: every picture's made again as it's next shown, the letters first.
        theme::install_fonts(ctx, None);
        self.looks.wear_again();
        self.images.forget_all();
        self.textures.clear();
        self.textures_gone.clear();
        self.popped.card_back();
        if let Some(t) = &self.tube {
            t.again();
        }
        self.studio.again();
        for a in &self.apps.open {
            a.again();
        }
        self.ui.preview_tex = None;
        self.ui.board.forget_pictures();
        self.poker.cloth = None;
        self.poker.casino.show.forget_pictures();
        self.split.forget_pictures();
        crate::emoji::forget(ctx);
        icons::forget(ctx);
        crate::casino::pics::forget();
        crate::casino::emotes::forget();
        crate::casino::sharp::forget();
        crate::poker::cast::forget();
        crate::poker::mark::forget(ctx);
        ctx.data_mut(|d| d.remove_by_type::<egui::TextureHandle>());
        crate::watchdog::reopening(false);
        let is = card.adapter.get_info();
        tracing::info!("the window's drawn by {} again ({:?})", is.name, is.backend);
        // (Why, once, when it's the PC that's full: bug reports 105 and 108, 98% in use.)
        static TOLD: std::sync::Once = std::sync::Once::new();
        if let Some(load) = crate::watchdog::pc_memory_in_use().filter(|m| *m >= 90) {
            TOLD.call_once(|| {
                self.ui.toasts_waiting.push((format!("Your PC's memory is {load}% full, and the graphics card had none left for Pyr's window for a moment. Closing programs you aren't using helps."), false));
            });
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // Development builds only (`PYR_DEV_KEEP_MOUSE`): the mouse is never said to have left the window. On a desktop nobody
        // sees it's posted to the window, and Windows, which knows better, says so after every move: nothing could be dragged.
        #[cfg(all(windows, debug_assertions, not(feature = "shots")))]
        if pyr_proto::env_set("DEV_KEEP_MOUSE") {
            raw_input.events.retain(|e| !matches!(e, egui::Event::PointerGone));
        }
        // (0.17.3) The rest is about Pyr's own window: a share that's out in one of its own comes by here as well.
        if raw_input.viewport_id != egui::ViewportId::ROOT {
            return;
        }
        #[cfg(debug_assertions)]
        crate::dev_film::ticks(raw_input);
        #[cfg(all(feature = "shots", not(target_os = "linux")))]
        self.ui.shots.click(raw_input);
        // (0.16.18) Files dragged onto the window on Wayland, put into egui's input as winit puts
        // them there on X11 and Windows (see `images::wayland_drops`).
        #[cfg(target_os = "linux")]
        crate::images::wayland_drops(&mut self.ui.wayland_drag, raw_input);
        // (0.16.29) What ends a middle-click scroll ends that, and does nothing else.
        self.ui.glide.hear(ctx.cumulative_pass_nr(), raw_input);
    }

    #[cfg_attr(not(debug_assertions), allow(unused_variables))]
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let began = Instant::now();
        // (Development builds: `PYR_DEV_TIMES=1`, how long each takes.)
        #[cfg(debug_assertions)]
        let _timed = crate::dev_times::frame(ctx, frame.info().cpu_usage);
        #[cfg(debug_assertions)]
        crate::dev_film::step(ctx);
        // Development builds only: `PYR_DEV_ROOM=<file>`, as if the drive had as many megabytes left as the file says, while there
        // is one (a server's backups, 0.18.1).
        #[cfg(debug_assertions)]
        if let Some(f) = pyr_proto::env_var("DEV_ROOM") {
            let mb = std::fs::read_to_string(f).ok().and_then(|t| t.trim().parse::<u64>().ok());
            pyr_engine::backup::ROOM_LEFT.store(mb.map_or(u64::MAX, |mb| mb << 20), std::sync::atomic::Ordering::Relaxed);
        }
        // Development builds only: `PYR_DEV_GPU_LOST=<seconds>` takes the graphics card away from the
        // window every so many seconds, for real, to see it opened again.
        #[cfg(debug_assertions)]
        if let (Some(every), Some(card)) = (pyr_proto::env_var("DEV_GPU_LOST").and_then(|v| v.parse::<f64>().ok()), frame.wgpu_render_state()) {
            static NEXT: std::sync::Mutex<f64> = std::sync::Mutex::new(0.0);
            let (now, mut next) = (ctx.input(|i| i.time), NEXT.lock().unwrap_or_else(|e| e.into_inner()));
            if *next == 0.0 {
                *next = now + every;
            } else if now >= *next {
                *next = now + every;
                tracing::warn!("PYR_DEV_GPU_LOST: taking the graphics card away");
                crate::graphics::take_away(card);
            }
        }
        crate::watchdog::step("starting a frame");
        #[cfg(feature = "shots")]
        crate::shots::step(self, ctx);
        // Up after an update (a few frames in, so the window's on screen): the Pyr that updated
        // us can close.
        if self.frames_shown < 3 {
            self.frames_shown += 1;
            if self.frames_shown == 3 && self.updating.is_none() {
                crate::update::shown(&self.engine.shared.config_dir);
            }
        }
        // Updating: just the "Updating Pyr" screen.
        if self.updating.is_some() {
            crate::watchdog::frame("the update");
            self.updating_frame(ctx);
            return;
        }
        // (Named in the log when Pyr is busy or stops responding.)
        crate::watchdog::frame(if self.poker.open.is_some() {
            "the casino"
        } else if self.ui.call_view {
            "a call"
        } else if self.ui.plugins_open {
            "the Pyr Library"
        } else if self.ui.home {
            "home"
        } else {
            "chat"
        });
        let engine = self.engine.clone();
        // (0.16.23) The keys pressed in this window, for a shortcut being set and those that work
        // anywhere: on Wayland nothing else hears them here. Before anything's drawn: the key that
        // presses "Set a shortcut" isn't the shortcut.
        #[cfg(target_os = "linux")]
        if pyr_engine::hotkey::wayland::is_wayland() {
            for combo in ctx.input(|i| combos_pressed(&i.events)) {
                engine.pressed_in_window(&combo);
            }
        }
        #[cfg(target_os = "linux")]
        ctx.input_mut(|i| {
            let alt = i.modifiers.alt;
            alt_types_nothing(&mut i.events, alt);
        });
        let mut acts: Vec<Act> = Vec::new();
        // The moving pictures' clock: it runs only while the window's in front.
        {
            let now = ctx.input(|i| i.time);
            let front = ctx.input(|i| i.viewport().focused.unwrap_or(true) && !i.viewport().minimized.unwrap_or(false));
            if let (Some(last), true) = (self.ui.anim_last, front) {
                self.ui.anim_clock += (now - last).clamp(0.0, 0.25);
            }
            self.ui.anim_last = Some(now);
            self.ui.anim_on = front;
            let heard = engine.state().servers.iter().map(|s| s.poker.heard).sum();
            self.ui.stirred.look(ctx, Instant::now(), heard);
            self.ui.play_gifs = engine.state().settings.play_gifs.clone();
            if self.poker.casino.recent_set.is_none() {
                self.casino_recent = engine.state().settings.casino_recent.clone();
            }
            if self.poker.casino.size_set.is_none() {
                self.casino_size = engine.state().settings.casino_size;
            }
            if self.poker.casino.deck_set.is_none() {
                let settings = &engine.state().settings;
                (self.poker.four_color, self.poker.faces) = (settings.four_color, crate::poker::cards::Faces::from_kept(&settings.card_faces));
            }
            self.ui.youtube_previews = engine.state().settings.youtube_previews;
            self.ui.link_previews = engine.state().settings.link_previews;
        }
        for e in pyr_engine::errors::take() {
            engine.shared.state.write().toast(e, true);
        }
        // Poker: what's held back to be shown in its turn (an all-in's board, a street at a
        // time), shown when it's due, wherever I am in Pyr.
        {
            let now = std::time::Instant::now();
            let (due, next): (Vec<String>, Option<std::time::Instant>) = {
                let st = engine.state();
                let due = st.servers.iter().filter(|s| s.poker.next_due().is_some_and(|d| d <= now)).map(|s| s.key.clone()).collect();
                (due, st.servers.iter().filter_map(|s| s.poker.next_due()).min())
            };
            for k in due {
                engine.poker_pump(&k);
            }
            if let Some(n) = next {
                ctx.request_repaint_after(n.saturating_duration_since(now));
            }
        }
        // A key or the mouse in the window: I'm here (see `pyr_engine::idle`).
        let active = ctx.input(|i| {
            i.pointer.delta() != egui::Vec2::ZERO
                || i.events.iter().any(|e| matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::PointerButton { .. } | egui::Event::MouseWheel { .. }))
        });
        if active {
            engine.note_activity();
        }
        // The share picker closed, or the window was minimized with it open: stop previewing
        // (a minimized picker closes: nothing keeps capturing your screen out of sight).
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if minimized && matches!(self.ui.dialog, Some(Dialog::ScreenPicker { .. })) {
            self.ui.dialog = None;
        }
        if self.ui.preview_source.is_some() && !matches!(self.ui.dialog, Some(Dialog::ScreenPicker { .. })) {
            self.ui.preview_source = None;
            self.ui.preview_tex = None;
            engine.preview_screen(None);
        }
        if let Some(link) = self.initial_join.take() {
            acts.push(link_act(link));
        }
        // Another launch handed us an invite link (or just wants the window): come to the front.
        if let Some(link) = self.handoff.poll() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            if !link.is_empty() {
                acts.push(link_act(link));
            }
        }
        // The close button (and Alt+F4) never quits while there's an icon by the clock: Pyr
        // keeps running there, like Discord, until you choose Quit Pyr on the icon. The first
        // time, the icon says so.
        if ctx.input(|i| i.viewport().close_requested()) && crate::tray::available() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if crate::tray::ensure_icon() {
                // Off to the tray: the share picker closes, and its preview stops now (a hidden
                // window may not draw again until it's back).
                if matches!(self.ui.dialog, Some(Dialog::ScreenPicker { .. })) {
                    self.ui.dialog = None;
                }
                if self.ui.preview_source.take().is_some() {
                    self.ui.preview_tex = None;
                    engine.preview_screen(None);
                }
                crate::tray::hide_main();
                let settings = engine.state().settings.clone();
                if !settings.tray_note_seen {
                    crate::tray::notify(
                        "Pyr is still running",
                        "Click the campfire icon to open Pyr. To quit, right-click it and choose Quit Pyr.",
                    );
                    acts.push(Act::Settings(pyr_engine::config::Settings { tray_note_seen: true, ..settings }));
                }
            } else {
                // No icon to come back from (Windows wouldn't show it): just minimize.
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
        }
        self.update_step(&mut acts);
        // (An update just started installing: from the next frame on, "Updating Pyr" is all
        // that's drawn.)
        if self.updating.is_some() {
            self.popped_close();
            ctx.request_repaint();
            return;
        }
        self.plugins.looked_at(self.ui.plugins_open);
        if self.ui.plugins_open {
            // (It looks for new versions every minute while it's up, also with nobody moving anything.)
            ctx.request_repaint_after(crate::plugins::LOOK_WHILE);
        }
        self.studio_step(ctx, &mut acts);
        self.apps_step(ctx, &mut acts);
        // What plugins handed back: add-ons' messages to send, notices.
        self.plugins_hear(ctx);
        for o in self.plugins.step() {
            match o {
                crate::plugins::Outcome::Send { key, channel, text, reply_to } => acts.push(Act::Send { key, channel, text, reply_to, files: Vec::new(), cards: None }),
                crate::plugins::Outcome::React { key, channel, text, emoji } => self.to_react.push(crate::plugins::places::ToReact { key, channel, text, emoji, since: std::time::Instant::now() }),
                crate::plugins::Outcome::Toast(t, error) => acts.push(Act::Toast(t, error)),
                crate::plugins::Outcome::Refused(t) => acts.push(Act::Refused(t)),
                crate::plugins::Outcome::Opened(id) => {
                    if cfg!(windows) {
                        self.show_program(&id);
                    }
                }
                crate::plugins::Outcome::Installed(id) => self.plugin_installed(&id, &mut acts),
                crate::plugins::Outcome::Wear(id, name) => {
                    // (Worn already, as it was before this: it's put on again.)
                    self.looks.wear_again();
                    acts.push(Act::WearSkin(id));
                    acts.push(Act::Toast(format!("{name} is in your skins, and you're wearing it."), false));
                }
            }
        }
        self.react_to_sent(&mut acts);
        // Prop bets: one I just opened goes in its channel as its message (the card); what
        // happened to me on props is said (in Pyr Prop Bets' own window too, when it's showing that
        // server's, with what the server said no to).
        let prop_news: Vec<String> = engine
            .state()
            .servers
            .iter()
            .filter(|s| !s.poker.props_opened.is_empty() || !s.poker.prop_notes.is_empty() || !s.poker.prop_refusals.is_empty())
            .map(|s| s.key.clone())
            .collect();
        for key in prop_news {
            let news = engine.take_prop_news(&key);
            let window = self.ui.prop_bets_told.as_ref().and_then(|t| t.as_ref()).is_some_and(|t| t.0 == key);
            for prop in news.opened {
                acts.push(Act::Send { key: key.clone(), channel: prop.channel_id, text: crate::props::message_for(&prop), reply_to: None, files: Vec::new(), cards: None });
            }
            for (_, text, _) in news.notes {
                if window {
                    self.plugins.programs.tell(crate::props::PROP_BETS, serde_json::json!({"op": "said", "text": text, "error": false}));
                }
                acts.push(Act::Toast(text, false));
            }
            if window {
                for text in news.refused {
                    self.plugins.programs.tell(crate::props::PROP_BETS, serde_json::json!({"op": "said", "text": text, "error": true}));
                }
            }
        }
        // A skin taken out of the Pyr Library comes off (back to Campfire), like a plugin.
        {
            let worn = engine.state().settings.skin.clone();
            // (One of my own was never in it.)
            let mine = |id: &str| id.starts_with(crate::plugins::skins::OWN);
            let gone = !worn.is_empty() && !mine(&worn) && self.plugins.library.as_ref().is_some_and(|l| l.find_skin(&worn).is_none()) && self.plugins.skins.get(&worn).is_some();
            if gone {
                let name = self.plugins.skins.get(&worn).map(|s| s.name.clone()).unwrap_or(worn);
                acts.push(Act::WearSkin(String::new()));
                acts.push(Act::Refused(format!("{name} was taken out of the Pyr Library, so Pyr went back to Campfire.")));
            }
            // (So does a piece borrowed from one.)
            let borrowed = {
                let st = engine.state();
                pyr_proto::skin::Piece::ALL.map(|p| (p, st.settings.piece(p).from))
            };
            for (piece, from) in borrowed {
                let gone = !from.is_empty() && !mine(&from) && self.plugins.library.as_ref().is_some_and(|l| l.find_skin(&from).is_none());
                if let Some(s) = self.plugins.skins.get(&from).filter(|_| gone) {
                    acts.push(Act::Refused(format!("{} was taken out of the Pyr Library, so its {} came off.", s.name, piece.name().to_lowercase())));
                    acts.push(Act::ChangePiece(piece, Default::default()));
                }
            }
        }
        if crate::images::dialog_closed() {
            ctx.input_mut(|i| i.keys_down.clear());
        }
        // Files chosen to send in a direct message or group: pictures that fit go with the
        // message as pictures; anything else is sent as a file, on its own.
        for (key, ch, paths) in crate::images::take_picked_files() {
            let limit = engine.state().server(&key).map(crate::images::upload_limit).unwrap_or(pyr_proto::control::OLD_MAX_ATTACHMENT_BYTES);
            for path in paths {
                self.send_any_file(&key, ch, path, limit, ctx, &mut acts);
            }
        }
        for (key, id, path) in crate::images::take_picked_saves() {
            acts.push(Act::SaveDmFile { key, id, path });
        }
        // Pictures chosen in a file dialog (which runs on its own thread).
        for (what, files) in crate::images::take_picked() {
            use crate::images::PickFor;
            match what {
                PickFor::Avatar | PickFor::ServerIcon(_) => {
                    let target = match what {
                        PickFor::ServerIcon(k) => crate::avatar_edit::CropTarget::Server(k),
                        _ => crate::avatar_edit::CropTarget::Me,
                    };
                    if let Some((_, bytes)) = files.into_iter().next() {
                        self.ui.avatar_opens = Some(crate::avatar_edit::opens(bytes, target, ctx));
                    }
                }
                PickFor::Emoji(key) => {
                    for (name, bytes) in files {
                        acts.push(Act::AddEmoji { key: key.clone(), name: crate::images::emoji_name_from(&name), bytes });
                    }
                }
                PickFor::Attach(key, ch) => {
                    let limit = engine.state().server(&key).map(crate::images::upload_limit).unwrap_or(pyr_proto::control::OLD_MAX_ATTACHMENT_BYTES);
                    for (name, bytes) in files {
                        crate::chat::add_attachment(&mut self.ui.attach, &(key.clone(), ch), name, bytes, limit, ctx, &mut acts);
                    }
                }
                PickFor::Sound(key) => {
                    if let Some(ed) = self.ui.sb.editor.as_mut().filter(|e| e.key == key) {
                        ed.picked(files.into_iter().next(), ctx);
                    }
                }
                PickFor::ServerGif(key) => {
                    for (name, bytes) in files {
                        acts.push(Act::AddServerGif { key: key.clone(), name: crate::server_gifs::name_from(&name), bytes });
                    }
                }
                PickFor::Whiteboard(on) => files.into_iter().for_each(|(_, bytes)| crate::whiteboard::bring(ctx, on, None, bytes)),
                PickFor::Character(key) => {
                    if let Some((_, bytes)) = files.into_iter().next() {
                        crate::poker::own::picked(ctx, key, bytes);
                    }
                }
                PickFor::StudioPicture => {
                    if let (Some(s), Some((name, bytes))) = (&self.studio.stage, files.into_iter().next()) {
                        crate::studio::skins::add_picture(s, crate::studio::desk::its_name(&name), move || Ok(bytes), false);
                    }
                }
                PickFor::StudioFile => {
                    if let Some(s) = &self.studio.stage {
                        for (name, bytes) in files {
                            crate::studio::desk::add_bytes(s, &name, bytes);
                        }
                    }
                }
                PickFor::AddonFile => {
                    if let Some((_, bytes)) = files.into_iter().next() {
                        self.plugins.try_addon(bytes);
                    }
                }
            }
        }
        // Pictures made smaller to fit (see `chat::add_attachment`).
        for (draft, name, r, was) in crate::images::take_shrunk() {
            match r {
                Ok((bytes, ext)) => {
                    let note = format!("Made {name} smaller to fit: {} → {}", crate::chat::human_size(was), crate::chat::human_size(bytes.len() as u64));
                    let limit = engine.state().server(&draft.0).map(crate::images::upload_limit).unwrap_or(pyr_proto::control::OLD_MAX_ATTACHMENT_BYTES);
                    crate::chat::add_attachment(&mut self.ui.attach, &draft, crate::images::renamed(&name, ext), bytes, limit, ctx, &mut acts);
                    acts.push(Act::Toast(note, false));
                }
                Err(e) => acts.push(Act::Toast(format!("{name}: {e}"), true)),
            }
        }
        // And photos that were stood up.
        for up in crate::images::take_stood() {
            crate::chat::stands_up(&mut self.ui.attach, up);
        }
        // Folders chosen in a dialog (opened between frames).
        for (what, dir) in crate::images::take_folders() {
            match what {
                crate::images::FolderFor::Backups => engine.set_backup_dir(Some(dir)),
                crate::images::FolderFor::Restore => {
                    if let Some(c) = self.ui.create.as_mut() {
                        c.set_restore(dir);
                    }
                }
                // "Start an add-on": its project, kit included, in a new folder there.
                crate::images::FolderFor::NewAddon => match crate::plugins::source::start_addon(&dir, self.plugins.new_name.trim()) {
                    Ok(made) => {
                        self.toast(&format!("Your add-on is in {}. Open that folder with Claude and say what it should do.", made.display()), false);
                        crate::create::open_folder(&made);
                        self.plugins.new_name.clear();
                    }
                    Err(e) => self.toast(&format!("Couldn't start the add-on: {e}"), true),
                },
                // A plugin's folder (or a .zip of it) to send in: gathered and checked, shown in
                // the form.
                crate::images::FolderFor::PluginSource | crate::images::FolderFor::PluginZip => self.plugin_chosen(&dir),
                // A skin someone's making: worn until they stop (and again whenever it changes).
                // (Bug report 133: a folder with no skin in it is a wrong pick, not a bug; a skin
                // a level or two inside it is the one meant.)
                crate::images::FolderFor::TrySkin => match pyr_engine::skins::find_folder(&dir).ok_or(()).map(|d| (pyr_engine::skins::check_folder(&d), d)) {
                    Err(()) => self.engine.shared.state.write().refused(format!("There's no skin in {}: pick the folder with its skin.json in it (Make a skin starts one).", dir.display())),
                    Ok((checked, dir)) => match checked {
                    Ok((files, report)) if report.ok() => {
                        let name = report.manifest.name.clone();
                        self.looks.try_on(crate::looks::Trial::Folder { path: dir }, name.clone(), files);
                        self.toast(&format!("Trying {name}. Save a change to its files and Pyr wears it again."), false);
                    }
                    // (Its own problems, shown to fix: no bug of Pyr's to report.)
                    Ok((_, report)) => self.engine.shared.state.write().refused(format!("That skin can't be worn yet: {}", report.problems.join(" "))),
                    Err(e) => self.toast(&format!("{e:#}"), true),
                    },
                },
            }
        }
        // A direct message conversation was opened (from the member list or friends): show it,
        // and call them if that's what it was opened for.
        // (A group just made to call in: the call starts.)
        engine.take_group_call();
        if let Some((key, id)) = engine.take_opened_dm() {
            if let Some((k, uid, video, asked)) = self.ui.call_when_open.take() {
                let fresh = asked.elapsed() < std::time::Duration::from_secs(20);
                if fresh && k == key && engine.state().server(&key).and_then(|s| s.dm(id)).is_some_and(|d| d.with == uid) {
                    engine.start_dm_call(&key, id, video);
                }
            }
            self.show_dm(key, id);
        }
        // (0.17.1) The desktop's notice of a message was clicked: that's where they'd like to be.
        if let Some((key, channel)) = crate::tray::clicked_note() {
            self.note_clicked(&key, channel);
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        // The skin: what Pyr looks like (its picture goes under everything, so first).
        {
            let worn = || {
                let s = &engine.state().settings;
                (s.skin.clone(), s.outfit(), s.own_cursor)
            };
            let forget = |id: &str| {
                let mut settings = engine.state().settings.clone();
                settings.forget_skin(id);
                engine.update_settings(settings);
            };
            let (mut skin, mut outfit, own_cursor) = worn();
            // A skin that isn't installed (its folder removed, or, with 0.8.0, left behind in
            // the folder from before the rename): back to Campfire for good, said once, not as an error.
            if !skin.is_empty() && self.plugins.skins.get(&skin).is_none() {
                let name = self.plugins.library.as_ref().and_then(|l| l.find_skin(&skin)).map(|s| s.name.clone()).unwrap_or_else(|| skin.clone());
                tracing::info!("the skin being worn ({skin}) isn't installed; back to Campfire");
                forget(&skin);
                engine.shared.state.write().toast(format!("{name} isn't installed any more, so Pyr is back to Campfire. Get it again from Skins."), false);
                (skin, outfit, _) = worn();
            }
            // (Nor does a piece borrowed from one that's gone.)
            while let Some(id) = outfit.iter().find(|id| !id.is_empty() && self.plugins.skins.get(id).is_none() && crate::cursor_sets::find(id).is_none()).cloned() {
                forget(&id);
                engine.shared.state.write().toast(format!("{id} isn't installed any more, so what you'd borrowed from it is off."), false);
                (skin, outfit, _) = worn();
            }
            self.looks.pointer_size = engine.state().settings.cursor_size;
            let plugins = &self.plugins;
            if let Some(msg) = self.looks.step(ctx, &engine, &skin, &outfit, own_cursor, |id| crate::cursor_sets::files(id).map(Ok).or_else(|| plugins.skin_files(id))) {
                let error = !msg.starts_with("Trying");
                engine.shared.state.write().toast(msg, error);
            }
        }
        self.compact_step(ctx);
        // (0.16.29) Where the window is, for the next time Pyr opens.
        let other = self.compact.busy() || self.covered();
        self.place.look(ctx, other, crate::compact::before_maximized);
        {
            let covered = self.covered();
            let (chip, updater) = (&mut self.update_chip, &self.updater);
            let on_top = crate::compact::can_stay_on_top().then(|| engine.state().settings.compact_on_top);
            // (With no server yet there's only the welcome, which has no slim one: no button that does nothing.)
            let folds = (!engine.state().servers.is_empty()).then(|| crate::titlebar::Folds { slim: self.compact.on(), on_top });
            match crate::titlebar::show(ctx, pyr_proto::APP_NAME, covered, folds, |ui, x, y, right| chip.title_chip(ui, updater, x, y, right)) {
                Some(crate::titlebar::Asked::Compact(on)) => acts.push(Act::Compact(on)),
                Some(crate::titlebar::Asked::OnTop(on)) => acts.push(Act::CompactOnTop(on)),
                None => {}
            }
        }
        self.meter_style = crate::meter::Style::now(&engine.state().settings);
        self.was_moving = self.move_meters();
        self.videos_shown.clear();
        self.scenes_keep();
        crate::watchdog::step("waiting to read the shared state");
        let chimes = {
            let st = engine.state();
            crate::watchdog::step("drawing the window");
            let chimes = self.voice_sounds.step(&st);
            (self.ui.program_area, self.ui.program_bar) = (None, None);
            self.ui.over_program.clear();
            self.ui.notices_over = 0.0;
            // (Left, the casino's pictures go from the graphics card after a while: it's asked every few seconds, whatever's on the screen.)
            if self.poker.open.is_none() && self.poker.rested.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
                self.poker.rested = Some(Instant::now());
                crate::casino::pics::rest();
                crate::casino::sharp::rest();
                crate::poker::cast::rest();
            }
            crate::casino::emotes::rest();
            self.slots_rest(Instant::now());
            crate::casino::keys::sync(&st.settings.casino_keys);
            self.frame_ui(ctx, &st, &mut acts);
            // The title (on the taskbar button and in Alt+Tab) says when something's unread.
            let unread = crate::unread::Unread::of(&st);
            if self.news.step(&unread.places, ctx.input(|i| i.focused)) {
                crate::trail::light(ctx);
            }
            let title = unread.title(&self.title, self.ui.streamer_mode);
            if title != self.title_shown {
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
                self.title_shown = title;
            }
            chimes
        };
        // Programs open inside Pyr, placed once the state is let go: talking to them reads it
        // again, and a second read while an engine thread waits to write never comes (Pyr's
        // window stopped responding seconds after Pyropoly opened, a call going on, Nov 17).
        crate::watchdog::step("placing programs");
        self.place_programs(ctx);
        crate::watchdog::step("seeing to the shares that are out");
        self.textures.values_mut().for_each(OnScreen::drawn);
        self.popped_step(ctx);
        crate::watchdog::step("playing sounds");
        // Only now that the state is let go (see Engine::state).
        for c in chimes {
            engine.play_sound(c);
        }
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true) && !i.viewport().minimized.unwrap_or(false));
        engine.set_window_focused(focused);
        // Push to talk's key held in Pyr's own window: on Wayland nothing else sees it there
        // (0.16.3, see `hotkey::wayland`).
        #[cfg(target_os = "linux")]
        {
            let key = {
                let st = engine.state();
                (st.settings.input_mode == pyr_engine::config::InputMode::PushToTalk).then(|| st.settings.ptt_key.clone())
            };
            let held = focused && key.is_some_and(|k| ctx.input(|i| ptt_held_here(i, &k))) || self.popped.talks();
            engine.set_window_ptt(held);
        }
        // (A shortcut that's a key on its own just types in Pyr's own boxes, 0.13.22.)
        engine.set_typing(crate::casino::size::typing(ctx));
        // (0.16.22) AFK: a key or a click in this window ends it, as one anywhere does (on Wayland,
        // where Pyr hears no other program's, it's all that does).
        let pressed = |i: &egui::InputState| {
            i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, repeat: false, .. } | egui::Event::PointerButton { pressed: true, .. }))
        };
        if ctx.input(pressed) && engine.is_afk() {
            engine.heard_in_window();
        }
        crate::watchdog::step("doing what was clicked");
        // Invite links clicked in a message (pyr:// ones, and web invites from
        // firelitgames.com): ask to join right here, not by way of the browser or Windows.
        let invites = ctx.output_mut(|o| {
            let mut found = Vec::new();
            o.commands.retain(|c| match c {
                egui::OutputCommand::OpenUrl(u) if is_invite(&u.url) || crate::play_invites::game_link(&u.url).is_some() => {
                    found.push(u.url.clone());
                    false
                }
                _ => true,
            });
            found
        });
        acts.extend(invites.into_iter().map(link_act));
        for a in acts {
            self.apply(a, ctx);
        }
        self.show_waiting_toasts();
        if let Some((v, keep)) = self.poker.casino.games_volume_set.take() {
            self.engine.set_games_volume(v, keep);
        }
        if let Some(casino_no_music) = self.poker.casino.no_music_set.take() {
            let settings = self.engine.state().settings.clone();
            self.engine.update_settings(pyr_engine::config::Settings { casino_no_music, ..settings });
        }
        if let Some(casino_recent) = self.poker.casino.recent_set.take() {
            let settings = self.engine.state().settings.clone();
            self.engine.update_settings(pyr_engine::config::Settings { casino_recent, ..settings });
        }
        if let Some(casino_size) = self.poker.casino.size_set.take() {
            let settings = self.engine.state().settings.clone();
            self.engine.update_settings(pyr_engine::config::Settings { casino_size, ..settings });
        }
        if let Some((four_color, faces)) = self.poker.casino.deck_set.take() {
            let settings = self.engine.state().settings.clone();
            self.engine.update_settings(pyr_engine::config::Settings { four_color, card_faces: faces.kept().into(), ..settings });
        }
        crate::watchdog::step("in a file dialog");
        crate::images::run_wanted_dialog();
        // Drop textures for tiles that are gone: in the next frame, for this one may have been drawn with them.
        self.textures_gone.clear();
        let live: Vec<VideoKey> = self.textures.keys().copied().collect();
        for k in live {
            if self.engine.video_frame(k).is_none() {
                self.textures_gone.extend(self.textures.remove(&k));
            }
        }
        self.ui.zooms.retain(|k, _| self.textures.contains_key(k));
        self.ui.gif_sizes.save(false);
        self.play_pictures(ctx.cumulative_pass_nr());
        crate::images::laid_out_in(began.elapsed());
        #[cfg(debug_assertions)]
        crate::dev_times::beat("laid out");
        // Keep animating while toasts/typing indicators/speaking rings are visible.
        ctx.request_repaint_after(Duration::from_millis(250));
        // eframe paints the frame after this returns, then waits for the next one.
        crate::watchdog::step("painting or idle");
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.ui.gif_sizes.save(true);
        self.tube = None;
        self.close_what_was_made();
        self.plugins.programs.close_all();
        self.keep_desk_place();
        self.place.leave();
        self.engine.shutdown();
        // (A video that was playing: its browser and its folder go with Pyr.)
        crate::webview::settle(Duration::from_millis(800));
    }
}

impl PyrApp {
    /// Programs open inside Pyr: the one whose page is showing goes over it (clear of what's
    /// drawn over everything, and out of the way of menus and dialogs), the rest out of sight.
    fn place_programs(&mut self, ctx: &egui::Context) {
        if self.plugins.programs.open.is_empty() {
            // (An update carries on while its program is closed.)
            if !self.ui.program_updates.is_empty() {
                let engine = self.engine.clone();
                let st = engine.state();
                let mut acts = Vec::new();
                self.programs_talk(&st, Vec::new(), &mut acts);
                drop(st);
                for a in acts {
                    self.apply(a, ctx);
                }
                ctx.request_repaint_after(Duration::from_millis(250));
            }
            return;
        }
        let covering = self.ui.dialog.is_some()
            || ctx.is_popup_open()
            || egui::Popup::is_any_open(ctx)
            || self.ui.viewer.is_some()
            || self.ui.profile_card.is_some()
            || self.soundboard_open()
            || self.plugins.panels.iter().any(|p| p.open);
        // (And a tip that's up, or the card by a server's icon: beside the rail, they were under the game.)
        let mut cards = self.ui.over_program.clone();
        if let Some(area) = self.ui.program_area.filter(|_| self.ui.plugins_open) {
            let round = ctx.style().visuals.menu_corner_radius.nw as f32;
            let mut tips: Vec<Rect> = ctx.memory(|m| m.areas().visible_layer_ids().iter().filter(|l| l.order == egui::Order::Tooltip).filter_map(|l| m.area_rect(l.id)).filter(|r| r.intersects(area)).collect());
            // (In an order of their own, or the same two would be other holes each time.)
            tips.sort_by(|a, b| a.min.x.total_cmp(&b.min.x).then(a.min.y.total_cmp(&b.min.y)));
            if !tips.is_empty() && ctx.input(|i| !i.events.is_empty()) {
                // (One that's gone was there the frame before, as far as egui tells: it's looked at again, or a hole would stay. It goes by something that's done, though, so while
                // nothing is there's nothing to look at.)
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            cards.extend(tips.into_iter().map(|rect| crate::plugins::programs::Card { rect, round }));
        }
        let over = crate::plugins::programs::Overlays { covering, cards };
        let shown = if self.ui.plugins_open { self.plugins.program_page.clone() } else { None };
        let closed = self.plugins.programs.step(ctx, shown.as_deref(), self.ui.program_area, &over);
        let engine = self.engine.clone();
        let st = engine.state();
        let mut acts = Vec::new();
        self.programs_talk(&st, closed, &mut acts);
        drop(st);
        for a in acts {
            self.apply(a, ctx);
        }
        // (Their windows are moved between frames too; keep frames coming while one's opening,
        // and a few a second while one's on show, so it's kept in place even while nothing else
        // in Pyr moves.)
        if self.plugins.programs.open.iter().any(|p| !p.ready()) || self.plugins.any_beginning() {
            ctx.request_repaint_after(Duration::from_millis(100));
        } else if shown.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    /// Shows a direct message conversation (on the home screen; a call that's answered over a film that fills
    /// the screen, say).
    pub(crate) fn show_dm(&mut self, key: String, channel: ChannelId) {
        self.films.leave();
        if let Some(t) = &mut self.tube {
            t.leave();
        }
        self.ui.home = true;
        self.ui.plugins_open = false;
        self.ui.dm = Some((key, channel));
        self.ui.call_view = false;
        self.compact.show_dm();
    }

    /// To the conversation a notice on the desktop was about, if it's still there.
    fn note_clicked(&mut self, key: &str, channel: ChannelId) {
        let engine = self.engine.clone();
        let st = engine.state();
        self.note_goes(&st, key, channel);
    }

    /// The same, from a notice in Pyr's own window.
    fn note_goes(&mut self, st: &AppState, key: &str, channel: ChannelId) {
        if st.server(key).is_none_or(|s| !s.is_private(channel) && s.channel(channel).is_none()) {
            return;
        }
        // (Not behind the settings, nor under a film that fills the screen.)
        if matches!(self.ui.dialog, Some(Dialog::Settings { .. })) {
            self.ui.dialog = None;
        }
        self.films.leave();
        if let Some(t) = &mut self.tube {
            t.leave();
        }
        self.go_to_news(st, key, channel);
    }

    /// Whether something of Pyr's has the whole window (and screen): a share, a film, a video, the casino.
    pub(crate) fn covered(&self) -> bool {
        self.ui.fullscreen.is_some() || self.films.covering() || self.tube.as_ref().is_some_and(crate::tube::Tube::covering) || self.poker.casino.fullscreen
    }

    /// The call's page, somebody's screen being asked for: the stage, or (in the slim window) its first page. (0.18.1: from
    /// wherever that is, a conversation too; a call of one is on its own page.)
    pub(crate) fn show_call(&mut self, st: &AppState, key: &str, channel: ChannelId) {
        if self.compact.on() {
            self.ui.call_view = true;
            self.compact.show_call();
            self.ui.home = false;
        } else if st.is_dm_call(key, channel) {
            self.show_dm(key.to_string(), channel);
        } else {
            self.ui.home = false;
            self.ui.plugins_open = false;
            self.ui.server = Some(key.to_string());
            self.ui.call_view = true;
        }
    }

    /// Update pings, installing a downloaded update, and rejoining after one.
    fn update_step(&mut self, acts: &mut Vec<Act>) {
        use crate::update::{Checked, Status};
        // What checks asked for in the window found: the updater itself shows it ("Up to date",
        // "Couldn't check", or the green Update button); why a check failed is said too.
        for answer in self.updater.take_answers(crate::update::Asker::Window) {
            self.ui.update_answer = Some((answer.clone(), Instant::now()));
            match answer {
                Checked::UpToDate => self.update_chip.told_up_to_date(),
                Checked::Found(_) => self.update_chip.told_found(),
                Checked::Trying(v) => self.toast(format!("Pyr {v} is out. Windows is being asked whether it'll open it on this PC: the Update button comes if it will."), false),
                Checked::Held(v) => {
                    self.engine.shared.state.write().toast(crate::held::words(&v), false);
                    self.update_chip.told_up_to_date();
                }
                Checked::Failed(e) => {
                    self.engine.shared.state.write().toast(format!("Couldn't check for updates: {e}"), true);
                    self.update_chip.told_failed(e);
                }
            }
        }
        match self.updater.status() {
            Status::Available(m) => {
                if self.update_seen.as_ref().map(|s| s.version != m.version).unwrap_or(true) {
                    // (Found by a check someone just asked for here: they're looking at it.)
                    if !self.update_chip.just_asked() {
                        let text = format!("Pyr {} is out. Click Update at the top of the window (Pyr restarts and puts you back where you were).", m.version);
                        self.engine.shared.state.write().toast(text, false);
                    }
                    self.update_seen = Some(m);
                }
            }
            Status::Failed(e) => {
                self.engine.shared.state.write().toast(format!("Update failed: {e}"), true);
                self.updater.dismiss_error(self.update_seen.clone());
            }
            // (0.16.29) Windows won't open it on this PC yet: nothing was replaced, and Pyr's as it was.
            Status::Held(version) => {
                self.engine.shared.state.write().toast(crate::held::words(&version), false);
                self.updater.dismiss_error(None);
                self.update_seen = None;
            }
            // Something's off with the website (or Firelit hasn't signed the release file again
            // in a long while): say so, once each time it's found.
            Status::Stale(e) => {
                self.engine.shared.state.write().toast(format!("Couldn't check for Pyr updates: {e}."), true);
                self.updater.dismiss_error(self.update_seen.clone());
            }
            Status::Ready(fetched) => {
                // Remember where we are, have it put in, and get out of its way.
                {
                    let st = self.engine.state();
                    match &st.call {
                        Some(c) => crate::update::save_resume(&self.engine.shared.config_dir, &c.server_key, Some(c.channel_id)),
                        None => {
                            if let Some(k) = &self.ui.server {
                                crate::update::save_resume(&self.engine.shared.config_dir, k, None);
                            }
                        }
                    }
                }
                // The window shows "Updating Pyr" from here until the new Pyr's is up (it used to
                // close at once and leave nothing on screen meanwhile). The file left in the
                // settings folder is how the new Pyr tells this one it's up.
                let config_dir = self.engine.shared.config_dir.clone();
                let version = self.update_seen.as_ref().map(|m| m.version.clone()).unwrap_or_default();
                crate::update::mark_updating(&config_dir, &version);
                // (Quitting from here on: the installer's checked and started first, which on a
                // busy PC can take the window a few seconds.)
                crate::watchdog::quitting();
                match crate::update::install(&fetched, &version) {
                    Ok(installing) => {
                        // (Nothing plays on under it.)
                        self.tube = None;
                        self.films.quiet(&self.engine, None);
                        // Windows' setup puts this Pyr's program aside and opens the new one once it's
                        // in, so everything's let go of now. Everywhere else, and when only what changed
                        // came (0.16.26), this Pyr puts it in itself (with your password first, for the
                        // Debian package) and lets go after; if it doesn't go in, it carries on as it was.
                        let holding_on = installing.is_ours();
                        let quick = matches!(fetched, crate::update::Fetched::Files(_));
                        let password = !quick && crate::update::asks_for_password();
                        tracing::info!(
                            "installing the update{}",
                            if !holding_on { ": letting go for the new Pyr" } else if quick { " (what changed)" } else if password { " (asking for the password)" } else { " (in the home folder)" }
                        );
                        if !holding_on {
                            self.leave_for_update();
                        }
                        self.updating = Some(crate::updating::Updating::new(version, installing, config_dir, holding_on, password, quick));
                    }
                    Err(e) => {
                        crate::update::not_updating(&config_dir);
                        crate::watchdog::not_quitting();
                        self.engine.shared.state.write().toast(format!("Update failed: {e}"), true);
                        self.updater.dismiss_error(self.update_seen.clone());
                    }
                }
            }
            Status::Idle | Status::Downloading(..) => {}
        }
        // Back from an update: open the same server and rejoin the voice channel once it's
        // connected (give up after a minute and a half).
        if let Some((r, since)) = &self.resume {
            if since.elapsed() > Duration::from_secs(90) {
                self.resume = None;
            } else {
                let st = self.engine.state();
                if let Some(s) = st.server(&r.server_key) {
                    if matches!(s.status, ConnStatus::Connected) {
                        self.ui.server = Some(r.server_key.clone());
                        if let Some(c) = r.channel_id.filter(|c| s.channel(*c).is_some()) {
                            acts.push(Act::Join { key: r.server_key.clone(), channel: c });
                            // Back muted or deafened (as you were before the update): say so, so
                            // it doesn't look like the update did it.
                            let note = match self.engine.voice_prefs() {
                                (_, true) => Some("You're deafened, as you were before Pyr updated. Click the headphones to hear everyone."),
                                (true, false) => Some("You're muted, as you were before Pyr updated. Click the microphone to talk."),
                                _ => None,
                            };
                            if let Some(n) = note {
                                acts.push(Act::Toast(n.to_string(), false));
                            }
                        }
                        drop(st);
                        self.resume = None;
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------- helpers

/// What a link Pyr was handed does: a game's invite opens the game in its room (0.13.18);
/// anything else is a server's invite, offered to join.
fn link_act(link: String) -> Act {
    match crate::play_invites::game_link(&link) {
        Some((game, room)) => Act::PlayInvite { game, room },
        None => Act::OfferJoin(link),
    }
}

/// An invite link Pyr can join from: a short one (`https://pyr.gg/<code>`), `pyr://…`, or
/// the web form on pyr.gg (or the forms from before the rename, `legacy::SCHEME` and
/// `legacy::WEB_INVITE`).
fn is_invite(url: &str) -> bool {
    pyr_proto::directory::short_code(url).is_some() || crate::invites::is_full_invite(url)
}

#[allow(clippy::too_many_arguments)]
pub fn avatar(
    p: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    uid: &str,
    name: &str,
    speaking: bool,
    ring_bg: Color32,
    face: Option<egui::TextureId>,
) {
    // (A circle, or the skin's rounded square or square: the ring around someone talking
    // follows the same shape.)
    let shape = |grow: f32| {
        let rr = radius + grow;
        let round = if theme::round_faces() { rr } else { theme::face_round(radius) + grow.max(0.0) };
        (Rect::from_center_size(center, vec2(rr * 2.0, rr * 2.0)), CornerRadius::same(round.clamp(0.0, 255.0) as u8))
    };
    if speaking {
        let (r4, c4) = shape(4.0);
        p.rect_filled(r4, c4, theme::GLOW().gamma_multiply(0.25));
        let (r2, c2) = shape(2.5);
        p.rect_stroke(r2, c2, Stroke::new(2.5f32, theme::GLOW()), egui::StrokeKind::Middle);
        let (r0, c0) = shape(0.5);
        p.rect_stroke(r0, c0, Stroke::new(1.5f32, ring_bg), egui::StrokeKind::Middle);
    }
    let (rect, round) = shape(0.0);
    if let Some(tex) = face {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.add(egui::epaint::RectShape::filled(rect, round, Color32::WHITE).with_texture(tex, uv));
        return;
    }
    p.rect_filled(rect, round, theme::avatar_color(uid));
    let initial: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into());
    p.text(center, egui::Align2::CENTER_CENTER, initial, theme::bold_font(radius * 0.95), Color32::from_rgb(0x1b, 0x14, 0x11));
}

/// How someone shows: online (a green dot), idle (a moon, like Discord's: away from the
/// keyboard for a while, or they said so), or offline.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Presence {
    Online,
    Idle,
    /// Do Not Disturb (a red dot with a line through it, like Discord's).
    Dnd,
    /// Walked away, by their AFK key (0.16.22): a clock, and an AFK tag by their name.
    Afk,
    Offline,
    /// Me, invisible: offline to everyone else (the grey ring, like Discord's).
    Invisible,
}

impl Presence {
    pub fn of(m: &pyr_proto::control::Member) -> Presence {
        if !m.online {
            Presence::Offline
        } else if m.afk {
            Presence::Afk
        } else if m.dnd {
            Presence::Dnd
        } else if m.idle {
            Presence::Idle
        } else {
            Presence::Online
        }
    }

    /// A member, as a server shows them (offline while it isn't connected).
    pub fn in_server(s: &ServerView, uid: &str) -> Presence {
        match s.members.get(uid) {
            Some(m) if s.status.is_connected() => Presence::of(m),
            _ => Presence::Offline,
        }
    }

    /// Me, on this PC.
    pub fn mine(st: &AppState) -> Presence {
        if st.settings.invisible {
            Presence::Invisible
        } else if st.i_am_afk() {
            Presence::Afk
        } else if st.settings.dnd {
            Presence::Dnd
        } else if st.my_idle {
            Presence::Idle
        } else {
            Presence::Online
        }
    }

    pub fn here(self) -> bool {
        !matches!(self, Presence::Offline | Presence::Invisible)
    }

    pub fn label(self) -> &'static str {
        match self {
            Presence::Online => "Online",
            Presence::Idle => "Idle",
            Presence::Dnd => "Do Not Disturb",
            Presence::Afk => "AFK",
            Presence::Offline => "Offline",
            Presence::Invisible => "Invisible",
        }
    }
}

/// Discord's idle yellow, the same in every skin (so the moon always reads as idle).
pub const IDLE: Color32 = Color32::from_rgb(0xf0, 0xb2, 0x32);
/// Discord's Do Not Disturb red, the same in every skin.
pub const DND: Color32 = Color32::from_rgb(0xf2, 0x3f, 0x43);

/// The moon that means idle, `r` across from its middle.
pub fn moon(p: &egui::Painter, center: egui::Pos2, r: f32, bg: Color32) {
    p.circle_filled(center, r, IDLE);
    // The bite out of its upper left, in what's behind it.
    p.circle_filled(center + vec2(-0.42 * r, -0.42 * r), 0.7 * r, bg);
}

/// A little clock face, `r` across from its middle, for AFK by the AFK key (0.16.22): amber like
/// the moon, but not mistaken for it.
pub fn clock(p: &egui::Painter, center: egui::Pos2, r: f32, bg: Color32) {
    p.circle_filled(center, r, IDLE);
    let hand = Stroke::new((0.3 * r).max(1.2), bg);
    p.line_segment([center, center + vec2(0.0, -0.62 * r)], hand);
    p.line_segment([center, center + vec2(0.48 * r, 0.2 * r)], hand);
}

/// Someone's presence on their picture: a green dot when online, a yellow moon when idle, a
/// clock when AFK by their AFK key, a grey ring when offline (or I'm invisible). `bg` is what's
/// behind the picture (the dot sits in a ring of it).
pub fn status_dot(p: &egui::Painter, center: egui::Pos2, presence: Presence, bg: Color32) {
    p.circle_filled(center, 6.0, bg);
    match presence {
        Presence::Online => {
            p.circle_filled(center, 4.0, theme::ONLINE());
        }
        Presence::Idle => moon(p, center, 4.3, bg),
        Presence::Afk => clock(p, center, 4.3, bg),
        Presence::Dnd => {
            p.circle_filled(center, 4.3, DND);
            p.line_segment([center - vec2(2.3, 0.0), center + vec2(2.3, 0.0)], Stroke::new(1.6f32, bg));
        }
        Presence::Offline | Presence::Invisible => {
            p.circle_stroke(center, 3.0, Stroke::new(1.5f32, theme::DIM()));
        }
    }
}

/// What Invisible says in my status menu: what it does, or where it can't yet (a server that
/// runs a Pyr from before 0.16.20 still shows me online).
fn invisible_note(st: &AppState) -> String {
    not_yet_on(st, pyr_proto::control::INVISIBLE_FEATURE).unwrap_or_else(|| "You look offline, but can still do everything".into())
}

/// The servers I'm on that don't know `feature` yet, as a line that says so (None: they all do).
pub(crate) fn not_yet_on(st: &AppState, feature: &str) -> Option<String> {
    let short = |n: &str| if n.chars().count() > 18 { format!("{}…", n.chars().take(17).collect::<String>().trim_end()) } else { n.to_string() };
    let older: Vec<String> = st.servers.iter().filter(|s| s.status.is_connected() && !s.has(feature)).map(|s| short(&s.name)).collect();
    match older.as_slice() {
        [] => None,
        [one] => Some(format!("Not on {one} yet: it runs an older Pyr")),
        [one, rest @ ..] => Some(format!("Not on {one} and {} more yet: older Pyrs", rest.len())),
    }
}

/// A choice in my status menu: its dot, its name and what it means. True when clicked.
fn status_choice(ui: &mut egui::Ui, p: Presence, chosen: bool, what: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    let bg = if resp.hovered() {
        theme::HOVER()
    } else if chosen {
        theme::ELEV2()
    } else {
        ui.visuals().window_fill
    };
    ui.painter().rect_filled(r, crate::theme::r(6), bg);
    status_dot(ui.painter(), pos2(r.left() + 16.0, r.center().y), p, bg);
    ui.painter().text(pos2(r.left() + 32.0, r.center().y - 8.0), egui::Align2::LEFT_CENTER, p.label(), theme::bold_font(13.5), theme::TEXT());
    ui.painter().text(pos2(r.left() + 32.0, r.center().y + 9.0), egui::Align2::LEFT_CENTER, what, theme::font(11.5), theme::MUTED());
    if chosen {
        ui.painter().text(pos2(r.right() - 12.0, r.center().y), egui::Align2::RIGHT_CENTER, "✓", theme::bold_font(14.0), theme::ONLINE());
    }
    resp.clicked()
}

/// Whether the call's server passes on what people draw on screen shares (0.16.22 servers).
pub(crate) fn draw_passed_on(st: &AppState, call: &pyr_engine::state::CallView) -> bool {
    st.server(&call.server_key).is_some_and(|s| s.has(pyr_proto::control::SCREEN_DRAW_FEATURE))
}

/// The share button's menu while I'm sharing (right-click it): my stream's sound, who may draw on
/// my screen (0.16.22), and the end of it (0.17.3).
pub(crate) fn share_menu(share: &egui::Response, st: &AppState, call: &pyr_engine::state::CallView, acts: &mut Vec<Act>) {
    if call.screen_on {
        share.context_menu(|ui| share_menu_items(ui, st, call, acts));
    }
}

/// "Stop sharing": in every menu that's about me, while I share my screen (0.17.3; Blue, of gorpnostic: "when he right clicks on himself, he cannot unshare his screen"). True when it was
/// chosen.
pub(crate) fn stop_sharing(ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) -> bool {
    let chosen = sharing(st) && crate::menu::item(ui, crate::icons::stop, "Stop sharing").clicked();
    if chosen {
        acts.push(Act::StopScreen);
        ui.close();
    }
    chosen
}

/// Whether my screen's shared from here.
pub(crate) fn sharing(st: &AppState) -> bool {
    st.call.as_ref().is_some_and(|c| c.screen_on)
}

/// What's in the share button's menu (my own share's picture has it too): what goes for the share, and last its end.
pub(crate) fn share_menu_items(ui: &mut egui::Ui, st: &AppState, call: &pyr_engine::state::CallView, acts: &mut Vec<Act>) {
    crate::menu::style(ui);
    share_options(ui, st, call, acts);
    if call.stream_audio_on || draw_passed_on(st, call) {
        ui.separator();
    }
    stop_sharing(ui, st, acts);
}

fn share_options(ui: &mut egui::Ui, st: &AppState, call: &pyr_engine::state::CallView, acts: &mut Vec<Act>) {
    if call.stream_audio_on && crate::menu::check_item(ui, crate::icons::speaker_off, call.stream_muted, "Mute my stream's sound", false).clicked() {
        acts.push(Act::StreamMuted(!call.stream_muted));
        ui.close();
    }
    if !draw_passed_on(st, call) {
        return;
    }
    // Those I let draw on it in this call: a click takes it back.
    let s = st.server(&call.server_key);
    let let_in: Vec<(pyr_proto::control::SessionId, String)> = s
        .and_then(|s| s.voice.get(&call.session).map(|p| (s, p)))
        .map(|(s, p)| p.tracks.iter().flat_map(|t| t.draw_by.iter()).filter_map(|w| s.voice.get(w).map(|v| (*w, s.member_name(&v.user_id)))).collect())
        .unwrap_or_default();
    if !let_in.is_empty() {
        crate::menu::header(ui, "Can draw on my screen");
        for (who, name) in let_in {
            if crate::menu::check(ui, true, &name, false).on_hover_text(format!("Click to stop {name} drawing (what they drew goes)")).clicked() {
                acts.push(Act::AnswerDraw { to: who, allow: false });
                ui.close();
            }
        }
        ui.separator();
    }
    if crate::menu::check_item(ui, crate::icons::pencil, st.settings.share_draw, "Let people ask to draw on my screen", false).on_hover_text("Each of them waits for your yes, and it lasts for this call.").clicked() {
        acts.push(Act::Settings(pyr_engine::config::Settings { share_draw: !st.settings.share_draw, ..st.settings.clone() }));
        ui.close();
    }
}

/// The program in front that keeps push to talk's key from Pyr, and since how long. (Development builds: `PYR_DEV_KEPT=Task Manager`, to see how that's said.)
pub(crate) fn key_kept(engine: &Engine) -> Option<(String, Duration)> {
    #[cfg(debug_assertions)]
    if let Some(name) = pyr_proto::env_var("DEV_KEPT").filter(|n| !n.is_empty()) {
        return Some((name, Duration::from_secs(9)));
    }
    engine.ptt_kept()
}

/// What's said where it said "Voice Connected", while a program keeps push to talk's key.
pub(crate) const TALK_KEPT: &str = "Talk key not heard";

/// And of the program: in a few words (its name first: that's what has to be seen, however narrow it is), and in full (0.17.2; see the engine's `win_keys::Keeper`).
pub(crate) fn talk_key_kept(name: &str) -> (String, String) {
    (
        format!("{name} is in front"),
        format!("{name} is in front, and it runs as administrator: Windows keeps your keys to it alone. In any other window push to talk works. (Started as administrator, Pyr hears it there too.)"),
    )
}

/// Where a click on a server's mark goes: the first channel that mentions me, else the first with something new in it.
fn first_news(s: &ServerView) -> Option<ChannelId> {
    let mentioned = s.channels.iter().find(|c| s.mentions.get(&c.id).is_some_and(|n| *n > 0));
    mentioned.or_else(|| s.channels.iter().find(|c| s.unread.contains(&c.id))).map(|c| c.id)
}

/// A square icon button that paints its icon with `draw`. Returns the response.
pub fn icon_button(
    ui: &mut egui::Ui,
    size: f32,
    tooltip: &str,
    active: bool,
    draw: impl FnOnce(&egui::Painter, Rect, Color32),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let bg = if active {
        theme::lit()
    } else if resp.hovered() {
        theme::ELEV()
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, crate::theme::r(6), bg);
    let color = if active { theme::EMBER2() } else if resp.hovered() { theme::TEXT() } else { theme::MUTED() };
    draw(ui.painter(), rect.shrink(size * 0.2), color);
    crate::tips::on(resp, tooltip)
}

pub fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// A member's name color: their highest colored role's, else by owner/admin.
pub fn name_color(s: &ServerView, uid: &str, role: Role) -> Color32 {
    s.name_color(uid).map(rgb).unwrap_or_else(|| role_color(role))
}

pub fn role_color(role: Role) -> Color32 {
    match role {
        Role::Owner => theme::OWNER(),
        Role::Admin => theme::ADMIN(),
        Role::Member => theme::TEXT(),
    }
}

pub fn short_status(s: &ConnStatus) -> Option<(String, bool)> {
    match s {
        ConnStatus::Connected => None,
        ConnStatus::Connecting => Some(("Connecting…".into(), false)),
        ConnStatus::Reconnecting { attempt, error } => Some((format!("Reconnecting (try {attempt}): {error}"), false)),
        ConnStatus::Failed(e) => Some((e.clone(), true)),
    }
}

impl PyrApp {
    fn frame_ui(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        self.watch_when_joined(st, acts);
        self.ui.board.rest(ctx.cumulative_pass_nr());
        // Streamer mode: the saved choice, or a change to save.
        if let Some(on) = self.ui.streamer_set.take() {
            acts.push(Act::StreamerMode(on));
            self.ui.streamer_mode = on;
        } else {
            self.ui.streamer_mode = st.settings.streamer_mode;
        }
        self.ui.stream_room = st.settings.stream_room.clone();
        self.ui.stream_stage = st.settings.stream_stage;
        if !self.streamer_mode() {
            // (A stream's session at the casino starts again with the next one.)
            self.poker.casino.session_start = None;
        }
        // Minimized (or hidden in the tray): nothing to draw. The frames still run (and on
        // Windows can't be shown), and drawing a casino game or a stream in them for nobody is
        // how bug report 35's 10 to 17 GB piled up (see `surface_error` in main).
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        #[cfg(windows)]
        let minimized = minimized || crate::tray::window_hidden();
        self.tube_hear(ctx, st, acts);
        self.tube_watched(!minimized);
        if minimized {
            return;
        }
        // (0.16.28) The window's on its way from slim to full, or back: no pages in one that isn't theirs.
        if self.compact_settling(ctx) {
            return;
        }
        let began = std::time::Instant::now();
        self.noise_shows = false;
        self.ui.reads = None;
        self.pages(ctx, st, acts);
        // (Everything that's open has had the key by now.)
        if let Some(key) = self.ui.esc.of(ctx, &mut self.ui.focus) {
            if key.track == crate::whiteboard::TRACK {
                self.close_board();
            } else {
                acts.push(Act::Watch { session: key.session, track: key.track, on: false });
            }
        }
        // (Whichever page it was. Each was to say for itself that there's no conversation on it, and the Library, the Studio, every game that's played in Pyr and all that
        // fills the screen never did: what came to the one that had been open before went as read, without a sound or a mark. Blue, Dec 26: "when someone gets a message it
        // doesn't always give a notification in Pyr".)
        match self.ui.reads {
            Some(older) => self.engine.set_reading_older(older),
            None if self.ui.active_view.is_some() => acts.push(Act::ClearActive),
            None => {}
        }
        self.compact_light(ctx);
        self.was_moving |= self.move_noise();
        // (Whichever page it was: a film that isn't on it waits. Till 0.16.26 went out, one played on unseen
        // with Friends, another conversation of Home's or Apps open.)
        self.films_after(ctx);
        self.songs_after(st, began);
    }

    /// The page that's open, and what goes over it.
    fn pages(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        self.ui.wide = ctx.content_rect().width() >= 1220.0;
        if self.casino_fullscreen_ui(ctx, st, acts) {
            self.tube_corner(ctx, st, acts, true);
            self.dialogs(ctx, st, acts);
            self.toasts(ctx, st, acts);
            return;
        }
        if self.fullscreen_ui(ctx, st, acts) {
            self.tube_corner(ctx, st, acts, true);
            self.toasts(ctx, st, acts);
            return;
        }
        if self.film_full_ui(ctx, st, acts) || self.tube_full_ui(ctx) {
            self.incoming_call_card(ctx, st, acts);
            self.toasts(ctx, st, acts);
            return;
        }
        self.trying_banner(ctx, st, acts);
        // Pick a server if none selected.
        if self.ui.server.as_ref().map(|k| st.server(k).is_none()).unwrap_or(true) {
            self.ui.server = st.servers.first().map(|s| s.key.clone());
        }
        // Settings → My Account starts from your name each time it opens.
        if !matches!(self.ui.dialog, Some(Dialog::Settings { .. })) {
            self.ui.name_draft = None;
        }
        // (0.16.28) Compact mode: the slim window has pages of its own.
        if self.compact.on() {
            self.compact_ui(ctx, st, acts);
            return;
        }

        egui::SidePanel::left("rail")
            .exact_width(72.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::panel(theme::RAIL(), false)))
            .show(ctx, |ui| {
                self.rail(ui, st, acts);
            });

        if self.ui.plugins_open {
            match self.plugins.program_page.clone() {
                Some(id) => match id.strip_prefix(crate::plugins::MADE) {
                    Some(id) => self.made_page(ctx, st, id),
                    // (Opened from its card: the page that's on goes under it, and nothing's clicked there any more.)
                    None if self.scene_leaves(&id) => {
                        let whole = ctx.available_rect();
                        self.plugins_page(ctx, st, &mut Vec::new());
                        self.scene_over(ctx, &id, whole);
                    }
                    None => self.program_page(ctx, &id),
                },
                None => self.plugins_page(ctx, st, acts),
            }
            self.tube_corner(ctx, st, acts, false);
            self.soundboard_popup(ctx, st, acts);
            self.addon_panels(ctx, st);
            self.plugins_at_work(ctx, st);
            self.dialogs(ctx, st, acts);
            self.viewer(ctx, st, acts);
            self.incoming_call_card(ctx, st, acts);
            self.invite_cards(ctx, st, acts);
            self.noise_card(ctx, st, acts);
            self.handshake_cards(ctx, st, acts);
            self.toasts(ctx, st, acts);
            return;
        }
        if self.ui.home {
            self.home_ui(ctx, st, acts);
            self.tube_corner(ctx, st, acts, false);
            self.soundboard_popup(ctx, st, acts);
            self.addon_panels(ctx, st);
            self.plugins_at_work(ctx, st);
            self.dialogs(ctx, st, acts);
            self.viewer(ctx, st, acts);
            self.avatar_editor(ctx, acts);
            self.drop_files(ctx, st, acts);
            self.incoming_call_card(ctx, st, acts);
            self.invite_cards(ctx, st, acts);
            self.noise_card(ctx, st, acts);
            self.handshake_cards(ctx, st, acts);
            self.toasts(ctx, st, acts);
            return;
        }
        let selected = self.ui.server.clone().and_then(|k| st.server(&k).cloned());
        match selected {
            Some(server) => {
                egui::SidePanel::left("channels")
                    .exact_width(240.0)
                    .resizable(false)
                    .show_separator_line(false)
                    .frame(egui::Frame::new().fill(theme::panel(theme::SIDE(), false)))
                    .show(ctx, |ui| self.channel_sidebar(ui, st, &server, acts));
                let in_call_here = st.call.as_ref().map(|c| c.server_key == server.key).unwrap_or(false);
                if self.poker.open.is_some() && self.poker.open.as_deref() != Some(server.key.as_str()) {
                    self.close_poker();
                }
                // The Bonfire lit on this server: the show, over everything.
                self.bonfire_show(ctx, &server);
                if self.poker.open.is_some() && !(self.ui.call_view && in_call_here) {
                    if self.ui.active_view.is_some() {
                        acts.push(Act::ClearActive);
                    }
                    egui::CentralPanel::default()
                        .frame(egui::Frame::new().fill(theme::panel(theme::MAIN(), true)))
                        .show(ctx, |ui| self.casino_page(ui, st, &server, acts));
                } else if self.ui.call_view && in_call_here {
                    let call = st.call.as_ref().expect("checked");
                    if self.ui.call_chat_open {
                        egui::SidePanel::right("call-chat")
                            .exact_width(340.0)
                            .resizable(false)
                            .show_separator_line(false)
                            .frame(egui::Frame::new().fill(theme::panel(theme::MAIN(), true)))
                            .show(ctx, |ui| self.chat_view(ui, st, &server, call.channel_id, crate::chat::Where::Call, acts));
                    } else if self.ui.active_view.is_some() {
                        // No chat on screen: what comes in meanwhile is unread, wherever it is.
                        acts.push(Act::ClearActive);
                    }
                    egui::CentralPanel::default()
                        .frame(egui::Frame::new().fill(theme::STAGE()))
                        .show(ctx, |ui| self.stage(ui, ctx, st, &server, acts));
                } else {
                    let channel = self.current_channel(&server);
                    if self.ui.members_open {
                        egui::SidePanel::right("members")
                            .exact_width(240.0)
                            .resizable(false)
                            .show_separator_line(false)
                            .frame(egui::Frame::new().fill(theme::panel(theme::SIDE(), false)))
                            .show(ctx, |ui| self.member_list(ui, st, &server, channel, acts));
                    }
                    self.plugin_column(ctx, st);
                    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::panel(theme::MAIN(), true))).show(ctx, |ui| {
                        match channel {
                            Some(c) => self.chat_view(ui, st, &server, c, crate::chat::Where::Page, acts),
                            None => {
                                if self.ui.active_view.is_some() {
                                    acts.push(Act::ClearActive);
                                }
                                ui.centered_and_justified(|ui| {
                                    let msg = short_status(&server.status).map(|s| s.0).unwrap_or_else(|| "No channels yet.".into());
                                    ui.label(RichText::new(msg).color(theme::MUTED()));
                                });
                            }
                        }
                    });
                }
            }
            None => {
                if self.ui.active_view.is_some() {
                    acts.push(Act::ClearActive);
                }
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(theme::panel(theme::MAIN(), true)))
                    .show(ctx, |ui| self.welcome(ui, st, acts));
            }
        }

        self.tube_corner(ctx, st, acts, false);
        self.soundboard_popup(ctx, st, acts);
        #[cfg(feature = "shots")]
        crate::shots::parts(ctx);
        self.profile_card(ctx, st, acts);
        self.server_menu(ctx, st, acts);
        self.addon_panels(ctx, st);
        self.plugins_at_work(ctx, st);
        self.dialogs(ctx, st, acts);
        self.viewer(ctx, st, acts);
        self.avatar_editor(ctx, acts);
        self.drop_files(ctx, st, acts);
        self.incoming_call_card(ctx, st, acts);
        self.invite_cards(ctx, st, acts);
        self.noise_card(ctx, st, acts);
        self.handshake_cards(ctx, st, acts);
        self.toasts(ctx, st, acts);
    }

    /// After "Join and Watch": once we're in their channel, watch their stream (given up after
    /// a while, or if they stop sharing first).
    fn watch_when_joined(&mut self, st: &AppState, acts: &mut Vec<Act>) {
        let Some((key, channel, session, asked)) = self.ui.watch_after_join.clone() else { return };
        let sharing = st.server(&key).is_some_and(|s| {
            s.voice.values().any(|p| p.session == session && p.channel_id == channel && p.tracks.iter().any(|t| t.id == track::SCREEN))
        });
        let joined = st.call.as_ref().is_some_and(|c| c.server_key == key && c.channel_id == channel);
        if joined && sharing {
            acts.push(Act::Watch { session, track: track::SCREEN, on: true });
            // (0.18.1) In the big spot at once: by the act alone it's there a picture later, after one of everybody side by side.
            self.ui.focus = Some(VideoKey { session, track: track::SCREEN });
            self.show_call(st, &key, channel);
            self.ui.watch_after_join = None;
        } else if !sharing || asked.elapsed() > Duration::from_secs(20) {
            self.ui.watch_after_join = None;
        }
    }

    /// Someone's profile (from clicking their name in a voice channel), like Discord's: their
    /// picture, name, roles, when they joined and how you know them, and buttons to watch their
    /// stream (when they're sharing their screen) and to message them. (Right-clicking the name
    /// has the other options.)
    pub(crate) fn profile_card(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        use pyr_proto::control::RelationKind;
        let Some((key, uid, row)) = self.ui.profile_card.clone() else { return };
        // (The vouches of the people I made sure of may have grown since they were fetched.)
        if self.ui.vouches_for.as_ref() != Some(&(key.clone(), uid.clone())) {
            self.ui.vouches_for = Some((key.clone(), uid.clone()));
            acts.push(Act::RefreshVouches(key.clone()));
        }
        // Beside what it opened from (a name), or under it when there's no room beside it (a
        // button at the right of a header).
        const CARD_W: f32 = 292.0;
        let screen = ctx.content_rect();
        let at = if let Some((_, p)) = self.ui.profile_card_at.filter(|(tile, _)| *tile == row) {
            // (0.16.21) From a big tile in a call: by the click, on whichever side has room.
            if p.x + 12.0 + CARD_W <= screen.right() - 8.0 { pos2(p.x + 12.0, p.y - 12.0) } else { pos2(p.x - 12.0 - CARD_W, p.y - 12.0) }
        } else if row.right() + 10.0 + CARD_W <= screen.right() - 8.0 {
            pos2(row.right() + 10.0, row.top())
        } else {
            pos2((row.right() - CARD_W).max(screen.left() + 8.0), row.bottom() + 6.0)
        };
        let Some(s) = st.server(&key) else {
            self.ui.profile_card = None;
            return;
        };
        let mut chose = false;
        let area = egui::Area::new(egui::Id::new("profile-card")).order(egui::Order::Foreground).fixed_pos(at).constrain_to(screen.shrink(if self.compact.on() { 6.0 } else { 0.0 })).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).fill(theme::SIDE()).inner_margin(16).corner_radius(10).show(ui, |ui| {
                ui.set_width(260.0);
                let member = s.members.get(&uid);
                let name = s.member_name(&uid);
                let role = member.map(|m| m.role).unwrap_or(Role::Member);
                let presence = if uid == st.my_uid { Presence::mine(st) } else { member.map(Presence::of).unwrap_or(Presence::Offline) };
                // What they say is going on, as a thought by their picture (0.16.25); on mine, an offer to
                // say something, and a click sets it.
                let says = crate::custom_status::on_card(ui, st, &uid, member);
                let c = says.at + vec2(36.0, 36.0);
                // (Their profile's open: a moving picture moves.)
                let face = self.face_moving(ui.ctx(), s, &uid, true);
                avatar(ui.painter(), c, 34.0, &uid, &name, false, theme::SIDE(), face);
                status_dot(ui.painter(), c + vec2(25.0, 25.0), presence, theme::SIDE());
                if says.clicked {
                    self.open_custom_status(st);
                    chose = true;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&name).font(theme::bold_font(19.0)).color(name_color(s, &uid, role)));
                    if role == Role::Owner {
                        // (The member list's crown, as much bigger as 0.13.0's was here: 16 to 14.)
                        let k = 16.0 / 14.0;
                        let (cr, _) = ui.allocate_exact_size(vec2(19.5 * k, 16.0), Sense::hover());
                        icons::crown_jewelled(ui.painter(), cr.left() + 9.75 * k, cr.center().y - 6.4 * k, k);
                    }
                    if s.is_bot(&uid) {
                        bot_tag(ui);
                    }
                    crate::trust::badge(ui, st, &uid, &name, 17.0);
                });
                let how = match st.relation(&uid) {
                    _ if uid == st.my_uid => Some("This is you"),
                    Some(RelationKind::Friend) => Some("Friend"),
                    Some(RelationKind::Incoming) => Some("Sent you a friend request"),
                    Some(RelationKind::Outgoing) => Some("Friend request sent"),
                    Some(RelationKind::Blocked) => Some("Blocked"),
                    None => None,
                };
                if let Some(how) = how {
                    ui.label(RichText::new(how).size(12.5).color(theme::MUTED()));
                }
                if presence == Presence::Idle {
                    ui.label(RichText::new("Idle").size(12.5).color(IDLE)).on_hover_text("Away from the keyboard for a while (or they said so)");
                }
                if presence == Presence::Dnd {
                    ui.label(RichText::new("Do Not Disturb").size(12.5).color(DND)).on_hover_text("They don't hear message sounds, and calls don't ring for them");
                }
                if presence == Presence::Invisible {
                    ui.label(RichText::new("Invisible").size(12.5).color(theme::MUTED())).on_hover_text("Everyone else sees you as offline");
                }
                ui.add_space(8.0);
                ui.separator();
                let roles = s.roles_of(&uid);
                if !roles.is_empty() {
                    ui.label(RichText::new("ROLES").font(theme::bold_font(11.0)).color(theme::DIM()));
                    ui.horizontal_wrapped(|ui| {
                        for r in roles {
                            let col = if r.color != 0 { rgb(r.color) } else { theme::TEXT() };
                            egui::Frame::new().fill(theme::ELEV()).corner_radius(4).inner_margin(egui::Margin::symmetric(6, 2)).show(ui, |ui| {
                                ui.label(RichText::new(&r.name).size(12.0).color(col));
                            });
                        }
                    });
                    ui.add_space(6.0);
                }
                if let Some(joined) = member.map(|m| m.joined_at).filter(|t| *t > 0) {
                    ui.label(RichText::new("MEMBER SINCE").font(theme::bold_font(11.0)).color(theme::DIM()));
                    ui.label(RichText::new(crate::chat::member_since(joined)).size(13.0).color(theme::TEXT()));
                    ui.add_space(6.0);
                }
                chose |= self.trust_section(ui, st, s, &uid, acts);
                ui.add_space(4.0);
                ui.label(RichText::new(format!("Safety code {}", pyr_proto::crypto::safety_code(&uid))).font(theme::mono(10.5)).color(theme::DIM()))
                    .on_hover_text("The same code shows on their welcome screen: another way to check, digit by digit.");
                // Sharing their screen: watch it from here, like Discord's Watch Stream. From
                // another voice channel (or none), it joins theirs first.
                let live = s
                    .voice
                    .values()
                    .find(|p| p.user_id == uid && p.tracks.iter().any(|t| t.id == track::SCREEN))
                    .map(|p| (p.channel_id, p.session))
                    .filter(|_| uid != st.my_uid && s.status.is_connected());
                if let Some((channel, session)) = live {
                    let here = st.call.as_ref().is_some_and(|c| c.server_key == s.key && c.channel_id == channel);
                    ui.add_space(10.0);
                    let b = ui.add(theme::primary_button(if here { "Watch Stream" } else { "Join and Watch" }).min_size(vec2(ui.available_width(), 32.0)));
                    let where_ = s.channels.iter().find(|c| c.id == channel).map(|c| c.name.clone()).unwrap_or_default();
                    let b = if here { b } else { b.on_hover_text(format!("Joins {where_} and watches {name}'s stream")) };
                    if b.clicked() {
                        self.open_share(st, s, channel, session, acts);
                        chose = true;
                    }
                }
                if uid == st.my_uid {
                    ui.add_space(10.0);
                    if crate::custom_status::icon_primary(ui, "Edit Profile", icons::pencil).clicked() {
                        self.ui.dialog = Some(Dialog::Settings { tab: 0 });
                        chose = true;
                    }
                }
                let can_dm = uid != st.my_uid && s.has(pyr_proto::control::DMS_FEATURE) && s.status.is_connected() && !s.is_bot(&uid);
                if can_dm {
                    ui.add_space(if live.is_some() { 6.0 } else { 10.0 });
                    if ui.add(theme::primary_button(&format!("Message {name}")).min_size(vec2(ui.available_width(), 32.0))).clicked() {
                        acts.push(Act::OpenDm { key: s.key.clone(), uid: uid.clone() });
                        chose = true;
                    }
                }
            });
        });
        // A click elsewhere closes it; one on the name itself is left to toggle it (a quick click
        // can press and release within one frame).
        let pressed_at = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None });
        let clicked_outside = pressed_at.is_some_and(|p| !area.response.rect.contains(p) && !row.contains(p));
        if chose || clicked_outside || crate::esc::pressed(ctx) {
            self.ui.profile_card = None;
        }
    }

    /// Someone's picture or name, clickable: their profile opens beside it (and closes again),
    /// like Discord's. (0.18.1: and two clicks open the screen they're sharing.)
    pub(crate) fn profile_toggle(&mut self, resp: &egui::Response, st: &AppState, s: &ServerView, uid: &str, acts: &mut Vec<Act>) {
        if resp.hovered() {
            resp.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let open = self.ui.profile_card.as_ref().is_some_and(|(k, u, r)| *k == s.key && u == uid && *r == resp.rect);
        if self.one_click(resp, st, s, uid, open, acts) {
            self.ui.profile_card = if open { None } else { Some((s.key.clone(), uid.to_string(), resp.rect)) };
        }
    }

    /// What you can do with someone, in the menu from right-clicking their name: message them,
    /// set how loud they are for you, friend or block them, copy their safety code, and for
    /// moderators, kick them. True when something was chosen (moving the volume slider isn't).
    pub(crate) fn person_options(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, uid: &str, acts: &mut Vec<Act>) -> bool {
        let me = uid == st.my_uid;
        let name = s.member_name(uid);
        let mut chose = false;
        if me && sharing(st) {
            chose |= stop_sharing(ui, st, acts);
            ui.separator();
        }
        let can_dm = !me && s.has(pyr_proto::control::DMS_FEATURE) && s.status.is_connected() && !s.is_bot(uid);
        if can_dm && crate::menu::item(ui, crate::icons::chat, "Message").clicked() {
            acts.push(Act::OpenDm { key: s.key.clone(), uid: uid.to_string() });
            chose = true;
        }
        chose |= crate::calls::call_item(ui, st, uid, Some(&s.key), acts);
        // Invite them to the voice channel I'm in (they get a card with Join), under Call, as
        // 0.13.28 has it.
        if let Some((cid, cname)) = Self::my_voice_channel(st, s).filter(|_| !me && !s.is_bot(uid) && s.has(pyr_proto::control::VOICE_INVITE_FEATURE)) {
            let there = s.voice_in(cid).iter().any(|p| p.user_id == uid);
            if !there && s.status.is_connected() && crate::menu::item(ui, crate::icons::speaker, format!("Invite to 🔊 {cname}")).clicked() {
                acts.push(Act::InviteToVoice { key: s.key.clone(), uid: uid.to_string() });
                chose = true;
            }
        }
        chose |= self.make_sure_menu(ui, st, s, uid, acts);
        // A Game Master's gift of chips.
        chose |= self.give_chips_item(ui, s, uid);
        if !me {
            ui.separator();
            volume_items(ui, st, s, uid, acts);
            chose |= self.ringtone_menu(ui, st, uid, acts);
            // In my call: their soundboard sounds can be muted, for me.
            let in_my_call = st.call.as_ref().is_some_and(|c| c.server_key == s.key && s.voice_in(c.channel_id).iter().any(|p| p.user_id == uid));
            if in_my_call {
                let muted = st.settings.soundboard_muted.iter().any(|u| u == uid);
                if crate::menu::check_item(ui, crate::icons::soundboard, muted, "Mute their soundboard", false).clicked() {
                    acts.push(Act::MuteSoundboard { uid: uid.to_string(), muted: !muted });
                    chose = true;
                }
            }
            ui.separator();
            let n = acts.len();
            person_menu(ui, st, uid, acts);
            chose |= acts.len() > n;
        }
        // A moderator's Server Mute and Server Deafen, in a group of their own.
        let (can_mute, can_deafen) = moderate(st, s, uid);
        if (can_mute || can_deafen) && s.voice.values().any(|p| p.user_id == uid) {
            if !me {
                ui.separator();
            }
            server_voice_items(ui, st, s, uid, acts);
            ui.separator();
        }
        // Move members: to another of the server's voice channels (Discord's Move To; dragging
        // them in the channel list does the same).
        let now_in = s.voice.values().find(|p| p.user_id == uid && !s.is_private(p.channel_id)).map(|p| p.channel_id);
        if let Some(now) = now_in.filter(|_| !me && s.can(perm::MOVE_MEMBERS) && s.has(pyr_proto::control::MOVE_FEATURE)) {
            let others: Vec<(ChannelId, String)> = s.channels.iter().filter(|c| c.kind == ChannelKind::Voice && c.id != now).map(|c| (c.id, c.name.clone())).collect();
            if !others.is_empty() {
                crate::menu::sub(ui, crate::icons::speaker, "Move to", |ui| {
                    crate::menu::style(ui);
                    for (id, name) in others {
                        if crate::menu::item(ui, crate::icons::speaker, name).clicked() {
                            acts.push(Act::MoveMember { key: s.key.clone(), uid: uid.to_string(), channel: id });
                            chose = true;
                            ui.close();
                        }
                    }
                });
                ui.separator();
            }
        }
        if crate::menu::item(ui, crate::icons::safety, "Copy safety code").clicked() {
            acts.push(Act::Copy(pyr_proto::crypto::safety_code(uid)));
            chose = true;
        }
        if !me && s.can(perm::KICK) && s.rank(uid) < s.rank(&st.my_uid) {
            ui.separator();
            if crate::menu::danger_item(ui, crate::icons::remove_person, format!("Kick {name}")).clicked() {
                acts.push(Act::Kick { key: s.key.clone(), uid: uid.to_string(), ban: false });
                chose = true;
            }
        }
        chose
    }

    /// The voice channel of this server I'm in (not a direct message's call), with its name.
    pub(crate) fn my_voice_channel(st: &AppState, s: &ServerView) -> Option<(ChannelId, String)> {
        let c = st.call.as_ref().filter(|c| c.server_key == s.key)?;
        s.channels.iter().find(|ch| ch.id == c.channel_id && ch.kind == ChannelKind::Voice).map(|ch| (ch.id, ch.name.clone()))
    }

    /// Whether a moderator muted or deafened me in my call (`VoiceParticipant::server_mute`,
    /// `server_deaf`).
    pub(crate) fn moderated_me(st: &AppState) -> (bool, bool) {
        st.call
            .as_ref()
            .and_then(|c| st.server(&c.server_key).and_then(|s| s.voice.get(&c.session)))
            .map(|p| (p.server_mute, p.server_deaf))
            .unwrap_or_default()
    }

    /// Why nobody here hears me, whatever I do with my microphone (None: that's up to me), and its
    /// colour: a moderator server muted me (red), or I'm in the AFK channel, where nobody's heard
    /// (0.16.23, `VoiceParticipant::afk`: grey, as nothing's wrong).
    pub(crate) fn unheard(st: &AppState) -> Option<(&'static str, Color32)> {
        if st.in_afk_channel() {
            return Some((pyr_engine::AFK_QUIET, theme::DIM()));
        }
        Self::moderated_me(st).0.then(|| (SERVER_MUTED, theme::LIVE()))
    }

    /// And why I hear nobody, whatever I do with my headphones: a moderator server deafened me, or
    /// I'm in an AFK channel that deafens everyone (0.16.24, `VoiceParticipant::afk_deaf`).
    pub(crate) fn unhearing(st: &AppState) -> Option<(&'static str, Color32)> {
        if st.deafened_in_afk() {
            return Some((pyr_engine::AFK_DEAF, theme::DIM()));
        }
        Self::moderated_me(st).1.then(|| (SERVER_DEAFENED, theme::LIVE()))
    }

    /// Images dragged onto the window go to the open channel's composer.
    pub(crate) fn drop_files(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        // (A whiteboard that's open takes them; and so does somebody who's being made for a casino.)
        if self.ui.board.takes_drops(ctx) || crate::poker::own::takes_drops(ctx) {
            return;
        }
        let key = if self.ui.home { self.ui.dm.as_ref().map(|d| d.0.clone()) } else { self.ui.server.clone() };
        let Some(server) = key.and_then(|k| st.server(&k).cloned()) else { return };
        if !server.has(pyr_proto::control::FILES_FEATURE) {
            return;
        }
        let channel = if self.ui.home {
            self.ui.dm.as_ref().map(|d| d.1)
        } else if self.ui.call_view {
            st.call.as_ref().filter(|c| c.server_key == server.key && self.ui.call_chat_open).map(|c| c.channel_id)
        } else {
            self.current_channel(&server)
        };
        let Some(channel) = channel else { return };
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering {
            let screen = ctx.content_rect();
            egui::Area::new(egui::Id::new("drop-overlay")).order(egui::Order::Foreground).fixed_pos(screen.min).interactable(false).show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_black_alpha(160));
                let name = server
                    .channel(channel)
                    .map(|c| format!("#{}", c.name))
                    .or_else(|| server.dm(channel).map(|d| format!("your chat with {}", server.member_name(&d.with))))
                    .or_else(|| server.group(channel).map(|g| server.group_name(g, &st.my_uid)))
                    .unwrap_or_default();
                let b = Rect::from_center_size(r.center(), vec2(420f32.min(r.width() - 24.0), 120.0));
                ui.painter().rect_filled(b, crate::theme::r(14), theme::EMBER());
                let what = if crate::chat::files_go_here(&server, channel) { "Drop files to send" } else { "Drop images to send" };
                ui.painter().text(b.center() - vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, what, theme::bold_font(20.0), theme::on_ember());
                ui.painter().text(b.center() + vec2(0.0, 18.0), egui::Align2::CENTER_CENTER, format!("in {name}"), theme::font(14.0), theme::mix(theme::on_ember(), theme::EMBER(), 0.15));
            });
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        let draft = (server.key.clone(), channel);
        let any_file = crate::chat::files_go_here(&server, channel);
        for f in dropped {
            if let (true, Some(path)) = (any_file, &f.path) {
                self.send_any_file(&server.key, channel, path.clone(), crate::images::upload_limit(&server), ctx, acts);
                continue;
            }
            let item = match (&f.bytes, &f.path) {
                (Some(b), _) => Some((f.name.clone(), b.to_vec())),
                (None, Some(p)) => crate::images::read_files(std::slice::from_ref(p)).into_iter().next(),
                _ => None,
            };
            if let Some((name, bytes)) = item {
                crate::chat::add_attachment(&mut self.ui.attach, &draft, name, bytes, crate::images::upload_limit(&server), ctx, acts);
            }
        }
    }

    /// A file to send in a direct message or group: a picture that fits goes with the message
    /// (like one picked as a picture); anything else goes as a file, on its own.
    pub(crate) fn send_any_file(&mut self, key: &str, channel: ChannelId, path: std::path::PathBuf, limit: u64, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if crate::images::goes_as_picture(&name, size, limit) {
            if let Ok(bytes) = std::fs::read(&path) {
                if pyr_proto::control::sniff_image(&bytes).is_some() {
                    crate::chat::add_attachment(&mut self.ui.attach, &(key.to_string(), channel), name, bytes, limit, ctx, acts);
                    return;
                }
            }
        }
        acts.push(Act::SendDmFile { key: key.to_string(), channel, path });
    }

    pub(crate) fn current_channel(&mut self, server: &ServerView) -> Option<ChannelId> {
        let sel = self.ui.channel.get(&server.key).copied();
        if let Some(c) = sel {
            if server.channel(c).is_some() {
                return Some(c);
            }
        }
        let first = server.channels.iter().find(|c| c.kind == ChannelKind::Text).or(server.channels.first())?.id;
        self.ui.channel.insert(server.key.clone(), first);
        Some(first)
    }

    // ------------------------------------------------------------ server rail

    fn rail(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            // Home: friends and direct messages.
            let (r, resp) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
            let home = self.ui.home;
            let fill = if home { Color32::from_rgb(0x4a, 0x30, 0x22) } else if resp.hovered() { theme::ELEV2() } else { Color32::from_rgb(0x24, 0x1d, 0x19) };
            ui.painter().rect_filled(r, crate::theme::r(if home || resp.hovered() { 16 } else { 24 }), fill);
            icons::flame(ui.painter(), r.shrink(10.0));
            if home || resp.hovered() {
                let pill = Rect::from_center_size(pos2(ui.max_rect().left() + 2.0, r.center().y), vec2(4.0, if home { 40.0 } else { 20.0 }));
                ui.painter().rect_filled(pill, crate::theme::r(2), theme::TEXT());
            }
            // (Direct messages and groups count here, not on their server's icon.)
            let dm_count = crate::compact::waiting_count(st);
            if dm_count > 0 {
                crate::trail::corner(ui.painter(), r, For::Me, dm_count, theme::RAIL());
            }
            if resp.on_hover_text("Direct messages").clicked() {
                self.ui.home = true;
                self.ui.plugins_open = false;
            }
            // Unread direct messages and groups under it, by who sent them (like Discord): their
            // picture with how many, wherever you are. Click to read.
            for (s, id, with, n) in crate::compact::waiting(st).into_iter().take(5) {
                ui.add_space(8.0);
                let (r, resp) = crate::menu::own(ui, ("waiting", &s.key, id), |ui| ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click()));
                let name = match (&with, s.group(id)) {
                    (Some(w), _) => {
                        let name = s.member_name(w);
                        let face = self.face(ui.ctx(), s, w);
                        avatar(ui.painter(), r.center(), 24.0, w, &name, false, theme::RAIL(), face);
                        name
                    }
                    (None, Some(g)) => {
                        let p = ui.painter().clone();
                        crate::calls::group_picture(self, &p, ui.ctx(), s, g, &st.my_uid, r.center(), 24.0, theme::RAIL());
                        s.group_name(g, &st.my_uid)
                    }
                    (None, None) => continue,
                };
                let pill = Rect::from_center_size(pos2(ui.max_rect().left() + 2.0, r.center().y), vec2(4.0, if resp.hovered() { 20.0 } else { 10.0 }));
                ui.painter().rect_filled(pill, crate::theme::r(2), if resp.hovered() { theme::TEXT() } else { For::Me.color() });
                crate::trail::corner(ui.painter(), r, For::Me, n, theme::RAIL());
                let tip = format!("{name}: {n} unread message{}", if n == 1 { "" } else { "s" });
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                    self.ui.home = true;

                    self.ui.plugins_open = false;
                    self.ui.dm = Some((s.key.clone(), id));
                }
            }
            ui.add_space(6.0);
            let (sep, _) = ui.allocate_exact_size(vec2(32.0, 2.0), Sense::hover());
            ui.painter().rect_filled(sep, crate::theme::r(1), theme::LINE());
            ui.add_space(6.0);
            for s in &st.servers {
                let selected = !self.ui.home && !self.ui.plugins_open && self.ui.server.as_deref() == Some(s.key.as_str());
                let (rect, resp) = crate::menu::own(ui, ("server", &s.key), |ui| ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click()));
                let hovered = resp.hovered();
                let radius = if selected || hovered { 16 } else { 24 };
                let fill = if selected {
                    theme::EMBER()
                } else if hovered {
                    theme::ELEV2()
                } else {
                    theme::ELEV()
                };
                // (A moving icon moves while it's pointed at, like Discord's.)
                let icon = self.server_icon_moving(ui.ctx(), s, hovered);
                // A server's own icon is drawn as it is (see-through parts stay see-through, like
                // Discord); the colored tile is only behind initials. The pill on the left shows
                // which server is open.
                if icon.is_none() {
                    ui.painter().rect_filled(rect, crate::theme::r(radius), fill);
                }
                if let Some(t) = icon {
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    ui.painter().add(egui::epaint::RectShape::filled(rect, crate::theme::r(radius), Color32::WHITE).with_texture(t, uv));
                }
                let initials: String = s
                    .name
                    .split_whitespace()
                    .filter_map(|w| w.chars().next())
                    .take(2)
                    .collect::<String>()
                    .to_uppercase();
                let tc = if selected { theme::on_ember() } else { theme::TEXT() };
                if icon.is_none() {
                    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initials, theme::bold_font(15.0), tc);
                }
                // pill indicator
                // Direct messages and groups count on the home button, not the server's.
                let news = crate::trail::whole(s);
                let pill_h = if selected { 40.0 } else if hovered { 20.0 } else if news.is_some() { 10.0 } else { 0.0 };
                if pill_h > 0.0 {
                    let pill = Rect::from_center_size(pos2(ui.max_rect().left() + 2.0, rect.center().y), vec2(4.0, pill_h));
                    ui.painter().rect_filled(pill, crate::theme::r(2), news.filter(|_| !selected && !hovered).map_or(theme::TEXT(), |(whose, _)| whose.color()));
                }
                let sign = news.map(|(whose, n)| crate::trail::corner(ui.painter(), rect, whose, n, theme::RAIL()));
                if !s.status.is_connected() {
                    let c = rect.right_top() + vec2(-6.0, 6.0);
                    let col = if matches!(s.status, ConnStatus::Failed(_)) { theme::LIVE() } else { theme::DIM() };
                    ui.painter().circle_filled(c, 6.0, theme::RAIL());
                    ui.painter().circle_filled(c, 4.0, col);
                } else if st.call.as_ref().is_some_and(|c| c.server_key == s.key && s.channel(c.channel_id).is_some()) {
                    // I'm in a voice channel here: the green speaker, where Discord has it
                    // (who else is talking shows on the card when it's pointed at).
                    crate::server_card::voice_badge(ui.painter(), rect, true);
                }
                // (Right on the sign: to what it's of.)
                let to = resp.interact_pointer_pos().filter(|at| resp.clicked() && sign.is_some_and(|r| r.expand(3.0).contains(*at))).and_then(|_| first_news(s));
                if let Some(c) = to {
                    self.go_to_news(st, &s.key, c);
                } else if resp.clicked() {
                    self.ui.home = false;

                    self.ui.plugins_open = false;
                    self.ui.server = Some(s.key.clone());
                    self.ui.call_view = st.call.as_ref().map(|c| c.server_key == s.key).unwrap_or(false) && self.ui.call_view;
                }
                let name = s.name.clone();
                let key = s.key.clone();
                // (Server settings: for running the server, its roles, or its emoji and sounds, or
                // to read its audit log.)
                let settings_tab = crate::server_menu::settings_tab(s);
                let server_muted = st.muted_servers.contains(&s.key);
                // Pointed at: who's here and talking, like Discord's.
                if hovered {
                    self.server_card(ui.ctx(), st, s, rect);
                }
                resp.context_menu(|ui| {
                    crate::menu::style(ui);
                    if crate::menu::item(ui, crate::icons::add_person, "Invite people").clicked() {
                        acts.extend(crate::dialogs::open_invite(&mut self.ui.dialog, &key));
                        ui.close();
                    }
                    if let Some(tab) = settings_tab && crate::menu::item(ui, crate::icons::gear, "Server settings").clicked() {
                        self.ui.dialog = Some(Dialog::ServerSettings { key: key.clone(), name: name.clone(), tab });
                        ui.close();
                    }
                    let label = if server_muted { "Unmute server" } else { "Mute server" };
                    if crate::menu::item(ui, if server_muted { crate::icons::bell } else { crate::icons::bell_off }, label).on_hover_text("No message sounds or unread dots (mentions still ping)").clicked() {
                        acts.push(Act::MuteChat { key: key.clone(), channel: None, muted: !server_muted });
                        ui.close();
                    }
                    if crate::menu::item(ui, |p, r, c| crate::icons::refresh(p, r, c, 0.0), "Reconnect").clicked() {
                        acts.push(Act::Retry(key.clone()));
                        ui.close();
                    }
                    ui.separator();
                    if crate::menu::danger_item(ui, crate::icons::leave, "Leave server").clicked() {
                        self.ui.dialog = Some(Dialog::LeaveServer { key: key.clone(), name: name.clone() });
                        ui.close();
                    }
                });
                ui.add_space(8.0);
            }
            let (rect, resp) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
            let fill = if resp.hovered() { theme::EMBER() } else { theme::ELEV() };
            ui.painter().rect_filled(rect, crate::theme::r(if resp.hovered() { 16 } else { 24 }), fill);
            icons::plus(ui.painter(), rect.shrink(12.0), if resp.hovered() { theme::RAIL() } else { theme::EMBER() }, 2.5);
            if resp.on_hover_text("Add a server").clicked() {
                self.ui.dialog = Some(Dialog::AddChoice);
            }
            self.plugins_button(ui);
        });
    }

    // ----------------------------------------------------------- channel list

    fn channel_sidebar(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        // (A drag from another server's list, left behind when it was switched away from.)
        if self.ui.member_drag.as_ref().is_some_and(|(k, _, _)| *k != s.key) {
            self.ui.member_drag = None;
        }
        if self.ui.channel_drag.as_ref().is_some_and(|(k, _)| *k != s.key) {
            self.ui.channel_drag = None;
        }
        // Bottom: user panel, and the voice panel above it when in a call.
        egui::TopBottomPanel::bottom("user-panel")
            .exact_height(56.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::panel(theme::SIDE_DARK(), false)).inner_margin(egui::Margin::symmetric(8, 0)))
            .show_inside(ui, |ui| self.user_panel(ui, st, acts));
        if let Some(call) = st.call.as_ref() {
            egui::TopBottomPanel::bottom("voice-panel")
                .exact_height(crate::app::voice_panel_height(st, call))
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(theme::panel(theme::SIDE_DARK(), false)).inner_margin(egui::Margin::symmetric(10, 8)))
                .show_inside(ui, |ui| self.voice_panel(ui, st, call, acts));
        } else if st.voice_rejoin.is_some() {
            egui::TopBottomPanel::bottom("voice-panel")
                .exact_height(56.0)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(theme::panel(theme::SIDE_DARK(), false)).inner_margin(egui::Margin::symmetric(10, 8)))
                .show_inside(ui, |ui| self.rejoin_panel(ui, st, acts));
        }
        // Header
        egui::TopBottomPanel::top("server-header")
            .exact_height(48.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::inner(theme::SIDE(), false)).inner_margin(egui::Margin::symmetric(16, 0)))
            .show_inside(ui, |ui| {
                // The server's name, and the menu under it (0.16.25: server_menu.rs); inviting people beside
                // it.
                let whole = ui.max_rect().expand2(vec2(16.0, 0.0));
                let plus = Rect::from_center_size(pos2(whole.right() - 29.0, whole.center().y), vec2(26.0, 26.0));
                self.server_name(ui, s, whole, plus.left() - 4.0);
                let mut beside = ui.new_child(egui::UiBuilder::new().max_rect(plus).id_salt("invite-people"));
                if icon_button(&mut beside, 26.0, "Invite people", false, |p, r, c| icons::plus(p, r, c, 2.0)).clicked() {
                    acts.extend(crate::dialogs::open_invite(&mut self.ui.dialog, &s.key));
                }
                let r = ui.max_rect();
                ui.painter().line_segment([pos2(r.left() - 16.0, r.bottom()), pos2(r.right() + 16.0, r.bottom())], Stroke::new(1.0f32, theme::SHADOW_LINE()));
            });

        if let Some((msg, failed)) = short_status(&s.status) {
            egui::Frame::new().fill(if failed { Color32::from_rgb(0x4a, 0x1f, 0x1f) } else { theme::ELEV() }).inner_margin(8).corner_radius(6).outer_margin(8).show(ui, |ui| {
                ui.label(RichText::new(msg).color(theme::TEXT()).size(12.5));
                if ui.small_button("Retry now").clicked() {
                    acts.push(Act::Retry(s.key.clone()));
                }
            });
        }

        let list = crate::glide::list().show(ui, |ui| {
            ui.add_space(8.0);
            self.plugin_cards(ui, st);
            self.channel_list(ui, st, s, false, acts);
            self.ui.glide.here(ui, "channels");
        });
        self.ui.news_rows.says(ui, list.inner_rect);
    }

    /// To what's new in a channel: its chat, beside the call if that's the one I'm in.
    pub(crate) fn go_to_news(&mut self, st: &AppState, key: &str, channel: ChannelId) {
        let private = st.server(key).is_some_and(|s| s.is_private(channel));
        self.go_to_message(key, channel, None, private);
        let mine = st.call.as_ref().is_some_and(|c| c.server_key == key && c.channel_id == channel);
        if mine && !private && !self.compact.on() && self.ui.wide {
            (self.ui.call_view, self.ui.call_chat_open) = (true, true);
        }
    }

    /// A server's channels, and who's in its voice channels. `slim`: in compact mode's window, where voice is first
    /// and the call I'm in has a card of its own over them.
    pub(crate) fn channel_list(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, slim: bool, acts: &mut Vec<Act>) {
        let current = self.ui.channel.get(&s.key).copied().filter(|_| !slim);
        let mine = st.call.as_ref().filter(|c| slim && c.server_key == s.key).map(|c| c.channel_id);
        if !slim {
            self.server_rows(ui, st, s, false, acts);
        }
        let shown = st.shown(&s.key);
        self.ui.news_rows.begins();
        for kind in if slim { [ChannelKind::Voice, ChannelKind::Text] } else { [ChannelKind::Text, ChannelKind::Voice] } {
            let folded = shown.folded(kind);
            // (The one I'm in was the only one: there's nothing to head.)
            if slim && !s.channels.iter().any(|c| c.kind == kind && Some(c.id) != mine) {
                continue;
            }
            let out = |c: &pyr_proto::control::Channel| crate::sections::left_out(st, s, c, current == Some(c.id));
            let (clicked, head) = crate::sections::header(ui, s, kind, folded, out);
            if clicked {
                acts.push(Act::Fold { key: s.key.clone(), kind, on: !folded });
            }
            if s.can(perm::MANAGE_CHANNELS) {
                let plus = Rect::from_center_size(pos2(head.right() - 18.0, head.center().y), vec2(20.0, 20.0));
                let mut over = ui.new_child(egui::UiBuilder::new().max_rect(plus).id_salt(("create-channel", kind == ChannelKind::Voice)));
                if icon_button(&mut over, 20.0, "Create channel", false, |p, r, c| icons::plus(p, r, c, 1.8)).clicked() {
                    self.ui.dialog = Some(Dialog::CreateChannel { key: s.key.clone(), kind, name: String::new(), access: ChannelAccess::default() });
                }
            }
            // Dragging channels into order (Manage channels, on servers that keep it): each
            // row's place this frame, for where a dragged one would land. (Not while some may be left
            // out: what it's dragged past couldn't be seen.)
            let can_drag = !(folded || shown.hide_muted) && s.can(perm::MANAGE_CHANNELS) && s.has(pyr_proto::control::CHANNEL_ORDER_FEATURE);
            let dragging = self.ui.channel_drag.as_ref().filter(|(k, _)| *k == s.key).map(|(_, c)| *c).filter(|d| s.channels.iter().any(|c| c.id == *d && c.kind == kind));
            let mut rows: Vec<(ChannelId, Rect)> = Vec::new();
            let mut dropped = false;
            // Each voice channel's part of the list (its row and the people under it), for
            // where someone being dragged would go.
            let mut blocks: Vec<(ChannelId, Rect)> = Vec::new();
            // Moving people (Move members, on servers that can) by dragging them, like
            // Discord's; anyone can drag themselves (that's joining).
            let can_move = s.can(perm::MOVE_MEMBERS) && s.has(pyr_proto::control::MOVE_FEATURE);
            for c in s.channels.iter().filter(|c| c.kind == kind && !out(c) && Some(c.id) != mine) {
                let is_current = current == Some(c.id) && self.poker.open.is_none()
                    && (kind == ChannelKind::Text || !self.ui.call_view || st.call.as_ref().map(|x| x.channel_id != c.id).unwrap_or(true));
                let in_this_call = st.call.as_ref().map(|x| x.server_key == s.key && x.channel_id == c.id).unwrap_or(false);
                let selected = (kind == ChannelKind::Text && is_current && !self.ui.call_view)
                    || (kind == ChannelKind::Voice && ((in_this_call && self.ui.call_view) || (is_current && !self.ui.call_view)));
                let unread = s.unread.contains(&c.id);
                let sense = if can_drag { Sense::click_and_drag() } else { Sense::click() };
                let (rect, resp) = crate::menu::own(ui, ("channel", c.id), |ui| ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 32.0), sense));
                let rect = rect.translate(vec2(8.0, 0.0)).with_max_x(rect.right());
                rows.push((c.id, rect));
                if can_drag && resp.drag_started() {
                    self.ui.channel_drag = Some((s.key.clone(), c.id));
                }
                if dragging == Some(c.id) && resp.drag_stopped() {
                    dropped = true;
                }
                // Hover by where the pointer is, not by which widget has it: over the chat
                // bubble the row itself isn't "hovered", and going by that made the bubble
                // blink (and miss clicks).
                let hot = ui.rect_contains_pointer(rect);
                // (Behind the lock on a private channel's icon.)
                let bg = if selected { theme::row(theme::ELEV2()) } else if hot { theme::row(theme::ELEV()) } else { Color32::TRANSPARENT };
                if selected {
                    theme::selected(ui.painter(), rect, 6, theme::ELEV2());
                } else if hot {
                    ui.painter().rect_filled(rect, crate::theme::r(6), theme::row(theme::ELEV()));
                }
                let icon_rect = Rect::from_min_size(rect.left_top() + vec2(8.0, 7.0), vec2(18.0, 18.0));
                let fg = if selected || unread || hot {
                    theme::TEXT()
                } else if st.is_muted(&s.key, c.id) {
                    theme::DIM()
                } else {
                    theme::MUTED()
                };
                if kind == ChannelKind::Text {
                    icons::hash(ui.painter(), icon_rect, theme::DIM());
                } else {
                    icons::speaker(ui.painter(), icon_rect, if in_this_call { theme::ONLINE() } else { theme::DIM() });
                }
                // A private channel: a little lock on its icon, like Discord's.
                if c.private {
                    let lr = Rect::from_center_size(icon_rect.right_top() + vec2(-1.0, 4.0), vec2(12.0, 12.0));
                    ui.painter().circle_filled(lr.center() + vec2(0.0, 1.0), 6.5, if bg == Color32::TRANSPARENT { theme::SIDE() } else { bg });
                    icons::lock(ui.painter(), lr, theme::DIM());
                }
                let font = if unread { theme::bold_font(14.5) } else { theme::font(14.5) };
                // A leading emoji gets a place of its own, the same size on every row, and
                // the name starts after it, so names line up however their emoji was typed
                // (bug report #6). (In color, emoji and all; room kept for the badges on
                // the right.)
                let mut x = rect.left() + 34.0;
                let (lead, title) = crate::emoji::split_lead(&c.name);
                if let Some(e) = &lead {
                    let (w, gap) = crate::emoji::lead_slot(14.5);
                    let slot = Rect::from_center_size(pos2(x + w / 2.0, rect.center().y), vec2(w, w));
                    let faded = if fg == theme::DIM() { 0.5 } else { 1.0 };
                    let ctx = ui.ctx().clone();
                    crate::emoji::paint_faded(ui.painter(), slot, e, &mut |id| self.custom_emoji_tex(&ctx, &s.key, id), faded);
                    x += w + gap;
                }
                // Something new in it: the sign, at the end of its row, and how many. (Red, what's to me.)
                let news = crate::trail::of(s, c.id);
                let pill = news.map(|(whose, n)| crate::trail::pill(ui.painter(), rect.right_center() - vec2(6.0, 0.0), whose, n, hot));
                if news.is_some_and(|(whose, _)| self.ui.news_rows.row(c, whose, rect)) {
                    ui.scroll_to_rect(rect, Some(egui::Align::Center));
                }
                let room = (pill.map_or(rect.right() - 44.0, |r| (r.left() - 8.0).min(rect.right() - 44.0)) - x).max(40.0);
                crate::emoji::paint_text(ui.painter(), pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, title, font, fg, Some(room));
                // (And a bar on the left, for text channels and voice channels' chats.)
                if let Some((whose, _)) = news {
                    let p = pos2(rect.left() - 6.0, rect.center().y);
                    ui.painter().rect_filled(Rect::from_center_size(p, vec2(4.0, 12.0)), crate::theme::r(2), whose.color());
                }
                // Voice channels: a chat bubble opens the channel's text chat without joining.
                // Always there to click; shown while the pointer is on the row. (With something new in it the mark's there, and that's what opens it.)
                let mut chat_clicked = false;
                if kind == ChannelKind::Voice {
                    let cr = pill.map_or_else(|| Rect::from_center_size(rect.right_center() - vec2(16.0, 0.0), vec2(26.0, 26.0)), |r| r.expand(3.0));
                    let cresp = ui.interact(cr, ui.id().with(("chat", c.id)), Sense::click());
                    if pill.is_none() && (hot || unread) {
                        if cresp.hovered() {
                            ui.painter().rect_filled(cr, crate::theme::r(5), theme::ELEV2());
                        }
                        icons::chat(ui.painter(), cr.shrink(5.0), if cresp.hovered() || unread { theme::TEXT() } else { theme::MUTED() });
                    }
                    let tip = news.map_or("Open chat".to_string(), |(whose, n)| format!("{}: read {}", crate::trail::words(whose, n), if n == 1 { "it" } else { "them" }));
                    if cresp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                        chat_clicked = true;
                    }
                }
                if slim && (chat_clicked || resp.clicked() && kind == ChannelKind::Text) {
                    self.compact_read(&s.key, c.id);
                } else if chat_clicked && in_this_call && self.ui.call_view && self.ui.wide {
                    // (On the call's own page, it opens beside the call, where there's room for the two.)
                    self.close_poker();
                    self.ui.call_chat_open = true;
                } else if chat_clicked {
                    self.ui.channel.insert(s.key.clone(), c.id);
                    self.ui.call_view = false;
                    self.close_poker();
                } else if resp.clicked() {
                    match kind {
                        ChannelKind::Text => {
                            self.ui.channel.insert(s.key.clone(), c.id);
                            self.ui.call_view = false;
                            self.close_poker();
                        }
                        ChannelKind::Voice => {
                            if !in_this_call {
                                acts.push(Act::Join { key: s.key.clone(), channel: c.id });
                            }
                            self.ui.call_view = true;
                        }
                    }
                }
                let (key, cid, cname, ctopic, caccess) = (s.key.clone(), c.id, c.name.clone(), c.topic.clone(), ChannelAccess::of(c));
                let muted = st.is_muted(&s.key, cid);
                let can_manage = s.can(perm::MANAGE_CHANNELS);
                {
                    resp.context_menu(|ui| {
                        crate::menu::style(ui);
                        let label = if muted { "Unmute channel" } else { "Mute channel" };
                        if crate::menu::item(ui, if muted { crate::icons::bell } else { crate::icons::bell_off }, label).clicked() {
                            acts.push(Act::MuteChat { key: key.clone(), channel: Some(cid), muted: !muted });
                            ui.close();
                        }
                        if !can_manage {
                            return;
                        }
                        ui.separator();
                        if crate::menu::item(ui, crate::icons::pencil, "Edit channel").clicked() {
                            self.ui.dialog = Some(Dialog::EditChannel {
                                key: key.clone(),
                                channel: cid,
                                name: cname.clone(),
                                topic: ctopic.clone(),
                                access: caccess.clone(),
                                before: caccess.clone(),
                                afk: crate::dialogs::AfkEdit::of(s, cid).map(|a| [a, a]),
                            });
                            ui.close();
                        }
                        if crate::menu::danger_item(ui, crate::icons::trash, "Delete channel").clicked() {
                            acts.push(Act::DeleteChannel { key: key.clone(), channel: cid });
                            ui.close();
                        }
                    });
                }
                // People in this voice channel, lined up like Discord's: each picture starts
                // under the channel's name (past the speaker), with their name beside it.
                if kind == ChannelKind::Voice {
                    let speaking: HashSet<SessionId> = st.call.as_ref().map(|c| c.speaking.clone()).unwrap_or_default();
                    // Voice meters, for the people in my call (only theirs reach me).
                    let in_my_call = st.call.as_ref().is_some_and(|cl| cl.server_key == s.key && cl.channel_id == c.id);
                    let style = if in_my_call { crate::meter::Style::now(&st.settings) } else { crate::meter::Style::Off };
                    for p in s.voice_in(c.id) {
                        let name = s.member_name(&p.user_id);
                        let meter_on = !matches!(style, crate::meter::Style::Off | crate::meter::Style::Glow);
                        let marks = voice_marks(s, p);
                        let marks_w: f32 = marks.iter().map(|m| m.width()).sum();
                        // Their name comes first: when it and the marks don't both fit on
                        // one line, the marks go on a line of their own under the name, so
                        // the name is never cut down to a couple of letters.
                        let shield_room = if crate::trust::shown(st, &p.user_id, &name).is_some() { 16.0 } else { 0.0 };
                        let name_font = theme::font(14.0);
                        let name_w = crate::emoji::text_width(ui.painter(), &name, name_font.clone());
                        let row_w = ui.available_width() - 8.0;
                        let live = marks.iter().any(|m| matches!(m, VoiceMark::Live));
                        let laid = voice_row(row_w, name_w + shield_room, marks_w, live, meter_on);
                        let (r, _) = ui.allocate_exact_size(vec2(row_w, laid.h), Sense::hover());
                        // Where the channel's name starts (its row is 8 in, the name 34 more).
                        let indent = r.left() + 42.0;
                        // Only that part lights up and takes clicks, like Discord.
                        let row = Rect::from_min_max(pos2(indent - 6.0, r.top()), r.max);
                        let uid = p.user_id.clone();
                        let draggable = uid == st.my_uid || can_move;
                        let presp = ui.interact(row, ui.id().with(("voice-member", c.id, p.session)), if draggable { Sense::click_and_drag() } else { Sense::click() });
                        if draggable && presp.drag_started() {
                            self.ui.member_drag = Some((s.key.clone(), uid.clone(), c.id));
                        }
                        let pointer_in = presp.contains_pointer();
                        let card_open = self.ui.profile_card.as_ref().is_some_and(|(k, u, _)| *k == s.key && *u == uid);
                        if pointer_in || card_open {
                            ui.painter().rect_filled(row, crate::theme::r(6), theme::HOVER());
                        }
                        // (A hair in from the name's first letter, as in Discord.)
                        let center = pos2(indent + 13.5, r.center().y);
                        // (A moving picture moves while they talk, or while it's pointed at.)
                        let face = self.face_moving(ui.ctx(), s, &uid, speaking.contains(&p.session) || pointer_in);
                        if style == crate::meter::Style::Glow || meter_on && laid.meter.is_none() {
                            self.meters.show_halo(ui.painter(), center, 12.0, p.session);
                        }
                        avatar(ui.painter(), center, 12.0, &uid, &name, speaking.contains(&p.session), theme::SIDE(), face);
                        // (Names a step brighter than Discord's grey, so they stand out over a
                        // skin's picture too; the one talking or pointed at, brightest.)
                        let col = if speaking.contains(&p.session) || pointer_in { theme::TEXT() } else { theme::BODY() };
                        // The name's line, and the marks' (the same line, or the one under it).
                        let name_y = r.top() + laid.name_y;
                        let marks_y = r.top() + laid.under.unwrap_or(laid.name_y);
                        let right = r.right() - 10.0;
                        // Hovering someone: a button to message them (like the chat bubble on a
                        // voice channel), where their meter is.
                        let can_dm = uid != st.my_uid && s.has(pyr_proto::control::DMS_FEATURE) && s.status.is_connected();
                        // (The meters at the right, so everyone's line up.)
                        let meter = laid.meter.filter(|_| laid.under.is_some() || !(can_dm && pointer_in));
                        let mut mx = right - meter.unwrap_or(0.0);
                        if let Some(w) = meter {
                            self.meters.show(ui.painter(), Rect::from_min_max(pos2(right - w + 4.0, marks_y - 7.0), pos2(right - 4.0, marks_y + 7.0)), style, p.session, false);
                        }
                        let mut live_at = None;
                        let mut mark = |m: &VoiceMark, x: f32| {
                            m.paint(ui.painter(), pos2(x, marks_y));
                            if matches!(m, VoiceMark::Live) {
                                live_at = Some(Rect::from_min_max(pos2(x + 3.0, marks_y - 8.0), pos2(x + 37.0, marks_y + 8.0)));
                            }
                        };
                        let x = if laid.under.is_some() {
                            // Under the name, left to right.
                            let mut mx = indent + 36.0;
                            for m in marks.iter().rev() {
                                mark(m, mx);
                                mx += m.width();
                            }
                            right
                        } else {
                            for m in &marks {
                                mx -= m.width();
                                mark(m, mx);
                            }
                            mx
                        };
                        // Their name (emoji and all), cut short before what's on the right.
                        let name_x = indent + 36.0;
                        let end = if can_dm && pointer_in { x - 24.0 } else { x };
                        let name_rect = crate::emoji::paint_text(
                            ui.painter(),
                            pos2(name_x, name_y),
                            egui::Align2::LEFT_CENTER,
                            &name,
                            name_font,
                            col,
                            Some((end - name_x - 6.0 - shield_room).max(24.0)),
                        );
                        let shield_w = crate::trust::badge_at(ui, st, &uid, &name, pos2(name_rect.right() + 4.0, name_y), 13.0);
                        // A soundboard sound they just played: its emoji by their name.
                        if let Some((x, age)) = st.call.as_ref().filter(|c| c.server_key == s.key).and_then(|c| crate::soundboard::recent_pop(c, p.session)) {
                            let tex = crate::soundboard::custom_emoji_id(&x.emoji).and_then(|id| self.custom_emoji_tex(ui.ctx(), &s.key, &id));
                            let at = pos2(name_rect.right() + shield_w + 13.0, name_y + 4.0);
                            crate::soundboard::paint_pop(ui.painter(), at, 18.0, &x.emoji, age, &mut |_| tex);
                            ui.ctx().request_repaint();
                        }
                        let mut dm_clicked = false;
                        if can_dm && pointer_in {
                            let br = Rect::from_center_size(pos2(x - 10.0, name_y), vec2(22.0, 22.0));
                            let bresp = ui.interact(br, ui.id().with(("dm", c.id, &uid)), Sense::click());
                            icons::chat(ui.painter(), br.shrink(3.0), if bresp.hovered() { theme::TEXT() } else { theme::MUTED() });
                            if bresp.on_hover_text(format!("Message {name}")).clicked() {
                                acts.push(Act::OpenDm { key: s.key.clone(), uid: uid.clone() });
                                dm_clicked = true;
                            }
                        }
                        // (0.18.1) On LIVE: how to watch it.
                        let presp = match live_at.filter(|r| uid != st.my_uid && ui.rect_contains_pointer(*r)) {
                            Some(_) => presp.on_hover_text("Double-click to watch their screen"),
                            None => presp,
                        };
                        // Left-click: their profile; twice, their screen while they share it (0.18.1). Right-click: what you can do.
                        if self.one_click(&presp, st, s, &uid, card_open, acts) && !dm_clicked {
                            self.ui.profile_card = if card_open { None } else { Some((s.key.clone(), uid.clone(), row)) };
                        }
                        self.voice_person_menu(&presp, st, s, &uid, row, acts);
                    }
                    blocks.push((c.id, Rect::from_min_max(rect.min, pos2(rect.max.x, ui.cursor().top().max(rect.bottom())))));
                }
            }
            // Someone being dragged to another voice channel: the channel the pointer's over
            // lights up, their picture and name follow the pointer; let go there, and
            // they're moved (or I join it, when it's me).
            if let Some((_, who, from)) = self.ui.member_drag.clone().filter(|(k, _, _)| *k == s.key && kind == ChannelKind::Voice) {
                let pointer = ui.ctx().pointer_latest_pos();
                let target = pointer.and_then(|p| blocks.iter().find(|(_, r)| r.contains(p))).map(|(id, _)| *id).filter(|t| *t != from);
                let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("member-drag")));
                if let Some((_, r)) = target.and_then(|t| rows.iter().find(|(id, _)| *id == t)) {
                    p.rect_stroke(*r, crate::theme::r(6), Stroke::new(2.0f32, theme::EMBER()), egui::StrokeKind::Inside);
                }
                if let Some(pt) = pointer {
                    let name = s.member_name(&who);
                    let g = p.layout_no_wrap(name.clone(), theme::font(14.0), theme::TEXT());
                    let r = Rect::from_min_size(pt + vec2(14.0, -16.0), vec2(g.size().x + 44.0, 32.0));
                    p.rect_filled(r, crate::theme::r(8), theme::ELEV2().gamma_multiply(0.96));
                    let face = self.face(ui.ctx(), s, &who);
                    avatar(&p, pos2(r.left() + 17.0, r.center().y), 11.0, &who, &name, false, theme::ELEV2(), face);
                    p.galley(pos2(r.left() + 34.0, r.center().y - g.size().y / 2.0), g, theme::TEXT());
                }
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if !ui.ctx().input(|i| i.pointer.any_down()) {
                    if let Some(t) = target {
                        if who == st.my_uid {
                            acts.push(Act::Join { key: s.key.clone(), channel: t });
                        } else {
                            acts.push(Act::MoveMember { key: s.key.clone(), uid: who, channel: t });
                        }
                    }
                    self.ui.member_drag = None;
                }
            }
            // Where a dragged channel would go: just above the row the pointer is above the
            // middle of (or last), shown by a line there and the channel's name by the
            // pointer; let go, and it moves there.
            if let Some(d) = dragging {
                let y = ui.ctx().pointer_latest_pos().map(|p| p.y).unwrap_or(f32::MAX);
                let at = rows.iter().position(|(_, r)| y < r.center().y).unwrap_or(rows.len());
                let before = rows.get(at).map(|(id, _)| *id);
                // (Where it is already: right above itself, or right after.)
                let here = rows.iter().position(|(id, _)| *id == d);
                let moves = here.is_some_and(|h| at != h && at != h + 1);
                if moves {
                    let line_y = match rows.get(at) {
                        Some((_, r)) => r.top() - 1.0,
                        None => rows.last().map(|(_, r)| r.bottom() + 1.0).unwrap_or(0.0),
                    };
                    let x = rows.first().map(|(_, r)| r.x_range()).unwrap_or(egui::Rangef::new(0.0, 0.0));
                    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("channel-drag")));
                    p.line_segment([pos2(x.min, line_y), pos2(x.max, line_y)], egui::Stroke::new(2.5f32, theme::EMBER()));
                    p.circle_filled(pos2(x.min, line_y), 4.0, theme::EMBER());
                }
                if let (Some(name), Some(pt)) = (s.channels.iter().find(|c| c.id == d).map(|c| c.name.clone()), ui.ctx().pointer_latest_pos()) {
                    // (Its name as its row shows it: the emoji in color, the rest as text.)
                    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("channel-drag-name")));
                    let (lead, title) = crate::emoji::split_lead(&name);
                    let (w, gap) = crate::emoji::lead_slot(14.5);
                    let lead_w = if lead.is_some() { w + gap } else { 0.0 };
                    let g = p.layout_no_wrap(title.to_string(), theme::font(14.5), theme::TEXT());
                    let r = Rect::from_min_size(pt + vec2(14.0, -14.0), vec2(g.size().x + lead_w + 20.0, g.size().y.max(w) + 10.0));
                    p.rect_filled(r, crate::theme::r(6), theme::ELEV2().gamma_multiply(0.95));
                    if let Some(e) = &lead {
                        let slot = Rect::from_center_size(pos2(r.left() + 10.0 + w / 2.0, r.center().y), vec2(w, w));
                        let ctx = ui.ctx().clone();
                        crate::emoji::paint_faded(&p, slot, e, &mut |id| self.custom_emoji_tex(&ctx, &s.key, id), 1.0);
                    }
                    p.galley(pos2(r.left() + 10.0 + lead_w, r.center().y - g.size().y / 2.0), g, theme::TEXT());
                }
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if dropped || !ui.ctx().input(|i| i.pointer.any_down()) {
                    if moves {
                        acts.push(Act::MoveChannel { key: s.key.clone(), channel: d, before });
                    }
                    self.ui.channel_drag = None;
                }
            }
            ui.add_space(10.0);
        }
        if slim {
            self.server_rows(ui, st, s, true, acts);
        }
    }

    /// What runs a server, for those who do, and its casino: rows over its channels (under them in compact mode's
    /// window, `slim`, which opens out for the casino).
    fn server_rows(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, slim: bool, acts: &mut Vec<Act>) {
        // The owner's bug report inbox (when this server collects Pyr bug reports).
        let owner = s.me.as_ref().map(|m| m.role == pyr_proto::control::Role::Owner).unwrap_or(false);
        if owner && s.info.bug_reports {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
            let row = r.shrink2(vec2(8.0, 1.0));
            if resp.hovered() {
                ui.painter().rect_filled(row, crate::theme::r(6), theme::ELEV());
            }
            ui.painter().text(row.left_center() + vec2(12.0, 0.0), egui::Align2::LEFT_CENTER, "!", theme::bold_font(17.0), theme::MUTED());
            ui.painter().text(row.left_center() + vec2(32.0, 0.0), egui::Align2::LEFT_CENTER, "Bug reports", theme::font(15.0), theme::MUTED());
            let n = s.info.new_bug_reports;
            if n > 0 {
                crate::trail::pill(ui.painter(), row.right_center() - vec2(6.0, 0.0), For::Me, n.min(999) as u32, resp.hovered());
            }
            if resp.on_hover_text("Pyr bug reports people sent here. Only you see this.").clicked() {
                acts.push(Act::ListBugs(s.key.clone()));
                self.ui.bugs_short = None;
                self.ui.dialog = Some(Dialog::BugReports { key: s.key.clone(), filter: 0 });
            }
            ui.add_space(6.0);
        }
        // (Once it's installed, from Plugins.)
        if s.has(pyr_proto::control::POKER_FEATURE) && st.settings.poker_installed {
            let open = self.poker.open.as_deref() == Some(s.key.as_str());
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
            let row = r.shrink2(vec2(8.0, 1.0));
            if open || resp.hovered() {
                ui.painter().rect_filled(row, crate::theme::r(6), theme::ELEV());
            }
            let ink = if open || resp.hovered() { theme::TEXT() } else { theme::MUTED() };
            crate::poker::mark::icon(ui.painter(), row.left_center() + vec2(18.0, 0.0), 17.0, ink);
            ui.painter().text(row.left_center() + vec2(32.0, 0.0), egui::Align2::LEFT_CENTER, "Pyr Casino", theme::font(15.0), ink);
            let playing = s.poker.tables.values().filter(|t| t.view.my_seat.is_some()).count();
            if playing > 0 {
                let b = Rect::from_center_size(pos2(row.right() - 16.0, row.center().y), vec2(8.0, 8.0));
                ui.painter().circle_filled(b.center(), 4.0, theme::ONLINE());
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Pyr Casino: poker with people here and with bots, slots, blackjack, roulette, baccarat, craps, dice and keno, for play chips.").clicked() {
                self.open_poker(&s.key);
                self.ui.call_view = false;
                if slim {
                    acts.push(Act::Compact(false));
                }
            }
            ui.add_space(6.0);
        }
        // And the plugins and skins sent in for the Pyr Library (when this server
        // collects them).
        if owner && s.info.plugin_submissions {
            for skins in [false, true] {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                let row = r.shrink2(vec2(8.0, 1.0));
                if resp.hovered() {
                    ui.painter().rect_filled(row, crate::theme::r(6), theme::ELEV());
                }
                let icon = Rect::from_center_size(row.left_center() + vec2(14.0, 0.0), vec2(15.0, 15.0));
                if skins {
                    icons::palette(ui.painter(), icon);
                } else {
                    icons::puzzle(ui.painter(), icon, theme::MUTED());
                }
                let label = if skins { "Skins sent in" } else { "Apps sent in" };
                ui.painter().text(row.left_center() + vec2(32.0, 0.0), egui::Align2::LEFT_CENTER, label, theme::font(15.0), theme::MUTED());
                let n = if skins { s.info.new_skin_submissions } else { s.info.new_plugin_submissions };
                if n > 0 {
                    crate::trail::pill(ui.painter(), row.right_center() - vec2(6.0, 0.0), For::Me, n.min(999) as u32, resp.hovered());
                }
                let tip = if skins { "Skins people sent in for the Pyr Library. Only you see this." } else { "Apps people sent in for the Pyr Library. Only you see this." };
                if resp.on_hover_text(tip).clicked() {
                    crate::plugins::ui::open_submissions(self, &s.key, acts, skins);
                }
            }
            ui.add_space(6.0);
        }
    }

    /// Right-clicking someone in a voice channel (`row`: where they are, for their profile's card). (Ticking Mute
    /// or Deafen leaves the menu open, like Discord; the other items close it.)
    pub(crate) fn voice_person_menu(&mut self, resp: &egui::Response, st: &AppState, s: &ServerView, uid: &str, row: Rect, acts: &mut Vec<Act>) {
        egui::Popup::context_menu(resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            crate::menu::style(ui);
            if crate::menu::item(ui, crate::icons::person, "Profile").clicked() {
                self.ui.profile_card = Some((s.key.clone(), uid.to_string(), row));
                ui.close();
            }
            if uid == st.my_uid {
                // Like Discord: your own Mute and Deafen, the same as the
                // buttons by your name (deafened counts as muted too).
                let (muted, deafened) = self.engine.voice_prefs();
                ui.separator();
                let m = muted || deafened;
                if crate::menu::check_item(ui, |p, r, c| crate::icons::mic(p, r, c, false), m, "Mute", false).clicked() {
                    acts.push(Act::Mute(!m));
                }
                if crate::menu::check_item(ui, |p, r, c| crate::icons::headphones(p, r, c, false), deafened, "Deafen", false).clicked() {
                    acts.push(Act::Deafen(!deafened));
                }
                ui.separator();
            }
            if self.person_options(ui, st, s, uid, acts) {
                ui.close();
            }
        });
    }

    /// Shown while getting back into a call after the server dropped (an update, say).
    pub(crate) fn rejoin_panel(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let Some(r) = st.voice_rejoin.as_ref() else { return };
        let channel_name = st.call_place(&r.server_key, r.channel_id);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            icons::signal(ui.painter(), rect, theme::EMBER2());
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("Reconnecting…").font(theme::bold_font(13.5)).color(theme::EMBER2()));
                let w = ui.available_width();
                crate::emoji::label_line(ui, &format!("{channel_name} · the server is restarting"), theme::font(12.0), theme::MUTED(), w, &mut |_| None);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, 32.0, "Disconnect", false, |p, r, _| icons::hangup(p, r, theme::TEXT())).clicked() {
                    acts.push(Act::Leave);
                }
            });
        });
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    }

    pub(crate) fn voice_panel(&mut self, ui: &mut egui::Ui, st: &AppState, call: &pyr_engine::state::CallView, acts: &mut Vec<Act>) {
        self.ui.voice_panel = Some((ui.max_rect().expand2(vec2(10.0, 8.0)), ui.ctx().cumulative_pass_nr()));
        let server = st.server(&call.server_key);
        // (A voice channel's name, or "@" and who you're calling.)
        let channel_name = st.call_place(&call.server_key, call.channel_id);
        let dm_call = st.is_dm_call(&call.server_key, call.channel_id);
        // My voice meter, across the panel under "Voice Connected": it moves with what I send.
        let style = crate::meter::Style::now(&st.settings);
        let kept = key_kept(&self.engine).filter(|_| !call.muted && !call.deafened).map(|k| talk_key_kept(&k.0));
        let ink = if kept.is_some() { IDLE } else { theme::ONLINE() };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            icons::signal(ui.painter(), r, ink);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let label = ui.add(egui::Label::new(RichText::new(if kept.is_some() { TALK_KEPT } else { "Voice Connected" }).font(theme::bold_font(13.5)).color(ink)).sense(Sense::click()));
                let srv = server.map(|s| s.name.clone()).unwrap_or_default();
                // (Leaving room for the Disconnect button.)
                let w = (ui.available_width() - 40.0).max(40.0);
                match kept {
                    Some((short, long)) => crate::emoji::label_line(ui, &short, theme::font(12.0), theme::TEXT(), w, &mut |_| None).on_hover_text(long),
                    None => crate::emoji::label_line(ui, &format!("{channel_name} · {} ms", call.stats.rtt_ms), theme::font(12.0), theme::MUTED(), w, &mut |_| None).on_hover_text(format!("{channel_name} / {srv}")),
                };
                if label.clicked() {
                    if dm_call {
                        self.show_dm(call.server_key.clone(), call.channel_id);
                    } else {
                        self.ui.home = false;
                        self.ui.plugins_open = false;
                        self.ui.server = Some(call.server_key.clone());
                        self.ui.call_view = true;
                    }
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, 32.0, "Disconnect", false, |p, r, _| icons::hangup(p, r, theme::TEXT())).clicked() {
                    acts.push(Act::Leave);
                }
            });
        });
        if style != crate::meter::Style::Off {
            ui.add_space(3.0);
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), METER_STRIP_H), Sense::click());
            self.meters.show(ui.painter(), r.shrink2(vec2(2.0, 0.0)), style, call.session, true);
            let tip = format!(
                "Your audio visualizer ({}): it moves with everything you send: your voice, your screen's sound and your soundboard sounds. \
                 Right-click to pick another, or none.",
                style.name()
            );
            let resp = resp.on_hover_text(tip);
            if resp.clicked() {
                self.ui.dialog = Some(Dialog::Settings { tab: 1 });
            }
            resp.context_menu(|ui| {
                crate::menu::style(ui);
                crate::menu::header(ui, "Audio visualizer");
                if let Some(s) = crate::meter::look_rows(ui, style, self.looks.trying_name().is_none()) {
                    acts.push(Act::Settings(s.picked(&st.settings)));
                }
                ui.separator();
                if crate::menu::item(ui, crate::icons::close, "None: voices don't show").on_hover_text("Turn it back on in Settings → Appearance, or Voice & Video").clicked() {
                    let off = crate::meter::Style::off_setting(&st.settings.voice_meter);
                    acts.push(Act::Settings(pyr_engine::config::Settings { voice_meter: off, ..st.settings.clone() }));
                    acts.push(Act::Toast("The audio visualizer is off. Turn it back on in Settings → Appearance, or Voice & Video.".into(), false));
                    ui.close();
                }
            });
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 3.0 * ui.spacing().item_spacing.x) / 4.0;
            let btn = |ui: &mut egui::Ui, active: bool, tip: &str, draw: &dyn Fn(&egui::Painter, Rect, Color32)| {
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
                let bg = if active { theme::lit() } else if resp.hovered() { theme::ELEV2() } else { theme::ELEV() };
                ui.painter().rect_filled(rect, crate::theme::r(6), bg);
                draw(ui.painter(), Rect::from_center_size(rect.center(), vec2(18.0, 18.0)), if active { theme::EMBER2() } else { theme::TEXT() });
                crate::tips::on(resp, tip)
            };
            // (0.16.23: no cameras, screens or sounds in the AFK channel. Their buttons are faint
            // there, and say so.)
            let quiet = st.in_afk_channel();
            let faint = |c: Color32| if quiet { theme::DIM().gamma_multiply(0.7) } else { c };
            let cam_tip = if quiet {
                pyr_engine::AFK_NOTHING
            } else if call.camera_on {
                "Turn off camera"
            } else if st.settings.camera_off() {
                "Your camera is off in Settings (Voice & Video)"
            } else {
                "Turn on camera"
            };
            if btn(ui, call.camera_on, cam_tip, &|p, r, c| icons::camera(p, r, faint(c), false)).clicked() {
                if quiet {
                    acts.push(Act::Toast(pyr_engine::AFK_NOTHING.into(), false));
                } else {
                    acts.push(Act::Camera(!call.camera_on));
                }
            }
            // (0.16.22, where the server passes drawings on: whether people may draw on my screen.)
            let can_draw = call.screen_on && draw_passed_on(st, call);
            let mut share_tip = if quiet { pyr_engine::AFK_NOTHING } else if call.screen_on { "Stop sharing" } else { "Share your screen" }.to_string();
            let mut more = Vec::new();
            if call.screen_on && call.stream_audio_on {
                more.push(if call.stream_muted { "your stream's sound is muted (turn it back on)" } else { "mute your stream's sound" });
            }
            if can_draw {
                more.push("who may draw on your screen");
            }
            if !more.is_empty() {
                share_tip += &format!("\nRight-click: {}", more.join(", or "));
            }
            let share = btn(ui, call.screen_on, &share_tip, &|p, r, c| icons::screen(p, r, faint(c)));
            if call.screen_on && call.stream_audio_on && call.stream_muted {
                // (Its sound muted: a little crossed-out speaker on the button.)
                let b = Rect::from_center_size(share.rect.right_top() + vec2(-7.0, 7.0), vec2(11.0, 11.0));
                ui.painter().circle_filled(b.center(), 7.0, theme::ELEV());
                icons::speaker_off(ui.painter(), b, theme::LIVE());
            }
            if share.clicked() {
                if quiet {
                    acts.push(Act::Toast(pyr_engine::AFK_NOTHING.into(), false));
                } else if call.screen_on {
                    acts.push(Act::StopScreen);
                } else {
                    acts.push(Act::RefreshDevices);
                    self.ui.dialog = Some(Dialog::ScreenPicker { selected: None });
                }
            }
            share_menu(&share, st, call, acts);
            let sb_tip = if quiet { "Soundboard (its sounds don't play in the AFK channel)".to_string() } else { crate::board_volume::button_tip(st) };
            let sb = btn(ui, self.soundboard_open(), &sb_tip, &|p, r, c| icons::soundboard(p, r, faint(c)));
            crate::board_volume::on_button(ui, &sb, st, self.engine.sounds_playing(), acts);
            self.soundboard_anchor(crate::soundboard::FROM_PANEL, sb.rect);
            if sb.clicked() {
                self.toggle_soundboard(st, crate::soundboard::FROM_PANEL);
            }
            let code = call.call_code.clone();
            let tip = if call.e2ee_ready {
                format!("End-to-end encrypted.\nCall code: {code}\nIf everyone sees the same code, nobody is listening in.")
            } else {
                "Exchanging encryption keys…".to_string()
            };
            if btn(ui, false, &tip, &|p, r, c| icons::lock(p, r, if c == theme::TEXT() { theme::ONLINE() } else { c })).clicked() {
                acts.push(Act::Copy(code));
            }
        });
        // Back after the connection dropped: what was on stays off until you say so.
        if let Some(o) = st.resume_offer.as_ref().filter(|o| o.server_key == call.server_key && o.channel_id == call.channel_id) {
            ui.add_space(6.0);
            egui::Frame::new().fill(theme::ELEV()).corner_radius(6).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let what = match (o.camera, o.screen) {
                    (true, true) => "your camera and screen share are",
                    (true, false) => "your camera is",
                    _ => "your screen share is",
                };
                ui.label(RichText::new(format!("The connection dropped, so {what} off now.")).size(12.0).color(theme::MUTED()));
                // Small links, side by side (the panel is narrow).
                let link = |ui: &mut egui::Ui, text: &str, col: Color32| {
                    ui.add(egui::Button::new(RichText::new(text).size(12.0).color(col)).frame(false))
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if o.camera && link(ui, "Camera on", theme::LINK()).on_hover_text("Turn your camera back on").clicked() {
                        acts.push(Act::SettleResume { camera: true, screen: false, turn_on_camera: true });
                    }
                    if o.screen && link(ui, "Share again", theme::LINK()).on_hover_text("Pick what to share").clicked() {
                        acts.push(Act::SettleResume { camera: false, screen: true, turn_on_camera: false });
                        acts.push(Act::RefreshDevices);
                        self.ui.dialog = Some(Dialog::ScreenPicker { selected: None });
                    }
                    if link(ui, "Not now", theme::MUTED()).clicked() {
                        acts.push(Act::SettleResume { camera: true, screen: true, turn_on_camera: false });
                    }
                });
            });
        }
    }

    pub(crate) fn user_panel(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let (muted, deafened) = self.engine.voice_prefs();
        ui.horizontal_centered(|ui| {
            let me = Presence::mine(st);
            let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
            let speaking = st.call.as_ref().map(|c| c.speaking.contains(&c.session)).unwrap_or(false);
            let face = self.my_face_moving(ui.ctx(), speaking || ui.rect_contains_pointer(r));
            avatar(ui.painter(), r.center(), 16.0, &st.my_uid, &st.my_name, speaking, theme::SIDE_DARK(), face);
            status_dot(ui.painter(), r.right_bottom() - vec2(3.0, 3.0), me, theme::SIDE_DARK());
            let names = ui
                .vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(9.0);
                    // (As much as fits before the buttons.)
                    let gear = if self.compact.on() { crate::quick_voice::SIDE } else { 0.0 };
                    let room = (ui.available_width() - crate::quick_voice::BUTTONS + gear - 6.0).max(40.0);
                    crate::emoji::label_line(ui, &st.my_name, theme::bold_font(13.5), theme::TEXT(), room, &mut |_| None);
                    // (AFK first, in amber: how to end it is on it, pointed at. Then what I say is going on:
                    // the panel over this one says I'm in voice.)
                    let says = crate::custom_status::mine(st, pyr_proto::now_ms()).filter(|_| me != Presence::Afk);
                    if let Some(c) = says {
                        crate::emoji::label_line(ui, &c.text, theme::font(11.5), theme::MUTED(), room, &mut |_| None);
                    } else {
                        let sub = if me == Presence::Afk { "AFK" } else if st.call.is_some() { "In voice" } else if me == Presence::Dnd { "DND" } else { me.label() };
                        crate::emoji::label_line(ui, sub, theme::font(11.5), if me == Presence::Afk { IDLE } else { theme::MUTED() }, room, &mut |_| None);
                    }
                })
                .response;
            // My picture and name: click to set your status (or it's set from the tray icon's
            // menu), like Discord.
            let tip = if me == Presence::Afk { "You're AFK: everyone sees it. Press any key or click, anywhere, and you're back." } else { "Set your status" };
            let mine = ui.interact(r.union(names.rect), ui.id().with("my-status"), Sense::click()).on_hover_text(tip);
            if mine.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            // (Wide enough for Idle's note that it won't move you to AFK.)
            egui::Popup::menu(&mine).align(egui::RectAlign::TOP_START).width(crate::compact::popup_width(ui.ctx(), 330.0, 6.0)).show(|ui| {
                crate::menu::style(ui);
                use pyr_engine::idle::Status;
                match crate::custom_status::menu_row(ui, st) {
                    Some(true) => {
                        self.open_custom_status(st);
                        ui.close();
                    }
                    Some(false) => acts.push(Act::SayCustom { text: None, until: None }),
                    None => {}
                }
                ui.separator();
                let now = Status::of(&st.settings);
                for (status, presence, what) in [
                    (Status::Online, Presence::Online, "Idle by itself after 5 minutes away".to_string()),
                    (Status::Idle, Presence::Idle, "Until you set it back (it won't move you to AFK)".to_string()),
                    (Status::Dnd, Presence::Dnd, "No message sounds, and calls don't ring".to_string()),
                    (Status::Invisible, Presence::Invisible, invisible_note(st)),
                ] {
                    if status_choice(ui, presence, now == status, &what) {
                        acts.push(Act::SetStatus(status));
                        ui.close();
                    }
                }
                ui.separator();
                if crate::menu::item(ui, icons::pencil, "Edit profile").clicked() {
                    self.ui.dialog = Some(Dialog::Settings { tab: 0 });
                    ui.close();
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // (Each arrow right against its button: they're one.)
                ui.spacing_mut().item_spacing.x = 0.0;
                let side = crate::quick_voice::SIDE;
                // (The slim window has them at its top, in a call or not.)
                if !self.compact.on() {
                    if icon_button(ui, side, "User settings", false, |p, r, c| icons::gear(p, r, c)).clicked() {
                        self.ui.dialog = Some(Dialog::Settings { tab: 1 });
                        acts.push(Act::RefreshDevices);
                    }
                    ui.add_space(2.0);
                }
                self.quick_voice(ui, st, false, acts);
                let unhearing = Self::unhearing(st);
                let deaf_tip = unhearing.map_or(if deafened { "Undeafen" } else { "Deafen" }, |(why, _)| why);
                let deaf = unhearing.map(|(_, c)| c).or(deafened.then(theme::LIVE));
                if icon_button(ui, side, deaf_tip, false, |p, r, c| icons::headphones(p, r, deaf.unwrap_or(c), deaf.is_some())).clicked() {
                    match unhearing {
                        Some((why, _)) => acts.push(Act::Toast(why.into(), false)),
                        None => acts.push(Act::Deafen(!deafened)),
                    }
                }
                ui.add_space(2.0);
                self.quick_voice(ui, st, true, acts);
                // Deafened is muted too (unmuting undeafens), like Discord.
                let muted = muted || deafened;
                let unheard = Self::unheard(st);
                let mute_tip = unheard.map_or(if muted { "Unmute" } else { "Mute" }, |(why, _)| why);
                let off = unheard.map(|(_, c)| c).or(muted.then(theme::LIVE));
                if icon_button(ui, side, mute_tip, false, |p, r, c| icons::mic(p, r, off.unwrap_or(c), off.is_some())).clicked() {
                    match unheard {
                        Some((why, _)) => acts.push(Act::Toast(why.into(), false)),
                        None => acts.push(Act::Mute(!muted)),
                    }
                }
            });
        });
    }

    // ------------------------------------------------------------ member list

    pub(crate) fn member_list(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, channel: Option<ChannelId>, acts: &mut Vec<Act>) {
        crate::glide::list().show(ui, |ui| {
            ui.add_space(14.0);
            // Like Discord: a private channel's list is just the people who can see it.
            let private = channel.and_then(|c| s.channel(c)).filter(|c| c.private);
            let mut members: Vec<_> = s.members.values().filter(|m| private.is_none_or(|c| s.sees(&m.user_id, c))).collect();
            members.sort_by(|a, b| s.rank(&b.user_id).cmp(&s.rank(&a.user_id)).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
            let now = pyr_proto::now_ms();
            for crate::sections::People { label, people, online } in crate::sections::people(s, &members) {
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    let words = format!("{label} — {}", people.len());
                    let room = ui.available_width() - 8.0;
                    crate::emoji::label_line(ui, &words, theme::bold_font(11.5), theme::DIM(), room, &mut |_| None);
                });
                for m in people {
                    let (r, resp) = crate::menu::own(ui, ("member", &m.user_id), |ui| ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 42.0), Sense::click()));
                    let r = r.translate(vec2(8.0, 0.0)).with_max_x(r.right());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, crate::theme::r(6), theme::HOVER());
                    }
                    let alpha = if online { 1.0 } else { 0.45 };
                    let c = pos2(r.left() + 22.0, r.center().y);
                    let face = self.face_moving(ui.ctx(), s, &m.user_id, resp.hovered());
                    avatar(ui.painter(), c, 16.0, &m.user_id, &m.name, false, theme::SIDE(), face);
                    if online {
                        let presence = if m.user_id == st.my_uid { Presence::mine(st) } else { Presence::of(m) };
                        status_dot(ui.painter(), c + vec2(12.0, 12.0), presence, theme::SIDE());
                    }
                    // What they say is going on, on a line of its own under their name (0.16.25).
                    let says = crate::custom_status::of(st, m, now).filter(|_| online);
                    let y = r.center().y - if says.is_some() { 8.0 } else { 0.0 };
                    let mut says_cut = false;
                    if let Some(t) = says {
                        let words = crate::emoji::Laid::new(ui.painter(), t, theme::font(12.0), theme::MUTED(), r.right() - r.left() - 54.0, 1);
                        words.paint(ui.painter(), pos2(r.left() + 48.0, r.center().y + 9.0 - words.size().y / 2.0));
                        says_cut = words.cut();
                    }
                    ui.painter().text(
                        pos2(r.left() + 48.0, y),
                        egui::Align2::LEFT_CENTER,
                        &m.name,
                        theme::bold_font(14.0),
                        name_color(s, &m.user_id, m.role).gamma_multiply(alpha),
                    );
                    let w = ui.fonts_mut(|f| f.layout_no_wrap(m.name.clone(), theme::bold_font(14.0), Color32::WHITE).size().x);
                    let mut after = r.left() + 52.0 + w;
                    if m.role == Role::Owner {
                        after += icons::crown_after(ui.painter(), r.left() + 48.0 + w, y, 1.0);
                    }
                    if m.bot {
                        paint_bot_tag(ui, pos2(after, y));
                        after += bot_tag_width(ui) + 4.0;
                    }
                    if m.afk && online {
                        afk_tag(ui.painter(), pos2(after, y));
                        after += AFK_TAG.x + 4.0;
                    }
                    // Made sure of, vouched for, or not who you made sure of under that name.
                    // (What it means goes in the row's hover text: two would cover each other.)
                    crate::trust::paint_badge(ui.painter(), st, &m.user_id, &m.name, pos2(after, y), 14.0);
                    let (uid, name, role) = (m.user_id.clone(), m.name.clone(), m.role);
                    let me = st.my_uid == uid;
                    let my_role = s.me.as_ref().map(|x| x.role).unwrap_or(Role::Member);
                    let below_me = s.rank(&uid) < s.rank(&st.my_uid);
                    let key = s.key.clone();
                    let their_roles: Vec<String> = s.roles_of(&uid).iter().map(|r| r.name.clone()).collect();
                    let mut hover = name.clone();
                    if let Some(t) = says.filter(|_| says_cut) {
                        hover.push_str(&format!("\n{}", crate::emoji::without_emoji(t)));
                    }
                    if let Some((_, what)) = crate::trust::shown(st, &uid, &name) {
                        hover.push_str(&format!("\n{what}"));
                    }
                    hover.push_str(&format!("\nSafety code: {}", pyr_proto::crypto::safety_code(&uid)));
                    if !their_roles.is_empty() {
                        hover.push_str(&format!("\nRoles: {}", their_roles.join(", ")));
                    }
                    let can_dm = !me && s.has(pyr_proto::control::DMS_FEATURE) && s.status.is_connected() && !s.is_bot(&uid);
                    // (0.18.1: two clicks open the screen they're sharing.)
                    if !me && crate::by_name::sharing_in(st, s, &uid).is_some() {
                        hover.push_str("\nSharing their screen: double-click to watch it");
                    }
                    if self.one_click(&resp, st, s, &uid, false, acts) && can_dm {
                        acts.push(Act::OpenDm { key: key.clone(), uid: uid.clone() });
                    }
                    // (Open till it's clicked outside of, as the voice channels' is: there's a volume in it to drag.)
                    egui::Popup::context_menu(&resp.on_hover_text(hover)).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                        crate::menu::style(ui);
                        if me && sharing(st) {
                            stop_sharing(ui, st, acts);
                            ui.separator();
                        }
                        if can_dm && crate::menu::item(ui, crate::icons::chat, "Message").clicked() {
                            acts.push(Act::OpenDm { key: key.clone(), uid: uid.clone() });
                            ui.close();
                        }
                        crate::calls::call_item(ui, st, &uid, Some(&key), acts);
                        self.make_sure_menu(ui, st, s, &uid, acts);
                        if self.give_chips_item(ui, s, &uid) {
                            ui.close();
                        }
                        if !me && !s.is_bot(&uid) {
                            ui.separator();
                            volume_items(ui, st, s, &uid, acts);
                            self.ringtone_menu(ui, st, &uid, acts);
                            ui.separator();
                        }
                        person_menu(ui, st, &uid, acts);
                        if crate::menu::item(ui, crate::icons::safety, "Copy safety code").clicked() {
                            acts.push(Act::Copy(pyr_proto::crypto::safety_code(&uid)));
                            ui.close();
                        }
                        // Roles you can hand out (below your own highest), for people below you
                        // (or yourself).
                        let manageable: Vec<_> = s.roles.iter().filter(|r| s.can_manage_role(r)).collect();
                        if !manageable.is_empty() && (me || below_me || s.is_admin()) && !(role == Role::Owner && my_role != Role::Owner) {
                            crate::menu::sub(ui, crate::icons::people, "Roles", |ui| {
                                crate::menu::style(ui);
                                let current: Vec<RoleId> = s.members.get(&uid).map(|m| m.roles.clone()).unwrap_or_default();
                                for r in &manageable {
                                    let was = current.contains(&r.id);
                                    let col = if r.color != 0 { rgb(r.color) } else { theme::TEXT() };
                                    // (The role's color, as a dot before its name.)
                                    let resp = crate::menu::check(ui, was, format!("     {}", r.name), false);
                                    ui.painter().circle_filled(pos2(resp.rect.left() + 16.0, resp.rect.center().y), 5.0, col);
                                    if resp.clicked() {
                                        let on = !was;
                                        let mut next = current.clone();
                                        if on {
                                            next.push(r.id);
                                        } else {
                                            next.retain(|x| *x != r.id);
                                        }
                                        acts.push(Act::SetMemberRoles { key: key.clone(), uid: uid.clone(), roles: next });
                                    }
                                }
                            });
                        }
                        if !me && my_role == Role::Owner && role != Role::Owner {
                            let (label, new_role) = if role == Role::Admin { ("Remove admin", Role::Member) } else { ("Make admin", Role::Admin) };
                            if crate::menu::item(ui, crate::icons::crown, label).clicked() {
                                acts.push(Act::SetRole { key: key.clone(), uid: uid.clone(), role: new_role });
                                ui.close();
                            }
                        }
                        if !me && below_me && (s.can(perm::KICK) || s.can(perm::BAN)) {
                            ui.separator();
                            if s.can(perm::KICK) && crate::menu::danger_item(ui, crate::icons::remove_person, format!("Kick {name}")).clicked() {
                                acts.push(Act::Kick { key: key.clone(), uid: uid.clone(), ban: false });
                                ui.close();
                            }
                            if s.can(perm::BAN)
                                && crate::menu::danger_item(ui, crate::icons::block, format!("Ban {name}"))
                                    .on_hover_text("They're removed and can't come back as themselves, and the invite link they joined with stops working (make a new one for everyone else).")
                                    .clicked()
                            {
                                acts.push(Act::Kick { key: key.clone(), uid: uid.clone(), ban: true });
                                ui.close();
                            }
                        }
                    });
                }
                ui.add_space(12.0);
            }
            self.ui.glide.here(ui, "members");
        });
    }

    // ---------------------------------------------------------------- welcome

    fn welcome(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.18).max(30.0));
            let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
            ui.painter().rect_filled(r, crate::theme::r(22), Color32::from_rgb(0x24, 0x1d, 0x19));
            icons::flame(ui.painter(), r.shrink(14.0));
            ui.add_space(14.0);
            ui.label(RichText::new(format!("Welcome to {}", pyr_proto::APP_NAME)).font(theme::bold_font(28.0)).color(theme::TEXT()));
            ui.add_space(6.0);
            ui.label(
                RichText::new("Voice, video, screen share and chat for your group. Calls are end-to-end encrypted. No accounts, no ads.")
                    .size(15.0)
                    .color(theme::MUTED()),
            );
            ui.add_space(26.0);
            ui.label(RichText::new("What should people call you?").color(theme::MUTED()));
            ui.add_space(4.0);
            // Your name to start with (your Windows account's, the first time), filled in once:
            // clearing the box leaves it empty for the name you type.
            let typed = self.ui.welcome_name.get_or_insert_with(|| st.my_name.clone());
            let resp = ui.add(egui::TextEdit::singleline(typed).hint_text("Your name").desired_width(280.0).margin(egui::Margin::symmetric(10, 8)));
            crate::textbox::menu(ui, &resp, typed, true);
            let typed = typed.trim().to_string();
            let name_changed = !typed.is_empty() && typed != st.my_name;
            if resp.lost_focus() && name_changed {
                acts.push(Act::SetName(typed.clone()));
            }
            ui.add_space(24.0);
            // Two buttons side by side, centred.
            let w = 220.0 * 2.0 + 12.0;
            ui.allocate_ui_with_layout(vec2(w, 44.0), Layout::left_to_right(Align::Center), |ui| {
                if ui.add(theme::primary_button("Create a server").min_size(vec2(220.0, 42.0))).on_hover_text("Rent one for a few dollars a month, or use a server you have").clicked() {
                    if name_changed {
                        acts.push(Act::SetName(typed.clone()));
                    }
                    let name = if name_changed { typed.clone() } else { st.my_name.clone() };
                    self.ui.create = Some(crate::create::CreateState::new(&name, pyr_proto::crypto::backup_key(&self.engine.shared.identity)));
                    self.ui.dialog = Some(Dialog::Create);
                }
                ui.add_space(4.0);
                if ui
                    .add(egui::Button::new(RichText::new("Join a server").font(theme::bold_font(14.0)).color(theme::TEXT())).fill(theme::ELEV2()).min_size(vec2(220.0, 42.0)))
                    .on_hover_text("With an invite link a friend sent you, or just the end of it")
                    .clicked()
                {
                    if name_changed {
                        acts.push(Act::SetName(typed.clone()));
                    }
                    self.ui.dialog = Some(Dialog::AddServer { link: String::new(), error: None });
                }
            });
            ui.add_space(18.0);
            ui.label(
                RichText::new("A server is where your group's channels live. Create one for your friends, or join one with an invite link.")
                    .size(13.0)
                    .color(theme::DIM()),
            );
            ui.add_space(12.0);
            ui.label(RichText::new(format!("Your safety code: {}", st.safety_code)).size(12.0).color(theme::DIM()));
        });
    }

    // ----------------------------------------------------------------- toasts

    /// While a skin is being tried: what it is, and Stop (back to the skin in use).
    /// While a skin is being tried on: a strip across the top, under the title bar, saying which
    /// and where it's from, with Stop. It takes its own room, so it never covers a dialog's title
    /// or a channel's header.
    fn trying_banner(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        let mine = matches!(self.looks.trying_name(), Some((.., crate::looks::Trial::Studio { .. }))) && self.wears_its_own(st);
        let Some((name, author, what)) = self.looks.trying_name().filter(|_| !mine) else { return };
        let by = if author.is_empty() { String::new() } else { format!(" by {author}") };
        let from = match what {
            crate::looks::Trial::Claude { .. } => "from Claude",
            crate::looks::Trial::SentIn { .. } => "sent in",
            crate::looks::Trial::Folder { .. } => "from its folder",
            // (There, its own switch is right over it.)
            crate::looks::Trial::Studio { .. } if self.studio_seen() => return,
            crate::looks::Trial::Studio { .. } => "you're making it in the Studio",
        };
        egui::TopBottomPanel::top("trying-skin")
            .exact_height(34.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::ELEV2()).inner_margin(egui::Margin::symmetric(14, 0)))
            .show(ctx, |ui| {
                // (Across the whole strip: the inner margin is 14 points a side.)
                let r = ui.max_rect().expand2(vec2(14.0, 0.0));
                ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0f32, theme::EMBER2()));
                ui.horizontal_centered(|ui| {
                    let (icon, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    icons::palette(ui.painter(), icon);
                    ui.add_space(2.0);
                    ui.label(RichText::new(format!("Trying {name}")).font(theme::bold_font(13.5)).color(theme::TEXT()));
                    if !by.is_empty() {
                        ui.label(RichText::new(by.trim_start()).color(theme::TEXT()));
                    }
                    if ui.available_width() > 420.0 {
                        ui.label(RichText::new(format!("({from}): your own skin comes back when you stop.")).color(theme::MUTED()));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Stop trying it").on_hover_text("Back to your own skin").clicked() {
                            acts.push(Act::StopTryingSkin);
                        }
                    });
                });
            });
    }

    pub(crate) fn toasts(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        let now = Instant::now();
        // Notices fade after 6 seconds; errors stay until dismissed, so they can be read and
        // copied (to send to whoever runs the server, say). A friend request stays until it's
        // answered or closed (and goes if it's answered elsewhere, or taken back).
        // (And one of a message that's right there on the page now has nothing more to say.)
        let visible: Vec<_> = st
            .toasts
            .iter()
            .filter(|t| t.to.is_none() || t.to != self.ui.active_view)
            .filter(|t| match &t.friend {
                Some(uid) => !self.ui.toasts_dismissed.contains(&t.id) && st.relation(uid) == Some(pyr_proto::control::RelationKind::Incoming),
                None if t.error => !self.ui.toasts_dismissed.contains(&t.id),
                None => !self.ui.toasts_dismissed.contains(&t.id) && now.duration_since(t.at) < Duration::from_secs_f32(crate::game_notice::LASTS),
            })
            .collect();
        if visible.is_empty() {
            return;
        }
        if visible.iter().any(|t| !t.error && t.friend.is_none()) {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        // (0.17.2) A game's open: what's only said in passing goes in the bar over it.
        let bar = self.ui.program_bar;
        let (passing, visible): (Vec<_>, Vec<_>) = visible.into_iter().partition(|t| bar.is_some() && !t.error && t.friend.is_none());
        let tells = crate::game_notice::Tells::now(st, self.streamer_mode());
        if let Some(t) = bar.and_then(|bar| self.notice_in_bar(ctx, bar, &passing, tells)) {
            self.ui.toasts_dismissed.insert(t.id);
            if let Some((key, channel)) = &t.to {
                self.note_goes(st, key, *channel);
            }
        }
        if visible.is_empty() {
            return;
        }
        let mut dismiss = None;
        let mut goes: Option<(String, ChannelId)> = None;
        let mut cards = Vec::new();
        let mut copy = None;
        let mut report: Option<String> = None;
        let mut reopen_report = false;
        let area = egui::Area::new(egui::Id::new("toasts")).order(egui::Order::Foreground);
        let area = match bar {
            Some(_) => area.pivot(egui::Align2::RIGHT_TOP).fixed_pos(pos2(ctx.content_rect().right() - 20.0, self.ui.under_bar)),
            None => area.anchor(egui::Align2::RIGHT_BOTTOM, vec2(-20.0, -(self.ui.notices_over + 10.0).max(90.0))),
        };
        area.show(ctx, |ui| {
                for t in visible.iter().rev().take(3) {
                    let frame = egui::Frame::new()
                        .fill(if t.error { Color32::from_rgb(0x4a, 0x1f, 0x1f) } else { theme::ELEV2() })
                        .stroke(Stroke::new(1.0f32, if t.error { theme::LIVE() } else { theme::LINE() }))
                        .corner_radius(8)
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_max_width(crate::compact::popup_width(ui.ctx(), 360.0, 24.0));
                            if let Some(uid) = &t.friend {
                                // A friend request: news (never "Something went wrong"), with
                                // the answers on it, like Discord's.
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                                    icons::person(ui.painter(), r, theme::EMBER());
                                    ui.label(RichText::new(&t.text).color(theme::TEXT()));
                                });
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    // (The same buttons as Friends → Pending.)
                                    if ui.add(theme::primary_button("Accept")).on_hover_text("You'll be friends").clicked() {
                                        acts.push(Act::AcceptFriend(uid.clone()));
                                        dismiss = Some(t.id);
                                    }
                                    if ui.button("Ignore").on_hover_text("Turn the request down").clicked() {
                                        acts.push(Act::RemoveFriend(uid.clone()));
                                        dismiss = Some(t.id);
                                    }
                                    if ui.button("Later").on_hover_text("It waits in Friends, under Pending").clicked() {
                                        dismiss = Some(t.id);
                                    }
                                });
                                return;
                            }
                            if t.to.is_some() {
                                crate::game_notice::card(ui, t, tells);
                                return;
                            }
                            if !t.error {
                                ui.label(RichText::new(&t.text).color(theme::TEXT()));
                                return;
                            }
                            ui.label(RichText::new(t.title.unwrap_or("Something went wrong")).font(theme::bold_font(13.0)).color(theme::TEXT()));
                            ui.add_space(2.0);
                            ui.add(egui::Label::new(RichText::new(&t.text).color(theme::TEXT())).selectable(true));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let copied = self.ui.toast_copied.map(|(id, at)| id == t.id && now.duration_since(at) < Duration::from_secs(2)).unwrap_or(false);
                                if ui.button(if copied { "Copied" } else { "Copy" }).on_hover_text("Copy this error, to paste it to someone").clicked() {
                                    copy = Some(t.id);
                                }
                                if ui.button("Dismiss").clicked() {
                                    dismiss = Some(t.id);
                                }
                                if t.text.starts_with(crate::dialogs::BUG_NOT_SENT) {
                                    // That report, as it was, to send again.
                                    if ui.button("Open it").clicked() {
                                        reopen_report = true;
                                        dismiss = Some(t.id);
                                    }
                                } else if pyr_engine::bugs::can_report()
                                    && t.title.is_none()
                                    && ui.button("Report").on_hover_text("Tell Pyr's developers about this").clicked()
                                {
                                    report = Some(t.text.clone());
                                    dismiss = Some(t.id);
                                }
                                // (0.18.1: of a server's backups, there: how they are, and where they're kept, which can be
                                // another drive.)
                                if let Some(s) = backups_of(t, st)
                                    && ui.button("Backups").on_hover_text("When it was last backed up, and where backups are kept").clicked()
                                {
                                    self.ui.dialog = Some(Dialog::ServerSettings { key: s.key.clone(), name: s.info.name.clone(), tab: 3 });
                                }
                            });
                        });
                    let r = frame.response.rect;
                    // (The first time it's only measured, wherever that is, and not seen.)
                    if !ui.is_sizing_pass() {
                        cards.push(r);
                    }
                    // (One of a message is a button, all of it: there.)
                    if let Some(to) = &t.to {
                        let resp = ui.interact(r, ui.id().with(("to a message", t.id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                        ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0f32, For::Me.color().gamma_multiply(if resp.hovered() { 1.0 } else { 0.55 })), egui::StrokeKind::Inside);
                        if resp.clicked() {
                            (dismiss, goes) = (Some(t.id), Some(to.clone()));
                        }
                    }
                    ui.add_space(6.0);
                }
            });
        self.ui.over_program.extend(cards.into_iter().map(|rect| crate::plugins::programs::Card { rect, round: 8.0 }));
        if let Some((key, channel)) = goes {
            self.note_goes(st, &key, channel);
        }
        if let Some(id) = copy {
            if let Some(t) = st.toasts.iter().find(|t| t.id == id) {
                let when = chrono::Local::now().format("%Y-%m-%d %H:%M");
                ctx.copy_text(format!("{}\n(Pyr {}, {when})", t.text, env!("CARGO_PKG_VERSION")));
                self.ui.toast_copied = Some((id, now));
                ctx.request_repaint_after(Duration::from_secs(2));
            }
        }
        if let Some(id) = dismiss {
            self.ui.toasts_dismissed.insert(id);
        }
        if let Some(text) = report {
            self.ui.dialog = Some(Dialog::ReportBug {
                title: text.chars().take(80).collect(),
                body: format!("This error came up:\n{text}\n\nWhat I was doing: "),
                include_log: true,
            });
        }
        if reopen_report {
            self.ui.dialog = Some(self.report_bug_dialog());
        }
        let _ = self.started;
    }
}

/// The server whose backups a notice is about, if it's about that and I'm still there.
fn backups_of<'a>(t: &pyr_engine::state::Toast, st: &'a AppState) -> Option<&'a ServerView> {
    let about = t.about.as_deref()?;
    st.servers.iter().find(|s| pyr_engine::backup::about(&s.key) == about)
}

/// Server Mute and Server Deafen, in red like Discord's, for a moderator
/// (`perm::MUTE_MEMBERS`, `perm::DEAFEN_MEMBERS`) and someone in voice they may do it to
/// (themselves, or someone with a lower role).
pub(crate) fn server_voice_items(ui: &mut egui::Ui, st: &AppState, s: &ServerView, uid: &str, acts: &mut Vec<Act>) {
    let (can_mute, can_deafen) = moderate(st, s, uid);
    let Some(p) = s.voice.values().find(|p| p.user_id == uid) else { return };
    // (0.16.23: in the AFK channel nobody's heard anyway, and whether a moderator muted them besides
    // isn't said till they're out of it.)
    if can_mute && !p.afk {
        let on = p.server_mute;
        if crate::menu::check_item(ui, |p, r, c| crate::icons::mic(p, r, c, false), on, "Server Mute", true).on_hover_text("Nobody hears them until a moderator unmutes them, in any voice channel here.").clicked() {
            acts.push(Act::ServerMute { key: s.key.clone(), uid: uid.to_string(), muted: !on });
        }
    }
    if can_deafen {
        let on = p.server_deaf;
        if crate::menu::check_item(ui, |p, r, c| crate::icons::headphones(p, r, c, false), on, "Server Deafen", true).on_hover_text("They hear nobody, and nobody hears them, until a moderator undeafens them.").clicked() {
            acts.push(Act::ServerDeafen { key: s.key.clone(), uid: uid.to_string(), deafened: !on });
        }
    }
}

/// Whether I may server mute and server deafen `uid` here: a moderator with the permission,
/// and them myself or below me.
pub(crate) fn moderate(st: &AppState, s: &ServerView, uid: &str) -> (bool, bool) {
    let me = uid == st.my_uid;
    let reach = s.has(pyr_proto::control::VOICE_MOD_FEATURE) && (me || s.rank(uid) < s.rank(&st.my_uid));
    // Only the owner undoes their own server mute or deafen: anyone else's is for someone above
    // them to undo (so it isn't offered).
    let owner = s.me.as_ref().is_some_and(|m| m.role == Role::Owner);
    let now = s.voice.values().find(|p| p.user_id == uid);
    let stuck_mute = me && !owner && now.is_some_and(|p| p.server_mute);
    let stuck_deaf = me && !owner && now.is_some_and(|p| p.server_deaf);
    (reach && s.can(perm::MUTE_MEMBERS) && !stuck_mute, reach && s.can(perm::DEAFEN_MEMBERS) && !stuck_deaf)
}

/// How tall the voice panel is: taller while it offers to turn the camera or screen share back
/// on after a dropped call.
pub(crate) fn voice_panel_height(st: &AppState, call: &pyr_engine::state::CallView) -> f32 {
    let base = match st.resume_offer.as_ref().filter(|o| o.server_key == call.server_key && o.channel_id == call.channel_id) {
        Some(_) => 168.0,
        None => 86.0,
    };
    // (And the voice meter across it.)
    if !st.settings.voice_meters_on() { base } else { base + METER_STRIP_H + 3.0 }
}

/// How tall the voice meter across the voice panel is.
const METER_STRIP_H: f32 = 18.0;

/// Friend and block choices for someone (right-click menus), like Discord's.
/// The BOT tag after a bot's name, like Discord's.
pub(crate) fn bot_tag(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(bot_tag_width(ui), 16.0), Sense::hover());
    paint_bot_tag(ui, r.left_center());
}

pub(crate) fn bot_tag_width(ui: &egui::Ui) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap("BOT".into(), theme::bold_font(10.0), Color32::WHITE).size().x) + 9.0
}

/// The AFK tag's size.
pub(crate) const AFK_TAG: egui::Vec2 = vec2(34.0, 16.0);

/// The AFK tag (0.16.22): amber, like the moon, drawn starting at `left` (its middle, vertically).
pub(crate) fn afk_tag(p: &egui::Painter, left: egui::Pos2) {
    let r = Rect::from_min_size(left - vec2(0.0, AFK_TAG.y / 2.0), AFK_TAG);
    p.rect_filled(r, crate::theme::r(4), IDLE);
    p.text(r.center() + vec2(0.0, 0.5), egui::Align2::CENTER_CENTER, "AFK", theme::bold_font(10.5), Color32::from_rgb(0x2a, 0x1c, 0x05));
}

/// The BOT tag, drawn starting at `left` (its middle, vertically).
pub(crate) fn paint_bot_tag(ui: &egui::Ui, left: egui::Pos2) {
    let w = bot_tag_width(ui);
    let r = Rect::from_min_size(left - vec2(0.0, 8.0), vec2(w, 16.0));
    ui.painter().rect_filled(r, crate::theme::r(4), theme::BOT);
    ui.painter().text(r.center() + vec2(0.0, 0.5), egui::Align2::CENTER_CENTER, "BOT", theme::bold_font(10.0), Color32::WHITE);
}

/// Whether someone is a bot in any of my servers (bots have no conversations, calls or friends).
pub(crate) fn is_bot(st: &AppState, uid: &str) -> bool {
    st.servers.iter().any(|s| s.is_bot(uid))
}

/// How loud someone is for me: their voice, and while they share their screen, its sound
/// (in the menus from right-clicking them).
pub(crate) fn volume_items(ui: &mut egui::Ui, st: &AppState, s: &ServerView, uid: &str, acts: &mut Vec<Act>) {
    let name = s.member_name(uid);
    crate::menu::header(ui, &format!("{name}'s volume"));
    if let Some(volume) = crate::menu::volume(ui, ("volume", uid), st.user_volumes.get(uid).copied().unwrap_or(1.0)) {
        acts.push(Act::Volume { uid: uid.to_string(), volume });
    }
    if let Some(p) = s.voice.values().find(|p| p.user_id == uid && p.tracks.iter().any(|t| t.id == pyr_proto::media::track::SCREEN)) {
        let has_sound = p.tracks.iter().any(|t| t.id == pyr_proto::media::track::SCREEN_AUDIO);
        let volume = st.stream_volumes.get(uid).copied().unwrap_or(1.0);
        crate::stage::stream_volume_slider(ui, uid, has_sound, volume, acts);
    }
}

pub(crate) fn person_menu(ui: &mut egui::Ui, st: &AppState, uid: &str, acts: &mut Vec<Act>) {
    use pyr_proto::control::RelationKind;
    if uid == st.my_uid {
        return;
    }
    let rel = st.relation(uid);
    let bot = is_bot(st, uid);
    let mut item = |ui: &mut egui::Ui, icon: crate::menu::Icon, label: &str, act: Act| {
        if crate::menu::item(ui, icon, label).clicked() {
            acts.push(act);
            ui.close();
        }
    };
    match rel {
        None if bot => {}
        Some(RelationKind::Friend) => item(ui, icons::remove_person, "Remove Friend", Act::RemoveFriend(uid.into())),
        Some(RelationKind::Incoming) => {
            item(ui, icons::tick, "Accept Friend Request", Act::AcceptFriend(uid.into()));
            item(ui, icons::close, "Ignore Friend Request", Act::RemoveFriend(uid.into()));
        }
        Some(RelationKind::Outgoing) => item(ui, icons::close, "Cancel Friend Request", Act::RemoveFriend(uid.into())),
        Some(RelationKind::Blocked) => {}
        None => item(ui, icons::add_person, "Add Friend", Act::AddFriend(uid.into())),
    }
    if rel == Some(RelationKind::Blocked) {
        item(ui, icons::tick, "Unblock", Act::Unblock(uid.into()));
    } else {
        item(ui, icons::block, "Block", Act::Block(uid.into()));
    }
}

#[cfg(test)]
mod tests {
    /// (0.18.1) A notice of a server's backups has a button to that server's; a notice of anything else hasn't, nor one of a
    /// server I'm not on any more.
    #[test]
    fn a_notice_of_backups_leads_to_them() {
        use pyr_engine::state::{AppState, ServerView};
        let mut st = AppState::default();
        st.servers = ["one", "two"].map(|k| ServerView::new(k.into(), format!("Camp {k}"), String::new())).into();
        st.trouble(&pyr_engine::backup::about("two"), Some("No room for a backup"), "Camp two wasn't backed up", false);
        st.trouble(&pyr_engine::backup::about("gone"), None, "Couldn't back up Camp gone", true);
        st.toast("Something else", true);
        let to: Vec<_> = st.toasts.iter().map(|t| super::backups_of(t, &st).map(|s| s.name.clone())).collect();
        assert_eq!(to, [Some("Camp two".to_string()), None, None]);
    }

    /// The owner's Bug reports window, of reports the server counts and its list hasn't got.
    /// Blue, of a voice channel: "Bongo's name doesn't line up". However long a name is, with a shield or without, with the meters on or
    /// off: it's level with the picture, on a row as high as everybody's, unless there's something to see under it; and then the two
    /// lines are in the middle of theirs together. The meter has what the name leaves it, and is never over the name.
    #[test]
    fn a_name_in_a_voice_channel_lines_up_with_its_picture() {
        use super::{LEAST_METER, METER, VOICE_MEMBER_H, VoiceRow, voice_row};
        // (his row, as wide as the list of channels leaves it)
        let row_w = 224.0;
        for name in (10..200).map(|w| w as f32) {
            for shield in [0.0, 16.0] {
                for meter_on in [true, false] {
                    let r = voice_row(row_w, name + shield, 0.0, false, meter_on);
                    assert_eq!((r.h, r.name_y, r.under), (VOICE_MEMBER_H, VOICE_MEMBER_H / 2.0, None), "{name} wide: his name isn't level with his picture");
                    if let Some(w) = r.meter {
                        assert!((LEAST_METER..=METER).contains(&w) && name + shield + 6.0 + w <= row_w - 88.0 + 0.01, "{name} wide: the meter's on his name");
                    }
                }
            }
        }
        // His: "Bongo Congo" and a shield left 30 of the 36 a meter takes.
        assert_eq!(voice_row(row_w, 100.0, 0.0, false, true), VoiceRow { h: VOICE_MEMBER_H, name_y: 15.0, under: None, meter: Some(30.0) });
        assert_eq!(voice_row(row_w, 60.0, 0.0, false, true).meter, Some(METER));
        // Muted, and sharing: by the name while they fit, and under it when they don't (LIVE always).
        for (name, marks, live) in [(60.0, 20.0, false), (118.0, 20.0, false), (60.0, 40.0, true), (190.0, 80.0, true)] {
            let r = voice_row(row_w, name, marks, live, true);
            match r.under {
                None => assert!(!live && r.name_y == r.h / 2.0),
                Some(y) => assert!((live || name + 6.0 + marks > row_w - 88.0) && ((r.name_y + y) / 2.0 - r.h / 2.0).abs() <= 1.0 && y - r.name_y >= 17.0, "{r:?}"),
            }
        }
    }

    /// (Dec 27) Blue, of gorpnostic, who was sharing: "when he right clicks on himself, he cannot unshare his screen. when he right clicks on his name in the Tavern, same thing". It's there
    /// while I share, a click on it ends the share and nothing else, and it isn't there otherwise.
    #[test]
    fn stop_sharing_is_there_while_i_share() {
        use super::{Act, AppState, stop_sharing, theme};
        use eframe::egui::{self, Event, PointerButton, Rect, pos2, vec2};
        let call = |screen_on| pyr_engine::state::CallView {
            server_key: "k".into(),
            channel_id: 1,
            session: 1,
            muted: false,
            deafened: false,
            camera_on: true,
            screen_on,
            stream_audio_on: false,
            stream_muted: false,
            transmitting: false,
            speaking: Default::default(),
            watching: Default::default(),
            call_code: String::new(),
            e2ee_ready: true,
            stats: Default::default(),
            audio_error: None,
            video_error: None,
            joined_at: std::time::Instant::now(),
            sounds: Vec::new(),
        };
        for (call, there) in [(None, false), (Some(call(false)), false), (Some(call(true)), true)] {
            let st = AppState { call, ..Default::default() };
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let mut acts = Vec::new();
            let mut frame = |events: Vec<Event>| {
                let mut row = Rect::NOTHING;
                let _ = ctx.run(egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))), events, ..Default::default() }, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        crate::menu::style(ui);
                        row = ui.scope(|ui| stop_sharing(ui, &st, &mut acts)).response.rect;
                    });
                });
                row
            };
            let row = frame(vec![]);
            assert_eq!(row.height() > 20.0, there, "{row:?}");
            let button = |pressed| Event::PointerButton { pos: row.center(), button: PointerButton::Primary, pressed, modifiers: Default::default() };
            for e in [Event::PointerMoved(row.center()), button(true), button(false)] {
                frame(vec![e]);
            }
            assert_eq!(acts.len(), there as usize);
            assert!(acts.iter().all(|a| matches!(a, Act::StopScreen)));
        }
    }

    /// And every menu that's about me has it: my name in a voice channel and over what I wrote (`person_options` is both), my name in the member list, my tile and my share's in the call, and the
    /// share button's.
    #[test]
    fn every_menu_of_mine_can_end_my_share() {
        let (app, stage) = (include_str!("app.rs"), include_str!("stage.rs"));
        for (file, from, to) in [
            (app, "pub(crate) fn person_options(", "if !me {"),
            (app, "pub(crate) fn share_menu_items(", "\n}\n"),
            (app, "(Open till it's clicked outside of, as the voice channels' is", "make_sure_menu"),
            (stage, "(Ticking your own Mute or Deafen leaves the menu open, like Discord.)", "Act::StreamVolume"),
        ] {
            let menu = &file[file.find(from).unwrap_or_else(|| panic!("no more {from}"))..];
            let menu = &menu[..menu.find(to).unwrap_or_else(|| panic!("no more {to}"))];
            assert!(menu.contains("stop_sharing(ui, st, acts)"), "{from}");
        }
        let mine = &app[app.find("pub(crate) fn voice_person_menu(").unwrap()..];
        assert!(mine[..mine.find("\n    }\n").unwrap()].contains("self.person_options("), "my name in a voice channel");
    }

    #[test]
    fn reports_the_list_has_no_room_for_are_said() {
        let one = crate::dialogs::unlisted_words(1);
        assert!(one.starts_with("1 more report waiting on the server didn't fit in this list. It comes as room is made: "), "{one}");
        assert!(one.ends_with("approve or reject the new ones here, and mark approved ones that are dealt with as fixed or rejected."));
        assert!(crate::dialogs::unlisted_words(3).starts_with("3 more reports waiting on the server didn't fit in this list. They come as room is made: "));
    }

    #[test]
    fn invite_links_are_told_apart_from_other_links() {
        let fp = pyr_proto::b64::encode(&[7u8; 9]);
        assert!(super::is_invite(&format!("pyr://2.24.121.231/abc/{fp}")));
        assert!(super::is_invite(&format!("PYR://2.24.121.231/abc/{fp}")));
        assert!(super::is_invite(&format!("https://pyr.gg/#n=Camp&join=2.24.121.231/abc/{fp}")));
        assert!(!super::is_invite("https://pyr.gg/"));
        assert!(!super::is_invite(&format!("https://example.com/#join=2.24.121.231/abc/{fp}")));
        assert!(!super::is_invite("pyr://not-a-link"));
        // Made before the rename.
        use pyr_proto::legacy::{SCHEME, WEB_INVITE};
        assert!(super::is_invite(&format!("{SCHEME}2.24.121.231/abc/{fp}")));
        assert!(super::is_invite(&format!("{WEB_INVITE}#n=Camp&join=2.24.121.231/abc/{fp}")));
        // Short links, like Discord's (pyr.gg's own pages aren't invites).
        assert!(super::is_invite("https://pyr.gg/qrslmnov") && super::is_invite("pyr.gg/invite/brethren"));
        assert!(!super::is_invite("https://pyr.gg/download") && !super::is_invite("https://pyr.gg/latest.json"));
    }
}

/// (0.16.23) On Linux Alt with a letter is a shortcut, not the letter: Alt + M, set to mute, typed an
/// "m" too in the box you were in. (AltGr, which does type, isn't Alt there.)
#[cfg(any(target_os = "linux", test))]
fn alt_types_nothing(events: &mut Vec<egui::Event>, alt: bool) {
    if alt {
        events.retain(|e| !matches!(e, egui::Event::Text(_)));
    }
}

/// (0.16.23) The keys pressed in Pyr's own window among `events`, each with what's held with it, as
/// the shortcuts name them ("LControl+F9"). egui doesn't tell the sides apart (they're the left ones
/// here), nor the number pad's digits from the row's.
#[cfg(any(target_os = "linux", test))]
fn combos_pressed(events: &[egui::Event]) -> Vec<String> {
    use egui::{Event, Key};
    let name = |k: Key| -> Option<String> {
        let digits = [Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
        if let Some(d) = digits.iter().position(|x| *x == k) {
            return Some(format!("Key{d}"));
        }
        Some(
            match k {
                Key::ArrowDown => "Down",
                Key::ArrowLeft => "Left",
                Key::ArrowRight => "Right",
                Key::ArrowUp => "Up",
                Key::Comma => "Comma",
                Key::Backslash => "BackSlash",
                Key::Slash => "Slash",
                Key::OpenBracket => "LeftBracket",
                Key::CloseBracket => "RightBracket",
                Key::Backtick => "Grave",
                Key::Minus => "Minus",
                Key::Period => "Dot",
                Key::Equals => "Equal",
                Key::Semicolon => "Semicolon",
                Key::Quote => "Apostrophe",
                // (Letters, F1 on, Escape, Tab, Enter, Home...: the same in both.)
                k => k.name(),
            }
            .to_string(),
        )
        .filter(|n| pyr_engine::hotkey::parse_combo(n).is_some())
    };
    let with = |m: &egui::Modifiers, key: String| -> String {
        let held = [(m.alt, "LAlt"), (m.ctrl, "LControl"), (m.shift, "LShift")];
        held.iter().filter(|(on, _)| *on).map(|(_, n)| n.to_string()).chain([key]).collect::<Vec<_>>().join("+")
    };
    events
        .iter()
        .filter_map(|e| match e {
            // (By its place on the keyboard, as they're read everywhere else on Linux.)
            Event::Key { key, physical_key, pressed: true, repeat: false, modifiers } => Some(with(modifiers, name(physical_key.unwrap_or(*key))?)),
            // (egui hears these as what they do.)
            Event::Copy => Some("LControl+C".into()),
            Event::Cut => Some("LControl+X".into()),
            Event::Paste(_) => Some("LControl+V".into()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod combos_pressed_tests {
    use eframe::egui::{Event, Key, Modifiers};

    /// Alt + M is the shortcut it's set to, and no "m" in the box; M alone is typed, and what's pasted
    /// or composed stays.
    #[test]
    fn alt_with_a_letter_types_nothing() {
        let key = Event::Key { key: Key::M, physical_key: Some(Key::M), pressed: true, repeat: false, modifiers: Modifiers::ALT };
        let mut events = vec![key.clone(), Event::Text("m".into()), Event::Paste("hi".into())];
        super::alt_types_nothing(&mut events, true);
        assert_eq!(events, [key.clone(), Event::Paste("hi".into())]);
        assert_eq!(super::combos_pressed(&events), ["LAlt+M", "LControl+V"]);
        let mut events = vec![key, Event::Text("m".into())];
        super::alt_types_nothing(&mut events, false);
        assert_eq!(events.len(), 2);
    }

    /// Every key Pyr's window hears is one the shortcuts know, by the name X11's reader gives it.
    #[test]
    fn keys_in_pyrs_window_are_named_as_the_shortcuts_name_them() {
        let press = |key, physical_key, modifiers| Event::Key { key, physical_key, pressed: true, repeat: false, modifiers };
        let one = |e: Event| super::combos_pressed(&[e]).pop();
        assert_eq!(one(press(Key::F9, Some(Key::F9), Modifiers::NONE)).as_deref(), Some("F9"));
        assert_eq!(one(press(Key::F9, None, Modifiers::CTRL | Modifiers::SHIFT | Modifiers::ALT)).as_deref(), Some("LAlt+LControl+LShift+F9"));
        // (An AZERTY keyboard's A is where Q is.)
        assert_eq!(one(press(Key::A, Some(Key::Q), Modifiers::NONE)).as_deref(), Some("Q"));
        assert_eq!(one(press(Key::Num7, Some(Key::Num7), Modifiers::NONE)).as_deref(), Some("Key7"));
        assert_eq!(one(Event::Copy).as_deref(), Some("LControl+C"));
        assert_eq!(one(Event::Key { key: Key::F9, physical_key: None, pressed: true, repeat: true, modifiers: Modifiers::NONE }), None, "held down");
        assert_eq!(one(Event::Key { key: Key::F9, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE }), None, "let go");
        // All that egui has and X11's keymap too: one name each, and known.
        let mut names: Vec<String> = Key::ALL.iter().filter_map(|k| one(press(*k, Some(*k), Modifiers::NONE))).collect();
        assert!(names.iter().all(|n| pyr_engine::hotkey::parse_combo(n).is_some()));
        for want in ["Escape", "Tab", "Backspace", "Enter", "Space", "Insert", "Delete", "Home", "End", "PageUp", "PageDown", "Up", "Grave", "Dot", "Key0", "Z", "F20"] {
            assert!(names.iter().any(|n| n == want), "{want}: {names:?}");
        }
        let n = names.len();
        names.sort();
        names.dedup();
        assert_eq!((names.len(), n), (82, 82), "{names:?}");
    }
}

/// Push to talk's key (`hotkey::KEY_CHOICES`' names) held, as Pyr's own window has it. egui knows
/// Ctrl, Alt and Shift but not which side, and not Caps Lock.
#[cfg(target_os = "linux")]
pub(crate) fn ptt_held_here(i: &egui::InputState, key: &str) -> bool {
    use egui::{Key, PointerButton};
    let k = |k: Key| i.key_down(k);
    match key {
        "Grave" => k(Key::Backtick),
        "Space" => k(Key::Space),
        "Tab" => k(Key::Tab),
        "V" => k(Key::V),
        "B" => k(Key::B),
        "T" => k(Key::T),
        "F8" => k(Key::F8),
        "F9" => k(Key::F9),
        "F10" => k(Key::F10),
        "F13" => k(Key::F13),
        "F14" => k(Key::F14),
        "F15" => k(Key::F15),
        "LControl" | "RControl" => i.modifiers.ctrl,
        "LAlt" | "RAlt" => i.modifiers.alt,
        "LShift" | "RShift" => i.modifiers.shift,
        "Mouse4" => i.pointer.button_down(PointerButton::Extra1),
        "Mouse5" => i.pointer.button_down(PointerButton::Extra2),
        _ => false,
    }
}
