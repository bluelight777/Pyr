//! Mole Money, as it's seen: a cut through a hill, a timbered shaft with six hatches over six stacks of ground, a chest under each, and an old mole with a canary on his cap.
//!
//! What it has in common with the other machines is in `kit.rs`. What's its own is that nothing pays by where it lies: tools fall, and dig, one blow after another, in all six shafts at once; what
//! each shaft goes through is a list of steps, and it's given its times here ([`Shaftwork`]).

use std::collections::VecDeque;

use egui::{Color32, Context, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::mole::{BLOCK, BLOCKS, Beat, COLS, DRILL, Ground, HATCH, LAMP, NONE, RULES, Shaft, Step, TNT, Yard, unpack};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{Sky, WHOLE, along, back, comes, flares, ink, light, mix, over, pic, pic4, quad, shines, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, uv};
use crate::kit::{Board, Cue, Doing, GLAD, Kit, Lay, Look, NOTHING, Place, Scene, climb, fits, hash, sixteenth};
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "plate" => kept("mole/plate.webp"),
        "letters" => kept("mole/letters.webp"),
        "symbols" => kept("mole/symbols.webp"),
        "blocks" => kept("mole/blocks.webp"),
        "cracks" => kept("mole/cracks.webp"),
        "numbers" => kept("mole/numbers.webp"),
        "titles" => kept("mole/titles.webp"),
        "signs" => kept("mole/signs.webp"),
        "frame" => kept("mole/frame.webp"),
        "logo" => kept("mole/logo.webp"),
        "back" => kept("mole/back.webp"),
        "back2" => kept("mole/back2.webp"),
        "him" => kept("mole/him.webp"),
        _ => return None,
    })
}

/// Its film.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("mole/him.mp4"))
}

include!("../assets/mole/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 206, 96);
const EMBER: Color32 = Color32::from_rgb(255, 150, 60);
const ICE: Color32 = Color32::from_rgb(120, 220, 255);
const SILVER: Color32 = Color32::from_rgb(206, 220, 240);
const NIGHT: Color32 = Color32::from_rgb(22, 14, 16);
const CREAM: Color32 = Color32::from_rgb(255, 238, 212);

/// The light of each kind of chest: wood, iron, gold, diamond.
const SHINES: [Color32; 4] = [Color32::from_rgb(255, 186, 96), Color32::from_rgb(150, 190, 240), GOLD, ICE];
/// What each sort of block breaks into.
const CRUMBS: [Color32; 7] = [
    Color32::from_rgb(122, 80, 48),
    Color32::from_rgb(206, 98, 58),
    Color32::from_rgb(150, 150, 150),
    Color32::from_rgb(232, 142, 86),
    Color32::from_rgb(212, 216, 224),
    Color32::from_rgb(255, 204, 72),
    Color32::from_rgb(240, 50, 80),
];

/// In the sheet: the canary, the tools by their numbers, a nugget; the chests shut, and open.
const CANARY: usize = 0;
const NUGGET: usize = 7;
const SHUT: usize = 8;
const OPEN: usize = 12;
/// What he does when he's glad: laughs till his belly shakes, and the canary with it.
const LAUGHS: usize = 1;
/// And when it's something big: up go his arms.
const CHEERS: usize = 0;

/// The hatches, the blocks under them, and the chest.
const ROWS: usize = HATCH + BLOCKS + 1;

include!("../assets/mole/plate.rs");

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 1834.0, y: 2056.0 },
    window: Rect { min: Pos2 { x: 285.0, y: 199.0 }, max: Pos2 { x: 1546.0, y: 1873.0 } },
    cols: COLS,
    rows: ROWS,
    sum: Pos2 { x: 915.0, y: 1966.0 },
    meter: Rect { min: Pos2 { x: -430.0, y: 1130.0 }, max: Pos2 { x: 60.0, y: 1890.0 } },
    him: Vec2 { x: 720.0, y: 1094.0 },
    top: 187.0,
    ends: 0.94,
    lap: 60.0,
    tall: 0.72,
    left: false,
};

/// The three galleries, as they're said.
const WAYS: [(&str, &str, &str); 3] = [("The wide gallery", "Wood and iron, soon opened.", "Small chests, often"), ("The old mine", "A bit of everything.", "Some of each"), ("The mother lode", "Hard ground. Gold and diamond.", "Big ones, deep down")];

/// How long a tool takes to fall, a blow to land, a block to go to pieces, a chest to be looked at, and the shaft to go on down (seconds).
const FALLS: f64 = 0.20;
const BLOW: f64 = 0.105;
const BREAKS: f64 = 0.05;
const LOOKS: [f64; 4] = [0.62, 0.72, 1.15, 1.7];
const GOES: f64 = 0.40;

/// A step, and when it happens.
#[derive(Clone, Copy, Debug)]
struct Then {
    at: f64,
    what: What,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    /// The tool from that place of the hatch is on its way, and it's there after [`FALLS`].
    Falls { by: u8 },
    Step(Step),
    /// The tool's done.
    Done { by: u8 },
}

/// What's going on in a shaft.
#[derive(Default)]
struct Shaftwork {
    then: VecDeque<Then>,
    /// The tool that's at it: which place it's from, what it is, since when it falls, and its last blow and the next.
    tool: Option<(u8, u8, f64, f64, f64)>,
    /// The chest's open, since then: what's in it.
    open: Option<(f64, u8, u32)>,
    /// The shaft goes on down, since then: what was there before.
    goes: Option<(f64, Shaft)>,
    /// Something was struck there just now: when.
    struck: f64,
}

pub struct Mole {
    yard: Board,
    tools: Yard,
    ground: Ground,
    /// (What was kept as that was looked at last.)
    kept: u64,
    work: [Shaftwork; COLS],
    /// Done with: a tool that flies off (where, which, since when).
    flung: Vec<(Pos2, usize, f64, f32)>,
    /// Down in the deep: spins left, what everything's worth, and since when that's so.
    deep: Option<(u32, u32, f64)>,
    /// How far down we are, as it's seen.
    down: f32,
    /// How far its own scene has come in behind it all, evenly from 0 to 1.
    scene: f32,
    /// What everything's worth as one begins down there.
    begins: u32,
    /// The canary sings, since then.
    sings: Option<f64>,
    /// How long all that's going on in the shafts takes yet: till then.
    till: f64,
}

/// Something to look at before the first spin at a bet.
fn untouched() -> Ground {
    std::array::from_fn(|c| Shaft { chest: [0, 1, 0, 2, 1, 0][c], sort: (c % 4) as u8, blows: [4, 0, 9, 2, 6, 0][c], deep: false })
}

fn chest(r: &Shaft) -> usize {
    r.chest as usize & 3
}

impl Mole {
    /// The ground's as it was kept for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = k.kept;
        self.ground = unpack(k.kept).unwrap_or_else(untouched);
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        pyr_poker::casino::show::mole::pack(&self.ground)
    }

    /// The steps of each shaft get their times, one after another, from `from` on. When all of it's over.
    fn works(&mut self, steps: &[Vec<Step>], from: f64, quick: f64, falls: bool) -> f64 {
        let mut all = from;
        for (c, list) in steps.iter().enumerate() {
            let (mut t, mut by) = (from + c as f64 * 0.03, None);
            for s in list {
                if let Step::Blow { by: b } = s
                    && by != Some(*b)
                {
                    if let Some(was) = by {
                        self.work[c].then.push_back(Then { at: t, what: What::Done { by: was } });
                    }
                    by = Some(*b);
                    if falls {
                        self.work[c].then.push_back(Then { at: t, what: What::Falls { by: *b } });
                        t += FALLS - BLOW * quick;
                    }
                }
                t += match s {
                    Step::Blow { .. } => BLOW * quick,
                    Step::Breaks { .. } => 0.0,
                    Step::Opens { .. } => BREAKS + 0.10,
                    Step::Goes { .. } => LOOKS[0],
                };
                if let (Step::Goes { .. }, Some(Then { what: What::Step(Step::Opens { kind, .. }), .. })) = (s, self.work[c].then.back()) {
                    t += LOOKS[*kind as usize & 3] - LOOKS[0];
                }
                self.work[c].then.push_back(Then { at: t, what: What::Step(*s) });
                t += match s {
                    Step::Breaks { .. } => BREAKS,
                    Step::Goes { .. } => GOES,
                    _ => 0.0,
                };
            }
            if let Some(was) = by {
                self.work[c].then.push_back(Then { at: t + 0.04, what: What::Done { by: was } });
                all = all.max(t + 0.12);
            }
        }
        all
    }

    /// He sees it coming: he's told of the first of the big chests that are about to be opened, so that his arms are up as its lid is.
    fn sees(&self, k: &mut Kit, now: f64) {
        let big = |t: &&Then| matches!(t.what, What::Step(Step::Opens { kind, .. }) if kind >= 2);
        if let Some(at) = self.work.iter().filter_map(|w| w.then.iter().find(big)).map(|t| t.at).min_by(f64::total_cmp) {
            k.glad_of(CHEERS, at + 0.30, now);
        }
    }

    /// How far down the shaft the top of the ground is, in rows from the window's top.
    fn depth(&self, c: usize) -> f32 {
        HATCH as f32 + self.ground[c].top().0.unwrap_or(BLOCKS) as f32
    }

    fn at(lay: &Lay, c: usize, row: f32) -> Pos2 {
        lay.reels.min + vec2(c as f32 + 0.5, row + 0.5) * lay.cell
    }

    /// Something in a shaft happens now.
    fn happens(&mut self, k: &mut Kit, c: usize, what: What, at: f64, now: f64, lay: &Lay, house: &mut dyn House) {
        let side = lay.side();
        let pan = c as f32 / (COLS - 1) as f32 * 0.8 - 0.4;
        let top = self.depth(c);
        match what {
            What::Falls { by } => {
                let i = c * HATCH + by as usize;
                let sym = self.tools[i];
                self.yard.cells[i] = NOTHING;
                self.work[c].tool = Some((by, sym, at, at, at + FALLS));
            }
            What::Done { by } => {
                if let Some((b, sym, ..)) = self.work[c].tool.take()
                    && b == by
                {
                    self.flung.push((Self::at(lay, c, top - 1.0), sym as usize, now, if hash(c as u64 + by as u64 * 7, 9) < 0.5 { -1.0 } else { 1.0 }));
                }
            }
            What::Step(Step::Blow { .. }) => {
                let s = self.ground[c];
                let sort = s.top().0.map_or(2, |i| s.blocks()[i] as usize);
                self.ground[c].blows += 1;
                let next = self.work[c].then.front().map_or(at + BLOW, |t| t.at);
                if let Some(t) = &mut self.work[c].tool {
                    (t.3, t.4) = (at, next);
                }
                self.work[c].struck = at;
                let foot = Self::at(lay, c, top) - vec2(0.0, side * 0.45);
                k.fx.sparks(now, foot, 5, side * 3.0, side * 0.10, mix(GOLD, CRUMBS[sort], 0.4), 0.35, Layer::Board);
                for j in 0..3u64 {
                    let a = hash(j + (at * 1_000.0) as u64, 3) * 2.4 - 1.2;
                    k.fx.add(Bit { at: foot, vel: vec2(a.sin(), -a.cos()) * side * 3.6, fall: side * 17.0, size: (side * 0.12, side * 0.07), spin: 9.0, born: now, life: 0.55, cell: bit::SPLINTER, c: CRUMBS[sort], light: false, layer: Layer::Board, ..Default::default() });
                }
                // (Earth thuds, stone rings, and ore rings higher.)
                let (name, up) = match sort {
                    0 | 1 => ("dig", 0),
                    2 => ("stone", 0),
                    s => ("stone", (s as i32 - 2) * 200),
                };
                house.sound(Sound { name, loud: 0.55, pan, cents: up + (hash((at * 997.0) as u64, 5) * 160.0) as i32 - 80 });
            }
            What::Step(Step::Breaks { block, pays }) => {
                let sort = self.ground[c].blocks()[block as usize] as usize;
                let mid = Self::at(lay, c, HATCH as f32 + block as f32);
                for j in 0..12u64 {
                    let a = j as f32 / 12.0 * std::f32::consts::TAU + hash(j, c as u64);
                    k.fx.add(Bit { at: mid + vec2(a.cos(), a.sin()) * side * 0.25, vel: vec2(a.cos(), a.sin() - 0.5) * side * (2.6 + 2.0 * hash(j, 4)), fall: side * 16.0, size: (side * (0.16 + 0.14 * hash(j, 6)), side * 0.08), spin: 6.0, born: now, life: 0.75, cell: bit::SPLINTER, c: CRUMBS[sort], light: false, layer: Layer::Board, ..Default::default() });
                }
                k.fx.add(Bit { at: mid, size: (side * 0.7, side * 1.5), born: now, life: 0.40, cell: bit::SMOKE, c: mix(CRUMBS[sort], Color32::from_rgb(170, 140, 116), 0.5), a: 0.42, light: false, layer: Layer::Board, ..Default::default() });
                k.fx.shake(now, 1.6, 0.14);
                house.sound(Sound { name: "breaks", loud: 0.7, pan, cents: (sort as i32) * 60 });
                if pays > 0 {
                    k.won += self.worth(pays);
                    k.counts(k.paid + k.won * self.times() as u64, 0.25);
                    k.fx.sparks(now, mid, 14, side * 5.0, side * 0.16, CRUMBS[sort], 0.6, Layer::Board);
                    // (A chest that's right under it opens at once, and its prize stands over it: this one's so much higher up the shaft then.)
                    let opens = self.work[c].then.front().is_some_and(|t| matches!(t.what, What::Step(Step::Opens { .. })));
                    let mid = mid - vec2(0.0, if opens { side * 0.62 } else { 0.0 });
                    k.tells(self.worth(pays) * self.times() as u64, &[mid], mid, 0.44, 0.0, lay);
                    k.chain += 1;
                    house.sound(Sound { name: "win", loud: 0.7, pan, cents: climb(k.chain.min(9)) });
                }
            }
            What::Step(Step::Opens { kind, prize }) => {
                let mid = Self::at(lay, c, (ROWS - 1) as f32);
                let kind = kind as usize & 3;
                self.work[c].open = Some((at, kind as u8, prize));
                k.won += prize as u64;
                k.counts(k.paid + k.won * self.times() as u64, 0.4 + 0.2 * kind as f32);
                let big = 0.62 + 0.14 * kind as f32;
                // (Where it lies on another's: up the shaft that's been dug, or wherever there's room.)
                let up: Vec<Pos2> = (HATCH..ROWS - 1).map(|row| Self::at(lay, c, row as f32)).collect();
                k.tells(prize as u64 * self.times() as u64, &up, mid - vec2(0.0, side * 0.7), big, 0.0, lay);
                k.fx.sparks(now, mid - vec2(0.0, side * 0.2), 20 + 26 * kind, side * (5.0 + 2.0 * kind as f32), side * 0.20, SHINES[kind], 0.9 + 0.2 * kind as f32, Layer::Over);
                k.fx.add(Bit { at: mid, size: (side * 0.8, side * (2.4 + kind as f32)), born: now, life: 0.55, cell: bit::RING, c: SHINES[kind], layer: Layer::Over, ..Default::default() });
                k.fx.shake(now, 3.0 + 4.0 * kind as f32, 0.30 + 0.1 * kind as f32);
                house.sound(Sound { name: ["chest0", "chest1", "chest2", "chest3"][kind], loud: 0.9, pan, cents: 0 });
                if kind >= 2 {
                    k.fx.flash(now, SHINES[kind], 0.14 + 0.12 * (kind as f32 - 1.0), 0.35);
                    k.glad(CHEERS, 0.55, now);
                }
            }
            What::Step(Step::Goes { chest, sort }) => {
                let was = self.ground[c];
                self.work[c].open = None;
                self.work[c].goes = Some((at, was));
                self.ground[c] = Shaft { chest, sort, blows: 0, deep: was.deep };
                house.sound(Sound { name: "goes", loud: 0.5, pan, cents: c as i32 * 40 });
            }
        }
    }

    /// What everything's worth down there (1 up here).
    fn times(&self) -> u32 {
        self.deep.map_or(1, |d| d.1)
    }

    fn worth(&self, pays: u32) -> u64 {
        pays as u64
    }

    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d, t) = (lay.area, smooth(self.scene, 0.0, 1.0), now as f32);
        let (Some(fx), Some(back)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let below = (d > 0.0).then(|| k.art.here("back2", How::AsItIs)).flatten();
        let b = if below.is_some() { d } else { 0.0 };
        // (The lift goes down: the hill slides up past the page, and from under it comes the gallery at the very bottom, that has a picture of its own. The one goes over softly into the other.)
        const LAP: f32 = 0.16;
        let stands = Sky::new(Rect::from_center_size(area.center(), area.size() * 1.03).translate(hall + vec2((now * 0.11).sin() as f32 * area.width() * 0.005, 0.0)));
        let tall = stands.tall();
        let (hill, deep) = (stands.moved(vec2(0.0, -tall * (1.0 - LAP) * b)), stands.moved(vec2(0.0, tall * (1.0 - LAP) * (1.0 - b))));
        if b < 1.0 {
            hill.band(p, back.id(), (0.0, 1.0), (Color32::WHITE, Color32::WHITE));
        }
        if let Some(x) = below {
            deep.band(p, x.id(), (0.0, LAP), (ink(Color32::WHITE, smooth(b, 0.7, 1.0)), Color32::WHITE));
            deep.band(p, x.id(), (LAP, 1.0), (Color32::WHITE, Color32::WHITE));
        }
        // The lamps flicker and the crystals glow, up in the hill and down there.
        let mut m = Mesh::with_texture(fx.id());
        let mut glow = |i: usize, at: Pos2, big: f32, c: Color32, a: f32| {
            let shine = if c == EMBER { 0.30 + 0.09 * (t * (5.0 + (i % 5) as f32)).sin() + 0.05 * (t * 13.0 + i as f32).sin() } else { 0.24 + 0.12 * (t * (1.1 + 0.2 * (i % 7) as f32) + i as f32).sin() };
            quad(&mut m, uv(bit::SOFT), at, Vec2::splat(tall * big), 0.0, light(c, a * shine));
        };
        if b < 1.0 {
            for (i, (x, y, c)) in [(0.090f32, 0.440f32, EMBER), (0.086, 0.842, EMBER), (0.801, 0.578, EMBER), (0.947, 0.545, EMBER), (0.044, 0.725, ICE), (0.357, 0.925, ICE), (0.698, 0.905, ICE), (0.935, 0.760, ICE)].into_iter().enumerate() {
                glow(i, hill.at(x, y), 0.26, c, 1.0 - b);
            }
        }
        if b > 0.0 {
            for (i, (x, y, big, c)) in [(0.172f32, 0.205f32, 0.30f32, EMBER), (0.257, 0.235, 0.26, EMBER), (0.776, 0.325, 0.28, EMBER), (0.840, 0.255, 0.12, EMBER), (0.867, 0.250, 0.12, EMBER), (0.895, 0.230, 0.12, EMBER), (0.822, 0.325, 0.12, EMBER), (0.847, 0.330, 0.12, EMBER),
                (0.080, 0.340, 0.24, ICE), (0.080, 0.860, 0.38, ICE), (0.260, 0.555, 0.14, ICE), (0.370, 0.770, 0.22, ICE), (0.655, 0.755, 0.28, ICE), (0.955, 0.560, 0.22, ICE), (0.910, 0.830, 0.40, ICE), (0.835, 0.845, 0.18, ICE)].into_iter().enumerate() {
                glow(i, deep.at(x, y), big, c, b);
            }
            // The gold runs down both sides, and the pool takes its light.
            for (n, way) in [&[(0.055f32, 0.39f32), (0.085, 0.47), (0.105, 0.57), (0.165, 0.645), (0.190, 0.76), (0.255, 0.81), (0.300, 0.89)][..], &[(0.915, 0.515), (0.860, 0.56), (0.835, 0.66), (0.785, 0.74), (0.720, 0.82), (0.700, 0.90)][..]].into_iter().enumerate() {
                for j in 0..7 {
                    let u = (t * 0.13 + j as f32 / 7.0 + n as f32 * 0.06).fract();
                    let (x, y) = along(way, u);
                    quad(&mut m, uv(bit::SOFT), deep.at(x, y), Vec2::splat(tall * 0.11), 0.0, light(GOLD, 0.50 * b * (u * std::f32::consts::PI).sin()));
                }
            }
            for i in 0..6u64 {
                let a = 0.5 + 0.5 * (t * (0.7 + 0.5 * hash(i, 71)) + 6.0 * hash(i, 72)).sin();
                let c = if i % 3 == 0 { ICE } else { GOLD };
                quad(&mut m, uv(bit::SOFT), deep.at(0.24 + 0.50 * hash(i, 73) + 0.012 * (t * 0.5 + i as f32).sin(), 0.915 + 0.07 * hash(i, 74)), vec2(tall * 0.20, tall * 0.016), 0.0, light(c, 0.34 * a * b));
            }
        }
        p.add(Shape::mesh(m));
        // Dust in the lamplight, going down.
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..40u64 {
            let t = (now * (0.012 + 0.02 * hash(i, 1) as f64) + hash(i, 2) as f64).fract() as f32;
            let at = pos2(area.left() + area.width() * (hash(i, 3) + 0.02 * ((now * 0.4) as f32 + i as f32).sin()), area.top() + area.height() * (0.2 + 0.85 * t));
            let a = (0.5 + 0.5 * ((now * 1.3) as f32 + i as f32 * 2.1).sin()) * (std::f32::consts::PI * t).sin() * 0.7;
            quad(&mut m, uv(bit::SPARK), at, Vec2::splat(area.height() * (0.006 + 0.010 * hash(i, 4))), 0.0, light(mix(GOLD, ICE, d), a));
        }
        p.add(Shape::mesh(m));
    }

    /// The hatches, the ground under them and all that goes on there.
    fn shafts(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(blocks), Some(cracks), Some(white)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("blocks", How::AsItIs), k.art.here("cracks", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        let (r, side, clock) = (lay.reels, lay.side(), k.clock);
        let cell = lay.cell;
        let in_it = r.expand2(vec2(14.0, 12.0) * lay.k);
        let clip = p.with_clip_rect(in_it.intersect(p.clip_rect()));
        // The hatches: a dark timbered room with the evening in it.
        let yard = Rect::from_min_max(in_it.min, pos2(in_it.right(), r.top() + cell.y * HATCH as f32));
        let (hi, lo) = (mix(Color32::from_rgb(86, 48, 54), Color32::from_rgb(26, 34, 66), self.down), mix(Color32::from_rgb(40, 24, 30), Color32::from_rgb(14, 18, 38), self.down));
        pic4(&clip, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), yard, [hi, hi, lo, lo]);
        clip.rect_filled(Rect::from_min_max(pos2(in_it.left(), yard.bottom()), in_it.max), 0.0, Color32::from_rgb(20, 12, 13));
        let block = |i: usize| Rect::from_min_size(pos2((i % 4) as f32 / 4.0, (i / 4) as f32 / 2.0), vec2(0.25, 0.5)).shrink2(vec2(1.0 / 1_600.0, 1.0 / 800.0));
        for c in 0..COLS {
            let x = r.left() + c as f32 * cell.x;
            let w = &self.work[c];
            // A rope down the middle of each hatch, and the wall of the shaft behind what's been dug out.
            clip.rect_filled(Rect::from_min_max(pos2(x + cell.x * 0.5 - 1.0, in_it.top()), pos2(x + cell.x * 0.5 + 1.0, yard.bottom())), 0.0, Color32::from_black_alpha(70));
            let col = Rect::from_min_max(pos2(x, yard.bottom()), pos2(x + cell.x, r.bottom() + 12.0 * lay.k));
            let inner = clip.with_clip_rect(col.intersect(clip.clip_rect()));
            let mut wall = Mesh::with_texture(blocks.id());
            for j in 0..=BLOCKS {
                quad(&mut wall, block(7), pos2(col.center().x, col.top() + (j as f32 + 0.5) * cell.y), cell * 1.03, 0.0, Color32::from_gray(74));
            }
            inner.add(Shape::mesh(wall));
            // How far it still has to come up: the old goes out at the top as the new comes in from below.
            let up = w.goes.map_or(1.0, |(since, _)| smooth(((clock - since) / GOES) as f32, 0.0, 1.0));
            let stands = [(w.goes.filter(|_| up < 1.0).map(|g| g.1), -up * (BLOCKS + 1) as f32, true), (Some(self.ground[c]), (1.0 - up) * (BLOCKS + 1) as f32, false)];
            for (s, dy, old) in stands {
                let Some(s) = s else { continue };
                let struck = ((clock - w.struck) as f32 / 0.09).clamp(0.0, 1.0);
                let (first, had) = if old { (None, 0) } else { s.top() };
                let (mut m, mut n) = (Mesh::with_texture(blocks.id()), Mesh::with_texture(cracks.id()));
                for (j, b) in s.blocks().into_iter().enumerate() {
                    if old || first.is_none_or(|f| j < f) {
                        continue;
                    }
                    let give = if Some(j) == first { side * 0.05 * (1.0 - struck) } else { 0.0 };
                    let at = pos2(col.center().x, col.top() + (j as f32 + 0.5 + dy) * cell.y + give);
                    quad(&mut m, block(b as usize), at, cell * 1.03, 0.0, Color32::WHITE);
                    if Some(j) == first && had > 0 {
                        let worst = ((had * 4).div_ceil(BLOCK[b as usize].0) as usize).clamp(1, 4) - 1;
                        quad(&mut n, Rect::from_min_size(pos2(worst as f32 / 4.0, 0.0), vec2(0.25, 1.0)), at, cell * 1.0, 0.0, Color32::WHITE);
                    }
                    // (Ore glitters.)
                    if b >= 3 {
                        let t = ((now * 0.35 + hash((c * 8 + j) as u64, 21) as f64).fract() as f32 - 0.82) / 0.18;
                        if t > 0.0 {
                            let g = at + vec2(hash((c * 8 + j) as u64, 22) - 0.5, hash((c * 8 + j) as u64, 23) - 0.5) * side * 0.6;
                            pic(&inner, fx.id(), uv(bit::SPARK), g, Vec2::splat(side * 0.55 * (t * std::f32::consts::PI).sin()), 0.0, light(mix(CRUMBS[b as usize], Color32::WHITE, 0.5), 0.9));
                        }
                    }
                }
                inner.add(Shape::mesh(m));
                inner.add(Shape::mesh(n));
                // The chest, in its place under all of it.
                let kind = chest(&s);
                let at = pos2(col.center().x, col.top() + (BLOCKS as f32 + 0.5 + dy) * cell.y);
                let open = w.open.filter(|_| !old).map(|o| (clock - o.0) as f32);
                let breath = 0.5 + 0.5 * (now as f32 * 2.0 + c as f32).sin();
                let glow = [0.16f32, 0.26, 0.46, 0.62][kind] * (0.75 + 0.25 * breath) + open.map_or(0.0, |t| 0.8 * (1.0 - over(t, 0.5, 1.4)));
                pic(&inner, fx.id(), uv(bit::SOFT), at, vec2(cell.x * 1.5, cell.y * 1.4), 0.0, light(SHINES[kind], glow));
                if kind >= 2 || open.is_some() {
                    let a = open.map_or(0.16 * (kind as f32 - 1.0), |t| 0.7 * over(t, 0.0, 0.15));
                    pic(&inner, fx.id(), uv(bit::RAYS), at, Vec2::splat(side * if open.is_some() { 3.0 } else { 1.9 }), now as f32 * 0.35 + c as f32, light(SHINES[kind], a));
                }
                let (pop, shake) = match open {
                    Some(t) => (1.0 + 0.30 * back(over(t, 0.0, 0.25)) - 0.10 * over(t, 0.25, 0.5), 0.0),
                    // (It rattles as they get near it.)
                    None if !old && first.is_none_or(|f| f + 1 == BLOCKS) => (1.0, 0.03 * (1.0 - struck) * (now as f32 * 60.0).sin()),
                    None => (1.0, 0.0),
                };
                let size = side * 0.98 * pop;
                let cellof = if open.is_some() || old { OPEN } else { SHUT } + kind;
                pic(&inner, syms.id(), sixteenth(cellof), at - vec2(0.0, size * if open.is_some() { 0.07 } else { 0.0 }), Vec2::splat(size), shake, Color32::WHITE);
                if let Some(t) = open.filter(|t| *t < 0.22) {
                    flares(&inner, syms.id(), white.id(), sixteenth(cellof), at - vec2(0.0, size * 0.07), Vec2::splat(size), 0.0, 1.0 - t / 0.22);
                }
            }
            if c > 0 {
                clip.rect_filled(Rect::from_min_max(pos2(x - 1.5, col.top()), pos2(x + 1.5, col.bottom())), 0.0, Color32::from_black_alpha(150));
            }
        }
        // The edge of the ground: grass up here, a ledge of rock down there.
        let edge = Rect::from_min_max(pos2(in_it.left(), yard.bottom() - 5.0 * lay.k), pos2(in_it.right(), yard.bottom() + 7.0 * lay.k));
        clip.rect_filled(edge, 0.0, mix(Color32::from_rgb(74, 46, 30), Color32::from_rgb(40, 48, 84), self.down));
        clip.rect_filled(Rect::from_min_size(edge.min, vec2(edge.width(), 4.0 * lay.k)), 0.0, mix(Color32::from_rgb(134, 90, 54), Color32::from_rgb(96, 128, 190), self.down));
        k.fx.draw(&clip, fx.id(), Layer::Under, now);

        // What lies in the hatches.
        let (mut under, mut all, mut whites) = (Mesh::with_texture(fx.id()), Mesh::with_texture(syms.id()), Mesh::with_texture(white.id()));
        for (i, c) in self.yard.cells.iter().enumerate() {
            if c.gone || c.sym == NONE {
                continue;
            }
            let (y, squash) = c.off(clock, 1.0);
            let at = Self::at(lay, i / HATCH, (i % HATCH) as f32) + vec2(0.0, y * cell.y);
            if at.y < r.top() - cell.y {
                continue;
            }
            let (sym, mut big, mut turn, mut bright) = (c.sym as usize, side * 0.92, 0.0f32, 0.0f32);
            let lamp = c.sym == LAMP;
            if lamp || c.sym == DRILL || c.sym == TNT {
                let a = 0.45 + 0.15 * (now as f32 * 3.0 + i as f32).sin();
                quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.7), 0.0, light(if lamp { GOLD } else { EMBER }, a));
            }
            if lamp {
                quad(&mut under, uv(bit::RAYS), at, Vec2::splat(side * 1.7), now as f32 * 0.5 + i as f32, light(GOLD, 0.4));
                turn = 0.10 * (now as f32 * 2.4 + i as f32).sin();
            }
            if let Some(since) = c.lit {
                let t = (clock - since) as f32;
                big *= 1.0 + 0.35 * back(over(t, 0.0, 0.3));
                bright = 0.8 * (1.0 - over(t, 0.0, 0.5));
            }
            quad(&mut all, sixteenth(sym), at, squash * big, turn, Color32::WHITE);
            if bright > 0.0 {
                shines(&mut all, &mut whites, sixteenth(sym), at, squash * big, turn, bright);
            }
        }
        // The tools at work: down the shaft, and then up and down on what's there.
        for c in 0..COLS {
            let Some((by, sym, since, last, next)) = self.work[c].tool else { continue };
            let foot = self.depth(c) - 1.0;
            let from = by as f32;
            let falling = ((clock - since) / FALLS) as f32;
            let (row, turn) = if falling < 1.0 && last <= since {
                (from + (foot - from) * (falling * falling).min(1.0), 0.0)
            } else {
                // (Up quickly, a moment there, and down with all its weight.)
                let u = (((clock - last) / (next - last).clamp(0.05, 0.4)) as f32).clamp(0.0, 1.0);
                let up = (u * 1.9).min(1.0) * (1.0 - ((u - 0.55) / 0.45).max(0.0).powi(2));
                (foot - 0.42 * up, if sym == DRILL { 0.0 } else { -0.55 * up * if c % 2 == 0 { 1.0 } else { -1.0 } })
            };
            let at = Self::at(lay, c, row) + if sym == DRILL { vec2((now as f32 * 90.0).sin(), (now as f32 * 73.0).cos()) * side * 0.025 } else { Vec2::ZERO };
            quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.3), 0.0, light(GOLD, 0.22));
            quad(&mut all, sixteenth(sym as usize), at, Vec2::splat(side * if sym == DRILL { 1.15 } else { 0.92 }), turn, Color32::WHITE);
        }
        for (at, sym, since, way) in &self.flung {
            let t = (now - since) as f32;
            let a = 1.0 - over(t, 0.18, 0.42);
            let at = *at + vec2(way * side * 2.0 * t, side * (-3.4 * t + 9.0 * t * t));
            quad(&mut all, sixteenth(*sym), at, Vec2::splat(side * 0.92 * (1.0 - 0.3 * over(t, 0.0, 0.42))), way * 9.0 * t, ink(Color32::WHITE, a));
        }
        for m in [under, all, whites] {
            if !m.is_empty() {
                clip.add(Shape::mesh(m));
            }
        }
        k.fx.draw(&clip, fx.id(), Layer::Board, now);
    }

    /// Down in the deep: a lantern for each spin that's left, and what everything's worth.
    fn meter(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some((left, times, since)) = self.deep else { return };
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        // (Beside the frame if there's room; else over its top.)
        let room = lay.frame.left() - lay.area.left();
        let on = room < 90.0;
        let big = if on { lay.cell.x * 0.62 } else { (room * 0.62).min(lay.cell.x * 1.1) };
        let mid = if on { pos2((lay.frame.left() + 60.0 * lay.k).max(lay.area.left() + big * 0.75 + 4.0), lay.reels.top() + lay.cell.y * 1.4) } else { pos2(lay.area.left() + room * 0.5, lay.reels.center().y - big * 0.4) };
        for i in 0..RULES.lives {
            let at = mid + vec2(0.0, (i as f32 - 1.0) * big * 1.02);
            let lit = i < left;
            let swing = 0.07 * (now as f32 * 1.9 + i as f32).sin();
            if lit {
                pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 2.2), 0.0, light(GOLD, 0.5 + 0.1 * (now as f32 * (6.0 + i as f32)).sin()));
            }
            pic(p, syms.id(), sixteenth(LAMP as usize), at, Vec2::splat(big), swing, if lit { Color32::WHITE } else { Color32::from_gray(64) });
        }
        let at = mid + vec2(0.0, big * 2.25);
        let t = (k.clock - since) as f32;
        let text = format!("x{times}");
        let high = big * 0.72 * (1.0 + 0.7 * (1.0 - back(over(t, 0.0, 0.4))));
        pic(p, fx.id(), uv(bit::SOFT), at, vec2(big * 2.2, big * 1.3), 0.0, ink(Color32::BLACK, 0.6));
        k.number(p, &text, at, high, 1.0);
        // (All that's won, that is.)
        k.plate(p, Rect::from_center_size(at + vec2(0.0, big * 0.70), vec2(big * 1.50, big * 0.58)), "wins");
    }

    /// The canary, up on the beam. She only sings when there's something in it.
    fn canary(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(since) = self.sings else { return };
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let t = (k.clock - since) as f32;
        if t > 2.6 {
            return;
        }
        let side = lay.side() * 1.5;
        let in_ = back(over(t, 0.0, 0.28)) * (1.0 - over(t, 2.2, 2.6));
        let at = pos2(lay.reels.center().x, lay.reels.top() + side * 0.62 - side * 0.5 * (1.0 - in_));
        pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(side * 2.6 * in_), now as f32 * 0.8, light(GOLD, 0.5 * in_));
        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(side * 2.0 * in_), 0.0, light(GOLD, 0.5 * in_));
        let hop = (now as f32 * 13.0).sin().abs() * 0.07;
        pic(p, syms.id(), sixteenth(CANARY), at - vec2(0.0, side * hop), Vec2::splat(side * in_), 0.05 * (now as f32 * 13.0).cos(), Color32::WHITE);
        // What she sings, going up.
        for i in 0..6 {
            let u = (t * 0.9 - i as f32 * 0.16).clamp(0.0, 1.0);
            if u > 0.0 && u < 1.0 {
                let q = at + vec2(side * (0.35 + 0.5 * u) * if i % 2 == 0 { 1.0 } else { 0.7 } + 7.0 * (u * 9.0).sin(), -side * (0.2 + 0.7 * u));
                pic(p, fx.id(), uv(bit::SPARK), q, Vec2::splat(side * 0.30), 0.0, light(if i % 2 == 0 { GOLD } else { CREAM }, (1.0 - u) * in_));
            }
        }
    }

    fn himself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let foot = pos2(r.left() + r.width() * 0.52, r.bottom() - r.height() * 0.034);
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.12), r.size() * vec2(1.3, 1.0), 0.0, light(mix(EMBER, ICE, 0.7 * self.down), 0.24 + 0.04 * (now as f32 * 1.3).sin()));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 1.0, r.width() * 0.17), 0.0, ink(Color32::BLACK, 0.8));
        if k.actor.draws(p, r, now, mix(Color32::WHITE, Color32::from_rgb(206, 216, 255), self.down)) {
            return;
        }
        let Some(t) = k.art.here("him", How::AsItIs) else { return };
        let h = r.height() * 0.799;
        let size = vec2(h * 900.0 / 1_274.0, h * (1.0 + 0.008 * (now as f32 * 1.8).sin()));
        pic(p, t.id(), WHOLE, pos2(r.center().x, foot.y - size.y / 2.0), size, 0.0, Color32::WHITE);
    }

    /// Everything that was still to happen in the shafts has.
    fn hurry_all(&mut self, k: &mut Kit, now: f64, lay: &Lay, house: &mut dyn House) {
        for c in 0..COLS {
            while let Some(t) = self.work[c].then.pop_front() {
                self.happens(k, c, t.what, t.at, now, lay, house);
            }
            (self.work[c].tool, self.work[c].open, self.work[c].goes) = (None, None, None);
        }
    }

    fn drops(&mut self, k: &Kit, yard: &Yard) -> f32 {
        self.tools = *yard;
        let from = if self.yard.cells.iter().any(|c| c.out.is_some()) { self.yard.left_by().max(k.clock) } else { k.clock };
        // (Two lamps already: what's left to come takes its time.)
        let lamps = |c: usize| yard[..c * HATCH].iter().filter(|s| **s == LAMP).count();
        let first = (0..COLS).find(|c| lamps(*c) >= 2).unwrap_or(COLS);
        let mut long = self.yard.drops(yard, from, |c| c.saturating_sub(first.saturating_sub(1)) as f64 * 0.5);
        if yard.iter().all(|y| *y == NONE) {
            long = 0.35;
        }
        for (c, y) in self.yard.cells.iter_mut().zip(yard) {
            if *y == NONE {
                *c = NOTHING;
            }
        }
        long + (from - k.clock) as f32
    }
}

impl Scene for Mole {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/mole/numbers.json"),
        titles: include_str!("../assets/mole/titles.json"),
        plate: Some(SLAB),
        letters: Some(("letters", include_str!("../assets/mole/letters.json"))),
        signs: include_str!("../assets/mole/signs.json"),
        signed: &["BOOM!", "LAST CHANCE", "THE LIFT", "3 MORE SPINS", "CHIRP!"],
        gold: GOLD,
        night: NIGHT,
        lights: [GOLD, EMBER, SILVER, ICE, Color32::from_rgb(255, 226, 120)],
        sign: 2,
        asks: "Which gallery? Each is worth the same.",
        home: "Your mole came back up with",
    };
    const CAST: Cast = Cast { film: "him", pieces: include_str!("../assets/mole/him.json"), moods: &[Mood { stands: "stands", into: &[None], sways: 0.0 }], acts: &[Act(&["cheers"]), Act(&["laughs"])], joy: Some(LAUGHS) };

    fn new() -> Mole {
        let tools: Yard = std::array::from_fn(|i| [0, 1, 0, 0, 0, 2, 0, 0, 0, 0, 6, 0, 0, 0, 1, 0, 3, 0][i]);
        let mut yard = Board::new(COLS, HATCH, |i| tools[i]);
        yard.cells.iter_mut().filter(|c| c.sym == NONE).for_each(|c| *c = NOTHING);
        Mole { yard, tools, ground: untouched(), kept: 0, work: Default::default(), flung: Vec::new(), deep: None, down: 0.0, scene: 0.0, begins: 1, sings: None, till: 0.0 }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Mole(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        Lay::of(area, &PLACE)
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 1.15 * dots * 4.0) as u32).clamp(256, 2048);
        let soon = k.asking() || self.scene > 0.0;
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.06 * dots) as u32;
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "blocks", How::AsItIs, ((lay.cell.x * 1.03 * dots * 4.0) as u32).clamp(256, 1_600)),
            a.pic(ctx, "cracks", How::AsItIs, ((lay.cell.x * dots * 4.0) as u32).clamp(256, 1_024)),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.7 * dots) as u32).min(1_300)),
            a.pic(ctx, "back", How::AsItIs, sky),
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.6 * dots) as u32).min(900)),
        ];
        // (The bottom of the hill comes up from below, and it's there by the time it does.)
        if soon {
            a.pic(ctx, "back2", How::AsItIs, sky);
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        for w in &mut self.work {
            w.then.clear();
            (w.tool, w.open, w.goes) = (None, None, None);
        }
        if self.deep.take().is_some() {
            house.music(Some("day"));
        }
        // (Back up: the ground's as it was left.)
        self.remembers(k);
        self.sings = None;
        if spun {
            self.yard.leaves(k.clock);
            house.sound(Sound { name: "spin", loud: 0.7, pan: 0.0, cents: 0 });
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        self.yard.back(k.clock);
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        if self.deep.is_some() {
            self.leaves(k, false, house);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, _next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        match beat {
            Beat::Ground { ground } => {
                self.ground = *ground;
                0.0
            }
            Beat::Sings => {
                self.sings = Some(since);
                house.sound(Sound { name: "sings", loud: 1.0, pan: 0.0, cents: 0 });
                0.9
            }
            Beat::Fresh { yard } => {
                k.fresh();
                self.drops(k, yard)
            }
            Beat::Dig { steps } => {
                self.till = self.works(steps, since + 0.05, 1.0, true);
                self.sees(k, now);
                (self.till - since) as f32
            }
            Beat::Blast { from, .. } => {
                let i = *from as usize;
                self.yard.cells[i].lit = Some(since);
                house.sound(Sound { name: "fuse", loud: 0.9, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::Drill { steps, from } => {
                let mut all = vec![Vec::new(); COLS];
                all[*from as usize / HATCH] = steps.clone();
                self.till = self.works(&all, since + 0.35, 0.55, true);
                self.sees(k, now);
                house.sound(Sound { name: "drill", loud: 1.0, pan: 0.0, cents: 0 });
                (self.till - since) as f32
            }
            Beat::Over { won, .. } => {
                if *won >= GLAD {
                    k.glad(LAUGHS, 0.6, now);
                }
                if *won == 0 {
                    0.12
                } else {
                    k.banks(*won, 0.25);
                    0.35
                }
            }
            Beat::Lamps { .. } => 1.35,
            Beat::Lift { times } => {
                self.begins = *times;
                house.sound(Sound { name: "lift", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::Down { ground, times, .. } => {
                k.cards_down();
                self.ground = *ground;
                self.deep = Some((RULES.lives, *times, since));
                self.yard.leaves(since);
                k.fx.flash(now, ICE, 0.4, 0.6);
                k.fx.shake(now, 10.0, 0.9);
                house.sound(Sound { name: "down", loud: 1.0, pan: 0.0, cents: 0 });
                house.music(Some("deep"));
                1.6
            }
            Beat::Spin { left, .. } => {
                self.yard.leaves(since);
                k.fresh();
                k.counts_from(k.paid);
                if let Some(d) = &mut self.deep {
                    d.0 = *left;
                }
                house.sound(Sound { name: "spin", loud: 0.55, pan: 0.0, cents: 0 });
                if *left == 1 {
                    k.say("LAST CHANCE", lay.reels.center(), 0.95, GOLD);
                    house.sound(Sound { name: "last", loud: 0.9, pan: 0.0, cents: 0 });
                    0.95
                } else {
                    0.2
                }
            }
            Beat::Again { times, left } => {
                if let Some(d) = &mut self.deep {
                    *d = (*left, *times, since);
                }
                k.say("3 MORE SPINS", lay.reels.center() - vec2(0.0, lay.reels.height() * 0.12), 0.9, GOLD);
                k.glad(LAUGHS, 0.5, now);
                house.sound(Sound { name: "again", loud: 0.9, pan: 0.0, cents: climb((*times as usize).min(9)) / 2 });
                0.95
            }
            Beat::Most => {
                k.most(RULES.most);
                0.4
            }
        }
    }

    fn does(&self, _k: &Kit, beat: &Beat) -> Option<Cue> {
        // (As the last lamp's lit.)
        matches!(beat, Beat::Lamps { .. }).then_some(Cue { act: CHEERS, after: 1.0, waited: 0.0 })
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Fresh { .. } | Beat::Dig { .. } => 0.75,
            Beat::Sings => 0.9,
            Beat::Blast { .. } => 1.2,
            Beat::Drill { .. } => 2.15,
            Beat::Lamps { .. } => 1.35,
            Beat::Lift { .. } => f32::INFINITY,
            Beat::Down { .. } => 1.6,
            Beat::Again { .. } => 0.95,
            _ => 0.1,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Dig { .. } | Beat::Drill { .. } => {
                if matches!(d.beat, Beat::Drill { .. }) && self.work.iter().any(|w| w.tool.is_some_and(|x| x.1 == DRILL)) {
                    k.fx.shake(now, 3.0, 0.1);
                }
                if k.clock >= self.till {
                    self.hurry_all(k, now, lay, house);
                    return true;
                }
                false
            }
            Beat::Blast { from, steps } => {
                if d.step == 0 {
                    if t < 0.55 {
                        return false;
                    }
                    d.step = 1;
                    let i = *from as usize;
                    let c = i / HATCH;
                    self.yard.cells[i] = NOTHING;
                    let at = Self::at(lay, c, self.depth(c) - 0.6);
                    k.fx.flash(now, EMBER, 0.45, 0.35);
                    k.fx.shake(now, 16.0, 0.6);
                    for (s, l, c, a) in [(5.2f32, 0.55f32, EMBER, 1.0f32), (3.4, 0.45, GOLD, 1.0), (7.0, 0.7, Color32::from_rgb(255, 90, 40), 0.6)] {
                        k.fx.add(Bit { at, size: (side * 0.8, side * s), born: now, life: l, cell: bit::SOFT, c, a, layer: Layer::Over, ..Default::default() });
                    }
                    k.fx.add(Bit { at, size: (side * 0.6, side * 6.5), born: now, life: 0.5, cell: bit::RING, c: GOLD, layer: Layer::Over, ..Default::default() });
                    k.fx.sparks(now, at, 90, side * 12.0, side * 0.22, EMBER, 1.0, Layer::Over);
                    for j in 0..10u64 {
                        k.fx.add(Bit { at: at + vec2(hash(j, 1) - 0.5, hash(j, 2) - 0.5) * side * 2.0, vel: vec2(hash(j, 3) - 0.5, -0.5) * side * 1.6, drag: 1.4, size: (side * 0.9, side * 2.4), turn: j as f32, born: now + 0.05, life: 1.0, cell: bit::SMOKE + (j % 3) as u8, c: Color32::from_rgb(92, 78, 72), a: 0.5, light: false, layer: Layer::Over, ..Default::default() });
                    }
                    k.say("BOOM!", at - vec2(0.0, side * 1.2), 0.85, EMBER);
                    house.sound(Sound { name: "boom", loud: 1.0, pan: c as f32 / 5.0 * 0.6 - 0.3, cents: 0 });
                    self.till = self.works(steps, k.clock, 0.28, false);
                    self.sees(k, now);
                    return false;
                }
                if k.clock >= self.till.max(d.since + 1.15) {
                    self.hurry_all(k, now, lay, house);
                    return true;
                }
                false
            }
            Beat::Lamps { at } => {
                let all: Vec<usize> = (0..COLS * HATCH).filter(|i| at & (1 << i) != 0).collect();
                while (d.step as usize) < all.len() && t >= d.step as f32 * 0.22 {
                    let i = all[d.step as usize];
                    self.yard.cells[i].lit = Some(k.clock);
                    let q = Self::at(lay, i / HATCH, (i % HATCH) as f32);
                    k.fx.add(Bit { at: q, size: (side * 0.6, side * 2.8), born: now, life: 0.5, cell: bit::RING, c: GOLD, layer: Layer::Over, ..Default::default() });
                    k.fx.sparks(now, q, 20, side * 6.0, side * 0.18, GOLD, 0.7, Layer::Over);
                    house.sound(Sound { name: "lamp", loud: 1.0, pan: 0.0, cents: climb(d.step as usize) });
                    d.step += 1;
                }
                t >= d.long
            }
            Beat::Lift { .. } => {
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
        let want = if self.deep.is_some() { 1.0 } else { 0.0 };
        self.down += (want - self.down) * (1.0 - (-2.2 * dt).exp());
        self.scene = comes(self.scene, want, dt * k.pace());
        self.flung.retain(|f| now - f.2 < 0.42);
        // (Another bet has ground of its own: it's there as soon as that's looked at.)
        if k.still && self.kept != k.kept && self.deep.is_none() && self.work.iter().all(|w| w.then.is_empty()) {
            self.remembers(k);
        }
        for c in 0..COLS {
            while let Some(t) = self.work[c].then.front().copied().filter(|t| t.at <= k.clock) {
                self.work[c].then.pop_front();
                self.happens(k, c, t.what, t.at, now, lay, house);
            }
            if self.work[c].goes.is_some_and(|g| k.clock - g.0 > GOES) {
                self.work[c].goes = None;
            }
        }
        let l = self.yard.lands(k.clock);
        let side = lay.side();
        for i in l.cells {
            let (c, sym) = (i / HATCH, self.yard.cells[i].sym);
            let pan = c as f32 / 5.0 * 0.8 - 0.4;
            if sym == LAMP {
                let n = self.yard.cells.iter().filter(|c| c.sym == LAMP && c.landed && !c.gone && c.out.is_none()).count();
                house.sound(Sound { name: "lamp", loud: 0.9, pan, cents: climb(n.saturating_sub(1)) });
                k.fx.add(Bit { at: Self::at(lay, c, (i % HATCH) as f32), size: (side * 0.5, side * 2.0), born: now, life: 0.45, cell: bit::RING, c: GOLD, a: 0.9, layer: Layer::Board, ..Default::default() });
            } else if sym != NONE {
                house.sound(Sound { name: "land", loud: 0.5, pan, cents: sym as i32 * 120 });
            }
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, _house: &mut dyn House) {
        self.backdrop(k, p, lay, hall, now);
        self.shafts(k, p, lay, now);
        if let Some(f) = k.art.here("frame", How::AsItIs) {
            pic(p, f.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, mix(Color32::WHITE, Color32::from_rgb(196, 208, 255), self.down * 0.7));
        }
        if let Some(fx) = k.art.here("fx", How::AsItIs) {
            for (i, x) in [62.0f32, 1_772.0].into_iter().enumerate() {
                let a = 0.55 + 0.12 * (now as f32 * 6.0 + i as f32 * 2.0).sin() + 0.06 * (now as f32 * 17.0).sin();
                pic(p, fx.id(), uv(bit::SOFT), lay.frame.min + vec2(x, 300.0) * lay.k, Vec2::splat(460.0 * lay.k), 0.0, light(Color32::from_rgb(255, 190, 96), a));
            }
        }
        // Its name, over him.
        k.logo(p, lay, vec2(1_300.0, 784.0), lay.frame.right() - 20.0 * lay.k, PLACE.top / PLACE.him.y, now);
        self.meter(k, p, lay, now);
        self.himself(k, p, lay, now);
        self.canary(k, p, lay, now);
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        let (Some(syms), Some(blocks), Some(fx)) = (k.art.here("symbols", How::AsItIs), k.art.here("blocks", How::AsItIs), k.art.here("fx", How::AsItIs)) else { return };
        let block = |i: usize| Rect::from_min_size(pos2((i % 4) as f32 / 4.0, (i / 4) as f32 / 2.0), vec2(0.25, 0.5));
        // What it's like down there: its ground, and the chests under it.
        let side = (r.width() * 0.27).min(r.height() * 0.115);
        let top = r.top() + r.height() * 0.12;
        let kinds: [[usize; 3]; 3] = [[0, 1, 0], [0, 2, 1], [2, 3, 2]];
        let sorts: [[usize; 3]; 3] = [[3, 3, 4], [3, 4, 5], [4, 5, 6]];
        for (i, kind) in kinds[way].into_iter().enumerate() {
            let x = r.center().x + (i as f32 - 1.0) * side * 1.03;
            for j in 0..3 {
                pic(p, blocks.id(), block(sorts[way][(i + j) % 3]), pos2(x, top + (j as f32 + 0.5) * side), Vec2::splat(side * 1.02), 0.0, ink(Color32::WHITE, a));
            }
            let at = pos2(x, top + 3.55 * side);
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(side * 2.0), 0.0, light(SHINES[kind], (0.4 + 0.3 * hot) * a));
            pic(p, syms.id(), sixteenth(if hot > 0.5 { OPEN } else { SHUT } + kind), at - vec2(0.0, side * 0.06 * hot), Vec2::splat(side * (1.05 + 0.12 * hot)), 0.02 * hot * (now as f32 * 24.0 + i as f32).sin(), ink(Color32::WHITE, a));
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(236, 220, 206));
        let begins = if self.begins > 1 { format!("Everything x{} from the start", self.begins) } else { "Every chest: x1 more, 3 more spins".to_string() };
        k.way(p, r, z, WAYS[way].0, WAYS[way].2, WAYS[way].1, &begins, soft, a, house);
        for j in 0..3 {
            let at = pos2(r.center().x + (j as f32 - 1.0) * 38.0 * z, r.top() + r.height() * 0.925);
            let on = j <= way;
            pic(p, syms.id(), sixteenth(NUGGET), at, Vec2::splat(33.0 * z), 0.0, ink(if on { Color32::WHITE } else { Color32::from_gray(80) }, a));
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("him", How::AsItIs) {
            let size = fits(vec2(900.0, 1_274.0), r.size());
            pic(p, t.id(), WHOLE, r.center(), size, 0.03 * (now * 1.7).sin(), ink(Color32::WHITE, a));
        }
    }

    fn seated(&self) -> bool {
        self.deep.is_some()
    }

    fn music(&self) -> &'static str {
        if self.deep.is_some() { "deep" } else { "day" }
    }

    fn badge(&self, way: u8) -> usize {
        // (His shovel, his hammer for overtime, a lantern, and the best chest there is.)
        match way {
            1 => 3,
            2 => LAMP as usize,
            3 => OPEN + 3,
            _ => 1,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "What you've dug stays dug. Even till tomorrow.",
            "Every chest you can see is one you can get to.",
            "The canary only sings when there's something in it.",
            "Three lanterns, and the lift comes up.",
            "He's been down there since before there was a hill.",
            "Ore pays as it breaks.",
            "Each bet has a mine of its own.",
        ]
    }
}
