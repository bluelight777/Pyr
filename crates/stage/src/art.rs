//! A game's pictures: read on threads of their own, made as big as they're drawn, and let go of with the game.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};

use egui::{ColorImage, Context, TextureHandle, TextureOptions, Vec2, vec2};

use crate::files::kept;

/// One, as it's read: how big it was made, and what it is.
type Made = Arc<Mutex<Option<Result<ColorImage, String>>>>;

enum Pic {
    /// It's being read; and the same in the size it was wanted in before, which does till then.
    Reading(Made, Option<TextureHandle>),
    Here(TextureHandle),
    Broken,
}

/// As big as its file has it.
const WHOLE: u32 = u32::MAX;

/// What a picture's to be made into as it's read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum How {
    AsItIs,
    /// Only how much of it is there, in white: for light in its shape.
    White,
}

pub struct Art {
    bytes: fn(&str) -> Option<&'static [u8]>,
    pics: HashMap<(&'static str, How), (u32, Pic)>,
    /// How big each was wanted at most: in the frame that's being drawn (which one that is), and in the one before it.
    wanted: HashMap<(&'static str, How), (u64, u32, u32)>,
}

/// What every machine has.
fn shared(name: &str) -> Option<&'static [u8]> {
    match name {
        // (A coin, struck with Pyr's fire, turning half round: eight pictures across and five down.)
        "coins" => Some(kept("coins.webp")),
        _ => None,
    }
}

impl Art {
    /// `bytes`: the game's files, by name.
    pub fn new(bytes: fn(&str) -> Option<&'static [u8]>) -> Art {
        Art { bytes, pics: HashMap::new(), wanted: HashMap::new() }
    }

    /// A picture, no wider than `wide` of the screen's own dots (0: as it is). `None` while it's being read, the first time; wanted in another size than it's here in, it's that one till the other's made.
    /// (Everything on the stage was gone for a moment, every time the window was made wider or a list beside it was opened.)
    ///
    /// (Dec 29) Wanted in two sizes by two that draw it, it's as big as the bigger one wants it, for both. (Fortune of Asgard's plate was read over and over, sixty times a second: once for the machine, and
    /// once for the sum that stands on it.)
    pub fn pic(&mut self, ctx: &Context, name: &'static str, how: How, wide: u32) -> Option<TextureHandle> {
        // (In steps: a window that's being pulled bigger doesn't make another at every size it comes by.)
        let wide = if wide == 0 { WHOLE } else { wide.div_ceil(256) * 256 };
        let frame = ctx.cumulative_frame_nr();
        let w = self.wanted.entry((name, how)).or_insert((frame, 0, 0));
        if w.0 != frame {
            *w = (frame, 0, w.1);
        }
        w.1 = w.1.max(wide);
        let wide = w.1.max(w.2);
        self.at(ctx, name, how, wide)
    }

    /// The same in that size, whatever size it's wanted in besides.
    fn at(&mut self, ctx: &Context, name: &'static str, how: How, wide: u32) -> Option<TextureHandle> {
        let key = (name, how);
        if let Some((w, p)) = self.pics.get_mut(&key) {
            let done = if let Pic::Reading(made, _) = p { made.lock().unwrap().take() } else { None };
            if let Some(done) = done {
                *p = match done {
                    Ok(img) => Pic::Here(ctx.load_texture(name, img, TextureOptions::LINEAR)),
                    Err(_) => Pic::Broken,
                };
            }
            match p {
                Pic::Here(t) if *w == wide => return Some(t.clone()),
                Pic::Broken => return None,
                Pic::Reading(_, was) => return was.clone(),
                // (Another size is wanted.)
                Pic::Here(_) => {}
            }
        }
        let was = if let Some((_, Pic::Here(t))) = self.pics.remove(&key) { Some(t) } else { None };
        let made: Made = Default::default();
        let (to, ctx2, file) = (made.clone(), ctx.clone(), (self.bytes)(name).or_else(|| shared(name)));
        std::thread::spawn(move || {
            let read = file.ok_or("an unknown picture".to_string()).and_then(|b| {
                let _turn = Turn::takes();
                // (Its machine's been left by the time it's its turn, or it's wanted in another size: nobody's waiting for it. The next machine's wait for their turn behind it.)
                if Arc::strong_count(&to) == 1 { Err("its page was left before its turn came".to_string()) } else { read(b, how, wide) }
            });
            *to.lock().unwrap() = Some(read);
            ctx2.request_repaint();
        });
        self.pics.insert(key, (wide, Pic::Reading(made, was.clone())));
        was
    }

    /// The same in whatever size it's here or being read; `wide` if nobody's asked for it yet. (There's one of each. Asked for in two sizes, it would be read over and over, and be there for neither.)
    pub fn any(&mut self, ctx: &Context, name: &'static str, how: How, wide: u32) -> Option<TextureHandle> {
        match self.pics.get(&(name, how)) {
            Some((w, _)) => self.at(ctx, name, how, *w),
            None => self.pic(ctx, name, how, wide),
        }
    }

    /// The same picture as big as it happens to be here, if it is.
    pub fn here(&self, name: &'static str, how: How) -> Option<TextureHandle> {
        self.pics.get(&(name, how)).and_then(|(_, p)| match p {
            Pic::Here(t) => Some(t.clone()),
            Pic::Reading(_, was) => was.clone(),
            Pic::Broken => None,
        })
    }

    /// None of them is on the graphics card any more: each is read again as it's next wanted.
    pub fn forgets(&mut self) {
        self.pics.clear();
        self.wanted.clear();
    }

    /// Whether all that were asked for are here.
    pub fn ready(&self) -> bool {
        self.pics.values().all(|(_, p)| !matches!(p, Pic::Reading(..)))
    }
}

/// So many are read at a time.
const AT_ONCE: usize = 4;

/// One of those that are being read: the next one waits till there's a place.
struct Turn;

static READING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

impl Turn {
    fn takes() -> Turn {
        let mut n = READING.0.lock().unwrap();
        while *n >= AT_ONCE {
            n = READING.1.wait(n).unwrap();
        }
        *n += 1;
        Turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *READING.0.lock().unwrap() -= 1;
        READING.1.notify_one();
    }
}

/// (Dec 29) A machine has up to nineteen pictures, and all of them are wanted at once. Read all at the same time, each of them whole and in full numbers, they were the better part of a gigabyte for a moment.
/// Now it's a few at a time, and each of those a row at a time.
fn read(b: &[u8], how: How, wide: u32) -> Result<ColorImage, String> {
    let im = image::load_from_memory_with_format(b, image::ImageFormat::WebP).map_err(|e| e.to_string())?.into_rgba8();
    let (w, h) = (im.width() as usize, im.height() as usize);
    let (dots, _) = im.as_raw().as_chunks::<4>();
    let dot = |p: &[u8; 4]| match how {
        How::AsItIs => {
            let a = p[3] as f32 / 255.0;
            [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, p[3] as f32]
        }
        How::White => [p[3] as f32; 4],
    };
    let (size, pixels) = if (wide as usize) < w {
        let to = (wide as usize, ((h * wide as usize) as f32 / w as f32).round().max(1.0) as usize);
        (to, smaller((w, h), to, |y, line| line.iter_mut().zip(&dots[y * w..][..w]).for_each(|(l, p)| *l = dot(p))))
    } else {
        ((w, h), dots.iter().map(|p| color(dot(p))).collect())
    };
    Ok(ColorImage { size: [size.0, size.1], source_size: vec2(size.0 as f32, size.1 as f32), pixels })
}

fn color(p: [f32; 4]) -> egui::Color32 {
    let [r, g, b, a] = p.map(|x| x.round().clamp(0.0, 255.0) as u8);
    egui::Color32::from_rgba_premultiplied(r, g, b, a)
}

/// Made smaller, each dot out of all it covers and a little of what's round that: it stays sharp, and nothing shimmers. (`row`: writes one of its rows, as the light it gives. No more of them are looked at at a
/// time than a row of the small one takes.)
fn smaller((w, h): (usize, usize), (tw, th): (usize, usize), row: impl Fn(usize, &mut [[f32; 4]])) -> Vec<egui::Color32> {
    // (Each way by itself: Lanczos, two lobes.)
    fn shares(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
        let k = from as f32 / to as f32;
        let wide = 2.0 * k.max(1.0);
        (0..to)
            .map(|i| {
                let c = (i as f32 + 0.5) * k - 0.5;
                let (a, b) = (((c - wide).ceil().max(0.0)) as usize, ((c + wide).floor().min(from as f32 - 1.0)) as usize);
                let mut ws: Vec<f32> = (a..=b)
                    .map(|j| {
                        let x = (j as f32 - c) / k.max(1.0) * std::f32::consts::PI;
                        if x.abs() < 1e-4 { 1.0 } else if x.abs() >= 2.0 * std::f32::consts::PI { 0.0 } else { (x.sin() / x) * ((x / 2.0).sin() / (x / 2.0)) }
                    })
                    .collect();
                let all: f32 = ws.iter().sum();
                ws.iter_mut().for_each(|w| *w /= all);
                (a, ws)
            })
            .collect()
    }
    let across = shares(w, tw);
    let mut out = Vec::with_capacity(tw * th);
    let (mut line, mut sum) = (vec![[0.0f32; 4]; w], vec![[0.0f32; 4]; tw]);
    // The rows that are looked at, as wide as they're to be: from which one on. And those that are done with.
    let (mut rows, mut first, mut done): (VecDeque<Vec<[f32; 4]>>, usize, Vec<Vec<[f32; 4]>>) = (VecDeque::new(), 0, Vec::new());
    for (a, ws) in shares(h, th) {
        while first < a {
            done.extend(rows.pop_front());
            first += 1;
        }
        while first + rows.len() < a + ws.len() {
            row(first + rows.len(), &mut line);
            let mut to = done.pop().unwrap_or_else(|| vec![[0.0; 4]; tw]);
            for (o, (a, ws)) in to.iter_mut().zip(&across) {
                *o = [0.0; 4];
                for (p, k) in line[*a..].iter().zip(ws) {
                    for c in 0..4 {
                        o[c] += p[c] * k;
                    }
                }
            }
            rows.push_back(to);
        }
        sum.fill([0.0; 4]);
        for (p, k) in rows.iter().zip(&ws) {
            for (o, p) in sum.iter_mut().zip(p) {
                for c in 0..4 {
                    o[c] += p[c] * k;
                }
            }
        }
        // (Never more colour than there's of it.)
        out.extend(sum.iter().map(|o| {
            let a = o[3].clamp(0.0, 255.0);
            color([o[0].clamp(0.0, a), o[1].clamp(0.0, a), o[2].clamp(0.0, a), a])
        }));
    }
    out
}

/// How big a texture is.
pub fn size(t: &TextureHandle) -> Vec2 {
    t.size_vec2()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As it was made before it was read a row at a time: all of it whole, one way and then the other.
    fn whole(b: &[u8], how: How, tw: usize) -> Vec<[u8; 4]> {
        let im = image::load_from_memory(b).unwrap().into_rgba8();
        let (w, h) = (im.width() as usize, im.height() as usize);
        let th = ((h * tw) as f32 / w as f32).round().max(1.0) as usize;
        let light = |p: &image::Rgba<u8>| {
            let a = p.0[3] as f64 / 255.0;
            if how == How::White { [p.0[3] as f64; 4] } else { [p.0[0] as f64 * a, p.0[1] as f64 * a, p.0[2] as f64 * a, p.0[3] as f64] }
        };
        let px: Vec<[f64; 4]> = im.pixels().map(light).collect();
        let share = |from: usize, to: usize, i: usize| -> Vec<(usize, f64)> {
            let k = from as f64 / to as f64;
            let c = (i as f64 + 0.5) * k - 0.5;
            let all: Vec<(usize, f64)> = (0..from)
                .filter(|j| (*j as f64 - c).abs() < 2.0 * k)
                .map(|j| {
                    let x = (j as f64 - c) / k * std::f64::consts::PI;
                    (j, if x.abs() < 1e-9 { 1.0 } else { x.sin() / x * (x / 2.0).sin() / (x / 2.0) })
                })
                .collect();
            let sum: f64 = all.iter().map(|a| a.1).sum();
            all.into_iter().map(|(j, x)| (j, x / sum)).collect()
        };
        let across: Vec<_> = (0..tw).map(|i| share(w, tw, i)).collect();
        let mid: Vec<[f64; 4]> = (0..h).flat_map(|y| across.iter().map(move |s| (y, s))).map(|(y, s)| std::array::from_fn(|c| s.iter().map(|(j, k)| px[y * w + j][c] * k).sum())).collect();
        (0..th)
            .flat_map(|y| {
                let s = share(h, th, y);
                let mid = &mid;
                (0..tw).map(move |x| {
                    let o: [f64; 4] = std::array::from_fn(|c| s.iter().map(|(j, k)| mid[j * tw + x][c] * k).sum());
                    let a = o[3].clamp(0.0, 255.0);
                    [o[0].clamp(0.0, a).round() as u8, o[1].clamp(0.0, a).round() as u8, o[2].clamp(0.0, a).round() as u8, a.round() as u8]
                })
            })
            .collect()
    }

    /// (Dec 29) Read a row at a time it's the same picture it was: made smaller, and as it is; in its colours, and only its shape.
    #[test]
    fn a_row_at_a_time_its_the_same_picture() {
        let b = crate::bluff::file("logo").unwrap();
        let im = image::load_from_memory(b).unwrap().into_rgba8();
        for (how, wide) in [(How::AsItIs, 512), (How::AsItIs, 256), (How::White, 256)] {
            let made = read(b, how, wide).unwrap();
            let was = whole(b, how, wide as usize);
            assert_eq!((made.size[0], made.pixels.len()), (wide as usize, was.len()));
            let off = made.pixels.iter().zip(&was).flat_map(|(a, b)| a.to_array().into_iter().zip(*b)).map(|(a, b)| a.abs_diff(b)).max().unwrap();
            assert!(off <= 1, "{how:?} {wide}: {off} off");
        }
        let made = read(b, How::AsItIs, WHOLE).unwrap();
        assert_eq!(made.size, [im.width() as usize, im.height() as usize]);
        for (m, p) in made.pixels.iter().zip(im.pixels()) {
            let a = p.0[3] as f32 / 255.0;
            assert_eq!(m.to_array(), [p.0[0] as f32 * a, p.0[1] as f32 * a, p.0[2] as f32 * a, p.0[3] as f32].map(|x| x.round() as u8), "{p:?}");
        }
    }

    /// (Dec 29) Wanted in two sizes by two that draw it, a picture's read once, as big as the bigger one wants it; and as small as they want it once neither wants it that big.
    #[test]
    fn a_picture_thats_wanted_in_two_sizes_is_read_once() {
        let ctx = Context::default();
        let mut a = Art::new(crate::bluff::file);
        let mut seen = Vec::new();
        let frames = |a: &mut Art, sizes: [u32; 2], n: usize, seen: &mut Vec<(egui::TextureId, usize)>| {
            for _ in 0..n {
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    for wide in sizes {
                        a.pic(ctx, "logo", How::AsItIs, wide);
                    }
                    if let Some(t) = a.here("logo", How::AsItIs) {
                        seen.push((t.id(), t.size()[0]));
                    }
                });
                // (Each is given time to be read.)
                while !a.ready() && a.pics.values().any(|p| matches!(&p.1, Pic::Reading(m, _) if m.lock().unwrap().is_none())) {
                    std::thread::yield_now();
                }
            }
        };
        frames(&mut a, [200, 500], 12, &mut seen);
        let last = *seen.last().unwrap();
        assert_eq!(last.1, 512);
        assert!(seen.iter().rev().take(8).all(|s| *s == last), "it's the same one, frame after frame: {seen:?}");
        frames(&mut a, [200, 100], 6, &mut seen);
        assert_eq!(seen.last().unwrap().1, 256);
        frames(&mut a, [200, 700], 6, &mut seen);
        assert_eq!(seen.last().unwrap().1, 768);
    }
}
