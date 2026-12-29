//! Whiteboards (0.17.3, gorpnostic: "each user has a whiteboard ... when you leave call it clears"): everyone in
//! the call has a page that the others can look at and draw on, for as long as they're in it. What Pyrs
//! say to each other about them: [`pyr_proto::whiteboard`].
//!
//! Every Pyr in the call keeps every board that has something on it, and changes it at once; what's changed is
//! told to everyone. The one that counts is its owner's: they say now and then what's on it, and a Pyr that has
//! something else asks for all of it. Whoever leaves takes theirs with them; a connection that's lost and
//! comes back keeps it.
//!
//! Whoever comes into the call is told of everyone's, empty ones too: so everyone knows whose Pyr has whiteboards, and
//! they're offered on nobody else ([`known`]). Whoever a moderator has muted there can't draw, as on a share; the server
//! can't see that this is drawing, so everyone's Pyr leaves what theirs says.
//!
//! As with `play`, what's asked for while the window draws (which has hold of the state) only takes the boards'
//! own lock, and what's to be said is put down for a task of its own, that keeps to what the server lets
//! through: past that it's lost without a word.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use pyr_proto::control::{ChannelId, PLAY_FEATURE, SessionId, VoiceParticipant};
use pyr_proto::play::{self, Word};
use pyr_proto::whiteboard::{self as wire, Body, Id, Item, MAX_PIC, MAX_POINTS, Op, PIC_PART, PicId, Stamp};
use sha2::Digest;
use tokio::sync::Notify;

use crate::Shared;

/// The most there is on a board: things, points in one line and in all of them, and pictures.
const MAX_ITEMS: usize = 600;
const MAX_LINE: usize = 4000;
const MAX_ALL_POINTS: usize = 120_000;
pub const MAX_PICS: usize = 20;
/// How many times I can take back.
const STEPS: usize = 100;
/// How often what's changed is sent, and how often it's looked at who's there.
const TICK: Duration = Duration::from_millis(40);
const LOOK: Duration = Duration::from_millis(700);
/// How often the others are told what's on my board.
const SAY: Duration = Duration::from_secs(4);
/// While it's being drawn on, what others have is a moment behind: nothing's made of that until it's been
/// still for this long.
const STILL: Duration = Duration::from_millis(1200);
/// How long I wait for what I asked for before I ask again.
const PATIENCE: Duration = Duration::from_secs(5);
/// How many times somebody's told of my board while their Pyr has said nothing of theirs (what's said first can be lost,
/// with the key for it on its way still); after that it's taken for one without.
const HELLOS: u8 = 4;
/// How far past where it is here somebody else may bring the count of changes on a board that isn't theirs: a changed Pyr
/// would have it at its end in a few words, and nothing could be done on that board again.
const JUMP: u64 = 1 << 32;
/// How much of what's done to a board while all of it's coming is kept, to be done again once it's here.
const MEANWHILE: usize = 1000;
/// Why something can't be done to one.
const FULL: &str = "That whiteboard's full: erase something first.";
pub const HUSHED: &str = "A moderator muted you here, so you can't draw.";
/// What's sent, as the server counts it (a message, and each KB of it): a little less than it lets through,
/// and no more at once than leaves a call's own messages room.
const RATE: f32 = 85.0;
const BURST: f32 = 110.0;

/// Something on a board, as it is here.
#[derive(Clone, Debug)]
pub struct Kept {
    pub item: Item,
    /// How many times it's changed here (what's worked out from it is kept until it does).
    pub rev: u32,
    /// When it last did, and by whom.
    pub touched: Instant,
}

/// Something done to a board of mine or another's.
#[derive(Clone, Debug)]
pub enum Do {
    /// What comes next is taken back at once, all of it.
    Step,
    /// A new thing ([`new_id`]), or one that's there as it is now.
    Put { id: Id, at: (f32, f32), k: f32, body: Body },
    /// More of a line.
    More { id: Id, points: Vec<(f32, f32)> },
    Place(Vec<(Id, (f32, f32), f32)>),
    Front(Vec<Id>),
    Remove(Vec<Id>),
    /// A picture (its bytes as they're sent): how wide it is on the page, and to its height.
    Picture { id: Id, bytes: Arc<Vec<u8>>, at: (f32, f32), wide: f32, aspect: f32 },
    /// The last step as if it had never been.
    Drop,
    Undo,
    Redo,
    /// All of it, on mine; all I put there, on another's.
    Clear,
    /// Whether others may draw on mine, and its paper.
    Open(bool),
    Paper(u8),
}

/// What things were before a step (none: not there).
type Before = Vec<(Id, Option<Item>)>;

/// One person's board.
#[derive(Default)]
pub struct Board {
    /// The lowest first.
    items: Vec<Kept>,
    /// What's gone from it, so that what was said of it before that doesn't bring it back.
    gone: HashMap<Id, (Stamp, Instant)>,
    /// How far the count of changes is.
    clock: u64,
    /// Only its owner may draw on it.
    locked: bool,
    paper: u8,
    /// It's had something on it, or been changed: the others are told of it from then on.
    used: bool,
    /// Another's: what they have on it has been here (or they had nothing on it).
    heard: bool,
    coming: Option<Coming>,
    /// Since when it hasn't been what its owner has, and when I last asked.
    odd: bool,
    asked: Option<Instant>,
    steps: Vec<Before>,
    undone: Vec<Before>,
    said: Option<Instant>,
}

/// All of a board, as it comes from its owner.
struct Coming {
    all: Vec<Item>,
    since: Instant,
    /// What's been done to the board since, and by whom: that isn't in it.
    later: Vec<(SessionId, Op)>,
}

impl Coming {
    /// A part of it.
    fn part(&mut self, op: Op) {
        let points: usize = self.all.iter().map(Item::points).sum();
        match op {
            Op::Put(i) if self.all.len() < MAX_ITEMS && points + i.points() <= MAX_ALL_POINTS => {
                self.all.retain(|x| x.id != i.id);
                self.all.push(i);
            }
            Op::More { id, from, points: more } => {
                if let Some(Body::Line { points: p, .. }) = self.all.iter_mut().find(|i| i.id == id).map(|i| &mut i.body) {
                    if p.len() == from as usize && p.len() + more.len() <= MAX_LINE && points + more.len() <= MAX_ALL_POINTS {
                        p.extend(more);
                    }
                }
            }
            _ => {}
        }
    }
}

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

impl Board {
    /// The things on it, the lowest first.
    pub fn items(&self) -> &[Kept] {
        &self.items
    }

    pub fn get(&self, id: Id) -> Option<&Kept> {
        self.items.iter().find(|k| k.item.id == id)
    }

    /// Whether others may draw on it.
    pub fn open(&self) -> bool {
        !self.locked
    }

    pub fn paper(&self) -> u8 {
        self.paper
    }

    pub fn can_undo(&self) -> bool {
        self.steps.iter().any(|s| !s.is_empty())
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// The same for everyone who has the same on it.
    fn sum(&self) -> u64 {
        self.items.iter().fold(0u64, |s, k| {
            let i = &k.item;
            let a = mix(((i.id.who as u64) << 32 | i.id.n as u64) ^ 0x9e37_79b9_7f4a_7c15);
            let b = mix(mix(i.stamp.ver) ^ i.stamp.by as u64);
            s.wrapping_add(mix(a ^ b.rotate_left(17) ^ i.points() as u64))
        })
    }

    fn still(&self, now: Instant) -> bool {
        self.items.iter().map(|k| k.touched).chain(self.gone.values().map(|g| g.1)).all(|t| now.saturating_duration_since(t) > STILL)
    }

    fn sort(&mut self) {
        self.items.sort_by_key(|k| (k.item.z, k.item.id));
    }

    fn points(&self) -> usize {
        self.items.iter().map(|k| k.item.points()).sum()
    }

    /// Whether there's room for `body` as the thing `id`, in the place of what that is now.
    fn room_for(&self, id: Id, body: &Body) -> bool {
        let rest = || self.items.iter().filter(|k| k.item.id != id);
        rest().count() < MAX_ITEMS
            && match body {
                Body::Line { points, .. } => points.len() <= MAX_LINE && rest().map(|k| k.item.points()).sum::<usize>() + points.len() <= MAX_ALL_POINTS,
                Body::Picture { .. } => rest().filter(|k| matches!(k.item.body, Body::Picture { .. })).count() < MAX_PICS,
                Body::Words { .. } => true,
            }
    }

    fn put(&mut self, item: Item, now: Instant) -> bool {
        self.clock = self.clock.max(item.stamp.ver);
        if self.gone.get(&item.id).is_some_and(|g| g.0 >= item.stamp) || self.get(item.id).is_some_and(|k| k.item.stamp >= item.stamp) || !self.room_for(item.id, &item.body) {
            return false;
        }
        if let Some(k) = self.items.iter_mut().find(|k| k.item.id == item.id) {
            let moved = k.item.z != item.z;
            (k.item, k.rev, k.touched) = (item, k.rev + 1, now);
            if moved {
                self.sort();
            }
            return true;
        }
        self.gone.remove(&item.id);
        self.items.push(Kept { item, rev: 0, touched: now });
        self.sort();
        true
    }

    fn more(&mut self, id: Id, from: usize, points: &[(f32, f32)], now: Instant) -> bool {
        let all = self.points();
        let Some(k) = self.items.iter_mut().find(|k| k.item.id == id) else { return false };
        let Body::Line { points: p, .. } = &mut k.item.body else { return false };
        // (Some of it's missing, or it's here already: its owner's sum tells.)
        if p.len() != from || p.len() + points.len() > MAX_LINE || all + points.len() > MAX_ALL_POINTS {
            return false;
        }
        p.extend(points);
        (k.rev, k.touched) = (k.rev + 1, now);
        true
    }

    fn place(&mut self, id: Id, stamp: Stamp, z: u64, at: (f32, f32), k: f32, now: Instant) -> bool {
        self.clock = self.clock.max(stamp.ver);
        let Some(x) = self.items.iter_mut().find(|x| x.item.id == id && x.item.stamp < stamp) else { return false };
        (x.item.stamp, x.item.z, x.item.at, x.item.k) = (stamp, z, at, k);
        (x.rev, x.touched) = (x.rev + 1, now);
        self.sort();
        true
    }

    fn remove(&mut self, id: Id, stamp: Stamp, now: Instant) -> bool {
        self.clock = self.clock.max(stamp.ver);
        if self.items.iter().any(|k| k.item.id == id && k.item.stamp >= stamp) || self.gone.get(&id).is_some_and(|g| g.0 >= stamp) {
            return false;
        }
        self.gone.insert(id, (stamp, now));
        if self.gone.len() > MAX_ITEMS * 4 {
            self.gone.retain(|_, g| now.saturating_duration_since(g.1) < Duration::from_secs(30));
            // (No one erases that much: made up. What of it comes back, its owner's sum tells.)
            if self.gone.len() > MAX_ITEMS * 4 {
                self.gone = [(id, (stamp, now))].into();
            }
        }
        let had = self.items.len();
        self.items.retain(|k| k.item.id != id);
        self.items.len() != had
    }

    /// Something said of it by `from`, who may (see [`on_said`]). Whether anything's changed to see.
    fn apply(&mut self, op: Op, from: SessionId, owner: SessionId, now: Instant) -> bool {
        self.meanwhile(from, std::slice::from_ref(&op));
        let ver = match &op {
            Op::Put(Item { stamp, .. }) | Op::Place { stamp, .. } | Op::Gone { stamp, .. } => stamp.ver,
            _ => 0,
        };
        if from != owner && ver > self.clock.saturating_add(JUMP) {
            return false;
        }
        match op {
            // (A new thing goes under its own maker's name, and a change under whose it is.)
            Op::Put(i) => i.stamp.by == from && (i.id.who == from || from == owner || self.get(i.id).is_some() || self.gone.contains_key(&i.id)) && self.put(i, now),
            Op::More { id, from, points } => self.more(id, from as usize, &points, now),
            Op::Place { id, stamp, z, at, k } => stamp.by == from && self.place(id, stamp, z, at, k, now),
            Op::Gone { id, stamp } => stamp.by == from && self.remove(id, stamp, now),
            _ => false,
        }
    }

    /// While all of it's coming: what's done to it now is done to that too, once it's here.
    fn meanwhile(&mut self, by: SessionId, ops: &[Op]) {
        if let Some(c) = &mut self.coming {
            let room = MEANWHILE.saturating_sub(c.later.len());
            c.later.extend(ops.iter().take(room).map(|o| (by, o.clone())));
        }
    }

    /// All of it has come from `owner`: that's what's on it, and what's been done since it began to come.
    fn settle(&mut self, clock: u64, owner: SessionId, now: Instant) {
        let Some(Coming { all, since, later }) = self.coming.take() else { return };
        // (What was done just before may not have got to them in time.)
        let since = since.checked_sub(STILL).unwrap_or(since);
        let mut was = std::mem::take(&mut self.items);
        for i in all {
            self.clock = self.clock.max(i.stamp.ver);
            if self.gone.get(&i.id).is_some_and(|g| g.0 >= i.stamp && g.1 >= since) {
                continue;
            }
            self.gone.remove(&i.id);
            // (Not as if it had only just been drawn.)
            let old = now.checked_sub(STILL).unwrap_or(now);
            let k = match was.iter().position(|k| k.item.id == i.id).map(|n| was.swap_remove(n)) {
                Some(k) if k.item == i || (k.item.stamp >= i.stamp && k.touched >= since) => k,
                Some(k) => Kept { item: i, rev: k.rev + 1, touched: old },
                None => Kept { item: i, rev: 0, touched: old },
            };
            if self.room_for(k.item.id, &k.item.body) {
                self.items.push(k);
            }
        }
        for k in was.into_iter().filter(|k| k.touched >= since && k.item.stamp.ver > clock) {
            if self.room_for(k.item.id, &k.item.body) {
                self.items.push(k);
            }
        }
        self.clock = self.clock.max(clock);
        (self.odd, self.heard) = (false, true);
        self.sort();
        for (by, op) in later {
            self.apply(op, by, owner, now);
        }
    }

    // ---- by me

    fn stamp(&mut self, me: SessionId) -> Stamp {
        self.clock = self.clock.saturating_add(1);
        Stamp { ver: self.clock, by: me }
    }

    /// `id` as it is now, to go back to.
    fn remember(&mut self, id: Id) {
        self.undone.clear();
        if self.steps.is_empty() {
            self.steps.push(Vec::new());
        }
        let was = self.get(id).map(|k| k.item.clone());
        let step = self.steps.last_mut().expect("one's there");
        if !step.iter().any(|(i, _)| *i == id) {
            step.push((id, was));
        }
    }

    /// A step taken back: what's to be told of it, and the step that does it again.
    fn back(&mut self, step: Before, me: SessionId, now: Instant) -> (Vec<Op>, Before) {
        let (mut ops, mut again) = (Vec::new(), Vec::new());
        for (id, was) in step {
            again.push((id, self.get(id).map(|k| k.item.clone())));
            let stamp = self.stamp(me);
            match was {
                Some(i) => {
                    let i = Item { stamp, ..i };
                    if self.put(i.clone(), now) {
                        ops.extend(said(i));
                    }
                }
                None => {
                    if self.remove(id, stamp, now) {
                        ops.push(Op::Gone { id, stamp });
                    }
                }
            }
        }
        (ops, again)
    }

    /// Does it, and gives what the others are to be told.
    fn act(&mut self, d: Do, me: SessionId, mine: bool, now: Instant) -> Vec<Op> {
        match d {
            Do::Step => {
                if self.steps.last().is_none_or(|s| !s.is_empty()) {
                    self.steps.push(Vec::new());
                }
                if self.steps.len() > STEPS {
                    self.steps.remove(0);
                }
                Vec::new()
            }
            Do::Put { id, at, k, mut body } => {
                if let Body::Line { points, .. } = &mut body {
                    wire::as_said(points);
                }
                self.remember(id);
                let stamp = self.stamp(me);
                let z = self.get(id).map_or(stamp.ver, |k| k.item.z);
                let item = Item { id, stamp, z, at, k, body };
                if self.put(item.clone(), now) { said(item) } else { Vec::new() }
            }
            Do::Picture { id, bytes, at, wide, aspect } => {
                self.act(Do::Put { id, at, k: 1.0, body: Body::Picture { pic: pic_id(&bytes), wide, aspect } }, me, mine, now)
            }
            Do::More { id, mut points } => {
                wire::as_said(&mut points);
                let Some(from) = self.get(id).map(|k| k.item.points()) else { return Vec::new() };
                if !self.more(id, from, &points, now) {
                    return Vec::new();
                }
                points.chunks(MAX_POINTS).enumerate().map(|(n, p)| Op::More { id, from: (from + n * MAX_POINTS) as u16, points: p.to_vec() }).collect()
            }
            Do::Place(all) => all
                .into_iter()
                .filter_map(|(id, at, k)| {
                    self.remember(id);
                    let z = self.get(id)?.item.z;
                    let (at, k) = ((at.0.clamp(-wire::FAR, wire::FAR), at.1.clamp(-wire::FAR, wire::FAR)), k.clamp(wire::LEAST, wire::MOST));
                    let stamp = self.stamp(me);
                    self.place(id, stamp, z, at, k, now).then_some(Op::Place { id, stamp, z, at, k })
                })
                .collect(),
            Do::Front(ids) => {
                // (In the order they're in.)
                let all: Vec<Id> = self.items.iter().map(|k| k.item.id).filter(|i| ids.contains(i)).collect();
                all.into_iter()
                    .filter_map(|id| {
                        self.remember(id);
                        let (at, k) = self.get(id).map(|x| (x.item.at, x.item.k))?;
                        let stamp = self.stamp(me);
                        self.place(id, stamp, stamp.ver, at, k, now).then_some(Op::Place { id, stamp, z: stamp.ver, at, k })
                    })
                    .collect()
            }
            Do::Remove(ids) => ids
                .into_iter()
                .filter_map(|id| {
                    self.get(id)?;
                    self.remember(id);
                    let stamp = self.stamp(me);
                    self.remove(id, stamp, now).then_some(Op::Gone { id, stamp })
                })
                .collect(),
            Do::Clear => {
                let ids = self.items.iter().map(|k| k.item.id).filter(|i| mine || i.who == me).collect();
                self.act(Do::Step, me, mine, now);
                self.act(Do::Remove(ids), me, mine, now)
            }
            Do::Drop => self.steps.pop().map(|s| self.back(s, me, now).0).unwrap_or_default(),
            Do::Undo => {
                while let Some(s) = self.steps.pop() {
                    if s.is_empty() {
                        continue;
                    }
                    let (ops, again) = self.back(s, me, now);
                    self.undone.push(again);
                    return ops;
                }
                Vec::new()
            }
            Do::Redo => {
                let Some(s) = self.undone.pop() else { return Vec::new() };
                let (ops, again) = self.back(s, me, now);
                self.steps.push(again);
                ops
            }
            Do::Open(on) if mine => {
                self.locked = !on;
                self.said = None;
                Vec::new()
            }
            Do::Paper(p) if mine => {
                self.paper = p;
                self.said = None;
                Vec::new()
            }
            Do::Open(_) | Do::Paper(_) => Vec::new(),
        }
    }

    fn state(&self, ask: bool) -> Op {
        Op::State { sum: self.sum(), count: self.items.len() as u16, open: !self.locked, paper: self.paper, clock: self.clock, ask }
    }
}

/// A thing as it's said: a long line's points a part at a time.
fn said(mut i: Item) -> Vec<Op> {
    let mut rest = Vec::new();
    if let Body::Line { points, .. } = &mut i.body {
        if points.len() > MAX_POINTS {
            rest = points.split_off(MAX_POINTS);
        }
    }
    let id = i.id;
    let mut out = vec![Op::Put(i)];
    out.extend(rest.chunks(MAX_POINTS).enumerate().map(|(n, p)| Op::More { id, from: ((n + 1) * MAX_POINTS) as u16, points: p.to_vec() }));
    out
}

fn pic_id(bytes: &[u8]) -> PicId {
    sha2::Sha256::digest(bytes)[..8].try_into().expect("8 bytes")
}

/// A picture that's coming from somebody: what's come of it, and when the last of that did.
struct Parts {
    len: usize,
    all: Vec<Option<Vec<u8>>>,
    at: Instant,
}

/// Something to be said: to whom (none: everyone there), of whose board, whether it's part of all of it.
struct Say {
    to: Option<SessionId>,
    board: SessionId,
    whole: bool,
    op: Op,
}

#[derive(Default)]
struct Now {
    call: Option<Call>,
    boards: HashMap<SessionId, Board>,
    /// Whose Pyr has said something of a whiteboard: they have them there.
    known: HashSet<SessionId>,
    /// Who's been told of mine.
    told: HashMap<SessionId, Told>,
    pics: HashMap<PicId, Arc<Vec<u8>>>,
    /// Those that are coming, from each who sends one by itself: nonsense from one is in nobody else's way.
    parts: HashMap<(PicId, SessionId), Parts>,
    /// When I last asked for a picture.
    wanted: HashMap<PicId, Instant>,
    /// What's changed, and what takes long (pictures, all of a board), after it.
    out: VecDeque<Say>,
    bulk: VecDeque<Say>,
    /// What the server lets through still, and since when.
    room: f32,
    counted: Option<Instant>,
    /// When I was last told that one's full.
    full: Option<Instant>,
    going: bool,
}

/// The call they're in: its server and channel, and me in it.
type Call = (String, ChannelId, SessionId);

/// How many times somebody's been told of my board, and when first and last.
struct Told {
    times: u8,
    first: Instant,
    last: Instant,
}

pub struct Boards {
    now: Mutex<Now>,
    bell: Notify,
    next: AtomicU32,
}

impl Default for Boards {
    fn default() -> Boards {
        // (From somewhere of its own: back in a call, or another of my PCs in it, no number comes twice.)
        let from = (pyr_proto::now_ms() as u64).wrapping_mul(0x9e37_79b9) as u32 & 0x7fff_ffff;
        Boards { now: Default::default(), bell: Notify::new(), next: AtomicU32::new(from) }
    }
}

impl Now {
    /// What's to be said of a board. Of a thing that's said again before it went, only how it is now.
    fn say(&mut self, to: Option<SessionId>, board: SessionId, ops: Vec<Op>) {
        for op in ops {
            match &op {
                Op::Put(i) => self.out.retain(|s| s.board != board || s.to != to || !matches!(&s.op, Op::Put(Item { id, .. }) | Op::More { id, .. } | Op::Place { id, .. } if *id == i.id)),
                Op::Place { id: i, .. } => self.out.retain(|s| s.board != board || s.to != to || !matches!(&s.op, Op::Place { id, .. } if id == i)),
                _ => {}
            }
            // (More of a line that hasn't gone yet goes with what's before it.)
            if let (Op::More { id, points, .. }, Some(Say { to: t, board: b, op: Op::More { id: last, points: p, .. }, .. })) = (&op, self.out.back_mut()) {
                if (*t, *b, *last) == (to, board, *id) && p.len() + points.len() <= MAX_POINTS {
                    p.extend(points);
                    continue;
                }
            }
            self.out.push_back(Say { to, board, whole: false, op });
        }
    }

    /// A picture for `to`, a part at a time.
    fn send_pic(&mut self, to: Option<SessionId>, board: SessionId, id: PicId) {
        let Some(bytes) = self.pics.get(&id).cloned() else { return };
        if self.bulk.iter().any(|s| s.to == to && matches!(&s.op, Op::Pic { id: i, .. } if *i == id)) {
            return;
        }
        let len = bytes.len() as u32;
        self.bulk.extend(bytes.chunks(PIC_PART).enumerate().map(|(n, b)| Say { to, board, whole: false, op: Op::Pic { id, len, at: (n * PIC_PART) as u32, bytes: b.to_vec() } }));
    }

    /// All of my board, for `to`.
    fn send_all(&mut self, me: SessionId, to: SessionId) {
        // (Asked again with the last of it on its way still: that goes on. Begun again each time, a full board would never
        // get there.)
        if self.bulk.iter().any(|s| s.whole && s.to == Some(to)) {
            return;
        }
        let Some(b) = self.boards.get(&me) else { return };
        let mut ops = vec![b.state(false)];
        ops.extend(b.items.iter().flat_map(|k| said(k.item.clone())));
        ops.push(Op::Whole { clock: b.clock });
        // (Before any pictures.)
        for op in ops.into_iter().rev() {
            self.bulk.push_front(Say { to: Some(to), board: me, whole: true, op });
        }
    }

    /// The next notes that may go: as much as the server lets through now.
    fn next(&mut self, now: Instant) -> Vec<(Option<SessionId>, wire::Note)> {
        let since = self.counted.replace(now).map_or(BURST, |t| now.saturating_duration_since(t).as_secs_f32() * RATE);
        self.room = (self.room + since).min(BURST);
        let mut out = Vec::new();
        for q in [&mut self.out, &mut self.bulk] {
            while self.room >= 6.0 {
                let Some(first) = q.front() else { break };
                let (to, board, whole) = (first.to, first.board, first.whole);
                let (mut ops, mut weight) = (Vec::new(), 0);
                while let Some(s) = q.front().filter(|s| (s.to, s.board, s.whole) == (to, board, whole)) {
                    let w = s.op.weight();
                    if !ops.is_empty() && weight + w > wire::Note::SPACE {
                        break;
                    }
                    weight += w;
                    ops.push(q.pop_front().expect("it's there").op);
                }
                self.room -= 1.0 + (weight as f32 * 1.34 + 60.0) / 1024.0;
                out.push((to, wire::Note { board, whole, ops }));
            }
        }
        out
    }

    /// A part of a picture that came from `from`. Whether it's whole now.
    fn pic_part(&mut self, from: SessionId, id: PicId, len: usize, at: usize, bytes: &[u8], now: Instant) -> bool {
        // (Only what's on a board, from whose board that is or whoever put it there, and only as big as a Pyr sends them.)
        let on = self.boards.iter().any(|(owner, b)| b.items.iter().any(|k| matches!(&k.item.body, Body::Picture { pic, .. } if *pic == id) && (from == *owner || from == k.item.id.who)));
        if !on || self.pics.contains_key(&id) || len == 0 || len > MAX_PIC || at % PIC_PART != 0 || at >= len || bytes.len() != PIC_PART.min(len - at) {
            return false;
        }
        let new = || Parts { len, all: vec![None; len.div_ceil(PIC_PART)], at: now };
        let p = self.parts.entry((id, from)).or_insert_with(new);
        if p.len != len {
            *p = new();
        }
        p.all[at / PIC_PART] = Some(bytes.to_vec());
        p.at = now;
        if !p.all.iter().all(|x| x.is_some()) {
            return false;
        }
        let whole: Vec<u8> = self.parts.remove(&(id, from)).into_iter().flat_map(|p| p.all).flatten().flatten().collect();
        if pic_id(&whole) != id {
            return false;
        }
        self.parts.retain(|(i, _), _| *i != id);
        self.pics.insert(id, Arc::new(whole));
        true
    }

    fn unseen(&self, now: Instant) -> Vec<SessionId> {
        let long = |t: &Told| t.times >= HELLOS && now.saturating_duration_since(t.first) > PATIENCE * HELLOS as u32;
        let mut all: Vec<SessionId> = self.told.iter().filter(|(s, t)| long(t) && !self.known.contains(s)).map(|x| *x.0).collect();
        all.sort();
        all
    }

    /// Pictures on nobody's board, nor in what I can still take back, let go.
    fn tidy(&mut self) {
        if self.pics.len() <= MAX_PICS && self.parts.len() <= MAX_PICS {
            return;
        }
        let is = |i: &Item| if let Body::Picture { pic, .. } = &i.body { Some(*pic) } else { None };
        let kept: HashSet<PicId> = self
            .boards
            .values()
            .flat_map(|b| {
                let steps = b.steps.iter().chain(&b.undone).flatten().filter_map(|(_, i)| i.as_ref());
                b.items.iter().map(|k| &k.item).chain(b.coming.iter().flat_map(|c| &c.all)).chain(steps).filter_map(is).collect::<Vec<_>>()
            })
            .collect();
        self.pics.retain(|id, _| kept.contains(id));
        self.parts.retain(|(id, _), _| kept.contains(id));
        self.wanted.retain(|id, _| kept.contains(id));
    }

    /// What `from` says of a board. Whether anything's changed to see.
    fn hear(&mut self, here: Here, from: SessionId, note: wire::Note, now: Instant) -> bool {
        let Here { call, others, hushed } = here;
        let Some(me) = call.as_ref().map(|c| c.2) else { return false };
        let owner = note.board;
        if !others.contains(&from) || (owner != me && !others.contains(&owner)) {
            return false;
        }
        if self.call != call {
            self.there(call, &others, now);
        }
        // (Now there's a whiteboard to be offered on them.)
        let mut seen = self.known.insert(from);
        let quiet = hushed.contains(&from);
        let (mut sent, mut told) = (false, false);
        for op in note.ops {
            match op {
                Op::Pic { id, len, at, bytes } => seen |= self.pic_part(from, id, len as usize, at as usize, &bytes, now),
                Op::WantPic(id) => self.send_pic(Some(from), owner, id),
                // (Once a note: a full board's a lot to go through.)
                Op::Want => {
                    if owner == me && !std::mem::replace(&mut sent, true) {
                        self.send_all(me, from);
                    }
                }
                Op::State { sum, count, open, paper, ask, .. } => {
                    if from != owner {
                        continue;
                    }
                    // They haven't heard of mine.
                    if ask && !std::mem::replace(&mut told, true) {
                        let op = self.boards.entry(me).or_default().state(false);
                        self.out.push_back(Say { to: Some(from), board: me, whole: false, op });
                    }
                    let b = self.boards.entry(owner).or_default();
                    // (Muted, they change nothing of it; but whoever has only just come gets it as it is.)
                    if quiet && b.heard {
                        continue;
                    }
                    seen |= (b.locked, b.paper) != (!open, paper);
                    (b.locked, b.paper) = (!open, paper);
                    if note.whole {
                        // All of it comes after this.
                        (b.coming, b.asked) = (Some(Coming { all: Vec::new(), since: now, later: Vec::new() }), Some(now));
                        continue;
                    }
                    // (While it's drawn on, one of us is a moment behind the other.)
                    let same = (b.sum(), b.items.len()) == (sum, count as usize);
                    b.heard |= same;
                    b.odd = !same && (b.items.is_empty() || b.still(now));
                    if b.odd && b.asked.is_none_or(|t| now.saturating_duration_since(t) > PATIENCE) {
                        b.asked = Some(now);
                        self.out.push_back(Say { to: Some(owner), board: owner, whole: false, op: Op::Want });
                    }
                }
                // (A moderator has muted them. All of a board that hasn't been here comes all the same.)
                _ if quiet && !(note.whole && self.boards.get(&owner).is_some_and(|b| b.coming.is_some() && !b.heard)) => {}
                op if note.whole => {
                    let Some(b) = self.boards.get_mut(&owner).filter(|b| from == owner && b.coming.is_some()) else { continue };
                    // (As long as it comes I don't ask again.)
                    b.asked = Some(now);
                    match op {
                        Op::Whole { clock } => {
                            b.settle(clock, owner, now);
                            seen = true;
                        }
                        op => b.coming.as_mut().expect("it's coming").part(op),
                    }
                }
                op => {
                    let b = self.boards.entry(owner).or_default();
                    // (Only its owner, on a locked one.)
                    if from != owner && b.locked {
                        continue;
                    }
                    if b.apply(op, from, owner, now) {
                        b.used = true;
                        seen = true;
                    }
                }
            }
        }
        seen
    }

    /// Something done to `owner`'s board, by me: or why it can't be (none: they've left).
    fn act(&mut self, here: Here, owner: SessionId, all: Vec<Do>, now: Instant) -> Result<(), Option<&'static str>> {
        let Here { call, others, hushed } = here;
        let me = call.as_ref().map(|c| c.2).filter(|me| owner == *me || others.contains(&owner)).ok_or(None)?;
        if hushed.contains(&me) {
            return Err(Some(HUSHED));
        }
        if self.call != call {
            self.there(call, &others, now);
        }
        let mut full = false;
        for d in all {
            let b = self.boards.entry(owner).or_default();
            if owner != me && b.locked {
                break;
            }
            b.used = true;
            let room = match &d {
                Do::Picture { bytes, .. } if bytes.len() > MAX_PIC => continue,
                Do::Put { id, body, .. } => b.room_for(*id, body),
                Do::Picture { id, aspect, .. } => b.room_for(*id, &Body::Picture { pic: PicId::default(), wide: 0.0, aspect: *aspect }),
                Do::More { points, .. } => b.points() + points.len() <= MAX_ALL_POINTS,
                _ => true,
            };
            if !room {
                full = true;
                continue;
            }
            let pic = if let Do::Picture { bytes, .. } = &d { Some(bytes.clone()) } else { None };
            let ops = b.act(d, me, owner == me, now);
            b.meanwhile(me, &ops);
            self.say(None, owner, ops);
            if let Some(bytes) = pic {
                let id = pic_id(&bytes);
                self.pics.insert(id, bytes);
                self.send_pic(None, owner, id);
            }
        }
        // (Not at every bit of a line that's still being drawn.)
        if full && self.full.is_none_or(|t| now.saturating_duration_since(t) > PATIENCE) {
            self.full = Some(now);
            return Err(Some(FULL));
        }
        Ok(())
    }

    /// The call, and who else is in it, as they are now.
    fn there(&mut self, call: Option<Call>, others: &[SessionId], now: Instant) {
        // (In no call: kept, for when it comes back. Leaving it cleared them: [`clear`].)
        let Some(call) = call else {
            (self.out, self.bulk) = Default::default();
            return;
        };
        if self.call.as_ref() != Some(&call) {
            // The same call, joined again after the connection was lost: my board's still mine.
            let mine = self.call.take().filter(|c| (&c.0, c.1) == (&call.0, call.1)).and_then(|c| self.boards.remove(&c.2));
            (self.boards, self.out, self.bulk, self.parts, self.wanted, self.known, self.told) = Default::default();
            if let Some(mut b) = mine {
                b.said = None;
                self.boards.insert(call.2, b);
            } else {
                self.pics.clear();
            }
            self.call = Some(call.clone());
        }
        let me = call.2;
        self.boards.retain(|s, _| *s == me || others.contains(s));
        self.out.retain(|s| s.to.is_none_or(|t| others.contains(&t)));
        self.bulk.retain(|s| s.to.is_none_or(|t| others.contains(&t)));
        if others.is_empty() {
            (self.out, self.bulk) = Default::default();
        }
        self.known.retain(|s| others.contains(s));
        self.told.retain(|s, _| others.contains(s));
        // What's on mine: for whoever has come, a few times more for those whose Pyr has said nothing yet, and for everyone now
        // and then once it's had something on it. (Always there, or nobody would know of an empty one.)
        let quiet = |t: Instant, long: Duration| now.saturating_duration_since(t) > long;
        let mine = self.boards.entry(me).or_default();
        if !others.is_empty() {
            let late = mine.used && mine.said.is_none_or(|t| quiet(t, SAY) && (mine.still(now) || quiet(t, SAY * 4)));
            // (Whether there's a word of theirs still to be waited for.)
            let waits = |o: &SessionId| !self.known.contains(o) && self.told.get(o).is_none_or(|t| t.times < HELLOS);
            let new: Vec<SessionId> = others.iter().copied().filter(|o| self.told.get(o).is_none_or(|t| waits(o) && quiet(t.last, PATIENCE))).collect();
            let to = if late || new.len() > 1 { others } else { &new[..] };
            if !to.is_empty() {
                let op = mine.state(to.iter().any(waits));
                if to.len() == others.len() {
                    mine.said = Some(now);
                }
                for o in to {
                    let t = self.told.entry(*o).or_insert(Told { times: 0, first: now, last: now });
                    (t.times, t.last) = (t.times.saturating_add(1), now);
                }
                self.out.push_back(Say { to: (to.len() < others.len()).then(|| to[0]), board: me, whole: false, op });
            }
        }
        // Boards that aren't what their owners have, and pictures that haven't come.
        for (s, b) in self.boards.iter_mut().filter(|(s, b)| **s != me && b.odd) {
            if b.asked.is_none_or(|t| now.saturating_duration_since(t) > PATIENCE) {
                b.asked = Some(now);
                self.out.push_back(Say { to: Some(*s), board: *s, whole: false, op: Op::Want });
            }
        }
        let mut ask = Vec::new();
        for (s, b) in &self.boards {
            for k in &b.items {
                let Body::Picture { pic, .. } = &k.item.body else { continue };
                let quiet = |t: Instant| now.saturating_duration_since(t) > PATIENCE;
                // (Whose board it is has it; on mine, whoever put it there. Whichever of the two it's coming from.)
                let who = if *s == me { k.item.id.who } else { *s };
                let comes = [who, k.item.id.who].iter().any(|w| self.parts.get(&(*pic, *w)).is_some_and(|p| !quiet(p.at)));
                if self.pics.contains_key(pic) || comes || !quiet(k.touched) || self.wanted.get(pic).is_some_and(|t| !quiet(*t)) {
                    continue;
                }
                if others.contains(&who) {
                    ask.push((who, *s, *pic));
                }
            }
        }
        for (who, board, pic) in ask {
            self.wanted.insert(pic, now);
            self.out.push_back(Say { to: Some(who), board, whole: false, op: Op::WantPic(pic) });
        }
        self.tidy();
    }
}

/// The call I'm in, as whiteboards have it (none on a server that wouldn't pass on what's said of them).
#[derive(Default)]
struct Here {
    call: Option<Call>,
    /// Everyone else in it whose Pyr I listen to.
    others: Vec<SessionId>,
    /// Whom a moderator has muted there, me too.
    hushed: Vec<SessionId>,
}

fn there(shared: &Shared) -> Here {
    let st = shared.state.read_recursive();
    let Some(c) = st.call.as_ref() else { return Here::default() };
    let Some(s) = st.server(&c.server_key).filter(|s| s.has(PLAY_FEATURE)) else { return Here::default() };
    let here = || s.voice.values().filter(|v| v.channel_id == c.channel_id);
    Here {
        call: Some((c.server_key.clone(), c.channel_id, c.session)),
        others: here().filter(|v| v.session != c.session && !st.blocked.contains(&v.user_id)).map(|v| v.session).collect(),
        hushed: here().filter(|v| hushed(v)).map(|v| v.session).collect(),
    }
}

/// Whether a moderator has muted them there, so that they can't draw either. (Everyone's muted in the AFK channel: nobody's doing.)
pub fn hushed(v: &VoiceParticipant) -> bool {
    v.server_deaf || (v.server_mute && !v.afk)
}

/// I've come into a call: the others are told that my Pyr has whiteboards, and so are those who come later.
pub(crate) fn came(shared: &Arc<Shared>) {
    if there(shared).call.is_some() {
        go(shared);
    }
}

/// The task that says what's to be said, for as long as I'm in the call.
fn go(shared: &Arc<Shared>) {
    if std::mem::replace(&mut shared.boards.now.lock().going, true) {
        shared.boards.bell.notify_one();
        return;
    }
    let shared = shared.clone();
    shared.rt.clone().spawn(async move {
        let mut looked: Option<Instant> = None;
        loop {
            if looked.is_none_or(|t| t.elapsed() >= LOOK) {
                looked = Some(Instant::now());
                let here = there(&shared);
                let mut n = shared.boards.now.lock();
                let had = n.boards.len();
                n.there(here.call, &here.others, Instant::now());
                let fewer = n.boards.len() != had;
                if n.boards.is_empty() {
                    (n.going, n.pics, n.parts) = Default::default();
                    drop(n);
                    (shared.repaint)();
                    return;
                }
                drop(n);
                if fewer {
                    (shared.repaint)();
                }
            }
            speak(&shared);
            let busy = {
                let n = shared.boards.now.lock();
                !n.out.is_empty() || !n.bulk.is_empty()
            };
            // (While someone draws, what's said goes together a moment later, not each bit of it at once.)
            if busy {
                tokio::time::sleep(TICK).await;
            } else {
                let _ = tokio::time::timeout(LOOK, shared.boards.bell.notified()).await;
                tokio::time::sleep(Duration::from_millis(15)).await;
            }
        }
    });
}

fn speak(shared: &Shared) {
    let call = shared.call.lock();
    let Some(c) = call.as_ref() else { return };
    let notes = shared.boards.now.lock().next(Instant::now());
    let mut waits = Vec::new();
    for (to, note) in notes {
        let said = play::Note { word: Word::Said, to: to.unwrap_or(0), since: 0, app: wire::APP.into(), data: note.encode() };
        if !waits.is_empty() || !c.send_play(to.into_iter().collect(), &said) {
            waits.push((to, note));
        }
    }
    // (No key for the call yet: what there is to say waits for it.)
    if !waits.is_empty() {
        let mut n = shared.boards.now.lock();
        for (to, note) in waits.into_iter().rev() {
            for op in note.ops.into_iter().rev() {
                n.out.push_front(Say { to, board: note.board, whole: note.whole, op });
            }
        }
    }
}

/// Something of a whiteboard's came from `from`, who's in my call and whom I haven't blocked (`play` saw to that).
pub(crate) fn on_said(shared: &Arc<Shared>, from: SessionId, data: &str) {
    let Some(note) = wire::Note::decode(data) else { return };
    let here = there(shared);
    let seen = shared.boards.now.lock().hear(here, from, note, Instant::now());
    go(shared);
    if seen {
        (shared.repaint)();
    }
}

/// I've left the call (or was taken out of it): my board's gone, and so are the others' from here.
pub(crate) fn clear(shared: &Shared) {
    let mut n = shared.boards.now.lock();
    let going = n.going;
    *n = Now { going, ..Default::default() };
}

/// A number for something new I put on a board.
pub fn new_id(shared: &Shared, me: SessionId) -> Id {
    Id { who: me, n: shared.boards.next.fetch_add(1, Ordering::Relaxed) }
}

/// Something done to `owner`'s board, by me.
pub fn act(shared: &Arc<Shared>, owner: SessionId, all: Vec<Do>) {
    let here = there(shared);
    let done = shared.boards.now.lock().act(here, owner, all, Instant::now());
    match done {
        Err(None) => return,
        // (No bug of Pyr's: shown, and not sent in as one.)
        Err(Some(why)) => shared.state.write().refused(why),
        Ok(()) => {}
    }
    go(shared);
    (shared.repaint)();
}

/// Whether `who`'s Pyr has whiteboards: it's said something of one.
pub fn known(shared: &Shared, who: SessionId) -> bool {
    shared.boards.now.lock().known.contains(&who)
}

/// Who in the call can see none: they've been told of mine for a while, and their Pyr has said nothing.
pub fn unseen(shared: &Shared) -> Vec<SessionId> {
    shared.boards.now.lock().unseen(Instant::now())
}

/// `owner`'s board, to look at (none: nothing's been put on it).
pub fn look<R>(shared: &Shared, owner: SessionId, f: impl FnOnce(&Board) -> R) -> Option<R> {
    shared.boards.now.lock().boards.get(&owner).map(f)
}

/// A picture that's on a board: its bytes, or how much of it has come.
pub fn picture(shared: &Shared, id: PicId) -> Result<Arc<Vec<u8>>, f32> {
    let n = shared.boards.now.lock();
    let come = |p: &Parts| p.all.iter().flatten().count() as f32 / p.all.len().max(1) as f32;
    n.pics.get(&id).cloned().ok_or_else(|| n.parts.iter().filter(|(k, _)| k.0 == id).map(|(_, p)| come(p)).fold(0.0, f32::max))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: SessionId = 1;
    const YOU: SessionId = 2;

    fn line(n: usize) -> Body {
        Body::Line { rgb: [1, 2, 3], size: 100, points: vec![(32768.0 / 65535.0, 0.0); n] }
    }
    fn put(who: SessionId, n: u32, body: Body) -> Do {
        Do::Put { id: Id { who, n }, at: (0.0, 0.0), k: 1.0, body }
    }
    fn ids(b: &Board) -> Vec<u32> {
        b.items().iter().map(|k| k.item.id.n).collect()
    }
    /// What `from` does on their own copy of `ME`'s board, and what comes of it on the others'.
    fn does(from: SessionId, at: &mut Board, others: &mut [&mut Board], d: Do) {
        let now = Instant::now();
        for op in at.act(d, from, from == ME, now) {
            others.iter_mut().for_each(|o| {
                o.apply(op.clone(), from, ME, now);
            });
        }
    }

    #[test]
    fn two_who_draw_have_the_same_board() {
        let (mut a, mut b) = (Board::default(), Board::default());
        does(ME, &mut a, &mut [&mut b], put(ME, 1, line(2)));
        does(ME, &mut a, &mut [&mut b], Do::More { id: Id { who: ME, n: 1 }, points: vec![(0.1, 0.1); 1500] });
        does(YOU, &mut b, &mut [&mut a], put(YOU, 2, line(1700)));
        assert_eq!((a.sum(), a.items().iter().map(|k| k.item.points()).collect::<Vec<_>>()), (b.sum(), vec![1502, 1700]));
        // Both move the same thing at once: it ends in one place for both.
        let now = Instant::now();
        let id = Id { who: ME, n: 1 };
        let (x, y) = (a.act(Do::Place(vec![(id, (0.1, 0.0), 1.0)]), ME, true, now), b.act(Do::Place(vec![(id, (0.0, 0.2), 2.0)]), YOU, false, now));
        x.into_iter().for_each(|o| { b.apply(o, ME, ME, now); });
        y.into_iter().for_each(|o| { a.apply(o, YOU, ME, now); });
        assert_eq!(a.sum(), b.sum());
        assert_eq!(a.get(id).unwrap().item, b.get(id).unwrap().item);
        // Brought to the front, it's over the other for both.
        does(YOU, &mut b, &mut [&mut a], Do::Front(vec![id]));
        assert_eq!((ids(&a), ids(&b)), (vec![2, 1], vec![2, 1]));
        // Taken off by one while the other moves it: gone for both, and it doesn't come back.
        let (x, y) = (a.act(Do::Place(vec![(id, (0.3, 0.0), 1.0)]), ME, true, now), b.act(Do::Remove(vec![id]), YOU, false, now));
        x.into_iter().for_each(|o| { b.apply(o, ME, ME, now); });
        y.into_iter().for_each(|o| { a.apply(o, YOU, ME, now); });
        assert_eq!((ids(&a), ids(&b)), (vec![2], vec![2]));
    }

    #[test]
    fn what_i_did_is_taken_back_and_done_again() {
        let (mut a, mut b) = (Board::default(), Board::default());
        for n in 1..=3 {
            does(ME, &mut a, &mut [&mut b], Do::Step);
            does(ME, &mut a, &mut [&mut b], put(ME, n, line(3)));
        }
        let id = Id { who: ME, n: 2 };
        does(ME, &mut a, &mut [&mut b], Do::Step);
        for x in 1..=5 {
            does(ME, &mut a, &mut [&mut b], Do::Place(vec![(id, (x as f32 / 10.0, 0.0), 1.0)]));
        }
        does(ME, &mut a, &mut [&mut b], Do::Clear);
        assert!(a.items().is_empty() && b.items().is_empty());
        does(ME, &mut a, &mut [&mut b], Do::Undo);
        assert_eq!((ids(&a), ids(&b), a.get(id).unwrap().item.at), (vec![1, 2, 3], vec![1, 2, 3], (0.5, 0.0)));
        // (All of a drag at once.)
        does(ME, &mut a, &mut [&mut b], Do::Undo);
        assert_eq!(b.get(id).unwrap().item.at, (0.0, 0.0));
        does(ME, &mut a, &mut [&mut b], Do::Undo);
        assert_eq!((ids(&a), ids(&b)), (vec![1, 2], vec![1, 2]));
        does(ME, &mut a, &mut [&mut b], Do::Redo);
        does(ME, &mut a, &mut [&mut b], Do::Redo);
        assert_eq!((ids(&b), b.get(id).unwrap().item.at, a.sum()), (vec![1, 2, 3], (0.5, 0.0), b.sum()));
        // Let go of in the middle: nothing to do again.
        does(ME, &mut a, &mut [&mut b], Do::Step);
        does(ME, &mut a, &mut [&mut b], put(ME, 9, line(1)));
        does(ME, &mut a, &mut [&mut b], Do::Drop);
        assert!(!a.can_redo() && ids(&b) == [1, 2, 3] && a.can_undo());
    }

    #[test]
    fn nobody_does_what_isnt_theirs_to() {
        let mut a = Board::default();
        let now = Instant::now();
        a.act(put(ME, 1, line(2)), ME, true, now);
        a.act(put(YOU, 2, line(2)), YOU, false, now);
        // In somebody else's name.
        let item = |who, by| Item { id: Id { who, n: 70 }, stamp: Stamp { ver: 50, by }, z: 0, at: (0.0, 0.0), k: 1.0, body: line(1) };
        assert!(!a.apply(Op::Put(item(ME, YOU)), YOU, ME, now) && !a.apply(Op::Put(item(YOU, ME)), YOU, ME, now));
        assert!(!a.apply(Op::Gone { id: Id { who: ME, n: 1 }, stamp: Stamp { ver: 99, by: ME } }, YOU, ME, now));
        // On another's board, Clear is for my own things.
        let mut b = Board::default();
        b.act(put(ME, 1, line(2)), ME, true, now);
        b.act(put(YOU, 2, line(2)), YOU, false, now);
        b.act(Do::Clear, YOU, false, now);
        assert_eq!(ids(&b), [1]);
        b.act(Do::Open(false), YOU, false, now);
        assert!(b.open());
        // It fills up, and no further.
        for n in 100..100 + MAX_ITEMS as u32 + 50 {
            b.act(put(ME, n, line(1)), ME, true, now);
        }
        assert_eq!(b.items().len(), MAX_ITEMS);
        let id = Id { who: ME, n: 100 };
        b.act(Do::More { id, points: vec![(0.0, 0.0); MAX_LINE] }, ME, true, now);
        assert_eq!(b.get(id).unwrap().item.points(), 1, "no line's longer than that");
    }

    /// A changed Pyr's: a line there is made longer than all of them together may be, more pictures than there may be, the
    /// count of changes at its end, and things rubbed out that never were. None of it does any harm.
    #[test]
    fn nobody_can_spoil_a_board() {
        let now = Instant::now();
        let mut b = Board::default();
        let mut ver = 0;
        let mut item = |n, body| {
            ver += 1;
            Op::Put(Item { id: Id { who: YOU, n }, stamp: Stamp { ver, by: YOU }, z: 0, at: (0.0, 0.0), k: 1.0, body })
        };
        for n in 0..MAX_ITEMS as u32 {
            b.apply(item(n, line(1)), YOU, ME, now);
        }
        // (Each in the place of a dot that was there.)
        for n in 0..MAX_ITEMS as u32 {
            b.apply(item(n, line(if n % 2 == 0 { MAX_LINE } else { MAX_LINE + 1 })), YOU, ME, now);
        }
        assert!(b.items().len() == MAX_ITEMS && b.points() <= MAX_ALL_POINTS && b.items().iter().all(|k| k.item.points() <= MAX_LINE), "{}", b.points());
        for n in 0..MAX_ITEMS as u32 {
            b.apply(item(n, Body::Picture { pic: [n as u8; 8], wide: 1.0, aspect: 1.0 }), YOU, ME, now);
        }
        assert_eq!(b.items().iter().filter(|k| matches!(k.item.body, Body::Picture { .. })).count(), MAX_PICS);
        // The end of the count, all at once: not from them. (Its owner may bring it as far as they like: it's theirs.)
        let (clock, end) = (b.clock, Stamp { ver: u64::MAX, by: YOU });
        let id = Id { who: YOU, n: 1 };
        assert!(!b.apply(Op::Gone { id, stamp: end }, YOU, ME, now) && !b.apply(Op::Place { id, stamp: end, z: 0, at: (0.0, 0.0), k: 1.0 }, YOU, ME, now));
        assert!(b.clock == clock && b.get(id).is_some());
        assert!(!b.act(Do::Remove(vec![id]), ME, true, now).is_empty() && b.get(id).is_none(), "it can still be cleaned");
        // Rubbed out by the thousand, nothing of which there was.
        for n in 0..100_000 {
            b.apply(Op::Gone { id: Id { who: YOU, n: 1000 + n }, stamp: Stamp { ver: clock + 5, by: YOU } }, YOU, ME, now);
        }
        assert!(b.gone.len() <= MAX_ITEMS * 4 && now.elapsed() < Duration::from_secs(20), "{} in {:?}", b.gone.len(), now.elapsed());
    }

    /// What there's room for, the thing it takes the place of taken out: on a full board one's still changed.
    #[test]
    fn a_full_board_can_still_be_changed() {
        let now = Instant::now();
        let mut n = Now::default();
        let here = || Here { call: Some(("k".into(), 5, ME)), others: vec![YOU], hushed: Vec::new() };
        let mut all: Vec<Do> = (0..30).map(|i| put(ME, i, line(MAX_LINE))).collect();
        assert_eq!(n.act(here(), ME, all.clone(), now), Ok(()));
        assert_eq!(n.boards[&ME].points(), MAX_ALL_POINTS);
        // No room for more: said once, not at every bit of a line.
        let more = |id| vec![Do::More { id: Id { who: ME, n: id }, points: vec![(0.0, 0.0)] }];
        assert_eq!(n.act(here(), ME, vec![put(ME, 90, line(1))], now), Err(Some(FULL)));
        assert_eq!((n.act(here(), ME, more(3), now), n.act(here(), ME, more(3), now)), (Ok(()), Ok(())));
        assert_eq!(n.act(here(), ME, more(3), now + PATIENCE * 2), Err(Some(FULL)));
        // Another colour for one that's there.
        let Do::Put { body: Body::Line { rgb, .. }, .. } = &mut all[7] else { panic!() };
        *rgb = [9, 9, 9];
        assert_eq!(n.act(here(), ME, vec![all[7].clone()], now), Ok(()));
        assert!(matches!(&n.boards[&ME].get(Id { who: ME, n: 7 }).unwrap().item.body, Body::Line { rgb: [9, 9, 9], points, .. } if points.len() == MAX_LINE));
    }

    /// Who's just come, or missed something, gets what the owner has.
    #[test]
    fn all_of_a_board_puts_another_right() {
        let long = Instant::now().checked_sub(Duration::from_secs(60)).unwrap();
        let mut n = Now::default();
        let mut a = Board { used: true, ..Default::default() };
        for i in 1..=4 {
            a.act(put(ME, i, line(if i == 2 { 1400 } else { 3 })), ME, true, long);
        }
        let (sum, clock) = (a.sum(), a.clock);
        n.boards.insert(ME, a);
        n.send_all(ME, YOU);
        n.send_all(ME, YOU);
        // (One of them gone there already long ago, one it never heard the end of, one more that it made up.)
        let mut b = Board::default();
        b.act(put(ME, 1, line(3)), ME, true, long);
        b.act(Do::Remove(vec![Id { who: ME, n: 1 }]), ME, true, long);
        b.act(put(ME, 2, line(8)), ME, true, long);
        b.act(put(YOU, 77, line(8)), YOU, false, long);
        assert_ne!(b.sum(), sum);
        let mut coming = None;
        let mut t = Instant::now();
        let mut notes = 0;
        while !n.bulk.is_empty() {
            for (to, note) in n.next(t) {
                assert!(to == Some(YOU) && note.whole && wire::Note::decode(&note.encode()).unwrap() == note);
                notes += 1;
                for op in note.ops {
                    match op {
                        Op::State { sum: s, ask: false, .. } => {
                            assert!(s == sum && coming.is_none());
                            coming = Some(Coming { all: Vec::new(), since: t, later: Vec::new() });
                        }
                        Op::Whole { clock: c } => assert_eq!(c, clock),
                        o => coming.as_mut().unwrap().part(o),
                    }
                }
            }
            t += TICK;
        }
        assert!(notes <= 4, "small things go together: {notes}");
        b.coming = coming;
        b.settle(clock, ME, Instant::now());
        assert_eq!((b.sum(), ids(&b)), (sum, vec![1, 2, 3, 4]));
    }

    /// Two in a call, `ME` and `YOU`, and what's said between them (`lost`: which of the first notes never come, a bit for
    /// each).
    struct Pair {
        a: Now,
        b: Now,
        said: usize,
        lost: u64,
        hushed: Vec<SessionId>,
    }

    impl Pair {
        fn new(lost: u64) -> Pair {
            Pair { a: Now::default(), b: Now::default(), said: 0, lost, hushed: Vec::new() }
        }
        fn here(&self, me: SessionId) -> Here {
            Here { call: Some(("k".to_string(), 5, me)), others: vec![if me == ME { YOU } else { ME }], hushed: self.hushed.clone() }
        }
        fn act(&mut self, me: SessionId, on: SessionId, d: Do, now: Instant) -> Result<(), Option<&'static str>> {
            let here = self.here(me);
            if me == ME { self.a.act(here, on, vec![d], now) } else { self.b.act(here, on, vec![d], now) }
        }
        /// So much time goes by.
        fn go(&mut self, now: &mut Instant, long: Duration) {
            let end = *now + long;
            let mut look = *now;
            while *now < end {
                if *now >= look {
                    look += LOOK;
                    self.a.there(Some(("k".into(), 5, ME)), &[YOU], *now);
                    self.b.there(Some(("k".into(), 5, YOU)), &[ME], *now);
                }
                let (to_b, to_a) = (self.a.next(*now), self.b.next(*now));
                for (from, notes) in [(ME, to_b), (YOU, to_a)] {
                    for (_, note) in notes {
                        self.said += 1;
                        if self.said <= 64 && self.lost >> (self.said - 1) & 1 == 1 {
                            continue;
                        }
                        let note = wire::Note::decode(&note.encode()).unwrap();
                        let here = self.here(if from == ME { YOU } else { ME });
                        if from == ME { self.b.hear(here, ME, note, *now) } else { self.a.hear(here, YOU, note, *now) };
                    }
                }
                *now += TICK;
            }
        }
    }

    /// The fullest board there is gets to whoever comes, though its owner and they go on drawing on it all the while: at
    /// the first time of asking.
    #[test]
    fn a_full_board_gets_there() {
        let mut p = Pair::new(0);
        let mut now = Instant::now();
        // (Drawn while they were alone.)
        p.a.there(Some(("k".into(), 5, ME)), &[], now);
        let b = p.a.boards.get_mut(&ME).unwrap();
        for i in 0..29 {
            b.act(put(ME, i, line(MAX_LINE)), ME, true, now);
        }
        b.used = true;
        p.go(&mut now, TICK * 3);
        assert!(p.b.boards[&ME].coming.is_some(), "it's on its way");
        let mut longest = 0;
        for n in 0..300u32 {
            // (A long line of the owner's, one of theirs, a thing of the big ones moved, and one rubbed out.)
            let (who, id) = if n % 2 == 0 { (ME, 500) } else { (YOU, 600) };
            let d = if n < 2 { put(who, id, line(1)) } else { Do::More { id: Id { who, n: id }, points: vec![(0.3, 0.3); 2] } };
            p.act(who, ME, d, now).unwrap();
            if n == 40 {
                p.act(ME, ME, Do::Place(vec![(Id { who: ME, n: 28 }, (0.2, 0.1), 2.0)]), now).unwrap();
                p.act(ME, ME, Do::Remove(vec![Id { who: ME, n: 27 }]), now).unwrap();
            }
            p.go(&mut now, TICK);
            longest = longest.max(p.b.boards[&ME].coming.as_ref().map_or(0, |c| c.all.len()));
        }
        let (a, b) = (&p.a.boards[&ME], &p.b.boards[&ME]);
        assert!(b.coming.is_none() && longest > 20, "twelve seconds are enough: {longest}");
        assert_eq!((a.items().len(), a.sum(), ids(a)), (30, b.sum(), ids(b)));
    }

    /// Everyone's told of everyone's, empty or not, so it's known whose Pyr has whiteboards: whichever of the first words
    /// are lost. And whoever never says one hasn't any; nobody goes on asking them.
    #[test]
    fn its_known_whose_pyr_has_them() {
        // (Any of the first five, and all of the first six.)
        for lost in (0..32).chain([63]) {
            let mut p = Pair::new(lost);
            let mut now = Instant::now();
            p.go(&mut now, PATIENCE * 5);
            assert!(p.a.known.contains(&YOU) && p.b.known.contains(&ME), "{lost:b}: {:?} {:?}", p.a.known, p.b.known);
            assert!(p.a.unseen(now).is_empty() && p.b.unseen(now).is_empty());
            let said = p.said;
            p.go(&mut now, PATIENCE * 5);
            assert_eq!(p.said, said, "and then there's quiet");
        }
        // An older Pyr: it's told a few times, and never again.
        let mut n = Now::default();
        let mut now = Instant::now();
        let mut told = 0;
        for i in 0..100 {
            n.there(Some(("k".into(), 5, ME)), &[YOU], now);
            told += n.next(now).len();
            now += LOOK;
            assert!(i > 20 || n.unseen(now).is_empty(), "{i}: it's too soon to say");
        }
        assert_eq!((told, n.unseen(now)), (HELLOS as usize, vec![YOU]));
        // (Now it's a new one: they've had their update.)
        n.hear(Here { call: Some(("k".into(), 5, ME)), others: vec![YOU], hushed: Vec::new() }, YOU, wire::Note { board: YOU, whole: false, ops: vec![Board::default().state(true)] }, now);
        assert!(n.unseen(now).is_empty() && n.known.contains(&YOU) && n.next(now).len() == 1, "and they're told of mine");
    }

    /// Whom a moderator has muted can't draw, on anybody's: not here, and what a Pyr says that lets them all the same is
    /// left by everyone else's.
    #[test]
    fn whoevers_muted_cant_draw() {
        let mut p = Pair::new(0);
        let mut now = Instant::now();
        p.act(YOU, ME, put(YOU, 1, line(2)), now).unwrap();
        p.act(YOU, YOU, put(YOU, 2, line(2)), now).unwrap();
        p.go(&mut now, Duration::from_secs(1));
        assert_eq!((ids(&p.a.boards[&ME]), ids(&p.a.boards[&YOU])), (vec![1], vec![2]));
        p.hushed = vec![YOU];
        for on in [ME, YOU] {
            assert_eq!(p.act(YOU, on, put(YOU, 3, line(2)), now), Err(Some(HUSHED)));
        }
        // (Their Pyr has been changed.)
        for on in [ME, YOU] {
            let here = Here { hushed: Vec::new(), ..p.here(YOU) };
            p.b.act(here, on, vec![put(YOU, 4, line(2)), Do::Remove(vec![Id { who: YOU, n: on }])], now).unwrap();
        }
        p.go(&mut now, SAY * 6);
        assert_eq!((ids(&p.a.boards[&ME]), ids(&p.a.boards[&YOU])), (vec![1], vec![2]));
        // Others still can, and on theirs too; and once they may again it's all the same for both.
        p.act(ME, YOU, put(ME, 5, line(2)), now).unwrap();
        p.hushed.clear();
        p.go(&mut now, SAY * 6);
        for on in [ME, YOU] {
            assert_eq!(p.a.boards[&on].sum(), p.b.boards[&on].sum(), "{on}");
        }
        assert_eq!(ids(&p.a.boards[&YOU]).len(), 2, "theirs, as they have it");
    }

    /// Whoever comes while somebody's muted sees that one's board as it was, locked if it is; and nothing of what a changed
    /// Pyr does to it after that.
    #[test]
    fn a_muted_ones_board_is_there_for_whoever_comes() {
        let mut p = Pair::new(0);
        let mut now = Instant::now();
        for n in 1..=3 {
            p.act(YOU, YOU, put(YOU, n, line(40)), now).unwrap();
        }
        p.act(YOU, YOU, Do::Open(false), now).unwrap();
        p.go(&mut now, SAY);
        p.hushed = vec![YOU];
        // (I leave, and come back with nothing.)
        p.a = Now::default();
        p.b.there(Some(("k".into(), 5, YOU)), &[], now);
        p.go(&mut now, SAY * 2);
        let theirs = &p.a.boards[&YOU];
        assert_eq!((ids(theirs), theirs.locked, theirs.sum()), (vec![1, 2, 3], true, p.b.boards[&YOU].sum()));
        // (Their Pyr has been changed: drawn on, unlocked, sent whole again.)
        let here = Here { hushed: Vec::new(), ..p.here(YOU) };
        p.b.act(here, YOU, vec![put(YOU, 4, line(2)), Do::Open(true)], now).unwrap();
        p.b.send_all(YOU, ME);
        p.go(&mut now, SAY * 6);
        let theirs = &p.a.boards[&YOU];
        assert_eq!((ids(theirs), theirs.locked), (vec![1, 2, 3], true));
        // An empty one's as it is from the first word of it.
        let mut p = Pair::new(0);
        p.hushed = vec![YOU];
        p.go(&mut now, SAY * 2);
        let here = Here { hushed: Vec::new(), ..p.here(YOU) };
        p.b.act(here, YOU, vec![put(YOU, 4, line(2)), Do::Open(false)], now).unwrap();
        p.go(&mut now, SAY * 6);
        assert!(p.a.boards.get(&YOU).is_none_or(|b| b.items.is_empty() && !b.locked));
        // And once they may again, it's theirs.
        p.hushed.clear();
        p.go(&mut now, SAY * 6);
        assert_eq!((ids(&p.a.boards[&YOU]), p.a.boards[&YOU].locked), (vec![4], true));
    }

    /// A picture comes in parts, in any order, once it's on a board; and what's sent stays under what the server lets
    /// through.
    #[test]
    fn a_picture_comes_a_part_at_a_time() {
        let bytes: Arc<Vec<u8>> = Arc::new((0..200_000u32).map(|i| mix(i as u64) as u8).collect());
        let id = pic_id(&bytes);
        let mut n = Now::default();
        n.pics.insert(id, bytes.clone());
        n.send_pic(None, ME, id);
        n.send_pic(None, ME, id);
        let start = Instant::now();
        let (mut t, mut parts, mut weight) = (start, Vec::new(), 0.0);
        while !n.bulk.is_empty() {
            for (_, note) in n.next(t) {
                weight += 1.0 + (note.encode().len() + 45) as f32 / 1024.0;
                parts.extend(note.ops);
            }
            assert!(weight <= 300.0 + 100.0 * t.duration_since(start).as_secs_f32(), "more than the server takes");
            t += TICK;
        }
        assert!(t.duration_since(start) < Duration::from_secs(5), "{:?}", t.duration_since(start));
        assert_eq!(parts.len(), bytes.len().div_ceil(PIC_PART));
        let mut m = Now::default();
        let part = |m: &mut Now, from: SessionId, op: &Op| if let Op::Pic { id, len, at, bytes } = op { m.pic_part(from, *id, *len as usize, *at as usize, bytes, start) } else { panic!() };
        assert!(!part(&mut m, ME, &parts[0]) && m.pics.is_empty() && m.parts.is_empty(), "on no board: not kept");
        let mut b = Board::default();
        b.act(put(ME, 1, Body::Picture { pic: id, wide: 0.5, aspect: 1.0 }), ME, true, start);
        m.boards.insert(ME, b);
        // (From somebody it isn't, on whose board there's the same: nonsense, and in nobody's way.)
        let mut theirs = Board::default();
        theirs.act(put(YOU, 1, Body::Picture { pic: id, wide: 0.5, aspect: 1.0 }), YOU, true, start);
        m.boards.insert(YOU, theirs);
        assert!(!m.pic_part(YOU, id, PIC_PART + 1, 0, &[7; PIC_PART], start) && !m.pic_part(9, id, PIC_PART + 1, 0, &[7; PIC_PART], start));
        assert_eq!(m.parts.keys().map(|k| k.1).collect::<Vec<_>>(), [YOU], "nobody else's is taken");
        let whole = parts.iter().rev().filter(|p| part(&mut m, ME, p)).count();
        assert_eq!((whole, &*m.pics[&id], m.parts.len()), (1, &*bytes, 0));
        // (A wrong length first, and then as it is: that's right too.)
        m.pics.clear();
        assert!(!m.pic_part(ME, id, PIC_PART + 1, 0, &[7; PIC_PART], start));
        assert_eq!(parts.iter().filter(|p| part(&mut m, ME, p)).count(), 1);
        // Not what it says it is.
        m.pics.clear();
        let Op::Pic { bytes: first, .. } = &mut parts[0] else { panic!() };
        first[0] ^= 1;
        assert_eq!(parts.iter().filter(|p| part(&mut m, ME, p)).count(), 0);
        assert!(m.pics.is_empty() && m.parts.is_empty());
    }

    /// A shape being pulled is told of as it is when it goes, not as it was at each step.
    #[test]
    fn whats_changed_again_before_it_went_goes_once() {
        let mut n = Now::default();
        let mut b = Board::default();
        let now = Instant::now();
        for x in 0..40 {
            let ops = b.act(put(ME, 1, line(x + 1)), ME, true, now);
            n.say(None, ME, ops);
        }
        let ops = b.act(Do::More { id: Id { who: ME, n: 1 }, points: vec![(0.0, 0.0)] }, ME, true, now);
        n.say(None, ME, ops.clone());
        let ops = b.act(Do::More { id: Id { who: ME, n: 1 }, points: vec![(0.0, 0.0)] }, ME, true, now);
        n.say(None, ME, ops);
        assert_eq!(n.out.len(), 2);
        let mut there = Board::default();
        for (_, note) in n.next(now) {
            note.ops.into_iter().for_each(|o| { there.apply(o, ME, ME, now); });
        }
        assert_eq!(there.sum(), b.sum());
    }

    /// The connection's lost and comes back: my board goes on. Another channel, or somebody who's left: gone.
    #[test]
    fn a_board_goes_with_whose_it_is() {
        let now = Instant::now();
        let mut n = Now::default();
        let at = |c, me| Some(("k".to_string(), c, me));
        n.there(at(5, ME), &[YOU], now);
        for who in [ME, YOU] {
            let mut b = Board { used: true, ..Default::default() };
            b.act(put(who, who, line(1)), who, true, now);
            n.boards.insert(who, b);
        }
        n.out.clear();
        n.there(at(5, ME), &[YOU], now + SAY * 2);
        assert!(n.boards.len() == 2 && matches!(n.out.back(), Some(Say { op: Op::State { count: 1, .. }, .. })));
        n.there(at(5, ME), &[], now);
        assert!(n.boards.len() == 1 && n.out.is_empty());
        n.there(None, &[], now);
        n.there(at(5, 9), &[YOU], now);
        assert_eq!((n.boards.keys().collect::<Vec<_>>(), n.out.len(), ids(&n.boards[&9])), (vec![&9], 1, vec![ME]), "mine, under my new number, and they're told");
        n.there(at(6, 9), &[], now);
        assert!(n.boards.len() == 1 && ids(&n.boards[&9]).is_empty(), "another call: a clean one");
    }
}
