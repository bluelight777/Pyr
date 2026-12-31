//! Images in the UI: attachments (still and animated GIFs) and profile pictures.
//!
//! Decoding happens on a background thread so a big GIF never stalls the window; the UI
//! uploads the finished pictures as textures. A picture's decoded about as big as it's shown
//! (0.16.24: every photo in a chat was kept 1600 across, for a place 500 across), and a moving
//! one keeps its frames packed and has one texture for the frame it's at (see `moving`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

use eframe::egui;
use image::{AnimationDecoder, ImageDecoder};

use pyr_engine::files::Kept;

use crate::moving::{Changes, Frames, Player};

/// Largest side kept for chat images (the viewer shows them up to this size too).
const MAX_SIDE: u32 = 1600;
/// Animated GIFs: frames are kept smaller, and there's a cap on how many.
const MAX_ANIM_SIDE: u32 = 640;
const MAX_FRAMES: usize = 600;

/// The sizes pictures are decoded at, the first that's big enough for its place.
const SIDES: [u32; 5] = [256, 512, 768, 1100, MAX_SIDE];

/// How big a picture's decoded for a place `points` across or down (the longer), on a screen of
/// `pixels` to the point: never smaller than the pixels it's shown on.
pub fn side_for(points: f32, pixels: f32) -> u32 {
    let need = (points * pixels).ceil();
    SIDES.into_iter().find(|s| *s as f32 >= need).unwrap_or(MAX_SIDE)
}

pub struct Decoded {
    /// The picture, or a moving one's first frame.
    pub first: egui::ColorImage,
    /// A moving one's frames.
    pub moves: Option<Frames>,
    /// It's been made smaller than it is.
    pub smaller: bool,
    /// A profile picture's own color (see `accent_of`), for what's behind it in a call.
    pub accent: Option<egui::Color32>,
}

pub enum Tex {
    Loading,
    Ready(Picture),
    /// Not a picture (or none we can read).
    Failed,
}

/// A picture that's ready to show.
pub struct Picture {
    first: egui::TextureHandle,
    size: egui::Vec2,
    moves: Option<Moving>,
}

/// What a moving picture has beside its first frame's texture.
struct Moving {
    ctx: egui::Context,
    frames: Frames,
    show: RefCell<Show>,
}

/// The frame a moving picture's at, and the texture it's on (made when it first moves).
#[derive(Default)]
struct Show {
    player: Player,
    tex: Option<egui::TextureHandle>,
    /// When it was last put on another frame (egui's pass number): once a pass, since what's drawn
    /// with the texture shows what's on it at the end.
    pass: u64,
    /// The pass it was last shown playing in, and how far ahead of `clock` it was: it plays on by
    /// itself from there (see `Images::play_on`).
    plays: Option<(u64, f64)>,
}

/// Seconds since Pyr opened (what moving pictures and voice meters go by between the window's passes).
pub fn clock() -> f64 {
    static OPENED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    OPENED.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

/// When the window's painted next, for something due in `left`: on a beat, sixty to the second, so
/// a chat full of GIFs has it painted no oftener than that.
pub fn next_beat(left: Duration) -> std::time::Instant {
    std::time::Instant::now() + beat_in(clock(), left, 1)
}

/// How long the window has been taking to lay out (seconds).
static TOOK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// It was laid out in so long. (A frame that was held up says little of the next.)
pub fn laid_out_in(took: Duration) {
    use std::sync::atomic::Ordering::Relaxed;
    let (was, now) = (f32::from_bits(TOOK.load(Relaxed)), took.as_secs_f32().min(0.012));
    TOOK.store((was + (now - was) * 0.15).to_bits(), Relaxed);
}

/// How much longer it takes when it's laid out than when it's only painted again, as it's been lately (seconds, twelve thousandths or so at the most). (What's laid out is made
/// into triangles too: an eighth more.)
pub fn took() -> f64 {
    f64::from(f32::from_bits(TOOK.load(std::sync::atomic::Ordering::Relaxed))) * 1.125
}

/// How long it is, from `clock` on, to the first beat that's no sooner than in `left`: one of every `of` of them.
pub fn beat_in(clock: f64, left: Duration, of: u32) -> Duration {
    let (at, each) = (clock + left.as_secs_f64(), f64::from(of) / 60.0);
    left + Duration::from_secs_f64(((at / each).ceil() * each - at).max(0.0))
}

impl Moving {
    /// Its texture, with frame `i` on it.
    fn texture(&self, i: usize, first: &egui::TextureHandle) -> egui::TextureId {
        if i == 0 {
            return first.id();
        }
        let mut show = self.show.borrow_mut();
        let now = crate::casino::size::pass(&self.ctx);
        if show.pass != now || show.tex.is_none() {
            show.pass = now;
            if !self.put(&mut show, i, first) {
                return first.id();
            }
        }
        show.tex.as_ref().map_or(first.id(), |t| t.id())
    }

    /// Its texture, playing on from `t` seconds in. (One in two places at once plays in both as in the
    /// first of them: there's one of it.)
    fn playing(&self, t: f64, first: &egui::TextureHandle) -> egui::TextureId {
        let mut show = self.show.borrow_mut();
        let now = crate::casino::size::pass(&self.ctx);
        if show.plays.is_none_or(|p| p.0 != now) || show.tex.is_none() {
            (show.pass, show.plays) = (now, Some((now, t - clock())));
            if !self.put(&mut show, self.frames.at(t).0, first) {
                show.plays = None;
                return first.id();
            }
        }
        show.tex.as_ref().map_or(first.id(), |t| t.id())
    }

    /// Frame `i` onto its texture. (`false`: it couldn't be unpacked.)
    fn put(&self, show: &mut Show, i: usize, first: &egui::TextureHandle) -> bool {
        let Show { player, tex, .. } = show;
        if player.at() == Some(i) && tex.is_some() {
            return true;
        }
        if !player.go_to(&self.frames, i) {
            return false;
        }
        match tex {
            Some(t) => t.set(player.now(), egui::TextureOptions::LINEAR),
            None => *tex = Some(self.ctx.load_texture(format!("{}, moving", first.name()), player.now(), egui::TextureOptions::LINEAR)),
        }
        true
    }
}

impl Tex {
    /// How many frames (0 while loading; 1 for a still picture).
    pub fn frame_count(&self) -> usize {
        match self {
            Tex::Ready(p) => p.moves.as_ref().map_or(1, |m| m.frames.len()),
            _ => 0,
        }
    }

    /// Frame `i` (wrapping around), its size and how long it shows.
    pub fn frame_at(&self, i: usize) -> Option<(egui::TextureId, egui::Vec2, Duration)> {
        let Tex::Ready(p) = self else { return None };
        match &p.moves {
            Some(m) => {
                let i = i % m.frames.len();
                Some((m.texture(i, &p.first), p.size, m.frames.shows(i)))
            }
            None => Some((p.first.id(), p.size, Duration::ZERO)),
        }
    }

    /// How long frame `i` shows (without showing it).
    pub fn shows(&self, i: usize) -> Duration {
        match self {
            Tex::Ready(Picture { moves: Some(m), .. }) => m.frames.shows(i % m.frames.len()),
            _ => Duration::ZERO,
        }
    }

    /// Which frame shows `t` seconds in (they loop).
    pub fn index_at(&self, t: f64) -> usize {
        match self {
            Tex::Ready(Picture { moves: Some(m), .. }) => m.frames.at(t).0,
            _ => 0,
        }
    }

    /// Its texture and size. A moving one plays from `t` seconds in (they loop), and goes on by
    /// itself: nothing has to be laid out for it (see `Images::play_on`). At 0, it's its first frame,
    /// still.
    pub fn frame(&self, t: f64) -> Option<(egui::TextureId, egui::Vec2)> {
        let Tex::Ready(p) = self else { return None };
        Some(match &p.moves {
            Some(m) if t > 0.0 => (m.playing(t, &p.first), p.size),
            _ => (p.first.id(), p.size),
        })
    }

    /// Its texture as it is `t` seconds in, stopped there.
    pub fn stopped_at(&self, t: f64) -> Option<(egui::TextureId, egui::Vec2)> {
        self.frame_at(self.index_at(t)).map(|(id, size, _)| (id, size))
    }

    /// What it takes: of the graphics card's memory, and of the PC's own.
    fn bytes(&self) -> (usize, usize) {
        let Tex::Ready(p) = self else { return (0, 0) };
        let one = (p.size.x as usize).max(1) * (p.size.y as usize).max(1) * 4;
        match &p.moves {
            // (The frame it's at, in both.)
            Some(m) => (one * 2, m.frames.bytes + one),
            None => (one, 0),
        }
    }
}

/// A picture asked for: its key and file, how big at the most, and whether just its first frame.
type Job = (String, Kept, u32, bool);
/// What came of it, and how big it was asked for.
type Done = (String, u32, Result<Decoded, String>);

struct Held {
    tex: Tex,
    /// How big it was decoded at the most, and whether it's smaller than the picture for it.
    side: u32,
    smaller: bool,
    /// Asked for bigger, and on its way.
    asked: u32,
    /// When it was last shown (egui's pass number), to let go of ones not seen in a while.
    used: u64,
}

/// Decodes images on a worker thread and keeps the textures, keyed by an id (a file id, or
/// "avatar:" + file id for the small round version).
pub struct Images {
    held: HashMap<String, Held>,
    /// What they take altogether: of the graphics card's memory, and of the PC's own.
    bytes: (usize, usize),
    tx: mpsc::Sender<Job>,
    rx: mpsc::Receiver<Done>,
    /// Profile pictures' own colors (see `accent_of`), by key; kept when their textures go.
    accents: HashMap<String, egui::Color32>,
    /// Decoded pictures waiting to become textures (a few each frame, see `UPLOAD_PER_FRAME`).
    waiting: std::collections::VecDeque<Done>,
    /// Bytes made into textures this pass, and which pass that is.
    uploaded: (u64, usize),
}

/// Picture bytes made into textures in one frame at most (always at least one picture): many
/// finishing together are spread over a few frames, so none of them stalls the window.
const UPLOAD_PER_FRAME: usize = 6 << 20;

/// Pictures kept ready at most, on the graphics card and in the PC's memory (moving ones' frames):
/// beyond this, the least recently shown are let go and decoded again if they come back into view.
const TEX_BUDGET: (usize, usize) = (128 << 20, 48 << 20);
const TEX_MAX: usize = 1500;

impl Default for Images {
    fn default() -> Self {
        let (tx, jobs) = mpsc::channel::<Job>();
        let (done, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("pyr-images".into()).spawn(move || {
            while let Ok((key, file, max_side, still)) = jobs.recv() {
                // (Read back here if it was put by: never on the window's own thread.)
                let mut r = file.bytes().ok_or_else(|| "its file couldn't be read back".to_string()).and_then(|b| decode(&b, max_side, still));
                // A profile picture's color, for its call tile (like Discord's).
                if key.starts_with("av:") {
                    if let Ok(d) = &mut r {
                        d.accent = accent_of(&d.first);
                    }
                }
                if done.send((key, max_side, r)).is_err() {
                    break;
                }
            }
        });
        Images { held: HashMap::new(), bytes: (0, 0), tx, rx, accents: HashMap::new(), waiting: Default::default(), uploaded: (0, 0) }
    }
}

impl Images {
    /// The graphics card was opened again, with nothing on it: each picture's made into a texture again
    /// when it's next shown.
    pub fn forget_all(&mut self) {
        let accents = std::mem::take(&mut self.accents);
        *self = Images { accents, ..Images::default() };
    }

    /// The texture for `key`, decoding `file` (once) if needed, every frame of a moving
    /// picture. `max_side` limits the size: one that's been decoded smaller than is wanted now is
    /// decoded again, and shown as it is meanwhile.
    pub fn get(&mut self, ctx: &egui::Context, key: &str, file: Option<impl Into<Kept>>, max_side: u32) -> &Tex {
        self.get_as(ctx, key, file.map(Into::into), max_side, false)
    }

    /// The picture there is by this key, if it's unpacked: it isn't asked for.
    pub fn there(&self, key: &str) -> Option<(egui::TextureId, egui::Vec2)> {
        self.held.get(key).and_then(|h| h.tex.frame(0.0))
    }

    /// Just the first frame of a moving picture (for pictures that only move now and then:
    /// the frames are decoded under another key when they do, see `get`).
    pub fn get_still(&mut self, ctx: &egui::Context, key: &str, file: Option<impl Into<Kept>>, max_side: u32) -> &Tex {
        self.get_as(ctx, key, file.map(Into::into), max_side, true)
    }

    fn get_as(&mut self, ctx: &egui::Context, key: &str, file: Option<Kept>, max_side: u32, still: bool) -> &Tex {
        self.collect(ctx);
        let pass = crate::casino::size::pass(ctx);
        if self.bytes.0 > TEX_BUDGET.0 || self.bytes.1 > TEX_BUDGET.1 || self.held.len() > TEX_MAX {
            self.evict(pass);
        }
        let ask = match self.held.get_mut(key) {
            Some(h) => {
                h.used = pass;
                h.smaller && max_side > h.side.max(h.asked)
            }
            None => true,
        };
        if let (true, Some(b)) = (ask, file) {
            match self.held.get_mut(key) {
                Some(h) => h.asked = max_side,
                None => {
                    self.held.insert(key.to_string(), Held { tex: Tex::Loading, side: 0, smaller: false, asked: max_side, used: pass });
                }
            }
            let _ = self.tx.send((key.to_string(), b, max_side, still));
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        self.held.get(key).map_or(&Tex::Loading, |h| &h.tex)
    }

    /// (0.16.24) Puts every picture that was playing on the window in `pass` on the frame it's at by
    /// now, on the texture it's shown with: all it takes for the window to be painted again without
    /// laying it out (see `eframe::again`). How long until the next of them has another, and (0.17.3) whether any has gone on.
    pub fn play_on(&self, pass: u64) -> (Option<Duration>, bool) {
        let (mut next, mut gone_on): (Option<Duration>, bool) = (None, false);
        for h in self.held.values() {
            let Tex::Ready(Picture { first, moves: Some(m), .. }) = &h.tex else { continue };
            let mut show = m.show.borrow_mut();
            let Some((_, ahead)) = show.plays.filter(|p| p.0 == pass) else { continue };
            let (i, left) = m.frames.at(clock() + ahead);
            let was = show.player.at();
            if m.put(&mut show, i, first) {
                next = Some(next.map_or(left, |n| n.min(left)));
                gone_on |= was != Some(i);
            }
        }
        (next, gone_on)
    }

    /// Picture `key`'s own color, once it's been decoded (profile pictures only: "av:" keys).
    pub fn accent(&self, key: &str) -> Option<egui::Color32> {
        self.accents.get(key).copied()
    }

    /// Whether `key` is ready to show (without asking for it).
    pub fn has(&self, key: &str) -> bool {
        matches!(self.held.get(key), Some(Held { tex: Tex::Ready(_), .. }))
    }

    /// Whether `key`'s bytes turned out not to be a picture (without asking for it).
    pub fn failed(&self, key: &str) -> bool {
        matches!(self.held.get(key), Some(Held { tex: Tex::Failed, .. }))
    }

    pub fn forget(&mut self, key: &str) {
        if let Some(h) = self.held.remove(key) {
            self.count(&h.tex, false);
        }
    }

    fn count(&mut self, t: &Tex, more: bool) {
        let (card, own) = t.bytes();
        self.bytes = if more { (self.bytes.0 + card, self.bytes.1 + own) } else { (self.bytes.0.saturating_sub(card), self.bytes.1.saturating_sub(own)) };
    }

    /// Lets go of the pictures shown longest ago (never ones on screen right now) until well
    /// under the budget.
    fn evict(&mut self, pass: u64) {
        let mut old: Vec<(u64, String)> = self.held.iter().filter(|(_, h)| pass.saturating_sub(h.used) > 2).map(|(k, h)| (h.used, k.clone())).collect();
        old.sort();
        for (_, k) in old {
            if self.bytes.0 <= TEX_BUDGET.0 * 3 / 4 && self.bytes.1 <= TEX_BUDGET.1 * 3 / 4 && self.held.len() <= TEX_MAX * 3 / 4 {
                break;
            }
            self.forget(&k);
        }
    }

    /// Make finished decodes into textures, up to `UPLOAD_PER_FRAME` a frame.
    fn collect(&mut self, ctx: &egui::Context) {
        while let Ok(done) = self.rx.try_recv() {
            self.waiting.push_back(done);
        }
        let pass = crate::casino::size::pass(ctx);
        if self.uploaded.0 != pass {
            self.uploaded = (pass, 0);
        }
        while self.uploaded.1 < UPLOAD_PER_FRAME {
            let Some((key, side, r)) = self.waiting.pop_front() else { break };
            if let Some(a) = r.as_ref().ok().and_then(|d| d.accent) {
                self.accents.insert(key.clone(), a);
            }
            if let Ok(d) = &r {
                self.uploaded.1 += (d.first.size[0] * d.first.size[1] * 4).max(1);
            }
            let mut smaller = false;
            let tex = match r {
                Ok(d) => {
                    smaller = d.smaller;
                    let size = egui::vec2(d.first.size[0] as f32, d.first.size[1] as f32);
                    let first = ctx.load_texture(&key, d.first, egui::TextureOptions::LINEAR);
                    let moves = d.moves.map(|frames| Moving { ctx: ctx.clone(), frames, show: Default::default() });
                    Tex::Ready(Picture { first, size, moves })
                }
                Err(e) => {
                    tracing::debug!("couldn't show picture {key}: {e}");
                    Tex::Failed
                }
            };
            self.count(&tex, true);
            // (Let go of while it was being decoded: kept all the same, as if shown now.)
            let (used, asked) = self.held.get(&key).map_or((pass, 0), |h| (h.used, h.asked));
            if let Some(old) = self.held.insert(key, Held { tex, side, smaller, asked: if asked > side { asked } else { 0 }, used }) {
                self.count(&old.tex, false);
            }
            ctx.request_repaint();
        }
        if !self.waiting.is_empty() {
            ctx.request_repaint();
        }
    }
}

/// A picture's own color, the way Discord picks a profile picture's: the hue most of it has
/// (counting the more colorful pixels more, and leaving out blacks, whites and greys), the
/// average of its pixels of about that hue; or, for a picture with hardly any color (black and
/// white, say), its average. None if it's all see-through.
pub fn accent_of(img: &egui::ColorImage) -> Option<egui::Color32> {
    const BINS: usize = 24;
    // (A few thousand pixels are plenty.)
    let step = (img.pixels.len() / 6000).max(1);
    // Per hue: weight, and the weighted sums of red, green and blue.
    let mut hues = [[0f32; 4]; BINS];
    let mut all = [0f32; 4];
    for c in img.pixels.iter().step_by(step) {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        if a < 128 {
            continue;
        }
        let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        all = [all[0] + 1.0, all[1] + r, all[2] + g, all[3] + b];
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let (v, s) = (max, if max > 0.0 { (max - min) / max } else { 0.0 });
        if v < 0.18 || s < 0.25 {
            continue;
        }
        let d = max - min;
        let h = 60.0
            * if max == r {
                ((g - b) / d).rem_euclid(6.0)
            } else if max == g {
                (b - r) / d + 2.0
            } else {
                (r - g) / d + 4.0
            };
        // The more colorful, the more it counts (a big background counts for its size).
        let w = s * v.sqrt();
        let i = ((h / 360.0 * BINS as f32) as usize).min(BINS - 1);
        hues[i] = [hues[i][0] + w, hues[i][1] + r * w, hues[i][2] + g * w, hues[i][3] + b * w];
    }
    if all[0] < 1.0 {
        return None;
    }
    let to = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    let vivid: f32 = hues.iter().map(|h| h[0]).sum();
    if vivid < all[0] * 0.004 {
        return Some(egui::Color32::from_rgb(to(all[1] / all[0]), to(all[2] / all[0]), to(all[3] / all[0])));
    }
    // The strongest hue, with its neighbors (a color can straddle two).
    let around = |i: usize| [(i + BINS - 1) % BINS, i, (i + 1) % BINS];
    let score = |i: usize| around(i).iter().enumerate().map(|(k, j)| hues[*j][0] * if k == 1 { 1.0 } else { 0.5 }).sum::<f32>();
    let best = (0..BINS).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(0);
    let mut sum = [0f32; 4];
    for j in around(best) {
        for k in 0..4 {
            sum[k] += hues[j][k];
        }
    }
    Some(egui::Color32::from_rgb(to(sum[1] / sum[0]), to(sum[2] / sum[0]), to(sum[3] / sum[0])))
}

fn to_color_image(img: &image::RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

fn shrink(img: image::RgbaImage, max_side: u32) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    if w.max(h) <= max_side {
        return img;
    }
    let s = max_side as f32 / w.max(h) as f32;
    let (nw, nh) = (((w as f32 * s).round() as u32).max(1), ((h as f32 * s).round() as u32).max(1));
    image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle)
}

/// Decoding limits for pictures from anywhere: a small file can claim to be enormous (a
/// "decompression bomb"), so the declared size is checked first and memory is capped.
fn limits() -> image::Limits {
    let mut l = image::Limits::default();
    l.max_image_width = Some(pyr_proto::control::MAX_IMAGE_SIDE);
    l.max_image_height = Some(pyr_proto::control::MAX_IMAGE_SIDE);
    l.max_alloc = Some(320 << 20);
    l
}

/// A still picture, decoded within [`limits`].
pub fn load_limited(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    if !pyr_proto::control::image_dimensions_ok(bytes) {
        return Err("That image is too large, or isn't one Pyr can read.".into());
    }
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    r.limits(limits());
    r.decode().map_err(|e| e.to_string())
}

/// The same, the right way up: a phone's photo often lies on its side, with a note in the file of how it's to be turned.
pub fn upright(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    use image::ImageDecoder;
    let e = |e: image::ImageError| e.to_string();
    if !pyr_proto::control::image_dimensions_ok(bytes) {
        return Err("That image is too large, or isn't one Pyr can read.".into());
    }
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    r.limits(limits());
    let mut d = r.into_decoder().map_err(e)?;
    limits().reserve(d.total_bytes()).map_err(e)?;
    let up = d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(d).map_err(e)?;
    img.apply_orientation(up);
    Ok(img)
}

/// Whether a still picture lies on its side in its file, or on its head, with a note of how it's to be turned (as a phone's photo often does).
pub fn lies(bytes: &[u8]) -> bool {
    use image::ImageDecoder;
    let way = || image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_decoder().ok()?.orientation().ok();
    way().is_some_and(|w| w != image::metadata::Orientation::NoTransforms) && !is_animated(bytes)
}

/// A picture's file with it standing up: another one where there's a note in it to turn it (made anew without that note, and no more than `side` across), else the same.
pub fn stood_up(bytes: Vec<u8>, side: u32) -> Vec<u8> {
    let turned = || {
        lies(&bytes).then_some(())?;
        let (img, mut out) = (upright(&bytes).ok()?, Vec::new());
        let img = if img.width().max(img.height()) > side { img.resize(side, side, image::imageops::FilterType::Triangle) } else { img };
        if img.color().has_alpha() {
            img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
        } else {
            img.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95)).ok()?;
        }
        Some(out)
    };
    turned().unwrap_or(bytes)
}

/// An animated GIF's decoder, within [`limits`].
fn gif_decoder(bytes: &[u8]) -> Result<image::codecs::gif::GifDecoder<std::io::Cursor<&[u8]>>, String> {
    if !pyr_proto::control::image_dimensions_ok(bytes) {
        return Err("That GIF is too large.".into());
    }
    let mut dec = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    dec.set_limits(limits()).map_err(|e| e.to_string())?;
    Ok(dec)
}

/// Most memory one moving picture's frames take, packed: past it, they're made smaller.
const ANIM_BUDGET: usize = 40 << 20;

/// A moving picture's frames, within [`limits`]: a GIF, an animated WebP or an animated PNG
/// (`None`: a still picture).
fn animation(bytes: &[u8]) -> Result<Option<image::Frames<'_>>, String> {
    if !pyr_proto::control::image_dimensions_ok(bytes) {
        return Err("That picture is too large.".into());
    }
    let err = |e: image::ImageError| e.to_string();
    let cur = || std::io::Cursor::new(bytes);
    match image::guess_format(bytes).map_err(err)? {
        image::ImageFormat::Gif => {
            let mut d = image::codecs::gif::GifDecoder::new(cur()).map_err(err)?;
            d.set_limits(limits()).map_err(err)?;
            Ok(Some(d.into_frames()))
        }
        image::ImageFormat::WebP => {
            let mut d = image::codecs::webp::WebPDecoder::new(cur()).map_err(err)?;
            if !d.has_animation() {
                return Ok(None);
            }
            d.set_limits(limits()).map_err(err)?;
            Ok(Some(d.into_frames()))
        }
        image::ImageFormat::Png => {
            let d = image::codecs::png::PngDecoder::with_limits(cur(), limits()).map_err(err)?;
            if !d.is_apng().map_err(err)? {
                return Ok(None);
            }
            Ok(Some(d.apng().map_err(err)?.into_frames()))
        }
        _ => Ok(None),
    }
}

/// How long a frame shows.
fn delay_of(f: &image::Frame) -> Duration {
    let (n, d) = f.delay().numer_denom_ms();
    crate::moving::shows(if d == 0 { 100 } else { n / d })
}

/// Whether a picture moves: a GIF of more than one frame, an animated WebP or an animated PNG
/// (read from how it starts, without decoding it).
pub fn is_animated(bytes: &[u8]) -> bool {
    match pyr_proto::control::sniff_image(bytes) {
        Some("image/gif") => gif_frames(bytes) > 1,
        // A VP8X header with its animation flag.
        Some("image/webp") => bytes.len() > 20 && &bytes[12..16] == b"VP8X" && bytes[20] & 0x02 != 0,
        // An acTL chunk before the picture's data.
        Some("image/png") => {
            let mut i = 8usize;
            while let Some(head) = bytes.get(i..i + 8) {
                let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
                match &head[4..8] {
                    b"acTL" => return true,
                    b"IDAT" | b"IEND" => return false,
                    _ => i = i.saturating_add(12).saturating_add(len),
                }
            }
            false
        }
        _ => false,
    }
}

/// How many frames a GIF has (counted from its blocks, at most 2: one, or more than one).
fn gif_frames(b: &[u8]) -> usize {
    let mut i = 13usize;
    let flags = *b.get(10).unwrap_or(&0);
    if flags & 0x80 != 0 {
        i += 3 * (1usize << ((flags & 7) + 1));
    }
    let skip = |mut i: usize| -> Option<usize> {
        loop {
            let n = *b.get(i)? as usize;
            i += 1;
            if n == 0 {
                return Some(i);
            }
            i += n;
        }
    };
    let mut frames = 0;
    while let Some(&tag) = b.get(i) {
        match tag {
            0x21 => match skip(i + 2) {
                Some(n) => i = n,
                None => break,
            },
            0x2c => {
                frames += 1;
                if frames > 1 {
                    break;
                }
                let Some(d) = b.get(i + 1..i + 10) else { break };
                let mut j = i + 10;
                if d[8] & 0x80 != 0 {
                    j += 3 * (1usize << ((d[8] & 7) + 1));
                }
                match skip(j + 1) {
                    Some(n) => i = n,
                    None => break,
                }
            }
            _ => break,
        }
    }
    frames
}

/// Decode a PNG, JPEG, WebP or GIF, `max_side` across or down at the most: every frame of a moving one
/// (GIF, animated WebP or animated PNG), made smaller if they'd take too much memory, or with
/// `still`, just its first.
pub fn decode(bytes: &[u8], max_side: u32, still: bool) -> Result<Decoded, String> {
    if !still {
        if let Some((first, frames, smaller)) = moving(bytes, max_side.min(MAX_ANIM_SIDE))? {
            return Ok(Decoded { first, moves: Some(frames), smaller, accent: None });
        }
        // One frame: as sharp as any still picture (below).
    }
    let img = load_limited(bytes)?.to_rgba8();
    let smaller = img.width().max(img.height()) > max_side;
    Ok(Decoded { first: to_color_image(&shrink(img, max_side)), moves: None, smaller, accent: None })
}

/// A moving picture's frames, `side` across or down at the most, its first by itself, and whether
/// they're smaller than they were (`None`: it doesn't move).
fn moving(bytes: &[u8], side: u32) -> Result<Option<(egui::ColorImage, Frames, bool)>, String> {
    if !pyr_proto::control::image_dimensions_ok(bytes) {
        return Err("That picture is too large.".into());
    }
    let mut player = Player::default();
    let mut opened = |f: Frames, smaller| player.go_to(&f, 0).then(|| ((*player.now()).clone(), f, smaller)).ok_or_else(|| "its frames don't open".to_string());
    // A GIF small enough already, as it is.
    if let Some(f) = crate::moving::gif(bytes, side, MAX_FRAMES).filter(|f| f.bytes <= ANIM_BUDGET) {
        return opened(f, false).map(Some);
    }
    let mut side = side;
    'smaller: loop {
        let Some(frames) = animation(bytes)? else { return Ok(None) };
        let mut kept: Option<Changes> = None;
        let mut n = 0;
        let mut smaller = false;
        for f in frames.take(MAX_FRAMES) {
            // (One that breaks off part way plays as far as it goes.)
            let f = match f {
                Ok(f) => f,
                Err(_) if n > 1 => break,
                Err(e) => return Err(e.to_string()),
            };
            let shows = delay_of(&f);
            let b = f.into_buffer();
            smaller |= b.width().max(b.height()) > side;
            let img = to_color_image(&shrink(b, side));
            let kept = kept.get_or_insert_with(|| Changes::new(img.size));
            kept.push(&img, shows);
            n += 1;
            if kept.bytes() > ANIM_BUDGET {
                if side <= 96 {
                    // As small as they go: the rest is left out.
                    break;
                }
                side = (side * 2 / 3).max(96);
                continue 'smaller;
            }
        }
        return match kept {
            Some(k) if n > 1 => opened(k.done(), smaller).map(Some),
            _ => Ok(None),
        };
    }
}

/// As big as pictures are ever kept (the viewer's).
pub fn full_side() -> u32 {
    MAX_SIDE
}

/// A server emoji from any image: up to 128 pixels across as PNG, or (for an animated GIF)
/// a GIF up to 96 pixels across. Returns the bytes and whether it's animated.
pub fn make_emoji(bytes: &[u8]) -> Result<(Vec<u8>, bool), String> {
    const STILL: u32 = 128;
    const MOVING: u32 = 96;
    let bad = || "That file isn't an image Pyr can read.".to_string();
    let fmt = image::guess_format(bytes).map_err(|_| bad())?;
    if fmt == image::ImageFormat::Gif {
        let dec = gif_decoder(bytes)?;
        let frames: Vec<image::Frame> = dec.into_frames().take(MAX_FRAMES).collect::<Result<_, _>>().map_err(|_| bad())?;
        if frames.len() > 1 {
            let (w, h) = frames[0].buffer().dimensions();
            if bytes.len() <= 256 * 1024 && w.max(h) <= 160 {
                return Ok((bytes.to_vec(), true));
            }
            let mut out = Vec::new();
            {
                let mut enc = image::codecs::gif::GifEncoder::new_with_speed(&mut out, 10);
                enc.set_repeat(image::codecs::gif::Repeat::Infinite).map_err(|e| e.to_string())?;
                for f in frames {
                    let delay = f.delay();
                    let small = shrink(f.into_buffer(), MOVING);
                    enc.encode_frame(image::Frame::from_parts(small, 0, 0, delay)).map_err(|e| e.to_string())?;
                }
            }
            if out.len() as u64 > pyr_proto::control::MAX_AVATAR_BYTES {
                return Err("That animated emoji is too big even after shrinking it; try a shorter GIF.".into());
            }
            return Ok((out, true));
        }
    }
    let img = upright(bytes).map_err(|_| bad())?.to_rgba8();
    let (w, h) = img.dimensions();
    let small = if w.max(h) > STILL { shrink(img, STILL) } else { img };
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(small).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok((out, false))
}

/// An emoji name from a file name: "Party Cat!.png" → "Party_Cat".
pub fn emoji_name_from(file: &str) -> String {
    let stem = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let stem = stem.rsplit_once('.').map(|(a, _)| a).unwrap_or(stem);
    let mut n: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    while n.contains("__") {
        n = n.replace("__", "_");
    }
    let mut n = n.trim_matches('_').chars().take(32).collect::<String>();
    if n.len() < 2 {
        n = format!("emoji{n}");
    }
    n
}

/// A profile picture from any image: the middle square, 256×256, as PNG.
pub fn make_avatar(bytes: &[u8]) -> Result<Vec<u8>, String> {
    make_avatar_crop(bytes, 0.5, 0.5, 1.0)
}

/// A profile picture (or server icon) from part of an image: the square centred at (`cx`,
/// `cy`) (0–1 across and down the image) whose side is `frac` of the image's shorter side. A
/// moving one stays moving (see `moving_avatar`); a still one is 256×256 PNG.
pub fn make_avatar_crop(bytes: &[u8], cx: f32, cy: f32, frac: f32) -> Result<Vec<u8>, String> {
    if is_animated(bytes) {
        return moving_avatar(bytes, cx, cy, frac);
    }
    let img = load_limited(bytes).map_err(|_| "That file isn't an image Pyr can read (or it's too large).".to_string())?.to_rgba8();
    let (w, h) = img.dimensions();
    let side = ((w.min(h) as f32 * frac.clamp(0.05, 1.0)).round() as u32).clamp(1, w.min(h));
    let x = ((cx * w as f32 - side as f32 / 2.0).round().max(0.0) as u32).min(w - side);
    let y = ((cy * h as f32 - side as f32 / 2.0).round().max(0.0) as u32).min(h - side);
    let square = image::imageops::crop_imm(&img, x, y, side, side).to_image();
    let small = image::imageops::resize(&square, 256, 256, image::imageops::FilterType::Lanczos3);
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(small)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// The square at (`cx`, `cy`) whose side is `frac` of the shorter side, as (x, y, side).
fn square_in(w: u32, h: u32, cx: f32, cy: f32, frac: f32) -> (u32, u32, u32) {
    let side = ((w.min(h) as f32 * frac.clamp(0.05, 1.0)).round() as u32).clamp(1, w.min(h));
    let x = ((cx * w as f32 - side as f32 / 2.0).round().max(0.0) as u32).min(w - side);
    let y = ((cy * h as f32 - side as f32 / 2.0).round().max(0.0) as u32).min(h - side);
    (x, y, side)
}

/// A moving profile picture (or icon): the square of every frame, as a GIF that loops, at most
/// 128 pixels across and as big as a profile picture can be (`MAX_AVATAR_BYTES`): made smaller,
/// then with every other frame (or third) kept, until it fits.
pub fn moving_avatar(bytes: &[u8], cx: f32, cy: f32, frac: f32) -> Result<Vec<u8>, String> {
    let bad = || "That moving picture couldn't be read (or it's too large).".to_string();
    let frames = animation(bytes).map_err(|_| bad())?.ok_or_else(bad)?;
    // The squares, kept no bigger than needed (big frames are shrunk first: crops are by
    // fraction, so the square stays the same part of the picture).
    let mut squares: Vec<(image::RgbaImage, Duration)> = Vec::new();
    for f in frames.take(MAX_FRAMES) {
        let f = f.map_err(|_| bad())?;
        let delay = delay_of(&f);
        let img = shrink(f.into_buffer(), 512);
        let (w, h) = img.dimensions();
        let (x, y, side) = square_in(w, h, cx, cy, frac);
        let sq = image::imageops::crop_imm(&img, x, y, side, side).to_image();
        squares.push((shrink(sq, 160), delay));
    }
    if squares.len() < 2 {
        return Err(bad());
    }
    for side in [128u32, 112, 96, 80] {
        for every in [1usize, 2, 3] {
            let mut out = Vec::new();
            {
                let mut enc = image::codecs::gif::GifEncoder::new_with_speed(&mut out, 10);
                enc.set_repeat(image::codecs::gif::Repeat::Infinite).map_err(|e| e.to_string())?;
                for chunk in squares.chunks(every) {
                    // (Frames left out: their time goes to the one kept.)
                    let delay: Duration = chunk.iter().map(|c| c.1).sum();
                    // (Never made bigger than it is.)
                    let to = side.min(chunk[0].0.width());
                    let img = image::imageops::resize(&chunk[0].0, to, to, image::imageops::FilterType::Triangle);
                    let frame = image::Frame::from_parts(img, 0, 0, image::Delay::from_saturating_duration(delay));
                    enc.encode_frame(frame).map_err(|e| e.to_string())?;
                }
            }
            if out.len() as u64 <= pyr_proto::control::MAX_AVATAR_BYTES {
                return Ok(out);
            }
        }
    }
    Err("That moving picture is too big to be a profile picture or icon, even made smaller. Try a shorter one.".into())
}

/// (0.16.18) Files dragged onto Pyr on Wayland, where winit 0.30 takes none (Prog, on Omarchy:
/// "I have trouble both pasting an image in here and drag dropping in Pyr"): egui's Wayland
/// clipboard hears them (vendor/smithay-clipboard's dnd: the program's one data device, which a
/// compositor sends drags to), and they're put into the window's input here as winit puts them on
/// X11 and Windows, so they're taken as dropped files are there. `dragging`: files are over the
/// window (the "Drop files to send" sheet shows).
#[cfg(target_os = "linux")]
pub fn wayland_drops(dragging: &mut bool, raw: &mut egui::RawInput) {
    use smithay_clipboard::dnd::Event;
    for event in smithay_clipboard::dnd::take_events() {
        match event {
            Event::Hovered => *dragging = true,
            Event::Left => *dragging = false,
            Event::Dropped(paths) => {
                *dragging = false;
                tracing::info!("files dropped on the window (Wayland): {}", paths.len());
                raw.dropped_files.extend(paths.into_iter().map(|path| egui::DroppedFile { path: Some(path), ..Default::default() }));
            }
        }
    }
    if *dragging && raw.hovered_files.is_empty() {
        raw.hovered_files.push(egui::HoveredFile::default());
    }
}

/// An image from the clipboard (a screenshot, say), as PNG.
pub fn clipboard_png() -> Option<Vec<u8>> {
    let mut cb = arboard::Clipboard::new().ok()?;
    let img = cb.get_image().ok()?;
    let rgba = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())?;
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(rgba).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
    Some(out)
}

/// Copy picture: a picture put on the clipboard, to paste anywhere. As a picture (PNG, and a
/// bitmap for apps like Paint; a moving one's first frame) and, on Windows, as the file itself
/// too, so pasted into Pyr, Discord or a folder it stays just as it was (a moving GIF keeps
/// moving, and a JPEG photo isn't made into a far bigger PNG). Takes a moment for a big one:
/// call it off the window's thread.
pub fn copy_picture(name: &str, bytes: &[u8]) -> Result<(), String> {
    let img = load_limited(bytes)?.to_rgba8();
    #[cfg(windows)]
    {
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img.clone()).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string())?;
        let file = copied_file(name, bytes).map_err(|e| tracing::warn!("copy picture: no file to go with it: {e}")).ok();
        put_on_clipboard(&png, &dib_of(&img), file.as_deref())
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        // (Kept, never dropped: on Linux what's copied is served from here until something
        // else is copied.)
        static CLIPBOARD: std::sync::OnceLock<std::sync::Mutex<Option<arboard::Clipboard>>> = std::sync::OnceLock::new();
        let mut cb = CLIPBOARD.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
        if cb.is_none() {
            *cb = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        let (w, h) = img.dimensions();
        let image = arboard::ImageData { width: w as usize, height: h as usize, bytes: img.into_raw().into() };
        cb.as_mut().map(|cb| cb.set_image(image).map_err(|e| e.to_string())).unwrap_or_else(|| Err("no clipboard".into()))
    }
}

/// A picture as a Windows bitmap (`CF_DIB`): its header, then its rows bottom up, blue green
/// red, 4-byte aligned. See-through parts are on white (apps that read bitmaps don't know
/// see-through, and would show black).
#[cfg_attr(not(windows), allow(dead_code))]
fn dib_of(img: &image::RgbaImage) -> Vec<u8> {
    let (w, h) = img.dimensions();
    let row = (w as usize * 3 + 3) & !3;
    let mut out = Vec::with_capacity(40 + row * h as usize);
    for v in [40u32, w, h] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&24u16.to_le_bytes()); // bits a pixel
    // No compression, its size, 72 dpi each way, no palette.
    for v in [0u32, (row * h as usize) as u32, 2835, 2835, 0, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for y in (0..h).rev() {
        let start = out.len();
        for x in 0..w {
            let [r, g, b, a] = img.get_pixel(x, y).0;
            let on_white = |c: u8| ((c as u32 * a as u32 + 255 * (255 - a as u32)) / 255) as u8;
            out.extend_from_slice(&[on_white(b), on_white(g), on_white(r)]);
        }
        out.resize(start + row, 0);
    }
    out
}

/// The picture copied, as a file of its own to go on the clipboard with it (in Pyr's folder
/// in the temp folder; the one copied before is let go).
#[cfg(windows)]
fn copied_file(name: &str, bytes: &[u8]) -> std::io::Result<std::path::PathBuf> {
    let dir = std::env::temp_dir().join("Pyr").join("copied");
    std::fs::create_dir_all(&dir)?;
    for old in std::fs::read_dir(&dir)?.flatten() {
        let _ = std::fs::remove_file(old.path());
    }
    let path = dir.join(file_name_for(name, bytes));
    std::fs::write(&path, bytes)?;
    Ok(path)
}

/// A file name for a picture copied: its own, made safe for a folder, with the extension its
/// kind of picture has when it has none.
#[cfg_attr(not(windows), allow(dead_code))]
fn file_name_for(name: &str, bytes: &[u8]) -> String {
    let safe: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let safe = safe.trim().trim_matches('.').to_string();
    let ext = match pyr_proto::control::sniff_image(bytes) {
        Some("image/jpeg") => "jpg",
        Some("image/gif") => "gif",
        Some("image/webp") => "webp",
        _ => "png",
    };
    let has_ext = safe.rsplit_once('.').is_some_and(|(stem, e)| !stem.is_empty() && !e.is_empty() && !e.contains(' '));
    if safe.is_empty() {
        format!("picture.{ext}")
    } else if has_ext {
        safe
    } else {
        format!("{safe}.{ext}")
    }
}

/// The clipboard, emptied and given the picture: as PNG (what browsers, Discord and Office
/// take), as a bitmap, and as its file when there's one.
#[cfg(windows)]
fn put_on_clipboard(png: &[u8], dib: &[u8], file: Option<&std::path::Path>) -> Result<(), String> {
    use clipboard_win::{formats, options::NoClear, raw};
    let _open = clipboard_win::Clipboard::new_attempts(10).map_err(|e| format!("the clipboard is busy ({e})"))?;
    raw::empty().map_err(|e| e.to_string())?;
    if let Some(f) = raw::register_format("PNG") {
        raw::set_without_clear(f.get(), png).map_err(|e| e.to_string())?;
    }
    raw::set_without_clear(formats::CF_DIB, dib).map_err(|e| e.to_string())?;
    if let Some(f) = file {
        raw::set_file_list_with(&[f.to_string_lossy()], NoClear).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The most an image attached on server `s` can be: 25 MB, or 10 MB on servers older than 0.8.
pub fn upload_limit(s: &pyr_engine::state::ServerView) -> u64 {
    use pyr_proto::control::{BIG_FILES_FEATURE, MAX_ATTACHMENT_BYTES, OLD_MAX_ATTACHMENT_BYTES};
    if s.has(BIG_FILES_FEATURE) { MAX_ATTACHMENT_BYTES } else { OLD_MAX_ATTACHMENT_BYTES }
}

/// Image files people can attach (checked by content, not by name), up to `limit` bytes.
pub fn check_attachment(name: &str, bytes: &[u8], limit: u64) -> Result<(), String> {
    if bytes.len() as u64 > limit {
        return Err(format!("{name} is over {} MB.", limit >> 20));
    }
    if pyr_proto::control::sniff_image(bytes).is_none() {
        return Err(format!("{name} isn't a PNG, JPEG, GIF or WebP image."));
    }
    if !pyr_proto::control::image_dimensions_ok(bytes) {
        return Err(format!("{name} is too large (at most 8192 pixels across; animated GIFs at most 4096)."));
    }
    Ok(())
}

/// A picture too big to attach (over `limit`) that can be made smaller to fit instead of
/// being refused.
pub fn can_shrink(bytes: &[u8], limit: u64) -> bool {
    bytes.len() as u64 > limit && pyr_proto::control::sniff_image(bytes).is_some() && pyr_proto::control::image_dimensions_ok(bytes)
}

/// A picture made smaller to fit in `limit` bytes: a moving one as a GIF (smaller, then with
/// every other frame kept if it must), a still one as JPEG (PNG if it has see-through parts),
/// smaller until it fits. Returns the bytes and the file extension that goes with them.
pub fn shrink_to_fit(bytes: &[u8], limit: u64) -> Result<(Vec<u8>, &'static str), String> {
    // (A little room under the limit.)
    let target = limit * 96 / 100;
    if is_animated(bytes) {
        let frames = animation(bytes)?.ok_or("That moving picture couldn't be read.")?;
        // Kept no bigger than 1280 across, and within a budget (smaller if it must).
        let mut side = 1280u32;
        let mut kept: Vec<(image::RgbaImage, Duration)> = Vec::new();
        let mut used = 0usize;
        for f in frames.take(MAX_FRAMES) {
            let f = f.map_err(|e| e.to_string())?;
            let delay = delay_of(&f);
            let img = shrink(f.into_buffer(), side);
            used += img.as_raw().len();
            kept.push((img, delay));
            if used > 2 * ANIM_BUDGET && side > 160 {
                side = (side * 2 / 3).max(160);
                for (img, _) in kept.iter_mut() {
                    let big = std::mem::replace(img, image::RgbaImage::new(1, 1));
                    *img = shrink(big, side);
                }
                used = kept.iter().map(|(i, _)| i.as_raw().len()).sum();
            }
        }
        let (w, h) = kept.first().map(|f| f.0.dimensions()).ok_or("That moving picture has no frames.")?;
        // A GIF's size goes with its pixels: a first guess at how much smaller, then closer.
        let mut scale = ((target as f64 / bytes.len() as f64).sqrt() * 0.95).min(1.0);
        let mut every = 1usize;
        for _ in 0..10 {
            let (sw, sh) = (((w as f64 * scale) as u32).max(16), ((h as f64 * scale) as u32).max(16));
            let mut out = Vec::new();
            {
                let mut enc = image::codecs::gif::GifEncoder::new_with_speed(&mut out, 20);
                enc.set_repeat(image::codecs::gif::Repeat::Infinite).map_err(|e| e.to_string())?;
                for chunk in kept.chunks(every) {
                    let delay: Duration = chunk.iter().map(|c| c.1).sum();
                    let img = image::imageops::resize(&chunk[0].0, sw.min(chunk[0].0.width()), sh.min(chunk[0].0.height()), image::imageops::FilterType::Triangle);
                    enc.encode_frame(image::Frame::from_parts(img, 0, 0, image::Delay::from_saturating_duration(delay))).map_err(|e| e.to_string())?;
                }
            }
            if out.len() as u64 <= target {
                return Ok((out, "gif"));
            }
            // Still too big: smaller, or (once small) fewer frames.
            if sw.max(sh) <= 240 && every < 3 {
                every += 1;
            } else {
                scale *= ((target as f64 / out.len() as f64).sqrt() * 0.95).min(0.9);
            }
        }
        return Err("That moving picture is too big to send, even made smaller.".into());
    }
    // (The right way up: the file it's made into has no note of how it's to be turned.)
    still_within(upright(bytes)?, target, &[88])
}

/// A picture as it's kept for a link's card, or on a whiteboard: still, the right way up, no more than
/// `side` across, in `weighs` bytes at the most.
pub fn small_still(bytes: &[u8], side: u32, weighs: u64) -> Result<Vec<u8>, String> {
    let img = upright(bytes)?;
    let img = if img.width().max(img.height()) > side { img.resize(side, side, image::imageops::FilterType::Triangle) } else { img };
    still_within(img, weighs, &[86, 76, 64]).map(|(b, _)| b)
}

/// A still picture in `target` bytes at the most: JPEG, at the first of `qualities` that fits, or PNG if
/// it has see-through parts; made smaller until it does. Its bytes, and the file extension that goes with
/// them.
fn still_within(mut img: image::DynamicImage, target: u64, qualities: &[u8]) -> Result<(Vec<u8>, &'static str), String> {
    let see_through = img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p[3] < 255);
    for _ in 0..12 {
        if see_through {
            let mut out = Vec::new();
            img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
            if out.len() as u64 <= target {
                return Ok((out, "png"));
            }
        } else {
            let rgb = img.to_rgb8();
            for q in qualities {
                let mut out = Vec::new();
                rgb.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, *q)).map_err(|e| e.to_string())?;
                if out.len() as u64 <= target {
                    return Ok((out, "jpg"));
                }
            }
        }
        let (w, h) = (img.width(), img.height());
        img = img.resize((w * 4 / 5).max(16), (h * 4 / 5).max(16), image::imageops::FilterType::Triangle);
    }
    Err("That picture is too big to send, even made smaller.".into())
}

/// A picture being made smaller to fit, then: (the draft it's for, its name, the smaller one
/// and its extension or why not, how big it was).
pub type Shrunk = ((String, pyr_proto::control::ChannelId), String, Result<(Vec<u8>, &'static str), String>, u64);

fn shrunk() -> &'static std::sync::Mutex<Vec<Shrunk>> {
    static S: std::sync::OnceLock<std::sync::Mutex<Vec<Shrunk>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

/// Makes a picture smaller to fit `limit`, on a thread of its own (see `take_shrunk`).
pub fn shrink_to_fit_async(draft: (String, pyr_proto::control::ChannelId), name: String, bytes: Vec<u8>, limit: u64, ctx: &egui::Context) {
    let ctx = ctx.clone();
    let _ = std::thread::Builder::new().name("pyr-shrink".into()).spawn(move || {
        let was = bytes.len() as u64;
        let r = shrink_to_fit(&bytes, limit);
        shrunk().lock().unwrap_or_else(|e| e.into_inner()).push((draft, name, r, was));
        ctx.request_repaint();
    });
}

/// Pictures made smaller since last time.
pub fn take_shrunk() -> Vec<Shrunk> {
    std::mem::take(&mut *shrunk().lock().unwrap_or_else(|e| e.into_inner()))
}

/// A photo that's been stood up to go with a draft: which draft's, the key it has there, and its new file with the extension that goes with that (none: it couldn't be).
pub type Stood = ((String, pyr_proto::control::ChannelId), String, Option<(Vec<u8>, &'static str)>);

fn stood() -> &'static std::sync::Mutex<Vec<Stood>> {
    static S: std::sync::OnceLock<std::sync::Mutex<Vec<Stood>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

/// Stands a photo up that lies in its file ([`lies`]), on a thread of its own (see `take_stood`): made anew without its note, as good as it was, so everybody sees it standing, whichever Pyr they have.
pub fn stand_up_async(draft: (String, pyr_proto::control::ChannelId), key: String, bytes: std::sync::Arc<Vec<u8>>, limit: u64, ctx: &egui::Context) {
    let ctx = ctx.clone();
    let _ = std::thread::Builder::new().name("pyr-stand".into()).spawn(move || {
        let up = upright(&bytes).and_then(|img| still_within(img, limit * 96 / 100, &[95, 88])).ok();
        stood().lock().unwrap_or_else(|e| e.into_inner()).push((draft, key, up));
        ctx.request_repaint();
    });
}

/// Photos stood up since last time.
pub fn take_stood() -> Vec<Stood> {
    std::mem::take(&mut *stood().lock().unwrap_or_else(|e| e.into_inner()))
}

/// The name a picture's file has once it's another kind of file: "IMG_12.PNG" as a "jpg" is "IMG_12.jpg".
pub fn renamed(name: &str, ext: &str) -> String {
    format!("{}.{ext}", std::path::Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or("image"))
}

/// Files copied (in File Explorer, say) and pasted: their names and bytes (big ones left out).
pub fn clipboard_files() -> Vec<(String, Vec<u8>)> {
    let Ok(mut cb) = arboard::Clipboard::new() else { return Vec::new() };
    let Ok(paths) = cb.get().file_list() else { return Vec::new() };
    let small: Vec<std::path::PathBuf> = paths.into_iter().filter(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= 200 << 20)).take(10).collect();
    read_files(&small)
}

/// The first frame's size without decoding everything (for layout before the image loads).
#[allow(dead_code)]
pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let d = r.into_decoder().ok()?;
    Some(d.dimensions())
}

/// What a file dialog was opened for. Dialogs run on their own thread: the window (and,
/// through the shared state it reads each frame, voice) must never wait on one.
#[derive(Clone, Debug, PartialEq)]
pub enum PickFor {
    Avatar,
    ServerIcon(String),
    Emoji(String),
    Attach(String, pyr_proto::control::ChannelId),
    /// A sound file for a server's soundboard (picking nothing is reported too, as no files).
    Sound(String),
    /// An add-on (.wasm) to try (the Studio's Made one in Rust).
    AddonFile,
    /// Pictures to add as a server's own GIFs (its key).
    ServerGif(String),
    /// Files for the project that's open in the Studio; and the picture behind the chat of a skin that is.
    StudioFile,
    StudioPicture,
    /// Pictures for someone's whiteboard in the call (0.17.3).
    Whiteboard(pyr_proto::control::SessionId),
    /// Whoever's being made for a server's casino (its key): a picture of them (0.18.1).
    Character(String),
}

type Picked = (PickFor, Vec<(String, Vec<u8>)>);

fn picks() -> &'static std::sync::Mutex<Vec<Picked>> {
    static P: std::sync::OnceLock<std::sync::Mutex<Vec<Picked>>> = std::sync::OnceLock::new();
    P.get_or_init(Default::default)
}

static DIALOG_CLOSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A file dialog closed since the last call. (Keys pressed in it can leave the window
/// thinking they're still held down.)
pub fn dialog_closed() -> bool {
    DIALOG_CLOSED.swap(false, std::sync::atomic::Ordering::SeqCst)
}

fn wanted() -> &'static std::sync::Mutex<Option<(PickFor, bool)>> {
    static W: std::sync::OnceLock<std::sync::Mutex<Option<(PickFor, bool)>>> = std::sync::OnceLock::new();
    W.get_or_init(Default::default)
}

/// Asks for the system's picture chooser. It opens right after this frame is drawn (see
/// `run_wanted_dialog`), when nothing is holding the shared state, so voice and messages
/// carry on while it's open. Results come from `take_picked`.
pub fn pick_async(what: PickFor, multiple: bool, ctx: &egui::Context) {
    *wanted().lock().unwrap() = Some((what, multiple));
    ctx.request_repaint();
}

/// Files of any kind chosen to send in a direct message or group (0.13.13): the server, the
/// conversation and the files' paths (they're read a part at a time as they go).
type PickedFiles = (String, pyr_proto::control::ChannelId, Vec<std::path::PathBuf>);

fn wanted_files() -> &'static std::sync::Mutex<Option<(String, pyr_proto::control::ChannelId)>> {
    static W: std::sync::OnceLock<std::sync::Mutex<Option<(String, pyr_proto::control::ChannelId)>>> = std::sync::OnceLock::new();
    W.get_or_init(Default::default)
}

fn files_picked() -> &'static std::sync::Mutex<Vec<PickedFiles>> {
    static F: std::sync::OnceLock<std::sync::Mutex<Vec<PickedFiles>>> = std::sync::OnceLock::new();
    F.get_or_init(Default::default)
}

/// Asks for the system's file chooser for files of any kind to send in a direct message or
/// group (opened between frames, like `pick_async`). Results come from `take_picked_files`.
pub fn pick_files_async(key: String, channel: pyr_proto::control::ChannelId, ctx: &egui::Context) {
    *wanted_files().lock().unwrap() = Some((key, channel));
    ctx.request_repaint();
}

/// Files chosen to send since the last call.
pub fn take_picked_files() -> Vec<PickedFiles> {
    std::mem::take(&mut *files_picked().lock().unwrap())
}

/// Where to save a file from a direct message: (server, file id, its name).
fn wanted_save() -> &'static std::sync::Mutex<Option<(String, String, String)>> {
    static W: std::sync::OnceLock<std::sync::Mutex<Option<(String, String, String)>>> = std::sync::OnceLock::new();
    W.get_or_init(Default::default)
}

fn saves_picked() -> &'static std::sync::Mutex<Vec<(String, String, std::path::PathBuf)>> {
    static F: std::sync::OnceLock<std::sync::Mutex<Vec<(String, String, std::path::PathBuf)>>> = std::sync::OnceLock::new();
    F.get_or_init(Default::default)
}

/// Asks where to save a file from a direct message (the system's Save dialog, opened between
/// frames). The answer comes from `take_picked_saves`.
pub fn save_file_async(key: String, file_id: String, name: String, ctx: &egui::Context) {
    *wanted_save().lock().unwrap() = Some((key, file_id, name));
    ctx.request_repaint();
}

/// Places picked to save files from direct messages: (server, file id, where).
pub fn take_picked_saves() -> Vec<(String, String, std::path::PathBuf)> {
    std::mem::take(&mut *saves_picked().lock().unwrap())
}

/// Whether a file (by its name and size) is a picture that goes with a message as one (the
/// rest are sent as files, in direct messages and groups).
pub fn goes_as_picture(name: &str, size: u64, limit: u64) -> bool {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp") && size <= limit
}

/// Opens a chooser asked for with `pick_async` or `pick_folder_async`. Call between frames only.
pub fn run_wanted_dialog() {
    if let Some((key, channel)) = wanted_files().lock().unwrap().take() {
        let paths = rfd::FileDialog::new().set_title("Choose files to send").pick_files();
        DIALOG_CLOSED.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(paths) = paths.filter(|p| !p.is_empty()) {
            files_picked().lock().unwrap().push((key, channel, paths));
        }
    }
    if let Some((key, id, name)) = wanted_save().lock().unwrap().take() {
        let path = rfd::FileDialog::new().set_title("Save file").set_file_name(&name).save_file();
        DIALOG_CLOSED.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(path) = path {
            saves_picked().lock().unwrap().push((key, id, path));
        }
    }
    if let Some((what, title)) = wanted_folder().lock().unwrap().take() {
        let dir = match what {
            FolderFor::PluginZip => rfd::FileDialog::new().set_title(title).add_filter("Zip files", &["zip"]).pick_file(),
            _ => rfd::FileDialog::new().set_title(title).pick_folder(),
        };
        DIALOG_CLOSED.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(d) = dir {
            folders().lock().unwrap().push((what, d));
        }
    }
    let Some((what, multiple)) = wanted().lock().unwrap().take() else { return };
    if let PickFor::Sound(_) = what {
        let file = pick_sound();
        DIALOG_CLOSED.store(true, std::sync::atomic::Ordering::SeqCst);
        picks().lock().unwrap().push((what, file.into_iter().collect()));
        return;
    }
    if let PickFor::AddonFile = what {
        let file = rfd::FileDialog::new()
            .set_title("Choose an add-on to try")
            .add_filter("Pyr add-ons", &["wasm"])
            .pick_file()
            .filter(|p| std::fs::metadata(p).map(|m| m.len() <= 8 << 20).unwrap_or(false));
        DIALOG_CLOSED.store(true, std::sync::atomic::Ordering::SeqCst);
        let files = file.map(|p| read_files(&[p])).unwrap_or_default();
        if !files.is_empty() {
            picks().lock().unwrap().push((what, files));
        }
        return;
    }
    let files = if multiple { pick_images() } else { pick_image().into_iter().collect() };
    DIALOG_CLOSED.store(true, std::sync::atomic::Ordering::SeqCst);
    if !files.is_empty() {
        picks().lock().unwrap().push((what, files));
    }
}

/// The most of a sound file read (far more than the 3 minutes kept of any sound).
const MAX_SOUND_FILE: u64 = 256 << 20;

/// Pick a sound file (its start, for a very big one).
fn pick_sound() -> Option<(String, Vec<u8>)> {
    use std::io::Read;
    let path = rfd::FileDialog::new()
        .set_title("Choose a sound")
        .add_filter("Sounds", &["mp3", "wav", "ogg", "oga", "opus", "flac", "m4a", "aac", "mp4", "ings"])
        .add_filter("All files", &["*"])
        .pick_file()?;
    let name = path.file_name()?.to_string_lossy().to_string();
    let mut bytes = Vec::new();
    std::fs::File::open(&path).ok()?.take(MAX_SOUND_FILE).read_to_end(&mut bytes).ok()?;
    Some((name, bytes))
}

/// What a chosen folder is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FolderFor {
    /// Where server backups go (Settings).
    Backups,
    /// A backup to bring a server back from (creating a server).
    Restore,
    /// Where to start a new add-on (the Studio's Made one in Rust).
    NewAddon,
    /// A plugin's folder, to send in for the Pyr Library.
    PluginSource,
    /// A .zip of a plugin's folder, to send in (a file, not a folder: chosen as one).
    PluginZip,
    /// A skin's folder, to try on (Settings → Appearance).
    TrySkin,
}

fn wanted_folder() -> &'static std::sync::Mutex<Option<(FolderFor, &'static str)>> {
    static W: std::sync::OnceLock<std::sync::Mutex<Option<(FolderFor, &'static str)>>> = std::sync::OnceLock::new();
    W.get_or_init(Default::default)
}

fn folders() -> &'static std::sync::Mutex<Vec<(FolderFor, std::path::PathBuf)>> {
    static F: std::sync::OnceLock<std::sync::Mutex<Vec<(FolderFor, std::path::PathBuf)>>> = std::sync::OnceLock::new();
    F.get_or_init(Default::default)
}

/// Asks for the system's folder chooser, opened between frames like `pick_async` (a dialog
/// opened while drawing would hold the shared state, and with it voice and messages, until it
/// closes). Results come from `take_folders`.
pub fn pick_folder_async(what: FolderFor, title: &'static str, ctx: &egui::Context) {
    *wanted_folder().lock().unwrap() = Some((what, title));
    ctx.request_repaint();
}

/// Folders chosen since the last call.
pub fn take_folders() -> Vec<(FolderFor, std::path::PathBuf)> {
    std::mem::take(&mut *folders().lock().unwrap())
}

/// Pictures chosen since the last call.
pub fn take_picked() -> Vec<Picked> {
    std::mem::take(&mut *picks().lock().unwrap())
}


/// Development builds only: `PYR_DEV_PICK=<picture>;<picture>` is what's chosen, with no chooser opened. (A test's Pyr runs on a desktop nobody sees.)
#[cfg(debug_assertions)]
fn picked_for_me() -> Option<Vec<(String, Vec<u8>)>> {
    let all = pyr_proto::env_var("DEV_PICK")?;
    Some(read_files(&all.split(';').map(std::path::PathBuf::from).collect::<Vec<_>>()))
}

/// Pick image files with the system's file dialog (multiple).
pub fn pick_images() -> Vec<(String, Vec<u8>)> {
    #[cfg(debug_assertions)]
    if let Some(all) = picked_for_me() {
        return all;
    }
    let Some(paths) = rfd::FileDialog::new()
        .set_title("Choose images")
        .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp"])
        .pick_files()
    else {
        return Vec::new();
    };
    read_files(&paths)
}

pub fn pick_image() -> Option<(String, Vec<u8>)> {
    #[cfg(debug_assertions)]
    if let Some(all) = picked_for_me() {
        return all.into_iter().next();
    }
    let path = rfd::FileDialog::new()
        .set_title("Choose a picture")
        .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp"])
        .pick_file()?;
    read_files(&[path]).into_iter().next()
}

pub fn read_files(paths: &[std::path::PathBuf]) -> Vec<(String, Vec<u8>)> {
    paths
        .iter()
        .filter_map(|p| {
            let name = p.file_name()?.to_string_lossy().to_string();
            Some((name, std::fs::read(p).ok()?))
        })
        .collect()
}

/// Save an image where the person chooses.
pub fn save_as(name: &str, bytes: &[u8]) -> Result<bool, String> {
    let Some(path) = rfd::FileDialog::new().set_title("Save image").set_file_name(name).save_file() else { return Ok(false) };
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(true)
}

/// (For tests.) A photo as a phone writes one: a JPEG, with a note in it of which way it's to be turned.
#[cfg(test)]
pub(crate) fn a_phones(img: &image::RgbImage, note: Option<u8>) -> Vec<u8> {
    let mut out = Vec::new();
    img.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95)).unwrap();
    let Some(way) = note else { return out };
    // (The note: one entry, "Orientation", in a block of its own right after the file's first two bytes.)
    let mut e = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    e.extend([way, 0, 0, 0, 0, 0, 0, 0]);
    let mut with = vec![0xff, 0xd8, 0xff, 0xe1];
    with.extend((e.len() as u16 + 2).to_be_bytes());
    with.extend(e);
    with.extend(&out[2..]);
    with
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// (0.18.1) A photo that lies on its side, with a note in the file of how it's to be turned, stands up, whichever of the eight ways it lies; and one with no such note stays the file it was. (Whoever was
    /// photographed upright on a phone lay across the card a character's made on, and in their profile picture.)
    #[test]
    fn a_photo_stands_up() {
        // 40 across and 60 down: red over blue, with green down the left edge.
        let up = image::RgbImage::from_fn(40, 60, |x, y| image::Rgb(if x < 12 { [0, 200, 0] } else if y < 30 { [220, 0, 0] } else { [0, 0, 220] }));
        let stands = |img: &image::RgbImage| {
            let is = |x: u32, y: u32, c: usize| (0..3).all(|i| if i == c { img[(x, y)][i] > 150 } else { img[(x, y)][i] < 90 });
            img.dimensions() == (40, 60) && is(5, 10, 1) && is(5, 50, 1) && is(30, 10, 0) && is(30, 50, 2)
        };
        assert!(stands(&up));
        for way in 1..=8u8 {
            // (How it lies in the file, so that turned that way it stands: the turn undone.)
            use image::imageops::*;
            let lies = match way {
                2 => flip_horizontal(&up),
                3 => rotate180(&up),
                4 => flip_vertical(&up),
                5 => flip_horizontal(&rotate90(&up)),
                6 => rotate270(&up),
                7 => flip_horizontal(&rotate270(&up)),
                8 => rotate90(&up),
                _ => up.clone(),
            };
            let file = a_phones(&lies, Some(way));
            assert!(stands(&upright(&file).unwrap().to_rgb8()), "way {way}: {:?}", upright(&file).unwrap().to_rgb8().dimensions());
            // (And one that's over what a server takes is made smaller the right way up.)
            let (sent, ext) = shrink_to_fit(&file, 25 << 20).unwrap();
            assert_eq!((super::lies(&file), super::lies(&sent), ext), (way != 1, false, "jpg"), "way {way}");
            assert!(stands(&load_limited(&sent).unwrap().to_rgb8()), "way {way}, sent");
            // (On a whiteboard, and as an emoji.)
            for made in [small_still(&file, 100, 1 << 20).unwrap(), make_emoji(&file).unwrap().0] {
                assert!(stands(&load_limited(&made).unwrap().to_rgb8()), "way {way}, made small");
            }
            let stood = stood_up(file.clone(), 100);
            assert_eq!(stood == file, way == 1, "way {way}");
            assert!(stands(&load_limited(&stood).unwrap().to_rgb8()), "way {way}, as another file");
            assert_eq!(pyr_proto::control::image_size(&stood_up(file, 30)), Some(if way == 1 { (40, 60) } else { (20, 30) }), "way {way}, and small");
        }
        let plain = a_phones(&up, None);
        assert_eq!(stood_up(plain.clone(), 30), plain);
        assert!(!lies(&plain) && !lies(b"not a picture"));
        assert_eq!((renamed("IMG_12.JPEG", "jpg"), renamed("a.b.png", "jpg"), renamed("photo", "jpg")), ("IMG_12.jpg".into(), "a.b.jpg".into(), "photo.jpg".into()));
        assert_eq!(stood_up(b"not a picture".to_vec(), 30), b"not a picture");
        assert!(upright(b"not a picture").is_err());
    }

    #[test]
    fn a_copied_picture_is_a_bitmap_and_a_file_too() {
        // 3 × 2: red, see-through, blue / green, white, half see-through black.
        let px = [[255, 0, 0, 255], [9, 9, 9, 0], [0, 0, 255, 255], [0, 255, 0, 255], [255, 255, 255, 255], [0, 0, 0, 128]];
        let img = image::RgbaImage::from_raw(3, 2, px.concat()).unwrap();
        let dib = dib_of(&img);
        let u32_at = |i: usize| u32::from_le_bytes(dib[i..i + 4].try_into().unwrap());
        assert_eq!((u32_at(0), u32_at(4), u32_at(8)), (40, 3, 2), "header, width, height (bottom up)");
        assert_eq!(u16::from_le_bytes([dib[14], dib[15]]), 24, "three bytes a pixel");
        // Rows of 9 bytes padded to 12, the bottom one first, blue green red, on white.
        assert_eq!(dib.len(), 40 + 2 * 12);
        assert_eq!(&dib[40..52], &[0, 255, 0, 255, 255, 255, 127, 127, 127, 0, 0, 0]);
        assert_eq!(&dib[52..64], &[0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 0, 0]);
        // Its file keeps its name, made safe, with the extension its kind of picture has.
        let png = b"\x89PNG\r\n\x1a\n....";
        let gif = b"GIF89a....";
        assert_eq!(file_name_for("cat.gif", gif), "cat.gif");
        assert_eq!(file_name_for("pasted-image", png), "pasted-image.png");
        assert_eq!(file_name_for("a/b\\c:d*.gif", gif), "a_b_c_d_.gif");
        assert_eq!(file_name_for("  ", gif), "picture.gif");
        assert_eq!(file_name_for(".hidden", png), "hidden.png");
    }

    #[test]
    fn a_pictures_own_color_is_its_strongest_hue() {
        let image = |px: &dyn Fn(usize) -> [u8; 4]| {
            let bytes: Vec<u8> = (0..64 * 64).flat_map(px).collect();
            egui::ColorImage::from_rgba_unmultiplied([64, 64], &bytes)
        };
        // Mostly near black, with a blue dragon on it and a few green sparks (Bluelight's).
        let dragon = image(&|i| match i {
            i if i % 5 == 0 => [30, 140, 230, 255],
            i if i % 37 == 0 => [120, 220, 60, 255],
            _ => [8, 10, 14, 255],
        });
        let (h, s, _) = crate::theme::hsl(accent_of(&dragon).unwrap());
        assert!((190.0..230.0).contains(&(h * 360.0)) && s > 0.5, "blue: {} {s}", h * 360.0);
        // Black and white: grey.
        let grey = image(&|i| if i % 2 == 0 { [20, 20, 20, 255] } else { [230, 230, 230, 255] });
        assert!(crate::theme::hsl(accent_of(&grey).unwrap()).1 < 0.1);
        // All see-through: none.
        assert_eq!(accent_of(&image(&|_| [255, 0, 0, 0])), None);
        // Its tile: deep and rich in that blue, darker at the top.
        let (top, bottom) = crate::theme::tile_tint(accent_of(&dragon).unwrap());
        let (ht, st, lt) = crate::theme::hsl(top);
        let (hb, sb, lb) = crate::theme::hsl(bottom);
        assert!(((ht - h).abs() * 360.0) < 8.0 && ((hb - h).abs() * 360.0) < 8.0, "{ht} {hb} {h}");
        assert!(st > 0.4 && sb > 0.4 && lt < lb && lb < 0.25, "{st} {sb} {lt} {lb}");
        // A grey picture keeps a grey tile.
        let (_, gs, _) = crate::theme::hsl(crate::theme::tile_tint(accent_of(&grey).unwrap()).1);
        assert!(gs < 0.1);
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 100, 50, 255]));
        let mut out = Vec::new();
        image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    }

    #[test]
    fn avatars_are_square_256_pngs() {
        let a = make_avatar(&png(400, 300)).unwrap();
        let img = image::load_from_memory(&a).unwrap();
        assert_eq!((img.width(), img.height()), (256, 256));
        assert!(make_avatar(b"not an image").is_err());
    }

    #[test]
    fn decodes_and_shrinks() {
        let d = decode(&png(3200, 100), 1600, false).unwrap();
        assert!(d.moves.is_none() && d.smaller);
        assert_eq!(d.first.size, [1600, 50]);
        assert!(!decode(&png(300, 100), 1600, false).unwrap().smaller);
    }

    #[test]
    fn decodes_animated_gifs() {
        use image::codecs::gif::GifEncoder;
        let mut out = Vec::new();
        {
            let mut enc = GifEncoder::new(&mut out);
            for i in 0..3u8 {
                let img = image::RgbaImage::from_pixel(20, 10, image::Rgba([i * 80, 0, 0, 255]));
                let f = image::Frame::from_parts(img, 0, 0, image::Delay::from_numer_denom_ms(70, 1));
                enc.encode_frame(f).unwrap();
            }
        }
        let f = decode(&out, 1600, false).unwrap().moves.unwrap();
        assert_eq!((f.len(), f.shows(1)), (3, Duration::from_millis(70)));
        assert_eq!(pyr_proto::control::image_size(&out), Some((20, 10)));
    }

    /// An animated WebP of `n` frames 16×8 (lossless, 30 ms each), put together by hand:
    /// RIFF, VP8X (animated), ANIM, then an ANMF around each frame's VP8L.
    fn animated_webp(n: usize) -> Vec<u8> {
        let (w, h) = (16u32, 8u32);
        let chunk = |out: &mut Vec<u8>, fourcc: &[u8], data: &[u8]| {
            out.extend_from_slice(fourcc);
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(data);
            if data.len() % 2 == 1 {
                out.push(0);
            }
        };
        let mut body = Vec::new();
        let mut vp8x = vec![0x12, 0, 0, 0];
        vp8x.extend_from_slice(&(w - 1).to_le_bytes()[..3]);
        vp8x.extend_from_slice(&(h - 1).to_le_bytes()[..3]);
        chunk(&mut body, b"VP8X", &vp8x);
        chunk(&mut body, b"ANIM", &[0, 0, 0, 0, 0, 0]);
        for i in 0..n {
            let img = image::RgbaImage::from_pixel(w, h, image::Rgba([(i * 60) as u8, 40, 0, 255]));
            let mut one = Vec::new();
            image::ImageEncoder::write_image(image::codecs::webp::WebPEncoder::new_lossless(&mut one), img.as_raw(), w, h, image::ExtendedColorType::Rgba8).unwrap();
            let vp8l = &one[12..];
            assert_eq!(&vp8l[..4], b"VP8L");
            let mut anmf = vec![0, 0, 0, 0, 0, 0];
            anmf.extend_from_slice(&(w - 1).to_le_bytes()[..3]);
            anmf.extend_from_slice(&(h - 1).to_le_bytes()[..3]);
            anmf.extend_from_slice(&30u32.to_le_bytes()[..3]);
            anmf.push(0);
            anmf.extend_from_slice(vp8l);
            chunk(&mut body, b"ANMF", &anmf);
        }
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        out.extend_from_slice(b"WEBP");
        out.extend_from_slice(&body);
        out
    }

    /// An animated PNG of `n` frames 12×6, 40 ms each.
    fn apng(n: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 12, 6);
            enc.set_color(png::ColorType::Rgba);
            enc.set_animated(n, 0).unwrap();
            enc.set_frame_delay(40, 1000).unwrap();
            let mut w = enc.write_header().unwrap();
            for i in 0..n {
                let img = image::RgbaImage::from_pixel(12, 6, image::Rgba([0, (i * 70) as u8, 90, 255]));
                w.write_image_data(img.as_raw()).unwrap();
            }
            w.finish().unwrap();
        }
        out
    }

    #[test]
    fn webp_and_png_pictures_move_too() {
        let webp = animated_webp(3);
        assert!(is_animated(&webp));
        let f = decode(&webp, 1600, false).unwrap().moves.unwrap();
        assert_eq!(f.len(), 3, "every frame of an animated WebP");
        assert_eq!(f.shows(1), Duration::from_millis(30));
        let mut p = Player::default();
        assert!(p.go_to(&f, 2));
        let px = p.now().pixels[0];
        assert!((px.r() as i32 - 120).abs() <= 2 && (px.g() as i32 - 40).abs() <= 2 && px.b() <= 2, "frame 3's color: {px:?}");
        // Just the first, when that's all that's wanted.
        assert!(decode(&webp, 1600, true).unwrap().moves.is_none());

        let moving = apng(4);
        assert!(is_animated(&moving));
        let f = decode(&moving, 1600, false).unwrap().moves.unwrap();
        assert_eq!((f.len(), f.shows(3)), (4, Duration::from_millis(40)), "every frame of an animated PNG");

        // Still pictures don't count as moving.
        assert!(!is_animated(&png(4, 4)));
        let mut one = Vec::new();
        image::codecs::gif::GifEncoder::new(&mut one).encode_frame(image::Frame::new(image::RgbaImage::new(4, 4))).unwrap();
        assert!(!is_animated(&one), "a GIF of one frame");
    }

    /// A GIF of `n` frames `side` across: of one color each, or of noise, which packs into nothing less.
    fn big_gif(n: u32, side: u32, noise: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = image::codecs::gif::GifEncoder::new_with_speed(&mut out, 30);
        let mut r = 1u32;
        for i in 0..n {
            let img = image::RgbaImage::from_fn(side, side, |_, _| {
                r ^= r << 13;
                r ^= r >> 17;
                r ^= r << 5;
                if noise { image::Rgba([r as u8, (r >> 8) as u8, (r >> 16) as u8, 255]) } else { image::Rgba([(i * 2) as u8, 0, 0, 255]) }
            });
            enc.encode_frame(image::Frame::from_parts(img, 0, 0, image::Delay::from_numer_denom_ms(50, 1))).unwrap();
        }
        drop(enc);
        out
    }

    /// (They were each a texture: 130 frames kept 640 by 640 are 213 MB, and were made smaller till they
    /// came to 192.) Now a big one keeps its size, unless it really is that much to keep.
    #[test]
    fn a_huge_animation_keeps_its_size_and_takes_little() {
        let d = decode(&big_gif(130, 700, false), 1600, false).unwrap();
        let f = d.moves.unwrap();
        assert_eq!((f.len(), f.size), (130, [MAX_ANIM_SIDE as usize; 2]), "every frame, as big as they're shown");
        assert!(d.smaller && f.bytes < 4 << 20, "{} bytes", f.bytes);
        let d = decode(&big_gif(40, 640, true), 1600, false).unwrap();
        let f = d.moves.unwrap();
        assert!(f.len() == 40 && f.bytes <= ANIM_BUDGET && f.size[0] <= 640, "{} bytes, {:?}", f.bytes, f.size);
        // One that won't fit in what a picture's given is made smaller, and all of it kept.
        let d = decode(&big_gif(130, 660, true), 1600, false).unwrap();
        let f = d.moves.unwrap();
        assert!(f.len() == 130 && f.bytes <= ANIM_BUDGET && f.size[0] < 640, "{} bytes, {:?}", f.bytes, f.size);
    }

    /// A picture's decoded as big as its place wants, and again, bigger, when a bigger one does: what's
    /// there is shown meanwhile. Never again for a smaller place, or when it's all there is.
    #[test]
    fn a_picture_is_decoded_as_big_as_its_shown() {
        assert_eq!([side_for(100.0, 1.0), side_for(256.0, 1.0), side_for(256.1, 1.0), side_for(400.0, 1.5), side_for(550.0, 2.0), side_for(9000.0, 2.0)], [256, 256, 512, 768, 1100, 1600]);
        let ctx = egui::Context::default();
        let mut images = Images::default();
        let photo = Arc::new(png(2000, 1000));
        let wait = |images: &mut Images, side: u32, wide: f32| {
            let until = std::time::Instant::now() + Duration::from_secs(20);
            loop {
                let mut now = None;
                let _ = ctx.run(Default::default(), |ctx| now = images.get(ctx, "a", Some(photo.clone()), side).frame(0.0).map(|f| f.1.x));
                if now == Some(wide) {
                    return;
                }
                assert!(std::time::Instant::now() < until, "still {now:?}, not {wide}");
                // (Once it's been there, it's never gone.)
                assert!(now.is_some() || side == 512);
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        wait(&mut images, 512, 512.0);
        assert_eq!(images.bytes, (512 * 256 * 4, 0));
        wait(&mut images, 1600, 1600.0);
        assert_eq!(images.bytes, (1600 * 800 * 4, 0), "one of it");
        wait(&mut images, 256, 1600.0);
        assert!(images.has("a"));
        images.forget("a");
        assert_eq!((images.bytes, images.has("a")), ((0, 0), false));
    }

    /// (0.16.24) A picture that's playing goes on by itself between the window's passes, on the same
    /// texture, and only while it's shown playing: that's all the window's painted again for.
    #[test]
    fn a_playing_picture_goes_on_by_itself() {
        let ctx = egui::Context::default();
        let mut images = Images::default();
        let gif = Arc::new(big_gif(30, 64, false));
        let until = std::time::Instant::now() + Duration::from_secs(20);
        while !images.has("g") && std::time::Instant::now() < until {
            let _ = ctx.run(Default::default(), |ctx| {
                images.get(ctx, "g", Some(gif.clone()), 640);
            });
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut pass = 0;
        let mut show = |images: &mut Images, t: f64| {
            let mut id = None;
            let _ = ctx.run(Default::default(), |ctx| {
                pass = ctx.cumulative_pass_nr();
                id = images.get(ctx, "g", Some(gif.clone()), 640).frame(t).map(|f| f.0);
            });
            (id.unwrap(), pass)
        };
        // (Its frames are 50 ms each: from 10 ms into the first.)
        let (id, pass) = show(&mut images, 0.01);
        let t0 = std::time::Instant::now();
        let (mut changes, mut asleep) = (0, Duration::ZERO);
        while t0.elapsed() < Duration::from_millis(600) {
            let was = changes;
            let (left, gone_on) = images.play_on(pass);
            let left = left.expect("it's playing");
            assert!(left <= Duration::from_millis(50));
            let delta = ctx.tex_manager().write().take_delta();
            assert!(delta.set.iter().all(|d| d.0 == id) && delta.free.is_empty(), "on the texture it's shown with");
            changes += delta.set.len();
            assert_eq!(gone_on, changes > was, "it says so when there's another frame, and only then");
            std::thread::sleep(left);
            asleep += left;
        }
        assert!((8..=13).contains(&changes), "{changes} frames in 600 ms, asleep for {asleep:?}");
        // Shown still, or not at all: it rests.
        let (_, pass) = show(&mut images, 0.0);
        assert_eq!(images.play_on(pass), (None, false));
        let (_, shown) = show(&mut images, 0.2);
        assert!(images.play_on(shown).0.is_some() && images.play_on(shown + 1) == (None, false));
        // What's due is put on a beat, so many at once don't have the window painted for each.
        let beats: std::collections::HashSet<_> = (0..40).map(|i| (next_beat(Duration::from_micros(20_000 + i * 100)).duration_since(t0).as_secs_f64() * 600.0).round() as i64).collect();
        assert!(beats.len() <= 2, "{beats:?}");
    }

    /// A moving picture shown still in one place and moving in another, in the same frame of the window:
    /// each as it should be; and the frames that aren't shown aren't on the graphics card.
    #[test]
    fn a_moving_picture_has_two_textures() {
        let ctx = egui::Context::default();
        let mut images = Images::default();
        let gif = Arc::new(big_gif(30, 64, false));
        let until = std::time::Instant::now() + Duration::from_secs(20);
        while !images.has("g") && std::time::Instant::now() < until {
            let _ = ctx.run(Default::default(), |ctx| {
                images.get(ctx, "g", Some(gif.clone()), 640);
            });
            std::thread::sleep(Duration::from_millis(5));
        }
        let before = ctx.tex_manager().read().num_allocated();
        let mut seen = std::collections::HashSet::new();
        for i in 0..90 {
            let out = ctx.run(Default::default(), |ctx| {
                let t = images.get(ctx, "g", Some(gif.clone()), 640);
                let (still, moving) = (t.frame(0.0).unwrap().0, t.frame(i as f64 * 0.05 + 0.001).unwrap().0);
                // (At its first frame too: the next goes on the same texture, with nothing laid out.)
                assert_ne!(still, moving, "at {i}");
                seen.insert(moving);
                assert_eq!(t.index_at(i as f64 * 0.05 + 0.001), i % 30);
            });
            // One picture's worth goes to the graphics card a frame, however long the GIF.
            assert!(out.textures_delta.set.len() <= 1);
        }
        assert_eq!(seen.len(), 1);
        assert_eq!(ctx.tex_manager().read().num_allocated(), before + 1);
    }

    #[test]
    fn moving_profile_pictures_stay_moving() {
        let webp = animated_webp(4);
        let gif = make_avatar_crop(&webp, 0.5, 0.5, 1.0).unwrap();
        assert!(is_animated(&gif), "still moving");
        assert!(gif.len() as u64 <= pyr_proto::control::MAX_AVATAR_BYTES);
        let f = decode(&gif, 256, false).unwrap().moves.unwrap();
        assert_eq!((f.len(), f.size), (4, [8, 8]), "the square of a 16×8 picture");
        // A still one is still the usual PNG.
        let still = make_avatar_crop(&png(40, 20), 0.5, 0.5, 1.0).unwrap();
        assert!(still.starts_with(b"\x89PNG"));
    }

    #[test]
    fn too_big_pictures_are_made_smaller_to_fit() {
        // A noisy still picture (hard to compress): to JPEG, and smaller, under the limit.
        let mut rng = 7u32;
        let img = image::RgbImage::from_fn(900, 700, |_, _| {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            image::Rgb([rng as u8, (rng >> 8) as u8, (rng >> 16) as u8])
        });
        let mut big = Vec::new();
        image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut big), image::ImageFormat::Png).unwrap();
        let limit = 300 << 10;
        assert!(can_shrink(&big, limit));
        let (small, ext) = shrink_to_fit(&big, limit).unwrap();
        assert!(small.len() as u64 <= limit, "{}", small.len());
        assert_eq!(ext, "jpg");
        assert!(check_attachment("small.jpg", &small, limit).is_ok());
        // A moving one stays moving (a GIF).
        let moving = animated_webp(6);
        let (gif, ext) = shrink_to_fit(&moving, moving.len() as u64 / 2 + 2000).unwrap();
        assert_eq!(ext, "gif");
        assert!(is_animated(&gif));
    }

    #[test]
    fn jpeg_and_webp_sizes_match_the_decoder() {
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(37, 21, image::Rgb([1, 2, 3])));
        let mut jpg = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut jpg), image::ImageFormat::Jpeg).unwrap();
        assert_eq!(pyr_proto::control::image_size(&jpg), Some((37, 21)));
        let mut webp = Vec::new();
        image::DynamicImage::ImageRgba8(img.to_rgba8()).write_to(&mut std::io::Cursor::new(&mut webp), image::ImageFormat::WebP).unwrap();
        assert_eq!(pyr_proto::control::image_size(&webp), Some((37, 21)));
    }

    #[test]
    fn attachments_must_be_images() {
        assert!(check_attachment("a.png", &png(2, 2), 10 << 20).is_ok());
        assert!(check_attachment("a.exe", b"MZ\x90\x00", 10 << 20).is_err());
    }

    #[test]
    fn avatar_crop_takes_the_chosen_square() {
        // 40x20: left half red, right half blue. Zoomed on the right, the picture is blue.
        let mut img = image::RgbaImage::new(40, 20);
        for (x, _, p) in img.enumerate_pixels_mut() {
            *p = if x < 20 { image::Rgba([255, 0, 0, 255]) } else { image::Rgba([0, 0, 255, 255]) };
        }
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let out = super::make_avatar_crop(&png, 0.75, 0.5, 0.5).unwrap();
        let got = image::load_from_memory(&out).unwrap().to_rgba8();
        assert_eq!(got.dimensions(), (256, 256));
        assert_eq!(got.get_pixel(128, 128).0, [0, 0, 255, 255]);
        // Out-of-range centres are pulled back inside the picture.
        assert!(super::make_avatar_crop(&png, 5.0, -3.0, 1.0).is_ok());
    }

    #[test]
    fn emoji_pictures_are_small() {
        let mut big = image::RgbaImage::new(600, 300);
        big.put_pixel(0, 0, image::Rgba([1, 2, 3, 255]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(big).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let (out, animated) = super::make_emoji(&png).unwrap();
        assert!(!animated);
        let got = image::load_from_memory(&out).unwrap();
        assert_eq!((got.width(), got.height()), (128, 64));
        assert_eq!(super::emoji_name_from("C:\\pics\\Party Cat!.png"), "Party_Cat");
        assert_eq!(super::emoji_name_from("x.gif"), "emojix");
        assert!(pyr_proto::control::valid_emoji_name(&super::emoji_name_from("a b c d e f g h i j k l m n o p q r s t.png")));
    }

    #[test]
    fn decompression_bombs_are_not_decoded() {
        // A tiny GIF claiming a 60000x60000 canvas.
        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&60000u16.to_le_bytes());
        gif.extend_from_slice(&60000u16.to_le_bytes());
        gif.extend_from_slice(&[0, 0, 0, 0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x4c, 1, 0, 0x3b]);
        assert!(super::decode(&gif, 400, false).is_err());
        assert!(super::load_limited(&gif).is_err());
        assert!(super::check_attachment("bomb.gif", &gif, 10 << 20).is_err());
        // A PNG header claiming 100000x100000.
        let mut png = png(2, 2);
        png[16..20].copy_from_slice(&100_000u32.to_be_bytes());
        png[20..24].copy_from_slice(&100_000u32.to_be_bytes());
        assert!(super::decode(&png, 400, false).is_err());
    }
}
