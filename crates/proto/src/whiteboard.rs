//! Whiteboards (0.17.3): everyone in a call has one, that the others can look at and draw on. What Pyrs
//! tell each other about them goes as something an app says ([`crate::play`], under a name no app has:
//! [`APP`]), so it's end-to-end encrypted, and a server that has [`crate::control::PLAY_FEATURE`]
//! passes it on without knowing of whiteboards. An older Pyr knows no such app, and leaves it.
//!
//! A board is things ([`Item`]): lines, words and pictures, each with where it is, how big, and when it was
//! last changed ([`Stamp`]: of two changes, the later one stands, for everyone). Whose board it is keeps
//! the one that counts: they say what's on it now and then ([`Op::State`]), and whoever has something
//! else (they've just come, or something got lost) asks for all of it ([`Op::Want`]). Everyone says that much of
//! theirs once somebody comes, an empty one too: whoever says nothing back has a Pyr without whiteboards.
//!
//! Places are parts of the page ([`ASPECT`] times as wide as it's high): (0, 0) its top left corner,
//! (1, 1) its bottom right.
//!
//! ```text
//! 0 version=2 | 1..5 whose board | 5 flags (1: part of all of it) | what's done, one after another
//! ```

use crate::control::SessionId;

/// What it goes under among the apps' (an app's name has an @ in it, or is a project's id).
pub const APP: &str = "pyr/whiteboard";
/// How wide the page is, to its height.
pub const ASPECT: f32 = 16.0 / 9.0;
/// The most of it that goes in one note: what the most an app sends at once holds, in base64.
pub const ROOM: usize = crate::play::MAX_DATA / 4 * 3;
/// Points in one [`Op`] at the most (a long line's others come after it, as [`Op::More`]).
pub const MAX_POINTS: usize = 600;
/// The longest a piece of writing is, in bytes.
pub const MAX_TEXT: usize = 600;
/// The most of a picture that goes in one [`Op::Pic`], and the most a picture is.
pub const PIC_PART: usize = 2900;
pub const MAX_PIC: usize = 256 * 1024;
const VERSION: u8 = 2;
const HEAD: usize = 6;
const WHOLE: u8 = 1;

/// A picture, by the start of its SHA-256.
pub type PicId = [u8; 8];

/// A thing on a board: whose Pyr put it there, and that one's number for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id {
    pub who: SessionId,
    pub n: u32,
}

/// When something was last changed, by a count every change moves on (one that never comes to its end, whatever
/// somebody's Pyr says), and by whom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stamp {
    pub ver: u64,
    pub by: SessionId,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// A line, or a shape as one (`size`: `pyr_engine::ink::thick`).
    Line { rgb: [u8; 3], size: u8, points: Vec<(f32, f32)> },
    /// Words, their top left corner at (0, 0).
    Words { rgb: [u8; 3], size: u8, text: String },
    /// A picture, its top left corner at (0, 0): how much of the page's width it takes, and how wide it is to
    /// its height.
    Picture { pic: PicId, wide: f32, aspect: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: Id,
    pub stamp: Stamp,
    /// What's over what: the higher over the lower. (How far the count was when it was put there, or to the front: never
    /// past its stamp's.)
    pub z: u64,
    /// Where it's been moved to, and how many times as big it's been made.
    pub at: (f32, f32),
    pub k: f32,
    pub body: Body,
}

impl Item {
    pub fn points(&self) -> usize {
        if let Body::Line { points, .. } = &self.body { points.len() } else { 0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// A thing, as it is now.
    Put(Item),
    /// More of a line: its points from its `from`th on.
    More { id: Id, from: u16, points: Vec<(f32, f32)> },
    /// It's moved, made bigger or smaller, or brought to the front.
    Place { id: Id, stamp: Stamp, z: u64, at: (f32, f32), k: f32 },
    Gone { id: Id, stamp: Stamp },
    /// What's on my board now: a sum of all of it, how many things, whether others may draw on it, its paper,
    /// and how far the count of changes is. (`ask`: I've heard nothing of a whiteboard from somebody I tell this, and
    /// they're to say the same of theirs. In a [`Note::whole`] one: all of it comes after this.)
    State { sum: u64, count: u16, open: bool, paper: u8, clock: u64, ask: bool },
    /// All of your board, please.
    Want,
    /// That was all of it.
    Whole { clock: u64 },
    /// Part of a picture that's `len` bytes long.
    Pic { id: PicId, len: u32, at: u32, bytes: Vec<u8> },
    WantPic(PicId),
}

/// What one Pyr tells others about a board.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub board: SessionId,
    /// It's part of all of the board, that its owner was asked for.
    pub whole: bool,
    pub ops: Vec<Op>,
}

/// Words as they're shown on a board: no more than fit, and nothing in them that isn't a letter or a new line.
pub fn words(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().filter(|c| *c == '\n' || !c.is_control()) {
        if out.len() + c.len_utf8() > MAX_TEXT {
            break;
        }
        out.push(c);
    }
    out
}

/// A line's points as they're said: whoever draws it has them so too, and everyone's line is the same one.
pub fn as_said(points: &mut [(f32, f32)]) {
    let one = |v: f32| (v.clamp(0.0, 1.0) * 65535.0).round() / 65535.0;
    points.iter_mut().for_each(|p| *p = (one(p.0), one(p.1)));
}

struct Out(Vec<u8>);

impl Out {
    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_be_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_be_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend(v.to_be_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend(v.to_be_bytes());
    }
    fn id(&mut self, i: Id) {
        self.u32(i.who);
        self.u32(i.n);
    }
    fn stamp(&mut self, s: Stamp) {
        self.u64(s.ver);
        self.u32(s.by);
    }
    fn place(&mut self, z: u64, at: (f32, f32), k: f32) {
        self.u64(z);
        self.f32(at.0);
        self.f32(at.1);
        self.f32(k);
    }
    fn points(&mut self, p: &[(f32, f32)]) {
        let p = &p[..p.len().min(MAX_POINTS)];
        self.u16(p.len() as u16);
        for &(x, y) in p {
            self.u16((x.clamp(0.0, 1.0) * 65535.0).round() as u16);
            self.u16((y.clamp(0.0, 1.0) * 65535.0).round() as u16);
        }
    }
}

struct In<'a>(&'a [u8]);

impl<'a> In<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_be_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_be_bytes(self.take(8)?.try_into().ok()?))
    }
    /// A number between `a` and `b` (anything else isn't from a Pyr).
    fn f32(&mut self, a: f32, b: f32) -> Option<f32> {
        let v = f32::from_be_bytes(self.take(4)?.try_into().ok()?);
        (v >= a && v <= b).then_some(v)
    }
    fn id(&mut self) -> Option<Id> {
        Some(Id { who: self.u32()?, n: self.u32()? })
    }
    fn stamp(&mut self) -> Option<Stamp> {
        Some(Stamp { ver: self.u64()?, by: self.u32()? })
    }
    /// (Nothing's put over all that will ever be: `z` is no higher than the count was.)
    fn place(&mut self, s: Stamp) -> Option<(u64, (f32, f32), f32)> {
        Some((self.u64()?.min(s.ver), (self.f32(-FAR, FAR)?, self.f32(-FAR, FAR)?), self.f32(LEAST, MOST)?))
    }
    fn pic(&mut self) -> Option<PicId> {
        self.take(8)?.try_into().ok()
    }
    fn rgb(&mut self) -> Option<[u8; 3]> {
        self.take(3)?.try_into().ok()
    }
    fn points(&mut self) -> Option<Vec<(f32, f32)>> {
        let n = self.u16()? as usize;
        if n > MAX_POINTS {
            return None;
        }
        (0..n).map(|_| Some((self.u16()? as f32 / 65535.0, self.u16()? as f32 / 65535.0))).collect()
    }
}

/// How far off the page a thing can be moved, and how small and big it can be made.
pub const FAR: f32 = 40.0;
pub const LEAST: f32 = 0.05;
pub const MOST: f32 = 40.0;

impl Op {
    fn write(&self, o: &mut Out) {
        match self {
            Op::Put(i) => {
                o.0.push(1);
                o.id(i.id);
                o.stamp(i.stamp);
                o.place(i.z, i.at, i.k);
                match &i.body {
                    Body::Line { rgb, size, points } => {
                        o.0.push(1);
                        o.0.extend(rgb);
                        o.0.push(*size);
                        o.points(points);
                    }
                    Body::Words { rgb, size, text } => {
                        o.0.push(2);
                        o.0.extend(rgb);
                        o.0.push(*size);
                        let t = words(text);
                        o.u16(t.len() as u16);
                        o.0.extend(t.as_bytes());
                    }
                    Body::Picture { pic, wide, aspect } => {
                        o.0.push(3);
                        o.0.extend(pic);
                        o.f32(*wide);
                        o.f32(*aspect);
                    }
                }
            }
            Op::More { id, from, points } => {
                o.0.push(2);
                o.id(*id);
                o.u16(*from);
                o.points(points);
            }
            Op::Place { id, stamp, z, at, k } => {
                o.0.push(3);
                o.id(*id);
                o.stamp(*stamp);
                o.place(*z, *at, *k);
            }
            Op::Gone { id, stamp } => {
                o.0.push(4);
                o.id(*id);
                o.stamp(*stamp);
            }
            Op::State { sum, count, open, paper, clock, ask } => {
                o.0.push(5);
                o.u64(*sum);
                o.u16(*count);
                o.0.extend([*open as u8, *paper]);
                o.u64(*clock);
                o.0.push(*ask as u8);
            }
            Op::Want => o.0.push(6),
            Op::Whole { clock } => {
                o.0.push(7);
                o.u64(*clock);
            }
            Op::Pic { id, len, at, bytes } => {
                o.0.push(8);
                o.0.extend(id);
                o.u32(*len);
                o.u32(*at);
                o.u16(bytes.len() as u16);
                o.0.extend(bytes);
            }
            Op::WantPic(id) => {
                o.0.push(9);
                o.0.extend(id);
            }
        }
    }

    fn read(i: &mut In) -> Option<Op> {
        Some(match i.u8()? {
            1 => {
                let (id, stamp) = (i.id()?, i.stamp()?);
                let (z, at, k) = i.place(stamp)?;
                let body = match i.u8()? {
                    1 => Body::Line { rgb: i.rgb()?, size: i.u8()?, points: i.points()? },
                    2 => {
                        let (rgb, size, n) = (i.rgb()?, i.u8()?, i.u16()? as usize);
                        Body::Words { rgb, size, text: words(std::str::from_utf8(i.take(n)?).ok()?) }
                    }
                    3 => Body::Picture { pic: i.pic()?, wide: i.f32(0.001, 4.0)?, aspect: i.f32(0.005, 200.0)? },
                    _ => return None,
                };
                Op::Put(Item { id, stamp, z, at, k, body })
            }
            2 => Op::More { id: i.id()?, from: i.u16()?, points: i.points()? },
            3 => {
                let (id, stamp) = (i.id()?, i.stamp()?);
                let (z, at, k) = i.place(stamp)?;
                Op::Place { id, stamp, z, at, k }
            }
            4 => Op::Gone { id: i.id()?, stamp: i.stamp()? },
            5 => Op::State { sum: i.u64()?, count: i.u16()?, open: i.u8()? != 0, paper: i.u8()?, clock: i.u64()?, ask: i.u8()? != 0 },
            6 => Op::Want,
            7 => Op::Whole { clock: i.u64()? },
            8 => {
                let (id, len, at, n) = (i.pic()?, i.u32()?, i.u32()?, i.u16()? as usize);
                Op::Pic { id, len, at, bytes: i.take(n)?.to_vec() }
            }
            9 => Op::WantPic(i.pic()?),
            _ => return None,
        })
    }

    /// How many bytes of a note it takes.
    pub fn weight(&self) -> usize {
        let mut o = Out(Vec::new());
        self.write(&mut o);
        o.0.len()
    }
}

impl Note {
    /// How much of [`ROOM`] is left for what's done.
    pub const SPACE: usize = ROOM - HEAD;

    /// As an app's words ([`crate::play::Note::data`]).
    pub fn encode(&self) -> String {
        let mut o = Out(vec![VERSION]);
        o.u32(self.board);
        o.0.push(if self.whole { WHOLE } else { 0 });
        self.ops.iter().for_each(|x| x.write(&mut o));
        crate::b64::encode(&o.0)
    }

    /// From what came. What a newer Pyr does in a way this one doesn't know, and what comes after it, is left.
    pub fn decode(s: &str) -> Option<Note> {
        let b = crate::b64::decode(s).ok()?;
        let mut i = In(&b);
        if i.u8()? != VERSION {
            return None;
        }
        let (board, flags) = (i.u32()?, i.u8()?);
        let mut ops = Vec::new();
        while !i.0.is_empty() {
            let Some(op) = Op::read(&mut i) else { break };
            ops.push(op);
        }
        Some(Note { board, whole: flags & WHOLE != 0, ops })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Op> {
        let (id, stamp) = (Id { who: 7, n: 900_000 }, Stamp { ver: u32::MAX as u64 + 12, by: 8 });
        let item = |body| Op::Put(Item { id, stamp, z: 3, at: (-0.25, 0.5), k: 1.5, body });
        vec![
            item(Body::Line { rgb: [1, 2, 3], size: 200, points: vec![(0.0, 1.0), (1.0, 0.0)] }),
            item(Body::Words { rgb: [9, 8, 7], size: 10, text: "Größe: здесь\n2".into() }),
            item(Body::Picture { pic: [1, 2, 3, 4, 5, 6, 7, 8], wide: 0.4, aspect: 1.25 }),
            Op::More { id, from: 600, points: vec![(1.0, 1.0); 5] },
            Op::Place { id, stamp, z: 9, at: (0.125, -2.0), k: 0.5 },
            Op::Gone { id, stamp },
            Op::State { sum: u64::MAX - 5, count: 300, open: true, paper: 1, clock: 1 << 40, ask: true },
            Op::Want,
            Op::Whole { clock: 1 << 50 },
            Op::Pic { id: [8; 8], len: 250_000, at: 2900, bytes: vec![250; PIC_PART] },
            Op::WantPic([3; 8]),
        ]
    }

    #[test]
    fn everything_reads_back_as_it_was() {
        for op in all() {
            let n = Note { board: 41, whole: true, ops: vec![op.clone(), Op::Want] };
            assert_eq!(Note::decode(&n.encode()), Some(n), "{op:?}");
            assert!(op.weight() <= Note::SPACE);
        }
        // The fullest of each fit in what an app may send.
        let (id, stamp) = (Id::default(), Stamp::default());
        let put = |body| Op::Put(Item { id, stamp, z: 0, at: (0.0, 0.0), k: 1.0, body });
        for op in [
            put(Body::Line { rgb: [0; 3], size: 0, points: vec![(0.5, 0.5); MAX_POINTS * 2] }),
            put(Body::Words { rgb: [0; 3], size: 0, text: "é".repeat(MAX_TEXT) }),
            Op::Pic { id: [0; 8], len: 1, at: 0, bytes: vec![0; PIC_PART] },
        ] {
            assert!(op.weight() <= Note::SPACE, "{}", op.weight());
            assert!(Note { board: 1, whole: false, ops: vec![op] }.encode().len() <= crate::play::MAX_DATA);
        }
        assert!(!APP.contains('@') && APP.len() <= crate::play::MAX_APP);
    }

    /// Cut short, made up, or a newer Pyr's: never more than what was really there, and no harm done.
    #[test]
    fn what_isnt_right_is_left() {
        assert_eq!(Note::decode(""), None);
        assert_eq!(Note::decode("not base64!"), None);
        let n = Note { board: 1, whole: false, ops: all() };
        let b = crate::b64::decode(&n.encode()).unwrap();
        for cut in 0..b.len().min(400) {
            if let Some(m) = Note::decode(&crate::b64::encode(&b[..cut])) {
                assert!(m.ops.len() < n.ops.len() && m.ops[..] == n.ops[..m.ops.len()], "{cut}");
            }
        }
        let mut newer = b.clone();
        newer[0] = VERSION + 1;
        assert_eq!(Note::decode(&crate::b64::encode(&newer)), None);
        // A size or a place that's no number, or past all sense.
        for (at, k) in [((f32::NAN, 0.0), 1.0), ((0.0, 1e9), 1.0), ((0.0, 0.0), 0.0), ((0.0, 0.0), f32::INFINITY)] {
            let op = Op::Place { id: Id::default(), stamp: Stamp::default(), z: 0, at, k };
            assert!(Note::decode(&Note { board: 1, whole: false, ops: vec![op] }.encode()).unwrap().ops.is_empty());
        }
        // Over all there'll ever be on it: over all there is.
        let op = Op::Place { id: Id::default(), stamp: Stamp { ver: 40, by: 1 }, z: u64::MAX, at: (0.0, 0.0), k: 1.0 };
        let n = Note::decode(&Note { board: 1, whole: false, ops: vec![op] }.encode()).unwrap();
        assert!(matches!(n.ops[..], [Op::Place { z: 40, .. }]), "{n:?}");
    }
}
