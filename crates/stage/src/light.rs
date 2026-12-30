//! Last Light, as it's seen: a wall of niches in a dark hall with a candle in each, and the Lamplighter, who lights one for every spin that comes to nothing.
//!
//! What it has in common with the other machines is in `kit.rs`; what's here is its own: the candles and what they light up, how a win gathers the light under it before it pays, the storm glass, the little
//! flame that gets out of its lantern, wildfire, the long night with its numbers, and the day that breaks at the end of it.

use std::collections::VecDeque;

use egui::epaint::Vertex;
use egui::{Color32, Context, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::light::{BLAZES, Beat, CELLS, HOTTEST, Heat, KINDS, LANTERN, Lights, Places, RULES, SIDE, Win, begins, each, lit, times, unpack};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{WHOLE, back, cover, goes, ink, light, mix, out, over, pic, pic4, quad, shines, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, uv};
use crate::kit::{BLINK, Cue, Board, Cell, Doing, Flies, Flight, Kit, Lay, Look, NOTHING, Place, Scene, climb, fits, hash, sixteenth};
use crate::num::commas;
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "plate" => kept("light/plate.webp"),
        "letters" => kept("light/letters.webp"),
        "symbols" => kept("light/symbols.webp"),
        "numbers" => kept("light/numbers.webp"),
        "titles" => kept("light/titles.webp"),
        "signs" => kept("light/signs.webp"),
        "niches" => kept("light/niches.webp"),
        "bits" => kept("light/bits.webp"),
        "frame" => kept("light/frame.webp"),
        "logo" => kept("light/logo.webp"),
        "ways" => kept("light/ways.webp"),
        "back" => kept("light/back.webp"),
        "back2" => kept("light/back2.webp"),
        "back3" => kept("light/back3.webp"),
        "back4" => kept("light/back4.webp"),
        "him" => kept("light/him.webp"),
        _ => return None,
    })
}

/// Its film.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("light/him.mp4"))
}

include!("../assets/light/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 208, 116);
const FLAME: Color32 = Color32::from_rgb(255, 160, 70);
const EMBER: Color32 = Color32::from_rgb(255, 98, 44);
const MOON: Color32 = Color32::from_rgb(142, 184, 255);
const VIOLET: Color32 = Color32::from_rgb(190, 112, 255);
const WAX: Color32 = Color32::from_rgb(255, 240, 216);
const SUN: Color32 = Color32::from_rgb(255, 226, 170);
const DAY: Color32 = Color32::from_rgb(255, 196, 124);
const NIGHT: Color32 = Color32::from_rgb(13, 14, 26);

/// The two lights of each thing: what it breaks into.
const GLOWS: [[Color32; 2]; KINDS] = [
    [Color32::from_rgb(196, 66, 34), Color32::from_rgb(255, 160, 84)],
    [Color32::from_rgb(168, 26, 40), GOLD],
    [Color32::from_rgb(54, 46, 88), Color32::from_rgb(178, 134, 255)],
    [Color32::from_rgb(168, 116, 42), GOLD],
    [Color32::from_rgb(146, 96, 42), FLAME],
    [Color32::from_rgb(128, 138, 156), Color32::from_rgb(134, 180, 255)],
    [Color32::from_rgb(112, 114, 122), Color32::from_rgb(112, 216, 255)],
];

/// In the sheet: a candle under storm glass; the candles, from the one that's out to the one that blazes; and what goes with the night.
const GLASS: usize = 7;
const CANDLE: usize = 8;
const TOWER: usize = 15;

/// In the picture of what else moves about: the little flame as it hops, runs and sleeps, the glass by itself, and the moon with its eyes open.
const HOPS: usize = 0;
const RUNS: usize = 1;
const SLEEPS: usize = 2;
const DOME: usize = 3;
const AWAKE: usize = 4;

fn sixth(i: usize) -> Rect {
    Rect::from_min_size(pos2((i % 3) as f32 / 3.0, (i / 3) as f32 / 2.0), vec2(1.0 / 3.0, 0.5)).shrink(1.0 / 1344.0)
}

include!("../assets/light/plate.rs");

/// Where things are in the frame's picture (and there's room under it, for what's won and for how many are lit).
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 1582.0, y: 1640.0 },
    window: Rect { min: Pos2 { x: 206.0, y: 214.0 }, max: Pos2 { x: 1375.0, y: 1383.0 } },
    cols: SIDE,
    rows: SIDE,
    sum: Pos2 { x: 860.0, y: 1534.0 },
    meter: Rect { min: Pos2 { x: 12.0, y: 1466.0 }, max: Pos2 { x: 456.0, y: 1602.0 } },
    him: Vec2 { x: 736.0, y: 1248.0 },
    top: 269.0,
    ends: 0.96,
    lap: 40.0,
    tall: 0.80,
    left: false,
};
/// How high the frame itself is, of that.
const FRAME: f32 = 1503.0;
/// Its moon, and how big that is; the wicks of the stubs that stand on its beam.
const MOON_AT: Vec2 = Vec2 { x: 790.0, y: 165.0 };
const MOON_R: f32 = 60.0;
const STUBS: [Vec2; 4] = [Vec2 { x: 101.0, y: 1335.0 }, Vec2 { x: 1477.0, y: 1348.0 }, Vec2 { x: 150.0, y: 1367.0 }, Vec2 { x: 1427.0, y: 1379.0 }];

/// Where the lantern is in the pictures of whoever carries it: as they stand there, and as the light leaves it, in each of their moods.
const LANTERN_AT: Vec2 = Vec2 { x: 0.31, y: 0.31 };
const HELD_UP: [Vec2; 3] = [Vec2 { x: 0.11, y: 0.33 }, Vec2 { x: 0.14, y: 0.33 }, Vec2 { x: 0.09, y: 0.39 }];
/// What they do.
const LIGHTS: usize = 0;
const CHEERS: usize = 1;

/// The opening of a niche, in its picture: the inner edge of its arch, from the ledge up to its point (how far out from the middle, and how far down; of the niche).
#[cfg(test)]
const ARCH: [(f32, f32); 11] =
    [(0.455, 0.93), (0.455, 0.486), (0.454, 0.370), (0.447, 0.312), (0.430, 0.266), (0.393, 0.217), (0.345, 0.177), (0.294, 0.142), (0.233, 0.116), (0.154, 0.090), (0.0, 0.053)];
/// The ledge of a niche, that all of it stands on: how far under its middle (of its height).
const LEDGE: f32 = 0.416;
/// How each thing stands there, whole in its arch and in the middle of it: how big its picture is (of the niche's side); how far under that picture's middle its foot is (of the picture); and where it touches
/// the ledge (how far from its middle, and how wide; of the picture).
const LIES: [[f32; 4]; KINDS] = [
    [0.74, 0.496, -0.268, 0.20],
    [0.74, 0.436, 0.0, 0.72],
    [0.73, 0.490, -0.05, 0.40],
    [0.74, 0.480, -0.193, 0.28],
    [0.74, 0.492, 0.0, 0.48],
    [0.72, 0.486, 0.0, 0.46],
    [0.72, 0.473, 0.0, 0.56],
];

/// The three ways through the night, as they're said.
const WAYS: [(&str, &str); 3] = [("The candelabra", "A long and patient night."), ("The torch", "Held high, all the way."), ("The match", "Short, and very bright.")];

/// As a win gathers its light: when the first of it leaves, how long each flies, and how far apart they are at the most.
const LEAVES: f32 = 0.26;
const FLIES: f32 = 0.25;
const APART: f32 = 0.075;

/// As day breaks: how long nobody breathes, when the first of what the light falls on turns, and how far apart they are.
const HUSH: f32 = 0.34;
const TURNS: f32 = 0.92;
const NEXT: f32 = 0.090;

/// What a win comes to, as it's counted over it.
#[derive(Clone, Copy)]
struct Tally {
    at: Places,
    pays: u32,
    /// Times what, so far; and when that last grew.
    times: u32,
    grew: f64,
    /// In the night: the niche its number comes from, and from when till when.
    comes: Option<(usize, f64, f64)>,
}

/// A light under a win, on its way into it.
#[derive(Clone, Copy)]
struct Gathers {
    win: usize,
    cell: usize,
    adds: u32,
    leaves: f32,
    comes: f32,
    left: bool,
    come: bool,
}

/// The little flame, out of its lantern: from where to where, since when, for how long.
#[derive(Clone, Copy)]
struct Imp {
    from: Pos2,
    to: Pos2,
    since: f64,
    long: f32,
    home: bool,
}

pub struct LastLight {
    board: Board,
    /// How each candle burns; and how high it's seen to, on its way there.
    lights: Lights,
    flame: [f32; CELLS],
    /// When each last flared up; and when it last went out.
    flared: [f64; CELLS],
    died: [f64; CELLS],
    /// How many are lit, as it's said; and since when.
    said: (u32, f64),
    /// What the machine kept for me, as it was last looked at.
    kept: u64,
    /// There's glass over them: whether, whether this spin has said so, and how much of it is seen.
    glass: bool,
    told: bool,
    dome: f32,
    /// What each niche is worth in the night, and when it last doubled.
    heat: Heat,
    hotter: [f64; CELLS],
    /// Which spin of the night it is, of how many.
    night: Option<(u32, u32)>,
    /// The night's been asked for, with these candles (none: they were bought, and whether hot).
    asked: Option<(Option<Lights>, bool)>,
    /// How bright the hall is, and how far into the night we are, as it's seen.
    bright: f32,
    deep: f32,
    tallies: Vec<Tally>,
    gathers: Vec<Gathers>,
    /// How many of its lights have come in this spin.
    notes: usize,
    imp: Option<Imp>,
    /// All of them duck, since then: something's coming.
    ducked: f64,
    /// The moon's eyes are open till then; and how far.
    awake: f64,
    eyes: f32,
    /// Day's broken; how much of it there is, as it's seen; and where its first light fell, and when.
    day: bool,
    morning: f32,
    ray: Option<(Places, f64)>,
}

/// The middle of these.
fn middle(lay: &Lay, at: Places) -> Pos2 {
    let n = at.count_ones().max(1) as f32;
    (each(at).map(|i| lay.at(i).to_vec2()).fold(Vec2::ZERO, |a, b| a + b) / n).to_pos2()
}

/// Where what lies in a niche is, `big` times as big as it is there: it grows from its foot up.
fn lies(lay: &Lay, i: usize, sym: usize, big: f32) -> (Pos2, f32) {
    let size = lay.side() * LIES[sym][0] * big;
    (lay.at(i) + vec2(0.0, LEDGE * lay.cell.y - size * LIES[sym][1]), size)
}

/// Where a niche's candle is, in the corner of its ledge, how big its picture, and where its flame burns.
fn stands(lay: &Lay, i: usize) -> (Pos2, f32) {
    let side = lay.side();
    (lay.at(i) + vec2(-0.335, 0.205) * side, side * 0.46)
}
fn burns(lay: &Lay, i: usize) -> Pos2 {
    lay.at(i) + vec2(-0.351, 0.200) * lay.side()
}

/// How far down a candle's picture its wick is: what's over that sways, what's under it stands.
const WICK: f32 = 0.586;

/// Part of a picture from `top` down to `foot` (parts of `uv`), swaying more the higher up it is: about `at` (the middle of the whole picture), `tall` times as high over its wick as it's painted.
#[allow(clippy::too_many_arguments)]
fn sways(m: &mut Mesh, uv: Rect, across: (f32, f32), (top, foot): (f32, f32), at: Pos2, size: f32, tall: f32, (now, from): (f32, f32), wild: f32, c: Color32) {
    const N: usize = 7;
    let r = Rect::from_center_size(at, Vec2::splat(size));
    let first = m.vertices.len() as u32;
    let lean = 0.045 * (now * 1.7 + from).sin() + 0.022 * (now * 4.3 + from * 2.3).sin();
    let rows = N + usize::from(foot > WICK);
    for j in 0..=rows {
        let v = if j > N { foot } else { top + (WICK - top) * j as f32 / N as f32 };
        let h = ((WICK - v) / WICK).max(0.0);
        let x = size * wild * (lean * h.powf(1.4) + 0.020 * (h * 6.0 - now * 9.0 + from).sin() * h);
        let y = if j > N { r.top() + size * foot } else { r.top() + size * (WICK - (WICK - v) * tall) };
        for a in [across.0, across.1] {
            m.vertices.push(Vertex { pos: pos2(r.left() + size * a + x, y), uv: pos2(uv.left() + uv.width() * a, uv.top() + uv.height() * v), color: c });
        }
    }
    for j in 0..rows as u32 {
        let i = first + j * 2;
        m.indices.extend_from_slice(&[i, i + 1, i + 3, i, i + 3, i + 2]);
    }
}

/// A niche's picture: which of the four, whichever way round, dark or by candlelight.
fn niche(i: usize, lit: bool) -> Rect {
    let (c, r) = (i / SIDE, i % SIDE);
    let x = ((c + r * 2 + r / 2) % 4) as f32 / 4.0;
    let y = if lit { 0.5 } else { 0.0 };
    let (dx, dy) = (0.6 / 1920.0, 0.6 / 960.0);
    let (a, b) = (x + dx, x + 0.25 - dx);
    let (a, b) = if hash(i as u64, 11) < 0.5 { (a, b) } else { (b, a) };
    Rect { min: pos2(a, y + dy), max: pos2(b, y + 0.5 - dy) }
}

/// How a niche glows, as often as its number has doubled.
fn hot(heat: u8) -> Color32 {
    [FLAME, FLAME, Color32::from_rgb(255, 138, 48), Color32::from_rgb(255, 104, 40), Color32::from_rgb(255, 70, 40), Color32::from_rgb(255, 48, 84), VIOLET, Color32::from_rgb(255, 236, 170)][heat.min(HOTTEST) as usize]
}

/// How a flame flickers: about 1, never the same as the next one's.
fn flicker(i: usize, now: f64) -> f32 {
    let (t, f) = (now as f32, hash(i as u64, 21) * 40.0);
    let dip = (t * 0.9 + f * 1.7).sin().max(0.0).powi(12) * (t * 31.0 + f).sin();
    1.0 + 0.05 * (t * 8.3 + f).sin() + 0.04 * (t * 13.9 + f * 1.3).sin() - 0.10 * dip.abs()
}

impl LastLight {
    /// Where the light comes from: the lantern, held up or as they stand there.
    fn lantern(&self, k: &Kit, lay: &Lay, up: bool) -> Pos2 {
        match lay.him {
            Some(r) => r.min + r.size() * if up { HELD_UP[k.actor.mood.min(2)] } else { LANTERN_AT },
            None => pos2(lay.frame.right() - 60.0 * lay.k, lay.reels.top() + lay.reels.height() * 0.3),
        }
    }

    /// How brightly a niche is lit, 0 to 1: by its candle, as high as that's seen to burn.
    fn glow(&self, i: usize, clock: f64, now: f64) -> f32 {
        let f = self.flame[i].clamp(0.0, 3.0);
        let by = [0.0, 0.55, 0.80, 1.0, 1.0];
        let low = f as usize;
        let l = by[low] + (by[low + 1] - by[low]) * f.fract();
        (l * flicker(i, now) * self.ducks(clock) + 0.5 * self.flares(i, clock) * f.min(1.0)).min(1.0)
    }

    /// How high they all burn, of how high they would: they duck before something big.
    fn ducks(&self, clock: f64) -> f32 {
        1.0 - 0.68 * (over((clock - self.ducked) as f32, 0.0, 0.42) * std::f32::consts::PI).sin()
    }

    /// How much of its last flare there still is.
    fn flares(&self, i: usize, clock: f64) -> f32 {
        let t = (clock - self.flared[i]) as f32;
        if t < 0.0 { 0.0 } else { over(t, 0.0, 0.06) * (1.0 - over(t, 0.06, 0.50)).powi(2) }
    }

    /// A candle burns that high from now on, with what's to be seen of it.
    fn lights_up(&mut self, k: &mut Kit, i: usize, to: u8, now: f64, lay: &Lay) {
        let (at, side) = (burns(lay, i), lay.side());
        let was = self.lights[i];
        self.lights[i] = to;
        self.flared[i] = k.clock;
        k.fx.add(Bit { at, size: (side * 0.25, side * if was == 0 { 1.5 } else { 1.1 }), born: now, life: 0.42, cell: bit::RING, c: FLAME, a: 0.75, layer: Layer::Board, ..Default::default() });
        k.fx.add(Bit { at, size: (side * 1.6, side * 0.9), born: now, life: 0.34, cell: bit::SOFT, c: GOLD, a: 0.85, layer: Layer::Board, ..Default::default() });
        k.fx.sparks(now, at, 9 + 4 * to as usize, side * 2.8, side * 0.085, mix(FLAME, GOLD, 0.5), 0.75, Layer::Board);
        let n = lit(&self.lights);
        if n != self.said.0 {
            self.said = (n, k.clock);
        }
    }

    /// One goes out: a wisp of smoke.
    fn dies(&mut self, k: &mut Kit, i: usize, now: f64, lay: &Lay) {
        let (at, side) = (burns(lay, i), lay.side());
        self.died[i] = k.clock;
        k.fx.add(Bit { at, size: (side * 0.5, side * 0.1), born: now, life: 0.16, cell: bit::SOFT, c: WAX, a: 0.8, layer: Layer::Board, ..Default::default() });
        for j in 0..4u8 {
            let (x, t) = (k.fx.dice().range(-0.12, 0.12), k.fx.dice().range(0.0, 6.0));
            let born = now + j as f64 * 0.09;
            k.fx.add(Bit { at: at + vec2(x * 0.3 * side, 0.0), vel: vec2(x * side * 1.2, -side * (0.55 + 0.12 * j as f32)), drag: 0.5, size: (side * 0.10, side * 0.44), turn: t, spin: 0.7, born, life: 0.95, cell: bit::SMOKE + j % 3, c: Color32::from_rgb(148, 150, 168), a: 0.34, light: false, layer: Layer::Board, ..Default::default() });
        }
    }

    /// A number's doubled (or it's there for the first time).
    fn heats(&mut self, k: &mut Kit, i: usize, to: u8, now: f64, lay: &Lay) {
        if to <= self.heat[i] {
            return;
        }
        let (at, side) = (lay.at(i), lay.side());
        self.heat[i] = to;
        (self.hotter[i], self.flared[i]) = (k.clock, k.clock);
        self.lights[i] = (to + 1).min(BLAZES);
        let c = hot(to);
        k.fx.add(Bit { at, size: (side * 0.6, side * 1.7), born: now, life: 0.40, cell: bit::RING, c, a: 0.85, layer: Layer::Board, ..Default::default() });
        k.fx.sparks(now, at + vec2(side * 0.25, side * 0.3), 6 + to as usize * 2, side * 3.4, side * 0.10, c, 0.6, Layer::Board);
    }

    /// What's to be counted over these wins. When the last of it is in (seconds from now).
    fn counts(&mut self, k: &Kit, wins: &[Win]) -> f32 {
        (self.tallies, self.gathers) = (Vec::new(), Vec::new());
        let mut by = 0.0f32;
        for (n, w) in wins.iter().enumerate().filter(|(_, w)| w.times > 1) {
            let mut t = Tally { at: w.at, pays: w.pays, times: 1, grew: k.clock, comes: None };
            if self.night.is_some() {
                // The highest number under it is the one that counts: it comes by itself.
                let from = each(w.at).max_by_key(|i| self.heat[*i]).unwrap_or(0);
                t.comes = Some((from, k.clock + LEAVES as f64, k.clock + (LEAVES + 0.30) as f64));
                self.gathers.push(Gathers { win: self.tallies.len(), cell: from, adds: w.times - 1, leaves: LEAVES, comes: LEAVES + 0.30, left: false, come: false });
                by = by.max(LEAVES + 0.30);
            } else {
                // Every candle under it sends its light, the small ones first.
                let mut all: Vec<usize> = each(w.at).filter(|i| self.lights[*i] > 0).collect();
                all.sort_by_key(|i| (self.lights[*i], *i));
                let apart = (0.60 / all.len().max(1) as f32).min(APART);
                for (j, i) in all.iter().enumerate() {
                    let leaves = LEAVES + j as f32 * apart + n as f32 * 0.02;
                    self.gathers.push(Gathers { win: self.tallies.len(), cell: *i, adds: self.lights[*i] as u32, leaves, comes: leaves + FLIES, left: false, come: false });
                    by = by.max(leaves + FLIES);
                }
            }
            self.tallies.push(t);
        }
        by
    }

    /// The light under a win goes into it, one after another.
    fn gather(&mut self, k: &mut Kit, t: f32, now: f64, lay: &Lay, house: &mut dyn House) {
        let side = lay.side();
        for n in 0..self.gathers.len() {
            let g = self.gathers[n];
            let to = middle(lay, self.tallies[g.win].at) + vec2(0.0, side * 0.30);
            if !g.left && t >= g.leaves {
                self.gathers[n].left = true;
                self.flared[g.cell] = k.clock;
                if self.night.is_none() {
                    let from = burns(lay, g.cell);
                    k.flights.push(Flight { from, to, since: k.clock, long: g.comes - g.leaves, arch: 0.35, what: Flies::Light(mix(FLAME, GOLD, 0.4)) });
                    k.fx.sparks(now, from, 5 + 3 * g.adds as usize, side * 2.6, side * 0.08, GOLD, 0.5, Layer::Board);
                } else {
                    house.sound(Sound { name: "rises", loud: 0.8, pan: 0.0, cents: 0 });
                }
            }
            if !g.come && t >= g.comes {
                self.gathers[n].come = true;
                let y = &mut self.tallies[g.win];
                (y.times, y.grew) = (y.times + g.adds, k.clock);
                // (The last of them with the most to it; what they came to stays readable.)
                let last = self.gathers.iter().all(|g| g.come);
                let (big, a) = if last { (1.9, 0.75) } else { (1.0, 0.30) };
                k.fx.add(Bit { at: to, size: (side * 0.6, side * big), born: now, life: if last { 0.36 } else { 0.18 }, cell: bit::RING, c: GOLD, a, ..Default::default() });
                if self.night.is_none() {
                    house.sound(Sound { name: "glow", loud: 0.75, pan: 0.0, cents: climb(self.notes) });
                    self.notes += 1;
                } else {
                    house.sound(Sound { name: "slam", loud: 0.7, pan: 0.0, cents: climb(self.heat[g.cell] as usize) / 3 });
                    k.fx.shake(now, 3.0, 0.2);
                }
            }
        }
    }

    /// They all break, and what they came to is said.
    fn breaks(&mut self, k: &mut Kit, wins: &[Win], now: f64, lay: &Lay, house: &mut dyn House) -> Places {
        let side = lay.side();
        let mut gone: Places = 0;
        for w in wins {
            gone |= w.at;
            let won = w.pays as u64 * w.times as u64;
            // (The more times over, the bigger.)
            let over: Vec<Pos2> = each(w.at).map(|i| lay.at(i)).collect();
            k.tells(won, &over, middle(lay, w.at), 0.70 + (w.times as f32).ln() * 0.11, 0.0, lay);
            k.won += won;
        }
        for i in each(gone) {
            let sym = (self.board.cells[i].sym as usize).min(KINDS - 1);
            self.board.cells[i] = NOTHING;
            k.fx.smash(now, lay.at(i), side * 0.46, GLOWS[sym], 7);
            k.ghosts.push((lies(lay, i, sym, 1.0).0, sym, now));
        }
        (self.tallies, self.gathers) = (Vec::new(), Vec::new());
        k.counts(k.paid + k.won, 0.35);
        let glad = wins.iter().map(|w| w.times).max().unwrap_or(1);
        k.fx.shake(now, 1.5 + k.chain as f32 + (glad as f32).sqrt(), 0.22);
        house.sound(Sound { name: "burst", loud: 0.9, pan: 0.0, cents: climb(k.chain.saturating_sub(1)) / 2 });
        if glad >= 8 {
            k.fx.flash(now, GOLD, 0.18, 0.25);
            house.sound(Sound { name: "slam", loud: 0.85, pan: 0.0, cents: 0 });
        }
        // Whoever stands there is glad of it too, if it's worth that.
        if k.won >= 1_500 && k.actor.mood == 1 {
            k.glad(CHEERS, 0.9, now);
        }
        gone
    }

    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let area = lay.area;
        let (Some(fx), Some(back)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let r = Rect::from_center_size(area.center(), area.size() * 1.03).translate(hall + vec2((now * 0.09).sin() as f32 * area.width() * 0.006, (now * 0.071).cos() as f32 * area.height() * 0.005));
        let part = cover(vec2(16.0, 9.0), r, (0.5, 0.5));
        pic(p, back.id(), part, r.center(), r.size(), 0.0, Color32::WHITE);
        let waves = 1.0 + 0.03 * (now as f32 * 2.3).sin() + 0.02 * (now as f32 * 5.9).sin();
        for (name, a) in [("back2", self.bright * waves), ("back3", self.deep), ("back4", smooth(self.morning, 0.0, 1.0))] {
            if let Some(t) = k.art.here(name, How::AsItIs).filter(|_| a > 0.004) {
                pic(p, t.id(), part, r.center(), r.size(), 0.0, ink(Color32::WHITE, a));
            }
        }
        if self.morning > 0.01 {
            self.daylight(k, p, lay, (r, part), fx.id(), now);
        }
        // What comes off the wall of candles.
        let c = mix(mix(FLAME, EMBER, 0.7 * self.deep), SUN, 0.8 * self.morning);
        pic(p, fx.id(), uv(bit::SOFT), lay.reels.center(), lay.reels.size() * vec2(2.3, 1.7), 0.0, light(c, (0.05 + 0.20 * self.bright + 0.10 * self.deep) * waves));
        // Dust in the dark, and sparks going up as it's lit.
        let warm = self.bright.max(self.deep);
        let mut m = Mesh::with_texture(fx.id());
        let warmer = k.airs.go("sparks", now, warm as f64);
        for i in 0..44u64 {
            let t = (now * (0.010 + 0.012 * hash(i, 1) as f64) + warmer * 0.05 * hash(i, 1) as f64 + hash(i, 2) as f64).fract() as f32;
            let x = area.left() + area.width() * (hash(i, 3) + 0.025 * ((now * 0.4) as f32 + i as f32).sin());
            let y = area.bottom() - area.height() * t * 1.05;
            let a = (0.5 + 0.5 * ((now * 1.3) as f32 + i as f32 * 2.1).sin()) * (1.0 - t).sqrt() * (0.25 + 0.6 * warm);
            quad(&mut m, uv(bit::SPARK), pos2(x, y), Vec2::splat(area.height() * (0.006 + 0.012 * hash(i, 4))), 0.0, light(mix(MOON, if i % 3 == 0 { EMBER } else { GOLD }, warm * 1.4), a));
        }
        p.add(Shape::mesh(m));
    }

    /// The day: the sun stands in the great window, and the wall stands before it: it comes round that on all sides, and in at the windows over the stairs. (`hall`: where its picture is,
    /// and which part of that.)
    fn daylight(&self, k: &Kit, p: &Painter, lay: &Lay, (hall, part): (Rect, Rect), fx: egui::TextureId, now: f64) {
        let m = smooth(self.morning, 0.0, 1.0);
        if let Some(t) = k.art.here("back4", How::AsItIs) {
            pic(p, t.id(), part, hall.center(), hall.size(), 0.0, light(SUN, 0.30 * m));
        }
        let (sun, high) = (lay.frame.center() - vec2(0.0, lay.frame.height() * 0.08), lay.frame.height());
        pic(p, fx, uv(bit::SOFT), sun, vec2(lay.frame.width() * 2.1, high * 1.9), 0.0, light(DAY, 0.62 * m));
        for (turn, size, a) in [(0.020, 3.1, 0.30), (-0.013, 2.5, 0.22)] {
            pic(p, fx, uv(bit::RAYS), sun, Vec2::splat(high * size), (now * turn) as f32, light(SUN, a * m));
        }
        // (Where they come in and where they fall, in the hall's picture; how wide at both ends; how bright.)
        let at = |(x, y): (f32, f32)| hall.min + vec2((x - part.min.x) / part.width(), (y - part.min.y) / part.height()) * hall.size();
        const BEAMS: [((f32, f32), (f32, f32), f32, f32, f32); 6] = [
            ((0.918, 0.27), (0.760, 1.04), 0.026, 0.120, 0.40),
            ((0.930, 0.24), (0.860, 1.04), 0.020, 0.080, 0.30),
            ((0.780, -0.03), (0.665, 1.02), 0.030, 0.085, 0.24),
            ((0.082, 0.27), (0.240, 1.04), 0.026, 0.120, 0.40),
            ((0.070, 0.24), (0.140, 1.04), 0.020, 0.080, 0.30),
            ((0.220, -0.03), (0.335, 1.02), 0.030, 0.085, 0.24),
        ];
        const N: usize = 8;
        let mut beams = Mesh::with_texture(fx);
        let (white, wide) = (uv(bit::DOT).center(), hall.width() / part.width());
        for (i, (from, to, narrow, broad, a)) in BEAMS.into_iter().enumerate() {
            let (from, to, first) = (at(from), at(to), beams.vertices.len() as u32);
            let breath = 0.84 + 0.16 * (now as f32 * 0.6 + i as f32 * 1.7).sin();
            for j in 0..=N {
                let x = j as f32 / N as f32;
                let soft = (x * std::f32::consts::PI).sin().powf(1.3) * a * breath * m;
                for (end, w, a) in [(from, narrow, soft), (to, broad, 0.22 * soft)] {
                    beams.vertices.push(Vertex { pos: end + vec2((x - 0.5) * w * wide, 0.0), uv: white, color: light(SUN, a) });
                }
            }
            for j in 0..N as u32 {
                let v = first + j * 2;
                beams.indices.extend_from_slice(&[v, v + 1, v + 3, v, v + 3, v + 2]);
            }
        }
        p.add(Shape::mesh(beams));
    }

    /// The wall: its niches, what lies in them, and their candles.
    fn wall(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(white), Some(walls), Some(bits)) =
            (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White), k.art.here("niches", How::AsItIs), k.art.here("bits", How::AsItIs))
        else {
            return;
        };
        let (r, side, clock) = (lay.reels, lay.side(), k.clock);
        let ground = r.expand(10.0 * lay.k);
        p.rect_filled(ground, 0.0, Color32::from_rgb(9, 11, 18));
        let clip = p.with_clip_rect(ground.intersect(p.clip_rect()));
        let (wins, dusk) = (self.board.lit(), self.board.dusk(clock));
        // (How light one place of the wall is, and what's in it.)
        let day = |i: usize| if self.board.cells[i].lit.is_none() { 1.0 - 0.45 * dusk } else { 1.0 };
        let gray = |a: f32| Color32::from_gray((255.0 * a.clamp(0.0, 1.0)) as u8);
        let glow: [f32; CELLS] = std::array::from_fn(|i| self.glow(i, clock, now));

        // The niches, each as light as its candle makes it.
        let (mut stone, mut glows) = (Mesh::with_texture(walls.id()), Mesh::with_texture(fx.id()));
        for i in 0..CELLS {
            let (at, l) = (lay.at(i), glow[i]);
            let dim = day(i);
            let size = lay.cell * 1.004;
            quad(&mut stone, niche(i, false), at, size, 0.0, gray((0.62 + 0.38 * l) * dim));
            if l > 0.01 {
                quad(&mut stone, niche(i, true), at, size, 0.0, ink(gray(dim), l));
            }
            let f = self.flame[i];
            if f > 0.02 {
                let a = (0.16 + 0.09 * f) * f.min(1.0) * flicker(i, now) * self.ducks(clock) + 0.45 * self.flares(i, clock);
                quad(&mut glows, uv(bit::SOFT), burns(lay, i), Vec2::splat(side * (0.95 + 0.22 * f)), 0.0, light(FLAME, a * dim));
            }
            if self.heat[i] > 0 {
                let new = 1.0 - over((clock - self.hotter[i]) as f32, 0.0, 0.6);
                let a = (0.10 + 0.075 * self.heat[i] as f32) * (0.85 + 0.15 * (now as f32 * 2.3 + hash(i as u64, 9) * 6.0).sin()) + 0.5 * new;
                quad(&mut glows, uv(bit::SOFT), at + vec2(0.0, side * 0.06), size * 1.55, 0.0, light(hot(self.heat[i]), a * dim));
            }
        }
        clip.add(Shape::mesh(stone));
        clip.add(Shape::mesh(glows));
        // The shade of the beam on them.
        let shade = Rect::from_min_size(ground.min, vec2(ground.width(), r.height() * 0.05));
        pic4(&clip, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), shade, [ink(Color32::BLACK, 0.55), ink(Color32::BLACK, 0.55), Color32::TRANSPARENT, Color32::TRANSPARENT]);
        k.fx.draw(&clip, fx.id(), Layer::Under, now);

        // What lies in them.
        let (mut under, mut all, mut whites) = (Mesh::with_texture(fx.id()), Mesh::with_texture(syms.id()), Mesh::with_texture(white.id()));
        for (i, c) in self.board.cells.iter().enumerate() {
            if c.gone {
                continue;
            }
            let (y, squash) = c.off(clock, 1.0);
            if !(-1.4..=SIDE as f32 + 0.4).contains(&(y + (i % SIDE) as f32)) {
                continue;
            }
            let sym = (c.sym as usize).min(KINDS - 1);
            let (mut grown, mut turn, mut bright, mut dim) = (1.0f32, 0.0f32, 0.0f32, 0.86 + 0.14 * glow[i]);
            let breath = (now as f32 * 1.9 + i as f32 * 0.7).sin();
            if c.out.is_none() && y > -0.5 {
                // What it stands on is dark under it, the more the nearer it is.
                let ([size, _, x, wide], near) = (LIES[sym], 1.0 - 2.0 * y.abs().min(0.5));
                let at = lay.at(i) + vec2(side * size * x, LEDGE * lay.cell.y);
                quad(&mut under, uv(bit::SOFT), at, vec2(side * size * (wide + 0.22), side * 0.15), 0.0, ink(Color32::BLACK, 0.55 * near));
                quad(&mut under, uv(bit::SOFT), at, vec2(side * size * (wide + 0.04), side * 0.075), 0.0, ink(Color32::BLACK, 0.75 * near));
            }
            if let Some(since) = c.lit {
                let t = (clock - since) as f32;
                grown = 1.0 + 0.08 * back(over(t, 0.0, 0.22));
                turn = 0.06 * (t * 22.0).sin() * (1.0 - over(t, 0.1, 0.42));
                bright = 0.75 * (1.0 - over(t, 0.0, 0.20)) + 0.10 + 0.08 * (now as f32 * 9.0).sin();
                dim = 1.0;
                quad(&mut under, uv(bit::SOFT), lay.at(i), Vec2::splat(side * 1.7), 0.0, light(GLOWS[sym][1], 0.75 * over(t, 0.0, 0.12)));
            } else if let Some(since) = c.struck.filter(|_| !wins) {
                // It was something else a moment ago.
                let t = (clock - since) as f32;
                grown = 1.0 + 0.16 * (1.0 - back(over(t, 0.0, 0.30)));
                bright = 0.95 * (1.0 - over(t, 0.0, 0.34));
                dim = 1.0;
                quad(&mut under, uv(bit::SOFT), lay.at(i), Vec2::splat(side * 1.6), 0.0, light(SUN, 0.42 + 0.40 * (1.0 - over(t, 0.0, 0.4))));
            } else {
                dim *= 1.0 - 0.58 * dusk;
            }
            // (It gives as it lands, from its foot up too.)
            let (at, big) = lies(lay, i, sym, grown);
            let at = at + vec2(0.0, y * lay.cell.y + big * (1.0 - squash.y) * LIES[sym][1]);
            if c.sym == LANTERN && c.out.is_none() {
                quad(&mut under, uv(bit::SOFT), at + vec2(0.0, side * 0.12), Vec2::splat(side * 0.95), 0.0, light(FLAME, (0.20 + 0.05 * breath) * dim));
            }
            let size = vec2(big * squash.x, big * squash.y);
            quad(&mut all, sixteenth(sym), at, size, turn, gray(dim));
            // Now and then one of them catches the light.
            let gleam = ((now * 0.14 + hash(i as u64, 40) as f64).fract() as f32 - 0.94) / 0.06;
            if gleam > 0.0 && !wins && c.out.is_none() {
                bright = bright.max(0.15 * (gleam * std::f32::consts::PI).sin());
            }
            if bright > 0.0 {
                shines(&mut all, &mut whites, sixteenth(sym), at, size, turn, bright);
            }
        }
        for (at, sym, since) in &k.ghosts {
            let u = over((now - since) as f32, 0.0, 0.17);
            goes(&mut all, sixteenth(*sym), *at, Vec2::splat(side * LIES[*sym][0] * (1.08 + 0.55 * out(u))), 0.0, 1.0 - u);
        }
        for m in [under, all, whites] {
            if !m.is_empty() {
                clip.add(Shape::mesh(m));
            }
        }
        self.rims(&clip, lay, clock, fx.id());
        self.candles(k, &clip, lay, now, dusk, [syms.id(), fx.id(), bits.id()]);
        self.sunlight(k, &clip, lay, fx.id(), now);

        // What each niche is worth in the night, in its corner.
        for i in (0..CELLS).filter(|i| self.heat[*i] > 0) {
            let n = times(self.heat[i]);
            let comes = self.tallies.iter().any(|y| y.comes.is_some_and(|(from, at, _)| from == i && clock >= at));
            let t = (clock - self.hotter[i]) as f32;
            let text = format!("x{n}");
            let high = side * if n >= 100 { 0.25 } else { 0.30 } * (1.0 + 0.9 * (1.0 - back(over(t, 0.0, 0.30))));
            let wide = k.glyphs.wide(&text, high);
            let at = lay.at(i) + vec2(side * 0.455 - wide / 2.0, side * 0.335);
            pic(&clip, fx.id(), uv(bit::SOFT), at, vec2(wide * 1.9, high * 2.4), 0.0, ink(Color32::BLACK, 0.70));
            k.number(&clip, &text, at, high, if comes { 0.25 } else { day(i) });
        }
        k.fx.draw(&clip, fx.id(), Layer::Board, now);
    }

    /// A line of light round each win: it's one thing, and there it ends.
    fn rims(&self, p: &Painter, lay: &Lay, clock: f64, fx: egui::TextureId) {
        let lit = |c: i32, r: i32| {
            let n = SIDE as i32;
            ((0..n).contains(&c) && (0..n).contains(&r)).then(|| &self.board.cells[(c * n + r) as usize]).filter(|x| x.lit.is_some()).map(|x| x.sym)
        };
        let (half, wide) = (lay.cell * 0.5, (lay.side() * 0.022).max(1.2));
        let (mut glow, mut line) = (Mesh::with_texture(fx), Vec::new());
        for i in 0..CELLS {
            let Some(since) = self.board.cells[i].lit else { continue };
            let a = over((clock - since) as f32, 0.04, 0.20);
            let (c, r, sym) = ((i / SIDE) as i32, (i % SIDE) as i32, Some(self.board.cells[i].sym));
            for (dc, dr) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                if lit(c + dc, r + dr) == sym {
                    continue;
                }
                let (out, along) = (vec2(dc as f32, dr as f32), vec2(dr.abs() as f32, dc.abs() as f32));
                let mid = lay.at(i) + out * (half - Vec2::splat(wide * 0.5));
                let size = along * lay.cell + out.abs() * wide;
                quad(&mut glow, uv(bit::SOFT), mid, along * lay.cell * 1.30 + out.abs() * lay.side() * 0.34, 0.0, light(FLAME, 0.60 * a));
                line.push(Shape::rect_filled(Rect::from_center_size(mid, size), 0.0, ink(GOLD, a)));
            }
        }
        if !glow.is_empty() {
            p.add(Shape::mesh(glow));
            p.extend(line);
        }
    }

    /// The first light of the day, down the wall from the moon's place to where it falls, with dust in it.
    fn sunlight(&self, k: &Kit, p: &Painter, lay: &Lay, fx: egui::TextureId, now: f64) {
        let Some((at, since)) = self.ray else { return };
        let t = (k.clock - since) as f32;
        let a = over(t, 0.0, 0.16) * (1.0 - smooth(t, 1.5, 2.9));
        if a <= 0.0 {
            return;
        }
        let on = each(at).map(|i| Rect::from_center_size(lay.at(i), lay.cell)).reduce(|a, b| a.union(b)).unwrap_or(lay.reels);
        let (from, side) = (pos2(lay.frame.left() + MOON_AT.x * lay.k, lay.reels.top() - lay.side() * 0.35), lay.side());
        // (It comes down in no time, and it's soft at both its sides.)
        let down = out(over(t, 0.0, 0.22));
        const N: usize = 14;
        let mut m = Mesh::with_texture(fx);
        let white = uv(bit::DOT).center();
        for j in 0..=N {
            let x = j as f32 / N as f32;
            let soft = (x * std::f32::consts::PI).sin().powf(0.75) * (0.82 + 0.18 * (now as f32 * 1.1 + x * 11.0).sin());
            let top = from + vec2((x - 0.5) * side * 0.9, 0.0);
            let foot = top + (pos2(on.left() - side * 0.10 + (on.width() + side * 0.20) * x, on.bottom() + side * 0.05) - top) * down;
            for (pos, a) in [(top, 0.62 * a * soft), (foot, 0.30 * a * soft)] {
                m.vertices.push(Vertex { pos, uv: white, color: light(SUN, a) });
            }
        }
        for j in 0..N as u32 {
            m.indices.extend_from_slice(&[j * 2, j * 2 + 1, j * 2 + 3, j * 2, j * 2 + 3, j * 2 + 2]);
        }
        p.add(Shape::mesh(m));
        // Dust, turning over in it.
        let mut m = Mesh::with_texture(fx);
        for i in 0..26u64 {
            let (u, v) = ((hash(i, 81) as f64 + now * (0.03 + 0.05 * hash(i, 82) as f64)).fract() as f32, hash(i, 83));
            let top = from + vec2((v - 0.5) * side * 0.9, 0.0);
            let foot = pos2(on.left() + on.width() * v, on.bottom());
            let at = top + (foot - top) * u * down + vec2(side * 0.06 * (now as f32 * 1.3 + i as f32).sin(), 0.0);
            let glint = 0.4 + 0.6 * (now as f32 * 2.6 + i as f32 * 1.9).sin().abs();
            quad(&mut m, uv(bit::SPARK), at, Vec2::splat(side * (0.05 + 0.07 * hash(i, 84))), 0.0, light(WAX, a * glint));
        }
        p.add(Shape::mesh(m));
    }

    /// Those places, from the one that's worth the most on out.
    fn from_the_top(&self, lay: &Lay, at: Places) -> Vec<usize> {
        let mut all: Vec<usize> = each(at).collect();
        let Some(top) = all.iter().copied().rev().max_by_key(|i| self.heat[*i]) else { return all };
        all.sort_by_key(|i| (lay.at(*i) - lay.at(top)).length_sq() as u32);
        all
    }

    /// The candles, before what lies there; with storm glass over those that burn.
    fn candles(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64, dusk: f32, [syms, fx, bits]: [egui::TextureId; 3]) {
        let clock = k.clock;
        let (mut feet, mut wax, mut domes) = (Mesh::with_texture(fx), Mesh::with_texture(syms), Mesh::with_texture(bits));
        for i in 0..CELLS {
            let ((at, size), f, from) = (stands(lay, i), self.flame[i], hash(i as u64, 31) * 20.0);
            let dim = if self.board.cells[i].lit.is_none() { 1.0 - 0.45 * dusk } else { 1.0 };
            quad(&mut feet, uv(bit::SOFT), at + vec2(0.0, size * 0.42), vec2(size * 0.85, size * 0.26), 0.0, ink(Color32::BLACK, 0.60));
            let gray = |c: Color32| mix(Color32::BLACK, c, dim);
            let flare = self.flares(i, clock);
            // (Two of them as it's on its way from one height to the next: the wax is the same in both, and the higher flame grows out of the lower one.)
            let (low, up) = ((f.max(0.0) as usize).min(3), f.max(0.0).fract());
            let t = now as f32;
            let tall = |n: usize| if n == 0 { 1.0 } else { flicker(i, now) * (1.0 + 0.45 * flare) * self.ducks(clock) };
            if up < 0.995 || low == 3 {
                let smoke = low == 0;
                // (One that's just gone out smokes the more.)
                let new = 1.0 - over((clock - self.died[i]) as f32, 0.3, 2.6);
                let c = if smoke { mix(Color32::from_rgb(140, 142, 160), Color32::WHITE, 0.7 * new) } else { Color32::WHITE };
                sways(&mut wax, sixteenth(CANDLE + low), (0.0, 1.0), (0.0, 1.0), at, size, tall(low), (if smoke { t * 0.35 } else { t }, from), if smoke { 1.6 + 0.9 * new } else { 1.0 }, gray(c));
            }
            if up > 0.005 && low < 3 {
                let grows = if low == 0 { 0.25 + 0.75 * up } else { 0.62 + 0.38 * up };
                sways(&mut wax, sixteenth(CANDLE + low + 1), (0.0, 1.0), (0.0, 1.0), at, size, tall(low + 1) * grows, (t, from), 1.0, ink(gray(Color32::WHITE), smooth(up, 0.0, 0.8)));
            }
            // The glass comes down over it.
            let g = self.dome * f.clamp(0.0, 1.0);
            if g > 0.01 {
                let down = 1.0 - out(over(g, 0.0, 0.9));
                quad(&mut domes, sixth(DOME), at + vec2(0.0, -size * (0.015 + 0.75 * down)), Vec2::splat(size * 0.93), 0.0, ink(gray(Color32::WHITE), g));
            }
        }
        for m in [feet, wax, domes] {
            if !m.is_empty() {
                p.add(Shape::mesh(m));
            }
        }
    }

    /// What a win comes to, as its light goes into it.
    fn tells(&self, k: &Kit, p: &Painter, lay: &Lay) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (side, clock) = (lay.side(), k.clock);
        // How much each candle adds, over it as its light leaves.
        for g in self.gathers.iter().filter(|g| g.left && self.night.is_none()) {
            let t = (clock - self.flared[g.cell]) as f32;
            let a = 1.0 - over(t, 0.30, 0.55);
            if a > 0.0 {
                let at = burns(lay, g.cell) - vec2(-side * 0.02, side * (0.16 + 0.20 * out(over(t, 0.0, 0.4))));
                k.number(p, &format!("+{}", g.adds), at, side * 0.24 * back(over(t, 0.0, 0.16)), a);
            }
        }
        for y in &self.tallies {
            let text = commas(k.chips(y.pays as u64));
            let (mid, tall) = k.fitted(lay, &text, middle(lay, y.at), side * 0.46);
            let first = self.gathers.first().map_or(0.0, |g| g.leaves);
            let begun = (clock - y.grew) as f32;
            let a = if y.times > 1 { 1.0 } else { over(begun, first - 0.14, first + 0.02) };
            if a <= 0.0 {
                continue;
            }
            pic(p, fx.id(), uv(bit::SOFT), mid, vec2(side * 3.0, side * 2.1), 0.0, ink(Color32::BLACK, 0.72 * a));
            k.number(p, &text, mid - vec2(0.0, side * 0.24), tall, a);
            let pop = 1.0 + 0.55 * (1.0 - over(begun, 0.0, 0.20)).powi(2);
            let high = side * (0.50 + 0.05 * (y.times as f32).ln()).min(0.80);
            match y.comes {
                Some((from, a0, a1)) if clock < a1 => {
                    // Its number's on its way.
                    let u = smooth(clock as f32 - a0 as f32, 0.0, (a1 - a0) as f32);
                    if clock >= a0 {
                        let n = format!("x{}", times(self.heat[from]));
                        let at = lay.at(from) + vec2(side * 0.28, side * 0.33);
                        let to = mid + vec2(0.0, side * 0.32);
                        k.number(p, &n, at + (to - at) * u - vec2(0.0, side * 0.5 * (u * std::f32::consts::PI).sin()), side * 0.30 + (high - side * 0.30) * u, 1.0);
                    }
                }
                _ if y.times > 1 => {
                    pic(p, fx.id(), uv(bit::SOFT), mid + vec2(0.0, side * 0.32), Vec2::splat(side * 1.7), 0.0, light(FLAME, 0.30 + 0.5 * (pop - 1.0)));
                    k.number(p, &format!("x{}", y.times), mid + vec2(0.0, side * 0.32), high * pop, 1.0);
                }
                _ => {}
            }
        }
    }

    /// The frame, with the moon in it and the stubs on it: they burn as there are more in the hall that do.
    fn frame(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(f), Some(syms), Some(bits)) = (k.art.here("fx", How::AsItIs), k.art.here("frame", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("bits", How::AsItIs)) else { return };
        let r = Rect::from_min_size(lay.frame.min, vec2(lay.frame.width(), FRAME * lay.k));
        let by = mix(mix(mix(Color32::from_rgb(158, 168, 200), Color32::WHITE, self.bright), Color32::from_rgb(255, 216, 204), self.deep), Color32::from_rgb(255, 246, 228), self.morning);
        pic(p, f.id(), WHOLE, r.center(), r.size(), 0.0, by);
        let at = lay.frame.min + MOON_AT * lay.k;
        let big = MOON_R * 2.0 * lay.k;
        if self.morning > 0.01 {
            // It's the sun now.
            let m = self.morning;
            pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(big * 8.5 * out(m)), now as f32 * 0.12, light(SUN, 0.55 * m));
            pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(big * 6.0 * out(m)), now as f32 * -0.17, light(GOLD, 0.40 * m));
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 5.0), 0.0, light(SUN, 0.80 * m));
        }
        if self.eyes > 0.01 {
            let e = self.eyes;
            pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(big * 5.0 * e), now as f32 * 0.25, light(GOLD, 0.35 * e));
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 3.6), 0.0, light(GOLD, 0.55 * e));
            pic(p, bits.id(), sixth(AWAKE), at, Vec2::splat(big * (1.02 + 0.40 * back(e))), 0.0, ink(Color32::WHITE, (e * 3.0).min(1.0)));
        } else {
            // (It breathes in its sleep.)
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 2.4), 0.0, light(GOLD, 0.10 + 0.05 * (now as f32 * 0.9).sin()));
        }
        let (mut m, mut glow) = (Mesh::with_texture(syms.id()), Mesh::with_texture(fx.id()));
        let all = lit(&self.lights);
        for (n, at) in STUBS.into_iter().enumerate() {
            if self.night.is_none() && all < [6, 12, 18, 24][n] {
                continue;
            }
            let at = lay.frame.min + at * lay.k;
            let size = 210.0 * lay.k;
            quad(&mut glow, uv(bit::SOFT), at - vec2(0.0, size * 0.1), Vec2::splat(size * 1.6), 0.0, light(FLAME, 0.34 * flicker(40 + n, now)));
            // (The flame of a small candle, without the candle.)
            sways(&mut m, sixteenth(CANDLE + 1), (0.32, 0.615), (0.36, WICK), at + vec2(size * 0.035, size * (0.5 - WICK)), size, flicker(40 + n, now), (now as f32, n as f32 * 3.0), 1.0, Color32::WHITE);
        }
        for m in [glow, m] {
            if !m.is_empty() {
                p.add(Shape::mesh(m));
            }
        }
    }

    fn himself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let foot = pos2(r.left() + r.width() * 0.555, r.bottom() - r.height() * 0.025);
        pic(p, fx.id(), uv(bit::SOFT), pos2(r.left() + r.width() * 0.24, r.top() + r.height() * 0.33), Vec2::splat(r.width() * 1.25), 0.0, light(mix(FLAME, GOLD, 0.4), 0.26 * flicker(50, now)));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.80, r.width() * 0.14), 0.0, ink(Color32::BLACK, 0.75));
        let by = mix(mix(Color32::from_rgb(214, 218, 236), Color32::WHITE, self.bright.max(self.deep)), Color32::from_rgb(255, 244, 226), self.morning);
        if k.actor.draws(p, r, now, by) {
            return;
        }
        // (No film here: they stand still, but for their breath.)
        let Some(t) = k.art.here("him", How::AsItIs) else { return };
        let size = vec2(r.width(), r.height() * (1.0 + 0.004 * (now as f32 * 1.6).sin()));
        pic(p, t.id(), WHOLE, pos2(r.center().x, r.bottom() - size.y / 2.0), size, 0.0, by);
    }

    /// The little flame, on its way from one candle to the next.
    fn little(&self, k: &Kit, p: &Painter, lay: &Lay) {
        let (Some(i), Some(fx), Some(bits)) = (self.imp, k.art.here("fx", How::AsItIs), k.art.here("bits", How::AsItIs)) else { return };
        let side = lay.side();
        let u = over((k.clock - i.since) as f32, 0.0, i.long);
        let (go, e) = (i.to - i.from, u * u * (3.0 - 2.0 * u) * 0.5 + u * 0.5);
        let arch = side * (0.45 + 0.10 * go.length() / side).min(1.1);
        let at = i.from + go * e - vec2(0.0, arch * (u * std::f32::consts::PI).sin() + side * 0.12);
        // (Long as it goes, flat as it comes down; and it runs the way it's going.)
        let flat = 0.22 * over(u, 0.86, 1.0) + 0.12 * (1.0 - over(u, 0.0, 0.15));
        let far = go.x.abs() > side * 0.6;
        let part = sixth(if far { RUNS } else { HOPS });
        let part = if far && go.x > 0.0 { Rect { min: pos2(part.max.x, part.min.y), max: pos2(part.min.x, part.max.y) } } else { part };
        let big = side * 0.66 * if i.home { 1.0 - 0.75 * over(u, 0.6, 1.0) } else { over(u, 0.0, 0.10).max(0.6) };
        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 2.4), 0.0, light(FLAME, 0.75));
        pic(p, bits.id(), part, at + vec2(0.0, big * flat * 0.5), vec2(big * (1.0 + flat), big * (1.0 - flat)), 0.10 * (k.clock as f32 * 17.0).sin(), Color32::WHITE);
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        pyr_poker::casino::show::light::pack(&self.lights)
    }

    /// The hall's as the machine kept it for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = k.kept;
        self.lights = unpack(k.kept).unwrap_or_default();
        self.said = (lit(&self.lights), k.clock);
    }

    /// The night's wave of numbers, or of light: which niches, from the bottom up.
    fn rising() -> impl Iterator<Item = usize> {
        (0..SIDE).rev().flat_map(|r| (0..SIDE).map(move |c| c * SIDE + r))
    }
}

impl Scene for LastLight {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/light/numbers.json"),
        titles: include_str!("../assets/light/titles.json"),
        plate: Some(SLAB),
        letters: Some(("letters", include_str!("../assets/light/letters.json"))),
        signs: include_str!("../assets/light/signs.json"),
        signed: &["WILDFIRE!", "LAST SPIN", "THE LONG NIGHT", "ALL LIT!", "+3 SPINS", "DAWN!"],
        gold: GOLD,
        night: NIGHT,
        lights: [GOLD, FLAME, EMBER, VIOLET, Color32::from_rgb(255, 232, 160)],
        sign: 2,
        asks: "What will you carry through it? Each way is worth the same.",
        home: "Your little flame came home with",
    };
    const CAST: Cast = Cast {
        film: "him",
        pieces: include_str!("../assets/light/him.json"),
        moods: &[
            Mood { stands: "stands1", into: &[None, Some("1to2"), None], sways: 0.0 },
            Mood { stands: "stands2", into: &[Some("2to1"), None, Some("2to3")], sways: 0.0 },
            Mood { stands: "stands3", into: &[Some("3to1"), None, None], sways: 0.0 },
        ],
        acts: &[Act(&["lights1", "lights2", "lights3"]), Act(&["lights1", "cheers", "lights3"])],
        joy: Some(CHEERS),
    };

    fn new() -> LastLight {
        // (Something to look at before the first spin.)
        let show: [u8; CELLS] = std::array::from_fn(|i| if i == 12 { LANTERN } else { ((hash(i as u64, 5) * 7.0) as u8).min(6) });
        LastLight {
            board: Board::new(SIDE, SIDE, |i| show[i]),
            lights: [0; CELLS],
            flame: [0.0; CELLS],
            flared: [-10.0; CELLS],
            died: [-10.0; CELLS],
            said: (0, -10.0),
            kept: 0,
            glass: false,
            told: false,
            dome: 0.0,
            heat: [0; CELLS],
            hotter: [-10.0; CELLS],
            night: None,
            asked: None,
            bright: 0.0,
            deep: 0.0,
            tallies: Vec::new(),
            gathers: Vec::new(),
            notes: 0,
            imp: None,
            ducked: -10.0,
            awake: -10.0,
            eyes: 0.0,
            day: false,
            morning: 0.0,
            ray: None,
        }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Light(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        Lay::of(area, &PLACE).past_the_meter()
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 0.88 * dots * 4.0) as u32).clamp(256, 2048);
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.04 * dots) as u32;
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "niches", How::AsItIs, ((lay.side() * dots * 4.0) as u32).clamp(256, 1_920)),
            a.pic(ctx, "bits", How::AsItIs, ((lay.side() * 0.70 * dots * 3.0) as u32).clamp(256, 1_344)),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.6 * dots) as u32).min(1_300)),
            a.pic(ctx, "ways", How::AsItIs, ((area.height() * 1.5 * dots) as u32).min(2_280)),
            a.pic(ctx, "back", How::AsItIs, sky),
        ];
        // (The hall by candlelight, and by night: they're there by the time they're seen. They come up slowly, over what's sharp already, so they needn't be as big.)
        if lit(&self.lights) > 0 || self.bright > 0.0 {
            a.pic(ctx, "back2", How::AsItIs, sky.min(1_920));
        }
        if self.asked.is_some() || self.night.is_some() || self.deep > 0.0 {
            a.pic(ctx, "back3", How::AsItIs, sky.min(1_920));
        }
        if self.night.is_some() || self.morning > 0.0 {
            a.pic(ctx, "back4", How::AsItIs, sky.min(1_920));
        }
        if k.actor.filmless() {
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.6 * dots) as u32).min(736));
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        if self.night.take().is_some() {
            house.music(Some("hall"));
        }
        (self.asked, self.day, self.ray) = (None, false, None);
        (self.heat, self.told, self.notes) = ([0; CELLS], false, 0);
        (self.tallies, self.gathers) = (Vec::new(), Vec::new());
        self.remembers(k);
        if spun {
            self.board.leaves(k.clock);
            house.sound(Sound { name: "spin", loud: 0.7, pan: 0.0, cents: 0 });
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        self.board.back(k.clock);
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        if self.night.is_some() {
            self.leaves(k, false, house);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        match beat {
            Beat::Glass => {
                self.told = true;
                if std::mem::replace(&mut self.glass, true) {
                    return 0.0;
                }
                if lit(&self.lights) > 0 {
                    house.sound(Sound { name: "glass", loud: 0.8, pan: 0.0, cents: 0 });
                }
                0.12
            }
            Beat::Fresh { grid } => {
                k.fresh();
                self.glass = self.told && self.night.is_none();
                (self.tallies, self.gathers) = (Vec::new(), Vec::new());
                let from = if self.board.cells.iter().any(|c| c.out.is_some()) { self.board.left_by().max(since) } else { since };
                self.board.drops(grid, from, |_| 0.0) + (from - since) as f32
            }
            Beat::Burst { wins, .. } | Beat::Burn { wins, .. } => {
                for i in wins.iter().flat_map(|w| each(w.at)) {
                    self.board.cells[i].lit = Some(since);
                }
                k.chain += 1;
                house.sound(Sound { name: "win", loud: 0.85, pan: 0.0, cents: climb(k.chain - 1) });
                // (With nothing under it to count it's over sooner.)
                let by = self.counts(k, wins);
                if by > 0.0 { by + 0.36 } else { 0.44 }
            }
            Beat::Fall { grid } => self.board.falls(grid, since),
            Beat::Over { paid } => {
                // (Day breaks after the last of the night's spins, whatever it's come to.)
                if self.night.is_some_and(|(n, of)| n == of) && !matches!(next.front(), Some(Beat::More { .. })) {
                    self.day = true;
                    house.music(Some("hall"));
                }
                if *paid == 0 {
                    0.10
                } else {
                    k.banks(*paid, 0.2);
                    0.30
                }
            }
            Beat::Lit { .. } | Beat::Flares { .. } => f32::INFINITY,
            Beat::Wildfire { .. } => {
                k.actor.feels(1);
                self.ducked = since;
                house.sound(Sound { name: "wildfire", loud: 1.0, pan: 0.0, cents: 0 });
                2.05
            }
            Beat::AllLit => {
                k.actor.feels(1);
                (self.awake, self.said) = (since + 3.0, (CELLS as u32, since));
                k.say("ALL LIT!", lay.reels.center(), 1.2, GOLD);
                k.fx.flash(now, GOLD, 0.35, 0.5);
                k.fx.shake(now, 8.0, 0.6);
                house.sound(Sound { name: "alllit", loud: 1.0, pan: 0.0, cents: 0 });
                1.9
            }
            Beat::Night { lights } => {
                self.asked = Some((Some(*lights), false));
                house.sound(Sound { name: "night", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::Bought { hot } => {
                self.asked = Some((None, *hot));
                self.awake = since + 3.0;
                house.sound(Sound { name: "night", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::In { spins, .. } => {
                (self.night, self.asked, self.glass) = (Some((0, *spins)), None, false);
                house.music(Some("night"));
                2.0
            }
            Beat::Spin { n, of } => {
                self.board.leaves(since);
                k.fresh();
                k.counts_from(k.paid);
                self.night = Some((*n, *of));
                self.said = (*n, since);
                self.notes = 0;
                house.sound(Sound { name: "spin", loud: 0.55, pan: 0.0, cents: 0 });
                if n == of {
                    k.say("LAST SPIN", lay.reels.center(), 1.0, GOLD);
                    house.sound(Sound { name: "last", loud: 0.9, pan: 0.0, cents: 0 });
                    1.0
                } else {
                    0.16
                }
            }
            Beat::Dawn { .. } => {
                // They all duck; and it's quiet.
                self.ducked = since;
                house.music(None);
                house.sound(Sound { name: "dawn", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::More { at, spins } => {
                if let Some(n) = &mut self.night {
                    n.1 += spins;
                }
                let (i, side) = (*at as usize, lay.side());
                k.fx.smash(now, lay.at(i), side * 0.9, [VIOLET, GOLD], 16);
                k.fx.flash(now, VIOLET, 0.25, 0.4);
                k.say(&format!("+{spins} SPINS"), lay.reels.center(), 1.15, GOLD);
                house.sound(Sound { name: "more", loud: 1.0, pan: 0.0, cents: 0 });
                1.2
            }
            Beat::Most => {
                k.most(RULES.most);
                0.4
            }
        }
    }

    fn does(&self, _k: &Kit, beat: &Beat) -> Option<Cue> {
        match beat {
            // (The lantern's on its way up already as the last of an empty spin lands.)
            Beat::Lit { .. } | Beat::Flares { .. } => Some(Cue { act: LIGHTS, after: 0.0, waited: BLINK }),
            Beat::AllLit => Some(Cue { act: CHEERS, after: 0.95, waited: 0.0 }),
            Beat::Dawn { .. } => Some(Cue { act: CHEERS, after: HUSH, waited: 0.0 }),
            _ => None,
        }
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Glass | Beat::Over { .. } => 0.10,
            Beat::Fresh { .. } | Beat::Flares { .. } => 0.9,
            Beat::Lit { .. } => 0.45,
            Beat::Burst { .. } => 0.6,
            Beat::Burn { .. } => 1.1,
            Beat::Fall { .. } => 0.5,
            Beat::Wildfire { .. } => 2.05,
            Beat::AllLit => 1.9,
            Beat::Night { .. } | Beat::Bought { .. } => f32::INFINITY,
            Beat::In { .. } => 2.0,
            Beat::Spin { n, of } => if n == of { 1.0 } else { 0.16 },
            Beat::Dawn { at, .. } => TURNS + at.count_ones() as f32 * NEXT + 0.24,
            Beat::More { .. } => 1.2,
            Beat::Most => 0.4,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Burst { wins, lights } => {
                self.gather(k, t, now, lay, house);
                if d.step == 0 && t >= d.long {
                    d.step = 1;
                    let gone = self.breaks(k, wins, now, lay, house);
                    // What burned under it goes out; or, under glass, a step down.
                    let (mut dead, mut lower) = (0, 0);
                    let under: Vec<usize> = each(gone).filter(|i| self.lights[*i] > 0).collect();
                    for i in under {
                        if lights[i] == 0 {
                            self.dies(k, i, now, lay);
                            dead += 1;
                        } else {
                            k.fx.sparks(now, burns(lay, i), 4, side * 1.6, side * 0.07, FLAME, 0.4, Layer::Board);
                            lower += 1;
                        }
                    }
                    self.lights = *lights;
                    if dead + lower > 0 {
                        self.said = (lit(lights), k.clock);
                    }
                    if dead > 0 {
                        house.sound(Sound { name: "snuff", loud: 0.7, pan: 0.0, cents: 0 });
                    }
                    if lower > 0 {
                        house.sound(Sound { name: "clink", loud: 0.7, pan: 0.0, cents: 0 });
                    }
                }
                t >= d.long + 0.15
            }
            Beat::Burn { wins, heat } => {
                self.gather(k, t, now, lay, house);
                if d.step == 0 && t >= d.long {
                    d.step = 1;
                    self.breaks(k, wins, now, lay, house);
                }
                // And then every number under it doubles.
                let all: Vec<usize> = Self::rising().filter(|i| heat[*i] > self.heat[*i]).collect();
                if d.step >= 1 && !all.is_empty() {
                    let mut most = 0;
                    while d.step >= 1 && t >= d.long + 0.08 + d.step as f32 * 0.03 {
                        let Some(i) = Self::rising().find(|i| heat[*i] > self.heat[*i]) else { break };
                        self.heats(k, i, heat[i], now, lay);
                        most = most.max(heat[i]);
                        d.step += 1;
                    }
                    if most > 0 {
                        house.sound(Sound { name: "double", loud: 0.75, pan: 0.0, cents: climb(most as usize - 1) });
                    }
                    return false;
                }
                t >= d.long + 0.15 && all.is_empty()
            }
            Beat::Lit { cells, higher, out: ran, lights } => {
                if d.step == 0 {
                    // (As the lantern's held up.)
                    if k.waits(now) {
                        return false;
                    }
                    (d.step, d.since) = (1, k.clock);
                    let from = self.lantern(k, lay, k.did(0.45, now));
                    k.fx.sparks(now, from, 10, side * 3.0, side * 0.10, GOLD, 0.5, Layer::Over);
                    if *ran {
                        self.imp = Some(Imp { from, to: burns(lay, cells[0] as usize), since: k.clock, long: 0.42, home: false });
                        house.sound(Sound { name: "giggle", loud: 0.9, pan: 0.3, cents: 0 });
                    } else {
                        for (n, i) in cells.iter().enumerate() {
                            k.flights.push(Flight { from, to: burns(lay, *i as usize), since: k.clock, long: 0.34 + 0.10 * n as f32, arch: 0.7 + 0.5 * n as f32, what: Flies::Light(mix(FLAME, GOLD, 0.5)) });
                        }
                    }
                    return false;
                }
                // When each of them is there.
                let at = |n: usize| if *ran { 0.42 + n as f32 * 0.27 } else { 0.34 + n as f32 * 0.10 };
                while (d.step as usize) <= cells.len() && t >= at(d.step as usize - 1) {
                    let (n, i) = (d.step as usize - 1, cells[d.step as usize - 1] as usize);
                    self.lights_up(k, i, 1, now, lay);
                    let all = lit(&self.lights) as usize;
                    house.sound(Sound { name: "lit", loud: 0.8, pan: (i / SIDE) as f32 / 4.0 * 0.7 - 0.35, cents: climb(all.saturating_sub(1) * 9 / (CELLS - 1)) });
                    if n == 0 {
                        if let Some(h) = higher {
                            let h = *h as usize;
                            self.lights_up(k, h, lights[h], now, lay);
                            house.sound(Sound { name: "flare", loud: 0.6, pan: (h / SIDE) as f32 / 4.0 * 0.7 - 0.35, cents: if lights[h] == BLAZES { 300 } else { 0 } });
                        }
                    }
                    if *ran {
                        // On to the next, or home.
                        let from = burns(lay, i);
                        k.fx.sparks(now, from, 14, side * 3.4, side * 0.10, GOLD, 0.6, Layer::Board);
                        self.imp = Some(match cells.get(n + 1) {
                            Some(j) => Imp { from, to: burns(lay, *j as usize), since: k.clock, long: 0.27, home: false },
                            None => Imp { from, to: self.lantern(k, lay, false), since: k.clock, long: 0.55, home: true },
                        });
                        house.sound(Sound { name: "hop", loud: 0.7, pan: 0.0, cents: climb(n) });
                    }
                    d.step += 1;
                }
                (d.step as usize) > cells.len() && t >= at(cells.len() - 1) + if more { 0.22 } else { 0.10 }
            }
            Beat::Wildfire { from, lights } => {
                let from = *from as usize;
                let far = |i: usize| ((i / SIDE) as f32 - (from / SIDE) as f32).hypot((i % SIDE) as f32 - (from % SIDE) as f32);
                if d.step == 0 && t >= 0.34 {
                    d.step = 1;
                    k.say("WILDFIRE!", lay.reels.center(), 1.2, EMBER);
                    k.fx.shake(now, 12.0, 0.9);
                    k.fx.flash(now, EMBER, 0.35, 0.45);
                    let at = burns(lay, from);
                    k.fx.add(Bit { at, size: (side * 0.8, side * 11.0), born: now, life: 0.95, cell: bit::RING, c: EMBER, a: 0.9, layer: Layer::Board, ..Default::default() });
                }
                if d.step >= 1 {
                    for i in 0..CELLS {
                        if self.flared[i] < d.since + 0.3 && t >= 0.36 + far(i) * 0.13 {
                            let new = self.lights[i] == 0;
                            self.lights_up(k, i, lights[i], now, lay);
                            k.fx.smash(now, burns(lay, i), side * 0.34, [EMBER, GOLD], 4);
                            if new {
                                house.sound(Sound { name: "lit", loud: 0.8, pan: (i / SIDE) as f32 / 4.0 * 0.7 - 0.35, cents: climb(d.step as usize - 1) });
                                d.step += 1;
                            }
                        }
                    }
                }
                t >= d.long
            }
            Beat::AllLit => {
                // Light goes over all of them, once and again.
                while (d.step as usize) < CELLS * 2 && t >= 0.10 + d.step as f32 * 0.022 {
                    if let Some(i) = Self::rising().nth(d.step as usize % CELLS) {
                        self.flared[i] = k.clock;
                        if d.step.is_multiple_of(3) {
                            k.fx.sparks(now, burns(lay, i), 7, side * 3.6, side * 0.10, GOLD, 0.7, Layer::Board);
                        }
                    }
                    d.step += 1;
                }
                t >= d.long
            }
            Beat::Night { .. } | Beat::Bought { .. } => {
                if d.step == 0 && t >= 0.35 {
                    d.step = 1;
                    k.asks();
                }
                // (It's over once it's picked, and what comes of that has come.)
                k.answered() && more
            }
            Beat::In { heat, .. } => {
                if d.step == 0 {
                    d.step = 1;
                    k.cards_down();
                    self.board.leaves(k.clock);
                    self.heat = [0; CELLS];
                    k.fx.flash(now, EMBER, 0.6, 0.6);
                    k.fx.shake(now, 12.0, 0.8);
                    house.sound(Sound { name: "begins", loud: 1.0, pan: 0.0, cents: 0 });
                }
                // Every candle burns, and every number's there, from the bottom up.
                while (d.step as usize) <= CELLS && t >= 0.55 + d.step as f32 * 0.040 {
                    if let Some(i) = Self::rising().nth(d.step as usize - 1) {
                        if heat[i] > 0 {
                            self.heats(k, i, heat[i], now, lay);
                        } else {
                            self.lights_up(k, i, 1, now, lay);
                        }
                        if d.step % 3 == 1 {
                            house.sound(Sound { name: "double", loud: 0.6, pan: 0.0, cents: climb(d.step as usize / 3) });
                        }
                    }
                    d.step += 1;
                }
                t >= d.long
            }
            Beat::Dawn { at, into } => {
                if d.step == 0 && t >= HUSH {
                    d.step = 1;
                    (self.day, self.ray) = (true, Some((*at, k.clock)));
                    // (Where the light isn't falling.)
                    let high = middle(lay, *at).y < lay.reels.center().y;
                    k.say("DAWN!", lay.reels.center() + vec2(0.0, lay.reels.height() * if high { 0.27 } else { -0.27 }), 1.2, SUN);
                    k.fx.flash(now, SUN, 0.42, 0.8);
                    k.fx.shake(now, 6.0, 0.5);
                }
                // What lies in the light turns, from the highest number on out.
                let all = self.from_the_top(lay, *at);
                while (1..=all.len()).contains(&(d.step as usize)) && t >= TURNS + (d.step - 1) as f32 * NEXT {
                    let (n, i) = (d.step as usize - 1, all[d.step as usize - 1]);
                    let was = (self.board.cells[i].sym as usize).min(KINDS - 1);
                    k.ghosts.push((lies(lay, i, was, 1.0).0, was, now));
                    self.board.cells[i] = Cell { struck: Some(k.clock), ..Cell::of(*into) };
                    k.fx.add(Bit { at: lay.at(i), size: (side * 0.5, side * 1.6), born: now, life: 0.36, cell: bit::RING, c: SUN, a: 0.85, layer: Layer::Board, ..Default::default() });
                    k.fx.sparks(now, lay.at(i), 9, side * 3.0, side * 0.10, SUN, 0.6, Layer::Board);
                    house.sound(Sound { name: "glow", loud: 0.9, pan: (i / SIDE) as f32 / 4.0 * 0.7 - 0.35, cents: climb(n + 1) });
                    d.step += 1;
                }
                d.step as usize > all.len() && t >= TURNS + all.len() as f32 * NEXT + 0.24
            }
            Beat::Flares { cells, heat } => {
                if d.step == 0 {
                    if k.waits(now) {
                        return false;
                    }
                    (d.step, d.since) = (1, k.clock);
                    let from = self.lantern(k, lay, k.did(0.45, now));
                    k.fx.sparks(now, from, 16, side * 4.0, side * 0.12, EMBER, 0.6, Layer::Over);
                    for (n, i) in cells.iter().enumerate() {
                        k.flights.push(Flight { from, to: lay.at(*i as usize), since: k.clock, long: 0.36 + 0.10 * n as f32, arch: 0.7 + 0.5 * n as f32, what: Flies::Light(EMBER) });
                    }
                    house.sound(Sound { name: "flare", loud: 0.8, pan: 0.3, cents: 0 });
                    return false;
                }
                while (d.step as usize) <= cells.len() && t >= 0.36 + (d.step - 1) as f32 * 0.10 {
                    let i = cells[d.step as usize - 1] as usize;
                    self.heats(k, i, heat[i], now, lay);
                    house.sound(Sound { name: "double", loud: 0.75, pan: (i / SIDE) as f32 / 4.0 * 0.7 - 0.35, cents: climb(heat[i] as usize - 1) });
                    d.step += 1;
                }
                (d.step as usize) > cells.len() && t >= 0.36 + cells.len() as f32 * 0.10 + 0.22
            }
            _ => t >= d.long,
        }
    }

    fn steps(&mut self, k: &mut Kit, dt: f32, now: f64, lay: &Lay, house: &mut dyn House) {
        let to = |a: &mut f32, want: f32, fast: f32| *a += (want - *a) * (1.0 - (-fast * dt).exp());
        let n = lit(&self.lights);
        let night = self.night.is_some();
        // (They're there as soon as their pictures are.)
        let here = |name| k.art.here(name, How::AsItIs).is_some();
        to(&mut self.bright, if here("back2") { smooth(n as f32 / CELLS as f32, 0.0, 1.0) } else { 0.0 }, 2.2);
        to(&mut self.deep, if night && here("back3") { 1.0 } else { 0.0 }, 2.0);
        to(&mut self.dome, if self.glass && !night { 1.0 } else { 0.0 }, 9.0);
        to(&mut self.eyes, if night || k.clock < self.awake { 1.0 } else { 0.0 }, 7.0);
        to(&mut self.morning, if self.day && here("back4") { 1.0 } else { 0.0 }, if self.day { 2.6 } else { 3.5 });
        if self.morning < 0.004 && !self.day {
            self.morning = 0.0;
        }
        if self.bright < 0.002 && n == 0 {
            self.bright = 0.0;
        }
        for (f, l) in self.flame.iter_mut().zip(self.lights) {
            let (l, fast) = (l as f32, if l as f32 > *f { 11.0 } else { 16.0 });
            to(f, l, fast);
            if (*f - l).abs() < 0.004 {
                *f = l;
            }
        }
        k.actor.feels(if night { 2 } else { usize::from(n >= 12) });
        // (Another bet has a hall of its own: it's there as soon as that's looked at.)
        if k.still && self.kept != k.kept && !night && self.asked.is_none() && !self.board.cells.iter().any(|c| !c.landed || c.gone || c.out.is_some()) {
            self.remembers(k);
        }
        let side = lay.side();
        // The little flame leaves sparks behind it, and it's gone once it's home.
        if let Some(i) = self.imp {
            let u = over((k.clock - i.since) as f32, 0.0, i.long);
            let at = i.from + (i.to - i.from) * u - vec2(0.0, side * 0.5 * (u * std::f32::consts::PI).sin());
            k.fx.sparks(now, at, 1, side * 0.8, side * 0.10, mix(FLAME, GOLD, 0.5), 0.5, Layer::Over);
            if u >= 1.0 && i.home {
                self.imp = None;
                k.fx.sparks(now, i.to, 12, side * 2.6, side * 0.09, GOLD, 0.5, Layer::Over);
            }
        }
        // Those that blaze throw off a spark now and then.
        for i in 0..CELLS {
            if self.flame[i] > 2.5 && k.fx.dice().f() < dt * 1.6 {
                let (x, y) = (k.fx.dice().range(-0.05, 0.05), k.fx.dice().range(0.6, 1.2));
                k.fx.add(Bit { at: burns(lay, i) + vec2(x * side, -side * 0.08), vel: vec2(x * side * 4.0, -side * y), drag: 0.6, size: (side * 0.055, 0.0), born: now, life: 0.8, cell: bit::SPARK, c: if night { hot(self.heat[i]) } else { FLAME }, layer: Layer::Board, ..Default::default() });
            }
        }
        // What's landed is heard, and seen to.
        for c in self.board.lands(k.clock).cols {
            house.sound(Sound { name: "land", loud: 0.7, pan: c as f32 / 4.0 * 0.8 - 0.4, cents: c as i32 * 40 });
            let foot = lay.at(c * SIDE + SIDE - 1) + vec2(0.0, side * 0.40);
            for j in 0..3 {
                let x = k.fx.dice().range(-0.45, 0.45);
                k.fx.add(Bit { at: foot + vec2(x * side, 0.0), vel: vec2(x * side * 1.8, -side * 0.22), drag: 2.5, size: (side * 0.2, side * 0.5), turn: j as f32, born: now, life: 0.42, cell: bit::SMOKE + (j % 3) as u8, c: Color32::from_rgb(150, 156, 178), a: 0.15, light: false, layer: Layer::Board, ..Default::default() });
            }
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, _house: &mut dyn House) {
        self.backdrop(k, p, lay, hall, now);
        self.wall(k, p, lay, now);
        self.frame(k, p, lay, now);
        // Its name, over whoever stands there.
        let (size, left, top) = (vec2(1_300.0, 890.0), lay.frame.right() - 40.0 * lay.k, PLACE.top / PLACE.him.y);
        if let (Some(r), Some(fx)) = (k.name(lay, size, left, top, now), k.art.here("fx", How::AsItIs)) {
            pic(p, fx.id(), uv(bit::SOFT), r.center(), r.size() * vec2(1.5, 1.6), 0.0, light(FLAME, 0.16 * flicker(60, now) * (1.0 - k.dark)));
        }
        k.logo(p, lay, size, left, top, now);
        let c = [Color32::from_rgb(120, 52, 24), mix(EMBER, FLAME, 0.6)];
        match self.night {
            Some((n, of)) => k.gauge(p, lay.meter, &n.max(1).to_string(), self.said.1, n as f32 / of.max(1) as f32, &format!("of {of} spins"), c, now),
            None => k.gauge(p, lay.meter, &self.said.0.to_string(), self.said.1, self.said.0 as f32 / CELLS as f32, &format!("of {CELLS} lit"), c, now),
        }
        self.himself(k, p, lay, now);
        self.tells(k, p, lay);
        self.little(k, p, lay);
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        if let Some(t) = k.art.here("ways", How::AsItIs) {
            let size = fits(vec2(760.0, 920.0), vec2(r.width() * 0.98, r.height() * 0.58));
            let at = pos2(r.center().x, r.top() + r.height() * 0.335 + 2.0 * (now as f32 * 1.4 + way as f32).sin() * s);
            if let Some(fx) = k.art.here("fx", How::AsItIs) {
                pic(p, fx.id(), uv(bit::SOFT), at - vec2(0.0, size.y * 0.2), Vec2::splat(size.y * 1.1), 0.0, light(FLAME, (0.22 + 0.12 * hot) * flicker(70 + way, now) * a));
            }
            pic(p, t.id(), Rect::from_min_size(pos2(way as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)), at, size * (1.0 + 0.03 * hot), 0.0, ink(Color32::WHITE, a));
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(226, 220, 212));
        let (spins, up) = RULES.ways[way];
        // What its numbers begin at, by the candles there are.
        let words = match self.asked {
            Some((Some(l), _)) => {
                let all = begins(&RULES, way, &l);
                let (low, high) = (all.iter().copied().min().unwrap_or(0), all.iter().copied().max().unwrap_or(0));
                if low == high { format!("Every number begins at x{}", times(low)) } else { format!("Numbers begin at x{} to x{}", times(low), times(high)) }
            }
            Some((None, true)) => format!("Most numbers begin at x{}", times(up + 2)),
            _ => format!("Numbers begin at x{} to x{}", times(up), times(up + 2)),
        };
        k.way(p, r, z, WAYS[way].0, &format!("{spins} spins"), WAYS[way].1, &words, soft, a, house);
        // How hot it is: as many flames of three.
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            let mut m = Mesh::with_texture(t.id());
            for j in 0..3 {
                let at = pos2(r.center().x + (j as f32 - 1.0) * 46.0 * z, r.top() + r.height() * 0.922);
                let on = j <= way;
                sways(&mut m, sixteenth(CANDLE + if on { 3 } else { 0 }), (0.0, 1.0), (0.0, 1.0), at, 46.0 * z, if on { flicker(80 + j, now) } else { 1.0 }, (if on { now as f32 } else { now as f32 * 0.3 }, j as f32), 1.0, ink(if on { Color32::WHITE } else { Color32::from_gray(120) }, a));
            }
            p.add(Shape::mesh(m));
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let (Some(t), Some(fx)) = (k.art.here("bits", How::AsItIs), k.art.here("fx", How::AsItIs)) {
            let size = r.width().min(r.height());
            let breath = 0.02 * (now * 1.6).sin();
            pic(p, fx.id(), uv(bit::SOFT), r.center(), Vec2::splat(size * 1.9), 0.0, light(FLAME, 0.45 * a));
            pic(p, t.id(), sixth(SLEEPS), r.center() - vec2(0.0, size * breath * 0.5), vec2(size * (1.0 - breath * 0.6), size * (1.0 + breath)), 0.0, ink(Color32::WHITE, a));
        }
    }

    fn seated(&self) -> bool {
        self.night.is_some()
    }

    fn music(&self) -> &'static str {
        if self.night.is_some() && !self.day { "night" } else { "hall" }
    }

    fn badge(&self, way: u8) -> usize {
        // (A candle under glass, the tower by night, a candle that blazes.)
        match way {
            1 => GLASS,
            2 => TOWER,
            3 => CANDLE + 3,
            _ => LANTERN as usize,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "A quiet spin lights a candle.",
            "Candles under a win multiply it.",
            "The higher it burns, the more it adds.",
            "What pays burns out what's under it.",
            "The brighter it gets, the likelier wildfire.",
            "All twenty-five lit, and the long night begins.",
            "The night's last spin always pays.",
            "The little flame gets out now and then.",
            "What's lit stays lit. Tomorrow too.",
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far out from its middle a niche is open, this far down it (both of the niche).
    fn open(down: f32) -> f32 {
        ARCH.windows(2).find(|w| (w[1].1..=w[0].1).contains(&down)).map_or(0.0, |w| w[1].0 + (w[0].0 - w[1].0) * (down - w[1].1) / (w[0].1 - w[1].1))
    }

    /// What's seen of a piece of the sheet, drawn there and that big in a niche: each of its rows, from where to where, and how far down (from the niche's middle, and its top; of the niche).
    fn seen(sheet: &image::RgbaImage, piece: usize, lay: &Lay, i: usize, (at, size): (Pos2, f32)) -> Vec<(f32, f32, f32)> {
        let (r, n) = (sixteenth(piece), sheet.width() as f32);
        let (x0, y0, side) = ((r.left() * n).round() as u32, (r.top() * n).round() as u32, (r.width() * n).round() as u32);
        let from = (at - Vec2::splat(size / 2.0) - (lay.at(i) - vec2(0.0, lay.cell.y / 2.0))) / lay.cell;
        let row = |y: u32| {
            let there: Vec<u32> = (0..side).filter(|&x| sheet.get_pixel(x0 + x, y0 + y).0[3] > 60).collect();
            let put = |x: u32| from.x + x as f32 / side as f32 * size / lay.cell.x;
            Some((put(*there.first()?), put(there.last()? + 1), from.y + y as f32 / side as f32 * size / lay.cell.y))
        };
        (0..side).filter_map(row).collect()
    }

    /// What lies in a niche is whole in its arch, in the very middle of it, with its foot on the ledge; and its candle has a corner of that ledge to itself. (They were bigger than the stone behind them once, and
    /// off to the right for the candles' sake.)
    #[test]
    fn it_stands_whole_in_its_arch() {
        let sheet = image::load_from_memory(file("symbols").unwrap()).unwrap().into_rgba8();
        for (w, h) in [(1269.0, 760.0), (640.0, 480.0), (420.0, 700.0)] {
            let lay = Lay::of(Rect::from_min_size(Pos2::ZERO, vec2(w, h)), &PLACE);
            for sym in 0..KINDS {
                // (As big as a win makes it, too: only in the middle, and on its ledge.)
                for big in [1.0, 1.08] {
                    let rows = seen(&sheet, sym, &lay, 7, lies(&lay, 7, sym, big));
                    let (left, right) = rows.iter().fold((0.0f32, 0.0f32), |(l, r), a| (l.min(a.0), r.max(a.1)));
                    let (top, foot) = (rows[0].2, rows.last().unwrap().2);
                    let room = rows.iter().map(|&(l, r, y)| open(y) - r.max(-l)).fold(1.0, f32::min);
                    if w > 1000.0 {
                        println!("{sym} ×{big}: {:.3} left and {:.3} right of the middle, from {top:.3} down to {foot:.3}; {room:.3} to spare", -left, right);
                    }
                    assert!((left + right).abs() < 0.012, "{sym} isn't in the middle of its arch: {left} and {right}");
                    assert!((foot - 0.5 - LEDGE).abs() < 0.012, "{sym} isn't on its ledge: {foot}");
                    assert!(room > if big > 1.0 { 0.0 } else { 0.02 }, "{sym} ×{big} is bigger than its arch: {room}");
                    assert!((right - left).max(foot - top) > 0.62, "{sym} is too small to be seen at a glance");
                }
            }
            let candle = seen(&sheet, CANDLE, &lay, 7, stands(&lay, 7));
            let room = candle.iter().map(|&(l, r, y)| open(y) - r.max(-l)).fold(1.0, f32::min);
            let foot = candle.last().unwrap().2;
            assert!(room > 0.0 && candle.iter().all(|a| a.1 < -0.12) && (foot - 0.5 - LEDGE).abs() < 0.03, "a candle isn't in its corner: {room} to spare, foot at {foot}");
        }
    }
}
