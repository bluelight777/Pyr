//! What a message that's come does here, beside being there (0.17.1): whether it pings me, what's said of it, and what's unread by it. That goes by what's written in it. So one that
//! came sealed waits for its key first ([`opened`]), and what came while there was no line to its server is gone through once there is ([`catches_up`]).
//!
//! (Blue, Dec 26: "when someone gets a message it doesn't always give a notification in Pyr". The keys are in memory alone, so a friend's first message after each start of Pyr has its
//! words a moment after it's come: it had been taken for an empty one by then, and in a server that pings for mentions alone one with my name in it did nothing. An outside reader.)

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pyr_proto::control::{ChannelId, ChannelKind, Lock, Message, MessageId, UserId};

use crate::config::Pings;
use crate::notes::{self, Note};
use crate::state::{AppState, ServerView};
use crate::{Shared, sealed, server};

/// So long is one waited for that can't be read yet: whoever has its key may not be there to give it.
pub(crate) const OPENED_BY: Duration = Duration::from_secs(2);
/// And so long all of what came while there was no line: its ping shouldn't be late.
const ALL_BY: Duration = Duration::from_secs(5);
/// So many conversations are gone through as the line's there again, and so much of each: the newest.
const MOST: usize = 16;
const PAGE: u32 = 100;

/// How things are with me, as something's judged.
pub(crate) struct How {
    pub my_uid: UserId,
    pub blocked: HashSet<UserId>,
    at_the_pc: bool,
    /// I'm on more servers than this.
    several: bool,
    server_muted: bool,
    muted: HashSet<ChannelId>,
    pings: Pings,
    /// The conversation that's open here.
    open: Option<ChannelId>,
}

impl How {
    pub(crate) fn of(shared: &Shared, st: &AppState, key: &str) -> How {
        How {
            my_uid: st.my_uid.clone(),
            blocked: st.blocked.iter().cloned().collect(),
            at_the_pc: st.at_the_pc(),
            several: st.servers.len() > 1,
            server_muted: st.muted_servers.contains(key),
            muted: st.muted_channels.iter().filter(|(k, _)| k == key).map(|(_, c)| *c).collect(),
            pings: st.shown(key).pings,
            open: shared.active_view.lock().as_ref().filter(|(k, _)| k == key).map(|(_, c)| *c),
        }
    }

    /// Open in front of me. Open in a window that's behind another one, minimized or by the clock doesn't count: that's unread till I come back. Nor does it with me away from the PC,
    /// or scrolled up to what's older (0.17.1).
    fn looking(&self, shared: &Shared, c: ChannelId) -> bool {
        self.open == Some(c) && shared.reads(self.at_the_pc)
    }
}

/// What's to be done of a message that's been judged, once the state's let go of ([`done`]).
#[derive(Default)]
pub(crate) struct Judged {
    /// It pings me: whose it is and where (an app may keep it quiet: `Shared::pinged`), and what the desktop says of it.
    pub ping: Option<(serde_json::Value, Note)>,
    /// What's said of it in Pyr's own window, and which conversation it's in.
    pub toast: Option<(ChannelId, String)>,
    /// Read up to here (conversation, message, save now): it came while I was looking.
    pub read: Option<(ChannelId, MessageId, bool)>,
    /// A channel's first unread message (see `mark_read_before`).
    pub unread_from: Option<(ChannelId, MessageId)>,
}

/// Judges one of somebody else's, whom I haven't blocked. What's unread by it is so from here on.
pub(crate) fn judge(shared: &Shared, key: &str, s: &mut ServerView, how: &How, m: &Message) -> Judged {
    let (cid, mid) = (m.channel_id, m.id);
    // A direct message, or a group: like a direct message.
    let private = s.is_private(cid);
    let mut j = Judged::default();
    if how.looking(shared, cid) {
        j.read = Some((cid, mid, private));
        return j;
    }
    let mention = s.message_pings_me(m);
    let who = s.member_name(&m.author);
    let place = called(s, cid, &how.my_uid, how.several);
    // A ping for every new message I can see, unless the channel (or server) is muted or I'm looking right at it. Mentions and direct messages ping even in a muted server, like
    // Discord. (0.16.25: and what this server pings me for; it's marked unread all the same.)
    let muted = how.server_muted && !mention && !private || how.muted.contains(&cid);
    let channel = if private { String::new() } else { s.channel(cid).map(|c| c.name.clone()).unwrap_or_default() };
    if !muted && (private || how.pings.for_message(mention)) {
        let told = serde_json::json!({ "from": who, "server": s.info.name, "channel": channel, "mention": mention || private, "dm": private });
        j.ping = Some((told, Note::of(key, m, &who, place.as_deref(), private, mention)));
    }
    if !muted || mention {
        // The "NEW" line goes above the first message I haven't seen: this one, unless older ones are still unread.
        let first = s.unread.insert(cid);
        s.is_new(cid, mid, first);
        if first {
            s.new_since.insert(cid, mid);
            if !private {
                j.unread_from = Some((cid, mid));
            }
        } else {
            let since = s.new_since.entry(cid).or_insert(mid);
            *since = (*since).min(mid);
        }
    } else if s.unread.contains(&cid) {
        // (It's not told of. But with one that mentions me unread there, this one's unread with it: how many there are isn't known, then.)
        s.fresh.entry(cid).or_default().more = true;
    }
    // Every direct message counts like a mention (the red badge).
    if mention || private {
        *s.mentions.entry(cid).or_default() += 1;
    }
    // (0.17.2: not of a conversation I've muted, unless it's to me. There was no sound and no mark, and a notice for every message.)
    if mention || private && !muted {
        let said = notes::short(m);
        let said = match place.filter(|_| private) {
            // (In a group: which one.)
            Some(group) => format!("{who} in {group}: {said}"),
            None if private => format!("{who}: {said}"),
            None => format!("{who} mentioned you in #{channel}: {said}"),
        };
        j.toast = Some((cid, said));
    }
    j
}

/// What a conversation's called where somebody's message in it is told of (none: a direct message, which goes by who wrote). `several`: I'm on more servers than this.
pub(crate) fn called(s: &ServerView, cid: ChannelId, my_uid: &str, several: bool) -> Option<String> {
    if s.dm(cid).is_some() {
        return None;
    }
    if let Some(g) = s.group(cid) {
        return Some(s.group_name(g, my_uid));
    }
    let c = s.channel(cid);
    let name = c.map_or_else(|| s.name.clone(), |c| if c.kind == ChannelKind::Voice { c.name.clone() } else { format!("#{}", c.name) });
    Some(if several && c.is_some() { format!("{name} ({})", s.name) } else { name })
}

/// What's come of them is done, with nothing of the state held. Several that are judged at once ping once: for the newest that's to me, or the newest there is.
pub(crate) fn done(shared: &Shared, key: &str, all: impl IntoIterator<Item = Judged>) {
    let mut ping: Option<(serde_json::Value, Note)> = None;
    for j in all {
        if let Some((c, id, save)) = j.read {
            shared.mark_read(key, c, id, save);
        }
        if let Some((c, id)) = j.unread_from {
            shared.mark_read_before(key, c, id);
        }
        if let Some(p) = j.ping.filter(|p| p.1.to_me || !ping.as_ref().is_some_and(|q| q.1.to_me)) {
            ping = Some(p);
        }
    }
    if let Some((told, note)) = ping {
        shared.pinged(told, note);
    }
}

/// This one's come sealed, and its key is on its way ([`opened`]): it isn't waited for any longer than that takes.
pub(crate) fn waits(shared: &Arc<Shared>, key: &str, c: ChannelId, id: MessageId) {
    let (shared, key) = (shared.clone(), key.to_string());
    shared.rt.clone().spawn(async move {
        tokio::time::sleep(OPENED_BY).await;
        opened(&shared, &key, c, Some(id));
    });
}

/// Something of what's waited for in this conversation may have been opened: what has is judged, in the order it came. (`late`: that one has been waited for long enough, and what came
/// before it.)
pub(crate) fn opened(shared: &Shared, key: &str, c: ChannelId, late: Option<MessageId>) {
    if !shared.state.read_recursive().server(key).is_some_and(|s| s.unjudged.iter().any(|u| u.0 == c)) {
        return;
    }
    let read = shared.read_upto(key, c);
    let mut all = Vec::new();
    {
        let mut st = shared.state.write();
        let how = How::of(shared, &st, key);
        let Some(s) = st.server_mut(key) else { return };
        while let Some(i) = s.unjudged.iter().position(|u| u.0 == c) {
            let id = s.unjudged[i].1;
            let m = s.logs.get(&c).and_then(|l| l.find(id)).cloned();
            if m.as_ref().is_some_and(|m| m.lock == Lock::Waiting) && late.is_none_or(|late| id > late) {
                break;
            }
            s.unjudged.remove(i);
            // (Taken back meanwhile, or read, or somebody I've blocked since.)
            if let Some(m) = m.filter(|m| read.is_none_or(|r| r < m.id) && !how.blocked.contains(&m.author)) {
                all.push(judge(shared, key, s, &how, &m));
            }
        }
        if let Some((c, t)) = all.iter_mut().rev().find_map(|j: &mut Judged| j.toast.take()) {
            st.toast_of(t, key, c);
        }
    }
    done(shared, key, all);
    (shared.repaint)();
}

/// A conversation where something's come that this Pyr was never told of.
#[derive(Clone, Debug, PartialEq)]
pub struct Behind {
    /// It's what came after this one, up to that (the newest there was as the line was made).
    pub after: MessageId,
    pub upto: MessageId,
    /// Who wrote the newest.
    pub from: UserId,
    /// It came while there was no line to its server, with Pyr open: it pings. (What came with no Pyr open shows as unread, and that's all.)
    pub pings: bool,
    /// One of it is counted already: a direct message has its red mark as soon as the line's there.
    pub counted: bool,
}

/// One that pinged, of those that came while there was no line; or a conversation that isn't known by its words.
struct Missed {
    channel: ChannelId,
    from: UserId,
    ping: Option<(serde_json::Value, Note)>,
}

/// The line's there: what came while it wasn't is gone through, each as if it had just come ([`ServerView::behind`]). They ping together, once.
///
/// (What's newest in each conversation was all there was to go by, and who wrote that. A mention in a muted server left nothing at all, nor did a friend's message with one after it by
/// somebody I've blocked; and one that came with Pyr closed had no red mark. An outside reader, Dec 26.)
pub(crate) async fn catches_up(shared: Arc<Shared>, key: String) {
    let Some(h) = shared.servers.lock().get(&key).cloned() else { return };
    let (began, mut missed) = (Instant::now(), Vec::<Missed>::new());
    for n in 0.. {
        let next = {
            let st = shared.state.read_recursive();
            let Some(s) = st.server(&key) else { return };
            s.behind.iter().map(|(c, b)| (b.pings, s.is_private(*c), b.upto, *c, b.after)).max()
        };
        let Some((pings, _, _, c, after)) = next else { break };
        let got = if n < MOST {
            // (There's more that's asked of the server as the line's made, and it lets each Pyr ask so much a second.)
            if n > 3 || !pings {
                tokio::time::sleep(Duration::from_millis(if pings { 150 } else { 300 })).await;
            }
            let left = if pings { ALL_BY.saturating_sub(began.elapsed()) } else { OPENED_BY };
            sealed::history(&shared, &key, &h, c, (None, after), PAGE, OPENED_BY.min(left)).await
        } else {
            Err(String::new())
        };
        // (The line's gone again: they're gone through once it's back.)
        if got.as_ref().is_err_and(|e| server::no_line(e)) {
            break;
        }
        missed.extend(goes_through(&shared, &key, c, got.ok().map(|g| g.0)));
        (shared.repaint)();
    }
    tells(&shared, &key, missed);
}

/// One conversation's messages are judged, those that this Pyr was never told of (`all`: the newest there are; none: they can't be had). What pings of them, if that's to.
fn goes_through(shared: &Shared, key: &str, c: ChannelId, all: Option<Vec<Message>>) -> Vec<Missed> {
    let read = shared.read_upto(key, c);
    let mut st = shared.state.write();
    let how = How::of(shared, &st, key);
    let Some(s) = st.server_mut(key) else { return Vec::new() };
    let Some(b) = s.behind.remove(&c) else { return Vec::new() };
    // (All that came since then is here, unless there's more of it than was asked for.)
    let some = all.as_ref().is_none_or(|a| a.len() >= PAGE as usize && a.iter().all(|m| m.id > b.after));
    if let Some(f) = s.fresh.get_mut(&c) {
        (f.gap, f.more) = (false, f.more || some);
    }
    let Some(all) = all else {
        // (As one that doesn't mention me, then: that's all there is to go by.)
        let quiet = how.muted.contains(&c) || how.blocked.contains(&b.from) || how.looking(shared, c) || !s.unread.contains(&c);
        let pings = b.pings && !quiet && (s.is_private(c) || !how.server_muted && how.pings.for_message(false));
        return pings.then_some(Missed { channel: c, from: b.from, ping: None }).into_iter().collect();
    };
    // (I've written there since, on another PC of mine: so I've read what's before that.)
    let mine = all.iter().filter(|m| m.author == how.my_uid).map(|m| m.id).max().unwrap_or(0);
    let after = b.after.max(mine).max(read.unwrap_or(0));
    let news: Vec<&Message> = all.iter().filter(|m| m.id > after && m.id <= b.upto && !how.blocked.contains(&m.author)).collect();
    if mine > b.after {
        // (All that was new till then, and what mentioned me of it: what's come after it is among these.)
        s.unjudged.retain(|u| u.0 != c || u.1 > mine);
        s.nothing_new(c);
    }
    // (The one that's counted is among them; or it's been taken back meanwhile, and there's nothing unread.)
    if b.counted && after < b.upto && let Some(n) = s.mentions.get_mut(&c) {
        *n = n.saturating_sub(1);
        if *n == 0 {
            s.mentions.remove(&c);
            if news.is_empty() {
                s.unread.remove(&c);
                s.new_since.remove(&c);
            }
        }
    }
    let private = s.is_private(c);
    let judged: Vec<(UserId, Judged)> = news.into_iter().map(|m| (m.author.clone(), judge(shared, key, s, &how, m))).collect();
    // (All that had come has been taken back since the line was made: a mark would lead to nothing.)
    let waits = s.unjudged.iter().any(|u| u.0 == c) || s.mentions.contains_key(&c);
    if judged.is_empty() && !waits && s.fresh.get(&c).is_none_or(|f| f.ids.is_empty() && !f.more) {
        s.nothing_new(c);
    }
    drop(st);
    if mine > b.after {
        shared.mark_read(key, c, mine, private);
    }
    let mut missed = Vec::new();
    for (from, mut j) in judged {
        missed.extend(j.ping.take().filter(|_| b.pings).map(|p| Missed { channel: c, from, ping: Some(p) }));
        done(shared, key, [j]);
    }
    missed
}

/// They ping together. What's to me goes before the rest, which shows as unread: one by itself is told of as what it is, and several by whose they are and where.
fn tells(shared: &Shared, key: &str, mut missed: Vec<Missed>) {
    let st = shared.state.read_recursive();
    let Some(s) = st.server(key) else { return };
    let to_me = |m: &Missed| s.is_private(m.channel) || m.ping.as_ref().is_some_and(|p| p.1.to_me);
    let mine = missed.iter().any(to_me);
    missed.retain(|m| to_me(m) || !mine);
    let told = if let [Missed { ping: Some(p), .. }] = missed.as_slice() {
        p.clone()
    } else if let Some(first) = missed.first() {
        let how = How::of(shared, &st, key);
        let (mut people, mut places) = (Vec::<String>::new(), Vec::<String>::new());
        for m in &missed {
            let name = called(s, m.channel, &how.my_uid, how.several).unwrap_or_else(|| s.member_name(&m.from));
            let to = if s.is_private(m.channel) { &mut people } else { &mut places };
            if !to.contains(&name) {
                to.push(name);
            }
        }
        let private = s.is_private(first.channel);
        let channel = if private { String::new() } else { s.channel(first.channel).map(|c| c.name.clone()).unwrap_or_default() };
        let told = serde_json::json!({ "from": s.member_name(&first.from), "server": s.info.name, "channel": channel, "mention": mine, "dm": private });
        (told, Note { to_me: mine, ..Note::missed(key, first.channel, &people, &places, missed.len()) })
    } else {
        return;
    };
    drop(st);
    shared.pinged(told.0, told.1);
}
