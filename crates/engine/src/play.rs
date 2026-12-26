//! Playing together (0.17.0): an app made in the Studio that's open on several Pyrs in one call. Each tells the others what it
//! has open and since when; the app finds out who's in it, and what it says goes to theirs, through the call's server, which
//! can't read any of it ([`pyr_proto::play`]).
//!
//! An app goes by a name that has its version in it, so only the same ones speak to each other. Whoever has been in it longest, in this
//! call, is its host: everyone sees the same times, so everyone comes to the same one.
//!
//! What's asked for here is asked for while the window draws, which has hold of the state: nothing waits for the call then.
//! What's to be said is put down, and a task of its own says it, in order.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use tokio::sync::Notify;
use pyr_proto::control::{PLAY_FEATURE, SessionId};
use pyr_proto::play::{Note, Word};

use crate::Shared;

/// How often it's said again to everyone there that I have it open: some of it may never have come (someone's key was on its
/// way), and whoever says nothing for longer than `LOST` is out of it.
const AGAIN: Duration = Duration::from_secs(15);
const LOST: Duration = Duration::from_secs(50);
/// How often it's looked at who's in the call.
const LOOK: Duration = Duration::from_millis(700);
/// What's come and hasn't been asked for (the window's hidden, say): the newest of it.
const KEPT: usize = 2000;

/// Someone in an app with me.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    pub session: SessionId,
    pub uid: String,
    /// The one everyone takes for the host.
    pub host: bool,
}

/// An app of mine that's open.
struct Mine {
    app: String,
    /// Since when I'm in it with those there are: opened, or brought into this call.
    since: i64,
    /// When that was by this PC's own clock, and who's been heard of since.
    new: Instant,
    heard: Vec<SessionId>,
    /// Who's been told of it.
    told: Vec<SessionId>,
    all: Option<Instant>,
    came: VecDeque<(SessionId, String)>,
}

/// How long I'm new to those who are in an app already.
const NEW: Duration = Duration::from_secs(5);

impl Mine {
    fn new(app: &str) -> Mine {
        Mine { app: app.to_string(), since: pyr_proto::now_ms(), new: Instant::now(), heard: Vec::new(), told: Vec::new(), all: None, came: VecDeque::new() }
    }

    /// I've come into another call with it open: I'm the newest there. (With it open since this morning, I took a game that was going on over as I came in.)
    fn brought(&mut self) {
        (self.since, self.new, self.heard, self.told, self.all) = (pyr_proto::now_ms(), Instant::now(), Vec::new(), Vec::new(), None);
    }

    /// Someone who's in it says since when, for the first time. If I've only just come I'm after them, however far apart our PCs' clocks are; then
    /// everyone's to be told again.
    fn after(&mut self, from: SessionId, since: i64) {
        if self.new.elapsed() > NEW || self.heard.contains(&from) {
            return;
        }
        self.heard.push(from);
        if since >= self.since {
            (self.since, self.told, self.all) = (since + 1, Vec::new(), None);
        }
    }
}

struct Other {
    app: String,
    since: i64,
    heard: Instant,
}

#[derive(Default)]
struct Now {
    mine: Vec<Mine>,
    /// Who else has what open, in the call I'm in.
    others: Vec<(SessionId, Other)>,
    /// The call that's in: its server, and me in it.
    call: Option<(String, SessionId)>,
    /// The newest heard from each: nothing's heard twice.
    newest: HashMap<SessionId, (u16, u32)>,
    /// What's to be said, and to whom (nobody named: to everyone there).
    out: VecDeque<(Vec<SessionId>, Note)>,
    /// The task that says it is there.
    going: bool,
}

#[derive(Default)]
pub struct Play {
    now: Mutex<Now>,
    say: Notify,
}

/// Everyone in the call but me, by their sessions: those whose Pyr isn't one I've blocked. None: I'm in no call, or its server
/// is from before this.
fn others(shared: &Shared, key: &str, me: SessionId) -> Option<Vec<(SessionId, String)>> {
    let st = shared.state.read_recursive();
    let s = st.server(key)?;
    let channel = s.voice.get(&me)?.channel_id;
    s.has(PLAY_FEATURE).then(|| s.voice.values().filter(|v| v.session != me && v.channel_id == channel && !st.blocked.contains(&v.user_id)).map(|v| (v.session, v.user_id.clone())).collect())
}

/// The call I'm in: its server, and me in it.
fn call(shared: &Shared) -> Option<(String, SessionId)> {
    shared.state.read_recursive().call.as_ref().map(|c| (c.server_key.clone(), c.session))
}

fn note(word: Word, app: &str, since: i64) -> Note {
    Note { word, to: 0, since, app: app.to_string(), data: String::new() }
}

/// I've opened an app that's played together.
pub fn open(shared: &Arc<Shared>, app: &str) {
    {
        let mut n = shared.play.now.lock();
        if n.mine.iter().any(|m| m.app == app) {
            return;
        }
        n.mine.push(Mine::new(app));
        if std::mem::replace(&mut n.going, true) {
            shared.play.say.notify_one();
            return;
        }
    }
    let shared = shared.clone();
    shared.rt.clone().spawn(async move {
        let mut looked: Option<Instant> = None;
        loop {
            if looked.is_none_or(|t| t.elapsed() >= LOOK) {
                looked = Some(Instant::now());
                look(&shared);
            }
            speak(&shared);
            {
                let mut n = shared.play.now.lock();
                if n.mine.is_empty() && n.out.is_empty() {
                    n.going = false;
                    return;
                }
            }
            let _ = tokio::time::timeout(LOOK, shared.play.say.notified()).await;
        }
    });
}

/// Says what's to be said.
fn speak(shared: &Shared) {
    let out = std::mem::take(&mut shared.play.now.lock().out);
    if out.is_empty() {
        return;
    }
    let call = shared.call.lock();
    for (to, note) in out {
        // (There's no key for the call yet, or no call: who has what open is said again in a moment, and what an app says to
        // others comes after it knows of them.)
        let said = call.as_ref().is_some_and(|c| c.send_play(to.clone(), &note));
        if !said && note.word == Word::Here {
            let mut n = shared.play.now.lock();
            if let Some(m) = n.mine.iter_mut().find(|m| m.app == note.app) {
                m.told.retain(|t| !to.is_empty() && !to.contains(t));
                if to.is_empty() {
                    m.all = None;
                }
            }
        }
    }
}

/// It's closed.
pub fn close(shared: &Shared, app: &str) {
    let mut n = shared.play.now.lock();
    let Some(i) = n.mine.iter().position(|m| m.app == app) else { return };
    let m = n.mine.remove(i);
    if !m.told.is_empty() {
        n.out.push_back((Vec::new(), note(Word::Gone, &m.app, m.since)));
    }
    shared.play.say.notify_one();
}

/// Who's in the call: whoever has come since is told what I have open, and everyone again now and then; whoever has left, or
/// hasn't been heard of for long, is out of it.
fn look(shared: &Shared) {
    let at = call(shared);
    let there = at.as_ref().and_then(|(key, me)| others(shared, key, *me));
    let mut fewer = false;
    {
        let mut n = shared.play.now.lock();
        let n = &mut *n;
        if n.call != at {
            fewer |= !n.others.is_empty();
            n.others.clear();
            n.newest.clear();
            n.call = at;
            n.mine.iter_mut().for_each(Mine::brought);
        }
        let there = there.unwrap_or_default();
        let before = n.others.len();
        n.others.retain(|(s, o)| o.heard.elapsed() < LOST && there.iter().any(|(t, _)| t == s));
        fewer |= n.others.len() != before;
        for m in &mut n.mine {
            m.told.retain(|s| there.iter().any(|(t, _)| t == s));
            let new: Vec<SessionId> = there.iter().map(|t| t.0).filter(|s| !m.told.contains(s)).collect();
            m.told.extend(&new);
            if !there.is_empty() && m.all.is_none_or(|t| t.elapsed() >= AGAIN) {
                m.all = Some(Instant::now());
                n.out.push_back((Vec::new(), note(Word::Here, &m.app, m.since)));
            } else if !new.is_empty() {
                n.out.push_back((new, note(Word::Here, &m.app, m.since)));
            }
        }
    }
    if fewer {
        (shared.repaint)();
    }
}

/// Something came from another's app ([`pyr_proto::control::Event::Played`]).
pub fn on_played(shared: &Arc<Shared>, key: &str, from: SessionId, epoch: u16, seq: u32, data: &[u8]) {
    let (note, me) = {
        let call = shared.call.lock();
        let Some(c) = call.as_ref().filter(|c| c.server_key == key && c.session != from) else { return };
        match c.open_play(from, epoch, seq, data) {
            Some(n) => (n, c.session),
            None => {
                tracing::debug!(from, "couldn't open what an app said");
                return;
            }
        }
    };
    if (note.to != 0 && note.to != me) || !others(shared, key, me).is_some_and(|o| o.iter().any(|(s, _)| *s == from)) {
        return;
    }
    {
        let mut n = shared.play.now.lock();
        let n = &mut *n;
        // (`look` hasn't come by since I came into this call.)
        if n.call.as_ref().is_none_or(|c| c.0 != key || c.1 != me) {
            (n.call, n.others, n.newest) = (Some((key.to_string(), me)), Vec::new(), HashMap::new());
            n.mine.iter_mut().for_each(Mine::brought);
        }
        if n.newest.get(&from).is_some_and(|(e, s)| *e == epoch && *s >= seq) {
            return;
        }
        n.newest.insert(from, (epoch, seq));
        let known = n.others.iter().position(|(s, o)| *s == from && o.app == note.app);
        match note.word {
            Word::Here => {
                let now = Other { app: note.app.clone(), since: note.since, heard: Instant::now() };
                match known {
                    Some(i) => n.others[i].1 = now,
                    // (As many as anyone has open at once.)
                    None if n.others.iter().filter(|(s, _)| *s == from).count() < 8 => n.others.push((from, now)),
                    None => return,
                }
                if let Some(m) = n.mine.iter_mut().find(|m| m.app == note.app) {
                    m.after(from, note.since);
                }
                // (Opened after me, or before I came: they're to know at once that I'm in it too.)
                if let Some(m) = n.mine.iter_mut().find(|m| m.app == note.app && (known.is_none() || !m.told.contains(&from))) {
                    m.told.retain(|t| *t != from);
                    m.told.push(from);
                    n.out.push_back((vec![from], self::note(Word::Here, &m.app, m.since)));
                    shared.play.say.notify_one();
                }
            }
            Word::Gone => {
                if let Some(i) = known {
                    n.others.remove(i);
                }
            }
            Word::Said => {
                if known.is_none() {
                    return;
                }
                let Some(m) = n.mine.iter_mut().find(|m| m.app == note.app) else { return };
                if m.came.len() >= KEPT {
                    m.came.pop_front();
                }
                m.came.push_back((from, note.data));
            }
        }
    }
    (shared.repaint)();
}

/// Who's in an app I have open, me first. (Alone, or in no call: me.)
pub fn players(shared: &Shared, app: &str) -> Vec<Player> {
    let mine = shared.state.read_recursive().my_uid.clone();
    let at = call(shared);
    let there: HashMap<SessionId, String> = at.as_ref().and_then(|(k, me)| others(shared, k, *me)).unwrap_or_default().into_iter().collect();
    let n = shared.play.now.lock();
    let Some(m) = n.mine.iter().find(|m| m.app == app) else { return Vec::new() };
    let mut v: Vec<(i64, Player)> = vec![(m.since, Player { session: at.map_or(0, |a| a.1), uid: mine.clone(), host: false })];
    for (s, o) in n.others.iter().filter(|(_, o)| o.app == app) {
        // (Someone in the call from two PCs is in it once.)
        if let Some(uid) = there.get(s).filter(|u| !v.iter().any(|(_, p)| p.uid == **u)) {
            v.push((o.since, Player { session: *s, uid: uid.clone(), host: false }));
        }
    }
    let host = v.iter().min_by(|a, b| (a.0, &a.1.uid).cmp(&(b.0, &b.1.uid))).map(|p| p.1.uid.clone());
    v.into_iter().map(|(_, p)| Player { host: host.as_ref() == Some(&p.uid), ..p }).collect()
}

/// The apps the others in the call have open: who, and which.
pub fn open_there(shared: &Shared) -> Vec<(SessionId, String)> {
    shared.play.now.lock().others.iter().map(|(s, o)| (*s, o.app.clone())).collect()
}

/// My app says something to the others', or to one of them.
pub fn say(shared: &Shared, app: &str, data: &str, to: Option<&str>) {
    let to: Vec<Player> = players(shared, app).into_iter().skip(1).filter(|p| to.is_none_or(|t| t == p.uid)).collect();
    if to.is_empty() {
        return;
    }
    let one = if to.len() == 1 { to[0].session } else { 0 };
    let note = Note { word: Word::Said, to: one, since: 0, app: app.to_string(), data: data.to_string() };
    shared.play.now.lock().out.push_back((to.iter().map(|p| p.session).collect(), note));
    shared.play.say.notify_one();
}

/// What the others' have said to it since this was last asked: who, and what.
pub fn heard(shared: &Shared, app: &str) -> Vec<(SessionId, String)> {
    let mut n = shared.play.now.lock();
    n.mine.iter_mut().find(|m| m.app == app).map(|m| m.came.drain(..).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever comes into a call with it open longest of all, or with a clock that's behind, comes after those who are playing: the host stays who it was.
    #[test]
    fn whoever_comes_last_isnt_the_host() {
        let mut m = Mine::new("Trivia 1.0");
        // (Opened this morning.)
        m.since -= 10 * 3600 * 1000;
        let theirs = pyr_proto::now_ms() - 60_000;
        assert!(m.since < theirs);
        m.brought();
        m.after(7, theirs);
        assert!(m.since > theirs, "I came a minute after them");
        // An hour behind them all.
        let mut m = Mine::new("Trivia 1.0");
        m.since -= 3600 * 1000;
        m.told = vec![7, 8];
        for (who, since) in [(7, theirs), (8, theirs + 500)] {
            m.after(who, since);
        }
        assert!(m.since > theirs + 500 && m.told.is_empty(), "and everyone's told of it");
        // Each has their say once: two who come at the same time don't go on giving way to each other.
        let mine = m.since;
        m.after(7, mine + 1);
        assert_eq!(m.since, mine);
        // Someone who comes later is after me already, and I'm not new any more.
        m.new = Instant::now().checked_sub(NEW * 2).unwrap();
        m.after(9, mine + 5_000);
        assert_eq!(m.since, mine);
    }
}
