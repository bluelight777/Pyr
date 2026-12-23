//! What's in an MP4 (or a MOV: the same kind of file, QuickTime's): its picture, its sound, where every
//! piece of both is in the file, and when it's shown (0.16.25).
//!
//! The file's a row of boxes, each with its size and its kind. One, `moov`, says all of that; the pieces
//! themselves are in `mdat`. A recording has its `moov` at the end (it's written when the recording stops),
//! a file made for the web at the start, and some have none that's whole, with a `moof` before each few
//! seconds instead ("fragmented"). All three read here, and only the boxes that say what's where are read
//! to find out: the pictures and the sound stay where they are till they're played.
//!
//! A file's written by who knows what, and comes from someone else: nothing in it is believed further than
//! it can be checked. A size past the end, a table longer than its box, or more pieces than any film has
//! is an error, never a panic or a wait. What it says it has can't be more than there's room for in it, all its
//! tracks together (`Left`).
//!
//! Till it's played, only as much of it is read as its first picture takes (`look`).

use super::{Bytes, Trouble};

/// A film's index is this big at most (an hour's is a megabyte or two).
const MAX_INDEX: u64 = 32 << 20;
/// Pictures in a film, and moments of sound, at most: its tracks of each kind together. (What's sent here is 2 GB at
/// most. Ten hours of 60 pictures a second are 2 million.)
const MAX_PIECES: usize = 3_000_000;
/// Tracks looked at, at most (a recording with six microphones and the game apart has nine).
const MAX_TRACKS: usize = 32;
/// A piece is this long at most (a whole picture of 8K, hardly pressed together, is half of that).
const MAX_PIECE: u32 = 64 << 20;
/// How often something that isn't here yet is asked for to find out what's in a film nobody's played. (Mostly it's
/// twice: its start, and its index at the end.)
const LOOKS: u32 = 8;

/// How a track's written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Codec {
    H264,
    Hevc,
    Av1,
    Vp9,
    Aac,
    Mp3,
    Opus,
    /// Something else, by the four letters it goes by.
    Other([u8; 4]),
}

impl Codec {
    /// What people call it.
    pub fn name(self) -> String {
        match self {
            Codec::H264 => "H.264".into(),
            Codec::Hevc => "HEVC".into(),
            Codec::Av1 => "AV1".into(),
            Codec::Vp9 => "VP9".into(),
            Codec::Aac => "AAC".into(),
            Codec::Mp3 => "MP3".into(),
            Codec::Opus => "Opus".into(),
            Codec::Other(c) => c.iter().map(|b| if b.is_ascii_graphic() { *b as char } else { '?' }).collect(),
        }
    }
}

/// One piece of a track: a picture, or a moment of sound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Piece {
    /// Where it is in the file, and how long.
    pub at: u64,
    pub len: u32,
    /// When it's shown (or heard), in millionths of a second from the start; below 0, it's only there for
    /// what comes after it.
    pub when: i64,
    /// Can be read without the ones before it.
    pub key: bool,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub codec: Codec,
    /// What its decoder's told first (avcC, hvcC, av1C, or the sound's own few bytes).
    pub setup: Vec<u8>,
    /// Its pieces, in the order they're decoded.
    pub pieces: Vec<Piece>,
    /// A picture's: as it's stored, and as it's to be shown (before it's turned).
    pub size: (u32, u32),
    pub shown: (u32, u32),
    /// Quarter turns to the right it's shown with (a phone held upright films sideways and says so).
    pub turn: u8,
    /// Its colors' matrix and range, where the file says (1: Rec. 709, 5 and 6: Rec. 601, 9: Rec. 2020).
    pub matrix: Option<u16>,
    pub full_range: bool,
    /// A sound's: how many times a second, and in how many channels.
    pub rate: u32,
    pub channels: u16,
}

#[derive(Clone, Debug, Default)]
pub struct Film {
    /// All of it's known: where every piece is. (Only looked at, one in fragments has its first few seconds here.)
    pub whole: bool,
    /// How long it is, in millionths of a second. (0 till all of it's known.)
    pub length: i64,
    pub picture: Option<Track>,
    pub sound: Option<Track>,
}

/// Reads through a box's contents. Everything past the end is `None`.
#[derive(Clone, Copy)]
struct Rd<'a>(&'a [u8]);

impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.0.len() {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i32(&mut self) -> Option<i32> {
        self.u32().map(|v| v as i32)
    }
    fn u64(&mut self) -> Option<u64> {
        Some((u64::from(self.u32()?) << 32) | u64::from(self.u32()?))
    }
    /// A box's version and its flags.
    fn full(&mut self) -> Option<(u8, u32)> {
        let v = self.u32()?;
        Some(((v >> 24) as u8, v & 0x00ff_ffff))
    }
    /// How many entries of `size` bytes follow, as it says, if they do.
    fn count(&mut self, size: usize) -> Option<usize> {
        let n = self.u32()? as usize;
        (n <= MAX_PIECES && n.checked_mul(size)? <= self.0.len()).then_some(n)
    }
}

/// The boxes in `b`, one after another: each one's kind and contents. (What doesn't add up ends them.)
fn boxes(b: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    let mut rest = b;
    std::iter::from_fn(move || {
        let mut r = Rd(rest);
        let size = r.u32()? as usize;
        let kind: [u8; 4] = r.take(4)?.try_into().ok()?;
        let (head, size) = match size {
            0 => (8, rest.len()),
            1 => (16, usize::try_from(r.u64()?).ok()?),
            n => (8, n),
        };
        if size < head || size > rest.len() {
            return None;
        }
        let inside = &rest[head..size];
        rest = &rest[size..];
        Some((kind, inside))
    })
}

fn find<'a>(b: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(b).find(|(k, _)| k == kind).map(|(_, inside)| inside)
}

/// A track while it's put together.
#[derive(Default)]
struct Raw {
    id: u32,
    on: bool,
    kind: [u8; 4],
    scale: u32,
    codec: Option<Codec>,
    setup: Vec<u8>,
    size: (u32, u32),
    shown: (u32, u32),
    turn: u8,
    matrix: Option<u16>,
    full_range: bool,
    rate: u32,
    channels: u16,
    /// Where in its own time it starts (`elst`), and how long after the film does, in the film's.
    from: i64,
    late: u64,
    pieces: Vec<Made>,
    /// What a fragment's pieces are, where it doesn't say (`trex`).
    each: Each,
    /// Fragmented: the time so far.
    now: i64,
}

/// A piece with its time as the file has it, in the track's own units.
struct Made {
    at: u64,
    len: u32,
    when: i64,
    key: bool,
}

#[derive(Clone, Copy, Default)]
struct Each {
    long: u32,
    len: u32,
    flags: u32,
}

/// A piece that can't be read without others.
const NOT_KEY: u32 = 0x0001_0000;

/// What a film can still say it has, while it's read: so many pictures and moments of sound, and no more bytes in
/// them than there are in the file (twice over, to be easy on odd ones). A hundred tracks of 6 million pieces each
/// can be claimed in 33 KB, and would be 14 GB here.
struct Left {
    pictures: usize,
    sounds: usize,
    bytes: u64,
}

impl Left {
    fn of(len: u64) -> Left {
        Left { pictures: MAX_PIECES, sounds: MAX_PIECES, bytes: len.saturating_mul(2).saturating_add(64 << 10) }
    }

    /// `n` pieces more of a track of `kind`, `bytes` long together (one each, at the least).
    fn take(&mut self, kind: &[u8; 4], n: usize, bytes: u64) -> Option<()> {
        let left = if kind == b"vide" { &mut self.pictures } else { &mut self.sounds };
        *left = left.checked_sub(n)?;
        self.bytes = self.bytes.checked_sub(bytes.max(n as u64))?;
        Some(())
    }
}

/// What's in the film `src` holds.
pub fn read(src: &dyn Bytes) -> Result<Film, Trouble> {
    walk(src, false)
}

/// As much of what's in it as its first picture takes: for one nobody's played yet. A film in fragments has what's
/// in each at its start, so reading all of it is fetching all of the film: it's the first with a picture in it here
/// (`Film::whole` says whether there's more).
pub fn look(src: &dyn Bytes) -> Result<Film, Trouble> {
    walk(src, true)
}

fn walk(src: &dyn Bytes, first: bool) -> Result<Film, Trouble> {
    let bad = |why: &str| Trouble::Broken(why.into());
    let end = src.len();
    let mut left = Left::of(end);
    let (mut looks, mut whole_of_it) = (0u32, true);
    let mut at = 0u64;
    let mut index: Option<Vec<u8>> = None;
    let mut fragmented = false;
    let mut tracks: Vec<Raw> = Vec::new();
    let mut film_scale = 1u32;
    let mut seen = 0u32;
    while at + 8 <= end {
        let n = (end - at).min(16) as usize;
        if first && !src.here(at, n) {
            looks += 1;
            if looks > LOOKS {
                return Err(bad("it's in too many parts"));
            }
        }
        let head = src.read(at, n)?;
        let mut r = Rd(&head);
        let size = u64::from(r.u32().unwrap_or(0));
        let kind: [u8; 4] = r.take(4).and_then(|k| k.try_into().ok()).unwrap_or_default();
        let (skip, size) = match size {
            0 => (8, end - at),
            1 => (16, r.u64().ok_or_else(|| bad("it's cut short"))?),
            n => (8, n),
        };
        // (What one of these starts with. Anything else is something else, whatever it's called.)
        if at == 0 && !matches!(&kind, b"ftyp" | b"styp" | b"moov" | b"mdat" | b"free" | b"skip" | b"wide" | b"pnot") {
            return Err(bad("it isn't an MP4"));
        }
        if size < skip || !kind.iter().all(|b| (0x20..0x7f).contains(b) || *b == 0xa9) {
            break;
        }
        let stop = at.saturating_add(size);
        if stop > end && kind != *b"mdat" {
            return Err(bad("it's cut short"));
        }
        let whole = |max: u64| -> Result<Vec<u8>, Trouble> {
            if size - skip > max {
                return Err(bad("its index is too big"));
            }
            src.read(at + skip, (size - skip) as usize)
        };
        match &kind {
            b"moov" => {
                let b = whole(MAX_INDEX)?;
                film_scale = find(&b, b"mvhd").and_then(|h| header_scale(Rd(h))).filter(|s| *s > 0).unwrap_or(1000);
                tracks = boxes(&b).filter(|(k, _)| k == b"trak").take(MAX_TRACKS).filter_map(|(_, t)| track(t, film_scale, &mut left)).collect();
                if let Some(x) = find(&b, b"mvex") {
                    fragmented = true;
                    for t in boxes(x).filter(|(k, _)| k == b"trex").filter_map(|(_, t)| extends(Rd(t))) {
                        if let Some(r) = tracks.iter_mut().find(|r| r.id == t.0) {
                            r.each = t.1;
                        }
                    }
                }
                index = Some(b);
            }
            b"moof" => {
                let b = whole(16 << 20)?;
                fragment(&b, at, &mut tracks, &mut left).ok_or_else(|| bad("its index doesn't add up"))?;
            }
            _ => {}
        }
        if index.is_some() && !fragmented {
            break;
        }
        if first && tracks.iter().any(|t| t.kind == *b"vide" && !t.pieces.is_empty()) {
            whole_of_it = false;
            break;
        }
        at = stop;
        seen += 1;
        if seen > 200_000 {
            return Err(bad("it has too many parts"));
        }
    }
    if index.is_none() {
        // (A recording that was cut off, by a crash say, never got its index.)
        return Err(bad("the recording wasn't finished"));
    }
    let mut film = film(tracks, film_scale);
    if film.picture.iter().chain(&film.sound).any(|t| t.pieces.iter().any(|p| p.len > MAX_PIECE)) {
        return Err(bad("one of its pictures is too big"));
    }
    film.whole = whole_of_it;
    if !film.whole {
        film.length = 0;
    }
    Ok(film)
}

/// The tracks that'll play: the first of each kind that's on and has something in it (one Pyr can play
/// before one it can't).
fn film(tracks: Vec<Raw>, film_scale: u32) -> Film {
    let mut made: Vec<([u8; 4], bool, Track, i64)> = tracks.into_iter().filter(|t| !t.pieces.is_empty()).filter_map(|t| finish(t, film_scale)).collect();
    let mut pick = |kind: &[u8; 4]| {
        let good = |t: &([u8; 4], bool, Track, i64)| t.0 == *kind && !matches!(t.2.codec, Codec::Other(_));
        let i = made.iter().position(|t| good(t) && t.1).or_else(|| made.iter().position(good)).or_else(|| made.iter().position(|t| t.0 == *kind))?;
        Some(made.remove(i))
    };
    let (picture, sound) = (pick(b"vide"), pick(b"soun"));
    // (Never less than nothing: its edits can say to start past its end.)
    let length = picture.iter().chain(&sound).map(|t| t.3).max().unwrap_or(0).max(0);
    Film { whole: true, length, picture: picture.map(|t| t.2), sound: sound.map(|t| t.2) }
}

/// A track with its times worked out, whether it's on, and when it ends.
fn finish(t: Raw, film_scale: u32) -> Option<([u8; 4], bool, Track, i64)> {
    let scale = i128::from(t.scale.max(1));
    let late = i128::from(t.late) * 1_000_000 / i128::from(film_scale.max(1));
    let when = |v: i64| ((i128::from(v) - i128::from(t.from)) * 1_000_000 / scale + late).clamp(i64::MIN as i128 / 4, i64::MAX as i128 / 4) as i64;
    let pieces: Vec<Piece> = t.pieces.iter().map(|p| Piece { at: p.at, len: p.len, when: when(p.when), key: p.key }).collect();
    let last = pieces.iter().map(|p| p.when).max()?;
    // (The last one's shown about as long as the others.)
    let each = if pieces.len() > 1 { (last - pieces.iter().map(|p| p.when).min()?) / (pieces.len() as i64 - 1) } else { 0 };
    let track = Track {
        codec: t.codec?,
        setup: t.setup,
        pieces,
        size: t.size,
        shown: if t.shown.0 > 0 && t.shown.1 > 0 { t.shown } else { t.size },
        turn: t.turn,
        matrix: t.matrix,
        full_range: t.full_range,
        rate: t.rate,
        channels: t.channels,
    };
    Some((t.kind, t.on, track, last + each))
}

/// How many units a second a header (`mvhd`, `mdhd`) counts in.
fn header_scale(mut r: Rd) -> Option<u32> {
    let (v, _) = r.full()?;
    r.take(if v == 1 { 16 } else { 8 })?;
    r.u32()
}

/// `trex`: which track, and what its fragments' pieces are where they don't say.
fn extends(mut r: Rd) -> Option<(u32, Each)> {
    r.full()?;
    let id = r.u32()?;
    r.u32()?;
    Some((id, Each { long: r.u32()?, len: r.u32()?, flags: r.u32()? }))
}

fn track(b: &[u8], film_scale: u32, left: &mut Left) -> Option<Raw> {
    let mut t = Raw::default();
    // tkhd: whether it's on, which it is, how it's turned, how big it's shown.
    let mut r = Rd(find(b, b"tkhd")?);
    let (v, flags) = r.full()?;
    t.on = flags & 1 != 0;
    r.take(if v == 1 { 16 } else { 8 })?;
    t.id = r.u32()?;
    r.take(4 + if v == 1 { 8 } else { 4 } + 8 + 2 + 2 + 2 + 2)?;
    let m: Vec<i32> = (0..9).map_while(|_| r.i32()).collect();
    if m.len() == 9 {
        t.turn = match (m[0].signum(), m[1].signum(), m[3].signum(), m[4].signum()) {
            (0, 1, -1, 0) => 1,
            (-1, 0, 0, -1) => 2,
            (0, -1, 1, 0) => 3,
            _ => 0,
        };
    }
    t.shown = (r.u32()? >> 16, r.u32()? >> 16);
    let mdia = find(b, b"mdia")?;
    t.scale = header_scale(Rd(find(mdia, b"mdhd")?))?;
    t.kind = find(mdia, b"hdlr")?.get(8..12)?.try_into().ok()?;
    if t.kind != *b"vide" && t.kind != *b"soun" {
        return None;
    }
    // elst: what comes before it, and where in its own time it starts.
    if let Some(e) = find(b, b"edts").and_then(|e| find(e, b"elst")) {
        edits(Rd(e), &mut t);
    }
    let _ = film_scale;
    let stbl = find(find(mdia, b"minf")?, b"stbl")?;
    describe(find(stbl, b"stsd")?, &mut t)?;
    pieces(stbl, &mut t, left)?;
    Some(t)
}

fn edits(mut r: Rd, t: &mut Raw) -> Option<()> {
    let (v, _) = r.full()?;
    let n = r.count(if v == 1 { 20 } else { 12 })?;
    for _ in 0..n {
        let (long, from) = if v == 1 { (r.u64()?, r.u64()? as i64) } else { (u64::from(r.u32()?), i64::from(r.i32()?)) };
        r.u32()?;
        if from < 0 {
            // Nothing for a while first.
            t.late = t.late.saturating_add(long);
        } else {
            // (Only the first stretch: a film cut up in place plays through.)
            t.from = from;
            break;
        }
    }
    Some(())
}

/// `stsd`: how it's written, and what its decoder has to know.
fn describe(b: &[u8], t: &mut Raw) -> Option<()> {
    let (kind, e) = boxes(b.get(8..)?).next()?;
    if t.kind == *b"vide" {
        let mut r = Rd(e);
        r.take(24)?;
        t.size = (u32::from(r.u16()?), u32::from(r.u16()?));
        let more = e.get(78..).unwrap_or(&[]);
        let (codec, setup) = match &kind {
            b"avc1" | b"avc3" => (Codec::H264, find(more, b"avcC")),
            b"hvc1" | b"hev1" | b"dvh1" | b"dvhe" => (Codec::Hevc, find(more, b"hvcC")),
            b"av01" => (Codec::Av1, find(more, b"av1C")),
            b"vp09" => (Codec::Vp9, find(more, b"vpcC")),
            other => (Codec::Other(*other), Some(&[][..])),
        };
        t.codec = Some(codec);
        t.setup = setup.map(<[u8]>::to_vec).unwrap_or_default();
        if let Some(c) = find(more, b"colr") {
            let mut r = Rd(c);
            let how = r.take(4)?;
            if how == b"nclx" || how == b"nclc" {
                r.take(4)?;
                t.matrix = r.u16();
                t.full_range = how == b"nclx" && r.u8().is_some_and(|f| f & 0x80 != 0);
            }
        }
        return Some(());
    }
    // A sound's: QuickTime's has more in its head in its later versions.
    let mut r = Rd(e);
    r.take(8)?;
    let version = r.u16()?;
    r.take(6)?;
    t.channels = r.u16()?;
    r.take(6)?;
    t.rate = r.u32()? >> 16;
    let more = e.get(28 + match version { 1 => 16, 2 => 36, _ => 0 }..).unwrap_or(&[]);
    let esds = find(more, b"esds").or_else(|| find(more, b"wave").and_then(|w| find(w, b"esds")));
    let (codec, setup) = match &kind {
        b"mp4a" => match esds.and_then(stream) {
            Some((0x40 | 0x66..=0x68, s)) => (Codec::Aac, s),
            Some((0x69 | 0x6b, _)) => (Codec::Mp3, Vec::new()),
            _ => (Codec::Other(kind), Vec::new()),
        },
        b".mp3" => (Codec::Mp3, Vec::new()),
        b"Opus" => (Codec::Opus, find(more, b"dOps").map(<[u8]>::to_vec).unwrap_or_default()),
        _ => (Codec::Other(kind), Vec::new()),
    };
    (t.codec, t.setup) = (Some(codec), setup);
    Some(())
}

/// `esds`: what kind of stream it is, and its decoder's few bytes.
fn stream(b: &[u8]) -> Option<(u8, Vec<u8>)> {
    fn next<'a>(r: &mut Rd<'a>) -> Option<(u8, Rd<'a>)> {
        let tag = r.u8()?;
        let mut n = 0usize;
        for _ in 0..4 {
            let b = r.u8()?;
            n = (n << 7) | usize::from(b & 0x7f);
            if b & 0x80 == 0 {
                break;
            }
        }
        Some((tag, Rd(r.take(n.min(r.0.len()))?)))
    }
    let mut r = Rd(b);
    r.full()?;
    let (3, mut es) = next(&mut r)? else { return None };
    es.u16()?;
    let flags = es.u8()?;
    if flags & 0x80 != 0 {
        es.u16()?;
    }
    if flags & 0x40 != 0 {
        let n = es.u8()?;
        es.take(n.into())?;
    }
    if flags & 0x20 != 0 {
        es.u16()?;
    }
    while let Some((tag, mut d)) = next(&mut es) {
        if tag == 4 {
            let kind = d.u8()?;
            d.take(12)?;
            while let Some((tag, s)) = next(&mut d) {
                if tag == 5 {
                    return Some((kind, s.0.to_vec()));
                }
            }
            return Some((kind, Vec::new()));
        }
    }
    None
}

/// Where each piece is and when, from the tables of an index that has them all.
fn pieces(stbl: &[u8], t: &mut Raw, left: &mut Left) -> Option<()> {
    // How long each is.
    let mut lens: Vec<u32> = Vec::new();
    if let Some(b) = find(stbl, b"stsz") {
        let mut r = Rd(b);
        r.full()?;
        let same = r.u32()?;
        if same > 0 {
            let n = r.u32()? as usize;
            left.take(&t.kind, n, u64::from(same).checked_mul(n as u64)?)?;
            lens = vec![same; n];
        } else {
            let n = r.count(4)?;
            lens.reserve_exact(n);
            for _ in 0..n {
                lens.push(r.u32()?);
            }
            left.take(&t.kind, n, lens.iter().map(|l| u64::from(*l)).sum())?;
        }
    } else if let Some(b) = find(stbl, b"stz2") {
        let mut r = Rd(b);
        r.full()?;
        let bits = r.u32()? & 0xff;
        let n = r.u32()? as usize;
        if n > MAX_PIECES {
            return None;
        }
        match bits {
            16 => for _ in 0..n { lens.push(r.u16()?.into()) },
            8 => for _ in 0..n { lens.push(r.u8()?.into()) },
            4 => for i in 0..n.div_ceil(2) {
                let b = r.u8()?;
                lens.push((b >> 4).into());
                if 2 * i + 1 < n {
                    lens.push((b & 15).into());
                }
            },
            _ => return None,
        }
        left.take(&t.kind, n, lens.iter().map(|l| u64::from(*l)).sum())?;
    }
    let n = lens.len();
    if n == 0 {
        return Some(());
    }
    // Where each run of them starts.
    let mut chunks: Vec<u64> = Vec::new();
    if let Some(b) = find(stbl, b"stco") {
        let mut r = Rd(b);
        r.full()?;
        for _ in 0..r.count(4)? {
            chunks.push(r.u32()?.into());
        }
    } else {
        let mut r = Rd(find(stbl, b"co64")?);
        r.full()?;
        for _ in 0..r.count(8)? {
            chunks.push(r.u64()?);
        }
    }
    // How many are in each run.
    let mut runs: Vec<(u32, u32)> = Vec::new();
    let mut r = Rd(find(stbl, b"stsc")?);
    r.full()?;
    for _ in 0..r.count(12)? {
        runs.push((r.u32()?, r.u32()?));
        r.u32()?;
    }
    // When each is decoded, and how much later it's shown.
    let mut times = Steps::of(find(stbl, b"stts")?, false)?;
    let mut later = find(stbl, b"ctts").and_then(|b| Steps::of(b, true));
    // Those that can be read by themselves (no list: all of them).
    let mut keys: Option<Vec<bool>> = None;
    if let Some(b) = find(stbl, b"stss") {
        let mut r = Rd(b);
        r.full()?;
        let mut k = vec![false; n];
        for _ in 0..r.count(4)? {
            if let Some(x) = (r.u32()? as usize).checked_sub(1).and_then(|i| k.get_mut(i)) {
                *x = true;
            }
        }
        keys = Some(k);
    }
    t.pieces.reserve_exact(n);
    let (mut i, mut now, mut run) = (0usize, 0i64, 0usize);
    'all: for (c, from) in chunks.iter().enumerate() {
        while runs.get(run + 1).is_some_and(|r| r.0 as usize <= c + 1) {
            run += 1;
        }
        let mut at = *from;
        for _ in 0..runs.get(run)?.1 {
            let Some(len) = lens.get(i).copied() else { break 'all };
            let shift = later.as_mut().map_or(0, Steps::next);
            t.pieces.push(Made { at, len, when: now.saturating_add(shift), key: keys.as_ref().is_none_or(|k| k[i]) });
            now = now.saturating_add(times.next());
            at = at.checked_add(len.into())?;
            i += 1;
        }
    }
    Some(())
}

/// A table of (how many, how much): how much for each, one after another.
struct Steps {
    runs: Vec<(u32, i64)>,
    at: usize,
    left: u32,
}

impl Steps {
    fn of(b: &[u8], signed: bool) -> Option<Steps> {
        let mut r = Rd(b);
        r.full()?;
        let n = r.count(8)?;
        let mut runs = Vec::with_capacity(n);
        for _ in 0..n {
            let (many, much) = (r.u32()?, r.u32()?);
            // (How much later it's shown is below 0 in some, whatever version the table says it is.)
            runs.push((many, if signed { i64::from(much as i32) } else { i64::from(much) }));
        }
        let left = runs.first().map_or(0, |r| r.0);
        Some(Steps { runs, at: 0, left })
    }

    fn next(&mut self) -> i64 {
        while self.left == 0 {
            self.at += 1;
            match self.runs.get(self.at) {
                Some(r) => self.left = r.0,
                None => return self.runs.last().map_or(0, |r| r.1),
            }
        }
        self.left -= 1;
        self.runs[self.at].1
    }
}

/// One `moof`: the pieces that follow it, added to their tracks. `at`: where it is in the file.
fn fragment(b: &[u8], at: u64, tracks: &mut [Raw], left: &mut Left) -> Option<()> {
    for (_, traf) in boxes(b).filter(|(k, _)| k == b"traf") {
        let mut r = Rd(find(traf, b"tfhd")?);
        let (_, flags) = r.full()?;
        let id = r.u32()?;
        let Some(t) = tracks.iter_mut().find(|t| t.id == id) else { continue };
        let base = if flags & 1 != 0 { r.u64()? } else { at };
        if flags & 2 != 0 {
            r.u32()?;
        }
        let mut each = t.each;
        if flags & 8 != 0 {
            each.long = r.u32()?;
        }
        if flags & 0x10 != 0 {
            each.len = r.u32()?;
        }
        if flags & 0x20 != 0 {
            each.flags = r.u32()?;
        }
        if let Some(d) = find(traf, b"tfdt") {
            let mut r = Rd(d);
            let (v, _) = r.full()?;
            t.now = if v == 1 { r.u64()? as i64 } else { i64::from(r.u32()?) };
        }
        let mut from = base;
        for (_, run) in boxes(traf).filter(|(k, _)| k == b"trun") {
            let mut r = Rd(run);
            let (_, flags) = r.full()?;
            let n = r.u32()? as usize;
            let entry = 4 * [0x100, 0x200, 0x400, 0x800].iter().filter(|f| flags & **f != 0).count();
            left.take(&t.kind, n, if flags & 0x200 == 0 { u64::from(each.len).checked_mul(n as u64)? } else { 0 })?;
            if flags & 1 != 0 {
                from = base.checked_add_signed(r.i32()?.into())?;
            }
            let first = if flags & 4 != 0 { Some(r.u32()?) } else { None };
            if n.checked_mul(entry)? > r.0.len() {
                return None;
            }
            for i in 0..n {
                let long = if flags & 0x100 != 0 { r.u32()? } else { each.long };
                let len = if flags & 0x200 != 0 { r.u32()? } else { each.len };
                if flags & 0x200 != 0 {
                    left.bytes = left.bytes.checked_sub(len.into())?;
                }
                let own = if flags & 0x400 != 0 { r.u32()? } else { first.filter(|_| i == 0).unwrap_or(each.flags) };
                let shift = if flags & 0x800 != 0 { i64::from(r.i32()?) } else { 0 };
                t.pieces.push(Made { at: from, len, when: t.now.saturating_add(shift), key: own & NOT_KEY == 0 });
                t.now = t.now.saturating_add(long.into());
                from = from.checked_add(len.into())?;
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box of `kind` around these.
    fn bx(kind: &[u8; 4], inside: &[&[u8]]) -> Vec<u8> {
        let n: usize = inside.iter().map(|b| b.len()).sum();
        let mut v = ((n + 8) as u32).to_be_bytes().to_vec();
        v.extend(kind);
        inside.iter().for_each(|b| v.extend(*b));
        v
    }

    fn be(v: &[u32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_be_bytes()).collect()
    }

    struct Mem(Vec<u8>);
    impl Bytes for Mem {
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
        fn read(&self, at: u64, n: usize) -> Result<Vec<u8>, Trouble> {
            self.0.get(at as usize..at as usize + n).map(<[u8]>::to_vec).ok_or_else(|| Trouble::Broken("past the end".into()))
        }
    }

    /// Four pictures in two runs, shown out of order, the first and third whole; with the index after them.
    fn small() -> Vec<u8> {
        let ftyp = bx(b"ftyp", &[b"isom", &be(&[0])]);
        let mdat = bx(b"mdat", &[&[7; 100]]);
        let tkhd = bx(b"tkhd", &[&be(&[1, 0, 0, 9, 0, 0, 0, 0, 0, 0]), &be(&[0, 0x10000, 0, 0xffff_0000, 0, 0, 0, 0, 0x4000_0000]), &be(&[640 << 16, 360 << 16])]);
        let mdhd = bx(b"mdhd", &[&be(&[0, 0, 0, 1000, 4000, 0])]);
        let hdlr = bx(b"hdlr", &[&be(&[0, 0]), b"vide", &[0; 13]]);
        let mut entry = vec![0u8; 78];
        entry[24..28].copy_from_slice(&[2, 128, 1, 104]);
        let avc1 = bx(b"avc1", &[&entry, &bx(b"avcC", &[&[1, 2, 3]]), &bx(b"colr", &[b"nclx", &[0, 1, 0, 1, 0, 6, 0x80]])]);
        let stbl = bx(b"stbl", &[
            &bx(b"stsd", &[&be(&[0, 1]), &avc1]),
            &bx(b"stts", &[&be(&[0, 1, 4, 100])]),
            &bx(b"ctts", &[&be(&[0, 3, 1, 100, 1, 200, 2, 100])]),
            &bx(b"stss", &[&be(&[0, 2, 1, 3])]),
            &bx(b"stsz", &[&be(&[0, 0, 4, 10, 20, 30, 40])]),
            &bx(b"stsc", &[&be(&[0, 2, 1, 3, 1, 2, 1, 1])]),
            &bx(b"stco", &[&be(&[0, 2, 24, 84])]),
        ]);
        let edts = bx(b"edts", &[&bx(b"elst", &[&be(&[0, 2, 500, 0xffff_ffff, 0x10000, 400, 100, 0x10000])])]);
        let trak = bx(b"trak", &[&tkhd, &edts, &bx(b"mdia", &[&mdhd, &hdlr, &bx(b"minf", &[&stbl])])]);
        let mvhd = bx(b"mvhd", &[&be(&[0, 0, 0, 1000, 4000])]);
        [ftyp, mdat, bx(b"moov", &[&mvhd, &trak])].concat()
    }

    /// A film whose edits start past its last picture is no less than nothing long. (An arrow pressed in its full
    /// screen took Pyr down when it was.)
    #[test]
    fn a_film_is_never_less_than_nothing_long() {
        let mut b = small();
        // (Its edit: from 100 of its own time. Now from 100,000.)
        let edit = be(&[400, 100, 0x10000]);
        let at = b.windows(edit.len()).position(|w| w == edit).unwrap() + 4;
        b[at..at + 4].copy_from_slice(&100_000u32.to_be_bytes());
        let f = read(&Mem(b)).unwrap();
        assert!(f.picture.unwrap().pieces.iter().all(|p| p.when < 0));
        assert_eq!(f.length, 0);
    }

    #[test]
    fn a_films_pieces_are_where_and_when_it_says() {
        let f = read(&Mem(small())).unwrap();
        let t = f.picture.unwrap();
        assert_eq!((t.codec, t.setup.as_slice(), t.size, t.shown, t.turn), (Codec::H264, &[1u8, 2, 3][..], (640, 360), (640, 360), 1));
        assert_eq!((t.matrix, t.full_range), (Some(6), true));
        // (Half a second in, as its edits say, and from 100 of its own time.)
        let p: Vec<_> = t.pieces.iter().map(|p| (p.at, p.len, p.when / 1000, p.key)).collect();
        assert_eq!(p, [(24, 10, 500, true), (34, 20, 700, false), (54, 30, 700, true), (84, 40, 800, false)]);
        assert_eq!(f.length, 900_000);
        assert!(f.sound.is_none());
    }

    /// A film of `n` tracks, each claiming `many` pieces of `len` bytes, in a few hundred bytes of its own.
    fn claiming(n: usize, many: u32, len: u32) -> Vec<u8> {
        let tkhd = bx(b"tkhd", &[&be(&[1, 0, 0, 9, 0, 0, 0, 0, 0, 0]), &[0; 36], &be(&[640 << 16, 360 << 16])]);
        let mdhd = bx(b"mdhd", &[&be(&[0, 0, 0, 1000, 4000, 0])]);
        let hdlr = bx(b"hdlr", &[&be(&[0, 0]), b"vide", &[0; 13]]);
        let avc1 = bx(b"avc1", &[&[0; 78], &bx(b"avcC", &[&[1, 2, 3]])]);
        let stbl = bx(b"stbl", &[
            &bx(b"stsd", &[&be(&[0, 1]), &avc1]),
            &bx(b"stts", &[&be(&[0, 1, many, 100])]),
            &bx(b"stsz", &[&be(&[0, len, many])]),
            &bx(b"stsc", &[&be(&[0, 1, 1, many, 1])]),
            &bx(b"stco", &[&be(&[0, 1, 24])]),
        ]);
        let trak = bx(b"trak", &[&tkhd, &bx(b"mdia", &[&mdhd, &hdlr, &bx(b"minf", &[&stbl])])]);
        let traks: Vec<&[u8]> = (0..n).map(|_| trak.as_slice()).collect();
        [bx(b"ftyp", &[b"isom", &be(&[0])]), bx(b"mdat", &[&[7; 2000]]), bx(b"moov", &traks)].concat()
    }

    /// What a film says it has is no more than there's room for in it. (A file of 33 KB with a hundred tracks, each
    /// of 6 million pieces, took 14 GB to open, and Pyr with it, as soon as it was on the screen.)
    #[test]
    fn a_film_cant_claim_more_than_there_is_of_it() {
        for (n, many, len) in [(100, 6_000_000, 1), (100, 6_000_000, 0), (1, 2_900_000, 4000), (40, 2_000_000, 1), (3, u32::MAX, 1), (1, u32::MAX, u32::MAX)] {
            let b = claiming(n, many, len);
            assert!(b.len() < 70_000);
            let t = std::time::Instant::now();
            let got = read(&Mem(b)).ok().and_then(|f| f.picture).map_or(0, |t| t.pieces.len());
            assert!(got < 200_000 && t.elapsed().as_secs() < 5, "{n} of {many} by {len}: {got} pieces in {:?}", t.elapsed());
        }
        // (And one that says what's true is believed.)
        assert_eq!(read(&Mem(claiming(2, 100, 20))).unwrap().picture.unwrap().pieces.len(), 100);
        // A piece longer than any picture is, in a file that's as long as it says: not opened.
        struct Long(Vec<u8>);
        impl Bytes for Long {
            fn len(&self) -> u64 {
                1 << 31
            }
            fn read(&self, at: u64, n: usize) -> Result<Vec<u8>, Trouble> {
                Ok((at..at + n as u64).map(|i| self.0.get(i as usize).copied().unwrap_or(0)).collect())
            }
        }
        assert!(matches!(read(&Long(claiming(1, 2, 90 << 20))), Err(Trouble::Broken(w)) if w.contains("too big")));
    }

    /// Cut anywhere, or with any byte changed, it's an error or a film: never a panic, nor forever.
    #[test]
    fn a_broken_film_is_only_that() {
        let whole = small();
        for n in 0..whole.len() {
            let _ = read(&Mem(whole[..n].to_vec()));
        }
        for i in 0..whole.len() {
            for v in [0u8, 1, 0x7f, 0xff] {
                let mut b = whole.clone();
                b[i] = v;
                let _ = read(&Mem(b));
            }
        }
        assert!(matches!(read(&Mem(b"RIFF....WAVEfmt ".to_vec())), Err(Trouble::Broken(_))));
        assert!(matches!(read(&Mem(whole[..140].to_vec())), Err(Trouble::Broken(w)) if w.contains("wasn't finished") || w.contains("cut short")));
    }
}
