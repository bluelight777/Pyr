//! State shared between the engine and the UI. The UI reads it every frame; engine tasks
//! update it and request a repaint.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use pyr_proto::control::*;

use crate::config::Settings;

#[derive(Clone, Debug, PartialEq)]
pub enum ConnStatus {
    Connecting,
    Connected,
    /// Lost the connection; retrying.
    Reconnecting { attempt: u32, error: String },
    /// Gave up (bad invite, banned, version mismatch...).
    Failed(String),
}

impl ConnStatus {
    pub fn is_connected(&self) -> bool {
        matches!(self, ConnStatus::Connected)
    }
}

#[derive(Clone, Debug)]
pub struct PendingMessage {
    pub nonce: String,
    pub content: String,
    pub reply_to: Option<MessageId>,
    pub created_at: i64,
    pub failed: Option<String>,
    /// Images being uploaded with it: (file name, bytes) for the preview.
    pub files: Vec<(String, Arc<Vec<u8>>)>,
    /// "Uploading 1 of 2…" while the images go up.
    pub progress: Option<String>,
    /// (0.16.26) It's one from somewhere else, on its way here (with its links' cards as they were there).
    pub forward: Option<Onward>,
}

/// (0.16.26) What a forwarded message has besides its words and pictures.
#[derive(Clone, Debug, Default)]
pub struct Onward {
    pub of: pyr_proto::sealed::Forwarded,
    pub cards: Vec<crate::sealed::NewCard>,
}

#[derive(Clone, Debug, Default)]
pub struct ChannelLog {
    pub messages: Vec<Message>,
    pub pending: Vec<PendingMessage>,
    /// Nothing older exists on the server.
    pub complete: bool,
    pub loading: bool,
    /// Initial page fetched.
    pub loaded: bool,
}

/// What's new in a conversation: the messages in it that I haven't read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fresh {
    pub ids: std::collections::BTreeSet<MessageId>,
    /// Some came while there was no line to the server, and haven't been gone through yet.
    pub gap: bool,
    /// There are more than were ever gone through.
    pub more: bool,
}

impl ChannelLog {
    pub fn upsert(&mut self, m: Message) {
        match self.messages.binary_search_by_key(&m.id, |x| x.id) {
            Ok(i) => self.messages[i] = m,
            Err(i) => self.messages.insert(i, m),
        }
    }

    pub fn remove(&mut self, id: MessageId) {
        if let Ok(i) = self.messages.binary_search_by_key(&id, |x| x.id) {
            self.messages.remove(i);
        }
    }

    pub fn find(&self, id: MessageId) -> Option<&Message> {
        self.messages.binary_search_by_key(&id, |x| x.id).ok().map(|i| &self.messages[i])
    }
}

/// How sure I can be that someone is who they say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trust {
    /// I made sure of them.
    Verified,
    /// Someone I made sure of vouches for them (their ids).
    Vouched(Vec<UserId>),
    /// Not the person I made sure of under that name (a name like theirs, someone else): the
    /// id of the one I made sure of.
    Impostor(UserId),
    /// Nothing to go on.
    Unknown,
}

/// Making sure of someone, as the app shows it (see `verify`).
#[derive(Clone, Debug)]
pub struct HandshakeView {
    pub sid: String,
    /// The server it goes through.
    pub server: String,
    pub with: UserId,
    pub kind: HandshakeKind,
    pub mine: bool,
    /// What was asked (asking something only they'd know).
    pub question: String,
    pub stage: HandshakeStage,
    pub at: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandshakeKind {
    /// Comparing words.
    Words,
    /// Asking something only they'd know.
    Ask,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HandshakeStage {
    /// They want to: waiting for me (to say yes to comparing words, or to answer).
    Asked,
    /// Waiting for them.
    Waiting,
    /// The words both should see (picture, word), and what they said about them so far.
    Compare { words: Vec<(String, String)>, they_said: Option<bool> },
    /// Done: I made sure it's them.
    Sure,
    /// I answered their question, and the answers matched: if only they could know that
    /// answer, it's them (my say).
    AnswersMatched,
    /// It didn't work out (and why, to say).
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct ServerView {
    pub key: String,
    pub name: String,
    pub address: String,
    pub status: ConnStatus,
    pub me: Option<Member>,
    pub info: ServerInfo,
    pub channels: Vec<Channel>,
    pub members: BTreeMap<UserId, Member>,
    pub logs: HashMap<ChannelId, ChannelLog>,
    pub voice: BTreeMap<SessionId, VoiceParticipant>,
    pub typing: HashMap<ChannelId, HashMap<UserId, Instant>>,
    pub unread: HashSet<ChannelId>,
    pub mentions: HashMap<ChannelId, u32>,
    /// Where the "NEW" line goes: messages from this id on came in while you weren't looking.
    /// Kept after you've read them, until you leave the conversation (or write in it), so you
    /// can see who wrote what you missed.
    pub new_since: HashMap<ChannelId, MessageId>,
    /// Which those are, where something's unread (0.17.2; what's left here of a conversation that's been read says nothing: see [`new_in`](ServerView::new_in)).
    pub fresh: HashMap<ChannelId, Fresh>,
    /// The newest message this Pyr knows of in each conversation here (0.17.1): with the connection back, what's newer came while it was down
    /// ([`caught_up`](ServerView::caught_up)).
    pub heard: HashMap<ChannelId, MessageId>,
    /// What was newest in each as the connection was made: a message no newer was there by then, whenever its own word of it comes.
    pub at_ready: HashMap<ChannelId, MessageId>,
    /// Where something's come that this Pyr was never told of, and it's still to be gone through (`judge::catches_up`).
    pub behind: HashMap<ChannelId, crate::judge::Behind>,
    /// Those that came sealed, with their key on its way, in the order they came: what they do here is seen by what's in them (`judge::opened`).
    pub unjudged: Vec<(ChannelId, MessageId)>,
    /// The invite the Invite dialog shows (None while it's being made; see
    /// `Engine::create_invite`).
    pub invite: Option<MadeInvite>,
    /// Why the last invite couldn't be made.
    pub invite_error: Option<String>,
    /// What Server Settings → Invites shows (None until it's asked for).
    pub invites: Option<InvitesView>,
    /// Why the last change there didn't happen (the community's own code was taken, say).
    pub invites_error: Option<String>,
    /// What Server Settings → Audit log shows (None until it's asked for).
    pub audit: Option<AuditView>,
    /// Why the audit log couldn't be read.
    pub audit_error: Option<String>,
    /// The last bot invite made here (Server Settings → Bots).
    pub last_bot_invite: Option<String>,
    pub rtt_ms: u32,
    /// Custom roles, highest first.
    pub roles: Vec<RoleDef>,
    /// Features the server has beyond protocol v1 (roles, files, avatars).
    pub features: Vec<String>,
    /// The server's own version (empty: one before 0.16.25, which doesn't say).
    pub version: String,
    /// How many times I've come in here since Pyr was opened: what a page has asked for once (the casino's state, say) it asks for again after each.
    pub logins: u64,
    /// My direct message conversations here, newest first.
    pub dms: Vec<Dm>,
    /// My group conversations here, newest first.
    pub groups: Vec<Group>,
    /// Friends, friend requests and blocks recorded on this server.
    pub relations: HashMap<UserId, RelationKind>,
    /// Whether this server was told I'm idle (see `idle`; a new connection starts not idle).
    pub idle_sent: bool,
    /// Whether this server was told I'm away (see `idle`; servers with `AWAY_FEATURE` only).
    pub away_sent: bool,
    /// Whether this server was told Do Not Disturb (see `idle`; a new connection starts without).
    pub dnd_sent: bool,
    /// AFK, as this server last heard it from here ([`pyr_proto::control::AFK_KEY_FEATURE`]).
    pub afk_sent: bool,
    /// What this server was last told is going on with me (servers with `CUSTOM_STATUS_FEATURE` only; a
    /// new connection starts with nothing said).
    pub custom_sent: Option<CustomStatus>,
    /// Whether this server was told I'm invisible (see `idle`; servers with `INVISIBLE_FEATURE`
    /// only): a connection starts as its login said.
    pub invisible_sent: bool,
    /// Poker here (see [`crate::poker`]).
    pub poker: crate::poker::PokerState,
    /// Invites to this server's voice channels (0.13.6): where, who, when (shown a minute).
    pub voice_invites: Vec<(ChannelId, UserId, Instant)>,
    /// People asking to draw on my screen share here (0.16.22): their session, and when (shown
    /// a minute, for me to answer).
    pub draw_asks: Vec<(SessionId, Instant)>,
    /// Whoever last said no to my drawing on their screen here (or the server did, to my asking
    /// them), and when: I'm not waiting for their yes any more.
    pub draw_no: Option<(SessionId, Instant)>,
    /// Files I'm sending in direct messages here (see `dmfiles`), in the order I sent them.
    pub dm_sends: Vec<DmSend>,
    /// Files sent in direct messages here that I'm saving (or saved), by their id.
    pub dm_saves: HashMap<String, DmSave>,
}

/// A file I'm sending in a direct message or group (0.13.13): shown above where I type, with
/// its progress and Cancel.
#[derive(Clone, Debug, PartialEq)]
pub struct DmSend {
    /// This Pyr's own number for it (to cancel it by).
    pub id: u64,
    pub channel_id: ChannelId,
    pub name: String,
    pub size: u64,
    /// How much of it the server has.
    pub sent: u64,
    /// Waiting to carry on (the connection dropped, say): why.
    pub waiting: Option<String>,
    /// It stopped, and why (it can only be dismissed).
    pub failed: Option<String>,
}

/// A file from a direct message being saved where I picked (or saved there).
#[derive(Clone, Debug, PartialEq)]
pub struct DmSave {
    /// This Pyr's number for this saving of it (one started again isn't the one cancelled).
    pub job: u64,
    pub path: std::path::PathBuf,
    pub size: u64,
    /// How much of it is on the disk.
    pub done: u64,
    pub finished: bool,
    /// Waiting to carry on (the connection dropped, say): why.
    pub waiting: Option<String>,
    /// It stopped, and why (the part written so far is removed).
    pub failed: Option<String>,
}

/// An invite to hand out (`Engine::create_invite`).
#[derive(Clone, Debug, PartialEq)]
pub struct MadeInvite {
    pub code: String,
    /// The full link, `pyr://host/code/fp`: works without pyr.gg.
    pub link: String,
    /// `https://pyr.gg/<code>`, once pyr.gg lists it.
    pub short: Option<String>,
    /// Why there's no short link (short links on, but pyr.gg couldn't list this one).
    pub short_problem: Option<String>,
    pub expires_at: Option<i64>,
    pub max_uses: Option<u32>,
    pub uses: u32,
    /// What it was asked for: (most uses, seconds until it runs out).
    pub asked: (Option<u32>, Option<u64>),
    /// The community's own link (`https://pyr.gg/<vanity>`), when it has one: shown instead,
    /// unless this one was made by Edit invite link.
    pub vanity: Option<String>,
    /// Its full link.
    pub vanity_link: Option<String>,
    /// Made by Edit invite link (Generate a new link), rather than for opening Invite People.
    pub chosen: bool,
}

impl MadeInvite {
    /// The link to share: the short one when there is one, else the web page with the full
    /// invite in it (`server_name` shows on it).
    pub fn share(&self, server_name: &str) -> String {
        self.short.clone().unwrap_or_else(|| pyr_proto::invite::InviteLink::web(&self.link, server_name))
    }
}

/// Server Settings → Invites (`Engine::list_invites`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InvitesView {
    pub invites: Vec<InviteInfo>,
    /// The community's own code, `https://pyr.gg/<vanity>`.
    pub vanity: Option<String>,
    pub short_links: bool,
    pub short_links_problem: Option<String>,
}

/// Server Settings → Audit log (`Engine::audit_log`, servers with [`AUDIT_FEATURE`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AuditView {
    /// Newest first, as many pages as were read.
    pub entries: Vec<AuditEntry>,
    /// There are older ones to read.
    pub more: bool,
    /// What it shows: only this member's, only this kind (None: everyone's, everything).
    pub by: Option<UserId>,
    pub action: Option<AuditAction>,
    /// Waiting for an answer.
    pub loading: bool,
}

impl ServerView {
    pub fn new(key: String, name: String, address: String) -> ServerView {
        ServerView {
            key,
            name,
            address,
            status: ConnStatus::Connecting,
            me: None,
            info: ServerInfo::default(),
            channels: Vec::new(),
            members: BTreeMap::new(),
            logs: HashMap::new(),
            voice: BTreeMap::new(),
            typing: HashMap::new(),
            unread: HashSet::new(),
            mentions: HashMap::new(),
            new_since: HashMap::new(),
            fresh: HashMap::new(),
            heard: HashMap::new(),
            at_ready: HashMap::new(),
            behind: HashMap::new(),
            unjudged: Vec::new(),
            invite: None,
            invite_error: None,
            invites: None,
            invites_error: None,
            audit: None,
            audit_error: None,
            last_bot_invite: None,
            rtt_ms: 0,
            roles: Vec::new(),
            features: Vec::new(),
            version: String::new(),
            dms: Vec::new(),
            groups: Vec::new(),
            relations: HashMap::new(),
            logins: 0,
            idle_sent: false,
            away_sent: false,
            dnd_sent: false,
            afk_sent: false,
            custom_sent: None,
            invisible_sent: false,
            voice_invites: Vec::new(),
            draw_asks: Vec::new(),
            draw_no: None,
            dm_sends: Vec::new(),
            dm_saves: HashMap::new(),
            poker: Default::default(),
        }
    }

    pub fn has(&self, feature: &str) -> bool {
        self.features.iter().any(|f| f == feature)
    }

    /// A message came, or one's known to be there.
    pub fn hears(&mut self, channel: ChannelId, message: MessageId) {
        let newest = self.heard.entry(channel).or_default();
        *newest = (*newest).max(message);
    }

    /// The connection's made, and what's newest in each conversation is known: where something's come that this Pyr was never told of is to be gone through
    /// ([`behind`](ServerView::behind)). `read`: what I've read up to in each, on this PC. `first`: there's been no connection since Pyr began, so it's what's come since I last read there.
    /// `counted`: those that have a red mark for it already.
    pub(crate) fn caught_up(&mut self, first: bool, me: &str, read: &HashMap<ChannelId, MessageId>, counted: &HashSet<ChannelId>) {
        let channels = self.channels.iter().map(|c| (c.id, c.last_message, c.last_from.clone(), false));
        let dms = self.dms.iter().map(|d| (d.id, d.last_message, d.last_from.clone(), true));
        let groups = self.groups.iter().map(|g| (g.id, g.last_message, g.last_from.clone(), true));
        let all: Vec<_> = channels.chain(dms).chain(groups).collect();
        self.at_ready.clear();
        // (Gone while there was no connection.)
        self.behind.retain(|id, _| all.iter().any(|a| a.0 == *id));
        let says = self.has(CHANNEL_NEWEST_FEATURE);
        for (id, last, from, private) in all {
            let before = self.heard.get(&id).copied();
            let Some(last) = last else {
                // (There's nothing in it, any more maybe, so there's nothing new in it. A server before 0.6.4 doesn't say what's newest in a channel.)
                if (private || says) && self.unread.contains(&id) {
                    self.nothing_new(id);
                }
                continue;
            };
            self.hears(id, last);
            self.at_ready.insert(id, last);
            // (What was new there may have been taken back while there was no line: all of it, if the newest there is now is one I've read.)
            if let Some(f) = self.fresh.get_mut(&id) {
                f.ids.retain(|i| *i <= last);
            }
            let read = read.get(&id).copied();
            if read.is_some_and(|r| r >= last) && self.unread.contains(&id) {
                self.nothing_new(id);
            }
            let mine = from.as_deref() == Some(me);
            let Some(from) = from.filter(|_| !mine) else {
                self.behind.remove(&id);
                // (I've written there since, on another PC of mine: what's before that I've read.)
                if mine {
                    self.unjudged.retain(|u| u.0 != id);
                    self.nothing_new(id);
                }
                continue;
            };
            let after = match first {
                // (A channel I've never been in here starts out as read, and somebody's conversation with me with its newest.)
                true => read.or(private.then_some(last - 1)),
                // (A conversation that wasn't there before is news itself. A channel I hadn't seen may be an old one that's been opened to me.)
                false => before.or(private.then_some(0)),
            };
            // (Still to be gone through from the last time: it's from there on.)
            let still = self.behind.remove(&id);
            let after = still.as_ref().map(|b| b.after).or(after);
            if let Some(after) = after.filter(|a| *a < last && read.is_none_or(|r| r < last)) {
                let (pings, counted) = (!first || still.as_ref().is_some_and(|b| b.pings), counted.contains(&id) || still.is_some_and(|b| b.counted));
                self.behind.insert(id, crate::judge::Behind { after, upto: last, from, pings, counted });
            }
        }
    }

    /// Whether I may read this server's audit log (it keeps one, and I'm its owner, an admin, or
    /// have a role with View audit log).
    pub fn can_see_audit_log(&self) -> bool {
        self.has(AUDIT_FEATURE) && self.can(perm::VIEW_AUDIT_LOG)
    }

    /// How many have come to a conversation that I haven't read. (None: there's nothing new in it. 0: there is, and this Pyr can't say how many.)
    pub fn new_in(&self, c: ChannelId) -> Option<u32> {
        self.unread.contains(&c).then(|| self.fresh.get(&c).filter(|f| !(f.gap || f.more) || f.ids.len() > 99).map_or(0, |f| f.ids.len() as u32))
    }

    /// One's come that I haven't read. (`first`: there was nothing new in that conversation till now.)
    pub(crate) fn is_new(&mut self, c: ChannelId, id: MessageId, first: bool) {
        let f = self.fresh.entry(c).or_default();
        if first {
            *f = Fresh::default();
        }
        f.ids.insert(id);
    }

    /// There's nothing new in it any more: it's been read, on this PC or another, or taken back, or there's nothing more to be said of it.
    pub(crate) fn nothing_new(&mut self, c: ChannelId) {
        self.unread.remove(&c);
        self.mentions.remove(&c);
        self.new_since.remove(&c);
        self.fresh.remove(&c);
    }

    /// It's been taken back. With the last of what was new in a conversation gone, there's nothing new in it.
    pub(crate) fn taken_back(&mut self, c: ChannelId, id: MessageId) {
        let Some(f) = self.fresh.get_mut(&c) else { return };
        if f.ids.remove(&id) && f.ids.is_empty() && !f.gap && !f.more && !self.mentions.contains_key(&c) {
            self.unread.remove(&c);
            self.new_since.remove(&c);
        }
    }

    pub fn dm(&self, channel_id: ChannelId) -> Option<&Dm> {
        self.dms.iter().find(|d| d.id == channel_id)
    }

    pub fn dm_with(&self, uid: &str) -> Option<&Dm> {
        self.dms.iter().find(|d| d.with == uid)
    }

    pub fn group(&self, channel_id: ChannelId) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == channel_id)
    }

    /// Adds or replaces a group, keeping the newest first.
    pub fn upsert_group(&mut self, group: Group) {
        match self.groups.iter_mut().find(|g| g.id == group.id) {
            Some(g) => {
                let last = g.last_message.max(group.last_message);
                *g = group;
                g.last_message = last;
            }
            None => self.groups.push(group),
        }
        self.groups.sort_by_key(|g| std::cmp::Reverse((g.last_message, g.id)));
    }

    /// A private conversation: a direct message or a group (not a channel everyone sees).
    pub fn is_private(&self, channel_id: ChannelId) -> bool {
        self.dm(channel_id).is_some() || self.group(channel_id).is_some()
    }

    /// The others in a private conversation (a direct message's other person, a group's other
    /// members); `me` is left out.
    pub fn others_in(&self, channel_id: ChannelId, me: &str) -> Vec<UserId> {
        if let Some(d) = self.dm(channel_id) {
            return vec![d.with.clone()];
        }
        self.group(channel_id).map(|g| g.members.iter().filter(|m| *m != me).cloned().collect()).unwrap_or_default()
    }

    /// A group's name: its own, or who's in it (besides `me`), like Discord's.
    pub fn group_name(&self, g: &Group, me: &str) -> String {
        if !g.name.is_empty() {
            return g.name.clone();
        }
        let names: Vec<String> = g.members.iter().filter(|m| *m != me).map(|m| self.member_name(m)).collect();
        if names.is_empty() { "Just you".to_string() } else { names.join(", ") }
    }

    /// Adds or replaces a conversation, keeping the newest first.
    pub fn upsert_dm(&mut self, dm: Dm) {
        match self.dms.iter_mut().find(|d| d.id == dm.id) {
            Some(d) => {
                d.with = dm.with;
                d.last_message = d.last_message.max(dm.last_message);
            }
            None => self.dms.push(dm),
        }
        self.dms.sort_by_key(|d| std::cmp::Reverse((d.last_message, d.id)));
    }

    pub fn role(&self, id: RoleId) -> Option<&RoleDef> {
        self.roles.iter().find(|r| r.id == id)
    }

    /// A member's roles, highest first.
    pub fn roles_of(&self, uid: &str) -> Vec<&RoleDef> {
        let Some(m) = self.members.get(uid) else { return Vec::new() };
        self.roles.iter().filter(|r| m.roles.contains(&r.id)).collect()
    }

    /// The color a member's name shows in: their highest colored role's.
    pub fn name_color(&self, uid: &str) -> Option<u32> {
        self.roles_of(uid).into_iter().find(|r| r.color != 0).map(|r| r.color)
    }

    /// What I may do here (see `perm`).
    pub fn my_perms(&self) -> u64 {
        let Some(me) = &self.me else { return 0 };
        if me.role.is_admin() {
            return perm::ALL;
        }
        self.roles.iter().filter(|r| me.roles.contains(&r.id)).fold(0, |a, r| a | r.perms)
    }

    /// What a member may do.
    pub fn perms_of(&self, uid: &str) -> u64 {
        let Some(m) = self.members.get(uid) else { return 0 };
        if m.role.is_admin() {
            return perm::ALL;
        }
        self.roles_of(uid).iter().fold(0, |a, r| a | r.perms)
    }

    /// Whether a message pings me, like Discord: @my name, @one of my roles, or
    /// @everyone / @here from someone allowed to use them.
    pub fn pings_me(&self, author: &str, content: &str) -> bool {
        let Some(me) = &self.me else { return false };
        if author == me.user_id {
            return false;
        }
        let lower = content.to_lowercase();
        if has_mention(&lower, &self.member_name(&me.user_id).to_lowercase()) {
            return true;
        }
        if self.roles_of(&me.user_id).iter().any(|r| has_mention(&lower, &r.name.to_lowercase())) {
            return true;
        }
        (has_mention(&lower, "everyone") || has_mention(&lower, "here")) && self.perms_of(author) & perm::MENTION_EVERYONE != 0
    }

    /// Whether this message pings me: one forwarded here doesn't, whoever's named in it.
    pub fn message_pings_me(&self, m: &Message) -> bool {
        m.forward.is_none() && self.pings_me(&m.author, &m.content)
    }

    pub fn can(&self, p: u64) -> bool {
        self.my_perms() & p == p
    }

    /// Where someone stands (owner > admins > custom roles by position > no roles).
    pub fn rank(&self, uid: &str) -> i64 {
        match self.members.get(uid).map(|m| m.role) {
            Some(Role::Owner) => i64::MAX,
            Some(Role::Admin) => i64::MAX - 1,
            _ => self.roles_of(uid).first().map(|r| r.position as i64).unwrap_or(i64::MIN),
        }
    }

    /// Whether I can hand out or take away this role (it's below my highest).
    pub fn can_manage_role(&self, r: &RoleDef) -> bool {
        self.can(perm::MANAGE_ROLES) && (self.is_admin() || (r.position as i64) < self.me.as_ref().map(|m| self.rank(&m.user_id)).unwrap_or(i64::MIN))
    }

    pub fn member_name(&self, uid: &str) -> String {
        self.members
            .get(uid)
            .map(|m| m.name.clone())
            .filter(|n| !n.is_empty())
            // (By characters: an id from a server that isn't Pyr's own can be any text.)
            .unwrap_or_else(|| format!("user-{}", uid.chars().take(6).collect::<String>()))
    }

    pub fn is_admin(&self) -> bool {
        self.me.as_ref().map(|m| m.role.is_admin()).unwrap_or(false)
    }

    /// Whether a member is a bot ([`BOTS_FEATURE`]).
    pub fn is_bot(&self, uid: &str) -> bool {
        self.members.get(uid).is_some_and(|m| m.bot)
    }

    pub fn channel(&self, id: ChannelId) -> Option<&Channel> {
        self.channels.iter().find(|c| c.id == id)
    }

    /// Whether a member can see a channel ([`PRIVATE_CHANNELS_FEATURE`]: only some roles see
    /// a private one; admins and the owner see everything).
    pub fn sees(&self, uid: &str, ch: &Channel) -> bool {
        match self.members.get(uid) {
            Some(m) => ch.visible_to(m.role.is_admin(), &m.roles),
            None => !ch.private,
        }
    }

    /// Whether I can send messages in a channel (or a conversation: always).
    pub fn can_post(&self, channel_id: ChannelId) -> bool {
        let Some(ch) = self.channel(channel_id) else { return true };
        let Some(me) = &self.me else { return false };
        ch.postable_by(me.role.is_admin(), &me.roles)
    }

    pub fn voice_in(&self, channel_id: ChannelId) -> Vec<&VoiceParticipant> {
        self.voice.values().filter(|p| p.channel_id == channel_id).collect()
    }
}

/// `@name` in (lowercased) text, at the start or after a space, and not just the start of a
/// longer word ("@bob" isn't in "@bobby").
pub fn has_mention(lower: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let needle = format!("@{name}");
    let mut from = 0;
    while let Some(i) = lower[from..].find(&needle) {
        let start = from + i;
        let end = start + needle.len();
        let before_ok = lower[..start].chars().next_back().map(|c| c.is_whitespace() || "([{".contains(c)).unwrap_or(true);
        let after_ok = lower[end..].chars().next().map(|c| !c.is_alphanumeric() && c != '_').unwrap_or(true);
        if before_ok && after_ok {
            return true;
        }
        from = start + 1;
        while !lower.is_char_boundary(from) {
            from += 1;
        }
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VideoKey {
    pub session: SessionId,
    pub track: u8,
}

#[derive(Clone, Debug, Default)]
pub struct CallStats {
    pub rtt_ms: u32,
    pub audio_sent: u64,
    pub audio_received: u64,
    pub audio_lost: u64,
    pub audio_concealed: u64,
    pub audio_fec_recovered: u64,
    pub undecryptable: u64,
    pub video_frames_sent: u64,
    pub video_frames_received: u64,
    pub video_send_kbps: u32,
    /// What our screen share (or else camera) is sending now, adjusted to the network (see
    /// `video::adapt`).
    pub sending: Option<Sending>,
    pub jitter_ms: f32,
    pub buffer_ms: u32,
}

/// The size, frame rate and bitrate a camera or screen share goes out at now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sending {
    pub height: u32,
    pub fps: u32,
    pub kbps: u32,
    /// Frames a second that actually went out lately (what the stats show), and the encoder
    /// making them (`video::ENCODER_*`).
    pub sent_fps: u32,
    pub encoder: u32,
    /// Less than its preset, to suit the connection (ours or a viewer's).
    pub lowered: bool,
    /// Nothing on the screen changed lately: only the last picture went out again.
    pub still: bool,
}

#[derive(Clone, Debug)]
pub struct CallView {
    pub server_key: String,
    pub channel_id: ChannelId,
    pub session: SessionId,
    pub muted: bool,
    pub deafened: bool,
    pub camera_on: bool,
    pub screen_on: bool,
    /// Our screen share is sending sound too.
    pub stream_audio_on: bool,
    /// Our screen share's sound is muted from our end.
    pub stream_muted: bool,
    pub transmitting: bool,
    /// Sessions currently speaking (including our own).
    pub speaking: HashSet<SessionId>,
    pub watching: HashSet<VideoKey>,
    pub call_code: String,
    pub e2ee_ready: bool,
    pub stats: CallStats,
    pub audio_error: Option<String>,
    pub video_error: Option<String>,
    pub joined_at: Instant,
    /// Soundboard sounds played lately, for showing who played what.
    pub sounds: Vec<SoundShown>,
}

/// A soundboard sound someone in the call played.
#[derive(Clone, Debug)]
pub struct SoundShown {
    pub session: SessionId,
    pub name: String,
    pub emoji: String,
    pub at: Instant,
}

#[derive(Clone, Debug)]
pub struct VoiceRejoin {
    pub server_key: String,
    pub channel_id: ChannelId,
    pub camera: bool,
    /// The screen (or window) being shared, to share again.
    pub screen: Option<String>,
    pub since: Instant,
}

/// What was on before a call dropped and came back (see `AppState::resume_offer`).
#[derive(Clone, Debug, PartialEq)]
pub struct ResumeOffer {
    pub server_key: String,
    pub channel_id: ChannelId,
    pub camera: bool,
    pub screen: bool,
}

/// How long to keep trying to get back into a call after the server drops.
pub const VOICE_REJOIN_FOR: std::time::Duration = std::time::Duration::from_secs(180);

/// How long a call in a direct message rings before it counts as not answered (and missed):
/// about as long as Discord's.
pub const RING_FOR: std::time::Duration = std::time::Duration::from_secs(30);

/// Someone calling you in a direct message (see `DM_CALLS_FEATURE`): it rings until you
/// answer or decline, they hang up, or [`RING_FOR`] goes by.
#[derive(Clone, Debug, PartialEq)]
pub struct IncomingCall {
    pub server_key: String,
    /// The direct message.
    pub channel_id: ChannelId,
    pub from: UserId,
    /// They started it as a video call.
    pub video: bool,
    pub since: Instant,
}

/// How ringing the other person in a call we started is going.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingState {
    Ringing,
    /// They said no.
    Declined,
    /// It rang for [`RING_FOR`] and nobody answered.
    NoAnswer,
}

/// A call we started in a direct message (or group), until someone comes in (or we leave).
#[derive(Clone, Debug, PartialEq)]
pub struct OutgoingCall {
    pub server_key: String,
    pub channel_id: ChannelId,
    /// Who's being rung: the other person in a direct message, the rest of a group.
    pub to: Vec<UserId>,
    /// Who of them said no.
    pub declined: Vec<UserId>,
    pub video: bool,
    /// When it (last) started ringing.
    pub since: Instant,
    pub state: RingState,
}

/// Backups of a server I own (see `backup.rs`).
#[derive(Clone, Debug, Default)]
pub struct BackupStatus {
    pub running: bool,
    /// When the last one finished (ms since 1970), since Pyr started; and the folder it's in.
    pub last_ok: Option<i64>,
    pub made_in: Option<std::path::PathBuf>,
    pub error: Option<String>,
    /// What there is, as the folder said when it was last looked at (`backup::look_again`); none: it hasn't been yet.
    pub kept: Option<crate::backup::Kept>,
    /// Which look that was (`found`).
    pub looked: u64,
    /// When it was last said that they go wrong (ms since 1970), while they do.
    pub said: Option<i64>,
}

impl BackupStatus {
    /// What a look at the folder found, the `n`th there's been. One that began before the last to be kept says nothing any more: a drive that's gone takes its time to say so, and
    /// by then another folder may have been picked, or the next backup made.
    pub(crate) fn found(&mut self, n: u64, kept: crate::backup::Kept) {
        if n > self.looked {
            (self.looked, self.kept) = (n, Some(kept));
        }
    }

    /// When the last whole one was made, as far as that's known without asking the drive. (A folder that's away says nothing of it.)
    pub(crate) fn last(&self) -> Option<i64> {
        match &self.kept {
            Some(k) if !k.away => k.last,
            _ => self.last_ok,
        }
    }
}

/// How the last bug report I sent went (the Report a bug window shows it).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum BugSend {
    #[default]
    Idle,
    Sending,
    Sent,
    /// It didn't go: why, and whether that's because the bug server isn't collecting reports
    /// (which its owner can switch on).
    Failed { message: String, not_collecting: bool },
}

#[derive(Clone, Debug)]
pub struct Toast {
    /// Unique, for dismissing it.
    pub id: u64,
    pub text: String,
    pub error: bool,
    pub at: Instant,
    /// An error that's a bug: reported by itself (see `bugs::watch_errors`). Not a refusal
    /// (`refused`: the server said no, not connected, a limit), which is no bug.
    pub report: bool,
    /// A friend request from this person (see `AppState::friend_request`): a notice, never an
    /// error, shown with Accept and Ignore until it's answered (here or anywhere else), taken
    /// back, or closed.
    pub friend: Option<UserId>,
    /// It's of a message (0.17.2): which server's, and which conversation there. A click on it goes there.
    pub to: Option<(String, ChannelId)>,
    /// (0.18.1) What's written over an error's words, where that's not "Something went wrong".
    pub title: Option<&'static str>,
    /// (0.18.1) What it's about, where it goes by itself once that's over (`AppState::trouble`).
    pub about: Option<String>,
}

/// What's over the words of an error that's only this PC's drive being full (`drive_is_full`).
pub const DRIVE_FULL: &str = "This PC's drive is full";

/// Whether an error comes of there being no room left on a drive of this PC's: that's no bug, and nothing to send in as one.
/// (By what Windows and Linux call it, which is at the end of whatever was being written then. What a server says of a drive
/// of its own begins with whose it is.)
pub fn drive_is_full(text: &str) -> bool {
    let codes: &[&str] = if cfg!(windows) { &["(os error 112)", "(os error 39)"] } else { &["(os error 28)"] };
    codes.iter().any(|c| text.contains(c)) && !text.contains("The server couldn't")
}

#[derive(Clone, Debug, Default)]
pub struct DeviceLists {
    pub inputs: Vec<(String, String)>,
    pub outputs: Vec<(String, String)>,
    /// (0.16.19) The name of the microphone and speakers Default is, where it's known (Linux,
    /// from the sound server): shown with Default, as Discord's System Default.
    pub default_input: Option<String>,
    pub default_output: Option<String>,
    pub cameras: Vec<(String, String)>,
    pub screens: Vec<crate::video::ScreenSource>,
}

#[derive(Clone, Debug, Default)]
pub struct AppState {
    pub my_uid: String,
    pub my_name: String,
    /// I'm idle (shown as a moon on my picture; see `idle`).
    pub my_idle: bool,
    /// I'm away: no key, no mouse and nothing said for five minutes (idle too, but Idle set by
    /// hand isn't away; only away counts for the AFK channel; see `idle`).
    pub my_away: bool,
    /// I walked away with my AFK key, here (0.16.22; see `afk`): shown to me, told to servers.
    pub my_afk: bool,
    pub safety_code: String,
    pub servers: Vec<ServerView>,
    pub call: Option<CallView>,
    /// There's noise around me in that call that voice isolation takes out (0.16.27: see `ear`).
    pub noise: Option<crate::ear::Noise>,
    /// The connection to the server dropped mid-call (an update restarting it, say): the call
    /// is rejoined as soon as the server is back (the camera and screen share aren't: see
    /// `resume_offer`).
    pub voice_rejoin: Option<VoiceRejoin>,
    /// Back in a call after a drop, with the camera or a screen share off that was on before:
    /// the app offers to turn them back on (never by itself: what's on your screen may have
    /// changed meanwhile).
    pub resume_offer: Option<ResumeOffer>,
    pub toasts: Vec<Toast>,
    /// The bug report being sent, or how the last one went; `bug_sends_done` counts the sends
    /// that have finished, so the app sees each outcome once.
    pub bug_send: BugSend,
    pub bug_sends_done: u64,
    /// Bug reports on servers I own (fetched when looked at), by server key.
    pub bugs: HashMap<String, Vec<pyr_proto::control::BugEntry>>,
    /// The plugin being sent in for the library, or how the last one went (like `bug_send`).
    pub plugin_send: BugSend,
    pub plugin_sends_done: u64,
    /// The number the last one that got there was given.
    pub plugin_sent: Option<i64>,
    /// What I sent in to the Pyr Library and where each stands (`Engine::my_submissions`):
    /// none until asked, then the list or why it couldn't be had.
    pub my_submissions: Option<Result<Vec<pyr_proto::control::SubmissionEntry>, String>>,
    /// The last list of them that came: asking again may fail, and what was known is known all the same.
    pub my_last_submissions: Option<Vec<pyr_proto::control::SubmissionEntry>>,
    /// Plugins sent in to servers I own (fetched when looked at), by server key; and the files
    /// of the ones opened, by (server key, id).
    pub submissions: HashMap<String, Vec<pyr_proto::control::SubmissionEntry>>,
    pub submission_files: HashMap<(String, i64), Vec<pyr_proto::control::SourceFile>>,
    /// Backups of servers I own, by server key.
    pub backups: HashMap<String, BackupStatus>,
    pub devices: DeviceLists,
    pub settings: Settings,
    pub user_volumes: HashMap<UserId, f32>,
    pub stream_volumes: HashMap<UserId, f32>,
    /// Microphone level in dBFS (for the settings meter), updated while audio runs.
    pub mic_level_db: f32,
    pub mic_test: bool,
    /// Muted servers and (server, channel) pairs.
    pub muted_servers: HashSet<String>,
    pub muted_channels: HashSet<(String, ChannelId)>,
    /// How each server's shown on this PC, and what it pings me for (0.16.25).
    pub shown: HashMap<String, crate::config::Shown>,
    /// What I say is going on, shown to people by my name (0.16.25), and when I set it.
    pub my_custom: Option<CustomStatus>,
    pub my_custom_at: i64,
    /// People I've blocked.
    pub blocked: HashSet<UserId>,
    /// People I made sure are who they say (see `verify`), by id.
    pub verified: BTreeMap<UserId, crate::config::Verified>,
    /// People vouched for by someone I made sure of: their id → who vouched.
    pub vouched: HashMap<UserId, Vec<UserId>>,
    /// Who made sure it's me, by server (their signed vouches for me; see
    /// [`AppState::made_sure_of_me`]).
    pub sure_of_me: HashMap<String, Vec<UserId>>,
    /// Making sure of people: under way, or just done (cards in the app).
    pub handshakes: Vec<HandshakeView>,
    /// Calls in direct messages ringing here (see `ring`).
    pub incoming_calls: Vec<IncomingCall>,
    /// The call we started in a direct message, while the other person isn't in it yet.
    pub outgoing_call: Option<OutgoingCall>,
    /// Calls missed so far, and who from last (the tray icon says so while Pyr is hidden).
    pub missed_calls: u64,
    pub last_missed_from: String,
}

impl AppState {
    /// I'm at my PC as far as Pyr can tell: neither away, nor AFK by my key. (What comes in while I'm not is unread, whatever's open: it was read by nobody, with not
    /// a sound, and gone from the taskbar by the time they were back.)
    pub fn at_the_pc(&self) -> bool {
        !self.my_away && !self.my_afk
    }

    /// I'm AFK, by my AFK key (0.16.22): here, or as a server says from another PC of mine.
    pub fn i_am_afk(&self) -> bool {
        self.my_afk || self.servers.iter().any(|s| s.status.is_connected() && s.me.as_ref().is_some_and(|m| m.afk && m.online))
    }

    /// I'm in a server's AFK channel (0.16.23): nobody's heard there, and nothing's shared or played
    /// (`VoiceParticipant::afk`, which a server from before it never says).
    pub fn in_afk_channel(&self) -> bool {
        self.call.as_ref().and_then(|c| self.server(&c.server_key)?.voice.get(&c.session)).is_some_and(|p| p.afk)
    }

    /// And it's one where nobody hears anything either (0.16.24, `VoiceParticipant::afk_deaf`).
    pub fn deafened_in_afk(&self) -> bool {
        self.call.as_ref().and_then(|c| self.server(&c.server_key)?.voice.get(&c.session)).is_some_and(|p| p.afk_deaf)
    }

    /// What a call's place is called: its voice channel's name, for a direct message's call
    /// "@" and the other person's name, and a group's name.
    pub fn call_place(&self, key: &str, channel_id: ChannelId) -> String {
        let Some(s) = self.server(key) else { return String::new() };
        if let Some(c) = s.channel(channel_id) {
            return c.name.clone();
        }
        if let Some(g) = s.group(channel_id) {
            return s.group_name(g, &self.my_uid);
        }
        s.dm(channel_id).map(|d| format!("@{}", s.member_name(&d.with))).unwrap_or_default()
    }

    /// A call in a direct message rang out here: say so.
    pub fn missed_call(&mut self, _key: &str, _channel_id: ChannelId, who: &str) {
        self.missed_calls += 1;
        self.last_missed_from = who.to_string();
        self.toast(format!("You missed a call from {who}."), false);
    }

    /// The call is a private conversation's (a direct message's or a group's), not a voice
    /// channel's.
    pub fn is_dm_call(&self, key: &str, channel_id: ChannelId) -> bool {
        self.server(key).is_some_and(|s| s.is_private(channel_id))
    }

    pub fn server(&self, key: &str) -> Option<&ServerView> {
        self.servers.iter().find(|s| s.key == key)
    }
    pub fn server_mut(&mut self, key: &str) -> Option<&mut ServerView> {
        self.servers.iter_mut().find(|s| s.key == key)
    }
    /// Where I stand with someone, across all my servers (a block anywhere wins, then a
    /// friendship, then requests).
    pub fn relation(&self, uid: &str) -> Option<RelationKind> {
        if self.blocked.contains(uid) {
            return Some(RelationKind::Blocked);
        }
        let all: Vec<RelationKind> = self.servers.iter().filter_map(|s| s.relations.get(uid).copied()).collect();
        [RelationKind::Blocked, RelationKind::Friend, RelationKind::Incoming, RelationKind::Outgoing].into_iter().find(|k| all.contains(k))
    }

    /// Everyone I have some relation with: (user id, relation).
    pub fn relations(&self) -> Vec<(UserId, RelationKind)> {
        let mut uids: Vec<UserId> = self.servers.iter().flat_map(|s| s.relations.keys().cloned()).chain(self.blocked.iter().cloned()).collect();
        uids.sort();
        uids.dedup();
        uids.into_iter().filter_map(|u| self.relation(&u).map(|k| (u, k))).collect()
    }

    /// A name for someone from any server we share.
    /// How sure I can be that `uid` (shown as `name`) is who they say: see [`Trust`].
    pub fn trust(&self, uid: &str, name: &str) -> Trust {
        if self.verified.contains_key(uid) {
            return Trust::Verified;
        }
        let folded = crate::verify::fold(name);
        if !folded.is_empty() {
            if let Some((real, _)) = self.verified.iter().find(|(id, v)| id.as_str() != uid && crate::verify::fold(&v.name) == folded) {
                return Trust::Impostor(real.clone());
            }
        }
        match self.vouched.get(uid) {
            Some(by) if !by.is_empty() => Trust::Vouched(by.clone()),
            _ => Trust::Unknown,
        }
    }

    /// Who made sure it's me, on any server I'm on (for the shield by my own name).
    pub fn made_sure_of_me(&self) -> Vec<UserId> {
        let mut v: Vec<UserId> = self.sure_of_me.iter().filter(|(k, _)| self.server(k).is_some()).flat_map(|(_, by)| by.iter().cloned()).collect();
        v.sort();
        v.dedup();
        v
    }

    /// Who made sure it's me on server `key`, as it says now.
    pub fn set_made_sure_of_me(&mut self, key: &str, mut by: Vec<UserId>) {
        by.sort();
        by.dedup();
        if by.is_empty() {
            self.sure_of_me.remove(key);
        } else {
            self.sure_of_me.insert(key.to_string(), by);
        }
    }

    pub fn name_of(&self, uid: &str) -> String {
        self.servers.iter().find(|s| s.members.contains_key(uid)).map(|s| s.member_name(uid)).unwrap_or_else(|| "Someone".into())
    }

    pub fn is_muted(&self, key: &str, channel: ChannelId) -> bool {
        self.muted_servers.contains(key) || self.muted_channels.contains(&(key.to_string(), channel))
    }

    /// How a server's shown on this PC, and what it pings me for.
    pub fn shown(&self, key: &str) -> crate::config::Shown {
        self.shown.get(key).copied().unwrap_or_default()
    }

    /// A notice in the corner. Errors stay until dismissed (and can be copied); the same error
    /// again just moves back to the top instead of piling up.
    pub fn toast(&mut self, text: impl Into<String>, error: bool) {
        self.toast_as(text.into(), error, error);
    }

    /// Something asked for that can't be done (the server said no, not connected, over a
    /// limit): shown like an error, but it's no bug, so it isn't reported.
    pub fn refused(&mut self, text: impl Into<String>) {
        self.toast_as(text.into(), true, false);
    }

    fn toast_as(&mut self, text: String, error: bool, report: bool) {
        if error {
            self.toasts.retain(|t| !(t.error && t.text == text));
        }
        let full = error && drive_is_full(&text);
        self.push_toast(text, error, report && !full, None, None);
        if let Some(t) = self.toasts.last_mut().filter(|_| full) {
            t.title = Some(DRIVE_FULL);
        }
    }

    /// (0.18.1) Something that's wrong till it's right again, a server of mine that can't be backed up say: shown as an error,
    /// one for each thing it can be `about`, till it's closed or that's over (`over`). `bug`: it's one, and reported.
    pub fn trouble(&mut self, about: &str, title: Option<&'static str>, text: impl Into<String>, bug: bool) {
        self.over(about);
        self.toast_as(text.into(), true, bug);
        if let Some(t) = self.toasts.last_mut() {
            (t.title, t.about) = (title.or(t.title), Some(about.to_string()));
        }
    }

    /// That's over: what's said of it goes. Whether anything was still up.
    pub fn over(&mut self, about: &str) -> bool {
        let before = self.toasts.len();
        self.toasts.retain(|t| t.about.as_deref() != Some(about));
        self.toasts.len() < before
    }

    /// Somebody's written to me, or of me: what they said, and which conversation a click on it goes to.
    pub fn toast_of(&mut self, text: impl Into<String>, key: &str, channel: ChannelId) {
        self.push_toast(text.into(), false, false, None, Some((key.to_string(), channel)));
    }

    /// Someone sent me a friend request: news, not an error. It stays (with Accept and Ignore)
    /// until it's answered or closed; one per person.
    pub fn friend_request(&mut self, text: impl Into<String>, from: &str) {
        self.friend_request_done(from);
        self.push_toast(text.into(), false, false, Some(from.to_string()), None);
    }

    /// Their friend request was answered (here or on another computer) or taken back: its
    /// notice goes.
    pub fn friend_request_done(&mut self, from: &str) {
        self.toasts.retain(|t| t.friend.as_deref() != Some(from));
    }

    fn push_toast(&mut self, text: String, error: bool, report: bool, friend: Option<UserId>, to: Option<(String, ChannelId)>) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.toasts.push(Toast { id, text, error, at: Instant::now(), report, friend, to, title: None, about: None });
        // Keep a few: passing notices go first, then the oldest of those that stay.
        while self.toasts.len() > 8 {
            let i = self.toasts.iter().position(|t| !t.error && t.friend.is_none()).unwrap_or(0);
            self.toasts.remove(i);
        }
    }
}

/// A video's frame.
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub pixels: Pixels,
    /// How its brightness and its colors add up to its picture.
    pub colors: Colors,
    /// Increments for every new frame in this slot.
    pub generation: u64,
}

/// How a video's brightness and colors add up. As it comes: how cameras and shares in Pyr are (Rec. 601,
/// limited range). A film (0.16.25) can be the way HD video is, or use all of its range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Colors {
    /// Rec. 709.
    pub hd: bool,
    pub full: bool,
}

/// A video's frame, row right after row.
pub enum Pixels {
    /// As its decoder made it: its brightness, a byte for each pixel, then its two colors, a byte for
    /// each four. (0.16.24: the graphics card works out its picture. It was worked out here, 8 MB of
    /// it for each frame of a 1080p share, and copied twice.)
    I420(Vec<u8>),
    /// Red, green, blue and opacity for each pixel (my own camera's or share's little preview).
    Rgba(Vec<u8>),
}

impl VideoFrame {
    /// Its brightness and its two colors, if that's how it is.
    pub fn planes(&self) -> Option<[&[u8]; 3]> {
        let Pixels::I420(all) = &self.pixels else { return None };
        let (w, h) = (self.width as usize, self.height as usize);
        let color = w.div_ceil(2) * h.div_ceil(2);
        let (y, uv) = all.split_at_checked(w * h)?;
        let (u, v) = uv.split_at_checked(color)?;
        Some([y, u, v.get(..color)?])
    }

    /// Its picture: red, green, blue and opacity for each pixel.
    pub fn rgba(&self) -> Vec<u8> {
        match (&self.pixels, self.planes()) {
            (Pixels::Rgba(all), _) => all.clone(),
            (_, Some(planes)) => crate::video::codec::rgba(planes, self.width, self.height, self.colors),
            _ => Vec::new(),
        }
    }
}

pub type SharedFrame = Arc<VideoFrame>;

#[cfg(test)]
mod tests {
    use super::{AppState, DRIVE_FULL, Fresh, ServerView, has_mention};

    /// (0.18.1) What's wrong till it's right again is up once, and goes by itself when it's over; and a drive with no room is
    /// called that and isn't sent in as a bug of Pyr's.
    #[test]
    fn trouble_goes_when_its_over() {
        let mut st = AppState::default();
        st.toast("Something else", true);
        st.trouble("backup:k", Some("No room for a backup"), "Ember Hall wasn't backed up", false);
        st.trouble("backup:k", Some("No room for a backup"), "Ember Hall wasn't backed up, still", false);
        st.trouble("backup:j", None, "Couldn't back up Pine Camp", true);
        let up = |st: &AppState| st.toasts.iter().map(|t| (t.text.clone(), t.title, t.error, t.report)).collect::<Vec<_>>();
        let other = ("Something else".to_string(), None, true, true);
        let pine = ("Couldn't back up Pine Camp".to_string(), None, true, true);
        assert_eq!(up(&st), [other.clone(), ("Ember Hall wasn't backed up, still".into(), Some("No room for a backup"), true, false), pine.clone()]);
        assert!(st.over("backup:k") && !st.over("backup:k"));
        assert_eq!(up(&st), [other, pine]);
        st.toasts.clear();
        let code = if cfg!(windows) { 112 } else { 28 };
        let full = format!("Couldn't save your settings: writing config.json: No room (os error {code})");
        st.toast(full.clone(), true);
        st.toast("Couldn't save your settings: Access is denied. (os error 5)", true);
        assert_eq!(st.toasts.iter().map(|t| (t.title, t.report)).collect::<Vec<_>>(), [(Some(DRIVE_FULL), false), (None, true)]);
    }

    /// How many are new is said where it's known, and never guessed at.
    #[test]
    fn how_many_are_new() {
        let mut s = ServerView::new("k".into(), "S".into(), String::new());
        assert_eq!(s.new_in(7), None, "nothing is");
        let comes = |s: &mut ServerView, id| {
            let first = s.unread.insert(7);
            s.is_new(7, id, first);
        };
        comes(&mut s, 10);
        comes(&mut s, 11);
        comes(&mut s, 11);
        assert_eq!(s.new_in(7), Some(2), "one that's told of twice is one");
        // Read: nothing's new, and the next one's the first again.
        s.unread.remove(&7);
        assert_eq!(s.new_in(7), None);
        comes(&mut s, 12);
        assert_eq!(s.new_in(7), Some(1));
        // Some came while there was no line: how many isn't known till they've been gone through.
        s.fresh.get_mut(&7).unwrap().gap = true;
        comes(&mut s, 15);
        assert_eq!(s.new_in(7), Some(0));
        s.taken_back(7, 12);
        s.taken_back(7, 15);
        assert!(s.unread.contains(&7), "there may be more");
        *s.fresh.get_mut(&7).unwrap() = Fresh { ids: (1..=100).collect(), gap: false, more: true };
        assert_eq!(s.new_in(7), Some(100), "a hundred, and more than that: it's told as 99+ anyway");
        // The last of them's taken back: nothing's new.
        *s.fresh.get_mut(&7).unwrap() = Fresh { ids: [20, 21].into(), ..Default::default() };
        s.taken_back(7, 20);
        s.taken_back(7, 19);
        assert_eq!(s.new_in(7), Some(1));
        s.taken_back(7, 21);
        assert_eq!((s.new_in(7), s.unread.len()), (None, 0));
    }

    #[test]
    fn any_member_id_has_a_name() {
        // A server that isn't Pyr's own could send ids that aren't base64: multi-byte
        // characters where a name gets cut used to crash the app.
        let s = ServerView::new("k".into(), "S".into(), String::new());
        assert_eq!(s.member_name("abcdéfgh"), "user-abcdéf");
        assert_eq!(s.member_name("ab"), "user-ab");
        assert_eq!(s.member_name("🔥🔥🔥🔥🔥🔥🔥"), "user-🔥🔥🔥🔥🔥🔥");
    }

    #[test]
    fn mentions_need_whole_names() {
        assert!(has_mention("hey @bob!", "bob"));
        assert!(has_mention("@bob", "bob"));
        assert!(has_mention("hi @big mike, you there", "big mike"));
        assert!(!has_mention("hey @bobby", "bob"));
        assert!(!has_mention("mail me at x@bob", "bob"));
        assert!(has_mention("(@mods) help", "mods"));
        assert!(has_mention("@everyone 🎉", "everyone"));
    }
}
