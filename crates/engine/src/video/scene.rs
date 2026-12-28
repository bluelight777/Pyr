//! (0.17.3) Scenes: a share that's put together from several things, as OBS does it. Screens, windows, cameras, pictures, words and
//! colours are laid on a canvas, one over another, and what comes out is shared like any screen. gorpnostic: "an advanced screenshare
//! feature, there's an editor, kinda like obs: a camera, window capture, and some other stuff".
//!
//! To the rest of Pyr it's a source like the others, called `scene:1080` (how high it's made). One [`Mixer`] runs however many look at it
//! (the share, and the editor's own view), with one capture for each thing that's seen: a camera can't be opened twice, and a screen
//! needn't be. It ends when nobody looks any more. The scenes themselves are [`change`]d while it runs, and it follows.
//!
//! What it costs: a thing's scaled only when it has a new picture, the canvas is put together only when something on it changed, and
//! nothing's drawn that's under something that covers it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, Weak};
use std::time::{Duration, Instant};

use ab_glyph::{Font, ScaleFont};
use anyhow::Result;
use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};

use super::capture::{CaptureHandle, FrameSlot, Trouble, start_camera, start_screen};
use super::codec::{PixelFormat, RawFrame, Scaler};

/// What a source that's a scene is called: this and how high it's made.
pub const SOURCE: &str = "scene:";
/// The canvas everything's place is on, whatever size it's made at.
pub const CANVAS: (f32, f32) = (1920.0, 1080.0);
/// How long one scene takes to become another.
const FADE: Duration = Duration::from_millis(260);
/// The longest a new scene waits for its captures before it's shown without them.
const PATIENCE: Duration = Duration::from_millis(1500);
/// How often one that didn't start, or stopped, is tried again.
const AGAIN: Duration = Duration::from_secs(3);
/// The most things in a scene, and scenes.
pub const MOST: usize = 24;

// ------------------------------------------------------------------ what a scene is

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum What {
    /// A screen, a window or a test picture: its source, by the name it's had (a window has another number the next time).
    Screen { source: String, name: String, window: bool },
    Camera { source: String, name: String },
    Picture { path: PathBuf },
    Words { text: String, color: [u8; 3], plate: bool },
    Color { color: [u8; 3] },
}

/// How something fills its place when it's of another shape.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fill {
    /// All of it, with room left beside it.
    #[default]
    Whole,
    /// Its place filled, and its edges cut off.
    Cover,
    Stretch,
}

/// A colour that isn't shown: the green screen behind somebody.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub color: [u8; 3],
    /// How much of what's like it goes too, 0 to 1.
    pub reach: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Item {
    pub id: u64,
    pub what: What,
    /// Left, top, width and height on the canvas.
    pub at: [f32; 4],
    pub shown: bool,
    pub locked: bool,
    /// How much of it is cut off at its left, top, right and bottom, 0 to 1.
    pub crop: [f32; 4],
    pub fill: Fill,
    pub opacity: f32,
    /// How round its corners are: 1 is a circle.
    pub round: f32,
    pub flip: bool,
    pub border: f32,
    pub border_color: [u8; 3],
    pub key: Option<Key>,
}

impl Default for Item {
    fn default() -> Self {
        Item {
            id: 0,
            what: What::Color { color: [0; 3] },
            at: [0.0, 0.0, CANVAS.0, CANVAS.1],
            shown: true,
            locked: false,
            crop: [0.0; 4],
            fill: Fill::Whole,
            opacity: 1.0,
            round: 0.0,
            flip: false,
            border: 0.0,
            border_color: [255; 3],
            key: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Scene {
    pub id: u64,
    pub name: String,
    /// What's at the back first.
    pub items: Vec<Item>,
}

/// My scenes, and which one's on.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Scenes {
    pub scenes: Vec<Scene>,
    pub on: u64,
}

impl Scenes {
    pub fn current(&self) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == self.on).or(self.scenes.first())
    }

    pub fn current_mut(&mut self) -> Option<&mut Scene> {
        let at = self.scenes.iter().position(|s| s.id == self.on).unwrap_or(0);
        self.scenes.get_mut(at)
    }

    /// A number nothing here has yet.
    pub fn new_id(&self) -> u64 {
        self.scenes.iter().flat_map(|s| s.items.iter().map(|i| i.id).chain([s.id])).max().unwrap_or(0) + 1
    }
}

struct Kept {
    scenes: Scenes,
    /// Counts the changes.
    version: u64,
}

static KEPT: RwLock<Kept> = RwLock::new(Kept { scenes: Scenes { scenes: Vec::new(), on: 0 }, version: 0 });

/// My scenes, as they are now.
pub fn scenes() -> Scenes {
    KEPT.read().scenes.clone()
}

/// They're these from now on, in what's being shared too.
pub fn change(to: Scenes) {
    let mut k = KEPT.write();
    if k.scenes != to {
        k.scenes = to;
        k.version += 1;
    }
}

/// Those kept in `file` (none: there are none yet, or it can't be read).
pub fn load(file: &Path) -> Option<Scenes> {
    serde_json::from_slice(&std::fs::read(file).ok()?).map_err(|e| tracing::warn!("scenes: {} can't be read ({e})", file.display())).ok()
}

/// (Beside the old ones first: a PC that goes off meanwhile keeps those.)
pub fn save(file: &Path, scenes: &Scenes) -> Result<()> {
    let new = file.with_extension("new");
    std::fs::write(&new, serde_json::to_vec_pretty(scenes)?)?;
    Ok(std::fs::rename(new, file)?)
}

/// What the app has that this needs: a picture read from a file (RGBA), and the letters words are written in.
#[derive(Clone, Copy)]
pub struct Tools {
    pub picture: fn(&Path) -> Option<RawFrame>,
    pub font: &'static [u8],
}

static TOOLS: OnceLock<Tools> = OnceLock::new();

pub fn tools(t: Tools) {
    let _ = TOOLS.set(t);
}

/// Cameras are turned off in Settings: none's opened for a scene either.
static NO_CAMERAS: AtomicBool = AtomicBool::new(false);

pub fn no_cameras(off: bool) {
    NO_CAMERAS.store(off, Ordering::Relaxed);
}

// ------------------------------------------------------------------ words

fn font() -> Option<&'static ab_glyph::FontRef<'static>> {
    static F: OnceLock<Option<ab_glyph::FontRef<'static>>> = OnceLock::new();
    F.get_or_init(|| ab_glyph::FontRef::try_from_slice(TOOLS.get()?.font).ok()).as_ref()
}

/// The room left round words on a plate, in heights of a line.
const PLATE: (f32, f32) = (0.42, 0.18);

/// How wide `text` is for its height, for a place its own shape.
pub fn words_shape(text: &str, plate: bool) -> f32 {
    let Some(f) = font() else { return 4.0 };
    let f = f.as_scaled(100.0);
    let widest = text.split('\n').map(|l| line_width(&f, l)).fold(20.0f32, f32::max) / f.height();
    let lines = text.split('\n').count() as f32;
    let (px, py) = if plate { PLATE } else { (0.04, 0.0) };
    (widest + 2.0 * px) / (lines + 2.0 * py)
}

fn line_width<F: Font, S: ScaleFont<F>>(f: &S, line: &str) -> f32 {
    let mut w = 0.0;
    let mut last = None;
    for c in line.chars() {
        let g = f.glyph_id(c);
        w += last.map_or(0.0, |l| f.kern(l, g)) + f.h_advance(g);
        last = Some(g);
    }
    w
}

/// `text` in a picture `h` high (RGBA), its lines in the middle.
fn words(text: &str, color: [u8; 3], plate: bool, h: u32) -> Option<RawFrame> {
    let font = font()?;
    let h = h.clamp(8, 2160);
    let w = ((h as f32 * words_shape(text, plate)).ceil() as u32).clamp(8, 7680);
    let lines: Vec<&str> = text.split('\n').collect();
    let pad = if plate { PLATE.1 } else { 0.0 };
    let line_h = h as f32 / (lines.len() as f32 + 2.0 * pad);
    // (A font's size is by its em, not by the height of its lines.)
    let unit = font.as_scaled(100.0).height() / 100.0;
    let f = font.as_scaled(line_h / unit);
    let mut data = vec![0u8; (w * h * 4) as usize];
    if plate {
        let round = Mask::new(w, h, line_h * 0.32, 0.0);
        for (px, a) in data.chunks_exact_mut(4).zip(&round.cover) {
            px.copy_from_slice(&[12, 13, 16, (*a as u32 * 205 / 255) as u8]);
        }
    } else {
        for px in data.chunks_exact_mut(4) {
            px[..3].copy_from_slice(&color);
        }
    }
    for (i, line) in lines.iter().enumerate() {
        let mut x = (w as f32 - line_width(&f, line)) / 2.0;
        let y = line_h * (pad + i as f32) + f.ascent();
        let mut last = None;
        for c in line.chars() {
            let id = f.glyph_id(c);
            x += last.map_or(0.0, |l| f.kern(l, id));
            last = Some(id);
            if let Some(o) = font.outline_glyph(id.with_scale_and_position(f.scale(), ab_glyph::point(x, y))) {
                let b = o.px_bounds();
                o.draw(|gx, gy, c| {
                    let (px, py) = (gx as i32 + b.min.x as i32, gy as i32 + b.min.y as i32);
                    if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 {
                        return;
                    }
                    let o = ((py as u32 * w + px as u32) * 4) as usize;
                    let (a, under) = (c.clamp(0.0, 1.0), data[o + 3] as f32 / 255.0);
                    let all = a + under * (1.0 - a);
                    for k in 0..3 {
                        let mixed = if all > 0.0 { (color[k] as f32 * a + data[o + k] as f32 * under * (1.0 - a)) / all } else { 0.0 };
                        data[o + k] = mixed as u8;
                    }
                    data[o + 3] = (all * 255.0 + 0.5) as u8;
                });
            }
            x += f.h_advance(id);
        }
    }
    Some(RawFrame { width: w, height: h, format: PixelFormat::Rgba, data })
}

// ------------------------------------------------------------------ where things go

/// A part of a picture, and where on what's made it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Put {
    /// Of the picture: left, top, width, height.
    from: [f64; 4],
    /// Where to: left, top, width, height, all of it to be seen.
    to: [u32; 4],
    /// And all of its place, where some of it's off the canvas: left, top, width, height.
    all: [i32; 4],
}

/// Where a picture of `size` goes, on a canvas made `out` big. (`None`: nothing of it's to be seen.)
fn put(i: &Item, size: (u32, u32), out: (u32, u32)) -> Option<Put> {
    let (sw, sh) = (size.0 as f64, size.1 as f64);
    let c = i.crop.map(|v| v.clamp(0.0, 0.95) as f64);
    let mut from = [sw * c[0], sh * c[1], sw * (1.0 - c[0] - c[2]), sh * (1.0 - c[1] - c[3])];
    let k = out.0 as f64 / CANVAS.0 as f64;
    let mut to = i.at.map(|v| v as f64 * k);
    if from[2] < 1.0 || from[3] < 1.0 || to[2] < 1.0 || to[3] < 1.0 {
        return None;
    }
    match i.fill {
        Fill::Stretch => {}
        Fill::Whole => {
            let s = (to[2] / from[2]).min(to[3] / from[3]);
            let (w, h) = (from[2] * s, from[3] * s);
            to = [to[0] + (to[2] - w) / 2.0, to[1] + (to[3] - h) / 2.0, w, h];
        }
        Fill::Cover => {
            let s = (to[2] / from[2]).max(to[3] / from[3]);
            let (w, h) = (to[2] / s, to[3] / s);
            from = [from[0] + (from[2] - w) / 2.0, from[1] + (from[3] - h) / 2.0, w, h];
        }
    }
    let (l, t) = (to[0].round(), to[1].round());
    let (r, b) = ((to[0] + to[2]).round().max(l + 1.0), (to[1] + to[3]).round().max(t + 1.0));
    let (vl, vt, vr, vb) = (l.max(0.0), t.max(0.0), r.min(out.0 as f64), b.min(out.1 as f64));
    if vr <= vl || vb <= vt {
        return None;
    }
    // (What's seen of it, as parts of its place: the other way round where it's mirrored.)
    let (mut a, mut z) = ((vl - l) / (r - l), (vr - l) / (r - l));
    if i.flip {
        (a, z) = (1.0 - z, 1.0 - a);
    }
    let (ta, tz) = ((vt - t) / (b - t), (vb - t) / (b - t));
    let from = [from[0] + from[2] * a, from[1] + from[3] * ta, from[2] * (z - a), from[3] * (tz - ta)];
    Some(Put { from, to: [vl as u32, vt as u32, (vr - vl) as u32, (vb - vt) as u32], all: [l as i32, t as i32, (r - l) as i32, (b - t) as i32] })
}

/// Where something shown whole is on the canvas, for the editor: `at`, less the room beside it.
pub fn place(i: &Item, size: (u32, u32)) -> [f32; 4] {
    if i.fill != Fill::Whole || size.0 == 0 || size.1 == 0 {
        return i.at;
    }
    let (w, h) = (size.0 as f32 * (1.0 - i.crop[0] - i.crop[2]).max(0.05), size.1 as f32 * (1.0 - i.crop[1] - i.crop[3]).max(0.05));
    let s = (i.at[2] / w).min(i.at[3] / h);
    [i.at[0] + (i.at[2] - w * s) / 2.0, i.at[1] + (i.at[3] - h * s) / 2.0, w * s, h * s]
}

/// Round corners and a border: how much of each pixel's there, and how much of it's border.
struct Mask {
    cover: Vec<u8>,
    border: Option<Vec<u8>>,
}

impl Mask {
    fn new(w: u32, h: u32, r: f32, border: f32) -> Mask {
        Mask::part([0, 0, w as i32, h as i32], [0, 0, w, h], r, border)
    }

    /// That of the part `to` of a place `all`.
    fn part(all: [i32; 4], to: [u32; 4], r: f32, border: f32) -> Mask {
        let (w, h) = (all[2] as f32, all[3] as f32);
        let r = r.min(w / 2.0).min(h / 2.0);
        let n = (to[2] * to[3]) as usize;
        let mut cover = Vec::with_capacity(n);
        let mut edge = (border > 0.0).then(|| Vec::with_capacity(n));
        for y in 0..to[3] {
            let py = (to[1] + y) as f32 - all[1] as f32 + 0.5;
            for x in 0..to[2] {
                let px = (to[0] + x) as f32 - all[0] as f32 + 0.5;
                // (How far inside the edge it is.)
                let (qx, qy) = ((px - w / 2.0).abs() - (w / 2.0 - r), (py - h / 2.0).abs() - (h / 2.0 - r));
                let inside = r - (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0));
                cover.push(((inside + 0.5).clamp(0.0, 1.0) * 255.0) as u8);
                if let Some(e) = &mut edge {
                    e.push(((border - inside + 0.5).clamp(0.0, 1.0) * 255.0) as u8);
                }
            }
        }
        Mask { cover, border: edge }
    }
}

/// `under` with `a` of 255 parts of `over` on it.
#[inline(always)]
fn mix(over: u8, under: u8, a: u32) -> u8 {
    let v = over as u32 * a + under as u32 * (255 - a) + 128;
    ((v + (v >> 8)) >> 8) as u8
}

/// How much of a pixel (BGRA) stays, with `key`'s colour gone.
struct Keying {
    cb: f32,
    cr: f32,
    near: f32,
    far: f32,
}

impl Keying {
    fn new(k: Key) -> Keying {
        let (cb, cr) = Self::hue(k.color[0] as f32, k.color[1] as f32, k.color[2] as f32);
        let near = 12.0 + k.reach.clamp(0.0, 1.0) * 90.0;
        Keying { cb, cr, near, far: near + 26.0 }
    }

    fn hue(r: f32, g: f32, b: f32) -> (f32, f32) {
        (-0.169 * r - 0.331 * g + 0.5 * b, 0.5 * r - 0.419 * g - 0.081 * b)
    }

    fn apply(&self, px: &mut [u8]) {
        for p in px.chunks_exact_mut(4) {
            let (cb, cr) = Self::hue(p[2] as f32, p[1] as f32, p[0] as f32);
            let d = (cb - self.cb).hypot(cr - self.cr);
            let a = ((d - self.near) / (self.far - self.near)).clamp(0.0, 1.0);
            p[3] = (p[3] as f32 * a) as u8;
            // (Green light on their hair and shoulders: no greener than it's red or blue.)
            if self.cb < 0.0 && self.cr < 0.0 && d < self.far * 1.8 {
                p[1] = p[1].min(p[0].max(p[2]));
            }
        }
    }
}

// ------------------------------------------------------------------ what's captured

/// One screen, window or camera, for as many things as show it.
struct Feed {
    slot: Arc<FrameSlot>,
    state: Arc<Mutex<Opening>>,
    /// Its newest picture, and how many there have been.
    frame: Option<Arc<RawFrame>>,
    version: u64,
}

#[derive(Default)]
struct Opening {
    capture: Option<CaptureHandle>,
    trouble: Option<String>,
    /// It's being opened.
    busy: bool,
    again: Option<Instant>,
    /// Nobody wants it any more: once it's open it's closed again.
    over: bool,
}

/// What something shows, if it's captured: its source, whether it's a camera, and the window's name.
fn captured(w: &What) -> Option<(&str, bool, Option<&str>)> {
    match w {
        What::Screen { source, name, window } => Some((source, false, window.then_some(name))),
        What::Camera { source, .. } => Some((source, true, None)),
        _ => None,
    }
}

/// Opens `source`. (It can take seconds: on a thread of its own.)
fn open(source: &str, camera: bool, window: Option<&str>, slot: Arc<FrameSlot>, fps: u32) -> Result<CaptureHandle> {
    if camera {
        anyhow::ensure!(!NO_CAMERAS.load(Ordering::Relaxed), "cameras are turned off in Settings");
        return start_camera(source, 1280, 720, 30, slot);
    }
    match window {
        // The window that had this number may be gone, and the number another's: it's by its name too.
        Some(name) if source.starts_with("win:") => {
            let all = super::list_screens();
            let same = all.iter().find(|s| s.id == source).or_else(|| all.iter().find(|s| s.id.starts_with("win:") && s.name == name));
            let found = same.ok_or_else(|| anyhow::anyhow!("that window isn't open"))?;
            start_screen(&found.id, fps, slot)
        }
        _ => start_screen(source, fps, slot),
    }
}

impl Feed {
    fn new() -> Feed {
        Feed { slot: Arc::new(FrameSlot::default().unframed()), state: Default::default(), frame: None, version: 0 }
    }

    /// Opens it if it isn't (again, some time after it went wrong), and takes what's new. Whether there's something new.
    fn step(&mut self, source: &str, camera: bool, window: Option<&str>, fps: u32) -> bool {
        {
            let mut s = self.state.lock();
            if let Some(t) = s.capture.as_ref().and_then(|c| c.trouble()) {
                let (Trouble::Gone(why) | Trouble::Broken(why)) = t;
                s.trouble = Some(why);
                s.again = Some(Instant::now() + AGAIN);
                later(s.capture.take());
            }
            if s.capture.is_none() && !s.busy && s.again.is_none_or(|t| Instant::now() >= t) {
                s.busy = true;
                let (state, slot) = (self.state.clone(), self.slot.clone());
                let (source, window) = (source.to_string(), window.map(str::to_string));
                let _ = std::thread::Builder::new().name("pyr-scene-open".into()).spawn(move || {
                    let got = open(&source, camera, window.as_deref(), slot, fps);
                    let mut s = state.lock();
                    s.busy = false;
                    match got {
                        Ok(c) if s.over => {
                            drop(s);
                            drop(c);
                        }
                        Ok(c) => (s.capture, s.trouble, s.again) = (Some(c), None, None),
                        Err(e) => {
                            tracing::info!("scenes: {source}: {e:#}");
                            (s.trouble, s.again) = (Some(format!("{e:#}")), Some(Instant::now() + AGAIN));
                        }
                    }
                });
            }
        }
        let new = self.slot.take_wait(Duration::ZERO).filter(|f| f.width > 0 && f.height > 0 && f.data.len() >= (f.width * f.height) as usize * f.bytes_per_pixel());
        let any = new.is_some();
        if let Some(f) = new {
            self.frame = Some(Arc::new(f));
            self.version += 1;
        }
        any
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        let mut s = self.state.lock();
        s.over = true;
        later(s.capture.take());
    }
}

/// Stopping a capture waits for it: not here.
fn later(c: Option<CaptureHandle>) {
    if let Some(c) = c {
        let _ = std::thread::Builder::new().name("pyr-scene-close".into()).spawn(move || drop(c));
    }
}

// ------------------------------------------------------------------ putting it together

/// Something as it's laid on what's made: scaled and ready.
struct Layer {
    item: Item,
    /// Its picture, where it isn't captured.
    still: Option<Arc<RawFrame>>,
    /// The picture that's in `px`: which one of its feed's.
    of: u64,
    size: (u32, u32),
    put: Option<Put>,
    mask: Option<Mask>,
    /// BGRA, `put.to` big.
    px: Vec<u8>,
    /// Nothing shows through it.
    solid: bool,
    resizer: Resizer,
}

impl Layer {
    fn new(item: Item) -> Layer {
        Layer { item, still: None, of: u64::MAX, size: (0, 0), put: None, mask: None, px: Vec::new(), solid: false, resizer: Resizer::new() }
    }

    /// Scales `f` (its picture number `nth`) to where it goes.
    fn make(&mut self, f: &RawFrame, nth: u64, out: (u32, u32)) {
        self.of = nth;
        let i = &self.item;
        let size = (f.width, f.height);
        let to = put(i, size, out);
        let k = out.0 as f32 / CANVAS.0;
        if to != self.put || self.size != size || self.mask.is_none() {
            self.mask = to.filter(|_| i.round > 0.0 || i.border > 0.0).map(|p| Mask::part(p.all, p.to, i.round.clamp(0.0, 1.0) * p.all[2].min(p.all[3]) as f32 / 2.0, i.border * k));
        }
        (self.put, self.size) = (to, size);
        let Some(p) = to else {
            self.px.clear();
            return;
        };
        let (w, h) = (p.to[2], p.to[3]);
        let alpha = f.format == PixelFormat::Rgba && self.still.is_some();
        let pt = if f.format == PixelFormat::Rgb { PixelType::U8x3 } else { PixelType::U8x4 };
        let exact = p.from[2] == w as f64 && p.from[3] == h as f64 && p.from[0].fract() == 0.0 && p.from[1].fract() == 0.0;
        let bpp = f.bytes_per_pixel();
        let (fx, fy) = (p.from[0] as usize, p.from[1] as usize);
        // A screen as big as what's made, the most there is to move: its rows go straight into the memory the last one had.
        let straight = exact && !alpha && bpp == 4;
        if straight {
            self.px.resize((w * h * 4) as usize, 255);
            let swap = f.format == PixelFormat::Rgba;
            in_rows(&mut self.px, w, |rows, top| {
                for (y, row) in rows.chunks_exact_mut(w as usize * 4).enumerate() {
                    let from = &f.data[((fy + top as usize + y) * f.width as usize + fx) * 4..][..row.len()];
                    for (o, i) in row.chunks_exact_mut(4).zip(from.chunks_exact(4)) {
                        // (What Windows' capture leaves in a pixel's fourth part isn't how much of it's there.)
                        let px = if swap { [i[2], i[1], i[0], 255] } else { [i[0], i[1], i[2], 255] };
                        o.copy_from_slice(&px);
                    }
                }
            });
        }
        let scaled: Vec<u8> = if straight {
            Vec::new()
        } else if exact {
            let mut v = Vec::with_capacity((w * h) as usize * bpp);
            for y in 0..h as usize {
                let at = ((fy + y) * f.width as usize + fx) * bpp;
                v.extend_from_slice(&f.data[at..at + w as usize * bpp]);
            }
            v
        } else {
            let len = (f.width * f.height) as usize * bpp;
            let Ok(src) = ImageRef::new(f.width, f.height, &f.data[..len], pt) else { return };
            let mut dst = Image::new(w, h, pt);
            // (Made smaller, words on a screen stay crisp this way: as `Scaler::sharp`.)
            let how = if p.from[2] > w as f64 { FilterType::CatmullRom } else { FilterType::Bilinear };
            let opts = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(how)).use_alpha(alpha).crop(p.from[0], p.from[1], p.from[2], p.from[3]);
            if let Err(e) = self.resizer.resize(&src, &mut dst, &opts) {
                tracing::debug!("scenes: {e:?}");
                return;
            }
            dst.into_vec()
        };
        self.px = match f.format {
            _ if straight => std::mem::take(&mut self.px),
            PixelFormat::Bgra => scaled,
            PixelFormat::Rgba => {
                let mut v = scaled;
                v.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
                v
            }
            PixelFormat::Rgb => {
                let mut v = vec![255u8; (w * h * 4) as usize];
                v.chunks_exact_mut(4).zip(scaled.chunks_exact(3)).for_each(|(o, i)| (o[0], o[1], o[2]) = (i[2], i[1], i[0]));
                v
            }
        };
        if !alpha && !straight && f.format != PixelFormat::Rgb {
            self.px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        }
        if i.flip {
            for row in self.px.chunks_exact_mut(w as usize * 4) {
                let (mut a, mut z) = (0, w as usize - 1);
                while a < z {
                    for b in 0..4 {
                        row.swap(a * 4 + b, z * 4 + b);
                    }
                    (a, z) = (a + 1, z - 1);
                }
            }
        }
        if let Some(key) = i.key {
            Keying::new(key).apply(&mut self.px);
        }
        if let Some(m) = &self.mask {
            if let Some(e) = &m.border {
                let c = i.border_color;
                for (p, a) in self.px.chunks_exact_mut(4).zip(e).filter(|x| *x.1 > 0) {
                    let a = *a as u32;
                    (p[0], p[1], p[2], p[3]) = (mix(c[2], p[0], a), mix(c[1], p[1], a), mix(c[0], p[2], a), mix(255, p[3], a));
                }
            }
            for (p, a) in self.px.chunks_exact_mut(4).zip(&m.cover).filter(|x| *x.1 < 255) {
                p[3] = mix(p[3], 0, *a as u32);
            }
        }
        let opacity = (i.opacity.clamp(0.0, 1.0) * 255.0) as u32;
        if opacity < 255 {
            self.px.chunks_exact_mut(4).for_each(|p| p[3] = mix(p[3], 0, opacity));
        }
        self.solid = !alpha && i.key.is_none() && i.round == 0.0 && opacity == 255;
    }

    /// Lays it on the rows from `top` of what's made (`w` wide).
    fn lay(&self, rows: &mut [u8], top: u32, w: u32) {
        let Some(p) = self.put.filter(|p| self.px.len() == (p.to[2] * p.to[3] * 4) as usize) else { return };
        let high = (rows.len() / (w as usize * 4)) as u32;
        for y in p.to[1].max(top)..(p.to[1] + p.to[3]).min(top + high) {
            let n = p.to[2] as usize * 4;
            let from = &self.px[(y - p.to[1]) as usize * n..][..n];
            let to = &mut rows[((y - top) * w + p.to[0]) as usize * 4..][..n];
            if self.solid {
                to.copy_from_slice(from);
                continue;
            }
            for (o, s) in to.chunks_exact_mut(4).zip(from.chunks_exact(4)) {
                match s[3] {
                    0 => {}
                    255 => o.copy_from_slice(s),
                    a => (o[0], o[1], o[2]) = (mix(s[0], o[0], a as u32), mix(s[1], o[1], a as u32), mix(s[2], o[2], a as u32)),
                }
            }
        }
    }

    fn covers(&self, out: (u32, u32)) -> bool {
        self.solid && self.put.is_some_and(|p| p.to == [0, 0, out.0, out.1])
    }
}

/// `n` threads' worth of rows of a picture `w` wide.
fn in_rows(px: &mut [u8], w: u32, f: impl Fn(&mut [u8], u32) + Sync) {
    let row = w as usize * 4;
    let high = px.len() / row;
    let each = high.div_ceil(4).max(1);
    std::thread::scope(|s| {
        let mut parts = px.chunks_mut(each * row).enumerate();
        let first = parts.next();
        for (n, part) in parts {
            let f = &f;
            s.spawn(move || f(part, (n * each) as u32));
        }
        if let Some((_, part)) = first {
            f(part, 0);
        }
    });
}

/// All of it, in `px` (what was in it is laid over: it's asked for once, not for every picture).
fn together(layers: &[Layer], out: (u32, u32), px: &mut Vec<u8>) {
    let seen = &layers[layers.iter().rposition(|l| l.covers(out)).unwrap_or(0)..];
    px.resize((out.0 * out.1 * 4) as usize, 0);
    in_rows(px, out.0, |rows, top| {
        if !seen.first().is_some_and(|l| l.covers(out)) {
            rows.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[0, 0, 0, 255]));
        }
        seen.iter().for_each(|l| l.lay(rows, top, out.0));
    });
}

/// What the editor's told of each thing: how big its picture is, and what's the matter with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub size: (u32, u32),
    pub trouble: Option<String>,
}

/// What it costs, for the tests and the editor: how many pictures a second, and how long each takes to make.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cost {
    pub fps: f32,
    pub ms: f32,
}

type View = (u32, u32, Vec<u8>);

struct Mixer {
    /// Where the share takes what's made from: how big and how often, and its slot.
    live: Mutex<Option<(u32, u32, Weak<FrameSlot>)>>,
    /// How many look at the small one.
    looking: AtomicU32,
    view: Mutex<Option<Arc<View>>>,
    views: AtomicU64,
    told: Mutex<HashMap<u64, Told>>,
    cost: Mutex<Cost>,
}

/// The one there is. (It's made when it's first wanted, and it's gone with the last who does.)
fn mixer() -> Arc<Mixer> {
    static ONE: Mutex<Weak<Mixer>> = Mutex::new(Weak::new());
    let mut one = ONE.lock();
    if let Some(m) = one.upgrade() {
        return m;
    }
    let m = Arc::new(Mixer {
        live: Mutex::new(None),
        looking: AtomicU32::new(0),
        view: Mutex::new(None),
        views: AtomicU64::new(0),
        told: Default::default(),
        cost: Default::default(),
    });
    *one = Arc::downgrade(&m);
    let weak = Arc::downgrade(&m);
    if let Err(e) = std::thread::Builder::new().name("pyr-scene".into()).spawn(move || run(weak)) {
        tracing::warn!("scenes: {e}");
    }
    m
}

/// How big and how often it's made.
fn made(live: Option<(u32, u32)>) -> ((u32, u32), u32) {
    let (h, fps) = live.unwrap_or((1080, 30));
    ((h * 16 / 9 & !1, h & !1), fps.clamp(1, 60))
}

fn run(mixer: Weak<Mixer>) {
    let mut feeds: HashMap<String, Feed> = HashMap::new();
    let mut layers: Vec<Layer> = Vec::new();
    let mut stills: HashMap<PathBuf, Option<Arc<RawFrame>>> = HashMap::new();
    let (mut version, mut on, mut out) = (u64::MAX, 0, (0, 0));
    // The scene that's going, while the new one's captures open and it fades in.
    let mut last: Option<Vec<u8>> = None;
    let mut going: Option<(Vec<u8>, Instant, Option<Instant>)> = None;
    let mut small = Scaler::default();
    let mut next = Instant::now();
    let mut given = 0usize;
    let mut last_view = Instant::now() - Duration::from_secs(1);
    let (mut count, mut spent, mut since) = (0u32, Duration::ZERO, Instant::now());
    while let Some(m) = mixer.upgrade() {
        let live = m.live.lock().clone();
        let slot = live.as_ref().and_then(|l| l.2.upgrade());
        let (size, fps) = made(live.as_ref().filter(|_| slot.is_some()).map(|l| (l.0, l.1)));
        let began = Instant::now();
        // What's changed about the scene.
        let mut changed = size != out;
        if size != out {
            out = size;
            (last, going) = (None, None);
            layers.iter_mut().for_each(|l| l.of = u64::MAX);
        }
        let now_version = KEPT.read().version;
        if now_version != version {
            version = now_version;
            changed = true;
            let (id, items) = KEPT.read().scenes.current().map(|s| (s.id, s.items.clone())).unwrap_or_default();
            if id != on {
                on = id;
                going = last.clone().map(|l| (l, Instant::now(), None));
            }
            let mut old: HashMap<u64, Layer> = layers.drain(..).map(|l| (l.item.id, l)).collect();
            for item in items.into_iter().filter(|i| i.shown) {
                match old.remove(&item.id).filter(|l| l.item == item) {
                    Some(l) => layers.push(l),
                    None => layers.push(Layer::new(item)),
                }
            }
            feeds.retain(|k, _| layers.iter().any(|l| captured(&l.item.what).is_some_and(|c| c.0 == k)));
        }
        // What's captured of it.
        let mut told: HashMap<u64, Told> = HashMap::new();
        for l in &layers {
            if let Some((source, camera, window)) = captured(&l.item.what) {
                if told.is_empty() || !layers.iter().take_while(|x| x.item.id != l.item.id).any(|x| captured(&x.item.what).is_some_and(|c| c.0 == source)) {
                    feeds.entry(source.to_string()).or_insert_with(Feed::new).step(source, camera, window, fps);
                }
                if let Some(f) = feeds.get(source) {
                    told.insert(l.item.id, Told { size: f.frame.as_ref().map_or((0, 0), |f| (f.width, f.height)), trouble: f.state.lock().trouble.clone() });
                }
            }
        }
        // Its pictures, scaled where they're new: each on a thread of its own when there are several.
        let mut work: Vec<(&mut Layer, Arc<RawFrame>, u64)> = Vec::new();
        for l in &mut layers {
            let new = match captured(&l.item.what) {
                Some((source, ..)) => feeds.get(source).filter(|f| f.version != l.of).and_then(|f| Some((f.frame.clone()?, f.version))),
                None if l.of == u64::MAX => {
                    let one = |c: [u8; 3]| Some(Arc::new(RawFrame { width: 2, height: 2, format: PixelFormat::Rgb, data: c.repeat(4) }));
                    l.still = match &l.item.what {
                        What::Picture { path } => stills.entry(path.clone()).or_insert_with(|| (TOOLS.get()?.picture)(path).map(Arc::new)).clone(),
                        What::Words { text, color, plate } => {
                            // (Written at the size it's seen at.)
                            let high = (l.item.at[3] * out.0 as f32 / CANVAS.0).min(l.item.at[2] * out.0 as f32 / CANVAS.0 / words_shape(text, *plate).max(0.01));
                            words(text, *color, *plate, high.round() as u32).map(Arc::new)
                        }
                        What::Color { color } => {
                            l.item.fill = Fill::Stretch;
                            one(*color)
                        }
                        _ => None,
                    };
                    l.still.clone().map(|f| (f, 0))
                }
                None => None,
            };
            if captured(&l.item.what).is_none() {
                let trouble = l.still.is_none().then(|| "that picture can't be read".to_string()).filter(|_| matches!(l.item.what, What::Picture { .. }));
                told.insert(l.item.id, Told { size: l.still.as_ref().map_or((0, 0), |f| (f.width, f.height)), trouble });
            }
            if let Some((f, nth)) = new {
                work.push((l, f, nth));
            }
        }
        changed |= !work.is_empty();
        if work.len() == 1 {
            work.drain(..).for_each(|(l, f, nth)| l.make(&f, nth, out));
        } else {
            std::thread::scope(|s| {
                for (l, f, nth) in work {
                    s.spawn(move || l.make(&f, nth, out));
                }
            });
        }
        if *m.told.lock() != told {
            *m.told.lock() = told;
        }
        // One scene becomes another once all of the new one is there, or it's waited long enough.
        let mut hold = false;
        if let Some((_, at, fading)) = &mut going {
            if fading.is_none() {
                let ready = layers.iter().all(|l| captured(&l.item.what).is_none_or(|c| feeds.get(c.0).is_some_and(|f| f.frame.is_some() || f.state.lock().trouble.is_some())));
                hold = !ready && at.elapsed() < PATIENCE;
                if !hold {
                    *fading = Some(Instant::now());
                }
            }
            changed = true;
        }
        let new_eyes = slot.as_ref().map_or(0, |s| Arc::as_ptr(s) as usize);
        let first = new_eyes != given && new_eyes != 0;
        given = new_eyes;
        if (changed || first || last.is_none()) && !hold {
            let mut px = last.take().unwrap_or_default();
            together(&layers, out, &mut px);
            let done = match &going {
                Some((from, _, Some(at))) if at.elapsed() < FADE && from.len() == px.len() => {
                    let a = (at.elapsed().as_secs_f32() / FADE.as_secs_f32() * 255.0) as u32;
                    let row = out.0 as usize * 4;
                    in_rows(&mut px, out.0, |rows, top| {
                        let n = rows.len();
                        rows.iter_mut().zip(&from[top as usize * row..][..n]).for_each(|(new, old)| *new = mix(*new, *old, a));
                    });
                    false
                }
                _ => true,
            };
            if done {
                going = None;
            }
            if let Some(s) = &slot {
                s.put(RawFrame { width: out.0, height: out.1, format: PixelFormat::Bgra, data: px.clone() });
            }
            last = Some(px);
            count += 1;
            spent += began.elapsed();
            m.views.fetch_add(1, Ordering::Relaxed);
        }
        // The editor's view of it.
        if m.looking.load(Ordering::Relaxed) > 0 && last_view.elapsed() >= Duration::from_millis(30) {
            static SEEN: AtomicU64 = AtomicU64::new(u64::MAX);
            let nth = m.views.load(Ordering::Relaxed);
            if m.view.lock().is_none() || SEEN.load(Ordering::Relaxed) != nth {
                SEEN.store(nth, Ordering::Relaxed);
                last_view = Instant::now();
                if let Some(px) = last.take() {
                    let mut f = RawFrame { width: out.0, height: out.1, format: PixelFormat::Bgra, data: px };
                    let v = super::codec::preview_rgba(&mut small, &mut f, 960, 540);
                    last = Some(f.data);
                    *m.view.lock() = v.map(Arc::new);
                }
            }
        }
        if since.elapsed() >= Duration::from_secs(1) {
            let t = since.elapsed().as_secs_f32();
            *m.cost.lock() = Cost { fps: count as f32 / t, ms: if count == 0 { 0.0 } else { spent.as_secs_f32() * 1000.0 / count as f32 } };
            (count, spent, since) = (0, Duration::ZERO, Instant::now());
        }
        drop((m, slot));
        next += Duration::from_secs_f64(1.0 / fps as f64);
        match next.checked_duration_since(Instant::now()) {
            Some(d) => std::thread::sleep(d),
            None => next = Instant::now(),
        }
    }
}

/// How many shares of a scene are going.
static SHARES: AtomicU32 = AtomicU32::new(0);

/// Whether what I share is a scene.
pub fn live() -> bool {
    SHARES.load(Ordering::Relaxed) > 0
}

/// The scene that's on, as a screen is captured (`source`: `scene:1080`).
pub fn start(source: &str, fps: u32, slot: Arc<FrameSlot>) -> Option<Result<CaptureHandle>> {
    let high: u32 = source.strip_prefix(SOURCE)?.parse().ok().filter(|h| (360..=2160).contains(h)).unwrap_or(1080);
    let stop = Arc::new(AtomicBool::new(false));
    let (st, m) = (stop.clone(), mixer());
    *m.live.lock() = Some((high, fps, Arc::downgrade(&slot)));
    SHARES.fetch_add(1, Ordering::Relaxed);
    let t = std::thread::Builder::new().name("pyr-scene-share".into()).spawn(move || {
        while !st.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(40));
        }
        SHARES.fetch_sub(1, Ordering::Relaxed);
        let mut live = m.live.lock();
        // (Only this share's: another may have begun meanwhile.)
        if live.as_ref().is_some_and(|l| std::ptr::eq(l.2.as_ptr(), Arc::as_ptr(&slot))) {
            *live = None;
        }
    });
    Some(t.map(|t| CaptureHandle::thread(stop, t)).map_err(Into::into))
}

/// The editor's look at the scene that's on: it runs for as long as this is kept.
pub struct Look(Arc<Mixer>);

impl Look {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Look {
        let m = mixer();
        m.looking.fetch_add(1, Ordering::Relaxed);
        Look(m)
    }

    /// Its newest picture, smaller (RGBA), and whether it's another than `last`.
    pub fn view(&self, last: Option<&Arc<View>>) -> Option<Arc<View>> {
        self.0.view.lock().clone().filter(|v| last.is_none_or(|l| !Arc::ptr_eq(l, v)))
    }

    pub fn told(&self) -> HashMap<u64, Told> {
        self.0.told.lock().clone()
    }

    pub fn cost(&self) -> Cost {
        *self.0.cost.lock()
    }
}

impl Drop for Look {
    fn drop(&mut self) {
        self.0.looking.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color(id: u64, c: [u8; 3], at: [f32; 4]) -> Item {
        Item { id, what: What::Color { color: c }, at, fill: Fill::Stretch, ..Default::default() }
    }

    fn layer(i: Item) -> Layer {
        let What::Color { color: c } = i.what else { panic!() };
        let mut l = Layer::new(i);
        l.make(&RawFrame { width: 2, height: 2, format: PixelFormat::Rgb, data: c.repeat(4) }, 0, (192, 108));
        l
    }

    fn at(px: &[u8], x: usize, y: usize) -> [u8; 3] {
        let o = (y * 192 + x) * 4;
        [px[o + 2], px[o + 1], px[o]]
    }

    #[test]
    fn whats_in_front_is_over_whats_behind_and_round_corners_show_it() {
        let back = layer(color(1, [200, 0, 0], [0.0, 0.0, 1920.0, 1080.0]));
        let mut round = color(2, [0, 0, 200], [800.0, 400.0, 400.0, 400.0]);
        (round.round, round.border, round.border_color) = (1.0, 30.0, [0, 200, 0]);
        let mut faint = color(3, [255, 255, 255], [0.0, 0.0, 200.0, 200.0]);
        faint.opacity = 0.5;
        // (Over an older one, which nothing's left of.)
        let mut px = vec![77; 192 * 108 * 4];
        together(&[back, layer(round), layer(faint)], (192, 108), &mut px);
        assert_eq!(at(&px, 150, 100), [200, 0, 0]);
        assert_eq!(at(&px, 100, 60), [0, 0, 200]);
        assert_eq!(at(&px, 81, 41), [200, 0, 0], "outside the circle");
        assert_eq!(at(&px, 81, 60), [0, 200, 0], "its border");
        let [r, g, _] = at(&px, 5, 5);
        assert!((226..=229).contains(&r) && (126..=129).contains(&g), "{r} {g}");
        assert!(px.chunks_exact(4).all(|p| p[3] == 255));
    }

    #[test]
    fn a_thing_goes_where_its_put() {
        let mut i = color(1, [0; 3], [0.0, 0.0, 960.0, 1080.0]);
        i.fill = Fill::Whole;
        // A wide picture in a tall place: across all of it, in the middle.
        let p = put(&i, (1920, 1080), (1920, 1080)).unwrap();
        assert_eq!((p.to, p.from), ([0, 270, 960, 540], [0.0, 0.0, 1920.0, 1080.0]));
        i.fill = Fill::Cover;
        let p = put(&i, (1920, 1080), (1920, 1080)).unwrap();
        assert_eq!((p.to, p.from), ([0, 0, 960, 1080], [480.0, 0.0, 960.0, 1080.0]));
        // Half off the canvas: only the half that's seen, and the other half when it's mirrored.
        (i.fill, i.at) = (Fill::Stretch, [-960.0, 0.0, 1920.0, 1080.0]);
        assert_eq!(put(&i, (1920, 1080), (1920, 1080)).unwrap().from[0], 960.0);
        i.flip = true;
        assert_eq!(put(&i, (1920, 1080), (1920, 1080)).unwrap().from[0], 0.0);
        i.at[0] = 5000.0;
        assert_eq!(put(&i, (1920, 1080), (1920, 1080)), None);
        // Cut, it's another shape, and its place has room beside it.
        let half = Item { crop: [0.25, 0.0, 0.25, 0.0], ..Default::default() };
        assert_eq!(place(&half, (1920, 1080)), [480.0, 0.0, 960.0, 1080.0]);
    }

    #[test]
    fn a_green_screen_goes_and_a_face_stays() {
        let k = Keying::new(Key { color: [0, 200, 40], reach: 0.35 });
        let mut px = [40u8, 200, 0, 255, /* a little darker */ 30, 160, 5, 255, /* skin */ 140, 170, 220, 255];
        k.apply(&mut px);
        assert_eq!((px[3], px[7], px[11]), (0, 0, 255));
        assert_eq!(&px[8..11], &[140, 170, 220]);
    }

    #[test]
    fn scenes_are_kept_and_older_ones_read() {
        let old = r#"{"scenes":[{"id":1,"name":"Main","items":[{"id":2,"what":{"Camera":{"source":"cam:0","name":"Cam"}}}]}],"on":1}"#;
        let s: Scenes = serde_json::from_str(old).unwrap();
        assert_eq!((s.new_id(), s.current().unwrap().items[0].opacity), (3, 1.0));
        let back: Scenes = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(s, back);
    }

    /// The whole way: two test pictures and a colour, shared at 60 a second. (What it costs is printed.)
    #[test]
    fn a_scene_is_shared_like_a_screen() {
        let pattern = |id, at| Item { id, what: What::Screen { source: super::super::capture::TEST_PATTERN_ID.into(), name: "Test".into(), window: false }, at, ..Default::default() };
        let small = Item { round: 1.0, border: 8.0, fill: Fill::Cover, ..pattern(3, [1500.0, 660.0, 360.0, 360.0]) };
        change(Scenes { scenes: vec![Scene { id: 1, name: "a".into(), items: vec![pattern(2, [0.0, 0.0, 1920.0, 1080.0]), small] }, Scene { id: 9, name: "b".into(), items: vec![color(10, [10, 200, 30], [0.0, 0.0, 1920.0, 1080.0])] }], on: 1 });
        let slot = Arc::new(FrameSlot::default());
        let look = Look::new();
        let share = start("scene:1080", 60, slot.clone()).unwrap().unwrap();
        std::thread::sleep(Duration::from_millis(2300));
        let f = slot.take_wait(Duration::from_secs(2)).expect("a picture");
        assert_eq!((f.width, f.height), (1920, 1080));
        assert!(f.data.chunks_exact(4).any(|p| p[0] > 100), "it isn't black");
        println!("scene: {:?}", look.cost());
        assert_eq!(look.view(None).map(|v| (v.0, v.1)), Some((960, 540)));
        assert_eq!(look.told()[&2].size, (1920, 1080));
        // The other scene, in the middle of it.
        change(Scenes { on: 9, ..scenes() });
        std::thread::sleep(Duration::from_millis(900));
        let f = slot.take_wait(Duration::from_secs(1)).expect("the other one");
        assert_eq!(&f.data[..3], &[30, 200, 10]);
        drop(share);
    }
}
