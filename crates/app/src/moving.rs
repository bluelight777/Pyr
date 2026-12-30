//! Moving pictures' frames, kept packed (0.16.24).
//!
//! Every frame of a GIF used to be a texture of its own from the moment it was first seen: one of a
//! hundred frames at 480x270 took 50 MB of the graphics card, a chat of them hundreds, and a card
//! short of memory had to bring all of that back whenever Pyr's window was opened again. Now a moving
//! picture has two textures (its first frame, for when it's still, and the one it's at), and its frames
//! are kept about as small as the file they came in:
//!
//! - a GIF's as what the GIF itself has for each frame, its palette and a byte for every pixel that
//!   changes, packed with LZ4, which takes a tenth of what GIF's own packing does to undo;
//! - any other's (an animated WebP or PNG, or a GIF made smaller) as what's different from the frame
//!   before it, packed the same way.
//!
//! `Player` plays them, a frame after another, into one picture. The pictures are the same ones, to
//! the pixel (`the_same_pictures_as_before`).

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{Color32, ColorImage};

/// What a GIF does with a frame once it's been shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum After {
    /// It stays, and the next is drawn over it.
    Stays,
    /// Its place is cleared.
    Cleared,
    /// It goes back to what was there before it.
    Undone,
}

enum Packed {
    /// A GIF's frame: where it goes, its colors (a clear one: the pixel stays as it was), and a color's
    /// number for each pixel.
    Gif { at: [usize; 2], size: [usize; 2], colors: Box<[Color32]>, pixels: Box<[u8]>, after: After },
    /// What's different from the frame before (XOR).
    Changes(Box<[u8]>),
}

impl Packed {
    fn bytes(&self) -> usize {
        std::mem::size_of::<Packed>()
            + match self {
                Packed::Gif { colors, pixels, .. } => colors.len() * 4 + pixels.len(),
                Packed::Changes(b) => b.len(),
            }
    }
}

/// A moving picture's frames.
pub struct Frames {
    pub size: [usize; 2],
    frames: Vec<(Packed, Duration)>,
    pub total: Duration,
    /// What they take in memory.
    pub bytes: usize,
}

impl Frames {
    fn new(size: [usize; 2]) -> Frames {
        Frames { size, frames: Vec::new(), total: Duration::ZERO, bytes: 0 }
    }

    fn push(&mut self, p: Packed, shows: Duration) {
        self.bytes += p.bytes();
        self.total += shows;
        self.frames.push((p, shows));
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// How long frame `i` shows.
    pub fn shows(&self, i: usize) -> Duration {
        self.frames[i].1
    }

    /// Which frame shows `t` seconds in (they loop), and for how much longer.
    pub fn at(&self, t: f64) -> (usize, Duration) {
        if self.frames.len() < 2 || self.total.is_zero() {
            return (0, Duration::MAX);
        }
        let mut at = Duration::from_secs_f64(t.max(0.0) % self.total.as_secs_f64());
        for (i, (_, d)) in self.frames.iter().enumerate() {
            if at < *d {
                return (i, *d - at);
            }
            at -= *d;
        }
        (0, self.frames[0].1)
    }
}

/// Packs frames that come one after another as whole pictures (not a GIF's own).
pub struct Changes {
    frames: Frames,
    last: Vec<u8>,
}

impl Changes {
    pub fn new(size: [usize; 2]) -> Changes {
        Changes { frames: Frames::new(size), last: vec![0; size[0] * size[1] * 4] }
    }

    /// The next frame (the size said at the start), shown for `shows`.
    pub fn push(&mut self, img: &ColorImage, shows: Duration) {
        debug_assert_eq!(img.size, self.frames.size);
        let now: &[u8] = img.as_raw();
        for (l, n) in self.last.iter_mut().zip(now) {
            *l ^= *n;
        }
        self.frames.push(Packed::Changes(lz4_flex::block::compress(&self.last).into()), shows);
        self.last.copy_from_slice(now);
    }

    pub fn bytes(&self) -> usize {
        self.frames.bytes
    }

    pub fn done(self) -> Frames {
        self.frames
    }
}

/// How long a frame shows, from how long it says, in milliseconds. Browsers treat very short delays as
/// 100 ms; so do we.
pub fn shows(ms: u32) -> Duration {
    Duration::from_millis(if ms < 20 { 100 } else { ms as u64 })
}

/// A GIF's frames as it has them, `most` at the most (`None`: it's no GIF, or only one frame of one, or
/// it's bigger than `side` across or down, so its frames have to be made smaller one by one).
pub fn gif(bytes: &[u8], side: u32, most: usize) -> Option<Frames> {
    let mut o = gif::DecodeOptions::new();
    o.set_color_output(gif::ColorOutput::Indexed);
    o.set_memory_limit(gif::MemoryLimit::Bytes(std::num::NonZeroU64::new(64 << 20)?));
    let mut d = o.read_info(bytes).ok()?;
    let size = [d.width() as usize, d.height() as usize];
    if size[0].max(size[1]) > side as usize || size[0] * size[1] == 0 {
        return None;
    }
    let all = d.global_palette().map(<[u8]>::to_vec);
    let mut frames = Frames::new(size);
    // (One that breaks off part way plays as far as it goes, as in a browser.)
    while frames.len() < most {
        let Ok(Some(f)) = d.read_next_frame() else { break };
        let palette = f.palette.as_deref().or(all.as_deref()).unwrap_or_default();
        let mut colors: Vec<Color32> = palette.chunks_exact(3).map(|c| Color32::from_rgb(c[0], c[1], c[2])).collect();
        if let Some(c) = f.transparent.and_then(|t| colors.get_mut(t as usize)) {
            *c = Color32::TRANSPARENT;
        }
        let after = match f.dispose {
            gif::DisposalMethod::Any | gif::DisposalMethod::Keep => After::Stays,
            gif::DisposalMethod::Background => After::Cleared,
            gif::DisposalMethod::Previous => After::Undone,
        };
        let wh = [f.width as usize, f.height as usize];
        if f.buffer.len() != wh[0] * wh[1] {
            break;
        }
        let pixels = lz4_flex::block::compress(&f.buffer).into();
        frames.push(Packed::Gif { at: [f.left as usize, f.top as usize], size: wh, colors: colors.into(), pixels, after }, shows(f.delay as u32 * 10));
    }
    (frames.len() > 1).then_some(frames)
}

/// Unpacks `b` into all of `room`.
fn unpack(b: &[u8], room: &mut [u8]) -> bool {
    lz4_flex::block::decompress_into(b, room).is_ok_and(|n| n == room.len())
}

/// Plays a picture's frames: the one it's at, unpacked.
pub struct Player {
    /// The frame `now` is, and what the next is drawn over (when that isn't the same picture).
    at: Option<usize>,
    /// (Shared with egui till it's on its way to the graphics card: written over in place after.)
    now: Arc<ColorImage>,
    under: Option<Vec<Color32>>,
    /// Room to unpack into.
    room: Vec<u8>,
}

impl Default for Player {
    fn default() -> Player {
        Player { at: None, now: Default::default(), under: None, room: Vec::new() }
    }
}

impl Player {
    /// The frame it's at.
    pub fn at(&self) -> Option<usize> {
        self.at
    }

    /// That frame.
    pub fn now(&self) -> Arc<ColorImage> {
        self.now.clone()
    }

    /// Goes to frame `i`: on from the one it's at, or from the start again. (`false`: that frame, or one
    /// before it, couldn't be unpacked.)
    pub fn go_to(&mut self, f: &Frames, i: usize) -> bool {
        if self.at == Some(i) {
            return true;
        }
        if self.at.is_none_or(|a| a > i) || self.now.size != f.size {
            self.now = Arc::new(ColorImage::filled(f.size, Color32::TRANSPARENT));
            (self.at, self.under) = (None, None);
        }
        for n in self.at.map_or(0, |a| a + 1)..=i {
            if !self.step(f, n) {
                (self.at, self.under) = (None, None);
                self.now = Default::default();
                return false;
            }
            self.at = Some(n);
        }
        true
    }

    fn step(&mut self, f: &Frames, n: usize) -> bool {
        let Some((p, _)) = f.frames.get(n) else { return false };
        let w = f.size[0];
        let now = Arc::make_mut(&mut self.now);
        match p {
            Packed::Changes(b) => {
                self.room.resize(f.size[0] * f.size[1] * 4, 0);
                if !unpack(b, &mut self.room) {
                    return false;
                }
                for (p, x) in now.as_raw_mut().iter_mut().zip(&self.room) {
                    *p ^= *x;
                }
            }
            Packed::Gif { at, size, colors, pixels, after } => {
                self.room.resize(size[0] * size[1], 0);
                if !unpack(pixels, &mut self.room) {
                    return false;
                }
                if let Some(u) = self.under.take() {
                    now.pixels = u;
                }
                if *after != After::Stays {
                    self.under = Some(now.pixels.clone());
                }
                // (A color past the end of the palette is as good as none.)
                let mut table = [Color32::TRANSPARENT; 256];
                table[..colors.len().min(256)].copy_from_slice(&colors[..colors.len().min(256)]);
                // Its rows, as much of each as is on the picture.
                let wide = size[0].min(w.saturating_sub(at[0]));
                let tall = if wide == 0 { 0 } else { size[1].min(f.size[1].saturating_sub(at[1])) };
                for y in 0..tall {
                    let to = (at[1] + y) * w + at[0];
                    let from = &self.room[y * size[0]..y * size[0] + wide];
                    for (p, i) in now.pixels[to..to + wide].iter_mut().zip(from) {
                        let c = table[*i as usize];
                        if c != Color32::TRANSPARENT {
                            *p = c;
                        }
                    }
                    if let (After::Cleared, Some(u)) = (after, &mut self.under) {
                        u[to..to + wide].fill(Color32::TRANSPARENT);
                    }
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::AnimationDecoder;

    /// A GIF of `n` frames that does everything one can: each frame a patch of its own (one of them past
    /// the picture's edge), its own palette or everyone's, see-through pixels, and what becomes of it in turn.
    fn odd_gif(w: u16, h: u16, n: usize) -> Vec<u8> {
        let mut out = Vec::new();
        let everyones: Vec<u8> = (0..32u8).flat_map(|i| [i * 8, 255 - i * 8, i * 3]).collect();
        let mut e = gif::Encoder::new(&mut out, w, h, &everyones).unwrap();
        e.set_repeat(gif::Repeat::Infinite).unwrap();
        let mut r = 0x2545_f491_4f6c_dd1du64;
        let mut roll = |most: u64| {
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            r % most
        };
        for i in 0..n {
            let whole = i == 0 || i % 5 == 4;
            let (fw, fh) = if whole { (w, h) } else { (1 + roll(w as u64) as u16, 1 + roll(h as u64) as u16) };
            let (left, top) = if whole { (0, 0) } else { (roll((w - fw) as u64 + 1) as u16, roll((h - fh) as u64 + 1) as u16) };
            let own = i % 3 == 1;
            let colors = if own { 200 } else { 32 };
            let mut f = gif::Frame { width: fw, height: fh, left, top, delay: roll(12) as u16, ..Default::default() };
            f.dispose = [gif::DisposalMethod::Keep, gif::DisposalMethod::Background, gif::DisposalMethod::Previous, gif::DisposalMethod::Any][i % 4];
            f.transparent = (i % 2 == 1).then_some(3);
            f.palette = own.then(|| (0..colors as u8).flat_map(|c| [c, c.wrapping_mul(7), 255 - c]).collect());
            // (Runs of a color, as pictures have, and see-through ones among them.)
            let mut c = 0;
            f.buffer = (0..fw as usize * fh as usize)
                .map(|k| {
                    if k % 7 == 0 {
                        c = if roll(4) == 0 { 3 } else { roll(colors) as u8 };
                    }
                    c
                })
                .collect::<Vec<u8>>()
                .into();
            e.write_frame(&f).unwrap();
        }
        drop(e);
        out
    }

    fn as_before(bytes: &[u8]) -> Vec<(ColorImage, Duration)> {
        let d = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)).unwrap();
        d.into_frames()
            .map(|f| {
                let f = f.unwrap();
                let (n, d) = f.delay().numer_denom_ms();
                let b = f.into_buffer();
                (ColorImage::from_rgba_unmultiplied([b.width() as usize, b.height() as usize], b.as_raw()), shows(n / d))
            })
            .collect()
    }

    /// Every frame is the one the picture library makes of it, which is what Pyr showed before, however
    /// it's come to: one after another, over and over, skipping some, or stepping back.
    #[test]
    fn the_same_pictures_as_before() {
        for (w, h, n) in [(64, 48, 24), (33, 7, 9), (1, 1, 3), (200, 120, 13)] {
            let bytes = odd_gif(w, h, n);
            let was = as_before(&bytes);
            let f = gif(&bytes, 640, 600).expect("it moves");
            assert_eq!((f.len(), f.size), (was.len(), [w as usize, h as usize]));
            assert_eq!(f.total, was.iter().map(|x| x.1).sum::<Duration>());
            let mut p = Player::default();
            let mut look = |i: usize| {
                assert!(p.go_to(&f, i));
                assert_eq!((p.at(), f.shows(i)), (Some(i), was[i].1));
                assert!(p.now.pixels == was[i].0.pixels, "{w}x{h}: frame {i} isn't as it was");
            };
            (0..n).chain(0..n).for_each(&mut look);
            [0, 2.min(n - 1), n - 1, 1, 1, n - 2, 0].into_iter().for_each(&mut look);
            // And packed as an animated WebP's or PNG's are.
            let mut c = Changes::new(f.size);
            was.iter().for_each(|(i, d)| c.push(i, *d));
            let c = c.done();
            let mut p = Player::default();
            for i in (0..n).chain([0, n - 1, 1.min(n - 1)]) {
                assert!(p.go_to(&c, i) && p.now.pixels == was[i].0.pixels, "{w}x{h}: frame {i}, from what's changed");
            }
        }
    }

    #[test]
    fn a_gifs_frames_take_about_what_its_file_does() {
        let bytes = odd_gif(400, 225, 40);
        let f = gif(&bytes, 640, 600).unwrap();
        let textures = 400 * 225 * 4 * 40;
        assert!(f.bytes < bytes.len() * 3 && f.bytes * 6 < textures, "{} bytes, of a file of {} and textures of {textures}", f.bytes, bytes.len());
    }

    #[test]
    fn which_frame_shows() {
        let mut c = Changes::new([1, 1]);
        for ms in [100, 50, 200] {
            c.push(&ColorImage::filled([1, 1], Color32::from_gray(ms as u8)), Duration::from_millis(ms));
        }
        let f = c.done();
        let ms = Duration::from_millis;
        assert_eq!(f.at(0.0), (0, ms(100)));
        assert_eq!(f.at(0.12), (1, ms(30)));
        assert_eq!(f.at(0.15), (2, ms(200)));
        assert_eq!(f.at(0.35 * 7.0 + 0.0001).0, 0, "they loop");
        assert_eq!(f.at(-3.0).0, 0);
        assert_eq!((shows(0), shows(10), shows(20), shows(40)), (ms(100), ms(100), ms(20), ms(40)));
    }

    /// What isn't a moving GIF, or is a broken or hostile one, is left for the usual way, or played as far
    /// as it goes; and nothing it says of itself makes the player write past the picture.
    #[test]
    fn odd_ones_dont_upset_it() {
        assert!(gif(b"not a picture", 640, 600).is_none());
        let still = odd_gif(8, 8, 1);
        assert!(gif(&still, 640, 600).is_none(), "one frame");
        let big = odd_gif(64, 48, 6);
        assert!(gif(&big, 63, 600).is_none(), "too big: made smaller elsewhere");
        assert_eq!(gif(&big, 64, 4).unwrap().len(), 4, "no more than are wanted");
        for cut in [big.len() / 3, big.len() / 2, big.len() - 9] {
            if let Some(f) = gif(&big[..cut], 640, 600) {
                let mut p = Player::default();
                assert!((0..f.len()).all(|i| p.go_to(&f, i)));
            }
        }
        // A frame that says it goes past the edge.
        let mut f = Frames::new([4, 4]);
        for at in [[0, 0], [2, 3], [4, 4], [9, 0]] {
            let pixels = lz4_flex::block::compress(&[1u8; 16]).into();
            f.push(Packed::Gif { at, size: [4, 4], colors: vec![Color32::BLACK, Color32::RED].into(), pixels, after: After::Cleared }, Duration::from_millis(100));
        }
        f.push(Packed::Changes(vec![1, 2, 3].into()), Duration::from_millis(100));
        let mut p = Player::default();
        assert!(p.go_to(&f, 3) && !p.go_to(&f, 4), "and one that won't unpack is said so");
        assert_eq!(p.at(), None);
        assert!(p.go_to(&f, 0));
    }
}
