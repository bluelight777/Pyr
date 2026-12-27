//! Whiteboards (0.17.3, gorpnostic: "each user has a whiteboard ... when you leave call it clears"): everyone in
//! the call has a page that the others can look at and draw on, for as long as they're in it. What Pyrs
//! say to each other about them: [`pyr_proto::whiteboard`].
//!
//! Every Pyr in the call keeps every board that has something on it, and changes it at once; what's changed is
//! told to everyone. The one that counts is its owner's: they say now and then what's on it, and a Pyr that has
//! something else asks for all of it. Whoever leaves takes theirs with them; a connection that's lost and
//! comes back keeps it.
//!
//! As with `play`, what's asked for while the window draws (which has hold of the state) only takes the boards'
//! own lock, and what's to be said is put down for a task of its own, that keeps to what the server lets
//! through: past that it's lost without a word.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use pyr_proto::control::{ChannelId, SessionId};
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
    clock: u32,
    /// Only its owner may draw on it.
    locked: bool,
    paper: u8,
    /// It's had something on it, or been changed: the others are told of it from then on.
    used: bool,
    /// All of it, as it comes from its owner.
    coming: Option<Vec<Item>>,
    /// Since when it hasn't been what its owner has, and when I last asked.
    odd: bool,
    asked: Option<Instant>,
    steps: Vec<Before>,
    undone: Vec<Before>,
    said: Option<Instant>,
    /// Who else has been told of it.
    told: HashSet<SessionId>,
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
            let b = mix((i.stamp.ver as u64) << 32 | i.stamp.by as u64);
            s.wrapping_add(mix(a ^ b.rotate_left(17) ^ i.points() as u64))
        })
    }

    fn still(&self, now: Instant) -> bool {
        self.items.iter().map(|k| k.touched).chain(self.gone.values().map(|g| g.1)).all(|t| now.saturating_duration_since(t) > STILL)
    }

    fn sort(&mut self) {
        self.items.sort_by_key(|k| (k.item.z, k.item.id));
    }

    fn pics(&self) -> usize {
        self.items.iter().filter(|k| matches!(k.item.body, Body::Picture { .. })).count()
    }

    /// Whether there's room for one more like it.
    fn room_for(&self, body: &Body) -> bool {
        self.items.len() < MAX_ITEMS && (!matches!(body, Body::Picture { .. }) || self.pics() < MAX_PICS)
    }

    fn put(&mut self, item: Item, now: Instant) -> bool {
        self.clock = self.clock.max(item.stamp.ver);
        if self.gone.get(&item.id).is_some_and(|g| g.0 >= item.stamp) {
            return false;
        }
        if let Some(k) = self.items.iter_mut().find(|k| k.item.id == item.id) {
            if k.item.stamp >= item.stamp {
                return false;
            }
            let moved = k.item.z != item.z;
            (k.item, k.rev, k.touched) = (item, k.rev + 1, now);
            if moved {
                self.sort();
            }
            return true;
        }
        if !self.room_for(&item.body) {
            return false;
        }
        self.gone.remove(&item.id);
        self.items.push(Kept { item, rev: 0, touched: now });
        self.sort();
        true
    }

    fn more(&mut self, id: Id, from: usize, points: &[(f32, f32)], now: Instant) -> bool {
        let all: usize = self.items.iter().map(|k| k.item.points()).sum();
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

    fn place(&mut self, id: Id, stamp: Stamp, z: u32, at: (f32, f32), k: f32, now: Instant) -> bool {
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
        }
        let had = self.items.len();
        self.items.retain(|k| k.item.id != id);
        self.items.len() != had
    }

    /// Something said of it by `from`, who may (see [`on_said`]). Whether anything's changed to see.
    fn apply(&mut self, op: Op, from: SessionId, owner: SessionId, now: Instant) -> bool {
        match op {
            // (A new thing goes under its own maker's name, and a change under whose it is.)
            Op::Put(i) => i.stamp.by == from && (i.id.who == from || from == owner || self.get(i.id).is_some() || self.gone.contains_key(&i.id)) && self.put(i, now),
            Op::More { id, from, points } => self.more(id, from as usize, &points, now),
            Op::Place { id, stamp, z, at, k } => stamp.by == from && self.place(id, stamp, z, at, k, now),
            Op::Gone { id, stamp } => stamp.by == from && self.remove(id, stamp, now),
            _ => false,
        }
    }

    /// All of it has come from its owner: that's what's on it, but for what's been done here since.
    fn settle(&mut self, clock: u32, now: Instant) {
        let Some(all) = self.coming.take() else { return };
        let new = |t: Instant| now.saturating_duration_since(t) < STILL;
        let there: HashSet<Id> = all.iter().map(|i| i.id).collect();
        self.items.retain(|k| there.contains(&k.item.id) || (new(k.touched) && k.item.stamp.ver > clock));
        for i in all.into_iter().take(MAX_ITEMS) {
            self.clock = self.clock.max(i.stamp.ver);
            if self.gone.get(&i.id).is_some_and(|g| g.0 >= i.stamp && new(g.1)) {
                continue;
            }
            self.gone.remove(&i.id);
            match self.items.iter_mut().find(|k| k.item.id == i.id) {
                Some(k) if k.item == i || (k.item.stamp >= i.stamp && new(k.touched)) => {}
                Some(k) => (k.item, k.rev, k.touched) = (i, k.rev + 1, now.checked_sub(STILL).unwrap_or(now)),
                // (Not as if it had only just been drawn.)
                None => self.items.push(Kept { item: i, rev: 0, touched: now.checked_sub(STILL).unwrap_or(now) }),
            }
        }
        self.clock = self.clock.max(clock);
        self.odd = false;
        self.sort();
    }

    // ---- by me

    fn stamp(&mut self, me: SessionId) -> Stamp {
        self.clock += 1;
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

    fn state(&self) -> Op {
        Op::State { sum: self.sum(), count: self.items.len() as u16, open: !self.locked, paper: self.paper, clock: self.clock }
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

/// A picture that's here, or coming.
struct Pic {
    bytes: Vec<u8>,
    /// Which parts have come.
    parts: Vec<bool>,
    at: Instant,
    whole: Option<Arc<Vec<u8>>>,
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
    /// The call they're in: its server and channel, and me in it.
    call: Option<(String, ChannelId, SessionId)>,
    boards: HashMap<SessionId, Board>,
    pics: HashMap<PicId, Pic>,
    /// When I last asked for a picture.
    wanted: HashMap<PicId, Instant>,
    /// What's changed, and what takes long (pictures, all of a board), after it.
    out: VecDeque<Say>,
    bulk: VecDeque<Say>,
    /// What the server lets through still, and since when.
    room: f32,
    counted: Option<Instant>,
    going: bool,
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
        let Some(bytes) = self.pics.get(&id).and_then(|p| p.whole.clone()) else { return };
        if self.bulk.iter().any(|s| s.to == to && matches!(&s.op, Op::Pic { id: i, .. } if *i == id)) {
            return;
        }
        let len = bytes.len() as u32;
        self.bulk.extend(bytes.chunks(PIC_PART).enumerate().map(|(n, b)| Say { to, board, whole: false, op: Op::Pic { id, len, at: (n * PIC_PART) as u32, bytes: b.to_vec() } }));
    }

    /// All of my board, for `to`.
    fn send_all(&mut self, me: SessionId, to: SessionId) {
        // (Asked twice: once is enough.)
        self.bulk.retain(|s| !(s.whole && s.to == Some(to)));
        let Some(b) = self.boards.get(&me) else { return };
        let mut ops: Vec<Op> = b.items.iter().flat_map(|k| said(k.item.clone())).collect();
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

    /// A part of a picture that came. Whether it's whole now.
    fn pic_part(&mut self, id: PicId, len: usize, at: usize, bytes: &[u8], now: Instant) -> bool {
        // (Only what's on a board, and only as big as a Pyr sends them.)
        let on = self.boards.values().any(|b| b.items.iter().any(|k| matches!(&k.item.body, Body::Picture { pic, .. } if *pic == id)));
        if !on || len == 0 || len > MAX_PIC || at % PIC_PART != 0 || at >= len || bytes.len() != PIC_PART.min(len - at) {
            return false;
        }
        let p = self.pics.entry(id).or_insert_with(|| Pic { bytes: vec![0; len], parts: vec![false; len.div_ceil(PIC_PART)], at: now, whole: None });
        if p.whole.is_some() || p.bytes.len() != len {
            return false;
        }
        p.bytes[at..at + bytes.len()].copy_from_slice(bytes);
        p.parts[at / PIC_PART] = true;
        p.at = now;
        if !p.parts.iter().all(|x| *x) {
            return false;
        }
        if pic_id(&p.bytes) != id {
            self.pics.remove(&id);
            return false;
        }
        p.whole = Some(Arc::new(std::mem::take(&mut p.bytes)));
        true
    }

    /// Pictures on nobody's board, nor in what I can still take back, let go.
    fn tidy(&mut self) {
        if self.pics.len() <= MAX_PICS {
            return;
        }
        let is = |i: &Item| if let Body::Picture { pic, .. } = &i.body { Some(*pic) } else { None };
        let kept: HashSet<PicId> = self
            .boards
            .values()
            .flat_map(|b| {
                let steps = b.steps.iter().chain(&b.undone).flatten().filter_map(|(_, i)| i.as_ref());
                b.items.iter().map(|k| &k.item).chain(b.coming.iter().flatten()).chain(steps).filter_map(is).collect::<Vec<_>>()
            })
            .collect();
        self.pics.retain(|id, _| kept.contains(id));
        self.wanted.retain(|id, _| kept.contains(id));
    }

    /// The call, and who else is in it, as they are now.
    fn there(&mut self, call: Option<(String, ChannelId, SessionId)>, others: &[SessionId], now: Instant) {
        // (In no call: kept, for when it comes back. Leaving it cleared them: [`clear`].)
        let Some(call) = call else {
            (self.out, self.bulk) = Default::default();
            return;
        };
        if self.call.as_ref() != Some(&call) {
            // The same call, joined again after the connection was lost: my board's still mine.
            let mine = self.call.take().filter(|c| (&c.0, c.1) == (&call.0, call.1)).and_then(|c| self.boards.remove(&c.2));
            (self.boards, self.out, self.bulk, self.wanted) = Default::default();
            if let Some(mut b) = mine {
                (b.told, b.said) = Default::default();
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
        // What's on mine, for whoever has come, and for everyone now and then.
        if let Some(b) = self.boards.get_mut(&me).filter(|b| b.used && !others.is_empty()) {
            b.told.retain(|t| others.contains(t));
            let new = others.iter().any(|o| !b.told.contains(o));
            let late = b.said.is_none_or(|t| now.saturating_duration_since(t) > SAY);
            let very = b.said.is_none_or(|t| now.saturating_duration_since(t) > SAY * 4);
            if new || (late && (b.still(now) || very)) {
                b.told.extend(others);
                b.said = Some(now);
                let op = b.state();
                self.out.push_back(Say { to: None, board: me, whole: false, op });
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
                let here = self.pics.get(pic);
                if here.is_some_and(|p| p.whole.is_some() || !quiet(p.at)) || !quiet(k.touched) || self.wanted.get(pic).is_some_and(|t| !quiet(*t)) {
                    continue;
                }
                // (Whose board it is has it; on mine, whoever put it there.)
                let who = if *s == me { k.item.id.who } else { *s };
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

/// The call I'm in, and everyone else in it whose Pyr I listen to.
fn there(shared: &Shared) -> (Option<(String, ChannelId, SessionId)>, Vec<SessionId>) {
    let st = shared.state.read_recursive();
    let Some(c) = st.call.as_ref() else { return (None, Vec::new()) };
    let others = st.server(&c.server_key).map(|s| s.voice.values().filter(|v| v.session != c.session && v.channel_id == c.channel_id && !st.blocked.contains(&v.user_id)).map(|v| v.session).collect());
    (Some((c.server_key.clone(), c.channel_id, c.session)), others.unwrap_or_default())
}

/// The task that says what's to be said, for as long as there's a board in the call.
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
                let (call, others) = there(&shared);
                let mut n = shared.boards.now.lock();
                let had = n.boards.len();
                n.there(call, &others, Instant::now());
                let fewer = n.boards.len() != had;
                if n.boards.is_empty() {
                    (n.going, n.pics) = (false, HashMap::new());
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
    let (call, others) = there(shared);
    let Some(me) = call.as_ref().map(|c| c.2) else { return };
    let now = Instant::now();
    let owner = note.board;
    if owner != me && !others.contains(&owner) {
        return;
    }
    let mut seen = false;
    {
        let mut n = shared.boards.now.lock();
        let n = &mut *n;
        if n.call != call {
            n.there(call, &others, now);
        }
        for op in note.ops {
            match op {
                Op::Pic { id, len, at, bytes } => seen |= n.pic_part(id, len as usize, at as usize, &bytes, now),
                Op::WantPic(id) => n.send_pic(Some(from), owner, id),
                Op::Want => {
                    if owner == me {
                        n.send_all(me, from);
                    }
                }
                Op::State { sum, count, open, paper, .. } if from == owner => {
                    let b = n.boards.entry(owner).or_default();
                    seen |= (b.locked, b.paper) != (!open, paper);
                    (b.locked, b.paper) = (!open, paper);
                    // (While it's drawn on, one of us is a moment behind the other.)
                    b.odd = (b.sum(), b.items.len()) != (sum, count as usize) && (b.items.is_empty() || b.still(now));
                    if b.odd && b.asked.is_none_or(|t| now.saturating_duration_since(t) > PATIENCE) {
                        b.asked = Some(now);
                        n.out.push_back(Say { to: Some(owner), board: owner, whole: false, op: Op::Want });
                    }
                }
                Op::State { .. } => {}
                op if note.whole => {
                    let Some(b) = n.boards.get_mut(&owner).filter(|_| from == owner) else { continue };
                    let coming = b.coming.get_or_insert_default();
                    match op {
                        Op::Put(i) => {
                            coming.retain(|x| x.id != i.id);
                            coming.push(i);
                        }
                        Op::More { id, from, points } => {
                            if let Some(Body::Line { points: p, .. }) = coming.iter_mut().find(|i| i.id == id).map(|i| &mut i.body) {
                                if p.len() == from as usize && p.len() + points.len() <= MAX_LINE {
                                    p.extend(points);
                                }
                            }
                        }
                        Op::Whole { clock } => {
                            b.settle(clock, now);
                            seen = true;
                        }
                        _ => {}
                    }
                    if b.coming.as_ref().is_some_and(|c| c.len() > MAX_ITEMS) {
                        b.coming = None;
                    }
                }
                op => {
                    let b = n.boards.entry(owner).or_default();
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
    }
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
    let (call, others) = there(shared);
    let Some(me) = call.as_ref().map(|c| c.2) else { return };
    if owner != me && !others.contains(&owner) {
        return;
    }
    let now = Instant::now();
    let mut full = false;
    {
        let mut n = shared.boards.now.lock();
        let n = &mut *n;
        if n.call != call {
            n.there(call, &others, now);
        }
        for d in all {
            let b = n.boards.entry(owner).or_default();
            if owner != me && b.locked {
                break;
            }
            b.used = true;
            let new = match &d {
                Do::Picture { bytes, .. } if bytes.len() > MAX_PIC => continue,
                Do::Put { id, body, .. } => b.get(*id).is_none() && !b.room_for(body),
                Do::Picture { .. } => b.items.len() >= MAX_ITEMS || b.pics() >= MAX_PICS,
                _ => false,
            };
            if new {
                full = true;
                continue;
            }
            let pic = if let Do::Picture { bytes, .. } = &d { Some(bytes.clone()) } else { None };
            let ops = b.act(d, me, owner == me, now);
            n.say(None, owner, ops);
            if let Some(bytes) = pic {
                let id = pic_id(&bytes);
                n.pics.insert(id, Pic { bytes: Vec::new(), parts: Vec::new(), at: now, whole: Some(bytes) });
                n.send_pic(None, owner, id);
            }
        }
    }
    if full {
        shared.state.write().toast("That whiteboard's full: erase something first.".to_string(), true);
    }
    go(shared);
    (shared.repaint)();
}

/// `owner`'s board, to look at (none: nothing's been put on it).
pub fn look<R>(shared: &Shared, owner: SessionId, f: impl FnOnce(&Board) -> R) -> Option<R> {
    shared.boards.now.lock().boards.get(&owner).map(f)
}

/// A picture that's on a board: its bytes, or how much of it has come.
pub fn picture(shared: &Shared, id: PicId) -> Result<Arc<Vec<u8>>, f32> {
    let n = shared.boards.now.lock();
    let Some(p) = n.pics.get(&id) else { return Err(0.0) };
    p.whole.clone().ok_or_else(|| p.parts.iter().filter(|x| **x).count() as f32 / p.parts.len().max(1) as f32)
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
        let mut all: Vec<Item> = Vec::new();
        let mut t = Instant::now();
        let mut notes = 0;
        while !n.bulk.is_empty() {
            for (to, note) in n.next(t) {
                assert!(to == Some(YOU) && note.whole && wire::Note::decode(&note.encode()).unwrap() == note);
                notes += 1;
                for op in note.ops {
                    match op {
                        Op::Put(i) => all.push(i),
                        Op::More { id, points, .. } => {
                            let Some(Body::Line { points: p, .. }) = all.iter_mut().find(|i| i.id == id).map(|i| &mut i.body) else { panic!() };
                            p.extend(points);
                        }
                        Op::Whole { clock: c } => assert_eq!(c, clock),
                        o => panic!("{o:?}"),
                    }
                }
            }
            t += TICK;
        }
        assert!(notes <= 4, "small things go together: {notes}");
        b.coming = Some(all);
        b.settle(clock, Instant::now());
        assert_eq!((b.sum(), ids(&b)), (sum, vec![1, 2, 3, 4]));
    }

    /// A picture comes in parts, in any order, once it's on a board; and what's sent stays under what the server lets
    /// through.
    #[test]
    fn a_picture_comes_a_part_at_a_time() {
        let bytes: Arc<Vec<u8>> = Arc::new((0..200_000u32).map(|i| mix(i as u64) as u8).collect());
        let id = pic_id(&bytes);
        let mut n = Now::default();
        n.pics.insert(id, Pic { bytes: Vec::new(), parts: Vec::new(), at: Instant::now(), whole: Some(bytes.clone()) });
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
        let part = |m: &mut Now, op: &Op| if let Op::Pic { id, len, at, bytes } = op { m.pic_part(*id, *len as usize, *at as usize, bytes, start) } else { panic!() };
        assert!(!part(&mut m, &parts[0]) && m.pics.is_empty(), "on no board: not kept");
        let mut b = Board::default();
        b.act(put(ME, 1, Body::Picture { pic: id, wide: 0.5, aspect: 1.0 }), ME, true, start);
        m.boards.insert(ME, b);
        let whole = parts.iter().rev().filter(|p| part(&mut m, p)).count();
        assert_eq!((whole, m.pics[&id].whole.as_deref()), (1, Some(&*bytes)));
        // Not what it says it is.
        m.pics.clear();
        let Op::Pic { bytes: first, .. } = &mut parts[0] else { panic!() };
        first[0] ^= 1;
        assert_eq!(parts.iter().filter(|p| part(&mut m, p)).count(), 0);
        assert!(!m.pics.contains_key(&id));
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
        n.there(at(5, ME), &[YOU], now);
        assert!(n.boards.len() == 2 && matches!(n.out.back(), Some(Say { op: Op::State { count: 1, .. }, .. })));
        n.there(at(5, ME), &[], now);
        assert!(n.boards.len() == 1 && n.out.is_empty());
        n.there(None, &[], now);
        n.there(at(5, 9), &[YOU], now);
        assert_eq!((n.boards.keys().collect::<Vec<_>>(), n.out.len()), (vec![&9], 1), "mine, under my new number, and they're told");
        n.there(at(6, 9), &[], now);
        assert!(n.boards.is_empty());
    }
}
