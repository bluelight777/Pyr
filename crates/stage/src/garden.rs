//! Rock Garden, as it's seen: a bed of dark earth in an old wall, where an old stone comes to stand now and then, wakes, and walks home as the golem stamps.
//!
//! What it has in common with the other machines is in `kit.rs`, and its reels are `reels.rs`'s. What's here is its own: the old stones, each as tall as a reel, wherever they stand and however they get
//! there; the daisies that stay where one has been, each on a cushion of grass; the wall they go home to, which is kept from one spin to the next; the round stone over the reels that counts what's left; and
//! the garden, which lies in snow till all twelve are home.

use std::collections::VecDeque;

use egui::epaint::RectShape;
use egui::{Align2, Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::garden::{Beat, CELLS, DAISY, DOUBLE, GOLDEN, GREY, Grid, KINDS, MOSSY, NONE, Places, REELS, ROWS, RULES, STONE, SUN, Stones, WALL, Win};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{FLASH, WHOLE, back, cover, ink, light, mix, out, over, pic, pic4, quad, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, uv};
use crate::kit::{BLINK, MOMENT, Cue, Doing, Flies, Flight, Kit, Lay, Look, Place, SAID, SEEN, Scene, Sum, climb, fits, hash, on_card, says_on, rises, sixteenth};
use crate::num::Letters;
use crate::reels::{Reels, Seen};
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "symbols" => kept("garden/symbols.webp"),
        "stones" => kept("garden/stones.webp"),
        "wall" => kept("garden/wall.webp"),
        "plank" => kept("garden/plank.webp"),
        "sign" => kept("garden/sign.webp"),
        "grass" => kept("garden/grass.webp"),
        "bed" => kept("garden/bed.webp"),
        "numbers" => kept("garden/numbers.webp"),
        "letters" => kept("garden/letters.webp"),
        "gilt" => kept("garden/gilt.webp"),
        "chisel" => kept("garden/chisel.webp"),
        "titles" => kept("garden/titles.webp"),
        "signs" => kept("garden/signs.webp"),
        "frame" => kept("garden/frame.webp"),
        "logo" => kept("garden/logo.webp"),
        "back" => kept("garden/back.webp"),
        "spring" => kept("garden/spring.webp"),
        "him" => kept("garden/him.webp"),
        _ => return None,
    })
}

/// Its film: the golem, and the golem in bloom.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("garden/him.mp4"))
}

include!("../assets/garden/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 214, 104);
const NIGHT: Color32 = Color32::from_rgb(20, 28, 24);
const LEAF: Color32 = Color32::from_rgb(150, 226, 92);
const CREAM: Color32 = Color32::from_rgb(255, 246, 226);
const SNOW: Color32 = Color32::from_rgb(232, 242, 255);
const SUNNY: Color32 = Color32::from_rgb(255, 234, 166);
const EMBER: Color32 = Color32::from_rgb(255, 150, 60);
const DUST: Color32 = Color32::from_rgb(196, 180, 158);
const WATER: Color32 = Color32::from_rgb(150, 218, 255);
const BRASS: Color32 = Color32::from_rgb(214, 170, 92);
const BARK: Color32 = Color32::from_rgb(70, 44, 24);
/// A stone that isn't there yet.
const LOOMS: Color32 = Color32::from_rgb(96, 128, 132);
/// The light each kind of stone stands in: a grey one, a mossy one, a golden one.
const AURAS: [Color32; 3] = [Color32::from_rgb(214, 226, 240), LEAF, Color32::from_rgb(255, 194, 78)];

/// The two lights of each thing that grows here, by its number: deep and bright.
const GLOWS: [[Color32; 2]; 10] = [
    [Color32::from_rgb(196, 128, 72), Color32::from_rgb(255, 214, 160)],
    [Color32::from_rgb(232, 108, 44), Color32::from_rgb(255, 188, 132)],
    [Color32::from_rgb(232, 176, 30), Color32::from_rgb(255, 230, 120)],
    [Color32::from_rgb(168, 84, 206), Color32::from_rgb(226, 172, 255)],
    [Color32::from_rgb(206, 122, 44), Color32::from_rgb(255, 200, 124)],
    [Color32::from_rgb(214, 52, 44), Color32::from_rgb(255, 156, 132)],
    [Color32::from_rgb(74, 176, 62), Color32::from_rgb(172, 246, 132)],
    [Color32::from_rgb(72, 92, 214), Color32::from_rgb(164, 188, 255)],
    [Color32::from_rgb(255, 196, 60), Color32::from_rgb(255, 244, 196)],
    [Color32::from_rgb(255, 196, 60), Color32::from_rgb(255, 244, 196)],
];
/// So many of it, in words.
const NAMES: [&str; KINDS] = ["HEDGEHOGS", "ROBINS", "BEES", "SNAILS", "ACORNS", "TOADSTOOLS", "CLOVERS", "BERRIES"];
const FLOWERS: &str = "ALL IN FLOWER!";

/// What there is in the sheet besides what grows (that comes first, by its number).
const SPROUT: usize = 10;
const FACE: usize = 11;
const CAN: usize = 12;
const PETAL: usize = 15;
const BUTTERFLY: usize = 14;

/// What he does.
const CHEERS: usize = 0;
const STAMPS: usize = 1;
const WATERS: usize = 2;

/// The signs, by what they say.
const SIGNS: [&str; 5] = ["A STONE WAKES!", "SPRING!", "HOME AT LAST!", "DAISIES DOUBLE!", "ONE MORE SPIN!"];

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 2304.0, y: 1542.0 },
    window: Rect { min: Pos2 { x: 690.0, y: 386.0 }, max: Pos2 { x: 2014.0, y: 1296.0 } },
    cols: REELS,
    rows: ROWS,
    sum: Pos2 { x: 1154.5, y: 1446.0 },
    // (The plank that says how many are missing.)
    meter: Rect { min: Pos2 { x: 294.0, y: 1124.0 }, max: Pos2 { x: 584.0, y: 1280.3 } },
    him: Vec2 { x: 860.0, y: 1000.0 },
    top: 149.0,
    ends: 0.884,
    lap: 90.0,
    tall: 0.58,
    left: false,
};
/// The old wall beside the reels. Its stones lie two and two, from the lowest up: where, how much higher each pair, and how big one's picture is.
const OLD: Rect = Rect { min: Pos2 { x: 289.0, y: 386.0 }, max: Pos2 { x: 589.0, y: 1296.0 } };
const LIES: ([f32; 2], f32, f32) = ([364.0, 513.0], 1063.0, 104.0);
const BLOCK: Vec2 = Vec2 { x: 150.0, y: 112.5 };
/// The ledge under the reels, with its brass rim.
const LEDGE: Rect = Rect { min: Pos2 { x: 777.0, y: 1396.0 }, max: Pos2 { x: 1532.0, y: 1495.0 } };
const HOMES: usize = WALL as usize;
/// The round stone over the reels that counts: its middle, and how far it goes from there.
const DIAL: (Pos2, f32) = (Pos2 { x: 1151.0, y: 162.0 }, 144.0);
/// A stone on its reel: how tall it is and how far over the reel's foot it stands, in heights of the reels; and how wide its picture is beside that.
const TALL: f32 = 0.885;
const FOOT: f32 = 0.035;
const SHAPE: f32 = 384.0 / 1024.0;
/// Something to look at before the first spin, and when spring's over.
const SHOW: [u8; CELLS] = [3, 2, 5, 7, 0, 6, 1, 4, 7, 6, 3, 2, 5, 7, 1];
/// How big what grows is, in parts of its place.
const OWN: f32 = 0.89;
/// Where his foot comes down, and where the water comes out of his can, in parts of his picture.
const TREADS: Vec2 = Vec2 { x: 0.35, y: 0.985 };
const POURS: [Vec2; 2] = [Vec2 { x: 0.345, y: 0.60 }, Vec2 { x: 0.40, y: 0.69 }];

/// How long after one reel the next one stands, as it's played and while a stone walks; and how much longer it takes that a stone's coming on.
const APART: (f64, f64) = (0.13, 0.085);
const COMES: f64 = 0.50;
/// How long what's won is shown; how long a stone's in the air for a step, and on its way home; and how long after one block of the wall the next one is there.
const WINS: f32 = 0.80;
const HOP: f32 = 0.40;
const HOME: f32 = 0.66;
const FILLS: f64 = 0.12;

/// Where a stone is: on a reel, in the old wall, or far off.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Bed(usize),
    Wall(usize),
    Away,
}

/// One of the old stones that's about.
#[derive(Clone, Copy, Debug)]
struct Rock {
    kind: u8,
    on: Spot,
    /// It comes down with its reel.
    comes: bool,
    /// It's on its way: from where, since when, for how long.
    hop: Option<(Spot, f64, f32)>,
    /// Since when its eyes are open; from when till when it laughs; and when it last came down on its feet.
    wakes: f64,
    laughs: (f64, f64),
    down: f64,
    /// Which one it is: they don't blink together, and every other one's seen from its other side.
    own: u64,
}

/// Spring, as it goes.
#[derive(Clone, Copy, Debug)]
struct Spring {
    rich: bool,
    left: u32,
    last: bool,
}

/// What comes a little later than what it comes of.
#[derive(Clone, Copy, Debug)]
enum Due {
    /// A daisy comes up there, or the one that's there doubles.
    Blooms(usize, u8),
    /// So many stones lie in the old wall now.
    Lies(usize),
    /// Spring has so many spins left.
    Left(u32),
    /// The one on that reel opens its eyes; and whether that's called out.
    Wakes(usize, bool),
    /// Something to be heard: what, how loud, from where, how much higher.
    Plays(&'static str, f32, f32, i32),
}

/// What's written under a sum: how many of what.
#[derive(Clone, Debug)]
struct Tag {
    text: String,
    at: Pos2,
    since: f64,
    high: f32,
}

/// A petal, or a drop of water, on its way.
#[derive(Clone, Copy, Debug)]
struct Leaf {
    at: Pos2,
    vel: Vec2,
    fall: f32,
    born: f64,
    life: f32,
    turn: f32,
    spin: f32,
    big: f32,
    wet: bool,
}

pub struct Garden {
    reels: Reels,
    /// The daisies that stay ([`NONE`] where there's none), and when each came up, or doubled; and those of the round before, on their way out.
    stay: Grid,
    grew: [f64; CELLS],
    /// When what lies there came up by itself, and not with its reel.
    comes_up: [f64; CELLS],
    went: Option<(Grid, f64)>,
    rocks: Vec<Rock>,
    born: u64,
    /// How many stones are home in the old wall, and when each came to lie there; those that leave it as it's emptied; and what was kept as that was last looked up.
    wall: usize,
    set: [f64; HOMES],
    sinks: Option<(usize, usize, f64)>,
    empties: bool,
    kept: (u64, u8),
    /// The reel a stone's coming on.
    waits: Option<usize>,
    /// How often they've stepped in this round, how many daisies have come up in this step, whether one's doubled yet, and when his foot last came down.
    walked: usize,
    blooms: usize,
    doubled: bool,
    stamped: f64,
    /// When it last rained, and where the green goes along the ground from his can, since when.
    rained: f64,
    ripple: f64,
    spring: Option<Spring>,
    /// Who comes out of the wall is being asked: for a rich spring or not.
    asked: Option<bool>,
    /// When what the round stone says last changed.
    counted: f64,
    /// How far it is from winter to spring.
    deep: f32,
    leaves: Vec<Leaf>,
    /// Where the sum stands on the page.
    ledge: Rect,
    sums: Vec<String>,
    tags: Vec<Tag>,
    due: VecDeque<(f64, Due)>,
    /// What's won has been seen by then: the light's back on all of them.
    light_at: Option<f64>,
    burnt: Letters,
    cut: Letters,
}

fn on(lay: &Lay, x: f32, y: f32) -> Pos2 {
    lay.frame.min + vec2(x, y) * lay.k
}

fn part(lay: &Lay, r: Rect) -> Rect {
    Rect::from_min_max(on(lay, r.min.x, r.min.y), on(lay, r.max.x, r.max.y))
}

fn each(at: Places) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |i| at & (1 << i) != 0)
}

/// Where a stone of the wall lies: all of its picture.
fn block(lay: &Lay, i: usize) -> Rect {
    Rect::from_center_size(on(lay, LIES.0[i % 2], LIES.1 - LIES.2 * (i / 2) as f32), BLOCK * lay.k)
}

/// Where a stone stands: its feet, and how tall it is there.
fn stand(lay: &Lay, spot: Spot) -> (Pos2, f32) {
    match spot {
        Spot::Bed(c) => (pos2(lay.reels.left() + (c as f32 + 0.5) * lay.cell.x, lay.reels.bottom() - lay.reels.height() * FOOT), lay.reels.height() * TALL),
        Spot::Wall(i) => {
            let r = block(lay, i);
            (r.center_bottom(), r.height() * 1.3)
        }
        // (On the beam's far end, and small: it's a good way off by then.)
        Spot::Away => (on(lay, 170.0, 150.0), lay.reels.height() * 0.13),
    }
}

/// One of the pictures in the wall's sheet, the stones', and the grass's.
fn block_uv(i: usize) -> Rect {
    Rect::from_min_size(pos2((i % 4) as f32 / 4.0, (i / 4) as f32 / 3.0), vec2(0.25, 1.0 / 3.0)).shrink(1.0 / 1440.0)
}
fn stone_uv(kind: u8, face: usize, flip: bool) -> Rect {
    let r = Rect::from_min_size(pos2((kind.clamp(GREY, GOLDEN) - GREY) as f32 / 3.0, face as f32 / 3.0), Vec2::splat(1.0 / 3.0)).shrink(1.0 / 3072.0);
    if flip { Rect { min: pos2(r.max.x, r.min.y), max: pos2(r.min.x, r.max.y) } } else { r }
}
fn grass_uv(i: usize) -> Rect {
    let j = (hash(i as u64, 5) * 4.0) as usize % 4;
    Rect::from_min_size(pos2((j % 2) as f32 * 0.5, (j / 2) as f32 * 0.5), Vec2::splat(0.5)).shrink(1.0 / 768.0)
}

/// What runs past: mostly what there's most of. (Never a daisy or a stone: those come some other way.)
fn strip(n: u64) -> (u8, u32) {
    (((hash(n, 71).powf(0.80) * KINDS as f32) as u8).min(KINDS as u8 - 1), 0)
}

/// What the wins of this spin are worth to it, before the next one.
fn banked(k: &mut Kit) {
    if k.won > 0 {
        let won = k.won;
        k.banks(won, 0.2);
    }
}

/// Whether the stones take a step next.
fn walks_on(next: &VecDeque<Beat>) -> bool {
    match next.front() {
        Some(Beat::Stamps { .. }) => true,
        Some(Beat::Turn { .. }) => matches!(next.get(1), Some(Beat::Stamps { .. })),
        _ => false,
    }
}

/// Dust that's kicked up on both sides of something that comes down.
fn dust(k: &mut Kit, now: f64, at: Pos2, wide: f32, many: usize, a: f32) {
    for j in 0..many {
        let (x, s, l, t, cell) = {
            let d = k.fx.dice();
            (d.range(0.2, 1.0), d.range(0.6, 1.2), d.range(0.6, 1.0), d.range(0.0, 6.0), bit::SMOKE + d.below(3) as u8)
        };
        let to = if j % 2 == 0 { -1.0 } else { 1.0 };
        let vel = vec2(to * wide * (0.6 + 1.1 * x), -wide * 0.30 * s);
        k.fx.add(Bit { at: at + vec2(to * wide * 0.34 * x, 0.0), vel, drag: 2.8, size: (wide * 0.26 * s, wide * 0.72 * s), turn: t, spin: 0.7 * to, born: now, life: 0.75 * l, cell, c: DUST, a, light: false, layer: Layer::Over, ..Default::default() });
    }
}

/// How far the green has come, from his can: in parts of the reels' width, so long after it set out.
fn green(u: f32) -> f32 {
    (REELS as f32 + 0.9 - 5.9 * over(u, 0.0, 0.85)) / REELS as f32
}

/// Rain on the beds: about where, how wide (both in parts of the reels' width), and how many drops there are of it at once.
fn shower(k: &Kit, p: &Painter, lay: &Lay, now: f64, (mid, wide): (f32, f32), many: u64, a: f32) {
    let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
    let own = p.with_clip_rect(lay.reels.intersect(p.clip_rect()));
    let mut m = Mesh::with_texture(fx.id());
    for i in 0..many {
        let n = now * (1.9 + 0.9 * hash(i, 61) as f64) + hash(i, 62) as f64;
        let (n, v) = (n.floor() as u64, n.fract() as f32);
        // (Thickest in the middle.)
        let x = mid + (hash(n, 63 + i) + hash(n, 163 + i) - 1.0) * wide * 0.62 - 0.06 * v;
        let at = pos2(lay.reels.left() + lay.reels.width() * x, lay.reels.top() + lay.reels.height() * (v * 1.18 - 0.1));
        quad(&mut m, uv(bit::STREAK), at, vec2(lay.cell.y * 0.44, lay.cell.y * 0.046), 1.72, light(WATER, 0.80 * a));
        // Where it comes down, it's wet.
        if v > 0.80 {
            let u = (v - 0.80) / 0.20;
            quad(&mut m, uv(bit::HOOP), pos2(at.x, lay.reels.bottom() - lay.cell.y * (0.05 + 0.16 * hash(n, 64 + i))), lay.cell.x * vec2(0.34, 0.11) * (0.3 + u), 0.0, light(WATER, 0.75 * a * (1.0 - u)));
        }
    }
    own.add(Shape::mesh(m));
}

/// A piece of oak, as it's cut from the plank: its grain, and a brass rim if it has one.
fn oak(p: &Painter, plank: &TextureHandle, r: Rect, rim: f32, a: f32) {
    let round = |d: f32| CornerRadius::same((r.height() * 0.20 - d).clamp(1.0, 120.0) as u8);
    if rim > 0.0 {
        p.rect_filled(r, round(0.0), ink(mix(BRASS, BARK, 0.62), a));
        p.rect_filled(r.shrink(rim * 0.22), round(rim * 0.22), ink(BRASS, a));
    } else {
        p.rect_filled(r, round(0.0), ink(BARK, a));
    }
    let r = r.shrink(if rim > 0.0 { rim } else { (r.height() * 0.05).max(1.0) });
    // (As much of the grain as is as long and as tall as this is.)
    let tall = 0.36 * (r.width() / r.height().max(1.0) / 1.79).recip().clamp(0.35, 1.0);
    let of = Rect::from_center_size(pos2(0.5, 0.50), vec2(0.66, tall));
    p.add(RectShape::filled(r, round(rim), ink(Color32::WHITE, a)).with_texture(plank.id(), of));
}

impl Rock {
    /// Where it is just now: its feet, how tall it is, how far it leans, how much it's squashed; and how far it is on its way (1: it stands).
    fn at(&self, lay: &Lay, clock: f64) -> (Pos2, f32, f32, f32, f32) {
        let (to, tall) = stand(lay, self.on);
        let Some((from, since, long)) = self.hop else {
            let t = (clock - self.down) as f32;
            let sits = if (0.0..1.2).contains(&t) { 0.085 * (-6.0 * t).exp() * (17.0 * t).cos() } else { 0.0 };
            return (to, tall, 0.0, sits, 1.0);
        };
        let (a, was) = stand(lay, from);
        let t = (clock - since) as f32;
        if t < 0.0 {
            // (It ducks before it goes.)
            return (a, was, 0.0, 0.05 * over(t, -0.10, 0.0), 0.0);
        }
        let u = over(t, 0.0, long);
        let e = u * u * (3.0 - 2.0 * u);
        let high = lay.reels.height() * if matches!((from, self.on), (Spot::Bed(_), Spot::Bed(_))) { 0.12 } else { 0.24 };
        let lean = (to.x - a.x).signum() * 0.10 * (u * std::f32::consts::PI).sin();
        (a + (to - a) * e - vec2(0.0, high * 4.0 * u * (1.0 - u)), was + (tall - was) * e, lean, -0.045 * (u * std::f32::consts::PI).sin(), u)
    }

    fn stands(&self) -> bool {
        self.hop.is_none() && !self.comes
    }
}

impl Garden {
    fn later(&mut self, at: f64, what: Due) {
        let i = self.due.partition_point(|d| d.0 <= at);
        self.due.insert(i, (at, what));
    }

    /// All that was still to come of what's been is so now.
    fn settles(&mut self, k: &mut Kit, now: f64, lay: &Lay, house: &mut dyn House) {
        while let Some((_, what)) = self.due.pop_front() {
            self.happens(k, what, now, lay, house);
        }
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        self.wall as u64
    }

    /// The wall as it's kept for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = (k.kept, k.play);
        let n = (k.kept as usize).min(HOMES);
        if self.empties && n < self.wall {
            self.sinks = Some((n, self.wall, k.clock));
        }
        for i in self.wall..n.max(self.wall) {
            self.set[i] = k.clock - 10.0;
        }
        (self.wall, self.empties) = (n, false);
    }

    /// Whether a stone stands on that reel, over whatever's there.
    fn covered(&self, c: usize) -> bool {
        self.rocks.iter().any(|r| r.on == Spot::Bed(c) && r.stands())
    }

    /// The daisies of a round that's over go.
    fn wilts(&mut self, clock: f64) {
        if self.stay != [NONE; CELLS] {
            self.went = Some((self.stay, clock));
            self.stay = [NONE; CELLS];
        }
    }

    fn rock(&mut self, kind: u8, on: Spot, clock: f64) -> Rock {
        self.born += 1;
        Rock { kind, on, comes: false, hop: None, wakes: clock, laughs: (-10.0, -10.0), down: -10.0, own: self.born }
    }

    /// How many steps the last of them has to go till they're all home.
    fn to_go(&self) -> usize {
        self.rocks.iter().filter(|r| !r.comes).filter_map(|r| if let Spot::Bed(c) = r.on { Some(c + 1) } else { None }).max().unwrap_or(0)
    }

    /// Petals out of a flower that's just opened.
    fn petals(&mut self, k: &mut Kit, now: f64, at: Pos2, side: f32, many: usize) {
        for _ in 0..many {
            let d = k.fx.dice();
            let (turn, far, s, l, spin) = (d.range(-2.9, -0.2), d.range(0.5, 1.0), d.range(0.7, 1.2), d.range(0.7, 1.1), d.range(-4.0, 4.0));
            self.leaves.push(Leaf { at: at + Vec2::angled(turn) * side * 0.22, vel: Vec2::angled(turn) * side * 2.7 * far, fall: side * 2.6, born: now, life: l, turn: turn + 1.6, spin, big: side * 0.20 * s, wet: false });
        }
    }

    fn happens(&mut self, k: &mut Kit, what: Due, now: f64, lay: &Lay, house: &mut dyn House) {
        let (clock, side) = (k.clock, lay.side());
        match what {
            Due::Blooms(i, what) => {
                let doubled = what == DOUBLE && self.stay[i] == DAISY;
                (self.stay[i], self.grew[i]) = (what, if doubled { clock - 0.10 } else { clock });
                if self.reels.stands(i / ROWS) {
                    self.reels.cells[i].sym = what;
                }
                let at = lay.at(i);
                k.fx.add(Bit { at, size: (side * 0.7, side * 1.9), born: now, life: 0.42, cell: bit::SOFT, c: if what == DOUBLE { SUNNY } else { LEAF }, a: 0.8, layer: Layer::Board, ..Default::default() });
                k.fx.sparks(now, at, 9, side * 3.6, side * 0.11, if what == DOUBLE { GOLD } else { LEAF }, 0.55, Layer::Over);
                self.petals(k, now, at, side, if what == DOUBLE { 7 } else { 4 });
                let pan = (i / ROWS) as f32 / 4.0 * 0.8 - 0.4;
                let cents = climb(self.blooms);
                house.sound(if doubled { Sound { name: "double", loud: 0.85, pan, cents } } else { Sound { name: "bloom", loud: 0.85, pan, cents } });
                self.blooms += 1;
                // (The first time, that's said.)
                if doubled && !std::mem::replace(&mut self.doubled, true) {
                    k.hush();
                    k.say(SIGNS[3], lay.reels.center_top() + vec2(0.0, lay.cell.y * 0.52), 0.85, GOLD);
                }
            }
            Due::Lies(n) => {
                let i = n.clamp(1, HOMES) - 1;
                (self.wall, self.set[i], self.counted) = (i + 1, clock, clock);
                let r = block(lay, i);
                dust(k, now, r.center_bottom(), r.width(), 6, 0.40);
                k.fx.add(Bit { at: r.center(), size: (r.width() * 0.5, r.width() * 2.2), born: now, life: 0.5, cell: bit::RING, c: GOLD, a: 0.9, layer: Layer::Over, ..Default::default() });
                k.fx.sparks(now, r.center(), 16, r.width() * 3.4, r.width() * 0.12, GOLD, 0.6, Layer::Over);
                k.fx.shake(now, 3.5, 0.2);
                house.sound(Sound { name: "wall", loud: 1.0, pan: -0.6, cents: climb(i.min(9)) });
                if i + 1 == HOMES {
                    k.fx.flash(now, SUNNY, 0.26, 0.5);
                    house.sound(Sound { name: "whole", loud: 1.0, pan: -0.4, cents: 0 });
                }
            }
            Due::Left(n) => {
                if let Some(s) = &mut self.spring {
                    (s.left, s.last) = (n, false);
                }
                self.counted = clock;
                k.fx.sparks(now, on(lay, DIAL.0.x, DIAL.0.y), 18, side * 3.2, side * 0.15, GOLD, 0.6, Layer::Over);
            }
            Due::Wakes(c, called) => {
                let Some(r) = self.rocks.iter_mut().find(|r| r.on == Spot::Bed(c)) else { return };
                r.wakes = clock;
                let (kind, own) = (r.kind, r.own);
                let (foot, tall) = stand(lay, Spot::Bed(c));
                let face = foot - vec2(0.0, tall * 0.76);
                let aura = AURAS[(kind.max(GREY) - GREY).min(2) as usize];
                k.fx.add(Bit { at: face, size: (side * 0.6, side * 2.4), born: now, life: 0.6, cell: bit::RING, c: aura, a: 0.9, layer: Layer::Over, ..Default::default() });
                k.fx.add(Bit { at: face, size: (side * 2.4, side * 1.4), born: now, life: 0.5, cell: bit::SOFT, c: aura, a: 0.8, layer: Layer::Over, ..Default::default() });
                if kind == GOLDEN {
                    k.fx.sparks(now, face, 40, side * 6.5, side * 0.16, GOLD, 0.9, Layer::Over);
                    k.fx.flash(now, GOLD, 0.20, 0.4);
                    house.sound(Sound { name: "golden", loud: 1.0, pan: c as f32 / 4.0 * 0.8 - 0.4, cents: 0 });
                }
                house.sound(Sound { name: "wakes", loud: 1.0, pan: c as f32 / 4.0 * 0.8 - 0.4, cents: -100 * (own % 3) as i32 });
                if called {
                    k.hush();
                    // (Under its face: that's what's to be seen.)
                    k.say(SIGNS[0], lay.reels.center_bottom() - vec2(0.0, lay.cell.y * 0.52), 0.95, GOLD);
                }
            }
            Due::Plays(name, loud, pan, cents) => house.sound(Sound { name, loud, pan, cents }),
        }
    }

    /// Everything that's been won together comes up over the places it's won on: each kind's sum, and how many of it there are.
    fn tells(&mut self, k: &mut Kit, wins: &[Win], lay: &Lay) {
        for s in self.sums.drain(..) {
            k.unsay(&s);
        }
        self.tags.clear();
        // (The best of them has the best place.)
        let mut all: Vec<&Win> = wins.iter().collect();
        all.sort_by_key(|w| std::cmp::Reverse(w.pays));
        let sum = |w: &&Win| {
            let over: Vec<Pos2> = places(&self.reels, w).filter(|i| self.reels.cells[*i].sym != STONE).map(|i| lay.at(i)).collect();
            let mid = (over.iter().fold(Vec2::ZERO, |a, b| a + b.to_vec2()) / over.len().max(1) as f32).to_pos2();
            let mid = over.iter().copied().min_by(|a, b| (*a - mid).length().total_cmp(&(*b - mid).length())).unwrap_or(lay.reels.center());
            let worth = w.pays as f32 / 100.0;
            Sum { x100: w.pays, over, mid, big: if all.len() == 1 { 0.62 } else { 0.48 } + (0.06 * worth.max(1.0).ln()).min(0.34) }
        };
        let sums: Vec<Sum> = all.iter().map(sum).collect();
        let names: Vec<String> = all.iter().map(|w| if w.kind == DAISY { FLOWERS.into() } else { format!("{} {}", w.n, NAMES[w.kind as usize % KINDS]) }).collect();
        // (How high what's burnt into its little plank is, for a sum so high.)
        let high = |sum: f32| (sum * 0.25).max(9.0);
        let stand = k.tells_all(&sums, |i, sum| vec2(self.burnt.wide(&names[i], high(sum)) + high(sum) * 1.5, high(sum) * 1.84), lay);
        for (s, text) in stand.into_iter().zip(names) {
            let high = high(s.high);
            self.sums.push(s.text);
            self.tags.push(Tag { text, at: s.at + vec2(0.0, s.high * 0.5 + high * 1.05), since: k.clock, high });
        }
    }

    /// His foot's come down: every stone takes a step, daisies come up where they stood, and whoever's home is home. How long all that takes.
    #[allow(clippy::too_many_arguments)]
    fn treads(&mut self, k: &mut Kit, right: bool, at: Places, stay: &Grid, home: u8, wall: u64, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let clock = k.clock;
        (self.stamped, self.blooms) = (clock, 0);
        self.walked += 1;
        house.sound(Sound { name: "stamp", loud: 1.0, pan: 0.45, cents: 0 });
        k.fx.shake(now, 9.0, 0.36);
        // (Out from under it, if he could be there in time.)
        if let Some(r) = lay.him.filter(|_| k.did(0.25, now)) {
            let foot = r.min + r.size() * TREADS;
            dust(k, now, foot, r.width() * 0.34, 10, 0.50);
            k.fx.add(Bit { at: foot, size: (r.width() * 0.3, r.width() * 1.3), born: now, life: 0.34, cell: bit::SOFT, c: EMBER, a: 0.55, layer: Layer::Over, ..Default::default() });
        }
        let mut long = 0.60;
        // (Whoever's in front goes first.)
        let mut order: Vec<usize> = (0..self.rocks.len()).filter(|j| matches!(self.rocks[*j].on, Spot::Bed(_))).collect();
        order.sort_by_key(|j| if let Spot::Bed(c) = self.rocks[*j].on { if right { REELS - c } else { c } } else { 0 });
        for (q, j) in order.into_iter().enumerate() {
            let Spot::Bed(c) = self.rocks[j].on else { continue };
            let since = clock + q as f64 * 0.05;
            if right || c > 0 {
                let to = Spot::Bed(if right { (c + 1).min(REELS - 1) } else { c - 1 });
                (self.rocks[j].on, self.rocks[j].hop) = (to, Some((Spot::Bed(c), since, HOP)));
                house.sound(Sound { name: "hop", loud: 0.8, pan: c as f32 / 4.0 * 0.8 - 0.4, cents: -150 * q as i32 });
                continue;
            }
            // Home: into its place in the wall. (One that was woken has none there.)
            let n = (wall as usize).min(HOMES);
            let counts = home != 0 && n > self.wall;
            (self.rocks[j].on, self.rocks[j].hop, self.rocks[j].laughs) = (if counts { Spot::Wall(self.wall) } else { Spot::Away }, Some((Spot::Bed(0), since, HOME)), (clock - 0.1, clock + 2.0));
            k.hush();
            k.say(SIGNS[2], lay.reels.center_top() + vec2(0.0, lay.cell.y * 0.52), 0.90, GOLD);
            house.sound(Sound { name: "home", loud: 1.0, pan: -0.4, cents: 0 });
            if counts {
                for (q, i) in (self.wall + 1..=n).enumerate() {
                    self.later(since + HOME as f64 + q as f64 * FILLS, Due::Lies(i));
                }
                long = HOME + (n - self.wall - 1) as f32 * FILLS as f32 + if n == HOMES { 0.75 } else { 0.22 };
            } else {
                long = HOME;
            }
        }
        // What comes up where they stood, one after another.
        let new: Vec<usize> = each(at).filter(|i| self.stay[*i] != stay[*i]).collect();
        for (q, i) in new.iter().enumerate() {
            self.later(clock + 0.20 + q as f64 * 0.09, Due::Blooms(*i, stay[*i]));
        }
        long.max(0.44 + new.len() as f32 * 0.09)
    }

    // ---------------------------------------------------------------------- how that's drawn

    /// The garden in the snow, at dusk; and the same garden on the first morning of spring.
    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d) = (lay.area, smooth(self.deep, 0.0, 1.0));
        let (Some(fx), Some(winter)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let t = now as f32;
        let r = Rect::from_center_size(area.center(), area.size() * 1.03).translate(hall + vec2((now * 0.11).sin() as f32 * area.width() * 0.006, (now * 0.083).cos() as f32 * area.height() * 0.005));
        let part = cover(vec2(16.0, 9.0), r, (0.5, 0.5));
        let at = |x: f32, y: f32| r.min + r.size() * (vec2(x, y) - part.min.to_vec2()) / part.size();
        let (tall, wide) = (r.height() / part.height(), r.width() / part.width());
        if d < 1.0 {
            pic(p, winter.id(), part, r.center(), r.size(), 0.0, Color32::WHITE);
        }
        if let Some(b) = (d > 0.0).then(|| k.art.here("spring", How::AsItIs)).flatten() {
            pic(p, b.id(), part, r.center(), r.size(), 0.0, ink(Color32::WHITE, d));
            // The sun comes in from the upper left, in slow broad beams.
            pic(p, fx.id(), uv(bit::SOFT), at(0.16, 0.06), vec2(wide * 0.9, tall * 0.9), 0.0, light(SUNNY, (0.34 + 0.04 * (t * 0.5).sin()) * d));
            for i in 0..5u64 {
                let a = 0.10 + 0.05 * (t * (0.23 + 0.05 * i as f32) + i as f32 * 1.9).sin();
                pic(p, fx.id(), uv(bit::BAND), at(0.24 + 0.13 * i as f32, 0.42), vec2(tall * 1.5, wide * (0.05 + 0.025 * hash(i, 9))), 1.02 + 0.05 * i as f32, light(SUNNY, a * d));
            }
        }
        // Snow falls, near and far, and gives way to petals.
        if d < 1.0 {
            let mut m = Mesh::with_texture(fx.id());
            for i in 0..90u64 {
                let far = hash(i, 4);
                let u = (now * (0.035 + 0.055 * far as f64) + hash(i, 2) as f64).fract() as f32;
                let x = area.left() + area.width() * ((hash(i, 3) + 0.06 * u + 0.018 * (t * (0.5 + far) + i as f32).sin()).fract());
                let size = area.height() * (0.0045 + 0.0085 * far * far);
                quad(&mut m, uv(bit::DOT), pos2(x, area.top() + area.height() * (u * 1.06 - 0.03)), Vec2::splat(size * 2.0), 0.0, ink(SNOW, (0.35 + 0.5 * far) * (1.0 - d)));
            }
            p.add(Shape::mesh(m));
        }
        if let Some(syms) = (d > 0.0).then(|| k.art.here("symbols", How::AsItIs)).flatten() {
            let mut m = Mesh::with_texture(syms.id());
            for i in 0..22u64 {
                let far = hash(i, 14);
                let u = (now * (0.030 + 0.035 * far as f64) + hash(i, 12) as f64).fract() as f32;
                let x = area.left() + area.width() * ((hash(i, 13) + 0.20 * u + 0.03 * (t * 0.7 + i as f32).sin()).fract());
                let a = (u * 8.0).min(1.0).min((1.0 - u) * 6.0) * (0.55 + 0.4 * far) * d;
                quad(&mut m, sixteenth(PETAL), pos2(x, area.top() + area.height() * (u * 1.1 - 0.05)), Vec2::splat(area.height() * (0.016 + 0.022 * far)), t * (0.5 + far) * if i % 2 == 0 { 1.0 } else { -1.0 } + i as f32, ink(Color32::WHITE, a));
            }
            // Three butterflies, each about its own business: their wings close as they beat.
            for i in 0..3u64 {
                let (a, b) = (t * (0.23 + 0.06 * i as f32) + i as f32 * 2.1, t * (0.31 + 0.05 * i as f32) + i as f32);
                let at = pos2(area.left() + area.width() * (0.16 + 0.34 * i as f32 + 0.11 * a.sin()), area.top() + area.height() * (0.17 + 0.06 * i as f32 + 0.07 * (b * 1.7).sin() + 0.012 * (t * 5.0 + i as f32).sin()));
                let beat = 0.35 + 0.65 * (t * (9.0 + i as f32) + i as f32).sin().abs();
                let size = area.height() * (0.052 - 0.008 * i as f32);
                quad(&mut m, sixteenth(BUTTERFLY), at, vec2(size * beat, size), 0.35 * a.cos(), ink(Color32::WHITE, d));
            }
            p.add(Shape::mesh(m));
        }
    }

    /// The raked earth the reels stand on, and in the old wall behind its stones.
    fn ground(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(bed)) = (k.art.here("fx", How::AsItIs), k.art.here("bed", How::AsItIs)) else { return };
        let (d, t) = (smooth(self.deep, 0.0, 1.0), now as f32);
        let soft = uv(bit::DOT).shrink2(uv(bit::DOT).size() * vec2(0.48, 0.48));
        for (r, tint, of) in [(lay.reels.expand(5.0 * lay.k), Color32::WHITE, WHOLE), (part(lay, OLD).expand(5.0 * lay.k), Color32::from_gray(176), Rect::from_min_max(pos2(0.0, 0.0), pos2(0.227, 1.0)))] {
            pic(p, bed.id(), of, r.center(), r.size(), 0.0, tint);
            // (In spring the sun's on it.)
            p.rect_filled(r, 0.0, ink(Color32::from_rgb(92, 84, 44), 0.30 * d));
            // It lies deeper than its frame: darker along its edges.
            let (a, b) = (ink(Color32::BLACK, 0.55), Color32::TRANSPARENT);
            let w = 46.0 * lay.k;
            pic4(p, fx.id(), soft, Rect::from_min_size(r.min, vec2(r.width(), w * 1.5)), [a, a, b, b]);
            pic4(p, fx.id(), soft, Rect::from_min_size(r.min, vec2(w, r.height())), [a, b, b, a]);
            pic4(p, fx.id(), soft, Rect::from_min_max(pos2(r.right() - w, r.top()), r.max), [b, a, a, b]);
        }
        // A string between one reel and the next, as gardeners have them.
        for c in 1..REELS {
            let x = lay.reels.left() + c as f32 * lay.cell.x;
            let w = (2.4 * lay.k).max(1.0);
            p.rect_filled(Rect::from_min_max(pos2(x - w * 1.6, lay.reels.top()), pos2(x + w * 1.6, lay.reels.bottom())), 0.0, ink(Color32::BLACK, 0.30));
            p.rect_filled(Rect::from_min_max(pos2(x - w / 2.0, lay.reels.top()), pos2(x + w / 2.0, lay.reels.bottom())), 0.0, ink(Color32::from_rgb(206, 182, 138), 0.30));
        }
        // The reel a stone's coming on: the ground's awake there.
        if let Some(c) = self.waits.filter(|c| !self.reels.stands(*c)) {
            let own = Rect::from_min_size(pos2(lay.reels.left() + c as f32 * lay.cell.x, lay.reels.top()), vec2(lay.cell.x, lay.reels.height()));
            pic(p, fx.id(), uv(bit::SOFT), own.center(), own.size() * vec2(1.7, 1.3), 0.0, light(EMBER, 0.42 + 0.12 * (t * 11.0).sin()));
        }
        // The green that runs along the ground from where he's watered.
        let u = (k.clock - self.ripple) as f32;
        if (0.0..1.1).contains(&u) {
            let x = lay.reels.left() + lay.reels.width() * green(u);
            let own = p.with_clip_rect(lay.reels.intersect(p.clip_rect()));
            let a = 1.0 - over(u, 0.7, 1.1);
            pic(&own, fx.id(), uv(bit::SOFT), pos2(x, lay.reels.center().y), vec2(lay.cell.x * 2.2, lay.reels.height() * 1.5), 0.0, light(LEAF, 0.55 * a));
            pic(&own, fx.id(), uv(bit::SOFT), pos2(x, lay.reels.bottom()), vec2(lay.cell.x * 2.6, lay.cell.y * 0.8), 0.0, light(WATER, 0.65 * a));
        }
    }

    /// All that grows on the reels, and runs by on them.
    fn symbols(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(white)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        let (mut under, mut all, mut whites) = (Mesh::with_texture(fx.id()), Mesh::with_texture(syms.id()), Mesh::with_texture(white.id()));
        let (side, clock, t, (dusk, them)) = (lay.side(), k.clock, now as f32, self.reels.dusk(k.clock));
        self.reels.each(lay, clock, |s: Seen| {
            if s.sym == STONE || self.covered(s.col) || s.i.is_some_and(|i| self.stay[i] != NONE) {
                return;
            }
            // (A daisy doesn't come down with a reel: it stands there already, on its grass, and what runs by behind it is something else.)
            let sym = if s.i.is_none() && (s.sym == DAISY || s.sym == DOUBLE) { ((s.col * 3 + 4) % KINDS) as u8 } else { s.sym };
            let up = s.i.map_or(1.0, |i| back(over((clock - self.comes_up[i]) as f32, 0.0, 0.36)));
            if up <= 0.0 {
                return;
            }
            let (mut big, mut turn, mut bright, mut dim) = (side * OWN * up, 0.0f32, 0.0f32, 1.0f32);
            let glow = GLOWS[(sym as usize).min(9)];
            if let Some(c) = &s.cell {
                if let Some(since) = c.lit {
                    let u = (clock - since) as f32;
                    big *= 1.0 + 0.10 * back(over(u, 0.0, 0.24)) + 0.030 * (u * 9.0).sin() * over(u, 0.24, 0.4);
                    turn += 0.055 * (u * 9.0).sin() * over(u, 0.0, 0.3);
                    bright = 0.50 * (1.0 - over(u, 0.0, 0.25));
                    quad(&mut under, uv(bit::SOFT), s.at, lay.cell * vec2(1.45, 1.40), 0.0, light(glow[1], 0.50 * over(u, 0.0, 0.2)));
                } else if s.i.is_none_or(|i| them >> i & 1 == 0) {
                    dim = 1.0 - 0.64 * dusk;
                }
                if sym == SUN {
                    quad(&mut under, uv(bit::RAYS), s.at, Vec2::splat(side * 1.55), t * 0.35, light(SUNNY, 0.62));
                    quad(&mut under, uv(bit::SOFT), s.at, Vec2::splat(side * 1.6), 0.0, light(GOLD, 0.60));
                    if let Some(since) = c.struck {
                        big *= 1.0 + 0.40 * (1.0 - out(over((clock - since) as f32, 0.0, 0.3)));
                    }
                }
            }
            let grey = |a: f32| Color32::from_gray((255.0 * dim) as u8).gamma_multiply(a);
            let cell = sixteenth(sym as usize);
            if s.fast > 0.35 {
                // (Running: drawn out, with itself before it and after it.)
                let long = vec2(big, big * (1.0 + 0.30 * s.fast));
                for (dy, a) in [(-0.34f32, 0.26f32), (0.34, 0.26), (0.0, 0.80)] {
                    quad(&mut all, cell, s.at + vec2(0.0, dy * side * s.fast), long, 0.0, grey(a));
                }
                return;
            }
            quad(&mut under, uv(bit::SOFT), s.at + vec2(side * 0.02, side * 0.36), vec2(side * 0.92, side * 0.34), 0.0, ink(Color32::BLACK, 0.55 * dim));
            quad(&mut all, cell, s.at, Vec2::splat(big), turn, grey(1.0));
            if bright > 0.0 {
                quad(&mut whites, cell, s.at, Vec2::splat(big), turn, light(glow[0], bright.min(FLASH)));
            }
        });
        for m in [under, all, whites] {
            if !m.is_empty() {
                p.add(Shape::mesh(m));
            }
        }
    }

    /// The daisies that stay, each on its cushion of grass; and those of the round before, as they go.
    fn grove(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(turf)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("grass", How::AsItIs)) else { return };
        let (side, clock, t, (dusk, them)) = (lay.side(), k.clock, now as f32, self.reels.dusk(k.clock));
        let (mut grass, mut under, mut all) = (Mesh::with_texture(turf.id()), Mesh::with_texture(fx.id()), Mesh::with_texture(syms.id()));
        let gone = self.went.map(|(g, since)| (g, over((clock - since) as f32, 0.0, 0.26))).filter(|g| g.1 < 1.0);
        for i in 0..CELLS {
            let at = lay.at(i);
            if let Some((g, u)) = &gone
                && g[i] != NONE
                && self.stay[i] == NONE
            {
                quad(&mut grass, grass_uv(i), at, lay.cell * 1.10 * (1.0 - 0.7 * u), 0.0, ink(Color32::WHITE, 1.0 - u));
                quad(&mut all, sixteenth(g[i] as usize), at, Vec2::splat(side * OWN * (1.0 - u)), 0.4 * u, ink(Color32::WHITE, 1.0 - u));
            }
            if self.stay[i] == NONE || self.covered(i / ROWS) {
                continue;
            }
            // First the grass, out of the middle of its place; then a sprout, and out of that the flower.
            let u = (clock - self.grew[i]) as f32;
            let c = &self.reels.cells[i];
            let won = c.lit.map(|since| (clock - since) as f32);
            let dim = if won.is_none() && them >> i & 1 == 0 { 1.0 - 0.50 * dusk } else { 1.0 };
            let grey = Color32::from_gray((255.0 * dim) as u8);
            quad(&mut grass, grass_uv(i), at, lay.cell * 1.10 * back(over(u, 0.0, 0.24)).max(0.02), 0.0, grey);
            let sway = 0.045 * (t * 1.4 + i as f32 * 1.7).sin();
            let open = back(over(u, 0.13, 0.42));
            if open <= 0.01 {
                quad(&mut all, sixteenth(SPROUT), at, Vec2::splat(side * 0.62 * over(u, 0.02, 0.14)), sway, grey);
                continue;
            }
            let (mut big, mut turn) = (side * OWN * open, sway);
            if let Some(w) = won {
                big *= 1.0 + 0.09 * back(over(w, 0.0, 0.24)) + 0.030 * (w * 9.0).sin() * over(w, 0.24, 0.4);
                turn += 0.07 * (w * 9.0).sin() * over(w, 0.0, 0.3);
                quad(&mut under, uv(bit::SOFT), at, lay.cell * vec2(1.35, 1.30), 0.0, light(SUNNY, 0.52 * over(w, 0.0, 0.2)));
            }
            quad(&mut under, uv(bit::SOFT), at + vec2(side * 0.03, side * 0.07), Vec2::splat(big * 1.02), 0.0, ink(Color32::from_rgb(10, 34, 8), 0.60 * open.min(1.0)));
            quad(&mut all, sixteenth(self.stay[i] as usize), at, Vec2::splat(big), turn, grey);
        }
        for m in [grass, under, all] {
            if !m.is_empty() {
                p.add(Shape::mesh(m));
            }
        }
    }

    /// One of the old stones, wherever it is just now. (`falls`: how far over its place it is as its reel comes down.)
    #[allow(clippy::too_many_arguments)]
    fn stone(&self, k: &Kit, p: &Painter, lay: &Lay, r: &Rock, falls: f32, now: f64) {
        let (Some(fx), Some(stones)) = (k.art.here("fx", How::AsItIs), k.art.here("stones", How::AsItIs)) else { return };
        let (clock, t) = (k.clock, now as f32);
        let (foot, tall, lean, squash, u) = r.at(lay, clock);
        let foot = foot + vec2(0.0, falls);
        let (kind, wide) = ((r.kind.max(GREY) - GREY).min(2) as usize, tall * SHAPE);
        // (It breathes, slowly.)
        let tall = tall * (1.0 + 0.005 * (t * 1.5 + r.own as f32).sin());
        let size = vec2(wide * (1.0 + 0.55 * squash), tall * (1.0 - squash));
        let mid = foot + vec2(lean.sin(), -lean.cos()) * size.y / 2.0;
        // Home, it goes over into one of the wall's own; and one that's far off isn't there any more.
        let (a, small) = match r.on {
            Spot::Wall(i) if r.hop.is_some() => (1.0 - over(u, 0.62, 0.86), Some((i, over(u, 0.55, 0.80)))),
            Spot::Away if r.hop.is_some() => (1.0 - over(u, 0.70, 1.0), None),
            _ => (1.0, None),
        };
        let (from, flip) = (matches!(r.hop, Some((Spot::Wall(_) | Spot::Away, ..))), r.own % 2 == 0);
        let a = if from { a * over(u, 0.0, 0.22) } else { a };
        // Its shadow stays on the ground.
        let ground = foot.y + lay.reels.height() * if r.hop.is_some() { 0.48 * u * (1.0 - u) } else { 0.0 };
        pic(p, fx.id(), uv(bit::SOFT), pos2(foot.x, ground - wide * 0.02), vec2(wide * 1.25, wide * 0.30), 0.0, ink(Color32::BLACK, 0.72 * a * (1.0 - 1.6 * u * (1.0 - u) * f32::from(r.hop.is_some()))));
        let awake = over((clock - r.wakes) as f32, 0.0, 0.24);
        let fresh = 1.0 - over((clock - r.wakes) as f32, 0.2, 1.1);
        pic(p, fx.id(), uv(bit::SOFT), mid, vec2(wide * 2.1, tall * 1.22), 0.0, light(AURAS[kind], (0.16 + 0.03 * (t * 2.0).sin() + 0.24 * awake * fresh) * a));
        let c = ink(Color32::WHITE, a);
        let shown = |face: usize, c: Color32| pic(p, stones.id(), stone_uv(r.kind, face, flip), mid, size, lean, c);
        // Asleep, awake, laughing: one face goes over into the next. And now and then it blinks.
        let blink = (now * 0.29 + hash(r.own, 3) as f64).fract() as f32;
        let laughs = over((clock - r.laughs.0) as f32, 0.0, 0.10) * (1.0 - over((clock - r.laughs.1) as f32, 0.0, 0.18));
        if awake < 1.0 {
            shown(0, c);
        }
        if awake > 0.0 {
            shown(if blink < 0.028 && laughs <= 0.0 { 0 } else { 1 }, ink(c, awake));
        }
        if laughs > 0.0 && awake >= 1.0 {
            shown(2, ink(c, laughs));
        }
        // What glints on a golden one.
        if r.kind == GOLDEN {
            for j in 0..7u64 {
                let u = (now * 0.55 + hash(j, 31 + r.own) as f64).fract() as f32;
                let n = (now * 0.55 + hash(j, 31 + r.own) as f64).floor() as u64;
                let at = mid + vec2((hash(n, 32 + j) - 0.5) * size.x * 0.72, (hash(n, 52 + j) - 0.5) * size.y * 0.90);
                pic(p, fx.id(), uv(bit::GLINT), at, Vec2::splat(wide * 0.42 * (u * std::f32::consts::PI).sin()), u, light(GOLD, 0.9 * a));
            }
        }
        if let (Some((i, b)), Some(wall)) = (small, k.art.here("wall", How::AsItIs))
            && b > 0.0
        {
            let own = block(lay, i).size();
            let big = 1.0 + 0.9 * (1.0 - over(u, 0.55, 1.0));
            pic(p, wall.id(), block_uv(i), foot - vec2(0.0, own.y * big / 2.0), own * big, 0.0, ink(Color32::WHITE, b));
        }
    }

    /// The wall's stones, asleep in their places; and those that sink away as it's emptied.
    fn old_wall(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64, house: &dyn House) {
        let (Some(fx), Some(wall)) = (k.art.here("fx", How::AsItIs), k.art.here("wall", How::AsItIs)) else { return };
        let (clock, t) = (k.clock, now as f32);
        let p = &p.with_clip_rect(part(lay, OLD).expand(3.0 * lay.k).intersect(p.clip_rect()));
        // (All of them stir as spring comes.)
        let stirs = if self.asked.is_some() { 0.035 * (t * 21.0).sin() } else { 0.0 };
        // (Where the others will lie: they can be made out in the dark.)
        for i in self.wall.min(HOMES)..HOMES {
            let r = block(lay, i);
            pic(p, wall.id(), block_uv(i), r.center(), r.size() * 0.94, 0.0, ink(LOOMS, 0.34 + 0.05 * (t * 0.9 + i as f32 * 1.3).sin()));
        }
        for i in 0..self.wall.min(HOMES) {
            let r = block(lay, i);
            let u = (clock - self.set[i]) as f32;
            let sits = if u < 0.9 { 0.16 * (-7.0 * u).exp() * (19.0 * u).cos() } else { 0.0 };
            let breath = 0.012 * (t * 1.25 + i as f32 * 1.7).sin();
            let size = r.size() * vec2(1.0 + 0.6 * sits, 1.0 - sits + breath);
            let foot = r.center_bottom();
            pic(p, fx.id(), uv(bit::SOFT), foot - vec2(0.0, r.height() * 0.06), r.size() * vec2(1.10, 0.34), 0.0, ink(Color32::BLACK, 0.65));
            pic(p, wall.id(), block_uv(i), foot - vec2(0.0, size.y / 2.0), size, stirs * if i % 2 == 0 { 1.0 } else { -1.0 }, Color32::WHITE);
            if u < 0.7 {
                pic(p, fx.id(), uv(bit::SOFT), r.center(), r.size() * 1.5, 0.0, light(GOLD, 0.65 * (1.0 - over(u, 0.0, 0.7))));
            }
            // It's fast asleep, now one, now another.
            let z = now * 0.16 + hash(i as u64, 91) as f64;
            let (n, z) = (z.floor() as u64, z.fract() as f32);
            if z < 0.42 && hash(n, 92 + i as u64) < 0.34 && self.asked.is_none() {
                let z = z / 0.42;
                let at = r.right_top() + vec2(-r.width() * (0.26 - 0.13 * (z * 7.0).sin()), r.height() * (0.34 - 0.62 * z));
                p.text(at, Align2::CENTER_CENTER, "z", house.font((r.height() * (0.22 + 0.16 * z)).max(8.0), true), ink(SNOW, 0.85 * (z * 5.0).min(1.0) * (1.0 - over(z, 0.6, 1.0))));
            }
        }
        if let Some((from, to, since)) = self.sinks {
            for i in from..to.min(HOMES) {
                let u = over((clock - since) as f32 - 0.05 * (to - i) as f32, 0.0, 0.42);
                let r = block(lay, i);
                pic(p, wall.id(), block_uv(i), r.center() + vec2(0.0, r.height() * 1.1 * u * u), r.size() * (1.0 - 0.25 * u), 0.3 * u, ink(Color32::WHITE, 1.0 - u));
            }
        }
        // The place that's next, once there's hardly one missing.
        if self.wall < HOMES && self.wall + 3 >= HOMES && self.spring.is_none() {
            let r = block(lay, self.wall);
            let a = 0.5 + 0.5 * (t * 3.2).sin();
            p.rect_stroke(r.shrink(6.0 * lay.k), CornerRadius::same((18.0 * lay.k).clamp(2.0, 60.0) as u8), Stroke::new((3.0 * lay.k).max(1.0), light(GOLD, 0.35 + 0.5 * a)), StrokeKind::Inside);
            pic(p, fx.id(), uv(bit::SOFT), r.center(), r.size() * 1.3, 0.0, light(GOLD, 0.10 + 0.16 * a));
        }
    }

    /// How many are missing, burnt into the plank under them.
    fn plank(&self, k: &Kit, p: &Painter, lay: &Lay) {
        let (Some(fx), Some(sign), Some(burnt)) = (k.art.here("fx", How::AsItIs), k.art.here("sign", How::AsItIs), k.art.here("letters", How::AsItIs)) else { return };
        let r = lay.meter;
        let jump = 1.0 - out(over((k.clock - self.set.iter().copied().fold(-10.0, f64::max)) as f32, 0.0, 0.4));
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.09), r.size() * vec2(1.12, 1.25), 0.0, ink(Color32::BLACK, 0.55));
        pic(p, sign.id(), WHOLE, r.center(), r.size() * (1.0 + 0.05 * jump), 0.02 * jump, Color32::WHITE);
        let (says, stone) = self.plank_says();
        for (i, (words, (y, high, room))) in says.iter().zip(PLANK).enumerate() {
            let at = r.center() + vec2(0.0, y * r.height());
            let own = if stone && i == 1 { MISSING * lay.k } else { Vec2::ZERO };
            let gap = own.x * 0.10;
            let high = self.burnt.fits(words, high * lay.k, room * r.width() - own.x - gap) * (1.0 + 0.16 * jump);
            self.burnt.draw(p, &burnt, words, at - vec2((own.x + gap) / 2.0, 0.0), high, 0.0, Color32::WHITE);
            // (What it counts stands behind the number: one of them, asleep.)
            if own.x > 0.0 && let Some(wall) = k.art.here("wall", How::AsItIs) {
                let at = at + vec2((self.burnt.wide(words, high) + gap) / 2.0, 0.0);
                pic(p, fx.id(), uv(bit::SOFT), at + vec2(0.0, own.y * 0.30), own * vec2(1.05, 0.62), 0.0, ink(BARK, 0.75));
                pic(p, wall.id(), block_uv(5), at, own * (1.0 + 0.10 * jump), 0.0, Color32::WHITE);
            }
        }
    }

    /// What's burnt into the plank, and whether a stone stands behind it: how many are missing till it's spring.
    fn plank_says(&self) -> ([String; 2], bool) {
        let left = HOMES - self.wall.min(HOMES);
        match self.spring {
            Some(s) if s.rich => (["FULL".into(), "BLOOM!".into()], false),
            _ if self.spring.is_some() || left == 0 => (["IT'S".into(), "SPRING!".into()], false),
            _ => (["SPRING".into(), format!("IN {left}")], true),
        }
    }

    /// What's cut into the round stone over the reels: the steps that are left till they're home, or the spins of spring; or nothing (a daisy lies on it then).
    fn dial_says(&self) -> Option<(String, &'static str)> {
        match self.spring {
            Some(s) if s.last => Some(("LAST".into(), "SPIN")),
            Some(s) => Some((s.left.to_string(), if s.left == 1 { "SPIN" } else { "SPINS" })),
            None => match self.to_go() {
                0 => None,
                n => Some((n.to_string(), if n == 1 { "STEP" } else { "STEPS" })),
            },
        }
    }

    fn dial(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(chisel)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("chisel", How::AsItIs)) else { return };
        let (at, r, t) = (on(lay, DIAL.0.x, DIAL.0.y), DIAL.1 * lay.k, now as f32);
        let since = self.counted.max(if self.spring.is_some() { -10.0 } else { self.stamped });
        let jump = 1.0 - out(over((k.clock - since) as f32, 0.0, 0.42));
        let Some((number, words)) = self.dial_says() else {
            pic(p, fx.id(), uv(bit::SOFT), at + vec2(r * 0.03, r * 0.08), Vec2::splat(r * 1.75), 0.0, ink(BARK, 0.62));
            pic(p, syms.id(), sixteenth(DAISY as usize), at, Vec2::splat(r * 1.62), 0.06 * (t * 0.8).sin(), Color32::WHITE);
            return;
        };
        let last = self.spring.is_some_and(|s| s.last);
        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(r * (2.3 + 0.5 * jump)), 0.0, light(if last { GOLD } else { SUNNY }, 0.20 + 0.10 * (t * 2.4).sin() + 0.55 * jump));
        for (words, (y, high, room)) in [number.as_str(), words].into_iter().zip(CUT) {
            let high = self.cut.fits(words, high * lay.k, room * r * 2.0);
            self.cut.draw(p, &chisel, words, at + vec2(0.0, y * r), high * (1.0 + 0.30 * jump), 0.0, Color32::WHITE);
        }
    }

    /// The golem, beside the garden he looks after.
    fn himself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (d, t) = (smooth(self.deep, 0.0, 1.0), now as f32);
        let foot = pos2(r.left() + r.width() * 0.50, r.bottom() - r.height() * 0.014);
        pic(p, fx.id(), uv(bit::SOFT), r.center(), r.size() * vec2(1.30, 1.10), 0.0, light(mix(SNOW, SUNNY, d), 0.15 + 0.02 * (t * 1.3).sin()));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.98, r.width() * 0.17), 0.0, ink(Color32::BLACK, 0.74));
        if !k.actor.draws(p, r, now, Color32::WHITE) {
            // (No film here: he stands still, but for his breath.)
            if let Some(s) = k.art.here("him", How::AsItIs) {
                let tall = r.height() * (1.0 + 0.005 * (t * 1.6).sin());
                let own = Rect::from_min_size(pos2(if self.spring.is_some() { 0.5 } else { 0.0 }, 0.0), vec2(0.5, 1.0));
                pic(p, s.id(), own, pos2(r.center().x, r.bottom() - tall / 2.0), vec2(r.width(), tall), 0.0, Color32::WHITE);
            }
        }
        // The coals in him glow up as his foot comes down.
        let u = (k.clock - self.stamped) as f32;
        if (0.0..0.5).contains(&u) {
            pic(p, fx.id(), uv(bit::SOFT), pos2(r.left() + r.width() * 0.5, r.top() + r.height() * 0.46), r.size() * vec2(0.62, 0.55), 0.0, light(EMBER, 0.34 * (1.0 - over(u, 0.0, 0.5))));
        }
    }

    /// Its name: where there's more room for it, over him or over the frame.
    fn logo(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(him), Some(l)) = (lay.him, k.art.here("logo", How::AsItIs)) else { return };
        let (edge, top) = (lay.area.right() - 10.0, lay.area.top() + 6.0);
        let head = him.top() + him.height() * (PLACE.top / PLACE.him.y + 0.01);
        let rooms = [Rect::from_min_max(pos2(lay.frame.right() + 6.0 * lay.k, top), pos2(edge, head)), Rect::from_min_max(pos2(on(lay, DIAL.0.x + DIAL.1 + 20.0, 0.0).x, top), pos2(edge, lay.frame.top() + 84.0 * lay.k))];
        let Some((room, size)) = rooms.into_iter().filter(|r| r.is_positive()).map(|r| (r, fits(vec2(1300.0, 651.0), r.size()))).max_by(|a, b| a.1.x.total_cmp(&b.1.x)) else { return };
        if size.x > 90.0 {
            crate::put::note("name", Rect::from_center_size(pos2(room.right() - size.x / 2.0, room.top() + size.y / 2.0), size), "");
            pic(p, l.id(), WHOLE, pos2(room.right() - size.x / 2.0, room.top() + size.y / 2.0 + 2.0 * (now as f32 * 0.9).sin()), size, 0.0, ink(Color32::WHITE, 1.0 - k.dark));
        }
    }

    /// What flies about: petals, and the water out of his can.
    fn flies(&self, k: &Kit, p: &Painter, now: f64) {
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (mut petals, mut drops) = (Mesh::with_texture(syms.id()), Mesh::with_texture(fx.id()));
        for l in &self.leaves {
            let t = (now - l.born) as f32;
            if t < 0.0 || t > l.life {
                continue;
            }
            let slow = if l.wet { t } else { (1.0 - (-2.2 * t).exp()) / 2.2 };
            let at = l.at + l.vel * slow + vec2(0.0, l.fall * t * t / 2.0);
            if l.wet {
                let v = l.vel + vec2(0.0, l.fall * t);
                quad(&mut drops, uv(bit::DOT), at, vec2(l.big * 1.8, l.big), v.angle(), ink(WATER, 0.85));
                quad(&mut drops, uv(bit::SPARK), at, Vec2::splat(l.big * 1.6), 0.0, light(Color32::WHITE, 0.6));
            } else {
                let a = 1.0 - over(t, l.life * 0.6, l.life);
                quad(&mut petals, sixteenth(PETAL), at, vec2(l.big * (0.45 + 0.55 * (t * 7.0 + l.turn).cos().abs()), l.big), l.turn + l.spin * t, ink(Color32::WHITE, a));
            }
        }
        for m in [drops, petals] {
            if !m.is_empty() {
                p.add(Shape::mesh(m));
            }
        }
    }

    /// The garden in its wall, all of it but whoever stands beside it.
    fn machine(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64, house: &dyn House) {
        self.ground(k, p, lay, now);
        self.old_wall(k, p, lay, now, house);
        let own = &p.with_clip_rect(lay.reels.expand(4.0 * lay.k).intersect(p.clip_rect()));
        self.symbols(k, own, lay, now);
        self.grove(k, own, lay, now);
        for r in self.rocks.iter().filter(|r| r.hop.is_none()) {
            let falls = match (r.comes, r.on) {
                (true, Spot::Bed(c)) => match self.reels.off(c, k.clock) {
                    Some(rows) => rows * lay.cell.y,
                    None => continue,
                },
                _ => 0.0,
            };
            self.stone(k, own, lay, r, falls, now);
        }
        if let Some(fx) = k.art.here("fx", How::AsItIs) {
            k.fx.draw(own, fx.id(), Layer::Board, now);
            // (It lies a little under its frame: the shadow of that.)
            let r = lay.reels.expand(4.0 * lay.k);
            pic4(p, fx.id(), uv(bit::DOT).shrink2(uv(bit::DOT).size() * vec2(0.48, 0.48)), Rect::from_min_size(r.min, vec2(r.width(), r.height() * 0.05)), {
                let (a, b) = (ink(Color32::BLACK, 0.60), Color32::TRANSPARENT);
                [a, a, b, b]
            });
        }
        if let Some(f) = k.art.here("frame", How::AsItIs) {
            pic(p, f.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, mix(Color32::from_rgb(226, 232, 246), Color32::WHITE, smooth(self.deep, 0.0, 1.0)));
        }
        self.dial(k, p, lay, now);
        self.plank(k, p, lay);
        // (Whoever's in the air is over all that.)
        for r in self.rocks.iter().filter(|r| r.hop.is_some()) {
            self.stone(k, p, lay, r, 0.0, now);
        }
        self.flies(k, p, now);
        if let (Some(plank), Some(burnt)) = (k.art.here("plank", How::AsItIs), k.art.here("letters", How::AsItIs)) {
            for s in &self.tags {
                let t = (k.clock - s.since) as f32;
                let a = 1.0 - over(t, 0.55, SAID as f32);
                let big = back(over(t, 0.0, 0.22)).max(0.05);
                let at = s.at - vec2(0.0, lay.side() * rises(t));
                let r = Rect::from_center_size(at, vec2(self.burnt.wide(&s.text, s.high) + s.high * 1.5, s.high * 1.75) * big);
                if t > 0.16 && a > 0.3 {
                    crate::put::note("tag", r, &s.text);
                }
                oak(p, &plank, r, 0.0, a);
                self.burnt.draw(p, &burnt, &s.text, at, s.high * big, 0.0, ink(Color32::WHITE, a));
            }
        }
    }
}

/// What's burnt into the plank, one line under the other: how far from its middle (in heights of it), how high, and how much of its width there is for it.
const PLANK: [(f32, f32, f32); 2] = [(-0.212, 50.0, 0.80), (0.222, 50.0, 0.80)];
/// And how big the stone is that stands behind the number.
const MISSING: Vec2 = Vec2 { x: 84.0, y: 63.0 };
/// And what's cut into the round stone: from its middle (in halves of it), how high, and how much of it there is across there.
const CUT: [(f32, f32, f32); 2] = [(-0.17, 126.0, 0.66), (0.52, 46.0, 0.56)];

/// The places a win's on.
fn places<'a>(reels: &'a Reels, w: &'a Win) -> impl Iterator<Item = usize> + 'a {
    (w.from as usize * ROWS..(w.to as usize + 1) * ROWS).filter(move |i| {
        let sym = reels.cells[*i].sym;
        sym == w.kind || sym == DAISY || sym == DOUBLE || sym == STONE
    })
}

impl Garden {
    /// How long the reels turn till they've come to that: each of them stands a little after the one before it, and where a stone's new they wait till it's come down, and has woken.
    fn turns(&self, stones: &Stones) -> f32 {
        let there = |c: usize| self.rocks.iter().any(|r| r.on == Spot::Bed(c));
        let (walked, spring) = (self.walked > 0, self.spring.is_some());
        let first = if walked { 0.16 } else if spring { 0.34 } else { 0.42 };
        let apart = if walked || spring { APART.1 } else { APART.0 };
        let turn = (1..REELS).filter(|c| !there(*c)).count();
        let new = (0..REELS).filter(|c| stones[*c] != 0 && !there(*c)).count();
        // (And a hair more: they stand by whole symbols.)
        let woken = if new == 0 { 0.0 } else if walked { 0.50 } else { 0.95 };
        (first + turn as f64 * apart + new as f64 * COMES + woken + 0.14) as f32
    }
}

impl Scene for Garden {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/garden/numbers.json"),
        titles: include_str!("../assets/garden/titles.json"),
        plate: None,
        letters: Some(("gilt", include_str!("../assets/garden/gilt.json"))),
        signs: include_str!("../assets/garden/signs.json"),
        signed: &SIGNS,
        gold: GOLD,
        night: NIGHT,
        lights: [GOLD, Color32::from_rgb(214, 226, 240), LEAF, EMBER, SUNNY],
        sign: 1,
        asks: "Who comes out to play? Each way is worth the same.",
        home: "The garden gave",
    };
    const CAST: Cast = Cast {
        film: "him",
        pieces: include_str!("../assets/garden/him.json"),
        moods: &[Mood { stands: "stands1", into: &[None, Some("1to2")], sways: 0.0 }, Mood { stands: "stands2", into: &[Some("2to1"), None], sways: 0.0 }],
        acts: &[Act(&["cheers1", "cheers2"]), Act(&["stamps1", "stamps2"]), Act(&["waters1", "waters2"])],
        joy: Some(CHEERS),
    };

    fn new() -> Garden {
        Garden {
            reels: Reels::new(REELS, ROWS, strip, |i| (SHOW[i], 0)),
            stay: [NONE; CELLS],
            grew: [-10.0; CELLS],
            comes_up: [-10.0; CELLS],
            went: None,
            rocks: Vec::new(),
            born: 0,
            wall: 0,
            set: [-10.0; HOMES],
            sinks: None,
            empties: false,
            kept: (0, 0),
            waits: None,
            walked: 0,
            blooms: 0,
            doubled: false,
            stamped: -10.0,
            rained: -10.0,
            ripple: -10.0,
            spring: None,
            asked: None,
            counted: -10.0,
            deep: 0.0,
            leaves: Vec::new(),
            ledge: Rect::NOTHING,
            sums: Vec::new(),
            tags: Vec::new(),
            due: VecDeque::new(),
            light_at: None,
            burnt: Letters::read(include_str!("../assets/garden/letters.json")),
            cut: Letters::read(include_str!("../assets/garden/chisel.json")),
        }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Garden(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        let lay = Lay::of(area, &PLACE);
        // (It stands on its ledge, all of it: there's no plate round it that goes as far as that.)
        let (ledge, round) = (part(&lay, LEDGE), 64.0 * lay.k);
        Lay { along: [ledge.left() - round, ledge.right() + round], ..lay }
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 1.02 * dots * 4.0) as u32).clamp(256, 2048);
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.04 * dots) as u32;
        let words = |high: f32| ((2048.0 * high * dots / 112.0) as u32).clamp(512, 2048);
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "stones", How::AsItIs, ((lay.reels.height() * TALL * SHAPE * 3.0 * dots) as u32).clamp(240, 1152)),
            a.pic(ctx, "wall", How::AsItIs, ((BLOCK.x * lay.k * 4.0 * dots) as u32).clamp(160, 1440)),
            a.pic(ctx, "plank", How::AsItIs, ((lay.meter.width() * 1.6 * dots) as u32).clamp(200, 640)),
            a.pic(ctx, "sign", How::AsItIs, ((lay.meter.width() * 1.1 * dots) as u32).clamp(160, 640)),
            a.pic(ctx, "grass", How::AsItIs, ((lay.cell.x * 1.10 * 2.0 * dots) as u32).clamp(128, 768)),
            a.pic(ctx, "bed", How::AsItIs, ((lay.reels.width() * dots) as u32).min(1600)),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "letters", How::AsItIs, words(64.0 * lay.k)),
            a.pic(ctx, "chisel", How::AsItIs, words(158.0 * lay.k)),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.5 * dots) as u32).min(1300)),
            a.pic(ctx, "back", How::AsItIs, sky),
        ];
        // (Spring's there by the time it's seen: from when one more stone would bring it.)
        if self.asked.is_some() || self.spring.is_some() || self.deep > 0.0 || self.wall + 1 >= HOMES {
            a.pic(ctx, "spring", How::AsItIs, sky);
        }
        if k.actor.filmless() {
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.6 * 2.0 * dots) as u32).min(1720));
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        self.light_at = None;
        if self.spring.take().is_some() {
            house.music(Some("winter"));
            k.actor.feels(0);
        }
        self.due.clear();
        for s in self.sums.drain(..) {
            k.unsay(&s);
        }
        self.tags.clear();
        (self.asked, self.waits, self.walked, self.blooms, self.doubled) = (None, None, 0, 0, false);
        self.wilts(k.clock);
        self.comes_up = [-10.0; CELLS];
        // (Whoever's still about is off, and out of the way.)
        for r in &mut self.rocks {
            if r.on != Spot::Away {
                (r.hop, r.on, r.comes) = (Some((r.on, k.clock, HOME)), Spot::Away, false);
            }
        }
        self.remembers(k);
        if spun {
            self.reels.spins(k.clock, 0);
            house.sound(Sound { name: "spin", loud: 0.80, pan: 0.0, cents: 0 });
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        self.reels.back(k.clock);
    }

    fn homes(&mut self, k: &mut Kit, _house: &mut dyn House) {
        // (And spring's over by itself, as soon as it's all still: `steps`.)
        self.light_at = Some(k.clock + SEEN);
        // My wall's as it's kept by then, behind the last card. (The one that spring came out of itself is empty: that's seen as it's winter again.)
        if !self.empties && self.due.is_empty() {
            self.remembers(k);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        self.settles(k, now, lay, house);
        let side = lay.side();
        match beat {
            Beat::Rain { at } => {
                self.rained = since;
                house.sound(Sound { name: "rain", loud: 0.85, pan: 0.0, cents: 0 });
                self.blooms = 0;
                for (j, i) in each(*at).enumerate() {
                    self.later(since + 0.22 + j as f64 * 0.16, Due::Blooms(i, DAISY));
                }
                0.34 + at.count_ones() as f32 * 0.16
            }
            Beat::Reels { grid, stones } => {
                let there: Vec<usize> = (0..REELS).filter(|c| self.rocks.iter().any(|r| r.on == Spot::Bed(*c))).collect();
                let held = there.iter().fold(0u32, |m, c| m | 1 << c);
                let mut quick = if self.walked > 0 { 0.16 } else if self.spring.is_some() { 0.34 } else { 0.42 };
                if !self.reels.running() {
                    // (A stone that's woken comes without a spin of mine.)
                    self.reels.spins(since, held);
                    house.sound(Sound { name: "spin", loud: 0.66, pan: 0.0, cents: 0 });
                    quick = 0.80;
                }
                let walks = self.walked > 0 || self.spring.is_some();
                let new: Vec<usize> = (0..REELS).filter(|c| stones[*c] != 0 && held & 1 << c == 0).collect();
                let (mut at, mut off) = ([0.0; REELS], 0.0);
                for c in 0..REELS {
                    if held & 1 << c == 0 && c > 0 {
                        off += if walks { APART.1 } else { APART.0 };
                    }
                    off += if new.contains(&c) { COMES } else { 0.0 };
                    at[c] = off;
                }
                let long = self.reels.stops(grid, None, since, |c| quick + at[c]);
                for c in &new {
                    let r = self.rock(stones[*c], Spot::Bed(*c), f64::INFINITY);
                    self.rocks.push(Rock { comes: true, ..r });
                }
                self.waits = new.first().copied();
                // (It has to come down, and to wake.)
                let more = if new.is_empty() { 0.0 } else if self.walked == 0 { 0.95 } else { 0.50 };
                if !new.is_empty() {
                    house.sound(Sound { name: "rumble", loud: 0.95, pan: 0.0, cents: 0 });
                }
                long + more
            }
            Beat::Waters { .. } => {
                house.sound(Sound { name: "lifts", loud: 0.6, pan: 0.45, cents: 0 });
                f32::INFINITY
            }
            Beat::Wins { wins, paid } => {
                let won = paid.saturating_sub(k.paid + k.won);
                // (What's been called out in spring makes room for the sums.)
                if self.spring.is_some() {
                    k.hush();
                }
                let mut reels = 0;
                for w in wins {
                    reels = reels.max((w.to - w.from) as usize + 1);
                    let all: Vec<usize> = places(&self.reels, w).collect();
                    for i in all {
                        self.reels.cells[i].lit = Some(since + (i / ROWS) as f64 * 0.045);
                    }
                    for r in self.rocks.iter_mut().filter(|r| matches!(r.on, Spot::Bed(c) if (w.from as usize..=w.to as usize).contains(&c))) {
                        r.laughs = (since + 0.05, since + 0.95);
                    }
                }
                k.won += won;
                k.chain += 1;
                self.tells(k, wins, lay);
                k.counts(k.paid + k.won, 0.35);
                for j in 0..reels {
                    self.later(since + j as f64 * 0.055, Due::Plays("win", 0.50, j as f32 / 4.0 * 0.6 - 0.3, climb(j + self.walked.min(5))));
                }
                let worth = won as f32 / 100.0;
                if wins.iter().any(|w| w.kind == DAISY) {
                    house.sound(Sound { name: "flower", loud: 1.0, pan: 0.0, cents: climb(k.chain.min(6)) / 2 });
                    k.fx.flash(now, SUNNY, 0.22, 0.4);
                    for i in 0..CELLS {
                        self.petals(k, now, lay.at(i), side, 3);
                    }
                }
                if worth >= 5.0 || reels == REELS {
                    k.fx.flash(now, GOLD, 0.12, 0.25);
                    k.fx.shake(now, 2.5 + worth.sqrt().min(6.0) * 0.5, 0.26);
                    house.sound(Sound { name: "slam", loud: 0.7, pan: 0.0, cents: 0 });
                }
                if walks_on(next) {
                    return WINS;
                }
                if worth >= 8.0 {
                    k.glad(CHEERS, 0.45, now);
                }
                WINS + 0.10
            }
            Beat::Stamps { stones, .. } => {
                banked(k);
                // His foot's on its way up, and everything grows anew: but where a stone's about to stand.
                for c in &mut self.reels.cells {
                    c.lit = None;
                }
                let held = (0..REELS).filter(|c| stones[*c] != 0).fold(0u32, |m, c| m | 1 << c);
                self.reels.spins(since, held);
                house.sound(Sound { name: "grows", loud: 0.60, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::Over { paid } => {
                banked(k);
                let walked = self.walked > 0;
                if walked && *paid >= 5_00 && !matches!(next.front(), Some(Beat::Spring { .. })) {
                    k.glad(CHEERS, 0.50, now);
                    house.sound(Sound { name: "over", loud: 0.95, pan: 0.0, cents: 0 });
                    return 0.55;
                }
                if walked { 0.35 } else { 0.05 }
            }
            Beat::Spring { rich } => {
                banked(k);
                self.asked = Some(*rich);
                k.hush();
                k.say(SIGNS[1], lay.reels.center(), 1.2, GOLD);
                house.sound(Sound { name: "spring", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.flash(now, SUNNY, 0.30, 0.6);
                k.fx.shake(now, 6.0, 0.7);
                f32::INFINITY
            }
            Beat::Begins { rich, stones, spins, .. } => {
                k.cards_down();
                self.spring = Some(Spring { rich: *rich, left: *spins, last: false });
                (self.counted, self.walked, self.blooms) = (since, 0, 0);
                // (Every one's a double one, of what's bought dearest: that's said at once.)
                self.doubled = *rich;
                let natural = self.asked.take() == Some(false) && self.wall >= HOMES;
                self.wilts(since);
                for c in &mut self.reels.cells {
                    c.lit = None;
                }
                k.actor.feels(1);
                house.music(Some("spring"));
                k.fx.flash(now, SUNNY, 0.40, 0.8);
                // They hop out of the wall, the topmost first. (Where spring was bought they come from further off, and my wall's as it was.)
                let mut n = 0;
                for c in (0..REELS).filter(|c| stones[*c] != 0) {
                    let from = if natural { self.wall = self.wall.saturating_sub(1); Spot::Wall(self.wall) } else { Spot::Away };
                    let mut r = self.rock(stones[c], Spot::Bed(c), since);
                    let at = since + 0.45 + n as f64 * 0.22;
                    (r.hop, r.laughs) = (Some((from, at, HOME)), (at, at + 1.6));
                    self.rocks.push(r);
                    self.later(at, Due::Plays("hop", 0.9, -0.4, n * 200));
                    n += 1;
                }
                self.empties = natural;
                if *rich {
                    k.hush();
                    k.say(SIGNS[3], lay.reels.center(), 1.0, GOLD);
                }
                0.45 + HOME + n as f32 * 0.22 + 0.45
            }
            Beat::Turn { left } => {
                banked(k);
                k.fresh();
                k.counts_from(k.paid);
                (self.tags, self.sums, self.blooms) = (Vec::new(), Vec::new(), 0);
                if let Some(s) = &mut self.spring {
                    (s.left, s.last) = (*left, *left == 0);
                }
                self.counted = since;
                if *left == 0 {
                    house.sound(Sound { name: "last", loud: 1.0, pan: 0.0, cents: 0 });
                    k.fx.flash(now, GOLD, 0.14, 0.35);
                }
                if matches!(next.front(), Some(Beat::Stamps { .. })) {
                    return 0.02;
                }
                let held = self.rocks.iter().fold(0u32, |m, r| if let Spot::Bed(c) = r.on { m | 1 << c } else { m });
                self.reels.spins(since, held);
                house.sound(Sound { name: "spin", loud: 0.66, pan: 0.0, cents: 0 });
                0.08
            }
            Beat::Suns { at, left } => {
                for (j, i) in each(*at).enumerate() {
                    let since = since + 0.05 + j as f64 * 0.16;
                    self.reels.cells[i].struck = Some(since);
                    k.flights.push(Flight { from: lay.at(i), to: on(lay, DIAL.0.x, DIAL.0.y), since, long: 0.52, arch: 0.9, what: Flies::Symbol(SUN as usize, 0.8) });
                    self.later(since, Due::Plays("sun", 0.95, (i / ROWS) as f32 / 4.0 * 0.8 - 0.4, climb(j)));
                }
                k.hush();
                k.say(SIGNS[4], lay.reels.center_top() + vec2(0.0, lay.cell.y * 0.52), 0.85, GOLD);
                self.later(since + 0.56, Due::Left(*left));
                0.70 + at.count_ones() as f32 * 0.14
            }
            Beat::Most => {
                banked(k);
                k.paid = k.paid.min(RULES.most);
                k.counts(k.paid, 0.1);
                0.4
            }
        }
    }

    fn does(&self, _k: &Kit, beat: &Beat) -> Option<Cue> {
        // (His foot's coming down as the step begins, and his can's over the beds as the watering does: what comes of it waits for that.)
        match beat {
            Beat::Stamps { .. } => Some(Cue { act: STAMPS, after: 0.20, waited: BLINK }),
            Beat::Waters { .. } => Some(Cue { act: WATERS, after: 0.25, waited: BLINK }),
            Beat::Spring { .. } => Some(Cue { act: CHEERS, after: 0.75, waited: MOMENT }),
            _ => None,
        }
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Rain { .. } => 0.5,
            Beat::Reels { stones, .. } => self.turns(stones),
            Beat::Waters { .. } => 1.2,
            Beat::Stamps { .. } => 0.75,
            Beat::Wins { .. } => WINS,
            Beat::Suns { .. } => 0.84,
            Beat::Spring { .. } => f32::INFINITY,
            Beat::Begins { .. } => 2.2,
            _ => 0.05,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        match &d.beat {
            // What comes of it comes as his foot does.
            Beat::Stamps { right, at, stay, home, wall, .. } => {
                if d.step == 0 && !k.waits(now) && t >= 0.12 {
                    d.step = 1;
                    d.long = t + self.treads(k, *right, *at, stay, *home, *wall, now, lay, house);
                }
                t >= d.long
            }
            Beat::Waters { at, grid } => {
                if d.step == 0 && !k.waits(now) && t >= 0.12 {
                    d.step = 1;
                    let clock = k.clock;
                    house.sound(Sound { name: "water", loud: 1.0, pan: 0.3, cents: 0 });
                    (self.ripple, self.blooms) = (clock + 0.22, 0);
                    if let Some(r) = lay.him.filter(|_| k.did(0.25, now)) {
                        let from = r.min + r.size() * POURS[k.actor.mood.min(1)];
                        let far = r.height() * 0.36;
                        for j in 0..34 {
                            let (x, s, w) = {
                                let d = k.fx.dice();
                                (d.range(-0.5, 1.0), d.range(0.6, 1.2), d.range(0.0, 0.05))
                            };
                            let born = now + 0.014 * j as f64 + w as f64;
                            self.leaves.push(Leaf { at: from, vel: vec2(x * r.width() * 0.12, r.height() * 0.10), fall: far * 6.0, born, life: 0.52, turn: 0.0, spin: 0.0, big: r.width() * 0.014 * s, wet: true });
                        }
                    }
                    // As the green gets there.
                    let mut last = 0.0f64;
                    for i in each(*at) {
                        let when = 0.22 + (REELS - 1 - i / ROWS) as f64 * 0.105 + 0.12;
                        last = last.max(when);
                        self.later(clock + when, Due::Blooms(i, grid[i]));
                    }
                    d.long = t + last as f32 + 0.42;
                }
                t >= d.long
            }
            Beat::Spring { .. } => {
                if d.step == 0 && k.called_out(t, 0.95, now) {
                    d.step = 1;
                    k.asks();
                }
                // (It's over once it's picked, and what comes of that has come.)
                k.answered() && more
            }
            _ => t >= d.long,
        }
    }

    fn steps(&mut self, k: &mut Kit, dt: f32, now: f64, lay: &Lay, house: &mut dyn House) {
        let (clock, side) = (k.clock, lay.side());
        if self.light_at.is_some_and(|at| at <= clock) {
            self.light_at = None;
            self.reels.cells.iter_mut().for_each(|c| c.lit = None);
        }
        while self.due.front().is_some_and(|d| d.0 <= clock) {
            let Some((_, what)) = self.due.pop_front() else { break };
            self.happens(k, what, now, lay, house);
        }
        // What spring came to has been seen: it's winter again, the stones are off, and the wall's as it's kept.
        if k.still && self.due.is_empty() && self.spring.take().is_some() {
            house.music(Some("winter"));
            k.actor.feels(0);
            // (One after another.)
            for (j, r) in self.rocks.iter_mut().enumerate() {
                (r.hop, r.on, r.laughs) = (Some((r.on, clock + 0.14 * j as f64, HOME)), Spot::Away, (clock, clock + 2.0));
            }
            self.wilts(clock);
            // And in the beds it's as it was before: here a snail, there a clover.
            for (i, sym) in SHOW.into_iter().enumerate() {
                let c = &mut self.reels.cells[i];
                (c.sym, c.lit, c.struck) = (sym, None, None);
                self.comes_up[i] = clock + 0.34 + 0.055 * (i / ROWS) as f64 + 0.05 * ((i * 7) % 4) as f64;
            }
        }
        let quiet = self.spring.is_none() && self.asked.is_none();
        if (k.kept, k.play) != self.kept && quiet && self.due.is_empty() && k.still {
            self.remembers(k);
        }
        let want = if self.spring.is_some() { 1.0 } else { 0.0 };
        self.deep += (want - self.deep) * (1.0 - (-2.4 * dt).exp());
        if (want - self.deep).abs() < 0.002 {
            self.deep = want;
        }
        self.tags.retain(|s| clock - s.since < SAID);
        self.leaves.retain(|l| now - l.born < l.life as f64);
        // Whoever's been in the air comes down.
        let mut thumps = Vec::new();
        for r in &mut self.rocks {
            if let Some((_, since, long)) = r.hop
                && clock >= since + long as f64
            {
                (r.hop, r.down) = (None, clock);
                if let Spot::Bed(c) = r.on {
                    thumps.push((c, r.kind));
                }
            }
        }
        self.rocks.retain(|r| r.hop.is_some() || matches!(r.on, Spot::Bed(_)));
        for (c, kind) in thumps {
            let (foot, _) = stand(lay, Spot::Bed(c));
            dust(k, now, foot, side * 1.05, 8, 0.45);
            k.fx.shake(now, 4.5, 0.24);
            house.sound(Sound { name: "thump", loud: 0.95, pan: c as f32 / 4.0 * 0.8 - 0.4, cents: if kind == MOSSY { -150 } else { 0 } });
        }
        // Those that have come to stand are heard, and what's on them.
        for c in self.reels.lands(clock) {
            let pan = c as f32 / 4.0 * 0.8 - 0.4;
            if let Some(j) = self.rocks.iter().position(|r| r.comes && r.on == Spot::Bed(c)) {
                (self.rocks[j].comes, self.rocks[j].down) = (false, clock);
                let (foot, tall) = stand(lay, Spot::Bed(c));
                dust(k, now, foot, side * 1.25, 14, 0.60);
                k.fx.add(Bit { at: foot - vec2(0.0, tall * 0.5), size: (side * 2.4, side * 3.6), born: now, life: 0.40, cell: bit::SOFT, c: EMBER, a: 0.8, layer: Layer::Under, ..Default::default() });
                k.fx.shake(now, 11.0, 0.42);
                house.sound(Sound { name: "stone", loud: 1.0, pan, cents: 0 });
                self.waits = None;
                self.later(clock + 0.36, Due::Wakes(c, self.walked == 0 && self.spring.is_none()));
                continue;
            }
            house.sound(Sound { name: "land", loud: 0.55, pan, cents: c as i32 * 100 });
            for r in 0..ROWS {
                let i = c * ROWS + r;
                if self.reels.cells[i].sym == SUN {
                    let at = lay.at(i);
                    house.sound(Sound { name: "sun", loud: 0.80, pan, cents: 0 });
                    k.fx.add(Bit { at, size: (side * 0.5, side * 2.2), born: now, life: 0.5, cell: bit::RING, c: GOLD, a: 0.95, layer: Layer::Board, ..Default::default() });
                    k.fx.sparks(now, at, 14, side * 4.0, side * 0.16, GOLD, 0.6, Layer::Board);
                    self.reels.cells[i].struck = Some(clock);
                }
            }
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, house: &mut dyn House) {
        self.ledge = part(lay, LEDGE);
        self.backdrop(k, p, lay, hall, now);
        self.machine(k, p, lay, now, house);
        // Rain: over all the beds, for as long as it takes a daisy to come up; or a shower that goes over them from where he's tipped his can.
        let (rains, pours) = ((k.clock - self.rained) as f32, (k.clock - self.ripple) as f32);
        if (0.0..1.0).contains(&rains) {
            shower(k, p, lay, now, (0.5, 1.1), 46, over(rains, 0.0, 0.10) * (1.0 - over(rains, 0.45, 1.0)));
        }
        if (0.0..1.1).contains(&pours) {
            shower(k, p, lay, now, (green(pours), 1.9 / REELS as f32), 40, over(pours, 0.0, 0.08) * (1.0 - over(pours, 0.80, 1.1)));
        }
        // (What's called out over the reels is to be read: they step back for it.)
        if self.asked.is_some() {
            p.rect_filled(lay.reels.expand(4.0 * lay.k), 0.0, ink(NIGHT, 0.55));
        }
        self.himself(k, p, lay, now);
        self.logo(k, p, lay, now);
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        let rich = self.asked.unwrap_or(false);
        let (z, n) = (s.max(0.55), way + 1);
        let (on, count, lines) = on_card(r, z);
        let (Some(fx), Some(stones), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("stones", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        // As many as come, side by side, on a bit of grass.
        let tall = (r.height() * 0.50).min(r.width() * 0.88 / (3.0 * SHAPE * 0.92));
        let foot = pos2(r.center().x, r.top() + r.height() * 0.575);
        pic(p, fx.id(), uv(bit::SOFT), foot - vec2(0.0, tall * 0.45), vec2(r.width() * 0.95, tall * 1.25), 0.0, light(if rich { GOLD } else { LEAF }, (0.34 + 0.22 * hot) * a));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(tall * SHAPE * (n as f32 + 0.7), tall * 0.10), 0.0, ink(Color32::BLACK, 0.75 * a));
        for j in 0..n {
            let x = foot.x + (j as f32 - (n as f32 - 1.0) / 2.0) * tall * SHAPE * 0.90;
            let up = 0.012 * tall * ((now as f32 * 2.2 + j as f32 * 1.3 + way as f32).sin().abs()) * (0.4 + 1.4 * hot);
            let own = tall * [1.0, 0.94, 0.98][j % 3];
            let mid = pos2(x, foot.y - own / 2.0 - up);
            let size = vec2(own * SHAPE, own);
            let blinks = (now * 0.29 + hash(j as u64 + way as u64 * 3, 7) as f64).fract() < 0.028;
            pic(p, stones.id(), stone_uv(GREY, if blinks { 0 } else { 1 }, j % 2 == 1), mid, size, 0.0, ink(Color32::WHITE, a));
            if hot > 0.0 {
                pic(p, stones.id(), stone_uv(GREY, 2, j % 2 == 1), mid, size, 0.0, ink(Color32::WHITE, a * hot));
            }
        }
        // Its name, burnt into a piece of oak.
        let name = ["THE OLD ONE", "TWO FRIENDS", "THREE IN A ROW"][way.min(2)];
        if let (Some(plank), Some(burnt)) = (k.art.here("plank", How::AsItIs), k.art.here("letters", How::AsItIs)) {
            let own = Rect::from_center_size(on.center(), vec2(r.width() * 0.86, 56.0 * z));
            oak(p, &plank, own, 0.0, a);
            self.burnt.draw(p, &burnt, name, own.center(), self.burnt.fits(name, 33.0 * z, own.width() * 0.88), 0.0, ink(Color32::WHITE, a));
        }
        let own = &RULES.ways[way.min(2)];
        k.gives(p, &format!("{} spins", own.spins[usize::from(rich)]), pos2(r.center().x, r.top() + r.height() * count), 47.0 * z, r.width() * 0.88, a);
        let feels = ["One stone, up and down the beds", "Two side by side", "Three side by side"][way.min(2)];
        says_on(p, r, z, count, &lines, [if rich { "Every daisy's a double one" } else { "Daisies grow wherever they've been" }, feels], ink(CREAM, a), house);
        // How wild it is: as many flowers of three.
        for j in 0..3 {
            let at = pos2(r.center().x + (j as f32 - 1.0) * 42.0 * z, r.top() + r.height() * 0.930);
            pic(p, syms.id(), sixteenth(if rich { DOUBLE } else { DAISY } as usize), at, Vec2::splat(40.0 * z), 0.0, ink(if j <= way { Color32::WHITE } else { Color32::from_gray(74) }, a));
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            pic(p, t.id(), sixteenth(DOUBLE as usize), r.center(), fits(vec2(512.0, 512.0), r.size()), 0.05 * (now * 1.3).sin(), ink(Color32::WHITE, a));
        }
    }

    fn plaque(&self, k: &Kit, p: &Painter, r: Rect) -> bool {
        let (Some(plank), Some(fx)) = (k.art.here("plank", How::AsItIs), k.art.here("fx", How::AsItIs)) else { return false };
        // (Under the beds there's a ledge for it already, with a brass rim: it stands on that.)
        if self.ledge.contains(r.center()) {
            pic(p, fx.id(), uv(bit::SOFT), r.center(), vec2(r.width() * 1.25, r.height() * 1.15), 0.0, ink(BARK, 0.80));
            pic(p, fx.id(), uv(bit::SOFT), r.center(), vec2(r.width() * 1.05, r.height() * 0.95), 0.0, light(EMBER, 0.30));
            return true;
        }
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.12), r.size() * vec2(1.22, 1.75), 0.0, ink(Color32::BLACK, 0.60));
        oak(p, &plank, r, r.height() * 0.070, 1.0);
        true
    }

    fn seated(&self) -> bool {
        self.spring.is_some()
    }

    fn music(&self) -> &'static str {
        if self.spring.is_some() { "spring" } else { "winter" }
    }

    fn badge(&self, way: u8) -> usize {
        match way {
            0 => DAISY as usize,
            1 => CAN,
            2 => FACE,
            3 => SUN as usize,
            _ => DOUBLE as usize,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "I used to be a wall. Good work, quiet.",
            "Twelve stones home, and it's spring.",
            "Three reels side by side pay. Start wherever you like.",
            "A stone is three of anything. A daisy is one.",
            "Where a stone has been, something comes up.",
            "Take your time. The daisy's still growing.",
            "I'm slow to act. Look what came of it.",
            "A golden stone fills the wall all by itself.",
            "One stone by the daisy stayed put. Me.",
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGES: [Vec2; 6] = [vec2(1288.0, 816.0), vec2(1100.0, 620.0), vec2(1900.0, 900.0), vec2(1200.0, 900.0), vec2(640.0, 480.0), vec2(420.0, 700.0)];

    fn lay(size: Vec2) -> Lay {
        Lay::of(Rect::from_min_size(pos2(30.0, 20.0), size), &PLACE)
    }

    /// What there is to be seen of a piece of one of its pictures: from where to where, in parts of it.
    fn seen(sheet: &image::RgbaImage, uv: Rect) -> Rect {
        let (w, h) = (sheet.width() as f32, sheet.height() as f32);
        let (x0, y0, x1, y1) = ((uv.left() * w).round() as u32, (uv.top() * h).round() as u32, (uv.right() * w).round() as u32, (uv.bottom() * h).round() as u32);
        let mut r = Rect::NOTHING;
        for (x, y) in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))) {
            if sheet.get_pixel(x, y).0[3] > 60 {
                r = r.union(Rect::from_min_max(pos2((x - x0) as f32, (y - y0) as f32), pos2((x - x0 + 1) as f32, (y - y0 + 1) as f32)));
            }
        }
        let size = vec2((x1 - x0) as f32, (y1 - y0) as f32);
        Rect::from_min_max((r.min.to_vec2() / size).to_pos2(), (r.max.to_vec2() / size).to_pos2())
    }

    fn sheet(name: &str) -> image::RgbaImage {
        image::load_from_memory(file(name).unwrap()).unwrap().into_rgba8()
    }

    /// Whatever grows: whole in its place, in the very middle of it, and big enough to be told at a glance.
    #[test]
    fn it_grows_whole_in_its_place() {
        let syms = sheet("symbols");
        for what in (0..=DOUBLE).chain([SUN]) {
            let own = seen(&syms, sixteenth(what as usize));
            for size in PAGES {
                let lay = lay(size);
                let hole = Rect::from_center_size(lay.at(4), lay.cell);
                let all = Rect::from_center_size(hole.center(), Vec2::splat(lay.side() * OWN));
                let it = Rect::from_min_max(all.min + own.min.to_vec2() * all.size(), all.min + own.max.to_vec2() * all.size());
                assert!((it.center() - hole.center()).abs().max_elem() < lay.side() * 0.02, "{size:?}: {what} isn't in the middle of its place: {it:?} in {hole:?}");
                assert!(hole.contains_rect(it), "{size:?}: {what} is bigger than its place");
                assert!((it.width() / hole.width()).max(it.height() / hole.height()) > 0.74, "{size:?}: {what} is too small to be told at a glance");
            }
        }
    }

    /// An old stone stands on its reel, whole: in the middle of it, no wider than it is, and all of it in the window, the daisy on its head too.
    #[test]
    fn a_stone_stands_whole_on_its_reel() {
        let stones = sheet("stones");
        for kind in [GREY, MOSSY, GOLDEN] {
            for face in 0..3 {
                let own = seen(&stones, stone_uv(kind, face, false));
                for size in PAGES {
                    let lay = lay(size);
                    for c in 0..REELS {
                        let (foot, tall) = stand(&lay, Spot::Bed(c));
                        let all = Rect::from_min_max(foot - vec2(tall * SHAPE / 2.0, tall), foot + vec2(tall * SHAPE / 2.0, 0.0));
                        let it = Rect::from_min_max(all.min + own.min.to_vec2() * all.size(), all.min + own.max.to_vec2() * all.size());
                        let reel = Rect::from_min_size(pos2(lay.reels.left() + c as f32 * lay.cell.x, lay.reels.top()), vec2(lay.cell.x, lay.reels.height()));
                        assert!(reel.expand(0.5).contains_rect(it), "{size:?}: stone {kind} sticks out of reel {c}: {it:?} in {reel:?}");
                        assert!((it.center().x - reel.center().x).abs() < reel.width() * 0.03, "{size:?}: stone {kind} isn't in the middle of its reel");
                    }
                }
            }
        }
        // (Its three faces lie on each other, or it would jump as it wakes.)
        for kind in [GREY, MOSSY, GOLDEN] {
            let all: Vec<Rect> = (0..3).map(|f| seen(&stones, stone_uv(kind, f, false))).collect();
            for r in &all[1..] {
                assert!((r.min - all[0].min).abs().max_elem() < 0.02 && (r.max - all[0].max).abs().max_elem() < 0.02, "stone {kind}: {all:?}");
            }
        }
    }

    /// The wall's twelve lie whole beside the reels, none on another, over the plank that says how many are missing.
    #[test]
    fn the_wall_has_room_for_twelve() {
        let wall = sheet("wall");
        let lay = lay(PAGES[0]);
        let all: Vec<Rect> = (0..HOMES)
            .map(|i| {
                let (own, r) = (seen(&wall, block_uv(i)), block(&lay, i));
                Rect::from_min_max(r.min + own.min.to_vec2() * r.size(), r.min + own.max.to_vec2() * r.size())
            })
            .collect();
        for (i, r) in all.iter().enumerate() {
            assert!(part(&lay, OLD).contains_rect(*r), "stone {i} isn't in the wall: {r:?}");
            assert!(r.bottom() <= lay.meter.top() + 1.0, "stone {i} lies on the plank");
            // (But for the daisy on a head, that reaches up in front of the one over it.)
            for (j, o) in all.iter().enumerate().skip(i + 1) {
                assert!(!r.shrink2(vec2(0.0, r.height() * 0.14)).intersects(o.shrink2(vec2(0.0, o.height() * 0.14))), "stones {i} and {j} lie on each other");
            }
        }
        assert!(part(&lay, OLD).contains_rect(lay.meter) && !lay.reels.intersects(lay.meter));
    }

    /// All that's written on it can be, is on what it's written on, and can be read.
    #[test]
    fn its_words_can_be_written() {
        let mut g = Garden::new();
        let plank = PLACE.meter;
        let mut planks = Vec::new();
        for n in 0..=HOMES {
            g.wall = n;
            planks.push(g.plank_says());
        }
        for rich in [false, true] {
            g.spring = Some(Spring { rich, left: 3, last: false });
            planks.push(g.plank_says());
        }
        for (words, stone, (y, high, room)) in planks.iter().flat_map(|(w, stone)| w.iter().zip([false, *stone]).zip(PLANK).map(|((w, s), p)| (w, s, p))) {
            assert!(g.burnt.has(words), "not all of {words:?} can be burnt");
            let own = if stone { MISSING } else { Vec2::ZERO };
            let high = g.burnt.fits(words, high, room * plank.width() - own.x * 1.10);
            assert!(high >= 42.0, "{words:?} is too small on the plank: {high}");
            assert!(y.abs() * plank.height() + (high * 0.5).max(own.y * 0.5) < plank.height() * 0.45, "{words:?} runs off the plank");
        }
        // The round stone: every number of steps and spins there is.
        let mut says = vec![("LAST".to_string(), "SPIN")];
        for n in 1..=40u32 {
            g.spring = Some(Spring { rich: false, left: n, last: false });
            says.extend(g.dial_says());
        }
        g.spring = None;
        for c in 0..REELS {
            let r = g.rock(GREY, Spot::Bed(c), 0.0);
            g.rocks = vec![r];
            let s = g.dial_says().unwrap();
            assert_eq!(s, ((c + 1).to_string(), if c == 0 { "STEP" } else { "STEPS" }));
            says.push(s);
        }
        for (number, words) in &says {
            for (words, (y, high, room)) in [number.as_str(), words].into_iter().zip(CUT) {
                assert!(g.cut.has(words), "not all of {words:?} can be cut");
                let high = g.cut.fits(words, high, room * DIAL.1 * 2.0);
                assert!(high >= 34.0, "{words:?} is too small on the stone: {high}");
                // (Its corners are in the round, too.)
                let corner = vec2(g.cut.wide(words, high) / 2.0, y.abs() * DIAL.1 + high * 0.40);
                assert!(corner.length() < DIAL.1 * 0.93, "{words:?} runs off the stone: {corner:?}");
            }
        }
        for w in NAMES.iter().map(|n| format!("26 {n}")).chain([FLOWERS.into(), "THE OLD ONE".into(), "TWO FRIENDS".into(), "THREE IN A ROW".into()]) {
            assert!(g.burnt.has(&w), "not all of {w:?} can be burnt");
        }
        let signs: serde_json::Value = serde_json::from_str(Garden::LOOK.signs).unwrap();
        assert_eq!(signs["rows"].as_array().unwrap().len(), SIGNS.len(), "a sign for each thing that's called out");
    }

    /// What lies there before the first spin, and when spring's over, looks like nothing's been won: no kind of it is on three reels side by side.
    #[test]
    fn it_begins_with_nothing() {
        for kind in 0..KINDS as u8 {
            let on: Vec<bool> = (0..REELS).map(|c| (0..ROWS).any(|r| SHOW[c * ROWS + r] == kind)).collect();
            assert!(!on.windows(3).any(|w| w.iter().all(|x| *x)), "{} on three reels side by side", NAMES[kind as usize]);
        }
        assert!(SHOW.iter().all(|s| (*s as usize) < KINDS));
    }

    /// A step's a step: from any reel to the next, home from the first, and it's never anywhere but over the garden on the way.
    #[test]
    fn a_stone_gets_there() {
        for size in PAGES {
            let lay = lay(size);
            let mut g = Garden::new();
            for (from, to) in [(Spot::Bed(4), Spot::Bed(3)), (Spot::Bed(0), Spot::Bed(1)), (Spot::Bed(0), Spot::Wall(0)), (Spot::Bed(0), Spot::Wall(11)), (Spot::Wall(11), Spot::Bed(2)), (Spot::Away, Spot::Bed(2)), (Spot::Bed(1), Spot::Away)] {
                let mut r = g.rock(GREY, to, 0.0);
                r.hop = Some((from, 1.0, HOP));
                let (a, b) = (stand(&lay, from), stand(&lay, to));
                assert_eq!((r.at(&lay, 1.0).0, r.at(&lay, 1.0).1), a);
                let end = r.at(&lay, 1.0 + HOP as f64);
                assert!((end.0 - b.0).length() < 0.01 && (end.1 - b.1).abs() < 0.01 && end.4 >= 1.0, "{from:?} to {to:?}: {end:?} for {b:?}");
                let mut last = a.0;
                for j in 0..=40 {
                    let (foot, tall, ..) = r.at(&lay, 1.0 + HOP as f64 * j as f64 / 40.0);
                    assert!(foot.x >= lay.frame.left() && foot.x <= lay.reels.right() && tall > 0.0);
                    assert!((foot - last).length() < lay.reels.width() * 0.14, "{from:?} to {to:?} jumps");
                    last = foot;
                }
            }
        }
    }
}
