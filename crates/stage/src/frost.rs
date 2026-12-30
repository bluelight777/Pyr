//! Frostbeard, as it's seen: a frozen fjord by night, and the Viking beside the reels with his daughter's daisies in his beard.
//!
//! What it has in common with the other machines is in `kit.rs`, and its reels in `reels.rs`. Its own are the crystals that stay where they froze while the reels go by behind them, each in a block of ice with how many
//! times over it counts and how many spins it has yet; the cold that creeps in from the window's edges as there are more of them; the bridge of light over all five; and the great winter behind it.

use std::collections::VecDeque;

use egui::{Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::frost::{BIGGEST, Beat, CELLS, COLS, Frozen, HOLDS, Ice, LINES, MEAD, ROWS, RULES, CRYSTAL, SHIP, WOLF, touched, unpack};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{Sky, WHOLE, back, comes, ink, light, mix, over, pic, pic4, quad, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, uv};
use crate::kit::{Cue, Doing, GLAD, Kit, Lay, Look, Place, Scene, climb, fits, hash, on_card, sixteenth};
use crate::num::commas;
use crate::reels::{LEAP, Pays, Reels, Way, joins, ray};
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "plate" => kept("frost/plate.webp"),
        "letters" => kept("frost/letters.webp"),
        "symbols" => kept("frost/symbols.webp"),
        "numbers" => kept("frost/numbers.webp"),
        "titles" => kept("frost/titles.webp"),
        "signs" => kept("frost/signs.webp"),
        "frame" => kept("frost/frame.webp"),
        "logo" => kept("frost/logo.webp"),
        "back" => kept("frost/back.webp"),
        "back2" => kept("frost/back2.webp"),
        "him" => kept("frost/him.webp"),
        _ => return None,
    })
}

/// Its film.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("frost/him.mp4"))
}

include!("../assets/frost/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 214, 120);
const ICE: Color32 = Color32::from_rgb(140, 222, 255);
const AURORA: Color32 = Color32::from_rgb(92, 255, 178);
const VIOLET: Color32 = Color32::from_rgb(170, 116, 255);
const EMBER: Color32 = Color32::from_rgb(255, 166, 78);
const SNOW: Color32 = Color32::from_rgb(234, 246, 255);
const NIGHT: Color32 = Color32::from_rgb(8, 16, 38);

/// In the sheet: a block of ice, and a bridge with snow on it. (Between them there's his daughter's work: a braid with daisies in it.)
const BLOCK: usize = 10;
/// What he does when he's glad: he roars, both fists up.
const ROARS: usize = 1;
/// And when it's something to drink to: out of the horn, all of it.
const DRINKS: usize = 0;
/// How big the small crystals on a block are, that count its spins (in blocks).
const SMALL: f32 = 0.185;
const BRIDGE: usize = 12;

include!("../assets/frost/plate.rs");

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 2198.0, y: 1475.0 },
    window: Rect { min: Pos2 { x: 328.0, y: 240.0 }, max: Pos2 { x: 1870.0, y: 1302.0 } },
    cols: COLS,
    rows: ROWS,
    sum: Pos2 { x: 1099.0, y: 1392.0 },
    meter: Rect { min: Pos2 { x: 212.0, y: 1322.0 }, max: Pos2 { x: 704.0, y: 1466.0 } },
    him: Vec2 { x: 720.0, y: 1094.0 },
    top: 187.0,
    ends: 0.885,
    lap: 120.0,
    tall: 0.76,
    left: false,
};

/// Where it's written which spin it is, in the great winter: at the frame's right foot.
fn counter(lay: &Lay) -> Rect {
    Rect::from_min_max(lay.frame.min + vec2(1_494.0, 1_322.0) * lay.k, lay.frame.min + vec2(1_986.0, 1_466.0) * lay.k)
}

/// The three ways to go in, as they're said; and what goes with each.
const WAYS: [(&str, &str, usize); 3] = [("A mug of mead", "It'll be a long one.", MEAD as usize), ("The old wolf", "He knows the way.", WOLF as usize), ("The golden ship", "Short, and mighty.", SHIP as usize)];

/// How long from one of them to the next as the light goes over the bridge (seconds), and till it's all lit.
const STEP: f32 = 0.16;
const LIT: f32 = 0.95;

/// What runs past in the reels, about as often as it falls.
fn strip(n: u64) -> (u8, u32) {
    const MANY: [u8; 40] = [0, 1, 1, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6, 7, 7, 7, 7, 7, 7, 8, 8, 8, 8, 8, 8, 8, 9, 2, 4, 6, 8];
    (MANY[(n % 40) as usize], 0)
}

/// What's frozen on a reel, as it's seen: since when, how big it was before it last grew, and then; when it was last part of something; and when one of its spins was last over.
#[derive(Clone, Copy, Debug)]
struct Held {
    ice: Ice,
    since: f64,
    was: u8,
    grew: f64,
    hit: f64,
    less: f64,
}

const NONE: Held = Held { ice: Ice { row: 0, size: 0, left: 0 }, since: -10.0, was: 0, grew: -10.0, hit: -10.0, less: -10.0 };

pub struct Frost {
    reels: Reels,
    ice: [Held; COLS],
    /// What the machine kept for me, as it was last looked at.
    kept: u64,
    /// Those that have thawed: which reel, how it was, since when.
    melts: Vec<(usize, Ice, f64)>,
    /// Lines that pay: which, how far along it, since when, what colour.
    lines: Vec<Pays>,
    /// There's a bridge, since then.
    bridge: Option<f64>,
    /// Which spin of the night it is, of how many; and how far in it is, as it's seen.
    night: Option<(u32, u32)>,
    inside: f32,
    /// How far its own scene has come in behind it all, evenly from 0 to 1.
    scene: f32,
    /// How cold it is (0 to 1), as it's seen.
    cold: f32,
    /// As it's asked how: so many are frozen already.
    begins: u32,
}

impl Frost {
    fn frozen(&self) -> usize {
        self.ice.iter().filter(|h| h.ice.size > 0).count()
    }

    /// What lies behind the ice: while the reels go by it's nothing to look at, and once they stand it's the crystal that's in it.
    fn behind(&mut self, sym: u8) {
        for (c, h) in self.ice.iter().enumerate().filter(|(_, h)| h.ice.size > 0) {
            self.reels.cells[c * ROWS + h.ice.row as usize].sym = sym;
        }
    }

    /// That's what's frozen now, whatever was. (One that's new comes up, and one that isn't there any more is gone.)
    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        pyr_poker::casino::show::frost::pack(&self.ice.map(|h| h.ice))
    }

    fn becomes(&mut self, ice: &Frozen, clock: f64) {
        for (h, i) in self.ice.iter_mut().zip(ice) {
            if h.ice.size != i.size || h.ice.row != i.row {
                *h = Held { ice: *i, since: clock, was: i.size, ..NONE };
            }
            h.ice = *i;
        }
    }

    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d) = (lay.area, smooth(self.scene, 0.0, 1.0));
        let (Some(fx), Some(back)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let within = (d > 0.0).then(|| k.art.here("back2", How::AsItIs)).flatten();
        let b = if within.is_some() { d } else { 0.0 };
        let t = now as f32;
        // (Out on the ice; and the great winter closes in from the page's edges: the ice grows up round the hall as high as its roof. That's a picture of its own, line on line with the everyday one.)
        let sways = hall + vec2((now * 0.08).sin() as f32 * area.width() * 0.005, 0.0);
        let sky = Sky::new(Rect::from_center_size(area.center(), area.size() * (1.03 + 0.06 * d)).translate(sways));
        if b < 1.0 {
            sky.draws(p, back.id(), Color32::WHITE);
        }
        // (How far in it is from there: 0 at the edge, 1 in the middle.)
        let deep = |on: Vec2| {
            let q = (on - Vec2::splat(0.5)).abs() * 2.0;
            let in_ = 1.0 - (q.x.powi(4) + q.y.powi(4)).powf(0.25).min(1.0);
            ((in_ + 0.10 * (on.x * 21.0 + 2.0 * (on.y * 12.0).sin()).sin() + 0.06 * (on.y * 31.0 + on.x * 8.0).sin() + 0.16) / 1.32).clamp(0.0, 1.0)
        };
        if let Some(x) = within {
            if b >= 1.0 {
                sky.draws(p, x.id(), Color32::WHITE);
            } else {
                let come = |on: Vec2| smooth(1.4 * b - deep(on), 0.0, 0.24);
                sky.net(p, x.id(), None, |_, on| ink(Color32::WHITE, come(on)));
                sky.net(p, fx.id(), Some(uv(bit::DOT).center()), |_, on| light(ICE, 1.6 * come(on) * (1.0 - come(on))));
            }
        }
        let on = |x: f32, y: f32| sky.at(x, y);
        // The fires before the hall, its windows, and a lantern on the pier; and in the great winter the ice itself, that breathes.
        let mut m = Mesh::with_texture(fx.id());
        for (i, (x, y, big, a)) in [
            (0.200f32, 0.630f32, 0.30f32, 1.0 - b), (0.307, 0.620, 0.24, 1.0 - b), (0.382, 0.575, 0.18, 1.0 - b), (0.176, 0.570, 0.14, 1.0 - b), (0.262, 0.572, 0.14, 1.0 - b), (0.207, 0.440, 0.13, 1.0 - b), (0.111, 0.572, 0.09, 1.0 - b), (0.866, 0.586, 0.15, 1.0 - b),
            (0.176, 0.575, 0.22, b), (0.262, 0.573, 0.22, b), (0.216, 0.440, 0.20, b), (0.164, 0.443, 0.16, b), (0.112, 0.577, 0.10, b), (0.283, 0.575, 0.09, b),
        ].into_iter().enumerate() {
            let u = t * (4.6 + (i % 8) as f32 * 0.6) + i as f32 * 2.3;
            quad(&mut m, uv(bit::SOFT), sky.at(x, y), Vec2::splat(sky.tall() * big), 0.0, light(EMBER, (0.30 + 0.05 * u.sin() + 0.04 * (u * 2.3).sin()) * a));
        }
        for (i, (x, y, big)) in [(0.075f32, 0.180f32, 0.30f32), (0.022, 0.500, 0.24), (0.325, 0.555, 0.16), (0.840, 0.130, 0.20), (0.785, 0.350, 0.16), (0.745, 0.520, 0.24), (0.935, 0.400, 0.34), (0.965, 0.145, 0.14)].into_iter().enumerate() {
            let a = 0.18 + 0.12 * (t * (0.8 + 0.13 * i as f32) + i as f32 * 1.9).sin();
            quad(&mut m, uv(bit::SOFT), sky.at(x, y), Vec2::splat(sky.tall() * big), 0.0, light(ICE, a * b));
        }
        if b > 0.0 && b < 1.0 {
            // (Where it's growing just now it glints.)
            for i in 0..90u64 {
                let at = vec2(hash(i, 61), hash(i, 62));
                let a = (1.0 - (1.4 * b - 0.12 - deep(at)).abs() / 0.13).max(0.0);
                quad(&mut m, uv(bit::GLINT), area.min + area.size() * at, Vec2::splat(area.height() * (0.020 + 0.045 * hash(i, 63)) * a), t * 1.5 + i as f32, light(Color32::from_rgb(214, 240, 255), a));
            }
        }
        p.add(Shape::mesh(m));
        // The northern lights: curtains that hang from the sky and drift, faint till it's the great winter.
        let mut m = Mesh::with_texture(fx.id());
        for (row, (x0, x1, y, c)) in [(0.12f32, 0.52f32, 0.20f32, AURORA), (0.46, 0.88, 0.16, AURORA), (0.22, 0.80, 0.11, VIOLET)].into_iter().enumerate() {
            for i in 0..26 {
                let u = i as f32 / 25.0;
                let t = now as f32 * (0.16 + 0.05 * row as f32);
                let wave = (u * 5.0 + t * 1.7 + row as f32).sin() * 0.55 + (u * 11.0 - t * 2.3).sin() * 0.45;
                let shine = 0.5 + 0.5 * (u * 17.0 + now as f32 * (0.5 + 0.2 * row as f32) + row as f32 * 2.0).sin();
                let ends = (u * std::f32::consts::PI).sin();
                let at = on(x0 + (x1 - x0) * u, y + 0.045 * wave);
                let high = area.height() * (0.30 + 0.10 * shine) * (1.0 + 0.35 * d);
                quad(&mut m, uv(bit::SOFT), at, vec2(area.width() * 0.045, high), 0.05 * wave, light(c, (0.05 + 0.11 * d) * ends * (0.35 + 0.65 * shine)));
            }
        }
        // Snow, near and far; in the night there's a wind.
        let wind = k.airs.go("snow", now, 1.0 + 1.1 * d as f64);
        for i in 0..(64 + (70.0 * d) as u64) {
            let near = hash(i, 1);
            let t = (wind * (0.035 + 0.055 * near as f64) + hash(i, 2) as f64).fract() as f32;
            let sway = (now as f32 * (0.5 + hash(i, 3)) + i as f32).sin();
            let x = (hash(i, 4) * 1.2 - 0.1 + 0.018 * sway + (0.05 + 0.30 * d) * t).rem_euclid(1.1) - 0.05;
            let at = pos2(area.left() + area.width() * x, area.top() + area.height() * (1.06 * t - 0.03));
            quad(&mut m, uv(bit::SOFT), at, Vec2::splat(area.height() * (0.007 + 0.014 * near * near)), 0.0, light(SNOW, (0.35 + 0.45 * near) * (t * std::f32::consts::PI).sin().powf(0.5)));
        }
        p.add(Shape::mesh(m));
    }

    fn window(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (r, side, d) = (lay.reels, lay.side(), smooth(self.inside, 0.0, 1.0));
        let in_it = r.expand2(vec2(10.0, 8.0) * lay.k);
        let clip = p.with_clip_rect(in_it.intersect(p.clip_rect()));
        let (hi, lo) = (mix(Color32::from_rgb(30, 58, 98), Color32::from_rgb(40, 40, 112), d), mix(Color32::from_rgb(10, 21, 46), Color32::from_rgb(12, 11, 46), d));
        pic4(&clip, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), in_it, [hi, hi, lo, lo]);
        let mut m = Mesh::with_texture(fx.id());
        quad(&mut m, uv(bit::SOFT), pos2(r.center().x, r.top()), vec2(r.width() * 1.3, r.height() * 0.8), 0.0, light(mix(ICE, AURORA, d), 0.12 + 0.02 * (now as f32 * 1.1).sin()));
        clip.add(Shape::mesh(m));
        for c in 1..COLS {
            let x = r.left() + c as f32 * lay.cell.x;
            clip.rect_filled(Rect::from_min_max(pos2(x - 1.0, in_it.top()), pos2(x + 1.0, in_it.bottom())), 0.0, Color32::from_rgba_unmultiplied(170, 220, 255, 24));
        }
        // The one that's missing: any crystal there, and there's a bridge.
        if self.bridge.is_none()
            && self.frozen() == COLS - 1
            && let Some(c) = self.ice.iter().position(|h| h.ice.size == 0)
        {
            let q = Rect::from_min_size(pos2(r.left() + c as f32 * lay.cell.x, in_it.top()), vec2(lay.cell.x, in_it.height()));
            let runs = !self.reels.stands(c);
            let a = if runs { 0.44 + 0.18 * (now as f32 * 14.0).sin() } else { 0.20 + 0.07 * (now as f32 * 3.0).sin() };
            pic4(&clip, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), q, [light(ICE, a), light(ICE, a), light(VIOLET, a * 0.6), light(VIOLET, a * 0.6)]);
        }
        k.fx.draw(&clip, fx.id(), Layer::Under, now);
        self.reels.draw_joined(
            k,
            &clip,
            lay,
            now,
            |s| {
                let mut w = Way { big: 1.0, ..Way::default() };
                w.hide = s.i.is_some_and(|i| self.ice[i / ROWS].ice.size > 0 && self.ice[i / ROWS].ice.row as usize == i % ROWS);
                match s.sym {
                    CRYSTAL => (w.big, w.glow, w.rays, w.turn) = (1.05, Some((ICE, 2.0)), Some(ICE.gamma_multiply(0.6)), 0.05 * (now as f32 * 1.7).sin()),
                    SHIP => w.glow = Some((GOLD.gamma_multiply(0.45), 1.6)),
                    _ => {}
                }
                w
            },
            |p, fx| joins(p, fx, lay, &self.lines, k.clock, |l, x| lay.at(x * ROWS + LINES[l][x] as usize)),
        );
        // The bridge goes behind the ice, from one block to the next.
        if let Some(since) = self.bridge {
            let t = (k.clock - since) as f32;
            let at: Vec<Pos2> = (0..COLS).filter(|c| self.ice[*c].ice.size > 0).map(|c| lay.at(c * ROWS + self.ice[c].ice.row as usize)).collect();
            let far = ((t / STEP) as usize + 1).clamp(1, at.len());
            if far > 1 {
                let pulse = 0.75 + 0.15 * (now as f32 * 2.2).sin() + 0.6 * (1.0 - over(t, LIT, LIT + 0.6)) * over(t, LIT - 0.1, LIT);
                ray(&clip, fx.id(), &at[..far], side * 0.085, mix(ICE, AURORA, d), pulse, 1.0, (now * 0.6).fract() as f32);
            }
        }
        for c in 0..COLS {
            self.block(k, &clip, lay, c, now);
        }
        self.frosty(k, &clip, in_it, now);
        k.fx.draw(&clip, fx.id(), Layer::Board, now);
    }

    /// The cold comes in from the edges: the more of them are frozen, the further.
    fn frosty(&self, k: &Kit, p: &Painter, r: Rect, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let a = self.cold * (0.85 + 0.15 * (now as f32 * 1.9).sin());
        if a < 0.02 {
            return;
        }
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..44u64 {
            // (All round, thicker in the corners.)
            let u = i as f32 / 44.0 * 4.0;
            let (x, y) = match u as u32 {
                0 => (u.fract(), 0.0),
                1 => (1.0, u.fract()),
                2 => (1.0 - u.fract(), 1.0),
                _ => (0.0, 1.0 - u.fract()),
            };
            let corner = ((x - 0.5).abs() * 2.0).powi(3) * ((y - 0.5).abs() * 2.0).powi(3);
            let big = r.height() * (0.16 + 0.12 * hash(i, 31) + 0.20 * corner) * (0.5 + 0.8 * a);
            quad(&mut m, uv(if i % 3 == 0 { bit::SMOKE + (i % 2) as u8 } else { bit::SOFT }), r.min + r.size() * vec2(x, y), Vec2::splat(big), hash(i, 32) * 6.0, light(ICE, 0.42 * a));
        }
        p.add(Shape::mesh(m));
    }

    /// One in its ice: what it counts, and how long it has.
    fn block(&self, k: &Kit, p: &Painter, lay: &Lay, c: usize, now: f64) {
        let h = &self.ice[c];
        let t = (k.clock - h.since) as f32;
        if h.ice.size == 0 || t < 0.0 {
            return;
        }
        let at = lay.at(c * ROWS + h.ice.row as usize);
        self.frozen_at(k, p, at, lay.side(), h, t, self.night.is_some(), c as u64, now);
    }

    #[allow(clippy::too_many_arguments)]
    fn frozen_at(&self, k: &Kit, p: &Painter, at: Pos2, side: f32, h: &Held, t: f32, stays: bool, seed: u64, now: f64) {
        let (Some(fx), Some(syms), Some(white)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        let form = back(over(t, 0.0, 0.30)).max(0.0);
        let grew = (k.clock - h.grew) as f32;
        let hit = (k.clock - h.hit) as f32;
        let pulse = if (0.0..0.45).contains(&hit) { (hit / 0.45 * std::f32::consts::PI).sin() } else { 0.0 };
        // (The last of its spins: it's at the point of going.)
        let last = !stays && h.ice.left == 1;
        let shake = if last { vec2((now as f32 * 31.0 + seed as f32).sin(), (now as f32 * 27.0).cos()) * side * 0.006 } else { Vec2::ZERO };
        let at = at + shake;
        let size = side * (1.0 + 0.030 * (h.ice.size.min(BIGGEST[1]) - 1) as f32) * (1.0 + 0.10 * pulse);
        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(size * (1.75 + 0.5 * pulse)), 0.0, light(ICE, (0.34 + 0.06 * (now as f32 * 2.0 + seed as f32).sin() + 0.5 * pulse) * form.min(1.0)));
        p.rect_filled(Rect::from_center_size(at, Vec2::splat(size * 0.86 * form)), CornerRadius::same((size * 0.10) as u8), ink(NIGHT, 0.66));
        let turn = 0.045 * (now as f32 * 1.3 + seed as f32).sin();
        pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(size * 0.95 * form), now as f32 * 0.35 + seed as f32, light(ICE, 0.40));
        pic(p, syms.id(), sixteenth(CRYSTAL as usize), at - vec2(0.0, size * 0.03), Vec2::splat(size * 0.70 * (1.0 + 0.08 * pulse)), turn, Color32::WHITE);
        pic(p, syms.id(), sixteenth(BLOCK), at, Vec2::splat(size * 1.05 * form), 0.0, ink(Color32::WHITE, if last { 0.80 } else { 0.96 }));
        // (White as it freezes, and as it grows.)
        let b = (1.0 - over(t, 0.0, 0.38)).max(if grew >= 0.0 { 0.8 * (1.0 - over(grew, 0.0, 0.32)) } else { 0.0 });
        if b > 0.0 {
            pic(p, syms.id(), sixteenth(BLOCK), at, Vec2::splat(size * 1.05 * form.max(0.6)), 0.0, light(SNOW, 0.50 * b));
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(size * (1.25 + 0.75 * (1.0 - b))), 0.0, light(ICE, 0.90 * b));
        }
        if h.ice.size > 1 {
            let pop = if grew >= 0.0 { 1.0 + 0.90 * (1.0 - back(over(grew, 0.0, 0.42))) } else { 1.0 };
            let n = if (0.0..0.06).contains(&grew) { h.was.max(1) } else { h.ice.size };
            if n > 1 {
                let q = at + vec2(size * 0.17, size * 0.235);
                pic(p, fx.id(), uv(bit::SOFT), q, vec2(size * 0.85, size * 0.62), 0.0, ink(Color32::BLACK, 0.62));
                k.number(p, &format!("x{n}"), q, size * 0.40 * pop * (1.0 + 0.16 * pulse), 1.0);
            }
        }
        if stays {
            return;
        }
        // So many spins yet: a crystal for each, down its left side, and the lowest of them melts as one's gone.
        let less = (k.clock - h.less) as f32;
        for i in 0..HOLDS {
            let q = at + vec2(size * -0.355, size * (0.315 - 0.170 * (HOLDS - 1 - i) as f32));
            let on = i < h.ice.left;
            let gone = if i == h.ice.left && less >= 0.0 { over(less, 0.0, 0.55) } else { 1.0 };
            pic(p, fx.id(), uv(bit::SOFT), q, Vec2::splat(size * 0.30), 0.0, ink(NIGHT, 0.80));
            pic(p, white.id(), sixteenth(CRYSTAL as usize), q, Vec2::splat(size * SMALL), 0.0, ink(Color32::from_rgb(20, 44, 78), 0.80));
            if on || gone < 1.0 {
                let beat = 0.5 + 0.5 * (now as f32 * 7.0).sin();
                let (c, glow) = if last { (EMBER, 0.45 + 0.45 * beat) } else { (ICE, 0.50) };
                let there = if on { 1.0 } else { 1.0 - gone };
                pic(p, fx.id(), uv(bit::SOFT), q, Vec2::splat(size * 0.34), 0.0, light(c, glow * there));
                let q = q + vec2(0.0, size * 0.10 * gone * if on { 0.0 } else { 1.0 });
                pic(p, syms.id(), sixteenth(CRYSTAL as usize), q, Vec2::splat(size * SMALL * (0.35 + 0.65 * there) * if last { 1.0 + 0.10 * beat } else { 1.0 }), 0.0, ink(Color32::WHITE, there));
            }
        }
        // (And it drips.)
        if last {
            for j in 0..2u64 {
                let u = (now * 0.36 + 0.5 * j as f64 + seed as f64 * 0.37).fract() as f32;
                let falls = over(u, 0.60, 1.0);
                let q = at + vec2(size * (-0.16 + 0.36 * j as f32), size * (0.46 + 0.55 * falls * falls));
                p.circle_filled(q, size * 0.022 * over(u, 0.05, 0.60), ink(ICE, 0.9 * (1.0 - falls)));
            }
        }
    }

    /// Those that have thawed: the ice goes in pieces, and what was in it is only a crystal.
    fn thaws(&mut self, k: &mut Kit, lay: &Lay, c: usize, ice: Ice, now: f64) {
        let (at, side) = (lay.at(c * ROWS + ice.row as usize), lay.side());
        self.reels.cells[c * ROWS + ice.row as usize].sym = CRYSTAL;
        for j in 0..12u64 {
            let a = j as f32 / 12.0 * std::f32::consts::TAU + hash(j, 41);
            let v = vec2(a.cos(), a.sin() - 0.5) * side * (1.6 + 1.6 * hash(j, 42));
            k.fx.add(Bit { at: at + vec2(a.cos(), a.sin()) * side * 0.36, vel: v, fall: side * 11.0, drag: 0.6, size: (side * (0.13 + 0.10 * hash(j, 43)), side * 0.05), turn: a, spin: 5.0, born: now, life: 0.75, cell: bit::SPLINTER, c: Color32::from_rgb(176, 226, 250), a: 0.9, light: false, layer: Layer::Board, ..Default::default() });
        }
        for j in 0..4u64 {
            k.fx.add(Bit { at, vel: vec2(hash(j, 44) - 0.5, -0.4 * hash(j, 45)) * side * 1.6, drag: 1.4, size: (side * 0.5, side * 1.1), turn: j as f32, spin: 0.4, born: now, life: 0.7, cell: bit::SMOKE + (j % 3) as u8, c: SNOW, a: 0.22, light: false, layer: Layer::Board, ..Default::default() });
        }
    }

    /// One freezes where it lies.
    fn freezes(&mut self, k: &mut Kit, lay: &Lay, c: usize, now: f64, late: f64, house: &mut dyn House) {
        let (at, side) = (lay.at(c * ROWS + self.ice[c].ice.row as usize), lay.side());
        k.fx.add(Bit { at, size: (side * 2.2, side * 0.5), born: now + late, life: 0.26, cell: bit::RING, c: ICE, layer: Layer::Board, ..Default::default() });
        k.fx.add(Bit { at, size: (side * 0.6, side * 2.6), born: now + late + 0.10, life: 0.45, cell: bit::RING, c: SNOW, a: 0.8, layer: Layer::Board, ..Default::default() });
        for j in 0..10u64 {
            let a = j as f32 / 10.0 * std::f32::consts::TAU + hash(j, 51);
            k.fx.add(Bit { at: at + vec2(a.cos(), a.sin()) * side * 0.4, vel: vec2(a.cos(), a.sin()) * side * 2.6, drag: 3.0, size: (side * 0.16, side * 0.04), turn: a, spin: 3.0, born: now + late + 0.08, life: 0.5, cell: bit::SPLINTER, c: Color32::from_rgb(200, 238, 255), layer: Layer::Board, ..Default::default() });
        }
        k.fx.sparks(now, at, 12, side * 3.6, side * 0.13, ICE, 0.6, Layer::Board);
        house.sound(Sound { name: "freeze", loud: 1.0, pan: c as f32 * 0.2 - 0.4, cents: climb(self.frozen().saturating_sub(1)) });
    }

    /// He stands there; or, till his film's here, a picture of him.
    fn himself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let foot = pos2(r.center().x, r.bottom() - r.height() * 0.034);
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.05), r.size() * vec2(1.3, 1.0), 0.0, light(mix(EMBER, AURORA, self.inside), 0.20 + 0.03 * (now as f32 * 1.3).sin()));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.85, r.width() * 0.15), 0.0, ink(Color32::BLACK, 0.75));
        if k.actor.draws(p, r, now, Color32::WHITE) {
            return;
        }
        let Some(t) = k.art.here("him", How::AsItIs) else { return };
        let h = r.height() * 0.80;
        pic(p, t.id(), WHOLE, pos2(r.center().x, foot.y - h / 2.0), vec2(h * 900.0 / 1_414.0, h * (1.0 + 0.006 * (now as f32 * 1.8).sin())), 0.0, Color32::WHITE);
    }
}

impl Scene for Frost {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/frost/numbers.json"),
        titles: include_str!("../assets/frost/titles.json"),
        plate: Some(SLAB),
        letters: Some(("letters", include_str!("../assets/frost/letters.json"))),
        signs: include_str!("../assets/frost/signs.json"),
        signed: &["FROZEN!", "LAST SPIN", "THE GREAT WINTER", "+3 SPINS", "THE BRIDGE HOLDS!"],
        gold: GOLD,
        night: NIGHT,
        lights: [ICE, AURORA, VIOLET, SNOW, GOLD],
        sign: 2,
        asks: "What do you take with you? Each is worth the same.",
        home: "Home before the mead got cold",
    };
    const CAST: Cast = Cast { film: "him", pieces: include_str!("../assets/frost/him.json"), moods: &[Mood { stands: "stands", into: &[None], sways: 0.0 }], acts: &[Act(&["drinks"]), Act(&["roars"])], joy: Some(ROARS) };

    fn new() -> Frost {
        // (Something to look at before the first spin.)
        const FIRST: [u8; CELLS] = [8, 1, 5, 7, 6, 3, 8, 4, 2, 7, 0, 5, 7, 4, 6, 8, 5, 3, 1, 6];
        Frost {
            reels: Reels::new(COLS, ROWS, strip, |i| (FIRST[i], 0)),
            ice: [NONE; COLS],
            kept: 0,
            melts: Vec::new(),
            lines: Vec::new(),
            bridge: None,
            night: None,
            inside: 0.0,
            scene: 0.0,
            cold: 0.0,
            begins: 0,
        }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Frost(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        let lay = Lay::of(area, &PLACE).past_the_meter();
        if self.night.is_some_and(|n| n.0 > 0) { lay.clear_of(counter(&lay)) } else { lay }
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 1.15 * dots * 4.0) as u32).clamp(256, 2_048);
        let soon = k.asking() || self.scene > 0.0;
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.2 * dots) as u32;
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.45 * dots) as u32).min(1_300)),
            a.pic(ctx, "back", How::AsItIs, sky),
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.5 * dots) as u32).min(900)),
        ];
        // (The great winter. It comes up slowly, over what's sharp already: it needn't be as big, and it's there by the time it's seen.)
        if soon {
            a.pic(ctx, "back2", How::AsItIs, sky.min(2_560));
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        self.lines.clear();
        self.melts.clear();
        self.bridge = None;
        if self.night.take().is_some() {
            house.music(Some("fjord"));
            self.ice = [NONE; COLS];
        }
        self.becomes(&unpack(k.kept).unwrap_or_default(), k.clock);
        self.kept = k.kept;
        if spun {
            self.behind(MEAD);
            self.reels.spins(k.clock, 0);
            house.sound(Sound { name: "spin", loud: 0.7, pan: 0.0, cents: 0 });
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        self.reels.back(k.clock);
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        if self.night.is_some() {
            self.leaves(k, false, house);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, _next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        match beat {
            Beat::Stops { grid, ice } => {
                k.fresh();
                self.lines.clear();
                self.becomes(ice, since);
                // (What's frozen isn't on the reel that goes by behind it. And with only one missing, that one takes its time.)
                let shown: Vec<u8> = grid.iter().enumerate().map(|(i, s)| if ice[i / ROWS].size > 0 && ice[i / ROWS].row as usize == i % ROWS { MEAD } else { *s }).collect();
                let has = |c: usize| ice[c].size > 0 || grid[c * ROWS..c * ROWS + ROWS].contains(&CRYSTAL);
                let misses = (0..COLS).find(|c| ice[*c].size == 0 && (0..*c).all(has) && (c + 1..COLS).all(|x| ice[x].size > 0)).filter(|_| self.bridge.is_none());
                if misses.is_some() {
                    house.sound(Sound { name: "wind", loud: 0.9, pan: 0.0, cents: 0 });
                }
                self.reels.stops(&shown, None, since, |c| 0.14 + c as f64 * 0.18 + if misses.is_some_and(|m| c >= m) { 0.95 } else { 0.0 })
            }
            Beat::Freezes { reels, ice } => {
                for (n, c) in (0..COLS).filter(|c| reels & 1 << c != 0).enumerate() {
                    let late = 0.13 * n as f64;
                    self.ice[c] = Held { ice: ice[c], since: since + late, was: ice[c].size, ..NONE };
                    self.freezes(k, lay, c, now, late, house);
                }
                // (One to go.)
                if self.frozen() == COLS - 1 && self.bridge.is_none() {
                    house.sound(Sound { name: "nearly", loud: 0.9, pan: 0.0, cents: 0 });
                }
                0.34 + 0.13 * reels.count_ones() as f32
            }
            Beat::Wins { wins } => {
                k.chain += 1;
                let most = wins.iter().map(|w| w.reels).max().unwrap_or(3) as usize;
                house.sound(Sound { name: "win", loud: 0.85, pan: 0.0, cents: climb((most - 3) * 2 + (wins.len() - 1).min(4)) });
                let ice: Frozen = std::array::from_fn(|c| self.ice[c].ice);
                if touched(wins, &ice) != 0 && wins.iter().any(|w| w.times > 1) {
                    house.sound(Sound { name: "times", loud: 0.8, pan: 0.0, cents: climb(wins.iter().map(|w| w.times as usize).max().unwrap_or(1) - 1) });
                }
                0.90 + 0.04 * (most - 1) as f32 + 0.11 * (wins.len() - 1).min(9) as f32
            }
            Beat::Grows { reels, ice } => {
                for c in (0..COLS).filter(|c| reels & 1 << c != 0) {
                    let h = &mut self.ice[c];
                    (h.was, h.ice, h.grew) = (h.ice.size, ice[c], since);
                    let at = lay.at(c * ROWS + ice[c].row as usize);
                    k.fx.sparks(now, at, 10, lay.side() * 3.4, lay.side() * 0.13, ICE, 0.5, Layer::Board);
                }
                house.sound(Sound { name: "grows", loud: 0.9, pan: 0.0, cents: climb((0..COLS).filter(|c| reels & 1 << c != 0).map(|c| ice[c].size as usize).max().unwrap_or(1) - 1) });
                0.36
            }
            Beat::Over { won, melts, ice } => {
                self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                self.lines.clear();
                for c in 0..COLS {
                    let h = &mut self.ice[c];
                    if melts & 1 << c != 0 {
                        let was = h.ice;
                        *h = NONE;
                        self.melts.push((c, was, since));
                        self.thaws(k, lay, c, was, now);
                    } else if h.ice.left != ice[c].left {
                        (h.ice, h.less) = (ice[c], since);
                    }
                }
                if *melts != 0 {
                    house.sound(Sound { name: "melts", loud: 0.7, pan: 0.0, cents: 0 });
                }
                if *won > 0 {
                    k.banks(*won, 0.25);
                    // (Something to drink to.)
                    if *won >= GLAD {
                        k.glad(if *won >= 2_000 { DRINKS } else { ROARS }, 0.8, now);
                    }
                }
                if *won > 0 || *melts != 0 { 0.30 } else { 0.06 }
            }
            Beat::Bridge => {
                self.bridge = Some(since);
                1.95
            }
            Beat::Night { frozen } => {
                self.begins = *frozen;
                house.sound(Sound { name: "night", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::In { spins, ice, .. } => {
                k.cards_down();
                (self.night, self.bridge) = (Some((0, *spins)), None);
                self.ice = [NONE; COLS];
                self.melts.clear();
                k.fx.flash(now, ICE, 0.5, 0.7);
                house.sound(Sound { name: "in", loud: 1.0, pan: 0.0, cents: 0 });
                house.music(Some("night"));
                k.glad(ROARS, 1.0, now);
                for (n, c) in (0..COLS).filter(|c| ice[*c].size > 0).enumerate() {
                    let late = 0.9 + 0.28 * n as f64;
                    self.ice[c] = Held { ice: ice[c], since: since + late, was: ice[c].size, ..NONE };
                    self.freezes(k, lay, c, now, late, house);
                }
                1.6
            }
            Beat::Spin { n, of } => {
                k.fresh();
                k.counts_from(k.paid);
                self.night = Some((*n, *of));
                self.lines.clear();
                self.behind(MEAD);
                self.reels.spins(since, 0);
                house.sound(Sound { name: "spin", loud: 0.55, pan: 0.0, cents: 0 });
                if n == of {
                    k.say("LAST SPIN", lay.reels.center(), 0.9, GOLD);
                    house.sound(Sound { name: "last", loud: 0.75, pan: 0.0, cents: 0 });
                    0.60
                } else {
                    0.22
                }
            }
            Beat::More { spins, ice } => {
                k.say(&format!("+{spins} SPINS"), lay.reels.center(), 1.1, GOLD);
                k.glad(ROARS, 0.8, now);
                if let Some((_, of)) = &mut self.night {
                    *of += spins;
                }
                for (c, i) in ice.iter().enumerate() {
                    let h = &mut self.ice[c];
                    (h.was, h.ice, h.grew) = (h.ice.size, *i, since + 0.10 * c as f64);
                }
                house.sound(Sound { name: "more", loud: 1.0, pan: 0.0, cents: 0 });
                1.1
            }
            Beat::Most => {
                k.most(RULES.most);
                0.4
            }
        }
    }

    fn does(&self, _k: &Kit, beat: &Beat) -> Option<Cue> {
        // (He drinks to it as it's lit.)
        (matches!(beat, Beat::Bridge) && self.night.is_none()).then_some(Cue { act: DRINKS, after: LIT + 0.15, waited: 0.0 })
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Stops { .. } => 1.1,
            Beat::Freezes { .. } => 0.45,
            Beat::Wins { .. } => 0.95,
            Beat::Grows { .. } => 0.36,
            Beat::Bridge => 1.95,
            Beat::Night { .. } => f32::INFINITY,
            Beat::In { .. } => 1.6,
            Beat::Spin { .. } => 0.22,
            Beat::More { .. } => 1.1,
            _ => 0.06,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Stops { .. } => {
                if t >= d.long {
                    self.behind(CRYSTAL);
                }
                t >= d.long
            }
            Beat::Wins { wins } => {
                while (d.step as usize) < wins.len() && t >= 0.11 * d.step as f32 {
                    let w = &wins[d.step as usize];
                    let c = Self::LOOK.lights[d.step as usize % 5];
                    self.lines.push((w.line as usize, w.reels as usize, k.clock, c));
                    for x in 0..w.reels as usize {
                        let row = LINES[w.line as usize][x];
                        let i = x * ROWS + row as usize;
                        // (As the light comes by.)
                        let then = x as f64 * LEAP;
                        if self.ice[x].ice.size > 0 && self.ice[x].ice.row == row {
                            if k.clock - self.ice[x].hit > 0.3 {
                                self.ice[x].hit = k.clock + then;
                            }
                        } else if self.reels.cells[i].lit.is_none() {
                            self.reels.cells[i].lit = Some(k.clock + then);
                            k.fx.sparks(now + then / k.pace() as f64, lay.at(i), 5, side * 3.2, side * 0.13, c, 0.6, Layer::Board);
                        }
                    }
                    k.won += w.pays as u64;
                    k.counts(k.paid + k.won, 0.3);
                    if wins.len() <= 3 {
                        // (Over one of its reels where no crystal's in the way, if there is one.)
                        let row = |x: usize| LINES[w.line as usize][x];
                        let bare = |x: &usize| !(self.ice[*x].ice.size > 0 && self.ice[*x].ice.row == row(*x));
                        let mut on: Vec<usize> = (0..w.reels as usize).filter(bare).collect();
                        if on.is_empty() {
                            on = (0..w.reels as usize).collect();
                        }
                        let over: Vec<Pos2> = on.iter().map(|x| lay.at(x * ROWS + row(*x) as usize)).collect();
                        k.tells(w.pays as u64, &over, over[(over.len() - 1) / 2], 0.42, 0.0, lay);
                        k.later((w.reels - 1) as f64 * LEAP);
                    }
                    if d.step > 0 {
                        house.sound(Sound { name: "line", loud: 0.5, pan: 0.0, cents: climb(d.step as usize) });
                    }
                    d.step += 1;
                }
                if d.step as usize == wins.len() && wins.len() > 3 {
                    d.step += 1;
                    k.say(&commas(k.chips(k.won)), lay.reels.center(), 0.8, GOLD);
                }
                if t >= d.long {
                    self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                }
                t >= d.long
            }
            Beat::Bridge => {
                // One after another, from this side to the other.
                while (d.step as usize) < COLS && t >= STEP * d.step as f32 {
                    let c = d.step as usize;
                    self.ice[c].hit = k.clock;
                    let at = lay.at(c * ROWS + self.ice[c].ice.row as usize);
                    k.fx.sparks(now, at, 16, side * 4.4, side * 0.15, SNOW, 0.6, Layer::Board);
                    house.sound(Sound { name: "step", loud: 1.0, pan: c as f32 * 0.2 - 0.4, cents: climb(c) });
                    d.step += 1;
                }
                if d.step as usize == COLS && t >= LIT {
                    d.step += 1;
                    k.say(if self.night.is_some() { "THE BRIDGE HOLDS!" } else { "FROZEN!" }, lay.reels.center(), 1.1, ICE);
                    k.fx.flash(now, ICE, 0.35, 0.5);
                    k.fx.shake(now, 8.0, 0.4);
                    for c in 0..COLS {
                        self.ice[c].hit = k.clock;
                    }
                    house.sound(Sound { name: "bridge", loud: 1.0, pan: 0.0, cents: 0 });
                }
                t >= d.long
            }
            Beat::Night { .. } => {
                if d.step == 0 && t >= 0.35 {
                    d.step = 1;
                    k.asks();
                }
                k.answered() && more
            }
            _ => t >= d.long,
        }
    }

    fn steps(&mut self, k: &mut Kit, dt: f32, now: f64, lay: &Lay, house: &mut dyn House) {
        let want = if self.night.is_some() { 1.0 } else { 0.0 };
        self.inside += (want - self.inside) * (1.0 - (-1.8 * dt).exp());
        self.scene = comes(self.scene, want, dt * k.pace());
        let cold = (self.frozen() as f32 / COLS as f32).powf(1.6);
        self.cold += (cold - self.cold) * (1.0 - (-3.0 * dt).exp());
        // (Another bet has ice of its own: it's there as soon as that's looked at.)
        if k.still && self.kept != k.kept && self.night.is_none() && !self.reels.running() {
            self.kept = k.kept;
            self.becomes(&unpack(k.kept).unwrap_or_default(), k.clock);
            self.behind(CRYSTAL);
        }
        let clock = k.clock;
        self.melts.retain(|m| clock - m.2 < 1.0);
        let side = lay.side();
        for c in self.reels.lands(k.clock) {
            let pan = c as f32 / 4.0 * 0.8 - 0.4;
            house.sound(Sound { name: "land", loud: 0.7, pan, cents: c as i32 * 45 });
            for i in c * ROWS..(c + 1) * ROWS {
                if self.reels.cells[i].sym == CRYSTAL {
                    house.sound(Sound { name: "crystal", loud: 0.9, pan, cents: climb(self.frozen()) });
                    k.fx.add(Bit { at: lay.at(i), size: (side * 0.5, side * 1.9), born: now, life: 0.45, cell: bit::RING, c: ICE, a: 0.9, layer: Layer::Board, ..Default::default() });
                }
            }
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, _house: &mut dyn House) {
        self.backdrop(k, p, lay, hall, now);
        self.window(k, p, lay, now);
        if let Some(f) = k.art.here("frame", How::AsItIs) {
            pic(p, f.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, mix(Color32::WHITE, Color32::from_rgb(196, 206, 255), 0.6 * self.inside));
        }
        // Its name, over his head.
        k.logo(p, lay, vec2(1_300.0, 1_071.0), lay.frame.right() - 60.0 * lay.k, PLACE.top / PLACE.him.y, now);
        self.himself(k, p, lay, now);
        // How many there are, in words; and in the night which spin it is.
        let n = self.frozen();
        let words = match (self.night, n) {
            (Some(_), _) if self.bridge.is_some() => "The bridge holds".to_string(),
            (Some(_), 0) => "Ice is for keeps".to_string(),
            (Some(_), n) => format!("{n} frozen for good"),
            (None, 0) => "Ready to freeze".to_string(),
            (None, COLS) => "A bridge!".to_string(),
            (None, n) => format!("{n} of {COLS} frozen"),
        };
        k.plate(p, lay.meter, &words);
        if let Some((n, of)) = self.night.filter(|n| n.0 > 0) {
            k.plate(p, counter(lay), &format!("Spin {n} of {of}"));
        }
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        let (Some(syms), Some(fx)) = (k.art.here("symbols", How::AsItIs), k.art.here("fx", How::AsItIs)) else { return };
        let mid = pos2(r.center().x, r.top() + r.height() * 0.250);
        pic(p, fx.id(), uv(bit::SOFT), mid, vec2(r.width() * 1.3, r.height() * 0.55), 0.0, light([EMBER, ICE, GOLD][way], (0.24 + 0.12 * hot) * a));
        pic(p, syms.id(), sixteenth(WAYS[way].2), mid, Vec2::splat(r.width() * (0.74 + 0.05 * hot)), 0.03 * (now as f32 * 1.6 + way as f32).sin(), ink(Color32::WHITE, a));
        // What a crystal's like there as it freezes.
        let big = (r.width() * 0.30).min(r.height() * 0.165);
        let at = pos2(r.center().x, on_card(r, s.max(0.55)).0.top() - big * 0.53);
        if a > 0.5 {
            let size = RULES.sizes[way];
            self.frozen_at(k, p, at, big, &Held { ice: Ice { row: 0, size, left: HOLDS }, was: size, ..NONE }, 9.0, true, way as u64, now);
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(214, 228, 246));
        let how = if RULES.sizes[way] == 1 { "Crystals freeze as they are".to_string() } else { format!("Crystals freeze {} times as big", RULES.sizes[way]) };
        k.way(p, r, z, WAYS[way].0, &format!("{} spins", RULES.spins[way]), WAYS[way].1, &how, soft, a, house);
        k.too(p, r, z, if self.begins > 1 { "Two are frozen already" } else { "Frozen for good" }, a);
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("him", How::AsItIs) {
            let size = fits(vec2(900.0, 1_414.0), r.size());
            pic(p, t.id(), WHOLE, r.center(), size, 0.02 * (now * 1.3).sin(), ink(Color32::WHITE, a));
        }
    }

    fn seated(&self) -> bool {
        self.night.is_some()
    }

    fn music(&self) -> &'static str {
        if self.night.is_some() { "night" } else { "fjord" }
    }

    fn badge(&self, way: u8) -> usize {
        // (The crystal, the bridge, and the ship. The ice by itself, with nothing in it, is an empty frame.)
        match way {
            2 => BRIDGE,
            3 => SHIP as usize,
            _ => CRYSTAL as usize,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "A crystal stays frozen for three spins more.",
            "What's frozen keeps till tomorrow. It's cold enough.",
            "Five reels frozen, and he walks across.",
            "In the great winter, ice is for keeps.",
            "Every line a crystal's part of makes it bigger.",
            "Two crystals on one line? Add them up.",
            "His daughter does his beard. Every daisy stays.",
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What's in the sheet is where it's looked for: its last pieces, too.
    #[test]
    fn whats_in_the_sheet() {
        assert_eq!((CRYSTAL as usize + 1, BLOCK + 2), (BLOCK, BRIDGE));
        assert!(strip(0).0 == SHIP && (0..200).all(|n| (strip(n).0 as usize) < BLOCK));
    }
}
