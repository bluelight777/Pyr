//! A film's pictures, decoded: by Windows' own decoders on Windows (`media`: on the graphics card where
//! it can), and by the PC's ffmpeg on Linux (`lavc`), both of which know more kinds than H.264. Where there's
//! neither, by OpenH264, which Pyr carries for screen shares. (That one's slow for a film, 90 pictures a
//! second at 1080p where ffmpeg makes ten times that, and it rounds the pictures made from two others a
//! little off: nobody sees it, but it isn't exact. It's good for a card's one picture.)

use std::collections::VecDeque;
use std::ptr::null_mut;

use openh264_sys2::{DECODER_OPTION_NUM_OF_FRAMES_REMAINING_IN_BUFFER, SBufferInfo};

use super::Trouble;
use super::mp4::{Codec, Track};
use crate::state::{Colors, Pixels, VideoFrame};

/// A picture as it was decoded: its brightness, then its two colors, a byte for each four.
pub struct Picture {
    /// When it's shown, in millionths of a second.
    pub when: i64,
    pub width: u32,
    pub height: u32,
    pub i420: Vec<u8>,
}

/// Bigger than this isn't played (8K's as big as it goes).
const MOST: usize = 8192;
/// Room of pictures shown already that's kept for the next ones, at the most.
pub(super) const SPARE: usize = 2;

pub struct Decoder {
    how: How,
    nals: Option<Nals>,
    /// Done, in the order they're shown.
    out: VecDeque<Picture>,
    /// Room of pictures shown already, for the next ones.
    spare: Vec<Vec<u8>>,
    /// A piece as the decoder wants it.
    piece: Vec<u8>,
}

enum How {
    Open(Open),
    #[cfg(windows)]
    Media(super::media::Pictures),
    #[cfg(target_os = "linux")]
    Lavc(super::lavc::Pictures),
}

impl Decoder {
    /// For the pictures of `track`; `one`: only one of them's wanted (its card's picture), so nothing's
    /// set up for a whole film if it can be done without.
    pub fn new(track: &Track, one: bool) -> Result<Decoder, Trouble> {
        let nals = match track.codec {
            Codec::H264 => Some(Nals::avc(&track.setup).ok_or_else(|| Trouble::Broken("its picture's settings don't add up".into()))?),
            Codec::Hevc => Some(Nals::hevc(&track.setup).ok_or_else(|| Trouble::Broken("its picture's settings don't add up".into()))?),
            _ => None,
        };
        if track.size.0 as usize > MOST || track.size.1 as usize > MOST {
            return Err(Trouble::Cant(format!("A {} by {}", track.size.0, track.size.1)));
        }
        let made = |how| Decoder { how, nals: None, out: VecDeque::new(), spare: Vec::new(), piece: Vec::new() };
        #[cfg(windows)]
        let system = || super::media::Pictures::new(track, nals.as_ref().map_or(&[], |n| &n.sets)).map(How::Media).map_err(|e| format!("{e:#}"));
        #[cfg(target_os = "linux")]
        let system = || super::lavc::Pictures::new(track).map(How::Lavc);
        #[cfg(not(any(windows, target_os = "linux")))]
        let system = || Err::<How, String>("no decoder of the system's here".into());
        let mut d = if one && Open::can(track) {
            made(How::Open(Open::new().map_err(Trouble::Broken)?))
        } else {
            match system() {
                Ok(how) => made(how),
                Err(e) if Open::can(track) => {
                    tracing::info!("a film's pictures are decoded by OpenH264: {e}");
                    made(How::Open(Open::new().map_err(Trouble::Broken)?))
                }
                Err(e) => {
                    tracing::info!("a film can't be played here: {e}");
                    return Err(Trouble::Cant(name(track)));
                }
            }
        };
        d.nals = nals;
        Ok(d)
    }

    /// The next piece of the film, in the order they're in it. Pictures shown before `from` aren't wanted:
    /// they're only decoded, for the ones after them.
    pub fn push(&mut self, piece: &[u8], when: i64, key: bool, from: i64) -> Result<(), String> {
        let piece = match &self.nals {
            Some(n) => {
                self.piece.clear();
                n.write(piece, key, &mut self.piece).ok_or("a picture in it is cut short")?;
                &self.piece
            }
            None => piece,
        };
        let mut into = Into { out: &mut self.out, spare: &mut self.spare, from };
        match &mut self.how {
            How::Open(o) => o.push(piece, when, &mut into),
            #[cfg(windows)]
            How::Media(m) => m.push(piece, when, key, &mut into).map_err(|e| format!("{e:#}")),
            #[cfg(target_os = "linux")]
            How::Lavc(l) => l.push(piece, when, &mut into),
        }
    }

    /// The next one that's done, in the order they're shown.
    pub fn take(&mut self) -> Option<Picture> {
        self.out.pop_front()
    }

    /// There are no more pieces: what it's still holding comes out.
    pub fn finish(&mut self, from: i64) {
        let mut into = Into { out: &mut self.out, spare: &mut self.spare, from };
        match &mut self.how {
            How::Open(o) => o.finish(&mut into),
            #[cfg(windows)]
            How::Media(m) => {
                if let Err(e) = m.finish(&mut into) {
                    tracing::info!("the end of a film didn't come out: {e:#}");
                }
            }
            #[cfg(target_os = "linux")]
            How::Lavc(l) => l.finish(&mut into),
        }
    }

    /// The next piece is from somewhere else in the film: what it's holding goes.
    pub fn reset(&mut self) -> Result<(), String> {
        self.out.clear();
        match &mut self.how {
            How::Open(o) => *o = Open::new()?,
            #[cfg(windows)]
            How::Media(m) => m.reset().map_err(|e| format!("{e:#}"))?,
            #[cfg(target_os = "linux")]
            How::Lavc(l) => l.reset(),
        }
        Ok(())
    }

    /// It went wrong: the other way from now on, if there's one (from a whole picture).
    pub fn other_way(&mut self, track: &Track) -> bool {
        if matches!(self.how, How::Open(_)) || !Open::can(track) {
            return false;
        }
        let Ok(o) = Open::new() else { return false };
        self.how = How::Open(o);
        self.out.clear();
        true
    }

    /// Room for the next pictures: one's that nobody shows any more.
    pub fn reuse(&mut self, room: Vec<u8>) {
        if self.spare.len() < SPARE {
            self.spare.push(room);
        }
    }

    /// Which decoder it is, for the log and the trials.
    pub fn name(&self) -> String {
        match &self.how {
            How::Open(_) => "OpenH264".into(),
            #[cfg(windows)]
            How::Media(m) => m.name(),
            #[cfg(target_os = "linux")]
            How::Lavc(l) => l.name(),
        }
    }
}

/// What kind of video it is, to say it can't be played.
fn name(track: &Track) -> String {
    match (track.codec, track.setup.get(1)) {
        (Codec::H264, Some(110)) => "10-bit H.264".into(),
        (Codec::H264, Some(122 | 244)) => "Professional H.264".into(),
        (c, _) => c.name(),
    }
}

/// Where pictures go as they're done.
pub(super) struct Into<'a> {
    out: &'a mut VecDeque<Picture>,
    spare: &'a mut Vec<Vec<u8>>,
    from: i64,
}

impl Into<'_> {
    pub fn wanted(&self, when: i64) -> bool {
        when >= self.from
    }

    /// Room for `n` bytes.
    pub fn room(&mut self, n: usize) -> Vec<u8> {
        let mut v = self.spare.pop().unwrap_or_default();
        v.clear();
        v.reserve_exact(n);
        v
    }

    pub fn put(&mut self, p: Picture) {
        self.out.push_back(p);
    }
}

// ------------------------------------------------------------------ the pieces

/// H.264 and HEVC pieces in a film each start with how long they are; decoders want a mark before each
/// instead (Annex B), and the settings the film has only once, before every picture that can be read by
/// itself.
struct Nals {
    /// How many bytes say how long one is.
    size: usize,
    sets: Vec<u8>,
}

const MARK: [u8; 4] = [0, 0, 0, 1];

impl Nals {
    fn avc(c: &[u8]) -> Option<Nals> {
        let size = usize::from(c.get(4)? & 3) + 1;
        let mut sets = Vec::new();
        let mut at = 5;
        for mask in [0x1f, 0xff] {
            let n = c.get(at)? & mask;
            at += 1;
            for _ in 0..n {
                at = set(c, at, &mut sets)?;
            }
        }
        (!sets.is_empty()).then_some(Nals { size, sets })
    }

    fn hevc(c: &[u8]) -> Option<Nals> {
        let size = usize::from(c.get(21)? & 3) + 1;
        let mut sets = Vec::new();
        let mut at = 23;
        for _ in 0..*c.get(22)? {
            let n = u16::from_be_bytes([*c.get(at + 1)?, *c.get(at + 2)?]);
            at += 3;
            for _ in 0..n {
                at = set(c, at, &mut sets)?;
            }
        }
        Some(Nals { size, sets })
    }

    fn write(&self, piece: &[u8], key: bool, out: &mut Vec<u8>) -> Option<()> {
        if key {
            out.extend_from_slice(&self.sets);
        }
        let mut rest = piece;
        while rest.len() > self.size {
            let n = rest[..self.size].iter().fold(0usize, |n, b| (n << 8) | usize::from(*b));
            let nal = rest.get(self.size..self.size.checked_add(n)?)?;
            out.extend_from_slice(&MARK);
            out.extend_from_slice(nal);
            rest = &rest[self.size + n..];
        }
        Some(())
    }
}

/// One of the settings (how long it is in two bytes, then it), written out: where the next is.
fn set(c: &[u8], at: usize, out: &mut Vec<u8>) -> Option<usize> {
    let n = usize::from(u16::from_be_bytes([*c.get(at)?, *c.get(at + 1)?]));
    out.extend_from_slice(&MARK);
    out.extend_from_slice(c.get(at + 2..at + 2 + n)?);
    Some(at + 2 + n)
}

// ------------------------------------------------------------------ OpenH264

/// Times go into decoders this much later: none's below 0 then.
pub(super) const LATER: i64 = 100_000_000;

struct Open {
    dec: openh264::decoder::Decoder,
    /// Pieces in a row it couldn't make anything of.
    bad: u32,
}

impl Open {
    /// Whether it knows how: H.264 as recorders and phones write it (8 bits, a color for four pixels).
    fn can(track: &Track) -> bool {
        track.codec == Codec::H264 && matches!(track.setup.get(1), Some(66 | 77 | 88 | 100))
    }

    fn new() -> Result<Open, String> {
        Ok(Open { dec: openh264::decoder::Decoder::new().map_err(|e| e.to_string())?, bad: 0 })
    }

    fn push(&mut self, piece: &[u8], when: i64, into: &mut Into) -> Result<(), String> {
        let mut planes = [null_mut::<u8>(); 3];
        let mut info = SBufferInfo { uiInBsTimeStamp: (when + LATER) as u64, ..Default::default() };
        // SAFETY: the piece outlives the call, and the planes are read before the decoder's called again.
        let state = unsafe { self.dec.raw_api().decode_frame_no_delay(piece.as_ptr(), piece.len() as i32, (&raw mut planes).cast(), &raw mut info) };
        if info.iBufferStatus == 1 {
            self.bad = 0;
            return out(planes, &info, into);
        }
        // (It holds pictures back that others come before: nothing's wrong. But one after another that it
        // can't read is.)
        if state != 0 {
            self.bad += 1;
            if self.bad > 60 {
                return Err("its pictures can't be read".into());
            }
        }
        Ok(())
    }

    fn finish(&mut self, into: &mut Into) {
        loop {
            let mut left = 0i32;
            let mut planes = [null_mut::<u8>(); 3];
            let mut info = SBufferInfo::default();
            // SAFETY: as above.
            unsafe {
                let api = self.dec.raw_api();
                api.get_option(DECODER_OPTION_NUM_OF_FRAMES_REMAINING_IN_BUFFER, (&raw mut left).cast());
                if left <= 0 {
                    return;
                }
                api.flush_frame((&raw mut planes).cast(), &raw mut info);
            }
            if info.iBufferStatus != 1 || out(planes, &info, into).is_err() {
                return;
            }
        }
    }
}

/// A picture the decoder made, out of its own memory.
fn out(planes: [*mut u8; 3], info: &SBufferInfo, into: &mut Into) -> Result<(), String> {
    let when = info.uiOutYuvTimeStamp as i64 - LATER;
    if !into.wanted(when) || planes.iter().any(|p| p.is_null()) {
        return Ok(());
    }
    // SAFETY: the status said there's a picture: this is the part of it that's filled in then.
    let b = unsafe { info.UsrData.sSystemBuffer };
    let (w, h) = (b.iWidth.max(0) as usize, b.iHeight.max(0) as usize);
    if w == 0 || h == 0 || w > MOST || h > MOST || b.iStride[0] < w as i32 || b.iStride[1] < w.div_ceil(2) as i32 {
        return Err(format!("a picture of {w} by {h}"));
    }
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let mut i420 = into.room(w * h + 2 * cw * ch);
    for (p, stride, w, h) in [(planes[0], b.iStride[0], w, h), (planes[1], b.iStride[1], cw, ch), (planes[2], b.iStride[1], cw, ch)] {
        for y in 0..h {
            // SAFETY: each plane has `h` rows of `stride` bytes, at least `w` (checked above).
            i420.extend_from_slice(unsafe { std::slice::from_raw_parts(p.add(y * stride as usize), w) });
        }
    }
    into.put(Picture { when, width: w as u32, height: h as u32, i420 });
    Ok(())
}

// ------------------------------------------------------------------ as they're shown

/// How a track's colors add up. (Where it doesn't say: as every player takes it, by its size.)
pub fn colors(track: &Track) -> Colors {
    let hd = match track.matrix {
        Some(1 | 9 | 10) => true,
        Some(4..=7) => false,
        _ => track.size.0.max(track.size.1) >= 1280 || track.size.0.min(track.size.1) >= 720,
    };
    Colors { hd, full: track.full_range }
}

/// A picture made smaller, at most `side` across (by whole steps: each pixel's what was in its place).
pub fn smaller(p: Picture, side: u32, colors: Colors) -> VideoFrame {
    let step = p.width.max(p.height).div_ceil(side.max(1)).max(1) as usize;
    let (w, h) = (p.width as usize, p.height as usize);
    if step == 1 {
        return VideoFrame { width: p.width, height: p.height, pixels: Pixels::I420(p.i420), colors, generation: 0 };
    }
    let (nw, nh) = ((w / step).max(1), (h / step).max(1));
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let (ncw, nch) = (nw.div_ceil(2), nh.div_ceil(2));
    let mut all = Vec::with_capacity(nw * nh + 2 * ncw * nch);
    let mut plane = |from: usize, w: usize, h: usize, nw: usize, nh: usize| {
        let src = &p.i420[from..from + w * h];
        for y in 0..nh {
            for x in 0..nw {
                let (x0, y0) = ((x * step).min(w - 1), (y * step).min(h - 1));
                let (x1, y1) = ((x0 + step).min(w), (y0 + step).min(h));
                let sum: u32 = (y0..y1).map(|y| src[y * w + x0..y * w + x1].iter().map(|v| u32::from(*v)).sum::<u32>()).sum();
                let n = ((x1 - x0) * (y1 - y0)) as u32;
                all.push(((sum + n / 2) / n) as u8);
            }
        }
    };
    plane(0, w, h, nw, nh);
    plane(w * h, cw, ch, ncw, nch);
    plane(w * h + cw * ch, cw, ch, ncw, nch);
    VideoFrame { width: nw as u32, height: nh as u32, pixels: Pixels::I420(all), colors, generation: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_are_marked_as_decoders_want_them() {
        // Two settings and one, lengths in four bytes.
        let c = [1, 100, 0, 40, 0xff, 0xe2, 0, 2, 7, 1, 0, 1, 7, 1, 0, 3, 8, 8, 8];
        let n = Nals::avc(&c).unwrap();
        assert_eq!(n.size, 4);
        assert_eq!(n.sets, [0, 0, 0, 1, 7, 1, 0, 0, 0, 1, 7, 0, 0, 0, 1, 8, 8, 8]);
        let piece = [0, 0, 0, 2, 5, 9, 0, 0, 0, 1, 6];
        let mut out = Vec::new();
        n.write(&piece, false, &mut out).unwrap();
        assert_eq!(out, [0, 0, 0, 1, 5, 9, 0, 0, 0, 1, 6]);
        out.clear();
        n.write(&piece, true, &mut out).unwrap();
        assert!(out.starts_with(&n.sets) && out.ends_with(&[0, 0, 0, 1, 6]));
        // Cut short, or nonsense: said, not guessed at.
        assert!(n.write(&[0, 0, 0, 9, 1], false, &mut Vec::new()).is_none());
        assert!((0..c.len()).all(|i| Nals::avc(&c[..i]).is_none()));
        assert!(Nals::hevc(&[0; 20]).is_none());
    }

    #[test]
    fn a_smaller_picture_is_the_same_one() {
        let (w, h) = (10u32, 6u32);
        let mut i420: Vec<u8> = (0..h).flat_map(|_| (0..w).map(|x| if x < 5 { 100 } else { 200 })).collect();
        i420.extend(vec![50; 15]);
        i420.extend(vec![60; 15]);
        let f = smaller(Picture { when: 0, width: w, height: h, i420 }, 5, Colors::default());
        assert_eq!((f.width, f.height), (5, 3));
        let [y, u, v] = f.planes().unwrap();
        assert_eq!(&y[..5], [100, 100, 150, 200, 200]);
        assert!(u.iter().all(|x| *x == 50) && v.iter().all(|x| *x == 60) && u.len() == 6);
    }
}
