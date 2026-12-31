//! Control-plane messages.
//!
//! The client opens one bidirectional QUIC stream right after connecting. Both sides then
//! exchange length-prefixed JSON frames (see [`crate::framing`]):
//!
//! * client → server: [`ClientFrame`] `{ id, req }` — `id` is echoed back in the reply
//!   (`id = 0` means "no reply wanted").
//! * server → client: [`ServerFrame`] `{ re, ev }` — `re` is the request id this event answers,
//!   or `0` for pushed events.

use serde::{Deserialize, Serialize};

/// A user is identified by their Ed25519 public key (base64url, 43 chars).
pub type UserId = String;
pub type ChannelId = i64;
pub type MessageId = i64;
/// Server-assigned id of one voice session (one person in one voice channel).
pub type SessionId = u32;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    #[default]
    Text,
    Voice,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Channel {
    pub id: ChannelId,
    pub kind: ChannelKind,
    pub name: String,
    #[serde(default)]
    pub topic: String,
    #[serde(default)]
    pub position: i32,
    /// Its newest message, in `Ready` (so what came while you were away shows as unread).
    /// Servers before 0.6.4 don't send it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_message: Option<MessageId>,
    /// Who wrote it (your own last message isn't unread).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_from: Option<UserId>,
    /// Only people with one of `view_roles` can see it (and admins and the owner, always),
    /// like Discord's private channels ([`PRIVATE_CHANNELS_FEATURE`]). Nobody else is even
    /// told it's there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub view_roles: Vec<RoleId>,
    /// Only people with one of `post_roles` can send messages in it (and admins and the owner);
    /// everyone who can see it can still read it and react.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub read_only: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub post_roles: Vec<RoleId>,
}

impl Channel {
    /// Whether someone (an admin or not, with these roles) can see it.
    pub fn visible_to(&self, admin: bool, roles: &[RoleId]) -> bool {
        admin || !self.private || self.view_roles.iter().any(|r| roles.contains(r))
    }

    /// Whether they can send messages in it (seeing it, and allowed to post).
    pub fn postable_by(&self, admin: bool, roles: &[RoleId]) -> bool {
        self.visible_to(admin, roles) && (admin || !self.read_only || self.post_roles.iter().any(|r| roles.contains(r)))
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    #[default]
    Member,
    Admin,
    Owner,
}

impl Role {
    pub fn is_admin(self) -> bool {
        self >= Role::Admin
    }
    pub fn as_i64(self) -> i64 {
        match self {
            Role::Member => 0,
            Role::Admin => 1,
            Role::Owner => 2,
        }
    }
    pub fn from_i64(v: i64) -> Role {
        match v {
            2 => Role::Owner,
            1 => Role::Admin,
            _ => Role::Member,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Member {
    pub user_id: UserId,
    pub name: String,
    pub role: Role,
    pub online: bool,
    #[serde(default)]
    pub joined_at: i64,
    /// Custom roles (see [`RoleDef`]) this member has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<RoleId>,
    /// Profile picture: the id of a file on the server (see [`FILES_FEATURE`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    /// Away from the keyboard ([`IDLE_FEATURE`]): online, but every Pyr they're connected
    /// from has gone a while without a key or the mouse (or they said they're idle). Shown as
    /// a moon, like Discord's Idle.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub idle: bool,
    /// A bot, like Claude through the Claude connector ([`BOTS_FEATURE`]): shown with a BOT tag.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bot: bool,
    /// Do Not Disturb ([`DND_FEATURE`]): they said so on a Pyr they're connected from. Shown
    /// as a red dot with a line through it, like Discord's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dnd: bool,
    /// They walked away and said so with their AFK key ([`AFK_KEY_FEATURE`]); idle too, for
    /// apps that don't know it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub afk: bool,
    /// What they say is going on ([`CUSTOM_STATUS_FEATURE`]), while they're online.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<CustomStatus>,
}

/// A custom status, like Discord's ([`CUSTOM_STATUS_FEATURE`]): a few words, and emoji.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CustomStatus {
    pub text: String,
    /// When it goes by itself (ms since 1970); none: when they take it away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
}

/// The longest custom status, in characters.
pub const CUSTOM_STATUS_MAX: usize = 128;

impl CustomStatus {
    /// One as it may be shown: its words on one line, nothing unseen in them, not too long, and an emoji
    /// made of several whole. None: there's nothing left to say.
    pub fn new(text: &str, until: Option<i64>) -> Option<CustomStatus> {
        // (A line's end is a space between its words, not nothing.)
        let line: String = text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
        clean_name_with_emoji(&line, CUSTOM_STATUS_MAX).map(|text| CustomStatus { text, until })
    }

    /// Whether it still stands at `now` (ms since 1970).
    pub fn stands(&self, now: i64) -> bool {
        self.until.is_none_or(|t| now < t)
    }
}

impl Member {
    /// What they say is going on, while it stands and they're online.
    pub fn saying(&self, now: i64) -> Option<&str> {
        self.custom.as_ref().filter(|c| self.online && c.stands(now)).map(|c| c.text.as_str())
    }
}

pub type RoleId = i64;

/// "I made sure this is them" (see [`VOUCHES_FEATURE`]), signed by whoever says it: a server
/// keeps vouches and passes them on, but can't make one up.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Vouch {
    pub by: UserId,
    #[serde(rename = "for")]
    pub for_uid: UserId,
    #[serde(with = "crate::b64::bytes")]
    pub sig: Vec<u8>,
}

/// The most vouches one person keeps on a server, and the most people asked about at once.
pub const MAX_VOUCHES: usize = 500;
pub const MAX_VOUCHES_ASKED: usize = 200;

impl Vouch {
    fn message(by: &str, for_uid: &str) -> Vec<u8> {
        let mut m = b"ingle-vouch-v1\0".to_vec();
        for p in [by.as_bytes(), for_uid.as_bytes()] {
            m.extend_from_slice(&(p.len() as u16).to_be_bytes());
            m.extend_from_slice(p);
        }
        m
    }

    /// Mine, for someone I made sure of.
    pub fn new(identity: &crate::crypto::Identity, for_uid: &str) -> Vouch {
        let by = identity.user_id();
        let sig = identity.sign(&Vouch::message(&by, for_uid)).to_vec();
        Vouch { by, for_uid: for_uid.to_string(), sig }
    }

    /// Signed by who it says, and not for themselves.
    pub fn valid(&self) -> bool {
        self.by != self.for_uid && crate::crypto::verify(&self.by, &Vouch::message(&self.by, &self.for_uid), &self.sig)
    }
}

/// What a custom role allows (bits of [`RoleDef::perms`]). Admins and the owner can do
/// everything; everyone can chat, react, join voice and create invites.
pub mod perm {
    pub const MANAGE_CHANNELS: u64 = 1 << 0;
    pub const KICK: u64 = 1 << 1;
    pub const BAN: u64 = 1 << 2;
    /// Delete other people's messages.
    pub const MANAGE_MESSAGES: u64 = 1 << 3;
    /// Create, edit and hand out roles below your own highest one.
    pub const MANAGE_ROLES: u64 = 1 << 4;
    /// Rename the server and change its description.
    pub const MANAGE_SERVER: u64 = 1 << 5;
    /// Ping everyone with @everyone or @here.
    pub const MENTION_EVERYONE: u64 = 1 << 6;
    /// Add and remove the server's own emoji and soundboard sounds.
    pub const MANAGE_EMOJI: u64 = 1 << 7;
    /// Server mute people in voice (`ServerMute`): nobody hears them until someone who can
    /// do this unmutes them.
    pub const MUTE_MEMBERS: u64 = 1 << 8;
    /// Server deafen people in voice (`ServerDeafen`): they hear nobody until someone who can
    /// do this undeafens them (they can still talk: that's `MUTE_MEMBERS`).
    pub const DEAFEN_MEMBERS: u64 = 1 << 9;
    /// Move people in voice from one voice channel to another (`MoveMember`, dragging them,
    /// like Discord's; servers since 0.12.0, [`super::MOVE_FEATURE`]).
    pub const MOVE_MEMBERS: u64 = 1 << 10;
    /// See the server's audit log (`AuditLog`, servers since 0.16.15, [`super::AUDIT_FEATURE`]):
    /// who changed what, and when. The owner and admins always can.
    pub const VIEW_AUDIT_LOG: u64 = 1 << 11;
    pub const ALL: u64 = MANAGE_CHANNELS
        | KICK
        | BAN
        | MANAGE_MESSAGES
        | MANAGE_ROLES
        | MANAGE_SERVER
        | MENTION_EVERYONE
        | MANAGE_EMOJI
        | MUTE_MEMBERS
        | DEAFEN_MEMBERS
        | MOVE_MEMBERS
        | VIEW_AUDIT_LOG;
    /// (bit, short name, what it means) for settings screens.
    pub const LIST: [(u64, &str, &str); 12] = [
        (MANAGE_CHANNELS, "Manage channels", "Create, rename and delete channels."),
        (MANAGE_MESSAGES, "Manage messages", "Delete other people's messages."),
        (KICK, "Kick members", "Remove people (they can come back with an invite)."),
        (BAN, "Ban members", "Remove people for good."),
        (MUTE_MEMBERS, "Mute members", "Server mute people in voice: nobody hears them until someone who can do this unmutes them."),
        (DEAFEN_MEMBERS, "Deafen members", "Server deafen people in voice: they can't hear anyone until someone who can do this undeafens them (they can still talk)."),
        (MOVE_MEMBERS, "Move members", "Drag people in voice from one voice channel to another."),
        (MANAGE_ROLES, "Manage roles", "Create and edit roles, and give people roles below their own highest role."),
        (MANAGE_SERVER, "Manage server", "Rename the server and change its description."),
        (MENTION_EVERYONE, "Mention @everyone", "Ping the whole server with @everyone or @here."),
        (MANAGE_EMOJI, "Manage emoji, GIFs and sounds", "Upload and remove the server's own emoji, GIFs and soundboard sounds."),
        (VIEW_AUDIT_LOG, "View audit log", "See the server's audit log: who changed its channels, roles, members, invites, emoji and settings, and when."),
    ];
}

/// A custom role, like Discord's: a name and color, what it allows, and its place in the
/// order (higher `position` ranks higher).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RoleDef {
    pub id: RoleId,
    pub name: String,
    /// 0xRRGGBB; 0 means no color.
    pub color: u32,
    pub position: i32,
    pub perms: u64,
    /// Members with this role are listed in their own group.
    #[serde(default)]
    pub hoist: bool,
}

/// An image or GIF attached to a message. The bytes live on the server; fetch them with a
/// file stream (see [`FILES_FEATURE`]).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Attachment {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub size: u64,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    /// A file sent in a direct message ([`DM_FILES_FEATURE`]), not a picture: how many parts
    /// it came in (never sent: what the app made of its message).
    #[serde(skip)]
    pub parts: u32,
    /// Such a file the server doesn't keep any more (files are kept [`DM_FILE_DAYS`] days)
    /// (never sent).
    #[serde(skip)]
    pub expired: bool,
}

/// Server features newer than protocol v1, listed in `Ready::features`. A client only uses
/// a feature the server lists, so newer apps work with older servers and the other way
/// round.
pub const ROLES_FEATURE: &str = "roles";
/// File streams: attachments and profile pictures.
pub const FILES_FEATURE: &str = "files";
pub const AVATARS_FEATURE: &str = "avatars";
/// Direct messages between two members ([`Dm`]).
pub const DMS_FEATURE: &str = "dms";
/// A picture for the server (`ServerInfo::icon`, set with `SetServerIcon`).
pub const ICONS_FEATURE: &str = "server_icon";
/// The server's own emoji (`ServerInfo::emojis`, `AddEmoji`, `RemoveEmoji`).
pub const EMOJI_FEATURE: &str = "custom_emoji";
/// Server GIFs ([`ServerGif`], 0.8.0): `AddGif` keeps an uploaded picture as one of the
/// server's GIFs (needs Manage emoji, GIFs and sounds), `RemoveGif` and `RenameGif` change them,
/// and `ServerInfo::gifs` lists them for everyone.
pub const GIFS_FEATURE: &str = "server_gifs";
/// Friends and blocking ([`Relation`]).
pub const FRIENDS_FEATURE: &str = "friends";
/// The owner's app can download everything the server keeps (`FileRequest::Backup`), so the
/// server can be put back as it was on another machine.
pub const BACKUP_FEATURE: &str = "backup";
/// GIF search for everyone in the server, with a GIPHY key only the owner sets
/// (`ServerInfo::giphy_key`, `SetGiphyKey`).
pub const GIPHY_FEATURE: &str = "giphy";
/// GIF search from KLIPY too, with a KLIPY app key only the owner sets
/// (`ServerInfo::klipy_key`, `SetKlipyKey`). Each app searches KLIPY itself (KLIPY wants
/// requests to come from people's own apps), in its own tab, never mixed with GIPHY's.
pub const KLIPY_FEATURE: &str = "klipy";
/// Pyr bug reports: anyone's app can send one (`ReportBug`, instead of logging in) when
/// the owner collects them here (`ServerInfo::bug_reports`); the owner reviews them
/// (`ListBugs`, `SetBugStatus`).
pub const BUGS_FEATURE: &str = "bug_reports";
/// Each channel in `Ready` comes with its newest message (`Channel::last_message`), so what
/// came while you were away shows as unread.
pub const CHANNEL_NEWEST_FEATURE: &str = "channel_newest";
/// Plugins for the Pyr Library: anyone's app can send one in (`SubmitPlugin`, instead of
/// logging in) when the owner collects them here (`ServerInfo::plugin_submissions`); the
/// owner reviews them (`ListPluginSubmissions`, `GetPluginSubmission`,
/// `SetPluginSubmissionStatus`). Nothing sent in is built or listed until then.
pub const PLUGINS_FEATURE: &str = "plugin_submissions";
/// The soundboard: the server's own sounds (`ServerInfo::sounds`, `AddSound`, `EditSound`,
/// `RemoveSound`; files uploaded as [`FileKind::Sound`]), and sounds played in voice channels
/// (`PlaySound`, heard by everyone there as `SoundPlayed`).
pub const SOUNDBOARD_FEATURE: &str = "soundboard";
/// Moderators can server mute and server deafen people in voice (`ServerMute`,
/// `ServerDeafen`; [`perm::MUTE_MEMBERS`], [`perm::DEAFEN_MEMBERS`];
/// `VoiceParticipant::server_mute`, `server_deaf`).
pub const VOICE_MOD_FEATURE: &str = "voice_moderation";
/// Calls in direct messages, like Discord's: `VoiceJoin` takes a direct message's id (for its
/// two people, while neither has blocked the other). Its call is seen only by those two
/// (`Ready::voice`, `VoiceUpserted`, `VoiceRemoved`), a moderator's server mute or deafen
/// doesn't reach it, and blocking ends it. `Ring` rings the other person (`Ringing`), and
/// `DeclineCall` says no (`CallDeclined`).
pub const DM_CALLS_FEATURE: &str = "dm_calls";
/// Channels only some roles can see, or post in ([`Channel::private`], [`Channel::read_only`],
/// `SetChannelAccess`), like Discord's channel permissions. The server sends each member only
/// the channels they can see (and what's said in them).
pub const PRIVATE_CHANNELS_FEATURE: &str = "private_channels";
/// Group conversations ([`Group`]), like Discord's group DMs: up to [`MAX_GROUP`] people, with
/// a chat and a call only they see. Made with `CreateGroup`, grown with `AddToGroup`, left with
/// `LeaveGroup`, named with `RenameGroup`; calls work as in direct messages
/// ([`DM_CALLS_FEATURE`]). Only apps that say they know groups (`Login::caps` has
/// [`GROUPS_CAP`]) are told about them.
pub const GROUPS_FEATURE: &str = "groups";
/// Idle, like Discord's: `SetIdle` says a connection's Pyr has gone a while without a key or
/// the mouse (or its person said they're idle), and `Member::idle` shows who's idle on every
/// Pyr they're connected from (sent again as `MemberUpserted` when it changes).
pub const IDLE_FEATURE: &str = "idle";
/// (0.13.28) `SetIdle::away` tells being away (no key, no mouse and nothing said for
/// [`AWAY_AFTER_SECS`]) from Idle set by hand, which shows the same moon. Only away counts for
/// the AFK channel, and only from when someone came into their voice channel.
pub const AWAY_FEATURE: &str = "idle_away";
/// How long without a key, the mouse or a word in a call before a Pyr says its person is away
/// (and idle), like Discord's five minutes.
pub const AWAY_AFTER_SECS: u64 = 5 * 60;
/// Do Not Disturb, like Discord's: `SetDnd` says a connection's person doesn't want to be
/// disturbed (or does again), and `Member::dnd` shows it while any of their Pyrs says so
/// (sent again as `MemberUpserted` when it changes). (0.8.0)
pub const DND_FEATURE: &str = "dnd";
/// Invisible, like Discord's (0.16.20): while any of someone's Pyrs says so (`Login::invisible`
/// as it logs in, then `SetInvisible`), everyone sees them as offline (`Member::online`, `idle`
/// and `dnd` all false, sent again as `MemberUpserted` when it changes), and they're not counted
/// among the people online. They can still do everything.
pub const INVISIBLE_FEATURE: &str = "invisible";
/// Custom statuses, like Discord's (0.16.25 servers): `Request::SetCustomStatus` says what's going on with
/// me, shown to everyone as [`Member::custom`] while I'm online (sent again as `MemberUpserted` when it
/// changes). Each of my Pyrs says its own as it comes in; the last one set is the one shown.
pub const CUSTOM_STATUS_FEATURE: &str = "custom_status";
/// AFK by the AFK key (0.16.22 servers): `Request::SayAfk`, shown as [`Member::afk`] until they
/// press a key or click (and as idle to apps that don't know it).
pub const AFK_KEY_FEATURE: &str = "afk_key";
/// Bots as members, like Discord's: someone who can manage the server makes a bot invite
/// (`CreateBotInvite`; its code starts with [`BOT_INVITE_PREFIX`]), and whatever joins with it
/// is a bot ([`Member::bot`]): it sees and writes where its roles let it, like anyone, but
/// can't join voice, have conversations or friends, make invites, or be made an admin.
pub const BOTS_FEATURE: &str = "bots";
/// How a bot invite's code starts (an everyday invite's never does).
pub const BOT_INVITE_PREFIX: &str = "bot-";
/// Making sure people are who they say ([`crate::handshake`]): `Handshake` passes a message
/// on to another member's Pyr (`Event::Handshake`, on each of their connections) while
/// they're online here, unless one of them blocked the other. The server never reads it.
pub const HANDSHAKE_FEATURE: &str = "handshake";
/// Vouches ([`Vouch`]): `SetVouches` keeps mine (for people who are members here), and
/// `GetVouches` gets the ones made by the people asked about.
pub const VOUCHES_FEATURE: &str = "vouches";
/// `GetVouchesForMe`: the vouches for me (who made sure it's me), for the shield by my own
/// name (0.8.0).
pub const VOUCHES_FOR_ME_FEATURE: &str = "vouches-for-me";
/// Invites like Discord's (0.8.0): `CreateInvite { reuse }` hands back an invite of mine with
/// the same settings instead of making another, `ListInvites` shows the ones that still work
/// (everyone's to those who can manage the server, one's own to the rest) and `RevokeInvite`
/// takes one back. Short links: the server lists its invites at pyr.gg, so they open as
/// `https://pyr.gg/<code>` (`InviteCreated::short`, see [`crate::directory`]); the owner can
/// give the community its own code (`SetVanity`) or turn short links off (`SetShortLinks`).
pub const INVITES_FEATURE: &str = "invites";
/// The server keeps an audit log (0.16.15, like Discord's): `AuditLog` reads it, for the owner,
/// admins and roles with [`perm::VIEW_AUDIT_LOG`].
pub const AUDIT_FEATURE: &str = "audit_log";
/// How many audit log entries `AuditLog` answers with at a time.
pub const AUDIT_PAGE: usize = 50;
/// How long the server keeps its audit log (days), as Discord keeps its for 45: a little longer.
pub const AUDIT_KEEP_DAYS: i64 = 90;

/// What was done, for the audit log ([`AUDIT_FEATURE`]). Kept and sent by its name
/// ("channel_create"...); one a newer server keeps that this app doesn't know reads as
/// `Unknown`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AuditAction {
    ServerUpdate,
    ServerIcon,
    ServerSetting,
    ChannelCreate,
    ChannelUpdate,
    ChannelMove,
    ChannelAccess,
    ChannelDelete,
    InviteCreate,
    InviteRevoke,
    BotInvite,
    MemberKick,
    MemberBan,
    MemberRank,
    MemberRoles,
    MemberMute,
    MemberDeafen,
    MemberMove,
    RoleCreate,
    RoleUpdate,
    RoleDelete,
    MessageDelete,
    EmojiAdd,
    EmojiRename,
    EmojiRemove,
    GifAdd,
    GifRename,
    GifRemove,
    SoundAdd,
    SoundEdit,
    SoundRemove,
    BugReview,
    SubmissionReview,
    #[serde(other)]
    Unknown,
}

impl AuditAction {
    /// Every kind, in the order the audit log's filter lists them.
    pub const ALL: [AuditAction; 33] = [
        AuditAction::ServerUpdate,
        AuditAction::ServerIcon,
        AuditAction::ServerSetting,
        AuditAction::ChannelCreate,
        AuditAction::ChannelUpdate,
        AuditAction::ChannelMove,
        AuditAction::ChannelAccess,
        AuditAction::ChannelDelete,
        AuditAction::InviteCreate,
        AuditAction::InviteRevoke,
        AuditAction::BotInvite,
        AuditAction::MemberKick,
        AuditAction::MemberBan,
        AuditAction::MemberRank,
        AuditAction::MemberRoles,
        AuditAction::MemberMute,
        AuditAction::MemberDeafen,
        AuditAction::MemberMove,
        AuditAction::RoleCreate,
        AuditAction::RoleUpdate,
        AuditAction::RoleDelete,
        AuditAction::MessageDelete,
        AuditAction::EmojiAdd,
        AuditAction::EmojiRename,
        AuditAction::EmojiRemove,
        AuditAction::GifAdd,
        AuditAction::GifRename,
        AuditAction::GifRemove,
        AuditAction::SoundAdd,
        AuditAction::SoundEdit,
        AuditAction::SoundRemove,
        AuditAction::BugReview,
        AuditAction::SubmissionReview,
    ];

    /// Its name as kept and sent ("channel_create").
    pub fn key(self) -> String {
        serde_json::to_value(self).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
    }

    pub fn from_key(k: &str) -> AuditAction {
        serde_json::from_value(serde_json::Value::String(k.to_string())).unwrap_or(AuditAction::Unknown)
    }

    /// What someone did, after their name: "created the channel", "banned".
    pub fn words(self) -> &'static str {
        match self {
            AuditAction::ServerUpdate => "changed the server's name or description",
            AuditAction::ServerIcon => "changed the server's icon",
            AuditAction::ServerSetting => "changed a server setting:",
            AuditAction::ChannelCreate => "created the channel",
            AuditAction::ChannelUpdate => "changed the channel",
            AuditAction::ChannelMove => "moved the channel",
            AuditAction::ChannelAccess => "changed who can see or post in",
            AuditAction::ChannelDelete => "deleted the channel",
            AuditAction::InviteCreate => "made an invite",
            AuditAction::InviteRevoke => "took back an invite",
            AuditAction::BotInvite => "made an invite for a bot",
            AuditAction::MemberKick => "kicked",
            AuditAction::MemberBan => "banned",
            AuditAction::MemberRank => "changed the rank of",
            AuditAction::MemberRoles => "changed the roles of",
            AuditAction::MemberMute => "server muted",
            AuditAction::MemberDeafen => "server deafened",
            AuditAction::MemberMove => "moved",
            AuditAction::RoleCreate => "created the role",
            AuditAction::RoleUpdate => "changed the role",
            AuditAction::RoleDelete => "deleted the role",
            AuditAction::MessageDelete => "deleted a message by",
            AuditAction::EmojiAdd => "added the emoji",
            AuditAction::EmojiRename => "renamed the emoji",
            AuditAction::EmojiRemove => "removed the emoji",
            AuditAction::GifAdd => "added the GIF",
            AuditAction::GifRename => "renamed the GIF",
            AuditAction::GifRemove => "removed the GIF",
            AuditAction::SoundAdd => "added the sound",
            AuditAction::SoundEdit => "changed the sound",
            AuditAction::SoundRemove => "removed the sound",
            AuditAction::BugReview => "reviewed the report",
            AuditAction::SubmissionReview => "reviewed the app or skin",
            AuditAction::Unknown => "did something this Pyr doesn't know yet",
        }
    }

    /// Its name in the filter ("Channel deleted").
    pub fn name(self) -> &'static str {
        match self {
            AuditAction::ServerUpdate => "Server renamed or described",
            AuditAction::ServerIcon => "Server icon changed",
            AuditAction::ServerSetting => "Server setting changed",
            AuditAction::ChannelCreate => "Channel created",
            AuditAction::ChannelUpdate => "Channel changed",
            AuditAction::ChannelMove => "Channel moved",
            AuditAction::ChannelAccess => "Channel access changed",
            AuditAction::ChannelDelete => "Channel deleted",
            AuditAction::InviteCreate => "Invite made",
            AuditAction::InviteRevoke => "Invite taken back",
            AuditAction::BotInvite => "Bot invite made",
            AuditAction::MemberKick => "Member kicked",
            AuditAction::MemberBan => "Member banned",
            AuditAction::MemberRank => "Member made admin or member",
            AuditAction::MemberRoles => "Member's roles changed",
            AuditAction::MemberMute => "Member server muted",
            AuditAction::MemberDeafen => "Member server deafened",
            AuditAction::MemberMove => "Member moved in voice",
            AuditAction::RoleCreate => "Role created",
            AuditAction::RoleUpdate => "Role changed",
            AuditAction::RoleDelete => "Role deleted",
            AuditAction::MessageDelete => "Message deleted",
            AuditAction::EmojiAdd => "Emoji added",
            AuditAction::EmojiRename => "Emoji renamed",
            AuditAction::EmojiRemove => "Emoji removed",
            AuditAction::GifAdd => "GIF added",
            AuditAction::GifRename => "GIF renamed",
            AuditAction::GifRemove => "GIF removed",
            AuditAction::SoundAdd => "Sound added",
            AuditAction::SoundEdit => "Sound changed",
            AuditAction::SoundRemove => "Sound removed",
            AuditAction::BugReview => "Bug report reviewed",
            AuditAction::SubmissionReview => "App or skin reviewed",
            AuditAction::Unknown => "Something else",
        }
    }
}

/// One thing that changed in an audit log entry: what, and how it was and is.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AuditChange {
    pub what: String,
    #[serde(default)]
    pub before: String,
    #[serde(default)]
    pub after: String,
}

impl AuditChange {
    pub fn new(what: &str, before: impl Into<String>, after: impl Into<String>) -> AuditChange {
        AuditChange { what: what.to_string(), before: before.into(), after: after.into() }
    }
}

/// One line of the audit log ([`AUDIT_FEATURE`]): who did what, to what, and when.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AuditEntry {
    pub id: i64,
    /// When (ms since the epoch).
    pub at: i64,
    /// Who did it.
    pub by: UserId,
    /// Their name when they did it (for one who's gone from the server since).
    #[serde(default)]
    pub by_name: String,
    pub action: AuditAction,
    /// What it was done to: a channel's, role's or member's id (as text), an invite's code, an
    /// emoji's, GIF's or sound's id; empty for the server itself.
    #[serde(default)]
    pub target: String,
    /// Its name when it was done (so a channel deleted since still reads as it was).
    #[serde(default)]
    pub target_name: String,
    /// What changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<AuditChange>,
}
/// Poker tables on the server (`Request::Poker`, `Event::Poker`): Hold'em and Omaha with
/// play chips, against each other and bots, dealt by the server with a shuffle every player's
/// Pyr adds to and can check (see `pyr_poker`).
pub const POKER_FEATURE: &str = "poker";
/// Channels can be dragged into any order by anyone with Manage channels
/// ([`Request::MoveChannel`]; servers since 0.9.1).
pub const CHANNEL_ORDER_FEATURE: &str = "channel_order";
/// End-to-end encrypted messages ([`crate::sealed`], 0.9): everything written in channels,
/// direct messages and groups is sent `sealed`, with its pictures as [`FileKind::Sealed`]
/// uploads; the server keeps message keys (`PublishMessageKey`), tells who can read where
/// (`ChannelReaders`), and keeps and passes on the conversation keys people give each other
/// (`ShareKeys`, `GetKeys`, `KeyShares`, `KeysWanted`). It takes no unencrypted messages.
pub const SEALED_FEATURE: &str = "sealed_messages";
/// People in the server's voice channels can be moved to another voice channel by anyone with
/// Move members ([`perm::MOVE_MEMBERS`], [`Request::MoveMember`]): the server tells their Pyr
/// to join it ([`Event::MoveTo`]), if it says it can ([`MOVE_CAP`]). Servers since 0.12.0.
pub const MOVE_FEATURE: &str = "move_members";
/// In `Login::caps`: this app joins the voice channel it's moved to ([`Event::MoveTo`], 0.12.0).
pub const MOVE_CAP: &str = "move";
/// The AFK channel (0.13.4 servers): `ServerInfo::afk_channel` and `afk_minutes`, set with
/// `Request::SetAfk`; someone away that long in voice is moved there (`Event::MoveTo`, `by`
/// empty; see [`AWAY_FEATURE`]).
pub const AFK_FEATURE: &str = "afk_channel";
/// The AFK channel is quiet, as Discord's is (0.16.23; [`VoiceParticipant::afk`]): nobody's heard
/// there, and no camera, screen or soundboard sound goes out.
pub const AFK_QUIET_FEATURE: &str = "afk_quiet";
/// What the AFK channel does to whoever's in it is its owner's to pick (0.16.24 servers):
/// [`ServerInfo::afk_does`], set with `Request::SetAfk`.
pub const AFK_DOES_FEATURE: &str = "afk_does";

/// What the AFK channel does to whoever's in it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AfkDoes {
    /// Nobody can talk, and nobody hears anything there, not even people coming and going.
    Deafens,
    /// Nothing: people can talk there, as in any voice channel.
    Nothing,
    /// Nobody can talk there, and cameras, screens and sounds are off, as in Discord's
    /// ([`AFK_QUIET_FEATURE`]). (And whatever a server from after this one says.)
    #[default]
    #[serde(other)]
    Mutes,
}

fn afk_mutes(d: &AfkDoes) -> bool {
    *d == AfkDoes::Mutes
}

/// How long away in voice before the move to the AFK channel, to pick from (minutes); the
/// first is what a server has until its owner picks (0.13.25: an hour; half an hour before).
pub const AFK_MINUTES: [u32; 5] = [60, 15, 30, 120, 5];
/// Drawing on a screen share (0.16.22): someone watching it asks its sharer ([`Request::AskDraw`],
/// where the share takes asking: [`TrackInfo::draw`]), the sharer lets them or not
/// ([`Request::AnswerDraw`]: that person, for as long as both are in the call), and those let
/// ([`TrackInfo::draw_by`]) draw on it ([`Request::Draw`]): the sharer and everyone watching get
/// it ([`Event::Drawn`]). What's drawn is end-to-end encrypted ([`crate::draw`]).
pub const SCREEN_DRAW_FEATURE: &str = "screen_draw";
/// Playing together (0.17.0): the Pyrs in a voice channel tell each other which app made in the
/// Studio they have open, and the app speaks to the others' ([`Request::Play`], [`Event::Played`]).
/// End-to-end encrypted ([`crate::play`]).
pub const PLAY_FEATURE: &str = "play_together";
/// The most people a [`Request::Play`] names.
pub const MAX_PLAY_TO: usize = 100;
/// Inviting someone to the voice channel I'm in (0.13.6): `InviteToVoice` (from inside it), and
/// they get `VoiceInvite` on every Pyr they're on, with a Join.
pub const VOICE_INVITE_FEATURE: &str = "voice_invite";
/// Files of any kind in direct messages and groups, up to [`MAX_DM_FILE_BYTES`] (0.13.13):
/// end-to-end encrypted in parts of [`crate::sealed::DM_FILE_PART_BYTES`], each a `sealed`
/// [`FileRequest::Put`] named [`DM_FILE_NAME`], sent as the message's attachments (and the
/// file itself, with its parts, in the message: [`crate::sealed::SealedFile::parts`]). The
/// server keeps them [`DM_FILE_DAYS`] days.
pub const DM_FILES_FEATURE: &str = "dm-files-2gb";
/// The largest file sent in a direct message or group.
pub const MAX_DM_FILE_BYTES: u64 = 2 << 30;
/// The most parts one file can have (and so attachments a file's message can have).
pub const MAX_DM_FILE_PARTS: usize = 256;
/// What a part of a file in a direct message is called on the server.
pub const DM_FILE_NAME: &str = "dmfile";
/// How long the server keeps a file sent in a direct message.
pub const DM_FILE_DAYS: i64 = 7;
/// Pyr Casino from 0.12.0 on: Reel Row's machines, every game's statistics (`CasinoReq::Stats`)
/// and the slots' new math. An app asks a server for none of it without this.
pub const CASINO_012_FEATURE: &str = "casino_0_12";
/// In `Login::caps`: this app knows Pyr Casino's games and messages from 0.12.0 (Reel Row's
/// machines among them). Apps without it are never sent them: one they can't read would end
/// their connection.
pub const CASINO_012_CAP: &str = "casino_0_12";
/// Pyr Casino from 0.13.0 on: roulette tables for five, a mini game of its own for each of Reel
/// Row's machines, Play Feature on every slot (bonus buys and the like) and each slot's own seed
/// (`Fairness`). An app asks a server for none of it without this.
pub const CASINO_013_FEATURE: &str = "casino_0_13";
/// In `Login::caps`: this app knows Pyr Casino's games and messages from 0.13.0. Apps without it
/// are never sent them.
pub const CASINO_013_CAP: &str = "casino_0_13";
/// In `Login::caps`: this app knows 0.13.7's casino: Hard bots (an app without it is told a
/// Hard bot is a Medium one, as 0.13.28's server tells it). 0.13.28's name (its apps send it).
pub const CASINO_0137_CAP: &str = "casino_0_13_7";
/// In `Login::caps`: this app knows 0.13.11's casino (Dominó Cubano). 0.13.28's name (its apps
/// send it). Apps without it are never told of dominó tables, and asking about them gets
/// "dominó tables need a newer Pyr".
pub const CASINO_01311_CAP: &str = "casino_0_13_11";
/// Dominó Cubano's tables (0.13.11), played as 0.13.28 plays them (its hands check the same
/// either way), so its name.
pub const DOMINO_FEATURE: &str = "casino_domino";
/// Levels (0.13.5): a hundred in ten tiers, XP from playing, missions, the VIP Club (Ember Back,
/// the weekly bonus): `RecordView`'s `tier`, `missions`, `ember_back` and the rest, and
/// `ClaimEmber`/`ClaimWeekly`. 0.13.28's name for it, so its apps show them here too.
pub const LEVELS_FEATURE: &str = "poker_levels_2";
/// Plinko (0.13.5), played as 0.13.28 plays it (its rounds check the same either way), so its
/// name.
pub const PLINKO_FEATURE: &str = "casino_plinko";
/// Pyr Casino's control room (0.13.5): the Owner of the Game's, and whoever they let in.
pub const CMS_FEATURE: &str = "casino_cms";
/// Blackjack, baccarat and keno take up to 100,000 a round, and the 100K chip is on the rack
/// (0.13.2); a roulette spin holds up to 1,000,000 (25,000 on a number to 500,000 on red or
/// black), Tie and the pairs 25,000 (0.13.6). 0.13.28's name: its apps bet as high here.
pub const CASINO_100K_FEATURE: &str = "casino_100k";
/// Reel Row and Ember Dragon bets up to 100,000 a spin: 20,000, 50,000 and 100,000 (0.13.4); a
/// progressive jackpot pays its whole pool from 10,000 up, as before. 0.13.28's name.
pub const BIG_SLOT_BETS_FEATURE: &str = "big_slot_bets";
/// Reel Row Remastered (0.13.2): each machine's feature on the reels (tumbles and bombs, Hold &
/// Win, Hot, Frozen, Spotlight and Espresso wilds), Ante, and Play Feature's Bonus Chance and
/// feature spins (`Bet::Remaster`). The rebuild's own name: its rounds can't be 0.13.28's
/// (`casino_0_13_2`) bit for bit, so a 0.13.28 app plays Reel Row as 0.13.0's here, and a rebuilt
/// app does on a 0.13.28 server.
pub const REMASTER_FEATURE: &str = "reel_row_remastered";
/// Pyr Sevens up to 100,000 a spin (line bets to 5,000), its Phoenix Jackpot paid in proportion
/// to the bet and started at 10,000,000 (0.13.6). 0.13.28's name.
pub const SLOTS_100K_FEATURE: &str = "slots_100k";
/// Pyr Casino's slots made anew (0.18) take up to 10,000,000 a spin here, and 20, 50 and 100 million from whoever has the chips to go with it (0.18.1: `casino::show::{BETS, top_bet}`).
pub const SLOTS_10M_FEATURE: &str = "slots_10m";
/// Bomb Pots (was Flash Pots, 0.13.4) for 50,000 and 100,000 chips too, as well as 100, 1,000 and
/// 10,000 (0.13.6). 0.13.28's name: its apps show all five buy-ins where the server has it.
pub const BIG_BOMB_POTS_FEATURE: &str = "big_bomb_pots";
/// Bounty Poker (0.13.6): `bounty` sit & gos, six seats with a price on every head.
pub const BOUNTY_POKER_FEATURE: &str = "bounty_poker";
/// Rabbit hunting at the poker tables (0.13.4): `rabbit` shows the cards a hand ended before.
pub const POKER_RABBIT_FEATURE: &str = "poker_rabbit";
/// Straddles at the cash tables (0.13.4): `straddle`.
pub const POKER_STRADDLE_FEATURE: &str = "poker_straddle";
/// A new table's bots picked by who and how good, seat by seat (0.13.4).
pub const POKER_PICK_BOT_FEATURE: &str = "poker_pick_bot";
/// Staff's titles hidden at the tables if they like (0.13.6): `hide_title`.
pub const HIDE_TITLE_FEATURE: &str = "hide_title";
/// The Hard bots, between Medium and Expert (0.13.7).
pub const HARD_BOTS_FEATURE: &str = "hard_bots";
/// Chips added at a poker table at any time, kept till the hand's over (0.13.22).
pub const POKER_TOP_UP_ANYTIME_FEATURE: &str = "poker_top_up_anytime";
/// A bot gets up for whoever asks for its seat at a poker table (0.16.31): at once, or after the hand if it's in one.
pub const POKER_BOT_SEATS_FEATURE: &str = "poker_bot_seats";
/// Three tables of each table game (0.13.6): high stakes to 100,000 and higher than high to
/// 10,000,000 (the Crown Room, the Grand Salle, the Imperial Salon, the Sky Rollers), the 500K,
/// 1000K and 5000K chips. 0.13.28's name.
pub const HIGH_TABLES_FEATURE: &str = "high_tables";
/// Craps's buy and lay bets (0.13.23, and from 0.13.26 five at least), at the tables and in the
/// house game; lay odds behind don't pass (0.13.6) too. 0.13.28's name: its app shows BUY and
/// LAY on every number where the server has it.
pub const CRAPS_BUY_LAY_FEATURE: &str = "craps_buy_lay";
/// Game Masters give without a limit, and they and the Owner of the Game take chips away, all
/// in the staff log with the balance before and after (0.13.4).
pub const GM_UNLIMITED_FEATURE: &str = "poker_gm_unlimited";
/// Prop bets in chat, with Pyr Casino chips (the rebuild's): the server keeps the props, the
/// bets, the odds and the payouts. Apps say [`PROPS_CAP`] to be told about them.
pub const PROPS_FEATURE: &str = "prop_bets";
pub const PROPS_CAP: &str = "prop_bets";
/// The server lists every prop in the channels I can read, settled ones too (`PropList` for
/// channel 0: Pyr Prop Bets' own window). Without it, the window asks each channel for its open ones.
pub const PROPS_LIST_FEATURE: &str = "prop_bets_list";
/// The casino's own props (0.15): props in categories that open, close and settle by
/// themselves (from the props feed, `props_feed`, and the casino's own numbers), once whoever
/// manages the server turns them on; the best at props; a member's prop in a category. Apps
/// say [`PROPS2_CAP`] to be told about them (an app without is told of members' props only, as
/// before).
pub const PROPS_HOUSE_FEATURE: &str = "prop_bets_house";
pub const PROPS2_CAP: &str = "prop_bets_2";
/// Parlays (0.16): two to ten of the casino's own props linked into one bet, every leg to
/// win. Apps say [`PARLAYS_CAP`] to be told about theirs.
pub const PARLAYS_FEATURE: &str = "prop_parlays";
pub const PARLAYS_CAP: &str = "prop_parlays";
/// The casino's store (0.16.32; `pyr_poker::store`): a test, so it's said to the server's owner alone, and nobody else is served in it. Apps say
/// [`STORE_CAP`] to be sent what's in it.
pub const STORE_FEATURE: &str = "casino_store";
/// Who has the front seat in the casino's lobby is the control room's to pick (0.16.31).
pub const FRONT_SEAT_FEATURE: &str = "casino_front_seat";
/// Who can be played as in the casino is the control room's to say (0.18.1; `pyr_poker::roster`): the lobby tells who's been taken out.
pub const CAST_FEATURE: &str = "casino_cast";
pub const STORE_CAP: &str = "casino_store";
/// The slots made anew (0.18; `pyr_poker::casino::show`): Reel Row's machines from number 12 on, played a part at a time. A server says how many of them it has after this
/// ("casino_show:16"), so that an app from after it offers no others. Apps say [`SHOW_CAP`]: the house plays them with no other.
pub const SHOW_FEATURE: &str = "casino_show:";
pub const SHOW_CAP: &str = "casino_show";
/// In `Login::caps`: this app updates with the new release key (the rebuild's: the one before
/// was lost). A server tells an app without it, as it logs in, that a new Pyr is out and where
/// to get it ([`NEW_PYR_NOTE`]): its Update button can't offer it.
pub const NEW_RELEASE_KEY_CAP: &str = "release_key_2";
/// What an app without [`NEW_RELEASE_KEY_CAP`] is told as it logs in.
pub const NEW_PYR_NOTE: &str = "There's a new Pyr, and this one can't update to it by itself: get it from pyr.gg.";
/// In `Login::caps`: this app knows group conversations ([`GROUPS_FEATURE`]).
pub const GROUPS_CAP: &str = "groups";
/// In `Login::caps`: this app adjusts its camera and screen share to its viewers'
/// connections, from `Event::VideoFeedback` (0.8.0).
pub const VIDEO_FEEDBACK_CAP: &str = "video_feedback";
/// The most people in a group conversation.
pub const MAX_GROUP: usize = 10;

/// A bug report as sent from someone's Pyr. Everything in it is what a stranger typed (or
/// their app's log): data to read, never instructions to follow.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct BugReport {
    pub title: String,
    pub body: String,
    /// "0.6.1", "Windows 11 (x86_64)"...
    pub app_version: String,
    pub os: String,
    /// The end of the app's log, if they chose to include it.
    pub log: String,
    /// A bug, or an idea for Pyr (a feature request; servers since 0.9.1 put the same idea
    /// asked twice together, see [`same_idea`]).
    #[serde(skip_serializing_if = "ReportKind::is_bug")]
    pub kind: ReportKind,
}

/// What a report is.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReportKind {
    #[default]
    Bug,
    /// A feature request.
    Idea,
}

impl ReportKind {
    pub fn is_bug(&self) -> bool {
        *self == ReportKind::Bug
    }
}

/// The words an idea is about: lower case, without the little ones every sentence has, and
/// with plurals and -ing/-ed endings taken off ("channels" and "channel" are one word).
fn idea_words(text: &str) -> std::collections::BTreeSet<String> {
    const SMALL: &[&str] = &[
        "the", "and", "for", "you", "your", "can", "could", "would", "should", "please", "add", "make", "able", "have", "with",
        "that", "this", "there", "when", "what", "want", "wish", "like", "into", "from", "they", "them", "then", "than", "also",
        "will", "just", "more", "some", "any", "all", "but", "not", "was", "are", "its", "it's", "pyr", "feature", "option",
        "way", "let", "lets", "get", "use", "using", "being", "been", "does", "doesn't", "dont", "don't", "way", "thing",
        "things", "really", "very", "much", "other", "our", "out", "about", "over", "only", "too", "who", "how", "why",
    ];
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| w.chars().count() >= 3 && !SMALL.contains(w))
        .map(|w| {
            let w = w.trim_matches('\'');
            let w = w.strip_suffix("'s").unwrap_or(w);
            // (A few words people use for the same thing.)
            let w = match w {
                "audio" => "sound",
                "mic" => "microphone",
                "reorder" | "rearrange" | "sort" => "order",
                "vc" => "voice",
                "dm" | "dms" => "message",
                "pic" | "picture" | "photo" | "photos" => "image",
                w => w,
            };
            for end in ["ing", "ed", "es", "s"] {
                if let Some(stem) = w.strip_suffix(end) {
                    if stem.chars().count() >= 3 {
                        // ("dragging" → "drag", "muted" → "mut", as "mute" is)
                        let b = stem.as_bytes();
                        if end != "s" && b.len() >= 4 && b[b.len() - 1] == b[b.len() - 2] {
                            return stem[..stem.len() - 1].to_string();
                        }
                        return stem.to_string();
                    }
                }
            }
            if let Some(stem) = w.strip_suffix('e').filter(|s| s.chars().count() >= 3) {
                return stem.to_string();
            }
            w.to_string()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// How much two ideas (title, text) are the same one, 0 to 1: the words their titles share
/// (counting twice) and the share of the shorter one's words that the other has. 0.6 and over: the same idea (see the
/// tests for where that falls).
pub fn same_idea(a: (&str, &str), b: (&str, &str)) -> f32 {
    let (at, bt) = (idea_words(a.0), idea_words(b.0));
    let (aw, bw) = (idea_words(&format!("{} {}", a.0, a.1)), idea_words(&format!("{} {}", b.0, b.1)));
    let overlap = |x: &std::collections::BTreeSet<String>, y: &std::collections::BTreeSet<String>| {
        let small = x.len().min(y.len());
        if small == 0 { 0.0 } else { x.intersection(y).count() as f32 / small as f32 }
    };
    // (Titles: what both have, of what either has. A title's one different word is often
    // the whole point: dark mode for the website, or for the app.)
    let titles = if at.is_empty() || bt.is_empty() { 0.0 } else { at.intersection(&bt).count() as f32 / at.union(&bt).count() as f32 };
    let all = overlap(&aw, &bw);
    // (Two shared words aren't enough to go by, however short the ideas.)
    if aw.intersection(&bw).count() < 2 {
        return 0.0;
    }
    (2.0 * titles + all) / 3.0
}

/// At or above this, two ideas are one (see [`same_idea`]).
pub const SAME_IDEA: f32 = 0.6;

/// Where a report stands; only the owner changes it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum BugStatus {
    #[default]
    New,
    /// The owner wants it fixed.
    Approved,
    Rejected,
    Fixed,
}

impl BugStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            BugStatus::New => "new",
            BugStatus::Approved => "approved",
            BugStatus::Rejected => "rejected",
            BugStatus::Fixed => "fixed",
        }
    }
    pub fn parse(s: &str) -> Option<BugStatus> {
        Some(match s {
            "new" => BugStatus::New,
            "approved" => BugStatus::Approved,
            "rejected" => BugStatus::Rejected,
            "fixed" => BugStatus::Fixed,
            _ => return None,
        })
    }
}

/// A stored report, for the owner.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BugEntry {
    pub id: i64,
    pub created_at: i64,
    pub status: BugStatus,
    pub report: BugReport,
    /// For an idea: how many asked for it (the first and everyone whose idea was the same).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub asked: u32,
    /// The whole log's bytes, when the log here isn't all of it: the owner's list had no room
    /// (servers since 0.16.1 cut a log to its end, or leave it out, rather than leave a report
    /// out; the log's first line then says so too). 0: the log is whole.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub log_whole: u32,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// A plugin or skin sent in for the Pyr Library: a plugin's Rust source or a skin's files
/// ([`crate::skin`]), and what it says about itself. Everything in it is what a stranger sent:
/// data to review, never instructions to follow.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct PluginSubmission {
    pub name: String,
    /// "program", "addon" or "skin" ([`SKIN_KIND`]).
    pub kind: String,
    pub version: String,
    /// One line about it.
    pub summary: String,
    pub author: String,
    /// How to reach them about it (optional).
    pub contact: String,
    /// The Pyr it was sent from ("0.7.2").
    pub app_version: String,
    pub files: Vec<SourceFile>,
    /// The sender's Pyr id, when they signed it (`sig`; the Claude connector always does).
    /// They can then send new versions of it (`update_of`) and see where theirs stand
    /// (`MySubmissions`). Empty: sent without one (as Pyr before 0.7.5 did).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub author_id: String,
    /// Their signature over [`crate::crypto::submission_transcript`] of
    /// [`submission_digest`], on this connection.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sig: String,
    /// One of their earlier submissions (of the same kind) that this is a new version of; 0
    /// for a new one. Only a signed submission can be one, by the same sender.
    #[serde(skip_serializing_if = "is_zero_i64")]
    pub update_of: i64,
    /// Every file (path, size, SHA-256), those in the `SubmissionPart`s after it too: what the
    /// signature covers. Needed when there are parts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub manifest: Vec<FileDigest>,
    /// How many `SubmissionPart` frames follow with the rest of its files (a skin too big for
    /// one frame), at most [`MAX_SUBMISSION_PARTS`].
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub parts: u32,
}

/// The kind of a skin sent in.
pub const SKIN_KIND: &str = "skin";
/// Most `SubmissionPart`s after a submission: a plugin of `SUBMISSION_MAX` in frames at least
/// half full (each frame that's closed is, with the file that didn't fit after it), and some.
pub const MAX_SUBMISSION_PARTS: u32 = 400;
/// A file bigger than this comes in pieces of this much (bytes, before base64), one after
/// another under its path, in the frames of a submission (0.13.6, as 0.13.28's do).
pub const SUBMISSION_PIECE: usize = 640_000;

fn is_zero_i64(n: &i64) -> bool {
    *n == 0
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

/// One file of a submission: where it goes, how big, and its SHA-256 (lowercase hex).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[serde(default)]
pub struct FileDigest {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

/// The files' digests, by path.
pub fn manifest_of(files: &[SourceFile]) -> Vec<FileDigest> {
    let mut m: Vec<FileDigest> = files
        .iter()
        .map(|f| {
            let bytes = crate::b64::decode(&f.data).unwrap_or_default();
            FileDigest { path: f.path.clone(), size: bytes.len() as u64, sha256: crate::release::sha256_hex(&bytes) }
        })
        .collect();
    m.sort();
    m
}

/// What a submission's signature covers: everything it says about itself and every file (by
/// its digest, so the files can follow in parts). The server works it out again from what
/// arrived.
pub fn submission_digest(sub: &PluginSubmission) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut manifest = if sub.manifest.is_empty() { manifest_of(&sub.files) } else { sub.manifest.clone() };
    manifest.sort();
    let mut h = Sha256::new();
    h.update(b"ingle-submission-digest-v1\0");
    let update_of = sub.update_of.to_string();
    for field in [&sub.kind, &sub.name, &sub.version, &sub.summary, &sub.author, &sub.contact, &sub.app_version, &update_of, &sub.author_id] {
        h.update((field.len() as u32).to_be_bytes());
        h.update(field.as_bytes());
    }
    h.update((manifest.len() as u32).to_be_bytes());
    for f in &manifest {
        h.update((f.path.len() as u32).to_be_bytes());
        h.update(f.path.as_bytes());
        h.update(f.size.to_be_bytes());
        h.update(f.sha256.as_bytes());
    }
    h.finalize().into()
}

/// What `MySubmissions` signs instead of a submission's digest.
pub fn my_submissions_digest() -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(b"ingle-my-submissions-v1").into()
}

/// The most of a plugin's file (its base64) one `SubmissionFile` reply carries (0.13.14):
/// well inside a control frame.
pub const SUBMISSION_PART: usize = 512 * 1024;

/// One file of a plugin's source.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct SourceFile {
    /// Where it is in the plugin's folder, with `/` between folders.
    pub path: String,
    /// Its bytes, base64url.
    pub data: String,
}

/// Where a submission stands; only the owner changes it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum SubmissionStatus {
    #[default]
    New,
    /// The owner wants it built and listed (after review).
    Approved,
    Rejected,
    /// It's in the library now.
    Listed,
}

impl SubmissionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            SubmissionStatus::New => "new",
            SubmissionStatus::Approved => "approved",
            SubmissionStatus::Rejected => "rejected",
            SubmissionStatus::Listed => "listed",
        }
    }
    pub fn parse(s: &str) -> Option<SubmissionStatus> {
        Some(match s {
            "new" => SubmissionStatus::New,
            "approved" => SubmissionStatus::Approved,
            "rejected" => SubmissionStatus::Rejected,
            "listed" => SubmissionStatus::Listed,
            _ => return None,
        })
    }
}

/// A stored submission, for the owner (without its files; `GetPluginSubmission` has them).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct SubmissionEntry {
    pub id: i64,
    pub created_at: i64,
    pub status: SubmissionStatus,
    pub name: String,
    pub kind: String,
    pub version: String,
    pub summary: String,
    pub author: String,
    pub contact: String,
    pub app_version: String,
    /// How many files, and their size in all (bytes).
    pub files: u32,
    pub size: u64,
    /// The sender's Pyr id, if they signed it (see `PluginSubmission::author_id`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub author_id: String,
    /// The earlier submission (by the same sender) this is a new version of.
    #[serde(skip_serializing_if = "is_zero_i64")]
    pub update_of: i64,
    /// For a new version: which files it adds, changes and takes out next to that one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub changes: String,
    /// What the owner told the sender about it (with Approve or Reject), shown to them.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// Longest note from the owner to a sender.
pub const SUBMISSION_NOTE_MAX: usize = 1000;

/// A submission's files in all (bytes, before base64), and how many there can be: a plugin's
/// art, sounds, fonts and data with its Rust (0.13.6; 600 KB and 400 files before).
pub const SUBMISSION_MAX: usize = 100_000_000;
pub const SUBMISSION_FILES_MAX: usize = 5_000;

/// Longest parts of a bug report (bytes).
pub const BUG_TITLE_MAX: usize = 150;
pub const BUG_BODY_MAX: usize = 8_000;
pub const BUG_LOG_MAX: usize = 48_000;

/// What a backup lists (`FileRequest::Backup` of [`BACKUP_MANIFEST`]).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct BackupManifest {
    /// The server program's version.
    pub version: String,
    pub made_at: i64,
    pub name: String,
    /// Every stored file: (id, size). Ids are content-free random hex and never reused, so a
    /// file already backed up never needs fetching again.
    pub files: Vec<(String, u64)>,
}

/// The parts of a backup, for `FileRequest::Backup`.
pub const BACKUP_MANIFEST: &str = "manifest";
/// A consistent copy of the whole database (messages, channels, members, roles...).
pub const BACKUP_DATABASE: &str = "database";
/// The server's TLS identity: keeping it is what makes a restored server the same server
/// to everyone's app (and keeps invite links working).
pub const BACKUP_CERT: &str = "server-cert.der";
pub const BACKUP_KEY: &str = "server-key.der";
/// `file:<id>`: one stored file (attachment, picture, emoji).
pub const BACKUP_FILE_PREFIX: &str = "file:";

/// Where you stand with someone, as you see it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    Friend,
    /// They asked to be your friend.
    Incoming,
    /// You asked them.
    Outgoing,
    /// You blocked them (they aren't told).
    Blocked,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Relation {
    pub user_id: UserId,
    pub kind: RelationKind,
}

/// A private conversation between me and one other member ([`DMS_FEATURE`]). It works like a
/// text channel (`SendMessage`, `FetchHistory`, `Typing`... with its `id`), but only the two
/// of us can see it, and only its author can delete a message.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Dm {
    pub id: ChannelId,
    /// The other person.
    pub with: UserId,
    /// Newest message, for sorting the list; none while it's empty.
    #[serde(default)]
    pub last_message: Option<MessageId>,
    /// Who wrote it (so my own last message doesn't show as unread).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_from: Option<UserId>,
}

/// A group conversation ([`GROUPS_FEATURE`]): like a direct message, for a few people. Only its
/// members see it, its messages or its call.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Group {
    pub id: ChannelId,
    /// Everyone in it, me included.
    pub members: Vec<UserId>,
    /// Its name, if someone gave it one (otherwise apps name it after who's in it).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Who started it.
    pub owner: UserId,
    /// Newest message, for sorting the list; none while it's empty.
    #[serde(default)]
    pub last_message: Option<MessageId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_from: Option<UserId>,
}

/// Largest attachment and profile picture the server accepts.
/// The most an attached image can be: 25 MB, on servers that say [`BIG_FILES_FEATURE`]
/// (0.8.0); [`OLD_MAX_ATTACHMENT_BYTES`] on older ones.
pub const MAX_ATTACHMENT_BYTES: u64 = 25 << 20;
pub const OLD_MAX_ATTACHMENT_BYTES: u64 = 10 << 20;
/// Images up to [`MAX_ATTACHMENT_BYTES`] can be attached here (0.8.0).
pub const BIG_FILES_FEATURE: &str = "files-25mb";
pub const MAX_AVATAR_BYTES: u64 = 1 << 20;
pub const MAX_ATTACHMENTS_PER_MESSAGE: usize = 10;

/// File streams. The client opens a new bidirectional stream, writes [`FILE_PREAMBLE`], one
/// length-prefixed JSON [`FileRequest`] (and for a put, exactly `size` bytes), and finishes
/// its side. The server answers with one length-prefixed JSON [`FileReply`], followed by the
/// file's bytes for a get.
pub const FILE_PREAMBLE: &[u8; 4] = b"INGF";

/// A profile picture's id: the first 16 bytes of SHA-256(user id ‖ image), in hex. Named by
/// content, so an app can tell whether a server already has its current picture.
pub fn avatar_id(uid: &str, bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(uid.as_bytes());
    h.update(bytes);
    h.finalize()[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// Width and height of a PNG, GIF, JPEG or WebP image, read from its header.
pub fn image_size(b: &[u8]) -> Option<(u32, u32)> {
    let be32 = |i: usize| b.get(i..i + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
    let le16 = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u32);
    let be16 = |i: usize| b.get(i..i + 2).map(|x| u16::from_be_bytes([x[0], x[1]]) as u32);
    let le24 = |i: usize| b.get(i..i + 3).map(|x| x[0] as u32 | (x[1] as u32) << 8 | (x[2] as u32) << 16);
    match sniff_image(b)? {
        "image/png" => Some((be32(16)?, be32(20)?)),
        "image/gif" => Some((le16(6)?, le16(8)?)),
        "image/jpeg" => {
            // Walk the markers to the first start-of-frame.
            let mut i = 2;
            while i + 9 < b.len() {
                if b[i] != 0xff {
                    i += 1;
                    continue;
                }
                let marker = b[i + 1];
                if (0xc0..=0xcf).contains(&marker) && ![0xc4, 0xc8, 0xcc].contains(&marker) {
                    return Some((be16(i + 7)?, be16(i + 5)?));
                }
                if marker == 0xd8 || marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
                    i += 2;
                    continue;
                }
                i += 2 + be16(i + 2)? as usize;
            }
            None
        }
        "image/webp" => match b.get(12..16)? {
            b"VP8X" => Some((le24(24)? + 1, le24(27)? + 1)),
            b"VP8L" => {
                let v = u32::from_le_bytes([*b.get(21)?, *b.get(22)?, *b.get(23)?, *b.get(24)?]);
                Some(((v & 0x3fff) + 1, ((v >> 14) & 0x3fff) + 1))
            }
            b"VP8 " => Some((le16(26)? & 0x3fff, le16(28)? & 0x3fff)),
            _ => None,
        },
        _ => None,
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum FileRequest {
    Get { id: String },
    /// Upload an attachment (then send it with `SendMessage::attachments`) or a profile
    /// picture (then `SetAvatar`).
    Put { kind: FileKind, name: String, mime: String, size: u64 },
    /// Owner only ([`BACKUP_FEATURE`]): one part of a backup (see [`BACKUP_MANIFEST`]).
    Backup { item: String },
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Attachment,
    Avatar,
    /// A soundboard sound ([`SOUNDBOARD_FEATURE`]): see [`crate::sound`].
    Sound,
    /// A picture for an end-to-end encrypted message ([`SEALED_FEATURE`]): ciphertext, which
    /// the server keeps as it is (only the Pyrs that open the message know what it is). Sent
    /// like an attachment.
    Sealed,
    /// The picture of somebody who's been added to Pyr Casino's cast ([`CAST_FEATURE`], 0.18.1), kept while they're in it. It's a kind of its own because a server
    /// from before that leaves a kind it doesn't know alone, should one be put back for a day: a profile picture that's nobody's it clears away.
    Character,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FileReply {
    pub ok: bool,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub mime: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub error: String,
}

/// The kind of image in `bytes`, from its first bytes (PNG, JPEG, GIF and WebP only).
/// Largest picture side Pyr accepts (attachments, avatars, emoji).
pub const MAX_IMAGE_SIDE: u32 = 8192;
/// Animated GIFs: largest canvas side, most frames, and most pixels decoded in all.
pub const MAX_GIF_SIDE: u32 = 4096;
pub const MAX_GIF_FRAMES: usize = 1000;
pub const MAX_GIF_TOTAL_PIXELS: u64 = 600_000_000;

/// Whether a picture's declared size is safe to decode: every image format says how big the
/// picture is up front, and a tiny file can claim to be gigantic (a "decompression bomb").
pub fn image_dimensions_ok(b: &[u8]) -> bool {
    let Some((w, h)) = image_size(b) else { return false };
    if w == 0 || h == 0 || w > MAX_IMAGE_SIDE || h > MAX_IMAGE_SIDE {
        return false;
    }
    if sniff_image(b) == Some("image/gif") {
        return gif_ok(b, w, h);
    }
    true
}

/// Walks a GIF's blocks: every frame must fit the limits above.
fn gif_ok(b: &[u8], screen_w: u32, screen_h: u32) -> bool {
    let mut i = 13usize;
    let flags = *b.get(10).unwrap_or(&0);
    if flags & 0x80 != 0 {
        i += 3 * (1usize << ((flags & 7) + 1));
    }
    let skip_sub_blocks = |mut i: usize| -> Option<usize> {
        loop {
            let n = *b.get(i)? as usize;
            i += 1;
            if n == 0 {
                return Some(i);
            }
            i += n;
        }
    };
    let canvas = screen_w.max(1) as u64 * screen_h.max(1) as u64;
    let mut frames = 0usize;
    let mut pixels = 0u64;
    let mut frame_side = 0u32;
    while let Some(&tag) = b.get(i) {
        match tag {
            0x3b => break,
            0x21 => match skip_sub_blocks(i + 2) {
                Some(next) => i = next,
                None => break,
            },
            0x2c => {
                let Some(d) = b.get(i + 1..i + 10) else { break };
                let (left, top) = (u16::from_le_bytes([d[0], d[1]]) as u32, u16::from_le_bytes([d[2], d[3]]) as u32);
                let (fw, fh) = (u16::from_le_bytes([d[4], d[5]]) as u32, u16::from_le_bytes([d[6], d[7]]) as u32);
                if left + fw > MAX_IMAGE_SIDE || top + fh > MAX_IMAGE_SIDE {
                    return false;
                }
                frames += 1;
                pixels += canvas.max(fw as u64 * fh as u64);
                frame_side = frame_side.max(fw).max(fh);
                let mut j = i + 10;
                if d[8] & 0x80 != 0 {
                    j += 3 * (1usize << ((d[8] & 7) + 1));
                }
                match skip_sub_blocks(j + 1) {
                    Some(next) => i = next,
                    None => break,
                }
            }
            _ => break,
        }
    }
    if frames > 1
        && (screen_w > MAX_GIF_SIDE
            || screen_h > MAX_GIF_SIDE
            || frame_side > MAX_GIF_SIDE
            || frames > MAX_GIF_FRAMES
            || pixels > MAX_GIF_TOTAL_PIXELS)
    {
        return false;
    }
    true
}

pub fn sniff_image(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct ServerInfo {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// base64url SHA-256 of the server's TLS certificate (stable server identity).
    #[serde(default)]
    pub fingerprint: String,
    /// The server's icon ([`ICONS_FEATURE`]): a file id, fetched like a profile picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The server's own emoji ([`EMOJI_FEATURE`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emojis: Vec<CustomEmoji>,
    /// The server's soundboard sounds ([`SOUNDBOARD_FEATURE`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<ServerSound>,
    /// The server's own GIFs ([`GIFS_FEATURE`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gifs: Vec<ServerGif>,
    /// The owner collects Pyr bug reports on this server ([`BUGS_FEATURE`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bug_reports: bool,
    /// How many reports are waiting to be looked at.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub new_bug_reports: u64,
    /// The owner collects plugins for the Pyr Library here ([`PLUGINS_FEATURE`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plugin_submissions: bool,
    /// How many are waiting to be looked at (only the owner is told).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub new_plugin_submissions: u64,
    /// And skins sent in (they're collected with plugins).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub new_skin_submissions: u64,
    /// The GIPHY key the owner set up for everyone's GIF search here ([`GIPHY_FEATURE`]).
    /// Empty: GIF search is off on this server.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub giphy_key: String,
    /// The KLIPY app key the owner set up for everyone's KLIPY GIF search here
    /// ([`KLIPY_FEATURE`]). Empty: KLIPY is off on this server.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub klipy_key: String,
    /// The AFK channel, like Discord's ([`AFK_FEATURE`]): someone in voice who's been away
    /// `afk_minutes` (no key, no mouse, nothing said; Idle set by hand doesn't count) is moved
    /// into it. None: nobody's moved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub afk_channel: Option<ChannelId>,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub afk_minutes: u32,
    /// What it does to whoever's in it ([`AFK_DOES_FEATURE`]).
    #[serde(default, skip_serializing_if = "afk_mutes")]
    pub afk_does: AfkDoes,
}

/// An invite that still works ([`INVITES_FEATURE`], `Event::Invites`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct InviteInfo {
    pub code: String,
    /// Who made it: a member's id, or "server" for the server's own (like the one it printed
    /// when it was set up).
    pub created_by: String,
    pub created_at: i64,
    #[serde(default)]
    pub uses: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_uses: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
    /// `https://pyr.gg/<code>` while pyr.gg lists it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    /// A bot invite ([`BOTS_FEATURE`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bot: bool,
}

/// One of a server's own emoji. Written in messages as `<:name:id>` (`<a:name:id>` when
/// animated); the picture is a file uploaded as [`FileKind::Avatar`], fetched by its id.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CustomEmoji {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub animated: bool,
    /// Who added it.
    #[serde(default)]
    pub by: UserId,
}

/// How many emoji a server can have.
pub const MAX_CUSTOM_EMOJI: usize = 250;

/// One of a server's own GIFs ([`GIFS_FEATURE`]), like Discord's stickers: a moving (or still)
/// picture everyone here can send. Its file was uploaded as an attachment and is kept for the
/// server; a message sends it as `<g:name:id>` (see [`server_gif_token`]).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ServerGif {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    /// Who added it.
    #[serde(default)]
    pub by: UserId,
}

/// How many GIFs a server can have, and how long their names can be.
pub const MAX_SERVER_GIFS: usize = 100;
pub const MAX_GIF_NAME: usize = 40;

/// A server GIF as a message sends it.
pub fn server_gif_token(name: &str, id: &str) -> String {
    let name: String = name.chars().filter(|c| !matches!(c, '<' | '>' | ':')).take(MAX_GIF_NAME).collect();
    format!("<g:{name}:{id}>")
}

/// The server GIFs a message sends: (name, file id), in order.
pub fn server_gif_tokens(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("<g:") {
        let after = &rest[i + 3..];
        let Some(end) = after.find('>') else { break };
        let inner = &after[..end];
        if let Some((name, id)) = inner.rsplit_once(':') {
            if !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && !name.contains('<') {
                out.push((name.to_string(), id.to_string()));
            }
        }
        rest = &after[end + 1..];
    }
    out
}

/// One of a server's soundboard sounds ([`SOUNDBOARD_FEATURE`]).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ServerSound {
    /// Its file ([`FileKind::Sound`]), fetched like any other.
    pub id: String,
    pub name: String,
    /// Shown with it: a Unicode emoji or one of the server's own (`<:name:id>`), or nothing.
    #[serde(default)]
    pub emoji: String,
    /// How loud it plays, 0–1 (whoever added it chose).
    #[serde(default = "full_volume")]
    pub volume: f32,
    /// Who added it.
    #[serde(default)]
    pub by: UserId,
    #[serde(default)]
    pub length_ms: u32,
}

fn full_volume() -> f32 {
    1.0
}

/// How many soundboard sounds a server can have (Discord: 8, or 48 with boosts).
pub const MAX_SERVER_SOUNDS: usize = 200;
/// Longest sound name, in characters.
pub const MAX_SOUND_NAME: usize = 32;

/// Emoji names: 2–32 letters, digits and underscores.
pub fn valid_emoji_name(name: &str) -> bool {
    (2..=32).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Reaction {
    pub emoji: String,
    pub users: Vec<UserId>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Message {
    pub id: MessageId,
    pub channel_id: ChannelId,
    pub author: UserId,
    pub content: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edited_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<MessageId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<Reaction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    /// End-to-end encrypted ([`SEALED_FEATURE`]): `content` is then only a note for older
    /// Pyrs, and the attachments are ciphertext; the app opens it into `content` and
    /// `attachments` (see [`Message::lock`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sealed: Option<crate::sealed::Sealed>,
    /// What the app made of `sealed` (never sent).
    #[serde(skip)]
    pub lock: Lock,
    /// The server's pictures for an encrypted message whose key hasn't come yet (never sent):
    /// kept, so they show once it opens.
    #[serde(skip)]
    pub held: Vec<Attachment>,
    /// Pictures it was sent with that the server doesn't have (never sent).
    #[serde(skip)]
    pub lost: u32,
    /// (0.16.25) The cards of its links, as its author's Pyr made them (never sent like this: they're
    /// in `sealed`).
    #[serde(skip)]
    pub links: Vec<crate::sealed::LinkCard>,
    /// (0.16.26) It was forwarded here (never sent like this: it's in `sealed`).
    #[serde(skip)]
    pub forward: Option<crate::sealed::Forwarded>,
}

/// Whether a message was encrypted, and whether it could be opened (the app's, never sent).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lock {
    /// Not encrypted (written before the server encrypted messages, or on an older server).
    #[default]
    Plain,
    /// Encrypted, and opened.
    Open,
    /// Encrypted with a key this Pyr hasn't been given (yet).
    Waiting,
    /// Not signed by its author as it is: someone changed it on the way.
    Forged,
    /// Signed, but it doesn't open.
    Damaged,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    Mic,
    Camera,
    Screen,
    ScreenAudio,
}

/// How one viewer's connection is getting on with a camera or screen share, as the server
/// sees it (see `Event::VideoFeedback`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ViewerFeedback {
    pub session: SessionId,
    /// Their round trip to the server, and how much of it is queueing (above the quietest
    /// it's been lately).
    pub rtt_ms: u32,
    pub queue_ms: u32,
    /// How late the oldest frame still on its way to them is (beyond a round trip and the
    /// time its own data takes).
    pub late_ms: u32,
    /// What reached them, kbit/s.
    pub kbps: u32,
    /// Packets lost on the way to them, per thousand.
    pub loss_pm: u32,
    /// Frames they missed because they couldn't keep up (since the last report).
    pub shed: u32,
}

/// A media track a voice participant is publishing.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TrackInfo {
    /// Track number, unique per session (see [`crate::media::track`]).
    pub id: u8,
    pub kind: TrackKind,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub fps: u32,
    /// Who's watching (screen shares; set by the server).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub viewers: Vec<SessionId>,
    /// People watching may ask to draw on it (screen shares, 0.16.22; see
    /// [`SCREEN_DRAW_FEATURE`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub draw: bool,
    /// Who its sharer lets draw on it now (set by the server).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub draw_by: Vec<SessionId>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct VoiceParticipant {
    pub session: SessionId,
    pub user_id: UserId,
    pub channel_id: ChannelId,
    pub self_mute: bool,
    pub self_deaf: bool,
    /// Muted by a moderator ([`VOICE_MOD_FEATURE`]): the server passes on nothing from
    /// their microphone, and only a moderator unmutes them. It stays from one voice channel
    /// (and visit) to the next.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub server_mute: bool,
    /// Deafened by a moderator ([`VOICE_MOD_FEATURE`]): the server passes on nobody's voice
    /// to them until a moderator undeafens them. Unlike deafening yourself, it doesn't mute
    /// them (that's `server_mute`). It stays like `server_mute`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub server_deaf: bool,
    /// In the server's AFK channel (0.16.23; [`ServerInfo::afk_channel`]), which is quiet, as
    /// Discord's is: the server passes on nobody's voice there, takes no camera or screen share,
    /// and plays no soundboard sounds. `server_mute` is said with it, so an app from before shows
    /// them muted too; whether a moderator muted them besides isn't said till they're out of it.
    /// (Not said in one that does nothing: [`AfkDoes::Nothing`].)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub afk: bool,
    /// And one where they hear nothing either (0.16.24, [`AfkDoes::Deafens`]): said with `afk`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub afk_deaf: bool,
    #[serde(default)]
    pub tracks: Vec<TrackInfo>,
    /// Per-session X25519 public key used for E2EE key exchange (base64url).
    pub e2ee_pub: String,
    /// Ed25519 signature by `user_id` binding `e2ee_pub` to the channel (base64url).
    pub e2ee_sig: String,
}

/// Your own mute and deafen, as the server last saw them.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct SelfVoiceState {
    pub self_mute: bool,
    pub self_deaf: bool,
}

/// One media key, wrapped for one recipient.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct WrappedKey {
    pub to: SessionId,
    #[serde(with = "crate::b64::bytes")]
    pub nonce: Vec<u8>,
    #[serde(with = "crate::b64::bytes")]
    pub ct: Vec<u8>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ClientFrame {
    pub id: u64,
    pub req: Request,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    /// Must be the first request. `sig` signs [`crate::crypto::login_transcript`].
    Login {
        proto: u32,
        user_id: UserId,
        #[serde(with = "crate::b64::bytes")]
        sig: Vec<u8>,
        name: String,
        #[serde(default)]
        invite: Option<String>,
        #[serde(default)]
        client: String,
        /// What this app knows beyond protocol v1 (see [`GROUPS_CAP`]).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        caps: Vec<String>,
        /// Invisible from the start ([`INVISIBLE_FEATURE`]): its person isn't shown online here,
        /// not even for the moment before a `SetInvisible` would say so. (A server without the
        /// feature never reads it.)
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        invisible: bool,
    },
    SendMessage {
        channel_id: ChannelId,
        content: String,
        #[serde(default)]
        reply_to: Option<MessageId>,
        /// Client-chosen id echoed in `MessageCreated` so the sender can match its pending copy.
        #[serde(default)]
        nonce: String,
        /// Files uploaded with a file stream first (needs [`FILES_FEATURE`]).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        attachments: Vec<String>,
        /// The message, end-to-end encrypted ([`SEALED_FEATURE`]; `content` is then empty,
        /// and the attachments are [`FileKind::Sealed`] uploads).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sealed: Option<crate::sealed::Sealed>,
    },
    EditMessage {
        message_id: MessageId,
        #[serde(default)]
        content: String,
        /// The new text, end-to-end encrypted ([`SEALED_FEATURE`]).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sealed: Option<crate::sealed::Sealed>,
    },
    DeleteMessage {
        message_id: MessageId,
    },
    React {
        message_id: MessageId,
        emoji: String,
        add: bool,
    },
    FetchHistory {
        channel_id: ChannelId,
        #[serde(default)]
        before: Option<MessageId>,
        limit: u32,
    },
    Typing {
        channel_id: ChannelId,
    },
    /// This connection's Pyr is idle, or back ([`IDLE_FEATURE`]).
    SetIdle {
        idle: bool,
        /// (0.13.28, to servers with [`AWAY_FEATURE`]) Whether its person is away: no key, no
        /// mouse and nothing said for [`AWAY_AFTER_SECS`]. Idle set by hand isn't away, and
        /// only away counts for the AFK channel. Left out (older Pyrs), idle is taken as away.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        away: Option<bool>,
    },
    /// Do Not Disturb on this connection's Pyr, or off again ([`DND_FEATURE`]).
    SetDnd {
        dnd: bool,
    },
    /// Invisible on this connection's Pyr, or seen again ([`INVISIBLE_FEATURE`]).
    SetInvisible {
        invisible: bool,
    },
    /// What's going on with me, or nothing said any more ([`CUSTOM_STATUS_FEATURE`]).
    SetCustomStatus {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<CustomStatus>,
        /// When it was set (ms since 1970): of a person's Pyrs, the latest one's shows.
        #[serde(default)]
        at: i64,
    },
    CreateChannel {
        name: String,
        kind: ChannelKind,
        /// Private from the start ([`PRIVATE_CHANNELS_FEATURE`]): only these roles (and admins).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        private: bool,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        view_roles: Vec<RoleId>,
    },
    UpdateChannel {
        channel_id: ChannelId,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        topic: Option<String>,
    },
    DeleteChannel {
        channel_id: ChannelId,
    },
    /// Puts a channel just above `before` (another of the same kind), or last with none
    /// ([`CHANNEL_ORDER_FEATURE`]; needs Manage channels).
    MoveChannel {
        channel_id: ChannelId,
        #[serde(default)]
        before: Option<ChannelId>,
    },
    /// Who can see a channel and who can send messages in it ([`PRIVATE_CHANNELS_FEATURE`];
    /// needs Manage channels).
    SetChannelAccess {
        channel_id: ChannelId,
        private: bool,
        #[serde(default)]
        view_roles: Vec<RoleId>,
        read_only: bool,
        #[serde(default)]
        post_roles: Vec<RoleId>,
    },
    CreateInvite {
        #[serde(default)]
        max_uses: Option<u32>,
        #[serde(default)]
        expires_secs: Option<u64>,
        /// An invite of mine with the same settings that still works comes back instead of a
        /// new one ([`INVITES_FEATURE`]).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        reuse: bool,
    },
    /// The invites that still work ([`INVITES_FEATURE`]): everyone's for those who can manage
    /// the server, one's own for the rest. Replies `Invites`.
    ListInvites {},
    /// The audit log ([`AUDIT_FEATURE`], [`perm::VIEW_AUDIT_LOG`]): [`AUDIT_PAGE`] entries,
    /// newest first, from before the entry `before` (the first page without it); only what `by`
    /// did, or only `action`, when given. Replies `AuditLog`.
    AuditLog {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        before: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<UserId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        action: Option<AuditAction>,
    },
    /// Takes an invite back ([`INVITES_FEATURE`]): one's own, or anyone's for those who can
    /// manage the server.
    RevokeInvite {
        code: String,
    },
    /// The community's own short link, `https://pyr.gg/<code>` (the owner only; `None` takes
    /// it away). Replies `Invites` once pyr.gg has it.
    SetVanity {
        #[serde(default)]
        code: Option<String>,
    },
    /// Whether the server lists its invites at pyr.gg (the owner only).
    SetShortLinks {
        on: bool,
    },
    /// An invite for one bot ([`BOTS_FEATURE`]; needs Manage server). Replies `InviteCreated`.
    CreateBotInvite {},
    SetRole {
        user_id: UserId,
        role: Role,
    },
    Kick {
        user_id: UserId,
    },
    Ban {
        user_id: UserId,
    },
    UpdateProfile {
        name: String,
    },
    UpdateServer {
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        description: Option<String>,
    },
    /// Join a voice channel (or, with [`DM_CALLS_FEATURE`], a direct message's call).
    /// Answered with `VoiceReady`.
    VoiceJoin {
        channel_id: ChannelId,
        e2ee_pub: String,
        e2ee_sig: String,
        self_mute: bool,
        self_deaf: bool,
    },
    VoiceLeave,
    VoiceState {
        self_mute: bool,
        self_deaf: bool,
    },
    Publish {
        track: TrackInfo,
    },
    Unpublish {
        track: u8,
    },
    Subscribe {
        session: SessionId,
        track: u8,
    },
    Unsubscribe {
        session: SessionId,
        track: u8,
    },
    RequestKeyframe {
        session: SessionId,
        track: u8,
    },
    /// I walked away (my AFK key), or I'm back ([`AFK_KEY_FEATURE`]): back from any of my Pyrs
    /// ends it on all of them.
    SayAfk {
        afk: bool,
    },
    /// Ask `on`'s sharer to let me draw on their screen share, watching it
    /// ([`SCREEN_DRAW_FEATURE`]): they get [`Event::DrawAsked`].
    AskDraw {
        on: SessionId,
    },
    /// Let someone draw on my screen share, or not, or no longer: they hear
    /// [`Event::DrawAnswered`]. It lasts while both are in the call.
    AnswerDraw {
        to: SessionId,
        allow: bool,
    },
    /// Draw on `on`'s screen share, watching it, let by its sharer: `data` is a part of
    /// a line ([`crate::draw::DrawPart`]), encrypted with my call key (`epoch`, `seq`, as my
    /// media is). The sharer and everyone else watching get [`Event::Drawn`].
    Draw {
        on: SessionId,
        epoch: u16,
        seq: u32,
        #[serde(with = "crate::b64::bytes")]
        data: Vec<u8>,
    },
    /// Something of an app's for others in my voice channel ([`PLAY_FEATURE`]): everyone else
    /// there, or these. `data` is a [`crate::play::Note`], encrypted with my call key (`epoch`,
    /// `seq`, as my media is). They get [`Event::Played`].
    Play {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        to: Vec<SessionId>,
        epoch: u16,
        seq: u32,
        #[serde(with = "crate::b64::bytes")]
        data: Vec<u8>,
    },
    E2eeKeys {
        epoch: u16,
        keys: Vec<WrappedKey>,
    },
    Ping {
        t: u64,
    },
    // ---- roles ([`ROLES_FEATURE`])
    CreateRole {
        name: String,
        color: u32,
        perms: u64,
        #[serde(default)]
        hoist: bool,
    },
    UpdateRole {
        role_id: RoleId,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        color: Option<u32>,
        #[serde(default)]
        perms: Option<u64>,
        #[serde(default)]
        hoist: Option<bool>,
        /// Move it up (+1) or down (-1) in the order.
        #[serde(default)]
        shift: i32,
    },
    DeleteRole {
        role_id: RoleId,
    },
    SetMemberRoles {
        user_id: UserId,
        roles: Vec<RoleId>,
    },
    /// Profile picture ([`AVATARS_FEATURE`]): a file uploaded as [`FileKind::Avatar`], or none.
    SetAvatar {
        #[serde(default)]
        file_id: Option<String>,
    },
    /// Add one of the server's own emoji ([`EMOJI_FEATURE`]; needs Manage emoji): a picture
    /// uploaded as [`FileKind::Avatar`].
    AddEmoji {
        name: String,
        file_id: String,
        #[serde(default)]
        animated: bool,
    },
    /// Keep a picture uploaded as an attachment (and not sent) as one of the server's GIFs
    /// ([`GIFS_FEATURE`]; needs Manage emoji, GIFs and sounds).
    AddGif {
        name: String,
        file_id: String,
    },
    RemoveGif {
        id: String,
    },
    RenameGif {
        id: String,
        name: String,
    },
    /// Remove one (needs Manage emoji), or rename it when `name` is given.
    RemoveEmoji {
        id: String,
    },
    RenameEmoji {
        id: String,
        name: String,
    },
    /// Add one of the server's soundboard sounds ([`SOUNDBOARD_FEATURE`]; needs Manage emoji
    /// and sounds): a file uploaded as [`FileKind::Sound`].
    AddSound {
        file_id: String,
        name: String,
        #[serde(default)]
        emoji: String,
        #[serde(default = "full_volume")]
        volume: f32,
    },
    /// Change a sound's name, emoji or volume (what's given).
    EditSound {
        id: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        emoji: Option<String>,
        #[serde(default)]
        volume: Option<f32>,
    },
    RemoveSound {
        id: String,
    },
    /// Play a sound for everyone in your voice channel: a [`FileKind::Sound`] file on this
    /// server (any, not only the server's own sounds), or a built-in one
    /// (`builtin:<id>`, see [`crate::sound::is_builtin`]). Everyone there (you included) gets
    /// `SoundPlayed`.
    PlaySound {
        sound: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        emoji: String,
        #[serde(default = "full_volume")]
        volume: f32,
    },
    /// Poker ([`POKER_FEATURE`]).
    Poker {
        msg: pyr_poker::net::ToServer,
    },
    /// Ask someone to be friends ([`FRIENDS_FEATURE`]); accepts if they already asked you.
    FriendRequest {
        user_id: UserId,
    },
    FriendAccept {
        user_id: UserId,
    },
    /// Decline, cancel or unfriend.
    FriendRemove {
        user_id: UserId,
    },
    /// Block someone: no direct messages or friend requests between you, and any friendship
    /// ends. They aren't told.
    Block {
        user_id: UserId,
    },
    Unblock {
        user_id: UserId,
    },
    /// Set or remove the server's icon ([`ICONS_FEATURE`]; needs Manage server): a file
    /// uploaded as [`FileKind::Avatar`].
    SetServerIcon {
        #[serde(default)]
        file_id: Option<String>,
    },
    /// Owner only ([`GIPHY_FEATURE`]): the GIPHY key everyone's GIF search here uses (empty
    /// turns GIF search off).
    SetGiphyKey {
        key: String,
    },
    /// Owner only ([`KLIPY_FEATURE`]): the KLIPY app key everyone's KLIPY GIF search here uses
    /// (empty turns it off).
    SetKlipyKey {
        key: String,
    },
    /// Instead of `Login` ([`BUGS_FEATURE`]): send a bug report, no account needed.
    ReportBug {
        report: BugReport,
    },
    /// Owner only: the reports (newest first), answered with `Bugs`.
    ListBugs,
    /// Owner only.
    SetBugStatus {
        id: i64,
        status: BugStatus,
    },
    /// Owner only: collect bug reports here, or stop.
    SetBugReports {
        on: bool,
    },
    /// Instead of `Login` ([`PLUGINS_FEATURE`]): send a plugin in for the Pyr Library, no
    /// account needed.
    SubmitPlugin {
        submission: PluginSubmission,
    },
    /// Owner only: what's been sent in (newest first, without files), answered with
    /// `PluginSubmissions`.
    ListPluginSubmissions,
    /// Owner only: one submission with its files, answered with `PluginSubmission`.
    GetPluginSubmission {
        id: i64,
    },
    /// Owner only; `note` is for the sender (they see it with `MySubmissions`).
    SetPluginSubmissionStatus {
        id: i64,
        status: SubmissionStatus,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        note: String,
    },
    /// After `SubmitPlugin` with `parts`: more of its files, in order (a big file in pieces,
    /// one after another under its path: see `SUBMISSION_PIECE`).
    SubmissionPart {
        files: Vec<SourceFile>,
    },
    /// Instead of `Login`: the plugins and skins this Pyr id sent in here and where each
    /// stands, answered with `MySubmissions`. `sig` signs
    /// [`crate::crypto::submission_transcript`] of [`my_submissions_digest`].
    MySubmissions {
        author_id: UserId,
        sig: String,
    },
    /// Owner only: one file of a submission (a skin's bigger files aren't in
    /// `PluginSubmission`'s reply), answered with `SubmissionFile`.
    GetSubmissionFile {
        id: i64,
        path: String,
        /// Where in the file's data (its base64) to start (0.13.14): a big file comes in
        /// parts, each a reply of its own (one reply can't hold it all).
        #[serde(default, skip_serializing_if = "is_zero_u64")]
        offset: u64,
        /// The most of it to send in this part (0: as much as fits a reply).
        #[serde(default, skip_serializing_if = "is_zero_u64")]
        len: u64,
    },
    /// Owner only: collect plugins here, or stop.
    SetPluginSubmissions {
        on: bool,
    },
    /// Start (or find) the direct message conversation with a member ([`DMS_FEATURE`]).
    /// Answered with `DmOpened`.
    OpenDm {
        user_id: UserId,
    },
    /// Server mute someone in voice, or unmute them ([`VOICE_MOD_FEATURE`], needs
    /// [`perm::MUTE_MEMBERS`]; not someone with the same or a higher role, though you can
    /// yourself). Everyone gets their `VoiceUpserted` with `server_mute`.
    ServerMute {
        user_id: UserId,
        muted: bool,
    },
    /// Server deafen someone, or undeafen them: like `ServerMute`, with
    /// [`perm::DEAFEN_MEMBERS`] and `server_deaf`.
    ServerDeafen {
        user_id: UserId,
        deafened: bool,
    },
    /// Move someone in one of the server's voice channels to another ([`MOVE_FEATURE`], with
    /// [`perm::MOVE_MEMBERS`]): their Pyr is told to join it ([`Event::MoveTo`]).
    MoveMember {
        user_id: UserId,
        channel_id: ChannelId,
    },
    /// The AFK channel and how long away before the move there ([`AFK_FEATURE`], with
    /// [`perm::MANAGE_SERVER`]): a voice channel everyone can see, or None to turn it off.
    SetAfk {
        #[serde(default)]
        channel_id: Option<ChannelId>,
        #[serde(default)]
        minutes: u32,
        /// What it does to whoever's in it ([`AFK_DOES_FEATURE`]). Left out (older Pyrs): what it did.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        does: Option<AfkDoes>,
    },
    /// Ring the other person in a direct message whose call you're in ([`DM_CALLS_FEATURE`]),
    /// or everyone else in a group's: they get `Ringing`, on every device they're on.
    Ring {
        channel_id: ChannelId,
        /// It's a video call (said when it rings).
        #[serde(default)]
        video: bool,
        /// The call moved here from this conversation (people were added to it): whoever's
        /// still in that one comes along.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        moved_from: Option<ChannelId>,
    },
    /// Invite someone to the voice channel I'm in ([`VOICE_INVITE_FEATURE`]): they get
    /// `VoiceInvite` on every Pyr they're on (if they can see the channel).
    InviteToVoice {
        user_id: UserId,
    },
    /// Don't answer a direct message's (or group's) call ([`DM_CALLS_FEATURE`]): everyone in
    /// it gets `CallDeclined` (the caller hears it was declined; your other devices stop
    /// ringing).
    DeclineCall {
        channel_id: ChannelId,
    },
    /// Start a group conversation with these members (2 to 9 others; [`GROUPS_FEATURE`]).
    /// Answered with `GroupUpserted`, which everyone in it gets.
    CreateGroup {
        members: Vec<UserId>,
    },
    /// Add people to a group I'm in (up to [`MAX_GROUP`] in all).
    AddToGroup {
        channel_id: ChannelId,
        members: Vec<UserId>,
    },
    /// Leave a group (I get `GroupRemoved`, the others its new `GroupUpserted`).
    LeaveGroup {
        channel_id: ChannelId,
    },
    /// Name a group I'm in ("" takes the name off).
    RenameGroup {
        channel_id: ChannelId,
        name: String,
    },
    /// For another member's Pyr ([`HANDSHAKE_FEATURE`]): the JSON of a
    /// [`crate::handshake::Handshake`], passed on as it is.
    Handshake {
        to: UserId,
        data: String,
    },
    /// All my vouches here ([`VOUCHES_FEATURE`]), in place of the ones before.
    SetVouches {
        vouches: Vec<Vouch>,
    },
    /// The vouches these people made here ([`VOUCHES_FEATURE`]): answered with `Vouches`.
    GetVouches {
        by: Vec<UserId>,
    },
    /// The vouches for me here, made by the people who made sure it's me
    /// ([`VOUCHES_FOR_ME_FEATURE`]): answered with `Vouches`.
    GetVouchesForMe {},
    /// My message key ([`SEALED_FEATURE`]), so others can give me conversation keys.
    PublishMessageKey {
        key: crate::sealed::MessageKey,
    },
    /// Who can read a conversation, with their message keys ([`SEALED_FEATURE`]): answered
    /// with `Readers`, a page at a time (from after `after`).
    ChannelReaders {
        channel_id: ChannelId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<UserId>,
    },
    /// Give conversation keys to people who can read there ([`SEALED_FEATURE`]): each is
    /// passed on to its Pyrs that are online (`KeyShares`) and kept for when they ask.
    ShareKeys {
        channel_id: ChannelId,
        shares: Vec<crate::sealed::NewShare>,
    },
    /// The conversation keys given to me ([`SEALED_FEATURE`]): answered with `KeyShares`.
    /// The ones nobody gave me yet are asked for: the Pyrs that have them hear of it
    /// (`KeysWanted`), now or when they're next here.
    GetKeys {
        channel_id: ChannelId,
        keys: Vec<crate::sealed::KeyRef>,
    },
    /// A request this server doesn't know (from a newer app).
    #[serde(other)]
    Unknown,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ServerFrame {
    #[serde(default)]
    pub re: u64,
    pub ev: Event,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadRequest,
    Unauthorized,
    Forbidden,
    NotFound,
    InviteInvalid,
    Banned,
    RateLimited,
    VersionMismatch,
    Internal,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// Poker ([`POKER_FEATURE`]): a table's news, a record, the lobby.
    Poker {
        msg: pyr_poker::net::ToApp,
    },
    /// First frame from the server. `nonce` is signed in the login transcript.
    Hello {
        proto: u32,
        server_name: String,
        #[serde(with = "crate::b64::bytes")]
        nonce: Vec<u8>,
    },
    /// Login succeeded: full snapshot of the community.
    Ready {
        me: Member,
        server: ServerInfo,
        channels: Vec<Channel>,
        members: Vec<Member>,
        voice: Vec<VoiceParticipant>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        roles: Vec<RoleDef>,
        /// What this server supports beyond protocol v1 (see [`ROLES_FEATURE`] and friends).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        features: Vec<String>,
        /// My direct message conversations ([`DMS_FEATURE`]).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        dms: Vec<Dm>,
        /// My friends, friend requests and blocks ([`FRIENDS_FEATURE`]).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        relations: Vec<Relation>,
        /// My group conversations ([`GROUPS_FEATURE`]; for apps that know them).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        groups: Vec<Group>,
        /// The server's own version (0.16.25; servers before it don't say). One newer than the app's
        /// means a release is out that the app may not have heard of: it looks for it at once, and
        /// believes only what that look finds, signed (see the app's `update`).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        version: String,
    },
    Ok,
    /// Reply to an idea sent with `ReportBug` that was the same as one already there: it
    /// counts as one more asking for that one (its title).
    IdeaJoined {
        title: String,
    },
    /// Reply to `ListBugs`.
    Bugs {
        reports: Vec<BugEntry>,
    },
    /// Reply to `ListPluginSubmissions`.
    PluginSubmissions {
        list: Vec<SubmissionEntry>,
    },
    /// Reply to `GetPluginSubmission`. Files too big to come along (a skin's) are in `more`,
    /// each fetched with `GetSubmissionFile`.
    PluginSubmission {
        entry: SubmissionEntry,
        files: Vec<SourceFile>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        more: Vec<FileDigest>,
    },
    /// Reply to a signed `SubmitPlugin` (an unsigned one gets `Ok`, as before): its number
    /// here, for sending a new version of it later.
    Submitted {
        id: i64,
    },
    /// Reply to `MySubmissions`: newest first.
    MySubmissions {
        list: Vec<SubmissionEntry>,
    },
    /// Reply to `GetSubmissionFile`.
    SubmissionFile {
        id: i64,
        path: String,
        /// This part of the file's data (its base64), from `offset`.
        data: String,
        #[serde(default)]
        offset: u64,
        /// How long the file's data is in all (0 from servers before 0.13.14: it's all here).
        #[serde(default)]
        size: u64,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
    History {
        channel_id: ChannelId,
        messages: Vec<Message>,
        /// True when there is nothing older than the oldest returned message.
        complete: bool,
    },
    InviteCreated {
        code: String,
        link: String,
        /// `https://pyr.gg/<code>` once pyr.gg lists it ([`INVITES_FEATURE`]).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        short: Option<String>,
        /// Why there's no short link, when short links are on but this one couldn't be listed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        short_problem: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expires_at: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_uses: Option<u32>,
        /// Times it's been used (a reused invite may have been).
        #[serde(default, skip_serializing_if = "is_zero_u32")]
        uses: u32,
        /// The community's own link, when it has one (`https://pyr.gg/<vanity>`, set by the
        /// owner or someone who can manage the server): what Invite People shows everyone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vanity: Option<String>,
        /// Its full link (`pyr://host/<vanity>/fp`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vanity_link: Option<String>,
    },
    /// Reply to `AuditLog`: newest first, and whether there are more before the last.
    AuditLog {
        entries: Vec<AuditEntry>,
        #[serde(default)]
        more: bool,
    },
    /// Reply to `ListInvites` (and to `SetVanity`).
    Invites {
        invites: Vec<InviteInfo>,
        /// The community's own code (`https://pyr.gg/<vanity>`), if it has one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vanity: Option<String>,
        /// The server lists its invites at pyr.gg.
        #[serde(default)]
        short_links: bool,
        /// Why short links can't work for this server now, if they can't (its address only
        /// works nearby, or it was started without them).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        short_links_problem: Option<String>,
    },
    /// Reply to `VoiceJoin`.
    VoiceReady {
        session: SessionId,
        participants: Vec<VoiceParticipant>,
        /// Muted and deafened as you were when you left voice here, if that was only a few
        /// minutes ago: an app that doesn't know (one just updated from a version that didn't
        /// remember) comes back the way you were.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        before: Option<SelfVoiceState>,
    },
    MessageCreated {
        message: Message,
        #[serde(default)]
        nonce: String,
    },
    MessageUpdated {
        message: Message,
    },
    MessageDeleted {
        channel_id: ChannelId,
        message_id: MessageId,
    },
    Typing {
        channel_id: ChannelId,
        user_id: UserId,
    },
    ChannelUpserted {
        channel: Channel,
    },
    ChannelDeleted {
        channel_id: ChannelId,
    },
    MemberUpserted {
        member: Member,
    },
    MemberRemoved {
        user_id: UserId,
    },
    ServerUpdated {
        server: ServerInfo,
    },
    /// Where I stand with someone changed (none: nothing between us now).
    RelationUpdated {
        user_id: UserId,
        #[serde(default)]
        kind: Option<RelationKind>,
    },
    VoiceUpserted {
        participant: VoiceParticipant,
    },
    VoiceRemoved {
        session: SessionId,
        user_id: UserId,
        channel_id: ChannelId,
    },
    /// Sent to a publisher: a subscriber needs a keyframe on `track`.
    KeyframeRequested {
        track: u8,
    },
    /// Sent to a publisher that knows it ([`VIDEO_FEEDBACK_CAP`]), twice a second while
    /// anyone watches `track`: how each viewer's connection is getting on with it.
    VideoFeedback {
        track: u8,
        viewers: Vec<ViewerFeedback>,
    },
    E2eeKey {
        from: SessionId,
        epoch: u16,
        #[serde(with = "crate::b64::bytes")]
        nonce: Vec<u8>,
        #[serde(with = "crate::b64::bytes")]
        ct: Vec<u8>,
    },
    /// You were removed from the server (kick/ban). The connection closes afterwards.
    Kicked {
        reason: String,
    },
    Pong {
        t: u64,
    },
    RoleUpserted {
        role: RoleDef,
    },
    RoleDeleted {
        role_id: RoleId,
    },
    /// A direct message conversation I'm in was started (by me or the other person).
    DmOpened {
        dm: Dm,
    },
    /// Someone's calling you in a direct message ([`DM_CALLS_FEATURE`]): it rings until you
    /// answer (`VoiceJoin` with its id), decline (`DeclineCall`), they hang up (their
    /// `VoiceRemoved`), or a while goes by.
    Ringing {
        channel_id: ChannelId,
        from: UserId,
        #[serde(default)]
        video: bool,
        /// The call moved here from this conversation (see `Ring`): if you're in that call,
        /// come along.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        moved_from: Option<ChannelId>,
    },
    /// `from` invites you to the voice channel they're in ([`VOICE_INVITE_FEATURE`]).
    VoiceInvite {
        channel_id: ChannelId,
        from: UserId,
    },
    /// `by` declined the call in a direct message or group (sent to everyone in it).
    CallDeclined {
        channel_id: ChannelId,
        by: UserId,
    },
    /// `by` moved me to another voice channel ([`MOVE_FEATURE`]): join it (sent only to the
    /// connection in voice, and only to apps with [`MOVE_CAP`]).
    MoveTo {
        channel_id: ChannelId,
        by: UserId,
    },
    /// A group conversation I'm in was started or changed (who's in it, its name).
    GroupUpserted {
        group: Group,
    },
    /// I'm no longer in this group (I left).
    GroupRemoved {
        channel_id: ChannelId,
    },
    /// Someone watching my screen share asks to draw on it (see [`Request::AskDraw`]).
    DrawAsked {
        from: SessionId,
    },
    /// `on` lets me draw on their screen share, or doesn't (any more; see [`Request::AnswerDraw`]).
    DrawAnswered {
        on: SessionId,
        allow: bool,
    },
    /// Someone watching `on`'s screen share drew on it (see [`Request::Draw`]).
    Drawn {
        from: SessionId,
        on: SessionId,
        epoch: u16,
        seq: u32,
        #[serde(with = "crate::b64::bytes")]
        data: Vec<u8>,
    },
    /// Someone in my voice channel sent something of an app's (see [`Request::Play`]).
    Played {
        from: SessionId,
        epoch: u16,
        seq: u32,
        #[serde(with = "crate::b64::bytes")]
        data: Vec<u8>,
    },
    /// Someone in your voice channel played a sound (see `PlaySound`).
    SoundPlayed {
        session: SessionId,
        channel_id: ChannelId,
        sound: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        emoji: String,
        #[serde(default = "full_volume")]
        volume: f32,
    },
    /// From another member's Pyr ([`HANDSHAKE_FEATURE`]; see `Request::Handshake`).
    Handshake {
        from: UserId,
        data: String,
    },
    /// The vouches asked for (`GetVouches`).
    Vouches {
        vouches: Vec<Vouch>,
    },
    /// Who can read a conversation (`ChannelReaders`): with their message keys, and those
    /// without one yet (their Pyr hasn't published one: older, or not here since).
    Readers {
        channel_id: ChannelId,
        readers: Vec<crate::sealed::MessageKey>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        keyless: Vec<UserId>,
        /// More after the last of these (ask again with `after`).
        #[serde(default)]
        more: bool,
    },
    /// Conversation keys given to me (`GetKeys`, or just given).
    KeyShares {
        channel_id: ChannelId,
        shares: Vec<crate::sealed::KeyShare>,
    },
    /// Someone who can read a conversation asks for keys I have (`GetKeys`).
    KeysWanted {
        channel_id: ChannelId,
        by: crate::sealed::MessageKey,
        keys: Vec<crate::sealed::KeyRef>,
    },
    /// An event this app doesn't know (from a newer server); ignored.
    #[serde(other)]
    Unknown,
}

impl Event {
    pub fn error(code: ErrorCode, message: impl Into<String>) -> Event {
        Event::Error { code, message: message.into() }
    }
}

/// Rules shared by client and server for names.
pub fn clean_name(raw: &str, max_chars: usize) -> Option<String> {
    let collapsed: String = raw
        .chars()
        .filter(|c| !c.is_control() && !is_invisible(*c))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let trimmed: String = collapsed.chars().take(max_chars).collect();
    if trimmed.is_empty() { None } else { Some(trimmed) }
}

/// What an author's name in the Pyr Library is told apart by: its letters and digits, in
/// lower case, with letters that look alike made the same (Cyrillic and Greek letters that look
/// Latin, accented letters, full-width ones, 0 and o, and 1, i and l, which are hard to tell
/// apart in many fonts; rn and m, vv and w). "Firelit Games", "firelit-games" and "FireIit Gаmes"
/// (a capital i, a Cyrillic а) are one name: whoever has it has them all.
pub fn author_key(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        // Full-width forms (Ｆ) as the letters they are.
        let c = match c as u32 {
            0xFF01..=0xFF5E => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            _ => c,
        };
        for c in c.to_lowercase() {
            let c = match c {
                'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' | 'а' | 'α' => 'a',
                'в' | 'β' | 'ь' => 'b',
                'ç' | 'ć' | 'č' | 'с' | 'ϲ' => 'c',
                'ď' | 'đ' | 'ð' | 'ԁ' => 'd',
                'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' | 'е' | 'ё' | 'ε' => 'e',
                'ğ' | 'ġ' | 'ɡ' => 'g',
                'н' | 'һ' | 'η' => 'h',
                'ĵ' | 'ј' => 'j',
                'ķ' | 'к' | 'κ' => 'k',
                // 1, i and l (and their look-alikes) are one letter here.
                '1' | '|' | 'i' | 'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' | 'ɩ' | 'і' | 'ї' | 'ι' | 'ӏ' | 'l' | 'ĺ' | 'ļ' | 'ľ' | 'ł' => 'l',
                'м' | 'μ' => 'm',
                'ñ' | 'ń' | 'ň' | 'п' | 'ν' => 'n',
                '0' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' | 'о' | 'ο' | 'σ' => 'o',
                'р' | 'ρ' => 'p',
                'ř' | 'г' => 'r',
                'ś' | 'š' | 'ş' | 'ѕ' => 's',
                'ť' | 'т' | 'τ' => 't',
                'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'υ' => 'u',
                'ѵ' => 'v',
                'ŵ' | 'ω' | 'ш' => 'w',
                'х' | 'χ' => 'x',
                'ý' | 'ÿ' | 'у' | 'γ' => 'y',
                'ź' | 'ž' | 'ż' | 'ζ' => 'z',
                c => c,
            };
            if c.is_alphanumeric() {
                out.push(c);
            }
        }
    }
    out.replace("rn", "m").replace("vv", "w")
}

/// Characters that show as nothing (zero-width spaces and joiners, text-direction overrides,
/// blank "filler" letters...): kept out of names so nobody is invisible or look-alike, and
/// no name flips the text around it.
pub fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}' | '\u{180B}'..='\u{180F}'
        | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{2800}' | '\u{3164}'
        | '\u{FE00}'..='\u{FE0E}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFF8}' | '\u{1D159}' | '\u{1D173}'..='\u{1D17A}'
        | '\u{E0000}'..='\u{E007F}')
}

/// A member's display name: like [`clean_name`] (32 characters), and not one that would read
/// as a mention of everybody.
pub fn clean_member_name(raw: &str) -> Option<String> {
    let name = clean_name(raw, 32)?;
    let bare = name.trim_start_matches('@').to_lowercase();
    if bare == "everyone" || bare == "here" {
        return None;
    }
    Some(name)
}

/// Channel names keep their spacing and capitals, text channels' too (unlike Discord's
/// lower-case names with dashes): "📜 Rules", "🎮 Game Night". Emoji are welcome, and stay
/// whole (see [`clean_name_with_emoji`]).
pub fn clean_channel_name(raw: &str, _kind: ChannelKind) -> Option<String> {
    clean_name_with_emoji(raw, 64)
}

/// [`clean_name`], except that an emoji made of several stays whole: the zero-width joiner
/// between two pictures (👩‍💻, 🏳️‍🌈) and the tag letters of a flag like Scotland's are kept.
/// Anywhere else they're taken out, as in every other name.
pub fn clean_name_with_emoji(raw: &str, max_chars: usize) -> Option<String> {
    let chars: Vec<char> = raw.chars().collect();
    let mut kept: Vec<char> = Vec::with_capacity(chars.len());
    let mut in_tags = false;
    for (i, &c) in chars.iter().enumerate() {
        let keep = match c {
            '\u{200D}' => {
                in_tags = false;
                let before = kept.iter().rev().find(|p| !is_emoji_tweak(**p)).copied();
                let after = chars.get(i + 1).copied();
                before.is_some_and(is_pictograph) && after.is_some_and(is_pictograph)
            }
            // A subdivision flag: 🏴 and tag letters, ended by the cancel tag.
            '\u{E0020}'..='\u{E007E}' => {
                in_tags = in_tags || kept.last() == Some(&'\u{1F3F4}');
                in_tags
            }
            '\u{E007F}' => std::mem::take(&mut in_tags),
            c => {
                in_tags = false;
                !c.is_control() && !is_invisible(c)
            }
        };
        if keep {
            kept.push(c);
        }
    }
    let collapsed = kept.iter().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let mut trimmed: String = collapsed.chars().take(max_chars).collect();
    // (A cut in the middle of an emoji leaves no joiner dangling.)
    while trimmed.ends_with('\u{200D}') {
        trimmed.pop();
    }
    if trimmed.is_empty() { None } else { Some(trimmed) }
}

/// What may come between a picture and a joiner: the emoji-style selector and skin tones.
fn is_emoji_tweak(c: char) -> bool {
    matches!(c, '\u{FE0F}' | '\u{1F3FB}'..='\u{1F3FF}')
}

/// A picture an emoji sequence is made of (the emoji blocks, roughly).
fn is_pictograph(c: char) -> bool {
    matches!(c as u32, 0x00A9 | 0x00AE | 0x203C | 0x2049 | 0x2122 | 0x2139 | 0x2190..=0x2BFF | 0x3030 | 0x303D | 0x3297 | 0x3299 | 0x1F000..=0x1FAFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_idea_asked_two_ways_is_one_idea() {
        let same = [
            (("Drag channels to reorder", "Let me drag and drop channels up and down"), ("Reorder channels by dragging", "I want to drag the channels into a different order")),
            (("Mute my stream's sound", "A button to mute my stream audio from my end"), ("Stream audio mute", "Please let me mute the sound of my stream")),
            (("Dark mode for the website", ""), ("Website dark mode", "the site is too bright")),
            (("Push to talk on a mouse button", "Use mouse button 4 for PTT"), ("Mouse buttons for push to talk", "")),
        ];
        for (a, b) in same {
            assert!(same_idea(a, b) >= SAME_IDEA, "{a:?} / {b:?}: {}", same_idea(a, b));
            assert!(same_idea(b, a) >= SAME_IDEA, "both ways round");
        }
        let different = [
            (("Drag channels to reorder", "Let me drag and drop channels up and down"), ("Mute my stream's sound", "A button to mute my stream audio")),
            (("Dark mode for the website", ""), ("Dark mode for the app", "the app should have a dark mode for night")),
            (("Push to talk on a mouse button", ""), ("Mute button for my stream", "")),
            (("Poker tournaments with prizes", ""), ("Poker chips for winning", "")),
            (("Add emoji reactions to messages", ""), ("Add custom emoji uploads", "")),
        ];
        for (a, b) in different {
            assert!(same_idea(a, b) < SAME_IDEA, "{a:?} / {b:?}: {}", same_idea(a, b));
        }
    }

    #[test]
    fn server_gifs_go_by_name_and_id() {
        let t = server_gif_token("party <cat>", "ab12cd");
        assert_eq!(t, "<g:party cat:ab12cd>");
        assert_eq!(server_gif_tokens(&format!("look {t} and <g:x:zz-9>")), vec![("party cat".into(), "ab12cd".into()), ("x".into(), "zz-9".into())]);
        assert!(server_gif_tokens("<g:no id:> <g:bad:a b> <:emoji:123>").is_empty());
    }

    #[test]
    fn channel_names_take_emoji_whole() {
        assert_eq!(clean_channel_name("🎮 Gaming", ChannelKind::Text).as_deref(), Some("🎮 Gaming"));
        // Text channels keep their spaces and capitals, like voice channels (not Discord's
        // "📜-rules").
        assert_eq!(clean_channel_name("  📜   Rules ", ChannelKind::Text).as_deref(), Some("📜 Rules"));
        assert_eq!(clean_channel_name("Officer Chat", ChannelKind::Text).as_deref(), Some("Officer Chat"));
        assert_eq!(clean_channel_name("🔊 Chill Zone 🎵", ChannelKind::Voice).as_deref(), Some("🔊 Chill Zone 🎵"));
        // Emoji made of several stay whole: a profession, a flag with a joiner, skin tones, a
        // keycap, Scotland's flag.
        for e in ["👩\u{200D}💻", "🏳\u{FE0F}\u{200D}🌈", "👍🏽", "1\u{FE0F}\u{20E3}", "🏴\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}", "🧑🏿\u{200D}🚀"] {
            assert_eq!(clean_channel_name(&format!("{e} crew"), ChannelKind::Voice), Some(format!("{e} crew")), "{e:?}");
        }
        // Joiners and tags anywhere else still go (no invisible look-alikes), as do the other
        // invisible characters.
        assert_eq!(clean_channel_name("ad\u{200D}min", ChannelKind::Text).as_deref(), Some("admin"));
        assert_eq!(clean_channel_name("a\u{E0061}b", ChannelKind::Text).as_deref(), Some("ab"));
        assert_eq!(clean_channel_name("🎮\u{200B}\u{202E}gaming", ChannelKind::Text).as_deref(), Some("🎮gaming"));
        assert_eq!(clean_channel_name("🎮\u{200D}", ChannelKind::Text).as_deref(), Some("🎮"));
        assert_eq!(clean_channel_name("\u{200D}\u{200D}", ChannelKind::Text), None);
    }

    /// A custom status is a line of words and emoji, no longer than it may be; it stands till its time,
    /// and shows only of someone online. A member from before 0.16.25 has none, and reads the same.
    #[test]
    fn a_custom_status_is_a_line_that_stands_till_its_time() {
        let s = |t: &str| CustomStatus::new(t, None).map(|c| c.text);
        assert_eq!(s("  Best thing:\ngrandma's   lasagna 🍝 ").as_deref(), Some("Best thing: grandma's lasagna 🍝"));
        assert_eq!(s("👨\u{200D}👩\u{200D}👧 day\u{202E}").as_deref(), Some("👨\u{200D}👩\u{200D}👧 day"));
        assert_eq!(s(" \u{200B}\n "), None);
        assert_eq!(s(&"é".repeat(500)).unwrap().chars().count(), CUSTOM_STATUS_MAX);
        let c = CustomStatus::new("back soon", Some(1_000)).unwrap();
        assert!(c.stands(999) && !c.stands(1_000));
        let mut m = Member { online: true, custom: Some(c), ..Default::default() };
        assert_eq!((m.saying(999), m.saying(1_000)), (Some("back soon"), None));
        m.online = false;
        assert_eq!(m.saying(999), None);
        let old = r#"{"user_id":"a","name":"A","role":"member","online":true}"#;
        let m: Member = serde_json::from_str(old).unwrap();
        assert!(m.custom.is_none() && !serde_json::to_string(&m).unwrap().contains("custom"));
    }

    #[test]
    fn unknown_events_and_requests_are_tolerated() {
        let f: ServerFrame = serde_json::from_str(r#"{"ev":{"type":"something_new","x":1}}"#).unwrap();
        assert!(matches!(f.ev, Event::Unknown));
        let r: ClientFrame = serde_json::from_str(r#"{"id":4,"req":{"op":"do_new_thing","y":[1]}}"#).unwrap();
        assert!(matches!(r.req, Request::Unknown));
        // Old servers' Ready (no roles, no features) still parses.
        let f: ServerFrame = serde_json::from_str(
            r#"{"ev":{"type":"ready","me":{"user_id":"a","name":"A","role":"owner","online":true},"server":{"name":"S"},"channels":[],"members":[],"voice":[]}}"#,
        )
        .unwrap();
        assert!(matches!(f.ev, Event::Ready { ref features, ref version, .. } if features.is_empty() && version.is_empty()));
        // One from after 0.16.25 says its version; and what an app doesn't know in it is passed over.
        let f: ServerFrame = serde_json::from_str(
            r#"{"ev":{"type":"ready","me":{"user_id":"a","name":"A","role":"owner","online":true},"server":{"name":"S"},"channels":[],"members":[],"voice":[],"version":"0.16.25","something_new":[1]}}"#,
        )
        .unwrap();
        assert!(matches!(f.ev, Event::Ready { ref version, .. } if version == "0.16.25"));
    }

    /// A share people may draw on says so; every other track, and what older Pyrs send, reads
    /// as one they may not. What's drawn is carried as text and read back as it was.
    #[test]
    fn a_share_says_whether_people_may_draw_on_it() {
        let t: TrackInfo = serde_json::from_str(r#"{"id":2,"kind":"screen","width":1920,"height":1080,"fps":60}"#).unwrap();
        assert!(!t.draw && t.draw_by.is_empty(), "an older Pyr's share");
        assert!(!serde_json::to_string(&t).unwrap().contains("draw"), "and it's sent as before");
        let on = TrackInfo { draw: true, draw_by: vec![4, 9], ..t };
        let s = serde_json::to_string(&on).unwrap();
        assert!(s.contains(r#""draw":true,"draw_by":[4,9]"#), "{s}");
        assert_eq!(serde_json::from_str::<TrackInfo>(&s).unwrap(), on);
        let d = Request::Draw { on: 7, epoch: 3, seq: 9, data: vec![1, 2, 250] };
        let s = serde_json::to_string(&d).unwrap();
        assert!(s.contains(r#""op":"draw""#) && !s.contains("[1,2,250]"), "{s}");
        assert!(matches!(serde_json::from_str::<Request>(&s).unwrap(), Request::Draw { on: 7, epoch: 3, seq: 9, data } if data == [1, 2, 250]));
        // (An older server knows no Draw; an older app no Drawn: neither trips on it.)
        assert!(matches!(serde_json::from_str::<Request>(r#"{"op":"draw_v9","on":1}"#).unwrap(), Request::Unknown));
        // (And what's played together, 0.17.0: to everyone there it names nobody.)
        let s = serde_json::to_string(&Request::Play { to: vec![], epoch: 1, seq: 2, data: vec![9; 3] }).unwrap();
        assert_eq!(s, r#"{"op":"play","epoch":1,"seq":2,"data":"CQkJ"}"#);
        assert!(matches!(serde_json::from_str::<Request>(&s).unwrap(), Request::Play { to, epoch: 1, seq: 2, data } if to.is_empty() && data == [9; 3]));
    }

    #[test]
    fn voice_ready_with_and_without_how_you_were() {
        // From servers that don't remember (and as old apps see new servers' replies: the
        // extra field is just skipped).
        let f: ServerFrame =
            serde_json::from_str(r#"{"re":2,"ev":{"type":"voice_ready","session":7,"participants":[]}}"#).unwrap();
        assert!(matches!(f.ev, Event::VoiceReady { session: 7, before: None, .. }));
        let ev = Event::VoiceReady {
            session: 7,
            participants: Vec::new(),
            before: Some(SelfVoiceState { self_mute: true, self_deaf: false }),
        };
        let s = serde_json::to_string(&ev).unwrap();
        assert_eq!(s, r#"{"type":"voice_ready","session":7,"participants":[],"before":{"self_mute":true,"self_deaf":false}}"#);
        let back: Event = serde_json::from_str(&s).unwrap();
        assert!(matches!(back, Event::VoiceReady { before: Some(SelfVoiceState { self_mute: true, self_deaf: false }), .. }));
        let none = serde_json::to_string(&Event::VoiceReady { session: 7, participants: Vec::new(), before: None }).unwrap();
        assert!(!none.contains("before"), "{none}");
    }

    #[test]
    fn sniffs_images() {
        assert_eq!(sniff_image(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(sniff_image(b"GIF89a...."), Some("image/gif"));
        assert_eq!(sniff_image(&[0xff, 0xd8, 0xff, 0xe0]), Some("image/jpeg"));
        assert_eq!(sniff_image(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(sniff_image(b"MZ\x90\0 an exe"), None);
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&640u32.to_be_bytes());
        png.extend_from_slice(&480u32.to_be_bytes());
        assert_eq!(image_size(&png), Some((640, 480)));
        assert_eq!(image_size(b"GIF89a\x40\x01\xf0\x00"), Some((320, 240)));
    }

    #[test]
    fn event_json_shape() {
        let f = ServerFrame { re: 3, ev: Event::Ok };
        let s = serde_json::to_string(&f).unwrap();
        assert_eq!(s, r#"{"re":3,"ev":{"type":"ok"}}"#);
        // `re` is optional for pushed events.
        let f: ServerFrame =
            serde_json::from_str(r#"{"ev":{"type":"typing","channel_id":4,"user_id":"abc"}}"#).unwrap();
        assert_eq!(f.re, 0);
        assert!(matches!(f.ev, Event::Typing { channel_id: 4, .. }));
    }

    #[test]
    fn request_roundtrip() {
        let r = ClientFrame {
            id: 1,
            req: Request::E2eeKeys {
                epoch: 2,
                keys: vec![WrappedKey { to: 5, nonce: vec![1, 2, 3], ct: vec![9; 48] }],
            },
        };
        let s = serde_json::to_string(&r).unwrap();
        let back: ClientFrame = serde_json::from_str(&s).unwrap();
        match back.req {
            Request::E2eeKeys { epoch, keys } => {
                assert_eq!(epoch, 2);
                assert_eq!(keys[0].nonce, vec![1, 2, 3]);
            }
            _ => panic!(),
        }
    }

    #[test]
    fn a_vouch_is_only_good_signed_by_who_it_says() {
        let blue = crate::crypto::Identity::generate();
        let mara = crate::crypto::Identity::generate().user_id();
        let v = Vouch::new(&blue, &mara);
        assert!(v.valid());
        let back: Vouch = serde_json::from_str(&serde_json::to_string(&v).unwrap()).unwrap();
        assert!(back.valid() && back == v);
        // Someone else's name on it, or someone else it's for: not good.
        let other = crate::crypto::Identity::generate().user_id();
        assert!(!Vouch { by: other.clone(), ..v.clone() }.valid());
        assert!(!Vouch { for_uid: other, ..v.clone() }.valid());
        // Nobody vouches for themselves.
        assert!(!Vouch::new(&blue, &blue.user_id()).valid());
    }

    #[test]
    fn idle_is_left_out_when_its_not_so_older_apps_see_what_they_always_did() {
        let m: Member = serde_json::from_str(r#"{"user_id":"u","name":"Mara","role":"member","online":true}"#).unwrap();
        assert!(!m.idle, "an older server's member is never idle");
        let json = serde_json::to_string(&m).unwrap();
        assert!(!json.contains("idle"), "{json}");
        let idle = Member { idle: true, ..m };
        assert!(serde_json::to_string(&idle).unwrap().contains(r#""idle":true"#));
        let r = serde_json::to_string(&Request::SetIdle { idle: true, away: None }).unwrap();
        assert_eq!(r, r#"{"op":"set_idle","idle":true}"#);
    }

    /// (0.13.28) Idle set by hand while here says so, away or not, to servers that know; older
    /// servers never get it, and a newer server reading an older Pyr's has no `away`.
    #[test]
    fn away_goes_with_idle_and_is_left_out_for_older_servers() {
        let r = serde_json::to_string(&Request::SetIdle { idle: true, away: Some(false) }).unwrap();
        assert_eq!(r, r#"{"op":"set_idle","idle":true,"away":false}"#);
        let old: Request = serde_json::from_str(r#"{"op":"set_idle","idle":true}"#).unwrap();
        assert!(matches!(old, Request::SetIdle { idle: true, away: None }));
        let new: Request = serde_json::from_str(&r).unwrap();
        assert!(matches!(new, Request::SetIdle { idle: true, away: Some(false) }));
    }

    #[test]
    fn names() {
        // Text channels keep their spaces and capitals too (unlike Discord's "off-topic").
        assert_eq!(clean_channel_name("  Off Topic  ", ChannelKind::Text).unwrap(), "Off Topic");
        assert_eq!(clean_channel_name("Game  Night", ChannelKind::Voice).unwrap(), "Game Night");
        assert!(clean_name("\n\t ", 10).is_none());
        assert_eq!(clean_name("abcdefghijkl", 5).unwrap(), "abcde");
    }

    #[test]
    fn a_signed_submission_covers_its_files_wherever_they_travel() {
        use crate::crypto::{Identity, submission_transcript, verify};
        let file = |path: &str, data: &[u8]| SourceFile { path: path.into(), data: crate::b64::encode(data) };
        let me = Identity::generate();
        let mut sub = PluginSubmission {
            name: "Blood Moon".into(),
            kind: SKIN_KIND.into(),
            version: "1.0".into(),
            files: vec![file("skin.json", b"{}"), file("bg.webp", b"RIFF....WEBP")],
            author_id: me.user_id(),
            ..Default::default()
        };
        // The same files inline or listed (to follow in parts) are the same digest.
        let inline = submission_digest(&sub);
        let mut listed = sub.clone();
        listed.manifest = manifest_of(&listed.files);
        listed.manifest.reverse();
        listed.files.truncate(1);
        listed.parts = 1;
        assert_eq!(submission_digest(&listed), inline);
        // Anything changed is another digest: a file, what it says, which one it updates, who.
        let mut other = sub.clone();
        other.files[1] = file("bg.webp", b"RIFF....WEBQ");
        assert_ne!(submission_digest(&other), inline);
        for change in [
            |s: &mut PluginSubmission| s.version = "1.1".into(),
            |s: &mut PluginSubmission| s.update_of = 7,
            |s: &mut PluginSubmission| s.author_id = Identity::generate().user_id(),
            |s: &mut PluginSubmission| s.kind = "addon".into(),
        ] {
            let mut c = sub.clone();
            change(&mut c);
            assert_ne!(submission_digest(&c), inline);
        }
        // Signed for one connection; another nonce or exporter (a replay) doesn't verify.
        let t = submission_transcript(b"nonce", b"exporter", &me.user_id(), &inline);
        sub.sig = crate::b64::encode(&me.sign(&t));
        let sig = crate::b64::decode(&sub.sig).unwrap();
        assert!(verify(&me.user_id(), &t, &sig));
        assert!(!verify(&me.user_id(), &submission_transcript(b"other", b"exporter", &me.user_id(), &inline), &sig));
        assert!(!verify(&me.user_id(), &submission_transcript(b"nonce", b"other", &me.user_id(), &inline), &sig));
        assert!(!verify(&me.user_id(), &submission_transcript(b"nonce", b"exporter", &me.user_id(), &my_submissions_digest()), &sig));
        // Older servers and apps: the new fields are left out when unused, and read as unused.
        let plain = PluginSubmission { name: "Dice".into(), kind: "addon".into(), ..Default::default() };
        let json = serde_json::to_string(&plain).unwrap();
        for k in ["author_id", "sig", "update_of", "manifest", "parts"] {
            assert!(!json.contains(k), "{k} in {json}");
        }
        let old: PluginSubmission = serde_json::from_str(r#"{"name":"Dice","kind":"addon","files":[]}"#).unwrap();
        assert_eq!(old, plain);
    }
}
