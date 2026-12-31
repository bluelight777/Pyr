//! To the Moon, as it's seen: a base with the Earth half up behind it, a red rocket on a pad of its own, and the first chimp who was ever up there.
//!
//! What it has in common with the other machines is in `kit.rs`, and its reels in `reels.rs`. Its own are the flights: the camera goes up after whatever's lifted off, and the window's out there with it, from
//! planet to planet, till it's landed or lost; how it goes on is asked out there, on the planets themselves. In zero gravity everything lets go of the reels, and what floats in stays, with its price on it.

use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_4, PI};

use egui::epaint::Vertex;
use egui::{Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::moon::{A_MOON, Beat, CELLS, GOLD as GOLDEN, LEGS, LINES, MOON, PLANET, Places, REELS, ROCKET, ROWS, RULES, SPINS, STOPS, SUN, Sky, Thing};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{WHOLE, back, cover, ink, light, mix, out, over, pic, pic4, quad, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, uv};
use crate::kit::{MOMENT, Cue, Cell, Doing, Flies, Flight, Kit, Lay, Look, Place, Scene, climb, fits, hash, sixteenth};
use crate::num::{close, commas, short};
use crate::reels::{LEAP, Pays, Reels, Way, joins};
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "plate" => kept("moon/plate.webp"),
        "letters" => kept("moon/letters.webp"),
        "symbols" => kept("moon/symbols.webp"),
        "sky" => kept("moon/sky.webp"),
        "numbers" => kept("moon/numbers.webp"),
        "titles" => kept("moon/titles.webp"),
        "signs" => kept("moon/signs.webp"),
        "frame" => kept("moon/frame.webp"),
        "tube" => kept("moon/tube.webp"),
        "logo" => kept("moon/logo.webp"),
        "ways" => kept("moon/ways.webp"),
        "back" => kept("moon/back.webp"),
        "back2" => kept("moon/back2.webp"),
        "space" => kept("moon/space.webp"),
        "sun" => kept("moon/sun.webp"),
        "him" => kept("moon/him.webp"),
        _ => return None,
    })
}

/// Its film.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("moon/him.mp4"))
}

include!("../assets/moon/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 206, 96);
const CYAN: Color32 = Color32::from_rgb(92, 226, 255);
const ORANGE: Color32 = Color32::from_rgb(255, 140, 40);
const PINK: Color32 = Color32::from_rgb(255, 110, 190);
const VIOLET: Color32 = Color32::from_rgb(160, 110, 255);
const RED: Color32 = Color32::from_rgb(255, 82, 62);
const NIGHT: Color32 = Color32::from_rgb(10, 12, 34);
const PALE: Color32 = Color32::from_rgb(226, 236, 255);

/// Nothing lies there: it's flown off.
const EMPTY: u8 = 255;

/// In the reels' sheet, after what's on the reels.
const COMET: usize = 12;
const CHUTE: usize = 13;
const FLAG: usize = 14;
/// In the sky's: the pad, the red rocket, and fire for all of them.
const PAD: usize = 9;
const RED_ONE: usize = 10;
const FIRE: usize = 11;
/// Every stop's picture there, and the light round it.
const THERE: [(usize, Color32); STOPS.len()] = [
    (0, Color32::from_rgb(220, 225, 240)),
    (2, Color32::from_rgb(110, 190, 255)),
    (3, Color32::from_rgb(255, 200, 120)),
    (1, Color32::from_rgb(255, 120, 70)),
    (4, Color32::from_rgb(240, 180, 120)),
    (5, Color32::from_rgb(245, 215, 140)),
    (6, Color32::from_rgb(90, 140, 255)),
    (7, Color32::from_rgb(190, 110, 255)),
    (8, Color32::from_rgb(255, 170, 50)),
];
/// What floats, from the first planet on: which stop it is.
const FLOATING: [usize; 8] = [3, 2, 1, 6, 4, 5, 7, 8];
/// The stops' names where there's little room.
const NAMES: [&str; 8] = ["Earth", "Venus", "Mars", "Jupiter", "Saturn", "Neptune", "Nine", "Sun"];

include!("../assets/moon/plate.rs");

/// Where things are in the frame's picture. (Over its beam it's empty: that's where the pad is, the tank, and the map.)
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 1908.0, y: 1558.0 },
    window: Rect { min: Pos2 { x: 141.0, y: 432.0 }, max: Pos2 { x: 1767.0, y: 1420.0 } },
    cols: REELS,
    rows: ROWS,
    sum: Pos2 { x: 954.0, y: 1488.0 },
    meter: Rect { min: Pos2 { x: 645.0, y: 337.0 }, max: Pos2 { x: 1260.0, y: 393.0 } },
    him: Vec2 { x: 720.0, y: 1092.0 },
    top: 165.0,
    ends: 0.87,
    lap: 40.0,
    tall: 0.70,
    left: false,
};
const PAD_AT: (Pos2, f32) = (Pos2 { x: 215.0, y: 232.0 }, 236.0);
const RED_AT: (Pos2, f32) = (Pos2 { x: 215.0, y: 124.0 }, 244.0);
const TUBE: Rect = Rect { min: Pos2 { x: 350.0, y: 51.0 }, max: Pos2 { x: 460.0, y: 308.0 } };
/// (The inside of its glass.)
const GLASS: Rect = Rect { min: Pos2 { x: 368.0, y: 126.0 }, max: Pos2 { x: 443.0, y: 245.0 } };
const MAP: Rect = Rect { min: Pos2 { x: 492.0, y: 84.0 }, max: Pos2 { x: 1572.0, y: 290.0 } };

/// Out there (parts of the window): where the stop we're at is, how far it is from each to the next, how high they are, and how big.
const HERE: f32 = 0.17;
const APART: f32 = 0.33;
const HIGH: f32 = 0.36;
const BIG: f32 = 0.36;
/// Where a planet's middle is once we land there, as far down the window.
const LOW: f32 = 0.68;
/// How far short of the next stop it is as it's settled whether it gets there; and for how long the engine coughs before that. (It always does.)
const SHORT: f32 = 0.12;
const COUGHS: f32 = 0.55;

/// How long a craft shakes in its place before it's off, when it's out of the window, and how long it takes to come in out there.
const LIFTS: f32 = 0.45;
/// The red one's counted down first: three, two, one.
const COUNTS: f32 = 1.35;
const COUNT: [&str; 3] = ["3", "2", "1"];
const GONE: f32 = 1.05;
const COMES: f32 = 0.60;

/// What the chimp does: delighted, seeing it off, and waving.
const CHEER: usize = 0;
const SEES: usize = 1;
const WAVES: usize = 2;

/// The three ways through zero gravity, as they're said.
const WAYS: [(&str, &str); 3] = [("Close to home", "Plenty floats by out here."), ("The outer planets", "Fewer things, worth more."), ("The far edge", "Hardly anything, but it can be huge.")];

/// What runs past in the reels, about as often as it falls.
fn strip(n: u64) -> (u8, u32) {
    const MANY: [u8; 40] = [7, 4, 6, 2, 5, 7, 3, 6, 4, 0, 7, 5, 6, 8, 4, 5, 3, 7, 6, 1, 5, 4, 7, 6, 2, 5, 3, 9, 6, 7, 4, 5, 1, 6, 5, 7, 2, 4, 0, 3];
    (MANY[(n % 40) as usize], 0)
}

/// Something to look at before the first spin.
const FIRST: [u8; CELLS] = [2, 0, 5, 4, ROCKET, 7, 6, 3, 1, ROCKET, 5, 0, 7, 2, 4];

fn each(at: Places) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |i| at & (1 << i) != 0)
}

/// A place in the frame's picture, on the page.
fn on(lay: &Lay, at: Pos2) -> Pos2 {
    lay.frame.min + at.to_vec2() * lay.k
}

fn on_r(lay: &Lay, r: Rect) -> Rect {
    Rect::from_min_max(on(lay, r.min), on(lay, r.max))
}

/// The way a rocket that's turned so far goes (0: up; on from there like the hand of a clock).
fn nose(goes: f32) -> Vec2 {
    vec2(goes.sin(), -goes.cos())
}

/// Turned by so much about nothing.
fn turned(v: Vec2, by: f32) -> Vec2 {
    let (s, c) = by.sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// Words about a place: as big as that, and no wider than there's room for.
#[allow(clippy::too_many_arguments)]
fn says(k: &Kit, p: &Painter, at: Pos2, text: &str, size: f32, room: f32, c: Color32) {
    k.tinted(p, text, Rect::from_center_size(at, vec2(room, size)), size * 0.70, c);
}

/// A flat one of the little pictures: for anything that's one colour.
fn flat() -> Rect {
    Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO)
}

/// A place where there's something to press, or to read: a face that's lighter at its top, with a rim.
pub(crate) fn face(p: &Painter, r: Rect, round: f32, hi: Color32, lo: Color32, rim: Color32, thick: f32) {
    // (Round at its corners, and lit from over it: two colours by its height, its edge a strip that goes out over a dot.)
    const N: usize = 7;
    let round = round.min(r.width() / 2.0).min(r.height() / 2.0);
    let mut edge = Vec::with_capacity(4 * (N + 1));
    for (c, from) in [(pos2(r.right() - round, r.top() + round), -std::f32::consts::FRAC_PI_2), (pos2(r.right() - round, r.bottom() - round), 0.0), (pos2(r.left() + round, r.bottom() - round), std::f32::consts::FRAC_PI_2), (pos2(r.left() + round, r.top() + round), PI)] {
        for i in 0..=N {
            let v = Vec2::angled(from + i as f32 / N as f32 * std::f32::consts::FRAC_PI_2);
            edge.push((c + v * round, v));
        }
    }
    let soft = 1.2 / p.ctx().pixels_per_point();
    let at = |y: f32| mix(hi, lo, smooth(y, r.top(), r.bottom()));
    let mut m = Mesh::default();
    m.vertices.push(Vertex { pos: r.center(), uv: Pos2::ZERO, color: at(r.center().y) });
    let n = edge.len() as u32;
    for (q, v) in &edge {
        m.vertices.push(Vertex { pos: *q, uv: Pos2::ZERO, color: at(q.y) });
        m.vertices.push(Vertex { pos: *q + *v * soft, uv: Pos2::ZERO, color: Color32::TRANSPARENT });
    }
    for i in 0..n {
        let (a, b) = (1 + i * 2, 1 + (i + 1) % n * 2);
        m.indices.extend_from_slice(&[0, a, b, a, a + 1, b, b, a + 1, b + 1]);
    }
    p.add(Shape::mesh(m));
    p.rect_stroke(r, CornerRadius::same(round.min(120.0) as u8), Stroke::new(thick, rim), StrokeKind::Inside);
}

// ---------------------------------------------------------------------- a flight

/// One that's up, or on its way there.
#[derive(Clone, Copy, Debug)]
struct Craft {
    red: bool,
    /// The place on the reels it lifts off from (the red one has its pad; one that was bought is just there).
    from: Option<usize>,
    since: f64,
    /// When it comes in out there.
    comes: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    /// It's there, and goes round.
    Waits,
    /// It's just got there.
    Arrives,
    /// On its way to that one, for so long.
    Flies { to: u8, long: f32 },
    /// It isn't getting there.
    Falls { to: u8 },
    /// Down it goes, for so long.
    Lands { long: f32 },
}

struct Voyage {
    /// Where it was last.
    stop: u8,
    /// What's aboard: from what, to what, since when.
    cargo: (u64, u64, f64),
    does: Does,
    since: f64,
    crafts: Vec<Craft>,
    /// It's over: it's only there till the camera's down again.
    over: bool,
}

/// How the first of them is: where its middle is (parts of the window), how big (parts of its height), which way it goes, and how long its fire is.
#[derive(Clone, Copy, Debug)]
struct Pose {
    at: Vec2,
    big: f32,
    goes: f32,
    fire: f32,
}

impl Voyage {
    fn new(clock: f64) -> Voyage {
        Voyage { stop: 0, cargo: (0, 0, clock), does: Does::Waits, since: clock, crafts: Vec::new(), over: false }
    }

    fn does(&mut self, does: Does, clock: f64) {
        (self.does, self.since) = (does, clock);
    }

    /// That's aboard now.
    fn carries(&mut self, to: u64, clock: f64) {
        self.cargo = (self.cargo.1, to, clock);
    }

    /// And how it's shown.
    fn shows(&self, clock: f64) -> u64 {
        let (a, b, since) = self.cargo;
        let u = out(over((clock - since) as f32, 0.0, 0.45));
        if u >= 1.0 { b } else { a + (b.saturating_sub(a) as f64 * u as f64) as u64 }
    }

    /// Where we are: at a stop, or between two.
    fn camera(&self, clock: f64) -> f32 {
        let t = (clock - self.since) as f32;
        let here = self.stop as f32;
        match self.does {
            Does::Flies { to, long } => here + (to as f32 - SHORT - here) * glides(over(t, 0.10, long)),
            Does::Falls { to } => to as f32 - SHORT,
            Does::Arrives => here - SHORT * (1.0 - out(over(t, 0.0, 0.25))),
            _ => here,
        }
    }

    /// (`down`: how high up the window it stands once it's landed.)
    fn pose(&self, clock: f64, now: f64, down: f32) -> Pose {
        let (t, w) = ((clock - self.since) as f32, now as f32);
        let mut p = Pose { at: vec2(HERE + 0.01, 0.185 + 0.012 * (w * 1.7).sin()), big: 0.34, goes: FRAC_PI_4 + 0.05 * (w * 1.1).sin(), fire: 0.40 };
        match self.does {
            Does::Waits => {}
            Does::Arrives => p.fire += 0.6 * (1.0 - over(t, 0.0, 0.4)),
            Does::Flies { long, .. } => {
                // (It leans back, and it's off; and it's where the next stop will be as that comes by.)
                let (e, lean) = ((over(t, 0.0, long) * PI).sin(), (over(t, 0.0, 0.28) * PI).sin());
                p.at += vec2(0.20 * e - 0.035 * lean, 0.13 * e + 0.02 * lean);
                p.goes += 0.60 * e;
                p.fire += 0.75 * smooth(t, 0.05, 0.28);
                let coughs = over(t, long - COUGHS, long - COUGHS + 0.06);
                if coughs > 0.0 {
                    let q = 0.5 + 0.5 * (t * 34.0).sin() * (t * 19.0).cos();
                    p.fire += (0.20 + 0.75 * smooth(q, 0.25, 0.75) - p.fire) * coughs;
                    p.at += vec2((t * 61.0).sin(), (t * 73.0).cos()) * 0.005 * coughs;
                }
            }
            Does::Falls { .. } => {
                let u = over(t, 0.0, 1.15);
                p.at += vec2(0.09 * u, -0.05 * (over(t, 0.0, 0.40) * PI).sin() + 1.15 * u * u);
                p.goes += 2.8 * u * u * (2.0 - u);
                p.fire *= 1.0 - over(t, 0.0, 0.18);
            }
            Does::Lands { long } => {
                let (a, d) = (smooth(t, 0.0, 0.46 * long), smooth(t, 0.36 * long, 0.80 * long));
                p.at = vec2(p.at.x + (0.5 - p.at.x) * a, (p.at.y - 0.012 * a) * (1.0 - d) + down * d);
                p.goes *= 1.0 - a;
                p.big += (0.30 - p.big) * a;
                p.fire = (0.40 + 0.40 * a) * (1.0 - over(t, 0.80 * long, 0.86 * long));
            }
        }
        p
    }
}

/// Off slowly, and slowly there; the first of it quicker than the last.
fn glides(u: f32) -> f32 {
    1.0 - (1.0 - smooth(u, 0.0, 1.0)).powf(1.6)
}

/// How far from its middle a rocket's foot is, in parts of its picture: a golden one's, and the red one's.
const FOOT: [f32; 2] = [0.40, 0.42];

/// What's asked out there: since when, on how many it can fly by, from where, with what.
#[derive(Clone, Copy)]
struct Asked {
    since: f64,
    legs: u8,
    stop: u8,
    cargo: u64,
}

// ---------------------------------------------------------------------- zero gravity

struct Falling {
    at: usize,
    since: f64,
    /// Whom the light goes over before it's settled, one after another; and how long till it hits.
    hops: Vec<usize>,
    hits: f32,
}

struct Floats {
    sky: Sky,
    /// When each thing comes in, and how far from its place it comes from (in parts of the window).
    came: [f64; CELLS],
    from: [Vec2; CELLS],
    /// Each one's price: from what, to what, since when.
    price: [(u32, u32, f64); CELLS],
    /// Spins that are left, since when that's so; and whether the last of them's been called that.
    left: (u32, f64),
    last: bool,
    /// The light that goes over it all to see what there is: since when, for how long.
    looks: (f64, f32),
    /// Columns and rows that are filled (a bit for each), and those that were just now.
    reels: u8,
    rows: u8,
    lines: (u8, u8, f64),
    full: Option<f64>,
    comet: Option<Falling>,
    over: Option<f64>,
}

impl Floats {
    /// That's what each of them's worth now, from then on.
    fn worth(&mut self, sky: &Sky, at: impl Fn(usize) -> f64) {
        for i in 0..CELLS {
            if sky[i].worth != self.price[i].1 {
                self.price[i] = (self.price[i].1, sky[i].worth, at(i));
            }
        }
        self.sky = *sky;
    }

    fn there(&self) -> Places {
        self.sky.iter().enumerate().fold(0, |m, (i, t)| m | u32::from(t.what != 0) << i)
    }

    fn sum(&self) -> u64 {
        self.sky.iter().map(|t| t.worth as u64).sum()
    }
}

/// One of the symbols that's let go of its reel.
struct Loose {
    sym: u8,
    from: usize,
    since: f64,
}

pub struct Moon {
    reels: Reels,
    /// Lines that pay: which, how far along it, since when, what colour.
    lines: Vec<Pays>,
    /// How much is in the red one's tank, as it's said; how full it looks; what's on its way there; and when some last ran in.
    tank: u32,
    level: f32,
    drops: Vec<f64>,
    poured: f64,
    /// What the machine kept for me, as it was last looked at, and how it's played.
    kept: (u64, u8),
    /// The camera's with whatever flies; and how far up it is.
    up: bool,
    away: f32,
    voyage: Option<Voyage>,
    asked: Option<Asked>,
    /// Where we've landed (a bit for each stop); and since when there's a red one on its pad again.
    flags: u16,
    pad: f64,
    /// Something that's said at the window's foot: since when, and for how long.
    words: Option<(String, String, f64, f32)>,
    /// It's being asked how far out: whether it's close to the Sun.
    hot: Option<bool>,
    /// Whether it's the one close to the Sun, and how much of that's to be seen.
    sun: (bool, f32),
    /// Nothing weighs anything; and how much of that there is to be seen.
    seated: bool,
    deep: f32,
    floats: Option<Floats>,
    loose: Vec<Loose>,
}

impl Moon {
    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        self.tank as u64
    }

    /// The tank's as the machine kept it for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = (k.kept, k.play);
        self.tank = (k.kept as u32).min(RULES.tank);
        self.drops.clear();
    }

    /// Something of that sort is on its way: there are moons enough, or as good as.
    fn near(&self) -> bool {
        let moons = (0..REELS).filter(|c| self.reels.stands(*c) && self.reels.cells[c * ROWS..][..ROWS].iter().any(|x| x.sym == MOON)).count();
        self.hot.is_some() || self.seated || self.deep > 0.0 || moons >= 2
    }

    /// The one that's flying, or a new one.
    fn flight(&mut self, clock: f64) -> &mut Voyage {
        if self.voyage.as_ref().is_none_or(|v| v.over) {
            self.voyage = Some(Voyage::new(clock));
        }
        self.voyage.as_mut().unwrap()
    }

    /// How high up the window the first of them stands, once it's landed at that stop.
    fn stands(stop: u8, red: bool) -> f32 {
        let ground = LOW - if stop == 0 { 0.268 } else { 0.224 };
        ground - FOOT[usize::from(red)] * 0.30 * if red { 1.0 } else { 0.92 }
    }

    // ------------------------------------------------------------------ how it's drawn

    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d) = (lay.area, smooth(self.deep, 0.0, 1.0));
        let (Some(fx), Some(by_day)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let t = now as f32;
        let r = Rect::from_center_size(area.center() - vec2(0.0, area.height() * 0.012 * d), area.size() * (1.03 + 0.05 * d)).translate(hall + vec2((now * 0.10).sin() as f32 * area.width() * 0.006, (now * 0.077).cos() as f32 * area.height() * 0.005));
        let part = cover(vec2(16.0, 9.0), r, (0.5, 0.5));
        // (Where something in the picture is, on the page.)
        let at = |x: f32, y: f32| r.min + r.size() * (vec2(x, y) - part.min.to_vec2()) / part.size();
        let tall = r.height() / part.height();
        if d < 1.0 {
            pic(p, by_day.id(), part, r.center(), r.size(), 0.0, Color32::WHITE);
        }
        if let Some(b) = (d > 0.0).then(|| k.art.here("back2", How::AsItIs)).flatten() {
            pic(p, b.id(), part, r.center(), r.size(), 0.0, ink(Color32::WHITE, d));
        }
        let mut m = Mesh::with_texture(fx.id());
        let mut glow = |day: (f32, f32), night: (f32, f32), big: f32, c: Color32, a: f32| {
            let (x, y) = (day.0 + (night.0 - day.0) * d, day.1 + (night.1 - day.1) * d);
            quad(&mut m, uv(bit::SOFT), at(x, y), Vec2::splat(tall * big), 0.0, light(c, a));
        };
        // The Earth, its light; the lander's window and what's warm round it; the green house; and lamps that blink.
        glow((0.501, 0.579), (0.501, 0.362), 0.86, Color32::from_rgb(70, 140, 255), 0.16 + 0.03 * (t * 0.6).sin() + 0.08 * d);
        let warm = Color32::from_rgb(255, 196, 110);
        glow((0.148, 0.563), (0.148, 0.527), 0.20, warm, 0.34 + 0.04 * (t * 1.9).sin());
        glow((0.165, 0.75), (0.165, 0.75), 0.42, warm, (0.16 + 0.02 * (t * 1.3).sin()) * (1.0 - d));
        glow((0.897, 0.652), (0.895, 0.613), 0.34, Color32::from_rgb(130, 255, 150), 0.20 + 0.05 * (t * 1.1).sin());
        for (i, (day, night)) in [((0.088f32, 0.407f32), (0.070f32, 0.387f32)), ((0.794, 0.54), (0.817, 0.32))].into_iter().enumerate() {
            let on = ((now * 0.62 + i as f64 * 0.41).fract() < 0.16) as u8 as f32;
            glow(day, night, 0.055, RED, 0.25 + 0.75 * on);
            glow(day, night, 0.16, RED, 0.42 * on);
        }
        let hot = smooth(self.sun.1, 0.0, 1.0);
        if hot > 0.0 {
            let w = lay.frame;
            quad(&mut m, uv(bit::SOFT), w.center() + vec2(0.0, w.height() * 0.30), w.size() * vec2(1.55, 1.40), 0.0, light(ORANGE, (0.34 + 0.03 * (t * 0.9).sin()) * hot));
        }
        // Dust: down here it hardly moves, and up there it's off in every direction.
        let air = k.airs.go("dust", now, 1.0 + 1.8 * d as f64);
        for i in 0..(30 + (50.0 * d) as u64) {
            let u = (air * (0.010 + 0.022 * hash(i, 1) as f64) + hash(i, 2) as f64).fract() as f32;
            let x = area.left() + area.width() * (hash(i, 3) + (0.10 * (u - 0.5) * (hash(i, 5) - 0.5) + 0.02 * (t * 0.4 + i as f32).sin()));
            let y = area.top() + area.height() * (hash(i, 4) * (1.0 - 0.9 * d) + d * 0.9 * (1.0 - u) + 0.05 * (1.0 - d));
            let a = (0.4 + 0.6 * (0.5 + 0.5 * (t * 1.6 + i as f32 * 2.1).sin())) * (u * PI).sin() * (0.28 + 0.42 * d);
            quad(&mut m, uv(bit::SPARK), pos2(x, y), Vec2::splat(area.height() * (0.006 + 0.012 * hash(i, 6))), 0.0, light(if i % 3 == 0 { CYAN } else { PALE }, a));
        }
        p.add(Shape::mesh(m));
    }

    /// What there is to be seen in the window: the reels, or what's out there.
    fn window(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let ground = lay.reels.expand2(vec2(10.0, 8.0) * lay.k);
        let clip = p.with_clip_rect(ground.intersect(p.clip_rect()));
        let (away, deep) = (smooth(self.away, 0.0, 1.0), smooth(self.deep, 0.0, 1.0));
        if away < 1.0 && deep < 1.0 {
            // (The camera goes up: they go down.)
            let low = Lay { reels: lay.reels.translate(vec2(0.0, away * ground.height())), ..*lay };
            self.board(k, &clip, &low, now);
        } else {
            clip.rect_filled(ground, 0.0, NIGHT);
        }
        if away > 0.0 {
            let r = ground.translate(vec2(0.0, -(1.0 - away) * ground.height()));
            self.out_there(k, &clip, r, lay, now);
            if away < 1.0 {
                // Where the one goes over into the other.
                let q = Rect::from_center_size(pos2(r.center().x, r.bottom()), vec2(r.width(), 60.0 * lay.k));
                pic4(&clip, fx.id(), flat(), Rect::from_min_max(q.min, q.right_center()), [Color32::TRANSPARENT, Color32::TRANSPARENT, light(CYAN, 0.55), light(CYAN, 0.55)]);
                pic4(&clip, fx.id(), flat(), Rect::from_min_max(q.left_center(), q.max), [light(CYAN, 0.55), light(CYAN, 0.55), Color32::TRANSPARENT, Color32::TRANSPARENT]);
            }
        }
        if deep > 0.0 {
            self.afloat(k, &clip, ground, lay, now, deep);
        }
        self.lets_go(k, &clip, lay, now);
        // (Glass, a little dark at its top.)
        let shade = Rect::from_min_size(ground.min, vec2(ground.width(), ground.height() * 0.06));
        pic4(&clip, fx.id(), flat(), shade, [ink(Color32::BLACK, 0.45), ink(Color32::BLACK, 0.45), Color32::TRANSPARENT, Color32::TRANSPARENT]);
    }

    /// The reels, and what's behind them.
    fn board(&self, k: &Kit, clip: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (r, side, t) = (lay.reels, lay.side(), now as f32);
        let ground = r.expand2(vec2(10.0, 8.0) * lay.k);
        let (hi, lo) = (Color32::from_rgb(40, 50, 104), Color32::from_rgb(16, 19, 52));
        pic4(clip, fx.id(), flat(), ground, [hi, hi, lo, lo]);
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..44u64 {
            let a = 0.16 + 0.34 * (0.5 + 0.5 * (t * (0.7 + 1.3 * hash(i, 21)) + i as f32).sin());
            quad(&mut m, uv(if i % 9 == 0 { bit::GLINT } else { bit::SPARK }), r.min + r.size() * vec2(hash(i, 22), hash(i, 23)), Vec2::splat(side * (0.04 + 0.09 * hash(i, 24))), 0.0, light(PALE, a));
        }
        quad(&mut m, uv(bit::SOFT), pos2(r.center().x, r.bottom()), vec2(r.width() * 1.3, r.height() * 0.8), 0.0, light(CYAN, 0.10));
        clip.add(Shape::mesh(m));
        for c in 0..REELS {
            let col = Rect::from_min_size(pos2(r.left() + c as f32 * lay.cell.x, ground.top()), vec2(lay.cell.x, ground.height()));
            if c % 2 == 1 {
                pic4(clip, fx.id(), flat(), col, [ink(Color32::BLACK, 0.13); 4]);
            }
            if c > 0 {
                let post = Rect::from_center_size(pos2(col.left(), ground.center().y), vec2((3.0 * lay.k).max(1.0), ground.height()));
                pic4(clip, fx.id(), flat(), post, [ink(CYAN, 0.10), ink(CYAN, 0.10), ink(CYAN, 0.26), ink(CYAN, 0.26)]);
            }
        }
        self.tease(k, clip, lay, now);
        k.fx.draw(clip, fx.id(), Layer::Under, now);
        self.reels.draw_joined(
            k,
            clip,
            lay,
            now,
            |s| {
                let mut w = Way { hide: s.sym == EMPTY, ..Way::default() };
                let breath = (t * 2.0 + s.at.x * 0.01).sin();
                match s.sym {
                    ROCKET => {
                        (w.big, w.glow, w.rays) = (0.98, Some((ORANGE, 1.75 + 0.10 * breath)), Some(mix(GOLD, Color32::BLACK, 0.55)));
                        // (It can hardly wait.)
                        if s.cell.is_some() {
                            w.turn = 0.018 * (t * 13.0 + s.at.x).sin() * (0.5 + 0.5 * breath);
                        }
                    }
                    MOON => (w.big, w.glow, w.rays) = (0.97, Some((mix(VIOLET, PALE, 0.35), 1.80 + 0.10 * breath)), Some(mix(VIOLET, Color32::BLACK, 0.45))),
                    _ => {}
                }
                w
            },
            |p, fx| joins(p, fx, lay, &self.lines, k.clock, |l, x| lay.at(x * ROWS + LINES[l][x] as usize)),
        );
        k.fx.draw(clip, fx.id(), Layer::Board, now);
    }

    /// The reel that could bring the third moon: it's dark in there, and the moon's light comes up in it.
    fn tease(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let moons = (0..REELS).filter(|c| self.reels.stands(*c) && self.reels.cells[c * ROWS..][..ROWS].iter().any(|x| x.sym == MOON)).count();
        if moons < 2 || !self.reels.running() {
            return;
        }
        let (Some(col), Some(fx)) = ((0..REELS).find(|c| !self.reels.stands(*c)), k.art.here("fx", How::AsItIs)) else { return };
        let r = Rect::from_min_size(pos2(lay.reels.left() + col as f32 * lay.cell.x, lay.reels.top() - 20.0), vec2(lay.cell.x, lay.reels.height() + 40.0));
        let (t, side) = (now as f32, lay.side());
        let a = 0.80 + 0.20 * (t * 11.0).sin();
        let dark = Color32::from_rgb(18, 8, 44);
        pic4(p, fx.id(), flat(), r, [ink(dark, 0.55), ink(dark, 0.55), ink(dark, 0.75), ink(dark, 0.75)]);
        pic4(p, fx.id(), flat(), r, [light(VIOLET, 0.12 * a), light(VIOLET, 0.12 * a), light(VIOLET, 0.55 * a), light(VIOLET, 0.55 * a)]);
        let mut m = Mesh::with_texture(fx.id());
        for x in [r.left(), r.right()] {
            quad(&mut m, uv(bit::BAND), pos2(x, r.center().y), vec2(r.height(), side * 0.34), std::f32::consts::FRAC_PI_2, light(VIOLET, 0.80 * a));
            quad(&mut m, uv(bit::CORE), pos2(x, r.center().y), vec2(r.height(), side * 0.14), std::f32::consts::FRAC_PI_2, light(mix(VIOLET, Color32::WHITE, 0.5), 0.75 * a));
            let up = (now * 1.7 + if x > r.left() { 0.5 } else { 0.0 }).fract() as f32;
            quad(&mut m, uv(bit::GLINT), pos2(x, r.bottom() - r.height() * up), Vec2::splat(side * 0.62), t, light(Color32::WHITE, 0.8 * (up * PI).sin()));
        }
        for i in 0..26u64 {
            let u = (now * (0.7 + 0.7 * hash(i, 31) as f64) + hash(i, 32) as f64).fract() as f32;
            let at = pos2(r.left() + r.width() * (0.06 + 0.88 * hash(i, 33)), r.bottom() - r.height() * u);
            quad(&mut m, uv(bit::SPARK), at, Vec2::splat(side * (0.06 + 0.12 * hash(i, 34))), 0.0, light(mix(PALE, VIOLET, hash(i, 35)), 0.9 * (u * PI).sin()));
        }
        p.add(Shape::mesh(m));
    }

    /// A picture that runs into itself, as it's seen so far along (in its widths).
    fn space(&self, k: &Kit, p: &Painter, r: Rect, off: f32, a: f32) {
        let Some(t) = k.art.here("space", How::AsItIs) else { return };
        let seen = (r.width() / r.height()) / (2641.0 / 1312.0);
        let (far, tall) = if seen > 1.0 { (1.0, 1.0 / seen) } else { (seen, 1.0) };
        let (from, y) = (off.rem_euclid(1.0), (1.0 - tall) / 2.0);
        let first = (1.0 - from).min(far);
        let cut = r.left() + r.width() * first / far;
        let c = ink(Color32::WHITE, a);
        for (uv, q) in [(Rect::from_min_max(pos2(from, y), pos2(from + first, 1.0 - y)), Rect::from_min_max(r.min, pos2(cut, r.bottom()))), (Rect::from_min_max(pos2(0.0, y), pos2(far - first, 1.0 - y)), Rect::from_min_max(pos2(cut, r.top()), r.max))] {
            if q.width() > 0.01 {
                pic(p, t.id(), uv, q.center(), q.size(), 0.0, c);
            }
        }
    }

    /// Close to the Sun: it comes up over the window's lower edge, and what it throws off goes by.
    fn sunrise(&self, k: &Kit, p: &Painter, r: Rect, now: f64, a: f32) {
        let u = self.sun.1;
        let (Some(fx), Some(s)) = (k.art.here("fx", How::AsItIs), k.art.here("sun", How::AsItIs)) else { return };
        if u <= 0.0 {
            return;
        }
        let (t, full) = (now as f32, a * over(u, 0.0, 0.55));
        let rises = 1.0 - out(over(u, 0.0, 0.80));
        // (Its upper edge is only there once it's come to rest: till then it goes over into the space there was.)
        let q = r.translate(vec2(0.0, rises * 0.24 * r.height()));
        let part = cover(vec2(16.0, 9.0), r, (0.5, 1.0));
        let cut = 0.34;
        let (y, v) = (q.top() + cut * q.height(), part.top() + cut * part.height());
        let (above, below) = (ink(Color32::WHITE, full * over(u, 0.80, 1.0)), ink(Color32::WHITE, full));
        pic4(p, s.id(), Rect::from_min_max(part.min, pos2(part.right(), v)), Rect::from_min_max(q.min, pos2(q.right(), y)), [above, above, below, below]);
        pic(p, s.id(), Rect::from_min_max(pos2(part.left(), v), part.max), pos2(q.center().x, (y + q.bottom()) / 2.0), vec2(q.width(), q.bottom() - y), 0.0, below);
        let at = |x: f32, y: f32| q.min + q.size() * vec2(x, y);
        let mut m = Mesh::with_texture(fx.id());
        // It's never still: its light comes and goes, here and there along its edge.
        quad(&mut m, uv(bit::SOFT), at(0.5, 0.90), q.size() * vec2(1.35, 0.62), 0.0, light(ORANGE, (0.20 + 0.05 * (t * 0.9).sin()) * full));
        for i in 0..7u64 {
            let x = 0.06 + 0.88 * hash(i, 31);
            let far = (x - 0.5) * 2.0;
            let on = (0.5 + 0.5 * (t * (0.5 + 0.5 * hash(i, 32)) + i as f32 * 1.9).sin()).powi(2);
            quad(&mut m, uv(bit::SOFT), at(x, 0.80 + 0.17 * far * far), q.height() * vec2(0.42, 0.20) * (0.8 + 0.4 * on), 0.30 * far, light(mix(ORANGE, GOLD, hash(i, 33)), 0.42 * on * full));
        }
        // Embers, up and away.
        for i in 0..46u64 {
            let near = 0.35 + 0.65 * hash(i, 41);
            let w = (now * (0.05 + 0.10 * near as f64) + hash(i, 42) as f64).fract() as f32;
            let x = hash(i, 43) + 0.05 * (t * (0.5 + hash(i, 44)) + i as f32).sin() * w + 0.10 * (hash(i, 45) - 0.5) * w;
            let big = q.height() * (0.008 + 0.018 * near);
            quad(&mut m, uv(bit::SPARK), at(x, 0.90 - 0.86 * w), Vec2::splat(big), t * 0.4 + i as f32, light(if i % 3 == 0 { GOLD } else { ORANGE }, (w * PI).sin().max(0.0).sqrt() * (0.45 + 0.55 * near) * full));
        }
        p.add(Shape::mesh(m));
    }

    /// A rocket: its middle, how big its picture is, which way it goes, how long its fire is, and how much of it there is.
    #[allow(clippy::too_many_arguments)]
    fn craft(&self, k: &Kit, p: &Painter, red: bool, at: Pos2, size: f32, goes: f32, fire: f32, now: f64) {
        let (Some(fx), Some(sky), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("sky", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (tail, t) = (-nose(goes), now as f32);
        // (The golden one lies in its picture as it does on the reels: half way round to the right.)
        let (turn, nozzle) = if red { (goes, at + tail * (215.0 / 512.0 * size)) } else { (goes - FRAC_PI_4, at + turned(vec2(-91.0, 129.0) / 512.0 * size, goes - FRAC_PI_4)) };
        if fire > 0.02 {
            let long = size * fire * (1.0 + 0.09 * (t * 41.0).sin() + 0.06 * (t * 67.0).sin());
            // Smoke that stays behind, then the light of it, then the fire itself.
            let mut m = Mesh::with_texture(fx.id());
            for i in 0..9u64 {
                let u = (now * 1.9 + i as f64 / 9.0).fract() as f32;
                let side = turned(tail, std::f32::consts::FRAC_PI_2) * (hash(i, 71) - 0.5) * size * (0.10 + 0.34 * u);
                quad(&mut m, uv(bit::SMOKE + (i % 3) as u8), nozzle + tail * size * (0.35 + 1.5 * u) * fire.min(1.0) + side, Vec2::splat(size * (0.22 + 0.55 * u)), i as f32 + t * 0.6, ink(Color32::from_rgb(206, 214, 238), 0.20 * fire.min(1.0) * (1.0 - u) * over(u, 0.0, 0.2)));
            }
            quad(&mut m, uv(bit::SOFT), nozzle + tail * long * 0.20, Vec2::splat(size * (0.75 + 0.55 * fire)), 0.0, light(ORANGE, 0.62 * fire.min(1.0)));
            p.add(Shape::mesh(m));
            pic(p, sky.id(), sixteenth(FIRE), nozzle + tail * long * 0.422, vec2(size * (0.72 + 0.18 * fire.min(1.0)), long), goes, Color32::WHITE);
        }
        pic(p, if red { sky.id() } else { syms.id() }, sixteenth(if red { RED_ONE } else { ROCKET as usize }), at, Vec2::splat(size), turn, Color32::WHITE);
    }

    /// One of the stops: a planet and the light round it. (Where it all begins has the pad on it, as much of it as `pad`.)
    #[allow(clippy::too_many_arguments)]
    fn planet(&self, k: &Kit, p: &Painter, stop: usize, at: Pos2, size: f32, pad: f32, now: f64) {
        let (Some(fx), Some(sky)) = (k.art.here("fx", How::AsItIs), k.art.here("sky", How::AsItIs)) else { return };
        let (cell, c) = THERE[stop];
        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(size * 1.75), 0.0, light(c, 0.50 + 0.05 * (now as f32 * 1.3 + stop as f32).sin()));
        if stop == SUN as usize {
            pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(size * 1.9), now as f32 * 0.15, light(c, 0.55));
        }
        pic(p, sky.id(), sixteenth(cell), at, Vec2::splat(size), 0.0, Color32::WHITE);
        if stop == 0 && pad > 0.0 {
            // (It stands on top of it, a little to this side: the moon goes on behind it.)
            pic(p, fx.id(), uv(bit::SOFT), at - vec2(0.0, size * 0.375), size * vec2(0.62, 0.20), 0.0, ink(Color32::BLACK, 0.55 * pad));
            pic(p, sky.id(), sixteenth(PAD), at - vec2(0.0, size * 0.495), Vec2::splat(size * 0.52), 0.0, ink(Color32::WHITE, pad));
        }
    }

    /// Out there: `r` is the window, as far as the camera's gone up to it. (What falls out of it is gone: it doesn't come down over the reels.)
    fn out_there(&self, k: &Kit, p: &Painter, r: Rect, lay: &Lay, now: f64) {
        let p = &p.with_clip_rect(r.intersect(p.clip_rect()));
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let Some(v) = &self.voyage else {
            self.space(k, p, r, 0.0, 1.0);
            return;
        };
        let (clock, side) = (k.clock, lay.side());
        let cam = v.camera(clock);
        let speed = (v.camera(clock + 0.01) - v.camera(clock - 0.01)) / 0.02;
        let at = |x: f32, y: f32| r.min + r.size() * vec2(x, y);
        let (h, t) = (r.height(), (clock - v.since) as f32);
        self.space(k, p, r, cam * 0.06 + (now * 0.0016) as f32, 1.0);
        // Stars that go by, the near ones faster; drawn out as we do.
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..64u64 {
            let near = 0.25 + 0.75 * hash(i, 51);
            let x = (hash(i, 52) - cam * 0.55 * near - (now * 0.004) as f32 * near).rem_euclid(1.12) - 0.06;
            let long = (speed.abs() * near * r.width() * 0.045).min(r.width() * 0.20);
            let big = h * (0.007 + 0.016 * near);
            quad(&mut m, uv(bit::SPARK), at(x, hash(i, 53)), vec2(big + long, big * (1.0 - 0.35 * over(long, 0.0, 60.0))), 0.0, light(if i % 5 == 0 { CYAN } else { PALE }, 0.35 + 0.55 * near));
        }
        p.add(Shape::mesh(m));
        let lands = match v.does {
            Does::Lands { long } => smooth(t, 0.0, 0.52 * long),
            _ => 0.0,
        };
        for s in 0..STOPS.len() {
            let d = s as f32 - cam;
            if !(-1.2..3.4).contains(&d) {
                continue;
            }
            let near = d.clamp(0.0, 1.0);
            let (mut x, mut y, mut big) = (HERE + APART * d, HIGH - 0.05 * near, BIG + 0.03 * near);
            if s == v.stop as usize {
                (x, y, big) = (x + (0.5 - x) * lands, y + (LOW - y) * lands, big + (0.56 - big) * lands);
            } else {
                x += lands * 0.95 * d.signum();
            }
            if (-0.35..1.35).contains(&x) {
                self.planet(k, p, s, at(x, y), h * big, lands, now);
            }
        }
        // A flag, where we've landed.
        if let Does::Lands { long } = v.does {
            let u = over(t, 0.84 * long, 0.84 * long + 0.25);
            if u > 0.0 && v.stop > 0 {
                let (mid, round, a) = (at(0.5, LOW), 0.415 * 0.56 * h, 0.62f32);
                let big = 0.20 * h * back(u);
                pic(p, syms.id(), sixteenth(FLAG), mid + nose(a) * (round + big * 0.36), Vec2::splat(big), a, Color32::WHITE);
            }
        }
        // Who flies: the red one first, and no more than three to be seen.
        let red = v.crafts.first().is_some_and(|c| c.red);
        let pose = v.pose(clock, now, Self::stands(v.stop, red));
        for (n, c) in v.crafts.iter().take(3).enumerate().rev() {
            let t = (clock - c.comes) as f32;
            if t < 0.0 {
                continue;
            }
            // (They fly side by side, to the right of the first; and go off as it lands.)
            let (off, big) = [(Vec2::ZERO, 1.0), (vec2(0.53, 0.33), 0.68), (vec2(0.74, 0.82), 0.54)][n];
            let size = h * pose.big * big * if c.red { 1.0 } else { 0.92 };
            let falls = matches!(v.does, Does::Falls { .. });
            let off = turned(off, if falls { 0.0 } else { pose.goes - FRAC_PI_4 }) * h * pose.big * (1.0 + 0.06 * (now as f32 * 1.4 + n as f32 * 2.0).sin()) * (1.0 + 5.0 * lands);
            let late = (1.0 - out(over(t, 0.0, COMES))) * r.width() * 0.62;
            let sway = 0.05 * (now as f32 * 1.9 + n as f32).sin() * (n > 0) as u8 as f32 + if falls { (pose.goes - FRAC_PI_4) * 0.35 * n as f32 } else { 0.0 };
            self.craft(k, p, c.red, at(pose.at.x, pose.at.y) + off - nose(pose.goes) * late, size, pose.goes + sway, pose.fire.max(0.9 * (1.0 - over(t, 0.0, 0.9))), now);
        }
        self.offers(k, p, r, lay, now);
        self.aboard(k, p, r, lay);
        // The goldfish comes home whatever happens.
        if matches!(v.does, Does::Falls { .. }) && t > 0.30 {
            let u = over(t, 0.30, 2.6);
            let mid = at(0.34 + 0.035 * (now as f32 * 1.9).sin(), 0.16 + 0.42 * u);
            pic(p, fx.id(), uv(bit::SOFT), mid, Vec2::splat(side * 1.9), 0.0, light(ORANGE, 0.30));
            pic(p, syms.id(), sixteenth(CHUTE), mid, Vec2::splat(h * 0.32 * back(over(t, 0.30, 0.62))), 0.10 * (now as f32 * 1.9).cos(), Color32::WHITE);
        }
        if let Some((text, more, since, long)) = &self.words {
            let t = (clock - since) as f32;
            let a = over(t, 0.0, 0.18) * (1.0 - over(t, long - 0.25, *long));
            let big = 50.0 * lay.k;
            let room = r.width() * 0.90;
            let high = big * if more.is_empty() { 1.9 } else { 2.9 };
            let q = Rect::from_center_size(at(0.5, 0.86), vec2((k.wide(text, big * 0.70) + big * 1.8).min(room), high));
            p.rect_filled(q, CornerRadius::same((big * 0.6) as u8), ink(NIGHT, 0.86 * a));
            p.rect_stroke(q, CornerRadius::same((big * 0.6) as u8), Stroke::new((2.0 * lay.k).max(1.0), ink(CYAN, 0.7 * a)), StrokeKind::Inside);
            says(k, p, q.center() - vec2(0.0, if more.is_empty() { 0.0 } else { big * 0.46 }), text, big, room * 0.94, ink(Color32::WHITE, a));
            if !more.is_empty() {
                says(k, p, q.center() + vec2(0.0, big * 0.66), more, big * 0.78, room * 0.94, ink(PALE, a));
            }
        }
    }

    /// What's aboard; and while it's asked where to, what it'd be at each of the stops, with what there is to press under it.
    fn aboard(&self, k: &Kit, p: &Painter, r: Rect, lay: &Lay) {
        let (Some(v), Some(fx), Some(n)) = (&self.voyage, k.art.here("fx", How::AsItIs), k.art.here("numbers", How::AsItIs)) else { return };
        let (clock, h) = (k.clock, r.height());
        let at = |x: f32, y: f32| r.min + r.size() * vec2(x, y);
        let t = (clock - v.since) as f32;
        let said = k.picked();
        // (The number's under the stop it's at while it's asked, and in the middle of everything while it flies.)
        let asks = self.asked.as_ref().map_or(0.0, |a| smooth((clock - a.since) as f32, 0.0, 0.25)) * said.map_or(1.0, |(_, u)| 1.0 - smooth(u, 0.05, 0.28));
        let (shown, there) = (v.shows(clock), smooth(self.away, 0.70, 1.0));
        if shown > 0 && there > 0.0 {
            let text = commas(k.chips(shown));
            let mid = at(0.5 + (HERE - 0.5) * asks, 0.80 + (0.585 - 0.80) * asks);
            let one = k.glyphs.wide(&text, 1.0).max(0.1);
            let high = (h * (0.17 + (0.105 - 0.17) * asks)).min(r.width() * (0.86 + (0.29 - 0.86) * asks) / one);
            let grows = over((clock - v.cargo.2) as f32, 0.0, 0.40);
            let jump = if v.cargo.1 > v.cargo.0 { 0.45 * (1.0 - back(grows)) } else { 0.0 };
            match v.does {
                Does::Falls { .. } => {
                    // It falls apart.
                    let c = ink(Color32::WHITE, 1.0 - over(t, 0.55, 1.0));
                    k.glyphs.draw(p, &n, &text, mid, high, c, |i| {
                        let (go, up) = ((hash(i as u64, 61) - 0.5) * 2.4, 0.5 + 0.9 * hash(i as u64, 62));
                        (1.0, vec2(go * t, 3.4 * t * t - up * t) * high, 1.0)
                    });
                }
                Does::Lands { long } => {
                    let gone = over(t, 0.80 * long, 0.80 * long + 0.22);
                    if gone < 1.0 {
                        k.number(p, &text, mid, high * (1.0 + 0.35 * gone), 1.0 - gone);
                    }
                }
                _ => {
                    pic(p, fx.id(), uv(bit::SOFT), mid, vec2(one * high * 1.5, high * 2.4), 0.0, ink(NIGHT, 0.55 * there));
                    k.number(p, &text, mid, high * (1.0 + jump), there);
                    says(k, p, mid - vec2(0.0, high * 0.62 + 16.0 * lay.k), "Aboard", 36.0 * lay.k, r.width() * 0.4, ink(PALE, 0.9 * there * (1.0 - asks)));
                }
            }
        }
    }

    /// What there is to press while it's asked: a card under each stop it can go to, and what it'd be there.
    #[allow(clippy::too_many_arguments)]
    fn offers(&self, k: &Kit, p: &Painter, r: Rect, lay: &Lay, now: f64) {
        let (Some(fx), Some(a)) = (k.art.here("fx", How::AsItIs), &self.asked) else { return };
        let (h, said) = (r.height(), k.picked());
        let at = |x: f32, y: f32| r.min + r.size() * vec2(x, y);
        let t = (k.clock - a.since) as f32;
        for i in 0..=a.legs as usize {
            let from = 0.07 * i as f32;
            let up = back(over(t, from, from + 0.30));
            let (mut hot, mut there, mut big) = (k.hot[i], over(t, from, from + 0.12), 1.0);
            if let Some((way, u)) = said {
                if way == i {
                    (hot, big, there) = (1.0, 1.0 - 0.05 * (over(u, 0.0, 0.14) * PI).sin(), 1.0 - over(u, 0.16, 0.30));
                } else {
                    there = 1.0 - over(u, 0.0, 0.14);
                }
            }
            if there <= 0.0 {
                continue;
            }
            let x = HERE + APART * i as f32;
            let leg = i.checked_sub(1).map(|i| &LEGS[i]);
            if let Some(leg) = leg {
                let text = commas(k.chips(a.cargo * leg.times));
                let high = (h * 0.105).min(r.width() * 0.29 / k.glyphs.wide(&text, 1.0).max(0.1));
                pic(p, fx.id(), uv(bit::SOFT), at(x, 0.585), vec2(k.glyphs.wide(&text, high) * 1.5, high * 2.4), 0.0, ink(NIGHT, 0.55 * there));
                k.number(p, &text, at(x, 0.585), high * up.max(0.01), there);
            }
            let q = Rect::from_center_size(at(x, 0.815 + 0.10 * (1.0 - up)), vec2(r.width() * 0.300, h * 0.250) * (big + 0.025 * hot));
            let (hi, lo) = [(Color32::from_rgb(44, 190, 176), Color32::from_rgb(12, 104, 112)), (Color32::from_rgb(255, 150, 48), Color32::from_rgb(200, 76, 12)), (Color32::from_rgb(240, 92, 150), Color32::from_rgb(142, 32, 122))][i];
            let glow = 0.30 + 0.08 * (now as f32 * 3.0 + i as f32 * 1.4).sin() + 0.45 * hot;
            pic(p, fx.id(), uv(bit::SOFT), q.center(), q.size() * vec2(1.45, 1.75), 0.0, light(hi, glow * there));
            let k_ = lay.k;
            face(p, q, 30.0 * k_, ink(mix(hi, Color32::WHITE, 0.14 * hot), there), ink(mix(lo, Color32::WHITE, 0.10 * hot), there), ink(mix(hi, Color32::WHITE, 0.55), there), (3.0 * k_).max(1.0));
            if k.alone && i == 0 && said.is_none() {
                // (With the spins going by themselves it lands by itself, after a while.)
                let u = over(t, 0.0, ALONE);
                let bar = Rect::from_min_size(q.left_bottom() + vec2(30.0, -16.0) * k_, vec2((q.width() - 60.0 * k_) * (1.0 - u), 6.0 * k_));
                p.rect_filled(bar, CornerRadius::same(3), ink(Color32::WHITE, 0.85));
            }
            let (one, two) = match leg {
                None => (if a.stop == 0 { "Land now".to_string() } else { "Land here".to_string() }, "It's yours".to_string()),
                Some(l) => (format!("{} to {}", if i == 1 { "Fly" } else { "Jump" }, STOPS[(a.stop + l.stops) as usize]), format!("x{}, 1 in {}", l.times, l.one_in)),
            };
            let room = q.width() * 0.90;
            for (y, text, size) in [(-0.17, &one, 60.0), (0.23, &two, 46.0)] {
                says(k, p, q.center() + vec2(0.0, q.height() * y), text, size * k_, room, ink(Color32::WHITE, there));
            }
        }
    }

    /// The symbols that have let go.
    fn lets_go(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(syms) = k.art.here("symbols", How::AsItIs) else { return };
        let side = lay.side();
        let mut m = Mesh::with_texture(syms.id());
        for l in &self.loose {
            let t = (k.clock - l.since) as f32 - 0.10 * hash(l.from as u64, 71);
            let t = t.max(0.0);
            let (a, v) = (hash(l.from as u64, 72) * std::f32::consts::TAU, 0.5 + 0.8 * hash(l.from as u64, 73));
            let go = (Vec2::angled(a) * 0.7 + (lay.at(l.from) - lay.reels.center()) / lay.reels.width() * 2.2 - vec2(0.0, 0.5)) * v * side * (0.55 * t * t + 0.12 * t);
            let turn = (hash(l.from as u64, 74) - 0.5) * 2.4 * t * t * 0.7;
            quad(&mut m, sixteenth(l.sym as usize), lay.at(l.from) + go, Vec2::splat(side * 0.90), turn, ink(Color32::WHITE, 1.0 - over(t, 1.35, 1.95)));
        }
        if !m.is_empty() {
            p.add(Shape::mesh(m));
        }
        let _ = now;
    }

    /// Nothing weighs anything: what's floated in, each in its place, with its price under it.
    fn afloat(&self, k: &Kit, p: &Painter, ground: Rect, lay: &Lay, now: f64, a: f32) {
        self.space(k, p, ground, (now * 0.0030) as f32 + 0.37, a);
        self.sunrise(k, p, ground, now, a);
        let (Some(f), Some(fx), Some(syms), Some(sky)) = (&self.floats, k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("sky", How::AsItIs)) else { return };
        let (clock, side, t, r) = (k.clock, lay.side(), now as f32, lay.reels);
        let there = f.there();
        let mut m = Mesh::with_texture(fx.id());
        // The light that goes over it all, to see what there is.
        let looks = over((clock - f.looks.0) as f32, 0.0, f.looks.1);
        let beam = r.left() + r.width() * (looks * 1.24 - 0.12);
        let shines = (looks * PI).sin().max(0.0);
        // What's filled is lit; and what would fill it glows.
        let since = (clock - f.lines.2) as f32;
        for c in 0..REELS {
            let bits = there >> (c * ROWS) & 0b111;
            if f.reels >> c & 1 == 1 {
                let new = if f.lines.0 >> c & 1 == 1 { 1.0 - over(since, 0.2, 1.1) } else { 0.0 };
                quad(&mut m, uv(bit::BAND), pos2(r.left() + (c as f32 + 0.5) * lay.cell.x, r.center().y), vec2(r.height() * 1.1, lay.cell.x * 1.25), std::f32::consts::FRAC_PI_2, light(GOLD, (0.20 + 0.03 * (t * 2.0 + c as f32).sin() + 0.8 * new) * a));
            } else if bits.count_ones() == 2 {
                let row = (0..ROWS).find(|y| bits >> y & 1 == 0).unwrap_or(0);
                quad(&mut m, uv(bit::SOFT), lay.at(c * ROWS + row), Vec2::splat(side * 1.15), 0.0, light(GOLD, (0.20 + 0.14 * (t * 4.0).sin()) * a));
            }
        }
        for y in 0..ROWS {
            let missing = (0..REELS).filter(|c| there >> (c * ROWS + y) & 1 == 0);
            if f.rows >> y & 1 == 1 {
                let new = if f.lines.1 >> y & 1 == 1 { 1.0 - over(since, 0.2, 1.1) } else { 0.0 };
                quad(&mut m, uv(bit::BAND), pos2(r.center().x, r.top() + (y as f32 + 0.5) * lay.cell.y), vec2(r.width() * 1.1, lay.cell.y * 1.15), 0.0, light(GOLD, (0.20 + 0.03 * (t * 2.0 + y as f32).sin() + 0.8 * new) * a));
            } else if missing.clone().count() == 1 {
                for c in missing {
                    quad(&mut m, uv(bit::SOFT), lay.at(c * ROWS + y), Vec2::splat(side * 1.15), 0.0, light(CYAN, (0.22 + 0.14 * (t * 4.0 + 1.0).sin()) * a));
                }
            }
        }
        for i in 0..CELLS {
            let at = lay.at(i);
            // (Dark behind them where the Sun is, or what's in them couldn't be read.)
            let shade = [0.0, 0.30, 0.85][i % ROWS] * self.sun.1 * a * if there >> i & 1 == 1 { over((clock - f.came[i]) as f32, 0.0, DRIFTS) } else { 0.0 };
            if shade > 0.0 {
                quad(&mut m, uv(bit::SOFT), at, Vec2::splat(side * 1.45), 0.0, ink(NIGHT, shade));
            }
            let lit = shines * (1.0 - over((beam - at.x).abs(), 0.0, lay.cell.x * 0.75));
            quad(&mut m, uv(bit::HOOP), at, Vec2::splat(side * 0.97), 0.0, light(CYAN, (0.17 + 0.55 * lit) * a));
            quad(&mut m, uv(bit::SOFT), at, Vec2::splat(side * 1.2), 0.0, light(CYAN, (0.05 + 0.22 * lit) * a));
        }
        if shines > 0.0 {
            quad(&mut m, uv(bit::BAND), pos2(beam, r.center().y), vec2(r.height() * 1.25, side * 0.90), std::f32::consts::FRAC_PI_2, light(CYAN, 0.42 * shines * a));
            quad(&mut m, uv(bit::CORE), pos2(beam, r.center().y), vec2(r.height() * 1.25, side * 0.16), std::f32::consts::FRAC_PI_2, light(PALE, 0.70 * shines * a));
        }
        p.add(Shape::mesh(m));
        let gone = f.over.map_or(0.0, |o| 0.45 * over((clock - o) as f32, 0.1, 0.6));
        for (i, thing) in f.sky.iter().enumerate() {
            let t_ = (clock - f.came[i]) as f32;
            if thing.what == 0 || t_ < 0.0 {
                continue;
            }
            let (place, w) = (lay.at(i), t + i as f32 * 1.7);
            let come = out(over(t_, 0.0, DRIFTS));
            let bob = vec2((w * 0.9).sin() * 0.012, (w * 1.25).sin() * 0.020) * side;
            let at = place + bob + f.from[i] * ground.size() * (1.0 - come);
            let turn = 0.05 * (w * 0.8).sin() + (1.0 - come) * 1.6;
            // (It's lit as it's struck, and as its price goes up.)
            let (was, worth, when) = f.price[i];
            let new = (clock - when) as f32;
            let shine = if new >= 0.0 && worth > 0 { 1.0 - over(new, 0.0, 0.5) } else { 0.0 };
            let (tex, cell, big, c) = match thing.what {
                A_MOON => (syms.id(), MOON as usize, 0.74, mix(VIOLET, PALE, 0.5)),
                GOLDEN => (syms.id(), ROCKET as usize, 0.76, ORANGE),
                n => {
                    let (cell, c) = THERE[FLOATING[(n - PLANET) as usize % FLOATING.len()]];
                    (sky.id(), cell, 0.82, c)
                }
            };
            let pulse = 1.0 + 0.16 * shine;
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(side * 1.30 * pulse), 0.0, light(c, (0.38 + 0.6 * shine) * a * (1.0 - gone)));
            if thing.what == GOLDEN {
                pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(side * 1.35), t * 0.4, light(GOLD, 0.40 * a * (1.0 - gone)));
            }
            pic(p, tex, sixteenth(cell), at, Vec2::splat(side * big * pulse), turn, ink(Color32::WHITE, a * (1.0 - gone)));
            if worth > 0 && (new >= 0.0 || was > 0) {
                let u = out(over(new, 0.0, 0.35));
                let shown = if u >= 1.0 { worth } else { was + ((worth - was.min(worth)) as f32 * u) as u32 };
                // (While it goes up, as short as can be: written out it'd jump about. At rest, all of it.)
                let n = k.chips(shown as u64);
                let text = if u >= 1.0 { close(n, 7) } else { short(n) };
                let high = (side * 0.27).min(side * 0.84 / k.glyphs.wide(&text, 1.0).max(0.1));
                let at = place + vec2(bob.x, side * 0.255);
                pic(p, fx.id(), uv(bit::SOFT), at, vec2(k.glyphs.wide(&text, high) * 1.35, high * 1.9), 0.0, ink(NIGHT, 0.62 * a * (1.0 - gone)));
                let jump = if new >= 0.0 { 0.55 * (1.0 - back(over(new, 0.0, 0.32))) } else { 0.0 };
                k.number(p, &text, at, high * (1.0 + jump), a * (1.0 - gone));
            }
        }
        if let Some(c) = &f.comet {
            self.falls(k, p, lay, c, now);
        }
    }

    /// The comet: a light goes from one thing to another till it's settled which, and that's where it comes down.
    fn falls(&self, k: &Kit, p: &Painter, lay: &Lay, c: &Falling, now: f64) {
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (t, side) = ((k.clock - c.since) as f32, lay.side());
        let on = c.hops.iter().enumerate().rev().find(|(j, _)| t >= hop_at(*j, c.hops.len())).map(|(_, i)| *i);
        if let Some(i) = on.filter(|_| t < c.hits) {
            let there = i == c.at && t >= hop_at(c.hops.len() - 1, c.hops.len());
            let (at, a) = (lay.at(i), if there { 0.75 + 0.25 * (t * 30.0).sin() } else { 0.85 });
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(side * 1.55), 0.0, light(if there { GOLD } else { CYAN }, 0.75 * a));
            pic(p, fx.id(), uv(bit::HOOP), at, Vec2::splat(side * (1.04 + if there { 0.05 * (t * 30.0).sin() } else { 0.0 })), 0.0, light(if there { GOLD } else { CYAN }, a));
        }
        let u = over(t, c.hits - 0.42, c.hits);
        if u > 0.0 && u < 1.0 {
            // (Its head goes first, down to the left.)
            let far = (1.0 - u) * (0.65 + 0.35 * (1.0 - u));
            let at = lay.at(c.at) + vec2(1.0, -0.80) * lay.reels.width() * 0.75 * far;
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(side * 2.6), 0.0, light(CYAN, 0.8));
            pic(p, syms.id(), sixteenth(COMET), at + vec2(1.0, -0.80) * side * 0.45, Vec2::splat(side * 1.9), 0.0, Color32::WHITE);
        }
        let _ = now;
    }

    /// The frame, and all that's on it.
    fn frame(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(sky), Some(f), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("sky", How::AsItIs), k.art.here("frame", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (t, clock, d) = (now as f32, k.clock, smooth(self.deep, 0.0, 1.0));
        pic(p, f.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, Color32::WHITE);
        // Its lamps go round; faster while something's up, and all of them at a win.
        let mut m = Mesh::with_texture(fx.id());
        // (And the Sun shines on it from in there: most of all below.)
        let hot = smooth(self.sun.1, 0.0, 1.0);
        if hot > 0.0 {
            let (r, k_) = (lay.reels, lay.k);
            let a = (0.50 + 0.05 * (t * 0.9).sin()) * hot;
            quad(&mut m, uv(bit::BAND), pos2(r.center().x, r.bottom() + 20.0 * k_), vec2(r.width() * 1.10, 96.0 * k_), 0.0, light(ORANGE, a));
            for x in [r.left() - 20.0 * k_, r.right() + 20.0 * k_] {
                quad(&mut m, uv(bit::SOFT), pos2(x, r.bottom() - r.height() * 0.12), vec2(120.0 * k_, r.height() * 0.80), 0.0, light(ORANGE, a * 0.9));
            }
        }
        let busy = if self.up || self.seated { 7.0 } else { 2.6 };
        let wins = !self.lines.is_empty();
        let mut lamp = |n: usize, x: f32, y: f32, c: Color32| {
            let a = if wins { 0.55 + 0.45 * (t * 16.0).sin() } else { (0.5 + 0.5 * (t * busy - n as f32 * 0.72).cos()).powi(5) };
            let at = on(lay, pos2(x, y));
            quad(&mut m, uv(bit::SOFT), at, Vec2::splat(120.0 * lay.k), 0.0, light(c, 0.12 + 0.75 * a));
            quad(&mut m, uv(bit::SPARK), at, Vec2::splat(46.0 * lay.k), 0.0, light(Color32::WHITE, 0.75 * a));
        };
        for (n, y) in [1_089.0, 1_026.0, 963.0, 901.0, 838.0, 775.0].into_iter().enumerate() {
            lamp(n, 88.0, y, CYAN);
            lamp(n, 1_819.0, y, CYAN);
        }
        for (n, (x, c)) in [(396.0, CYAN), (459.0, CYAN), (520.0, CYAN), (582.0, GOLD)].into_iter().enumerate() {
            lamp(n + 7, x, 387.0, c);
            lamp(n + 7, 1_906.0 - x, 387.0, c);
        }
        p.add(Shape::mesh(m));

        // The pad, and the red one on it, if it's there.
        let (pad, red) = (on(lay, PAD_AT.0), on(lay, RED_AT.0));
        pic(p, fx.id(), uv(bit::SOFT), pad - vec2(0.0, 40.0 * lay.k), Vec2::splat(420.0 * lay.k), 0.0, light(RED, 0.22 + 0.04 * (t * 1.6).sin()));
        pic(p, sky.id(), sixteenth(PAD), pad, Vec2::splat(PAD_AT.1 * lay.k), 0.0, Color32::WHITE);
        if !self.voyage.as_ref().is_some_and(|v| v.crafts.iter().any(|c| c.red)) {
            let here = over((clock - self.pad) as f32, 0.0, 0.5);
            // (It can hardly stand still with its tank nearly full.)
            let near = over(self.level, 0.70, 1.0);
            let shake = near * 1.6 * lay.k * (t * 47.0).sin();
            if near > 0.0 {
                pic(p, fx.id(), uv(bit::SOFT), red + vec2(0.0, 96.0 * lay.k), Vec2::splat(210.0 * lay.k), 0.0, light(ORANGE, near * (0.45 + 0.25 * (t * 9.0).sin())));
            }
            pic(p, sky.id(), sixteenth(RED_ONE), red + vec2(shake, -(1.0 - out(here)) * 220.0 * lay.k), Vec2::splat(RED_AT.1 * lay.k), 0.0, ink(Color32::WHITE, over(here, 0.0, 0.3)));
        }
        self.tube(k, p, lay, now);

        // Over the rest of it: where there is to go, or how many spins there are left.
        if d < 1.0 {
            self.map(k, p, lay, now, 1.0 - d);
        }
        if d > 0.0 {
            if let Some(f) = &self.floats {
                let new = 1.0 - over((clock - f.left.1) as f32, 0.0, 0.5);
                let r = on_r(lay, Rect::from_center_size(pos2(MAP.center().x, 184.0), vec2(520.0, 188.0)));
                p.rect_filled(r, CornerRadius::same((r.height() / 2.0) as u8), ink(NIGHT, 0.66 * d));
                p.rect_stroke(r, CornerRadius::same((r.height() / 2.0) as u8), Stroke::new((2.5 * lay.k).max(1.0), ink(if f.left.0 == 1 { RED } else { CYAN }, 0.6 * d)), StrokeKind::Inside);
                for i in 0..SPINS as usize {
                    let (at, lit) = (on(lay, pos2(MAP.center().x + 156.0 * (i as f32 - 1.0), 184.0)), (i as u32) < f.left.0);
                    let last = lit && f.left.0 == 1;
                    let beat = if last { 0.5 + 0.5 * (t * 8.0).sin() } else { 0.5 + 0.5 * (t * 2.0 + i as f32).sin() };
                    let c = if last { RED } else { CYAN };
                    if lit {
                        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(300.0 * lay.k), 0.0, light(c, (0.45 + 0.25 * beat + 0.5 * new) * d));
                    }
                    let tint = if lit { mix(Color32::WHITE, c, 0.15) } else { Color32::from_rgb(62, 66, 92) };
                    pic(p, sky.id(), sixteenth(0), at, Vec2::splat(150.0 * lay.k * (1.0 + 0.18 * new * lit as u8 as f32)), 0.0, ink(tint, d));
                }
                // And what each line that's filled is worth.
                for (at, on_) in (0..REELS).map(|c| (pos2(lay.reels.left() + (c as f32 + 0.5) * lay.cell.x, lay.reels.top() - 15.0 * lay.k), f.reels >> c & 1 == 1)).chain((0..ROWS).map(|y| (pos2(lay.reels.left() - 20.0 * lay.k, lay.reels.top() + (y as f32 + 0.5) * lay.cell.y), f.rows >> y & 1 == 1))) {
                    if on_ {
                        let q = Rect::from_center_size(at, vec2(104.0, 62.0) * lay.k);
                        p.rect_filled(q, CornerRadius::same((q.height() / 2.0) as u8), ink(NIGHT, 0.95 * d));
                        p.rect_stroke(q, CornerRadius::same((q.height() / 2.0) as u8), Stroke::new((2.5 * lay.k).max(1.0), ink(GOLD, d)), StrokeKind::Inside);
                        k.number(p, "x2", at, 46.0 * lay.k * (1.0 + 0.6 * (1.0 - over((clock - f.lines.2) as f32, 0.2, 0.6))), d);
                    }
                }
            }
        }
        let _ = syms;
        self.screen(k, p, lay, now);
    }

    /// The red one's fuel: how much there is, and how much it takes.
    fn tube(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(tube)) = (k.art.here("fx", How::AsItIs), k.art.here("tube", How::AsItIs)) else { return };
        let (glass, t) = (on_r(lay, GLASS), now as f32);
        let new = 1.0 - over((k.clock - self.poured) as f32, 0.0, 0.7);
        let near = over(self.level, 0.70, 1.0);
        pic(p, fx.id(), uv(bit::SOFT), glass.center(), glass.size() * vec2(3.4, 2.2), 0.0, light(ORANGE, 0.10 + 0.35 * self.level + 0.45 * new + 0.20 * near * (0.5 + 0.5 * (t * 9.0).sin())));
        p.rect_filled(glass, 0.0, Color32::from_rgb(16, 20, 40));
        if self.level > 0.002 {
            // (Its top is never quite still, and goes out over a dot of the screen.)
            const N: usize = 14;
            let soft = 1.2 / p.ctx().pixels_per_point();
            let top = glass.bottom() - glass.height() * self.level.min(1.0);
            let wave = |x: f32| (glass.height() * 0.012 * (1.0 + 4.0 * new)) * (x * 9.0 + t * (3.0 + 6.0 * new)).sin();
            let mut m = Mesh::default();
            for i in 0..=N {
                let u = i as f32 / N as f32;
                let (x, y) = (glass.left() + glass.width() * u, top + wave(u));
                for (pos, color) in [(pos2(x, y - soft), Color32::TRANSPARENT), (pos2(x, y), Color32::from_rgb(255, 214, 120)), (pos2(x, (y + glass.height() * 0.07).min(glass.bottom())), Color32::from_rgb(255, 150, 44)), (pos2(x, glass.bottom()), Color32::from_rgb(196, 58, 10))] {
                    m.vertices.push(Vertex { pos, uv: Pos2::ZERO, color });
                }
                if i > 0 {
                    let n = i as u32 * 4;
                    for j in 0..3 {
                        m.indices.extend_from_slice(&[n - 4 + j, n - 3 + j, n + j, n + j, n - 3 + j, n + 1 + j]);
                    }
                }
            }
            p.add(Shape::mesh(m));
            let mut m = Mesh::with_texture(fx.id());
            let air = k.airs.go("fuel", now, 1.0 + 0.5 * near as f64);
            for i in 0..7u64 {
                let u = (air * (0.12 + 0.12 * hash(i, 81) as f64) + hash(i, 82) as f64).fract() as f32;
                let at = pos2(glass.left() + glass.width() * (0.16 + 0.68 * hash(i, 83)), glass.bottom() - (glass.bottom() - top) * u);
                quad(&mut m, uv(bit::SPARK), at, Vec2::splat(glass.width() * (0.12 + 0.16 * hash(i, 84))), 0.0, light(Color32::from_rgb(255, 232, 170), 0.75 * (u * PI).sin()));
            }
            p.add(Shape::mesh(m));
        }
        let r = on_r(lay, TUBE);
        pic(p, tube.id(), WHOLE, r.center(), r.size(), 0.0, Color32::WHITE);
        k.plate(p, Rect::from_center_size(on(lay, pos2(405.0, 340.0)), vec2(208.0, 84.0) * lay.k * (1.0 + 0.10 * new)), &format!("{}/{}", self.tank.min(RULES.tank), RULES.tank));
    }

    /// Where there is to go, where we are, and where we've been.
    fn map(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64, a: f32) {
        let (Some(fx), Some(sky), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("sky", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (r, flies) = (on_r(lay, MAP), self.voyage.as_ref().filter(|v| !v.over && self.away > 0.0));
        p.rect_filled(r, CornerRadius::same((26.0 * lay.k) as u8), ink(NIGHT, 0.60 * a));
        p.rect_stroke(r, CornerRadius::same((26.0 * lay.k) as u8), Stroke::new((2.5 * lay.k).max(1.0), ink(CYAN, if flies.is_some() { 0.75 } else { 0.38 } * a)), StrokeKind::Inside);
        let at = |i: f32| on(lay, pos2(612.0 + 128.5 * i, 172.0 - 34.0 * (PI * i / 7.0).sin()));
        let lit = if flies.is_some() { 1.0 } else { 0.62 };
        // The way there.
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..49 {
            let u = i as f32 / 7.0;
            if (u - u.round()).abs() > 0.25 {
                quad(&mut m, uv(bit::DOT), at(u), Vec2::splat(7.0 * lay.k), 0.0, light(CYAN, 0.55 * lit * a));
            }
        }
        for i in 0..8 {
            quad(&mut m, uv(bit::SOFT), at(i as f32), Vec2::splat(170.0 * lay.k), 0.0, light(THERE[i + 1].1, 0.32 * lit * a));
        }
        p.add(Shape::mesh(m));
        let size = (34.0 * lay.k).min(NAMES.iter().map(|n| 34.0 * lay.k * (at(1.0).x - at(0.0).x) * 0.95 / k.wide(n, 34.0 * lay.k * 0.70).max(1.0)).fold(f32::INFINITY, f32::min));
        for i in 0..8 {
            let q = at(i as f32);
            let here = flies.is_some_and(|v| v.stop as usize == i + 1);
            let tint = if flies.is_some() { Color32::WHITE } else { Color32::from_gray(196) };
            pic(p, sky.id(), sixteenth(THERE[i + 1].0), q, Vec2::splat(96.0 * lay.k * if here { 1.14 } else { 1.0 }), 0.0, ink(tint, a));
            if self.flags >> (i + 1) & 1 == 1 {
                pic(p, syms.id(), sixteenth(FLAG), q + vec2(26.0, -40.0) * lay.k, Vec2::splat(52.0 * lay.k), 0.12, ink(Color32::WHITE, a));
            }
            if size >= 10.5 {
                says(k, p, q + vec2(0.0, 67.0 * lay.k), NAMES[i], size, 160.0 * lay.k, ink(if here { GOLD } else { PALE }, (0.55 + 0.45 * lit) * a));
            }
        }
        if let Some(v) = flies {
            let cam = v.camera(k.clock) - 1.0;
            // (From the edge of it, where the moon would be.)
            let q = if cam >= 0.0 { at(cam) } else { at(0.0) + vec2(cam * 76.0, -cam * 42.0) * lay.k };
            let up = q - vec2(0.0, (52.0 + 4.0 * (now as f32 * 3.0).sin()) * lay.k);
            pic(p, fx.id(), uv(bit::SOFT), up, Vec2::splat(120.0 * lay.k), 0.0, light(ORANGE, 0.75 * a));
            let red = v.crafts.first().is_some_and(|c| c.red);
            if red {
                pic(p, sky.id(), sixteenth(RED_ONE), up, Vec2::splat(74.0 * lay.k), FRAC_PI_4 + 0.3, ink(Color32::WHITE, a));
            } else {
                pic(p, syms.id(), sixteenth(ROCKET as usize), up, Vec2::splat(70.0 * lay.k), 0.3, ink(Color32::WHITE, a));
            }
        }
    }

    /// What the screen on the beam says.
    fn screen(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let r = lay.meter.expand2(vec2(6.0, 2.0) * lay.k);
        p.rect_filled(r, CornerRadius::same((12.0 * lay.k) as u8), Color32::from_rgb(8, 18, 34));
        p.rect_stroke(r, CornerRadius::same((12.0 * lay.k) as u8), Stroke::new((2.0 * lay.k).max(1.0), Color32::from_rgb(70, 92, 116)), StrokeKind::Inside);
        let up = self.voyage.as_ref().filter(|v| self.up && !v.over);
        let (text, c) = if let Some(v) = up {
            match v.does {
                Does::Flies { to, .. } => (format!("On the way to {}", STOPS[to as usize]), ORANGE),
                Does::Falls { .. } => ("We've lost the engine".to_string(), RED),
                Does::Lands { .. } if v.stop == 0 => ("Back on the pad".to_string(), CYAN),
                Does::Lands { .. } if v.stop == SUN => ("It's still there!".to_string(), GOLD),
                Does::Lands { .. } => (format!("We've landed on {}", STOPS[v.stop as usize]), GOLD),
                _ if self.asked.is_some() => ("Land, or fly on?".to_string(), GOLD),
                _ if v.stop == 0 => ("We have liftoff".to_string(), ORANGE),
                _ => (format!("We've made it to {}", STOPS[v.stop as usize]), GOLD),
            }
        } else if let Some(f) = self.floats.as_ref().filter(|_| self.seated) {
            match (f.over, &f.comet, f.left.0) {
                (Some(_), ..) => ("What a view".to_string(), CYAN),
                (_, Some(_), _) => ("A comet!".to_string(), GOLD),
                (_, _, 0) => ("Something's coming".to_string(), GOLD),
                (_, _, 1) => ("Last spin".to_string(), ORANGE),
                (_, _, n) => (format!("{n} spins left"), CYAN),
            }
        } else if let Some(hot) = self.hot {
            (if hot { "Close to the Sun" } else { "Zero gravity" }.to_string(), GOLD)
        } else if self.voyage.as_ref().is_some_and(|v| !v.over && v.crafts.iter().any(|c| c.red)) {
            ("The red one's off!".to_string(), RED)
        } else {
            let more = RULES.tank.saturating_sub(self.tank).max(1);
            let lines = ["A golden rocket in a win lifts off".to_string(), format!("{more} more fuel and the red one goes up"), "Three moons: zero gravity".to_string()];
            (lines[(now / 6.0) as usize % lines.len()].clone(), CYAN)
        };
        let clip = p.with_clip_rect(r.intersect(p.clip_rect()));
        says(k, &clip, r.center(), &text, r.height() * 0.68, r.width() * 0.93, c);
    }

    /// Whatever's just leaving: out of its place on the reels, or off its pad, and off the page.
    fn lifting(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(v) = &self.voyage else { return };
        for c in v.crafts.iter().rev() {
            let t = (k.clock - c.since) as f32;
            if c.red && (-COUNTS..0.0).contains(&t) {
                // (Counted down: it shakes more and more, and its fire's lit.)
                let u = 1.0 + t / COUNTS;
                let shake = vec2((t * 71.0).sin(), (t * 83.0).cos()) * (0.8 + 2.6 * u) * lay.k;
                self.craft(k, p, true, on(lay, RED_AT.0) + shake, RED_AT.1 * lay.k, 0.0, 0.04 + 0.20 * u * u, now);
                continue;
            }
            if !(0.0..GONE + 0.25).contains(&t) || (!c.red && c.from.is_none()) {
                continue;
            }
            let (from, size, goes) = match c.from {
                Some(i) => (lay.at(i), lay.side() * 0.98, FRAC_PI_4),
                None => (on(lay, RED_AT.0), RED_AT.1 * lay.k, 0.0),
            };
            let (hold, u) = (over(t, 0.0, LIFTS), over(t, LIFTS - 0.10, GONE));
            let shake = vec2((t * 71.0).sin(), (t * 83.0).cos()) * 2.2 * lay.k * hold * (1.0 - over(u, 0.0, 0.3));
            let far = lay.area.height().max(lay.reels.width()) * 1.35 * u * u;
            self.craft(k, p, c.red, from + shake + nose(goes) * far, size * (1.0 + 0.10 * hold + 0.25 * u), goes, 0.15 * over(t, 0.05, 0.2) + 0.95 * smooth(t, 0.15, LIFTS + 0.05), now);
        }
    }

    fn chimp(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(r), Some(fx)) = (lay.him, k.art.here("fx", How::AsItIs)) else { return };
        let (d, t) = (smooth(self.deep, 0.0, 1.0), now as f32);
        let foot = pos2(r.left() + r.width() * 0.50, lay.area.bottom() - r.height() * 0.022);
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.05), r.size() * vec2(1.35, 1.05), 0.0, light(mix(CYAN, VIOLET, d), 0.16 + 0.03 * (t * 1.3).sin() + 0.12 * d));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.80, r.width() * 0.14), 0.0, ink(Color32::BLACK, 0.60 - 0.30 * d));
        // (Close to the Sun it's on the chimp as well.)
        let hot = smooth(self.sun.1, 0.0, 1.0);
        if hot > 0.0 {
            pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(-r.width() * 0.10, r.height() * 0.14), r.size() * vec2(1.30, 0.95), 0.0, light(ORANGE, 0.30 * hot));
        }
        if k.actor.draws(p, r, now, mix(Color32::WHITE, Color32::from_rgb(255, 224, 188), hot)) {
            return;
        }
        // (No film here: the chimp stands still, but for a breath.)
        let Some(s) = k.art.here("him", How::AsItIs) else { return };
        let tall = r.height() * (1.0 + 0.005 * (t * 1.6).sin());
        pic(p, s.id(), WHOLE, pos2(r.center().x, r.bottom() - tall / 2.0), vec2(r.width(), tall), 0.0, Color32::WHITE);
    }

    /// Something's come down somewhere: dust, a ring of light, sparks.
    fn thud(&self, k: &mut Kit, at: Pos2, size: f32, c: Color32, now: f64) {
        k.fx.add(Bit { at, size: (size * 0.5, size * 2.8), born: now, life: 0.5, cell: bit::RING, c, a: 0.9, ..Default::default() });
        for i in 0..14u64 {
            let (x, up) = (hash(i, 91) * 2.0 - 1.0, hash(i, 92));
            k.fx.add(Bit { at: at + vec2(x * size * 0.2, 0.0), vel: vec2(x * size * 2.6, -size * 0.5 * up), drag: 2.4, size: (size * 0.25, size * 0.80), turn: i as f32, spin: x, born: now, life: 0.75, cell: bit::SMOKE + (i % 3) as u8, c: mix(c, Color32::WHITE, 0.55), a: 0.34, light: false, ..Default::default() });
        }
        k.fx.sparks(now, at, 22, size * 4.6, size * 0.14, c, 0.7, Layer::Over);
    }
}

/// With the spins going by themselves, it lands by itself after so many seconds.
const ALONE: f32 = 6.0;
/// How long something takes to float in.
const DRIFTS: f32 = 0.46;

/// When the light's on the `j`-th of so many, slower and slower.
fn hop_at(j: usize, of: usize) -> f32 {
    1.45 * (j as f32 / (of.max(2) - 1) as f32).powf(1.7)
}

impl Scene for Moon {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/moon/numbers.json"),
        titles: include_str!("../assets/moon/titles.json"),
        plate: Some(SLAB),
        letters: Some(("letters", include_str!("../assets/moon/letters.json"))),
        signs: include_str!("../assets/moon/signs.json"),
        signed: &["LIFTOFF!", "LAST SPIN", "ZERO GRAVITY", "TOUCHDOWN!", "FULL SKY!"],
        gold: GOLD,
        night: NIGHT,
        lights: [CYAN, ORANGE, VIOLET, PINK, GOLD],
        sign: 2,
        asks: "How far out? Each way is worth the same.",
        home: "Made it home with",
    };
    const CAST: Cast = Cast {
        film: "him",
        pieces: include_str!("../assets/moon/him.json"),
        moods: &[Mood { stands: "stands1", into: &[None, Some("1to2")], sways: 0.0 }, Mood { stands: "stands2", into: &[Some("2to1"), None], sways: 0.0 }],
        acts: &[Act(&["hops", "cheers"]), Act(&["points", "cheers"]), Act(&["waves", "cheers"])],
        joy: Some(CHEER),
    };

    fn new() -> Moon {
        Moon {
            reels: Reels::new(REELS, ROWS, strip, |i| (FIRST[i], 0)),
            lines: Vec::new(),
            tank: 0,
            level: 0.0,
            drops: Vec::new(),
            poured: -9.0,
            kept: (0, 0),
            up: false,
            away: 0.0,
            voyage: None,
            asked: None,
            flags: 0,
            pad: -9.0,
            words: None,
            hot: None,
            sun: (false, 0.0),
            seated: false,
            deep: 0.0,
            floats: None,
            loose: Vec::new(),
        }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Moon(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        Lay::of(area, &PLACE)
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let (dots, area) = (ctx.pixels_per_point(), lay.area);
        let sheet = ((lay.side() * 1.15 * dots * 4.0) as u32).clamp(256, 2_048);
        let back = (area.width().max(area.height() * 16.0 / 9.0) * 1.06 * dots) as u32;
        let near = self.near();
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "sky", How::AsItIs, ((lay.reels.height() * 0.56 * dots * 4.0) as u32).clamp(256, 2_048)),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "tube", How::AsItIs, ((TUBE.width() * lay.k * dots) as u32).clamp(32, 260)),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.5 * dots) as u32).min(1_300)),
            a.pic(ctx, "ways", How::AsItIs, ((area.height() * 1.5 * dots) as u32).min(2_280)),
            a.pic(ctx, "space", How::AsItIs, ((lay.reels.height() * 2.013 * dots) as u32).min(2_641)),
            a.pic(ctx, "back", How::AsItIs, back),
        ];
        // (It comes up slowly, over what's sharp already: it needn't be as big.)
        if near {
            a.pic(ctx, "back2", How::AsItIs, back.min(2_560));
        }
        if self.sun.0 {
            a.pic(ctx, "sun", How::AsItIs, ((lay.reels.height() * 1.85 * dots) as u32).min(2_560));
        }
        if k.actor.filmless() {
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.6 * dots) as u32).min(720));
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        self.lines.clear();
        (self.asked, self.hot, self.words) = (None, None, None);
        if let Some(v) = &mut self.voyage {
            v.over = true;
        }
        self.up = false;
        if std::mem::take(&mut self.seated) {
            house.music(Some("base"));
            k.actor.feels(0);
        }
        self.remembers(k);
        if spun {
            self.reels.spins(k.clock, 0);
            house.sound(Sound { name: "spin", loud: 0.7, pan: 0.0, cents: 0 });
        } else if self.reels.cells.iter().all(|c| c.sym == EMPTY) {
            // (Something's to be there that can let go.)
            for (c, s) in self.reels.cells.iter_mut().zip(FIRST) {
                *c = Cell { struck: Some(k.clock), ..Cell::of(s) };
            }
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        self.reels.back(k.clock);
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        if self.seated {
            self.leaves(k, false, house);
            // (What's there stays there, this time.)
            self.reels.cells.iter_mut().for_each(|c| c.struck = None);
        } else if (k.kept, k.play) != self.kept {
            self.remembers(k);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        // (Moons come first: whatever's lifted off waits up there for them.)
        let waits = |next: &VecDeque<Beat>| next.iter().any(|b| matches!(b, Beat::Moons { .. }));
        match beat {
            Beat::Reels { grid } => {
                k.fresh();
                self.lines.clear();
                let moons = |c: usize| (0..c).filter(|x| grid[x * ROWS..][..ROWS].contains(&MOON)).count();
                // (One more would be zero gravity: what's left to come takes its time.)
                let first = (0..REELS).find(|c| moons(*c) >= 2).unwrap_or(REELS);
                self.reels.stops(grid, None, since, |c| 0.12 + c as f64 * 0.16 + if c >= first { (c + 1 - first) as f64 * 0.75 } else { 0.0 })
            }
            Beat::Wins { wins, .. } => {
                k.chain += 1;
                let most = wins.iter().map(|w| w.reels as usize).max().unwrap_or(3);
                house.sound(Sound { name: "win", loud: 0.9, pan: 0.0, cents: climb((most - 3) * 2 + (wins.len() / 3).min(5)) });
                0.95 + 0.04 * (most - 1) as f32 + 0.085 * (wins.len() - 1) as f32
            }
            Beat::Fuel { at, tank } => {
                self.drops.clear();
                let to = on(lay, pos2(GLASS.center().x, GLASS.top()));
                for (n, i) in each(*at).enumerate() {
                    let long = 0.50 + 0.10 * n as f32;
                    k.flights.push(Flight { from: lay.at(i), to, since, long, arch: 0.6, what: Flies::Light(ORANGE) });
                    self.drops.push(since + long as f64);
                }
                house.sound(Sound { name: "drip", loud: 0.45, pan: 0.0, cents: 0 });
                if *tank >= RULES.tank { 0.95 + 0.10 * at.count_ones() as f32 } else { 0.25 }
            }
            Beat::Red { aboard, .. } => {
                let (waits, more) = (waits(next), next.iter().any(|b| matches!(b, Beat::Lifts { .. })));
                (self.tank, self.poured) = (RULES.tank, since);
                self.drops.clear();
                let off = since + COUNTS as f64;
                let v = self.flight(since);
                v.crafts.insert(0, Craft { red: true, from: None, since: off, comes: if waits { f64::INFINITY } else { off + GONE as f64 + if more { 0.5 } else { 0.0 } } });
                v.carries(v.cargo.1 + aboard, off);
                house.sound(Sound { name: "alarm", loud: 0.9, pan: -0.5, cents: 0 });
                COUNTS + if more { 0.55 } else { 1.35 }
            }
            Beat::Lifts { at, aboard } => {
                let waits = waits(next);
                let v = self.flight(since);
                for (n, i) in each(*at).enumerate() {
                    let since = since + 0.12 * n as f64;
                    v.crafts.push(Craft { red: false, from: Some(i), since, comes: if waits { f64::INFINITY } else { since + GONE as f64 } });
                }
                v.carries(v.cargo.1 + aboard, since);
                for i in each(*at) {
                    self.reels.cells[i].sym = EMPTY;
                }
                house.sound(Sound { name: "liftoff", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.shake(now, 8.0, 0.6);
                1.35 + 0.12 * (at.count_ones() - 1) as f32
            }
            Beat::Moons { at, pays } => {
                if *pays > 0 {
                    k.say(&commas(k.chips(*pays)), lay.reels.center(), 1.0, GOLD);
                    k.banks(*pays, 0.5);
                }
                0.55 + at.count_ones() as f32 * 0.24
            }
            Beat::Where { stop, cargo, .. } => {
                let bought = self.voyage.as_ref().is_none_or(|v| v.over);
                let v = self.flight(since);
                if bought {
                    // (It's been bought: it's off as it is.)
                    v.crafts.push(Craft { red: false, from: None, since, comes: since + 0.45 });
                    v.cargo = (0, *cargo, since + 0.5);
                    house.sound(Sound { name: "liftoff", loud: 1.0, pan: 0.0, cents: 0 });
                    k.say("LIFTOFF!", lay.reels.center(), 1.0, ORANGE);
                    k.fx.shake(now, 8.0, 0.6);
                }
                for c in v.crafts.iter_mut().filter(|c| c.comes == f64::INFINITY) {
                    c.comes = since + 0.40;
                }
                if v.stop != *stop {
                    v.stop = *stop;
                    v.does(Does::Waits, since);
                }
                self.up = true;
                f32::INFINITY
            }
            Beat::There { stop, .. } | Beat::Lost { stop, .. } => {
                k.cards_down();
                self.asked = None;
                let v = self.flight(since);
                let far = stop.saturating_sub(v.stop);
                // (With a good deal aboard it takes a little longer. It's the same whether it gets there or not.)
                let long = if far > 1 { 1.95 } else { 1.45 } + if v.cargo.1 >= 5_000 { 0.5 } else { 0.0 };
                v.does(Does::Flies { to: *stop, long }, since);
                self.up = true;
                house.sound(Sound { name: "flies", loud: 0.9, pan: 0.0, cents: if far > 1 { 200 } else { 0 } });
                f32::INFINITY
            }
            Beat::Lands { stop, itself, .. } => {
                k.cards_down();
                self.asked = None;
                self.up = true;
                let v = self.flight(since);
                // (They may still be on their way there.)
                let mut late = 0.0;
                for c in v.crafts.iter_mut() {
                    if c.comes == f64::INFINITY {
                        c.comes = since + 0.40;
                    }
                    if *itself {
                        late = f64::max(late, c.comes + COMES as f64 - since);
                    }
                }
                let long = if *stop == 0 { 1.15 } else { 1.60 };
                v.stop = *stop;
                v.does(Does::Lands { long }, since + late.max(0.0));
                house.sound(Sound { name: "lands", loud: 0.8, pan: 0.0, cents: 0 });
                k.bows(WAVES, late as f32 + long, now);
                f32::INFINITY
            }
            Beat::Floats { hot, .. } => {
                (self.hot, self.sun.0) = (Some(*hot), *hot);
                house.sound(Sound { name: "floats", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::Sky { sky, hot, .. } => {
                k.cards_down();
                (self.hot, self.sun.0) = (None, *hot);
                self.seated = true;
                // Everything lets go. What stays are the moons.
                for (i, c) in self.reels.cells.iter_mut().enumerate() {
                    if c.sym != EMPTY && sky[i].what == 0 {
                        self.loose.push(Loose { sym: c.sym, from: i, since });
                    }
                    c.sym = EMPTY;
                }
                let mut f = Floats {
                    sky: [Thing::default(); CELLS],
                    came: [f64::INFINITY; CELLS],
                    from: [Vec2::ZERO; CELLS],
                    price: [(0, 0, 0.0); CELLS],
                    left: (SPINS, since + 0.9),
                    last: false,
                    looks: (-9.0, 1.0),
                    reels: 0,
                    rows: 0,
                    lines: (0, 0, -9.0),
                    full: None,
                    comet: None,
                    over: None,
                };
                let there = sky.iter().enumerate().fold(0, |m, (i, t)| m | u32::from(t.what != 0) << i);
                for i in each(there) {
                    f.came[i] = since - 9.0;
                }
                let nth = |i: usize| (there & ((1 << i) - 1)).count_ones();
                f.worth(sky, |i| since + 1.00 + 0.18 * nth(i) as f64);
                k.won = f.sum();
                self.floats = Some(f);
                k.actor.feels(1);
                k.fx.flash(now, VIOLET, 0.45, 0.8);
                k.say("ZERO GRAVITY", lay.reels.center(), 1.0, GOLD);
                house.sound(Sound { name: "weightless", loud: 1.0, pan: 0.0, cents: 0 });
                house.music(Some("space"));
                1.35 + 0.18 * there.count_ones() as f32
            }
            Beat::Drift { came, sky, .. } => {
                let Some(f) = &mut self.floats else { return 0.0 };
                f.lines = (0, 0, f.lines.2);
                // (The last of them's slower: it's all there is.)
                let last = f.left.0 == 1;
                let looks = if last { 1.15 } else { 0.55 };
                f.looks = (since, looks);
                let mut n = 0;
                for i in each(*came) {
                    f.came[i] = since + looks as f64 * (0.10 + 0.80 * (i / ROWS) as f64 / (REELS - 1) as f64) + 0.07 * (i % ROWS) as f64;
                    let a = std::f32::consts::TAU * hash(i as u64 + n * 17, (since * 60.0) as u64);
                    f.from[i] = vec2(a.cos() * 0.8, a.sin()) * 0.9;
                    n += 1;
                }
                let at = f.came;
                f.worth(sky, |i| at[i].min(since + 9.0) + DRIFTS as f64 * 0.8);
                if last && !std::mem::replace(&mut f.last, true) {
                    k.say("LAST SPIN", lay.reels.center(), 1.0, GOLD);
                }
                house.sound(Sound { name: if last { "last" } else { "looks" }, loud: if last { 0.9 } else { 0.55 }, pan: 0.0, cents: 0 });
                let ends = each(*came).map(|i| (at[i] - since) as f32 + DRIFTS + 0.30).fold(looks + 0.10, f32::max);
                ends
            }
            Beat::InLine { reels, rows, sky } => {
                let Some(f) = &mut self.floats else { return 0.0 };
                (f.reels, f.rows, f.lines) = (f.reels | reels, f.rows | rows, (*reels, *rows, since));
                f.worth(sky, |i| since + 0.30 + 0.02 * i as f64);
                k.won = f.sum();
                let n = (reels.count_ones() + rows.count_ones()) as usize;
                let all = (f.reels.count_ones() + f.rows.count_ones()) as usize;
                house.sound(Sound { name: "inline", loud: 1.0, pan: 0.0, cents: climb(all.saturating_sub(1)) });
                k.fx.shake(now, 7.0, 0.35);
                k.glad(CHEER, 0.5, now);
                1.00 + 0.10 * n as f32
            }
            Beat::Full { sky } => {
                let Some(f) = &mut self.floats else { return 0.0 };
                (f.full, f.lines) = (Some(since), (0b1_1111, 0b111, since));
                f.worth(sky, |i| since + 0.45 + 0.04 * i as f64);
                k.won = f.sum();
                k.say("FULL SKY!", lay.reels.center(), 1.1, GOLD);
                k.fx.flash(now, GOLD, 0.5, 0.6);
                k.fx.shake(now, 12.0, 0.6);
                house.sound(Sound { name: "full", loud: 1.0, pan: 0.0, cents: 0 });
                1.9
            }
            Beat::Comet { at, .. } => {
                let Some(f) = &mut self.floats else { return 0.0 };
                let there: Vec<usize> = each(f.there()).collect();
                // (It's a light that goes round and nothing more: which of them it is was settled before.)
                let many = if there.len() > 1 { (there.len() + 4).min(13) } else { 1 };
                let mut hops = vec![*at as usize; many];
                for j in (0..many.saturating_sub(1)).rev() {
                    let mut i = (hash(j as u64, (since * 1_000.0) as u64) * there.len() as f32) as usize % there.len();
                    if there[i] == hops[j + 1] {
                        i = (i + 1) % there.len();
                    }
                    hops[j] = there[i];
                }
                let hits = if many > 1 { 1.45 + 0.75 } else { 0.95 };
                f.comet = Some(Falling { at: *at as usize, since, hops, hits });
                f.looks = (-9.0, 1.0);
                f32::INFINITY
            }
            Beat::Over { won } => {
                let left = RULES.most.saturating_sub(k.paid);
                if let Some(f) = &mut self.floats {
                    f.over = Some(since);
                    for i in each(f.there()) {
                        k.flights.push(Flight { from: lay.at(i), to: lay.sum, since: since + 0.02 * i as f64, long: 0.5, arch: 0.5, what: Flies::Light(GOLD) });
                    }
                }
                k.banks((*won).min(left), 0.6);
                house.sound(Sound { name: "gather", loud: 0.7, pan: 0.0, cents: 0 });
                0.9
            }
            Beat::Most => {
                k.most(RULES.most);
                0.4
            }
        }
    }

    fn does(&self, _k: &Kit, beat: &Beat) -> Option<Cue> {
        let does = |act, after| Some(Cue { act, after, waited: 0.0 });
        let waits = |act, after| Some(Cue { act, after, waited: MOMENT });
        match beat {
            // The chimp sees them off,
            Beat::Red { .. } => does(SEES, COUNTS + 0.55),
            Beat::Lifts { .. } => does(SEES, 0.55),
            // (one that's been bought, too)
            Beat::Where { .. } if self.voyage.as_ref().is_none_or(|v| v.over) => waits(SEES, 0.55),
            // and there's no holding the chimp where all of the sky's full.
            Beat::Full { .. } => waits(CHEER, 0.5),
            _ => None,
        }
    }

    fn held(&self, beat: &Beat) -> bool {
        matches!(beat, Beat::Full { .. })
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Reels { .. } => 0.9,
            Beat::Wins { .. } => 0.95,
            Beat::Fuel { .. } => 0.25,
            Beat::Red { .. } => COUNTS + 1.35,
            Beat::Lifts { .. } => 1.35,
            Beat::Sky { .. } => 1.9,
            Beat::Moons { at, .. } => 0.55 + at.count_ones() as f32 * 0.24,
            Beat::Where { .. } | Beat::Floats { .. } => f32::INFINITY,
            Beat::There { .. } => 2.2,
            Beat::Lost { .. } => 3.5,
            Beat::Lands { .. } => 1.15,
            Beat::Drift { .. } | Beat::Over { .. } => 0.9,
            Beat::InLine { .. } => 1.0,
            Beat::Comet { .. } => 3.2,
            Beat::Full { .. } => 1.9,
            Beat::Most => 0.4,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let (side, clock) = (lay.side(), k.clock);
        let r = lay.reels;
        let out_at = |x: f32, y: f32| r.min + r.size() * vec2(x, y);
        match &d.beat {
            Beat::Wins { wins, .. } => {
                while (d.step as usize) < wins.len() && t >= 0.085 * d.step as f32 {
                    let w = &wins[d.step as usize];
                    let c = Self::LOOK.lights[d.step as usize % 5];
                    self.lines.push((w.line as usize, w.reels as usize, clock, c));
                    for i in each(w.at()) {
                        if self.reels.cells[i].lit.is_none() {
                            // (As the light comes by.)
                            let then = (i / ROWS) as f64 * LEAP;
                            self.reels.cells[i].lit = Some(clock + then);
                            k.fx.sparks(now + then / k.pace() as f64, lay.at(i), 4, side * 3.4, side * 0.14, c, 0.6, Layer::Board);
                        }
                    }
                    k.won += w.pays as u64;
                    k.counts(k.paid + k.won, 0.3);
                    if wins.len() <= 4 {
                        let over: Vec<Pos2> = (0..w.reels as usize).map(|x| lay.at(x * ROWS + LINES[w.line as usize][x] as usize)).collect();
                        k.tells(w.pays as u64, &over, over[(over.len() - 1) / 2], 0.46, 0.0, lay);
                        k.later((w.reels - 1) as f64 * LEAP);
                    }
                    if d.step > 0 {
                        house.sound(Sound { name: "line", loud: 0.5, pan: 0.0, cents: climb(d.step as usize) });
                    }
                    d.step += 1;
                }
                if d.step as usize == wins.len() && wins.len() > 4 {
                    d.step += 1;
                    k.say(&commas(k.chips(k.won)), lay.reels.center(), 1.0, GOLD);
                    k.fx.shake(now, 6.0, 0.3);
                }
                if t < d.long {
                    return false;
                }
                self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                self.lines.clear();
                let won = k.won;
                if won >= 1_000 {
                    k.glad(CHEER, 0.6, now);
                }
                k.banks(won, 0.2);
                true
            }
            Beat::Red { tank, .. } => {
                let (off, foot) = (t - COUNTS, on(lay, PAD_AT.0));
                while d.step < 3 && t >= COUNTS / 3.0 * d.step as f32 {
                    let n = d.step;
                    d.step += 1;
                    if n > 0 {
                        k.unsay(COUNT[n as usize - 1]);
                    }
                    k.say(COUNT[n as usize], lay.reels.center(), 1.9, [GOLD, ORANGE, RED][n as usize]);
                    k.fx.shake(now, 2.5 + 2.0 * n as f32, 0.40);
                    self.thud(k, foot, (52.0 + 16.0 * n as f32) * lay.k, ORANGE, now);
                    // (What it's burnt is gone; what there was over stays for the next.)
                    self.tank = RULES.tank - (RULES.tank - tank) * n / 3;
                    house.sound(Sound { name: "count", loud: 0.9, pan: 0.0, cents: 200 * n as i32 });
                }
                if d.step == 3 && off >= 0.0 {
                    d.step = 4;
                    self.tank = *tank;
                    k.fx.shake(now, 11.0, 0.8);
                    house.sound(Sound { name: "liftoff", loud: 1.0, pan: -0.4, cents: 0 });
                }
                if d.step == 4 && off >= 0.30 {
                    d.step = 5;
                    k.fx.flash(now, RED, 0.35, 0.5);
                    self.thud(k, foot, 110.0 * lay.k, ORANGE, now);
                    k.unsay(COUNT[2]);
                    if d.long > COUNTS + 1.0 {
                        k.say("LIFTOFF!", lay.reels.center(), 1.0, ORANGE);
                    }
                }
                if d.step == 5 && d.long > COUNTS + 1.0 && off >= 0.70 {
                    d.step = 6;
                    self.up = self.voyage.as_ref().is_some_and(|v| v.crafts.iter().all(|c| c.comes < f64::INFINITY));
                }
                t >= d.long
            }
            Beat::Lifts { at, .. } => {
                if d.step == 0 && t >= 0.32 {
                    d.step = 1;
                    k.fx.flash(now, ORANGE, 0.30, 0.45);
                    k.say("LIFTOFF!", lay.reels.center(), 1.0, ORANGE);
                    for i in each(*at) {
                        self.thud(k, lay.at(i) + vec2(-0.25, 0.30) * side, side * 0.6, ORANGE, now);
                    }
                }
                if d.step == 1 && t >= 0.72 {
                    d.step = 2;
                    self.up = self.voyage.as_ref().is_some_and(|v| v.crafts.iter().all(|c| c.comes < f64::INFINITY));
                }
                t >= d.long
            }
            Beat::Moons { at, .. } => {
                let n = (t / 0.24) as u32;
                while d.step <= n && d.step < at.count_ones() {
                    if let Some(i) = each(*at).nth(d.step as usize) {
                        self.reels.cells[i].lit = Some(clock);
                        self.moon(k, lay.at(i), side, now);
                        house.sound(Sound { name: "moon", loud: 1.0, pan: 0.0, cents: climb(d.step as usize) });
                    }
                    d.step += 1;
                }
                if t >= d.long {
                    self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                }
                t >= d.long
            }
            Beat::Where { stop, cargo, legs } => {
                let there = self.away >= 0.97 && self.voyage.as_ref().is_some_and(|v| v.crafts.iter().take(1).all(|c| (clock - c.comes) as f32 >= COMES * 0.7));
                // (One that was bought is only just off: that's said first.)
                let bought = self.voyage.as_ref().is_some_and(|v| v.crafts.iter().all(|c| !c.red && c.from.is_none()));
                if d.step == 0 && there && !k.waits(now) && t >= if bought && *stop == 0 { 1.15 } else { 0.08 } {
                    d.step = 1;
                    k.asks();
                    // (Unless it's known already.)
                    if k.asking() {
                        self.asked = Some(Asked { since: clock, legs: *legs, stop: *stop, cargo: *cargo });
                        house.sound(Sound { name: "asks", loud: 0.7, pan: 0.0, cents: 0 });
                    }
                }
                d.step == 1 && more && k.picked().is_none_or(|(_, u)| u > 0.30)
            }
            Beat::There { stop, cargo } | Beat::Lost { stop, cargo } => {
                let comes = matches!(d.beat, Beat::There { .. });
                let Some(v) = &mut self.voyage else { return true };
                let long = if let Does::Flies { long, .. } = v.does { long } else { 0.0 };
                let was = v.stop;
                if d.step == 0 {
                    // (It goes by the one between; then the engine isn't sure of itself. It never is.)
                    if stop.saturating_sub(was) > 1 && t >= long * 0.42 && t - 0.02 < long * 0.42 + 0.1 {
                        d.step = 1;
                        house.sound(Sound { name: "whoosh", loud: 0.8, pan: 0.0, cents: 0 });
                    } else if t >= long - COUGHS {
                        d.step = 2;
                    }
                }
                if d.step == 1 && t >= long - COUGHS {
                    d.step = 2;
                }
                if d.step == 2 {
                    d.step = 3;
                    house.sound(Sound { name: "cough", loud: 0.8, pan: 0.0, cents: 0 });
                }
                if d.step == 3 && t >= long {
                    (d.step, d.since) = (4, clock);
                    let times = if v.cargo.1 > 0 { cargo / v.cargo.1.max(1) } else { 1 };
                    if comes {
                        v.stop = *stop;
                        v.does(Does::Arrives, clock);
                        v.carries(*cargo, clock);
                        let mid = out_at(HERE, HIGH);
                        self.thud(k, mid, side * 0.9, THERE[*stop as usize].1, now);
                        k.fx.flash(now, mix(THERE[*stop as usize].1, Color32::WHITE, 0.3), 0.40, 0.4);
                        k.fx.shake(now, 9.0, 0.4);
                        k.say(&format!("x{times}"), out_at(0.5, 0.40), 1.35, GOLD);
                        house.sound(Sound { name: "there", loud: 1.0, pan: -0.2, cents: climb((*stop as usize - 1).min(9)) });
                        // (Only now, and not a moment before: nobody's to read it off the chimp whether it gets there.)
                        k.bows(CHEER, 0.35, now);
                    } else {
                        v.does(Does::Falls { to: *stop }, clock);
                        k.fx.shake(now, 6.0, 0.4);
                        k.fx.sparks(now, out_at(HERE, 0.20), 26, side * 4.0, side * 0.15, ORANGE, 0.8, Layer::Over);
                        house.sound(Sound { name: "lost", loud: 1.0, pan: -0.2, cents: 0 });
                        let paid = if k.paid > 0 { "What the reels paid is yours." } else { "" };
                        self.words = Some(("The goldfish made it home.".into(), paid.into(), clock + 0.35, 1.75));
                    }
                    return false;
                }
                // (From here on `t` is since then.)
                if d.step == 4 && comes {
                    return t >= 0.70;
                }
                if d.step == 4 && t >= 2.0 {
                    self.comes_down(clock);
                    return true;
                }
                false
            }
            Beat::Lands { stop, paid, .. } => {
                let Some(v) = &self.voyage else { return true };
                let Does::Lands { long } = v.does else { return true };
                let t = (clock - v.since) as f32;
                if d.step == 0 && t >= long * 0.80 {
                    d.step = 1;
                    let ground = out_at(0.5, if *stop == 0 { 0.31 } else { 0.396 });
                    self.thud(k, ground, side * 1.0, THERE[*stop as usize].1, now);
                    k.fx.shake(now, if *stop == 0 { 5.0 } else { 9.0 }, 0.35);
                    house.sound(Sound { name: "touchdown", loud: 1.0, pan: 0.0, cents: 0 });
                    for i in 0..7u64 {
                        k.flights.push(Flight { from: out_at(0.36 + 0.28 * hash(i, 95), 0.80), to: lay.sum, since: clock + 0.03 * i as f64, long: 0.42, arch: 0.3 * hash(i, 96), what: Flies::Light(GOLD) });
                    }
                    if *stop > 0 {
                        self.flags |= 1 << stop;
                        k.say("TOUCHDOWN!", out_at(0.5, 0.86), 0.9, GOLD);
                    }
                    k.banks(*paid, 0.5);
                }
                if d.step == 1 && t >= long * 0.80 + if *stop == 0 { 0.45 } else { 1.05 } {
                    self.comes_down(clock);
                    return true;
                }
                false
            }
            Beat::Floats { at, .. } => {
                // (Bought, they aren't there yet.)
                let moons = self.reels.cells.iter().filter(|c| c.sym == MOON).count() as u32;
                if d.step == 0 && each(*at).any(|i| self.reels.cells[i].sym != MOON) {
                    let n = moons.min(at.count_ones());
                    if t >= 0.15 + 0.26 * n as f32
                        && let Some(i) = each(*at).find(|i| self.reels.cells[*i].sym != MOON)
                    {
                        self.reels.cells[i] = Cell { struck: Some(clock), ..Cell::of(MOON) };
                        self.moon(k, lay.at(i), side, now);
                        house.sound(Sound { name: "moon", loud: 1.0, pan: 0.0, cents: climb(n as usize) });
                        d.since = clock - (0.15 + 0.26 * n as f64);
                    }
                    return false;
                }
                if d.step == 0 {
                    (d.step, d.since) = (1, clock);
                    return false;
                }
                if d.step == 1 && t >= 0.45 {
                    d.step = 2;
                    k.asks();
                }
                k.answered() && more
            }
            Beat::Sky { sky, .. } => {
                let n = sky.iter().filter(|x| x.what != 0).count();
                while (d.step as usize) < n && t >= 1.00 + 0.18 * d.step as f32 {
                    let i = sky.iter().enumerate().filter(|(_, x)| x.what != 0).nth(d.step as usize).map_or(0, |x| x.0);
                    k.fx.sparks(now, lay.at(i), 9, side * 3.0, side * 0.13, PALE, 0.6, Layer::Over);
                    house.sound(Sound { name: "thing", loud: 0.8, pan: 0.0, cents: climb(d.step as usize) });
                    d.step += 1;
                    if d.step as usize == n {
                        k.counts(k.paid + k.won, 0.4);
                    }
                }
                t >= d.long
            }
            Beat::Drift { came, left, .. } => {
                let Some(f) = &mut self.floats else { return true };
                // (Each as it gets there, one after another.)
                let mut all: Vec<usize> = each(*came).collect();
                all.sort_by(|a, b| f.came[*a].total_cmp(&f.came[*b]));
                while let Some(i) = all.get(d.step as usize).copied().filter(|i| clock >= f.came[*i] + DRIFTS as f64 * 0.8) {
                    let gold = f.sky[i].what == GOLDEN;
                    let c = if gold { GOLD } else { CYAN };
                    k.fx.add(Bit { at: lay.at(i), size: (side * 0.6, side * 1.9), born: now, life: 0.45, cell: bit::RING, c, ..Default::default() });
                    k.fx.sparks(now, lay.at(i), if gold { 30 } else { 10 }, side * 3.6, side * 0.14, c, 0.6, Layer::Over);
                    house.sound(Sound { name: "thing", loud: 0.9, pan: (i / ROWS) as f32 / 4.0 * 0.8 - 0.4, cents: climb(d.step as usize) });
                    if gold {
                        house.sound(Sound { name: "hit", loud: 0.8, pan: 0.0, cents: 0 });
                        k.fx.shake(now, 8.0, 0.35);
                    }
                    if d.step == 0 {
                        f.left = (*left, clock);
                    }
                    d.step += 1;
                    if d.step as usize == all.len() {
                        k.won = f.sum();
                        k.counts(k.paid + k.won, 0.35);
                    }
                }
                if all.is_empty() && d.step == 0 && t >= f.looks.1 {
                    d.step = 1;
                    f.left = (*left, clock - 1.0);
                    house.sound(Sound { name: "nothing", loud: 0.6, pan: 0.0, cents: 0 });
                }
                t >= d.long
            }
            Beat::InLine { reels, rows, .. } => {
                if d.step == 0 && t >= 0.30 {
                    d.step = 1;
                    k.counts(k.paid + k.won, 0.45);
                    for i in (0..CELLS).filter(|i| reels >> (i / ROWS) & 1 == 1 || rows >> (i % ROWS) & 1 == 1) {
                        k.fx.sparks(now, lay.at(i), 8, side * 3.4, side * 0.14, GOLD, 0.6, Layer::Over);
                    }
                    k.say("x2", lay.reels.center(), 1.2, GOLD);
                }
                t >= d.long
            }
            Beat::Full { .. } => {
                if d.step == 0 && t >= 0.45 {
                    d.step = 1;
                    k.counts(k.paid + k.won, 0.8);
                    for i in 0..CELLS {
                        k.fx.sparks(now, lay.at(i), 8, side * 4.0, side * 0.15, GOLD, 0.8, Layer::Over);
                    }
                }
                t >= d.long
            }
            Beat::Comet { at, times, sky } => {
                let Some(f) = &mut self.floats else { return true };
                let Some(c) = &f.comet else { return true };
                let (n, hits, i) = (c.hops.len(), c.hits, *at as usize);
                while n > 1 && (d.step as usize) < n && t >= hop_at(d.step as usize, n) {
                    let last = d.step as usize == n - 1;
                    house.sound(Sound { name: if last { "marks" } else { "hop" }, loud: if last { 0.8 } else { 0.5 }, pan: (c.hops[d.step as usize] / ROWS) as f32 / 4.0 * 0.6 - 0.3, cents: climb((d.step as usize).min(9)) });
                    d.step += 1;
                }
                if d.step < 50 && t >= hits - 0.42 {
                    d.step = 50;
                    house.sound(Sound { name: "comet", loud: 1.0, pan: 0.3, cents: 0 });
                }
                if d.step == 50 && t >= hits {
                    d.step = 51;
                    f.worth(sky, |_| clock);
                    k.won = f.sum();
                    k.counts(k.paid + k.won, 0.6);
                    k.fx.strike(now, lay.at(i), side * 0.8, CYAN);
                    k.fx.flash(now, CYAN, 0.45, 0.45);
                    k.fx.shake(now, if *times >= 5 { 15.0 } else { 10.0 }, 0.5);
                    k.say(&format!("x{times}"), lay.at(i) - vec2(0.0, side * 0.2), if *times >= 5 { 1.5 } else { 1.1 }, GOLD);
                    house.sound(Sound { name: "hit", loud: 1.0, pan: 0.0, cents: 0 });
                    if *times >= 5 {
                        k.bows(CHEER, 0.4, now);
                    }
                }
                if t >= hits + 1.05 {
                    f_clear(&mut self.floats);
                    return true;
                }
                false
            }
            _ => t >= d.long,
        }
    }

    fn steps(&mut self, k: &mut Kit, dt: f32, now: f64, lay: &Lay, house: &mut dyn House) {
        let (clock, side, by) = (k.clock, lay.side(), dt * k.pace());
        let goes = |v: f32, on: bool, long: f32| if on { (v + by / long).min(1.0) } else { (v - by / long).max(0.0) };
        self.away = goes(self.away, self.up, 0.80);
        self.deep = goes(self.deep, self.seated, 1.40);
        // (It comes up as we get there; and goes with all the rest.)
        self.sun.1 = if self.seated { goes(self.sun.1, self.sun.0, 2.60) } else { self.sun.1.min(self.deep) };
        if self.away == 0.0 && self.voyage.as_ref().is_some_and(|v| v.over) {
            // (There's another red one, for the next time.)
            if self.voyage.take().is_some_and(|v| v.crafts.iter().any(|c| c.red)) {
                self.pad = clock;
            }
        }
        if self.deep == 0.0 && !self.seated {
            self.floats = None;
        }
        if k.still && (k.kept, k.play) != self.kept {
            self.remembers(k);
        }
        self.loose.retain(|l| clock - l.since < 2.2);
        if self.words.as_ref().is_some_and(|w| (clock - w.2) as f32 > w.3) {
            self.words = None;
        }
        self.level += (self.tank as f32 / RULES.tank as f32 - self.level) * (1.0 - (-6.0 * dt).exp());
        let ran: usize = self.drops.iter().filter(|x| clock >= **x).count();
        self.drops.retain(|x| clock < *x);
        if ran > 0 {
            self.tank = (self.tank + ran as u32).min(RULES.tank);
            self.poured = clock;
            k.fx.sparks(now, on(lay, pos2(GLASS.center().x, GLASS.top())), 8, side * 2.2, side * 0.11, ORANGE, 0.5, Layer::Over);
            house.sound(Sound { name: "fuel", loud: 0.7, pan: -0.4, cents: climb((self.tank / 2) as usize) });
        }
        for c in self.reels.lands(clock) {
            let pan = c as f32 / 4.0 * 0.8 - 0.4;
            house.sound(Sound { name: "land", loud: 0.7, pan, cents: c as i32 * 45 });
            for r in 0..ROWS {
                let i = c * ROWS + r;
                match self.reels.cells[i].sym {
                    ROCKET => {
                        house.sound(Sound { name: "rocket", loud: 0.7, pan, cents: 0 });
                        k.fx.sparks(now, lay.at(i), 12, side * 4.4, side * 0.16, ORANGE, 0.6, Layer::Board);
                        k.fx.shake(now, 2.5, 0.2);
                    }
                    MOON => {
                        let n = (0..REELS).filter(|x| self.reels.stands(*x) && self.reels.cells[x * ROWS..][..ROWS].iter().any(|s| s.sym == MOON)).count();
                        self.moon(k, lay.at(i), side * 0.75, now);
                        house.sound(Sound { name: "moon", loud: 0.85, pan, cents: climb(n.saturating_sub(1)) });
                        if n == 2 && c + 1 < REELS {
                            house.sound(Sound { name: "wait", loud: 0.8, pan: 0.0, cents: 0 });
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, _house: &mut dyn House) {
        self.backdrop(k, p, lay, hall, now);
        self.window(k, p, lay, now);
        self.frame(k, p, lay, now);
        // Its name, over the chimp.
        k.logo(p, lay, vec2(1_300.0, 622.0), lay.frame.right() - 316.0 * lay.k, PLACE.top / PLACE.him.y, now);
        self.chimp(k, p, lay, now);
        self.lifting(k, p, lay, now);
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        if let Some(t) = k.art.here("ways", How::AsItIs) {
            let size = fits(vec2(760.0, 760.0), vec2(r.width() * 0.86, r.height() * 0.50));
            let at = pos2(r.center().x, r.top() + r.height() * 0.330 + 3.0 * (now as f32 * 1.2 + way as f32).sin() * s);
            pic(p, t.id(), Rect::from_min_size(pos2(way as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)), at, size * (1.0 + 0.03 * hot), 0.0, ink(Color32::WHITE, a));
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(214, 224, 246));
        let twice = 1 + u32::from(self.hot == Some(true));
        let worth = RULES.worth[way];
        let x = |w: u32| if w % 100 == 0 { format!("{}x", commas((w / 100) as u64)) } else { format!("{}.{}x", w / 100, w % 100 / 10) };
        k.way(p, r, z, WAYS[way].0, &format!("{} to {}", x(worth[0].0 * twice), x(worth[worth.len() - 1].0 * twice)), "for each thing that floats in", WAYS[way].1, soft, a, house);
        // How wild it is: as many comets of three.
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            for j in 0..3 {
                let at = pos2(r.center().x + (j as f32 - 1.0) * 42.0 * z, r.top() + r.height() * 0.925);
                pic(p, t.id(), sixteenth(COMET), at, Vec2::splat(42.0 * z), 0.0, ink(if j <= way { Color32::WHITE } else { Color32::from_gray(80) }, a));
            }
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            pic(p, t.id(), sixteenth(CHUTE), r.center(), fits(Vec2::splat(512.0), r.size()), 0.06 * (now * 1.7).sin(), ink(Color32::WHITE, a));
        }
    }

    fn choices(&self, _k: &Kit, lay: &Lay) -> Option<Vec<Rect>> {
        // (How far out is asked on the cards.)
        if self.hot.is_some() {
            return None;
        }
        let r = lay.reels;
        let legs = self.asked.as_ref().map_or(0, |a| a.legs as usize + 1);
        Some((0..legs).map(|i| Rect::from_center_size(r.min + r.size() * vec2(HERE + APART * i as f32, 0.5), vec2(r.width() * 0.31, r.height()))).collect())
    }

    fn alone(&self, _k: &Kit) -> Option<(usize, f32)> {
        self.asked.is_some().then_some((0, ALONE))
    }

    fn button(&self, _k: &Kit) -> Option<(&'static str, usize)> {
        self.asked.is_some().then_some(("Land", 0))
    }

    fn seated(&self) -> bool {
        self.seated
    }

    fn music(&self) -> &'static str {
        if self.seated { "space" } else { "base" }
    }

    fn badge(&self, way: u8) -> usize {
        // (A golden rocket; the red one; the moon with the flag; and the Sun.)
        match way {
            1 => ROCKET as usize,
            2 => 10,
            3 => MOON as usize,
            4 => 15,
            _ => 0,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "A golden rocket in a win lifts off with as much again.",
            "Land it, or fly on. It's worth the same either way.",
            "Whatever happens, the goldfish comes home.",
            "Rockets that stay behind fill the red one's tank.",
            "Three moons, and everything floats.",
            "The next planet's a coin flip. One further pays 5x.",
            "The Sun is as far as it goes. It's still out there.",
            "The goldfish was a present.",
            "A full row up there is worth twice as much.",
        ]
    }
}

/// The comet's been, and what it's done stays.
fn f_clear(f: &mut Option<Floats>) {
    if let Some(f) = f {
        f.comet = None;
    }
}

impl Moon {
    /// The camera comes down again: this one's over.
    fn comes_down(&mut self, _clock: f64) {
        self.up = false;
        if let Some(v) = &mut self.voyage {
            v.over = true;
        }
    }

    /// A moon's come up: its light.
    fn moon(&self, k: &mut Kit, at: Pos2, size: f32, now: f64) {
        k.fx.add(Bit { at, size: (size * 0.6, size * 2.6), born: now, life: 0.5, cell: bit::RING, c: VIOLET, layer: Layer::Board, ..Default::default() });
        k.fx.sparks(now, at, 18, size * 5.4, size * 0.17, mix(VIOLET, PALE, 0.5), 0.7, Layer::Board);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::Show;
    use crate::{Film, Game, Is};

    /// Nobody's there to hear or see it.
    #[derive(Default)]
    struct Quiet(Vec<&'static str>);
    impl House for Quiet {
        fn film(&mut self, _name: &'static str) -> Option<Box<dyn Film>> {
            None
        }
        fn sound(&mut self, s: Sound) {
            self.0.push(s.name);
        }
        fn music(&mut self, _name: Option<&'static str>) {}
        fn font(&self, size: f32, _bold: bool) -> egui::FontId {
            egui::FontId::proportional(size)
        }
    }

    /// A flight that's asked where it goes, with the spins going by themselves or not, and tapped along to all the way or not: it, the clock, and who's listening.
    fn asked(alone: bool, taps: bool) -> (Show<Moon>, Lay, f64, Quiet) {
        let (mut g, lay, mut house) = (Show::<Moon>::new(), Lay::of(Rect::from_min_size(Pos2::ZERO, vec2(1288.0, 813.0)), &PLACE), Quiet::default());
        g.alone(alone);
        g.told([Beat::Lifts { at: 1 << 4, aboard: 100 }, Beat::Where { stop: 0, cargo: 100, legs: 2 }]);
        let mut now = 0.0;
        while g.is() != Is::Asks {
            now += 1.0 / 60.0;
            if taps {
                g.hurries();
            }
            g.steps(now, &lay, &mut house);
            assert!(now < 12.0, "nothing's asked");
        }
        (g, lay, now, house)
    }

    /// (Dec 27) The big button lands a flight. Not in its first half second (a press that was to hurry the reels isn't an answer), and only once.
    #[test]
    fn the_big_button_lands() {
        // (And who's been tapping along with the lift, to hurry it, has as long to see what's asked: half a second, whatever the clock's done meanwhile. Dec 29: it was a fifth of one.)
        for (taps, quick) in [(false, false), (true, false), (false, true), (true, true)] {
            let (mut g, lay, from, mut house) = asked(false, taps);
            g.sets(100, 0, 0, quick);
            let mut now = from;
            while now < from + 0.48 {
                assert_eq!(g.button(), None, "{:.2} s after it's asked", now - from);
                now += 1.0 / 60.0;
                g.steps(now, &lay, &mut house);
            }
            while now < from + 0.7 {
                now += 1.0 / 60.0;
                g.steps(now, &lay, &mut house);
            }
            assert_eq!((g.button(), g.is()), (Some(("Land", 0)), Is::Asks));
            Game::picks(&mut g, 0, &mut house);
            assert_eq!((g.said(), g.said(), g.button()), (Some(0), None, None));
            assert!(g.is() == Is::Going && house.0.contains(&"pick"));
        }
    }

    /// (Dec 29) The PC has something else to do just as it's asked, for a second or for ten. Nobody's seen the question meanwhile, and a tap out of that time doesn't answer it. (The flight landed before anybody had
    /// seen that it could go on.)
    #[test]
    fn a_tap_out_of_a_hitch_isnt_an_answer() {
        for (taps, gone) in [(false, 0.7), (true, 0.7), (true, 10.0)] {
            let (mut g, lay, from, mut house) = asked(false, taps);
            let back = from + gone;
            let mut now = back;
            g.steps(now, &lay, &mut house);
            // (The frame that took so long counts for a tenth of a second of it.)
            while now < back + 0.38 {
                assert_eq!(g.button(), None, "{:.2} s after they were gone for {gone} s", now - back);
                now += 1.0 / 60.0;
                g.steps(now, &lay, &mut house);
            }
            while now < back + 0.6 {
                now += 1.0 / 60.0;
                g.steps(now, &lay, &mut house);
            }
            assert_eq!((g.button(), g.is()), (Some(("Land", 0)), Is::Asks));
        }
    }

    /// (Dec 27) With the spins going by themselves a flight nobody says anything about lands after a while, or they'd all wait for it; and else it waits as long as it takes.
    #[test]
    fn a_flight_lands_by_itself_among_auto_spins() {
        for alone in [true, false] {
            let (mut g, lay, from, mut house) = asked(alone, false);
            let (mut now, mut said) = (from, None);
            while now < from + 60.0 && said.is_none() {
                now += 1.0 / 60.0;
                g.steps(now, &lay, &mut house);
                said = g.said();
            }
            assert_eq!(said, alone.then_some(0));
            if alone {
                assert!((ALONE - 0.1..ALONE + 0.3).contains(&((now - from) as f32)), "after {} s", now - from);
            }
        }
    }
}
