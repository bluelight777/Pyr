//! Fortune of Asgard, as it's seen: six reels in a carved gate over the clouds, three jackpots that everybody's spins feed, and three gods, one of whom I've called.
//!
//! What it has in common with the other machines is in `kit.rs`, and its reels are `reels.rs`'s. What's here is its own: a place that holds one symbol, two or four of it, and the ways there are through all
//! that; the three shields beside the reels, which are what's pressed to call a god and where the stones are kept; what each god does; the feast; and the jackpots as they grow. The golden bridge, once it
//! stands, is in `crossing.rs`.

use std::collections::VecDeque;

use egui::{Align2, Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle, TextureId, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::asgard::{Beat, CELLS, FEASTS, FREYA, GATES, GODS, Grid, HORN, KINDS, LOKI, PLAYS, Places, REELS, ROWS, RULES, STONES, THOR, TREE, WORTH, Win, grown, prizes, unpack};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{FLASH, WHOLE, back, cover, ink, light, mix, out, over, pic, pic4, quad, smooth};
use crate::crossing::Crossing;
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, lightning, uv};
use crate::kit::{AWHILE, BLINK, MOMENT, Cue, Doing, Flies, Flight, Kit, Lay, Look, Place, SAID, SEEN, Scene, Sum, climb, fits, hash, on_card, says_on, rises, sixteenth};
use crate::num::{Letters, Rolls, commas};
use crate::reels::Reels;
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "symbols" => kept("asgard/symbols.webp"),
        "shields" => kept("asgard/shields.webp"),
        "gods" => kept("asgard/gods.webp"),
        "gates" => kept("asgard/gates.webp"),
        "road" => kept("asgard/road.webp"),
        "rail" => kept("asgard/rail.webp"),
        "numbers" => kept("asgard/numbers.webp"),
        "letters" => kept("asgard/letters.webp"),
        "gilded" => kept("asgard/gilded.webp"),
        "titles" => kept("asgard/titles.webp"),
        "signs" => kept("asgard/signs.webp"),
        "frame" => kept("asgard/frame.webp"),
        "plate" => kept("asgard/plate.webp"),
        "logo" => kept("asgard/logo.webp"),
        "back" => kept("asgard/back.webp"),
        "night" => kept("asgard/night.webp"),
        "sky" => kept("asgard/sky.webp"),
        "him" => kept("asgard/him.webp"),
        _ => return None,
    })
}

/// Its film: all three of them.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("asgard/him.mp4"))
}

include!("../assets/asgard/sounds.rs");

/// For how long what's struck is only light: four pictures of sixty a second.
const FLASHES: f32 = 0.065;

pub(crate) const GOLD: Color32 = Color32::from_rgb(255, 206, 96);
pub(crate) const NIGHT: Color32 = Color32::from_rgb(12, 16, 34);
pub(crate) const SNOW: Color32 = Color32::from_rgb(240, 246, 255);
pub(crate) const SUN: Color32 = Color32::from_rgb(255, 224, 164);
const FIRE: Color32 = Color32::from_rgb(255, 152, 66);
/// Thor's lightning, Loki's fire, and Freya's light.
const POWERS: [Color32; 3] = [Color32::from_rgb(116, 194, 255), Color32::from_rgb(98, 244, 122), Color32::from_rgb(255, 208, 104)];
/// The same deeper: laid on what they've done it to.
const DEEP: [Color32; 3] = [Color32::from_rgb(54, 122, 255), Color32::from_rgb(28, 184, 92), Color32::from_rgb(255, 170, 36)];
/// Each god's own colours, as their stones have them: dark and bright.
pub(crate) const LIGHTS: [[Color32; 2]; 3] = [
    [Color32::from_rgb(214, 38, 44), Color32::from_rgb(255, 132, 116)],
    [Color32::from_rgb(26, 170, 84), Color32::from_rgb(132, 255, 164)],
    [Color32::from_rgb(44, 112, 232), Color32::from_rgb(152, 210, 255)],
];

/// The two lights of each symbol, by its number.
const GLOWS: [[Color32; 2]; 10] = [
    [Color32::from_rgb(238, 168, 40), Color32::from_rgb(255, 224, 124)],
    [Color32::from_rgb(92, 112, 176), Color32::from_rgb(196, 214, 255)],
    [Color32::from_rgb(120, 150, 184), Color32::from_rgb(220, 238, 255)],
    [Color32::from_rgb(232, 170, 40), Color32::from_rgb(255, 226, 118)],
    [Color32::from_rgb(196, 96, 48), Color32::from_rgb(255, 188, 132)],
    [Color32::from_rgb(64, 132, 196), Color32::from_rgb(168, 220, 255)],
    [Color32::from_rgb(150, 164, 184), Color32::from_rgb(232, 242, 255)],
    [Color32::from_rgb(206, 140, 56), Color32::from_rgb(255, 214, 140)],
    [Color32::from_rgb(232, 180, 52), Color32::from_rgb(255, 238, 160)],
    [Color32::from_rgb(238, 150, 44), Color32::from_rgb(255, 214, 120)],
];

/// What there is in the sheet besides what lies on the reels (that comes first, by its number): the gods' three stones, a purse, and the golden feast.
pub(crate) const STONE: usize = 10;
pub(crate) const PURSE: usize = 13;
const HELMS: usize = 14;

/// What a god does.
pub(crate) const CHEERS: usize = 0;
const POWER: usize = 1;

/// The signs, by what they say.
pub(crate) const SIGNS: [&str; 5] = ["THE FEAST!", "THE MINI!", "THE MAJOR!", "THE GRAND!", "THE BRIDGE STANDS!"];

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 2304.0, y: 1635.0 },
    window: Rect { min: Pos2 { x: 628.0, y: 574.0 }, max: Pos2 { x: 2060.0, y: 1453.0 } },
    cols: REELS,
    rows: ROWS,
    sum: Pos2 { x: 1156.0, y: 1517.0 },
    // (The spins that are left of a feast.)
    meter: Rect { min: Pos2 { x: 266.0, y: 926.0 }, max: Pos2 { x: 541.0, y: 1050.0 } },
    him: Vec2 { x: 720.0, y: 1172.0 },
    top: 50.0,
    ends: 0.96,
    lap: 110.0,
    tall: 0.70,
    left: false,
};
/// The rooms of the Mini, the Major and the Grand, and how high their numbers are at the most.
const ROOMS: [(Rect, f32); 3] = [
    (Rect { min: Pos2 { x: 1595.0, y: 224.0 }, max: Pos2 { x: 2002.0, y: 325.0 } }, 74.0),
    (Rect { min: Pos2 { x: 304.0, y: 224.0 }, max: Pos2 { x: 714.0, y: 325.0 } }, 74.0),
    (Rect { min: Pos2 { x: 848.0, y: 155.0 }, max: Pos2 { x: 1459.0, y: 307.0 } }, 112.0),
];
/// How much of its room's width a number takes at the most.
const FULL: f32 = 0.965;
/// How far down that picture the beam goes the meters stand on: what's over that is the bridge's lintel, once there's a bridge.
pub(crate) const BEAM: f32 = 531.0;
/// Where the middle of that crest is: all fifteen stones go there.
const CREST: Pos2 = Pos2 { x: 1154.0, y: 232.0 };
/// The blue band over the reels, and the wooden panel beside them.
const BAND: Rect = Rect { min: Pos2 { x: 592.0, y: 432.0 }, max: Pos2 { x: 1712.0, y: 515.0 } };
const PANEL: Rect = Rect { min: Pos2 { x: 253.0, y: 586.0 }, max: Pos2 { x: 554.0, y: 1446.0 } };
/// The gods' three shields on it, and how big they are.
const DISCS: [Pos2; 3] = [Pos2 { x: 403.5, y: 731.0 }, Pos2 { x: 403.5, y: 1016.0 }, Pos2 { x: 403.5, y: 1301.0 }];
const DISC: f32 = 280.0;
/// Where the five settings of each are, from its middle, in parts of its picture; and how big a stone is in one.
const SETS: [[Vec2; STONES as usize]; 3] = [
    [Vec2 { x: -0.3606, y: 0.2321 }, Vec2 { x: -0.2047, y: 0.3702 }, Vec2 { x: 0.0, y: 0.4235 }, Vec2 { x: 0.2047, y: 0.3702 }, Vec2 { x: 0.3575, y: 0.2321 }],
    [Vec2 { x: -0.3575, y: 0.2290 }, Vec2 { x: -0.2047, y: 0.3702 }, Vec2 { x: 0.0, y: 0.4235 }, Vec2 { x: 0.2016, y: 0.3702 }, Vec2 { x: 0.3544, y: 0.2321 }],
    [Vec2 { x: -0.3606, y: 0.2321 }, Vec2 { x: -0.2079, y: 0.3733 }, Vec2 { x: -0.0031, y: 0.4235 }, Vec2 { x: 0.2016, y: 0.3702 }, Vec2 { x: 0.3575, y: 0.2290 }],
];
const GEM: f32 = 0.185;
/// At a feast that panel has whoever's it is at its top, the spins that are left on a plate (`PLACE.meter`), and six little reels; and what's written under both.
const HEAD: f32 = 760.0;
const LITTLE: Rect = Rect { min: Pos2 { x: 270.0, y: 1142.0 }, max: Pos2 { x: 537.0, y: 1326.0 } };
const UNDER: ([f32; 2], f32) = ([1086.0, 1372.0], 30.0);

/// How long after the first reel each next one stands, and how much longer those take that a third horn can still come on.
const APART: f64 = 0.13;
const WAITS: f64 = 0.62;
/// How long what's won is shown, and a strike of Thor's: another one coming, and the last.
const WINS: f32 = 0.72;
const STRIKES: (f32, f32) = (0.50, 0.82);
/// When the first of the fifteen stones leaves its shield for the bridge, how much later each next one does, and how long it's on its way.
const FREES: (f64, f64, f32) = (0.06, 0.036, 0.36);
/// Between one place that turns to gold and the next.
const GROWS: f64 = 0.042;

/// What the little reels show of each god's.
const HOLDS: [&str; 3] = ["REELS SPLIT", "IN STEP", "WILD REELS"];
/// What stays as it is all through a god's feast.
const STAYS: [&str; 3] = ["Reels he splits stay split", "More and more reels in step", "Her trees stay, and spread"];

/// A feast as it's being held.
#[derive(Clone, Copy, Debug)]
struct Feast {
    god: usize,
    golden: bool,
    left: u32,
    of: u32,
    last: bool,
}

/// What comes a little later than what it comes of.
#[derive(Clone, Debug)]
enum Due {
    /// So many reels are in step from now on.
    Steps(usize),
    /// That place is a tree's.
    Tree(usize),
    /// How many lie in each place now: a reel's been split.
    Splits(usize, Box<Grid>),
    /// A stone's in its shield; what it paid instead, if there was no room for it.
    Set { god: usize, held: [u8; 3], spare: u64 },
    /// One of a full shield's stones goes up to the crest, for the bridge.
    Frees(usize),
    /// The feast has so many spins left.
    Left(u32),
    /// Something to be heard.
    Plays(&'static str, f32, i32),
}

/// What's written under a sum: how many ways it goes.
#[derive(Clone, Debug)]
struct Tag {
    text: String,
    at: Pos2,
    since: f64,
    high: f32,
}

pub struct Asgard {
    reels: Reels,
    /// How many ways there are through the reels that stand: as shown before that changed, now, and when it did.
    ways: (u32, u32, f64),
    /// Who's there; who's coming instead, and since when; and who's been called, till they are.
    god: usize,
    turn: Option<(usize, f64)>,
    called: Option<usize>,
    /// How much of a shield's brightness each has: the called one's all of it.
    lead: [f32; 3],
    /// The stones in the three shields, when each of them was set, and when a shield was full.
    stones: [u8; 3],
    set: [[f64; STONES as usize]; 3],
    full: [f64; 3],
    /// (What was kept as that was looked up.)
    kept: (u64, u8),
    /// The stone that lies on a symbol of this spin: where, and whose.
    gem: Option<(usize, usize)>,
    /// How many of the first reels are in step, and when that last changed; which reels are split, and when; and how many places from the second reel on are Freya's.
    steps: (usize, f64),
    split: (u8, [f64; REELS]),
    trees: (usize, f64),
    /// How far the turn that's on goes with the reels in step and with those (they come up to that a moment after it's begun).
    grown: (u8, u8),
    /// Whether Thor strikes as soon as what's won has been seen.
    thunder: bool,
    /// The reels a third horn can still come on, and how many horns there are yet.
    waits: [bool; REELS],
    horns: usize,
    feast: Option<Feast>,
    /// Which feast is being asked for: golden or not, and with how many horns.
    asked: Option<(bool, u32)>,
    /// When the spins that are left last changed.
    counted: f64,
    /// How far we are from the day into the hall.
    deep: f32,
    /// What this spin's wins have come to so far; and what's said of them.
    best: u64,
    sums: Vec<String>,
    tags: Vec<Tag>,
    /// The jackpots as they're shown, for which bet, and when each last went up.
    pots: [Rolls; 3],
    bet: u64,
    grew: [f64; 3],
    pub(crate) crossing: Option<Crossing>,
    due: VecDeque<(f64, Due)>,
    /// What's won has been seen by then: the light's back on all of them.
    light_at: Option<f64>,
    pub(crate) gilt: Letters,
    pub(crate) brass: Letters,
}

pub(crate) fn on(lay: &Lay, x: f32, y: f32) -> Pos2 {
    lay.frame.min + vec2(x, y) * lay.k
}

pub(crate) fn part(lay: &Lay, r: Rect) -> Rect {
    Rect::from_min_max(on(lay, r.min.x, r.min.y), on(lay, r.max.x, r.max.y))
}

/// Where one of the jackpots is written: the Mini, the Major, the Grand.
pub(crate) fn meter_room(lay: &Lay, i: usize) -> Rect {
    part(lay, ROOMS[i].0)
}

fn each(at: Places) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |i| at & (1 << i) != 0)
}

/// How those that share a place lie in it: how big each is, and how far from its middle, in heights of a row. All of them are inside it.
fn lies(many: u32) -> (f32, &'static [Vec2]) {
    const ONE: [Vec2; 1] = [Vec2::ZERO];
    const TWO: [Vec2; 2] = [Vec2 { x: -0.190, y: -0.085 }, Vec2 { x: 0.190, y: 0.085 }];
    const FOUR: [Vec2; 4] = [Vec2 { x: -0.245, y: -0.232 }, Vec2 { x: 0.245, y: -0.232 }, Vec2 { x: -0.245, y: 0.232 }, Vec2 { x: 0.245, y: 0.232 }];
    match many {
        0 | 1 => (0.92, &ONE),
        2 | 3 => (0.66, &TWO),
        _ => (0.50, &FOUR),
    }
}

/// What runs past: mostly what there's most of, now and then two of it, and seldom a horn or a tree.
fn strip(n: u64) -> (u8, u32) {
    let u = hash(n, 71);
    let sym = if u < 0.028 { HORN } else if u < 0.052 { TREE } else { ((hash(n, 72).powf(0.78) * KINDS as f32) as u8).min(KINDS as u8 - 1) };
    (sym, if sym < TREE && hash(n, 73) < 0.13 { 2 } else { 1 })
}

/// What the wins of this spin are worth to it, before the next one.
fn banked(k: &mut Kit) {
    if k.won > 0 {
        let won = k.won;
        k.banks(won, 0.2);
    }
}

/// What's still to come of this spin: how often Thor strikes, whether Freya rides, whether anything wins, and the stone in it.
struct Ahead {
    strikes: usize,
    rides: bool,
    wins: bool,
    stone: Option<(usize, usize)>,
}

fn ahead(next: &VecDeque<Beat>) -> Ahead {
    let mut a = Ahead { strikes: 0, rides: false, wins: false, stone: None };
    for b in next {
        match b {
            Beat::Turn { .. } | Beat::Reels { .. } | Beat::Over { .. } => break,
            Beat::Strikes { .. } => a.strikes += 1,
            Beat::Rides { .. } => a.rides = true,
            Beat::Wins { .. } => a.wins = true,
            Beat::Stone { at, god, .. } => a.stone = Some((*at as usize, *god as usize)),
            _ => {}
        }
    }
    a
}

/// One colour at the top going over into another at the bottom.
fn shade(p: &Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bottom);
    m.colored_vertex(r.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

impl Asgard {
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
        pyr_poker::casino::show::asgard::pack(self.stones)
    }

    /// The stones as they're kept for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = (k.kept, k.play);
        self.stones = unpack(k.kept);
    }

    /// The ways through the reels that stand, from the first on.
    fn counts_ways(&mut self, clock: f64) {
        let mut all = 1u32;
        for c in 0..REELS {
            if !self.reels.stands(c) {
                break;
            }
            all *= (0..ROWS).map(|r| self.reels.cells[c * ROWS + r].worth.max(1)).sum::<u32>();
        }
        let to = if self.reels.stands(0) { all } else { 0 };
        if to != self.ways.1 {
            self.ways = (self.ways_shown(clock), to, clock);
        }
    }

    fn ways_shown(&self, clock: f64) -> u32 {
        let (from, to, since) = self.ways;
        let u = out(over((clock - since) as f32, 0.0, 0.26));
        if to < from { to } else { from + ((to - from) as f32 * u).round() as u32 }
    }

    /// When each reel's to stand, after the first of them; and which are waited for: two horns are there, and a third can still come.
    fn paces(&mut self, grid: &Grid, linked: usize, waits: bool) -> [f64; REELS] {
        let (mut at, mut horns, mut off) = ([0.0; REELS], 0, 0.0);
        for c in 0..REELS {
            let slow = waits && horns == 2 && c >= linked;
            self.waits[c] = slow;
            if c > 0 && c >= linked {
                off += APART + if slow { WAITS } else { 0.0 };
            }
            at[c] = off;
            horns += (0..ROWS).filter(|r| grid[c * ROWS + r] == HORN).count();
        }
        at
    }

    /// Somebody else is to be there.
    fn calls(&mut self, god: usize, now: f64, house: &mut dyn House) {
        self.turn = Some((god, now));
        house.sound(Sound { name: ["callthor", "callloki", "callfreya"][god], loud: 0.85, pan: 0.35, cents: 0 });
    }

    /// Bits of gold leaf where a place turns into a tree.
    fn leaves_fly(&mut self, k: &mut Kit, now: f64, at: Pos2, side: f32, many: usize) {
        for _ in 0..many {
            let (x, y, s, t, l) = {
                let d = k.fx.dice();
                (d.range(-1.0, 1.0), d.range(-1.0, 0.4), d.range(0.5, 1.1), d.range(0.0, 6.0), d.range(0.5, 1.0))
            };
            let vel = vec2(x * side * 2.6, y * side * 2.2);
            k.fx.add(Bit { at: at + vec2(x, y) * side * 0.3, vel, fall: side * 4.0, drag: 1.2, size: (side * 0.13 * s, side * 0.05), turn: t, spin: 5.0 * x, born: now, life: 0.8 * l, cell: bit::GLINT, c: SUN, layer: Layer::Over, ..Default::default() });
        }
    }

    fn happens(&mut self, k: &mut Kit, what: Due, now: f64, lay: &Lay, house: &mut dyn House) {
        let (clock, side) = (k.clock, lay.side());
        match what {
            Due::Steps(n) => {
                self.reels.links(n);
                self.steps = (n, clock);
                let x = lay.reels.left() + (n as f32 - 0.5) * lay.cell.x;
                k.fx.add(Bit { at: pos2(x, lay.reels.center().y), size: (lay.reels.height() * 0.7, lay.reels.height() * 1.5), born: now, life: 0.34, cell: bit::SOFT, c: POWERS[LOKI], a: 0.9, layer: Layer::Board, ..Default::default() });
                for j in 0..7 {
                    let at = pos2(x, lay.reels.top() + lay.reels.height() * (0.08 + 0.14 * j as f32));
                    k.fx.sparks(now, at, 4, side * 3.4, side * 0.14, POWERS[LOKI], 0.5, Layer::Over);
                }
                house.sound(Sound { name: "link", loud: 0.9, pan: n as f32 / 6.0 * 0.8 - 0.5, cents: climb(n.saturating_sub(2)) });
            }
            Due::Tree(i) => {
                let c = &mut self.reels.cells[i];
                (c.sym, c.worth, c.struck) = (TREE, 1, Some(clock));
                self.trees = (self.trees.0.max(i + 1 - ROWS), clock);
                let at = lay.at(i);
                k.fx.add(Bit { at, size: (side * 0.5, side * 1.9), born: now, life: 0.36, cell: bit::SOFT, c: POWERS[FREYA], a: 0.9, layer: Layer::Board, ..Default::default() });
                self.leaves_fly(k, now, at, side, 5);
                if i % ROWS == 0 {
                    house.sound(Sound { name: "grows", loud: 0.9, pan: (i / ROWS) as f32 / 5.0 * 0.8 - 0.4, cents: climb(i / ROWS - 1) });
                }
                self.counts_ways(clock);
            }
            Due::Splits(reel, of) => {
                for i in 0..CELLS {
                    self.reels.cells[i].worth = of[i] as u32;
                }
                for r in 0..ROWS {
                    let i = reel * ROWS + r;
                    self.reels.cells[i].struck = Some(clock);
                    k.fx.strike(now, lay.at(i), side * 0.46, POWERS[THOR]);
                }
                (self.split.0, self.split.1[reel]) = (self.split.0 | 1 << reel, clock);
                k.fx.shake(now, 7.0, 0.34);
                k.fx.flash(now, POWERS[THOR], 0.22, 0.22);
                self.counts_ways(clock);
            }
            Due::Set { god, held, spare } => {
                let at = on(lay, DISCS[god].x, DISCS[god].y);
                let big = DISC * lay.k;
                if spare > 0 {
                    // (No room for it: it pays.)
                    k.won += spare;
                    k.say(&commas(k.chips(spare)), at, 0.62, GOLD);
                    k.counts(k.paid + k.won, 0.3);
                    k.fx.sparks(now, at, 18, big * 1.6, big * 0.08, GOLD, 0.6, Layer::Over);
                    house.sound(Sound { name: "spare", loud: 0.8, pan: -0.6, cents: 0 });
                    self.full[god] = clock;
                    return;
                }
                let j = (held[god].max(1) - 1) as usize;
                (self.stones, self.set[god][j]) = (held, clock);
                self.kept = (pyr_poker::casino::show::asgard::pack(held), self.kept.1);
                let there = at + SETS[god][j] * big;
                k.fx.add(Bit { at: there, size: (big * 0.10, big * 0.62), born: now, life: 0.5, cell: bit::RING, c: LIGHTS[god][1], a: 1.0, layer: Layer::Over, ..Default::default() });
                k.fx.add(Bit { at: there, size: (big * 0.75, big * 0.3), born: now, life: 0.4, cell: bit::SOFT, c: LIGHTS[god][1], a: 1.0, layer: Layer::Over, ..Default::default() });
                k.fx.sparks(now, there, 14, big * 1.3, big * 0.06, LIGHTS[god][1], 0.6, Layer::Over);
                house.sound(Sound { name: "set", loud: 1.0, pan: -0.6, cents: climb(j) });
                if held[god] == STONES {
                    self.full[god] = clock;
                    k.fx.add(Bit { at, size: (big * 0.8, big * 2.6), born: now, life: 0.6, cell: bit::RING, c: GOLD, a: 1.0, layer: Layer::Over, ..Default::default() });
                    k.fx.sparks(now, at, 34, big * 2.4, big * 0.09, GOLD, 0.9, Layer::Over);
                    k.fx.flash(now, LIGHTS[god][1], 0.16, 0.35);
                    house.sound(Sound { name: "blaze", loud: 1.0, pan: -0.5, cents: god as i32 * 200 });
                }
            }
            Due::Frees(god) => {
                let j = self.stones[god].saturating_sub(1) as usize;
                let from = on(lay, DISCS[god].x, DISCS[god].y) + SETS[god][j] * DISC * lay.k;
                self.stones[god] = j as u8;
                k.flights.push(Flight { from, to: on(lay, CREST.x, CREST.y), since: clock, long: FREES.2, arch: 0.6, what: Flies::Symbol(STONE + god, 0.42) });
                k.fx.sparks(now, from, 4, side * 2.0, side * 0.10, LIGHTS[god][1], 0.4, Layer::Over);
                let left = self.stones.iter().map(|n| *n as usize).sum::<usize>();
                house.sound(Sound { name: "gem", loud: 0.62, pan: -0.5 + 0.035 * (15 - left) as f32, cents: climb((14 - left.min(14)) / 2) });
            }
            Due::Left(n) => {
                if let Some(f) = &mut self.feast {
                    (f.left, f.of) = (n, f.of.max(n));
                }
                self.counted = clock;
                let at = lay.meter.center();
                k.fx.sparks(now, at, 16, lay.meter.height() * 3.4, lay.meter.height() * 0.16, GOLD, 0.6, Layer::Over);
            }
            Due::Plays(name, loud, cents) => house.sound(Sound { name, loud, pan: 0.0, cents }),
        }
    }

    /// Everything that's been won together comes up over the places it's won on: each kind's sum, and by how many ways.
    fn tells(&mut self, k: &mut Kit, wins: &[Win], lay: &Lay) {
        for s in self.sums.drain(..) {
            k.unsay(&s);
        }
        self.tags.clear();
        // (The best of them has the best place.)
        let mut all: Vec<&Win> = wins.iter().collect();
        all.sort_by_key(|w| std::cmp::Reverse(w.pays));
        let sum = |w: &&Win| {
            let over: Vec<Pos2> = (0..w.reels as usize * ROWS).filter(|i| self.reels.cells[*i].sym == w.kind || self.reels.cells[*i].sym == TREE).map(|i| lay.at(i)).collect();
            let mid = (over.iter().fold(Vec2::ZERO, |a, b| a + b.to_vec2()) / over.len().max(1) as f32).to_pos2();
            let mid = over.iter().copied().min_by(|a, b| (*a - mid).length().total_cmp(&(*b - mid).length())).unwrap_or(mid);
            let worth = w.pays as f32 / 100.0;
            Sum { x100: w.pays, over, mid, big: if all.len() == 1 { 0.70 } else { 0.54 } + (0.06 * worth.max(1.0).ln()).min(0.34) }
        };
        let sums: Vec<Sum> = all.iter().map(sum).collect();
        let ways: Vec<String> = all.iter().map(|w| if w.ways == 1 { "1 WAY".into() } else { format!("{} WAYS", commas(w.ways as u64)) }).collect();
        // (How high the ways are written, for a sum so high.)
        let high = |sum: f32| (sum * 0.24).max(8.0);
        let stand = k.tells_all(&sums, |i, sum| vec2(self.gilt.wide(&ways[i], high(sum)) + high(sum) * 1.5, high(sum) * 1.75), lay);
        for (s, text) in stand.into_iter().zip(ways) {
            let high = high(s.high);
            self.sums.push(s.text);
            self.tags.push(Tag { text, at: s.at + vec2(0.0, s.high * 0.5 + high * 0.95), since: k.clock, high });
        }
    }

    // ---------------------------------------------------------------------- how that's drawn

    /// Asgard in the morning; and the hall where the feasts are.
    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d) = (lay.area, smooth(self.deep, 0.0, 1.0));
        let (Some(fx), Some(by_day)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let t = now as f32;
        let r = Rect::from_center_size(area.center(), area.size() * (1.03 + 0.03 * d)).translate(hall + vec2((now * 0.11).sin() as f32 * area.width() * 0.006, (now * 0.083).cos() as f32 * area.height() * 0.005));
        let part = cover(vec2(16.0, 9.0), r, (0.5, 0.5));
        let at = |x: f32, y: f32| r.min + r.size() * (vec2(x, y) - part.min.to_vec2()) / part.size();
        let (tall, wide) = (r.height() / part.height(), r.width() / part.width());
        if d < 1.0 {
            pic(p, by_day.id(), part, r.center(), r.size(), 0.0, Color32::WHITE);
            // The sun behind the peaks, and the mist that goes by over the falls.
            pic(p, fx.id(), uv(bit::SOFT), at(0.36, 0.16), vec2(wide * 0.8, tall * 0.7), 0.0, light(SUN, (0.20 + 0.03 * (t * 0.5).sin()) * (1.0 - d)));
            for i in 0..9u64 {
                let u = (now * (0.006 + 0.006 * hash(i, 41) as f64) + hash(i, 42) as f64).fract() as f32;
                let y = 0.56 + 0.24 * hash(i, 43);
                let size = vec2(wide * (0.24 + 0.20 * hash(i, 44)), tall * (0.10 + 0.07 * hash(i, 45)));
                let a = (std::f32::consts::PI * u).sin() * (0.16 + 0.12 * hash(i, 46));
                pic(p, fx.id(), uv(bit::SMOKE + (i % 3) as u8), at(-0.15 + 1.3 * u, y), size, 0.0, ink(SNOW, a * (1.0 - d)));
            }
        }
        if let Some(b) = (d > 0.0).then(|| k.art.here("night", How::AsItIs)).flatten() {
            pic(p, b.id(), part, r.center(), r.size(), 0.0, ink(Color32::WHITE, d));
            // The fires down both sides, each in a time of its own, and what they throw on the floor.
            for (i, (x, y, s)) in [(0.066f32, 0.610f32, 0.42f32), (0.245, 0.652, 0.22), (0.338, 0.664, 0.13)].into_iter().flat_map(|(x, y, s)| [(x, y, s), (1.0 - x, y, s)]).enumerate() {
                let a = 0.36 + 0.09 * (t * (7.0 + 1.3 * hash(i as u64, 11)) + i as f32).sin() + 0.06 * (t * 17.0 + i as f32 * 1.7).sin();
                pic(p, fx.id(), uv(bit::SOFT), at(x, y), Vec2::splat(tall * s), 0.0, light(FIRE, a * d));
                pic(p, fx.id(), uv(bit::SOFT), at(x + (0.5 - x) * 0.25, 0.90), vec2(tall * s * 1.4, tall * s * 0.5), 0.0, light(FIRE, a * 0.5 * d));
            }
        }
        // What hangs in the air: gold in the sun, sparks in the hall.
        let mut m = Mesh::with_texture(fx.id());
        let hotter = k.airs.go("sparks", now, d as f64);
        for i in 0..44u64 {
            let u = (now * (0.012 + 0.022 * hash(i, 1) as f64) + hotter * 0.05 * hash(i, 1) as f64 + hash(i, 2) as f64).fract() as f32;
            let x = area.left() + area.width() * (hash(i, 3) + 0.03 * (t * 0.5 + i as f32).sin());
            let a = (0.5 + 0.5 * (t * 1.9 + i as f32 * 2.1).sin()) * (1.0 - u) * 0.5;
            quad(&mut m, uv(bit::SPARK), pos2(x, area.bottom() - area.height() * u * 1.05), Vec2::splat(area.height() * (0.006 + 0.012 * hash(i, 4))), 0.0, light(mix(SUN, FIRE, d), a));
        }
        p.add(Shape::mesh(m));
    }

    /// The dark behind the reels, and the light on those a god has a hand in.
    fn ground(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (clock, t, d) = (k.clock, now as f32, smooth(self.deep, 0.0, 1.0));
        let r = lay.reels.expand(5.0 * lay.k);
        let (top, foot) = (mix(Color32::from_rgb(30, 42, 74), Color32::from_rgb(52, 30, 26), d), mix(Color32::from_rgb(12, 17, 36), Color32::from_rgb(20, 11, 14), d));
        for c in 0..REELS {
            let x = lay.reels.left() + c as f32 * lay.cell.x;
            let own = Rect::from_min_max(pos2(if c == 0 { r.left() } else { x }, r.top()), pos2(if c == REELS - 1 { r.right() } else { x + lay.cell.x }, r.bottom()));
            shade(p, own, top, foot);
            // (A little rounder than flat: darker at its edges.)
            for (from, to, a, b) in [(own.left(), own.left() + own.width() * 0.24, 0.40, 0.0), (own.right() - own.width() * 0.24, own.right(), 0.0, 0.40)] {
                let (a, b) = (ink(Color32::BLACK, a), ink(Color32::BLACK, b));
                pic4(p, fx.id(), uv(bit::DOT).shrink2(uv(bit::DOT).size() * vec2(0.48, 0.48)), Rect::from_min_max(pos2(from, own.top()), pos2(to, own.bottom())), [a, b, b, a]);
            }
            let lit = if self.split.0 & 1 << c != 0 {
                let born = out(over((clock - self.split.1[c]) as f32, 0.0, 0.2));
                Some((POWERS[THOR], (0.30 + 0.06 * (t * 5.0 + c as f32).sin()) * born))
            } else if c < self.steps.0 {
                Some((POWERS[LOKI], 0.20 + 0.05 * (t * 3.0 + c as f32 * 0.7).sin()))
            } else if self.waits[c] && !self.reels.stands(c) && (0..c).all(|b| self.reels.stands(b)) {
                Some((GOLD, 0.42 + 0.14 * (t * 11.0).sin()))
            } else {
                None
            };
            if let Some((c, a)) = lit {
                pic(p, fx.id(), uv(bit::SOFT), own.center(), own.size() * vec2(1.7, 1.35), 0.0, light(c, a));
            }
        }
        // Fine gold between them.
        for c in 1..REELS {
            let x = lay.reels.left() + c as f32 * lay.cell.x;
            let w = (3.0 * lay.k).max(1.0);
            p.rect_filled(Rect::from_min_max(pos2(x - w * 1.5, r.top()), pos2(x + w * 1.5, r.bottom())), 0.0, ink(Color32::BLACK, 0.35));
            p.rect_filled(Rect::from_min_max(pos2(x - w / 2.0, r.top()), pos2(x + w / 2.0, r.bottom())), 0.0, ink(Color32::from_rgb(214, 160, 70), 0.55));
        }
    }

    /// All that lies on the reels, and runs by on them.
    fn symbols(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(white)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        let p = &p.with_clip_rect(lay.reels.expand(4.0 * lay.k).intersect(p.clip_rect()));
        let (mut under, mut all, mut whites) = (Mesh::with_texture(fx.id()), Mesh::with_texture(syms.id()), Mesh::with_texture(white.id()));
        let (side, clock, t, (dusk, them)) = (lay.side(), k.clock, now as f32, self.reels.dusk(k.clock));
        self.reels.each(lay, clock, |s| {
            // (The feast's trees stand before whatever runs by.)
            if self.hidden(&s) {
                return;
            }
            let many = if s.i.is_none() && self.split.0 & 1 << s.col != 0 && s.sym != HORN { (s.worth.max(1) * 2).min(4) } else { s.worth };
            let (own, places) = lies(many);
            let (mut big, mut turn, mut bright, mut dim) = (1.0f32, 0.0f32, 0.0f32, 1.0f32);
            let (mut flash, mut tint) = (Color32::WHITE, (Color32::WHITE, 0.0f32));
            if let Some(c) = &s.cell {
                if let Some(since) = c.lit {
                    let u = (clock - since) as f32;
                    big *= 1.0 + 0.10 * back(over(u, 0.0, 0.24)) + 0.030 * (u * 9.0).sin() * over(u, 0.24, 0.4);
                    turn += 0.045 * (u * 9.0).sin() * over(u, 0.0, 0.3);
                    // The place it's won on, and the light it's won in.
                    // (The deeper of its two on itself: a bright one made a white shape of it.)
                    let glow = GLOWS[s.sym.min(9) as usize];
                    (bright, flash) = (0.55 * (1.0 - over(u, 0.0, 0.25)), glow[0]);
                    quad(&mut under, uv(bit::SOFT), s.at, lay.cell * vec2(1.45, 1.55), 0.0, light(glow[1], 0.55 * over(u, 0.0, 0.2)));
                } else if s.i.is_none_or(|i| them >> i & 1 == 0) {
                    dim = 1.0 - 0.64 * dusk;
                }
                if let Some(since) = c.struck {
                    let u = (clock - since) as f32;
                    big *= 1.0 + 0.45 * (1.0 - out(over(u, 0.0, 0.26)));
                    // (White for as long as a flash is; then it stands in the light of whoever did it, and still is what it is: that light on it, not over it, or a ship's a white hole in the shape of one.)
                    let (own, deep) = if s.sym == HORN { (GOLD, DEEP[FREYA]) } else { (POWERS[self.god], DEEP[self.god]) };
                    if u < FLASHES {
                        (bright, flash) = (bright.max(0.70 * (1.0 - over(u, 0.0, FLASHES))), Color32::WHITE);
                    }
                    tint = (deep, 0.58 * over(u, 0.0, 0.05) * (1.0 - over(u, 0.14, 0.52)));
                    quad(&mut under, uv(bit::SOFT), s.at, lay.cell * vec2(1.7, 1.7), 0.0, light(own, 0.95 * (1.0 - over(u, 0.10, 0.55))));
                }
                if s.sym == HORN {
                    quad(&mut under, uv(bit::SOFT), s.at, Vec2::splat(side * (1.25 + 0.08 * (t * 4.0).sin())), 0.0, light(FIRE, 0.55 * dim));
                } else if s.sym == TREE {
                    quad(&mut under, uv(bit::SOFT), s.at, lay.cell * 1.5, 0.0, light(POWERS[FREYA], 0.50 * dim));
                    quad(&mut under, uv(bit::RAYS), s.at, Vec2::splat(side * 1.30), t * 0.25 + s.at.x, light(SUN, 0.34 * dim));
                }
            }
            let grey = |a: f32| Color32::from_gray((255.0 * dim) as u8).gamma_multiply(a);
            let cell = sixteenth(s.sym as usize);
            for (j, o) in places.iter().enumerate() {
                let (at, big) = (s.at + *o * side, side * own * big);
                if s.fast > 0.35 {
                    // (Running: drawn out, with itself before it and after it.)
                    let long = vec2(big, big * (1.0 + 0.30 * s.fast));
                    for (dy, a) in [(-0.34f32, 0.26f32), (0.34, 0.26), (0.0, 0.80)] {
                        quad(&mut all, cell, at + vec2(0.0, dy * side * own * s.fast), long, 0.0, grey(a));
                    }
                    continue;
                }
                quad(&mut under, uv(bit::SOFT), at + vec2(big * 0.03, big * 0.34), vec2(big, big * 0.42), 0.0, ink(Color32::BLACK, 0.50 * dim));
                // (Two that are winning don't nod in step.)
                quad(&mut all, cell, at, Vec2::splat(big), if j % 2 == 0 { turn } else { -turn }, grey(1.0));
                for (how, c) in [(tint.1, ink(tint.0, tint.1)), (bright, light(flash, bright.min(FLASH)))] {
                    if how > 0.0 {
                        quad(&mut whites, cell, at, Vec2::splat(big), if j % 2 == 0 { turn } else { -turn }, c);
                    }
                }
            }
        });
        for m in [under, all, whites] {
            if !m.is_empty() {
                p.add(Shape::mesh(m));
            }
        }
    }

    /// Whether what's to be seen there is behind one of the trees that stay.
    fn hidden(&self, s: &crate::reels::Seen) -> bool {
        self.feast.is_some() && s.i.is_some_and(|i| self.stands_tree(i)) && s.sym != TREE
    }

    /// Whether one of the feast's trees stands there, over whatever's on that reel. (But a horn's a horn, and stands before it.)
    fn stands_tree(&self, i: usize) -> bool {
        let c = &self.reels.cells[i];
        self.feast.is_some() && (ROWS..ROWS + self.trees.0).contains(&i) && !(self.reels.stands(i / ROWS) && (c.sym == HORN || c.sym == TREE))
    }

    /// The feast's trees while the reels run behind them, each in a place that's gold.
    fn grove(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (side, t) = (lay.side(), now as f32);
        for i in (ROWS..CELLS).filter(|i| self.stands_tree(*i)) {
            let at = lay.at(i);
            let own = Rect::from_center_size(at, lay.cell - Vec2::splat(4.0 * lay.k));
            shade(p, own, Color32::from_rgb(112, 74, 24), Color32::from_rgb(58, 34, 16));
            p.rect_stroke(own, 0.0, Stroke::new((3.0 * lay.k).max(1.0), GOLD), StrokeKind::Inside);
            pic(p, fx.id(), uv(bit::SOFT), at, own.size() * 1.2, 0.0, light(POWERS[FREYA], 0.42 + 0.08 * (t * 2.2 + i as f32).sin()));
            pic(p, syms.id(), sixteenth(TREE as usize), at, Vec2::splat(side * 0.90), 0.0, Color32::WHITE);
        }
    }

    /// The stone that lies on a symbol: at its corner, till it goes to its shield.
    fn stone(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some((i, god)) = self.gem.filter(|g| self.reels.stands(g.0 / ROWS)) else { return };
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (at, big) = (self.gem_at(lay, i, k.clock), lay.side() * 0.34);
        let beat = 0.5 + 0.5 * (now as f32 * 6.0).sin();
        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 2.4), 0.0, ink(Color32::BLACK, 0.55));
        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * (2.6 + 0.4 * beat)), 0.0, light(LIGHTS[god][1], 0.55 + 0.25 * beat));
        pic(p, syms.id(), sixteenth(STONE + god), at, Vec2::splat(big * (1.0 + 0.06 * beat)), 0.0, Color32::WHITE);
        pic(p, fx.id(), uv(bit::GLINT), at + vec2(-big * 0.2, -big * 0.24), Vec2::splat(big * 0.8 * beat), now as f32 * 1.4, light(Color32::WHITE, 0.9));
    }

    fn gem_at(&self, lay: &Lay, i: usize, clock: f64) -> Pos2 {
        lay.at(i) + lay.cell * vec2(0.29, 0.27) + vec2(0.0, self.reels.springs(i / ROWS, clock) * lay.cell.y)
    }

    /// What a god's hand leaves on the reels: lightning down the edges of one that's split, and Loki's fire round those in step.
    fn marks(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (r, clock, t) = (lay.reels, k.clock, now as f32);
        let p = &p.with_clip_rect(r.expand(3.0 * lay.k).intersect(p.clip_rect()));
        for c in (0..REELS).filter(|c| self.split.0 & 1 << c != 0) {
            let x = r.left() + c as f32 * lay.cell.x;
            let fresh = 1.0 - over((clock - self.split.1[c]) as f32, 0.0, 0.8);
            for (j, x) in [x + 5.0 * lay.k, x + lay.cell.x - 5.0 * lay.k].into_iter().enumerate() {
                let step = (now * 9.0) as u64 * 7 + c as u64 * 31 + j as u64;
                lightning(p, fx.id(), pos2(x, r.top()), pos2(x, r.bottom()), step, (1.3 + 1.2 * fresh) * lay.k.max(0.35), POWERS[THOR], 0.34 + 0.6 * fresh, 1.0, 0);
            }
        }
        if self.steps.0 > 1 {
            let n = self.steps.0 as f32;
            let own = Rect::from_min_max(r.min, pos2(r.left() + n * lay.cell.x, r.bottom())).shrink(3.0 * lay.k);
            let fresh = 1.0 - over((clock - self.steps.1) as f32, 0.0, 0.7);
            let c = POWERS[LOKI];
            for (w, a) in [(16.0f32, 0.16f32), (7.0, 0.34), (2.6, 0.95)] {
                p.rect_stroke(own, 0.0, Stroke::new(w * lay.k.max(0.4), light(c, a * (0.62 + 0.38 * fresh))), StrokeKind::Middle);
            }
            // A flame that goes round it, and one half-way behind it.
            let round = 2.0 * (own.width() + own.height());
            let mut m = Mesh::with_texture(fx.id());
            for j in 0..26 {
                let far = ((t * 0.22 + (j % 2) as f32 * 0.5) - (j / 2) as f32 * 0.010).rem_euclid(1.0) * round;
                let at = if far < own.width() {
                    pos2(own.left() + far, own.top())
                } else if far < own.width() + own.height() {
                    pos2(own.right(), own.top() + far - own.width())
                } else if far < 2.0 * own.width() + own.height() {
                    pos2(own.right() - (far - own.width() - own.height()), own.bottom())
                } else {
                    pos2(own.left(), own.bottom() - (far - 2.0 * own.width() - own.height()))
                };
                let a = 1.0 - (j / 2) as f32 / 13.0;
                quad(&mut m, uv(bit::SPARK), at, Vec2::splat(lay.cell.y * (0.10 + 0.30 * a)), t * 3.0 + j as f32, light(c, 0.85 * a));
            }
            p.add(Shape::mesh(m));
        }
        // The reel that's waited for.
        if let Some(c) = (0..REELS).find(|c| !self.reels.stands(*c)).filter(|c| self.waits[*c]) {
            let own = Rect::from_min_size(pos2(r.left() + c as f32 * lay.cell.x, r.top()), vec2(lay.cell.x, r.height()));
            for (w, a) in [(18.0f32, 0.20f32), (7.0, 0.45), (2.6, 1.0)] {
                p.rect_stroke(own.shrink(3.0 * lay.k), 0.0, Stroke::new(w * lay.k.max(0.4), light(GOLD, a * (0.75 + 0.25 * (t * 14.0).sin()))), StrokeKind::Middle);
            }
        }
    }

    /// The three jackpots as they stand: each number in its room, and a light that runs over it as somebody's spin makes it more. The fatter one's grown, the hotter it burns.
    pub(crate) fn meters(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64, a: f32) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (t, more) = (now as f32, grown(k.pots));
        for (i, (room, most)) in ROOMS.iter().enumerate() {
            let r = part(lay, *room);
            let hot = (more[i] as f32 / WORTH[GATES[i]] as f32 / 1.2).min(1.0);
            pic(p, fx.id(), uv(bit::SOFT), r.center(), r.size() * vec2(1.10, 1.7), 0.0, light(mix(GOLD, FIRE, hot), (0.14 + 0.05 * (t * 1.7 + i as f32 * 2.0).sin() + 0.40 * hot) * a));
            k.rolls(p, &self.pots[i], now, (r.center(), most * lay.k, r.width() * FULL), a);
            // (A gleam runs across as it grows.)
            let u = over((now - self.grew[i]) as f32, 0.0, 1.1);
            if u > 0.0 && u < 1.0 {
                let own = p.with_clip_rect(r.intersect(p.clip_rect()));
                pic(&own, fx.id(), uv(bit::SOFT), pos2(r.left() + r.width() * (1.3 * u - 0.15), r.center().y), vec2(r.height() * 1.1, r.height() * 2.4), 0.25, light(SUN, 0.50 * (1.0 - u) * a));
            }
            // What rises off one that's grown fat.
            for j in 0..(hot * 7.0) as u64 {
                let u = (now * (0.42 + 0.3 * hash(j, 51) as f64) + hash(j, 52 + i as u64) as f64).fract() as f32;
                let at = pos2(r.left() + r.width() * hash(j, 53 + i as u64), r.top() - r.height() * 0.75 * u);
                pic(p, fx.id(), uv(bit::SPARK), at, Vec2::splat(r.height() * 0.20 * (1.0 - u)), 0.0, light(FIRE, 0.8 * (1.0 - u) * a));
            }
        }
    }

    /// How many ways there are, on the band over the reels: it grows as they come to stand.
    fn band(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(gilt), Some(numbers)) = (k.art.here("fx", How::AsItIs), k.art.here("gilded", How::AsItIs), k.art.here("numbers", How::AsItIs)) else { return };
        let r = part(lay, BAND);
        let (n, t) = (self.ways_shown(k.clock), (k.clock - self.ways.2) as f32);
        let words = if n == 1 { "WAY" } else { "WAYS" };
        let (high, small) = (66.0 * lay.k, 42.0 * lay.k);
        if n == 0 {
            // (Nothing stands yet.)
            let small = 44.0 * lay.k;
            self.gilt.draw(p, &gilt, words, r.center(), small, 0.0, ink(Color32::WHITE, 0.45 + 0.15 * (now as f32 * 7.0).sin()));
            return;
        }
        let text = commas(n as u64);
        let up = self.ways.1 > self.ways.0;
        let jump = if up { 1.0 - out(over(t, 0.0, 0.30)) } else { 0.0 };
        let much = (self.ways.1 as f32 / 46_656.0).sqrt().min(1.0);
        // (As it jumps it needs more room: the word beside it gives it that.)
        let big = high * (1.0 + (0.12 + 0.20 * much) * jump);
        let (a, b, gap) = (k.glyphs.wide(&text, big), self.gilt.wide(words, small), 26.0 * lay.k);
        let left = r.center().x - (a + gap + b) / 2.0;
        pic(p, fx.id(), uv(bit::SOFT), pos2(left + a / 2.0, r.center().y), vec2(a * 1.5 + r.height(), r.height() * 2.6), 0.0, light(mix(Color32::from_rgb(120, 170, 255), GOLD, much), 0.22 + 0.5 * jump * (0.4 + much)));
        k.glyphs.draw(p, &numbers, &text, pos2(left + a / 2.0, r.center().y), big, Color32::WHITE, |_| (1.0, Vec2::ZERO, 1.0));
        self.gilt.draw(p, &gilt, words, pos2(left + a + gap + b / 2.0, r.center().y + 2.0 * lay.k), small, 0.0, Color32::WHITE);
    }

    /// The three shields that are pressed to call a god, with the stones that are in them.
    fn shields(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(gods), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("gods", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (clock, t) = (k.clock, now as f32);
        for god in 0..3 {
            let (at, lead, hot) = (on(lay, DISCS[god].x, DISCS[god].y), smooth(self.lead[god], 0.0, 1.0), k.hot[god]);
            let big = DISC * lay.k * (0.90 + 0.10 * lead + 0.035 * hot);
            let whole = self.stones[god] >= STONES;
            let born = 1.0 - over((clock - self.full[god]) as f32, 0.0, 0.9);
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 1.42), 0.0, ink(Color32::BLACK, 0.55));
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * (1.46 + 0.04 * (t * 1.9).sin())), 0.0, light(LIGHTS[god][0], 0.10 + 0.62 * lead + 0.30 * hot));
            if whole {
                pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(big * 1.55), t * 0.30, light(GOLD, 0.45 + 0.4 * born));
            }
            let tint = mix(Color32::from_rgb(178, 178, 190), Color32::WHITE, (lead + 0.7 * hot + 0.45 * f32::from(whole)).min(1.0));
            pic(p, gods.id(), Rect::from_min_size(pos2(god as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)).shrink(1.0 / 2048.0), at, Vec2::splat(big), 0.0, tint);
            for j in 0..STONES as usize {
                let there = at + SETS[god][j] * big;
                if j < self.stones[god] as usize {
                    let u = (clock - self.set[god][j]) as f32;
                    let size = big * GEM * (1.0 + 0.8 * (1.0 - out(over(u, 0.0, 0.35))));
                    pic(p, fx.id(), uv(bit::SOFT), there, Vec2::splat(size * 1.9), 0.0, light(LIGHTS[god][1], 0.34 + 0.12 * (t * 2.6 + j as f32 * 1.3).sin()));
                    pic(p, syms.id(), sixteenth(STONE + god), there, Vec2::splat(size), 0.0, mix(tint, Color32::WHITE, 0.6));
                    let g = (t * 0.42 + j as f32 * 0.19 + god as f32 * 0.37).fract();
                    if g < 0.16 {
                        pic(p, fx.id(), uv(bit::GLINT), there - Vec2::splat(size * 0.14), Vec2::splat(size * 1.1 * (g / 0.16 * std::f32::consts::PI).sin()), 0.3, light(Color32::WHITE, 0.9));
                    }
                } else if self.stones[god] + 1 == STONES {
                    // (The last one that's missing.)
                    let u = (t * 0.9).fract();
                    pic(p, fx.id(), uv(bit::RING), there, Vec2::splat(big * (0.12 + 0.20 * u)), 0.0, light(LIGHTS[god][1], 0.8 * (1.0 - u)));
                }
            }
            // Whoever's been called comes with the next spin.
            if self.called == Some(god) && self.god != god {
                pic(p, fx.id(), uv(bit::HOOP), at, Vec2::splat(big * 1.06), 0.0, light(GOLD, 0.7 + 0.3 * (t * 8.0).sin()));
            }
        }
    }

    /// What a god does, beside the shield that's pointed at.
    fn tells_of(&self, k: &Kit, p: &Painter, lay: &Lay, house: &dyn House) {
        let (Some(syms), Some(gilt)) = (k.art.here("symbols", How::AsItIs), k.art.here("gilded", How::AsItIs)) else { return };
        for god in (0..3).filter(|g| k.hot[*g] > 0.02 && k.still) {
            let a = k.hot[god];
            let size = (lay.side() * 0.150).clamp(13.0, 21.0);
            let wide = (size * 21.0).min(lay.reels.width() * 0.8);
            let text = p.layout(PLAYS[god].says.to_string(), house.font(size, false), SNOW, wide - size * 2.4);
            let (name, gap) = (size * 1.55, size * 0.75);
            let tall = gap * 2.0 + name + gap + text.size().y + gap + size * 1.5;
            let from = part(lay, PANEL).right() + 14.0 * lay.k + 8.0 * (1.0 - a);
            // (On a very small page it's higher than the reels are: its top's there, then.)
            let mid = on(lay, DISCS[god].x, DISCS[god].y).y.min(lay.reels.bottom() - tall / 2.0).max(lay.reels.top() + tall / 2.0);
            let r = Rect::from_min_size(pos2(from, mid - tall / 2.0), vec2(wide, tall));
            let round = CornerRadius::same((size * 0.6) as u8);
            p.add(egui::Shadow { offset: [0, 5], blur: 18, spread: 2, color: ink(Color32::BLACK, 0.6 * a) }.as_shape(r, round));
            p.rect_filled(r, round, ink(NIGHT, 0.95 * a));
            p.rect_stroke(r, round, Stroke::new(1.5_f32, ink(mix(GOLD, LIGHTS[god][1], 0.35), a)), StrokeKind::Inside);
            let words = GODS[god].to_uppercase();
            let left = r.left() + size * 1.2;
            self.gilt.draw(p, &gilt, &words, pos2(left + self.gilt.wide(&words, name) / 2.0, r.top() + gap * 1.2 + name / 2.0), name, 0.0, ink(Color32::WHITE, a));
            let y = r.top() + gap * 2.0 + name;
            p.galley_with_override_text_color(pos2(left, y), text.clone(), ink(SNOW, a));
            // How many stones are in it.
            let y = y + text.size().y + gap + size * 0.7;
            for j in 0..STONES as usize {
                let at = pos2(left + size * (0.7 + 1.35 * j as f32), y);
                let there = j < self.stones[god] as usize;
                p.circle_filled(at, size * 0.56, ink(Color32::BLACK, 0.5 * a));
                p.circle_stroke(at, size * 0.56, Stroke::new(1.0_f32, ink(GOLD, 0.6 * a)));
                if there {
                    pic(p, syms.id(), sixteenth(STONE + god), at, Vec2::splat(size * 1.05), 0.0, ink(Color32::WHITE, a));
                }
            }
            let n = self.stones[god];
            let said = if n >= STONES { "Full: more stones pay".to_string() } else { format!("{n} of {STONES} stones") };
            p.text(pos2(left + size * 7.7, y), Align2::LEFT_CENTER, said, house.font(size * 0.92, true), ink(mix(GOLD, Color32::WHITE, 0.3), a));
        }
    }

    /// And in a feast: whose it is, the spins that are left, and what stays as it is on each reel.
    fn holds(&self, k: &Kit, p: &Painter, lay: &Lay, f: &Feast, now: f64) {
        let (Some(fx), Some(gods), Some(gilt)) = (k.art.here("fx", How::AsItIs), k.art.here("gods", How::AsItIs), k.art.here("gilded", How::AsItIs)) else { return };
        let (t, c) = (now as f32, POWERS[f.god]);
        let (at, big) = (on(lay, own_mid(), HEAD), DISC * lay.k * 1.03);
        pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(big * 1.7), t * 0.22, light(if f.golden { GOLD } else { LIGHTS[f.god][1] }, 0.42));
        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * (1.5 + 0.05 * (t * 2.0).sin())), 0.0, light(LIGHTS[f.god][0], 0.75));
        pic(p, gods.id(), Rect::from_min_size(pos2(f.god as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)).shrink(1.0 / 2048.0), at, Vec2::splat(big), 0.0, Color32::WHITE);
        // How many spins are left, or that this is the last: it jumps as it changes.
        let r = lay.meter;
        let jump = 1.0 - out(over((k.clock - self.counted) as f32, 0.0, 0.42));
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.10), r.size() * vec2(1.18, 1.6), 0.0, ink(Color32::BLACK, 0.55));
        if let Some(plate) = k.art.here("plate", How::AsItIs) {
            plaque(p, plate.id(), r, r.height() * 0.095, Color32::WHITE);
        }
        pic(p, fx.id(), uv(bit::SOFT), r.center(), r.size() * vec2(0.95, 1.05), 0.0, light(if f.last { GOLD } else { LIGHTS[f.god][1] }, 0.16 + 0.60 * jump));
        if f.last {
            let high = self.gilt.fits("LAST", r.height() * 0.62, r.width() * 0.74) * (1.0 + 0.22 * jump);
            self.gilt.draw(p, &gilt, "LAST", r.center(), high, 0.0, Color32::WHITE);
        } else if let Some(numbers) = k.art.here("numbers", How::AsItIs) {
            k.glyphs.draw(p, &numbers, &f.left.to_string(), r.center(), r.height() * 0.80 * (1.0 + 0.34 * jump), Color32::WHITE, |_| (1.0, Vec2::ZERO, 1.0));
        }
        let words = if f.last { "SPIN" } else if f.left == 1 { "SPIN LEFT" } else { "SPINS LEFT" };
        self.under(p, &gilt, lay, 0, words);
        // Six little reels: what a god's done to each of them stays.
        let own = part(lay, LITTLE);
        let (gap, n) = (own.width() * 0.035, REELS as f32);
        let wide = (own.width() - gap * (n - 1.0)) / n;
        for i in 0..REELS {
            let r = Rect::from_min_size(pos2(own.left() + i as f32 * (wide + gap), own.top()), vec2(wide, own.height()));
            let round = CornerRadius::same((wide * 0.18) as u8);
            p.rect_filled(r, round, ink(Color32::BLACK, 0.62));
            let much = match f.god {
                THOR => f32::from(self.split.0 & 1 << i != 0),
                LOKI => f32::from(i < self.steps.0),
                _ => ((self.trees.0 + ROWS) as f32 / ROWS as f32 - i as f32).clamp(0.0, 1.0) * f32::from(i > 0),
            };
            if much > 0.0 {
                let full = Rect::from_min_size(r.min, vec2(r.width(), r.height() * much));
                p.rect_filled(full, round, mix(c, Color32::BLACK, 0.22));
                pic(p, fx.id(), uv(bit::SOFT), full.center(), full.size() * vec2(2.6, 1.5), 0.0, light(c, 0.42 + 0.10 * (t * 4.0 + i as f32).sin()));
                if f.god == THOR {
                    p.rect_filled(Rect::from_center_size(r.center(), vec2((2.0 * lay.k).max(1.0), r.height() * 0.86)), 0.0, NIGHT);
                }
            }
            p.rect_stroke(r, round, Stroke::new((2.0 * lay.k).max(1.0), ink(GOLD, if much > 0.0 { 1.0 } else { 0.45 })), StrokeKind::Inside);
        }
        self.under(p, &gilt, lay, 1, HOLDS[f.god]);
    }

    /// What's written under the plate and the little reels.
    fn under(&self, p: &Painter, gilt: &TextureHandle, lay: &Lay, i: usize, words: &str) {
        self.gilt.draw(p, gilt, words, on(lay, own_mid(), UNDER.0[i]), self.gilt.fits(words, UNDER.1 * lay.k, LITTLE.width() * lay.k), 0.0, Color32::WHITE);
    }

    /// Whoever's been called, on the terrace beside it.
    fn himself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (d, t) = (smooth(self.deep, 0.0, 1.0), now as f32);
        let foot = pos2(r.left() + r.width() * 0.50, r.bottom() - r.height() * 0.012);
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.02), r.size() * vec2(1.35, 1.08), 0.0, light(mix(SUN, FIRE, d), 0.20 + 0.03 * (t * 1.3).sin()));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.92, r.width() * 0.15), 0.0, ink(Color32::BLACK, 0.72));
        if !k.actor.draws(p, r, now, Color32::WHITE) {
            // (No film here: he stands still, but for his breath.)
            if let Some(s) = k.art.here("him", How::AsItIs) {
                let tall = r.height() * (1.0 + 0.006 * (t * 1.8).sin());
                pic(p, s.id(), Rect::from_min_size(pos2(self.god as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)), pos2(r.center().x, r.bottom() - tall / 2.0), vec2(r.width(), tall), 0.0, Color32::WHITE);
            }
        }
        // One goes and another comes in a light that stands there for a moment, in the colour of whoever's coming.
        if let Some((god, since)) = self.turn {
            let u = (now - since) as f32;
            let a = over(u, 0.0, 0.10) * (1.0 - over(u, 0.16, 0.55));
            let mid = pos2(foot.x, (r.top() + foot.y) / 2.0);
            pic(p, fx.id(), uv(bit::SOFT), mid, vec2(r.width() * (0.9 + 0.8 * u), r.height() * 1.5), 0.0, light(LIGHTS[god][1], a));
            pic(p, fx.id(), uv(bit::BAND), mid, vec2(r.height() * 1.7, r.width() * (1.15 - 0.9 * over(u, 0.12, 0.55))), std::f32::consts::FRAC_PI_2, light(mix(LIGHTS[god][1], Color32::WHITE, 0.55), a));
            pic(p, fx.id(), uv(bit::RING), foot, vec2(r.width() * (0.4 + 2.2 * u), r.width() * (0.4 + 2.2 * u) * 0.22), 0.0, light(LIGHTS[god][1], a));
        }
    }

    /// Its name: where there's more room for it, over the host or beside the crest.
    fn logo(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64, a: f32) {
        let (Some(him), Some(l)) = (lay.him, k.art.here("logo", How::AsItIs)) else { return };
        let (edge, top) = (lay.area.right() - 8.0, lay.area.top() + 6.0);
        let head = him.top() + him.height() * (PLACE.top / PLACE.him.y + 0.02);
        let rooms = [Rect::from_min_max(pos2(lay.frame.right() - 40.0 * lay.k, top), pos2(edge, head)), Rect::from_min_max(pos2(lay.frame.left() + 1560.0 * lay.k, top), pos2(edge, lay.frame.top() + 70.0 * lay.k))];
        let Some((room, size)) = rooms.into_iter().filter(|r| r.is_positive()).map(|r| (r, fits(vec2(1300.0, 773.0), r.size()))).max_by(|a, b| a.1.x.total_cmp(&b.1.x)) else { return };
        if size.x > 90.0 {
            crate::put::note("name", Rect::from_center_size(pos2(room.right() - size.x / 2.0, room.top() + size.y / 2.0), size), "");
            pic(p, l.id(), WHOLE, pos2(room.right() - size.x / 2.0, room.top() + size.y / 2.0 + 2.0 * (now as f32 * 0.9).sin()), size, 0.0, ink(Color32::WHITE, (1.0 - k.dark) * a));
        }
    }

    /// The machine, all of it but whoever stands beside it. (Without its crest and its beam, as the bridge comes: those are its lintel then.)
    fn machine(&self, k: &Kit, p: &Painter, lay: &Lay, whole: bool, now: f64) {
        self.ground(k, p, lay, now);
        self.symbols(k, p, lay, now);
        self.grove(k, p, lay, now);
        self.stone(k, p, lay, now);
        self.marks(k, p, lay, now);
        if let Some(fx) = k.art.here("fx", How::AsItIs) {
            let own = p.with_clip_rect(lay.reels.expand(4.0 * lay.k).intersect(p.clip_rect()));
            k.fx.draw(&own, fx.id(), Layer::Board, now);
            // (It lies a little under its frame: the shadow of that.)
            let r = lay.reels.expand(4.0 * lay.k);
            pic4(p, fx.id(), uv(bit::DOT).shrink2(uv(bit::DOT).size() * vec2(0.48, 0.48)), Rect::from_min_size(r.min, vec2(r.width(), r.height() * 0.07)), {
                let (a, b) = (ink(Color32::BLACK, 0.62), Color32::TRANSPARENT);
                [a, a, b, b]
            });
        }
        if let Some(f) = k.art.here("frame", How::AsItIs) {
            let top = if whole { 0.0 } else { BEAM / PLACE.frame.y };
            let r = Rect::from_min_max(pos2(lay.frame.left(), lay.frame.top() + lay.frame.height() * top), lay.frame.max);
            pic(p, f.id(), Rect::from_min_max(pos2(0.0, top), pos2(1.0, 1.0)), r.center(), r.size(), 0.0, mix(Color32::WHITE, Color32::from_rgb(255, 226, 196), smooth(self.deep, 0.0, 1.0)));
        }
        if whole {
            self.meters(k, p, lay, now, 1.0);
            self.band(k, p, lay, now);
        }
        match &self.feast {
            Some(f) => self.holds(k, p, lay, f, now),
            None => self.shields(k, p, lay, now),
        }
        // How many ways each sum goes.
        if let Some(gilt) = k.art.here("gilded", How::AsItIs) {
            for s in &self.tags {
                let t = (k.clock - s.since) as f32;
                let a = 1.0 - over(t, 0.55, SAID as f32);
                let at = s.at - vec2(0.0, lay.side() * rises(t));
                let wide = self.gilt.wide(&s.text, s.high);
                let plate = Rect::from_center_size(at, vec2(wide + s.high * 1.5, s.high * 1.9));
                if t > 0.16 && a > 0.3 {
                    crate::put::note("tag", plate, &s.text);
                }
                p.rect_filled(plate, CornerRadius::same((plate.height() / 2.0) as u8), ink(NIGHT, 0.78 * a * over(t, 0.0, 0.12)));
                self.gilt.draw(p, &gilt, &s.text, at, s.high * back(over(t, 0.0, 0.22)).max(0.05), 0.0, ink(Color32::WHITE, a));
            }
        }
    }
}

/// A plate like the band over the reels: gold round blue, its corners cut. As long and as tall as it's needed: only what's between its corners is drawn out.
pub(crate) fn plaque(p: &Painter, plate: TextureId, r: Rect, rim: f32, c: Color32) {
    // (In its picture: how big that is, a corner of it, and its gold.)
    const ALL: Vec2 = vec2(500.0, 226.0);
    const END: f32 = 96.0;
    const RIM: f32 = 33.0;
    let end = (END * rim / RIM).min(r.width() / 2.0).min(r.height() / 2.0);
    let (xs, ys) = ([r.left(), r.left() + end, r.right() - end, r.right()], [r.top(), r.top() + end, r.bottom() - end, r.bottom()]);
    let (us, vs) = ([0.0, END / ALL.x, 1.0 - END / ALL.x, 1.0], [0.0, END / ALL.y, 1.0 - END / ALL.y, 1.0]);
    let mut m = Mesh::with_texture(plate);
    for y in 0..3 {
        for x in 0..3 {
            m.add_rect_with_uv(Rect::from_min_max(pos2(xs[x], ys[y]), pos2(xs[x + 1], ys[y + 1])), Rect::from_min_max(pos2(us[x], vs[y]), pos2(us[x + 1], vs[y + 1])), c);
        }
    }
    p.add(Shape::mesh(m));
}

/// Down the middle of the panel.
fn own_mid() -> f32 {
    LITTLE.center().x
}

impl Scene for Asgard {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/asgard/numbers.json"),
        titles: include_str!("../assets/asgard/titles.json"),
        plate: None,
        letters: Some(("gilded", include_str!("../assets/asgard/gilded.json"))),
        signs: include_str!("../assets/asgard/signs.json"),
        signed: &SIGNS,
        gold: GOLD,
        night: NIGHT,
        lights: [GOLD, Color32::from_rgb(255, 176, 84), POWERS[LOKI], POWERS[THOR], SUN],
        sign: 0,
        asks: "Who sits at the head of the table? Each feast is worth the same.",
        home: "The feast came to",
    };
    const CAST: Cast = Cast {
        film: "him",
        pieces: include_str!("../assets/asgard/him.json"),
        // (Nobody goes over into anybody else: one goes, and another comes, in a flash.)
        moods: &[
            Mood { stands: "stands1", into: &[None, None, None], sways: 0.0 },
            Mood { stands: "stands2", into: &[None, None, None], sways: 0.0 },
            Mood { stands: "stands3", into: &[None, None, None], sways: 0.0 },
        ],
        acts: &[Act(&["cheers1", "cheers2", "cheers3"]), Act(&["acts1", "acts2", "acts3"])],
        joy: Some(CHEERS),
    };

    fn new() -> Asgard {
        // (Something to look at before the first spin.)
        let show = [6u8, 0, 4, 7, 2, 8, 5, 3, 1, 5, 0, 6, 9, 4, 7, 1, 3, 8, 2, 6, 5, 7, 0, 4];
        let twice = [1usize, 8, 14, 18, 22];
        let reels = Reels::new(REELS, ROWS, strip, |i| (show[i], if twice.contains(&i) { 2 } else { 1 }));
        let mut a = Asgard {
            reels,
            ways: (0, 0, -10.0),
            god: THOR,
            turn: None,
            called: None,
            lead: [1.0, 0.0, 0.0],
            stones: [0; 3],
            set: [[-10.0; STONES as usize]; 3],
            full: [-10.0; 3],
            kept: (0, 0),
            gem: None,
            steps: (0, -10.0),
            split: (0, [-10.0; REELS]),
            trees: (0, -10.0),
            grown: (0, 0),
            thunder: false,
            waits: [false; REELS],
            horns: 0,
            feast: None,
            asked: None,
            counted: -10.0,
            deep: 0.0,
            best: 0,
            sums: Vec::new(),
            tags: Vec::new(),
            pots: [Rolls::stands(0); 3],
            bet: 0,
            grew: [-10.0; 3],
            crossing: None,
            due: VecDeque::new(),
            light_at: None,
            gilt: Letters::read(include_str!("../assets/asgard/gilded.json")),
            brass: Letters::read(include_str!("../assets/asgard/letters.json")),
        };
        a.counts_ways(-10.0);
        a
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Asgard(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        let lay = Lay::of(area, &PLACE);
        match &self.crossing {
            // (What the spin before it won is told once we're back.)
            Some(c) if c.there() > 0.4 => Lay { sum: pos2(area.left() - 20_000.0, lay.sum.y), ..lay },
            _ => lay,
        }
    }

    fn sizes(&self, area: Rect) -> Lay {
        Lay::of(area, &PLACE)
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 1.04 * dots * 4.0) as u32).clamp(256, 2048);
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.06 * dots) as u32;
        let words = |high: f32| ((2048.0 * high * dots / 112.0) as u32).clamp(512, 2048);
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "plate", How::AsItIs, ((500.0 * 0.75 * lay.k * dots) as u32).clamp(160, 500)),
            a.pic(ctx, "gods", How::AsItIs, ((DISC * lay.k * 1.05 * 3.0 * dots) as u32).clamp(300, 1920)),
            a.pic(ctx, "gilded", How::AsItIs, words(62.0 * lay.k)),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.5 * dots) as u32).min(1300)),
            a.pic(ctx, "back", How::AsItIs, sky),
        ];
        // (The hall's there by the time it's seen, and so is the bridge: from when there's one stone missing.)
        if self.asked.is_some() || self.feast.is_some() || self.deep > 0.0 {
            a.pic(ctx, "night", How::AsItIs, sky);
        }
        if self.crossing.is_some() || self.stones.iter().map(|n| *n as u32).sum::<u32>() + 1 >= 3 * STONES as u32 {
            Crossing::pics(a, ctx, area);
        }
        if k.actor.filmless() {
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.6 * 3.0 * dots) as u32).min(2160));
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        self.light_at = None;
        if self.feast.take().is_some() || self.crossing.is_some() {
            house.music(Some("day"));
        }
        if let Some(c) = &mut self.crossing {
            c.goes(k.clock);
        }
        self.due.clear();
        for s in self.sums.drain(..) {
            k.unsay(&s);
        }
        self.tags.clear();
        (self.asked, self.gem, self.steps, self.split, self.trees, self.grown) = (None, None, (0, -10.0), (0, [-10.0; REELS]), (0, -10.0), (0, 0));
        (self.waits, self.horns, self.best) = ([false; REELS], 0, 0);
        self.remembers(k);
        if spun {
            self.reels.spins(k.clock, 0);
            self.counts_ways(k.clock);
            house.sound(Sound { name: "spin", loud: 0.80, pan: 0.0, cents: 0 });
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        self.reels.back(k.clock);
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        let feast = self.feast.is_some() || self.crossing.is_some();
        if feast {
            self.leaves(k, false, house);
        }
        self.light_at = Some(k.clock + if feast { 0.0 } else { SEEN });
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        self.settles(k, now, lay, house);
        let side = lay.side();
        match beat {
            Beat::Steps { reels } => {
                // He pulls his ribbon through them, and one after another they go as the first does.
                let n = *reels as usize;
                house.sound(Sound { name: "ribbon", loud: 0.85, pan: 0.3, cents: 0 });
                for j in 2..=n {
                    self.later(since + 0.60 + 0.12 * (j - 2) as f64, Due::Steps(j));
                }
                0.60 + 0.12 * (n - 2) as f32 + 0.16
            }
            Beat::Turn { left, last, split, linked, wild } => {
                banked(k);
                k.fresh();
                k.counts_from(k.paid);
                self.tags.clear();
                self.sums.clear();
                (self.gem, self.best, self.horns) = (None, 0, 0);
                if let Some(f) = &mut self.feast {
                    (f.left, f.last) = (*left, *last);
                }
                self.counted = since;
                self.split.0 = *split;
                self.reels.spins(since, 0);
                self.counts_ways(since);
                house.sound(Sound { name: "spin", loud: 0.66, pan: 0.0, cents: 0 });
                self.grown = (*linked, *wild);
                let (linked, wild) = (*linked as usize, *wild as usize);
                let mut long = 0.10;
                if linked > 1 {
                    // (Those that are in step already go on so, and one more joins them.)
                    self.reels.links(self.steps.0.min(linked));
                    if linked > self.steps.0 {
                        self.later(since + 0.20, Due::Steps(linked));
                        long = 0.34;
                    }
                }
                if wild > self.trees.0 {
                    let from = self.trees.0;
                    for (j, i) in (ROWS + from..ROWS + wild).enumerate() {
                        self.later(since + 0.14 + j as f64 * GROWS, Due::Tree(i));
                    }
                    long = 0.20 + (wild - from) as f32 * GROWS as f32;
                }
                if *last {
                    house.sound(Sound { name: "last", loud: 1.0, pan: 0.0, cents: 0 });
                    k.fx.flash(now, GOLD, 0.14, 0.35);
                }
                long
            }
            Beat::Reels { grid, of, linked } => {
                if self.feast.is_none() {
                    banked(k);
                    k.fresh();
                    k.counts_from(k.paid);
                    (self.tags, self.sums) = (Vec::new(), Vec::new());
                }
                let coming = ahead(next);
                self.gem = coming.stone;
                let at = self.paces(grid, *linked as usize, self.feast.is_none());
                let of: [u32; CELLS] = std::array::from_fn(|i| of[i] as u32);
                let quick = if self.feast.is_some() { 0.34 } else { 0.42 };
                let long = self.reels.stops(grid, Some(&of), since, |c| quick + at[c]);
                if coming.strikes == 0 && coming.rides && self.feast.is_none() {
                    house.sound(Sound { name: "wings", loud: 0.7, pan: 0.3, cents: 0 });
                }
                long
            }
            Beat::Rides { places, grid, of } => {
                if self.feast.is_some() {
                    // (Hers stand there already.)
                    for i in 0..CELLS {
                        let c = &mut self.reels.cells[i];
                        (c.sym, c.worth) = (grid[i], of[i] as u32);
                    }
                    self.counts_ways(since);
                    return 0.02;
                }
                let from = lay.him.filter(|_| k.comes(now)).map_or(lay.reels.right_center(), |r| r.min + r.size() * vec2(0.10, 0.30));
                k.flights.push(Flight { from, to: lay.at(ROWS), since, long: 0.26, arch: 0.7, what: Flies::Light(POWERS[FREYA]) });
                for i in ROWS..ROWS + *places as usize {
                    if grid[i] == TREE {
                        self.later(since + 0.16 + (i - ROWS) as f64 * GROWS, Due::Tree(i));
                    }
                }
                k.fx.flash(now, POWERS[FREYA], 0.18, 0.5);
                0.16 + *places as f32 * GROWS as f32 + 0.30
            }
            Beat::Wins { wins, at, paid } => {
                for i in each(*at) {
                    self.reels.cells[i].lit = Some(since + (i / ROWS) as f64 * 0.045);
                }
                (k.won, self.best) = (k.won + paid, *paid);
                k.chain += 1;
                self.tells(k, wins, lay);
                k.counts(k.paid + k.won, 0.35);
                let reels = wins.iter().map(|w| w.reels).max().unwrap_or(3) as usize;
                for j in 0..reels {
                    self.later(since + j as f64 * 0.055, Due::Plays("win", 0.50, climb(j)));
                }
                self.thunder = matches!(next.front(), Some(Beat::Strikes { .. }));
                let worth = *paid as f32 / 100.0;
                if worth >= 5.0 || reels == REELS {
                    k.fx.flash(now, GOLD, 0.14, 0.25);
                    k.fx.shake(now, 2.5 + worth.sqrt().min(6.0) * 0.5, 0.26);
                    house.sound(Sound { name: "slam", loud: 0.7, pan: 0.0, cents: 0 });
                }
                if worth >= 8.0 && !self.thunder {
                    k.glad(CHEERS, 0.45, now);
                }
                WINS + if self.thunder { 0.0 } else { 0.10 }
            }
            Beat::Strikes { reel, of, wins, paid } => {
                let c = *reel as usize;
                let x = lay.reels.left() + (c as f32 + 0.5) * lay.cell.x;
                let top = pos2(x, lay.reels.top());
                // Out of his hammer and down that reel; and if he's at it already, or couldn't be there, out of the sky.
                let first = k.did(0.20, now);
                let from = match lay.him.filter(|_| first) {
                    Some(r) => r.min + r.size() * vec2(0.13, 0.355),
                    None => pos2(x + lay.cell.x * if c % 2 == 0 { 0.8 } else { -0.8 }, lay.area.top() - 20.0),
                };
                k.fx.bolt(now, from, top, 5.0 * lay.k.max(0.4), POWERS[THOR], 0.34);
                k.fx.bolt(now, top, pos2(x, lay.reels.bottom()), 6.0 * lay.k.max(0.4), POWERS[THOR], 0.40);
                if first {
                    k.fx.strike(now, from, side * 0.5, POWERS[THOR]);
                }
                let n = k.chain;
                k.chain += 1;
                house.sound(Sound { name: "strike", loud: 1.0, pan: c as f32 / 5.0 * 0.8 - 0.4, cents: climb(n.saturating_sub(1)) / 2 });
                self.later(since + 0.05, Due::Splits(c, Box::new(*of)));
                k.won = k.won.saturating_sub(self.best) + paid;
                self.best = *paid;
                self.tells(k, wins, lay);
                k.counts(k.paid + k.won, 0.35);
                if matches!(next.front(), Some(Beat::Strikes { .. })) { STRIKES.0 } else { STRIKES.1 }
            }
            Beat::Stone { at, god, held, spare } => {
                let (i, god) = (*at as usize, *god as usize);
                self.gem = None;
                let j = if *spare > 0 { 2 } else { (held[god].max(1) - 1) as usize };
                let to = on(lay, DISCS[god].x, DISCS[god].y) + SETS[god][j] * DISC * lay.k;
                k.flights.push(Flight { from: self.gem_at(lay, i, since), to, since, long: 0.42, arch: 0.9, what: Flies::Symbol(STONE + god, 0.42) });
                house.sound(Sound { name: "gem", loud: 0.8, pan: (i / ROWS) as f32 / 5.0 * 0.8 - 0.4, cents: god as i32 * 200 });
                self.later(since + 0.42, Due::Set { god, held: *held, spare: *spare });
                if held[god] == STONES && *spare == 0 { 0.95 } else { 0.52 }
            }
            Beat::Horns { at } => {
                banked(k);
                0.40 + at.count_ones() as f32 * 0.28
            }
            Beat::Feast { golden, horns } => {
                banked(k);
                self.asked = Some((*golden, *horns));
                k.hush();
                k.say(SIGNS[0], lay.reels.center(), 1.2, GOLD);
                house.sound(Sound { name: "feast", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.flash(now, FIRE, 0.30, 0.5);
                k.fx.shake(now, 6.0, 0.6);
                f32::INFINITY
            }
            Beat::Sits { god, golden, spins } => {
                k.cards_down();
                let god = *god as usize;
                self.feast = Some(Feast { god, golden: *golden, left: *spins, of: *spins, last: false });
                (self.counted, self.asked, self.gem) = (since, None, None);
                (self.steps, self.split, self.trees, self.grown) = ((0, since), (0, [-10.0; REELS]), (0, since), (0, 0));
                self.calls(god, now, house);
                house.music(Some("night"));
                house.sound(Sound { name: "sits", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.flash(now, FIRE, 0.40, 0.7);
                1.30
            }
            Beat::Toast { at, left } => {
                for (j, i) in each(*at).enumerate() {
                    let since = since + 0.05 + j as f64 * 0.14;
                    self.reels.cells[i].struck = Some(since);
                    k.flights.push(Flight { from: lay.at(i), to: lay.meter.center(), since, long: 0.50, arch: 1.2, what: Flies::Symbol(HORN as usize, 0.8) });
                }
                k.say(&format!("+{}", at.count_ones()), lay.meter.center_top() - vec2(0.0, lay.cell.y * 0.16), 0.62, GOLD);
                self.later(since + 0.55, Due::Left(*left));
                house.sound(Sound { name: "toast", loud: 0.95, pan: 0.0, cents: 0 });
                0.62 + at.count_ones() as f32 * 0.14
            }
            Beat::Over { won } => {
                banked(k);
                if *won > 0 {
                    house.sound(Sound { name: "skal", loud: 0.95, pan: 0.0, cents: 0 });
                }
                0.85
            }
            Beat::Most => {
                banked(k);
                // (What a jackpot's grown by is on top of the most there is.)
                let extra = self.crossing.as_ref().map_or(0, Crossing::extra);
                k.paid = k.paid.min(RULES.most + extra);
                k.counts(k.paid, 0.1);
                0.4
            }
            Beat::Bridge => {
                banked(k);
                for god in 0..3 {
                    self.full[god] = since + god as f64 * 0.12;
                }
                // All fifteen go up to the crest, the gods' in turn; and with the last of them it rises.
                for j in 0..3 * STONES as usize {
                    self.later(since + FREES.0 + FREES.1 * j as f64, Due::Frees(j % 3));
                }
                let mut c = Crossing::new(since);
                let long = c.stands(k, now, lay, house);
                self.crossing = Some(c);
                long
            }
            Beat::Step { on, broke, step } => match &mut self.crossing {
                Some(c) => c.treads(k, *on as usize, *broke as usize, *step as usize, now, lay, house),
                None => 0.0,
            },
            Beat::Falls { from, paid } => match &mut self.crossing {
                Some(c) => c.falls(k, *from as usize, *paid, now, lay, house),
                None => 0.0,
            },
            Beat::Takes { step, jackpot, paid } => match &mut self.crossing {
                Some(c) => c.takes(k, *step as usize, *jackpot as usize, *paid, now, lay, house),
                None => 0.0,
            },
        }
    }

    fn does(&self, _k: &Kit, beat: &Beat) -> Option<Cue> {
        // Whoever's there winds up while the reels still run: a look at them tells that something's really coming. (And the thunder waits for the hammer: `goes_on`.)
        let power = |after, waited| Some(Cue { act: POWER, after, waited });
        let cheers = |after, waited| Some(Cue { act: CHEERS, after, waited });
        match beat {
            // (Loki's comes first of all: the reels turn on till he's snapped his fingers.)
            Beat::Steps { .. } => power(0.55, AWHILE),
            Beat::Turn { linked, .. } if *linked > 1 && *linked > self.grown.0 => power(0.20, 2.5 * BLINK),
            Beat::Turn { wild, .. } if *wild > self.grown.1 => power(0.14, 2.5 * BLINK),
            Beat::Rides { .. } if self.feast.is_none() => power(0.10, 2.5 * BLINK),
            Beat::Strikes { .. } => power(0.0, BLINK),
            Beat::Feast { .. } => cheers(0.75, MOMENT),
            Beat::Over { won } if *won > 0 => cheers(0.55, 0.0),
            _ => None,
        }
    }

    // (Two bolts in a row are of one swing.)
    fn same(&self, before: &Beat, beat: &Beat) -> bool {
        matches!((before, beat), (Beat::Strikes { .. }, Beat::Strikes { .. }))
    }

    fn held(&self, beat: &Beat) -> bool {
        matches!(beat, Beat::Steps { .. } | Beat::Turn { .. } | Beat::Rides { .. })
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Steps { .. } => 0.8,
            Beat::Reels { .. } => 1.2,
            Beat::Rides { .. } => if self.feast.is_some() { 0.02 } else { 0.6 },
            Beat::Wins { .. } => WINS,
            Beat::Strikes { .. } | Beat::Stone { .. } => STRIKES.0,
            Beat::Horns { .. } => 1.24,
            Beat::Sits { .. } => 1.30,
            Beat::Toast { .. } | Beat::Over { .. } => 0.8,
            Beat::Turn { .. } => 0.10,
            Beat::Most => 0.4,
            Beat::Feast { .. } | Beat::Bridge | Beat::Step { .. } | Beat::Falls { .. } | Beat::Takes { .. } => f32::INFINITY,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Wins { .. } if self.thunder => t >= d.long && !k.next_waits(0.0, now),
            Beat::Horns { at } => {
                let n = (t / 0.28) as u32;
                while d.step <= n && d.step < at.count_ones() {
                    if let Some(i) = each(*at).nth(d.step as usize) {
                        self.reels.cells[i].lit = Some(k.clock);
                        k.fx.add(Bit { at: lay.at(i), size: (side * 0.6, side * 2.6), born: now, life: 0.5, cell: bit::RING, c: FIRE, layer: Layer::Over, ..Default::default() });
                        k.fx.sparks(now, lay.at(i), 20, side * 6.0, side * 0.18, GOLD, 0.7, Layer::Over);
                        house.sound(Sound { name: "horn", loud: 1.0, pan: (i / ROWS) as f32 / 5.0 * 0.8 - 0.4, cents: climb(d.step as usize + 1) });
                    }
                    d.step += 1;
                }
                t >= d.long
            }
            Beat::Feast { .. } => {
                if d.step == 0 && k.called_out(t, 0.95, now) {
                    d.step = 1;
                    k.asks();
                }
                // (It's over once it's picked, and what comes of that has come.)
                k.answered() && more
            }
            Beat::Bridge | Beat::Step { .. } | Beat::Falls { .. } | Beat::Takes { .. } => match &mut self.crossing {
                Some(c) => c.goes_on(k, d.long, t, more, now, lay, house),
                None => true,
            },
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
        // What the feast came to has been seen: into the day again, while it's still dark round that. (And there are shields to press again.)
        if k.still && self.due.is_empty() && self.feast.take().is_some() {
            house.music(Some("day"));
        }
        let quiet = self.feast.is_none() && self.asked.is_none() && self.crossing.is_none();
        if (k.kept, k.play) != self.kept && quiet && self.due.is_empty() && k.still {
            self.remembers(k);
        }
        // Who's there is whoever's called; at a feast, whose it is.
        if quiet && self.turn.is_none() && (k.play as usize) < 3 && k.play as usize != self.god {
            self.calls(k.play as usize, now, house);
        }
        if self.called == Some(k.play as usize) && quiet {
            self.called = None;
        }
        if let Some((god, since)) = self.turn {
            let u = now - since;
            if u >= 0.11 && self.god != god {
                k.actor.becomes(god, now);
                self.god = god;
                if let Some(r) = lay.him {
                    let foot = pos2(r.center().x, r.bottom() - r.height() * 0.05);
                    for _ in 0..26 {
                        let (x, y, l) = {
                            let d = k.fx.dice();
                            (d.range(-0.4, 0.4), d.range(0.0, 0.9), d.range(0.5, 1.0))
                        };
                        k.fx.add(Bit { at: foot + vec2(x * r.width(), -y * r.height()), vel: vec2(x * 60.0, -r.height() * 0.35 * l), size: (r.width() * 0.05 * l, 1.0), born: now, life: 0.9 * l, cell: bit::SPARK, c: LIGHTS[god][1], layer: Layer::Over, ..Default::default() });
                    }
                }
            }
            if u > 0.6 {
                self.turn = None;
            }
        }
        for god in 0..3 {
            let want = if self.god == god { 1.0 } else { 0.0 };
            self.lead[god] += (want - self.lead[god]) * (1.0 - (-9.0 * dt).exp());
        }
        let want = if self.feast.is_some() { 1.0 } else { 0.0 };
        self.deep += (want - self.deep) * (1.0 - (-3.0 * dt).exp());
        if (want - self.deep).abs() < 0.002 {
            self.deep = want;
        }
        // The jackpots: they roll over to where they are, whoever's spin it was. Another bet has its own, at once.
        let to = prizes(k.bet, k.pots);
        for i in 0..3 {
            if self.bet != k.bet {
                self.pots[i] = Rolls::stands(to[i]);
            } else if self.pots[i].goes(to[i], now) {
                self.grew[i] = now;
            }
        }
        self.bet = k.bet;
        self.tags.retain(|s| clock - s.since < SAID);
        if let Some(c) = &mut self.crossing {
            if c.steps(k) {
                self.crossing = None;
                house.music(Some("day"));
            }
        }
        // Those that have come to stand are heard, and what's on them.
        for c in self.reels.lands(clock) {
            let pan = c as f32 / 5.0 * 0.8 - 0.4;
            self.counts_ways(clock);
            // (The more ways, the deeper it's felt.)
            house.sound(Sound { name: "land", loud: 0.55, pan, cents: c as i32 * 100 });
            for r in 0..ROWS {
                let i = c * ROWS + r;
                if self.stands_tree(i) {
                    continue;
                }
                let at = lay.at(i);
                match self.reels.cells[i].sym {
                    HORN => {
                        self.horns += 1;
                        house.sound(Sound { name: "horn", loud: 0.95, pan, cents: climb(self.horns - 1) });
                        k.fx.add(Bit { at, size: (side * 0.5, side * 2.2), born: now, life: 0.5, cell: bit::RING, c: FIRE, a: 0.95, layer: Layer::Board, ..Default::default() });
                        k.fx.sparks(now, at, 14, side * 4.0, side * 0.16, GOLD, 0.6, Layer::Board);
                        self.reels.cells[i].struck = Some(clock);
                    }
                    TREE => {
                        house.sound(Sound { name: "tree", loud: 0.75, pan, cents: climb(c) });
                        k.fx.add(Bit { at, size: (side * 0.5, side * 1.9), born: now, life: 0.45, cell: bit::RING, c: POWERS[FREYA], a: 0.9, layer: Layer::Board, ..Default::default() });
                        self.leaves_fly(k, now, at, side, 6);
                    }
                    _ => {}
                }
            }
            if self.waits.get(c + 1).copied().unwrap_or(false) {
                house.sound(Sound { name: "tease", loud: 0.85, pan: 0.0, cents: 0 });
            }
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, house: &mut dyn House) {
        let there = self.crossing.as_ref().map_or(0.0, Crossing::there);
        if there < 1.0 {
            self.backdrop(k, p, lay, hall, now);
        }
        if let Some(c) = &self.crossing {
            c.behind(k, p, lay, hall, now);
        }
        if there < 1.0 {
            // (As the bridge rises, all this goes down into the clouds.)
            let down = lay.area.height() * 1.25 * there * there;
            self.machine(k, p, &Lay { sum: lay.sum, ..lay.shaken(vec2(0.0, down), Vec2::ZERO) }, there <= 0.0, now);
        }
        // (What's called out over the reels is to be read: they step back for it.)
        let calls = match (&self.crossing, self.asked) {
            (Some(c), _) => over(c.rising(k.clock), 0.0, 0.25),
            (None, Some(_)) => 1.0,
            _ => 0.0,
        };
        if there <= 0.0 && calls > 0.0 {
            p.rect_filled(lay.reels.expand(4.0 * lay.k), 0.0, ink(NIGHT, 0.55 * calls));
        }
        self.himself(k, p, lay, now);
        self.logo(k, p, lay, now, 1.0 - there);
        if self.crossing.is_none() {
            self.tells_of(k, p, lay, house);
        } else if let Some(c) = &self.crossing {
            c.over(self, k, p, lay, now, house);
        }
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        let (golden, horns) = self.asked.unwrap_or((false, 3));
        if let (Some(g), Some(fx)) = (k.art.here("gods", How::AsItIs), k.art.here("fx", How::AsItIs)) {
            let size = (r.width() * 0.74).min(r.height() * 0.50);
            let at = pos2(r.center().x, r.top() + r.height() * 0.315 + 2.0 * (now as f32 * 1.4 + way as f32).sin() * s);
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(size * 1.5), 0.0, light(LIGHTS[way][0], (0.55 + 0.25 * hot) * a));
            pic(p, g.id(), Rect::from_min_size(pos2(way as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)).shrink(1.0 / 2048.0), at, Vec2::splat(size * (1.0 + 0.03 * hot)), 0.0, ink(Color32::WHITE, a));
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(222, 230, 248));
        let (on, count, lines) = on_card(r, z);
        if let Some(t) = k.art.here("gilded", How::AsItIs) {
            self.gilt.draw(p, &t, &GODS[way].to_uppercase(), on.center(), 36.0 * z, 0.0, ink(Color32::WHITE, a));
        }
        k.gives(p, &format!("{} spins", FEASTS[way].with(horns)), pos2(r.center().x, r.top() + r.height() * count), 47.0 * z, r.width() * 0.88, a);
        // (What stays there is what sets one god's feast apart: that's said, however small the page is.)
        says_on(p, r, z, count, &lines, [STAYS[way], if golden { "Golden: pairs all over the reels" } else { "Every horn there: one more spin" }], ink(soft, a), house);
        // How wild it is: as many horns of three.
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            for j in 0..3 {
                let at = pos2(r.center().x + (j as f32 - 1.0) * 42.0 * z, r.top() + r.height() * 0.925);
                pic(p, t.id(), sixteenth(HORN as usize), at, Vec2::splat(40.0 * z), 0.0, ink(if j <= way { Color32::WHITE } else { Color32::from_gray(80) }, a));
            }
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            pic(p, t.id(), sixteenth(PURSE), r.center(), fits(vec2(512.0, 512.0), r.size()), 0.03 * (now * 1.7).sin(), ink(Color32::WHITE, a));
        }
    }

    fn choices(&self, _k: &Kit, lay: &Lay) -> Option<Vec<Rect>> {
        self.crossing.as_ref().filter(|c| c.open()).map(|c| c.choices(lay))
    }

    fn button(&self, _k: &Kit) -> Option<(&'static str, usize)> {
        self.crossing.as_ref().filter(|c| c.open()).map(|_| ("Take it", 0))
    }

    fn presses(&self, _k: &Kit, lay: &Lay) -> Vec<Rect> {
        if self.feast.is_some() || self.asked.is_some() || self.crossing.is_some() {
            return Vec::new();
        }
        DISCS.iter().map(|c| Rect::from_center_size(on(lay, c.x, c.y), Vec2::splat(DISC * 0.98 * lay.k))).collect()
    }

    fn pressed(&mut self, k: &mut Kit, i: usize, now: f64, lay: &Lay, house: &mut dyn House) {
        if i != self.god || self.called.is_some_and(|c| c != i) {
            k.calls = Some(i as u8);
            self.called = Some(i);
        }
        let at = on(lay, DISCS[i].x, DISCS[i].y);
        k.fx.add(Bit { at, size: (DISC * lay.k * 0.7, DISC * lay.k * 1.5), born: now, life: 0.4, cell: bit::RING, c: LIGHTS[i][1], layer: Layer::Over, ..Default::default() });
        house.sound(Sound { name: "press", loud: 0.7, pan: -0.6, cents: i as i32 * 200 });
    }

    fn plaque(&self, k: &Kit, p: &Painter, r: Rect) -> bool {
        let (Some(plate), Some(fx)) = (k.art.here("plate", How::AsItIs), k.art.here("fx", How::AsItIs)) else { return false };
        // (Never so short that the ledge it stands on is more than it.)
        let r = Rect::from_center_size(r.center(), vec2(r.width().max(r.height() * 3.3), r.height()));
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.12), r.size() * vec2(1.22, 1.75), 0.0, ink(Color32::BLACK, 0.60));
        plaque(p, plate.id(), r, r.height() * 0.095, Color32::WHITE);
        true
    }

    fn seated(&self) -> bool {
        self.feast.is_some()
    }

    fn music(&self) -> &'static str {
        if self.crossing.is_some() {
            "walk"
        } else if self.feast.is_some() {
            "night"
        } else {
            "day"
        }
    }

    fn badge(&self, way: u8) -> usize {
        match way {
            0..=2 => STONE + way as usize,
            3 => HORN as usize,
            _ => HELMS,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "Press a shield, and its god comes to the reels.",
            "Every place that holds two symbols makes more ways.",
            "Fill all three shields, and the golden bridge stands.",
            "The jackpots grow with everybody's spins at this bet.",
            "Three horns call everybody to the table.",
            "Thor doubles. Loki copies. Freya turns reels wild.",
            "A fat jackpot is the time to walk on.",
            "Whichever shield you step on, two of the three hold.",
            "Freya's cat slept right through the last Grand.",
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_poker::casino::show::BETS;

    const PAGES: [Vec2; 6] = [vec2(1288.0, 816.0), vec2(1100.0, 620.0), vec2(1900.0, 900.0), vec2(1200.0, 900.0), vec2(640.0, 480.0), vec2(420.0, 700.0)];

    fn lay(size: Vec2) -> Lay {
        Lay::of(Rect::from_min_size(pos2(30.0, 20.0), size), &PLACE)
    }

    /// Whether there's one, two or four of it: whole in its place, in the very middle of it, and big enough to be told at a glance.
    #[test]
    fn it_lies_whole_in_its_place() {
        let sheet = image::load_from_memory(file("symbols").unwrap()).unwrap().into_rgba8();
        let n = sheet.width() as f32;
        for size in PAGES {
            let lay = lay(size);
            let hole = Rect::from_center_size(lay.at(5), lay.cell);
            for what in 0..=HORN {
                let r = sixteenth(what as usize);
                let (x0, y0, side) = ((r.left() * n).round() as u32, (r.top() * n).round() as u32, (r.width() * n).round() as u32);
                let (mut left, mut right, mut top, mut foot) = (side, 0, side, 0);
                for (x, y) in (0..side).flat_map(|y| (0..side).map(move |x| (x, y))) {
                    if sheet.get_pixel(x0 + x, y0 + y).0[3] > 60 {
                        (left, right, top, foot) = (left.min(x), right.max(x + 1), top.min(y), foot.max(y + 1));
                    }
                }
                assert!(right > left, "{what} isn't in the sheet");
                for many in if what == HORN { vec![1] } else { vec![1, 2, 4] } {
                    let (own, places) = lies(many);
                    assert_eq!(places.len(), many as usize);
                    let big = lay.side() * own;
                    let part = |v: u32| (v as f32 / side as f32 - 0.5) * big;
                    let all = places.iter().map(|o| hole.center() + *o * lay.side()).map(|at| Rect::from_min_max(at + vec2(part(left), part(top)), at + vec2(part(right), part(foot))));
                    let it = all.reduce(|a, b| a.union(b)).unwrap();
                    assert!((it.center() - hole.center()).abs().max_elem() < lay.side() * 0.015, "{size:?}: {many} of {what} aren't in the middle of their place");
                    assert!(it.width() < hole.width() * 0.99 && it.height() < hole.height() * 0.98, "{size:?}: {many} of {what} are bigger than their place: {it:?} in {hole:?}");
                    assert!((it.width() / hole.width()).max(it.height() / hole.height()) > 0.78, "{size:?}: {many} of {what} are too small to be told at a glance");
                }
            }
        }
    }

    /// Whatever's bet, and however long nobody's taken them: the three jackpots stand in their rooms, and can be read.
    #[test]
    fn the_jackpots_fit_their_meters() {
        let mut k = Kit::new(const { &Asgard::LOOK }, const { &Asgard::CAST });
        for bet in BETS {
            for spins in [0, 40, 2_500, 200_000] {
                (k.bet, k.pots) = (bet, [spins; 3]);
                for (i, n) in prizes(k.bet, k.pots).into_iter().enumerate() {
                    let (room, most) = ROOMS[i];
                    let text = commas(n);
                    let high = most.min(room.width() * FULL / k.glyphs.even(&text));
                    assert!(k.glyphs.even(&text) * high <= room.width() * 0.97 && high < room.height() * 1.05, "{text} doesn't fit");
                    assert!(high > most * 0.56, "{text} is too small beside its meter: {high} of {most}");
                }
            }
        }
    }

    /// All that's written on it can be, and is on its plate.
    #[test]
    fn its_words_can_be_written() {
        let s = Asgard::new();
        let mut words: Vec<String> = ["WAYS", "1 WAY", "46,656 WAYS", "THE GOLDEN BRIDGE", "IF IT HOLDS", "THE MAJOR, IF IT HOLDS", "THE GRAND, IF IT HOLDS", "TAKE THE MINI", "TAKE THE MAJOR", "TAKE THE GRAND", "TAKE IT HOME", "LAST"].map(String::from).to_vec();
        words.extend(GODS.iter().map(|g| g.to_uppercase()));
        words.extend((1..=pyr_poker::casino::show::asgard::STEPS).map(|n| format!("STEP {n} OF 12")));
        for w in &words {
            assert!(s.gilt.has(w) && s.brass.has(w), "not all of {w:?} can be written");
        }
        for w in HOLDS.into_iter().chain(["SPINS LEFT", "SPIN LEFT", "SPIN"]) {
            assert!(s.gilt.has(w) && s.gilt.fits(w, UNDER.1, LITTLE.width()) > 24.0, "{w} is too small on the panel");
        }
        // (The panel has them all one under the other, and clear of each other.)
        let heads = [PANEL.top(), HEAD - DISC * 0.515, HEAD + DISC * 0.515, PLACE.meter.top(), PLACE.meter.bottom(), UNDER.0[0] - UNDER.1 / 2.0, UNDER.0[0] + UNDER.1 / 2.0, LITTLE.top(), LITTLE.bottom(), UNDER.0[1] - UNDER.1 / 2.0, UNDER.0[1] + UNDER.1 / 2.0, PANEL.bottom()];
        assert!(heads.windows(2).all(|w| w[0] < w[1]), "{heads:?}");
        assert!(s.gilt.wide("THE GOLDEN BRIDGE", 47.0) < BAND.width() * 0.92);
        let signs: serde_json::Value = serde_json::from_str(Asgard::LOOK.signs).unwrap();
        assert_eq!(signs["rows"].as_array().unwrap().len(), SIGNS.len(), "a sign for each thing that's called out");
    }

    /// The three shields can be pressed on any page: each by itself, on their panel, and nowhere near the reels.
    #[test]
    fn a_god_can_be_called_on_any_page() {
        let k = Kit::new(const { &Asgard::LOOK }, const { &Asgard::CAST });
        for size in PAGES {
            let lay = lay(size);
            let all = Asgard::new().presses(&k, &lay);
            assert_eq!(all.len(), 3);
            for (i, r) in all.iter().enumerate() {
                assert!(part(&lay, PANEL).expand(1.0).contains_rect(*r), "{size:?}: shield {i} isn't on its panel");
                assert!(r.width() > 24.0 && !r.intersects(lay.reels), "{size:?}: shield {i}: {r:?}");
                assert!(all[i + 1..].iter().all(|o| !o.intersects(*r)), "{size:?}: shield {i} lies on another");
            }
        }
        // Each stone's in the gold round it.
        for at in SETS.iter().flatten() {
            assert!((at.length() - 0.425).abs() < 0.012, "{at:?} isn't on the shield's rim");
        }
    }
}
