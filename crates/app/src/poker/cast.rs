//! Who's at a poker table and who's dealing there, as everyone sees them (0.16.29; who they are: `pyr_poker::avatars`). Blue, Dec 24, 2026:
//! "make the art work well and look amazing at the table, with awesome effects"; and "I want a way to look at the entire character, make
//! a way to look at a character in from head to toe."
//!
//! At the table ([`person`]) somebody rises out of their seat's ring, breathing: they lean in when it's their turn, go grey when they've
//! folded, burn at the edges when they're all in, and have the light behind them when they win. The dealer stands behind the table
//! ([`standing`]). And two windows ([`Cast`]): everybody there is to be, with where they're from; and one of them whole, from their hat to
//! their shoes, their story beside them.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, ColorImage, Key, Mesh, Modifiers, Order, Painter, Pos2, Rect, Sense, Shape, Stroke, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use image::RgbaImage;
use pyr_engine::Engine;
use pyr_engine::files::{FileState, Kept};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::avatars::{self, Avatar, SETS, WORLD};
use pyr_poker::bots::Level;
use pyr_poker::net::{SeatView, TableId, ToServer};
use pyr_poker::roster::{Own, Roster};

use crate::app::PyrApp;
use super::looks::{self, flames, hash, sm};
use crate::casino::lobby::{fitted, whole};
use crate::casino::{col, look};
use crate::theme;

include!("cast_art.rs");

// ---- Who there is ----

thread_local! {
    static HERE: std::cell::RefCell<Arc<Roster>> = std::cell::RefCell::default();
}

/// What's drawn from here on is this server's casino: who there is in it is its own.
pub(crate) fn comes_to(s: &ServerView) {
    HERE.with(|h| {
        if !Arc::ptr_eq(&h.borrow(), &s.poker.cast) {
            *h.borrow_mut() = s.poker.cast.clone();
        }
    });
}

/// Who there is in the casino that's being drawn: everybody, but whoever's been taken out of its cast in the control room (0.18.1; `pyr_poker::roster`). Whatever shows somebody asks this: who
/// there is to pick, a bot's face, a card's, whose story. (Blue, Dec 30: "when a character is removed, I want no evidence of them in Pyr Casino other than in the CMS".)
pub(crate) fn here() -> Arc<Roster> {
    HERE.with(|h| h.borrow().clone())
}

/// For tests: as if these were out.
#[cfg(test)]
pub(crate) fn as_if_out(out: &[&str]) {
    let cast = pyr_poker::roster::Cast::without(out.iter().copied());
    HERE.with(|h| *h.borrow_mut() = Arc::new(Roster::of(&cast)));
}

/// `n` of them, or as many as there are: where `at` says each is to be looked for, or after that, and nobody twice.
pub(crate) fn some_of(all: &[&'static Avatar], n: usize, at: impl Fn(usize) -> usize) -> Vec<&'static Avatar> {
    let mut out: Vec<&'static Avatar> = Vec::new();
    for i in 0..n.min(all.len()) {
        let from = at(i);
        let who = (0..all.len()).map(|k| all[(from + k) % all.len()]).find(|a| !out.iter().any(|b| b.key == a.key));
        out.extend(who);
    }
    out
}

// ---- Their pictures ----

/// What one's picture is made into.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Cut {
    /// A seat's: rising out of a ring this many pixels across the half of it; and the same in grey beside it.
    Seat(u32),
    /// The same, without the grey one: everybody at once, to choose from.
    Small(u32),
    /// Down to the waist, this many pixels high: somebody standing behind the table.
    Waist(u32),
    /// Further down: whoever deals, whom the table's rail is before.
    Hip(u32),
    /// From hat to shoes, this many pixels high: a list of them, side by side.
    Stands(u32),
    /// All of them.
    Whole,
}

enum Slot {
    Reading,
    /// Made, and since when.
    Read(ColorImage, Instant),
    /// When it was last drawn, and when it came.
    Ready(TextureHandle, Instant, Instant),
    Failed,
}

impl Slot {
    /// Nobody's asked for it in a while. (Got ready for a list that wasn't opened, too: those were kept for good.)
    fn unused(&self, now: Instant) -> bool {
        matches!(self, Slot::Read(_, since) | Slot::Ready(_, since, _) if now.duration_since(*since) > UNUSED_FOR)
    }
}

#[derive(Default)]
struct Shelf {
    slots: HashMap<(&'static str, Cut), Slot>,
    /// Those to be made, the one that's wanted soonest first; and how many threads are at it.
    todo: VecDeque<(&'static str, Cut)>,
    hands: usize,
    swept: Option<Instant>,
    /// Whoever's been added to a casino in its control room, by their keys (nobody else's on any server).
    own: HashMap<String, Theirs>,
}

impl Shelf {
    fn turn_of(&self, key: &str) -> u32 {
        self.own.get(key).map_or(0, |t| t.turn)
    }
}

/// The picture of somebody who was added (0.18.1): a file of the server's, where everybody else's is in Pyr.
#[derive(Default)]
struct Theirs {
    /// Which file it is, and where their face is in it (`Own::at`).
    pic: String,
    face: [f32; 4],
    /// None: it isn't here yet.
    file: Option<Kept>,
    /// Somebody's asked to see them.
    wanted: bool,
    /// The how manyeth this is: what's still being made of the one before isn't put up.
    turn: u32,
    /// When it was heard that it won't come.
    failed: Option<Instant>,
    /// The last that was heard of it: that it can't be had. (Till it's here: it's asked for again meanwhile.)
    lost: bool,
}

/// One that didn't come is asked for again after so long.
const AGAIN: Duration = Duration::from_secs(15);

/// Whoever's been added to this casino: their pictures come from its server once somebody's asked to see them, and anew when they've been given another. (Each frame the casino's drawn.)
pub(crate) fn theirs(engine: &Engine, s: &ServerView) {
    theirs_are(s.poker.cast.added(), |pic| engine.file(&s.key, pic), |pic| engine.file_again(pic));
}

fn theirs_are(added: &[Own], mut file: impl FnMut(&str) -> FileState, mut again: impl FnMut(&str)) {
    if added.is_empty() {
        return;
    }
    let Ok(mut shelf) = shelf().lock() else { return };
    let Shelf { own, slots, .. } = &mut *shelf;
    for who in added {
        let t = own.entry(who.key.clone()).or_default();
        let new = if t.file.is_some() && t.pic == who.pic {
            if t.face == who.at() {
                continue;
            }
            // (The ring's been moved on the same one.)
            t.file.take()
        } else if t.wanted {
            // (The one they had is shown till this one's here.)
            match file(&who.pic) {
                FileState::Ready(file) => Some(file),
                FileState::Failed(_) => {
                    t.lost = true;
                    if t.failed.get_or_insert_with(Instant::now).elapsed() > AGAIN {
                        t.failed = None;
                        again(&who.pic);
                    }
                    None
                }
                FileState::Missing | FileState::Loading => None,
            }
        } else {
            None
        };
        if let Some(file) = new {
            *t = Theirs { pic: who.pic.clone(), face: who.at(), file: Some(file), wanted: true, turn: t.turn + 1, failed: None, lost: false };
            slots.retain(|(k, _), _| *k != who.key);
        }
    }
}

/// For tests: whether anything of somebody's picture is there to be drawn.
#[cfg(all(test, target_os = "linux"))]
pub(super) fn is_drawn(key: &str) -> bool {
    shelf().lock().unwrap().slots.iter().any(|((k, _), slot)| *k == key && matches!(slot, Slot::Ready(..)))
}

/// The picture of somebody who was added, as the server has it, once it's here (it's fetched if it isn't).
pub(super) fn file_of(who: &Own) -> Option<Kept> {
    let mut s = shelf().lock().ok()?;
    let t = s.own.entry(who.key.clone()).or_default();
    t.wanted = true;
    t.file.clone().filter(|_| t.pic == who.pic)
}

/// Whether it can't be had: the server hasn't got it any more, or didn't answer the last time it was asked for it.
pub(super) fn is_lost(who: &Own) -> bool {
    shelf().lock().is_ok_and(|s| s.own.get(&who.key).is_some_and(|t| t.lost && t.file.as_ref().is_none_or(|_| t.pic != who.pic)))
}

/// So many are made at once (each has the whole of somebody open for a moment: 2.5 MB).
const HANDS: usize = 3;
/// One that hasn't been drawn for so long goes: it's read again if it's wanted.
const UNUSED_FOR: Duration = Duration::from_secs(20);
/// How much of a seat's cut is over the ring: a cut's this many rings wide, its foot at the ring's.
pub(super) const WIDE: f32 = 1.22;
/// A seat's picture: so many rings across and down, the ring's middle so many rings over its foot.
const ACROSS: f32 = 3.0;
const DOWN: f32 = 2.9;
pub(super) const FOOT: f32 = 1.05;
/// How far down somebody standing behind the table is seen (a share of them).
const WAIST: f32 = 0.47;
/// And whoever deals: further, so that what ends there is behind the table at both their sides, in the smallest window too.
pub(super) const HIP: f32 = 0.66;
/// How far down each of the five who deal is to be seen over the table's rail: to their collar and tie. (It took as much of one as of another, and three have a
/// big head or high ears: Mr. Wrinkles was a cat's head lying on the rail. Dec 29.)
const COLLARS: [(&str, f32); 5] = [("jade", 0.24), ("mrash", 0.275), ("shuffles", 0.337), ("wrinkles", 0.376), ("lou", 0.354)];

fn shelf() -> &'static Mutex<Shelf> {
    static S: OnceLock<Mutex<Shelf>> = OnceLock::new();
    S.get_or_init(Default::default)
}

fn art(key: &str) -> Option<&'static (&'static str, &'static [u8], [f32; 4])> {
    ART.iter().find(|a| a.0 == key)
}

/// The graphics card was opened again, with nothing on it: they're made again as they're shown.
pub fn forget() {
    if let Ok(mut s) = shelf().lock() {
        s.slots.retain(|_, slot| !matches!(slot, Slot::Ready(..)));
    }
}

/// Lets go of what hasn't been drawn for a while (told now and then while the casino's not on the screen: nobody asks for a picture then).
pub fn rest() {
    if let Ok(mut s) = shelf().lock() {
        let now = Instant::now();
        s.slots.retain(|_, slot| !slot.unused(now));
    }
}

/// One of the pictures as a texture; none while it's still being made (it's drawn again when it's there).
fn tex(ctx: &egui::Context, key: &'static str, cut: Cut) -> Option<TextureHandle> {
    let added = art(key).is_none();
    if added && !Own::is_key(key) {
        return None;
    }
    #[cfg(test)]
    crate::casino::pics::asked::note(format!("cast-{key}"));
    let mut s = shelf().lock().ok()?;
    if added {
        // (Theirs is fetched from here on, if it isn't here: `theirs`.)
        let t = s.own.entry(key.to_string()).or_default();
        t.wanted = true;
        if t.file.is_none() {
            return None;
        }
    }
    let now = Instant::now();
    if s.swept.is_none_or(|t| now.duration_since(t) > Duration::from_secs(5)) {
        s.swept = Some(now);
        s.slots.retain(|_, slot| !slot.unused(now));
    }
    match s.slots.get_mut(&(key, cut)) {
        Some(Slot::Ready(t, used, _)) => {
            *used = now;
            return Some(t.clone());
        }
        Some(Slot::Reading | Slot::Failed) => return None,
        Some(slot @ Slot::Read(..)) => {
            let Slot::Read(img, _) = std::mem::replace(slot, Slot::Failed) else { return None };
            let t = ctx.load_texture(format!("cast-{key}-{cut:?}"), img, TextureOptions::LINEAR);
            *slot = Slot::Ready(t.clone(), now, now);
            return Some(t);
        }
        None => {}
    }
    s.slots.insert((key, cut), Slot::Reading);
    if matches!(cut, Cut::Small(_) | Cut::Stands(_)) { s.todo.push_back((key, cut)) } else { s.todo.push_front((key, cut)) }
    if s.hands < HANDS {
        s.hands += 1;
        let ctx = ctx.clone();
        let started = std::thread::Builder::new().name("pyr-cast".into()).spawn(move || {
            loop {
                let Ok(mut s) = shelf().lock() else { return };
                let Some((key, cut)) = s.todo.pop_front() else {
                    s.hands -= 1;
                    return;
                };
                let turn = s.turn_of(key);
                drop(s);
                let made = make(key, cut);
                // (Somebody who's been given another picture meanwhile: it's being made of that one.)
                if let Ok(mut s) = shelf().lock()
                    && s.turn_of(key) == turn
                {
                    s.slots.insert((key, cut), made.map_or(Slot::Failed, |img| Slot::Read(img, Instant::now())));
                }
                ctx.request_repaint();
            }
        });
        if started.is_err() {
            s.hands -= 1;
        }
    }
    None
}

/// How far one that's just been made has come in (0 to 1): it doesn't jump out of nothing.
fn come_in(ctx: &egui::Context, key: &'static str, cut: Cut) -> f32 {
    let since = shelf().lock().ok().and_then(|s| if let Some(Slot::Ready(_, _, came)) = s.slots.get(&(key, cut)) { Some(came.elapsed().as_secs_f32()) } else { None });
    let k = (since.unwrap_or(1.0) / 0.18).min(1.0);
    if k < 1.0 {
        ctx.request_repaint();
    }
    k
}

fn make(key: &str, cut: Cut) -> Option<ColorImage> {
    let (img, at, waist) = match art(key) {
        Some((_, data, at)) => (image::load_from_memory_with_format(data, image::ImageFormat::WebP).inspect_err(|e| tracing::warn!("{key}'s picture couldn't be read: {e}")).ok()?.into_rgba8(), *at, WAIST),
        None => {
            let (file, at) = {
                let s = shelf().lock().ok()?;
                let t = s.own.get(key)?;
                (t.file.clone()?, t.face)
            };
            let img = super::cutout::unpacked(&file.bytes()?).inspect_err(|e| tracing::warn!("the picture of somebody who was added ({key}) couldn't be read: {e}")).ok()?;
            // (As far under their face as everybody else's waist is: theirs may be a portrait, and end there.)
            (img, at, (at[1] + at[2] * 0.83).clamp(WAIST, 1.0))
        }
    };
    Some(match cut {
        Cut::Seat(r) => bust(img, at, r, true),
        Cut::Small(r) => bust(img, at, r, false),
        Cut::Waist(h) => down_to(img, waist, h),
        Cut::Hip(h) => down_to(img, waist.max(HIP), h),
        Cut::Stands(h) => down_to(img, 1.0, h),
        Cut::Whole => ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()),
    })
}

/// A part of the figure from (`x`, `y`), so many of its pixels across and down (over its edges too, clear there), made `ow` by `oh`: its
/// colours times how solid they are.
fn part(img: &RgbaImage, x: f32, y: f32, w: f32, h: f32, ow: u32, oh: u32) -> RgbaImage {
    let (bw, bh) = (w.round().max(1.0) as u32, h.round().max(1.0) as u32);
    let (x, y) = (x.round() as i64, y.round() as i64);
    let cut = RgbaImage::from_fn(bw, bh, |i, j| {
        let (sx, sy) = (x + i as i64, y + j as i64);
        if sx < 0 || sy < 0 || sx >= img.width() as i64 || sy >= img.height() as i64 {
            return image::Rgba([0; 4]);
        }
        let p = img.get_pixel(sx as u32, sy as u32).0;
        let m = |c: u8| (c as u32 * p[3] as u32 / 255) as u8;
        image::Rgba([m(p[0]), m(p[1]), m(p[2]), p[3]])
    });
    image::imageops::resize(&cut, ow, oh, image::imageops::FilterType::CatmullRom)
}

/// Somebody's head and shoulders rising out of a ring `r` pixels across the half: inside it below its middle, and free of it above, as wide
/// as a hat (`up`: how many rings high; at one or less they stay inside it, as a picture with a place behind them does). With `grey`, the same beside it as somebody looks who's out of the hand.
pub(super) fn bust(img: RgbaImage, [cx, cy, side, up]: [f32; 4], r: u32, grey: bool) -> ColorImage {
    let (w, h, rf) = (img.width() as f32, img.height() as f32, r as f32);
    let per = side * h / (2.0 * WIDE * rf);
    let (ow, oh) = ((ACROSS * rf) as u32, (DOWN * rf) as u32);
    let (mx, my) = (ow as f32 / 2.0, oh as f32 - FOOT * rf);
    let (x0, y0) = (cx * w - per * mx, (cy + side / 2.0) * h - per * (my + rf));
    let cut = part(&img, x0, y0, ow as f32 * per, oh as f32 * per, ow, oh);
    drop(img);
    let ring = rf - 1.0;
    let halves = if grey { 2 } else { 1 };
    let mut out = ColorImage::filled([(ow * halves) as usize, oh as usize], Color32::TRANSPARENT);
    for (x, y, p) in cut.enumerate_pixels() {
        let (dx, dy) = (x as f32 + 0.5 - mx, y as f32 + 0.5 - my);
        let inside = (ring - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
        let m = if dy >= 0.0 || up <= 1.0 {
            inside
        } else {
            let wide = ring * (1.0 + 0.30 * (-dy / (0.7 * rf)).clamp(0.0, 1.0));
            let high = ((dy + up * rf) / (0.12 * rf)).clamp(0.0, 1.0);
            inside.max(((wide - dx.abs()) / (0.10 * rf)).clamp(0.0, 1.0)) * high
        };
        // (Made smaller, a colour can come out a little brighter than it's solid: a light edge round them.)
        let k = |c: u8| (c.min(p[3]) as f32 * m).round() as u8;
        let at = y as usize * (ow * halves) as usize + x as usize;
        out.pixels[at] = Color32::from_rgba_premultiplied(k(p[0]), k(p[1]), k(p[2]), k(p[3]));
        if grey {
            let g = 0.30 * p[0] as f32 + 0.59 * p[1] as f32 + 0.11 * p[2] as f32;
            let c = |v: u8, tint: f32| (((v as f32 * 0.18 + g * 0.82) * 0.54 * tint * m).round() as u8).min(k(p[3]));
            out.pixels[at + ow as usize] = Color32::from_rgba_premultiplied(c(p[0], 0.96), c(p[1], 0.98), c(p[2], 1.10), k(p[3]));
        }
    }
    out
}

/// Somebody down to there (a share of them), `h` pixels high.
pub(super) fn down_to(img: RgbaImage, there: f32, h: u32) -> ColorImage {
    let tall = img.height() as f32 * there;
    let ow = (img.width() as f32 * h as f32 / tall).round().max(1.0) as u32;
    let cut = part(&img, 0.0, 0.0, img.width() as f32, tall, ow, h);
    ColorImage::new([ow as usize, h as usize], cut.pixels().map(|p| Color32::from_rgba_premultiplied(p[0].min(p[3]), p[1].min(p[3]), p[2].min(p[3]), p[3])).collect())
}

/// The size a picture's made in, for `px` pixels: in steps, so a window made a little bigger keeps those it has.
pub(super) fn step(px: f32) -> u32 {
    ((px / 16.0).ceil().max(2.0) as u32 * 16).min(192)
}

// ---- Light ----

/// Light added to what's under it.
fn lit(c: [f32; 3], a: f32) -> Color32 {
    let v = |x: f32| (x * a.clamp(0.0, 1.0) * 255.0) as u8;
    Color32::from_rgba_premultiplied(v(c[0]), v(c[1]), v(c[2]), 0)
}

/// A soft round light: `c` in the middle, nothing `r` out.
pub(super) fn glow(p: &Painter, at: Pos2, r: f32, c: [f32; 3], a: f32) {
    const N: u32 = 32;
    let mut m = Mesh::default();
    m.colored_vertex(at, lit(c, a));
    for ring in [0.45f32, 1.0] {
        for i in 0..N {
            let (y, x) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            m.colored_vertex(at + vec2(x, y) * r * ring, if ring < 1.0 { lit(c, a * 0.36) } else { Color32::TRANSPARENT });
        }
    }
    for i in 0..N {
        let j = (i + 1) % N;
        m.add_triangle(0, 1 + i, 1 + j);
        m.add_triangle(1 + i, 1 + N + i, 1 + j);
        m.add_triangle(1 + j, 1 + N + i, 1 + N + j);
    }
    p.add(Shape::mesh(m));
}

const GOLD: [f32; 3] = [1.0, 0.80, 0.36];

// ---- At the table ----

/// How somebody at the table's doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mood {
    /// Out of the hand: folded, away, not dealt in (0 to 1).
    pub out: f32,
    /// It's their turn (0 to 1).
    pub turn: f32,
    /// All in (0 to 1).
    pub all_in: f32,
    /// How long ago they won, while it shows.
    pub won: Option<f32>,
    /// How far they've come to their seat (0 to 1).
    pub came: f32,
    /// Their clock, while it's their turn: how much of it's left (1 to 0), and in what colour.
    pub clock: Option<(f32, Color32)>,
    /// What they burn in, and the light that's on them as they win (0.16.32).
    pub fire: looks::Fire,
    pub light: looks::Light,
}

/// Who's in a seat, if it's anybody but themselves: who they've picked, or who a bot is.
pub fn seated(seat: &SeatView) -> Option<&'static Avatar> {
    match seat.bot {
        Some(_) => Some(here().of_bot(&seat.name)),
        None => here().playable(&seat.avatar),
    }
}

/// How bright the light behind somebody is, `t` seconds after they won; and how high they've hopped (in rings).
pub(super) fn winning(t: f32) -> (f32, f32) {
    let light = sm((t - 1.35) / 0.4) * (1.0 - sm((t - 5.3) / 1.2));
    let hop = |at: f32, high: f32| {
        let k = (t - at) / 0.34;
        if (0.0..1.0).contains(&k) { high * (k * std::f32::consts::PI).sin() } else { 0.0 }
    };
    (light, hop(1.5, 0.13) + hop(1.86, 0.07))
}

/// How far round a clock that's `left` (1 to 0) goes up either side from the foot of a ring, and where it starts there (radians from the
/// foot): it runs down both sides at once and is over just above their name, so whatever's on their head there's always all of it to see.
fn clock(left: f32) -> (f32, f32) {
    const FROM: f32 = 0.80;
    (FROM, FROM + (std::f32::consts::PI - FROM) * left.clamp(0.0, 1.0))
}

/// Somebody in their seat, the ring's middle `at` and `r0` across the half of it (the ring's drawn already): the room behind them, what
/// they're feeling, and them, in front of it all. (Blue, of the first of it: "the circle is showing through her image". No ring, clock
/// or light of their seat's is ever drawn over them.) False: their picture isn't there yet.
pub fn person(p: &Painter, who: &Avatar, at: Pos2, r0: f32, m: &Mood, seed: u32) -> bool {
    let ctx = p.ctx();
    let Some(tex) = tex(ctx, who.key, Cut::Seat(step(r0 * ctx.pixels_per_point()))) else { return false };
    let t = ctx.input(|i| i.time) as f32;
    let s = seed as f32 * 1.7;
    let (light, hop) = m.won.map_or((0.0, 0.0), winning);
    if m.all_in > 0.0 {
        flames(p, at, r0, t, seed, m.all_in * (1.0 - m.out), m.fire);
    }
    if light > 0.0 {
        looks::shone(p, at, r0, t, light, m.light);
    }
    if m.turn > 0.0 {
        let c = m.clock.map_or(theme::GLOW(), |c| c.1);
        // (its groove, and the time there is left in it)
        p.circle_stroke(at, r0 + 0.065 * r0, Stroke::new(0.13 * r0, if m.clock.is_some() { Color32::from_black_alpha(190) } else { c }));
        if let Some((left, _)) = m.clock {
            let (from, to) = clock(left);
            for side in [-1.0f32, 1.0] {
                let n = 40;
                let pts: Vec<Pos2> = (0..=n).map(|i| { let a = from + (to - from) * i as f32 / n as f32; at + vec2(side * a.sin(), a.cos()) * (r0 * 1.065) }).collect();
                p.add(Shape::line(pts, Stroke::new(0.115 * r0, c)));
            }
        }
    }
    room(p, at, r0, m.turn.max(light), m.out);
    let awake = 1.0 - m.out;
    let breath = 0.5 + 0.5 * (t * 1.5 + s).sin();
    let big = 1.0 + 0.055 * m.turn + 0.035 * light;
    let (w, h) = (ACROSS * r0 * big * (1.0 - 0.004 * breath * awake), DOWN * r0 * big * (1.0 + 0.012 * breath * awake));
    let sway = (t * 0.55 + s).sin() * 0.016 * r0 * awake;
    // (Coming, they come up from behind their name.)
    let rise = 1.0 + 0.10 * ((m.came * std::f32::consts::PI).sin()) * (1.0 - m.came);
    let down = (1.0 - sm(m.came) * rise) * 1.3 * r0;
    let foot = at.y + r0 + (DOWN - (DOWN - FOOT) - 1.0) * r0 * big + down - hop * r0;
    let r = Rect::from_min_max(pos2(at.x - w / 2.0 + sway, foot - h), pos2(at.x + w / 2.0 + sway, foot));
    let p = if down > 0.5 { &p.with_clip_rect(Rect::from_min_max(Pos2::new(f32::MIN, f32::MIN), pos2(f32::MAX, at.y + r0)).intersect(p.clip_rect())) } else { p };
    let half = |from: f32| Rect::from_min_max(pos2(from, 0.0), pos2(from + 0.5, 1.0));
    if m.out < 1.0 {
        p.image(tex.id(), r, half(0.0), Color32::WHITE);
        if plated(who) {
            // (Oftener while it's their turn, and as they've won.)
            let every = if m.turn > 0.5 || light > 0.0 { 2.4 } else { 6.0 };
            shine(p, tex.id(), |x, y| r.min + vec2(x, y) * r.size(), half(0.0), crate::casino::look::gleam(t as f64, every, seed as f64), 0.5 + 0.30 * (t * 0.7 + s).sin(), &CAUGHT_SEAT, r0 * 0.30, 1.0 - m.out);
        }
    }
    if m.out > 0.0 {
        p.image(tex.id(), r, half(0.5), Color32::WHITE.gamma_multiply(m.out));
    }
    true
}

/// Made of metal: the light goes over them.
fn plated(who: &Avatar) -> bool {
    who.key == "fatso"
}

/// Where the light's caught on his seat's picture, and on the whole of him (shares of them, and how big): the tips of his hair, his brow
/// and cheeks, his shirt, his shoes.
const CAUGHT_SEAT: [(f32, f32, f32); 6] = [(0.417, 0.319, 0.7), (0.478, 0.397, 0.8), (0.408, 0.529, 1.0), (0.506, 0.629, 0.7), (0.664, 0.750, 0.6), (0.492, 0.902, 0.7)];
const CAUGHT_WHOLE: [(f32, f32, f32); 10] = [(0.491, 0.088, 0.8), (0.427, 0.159, 0.7), (0.519, 0.214, 0.8), (0.196, 0.323, 0.7), (0.443, 0.352, 1.0), (0.608, 0.465, 1.0), (0.170, 0.372, 0.7), (0.814, 0.476, 0.6), (0.161, 0.959, 0.8), (0.863, 0.928, 0.7)];

/// The light on somebody made of metal, their picture `uv` of `tex` where `put` has it: that again, only its light, where a band of it goes over them
/// (`swept`, 0 to 1 while it does) and, softer, wherever the light is meanwhile (`at`, as far across them); a glint where it's caught.
#[allow(clippy::too_many_arguments)]
fn shine(p: &Painter, tex: egui::TextureId, put: impl Fn(f32, f32) -> Pos2, uv: Rect, swept: Option<f32>, at: f32, caught: &[(f32, f32, f32)], big: f32, k: f32) {
    const N: u32 = 18;
    let shone = |x: f32, y: f32| {
        // (It leans: the top of them has it first.)
        let along = x + (1.0 - y) * 0.45;
        let band = swept.map_or(0.0, |s| (1.0 - ((along - (s * 1.9 - 0.2)) / 0.17).abs()).max(0.0));
        let soft = (-((x + (0.5 - y) * 0.30 - at) / 0.17).powi(2)).exp();
        (band, soft)
    };
    let mut m = Mesh::with_texture(tex);
    for j in 0..=N {
        for i in 0..=N {
            let (x, y) = (i as f32 / N as f32, j as f32 / N as f32);
            let (band, soft) = shone(x, y);
            let l = (255.0 * k * (0.85 * band + 0.34 * soft).min(1.0)) as u8;
            m.vertices.push(egui::epaint::Vertex { pos: put(x, y), uv: uv.min + vec2(x, y) * uv.size(), color: Color32::from_rgba_premultiplied(l, l, l, 0) });
            if i < N && j < N {
                let a = j * (N + 1) + i;
                m.indices.extend([a, a + 1, a + N + 1, a + 1, a + N + 2, a + N + 1]);
            }
        }
    }
    p.add(Shape::mesh(m));
    for &(x, y, size) in caught {
        let (band, soft) = shone(x, y);
        crate::casino::look::glint(p, put(x, y), big * size, k * (band + 0.35 * (soft - 0.6).max(0.0) * 2.5).min(1.0));
    }
}

/// What's behind somebody in their ring: a dim room, lit from low in front as by the fire, warmer when it's their turn.
fn room(p: &Painter, at: Pos2, r: f32, warm: f32, out: f32) {
    const N: u32 = 40;
    let c = |y: f32| {
        let k = ((y - at.y) / r * 0.5 + 0.5).clamp(0.0, 1.0);
        let (top, low) = ([22.0, 18.0, 26.0], [84.0 + 60.0 * warm, 48.0 + 22.0 * warm, 34.0]);
        let v = |i: usize| (top[i] + (low[i] - top[i]) * k * k) * (1.0 - 0.45 * out);
        Color32::from_rgb(v(0) as u8, v(1) as u8, v(2) as u8)
    };
    p.circle_filled(at, r, c(at.y));
    let mut m = Mesh::default();
    m.colored_vertex(at, c(at.y));
    for i in 0..N {
        let (y, x) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
        let q = at + vec2(x, y) * (r - 0.4);
        m.colored_vertex(q, c(q.y));
        m.add_triangle(0, 1 + i, 1 + (i + 1) % N);
    }
    p.add(Shape::mesh(m));
}

/// Somebody standing behind the table, the edge they're behind at `edge` and `h` of them over it (the table's drawn over what's under it),
/// a little to the side they turn to, `lean` (-1 to 1). Where they are.
pub fn standing(p: &Painter, who: &Avatar, edge: Pos2, h: f32, lean: f32, seed: u32) -> Option<Rect> {
    standing_in(p, who, edge, h, lean, seed, Color32::WHITE)
}

/// The same, in this light (white: all of it).
pub fn standing_in(p: &Painter, who: &Avatar, edge: Pos2, h: f32, lean: f32, seed: u32, light: Color32) -> Option<Rect> {
    let r = figure(p, who, WAIST, edge + vec2(0.0, h * 0.16), h * 1.16, lean, seed, light)?;
    Some(Rect::from_min_max(r.min, pos2(r.right(), edge.y)))
}

/// Whoever deals, behind a table whose rail begins at `rail` there, up to `high` of them over it, at a table drawn `k` as big as its own size. Where they are.
pub fn dealing(p: &Painter, who: &Avatar, rail: Pos2, high: f32, k: f32, lean: f32, seed: u32) -> Option<Rect> {
    let (all, _) = dealt_by(who.key, high, k);
    let r = figure(p, who, HIP, pos2(rail.x, rail.y - high + all * HIP), all * HIP, lean, seed, Color32::WHITE)?;
    Some(Rect::from_min_max(r.min, pos2(r.right(), rail.y)))
}

/// How tall all of them would be, head to foot, for so much of them to be over the rail (`dealing`): as tall as everybody else who stands behind one, or less,
/// for their collar to be in it, and a little under that. And how far down them that is.
pub(super) fn dealt_by(key: &str, high: f32, k: f32) -> (f32, f32) {
    let collar = COLLARS.iter().find(|c| c.0 == key).map_or(0.35, |c| c.1);
    ((301.0 * k).min(high / (collar + 0.035)), collar)
}

/// Somebody down to `there` (their waist or their hip), that at `foot` and `full` high.
#[allow(clippy::too_many_arguments)]
fn figure(p: &Painter, who: &Avatar, there: f32, foot: Pos2, full: f32, lean: f32, seed: u32, light: Color32) -> Option<Rect> {
    let ctx = p.ctx();
    let px = ((full * ctx.pixels_per_point() / 32.0).ceil() as u32 * 32).clamp(64, 512);
    let tex = tex(ctx, who.key, if there == HIP { Cut::Hip(px) } else { Cut::Waist(px) })?;
    let t = ctx.input(|i| i.time) as f32 + seed as f32 * 1.7;
    let breath = 0.5 + 0.5 * (t * 1.35).sin();
    let size = tex.size_vec2();
    let (w, h) = (full * size.x / size.y, full * (1.0 + 0.008 * breath));
    // (They go to the side as one piece, whatever moves them. They used to lean, their feet where they were, and that's a picture pulled out of its shape. Blue,
    // Dec 25: "the character images skew a bit and it looks weird, I want a similar effect I just don't want the characters stretching weird angles".)
    let waist = full * WAIST / there;
    let (middle, foot) = (foot.x, foot + vec2(((t * 0.5).sin() * 0.008 + lean * 0.03) * waist, 0.0));
    // The light they stand in.
    glow(p, pos2(middle, foot.y - full + waist * (1.0 - 0.16 / 1.16 - 0.42)), waist * 0.85, [0.98, 0.62, 0.30], 0.16);
    let mut m = Mesh::with_texture(tex.id());
    let put = |x: f32, y: f32| foot + vec2((x - 0.5) * w, (y - 1.0) * h);
    for (u, v) in [(0.0f32, 0.0f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        m.vertices.push(egui::epaint::Vertex { pos: put(u, v), uv: pos2(u, v), color: light });
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
    if plated(who) && light == Color32::WHITE {
        let caught: Vec<(f32, f32, f32)> = CAUGHT_WHOLE.iter().filter(|c| c.1 < there).map(|c| (c.0, c.1 / there, c.2)).collect();
        shine(p, tex.id(), put, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), crate::casino::look::gleam(t as f64, 6.0, 0.0), 0.5 + 0.34 * (t * 0.6).sin(), &caught, waist * 0.075, 1.0);
    }
    Some(Rect::from_min_max(pos2(foot.x - w / 2.0, foot.y - h), pos2(foot.x + w / 2.0, foot.y)))
}

/// All of somebody, from their hat to their shoes, standing at `foot` in so much room: big enough to be judged beside the others (0.18.1, the control room's list of them). A little more light on them
/// as they're pointed at (`near`, 0 to 1), and hardly any once they've been taken out (`out`). Where they are.
pub fn from_head_to_toe(p: &Painter, who: &'static Avatar, foot: Pos2, room: Vec2, near: f32, out: f32) -> Option<Rect> {
    let ctx = p.ctx();
    glow(p, foot - vec2(0.0, room.y * 0.46), room.y * 0.50, [0.96, 0.60, 0.28], (0.15 + 0.09 * near) * (1.0 - 0.85 * out));
    floor(p, foot, room.x * 0.44);
    let cut = stands(ctx, room.y);
    let tex = tex(ctx, who.key, cut)?;
    let size = tex.size_vec2();
    let high = room.y.min(room.x * size.y / size.x);
    let r = Rect::from_min_max(foot - vec2(high * size.x / size.y / 2.0, high), foot + vec2(high * size.x / size.y / 2.0, 0.0));
    let all = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    let shown = come_in(ctx, who.key, cut);
    let light = crate::casino::mix(Color32::WHITE, Color32::from_gray(78), out);
    p.image(tex.id(), r, all, light.gamma_multiply(shown));
    if plated(who) && out < 0.5 {
        let t = ctx.input(|i| i.time);
        shine(p, tex.id(), |x, y| r.min + vec2(x, y) * r.size(), all, look::gleam(t, 6.0, 0.0), 0.5 + 0.34 * (t as f32 * 0.6).sin(), &CAUGHT_WHOLE, high * 0.036, shown);
    }
    Some(r)
}

/// Which picture that is, `high` of the page's points high.
fn stands(ctx: &egui::Context, high: f32) -> Cut {
    Cut::Stands(((high * ctx.pixels_per_point() / 32.0).ceil() as u32 * 32).clamp(64, 1_088))
}

/// The same got ready, for somebody a little further down than what's in sight.
pub fn stands_soon(ctx: &egui::Context, who: &Avatar, high: f32) {
    let _ = tex(ctx, who.key, stands(ctx, high));
}

/// Somebody that's pointed at: all of them's got ready, to be there when they're clicked.
pub fn whole_soon(ctx: &egui::Context, who: &Avatar) {
    let _ = tex(ctx, who.key, Cut::Whole);
}

/// A small one of somebody, in a ring of their own (`r0` across the half), a little bigger as they're pointed at (`near`, 0 to 1).
pub fn small(p: &Painter, who: &Avatar, at: Pos2, r0: f32, ring: Color32, near: f32) {
    framed(p, who, at, r0, ring, 4.0, near);
}

/// Which of their small pictures goes in a ring `r0` across the half.
fn small_cut(ctx: &egui::Context, r0: f32) -> Cut {
    Cut::Small(step(r0 * 1.06 * ctx.pixels_per_point()))
}

/// Everybody's small picture got ready for the list of them, in every frame somebody may be about to open it. (Blue, of the Skins page: "can you make them there
/// before I get there, so it just looks smooth".)
pub fn everybody_ready(ctx: &egui::Context) {
    let all = here();
    for who in all.everybody() {
        let _ = tex(ctx, who.key, small_cut(ctx, 47.0));
    }
}

/// The same, their ring `wide` across.
pub fn framed(p: &Painter, who: &Avatar, at: Pos2, r0: f32, ring: Color32, wide: f32, near: f32) {
    let ctx = p.ctx();
    let cut = small_cut(ctx, r0);
    let tex = tex(ctx, who.key, cut);
    let shown = if tex.is_some() { come_in(ctx, who.key, cut) } else { 0.0 };
    let r = framed_in(p, tex.as_ref(), at, r0, ring, wide, near, shown);
    if let (Some(tex), Some(r), true) = (tex, r, plated(who)) {
        let t = ctx.input(|i| i.time);
        let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        shine(p, tex.id(), |x, y| r.min + vec2(x, y) * r.size(), whole, crate::casino::look::gleam(t, 5.0, 0.0), 0.5 + 0.30 * (t as f32 * 0.7).sin(), &CAUGHT_SEAT, r0 * 0.30, shown);
    }
}

/// A picture that's cut for a seat (`bust`) in such a ring, or the ring alone till there is one. Where the picture is.
#[allow(clippy::too_many_arguments)]
pub(super) fn framed_in(p: &Painter, tex: Option<&TextureHandle>, at: Pos2, r0: f32, ring: Color32, wide: f32, near: f32, shown: f32) -> Option<Rect> {
    p.circle_filled(at + vec2(0.0, 2.0), r0 + wide, Color32::from_black_alpha(110));
    room(p, at, r0, near, 0.0);
    look::ring(p, at, r0 + 0.75 * wide + near, wide + near, ring);
    let tex = tex?;
    let big = r0 * (1.0 + 0.06 * near);
    let foot = at.y + r0 + (FOOT - 1.0) * big;
    let r = Rect::from_min_max(pos2(at.x - ACROSS * big / 2.0, foot - DOWN * big), pos2(at.x + ACROSS * big / 2.0, foot));
    p.image(tex.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(shown));
    Some(r)
}

/// A bot in a small ring away from the table (a list of who's playing, which one to seat): whoever it is, or its own face for one that's
/// nobody yet ("Any").
pub fn bot_face(p: &Painter, at: Pos2, r: f32, name: &str, level: Level) {
    if !avatars::is_bot(name) {
        super::table::bot_face(p, at, r, name, level);
        return;
    }
    small(p, here().of_bot(name), at, r, if level == Level::Genius { SHARK } else { Color32::from_rgb(0x4a, 0x3d, 0x3a) }, 0.0);
}

/// The ring round a Shark (the best of the bots), as its own face has it.
pub const SHARK: Color32 = Color32::from_rgb(0xa8, 0x7a, 0xff);

// ---- Everybody there is to be, and one of them whole ----

/// The two windows, when they're open.
#[derive(Default)]
pub struct Cast {
    /// Everybody.
    pub all: bool,
    pub one: Option<One>,
    /// Somebody of the casino's own being made in the control room, or made anew: their key, or nobody's (`own::Making`).
    pub making: Option<String>,
    /// Which were asked to be played as, until the server's said so.
    asked: Option<(String, Instant)>,
}

impl Cast {
    /// A table that's come by itself under either window (a tournament starts, or moves me) isn't left waiting behind it: my clock's running there.
    pub fn give_way(&mut self, was: Option<TableId>, is: Option<TableId>) {
        if is.is_some() && is != was {
            self.leave();
        }
    }

    /// None of the windows is up any more. (What's been written of somebody who's being made is kept: `CmsUi::drafts`.)
    pub fn leave(&mut self) {
        (self.one, self.all, self.making) = (None, false, None);
    }
}

/// One of them, being looked at.
pub struct One {
    pub who: &'static Avatar,
    /// Somebody playing as them ("Gonz"), when it's from a seat they were clicked.
    pub played_by: Option<String>,
    /// Looked at in the control room (0.18.1): the next and the one before are out of these, everybody there ever was, and they're taken out or put back from here.
    pub among: Option<Arc<[&'static Avatar]>>,
    since: Instant,
    /// How near, and where to: what's in the middle, from the middle of the whole (in points, at no nearer).
    near: f32,
    off: Vec2,
    to_near: f32,
    to_off: Vec2,
}

impl One {
    pub fn new(who: &'static Avatar, played_by: Option<String>) -> One {
        One { who, played_by, among: None, since: Instant::now(), near: 1.0, off: Vec2::ZERO, to_near: 1.0, to_off: Vec2::ZERO }
    }

    /// As the control room looks at them: the next and the one before are out of `all`, everybody there ever was.
    pub fn out_of(all: Arc<[&'static Avatar]>, who: &'static Avatar) -> One {
        One { among: Some(all), ..One::new(who, None) }
    }

    /// The one after them, or before (`by`: 1 or -1), round and round.
    fn beside(&self, by: i32) -> &'static Avatar {
        let Some(all) = &self.among else { return here().beside(self.who, by) };
        let i = all.iter().position(|a| a.key == self.who.key).map_or(0, |i| i as i32);
        all[(i + by).rem_euclid(all.len() as i32) as usize]
    }

    /// Their story: as it's told in this casino, or, in the control room, as it was written.
    fn story(&self) -> std::borrow::Cow<'static, str> {
        if self.among.is_some() { self.who.story.into() } else { here().story(self.who) }
    }

    /// Nearer or further (`to`), what's under `at` (from the stage's middle) staying under it. (`fig`: their size at no nearer; `view`:
    /// the stage's.)
    fn zoom(&mut self, to: f32, at: Vec2, fig: Vec2, view: Vec2) {
        let to = to.clamp(1.0, NEAREST);
        self.to_off = (self.to_off - at) * (to / self.to_near) + at;
        self.to_near = to;
        self.keep(fig, view);
    }

    /// How far they can be moved either way: till the edge of them's a little inside the stage's.
    fn room(&self, fig: Vec2, view: Vec2) -> Vec2 {
        ((fig * self.to_near - view) * 0.5 + view * vec2(0.10, 0.07)).max(Vec2::ZERO) * ((self.to_near - 1.0) * 5.0).clamp(0.0, 1.0)
    }

    fn keep(&mut self, fig: Vec2, view: Vec2) {
        let room = self.room(fig, view);
        self.to_off = vec2(self.to_off.x.clamp(-room.x, room.x), self.to_off.y.clamp(-room.y, room.y));
    }

    /// How far down them it's looking (0, their hat; 1, their shoes).
    fn down(&self, fig: Vec2, view: Vec2) -> f32 {
        let room = self.room(fig, view).y;
        if room < 1.0 { 0.5 } else { (0.5 - self.to_off.y / (2.0 * room)).clamp(0.0, 1.0) }
    }

    /// To so far down them, from near enough to see it.
    fn look_at(&mut self, down: f32, fig: Vec2, view: Vec2) {
        if self.to_near < 1.6 {
            self.to_near = CLOSE;
            self.to_off.x = 0.0;
        }
        self.to_off.y = (0.5 - down.clamp(0.0, 1.0)) * 2.0 * self.room(fig, view).y;
        self.keep(fig, view);
    }

    /// A frame of it going where it's going.
    fn step(&mut self, dt: f32) -> bool {
        let k = 1.0 - (-dt * 14.0).exp();
        self.near += (self.to_near - self.near) * k;
        self.off += (self.to_off - self.off) * k;
        let still = (self.to_near - self.near).abs() < 0.002 && (self.to_off - self.off).length() < 0.3;
        if still {
            (self.near, self.off) = (self.to_near, self.to_off);
        }
        !still
    }
}

/// How near they can be looked at, and how near a click goes.
const NEAREST: f32 = 3.2;
const CLOSE: f32 = 2.2;

/// A button of the casino's: gold, or its lacquer.
fn button(ui: &mut egui::Ui, r: Rect, id: impl std::hash::Hash, words: &str, gold: bool) -> egui::Response {
    let size = if words.chars().count() == 1 { 24.0 } else if r.height() > 40.0 { 17.5 } else { 15.5 };
    if gold { look::gold_button(ui, r, ("cast", id), words, size) } else { look::dark_button(ui, r, ("cast", id), words, size) }
}

/// The dark of the house behind either window, the fire low in it. Whether what's behind it was clicked.
pub(super) fn house(ui: &mut egui::Ui, r: Rect, a: f32) -> egui::Response {
    let resp = ui.allocate_rect(r, Sense::click_and_drag());
    let p = ui.painter();
    p.rect_filled(r, 0, Color32::from_rgba_unmultiplied(HOUSE[0], HOUSE[1], HOUSE[2], (255.0 * a) as u8));
    glow(p, pos2(r.center().x, r.bottom() + r.height() * 0.10), r.width() * 0.62, [0.62, 0.25, 0.08], 0.55 * a);
    resp
}

/// What it's dark with, away from the fire.
const HOUSE: [u8; 3] = [0x0c, 0x09, 0x0b];

/// Where everybody is on their page: all of it under its title, `w` wide from `left`, and as wide again as the scroll bar.
fn under_the_title(whole: Rect, left: f32, w: f32) -> Rect {
    Rect::from_min_max(pos2(left, whole.top() + 72.0), pos2(left + w + 14.0, whole.bottom()))
}

/// What goes up past the top of `list` fades out there; it was cut straight across. (From the very top of what's seen of it: egui shows a list's things
/// `past` points over its edge, and with the fade beginning at the edge a bright thread was left along the tops of their heads.)
fn fades_out(p: &egui::Painter, list: Rect, past: f32, scrolled: f32) {
    let up = (scrolled / 20.0).clamp(0.0, 1.0);
    if up <= 0.0 {
        return;
    }
    let dark = Color32::from_rgba_unmultiplied(HOUSE[0], HOUSE[1], HOUSE[2], (255.0 * up) as u8);
    // (Beside the scroll bar, not over it.)
    let (left, right) = (list.left() - past, list.right() - 14.0);
    crate::casino::vgrad(p, Rect::from_min_max(pos2(left, list.top() - past), pos2(right, list.top())), dark, dark);
    crate::casino::vgrad(p, Rect::from_min_max(pos2(left, list.top()), pos2(right, list.top() + 20.0)), dark, Color32::TRANSPARENT);
}

/// Why nobody can be played as here yet: the server's on an older Pyr, and on which, if it says (since 0.16.25). `heard`: it's told me of myself.
fn not_yet(server: &str, version: &str, heard: bool) -> String {
    if !heard {
        return "Asking the server…".into();
    }
    let on = if version.is_empty() { "an older Pyr".to_string() } else { format!("Pyr {version}") };
    format!("{server} is still on {on}. Characters came with 0.16.29: this lights up by itself once the server's updated.")
}

impl PyrApp {
    /// Who I play as on this server: `None` when its Pyr is from before there was anyone to be.
    pub(crate) fn plays_as(&self, s: &ServerView) -> Option<Option<&'static Avatar>> {
        let me = s.poker.me.as_ref()?;
        let kept = me.avatar.as_ref()?;
        // (what's just been asked for, while the server's still to say so)
        let key = match &self.poker.cast.asked {
            Some((k, at)) if at.elapsed() < Duration::from_secs(4) => k,
            _ => kept,
        };
        Some(s.poker.cast.playable(key))
    }

    /// From here on I play as them (or, nobody, as myself).
    fn play_as(&mut self, s: &ServerView, who: Option<&Avatar>) {
        let key = who.map_or("", |a| a.key);
        self.poker.cast.asked = Some((key.to_string(), Instant::now()));
        self.engine.poker(&s.key, ToServer::Equip { id: format!("{}{key}", avatars::EQUIP) });
        self.poker.casino.sound_in(0.0, if who.is_some() { Cue::WinSmall } else { Cue::Card }, 0.0, 0.5);
    }

    /// Escape, taken before anything under these windows hears it: one closes at a time.
    pub(crate) fn cast_escape(&mut self, ctx: &egui::Context) {
        let c = &mut self.poker.cast;
        if (c.making.is_some() || c.one.is_some() || c.all) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) && c.making.take().is_none() && c.one.take().is_none() {
            c.all = false;
        }
    }

    /// Either window, over everything on the page.
    pub(crate) fn cast_windows(&mut self, ctx: &egui::Context, s: &ServerView, whole: Rect) {
        if self.poker.cast.making.is_some() {
            self.own_card(ctx, s, whole);
            return;
        }
        // (Taken out of the cast while I was looking at them: that's over.)
        if let Some(one) = self.poker.cast.one.take().filter(|o| o.among.is_some() || !here().is_out(o.who.key)) {
            self.look_at_one(ctx, s, whole, one);
        } else if self.poker.cast.all {
            self.everybody(ctx, s, whole);
        }
    }

    /// Everybody there is to be, by the company they came in, with where that is.
    fn everybody(&mut self, ctx: &egui::Context, s: &ServerView, whole: Rect) {
        let mine = self.plays_as(s);
        egui::Area::new(look::own(ctx, "cast-all")).order(Order::Foreground).fixed_pos(whole.min).constrain(false).show(ctx, |ui| {
            ui.set_clip_rect(whole);
            let a = look::coming(ctx, ui.id().with("in"), 0.18);
            house(ui, whole, a);
            let w = (whole.width() - 60.0).min(1180.0);
            let left = whole.center().x - w / 2.0;
            let p = ui.painter().clone();
            let top = whole.top() + 26.0;
            look::metal(&p, pos2(left, top + 18.0), Align2::LEFT_CENTER, "WHO ARE YOU TONIGHT?", theme::display_font("anton", 36.0), &look::GOLD, 0.7, None);
            let close = Rect::from_center_size(pos2(left + w - 18.0, top + 18.0), vec2(36.0, 36.0));
            if look::cross(ui, close).clicked() {
                self.poker.cast.all = false;
            }
            if let Some(Some(_)) = mine {
                let r = Rect::from_min_size(pos2(close.left() - 182.0, top), vec2(168.0, 36.0));
                if button(ui, r, "myself", "My own picture", false).on_hover_text("Play as yourself again, with your picture from Pyr").clicked() {
                    self.play_as(s, None);
                }
            }
            let list = under_the_title(whole, left, w);
            let mut ui2 = ui.new_child(egui::UiBuilder::new().max_rect(list));
            let out = self.ui.glide.scrolls(egui::ScrollArea::vertical().id_salt("cast-list").auto_shrink([false, false])).show(&mut ui2, |ui| {
                // (The town's story goes up with them: it stayed where it was, over two fifths of a small window. A line of it's easy to read on a wide page, and all of a narrow one.)
                let words = ui.painter().layout(WORLD.join("\n"), theme::font(16.0), col::TEXT, (w - 330.0).max(w.min(640.0)));
                let (r, _) = ui.allocate_exact_size(vec2(w, words.size().y + 22.0), Sense::hover());
                ui.painter().galley(r.min + vec2(0.0, 6.0), words, col::TEXT);
                let cols = ((w + 10.0) / 138.0).floor().clamp(3.0, 8.0) as usize;
                let cw = w / cols as f32;
                for (i, (set, them)) in here().companies().into_iter().enumerate() {
                    // (One more than a row holds sits in it with the rest, a little closer, not on a row of their own.)
                    let (cols, cw) = if them.len() == cols + 1 && w / them.len() as f32 >= 118.0 { (them.len(), w / them.len() as f32) } else { (cols, cw) };
                    ui.add_space(if i == 0 { 4.0 } else { 16.0 });
                    let (r, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
                    let p = ui.painter();
                    let g = p.layout_no_wrap(set.name.to_uppercase(), theme::display_font("bebas", 26.0), col::GOLD2);
                    let x = r.left() + g.size().x + 14.0;
                    p.galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, col::GOLD2);
                    let line = fitted(p, &format!("{}. {}", set.place, set.line), theme::font(15.0), col::MUTED, r.right() - x, 1);
                    p.galley(pos2(x, r.center().y + 1.0 - line.size().y / 2.0), line, col::MUTED);
                    ui.add_space(6.0);
                    for row in them.chunks(cols) {
                        let (r, _) = ui.allocate_exact_size(vec2(w, 172.0), Sense::hover());
                        for (k, who) in row.iter().enumerate() {
                            let cr = Rect::from_min_size(r.min + vec2(k as f32 * cw, 0.0), vec2(cw, 172.0));
                            if !ui.is_rect_visible(cr) {
                                continue;
                            }
                            let resp = ui.interact(cr.shrink(2.0), ui.id().with(("cast", who.key)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                            let near = ctx.animate_bool_with_time(resp.id.with("near"), resp.hovered(), 0.12);
                            let me = matches!(mine, Some(Some(m)) if m.key == who.key);
                            let p = ui.painter();
                            if near > 0.0 {
                                p.rect_filled(cr.shrink(2.0), theme::r(12), Color32::from_white_alpha((12.0 * near) as u8));
                            }
                            small(p, who, cr.center_top() + vec2(0.0, 80.0), 47.0, if me { col::GOLD } else { Color32::from_rgb(0x4a, 0x3d, 0x3a) }, near);
                            if plated(who) {
                                crate::casino::pace::ask(ctx, crate::casino::pace::SIXTY);
                            }
                            let name = fitted(p, who.name, theme::bold_font(14.5), if me { col::GOLD2 } else { col::TEXT }, cw - 4.0, 1);
                            p.galley(pos2(cr.center().x - name.size().x / 2.0, cr.bottom() - 27.0 - name.size().y / 2.0), name, col::TEXT);
                            if me {
                                p.text(pos2(cr.center().x, cr.bottom() - 8.0), Align2::CENTER_CENTER, "You", theme::bold_font(13.5), col::GOLD);
                            }
                            // (Pointed at: all of them's got ready, to be there when they're clicked.)
                            if near > 0.6 {
                                let _ = tex(ctx, who.key, Cut::Whole);
                            }
                            if resp.on_hover_text(who.line).clicked() {
                                self.poker.cast.one = Some(One::new(who, None));
                            }
                        }
                    }
                }
                ui.add_space(30.0);
                // (Those further down after the ones that are in sight.)
                everybody_ready(ctx);
                self.ui.glide.here(ui, "cast");
            });
            fades_out(&p, list, ui2.visuals().clip_rect_margin, out.state.offset.y);
        });
    }

    /// One of them, whole: the wheel goes nearer to where the pointer is, dragging moves over them, the rail goes from their hat to their
    /// shoes; their story beside them; and the way to be them.
    fn look_at_one(&mut self, ctx: &egui::Context, s: &ServerView, whole: Rect, mut one: One) {
        let mine = self.plays_as(s);
        let who = one.who;
        let mut close = false;
        let mut go: Option<&'static Avatar> = None;
        egui::Area::new(look::own(ctx, "cast-one")).order(Order::Foreground).fixed_pos(whole.min).constrain(false).show(ctx, |ui| {
            ui.set_clip_rect(whole);
            let since = one.since.elapsed().as_secs_f32();
            house(ui, whole, 1.0);
            // The stage, and the words: beside it, or under it where it's narrow.
            let wide = whole.width() >= 760.0;
            let words = if wide { Rect::from_min_max(pos2(whole.right() - (whole.width() * 0.40).clamp(330.0, 480.0), whole.top()), whole.max) } else { Rect::from_min_max(pos2(whole.left(), whole.top() + whole.height() * 0.56), whole.max) };
            let stage = if wide { Rect::from_min_max(whole.min, pos2(words.left(), whole.bottom())) } else { Rect::from_min_max(whole.min, pos2(whole.right(), words.top())) };
            let rail_w = 58.0;
            let view = Rect::from_min_max(stage.min + vec2(rail_w, 0.0), stage.max - vec2(10.0, 0.0));
            // Them, as big as they can be whole.
            let art = tex(ctx, who.key, Cut::Whole);
            let shape = art.as_ref().map_or(vec2(0.55, 1.0), |t| t.size_vec2() / t.size_vec2().y);
            let high = (view.height() * 0.86).min((view.width() - 90.0).max(80.0) / shape.x);
            let fig = shape * high;
            let c = view.center() + vec2(0.0, view.height() * 0.005);
            let resp = ui.interact(view, ui.id().with("cast-stage"), Sense::click_and_drag());
            let at = resp.hover_pos().map(|q| q - c);
            if let Some(at) = at {
                let turn = ctx.input(|i| i.smooth_scroll_delta.y + (i.zoom_delta() - 1.0) * 400.0);
                if turn != 0.0 {
                    one.zoom(one.to_near * (turn * 0.0032).exp(), at, fig, view.size());
                }
                if resp.double_clicked() {
                    if one.to_near > 1.05 { one.zoom(1.0, at, fig, view.size()) } else { one.zoom(CLOSE, at, fig, view.size()) }
                }
            }
            if resp.dragged() {
                one.to_off += resp.drag_delta();
                one.keep(fig, view.size());
                one.off = one.to_off;
            }
            if one.near > 1.02 {
                ctx.set_cursor_icon(if resp.dragged() { egui::CursorIcon::Grabbing } else if resp.hovered() { egui::CursorIcon::Grab } else { egui::CursorIcon::Default });
            }
            let moving = one.step(ctx.input(|i| i.stable_dt).min(0.05));
            let p = ui.painter().with_clip_rect(view);
            // The floor they stand on, in its light; their shadow.
            let t = ctx.input(|i| i.time) as f32;
            let place = |q: Pos2| c + (q - c) * one.near + one.off;
            let foot = place(pos2(c.x, c.y + fig.y / 2.0));
            glow(ui.painter(), c + vec2(0.0, one.off.y * 0.5 - fig.y * 0.04), fig.y * (0.62 + 0.10 * (one.near - 1.0)), [0.96, 0.60, 0.28], 0.20);
            floor(&p, foot, fig.y * 0.34 * one.near);
            // (They come up a little as they're turned to; and breathe.)
            let come = sm(since / 0.28);
            if let Some(art) = &art {
                let breath = 0.5 + 0.5 * (t * 1.3).sin();
                let r = Rect::from_min_max(place(c - fig / 2.0 - vec2(0.0, fig.y * 0.004 * breath)), foot + vec2(fig.x / 2.0 * one.near, 0.0)).translate(vec2(0.0, (1.0 - come) * 26.0));
                let all = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
                // (Close to, they go out softly at the stage's sides: they were cut off there in a straight line.)
                let seen = r.intersect(view);
                if seen.is_positive() {
                    crate::casino::pics::lit_by(&p, art, r, seen, |u, _| {
                        let x = seen.left() + u * seen.width();
                        Color32::WHITE.gamma_multiply(come * sm((x - view.left()) / 56.0) * sm((view.right() - x) / 56.0))
                    });
                }
                if plated(who) {
                    // (The light's where the pointer is, while it's on them.)
                    let to = resp.hover_pos().map_or(0.5 + 0.42 * (t * 0.6).sin(), |q| ((q.x - r.left()) / r.width()).clamp(-0.2, 1.2));
                    let at = ctx.animate_value_with_time(resp.id.with("light"), to, 0.25);
                    shine(&p, art.id(), |x, y| r.min + vec2(x, y) * r.size(), all, crate::casino::look::gleam(t as f64, 5.0, 3.0), at, &CAUGHT_WHOLE, fig.y * 0.040 * one.near, come);
                }
            }
            if moving || since < 0.4 {
                ctx.request_repaint();
            } else {
                crate::casino::pace::ask(ctx, crate::casino::pace::SIXTY);
            }
            // From hat to shoes.
            let rail = Rect::from_min_max(pos2(stage.left() + 34.0, view.top() + view.height() * 0.16), pos2(stage.left() + 38.0, view.bottom() - view.height() * 0.16));
            let grip = ui.interact(rail.expand2(vec2(20.0, 16.0)), ui.id().with("cast-rail"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical);
            if let Some(q) = grip.interact_pointer_pos().filter(|_| grip.dragged() || grip.clicked() || grip.is_pointer_button_down_on()) {
                one.look_at((q.y - rail.top()) / rail.height(), fig, view.size());
            }
            let p = ui.painter().clone();
            let here = ctx.animate_bool_with_time(grip.id.with("near"), grip.hovered() || grip.dragged(), 0.12);
            p.rect_filled(rail, theme::r(2), Color32::from_white_alpha(40));
            let seen = one.down(fig, view.size());
            let knob = pos2(rail.center().x, rail.top() + rail.height() * seen);
            glow(&p, knob, 26.0, GOLD, 0.18 + 0.14 * here);
            p.circle_filled(knob, 8.0 + here, col::GOLD);
            p.circle_stroke(knob, 8.0 + here, Stroke::new(2.0f32, Color32::from_rgb(0x4a, 0x2c, 0x08)));
            for (y, words) in [(rail.top() - 18.0, "Head"), (rail.bottom() + 18.0, "Toes")] {
                p.text(pos2(rail.center().x, y), Align2::CENTER_CENTER, words, theme::bold_font(12.0), col::MUTED);
            }
            // The next and the one before.
            let go_by = |ui: &mut egui::Ui, by: i32, x: f32| {
                let r = Rect::from_center_size(pos2(x, view.center().y), vec2(38.0, 64.0));
                button(ui, r, ("by", by), if by < 0 { "‹" } else { "›" }, false).on_hover_text(one.beside(by).name).clicked()
            };
            let (back, on) = (go_by(ui, -1, view.left() + 26.0), go_by(ui, 1, view.right() - 26.0));
            // (Both of them are got ready while this one's looked at: the stage was empty for a moment each time.)
            if art.is_some() {
                for by in [-1, 1] {
                    let _ = tex(ctx, one.beside(by).key, Cut::Whole);
                }
                everybody_ready(ctx);
            }
            let (left, right) = ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::ArrowLeft), i.consume_key(Modifiers::NONE, Key::ArrowRight)));
            if back || left {
                go = Some(one.beside(-1));
            } else if on || right {
                go = Some(one.beside(1));
            }
            // How to look at them, till they've been looked at.
            let hint = 1.0 - sm((since - 5.0) / 1.0);
            if hint > 0.0 && one.to_near <= 1.0 {
                p.text(pos2(view.center().x, view.bottom() - 14.0), Align2::CENTER_CENTER, "Scroll to look closer, drag to move, double-click to see all of them again", theme::font(12.5), col::MUTED.gamma_multiply(hint * come));
            }

            // Who they are.
            let pad = if wide { 34.0 } else { 26.0 };
            let col_r = Rect::from_min_max(words.min + vec2(if wide { 6.0 } else { pad }, if wide { whole.height() * 0.13 } else { 6.0 }), words.max - vec2(pad, 20.0));
            // (The ways to be them, and to the others, are under the words, and always there: in a lower window they were further down than it goes.)
            let ways = if wide { 102.0 } else { 48.0 };
            // (On a server that hasn't got them yet the button's there all the same, and under it what it's waiting for. Blue, Dec 25, on a page with nothing to
            // press: "How do I select a character?")
            let why = (who.set.is_some() && mine.is_none() && one.among.is_none()).then(|| p.layout(not_yet(&s.name, &s.version, s.poker.me.is_some()), theme::font(15.0), col::GOLD2, col_r.width() - 6.0));
            let said = why.as_ref().map_or(0.0, |g| g.size().y + 14.0);
            let read = Rect::from_min_max(col_r.min, pos2(col_r.right(), (col_r.bottom() - ways - said - 14.0).max(col_r.top() + 40.0)));
            let mut ui2 = ui.new_child(egui::UiBuilder::new().max_rect(read));
            let told = egui::ScrollArea::vertical().id_salt(("cast-words", who.key)).auto_shrink([false, false]).show(&mut ui2, |ui| {
                ui.set_width(col_r.width() - 10.0);
                ui.set_opacity(come);
                // (Dragged over, as whoever moves them about does, their words came up selected.)
                ui.style_mut().interaction.selectable_labels = false;
                let set = who.set.map(|i| &SETS[i as usize]);
                let company = set.map_or("The dealers", |s| s.name);
                ui.label(egui::RichText::new(company.to_uppercase()).font(theme::display_font("bebas", 21.0)).color(col::GOLD));
                ui.add_space(2.0);
                // (Their name in gold, as big as the column takes.)
                let mut size = 42.0;
                let room = ui.available_width() - 6.0;
                let wide = ui.painter().layout_no_wrap(who.name.to_uppercase(), theme::display_font("anton", size), col::TEXT).size().x;
                if wide > room {
                    size *= room / wide;
                }
                let (r, name) = ui.allocate_exact_size(vec2(ui.available_width(), size * 1.35), Sense::hover());
                look::metal(ui.painter(), pos2(r.left() + 2.0, r.center().y), Align2::LEFT_CENTER, &who.name.to_uppercase(), theme::display_font("anton", size), &look::GOLD, 0.6, look::gleam(t as f64, 7.0, 0.0));
                name.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, who.name));
                ui.add_space(4.0);
                ui.label(egui::RichText::new(who.line).font(theme::font(16.5)).color(col::GOLD2));
                if let Some(by) = &one.played_by {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(format!("At the table tonight: {by}")).font(theme::font(13.5)).color(col::MUTED));
                }
                ui.add_space(14.0);
                ui.label(egui::RichText::new(one.story()).font(theme::font(16.0)).color(Color32::from_rgb(0xe6, 0xdd, 0xcf)).line_height(Some(25.0)));
                ui.add_space(18.0);
                for (what, words) in [("From", who.from), ("Brought", who.brought), ("Plays", who.plays)] {
                    if words.is_empty() {
                        continue;
                    }
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
                    let p = ui.painter();
                    p.text(r.left_center(), Align2::LEFT_CENTER, what, theme::font(15.0), col::MUTED);
                    p.text(r.left_center() + vec2(78.0, 0.0), Align2::LEFT_CENTER, words, theme::bold_font(15.5), col::TEXT);
                }
                let about = if who.set.is_none() {
                    "One of the five who deal here. Whoever's free takes a new table, so you never know who you'll get."
                } else if let Some(what) = one.among.as_ref().and_then(|_| super::cms::goes_too(who)) {
                    ui.add_space(16.0);
                    ui.label(egui::RichText::new(what).font(theme::font(15.0)).color(super::cms::SLOT));
                    return;
                } else {
                    return;
                };
                ui.add_space(22.0);
                ui.label(egui::RichText::new(about).font(theme::font(14.0)).color(col::MUTED));
            });
            let mut at = pos2(col_r.left(), (read.top() + told.content_size.y + 22.0).min(read.bottom() + 14.0));
            let w = (col_r.width() - 10.0).min(330.0);
            if let Some(why) = why {
                // (Under the button; where the buttons are side by side, over them.)
                let r = Rect::from_min_size(if wide { at } else { at + vec2(0.0, said) }, vec2(w, if wide { 50.0 } else { ways }));
                look::quiet_button(ui.painter(), r, &format!("Play as {}", who.name), 16.5);
                ui.painter().galley(if wide { r.left_bottom() + vec2(0.0, 10.0) } else { at }, why, col::GOLD2);
                at = if wide { r.left_bottom() + vec2(0.0, 10.0 + said) } else { r.right_top() + vec2(12.0, 0.0) };
            }
            if one.among.is_some() {
                let r = Rect::from_min_size(at, vec2(w, if wide { 50.0 } else { ways }));
                let on = self.poker.cms.in_the_cast(s, who.key);
                if button(ui, r, "cast puts", if on { "Take out of the casino" } else { "Put back in the casino" }, !on).clicked() {
                    self.cast_puts(s, who, !on);
                }
                at = if wide { r.left_bottom() + vec2(0.0, 12.0) } else { r.right_top() + vec2(12.0, 0.0) };
            } else if let (Some(_), Some(mine)) = (who.set, mine) {
                let r = Rect::from_min_size(at, vec2(w, if wide { 50.0 } else { ways }));
                if mine.is_some_and(|m| m.key == who.key) {
                    look::quiet_button(ui.painter(), r, "This is you tonight", 16.5);
                } else if button(ui, r, "be", &format!("Play as {}", who.name), true).clicked() {
                    self.play_as(s, Some(who));
                    // (On my way to a seat: back to it, with them in it.)
                    if self.poker.buy_in.is_some() || self.poker.top_up.is_some() {
                        close = true;
                        self.poker.cast.all = false;
                    }
                }
                at = if wide { r.left_bottom() + vec2(0.0, 12.0) } else { r.right_top() + vec2(12.0, 0.0) };
            }
            let mut r = Rect::from_min_size(at, vec2(w.min(col_r.right() - at.x), if wide { 40.0 } else { ways }));
            if one.among.is_some() && s.poker.cast.own(who.key).is_some() {
                // (Somebody who was added here can be written anew, too.)
                let half = (r.width() - 8.0) / 2.0;
                if button(ui, Rect::from_min_size(pos2(r.left() + half + 8.0, r.top()), vec2(half, r.height())), "change", "Change", false).clicked() {
                    (self.poker.cast.making, close) = (Some(who.key.to_string()), true);
                }
                r.max.x = r.left() + half;
            }
            if one.among.is_some() {
                close |= button(ui, r, "back", "Control room", false).clicked();
            } else if self.poker.cast.all {
                close |= button(ui, r, "back", "Everybody", false).clicked();
            } else if button(ui, r, "all", "See everybody", false).clicked() {
                self.poker.cast.all = true;
                close = true;
            }
            let x = Rect::from_center_size(pos2(whole.right() - 36.0, whole.top() + 36.0), vec2(36.0, 36.0));
            if look::cross(ui, x).clicked() {
                close = true;
                self.poker.cast.all = false;
            }
        });
        if let Some(next) = go {
            self.poker.cast.one = Some(One { among: one.among, ..One::new(next, None) });
        } else if !close {
            self.poker.cast.one = Some(one);
        }
    }

    /// Who I'm playing as, in a row with the way to change it: in the lobby, and as I sit down.
    pub(crate) fn who_i_am(&mut self, ui: &mut egui::Ui, s: &ServerView, w: f32) {
        let Some(mine) = self.plays_as(s) else { return };
        let (r, resp) = ui.allocate_exact_size(vec2(w, 92.0), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let near = ui.ctx().animate_bool_with_time(resp.id.with("near"), resp.hovered(), 0.12);
        let p = ui.painter().with_clip_rect(Rect::from_min_max(r.min - vec2(0.0, 24.0), r.max).intersect(ui.clip_rect()));
        look::panel(&p, r, 14.0, col::GOLD, 0.6 * near);
        let x = match mine {
            Some(me) => {
                small(&p, me, pos2(r.left() + 58.0, r.center().y + 6.0), 32.0, col::GOLD, near);
                r.left() + 112.0
            }
            None => {
                // Some of them, looking in: another few each day.
                let day = (pyr_proto::now_ms().max(0) as u64 / 86_400_000) as u32;
                // (As many as leave room to ask who I'll be: "Who will yo…".)
                let n = ((w - 32.0 - 138.0 - 300.0) / 56.0).clamp(2.0, 5.0) as u32;
                let few = some_of(here().everybody(), n as usize, |i| (hash(day * 13 + i as u32 * 5) * 7.99) as usize + (i * 8 + (day as usize % 8) * 8) % 64);
                for (i, who) in few.iter().enumerate() {
                    small(&p, who, pos2(r.left() + 46.0 + i as f32 * 56.0, r.center().y + 7.0), 25.0, Color32::from_rgb(0x6e, 0x52, 0x3c), near);
                }
                r.left() + 32.0 + 56.0 * few.len() as f32
            }
        };
        let all = here().everybody().len();
        let (head, line) = match mine {
            Some(me) => (vec![format!("Tonight you're {}", me.name), me.name.to_string()], vec![me.line.to_string()]),
            None => (
                vec!["Who will you be at the table?".to_string(), "Who will you be?".to_string()],
                vec![format!("{all} to choose from, each with a story. Click anyone to see them from head to toe."), format!("{all} to choose from, each with a story."), format!("{all} to pick from")],
            ),
        };
        let room = (r.right() - 138.0 - x).max(60.0);
        let (head, line) = (whole(&p, &head, theme::bold_font(17.5), col::TEXT, room, 1), whole(&p, &line, theme::font(15.0), col::MUTED, room, 2));
        let top = r.center().y - (head.size().y + 3.0 + line.size().y) / 2.0;
        p.galley(pos2(x, top + head.size().y + 3.0), line, col::MUTED);
        p.galley(pos2(x, top), head, col::TEXT);
        let b = Rect::from_center_size(pos2(r.right() - 72.0, r.center().y), vec2(108.0, 40.0));
        let change = button(ui, b, "who", if mine.is_some() { "Change" } else { "Choose" }, mine.is_none());
        if resp.clicked() || change.clicked() {
            self.poker.cast.all = true;
        }
    }
}

/// The floor under somebody, and their shadow on it.
pub(super) fn floor(p: &Painter, foot: Pos2, r: f32) {
    for (k, c) in [(1.0, lit([0.70, 0.36, 0.14], 0.30)), (0.62, Color32::from_black_alpha(150))] {
        const N: u32 = 36;
        let mut m = Mesh::default();
        m.colored_vertex(foot, c);
        for i in 0..N {
            let (y, x) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            m.colored_vertex(foot + vec2(x * r * k, y * r * k * 0.17), Color32::TRANSPARENT);
            m.add_triangle(0, 1 + i, 1 + (i + 1) % N);
        }
        p.add(Shape::mesh(m));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (Dec 25) On a server from before there was anyone to be, a character's page says so by name and number, and what it's waiting for.
    #[test]
    fn an_older_server_says_what_its_on() {
        assert_eq!(not_yet("The Tavern", "0.16.28", true), "The Tavern is still on Pyr 0.16.28. Characters came with 0.16.29: this lights up by itself once the server's updated.");
        assert!(not_yet("The Tavern", "", true).starts_with("The Tavern is still on an older Pyr."));
        // (Nothing's said of its Pyr before it's told me of myself.)
        assert_eq!(not_yet("The Tavern", "0.16.29", false), "Asking the server…");
    }

    /// They have nearly all of their page, in a small window too. (The town's story stayed over them, and took two fifths of it.)
    #[test]
    fn they_have_the_page_to_themselves() {
        for page in [vec2(648.0, 576.0), vec2(968.0, 664.0), vec2(1290.0, 976.0), vec2(2248.0, 1368.0)] {
            let whole = Rect::from_min_size(pos2(312.0, 24.0), page);
            let w = (page.x - 60.0).min(1180.0);
            let list = under_the_title(whole, whole.center().x - w / 2.0, w);
            assert!(whole.contains_rect(list) && list.height() > 0.87 * page.y, "{page:?}: {list:?}");
            // (and under the title, which is 36 high from 26 down)
            assert!(list.top() > whole.top() + 26.0 + 36.0, "{page:?}");
        }
    }

    /// What goes up under the title is faded from the very top of what's seen of it. (A bright thread was left there, along the tops of their heads.)
    #[test]
    fn they_fade_out_under_the_title() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let whole = Rect::from_min_size(pos2(312.0, 24.0), vec2(648.0, 576.0));
        let list = under_the_title(whole, 342.0, 588.0);
        let mut shapes = vec![];
        for i in 0..3 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960.0, 600.0))), time: Some(i as f64 / 60.0), max_texture_side: Some(8192), ..Default::default() };
            shapes = ctx
                .run(input, |ctx| {
                    egui::Area::new("page".into()).fixed_pos(whole.min).constrain(false).fade_in(false).show(ctx, |ui| {
                        ui.set_clip_rect(whole);
                        let p = ui.painter().clone();
                        let mut ui2 = ui.new_child(egui::UiBuilder::new().max_rect(list));
                        let out = egui::ScrollArea::vertical().vertical_scroll_offset(400.0).auto_shrink([false, false]).show(&mut ui2, |ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(574.0, 3000.0), Sense::hover());
                            ui.painter().rect_filled(r, 0, Color32::WHITE);
                        });
                        fades_out(&p, list, ui2.visuals().clip_rect_margin, out.state.offset.y);
                    });
                })
                .shapes;
        }
        let seen = shapes.iter().find_map(|c| matches!(&c.shape, egui::Shape::Rect(r) if r.fill == Color32::WHITE).then(|| c.clip_rect.top())).unwrap();
        let dark: Vec<_> = shapes.iter().filter_map(|c| if let egui::Shape::Mesh(m) = &c.shape { Some(m) } else { None }).collect();
        let top = dark.iter().map(|m| m.calc_bounds().top()).fold(f32::MAX, f32::min);
        assert!(seen < list.top() && top <= seen, "{seen} is where they're seen from, {top} where the fade begins (the list's own top is {})", list.top());
        // (all of it there, and none of it a little further down)
        assert!(dark.iter().flat_map(|m| &m.vertices).filter(|v| v.pos.y <= list.top()).all(|v| v.color.a() == 255));
        assert!(dark.iter().flat_map(|m| &m.vertices).filter(|v| v.pos.y > list.top()).all(|v| v.color.a() == 0));
    }

    /// "Who are you tonight?" (and somebody being looked at) gives way to a table that's come by itself; at the table I'm at, or with none, it stays.
    #[test]
    fn a_table_that_comes_by_itself_is_seen() {
        let open = || Cast { all: true, one: Some(One::new(Roster::default().everybody()[0], None)), making: Some(String::new()), asked: None };
        for (was, is, stays) in [(None, None, true), (Some(4), Some(4), true), (Some(4), None, true), (None, Some(4), false), (Some(4), Some(7), false)] {
            let mut c = open();
            c.give_way(was, is);
            assert_eq!((c.all, c.one.is_some(), c.making.is_some()), (stays, stays, stays), "{was:?} to {is:?}");
        }
    }

    /// (Dec 30) Somebody who was added has their picture from the server: nothing's fetched till somebody looks, and nothing's drawn till it's here; then they're drawn like everybody else, however little of them is on it. Given another
    /// picture, or a ring that's somewhere else, there's nothing left of what they had, and till the new one's here they have the old.
    #[test]
    fn somebody_added_is_drawn_like_the_rest() {
        const KEY: &str = "ownc0ffee01";
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let dir = std::env::temp_dir().join(format!("pyr-own-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        // One in red, head to toe, and one in blue that's as wide as it's high.
        let picture = |name: &str, c: [u8; 4], w: u32, h: u32| {
            let bytes = super::super::cutout::packed(&RgbaImage::from_fn(w, h, |x, _| image::Rgba(if (20..w - 20).contains(&x) { c } else { [0; 4] })), 1 << 20).unwrap();
            let path = dir.join(name);
            std::fs::write(&path, &bytes).unwrap();
            Kept::on_disk(path, bytes.len(), None)
        };
        let (red, blue) = (picture("red", [220, 20, 20, 255], 400, 1_000), picture("blue", [20, 20, 220, 255], 600, 600));
        let asked = std::cell::RefCell::new(Vec::new());
        let told = |pic: &str, face: [u16; 4]| {
            let who = Own { key: KEY.into(), name: "Juno".into(), pic: pic.into(), face, ..Default::default() };
            let file = |pic: &str| {
                asked.borrow_mut().push(pic.to_string());
                match pic {
                    "aa" => FileState::Ready(red.clone()),
                    "bb" => FileState::Ready(blue.clone()),
                    _ => FileState::Loading,
                }
            };
            theirs_are(std::slice::from_ref(&who), file, |_| {});
        };
        let there = |cut: Cut| {
            let end = Instant::now() + Duration::from_secs(20);
            while tex(&ctx, KEY, cut).is_none() {
                assert!(Instant::now() < end, "{cut:?} never came");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let made = || shelf().lock().unwrap().slots.keys().filter(|(k, _)| *k == KEY).count();
        let middle = |img: ColorImage| img.pixels[img.size[0] * (img.size[1] / 2) + img.size[0] / 2];
        let head_to_toe = [500, 170, 360, 1_600];
        told("aa", head_to_toe);
        assert!(asked.borrow().is_empty(), "nobody's looked at them yet");
        assert!(tex(&ctx, KEY, Cut::Small(64)).is_none() && made() == 0);
        told("aa", head_to_toe);
        for cut in [Cut::Small(64), Cut::Seat(64), Cut::Waist(128), Cut::Stands(256), Cut::Whole] {
            there(cut);
        }
        assert_eq!((made(), asked.borrow().len()), (5, 1));
        let c = middle(make(KEY, Cut::Small(64)).unwrap());
        assert!(c.r() > 180 && c.b() < 60, "{c:?}");
        // The waist's where everybody's is.
        let [w, h] = make(KEY, Cut::Waist(470)).unwrap().size;
        assert!(h == 470 && (w as i32 - 400).abs() <= 8, "{w} by {h}");
        // Another picture that isn't here yet: they have the one they had. Then they have it, and nothing of the other.
        told("cc", head_to_toe);
        assert_eq!(made(), 5);
        told("bb", [500, 480, 1_000, 1_000]);
        assert_eq!((made(), asked.borrow().last().unwrap().as_str()), (0, "bb"));
        there(Cut::Small(64));
        let small = make(KEY, Cut::Small(64)).unwrap();
        // (All of it's inside the ring: there's a place behind them.)
        let [w, h] = small.size;
        let mid = pos2(w as f32 / 2.0, h as f32 - FOOT * 64.0);
        let over = (0..w * h).filter(|i| small.pixels[*i].a() > 0 && (pos2((i % w) as f32 + 0.5, (i / w) as f32 + 0.5) - mid).length() > 65.0).count();
        assert_eq!(over, 0);
        let c = middle(small);
        assert!(c.b() > 180 && c.r() < 60, "{c:?}");
        // A portrait ends where it ends: it's all of it that stands behind a table.
        let [w, h] = make(KEY, Cut::Waist(300)).unwrap().size;
        assert!(h == 300 && (w as i32 - 300).abs() <= 6, "{w} by {h}");
        // The ring's moved: made anew, and nothing's fetched for it.
        let n = asked.borrow().len();
        told("bb", [400, 480, 800, 1_000]);
        assert_eq!((made(), asked.borrow().len()), (0, n));
        // Somebody nobody's told of has none, and a key that's nobody's isn't waited for.
        assert!(tex(&ctx, "own00000000", Cut::Small(64)).is_none() && tex(&ctx, "nobody", Cut::Small(64)).is_none());
        drop(std::fs::remove_dir_all(dir));
    }

    /// Everybody's picture is there, whole, and what a seat and the dealer's place make of it holds a face: something solid at the ring's
    /// middle, nothing outside its foot, nothing cut straight across the top.
    #[test]
    fn everybody_has_their_picture() {
        let all = Roster::default();
        assert_eq!(ART.len(), all.ever().len() + avatars::DEALERS.len());
        let mut heavy = 0;
        for a in all.ever().iter().copied().chain(&avatars::DEALERS) {
            let (_, data, at) = art(a.key).unwrap_or_else(|| panic!("{} has no picture", a.name));
            heavy += data.len();
            let img = image::load_from_memory(data).unwrap().into_rgba8();
            assert!(img.height() == 1100 && img.width() >= 300, "{}: {} by {}", a.name, img.width(), img.height());
            // Head to toe: something at the very top and the very bottom of it.
            for y in [2, img.height() - 3] {
                assert!((0..img.width()).any(|x| img.get_pixel(x, y)[3] > 40), "{} doesn't reach {y}", a.name);
            }
            // (And they stand on the floor, not over it: a trace of a shadow under their shoes had been taken for part of some of them.)
            let solid = |y: u32| (0..img.width()).filter(|x| img.get_pixel(*x, y)[3] > 110).count() >= 3;
            assert!((img.height() - 14..img.height()).any(solid), "{} hangs over the floor", a.name);
            let r = 64u32;
            let b = bust(img.clone(), *at, r, true);
            assert_eq!(b.size, [2 * (ACROSS * r as f32) as usize, (DOWN * r as f32) as usize], "{}", a.name);
            let (w, h) = (b.size[0] / 2, b.size[1]);
            let px = |x: usize, y: usize| b.pixels[y * 2 * w + x];
            let mid = (w / 2, h - (FOOT * r as f32) as usize);
            let near = |x: usize, y: usize| (x.saturating_sub(4)..x + 4).flat_map(|i| (y.saturating_sub(4)..y + 4).map(move |j| (i, j))).filter(|(i, j)| px(*i, *j).a() > 200).count();
            assert!(near(mid.0, mid.1) > 40, "{} isn't in the middle of the ring", a.name);
            for x in 0..w {
                for y in 0..h {
                    let (dx, dy) = (x as f32 + 0.5 - w as f32 / 2.0, y as f32 + 0.5 - (h as f32 - FOOT * r as f32));
                    let c = px(x, y);
                    assert!(c.r() <= c.a() && c.g() <= c.a() && c.b() <= c.a() || c.a() == 0, "{}: a colour brighter than it's solid", a.name);
                    if dy > 0.0 && dx.hypot(dy) > r as f32 + 0.5 {
                        assert_eq!(c.a(), 0, "{} is out of the ring at {x}, {y}", a.name);
                    }
                }
            }
            assert!((0..w).all(|x| px(x, 0).a() < 90), "{} is cut off at the top", a.name);
            // The grey one's the same shape, and darker.
            let sum = |from: usize| (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| { let c = b.pixels[y * 2 * w + from + x]; (c.r() as u64 + c.g() as u64 + c.b() as u64, c.a() as u64) }).fold((0, 0), |s, c| (s.0 + c.0, s.1 + c.1));
            let (bright, grey) = (sum(0), sum(w));
            assert!(grey.1 == bright.1 && grey.0 * 10 < bright.0 * 8, "{}: {grey:?} beside {bright:?}", a.name);
            for there in [WAIST, HIP] {
                assert_eq!(down_to(img.clone(), there, 240).size[1], 240);
            }
        }
        // (And how far down whoever deals has their collar is known of each.)
        assert!(avatars::DEALERS.iter().all(|a| COLLARS.iter().any(|c| c.0 == a.key)));
        assert!(heavy < 9_500_000, "they've come to {heavy} bytes");
    }

    /// Looking them over: the wheel goes nearer to what's under the pointer, which stays there; the rail goes from their hat to their
    /// shoes, each at the stage's edge; and it's never off them, nor nearer than there's anything to see.
    #[test]
    fn they_can_be_looked_at_from_head_to_toe() {
        let (fig, view) = (vec2(400.0, 760.0), vec2(720.0, 880.0));
        let who = Roster::default().everybody()[0];
        let mut o = One::new(who, None);
        let at = vec2(20.0, -120.0);
        o.zoom(1.5, Vec2::ZERO, fig, view);
        let point = |o: &One| (at - o.to_off) / o.to_near;
        for _ in 0..6 {
            let was = point(&o);
            o.zoom(o.to_near * 1.1, at, fig, view);
            assert!((point(&o) - was).length() < 25.0, "it slid from under the pointer: {was:?} to {:?}", point(&o));
        }
        o.zoom(99.0, at, fig, view);
        assert_eq!(o.to_near, NEAREST);
        // Down the rail: where their hat and their shoes are on the stage.
        let ends = |o: &One| (o.to_off.y - fig.y * o.to_near / 2.0 + view.y / 2.0, o.to_off.y + fig.y * o.to_near / 2.0 - view.y / 2.0);
        for near in [1.0, 1.7, 2.6, NEAREST] {
            let mut o = One::new(who, None);
            o.zoom(near, Vec2::ZERO, fig, view);
            for down in [0.0, 0.3, 0.5, 0.8, 1.0] {
                o.look_at(down, fig, view);
                assert!(o.to_near >= 1.6 && (o.down(fig, view) - down).abs() < 0.01, "{down}: {}", o.down(fig, view));
                let (hat, shoes) = ends(&o);
                match down {
                    0.0 => assert!((0.0..view.y * 0.1).contains(&hat), "their hat's at {hat}"),
                    1.0 => assert!((-view.y * 0.1..0.0).contains(&shoes), "their shoes are at {shoes}"),
                    _ => assert!(hat < view.y * 0.1 && shoes > -view.y * 0.1),
                }
            }
            // Pulled as far as it goes: still on them.
            o.to_off = vec2(1e6, -1e6);
            o.keep(fig, view);
            let mid = -o.to_off / o.to_near;
            assert!(mid.x.abs() <= fig.x / 2.0 && mid.y.abs() <= fig.y / 2.0, "{mid:?}");
        }
        // And back to the whole of them, in the middle.
        o.zoom(1.0, at, fig, view);
        assert_eq!((o.to_near, o.to_off, o.down(fig, view)), (1.0, Vec2::ZERO, 0.5));
        for _ in 0..90 {
            o.step(1.0 / 60.0);
        }
        assert_eq!((o.near, o.off), (1.0, Vec2::ZERO));
    }

    /// Blue, with a line across somebody's forehead: "the circle is showing through her image please fix any art that does this". Drawn as
    /// the table draws them, on their turn with the clock at anything from full to out, winning, all in and all of it at once: once
    /// they're drawn, nothing of their seat's is, and their picture's the last thing down.
    #[test]
    fn no_ring_is_drawn_over_anybody() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx, None);
        let who = Roster::default().playable("oracle").unwrap();
        let (at, r0) = (pos2(200.0, 200.0), 49.0);
        let frame = |m: Mood, t: f64| -> Vec<Shape> {
            let mut drawn = false;
            for _ in 0..200 {
                let input = egui::RawInput { time: Some(t), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0))), ..Default::default() };
                let mut out = ctx.run(input, |ctx| drawn = person(&ctx.layer_painter(egui::LayerId::background()), who, at, r0, &m, 3));
                if drawn {
                    return std::mem::take(&mut out.shapes).into_iter().map(|c| c.shape).collect();
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("their picture never came");
        };
        let picture = |s: &Shape| matches!(s, Shape::Rect(r) if r.brush.as_ref().is_some_and(|b| b.fill_texture_id != egui::TextureId::default())) || matches!(s, Shape::Mesh(m) if m.texture_id != egui::TextureId::default());
        let red = Color32::from_rgb(0xef, 0x4b, 0x4b);
        for left in [None, Some(1.0), Some(0.5), Some(0.12), Some(0.0)] {
            for (won, all_in) in [(None, 0.0), (Some(2.5), 0.0), (None, 1.0), (Some(2.5), 1.0)] {
                let shapes = frame(Mood { turn: 1.0, came: 1.0, clock: left.map(|l| (l, red)), won, all_in, ..Default::default() }, 12.0);
                let last = shapes.iter().rposition(picture).expect("they aren't there");
                let after: Vec<&Shape> = shapes[last + 1..].iter().filter(|s| !matches!(s, Shape::Noop)).collect();
                assert!(after.is_empty(), "{} things over them: {after:?}", after.len());
                assert_eq!(shapes.iter().filter(|s| picture(s)).count(), 1);
            }
        }
        // The clock runs down both sides at once, and there's some of it to see (not behind their head, which is within 0.6 of straight up,
        // nor behind their name, within 0.75 of straight down) till it's over.
        let seen = |left: f32| { let (from, to) = clock(left); (to.min(std::f32::consts::PI - 0.6) - from.max(0.75)).max(0.0) };
        assert_eq!(seen(0.0), 0.0);
        assert!(seen(0.05) > 0.10 && seen(0.2) > 0.4);
        assert!((0..100).all(|i| seen(i as f32 / 100.0) <= seen((i + 1) as f32 / 100.0)));
    }

    /// The next and the one before go round and round: out of whoever's here; and in the control room out of everybody there ever was, whoever's out too, whose stories are as they were written there.
    #[test]
    fn the_next_one_goes_round() {
        let ever: Arc<[&'static Avatar]> = Roster::default().ever().into();
        let mut s = ServerView::new("k".into(), "S".into(), String::new());
        s.poker.cast = Arc::new(Roster::of(&pyr_poker::roster::Cast::without(["fox", "genie"])));
        comes_to(&s);
        for (among, n) in [(None, 63), (Some(ever), 65)] {
            let first = here().everybody()[0];
            let mut o = One { among: among.clone(), ..One::new(first, None) };
            let mut seen = Vec::new();
            for _ in 0..n {
                assert!(!seen.contains(&o.who.key), "{} twice", o.who.name);
                seen.push(o.who.key);
                let (is, next) = (o.who, o.beside(1));
                o = One { among: among.clone(), ..One::new(next, None) };
                assert_eq!(o.beside(-1).key, is.key);
            }
            assert_eq!((o.who.key, seen.len()), (first.key, n));
            assert_eq!(["fox", "genie"].map(|k| seen.contains(&k)), [among.is_some(); 2]);
            let fish = One { among: among.clone(), ..One::new(here().playable("fish").unwrap(), None) };
            assert_eq!(fish.story().contains("genie"), among.is_some());
        }
        comes_to(&ServerView::new("k".into(), "S".into(), String::new()));
    }

    /// (Dec 30) Whoever's been taken out of the cast is seen in the control room and nowhere else. Only there is everybody there ever was asked for; anything else that shows somebody asks who's here
    /// (`avatars` hands nobody out by itself, so it wouldn't compile).
    #[test]
    fn only_the_control_room_knows_whoevers_out() {
        fn look(dir: &std::path::Path, found: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let path = e.path();
                if path.is_dir() {
                    look(&path, found);
                } else if path.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let code = text.split("\n#[cfg(test)]\nmod tests").next().unwrap();
                    if code.contains(".ever()") {
                        found.push(path.file_name().unwrap().to_string_lossy().into_owned());
                    }
                }
            }
        }
        let mut found = Vec::new();
        look(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
        assert_eq!(found, ["cms.rs"]);
    }

    /// Winning: nothing till the chips are nearly there, then the light and a hop or two; and it goes.
    #[test]
    fn winning_shows_and_is_over() {
        assert_eq!(winning(0.0), (0.0, 0.0));
        let all: Vec<(f32, f32)> = (0..420).map(|i| winning(i as f32 / 60.0)).collect();
        assert!(all.iter().any(|w| w.0 == 1.0) && all.iter().map(|w| w.1).fold(0.0, f32::max) > 0.1);
        assert!(all.windows(2).all(|w| (w[0].0 - w[1].0).abs() < 0.1 && (w[0].1 - w[1].1).abs() < 0.03));
        assert_eq!(all.last(), Some(&(0.0, 0.0)));
    }
}
