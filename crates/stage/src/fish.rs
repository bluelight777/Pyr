//! Fish & Chips, as it's seen: a kiosk on a pier with the sea in its window, and Gary beside it in his dinner jacket, as big as what he's had to eat.
//!
//! What it has in common with the other machines is in `kit.rs`, and its reels in `reels.rs`. Its own are the fish: they've a price on them, they fly into his mouth just as it shuts, and he grows. At low tide the
//! sea's gone out of the window and what lands there lies on the sand till he comes.

use std::collections::VecDeque;

use egui::{Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::fish::{Beat, CELLS, COLS, FISH, GARY, PARCEL, Places, ROWS, RULES, SIZES, TIDE, size, which};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{Sky, WHOLE, bubble, comes, ink, light, mix, pic, pic4, quad, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, glassy, uv};
use crate::kit::{BLINK, Cue, Doing, GLAD, Kit, Lay, Look, Place, Scene, climb, fits, hash, sixteenth};
use crate::num::{brief, close, commas};
use crate::reels::{LEAP, Reels, Way};
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "plate" => kept("fish/plate.webp"),
        "letters" => kept("fish/letters.webp"),
        "symbols" => kept("fish/symbols.webp"),
        "numbers" => kept("fish/numbers.webp"),
        "titles" => kept("fish/titles.webp"),
        "signs" => kept("fish/signs.webp"),
        "frame" => kept("fish/frame.webp"),
        "logo" => kept("fish/logo.webp"),
        "back" => kept("fish/back.webp"),
        "back2" => kept("fish/back2.webp"),
        "him" => kept("fish/him.webp"),
        _ => return None,
    })
}

/// Its film.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("fish/him.mp4"))
}

include!("../assets/fish/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 208, 98);
const SEA: Color32 = Color32::from_rgb(70, 214, 226);
const CORAL: Color32 = Color32::from_rgb(255, 112, 92);
const SAND: Color32 = Color32::from_rgb(238, 206, 150);
const NIGHT: Color32 = Color32::from_rgb(8, 22, 40);
const CREAM: Color32 = Color32::from_rgb(255, 244, 220);

/// In the sheet: a sardine, a snapper, a tuna, a koi, one after another from here.
const SWIMS: u8 = 12;
/// And what's left of one that he's had.
const BONES: u8 = 11;
/// How long that flies, from his mouth back to where it swam (seconds).
const THROWN: f64 = 0.42;
/// The colour each is worth.
const SHINES: [Color32; 4] = [Color32::from_rgb(170, 210, 235), CORAL, Color32::from_rgb(90, 150, 255), GOLD];

include!("../assets/fish/plate.rs");

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 2234.0, y: 1561.0 },
    window: Rect { min: Pos2 { x: 275.0, y: 282.0 }, max: Pos2 { x: 1958.0, y: 1388.0 } },
    cols: COLS,
    rows: ROWS,
    sum: Pos2 { x: 1117.0, y: 1470.0 },
    meter: Rect { min: Pos2 { x: 250.0, y: 1408.0 }, max: Pos2 { x: 650.0, y: 1540.0 } },
    him: Vec2 { x: 720.0, y: 1094.0 },
    top: 127.0,
    ends: 0.965,
    lap: 150.0,
    tall: 0.80,
    left: false,
};

/// How high the plate at his feet is, of the page's height.
const GAUGE: f32 = 0.105;

/// The three tides, as they're said.
const WAYS: [(&str, &str); 3] = [("A long afternoon", "Small fry, and plenty of it."), ("A stiff breeze", "Some of everything."), ("The big one", "Tuna and koi, big ones only.")];

/// How long till he bites, once he's come up (seconds).
const BITES: f32 = 0.95;
/// How long one of them flies to him.
const SWIMS_IN: f32 = 0.46;
/// What he does when he's glad: thumbs up.
const THUMBS: usize = 1;

/// What runs past in the reels, about as often as it falls.
fn strip(n: u64) -> (u8, u32) {
    const MANY: [u8; 40] = [0, 1, 1, 2, 2, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 7, 7, 7, 7, 7, 7, 8, 8, 8, 3, 2, 10, 4, 5, 6, 7, 1, 8];
    let s = MANY[(n % 40) as usize];
    (s, if s == FISH { [20, 30, 50, 100, 200, 500][(n / 40 % 6) as usize] } else { 0 })
}

fn each(at: Places) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |i| at & (1 << i) != 0)
}

pub struct Fish {
    reels: Reels,
    /// What he's had, as the house keeps it; and at low tide how often he's eaten.
    eaten: u32,
    /// (What was kept as that was looked at last.)
    kept: u64,
    meals: Option<usize>,
    /// How many times over he pays, and since when that's so.
    times: (u32, f64),
    /// How big he is just now, and how fast he's getting bigger.
    big: (f32, f32),
    /// Which spin it is out there, of how many.
    tide: Option<(u32, u32)>,
    /// How far out the tide is, as it's seen.
    out: f32,
    /// How far its own scene has come in behind it all, evenly from 0 to 1.
    scene: f32,
    /// Fish that lie on the sand, whatever goes by.
    lies: Places,
    /// They're on their way to him, since then: from where, which, what it's worth, and when each sets off.
    flies: Vec<(Pos2, u8, u32, f64)>,
    /// What he's left of them is on its way back: to which place, from where, and when each sets off.
    spits: Vec<(usize, Pos2, f64)>,
    /// As it's asked which tide: how many times over he pays from the start.
    begins: u32,
}

/// How far under its middle a fish has its price: all of it still in its own cell.
const PRICE: f32 = 0.31;

impl Fish {
    /// How big he's to be, by what he's had.
    fn wants(&self) -> f32 {
        match self.meals {
            Some(m) => 0.76 + 0.30 * m as f32 / (TIDE.len() - 1) as f32,
            None => [0.72, 0.83, 0.94, 1.06][size(self.eaten)],
        }
    }

    /// Where his picture goes, as big as he is: his shoes stay where they are.
    fn him(&self, lay: &Lay) -> Option<Rect> {
        let r = lay.him?;
        let foot = pos2(r.center().x, r.bottom() - r.height() * 0.034);
        Some(Rect::from_min_max(foot + (r.min - foot) * self.big.0, foot + (r.max - foot) * self.big.0))
    }

    /// Where they fly to: his mouth, or if he isn't to be seen the place on the reels where he came up.
    fn mouth(&self, lay: &Lay, from: Places) -> Pos2 {
        match self.him(lay) {
            Some(r) => r.min + r.size() * vec2(0.39, 0.32),
            None => each(from).next().map_or(lay.reels.center(), |i| lay.at(i)),
        }
    }

    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d) = (lay.area, smooth(self.scene, 0.0, 1.0));
        let (Some(fx), Some(back)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let low = (d > 0.0).then(|| k.art.here("back2", How::AsItIs)).flatten();
        let t = now as f32;
        let sky = Sky::new(Rect::from_center_size(area.center(), area.size() * 1.03).translate(hall + vec2((now * 0.13).sin() as f32 * area.width() * 0.006, (now * 0.21).cos() as f32 * area.height() * 0.006)));
        let tall = sky.tall();
        if let Some(low) = low {
            // (The tide goes out. What's bare then has a picture of its own, and the sea sinks away off it, with a soft edge and foam along it; over the water the one evening goes over into the other.)
            const WATER: (f32, f32) = (0.365, 0.425);
            sky.draws(p, low.id(), Color32::WHITE);
            let (above, edge) = (ink(Color32::WHITE, 1.0 - smooth(d, 0.0, 0.5)), ink(Color32::WHITE, 1.0 - smooth(d, 0.0, 0.12)));
            let sea = sky.moved(vec2(0.0, tall * 0.68 * d));
            if d < 0.5 {
                sky.band(p, back.id(), (0.0, WATER.0), (above, above));
            }
            if d < 1.0 {
                sea.band(p, back.id(), WATER, (edge, Color32::WHITE));
                sea.band(p, back.id(), (WATER.1, 1.0), (Color32::WHITE, Color32::WHITE));
                let foam = 0.55 * (d * std::f32::consts::PI).sin();
                for (dy, high, a) in [(0.045f32, 0.030f32, 1.0f32), (0.075, 0.085, 0.45)] {
                    pic(p, fx.id(), uv(bit::SOFT), sea.at(0.5, WATER.0 + dy), vec2(area.width() * 1.7, tall * high), 0.0, light(CREAM, foam * a));
                }
            }
            // The pools shine, and what's in the chest.
            let mut m = Mesh::with_texture(fx.id());
            for (i, (x, y, w)) in [(0.390f32, 0.700f32, 0.16f32), (0.600, 0.748, 0.24), (0.605, 0.614, 0.20), (0.520, 0.930, 0.22)].into_iter().enumerate() {
                let a = 0.16 + 0.08 * (t * (0.8 + 0.2 * i as f32) + i as f32 * 2.0).sin();
                quad(&mut m, uv(bit::SOFT), sky.at(x, y), vec2(tall * w, tall * 0.035), 0.0, light(Color32::from_rgb(255, 214, 170), a * smooth(d, 0.6, 1.0)));
            }
            quad(&mut m, uv(bit::SOFT), sky.at(0.790, 0.815), vec2(tall * 0.34, tall * 0.20), 0.0, light(GOLD, (0.24 + 0.05 * (t * 1.7).sin()) * smooth(d, 0.6, 1.0)));
            for i in 0..7u64 {
                let a = (0.5 + 0.5 * (t * (1.3 + hash(i, 81)) + 6.3 * hash(i, 82)).sin()).powi(6);
                quad(&mut m, uv(bit::GLINT), sky.at(0.745 + 0.095 * hash(i, 83), 0.795 + 0.045 * hash(i, 84)), Vec2::splat(tall * (0.020 + 0.022 * hash(i, 85))), 0.4 * t, light(CREAM, a * smooth(d, 0.7, 1.0)));
            }
            p.add(Shape::mesh(m));
        } else {
            sky.draws(p, back.id(), Color32::WHITE);
        }
        // The bulbs on their strings, the windows and the lighthouse: the same whether the sea's there or not.
        let mut m = Mesh::with_texture(fx.id());
        for (i, (x, y, big)) in [(0.012f32, 0.140f32, 0.30f32), (0.105, 0.185, 0.20), (0.155, 0.200, 0.26), (0.850, 0.190, 0.26), (0.986, 0.140, 0.30), (0.627, 0.268, 0.09)].into_iter().enumerate() {
            let a = 0.24 + 0.06 * (t * (2.0 + i as f32 * 0.7) + i as f32).sin();
            quad(&mut m, uv(bit::SOFT), sky.at(x, y), Vec2::splat(tall * big), 0.0, light(Color32::from_rgb(255, 196, 110), a));
        }
        for (i, (x, y)) in [(0.217f32, 0.045f32), (0.240, 0.076), (0.262, 0.101), (0.284, 0.120), (0.302, 0.131), (0.318, 0.136), (0.332, 0.139), (0.810, 0.028), (0.786, 0.066), (0.762, 0.095), (0.738, 0.118), (0.717, 0.128), (0.696, 0.133)].into_iter().enumerate() {
            let a = 0.40 + 0.12 * (t * (1.4 + 0.37 * (i % 5) as f32) + i as f32 * 1.9).sin();
            quad(&mut m, uv(bit::SOFT), sky.at(x, y), Vec2::splat(tall * 0.065), 0.0, light(Color32::from_rgb(255, 200, 118), a));
        }
        p.add(Shape::mesh(m));
        // Light going about under water, and bubbles.
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..7u64 {
            let t = now as f32 * (0.10 + 0.04 * hash(i, 1)) + hash(i, 2) * 6.0;
            quad(&mut m, uv(bit::SOFT), pos2(area.left() + area.width() * (0.1 + 0.8 * hash(i, 3) + 0.05 * t.sin()), area.top() + area.height() * (0.72 + 0.2 * hash(i, 4))), vec2(area.width() * 0.30, area.height() * 0.10), 0.2 * t.cos(), light(SEA, 0.12 * (1.0 - d)));
        }
        for i in 0..34u64 {
            let t = (now * (0.028 + 0.036 * hash(i, 5) as f64) + hash(i, 6) as f64).fract() as f32;
            let at = pos2(area.left() + area.width() * (hash(i, 7) + 0.008 * (now as f32 * 1.0 + i as f32).sin()), area.bottom() - area.height() * 0.60 * t);
            bubble(&mut m, glassy(), at, Vec2::splat(area.height() * (0.008 + 0.014 * hash(i, 8))), Color32::from_rgb(150, 218, 232), 0.62 * (1.0 - d) * (t * std::f32::consts::PI).sin());
        }
        p.add(Shape::mesh(m));
    }

    fn window(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (r, side, d) = (lay.reels, lay.side(), smooth(self.out, 0.0, 1.0));
        let in_it = r.expand2(vec2(14.0, 14.0) * lay.k);
        let clip = p.with_clip_rect(in_it.intersect(p.clip_rect()));
        let (hi, lo) = (mix(Color32::from_rgb(24, 116, 146), Color32::from_rgb(214, 170, 108), d), mix(Color32::from_rgb(6, 34, 66), Color32::from_rgb(150, 104, 60), d));
        pic4(&clip, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), in_it, [hi, hi, lo, lo]);
        // Light through the water; at low tide puddles on the sand.
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..9u64 {
            let t = now as f32 * 0.22 + hash(i, 31) * 9.0;
            let x = r.left() + r.width() * (hash(i, 32) + 0.05 * t.sin());
            quad(&mut m, uv(bit::SOFT), pos2(x, r.top() + r.height() * 0.40), vec2(side * 0.6, r.height() * 1.6), 0.26, light(Color32::from_rgb(120, 230, 240), 0.10 * (1.0 - d) * (0.6 + 0.4 * (t * 1.7).sin())));
            if d > 0.0 {
                quad(&mut m, uv(bit::SOFT), pos2(r.left() + r.width() * hash(i, 33), r.top() + r.height() * hash(i, 34)), vec2(side * (1.0 + hash(i, 35)), side * 0.35), 0.0, ink(Color32::from_rgb(96, 62, 36), 0.30 * d));
            }
        }
        clip.add(Shape::mesh(m));
        for c in 1..COLS {
            let x = r.left() + c as f32 * lay.cell.x;
            clip.rect_filled(Rect::from_min_max(pos2(x - 1.0, in_it.top()), pos2(x + 1.0, in_it.bottom())), 0.0, Color32::from_black_alpha(54));
        }
        // The reel that might bring the third parcel.
        let two = self.reels.cells.iter().enumerate().filter(|(i, c)| c.sym == PARCEL && self.reels.stands(i / ROWS)).count() >= 2;
        if two && let Some(c) = (0..COLS).find(|c| !self.reels.stands(*c)) {
            let q = Rect::from_min_size(pos2(r.left() + c as f32 * lay.cell.x, in_it.top()), vec2(lay.cell.x, in_it.height()));
            let a = 0.42 + 0.16 * (now as f32 * 14.0).sin();
            pic4(&clip, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), q, [light(GOLD, a), light(GOLD, a), light(CORAL, a * 0.5), light(CORAL, a * 0.5)]);
        }
        k.fx.draw(&clip, fx.id(), Layer::Under, now);
        let flying = !self.flies.is_empty();
        let bob = |i: usize| (now as f32 * 2.2 + i as f32 * 1.3).sin();
        self.reels.draw(k, &clip, lay, now, |s| {
            let mut w = Way { big: 1.0, ..Way::default() };
            match s.sym {
                FISH => {
                    let kind = which(s.worth);
                    w.show = Some(SWIMS + kind as u8);
                    w.big = [0.98, 1.04, 1.12, 1.16][kind];
                    w.glow = Some((SHINES[kind].gamma_multiply(if s.fast > 0.3 { 0.2 } else { 0.55 }), 1.7));
                    if s.i.is_some() {
                        w.turn = 0.05 * bob(s.i.unwrap_or(0));
                    }
                    w.hide = s.i.is_some_and(|i| flying || self.lies & 1 << i != 0);
                }
                GARY => {
                    (w.big, w.glow, w.rays) = (1.14, Some((SEA, 2.0)), Some(SEA.gamma_multiply(0.6)));
                    w.turn = if s.i.is_some() { 0.05 * (now as f32 * 5.0).sin() } else { 0.0 };
                }
                BONES => {
                    (w.big, w.hide) = (1.0, s.i.is_some_and(|i| self.spits.iter().any(|b| b.0 == i)));
                    w.turn = s.i.map_or(0.0, |i| 0.06 * bob(i));
                }
                PARCEL => (w.big, w.glow, w.rays) = (1.08, Some((GOLD, 2.0)), Some(GOLD.gamma_multiply(0.7))),
                _ => {}
            }
            w
        });
        // Fish that lie there while the rest goes by.
        if self.lies != 0
            && !flying
            && let Some(syms) = k.art.here("symbols", How::AsItIs)
        {
            for i in each(self.lies) {
                let at = lay.at(i);
                let kind = which(self.reels.cells[i].worth);
                let tile = Rect::from_center_size(at, lay.cell).shrink(3.0 * lay.k);
                clip.rect_filled(tile, CornerRadius::same((18.0 * lay.k) as u8), mix(Color32::from_rgb(196, 150, 92), Color32::from_rgb(150, 106, 62), 0.3));
                clip.rect_stroke(tile, CornerRadius::same((18.0 * lay.k) as u8), Stroke::new((3.0 * lay.k).max(1.0), ink(SHINES[kind], 0.8)), StrokeKind::Inside);
                pic(&clip, fx.id(), uv(bit::SOFT), at, Vec2::splat(side * 1.7), 0.0, light(SHINES[kind], 0.34));
                // (It isn't best pleased.)
                let flop = ((now * 0.45 + hash(i as u64, 50) as f64).fract() as f32 - 0.86).max(0.0) / 0.14;
                let hop = (flop * std::f32::consts::PI).sin();
                pic(&clip, syms.id(), sixteenth(SWIMS as usize + kind), at - vec2(0.0, side * 0.14 * hop), Vec2::splat(side * [0.98, 1.04, 1.12, 1.16][kind]), 0.16 * (flop * 25.0).sin() * hop, Color32::WHITE);
            }
        }
        // What each is worth, on a tag under it.
        if !flying {
            for (i, c) in self.reels.cells.iter().enumerate() {
                let here = self.lies & 1 << i != 0 || self.reels.stands(i / ROWS);
                if !matches!(c.sym, FISH | BONES) || !here || c.worth == 0 || (self.reels.lit() && c.lit.is_none()) {
                    continue;
                }
                let off = if self.lies & 1 << i != 0 { 0.0 } else { self.reels.springs(i / ROWS, k.clock) * lay.cell.y };
                self.tag(k, &clip, lay.at(i) + vec2(0.0, side * PRICE + off), c.worth, side, 1.0);
            }
        }
        k.fx.draw(&clip, fx.id(), Layer::Board, now);
    }

    /// A price, on a place that's so wide: all of it, and within that.
    fn tag(&self, k: &Kit, p: &Painter, at: Pos2, worth: u32, side: f32, a: f32) {
        let text = close(k.chips(worth as u64), 7);
        let high = side * 0.25f32.min(0.98 / (k.glyphs.wide(&text, 1.0) + 0.9));
        let wide = k.glyphs.wide(&text, high);
        let r = Rect::from_center_size(at, vec2(wide + high * 0.9, high * 1.42));
        p.rect_filled(r, CornerRadius::same((r.height() / 2.0).min(60.0) as u8), ink(NIGHT, 0.86 * a));
        p.rect_stroke(r, CornerRadius::same((r.height() / 2.0).min(60.0) as u8), Stroke::new((high * 0.07).max(1.0), ink(SHINES[which(worth)], a)), StrokeKind::Inside);
        k.number(p, &text, at, high, a);
    }

    /// They fly to him, each on a way of its own, and are there as he bites.
    fn flight(&self, k: &Kit, p: &Painter, lay: &Lay, to: Pos2) {
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let side = lay.side();
        for (n, (from, kind, worth, at)) in self.flies.iter().enumerate() {
            let t = (k.clock - at) as f32;
            if !(0.0..1.0).contains(&(t / SWIMS_IN)) {
                if t < 0.0 {
                    pic(p, syms.id(), sixteenth(SWIMS as usize + *kind as usize), *from, Vec2::splat(side * 1.05), 0.10 * (k.clock as f32 * 30.0 + n as f32).sin(), Color32::WHITE);
                    self.tag(k, p, *from + vec2(0.0, side * PRICE), *worth, side, 1.0);
                }
                continue;
            }
            let u = t / SWIMS_IN;
            let e = u * u * (3.0 - 2.0 * u);
            let d = to - *from;
            let q = *from + d * e + vec2(0.0, -side * (1.1 + 0.5 * hash(n as u64, 3)) * (u * std::f32::consts::PI).sin());
            pic(p, fx.id(), uv(bit::SOFT), q, Vec2::splat(side * 1.4), 0.0, light(SHINES[*kind as usize], 0.6));
            pic(p, syms.id(), sixteenth(SWIMS as usize + *kind as usize), q, Vec2::splat(side * (1.05 - 0.5 * e)), 0.5 * (u * 20.0 + n as f32).sin() * (1.0 - u) - 0.9 * e, Color32::WHITE);
        }
    }

    /// What he's left of them flies back head over tail to where it swam.
    fn spat(&self, k: &Kit, p: &Painter, lay: &Lay) {
        let Some(syms) = k.art.here("symbols", How::AsItIs) else { return };
        let side = lay.side();
        for (n, (i, from, at)) in self.spits.iter().enumerate() {
            let u = ((k.clock - at) / THROWN).min(1.0) as f32;
            if u > 0.0 {
                let q = *from + (lay.at(*i) - *from) * u - vec2(0.0, side * (0.9 + 0.7 * hash(n as u64, 5)) * (u * std::f32::consts::PI).sin());
                pic(p, syms.id(), sixteenth(BONES as usize), q, Vec2::splat(side * (0.45 + 0.55 * u)), -std::f32::consts::TAU * (1.0 - u), Color32::WHITE);
            }
        }
    }

    /// How many times over he pays, and how much more he has to have for the next. (With no room for him it's on the counter, unless that says which spin it is.)
    fn plate(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let q = match lay.at_the_feet(GAUGE) {
            Some(q) => q,
            None if self.tide.is_none() => lay.meter,
            None => return,
        };
        let (of, full, words) = match self.meals {
            Some(m) => {
                let last = m + 1 >= TIDE.len();
                (TIDE[m], if last { 1.0 } else { m as f32 / (TIDE.len() - 1) as f32 }, if last { "as big as he gets".to_string() } else { format!("next meal: x{}", TIDE[m + 1]) })
            }
            None => {
                let s = size(self.eaten);
                match SIZES.get(s + 1) {
                    Some(next) => (SIZES[s].1, (self.eaten - SIZES[s].0) as f32 / (next.0 - SIZES[s].0) as f32, format!("{} fish to x{}", next.0 - self.eaten, next.1)),
                    None => (SIZES[s].1, 1.0, "one last meal".to_string()),
                }
            }
        };
        k.gauge(p, q, &format!("x{of}"), self.times.1, full, &words, [Color32::from_rgb(24, 110, 140), Color32::from_rgb(214, 120, 40)], now);
    }

    fn himself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = self.him(lay) else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let foot = pos2(r.center().x - r.width() * 0.02, r.bottom() - r.height() * 0.034);
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.05), r.size() * vec2(1.3, 1.0), 0.0, light(mix(SEA, SAND, self.out), 0.20 + 0.03 * (now as f32 * 1.3).sin()));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.85, r.width() * 0.15), 0.0, ink(Color32::BLACK, 0.8));
        if k.actor.draws(p, r, now, Color32::WHITE) {
            return;
        }
        let Some(t) = k.art.here("him", How::AsItIs) else { return };
        let h = r.height() * 0.854;
        pic(p, t.id(), WHOLE, pos2(r.center().x, foot.y - h / 2.0), vec2(h * 900.0 / 1_419.0, h * (1.0 + 0.008 * (now as f32 * 1.8).sin())), 0.0, Color32::WHITE);
    }

    /// He pays so many times over from now on.
    fn pays(&mut self, k: &Kit, times: u32) {
        if self.times.0 != times {
            self.times = (times, k.clock);
        }
    }
}

impl Fish {
    /// He's had what's been kept for me.
    fn remembers(&mut self, k: &Kit) {
        (self.kept, self.eaten) = (k.kept, k.kept as u32);
        self.pays(k, SIZES[size(self.eaten)].1);
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        self.eaten as u64
    }
}

impl Scene for Fish {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/fish/numbers.json"),
        titles: include_str!("../assets/fish/titles.json"),
        plate: Some(SLAB),
        letters: Some(("letters", include_str!("../assets/fish/letters.json"))),
        signs: include_str!("../assets/fish/signs.json"),
        signed: &["GULP!", "LAST SPIN", "LOW TIDE", "+3 SPINS", "BIGGER!"],
        gold: GOLD,
        night: NIGHT,
        lights: [SEA, GOLD, CORAL, Color32::from_rgb(190, 214, 235), Color32::from_rgb(255, 226, 120)],
        sign: 2,
        asks: "How long does it stay out? Each tide is worth the same.",
        home: "Gary saved you",
    };
    const CAST: Cast = Cast { film: "him", pieces: include_str!("../assets/fish/him.json"), moods: &[Mood { stands: "stands", into: &[None], sways: 0.0 }], acts: &[Act(&["bites"]), Act(&["thumbs"])], joy: Some(THUMBS) };

    fn new() -> Fish {
        // (Something to look at before the first spin.)
        const FIRST: [(u8, u32); CELLS] = [(5, 0), (8, 50), (0, 0), (7, 0), (4, 0), (3, 0), (8, 200), (6, 0), (2, 0), (9, 0), (1, 0), (4, 0), (8, 1_000), (5, 0), (7, 0), (3, 0), (6, 0), (10, 0), (8, 2_500), (2, 0)];
        Fish { reels: Reels::new(COLS, ROWS, strip, |i| FIRST[i]), eaten: 0, kept: 0, meals: None, times: (1, -10.0), big: (0.80, 0.0), tide: None, out: 0.0, scene: 0.0, lies: 0, flies: Vec::new(), spits: Vec::new(), begins: 1 }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Fish(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        let lay = Lay::of(area, &PLACE).clear_of_the_feet(GAUGE);
        // (Which one it is stands on the counter then.)
        if self.tide.is_some() { lay.past_the_meter() } else { lay }
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 1.25 * dots * 4.0) as u32).clamp(256, 2_048);
        let soon = k.asking() || self.scene > 0.0;
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.06 * dots) as u32;
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.45 * dots) as u32).min(1_300)),
            a.pic(ctx, "back", How::AsItIs, sky),
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.5 * dots) as u32).min(900)),
        ];
        // (Low tide: it's there by the time the sea begins to go.)
        if soon {
            a.pic(ctx, "back2", How::AsItIs, sky);
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        self.flies.clear();
        self.spits.clear();
        self.lies = 0;
        if self.tide.take().is_some() {
            self.meals = None;
            house.music(Some("pier"));
        }
        self.remembers(k);
        if spun {
            self.reels.spins(k.clock, 0);
            house.sound(Sound { name: "spin", loud: 0.7, pan: 0.0, cents: 0 });
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        self.reels.back(k.clock);
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        if self.tide.is_some() {
            self.leaves(k, false, house);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, _next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        match beat {
            Beat::Stops { grid, worth, held } => {
                k.fresh();
                self.lies = *held;
                // (Two parcels already: what's left to come takes its time.)
                let parcels = |c: usize| grid[..c * ROWS].iter().filter(|s| **s == PARCEL).count();
                let first = (0..COLS).find(|c| parcels(*c) >= 2).unwrap_or(COLS);
                self.reels.stops(grid, Some(worth), since, |c| 0.12 + c as f64 * 0.17 + c.saturating_sub(first.saturating_sub(1)) as f64 * 0.75)
            }
            Beat::Wins { wins } => {
                for w in wins {
                    for i in each(w.at) {
                        // (From the left, one reel after the other.)
                        self.reels.cells[i].lit = Some(since + (i / ROWS) as f64 * LEAP);
                    }
                }
                let most = wins.iter().map(|w| w.reels).max().unwrap_or(3);
                k.chain += 1;
                house.sound(Sound { name: "win", loud: 0.85, pan: 0.0, cents: climb((most as usize - 3) * 2 + wins.len() - 1) });
                0.95 + 0.15 * (most - 3) as f32
            }
            Beat::Eats { from, .. } => {
                for i in each(*from) {
                    self.reels.cells[i].struck = Some(since);
                    k.fx.add(Bit { at: lay.at(i), size: (lay.side() * 0.6, lay.side() * 2.8), born: now, life: 0.55, cell: bit::RING, c: SEA, layer: Layer::Over, ..Default::default() });
                }
                house.sound(Sound { name: "gary", loud: 1.0, pan: 0.2, cents: 0 });
                f32::INFINITY
            }
            Beat::Fed { eaten, grew, sleeps } => {
                match &mut self.meals {
                    Some(m) => *m = (*eaten as usize).min(TIDE.len() - 1),
                    None => self.eaten = *eaten,
                }
                let times = self.meals.map_or(SIZES[size(self.eaten)].1, |m| TIDE[m]);
                self.pays(k, times);
                if *grew {
                    k.say("BIGGER!", lay.reels.center(), 1.0, GOLD);
                    house.sound(Sound { name: "grow", loud: 1.0, pan: 0.3, cents: climb(self.meals.unwrap_or(size(self.eaten))) / 2 });
                    1.0
                } else if *sleeps {
                    k.say("He's full. He sleeps it off.", lay.reels.center(), 0.42, CREAM);
                    house.sound(Sound { name: "burp", loud: 1.0, pan: 0.3, cents: 0 });
                    1.0
                } else {
                    0.05
                }
            }
            Beat::Over { won } => {
                self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                // (What wasn't eaten lies there; out here it stays.)
                self.lies = if self.tide.is_some() { (0..CELLS).filter(|i| self.reels.cells[*i].sym == FISH && self.reels.cells[*i].worth > 0).fold(0, |m, i| m | 1 << i) } else { 0 };
                if *won >= GLAD {
                    k.glad(THUMBS, 0.6, now);
                }
                if *won == 0 {
                    0.10
                } else {
                    k.banks(*won, 0.25);
                    0.30
                }
            }
            Beat::Parcels { at, pays } => {
                if *pays > 0 {
                    k.say(&commas(k.chips(*pays)), lay.reels.center(), 1.0, GOLD);
                    k.banks(*pays, 0.5);
                }
                k.glad(THUMBS, 0.9, now);
                0.55 + at.count_ones() as f32 * 0.24
            }
            Beat::Tide { times } => {
                self.begins = *times;
                house.sound(Sound { name: "tide", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::Out { spins, meals, .. } => {
                k.cards_down();
                (self.tide, self.meals, self.lies) = (Some((0, *spins)), Some(*meals as usize), 0);
                self.pays(k, TIDE[*meals as usize]);
                k.fx.flash(now, SAND, 0.5, 0.7);
                house.sound(Sound { name: "out", loud: 1.0, pan: 0.0, cents: 0 });
                house.music(Some("tide"));
                1.7
            }
            Beat::Spin { n, of } => {
                k.fresh();
                k.counts_from(k.paid);
                self.tide = Some((*n, *of));
                self.reels.spins(since, 0);
                house.sound(Sound { name: "spin", loud: 0.55, pan: 0.0, cents: 0 });
                if n == of {
                    k.say("LAST SPIN", lay.reels.center(), 1.0, GOLD);
                    house.sound(Sound { name: "last", loud: 0.9, pan: 0.0, cents: 0 });
                    1.0
                } else {
                    0.25
                }
            }
            Beat::More { spins } => {
                k.say(&format!("+{spins} SPINS"), lay.reels.center(), 1.1, GOLD);
                k.glad(THUMBS, 0.5, now);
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
        matches!(beat, Beat::Eats { .. }).then_some(Cue { act: 0, after: BITES, waited: BLINK })
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Stops { .. } => 0.95,
            Beat::Wins { wins } => 0.95 + 0.15 * (wins.iter().map(|w| w.reels).max().unwrap_or(3) - 3) as f32,
            Beat::Eats { .. } => BITES + 1.05,
            Beat::Parcels { .. } => 1.25,
            Beat::Tide { .. } => f32::INFINITY,
            Beat::Out { .. } => 1.7,
            Beat::Spin { .. } => 0.25,
            Beat::More { .. } => 1.1,
            _ => 0.05,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Wins { wins } => {
                while (d.step as usize) < wins.len() && t >= 0.16 + 0.12 * d.step as f32 {
                    let w = &wins[d.step as usize];
                    let n = w.at.count_ones() as f32;
                    let mid = each(w.at).map(|i| lay.at(i).to_vec2()).fold(Vec2::ZERO, |a, b| a + b) / n;
                    let over: Vec<Pos2> = each(w.at).map(|i| lay.at(i)).collect();
                    k.tells(w.pays as u64, &over, mid.to_pos2(), 0.50 + 0.07 * (w.reels - 3) as f32, 0.0, lay);
                    k.won += w.pays as u64;
                    k.counts(k.paid + k.won, 0.35);
                    for i in each(w.at) {
                        let then = (i / ROWS) as f64 * LEAP / k.pace() as f64;
                        k.fx.sparks(now + then, lay.at(i), 4, side * 3.4, side * 0.14, GOLD, 0.6, Layer::Board);
                    }
                    d.step += 1;
                }
                if t >= d.long {
                    self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                }
                t >= d.long
            }
            Beat::Eats { from, fish, sum, times } => {
                let to = self.mouth(lay, *from);
                if d.step == 0 {
                    d.step = 1;
                    // (All of them there in the last quarter of a second before he shuts it: whenever that is.)
                    let all: Vec<usize> = each(*fish).collect();
                    let there = k.clock + ((k.left(now) * k.pace()).max(BITES - t) - 0.04) as f64;
                    self.flies = all.iter().enumerate().map(|(n, i)| (lay.at(*i), which(self.reels.cells[*i].worth) as u8, self.reels.cells[*i].worth, there - SWIMS_IN as f64 - 0.24 * (all.len() - 1 - n) as f64 / all.len() as f64)).collect();
                }
                if d.step == 1 {
                    // (He bites when he bites; and if he couldn't be in time, or it's all pressed on, they're there before they're gone.)
                    if k.waits(now) || t < BITES - 0.05 || self.flies.iter().any(|f| k.clock < f.3 + SWIMS_IN as f64) {
                        return false;
                    }
                    (d.step, d.since) = (2, k.clock);
                    self.flies.clear();
                    // (He's had them, and spits out what he has no use for: that's there till the reels go on.)
                    for (n, i) in each(*fish).enumerate() {
                        self.reels.cells[i].sym = BONES;
                        self.spits.push((i, to, k.clock + 0.26 + 0.24 * n as f64 / fish.count_ones() as f64));
                    }
                    self.lies &= !*fish;
                    let won = *sum as u64 * *times as u64;
                    k.won += won;
                    k.counts(k.paid + k.won, 0.5);
                    let n = fish.count_ones() as f32;
                    k.say("GULP!", lay.reels.center() - vec2(0.0, side * 0.6), 0.85, CORAL);
                    // (The more there are the bigger it is, and so much lower: it never grows up into the sign.)
                    // (All that he's had: "1.1M" stood here for 1,164,000, over a sum that counted on to the whole of it.)
                    k.say(&brief(k.chips(won)), lay.reels.center() + vec2(0.0, side * (0.75 + 0.025 * (n - 5.0).max(0.0))), 0.9 + 0.05 * n, GOLD);
                    k.fx.shake(now, 6.0 + 2.0 * n.min(8.0), 0.35);
                    k.fx.add(Bit { at: to, size: (side * 0.6, side * 3.4), born: now, life: 0.45, cell: bit::RING, c: CREAM, layer: Layer::Over, ..Default::default() });
                    k.fx.sparks(now, to, 16 + 6 * n as usize, side * 7.0, side * 0.18, SEA, 0.8, Layer::Over);
                    for j in 0..10u64 {
                        k.fx.add(Bit { at: to, vel: vec2(hash(j, 1) - 0.7, -0.5 - hash(j, 2)) * side * 5.0, fall: side * 15.0, size: (side * 0.16, side * 0.06), spin: 5.0, born: now, life: 0.8, cell: bit::DOT, c: Color32::from_rgb(170, 230, 245), a: 0.8, light: false, layer: Layer::Over, ..Default::default() });
                    }
                    if won >= 1_000 {
                        k.fx.flash(now, GOLD, 0.16, 0.3);
                        house.sound(Sound { name: "slam", loud: 0.8, pan: 0.0, cents: 0 });
                    }
                    house.sound(Sound { name: "bite", loud: 1.0, pan: 0.35, cents: 0 });
                    // (He bulges as it goes down.)
                    self.big.1 += 1.1;
                    return false;
                }
                t >= 1.05
            }
            Beat::Parcels { at, .. } => {
                let n = (t / 0.24) as u32;
                while d.step <= n && d.step < at.count_ones() {
                    if let Some(i) = each(*at).nth(d.step as usize) {
                        self.reels.cells[i].lit = Some(k.clock);
                        k.fx.add(Bit { at: lay.at(i), size: (side * 0.6, side * 2.6), born: now, life: 0.5, cell: bit::RING, c: GOLD, layer: Layer::Board, ..Default::default() });
                        k.fx.sparks(now, lay.at(i), 20, side * 6.0, side * 0.18, GOLD, 0.7, Layer::Board);
                        house.sound(Sound { name: "parcel", loud: 1.0, pan: 0.0, cents: climb(d.step as usize) });
                    }
                    d.step += 1;
                }
                if t >= d.long {
                    self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                }
                t >= d.long
            }
            Beat::Tide { .. } => {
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
        let want = if self.tide.is_some() { 1.0 } else { 0.0 };
        self.out += (want - self.out) * (1.0 - (-1.8 * dt).exp());
        self.scene = comes(self.scene, want, dt * k.pace());
        // (He's as fat as I've fed him, at each bet: that's seen as soon as that's looked at.)
        if k.still && self.kept != k.kept && self.tide.is_none() {
            self.remembers(k);
        }
        // (He's a spring: he bulges, and settles to what he's come to be.)
        let to = self.wants();
        self.big.1 += ((to - self.big.0) * 62.0 - self.big.1 * 9.0) * dt;
        self.big.0 = (self.big.0 + self.big.1 * dt).clamp(0.6, 1.45);
        let side = lay.side();
        let (clock, loud) = (k.clock, 0.5 / (self.spits.len() as f32).sqrt().max(1.0));
        for (i, ..) in self.spits.extract_if(.., |(_, _, at)| clock >= *at + THROWN) {
            house.sound(Sound { name: "plop", loud, pan: (i / ROWS) as f32 / 4.0 * 0.8 - 0.4, cents: 420 });
            k.fx.sparks(now, lay.at(i), 4, side * 2.6, side * 0.12, CREAM, 0.45, Layer::Board);
        }
        for c in self.reels.lands(k.clock) {
            let pan = c as f32 / 4.0 * 0.8 - 0.4;
            house.sound(Sound { name: "land", loud: 0.7, pan, cents: c as i32 * 45 });
            for r in 0..ROWS {
                let i = c * ROWS + r;
                let cell = self.reels.cells[i];
                if self.lies & 1 << i != 0 {
                    continue;
                }
                match cell.sym {
                    FISH => {
                        let kind = which(cell.worth);
                        house.sound(Sound { name: "plop", loud: 0.55 + 0.12 * kind as f32, pan, cents: 500 - kind as i32 * 260 });
                        k.fx.sparks(now, lay.at(i), 5 + 6 * kind, side * 3.6, side * 0.15, SHINES[kind], 0.6, Layer::Board);
                        if kind == 3 {
                            k.fx.flash(now, GOLD, 0.12, 0.3);
                            house.sound(Sound { name: "koi", loud: 1.0, pan, cents: 0 });
                        }
                    }
                    PARCEL => {
                        let n = self.reels.cells.iter().enumerate().filter(|(i, c)| c.sym == PARCEL && self.reels.stands(i / ROWS)).count();
                        house.sound(Sound { name: "parcel", loud: 0.9, pan, cents: climb(n.saturating_sub(1)) });
                        k.fx.add(Bit { at: lay.at(i), size: (side * 0.5, side * 2.0), born: now, life: 0.45, cell: bit::RING, c: GOLD, a: 0.9, layer: Layer::Board, ..Default::default() });
                    }
                    GARY => {
                        house.sound(Sound { name: "fin", loud: 0.9, pan, cents: 0 });
                        k.fx.sparks(now, lay.at(i), 14, side * 5.0, side * 0.18, SEA, 0.7, Layer::Board);
                        k.fx.shake(now, 3.0, 0.2);
                    }
                    _ => {}
                }
            }
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, _house: &mut dyn House) {
        self.backdrop(k, p, lay, hall, now);
        self.window(k, p, lay, now);
        if let Some(f) = k.art.here("frame", How::AsItIs) {
            pic(p, f.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, Color32::WHITE);
        }
        if let Some(fx) = k.art.here("fx", How::AsItIs) {
            // The bulbs under the awning, one after another.
            for i in 0..14 {
                let x = 165.0 + i as f32 * 146.5;
                let a = 0.36 + 0.34 * ((now as f32 * 3.2 - i as f32 * 0.45).sin()).max(0.0);
                pic(p, fx.id(), uv(bit::SOFT), lay.frame.min + vec2(x, 262.0) * lay.k, Vec2::splat(190.0 * lay.k), 0.0, light(Color32::from_rgb(255, 214, 130), a));
            }
        }
        if let Some((n, of)) = self.tide {
            // Which spin it is, on the counter.
            k.plate(p, lay.meter, &format!("Spin {} of {of}", n.max(1)));
        }
        // Its name, over his head: he pushes it up as he grows.
        k.logo(p, &Lay { him: self.him(lay), ..*lay }, vec2(1_300.0, 816.0), lay.frame.right() - 130.0 * lay.k, PLACE.top / PLACE.him.y, now);
        self.himself(k, p, lay, now);
        self.plate(k, p, lay, now);
        if !self.flies.is_empty() {
            let from = (0..CELLS).filter(|i| self.reels.cells[*i].sym == GARY).fold(0, |m, i| m | 1 << i);
            self.flight(k, p, lay, self.mouth(lay, from));
        }
        self.spat(k, p, lay);
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        let (Some(syms), Some(fx)) = (k.art.here("symbols", How::AsItIs), k.art.here("fx", How::AsItIs)) else { return };
        // What it leaves on the sand.
        let all: &[(usize, f32, f32, f32)] = match way {
            0 => &[(0, -0.24, 0.17, 0.34), (0, 0.20, 0.14, 0.36), (1, -0.02, 0.29, 0.40), (0, -0.27, 0.40, 0.36), (0, 0.26, 0.40, 0.34), (0, 0.02, 0.50, 0.38)],
            1 => &[(1, -0.22, 0.17, 0.42), (0, 0.24, 0.16, 0.36), (2, 0.02, 0.33, 0.56), (1, 0.22, 0.49, 0.42), (0, -0.25, 0.49, 0.36)],
            _ => &[(2, -0.12, 0.17, 0.60), (3, 0.05, 0.38, 0.86)],
        };
        let base = pos2(r.center().x, r.top() + r.height() * 0.34);
        pic(p, fx.id(), uv(bit::SOFT), base + vec2(0.0, r.height() * 0.17), vec2(r.width() * 1.2, r.height() * 0.30), 0.0, ink(SAND, 0.75 * a));
        for (n, (kind, x, y, big)) in all.iter().enumerate() {
            let hop = ((now as f32 * (1.6 + 0.3 * n as f32) + n as f32).sin()).max(0.0).powi(6) * (0.4 + 0.6 * hot);
            let at = pos2(r.center().x + x * r.width(), r.top() + y * r.height() + r.height() * 0.03 - hop * r.height() * 0.03);
            pic(p, syms.id(), sixteenth(SWIMS as usize + kind), at, Vec2::splat(big * r.width() * (1.0 + 0.05 * hot)), 0.10 * hop * if n % 2 == 0 { 1.0 } else { -1.0 }, ink(Color32::WHITE, a));
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(214, 230, 240));
        k.way(p, r, z, WAYS[way].0, &format!("{} spins", RULES.spins[way]), WAYS[way].1, &format!("Gary pays x{} from the start", self.begins), soft, a, house);
        for j in 0..3 {
            let at = pos2(r.center().x + (j as f32 - 1.0) * 40.0 * z, r.top() + r.height() * 0.925);
            let on = j <= way;
            pic(p, syms.id(), sixteenth(8), at, Vec2::splat(36.0 * z), 0.0, ink(if on { Color32::WHITE } else { Color32::from_gray(80) }, a));
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("him", How::AsItIs) {
            let size = fits(vec2(900.0, 1_419.0), r.size());
            pic(p, t.id(), WHOLE, r.center(), size, 0.03 * (now * 1.7).sin(), ink(Color32::WHITE, a));
        }
    }

    fn seated(&self) -> bool {
        self.tide.is_some()
    }

    fn music(&self) -> &'static str {
        if self.tide.is_some() { "tide" } else { "pier" }
    }

    fn badge(&self, way: u8) -> usize {
        // (A cone of chips, a parcel, and his fin.)
        match way {
            1 => 4,
            2 => PARCEL as usize,
            3 => 8,
            _ => GARY as usize,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "Every fish is money. Only Gary can cash it.",
            "The more he eats, the bigger he gets, the more he pays.",
            "Three parcels, and the tide goes out.",
            "He brought his own sandwich. Just in case.",
            "At low tide the fish stay where they land.",
            "On the last spin of a tide, he always comes.",
            "Down Under they call this breakfast.",
        ]
    }
}
