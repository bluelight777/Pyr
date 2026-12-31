//! The Daily Grind, as it's seen: a desk with sixteen coasters that keeps what's on it, a blackboard with what each cup's worth, a clock that's what everything's multiplied by at night, his mother's
//! telephone, and somebody in a hood who hasn't slept since Tuesday.
//!
//! What it has in common with the other machines is in `kit.rs`. What's here is its own: the cups (they stay where they are, so they aren't the kit's falling symbols), what's round the desk, and what happens
//! in each of its beats.

use std::collections::VecDeque;

use egui::{Align2, Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::grind::{Beat, CELLS, Desk, GOLDEN, Places, RULES, SIDE, THERMOS, TRUCK, WEEK, hour, unpack};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{WHOLE, back, cover, goes, ink, light, mix, out, over, pic, pic4, quad, shines, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, uv};
use crate::kit::{BLINK, MOMENT, Cue, Doing, Flies, Flight, Kit, Lay, Look, Place, Scene, climb, fits, hash, sixteenth};
use crate::num::{Letters, commas};
use crate::slab::caps;
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "plate" => kept("grind/plate.webp"),
        "letters" => kept("grind/letters.webp"),
        // (On his blackboard, and in the brass.)
        "chalk" => kept("grind/chalk.webp"),
        "cut" => kept("grind/cut.webp"),
        "symbols" => kept("grind/symbols.webp"),
        "bits" => kept("grind/bits.webp"),
        "numbers" => kept("grind/numbers.webp"),
        "titles" => kept("grind/titles.webp"),
        "signs" => kept("grind/signs.webp"),
        "frame" => kept("grind/frame.webp"),
        "logo" => kept("grind/logo.webp"),
        "ways" => kept("grind/ways.webp"),
        "back" => kept("grind/back.webp"),
        "night" => kept("grind/night.webp"),
        "dawn" => kept("grind/dawn.webp"),
        "him" => kept("grind/him.webp"),
        _ => return None,
    })
}

/// Its film.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("grind/him.mp4"))
}

include!("../assets/grind/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 204, 84);
const MINT: Color32 = Color32::from_rgb(138, 222, 186);
const LAMP: Color32 = Color32::from_rgb(255, 196, 118);
const RED: Color32 = Color32::from_rgb(232, 44, 52);
const NAVY: Color32 = Color32::from_rgb(92, 124, 232);
const NIGHT: Color32 = Color32::from_rgb(30, 20, 18);
const CREAM: Color32 = Color32::from_rgb(255, 242, 222);
const CHALK: Color32 = Color32::from_rgb(238, 236, 226);
const COFFEE: Color32 = Color32::from_rgb(96, 52, 26);
const INK: Color32 = Color32::from_rgb(58, 40, 30);

/// The two lights of each cup, by its size (and of the golden mug and the thermos): what it's made with.
const GLOWS: [[Color32; 2]; 12] = [
    [CREAM, CREAM],
    [Color32::from_rgb(214, 160, 100), Color32::from_rgb(255, 236, 206)],
    [Color32::from_rgb(44, 150, 84), Color32::from_rgb(140, 232, 164)],
    [Color32::from_rgb(214, 28, 36), Color32::from_rgb(255, 116, 108)],
    [Color32::from_rgb(206, 138, 70), Color32::from_rgb(255, 214, 158)],
    [Color32::from_rgb(40, 116, 224), Color32::from_rgb(140, 204, 255)],
    [Color32::from_rgb(214, 104, 50), Color32::from_rgb(255, 178, 122)],
    [Color32::from_rgb(210, 96, 20), Color32::from_rgb(255, 168, 70)],
    [Color32::from_rgb(24, 158, 160), Color32::from_rgb(118, 240, 230)],
    [Color32::from_rgb(246, 172, 24), Color32::from_rgb(255, 226, 116)],
    [Color32::from_rgb(250, 176, 32), Color32::from_rgb(255, 232, 130)],
    [Color32::from_rgb(134, 154, 176), Color32::from_rgb(222, 236, 250)],
];

/// Where it steams from, if it does (parts of its picture, from its middle), by its size.
const STEAMS: [Option<(f32, f32)>; 12] = [None, Some((0.02, -0.24)), None, Some((-0.10, -0.30)), None, None, Some((-0.32, -0.28)), Some((-0.11, -0.42)), Some((-0.02, -0.46)), Some((0.03, -0.48)), None, None];

/// What there is in the sheet besides the cups (they come first, by their size, and then the golden mug and the thermos).
const MUG: usize = GOLDEN as usize - 1;
const FLASK: usize = THERMOS as usize - 1;
const ALARM: usize = 11;
const FIRE: usize = 12;
const ENVELOPE: usize = 13;
const HEART: usize = 14;
const COASTER: usize = 15;

/// The things round the desk, by their places in their own sheet.
const PHONE: usize = 0;
const RINGING: usize = 1;
const FACE: usize = 2;
const LEAF: usize = 3;
const CROSS: usize = 4;

/// What he does.
const CHEERS: usize = 0;
const PHONES: usize = 1;
const GULPS: usize = 2;

/// How big a cup's picture is, for its place; and how much smaller than that a coaster is (in dots of the frame's).
const CUP: f32 = 0.94;
const GAP: Vec2 = Vec2 { x: 26.0, y: 18.0 };

include!("../assets/grind/plate.rs");

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 2157.0, y: 1854.0 },
    window: Rect { min: Pos2 { x: 613.0, y: 380.0 }, max: Pos2 { x: 2007.0, y: 1672.0 } },
    cols: SIDE,
    rows: SIDE,
    sum: Pos2 { x: 1310.0, y: 1762.0 },
    // (The clock.)
    meter: Rect { min: Pos2 { x: 26.0, y: 14.0 }, max: Pos2 { x: 428.0, y: 416.0 } },
    him: Vec2 { x: 720.0, y: 1148.0 },
    top: 240.0,
    ends: 0.82,
    lap: 50.0,
    tall: 0.70,
    left: false,
};
/// The blackboard's slate, the brass label on the frame, and where the telephone stands (its middle, and how wide it is).
const SLATE: Rect = Rect { min: Pos2 { x: 37.0, y: 520.0 }, max: Pos2 { x: 441.0, y: 1770.0 } };
const LABEL: Rect = Rect { min: Pos2 { x: 1030.0, y: 218.0 }, max: Pos2 { x: 1590.0, y: 298.0 } };
const STANDS: (Pos2, f32) = (Pos2 { x: 1950.0, y: 92.0 }, 214.0);
/// A leaf of the calendar: how big it is, how far apart they are, and where the middle of them is.
const LEAVES: (Vec2, f32, Pos2) = (Vec2 { x: 146.0, y: 167.0 }, 158.0, Pos2 { x: 1310.0, y: 92.0 });

/// How each way through the night's said.
const WAYS: [(&str, &str); 3] = [("By the cup", "Pace yourself."), ("By the pot", "Sleep is for weekends."), ("By the bucket", "Is this legal?")];

/// How a cup comes to its place.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Comes {
    /// It's put down.
    Down,
    /// It's moved over, from there (in places).
    Along(Vec2),
}

/// It's on its way off the desk: since then, for so long, that way (in places); and whether it fades as it goes.
#[derive(Clone, Copy, Debug)]
struct Goes {
    since: f64,
    long: f32,
    into: Vec2,
    fades: bool,
}

/// One cup on the desk.
#[derive(Clone, Copy, Debug)]
struct Cup {
    size: u8,
    place: usize,
    how: Comes,
    since: f64,
    long: f32,
    /// It's been heard as it was put down.
    there: bool,
    /// It's just been made, or filled: since then.
    struck: Option<f64>,
    /// It's about to be paid: since then.
    lit: Option<f64>,
    goes: Option<Goes>,
}

impl Cup {
    fn stands(size: u8, place: usize) -> Cup {
        Cup { size, place, how: Comes::Down, since: -100.0, long: 0.1, there: true, struck: None, lit: None, goes: None }
    }
}

/// Overtime, while it's shown.
#[derive(Clone, Copy, Debug)]
struct Late {
    hot: bool,
    /// It's all been paid.
    done: bool,
}

/// The thermos goes round: from there, to those, since then.
#[derive(Clone, Debug)]
struct Pour {
    from: usize,
    to: Vec<usize>,
    since: f64,
}

/// A little heart on its way up.
#[derive(Clone, Copy, Debug)]
struct Love {
    at: Pos2,
    vel: Vec2,
    since: f64,
    long: f32,
    size: f32,
}

pub struct Grind {
    /// What's on his blackboard, and what's in the brass.
    chalk: Letters,
    cut: Letters,
    cups: Vec<Cup>,
    /// How many days of the week are done, and when each of them was crossed out.
    days: u8,
    crossed: [f64; WEEK as usize],
    /// (What was kept as that was looked up.)
    kept: (u64, u8),
    /// It was spun then, and a light runs over the places that are free till the cups come.
    spun: f64,
    runs: bool,
    night: Option<Late>,
    /// The time on the clock as it's shown, and as it's to be, in half hours (it goes round and round); what everything's multiplied by, and since when.
    time: f32,
    to: f32,
    hours: u32,
    struck: f64,
    /// How much of the night there is, as it's seen.
    deep: f32,
    /// The telephone rings, since then.
    rings: Option<f64>,
    pour: Option<Pour>,
    /// The golden mug on its way home: from there, since then.
    home: Option<(Pos2, f64)>,
    hearts: Vec<Love>,
    /// When something of that size was last made (the blackboard shows it).
    made: [f64; 12],
    /// When more than two of them were last one at once, and how many.
    triple: (f64, u32),
    /// It's payday: the cups on the desk are being paid.
    pays: bool,
    /// Friday night's asked about: how the clock runs.
    asked: bool,
    /// What the cups have been paid of this payday.
    given: u64,
    /// How many hours into the night the light is.
    into: f32,
    /// The game's been still, since then.
    still: Option<f64>,
}

fn each(at: Places) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |i| at >> i & 1 != 0)
}

/// Where a place is, in places across and down.
fn spot(i: usize) -> Vec2 {
    vec2((i / SIDE) as f32, (i % SIDE) as f32)
}

/// The middle of these.
fn middle(lay: &Lay, at: Places) -> Pos2 {
    let n = at.count_ones().max(1) as f32;
    (each(at).map(|i| lay.at(i).to_vec2()).fold(Vec2::ZERO, |a, b| a + b) / n).to_pos2()
}

/// A place in the frame's picture, on the page.
fn on(lay: &Lay, at: Pos2) -> Pos2 {
    lay.frame.min + at.to_vec2() * lay.k
}

fn part(lay: &Lay, r: Rect) -> Rect {
    Rect::from_min_max(on(lay, r.min), on(lay, r.max))
}

/// One of the eight in the sheet of what's round the desk.
fn eighth(i: usize) -> Rect {
    Rect::from_min_size(pos2((i % 4) as f32 / 4.0, (i / 4) as f32 / 2.0), vec2(0.25, 0.5)).shrink2(vec2(0.5 / 2048.0, 0.5 / 1024.0))
}

/// How big a cup's drawn; and the coaster it stands on.
fn cup(lay: &Lay) -> f32 {
    lay.side() * CUP
}

fn coaster(lay: &Lay, i: usize) -> Rect {
    Rect::from_center_size(lay.at(i), lay.cell - GAP * lay.k)
}

/// A time of day, in half hours from midnight on.
fn says(half: u32) -> String {
    let h = half / 2 % 24;
    format!("{}:{:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, half % 2 * 30, if h < 12 { "AM" } else { "PM" })
}

/// It's nine in the morning when there's nothing on the desk, and half an hour later for each cup: five o'clock when it's full.
fn by_day(cups: usize) -> f32 {
    18.0 + cups as f32
}

/// Half a turn round the clock's face is twelve half hours, and it begins at the top.
fn hand(turns: f32) -> Vec2 {
    let a = turns * std::f32::consts::TAU;
    vec2(a.sin(), -a.cos())
}

/// What the spin's won so far goes on what the round's paid.
fn banked(k: &mut Kit) {
    if k.won > 0 {
        k.banks(k.won, 0.15);
    }
    k.chain = 0;
}

impl Grind {
    /// What stands on the desk, or will in a moment.
    fn desk(&self) -> Desk {
        let mut desk = [0; CELLS];
        self.cups.iter().filter(|c| c.goes.is_none()).for_each(|c| desk[c.place] = c.size);
        desk
    }

    fn standing(&self) -> usize {
        self.cups.iter().filter(|c| c.goes.is_none()).count()
    }

    fn at(&mut self, i: usize) -> Option<&mut Cup> {
        self.cups.iter_mut().find(|c| c.place == i && c.goes.is_none())
    }

    /// The desk is that, whatever's been seen of it.
    fn settles(&mut self, desk: &Desk) {
        if self.desk() != *desk {
            self.cups.retain(|c| c.goes.is_some());
            self.cups.extend(desk.iter().enumerate().filter(|c| *c.1 != 0).map(|(i, c)| Cup::stands(*c, i)));
        }
    }

    /// The clock goes on to that time of day, always forwards. (The day's own hours are under 48; a night's come after them.)
    fn clock_on(&mut self, to: f32) {
        self.time = self.time.rem_euclid(48.0);
        self.to = if to < self.time - 0.5 { to + 48.0 } else { to };
    }

    /// As late as it is with what's on the desk: it's five o'clock when it's full.
    fn on_time(&mut self) {
        if self.night.is_none() {
            let there = self.cups.iter().filter(|c| c.goes.is_none() && c.there).count();
            self.to = (self.to / 48.0).floor() * 48.0 + by_day(there);
        }
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        pyr_poker::casino::show::grind::pack(&self.desk(), self.days)
    }

    /// The day's desk again, as it was kept for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = (k.kept, k.play);
        let (desk, days) = unpack(k.kept).unwrap_or(([0; CELLS], 0));
        if self.desk() != desk {
            // (Another bet, or another way to spin, has a desk of its own: it's laid out as I look at it.)
            self.cups.clear();
            let there = desk.iter().enumerate().filter(|c| *c.1 != 0);
            self.cups.extend(there.enumerate().map(|(n, (i, c))| Cup { since: k.clock + n as f64 * 0.018, long: 0.16, ..Cup::stands(*c, i) }));
        }
        if self.days != days {
            self.days = days;
            self.crossed = [-100.0; WEEK as usize];
        }
        self.clock_on(by_day(self.standing()));
    }

    /// It's day again.
    fn wakes(&mut self, k: &mut Kit, house: &mut dyn House) {
        if self.night.take().is_some() {
            house.music(Some("office"));
            k.actor.feels(0);
            self.hours = 1;
            self.days = u8::MAX;
            self.remembers(k);
        }
    }

    /// A cup's made there, or filled: with what's to be seen of it.
    fn pops(&mut self, k: &mut Kit, i: usize, size: u8, now: f64, lay: &Lay) {
        let (at, side, s) = (lay.at(i), lay.side(), size as f32);
        let glow = GLOWS[size as usize];
        k.fx.add(Bit { at, size: (side * 0.5, side * (1.5 + 0.12 * s)), born: now, life: 0.36 + 0.02 * s, cell: bit::RING, c: glow[1], a: 0.95, layer: Layer::Board, ..Default::default() });
        k.fx.add(Bit { at, size: (side * 1.9, side * 1.0), born: now, life: 0.32, cell: bit::SOFT, c: glow[1], a: 0.65, layer: Layer::Under, ..Default::default() });
        k.fx.sparks(now, at, 5 + size as usize * 3, side * (3.0 + 0.4 * s), side * 0.15, glow[1], 0.55, Layer::Board);
        // Some of it's spilt.
        for _ in 0..4 + size as usize {
            let a = k.fx.dice().range(-2.7, -0.45);
            let v = k.fx.dice().range(1.6, 3.6) * side;
            let big = k.fx.dice().range(0.05, 0.12) * side;
            k.fx.add(Bit { at: at - vec2(0.0, side * 0.15), vel: vec2(a.cos(), a.sin()) * v, fall: side * 13.0, size: (big, big * 0.5), born: now, life: 0.6, cell: bit::DOT, c: COFFEE, light: false, layer: Layer::Board, ..Default::default() });
        }
        self.steam(k, at - vec2(0.0, side * 0.2), side, 3, now);
    }

    fn steam(&self, k: &mut Kit, at: Pos2, side: f32, many: usize, now: f64) {
        for j in 0..many {
            let x = k.fx.dice().range(-0.22, 0.22);
            let up = k.fx.dice().range(0.5, 1.0);
            k.fx.add(Bit { at: at + vec2(x * side, 0.0), vel: vec2(x * side * 0.6, -side * up), drag: 1.6, size: (side * 0.20, side * 0.55), turn: j as f32 * 2.0, spin: x * 2.0, born: now, life: 0.8, cell: bit::SMOKE + (j % 3) as u8, c: CREAM, a: 0.20, light: false, layer: Layer::Board, ..Default::default() });
        }
    }

    fn loves(&mut self, k: &mut Kit, at: Pos2, side: f32, many: usize, from: f32) {
        for i in 0..many {
            // (One after another round the half above it, each a little out of line: left to chance alone, they crowded to one side.)
            let a = -std::f32::consts::PI * (i as f32 + 0.5 + k.fx.dice().range(-0.35, 0.35)) / many as f32;
            let dir = vec2(a.cos(), a.sin());
            let (v, late) = (k.fx.dice().range(0.7, 1.7) * side, k.fx.dice().range(0.0, 0.55));
            let (long, size) = (k.fx.dice().range(1.0, 1.6), k.fx.dice().range(0.20, 0.44) * side);
            self.hearts.push(Love { at: at + dir * from * side, vel: dir * v - vec2(0.0, 0.5 * side), since: k.clock + late as f64, long, size });
        }
    }

    /// Everything counts more now.
    fn strikes(&mut self, k: &mut Kit, hours: u32, now: f64, lay: &Lay, house: &mut dyn House) {
        (self.hours, self.struck) = (hours, k.clock);
        let (at, side) = (lay.meter.center(), lay.side());
        house.sound(Sound { name: "bong", loud: 0.95, pan: -0.5, cents: climb(hours.saturating_sub(2) as usize).min(1_900) });
        k.fx.add(Bit { at, size: (side * 1.2, side * 5.0), born: now, life: 0.7, cell: bit::RING, c: GOLD, a: 0.9, layer: Layer::Over, ..Default::default() });
        k.fx.sparks(now, at, 22, side * 5.0, side * 0.16, GOLD, 0.8, Layer::Over);
        k.fx.shake(now, 3.0, 0.25);
    }

    // ---------------------------------------------------------------- how it's drawn

    /// How much of each room there is: the night, and the dawn. (It's three in the morning till five, the sun's up by eight, and by ten it's a day like any other.)
    fn rooms(&self) -> (f32, f32) {
        ((1.0 - smooth(self.into, 4.5, 6.5)) * self.deep, (1.0 - smooth(self.into, 8.0, 10.5)) * self.deep)
    }

    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let area = lay.area;
        let (night, dawn) = self.rooms();
        let (Some(fx), Some(day)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let r = Rect::from_center_size(area.center(), area.size() * 1.03).translate(hall + vec2((now * 0.10).sin() as f32 * area.width() * 0.005, (now * 0.08).cos() as f32 * area.height() * 0.004));
        let uv_ = cover(vec2(16.0, 9.0), r, (0.5, 0.5));
        if dawn < 1.0 {
            pic(p, day.id(), uv_, r.center(), r.size(), 0.0, Color32::WHITE);
        }
        if let Some(t) = k.art.here("dawn", How::AsItIs).filter(|_| dawn > 0.0 && night < 1.0) {
            pic(p, t.id(), uv_, r.center(), r.size(), 0.0, ink(Color32::WHITE, dawn));
        }
        if let Some(t) = k.art.here("night", How::AsItIs).filter(|_| night > 0.0) {
            pic(p, t.id(), uv_, r.center(), r.size(), 0.0, ink(Color32::WHITE, night));
        }
        // It's a little darker behind the desk, so that what's on it is what's looked at.
        pic(p, fx.id(), uv(bit::SOFT), lay.frame.center(), lay.frame.size() * vec2(1.5, 1.5), 0.0, ink(NIGHT, 0.34 - 0.10 * night));
        // Dust in the light of day; at night it's the lamp's.
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..34u64 {
            let t = (now * (0.010 + 0.016 * hash(i, 1) as f64) + hash(i, 2) as f64).fract() as f32;
            let x = area.left() + area.width() * (hash(i, 3) + 0.05 * ((now * 0.23) as f32 + i as f32).sin() + 0.06 * t);
            let y = area.bottom() - area.height() * (0.08 + 0.95 * t);
            let a = (0.5 + 0.5 * ((now * 0.8) as f32 + i as f32 * 2.1).sin()) * (t * 6.0).min(1.0) * (1.0 - t).min(0.4) * 1.3;
            quad(&mut m, uv(bit::SOFT), pos2(x, y), Vec2::splat(area.height() * (0.006 + 0.012 * hash(i, 4))), 0.0, light(mix(CREAM, LAMP, night), a * (0.55 - 0.15 * night)));
        }
        p.add(Shape::mesh(m));
    }

    /// The desk, the coasters, and the cups on them.
    fn reels(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(white)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        let (r, clock) = (lay.reels, k.clock);
        let (night, _) = self.rooms();
        let dot = Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO);
        let ground = r.expand2(vec2(14.0, 14.0) * lay.k);
        pic4(p, fx.id(), dot, ground, [Color32::from_rgb(72, 44, 30), Color32::from_rgb(72, 44, 30), Color32::from_rgb(44, 26, 18), Color32::from_rgb(44, 26, 18)]);
        let clip = p.with_clip_rect(ground.intersect(p.clip_rect()));
        // The coasters; the light that runs over those that are free; and those a cup's on its way to.
        let mut mats = Mesh::with_texture(syms.id());
        let mut under = Mesh::with_texture(fx.id());
        let shade = mix(Color32::from_rgb(222, 212, 206), Color32::from_rgb(150, 142, 170), night);
        for i in 0..CELLS {
            let c = coaster(lay, i);
            quad(&mut under, uv(bit::SOFT), c.center() + vec2(0.0, c.height() * 0.06), c.size() * 1.32, 0.0, ink(Color32::BLACK, 0.55));
            quad(&mut mats, sixteenth(COASTER), c.center(), c.size(), 0.0, shade);
        }
        clip.add(Shape::mesh(std::mem::replace(&mut under, Mesh::with_texture(fx.id()))));
        clip.add(Shape::mesh(mats));
        let mut glows = Mesh::with_texture(fx.id());
        let glow = |m: &mut Mesh, i: usize, c: Color32, a: f32| {
            let r = coaster(lay, i);
            quad(m, uv(bit::SOFT), r.center(), r.size() * 1.75, 0.0, light(c, a));
        };
        if self.runs {
            let free: Vec<usize> = (0..CELLS).filter(|i| !self.cups.iter().any(|c| c.place == *i && c.there)).collect();
            let beat = (clock - self.spun).max(0.0) / 0.045;
            for back in 0..4u64 {
                if let Some(n) = (beat as u64).checked_sub(back).filter(|_| !free.is_empty()) {
                    let on = free[(hash(n, 90 + (self.spun * 7.0) as u64) * free.len() as f32) as usize % free.len()];
                    glow(&mut glows, on, GOLD, 0.75 * 0.55f32.powi(back as i32));
                }
            }
        }
        for c in self.cups.iter().filter(|c| c.how == Comes::Down && c.goes.is_none()) {
            let t = (clock - c.since) as f32;
            if (-0.09..c.long).contains(&t) {
                glow(&mut glows, c.place, GLOWS[c.size as usize][1], 0.7 * smooth(t, -0.09, 0.0));
            }
        }
        // (It's paid by the hour: each hour that strikes goes over all of them.)
        let hour_ = (clock - self.struck) as f32;
        if self.night.is_some() && hour_ < 0.9 {
            for c in &self.cups {
                glow(&mut glows, c.place, GOLD, 0.55 * smooth(hour_, 0.0, 0.08) * (1.0 - smooth(hour_, 0.15, 0.9)));
            }
        }
        clip.add(Shape::mesh(glows));
        // The beam's shade on them.
        let top = Rect::from_min_size(ground.min, vec2(ground.width(), r.height() * 0.06));
        pic4(&clip, fx.id(), dot, top, [ink(Color32::BLACK, 0.55), ink(Color32::BLACK, 0.55), Color32::TRANSPARENT, Color32::TRANSPARENT]);
        k.fx.draw(&clip, fx.id(), Layer::Under, now);

        // The cups, the far ones first.
        let (mut all, mut whites, mut steam) = (Mesh::with_texture(syms.id()), Mesh::with_texture(white.id()), Mesh::with_texture(fx.id()));
        let mut order: Vec<&Cup> = self.cups.iter().filter(|c| clock >= c.since || c.how != Comes::Down).collect();
        order.sort_by_key(|c| (c.goes.is_some(), c.place % SIDE, c.place / SIDE));
        let s = cup(lay);
        for c in order {
            let (t, i) = ((clock - c.since) as f32, c.place);
            let (mut off, mut big, mut squash, mut turn, mut a, mut bright) = (Vec2::ZERO, 1.0f32, Vec2::splat(1.0), 0.0f32, 1.0f32, 0.0f32);
            // (How far it is over its place.)
            let high: f32;
            let u = over(t, 0.0, c.long);
            match c.how {
                Comes::Down => {
                    let e = u * u;
                    high = 1.0 - e;
                    big *= 1.0 + 0.34 * high;
                    off.y -= 0.24 * high;
                    a = over(u, 0.0, 0.3);
                    let after = t - c.long;
                    if after > 0.0 && after < 0.30 {
                        let q = 0.13 * (after * 22.0).cos() * (1.0 - after / 0.30);
                        squash = vec2(1.0 + q * 0.7, 1.0 - q);
                    }
                }
                Comes::Along(from) => {
                    let e = smooth(u, 0.0, 1.0);
                    off += from * (1.0 - e);
                    // (Leaning back as it sets off, and forward as it stops.)
                    turn = 0.16 * from.x.signum() * from.length().min(1.0) * (u * std::f32::consts::TAU).sin() * (1.0 - u);
                    high = 0.25 * (u * std::f32::consts::PI).sin();
                }
            }
            if let Some(since) = c.struck {
                let t = (clock - since) as f32;
                big *= 1.0 + 0.50 * (1.0 - back(over(t, 0.0, 0.30)));
                bright = 0.92 * (1.0 - over(t, 0.02, 0.17));
            }
            if let Some(since) = c.lit {
                let u = over((clock - since) as f32, 0.0, 0.11);
                off.y -= 0.16 * (u * std::f32::consts::FRAC_PI_2).sin();
                big *= 1.0 + 0.14 * u;
                bright = bright.max(0.8 * u);
            }
            if let Some(g) = c.goes {
                let u = over((clock - g.since) as f32, 0.0, g.long);
                off += g.into * (u * u);
                if g.fades {
                    a *= 1.0 - u;
                } else {
                    big *= 1.0 - 0.10 * u;
                    bright = bright.max(0.5 * u * u);
                }
            }
            // They wait for each other: a little wave goes through them as it's spun.
            let wave = over((clock - self.spun) as f32 - spot(i).x * 0.030 - spot(i).y * 0.012, 0.0, 0.20);
            if wave > 0.0 && wave < 1.0 && c.goes.is_none() {
                off.y -= 0.07 * (wave * std::f32::consts::PI).sin();
            }
            if c.size == TRUCK && c.goes.is_none() && high <= 0.0 {
                // (Its engine's running.)
                off.y += 0.006 * (now as f32 * 31.0).sin();
                turn += 0.006 * (now as f32 * 27.0).cos();
            }
            let at = lay.at(i) + off * lay.cell;
            let size = squash * s * big;
            let at = at + vec2(0.0, s * (1.0 - squash.y) * 0.42);
            let foot = lay.at(i) + vec2(off.x * lay.cell.x, (off.y + 0.24 * high.min(1.0)) * lay.cell.y);
            quad(&mut under, uv(bit::SOFT), foot + vec2(s * 0.02, s * (0.34 + 0.05 * high)), vec2(s * (1.02 + 0.2 * high), s * 0.40), 0.0, ink(Color32::BLACK, 0.62 * a * (1.0 - 0.5 * high)));
            if c.size >= 8 && c.goes.is_none() {
                let b = 0.8 + 0.2 * (now as f32 * 2.0 + i as f32).sin();
                quad(&mut under, uv(bit::SOFT), at, Vec2::splat(s * 1.7), 0.0, light(GLOWS[c.size as usize][1], 0.34 * b * a));
            }
            let sheet = sixteenth(c.size as usize - 1);
            quad(&mut all, sheet, at, size, turn, ink(Color32::WHITE, a));
            // Now and then one of them catches the light.
            let gleam = ((now * 0.13 + hash(i as u64, 40) as f64).fract() as f32 - 0.94) / 0.06;
            if gleam > 0.0 && c.goes.is_none() {
                bright = bright.max(0.13 * (gleam * std::f32::consts::PI).sin());
            }
            if bright > 0.0 {
                shines(&mut all, &mut whites, sheet, at, size, turn, bright * a);
            }
            if let Some((x, y)) = STEAMS[c.size as usize].filter(|_| c.goes.is_none() && u >= 1.0) {
                for j in 0..2u64 {
                    let t = (now * 0.30 + hash(i as u64, 50 + j) as f64 + j as f64 * 0.5).fract() as f32;
                    let sway = 0.05 * (now as f32 * 1.3 + i as f32 * 1.7 + t * 5.0).sin();
                    let a = (t * std::f32::consts::PI).sin() * 0.30;
                    quad(&mut steam, uv(bit::WISP), at + vec2(x + sway, y - 0.26 * t) * s, vec2(0.17, 0.32) * s * (0.7 + 0.6 * t), 0.5 * sway, light(CREAM, a));
                }
            }
        }
        for (at, sym, since) in &k.ghosts {
            let u = over((now - since) as f32, 0.0, 0.17);
            goes(&mut all, sixteenth(*sym), *at, Vec2::splat(s * (1.10 + 0.45 * out(u))), 0.0, 1.0 - u);
        }
        for m in [under, all, whites, steam] {
            if !m.is_empty() {
                clip.add(Shape::mesh(m));
            }
        }
        k.fx.draw(&clip, fx.id(), Layer::Board, now);
    }

    /// The thermos goes from one to the next, and fills them up.
    fn pours(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(pour) = &self.pour else { return };
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (t, s) = ((k.clock - pour.since) as f32, cup(lay));
        let from = lay.at(pour.from);
        // (Where it is over each of them; it leans to pour, and up again to go on.)
        let over_ = |i: usize| lay.at(i) + vec2(-0.40, -0.52) * s;
        let n = pour.to.len();
        let k_ = ((t - LIFT) / FILL).max(0.0);
        let on_ = (k_ as usize).min(n.saturating_sub(1));
        let u = if n == 0 { 0.0 } else { k_ - on_ as f32 };
        let (at, lean) = if t < LIFT || n == 0 {
            let to = if n == 0 { from - vec2(0.0, 0.3 * s) } else { over_(pour.to[0]) };
            (from.lerp(to, smooth(t, 0.0, LIFT)), 0.0)
        } else {
            let here = over_(pour.to[on_]);
            let at = if on_ + 1 < n { here.lerp(over_(pour.to[on_ + 1]), smooth(u, 0.72, 1.0)) } else { here };
            (at, smooth(u, 0.0, 0.22) * (1.0 - smooth(u, 0.70, 0.95)))
        };
        let turn = 1.72 * lean + 0.05 * (now as f32 * 30.0).sin() * (1.0 - lean) * f32::from(n == 0);
        pic(p, fx.id(), uv(bit::SOFT), at + vec2(0.05, 0.5) * s, vec2(0.9, 0.34) * s, 0.0, ink(Color32::BLACK, 0.35));
        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(s * 1.9), 0.0, light(GLOWS[THERMOS as usize][1], 0.40));
        if n > 0 && lean > 0.55 {
            // What runs out of it, into the cup.
            let mouth = vec2(0.283, -0.383) * s * 0.96;
            let (sin, cos) = turn.sin_cos();
            let from = at + vec2(mouth.x * cos - mouth.y * sin, mouth.x * sin + mouth.y * cos);
            let to = lay.at(pour.to[on_]) + vec2(-0.03, -0.06) * s;
            let thick = s * 0.055 * smooth(lean, 0.55, 0.95);
            let bend = from + vec2(0.05 * s, 0.10 * s);
            let end = pos2(to.x + 0.01 * s * (now as f32 * 40.0).sin(), to.y);
            for (wide, c) in [(1.0, COFFEE), (0.42, Color32::from_rgb(196, 122, 66))] {
                p.add(Shape::line(vec![from, bend, pos2((bend.x + end.x) / 2.0, (bend.y + end.y) / 2.0), end], Stroke::new((thick * wide).max(1.0), c)));
            }
        }
        pic(p, syms.id(), sixteenth(FLASK), at, Vec2::splat(s * 0.96), turn, Color32::WHITE);
    }

    /// The clock, and what everything's multiplied by at night.
    fn clock(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(bits)) = (k.art.here("fx", How::AsItIs), k.art.here("bits", How::AsItIs)) else { return };
        let (at, big) = (lay.meter.center(), lay.meter.width());
        let t = (k.clock - self.struck) as f32;
        let hit = if self.night.is_some() { 1.0 - over(t, 0.0, 0.5) } else { 0.0 };
        let shiver = vec2((t * 70.0).sin(), (t * 83.0).cos()) * hit * hit * big * 0.012;
        let at = at + shiver;
        pic(p, fx.id(), uv(bit::SOFT), at + vec2(0.0, big * 0.05), Vec2::splat(big * 1.45), 0.0, ink(Color32::BLACK, 0.55));
        if self.night.is_some() {
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 2.0), 0.0, light(GOLD, (0.24 + 0.05 * (now as f32 * 2.2).sin() + 0.7 * hit) * self.deep));
        }
        pic(p, bits.id(), eighth(FACE), at, Vec2::splat(big), 0.0, mix(Color32::WHITE, Color32::from_rgb(255, 236, 206), self.deep));
        // Its hands: the hours, the minutes, and a thin red one that never stops.
        let face = big * 0.36;
        let finger = |turns: f32, long: f32, wide: f32, c: Color32| {
            let d = hand(turns);
            let n = vec2(-d.y, d.x) * wide * 0.5;
            let (foot, tip) = (at - d * long * 0.16, at + d * long);
            p.add(Shape::convex_polygon(vec![foot + n, tip + n * 0.45, tip - n * 0.45, foot - n], c, Stroke::NONE));
        };
        let shade = vec2(0.0, big * 0.010);
        for (turns, long, wide) in [(self.time / 24.0, face * 0.60, big * 0.046), (self.time / 2.0, face * 0.90, big * 0.034)] {
            let d = hand(turns);
            let n = vec2(-d.y, d.x) * wide * 0.5;
            let (foot, tip) = (at - d * long * 0.16 + shade, at + d * long + shade);
            p.add(Shape::convex_polygon(vec![foot + n, tip + n * 0.45, tip - n * 0.45, foot - n], ink(INK, 0.22), Stroke::NONE));
            finger(turns, long, wide, INK);
        }
        let tick = (now % 60.0) as f32;
        let tick = tick.floor() + back(over(tick.fract(), 0.0, 0.16));
        finger(tick / 60.0, face * 0.94, big * 0.012, RED);
        p.circle_filled(at, big * 0.030, INK);
        p.circle_filled(at, big * 0.014, GOLD);
        // What time that is.
        let half = self.time.round().rem_euclid(48.0) as u32;
        let plate = Rect::from_center_size(at + vec2(0.0, big * if self.night.is_some() { -0.165 } else { 0.185 }), vec2(big * 0.34, big * 0.095));
        let (text, high) = (says(half), plate.height() * 0.58);
        let plate = Rect::from_center_size(plate.center(), vec2(k.wide(&text, high) + plate.height() * 0.9, plate.height()));
        p.rect_filled(plate, CornerRadius::same((plate.height() * 0.32) as u8), ink(NIGHT, 0.86));
        k.painted(p, &text, plate, high, 1.0);
        if self.night.is_some() && self.hours > 0 && self.deep > 0.2 {
            let text = format!("x{}", self.hours);
            let high = big * if self.hours >= 10 { 0.38 } else { 0.44 } * (1.0 + 0.8 * (1.0 - back(over(t, 0.0, 0.42)))) * over(self.deep, 0.2, 0.8);
            let at = at + vec2(0.0, big * 0.27);
            pic(p, fx.id(), uv(bit::SOFT), at, vec2(k.glyphs.wide(&text, high) * 1.8, high * 2.0), 0.0, ink(NIGHT, 0.85));
            k.number(p, &text, at, high, 1.0);
        }
    }

    /// The five days on the beam: which are done, and which it is.
    fn calendar(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64, house: &dyn House) {
        let (Some(fx), Some(bits)) = (k.art.here("fx", How::AsItIs), k.art.here("bits", How::AsItIs)) else { return };
        let (night, _) = self.rooms();
        for i in 0..WEEK as usize {
            let (size, apart, mid) = LEAVES;
            let at = on(lay, mid + vec2((i as f32 - 2.0) * apart, 0.0));
            let r = Rect::from_center_size(at, size * lay.k);
            // (A night's always Friday's, whichever day it was bought on.)
            let days = if self.night.is_some() { WEEK as usize - 1 } else { (self.days as usize).min(WEEK as usize) };
            let done = i < days;
            let today = !done && i == self.days as usize && self.night.is_none();
            let friday = i + 1 == WEEK as usize;
            let t = if self.night.is_some() { 9.0 } else { (k.clock - self.crossed[i]) as f32 };
            let sway = 0.012 * (now as f32 * 1.1 + i as f32 * 1.9).sin() + if done { 0.10 * (t * 18.0).sin() * (1.0 - over(t, 0.0, 0.6)) } else { 0.0 };
            pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.10), r.size() * vec2(1.4, 1.3), 0.0, ink(Color32::BLACK, 0.45));
            if today || (friday && self.night.is_some()) {
                let a = 0.55 + 0.18 * (now as f32 * 2.6).sin();
                pic(p, fx.id(), uv(bit::SOFT), r.center(), r.size() * 2.0, 0.0, light(if friday { GOLD } else { MINT }, a));
            }
            let dim = if done || today || (friday && self.night.is_some()) { Color32::WHITE } else { Color32::from_gray(206) };
            let dim = mix(dim, Color32::from_rgb(188, 184, 220), night * 0.6);
            // (The picture's a little narrower than it's high: it's square in its sheet.)
            pic(p, bits.id(), eighth(LEAF), r.center(), Vec2::splat(r.height() * 512.0 / 504.0), sway, dim);
            let c = if friday { Color32::from_rgb(206, 92, 14) } else { INK };
            let high = r.height() * if today { 0.60 } else { 0.52 };
            p.text(r.center() + vec2(0.0, r.height() * 0.125), Align2::CENTER_CENTER, ["M", "T", "W", "T", "F"][i], house.font(high, true), ink(c, if done { 0.55 } else { 1.0 }));
            if done {
                let pop = 1.0 + 1.1 * (1.0 - back(over(t, 0.0, 0.26)));
                pic(p, bits.id(), eighth(CROSS), r.center() + vec2(0.0, r.height() * 0.12), Vec2::splat(r.width() * 0.98 * pop), 0.05 * (i as f32 * 2.3).sin(), ink(Color32::WHITE, 0.94 * over(t, 0.0, 0.08)));
            }
        }
    }

    fn telephone(&self, k: &Kit, p: &Painter, lay: &Lay) {
        let (Some(fx), Some(bits)) = (k.art.here("fx", How::AsItIs), k.art.here("bits", How::AsItIs)) else { return };
        let (at, wide) = (on(lay, STANDS.0), STANDS.1 * lay.k);
        let (night, _) = self.rooms();
        let t = self.rings.map_or(-1.0, |s| (k.clock - s) as f32);
        let rings = t >= 0.0 && (t * 1.9).fract() < 0.72;
        let shake = if rings { vec2((t * 88.0).sin(), (t * 71.0).cos() * 0.5) * wide * 0.022 } else { Vec2::ZERO };
        pic(p, fx.id(), uv(bit::SOFT), at + vec2(0.0, wide * 0.36), vec2(wide * 1.2, wide * 0.24), 0.0, ink(Color32::BLACK, 0.6));
        if t >= 0.0 {
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(wide * 2.6), 0.0, light(Color32::from_rgb(255, 120, 180), if rings { 0.75 } else { 0.35 }));
        }
        let big = wide * if rings { 1.16 } else { 1.0 };
        let turn = if rings { 0.05 * (t * 79.0).sin() } else { 0.0 };
        pic(p, bits.id(), eighth(if rings { RINGING } else { PHONE }), at + shake, Vec2::splat(big), turn, mix(Color32::WHITE, Color32::from_rgb(178, 184, 226), night * 0.6));
    }

    /// What making one of each pays.
    fn blackboard(&self, k: &Kit, p: &Painter, lay: &Lay) {
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let r = part(lay, SLATE).shrink2(vec2(14.0, 10.0) * lay.k);
        let (w, h) = (r.width(), r.height());
        let Some(chalk) = k.art.here("chalk", How::AsItIs) else { return };
        // (Its middle there, or its right end.)
        let text = |at: Pos2, ends: bool, s: &str, high: f32, room: f32, c: Color32| {
            let s = caps(s);
            let high = self.chalk.fits(&s, high, room);
            self.chalk.draw(p, &chalk, &s, at - vec2(if ends { self.chalk.wide(&s, high) / 2.0 } else { 0.0 }, 0.0), high, 0.0, c);
        };
        let head = h * 0.085;
        text(pos2(r.center().x, r.top() + head * 0.52), false, "MAKE ONE", head * 0.52, w * 0.92, MINT);
        p.line_segment([pos2(r.left() + w * 0.06, r.top() + head), pos2(r.right() - w * 0.06, r.top() + head * 1.02)], Stroke::new((3.0 * lay.k).max(1.0), ink(CHALK, 0.55)));
        let foot = h * 0.085;
        let row = (h - head - foot) / 8.0;
        let hours = if self.night.is_some() { self.hours.max(1) } else { 1 };
        for (n, size) in (3..=GOLDEN).rev().enumerate() {
            let mid = r.top() + head + row * (n as f32 + 0.5);
            let t = (k.clock - self.made[size as usize]) as f32;
            let lit = if t >= 0.0 { 1.0 - over(t, 0.5, 1.3) } else { 0.0 };
            if lit > 0.0 {
                let c = GLOWS[size as usize][1];
                p.rect_filled(Rect::from_center_size(pos2(r.center().x, mid), vec2(w, row * 0.92)), CornerRadius::same((row * 0.18) as u8), light(c, 0.30 * lit));
                pic(p, fx.id(), uv(bit::SOFT), pos2(r.left() + row * 0.50, mid), Vec2::splat(row * 1.7), 0.0, light(c, 0.55 * lit));
            }
            let pop = 1.0 + 0.30 * lit * (1.0 - over(t, 0.0, 0.35));
            let pic_ = row * 0.92 * pop;
            pic(p, syms.id(), sixteenth(size as usize - 1), pos2(r.left() + row * 0.50, mid), Vec2::splat(pic_), 0.0, Color32::WHITE);
            // (Each number changes as the hour strikes, one after another down the board.)
            let new = if self.night.is_some() { 1.0 - over((k.clock - self.struck) as f32 - n as f32 * 0.035, 0.0, 0.45) } else { 0.0 };
            let c = mix(mix(CHALK, GOLD, if hours > 1 { 0.75 } else { 0.0 }), Color32::WHITE, lit.max(new));
            let x100 = RULES.made[size as usize - 2] as u64 * hours as u64;
            let left = r.left() + row * 1.06;
            text(pos2(r.right() - w * 0.03, mid), true, &commas(k.stake(x100)), row * 0.38 * pop * (1.0 + 0.2 * new), r.right() - w * 0.03 - left, c);
        }
        // (What more of them at once are worth lights up when they are.)
        let t = (k.clock - self.triple.0) as f32;
        let lit = if t >= 0.0 { 1.0 - over(t, 0.9, 1.6) } else { 0.0 };
        let many = if lit > 0.0 { self.triple.1.max(3) } else { 3 };
        let at = pos2(r.center().x, r.bottom() - foot * 0.42);
        if lit > 0.0 {
            p.rect_filled(Rect::from_center_size(at, vec2(w * 0.98, foot * 0.80)), CornerRadius::same((foot * 0.16) as u8), light(GOLD, 0.30 * lit));
        }
        let pop = 1.0 + 0.24 * lit * (1.0 - over(t, 0.0, 0.35));
        text(at, false, &format!("{many} at once: x{}", many - 1), foot * 0.40 * pop, w * 0.94, mix(CHALK, GOLD, lit));
    }

    /// What's written on the brass.
    fn label(&self, k: &Kit, p: &Painter, lay: &Lay) {
        let left = CELLS - self.standing().min(CELLS);
        let places = if left == 1 { "1 place".to_string() } else { format!("{left} places") };
        let words = match (&self.night, left) {
            (None, _) if self.pays => "Payday".to_string(),
            (None, _) if self.days >= WEEK => "It's Friday night".to_string(),
            (None, 0) => "A full desk".to_string(),
            (Some(n), _) if n.done => "What a night".to_string(),
            (Some(_), 0) => "The desk is full".to_string(),
            (Some(_), n) if self.hours > 1 || n < 4 => format!("{places} left"),
            (Some(n), _) => if n.hot { "Every spin is an hour" } else { "Every spin is half an hour" }.to_string(),
            (None, n) if n == CELLS => "Twins that touch become one".to_string(),
            (None, _) if self.days + 1 == WEEK => format!("{places} left till overtime"),
            (None, _) => format!("{places} left till payday"),
        };
        // (There's a screw at each end of it.)
        let (r, words) = (part(lay, LABEL), caps(&words));
        if let Some(cut) = k.art.here("cut", How::AsItIs) {
            self.cut.draw(p, &cut, &words, r.center(), self.cut.fits(&words, r.height() * 0.50, r.width() * 0.92), 0.0, Color32::WHITE);
        }
    }

    fn himself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (night, _) = self.rooms();
        let foot = pos2(r.left() + r.width() * 0.50, r.bottom() - r.height() * 0.028);
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.10), r.size() * vec2(1.25, 1.0), 0.0, light(mix(CREAM, LAMP, 0.4 + 0.6 * night), 0.20 + 0.10 * night + 0.03 * (now as f32 * 1.3).sin()));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.86, r.width() * 0.16), 0.0, ink(Color32::BLACK, 0.72));
        if k.actor.draws(p, r, now, mix(Color32::WHITE, Color32::from_rgb(226, 222, 246), night)) {
            return;
        }
        // (No film here: he stands still, but for his breath.)
        let Some(t) = k.art.here("him", How::AsItIs) else { return };
        let size = r.size() * vec2(1.0, 1.0 + 0.006 * (now as f32 * 1.8).sin());
        pic(p, t.id(), WHOLE, pos2(r.center().x, r.bottom() - size.y / 2.0), size, 0.0, Color32::WHITE);
    }

    /// The golden mug, on its way to her.
    fn goes_home(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        if let Some((from, since)) = self.home {
            let t = (k.clock - since) as f32;
            let (up, off) = (smooth(t, 0.0, 0.40), smooth(t, 1.55, 2.10));
            let mid = lay.reels.center() - vec2(0.0, lay.side() * 0.25);
            let to = on(lay, STANDS.0);
            let at = from.lerp(mid, up).lerp(to, off * off) - vec2(0.0, lay.side() * 0.9 * (off * std::f32::consts::PI).sin());
            let big = cup(lay) * (1.0 + 1.35 * back(over(t, 0.0, 0.45)) - 2.05 * off);
            let a = 1.0 - over(t, 2.02, 2.12);
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 2.4), 0.0, light(GOLD, 0.75 * a));
            pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(big * 2.7), now as f32 * 0.5, light(GOLD, 0.55 * a * (1.0 - off)));
            pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(big * 2.1), -(now as f32) * 0.37, light(Color32::from_rgb(255, 120, 130), 0.40 * a * (1.0 - off)));
            pic(p, syms.id(), sixteenth(MUG), at, Vec2::splat(big), 0.05 * (now as f32 * 5.0).sin() * (1.0 - off), ink(Color32::WHITE, a));
        }
        for h in &self.hearts {
            let t = (k.clock - h.since) as f32;
            if t < 0.0 {
                continue;
            }
            let u = t / h.long;
            let at = h.at + h.vel * t * (1.0 - 0.35 * u) + vec2((t * 5.0 + h.size).sin() * h.size * 0.5, 0.0);
            pic(p, syms.id(), sixteenth(HEART), at, Vec2::splat(h.size * back(over(t, 0.0, 0.2)) * (1.0 - 0.3 * u)), 0.25 * (t * 4.0 + h.at.x).sin(), ink(Color32::WHITE, 1.0 - over(u, 0.65, 1.0)));
        }
    }
}

/// How long the thermos takes to lift off, and for each cup.
const LIFT: f32 = 0.20;
const FILL: f32 = 0.34;

/// How long twins take to come together.
const MEET: f32 = 0.17;

/// How long the telephone rings before he tidies up.
const RINGS: f32 = 1.05;

/// When the first cup's paid on a payday.
const FIRST: f32 = 0.78;

/// How long it takes till all of those are filled; and how long one that's made is looked at: the bigger, the longer, and the longer it goes on, the quicker it goes.
fn pours(at: Places) -> f32 {
    LIFT + at.count_ones() as f32 * FILL
}

fn looked(size: u8, chain: usize) -> f32 {
    match size {
        0..=2 => MEET + 0.17,
        3..=6 => MEET + (0.34 - 0.02 * chain as f32).max(0.22) + 0.02 * size as f32,
        7 => MEET + 0.62,
        8 => MEET + 0.95,
        9 => MEET + 1.30,
        _ => MEET + 0.12,
    }
}

impl Scene for Grind {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/grind/numbers.json"),
        titles: include_str!("../assets/grind/titles.json"),
        plate: Some(SLAB),
        letters: Some(("letters", include_str!("../assets/grind/letters.json"))),
        signs: include_str!("../assets/grind/signs.json"),
        signed: &["PAYDAY!", "OVERTIME", "MOM'S CALLING!", "LAST CALL!", "TRIPLE SHOT!", "QUAD SHOT!", "BOTTOMLESS!"],
        gold: GOLD,
        night: NIGHT,
        lights: [GOLD, MINT, LAMP, RED, NAVY],
        sign: 1,
        asks: "Tonight the hour multiplies everything. Every way is worth the same.",
        home: "Sent home to Mom",
    };
    const CAST: Cast = Cast {
        film: "him",
        pieces: include_str!("../assets/grind/him.json"),
        moods: &[Mood { stands: "stands1", into: &[None, Some("1to2")], sways: 0.0 }, Mood { stands: "stands2", into: &[Some("2to1"), None], sways: 0.0 }],
        acts: &[Act(&["cheers1", "cheers2"]), Act(&["calls1", "calls2"]), Act(&["gulps1", "cheers2"])],
        joy: Some(CHEERS),
    };

    fn new() -> Grind {
        // (Something to look at before the first spin's desk is known.)
        Grind {
            chalk: Letters::read(include_str!("../assets/grind/chalk.json")),
            cut: Letters::read(include_str!("../assets/grind/cut.json")),
            cups: Vec::new(),
            days: 0,
            crossed: [-100.0; WEEK as usize],
            kept: (u64::MAX, 0),
            spun: -100.0,
            runs: false,
            night: None,
            time: by_day(0),
            to: by_day(0),
            hours: 1,
            struck: -100.0,
            deep: 0.0,
            rings: None,
            pour: None,
            home: None,
            hearts: Vec::new(),
            made: [-100.0; 12],
            triple: (-100.0, 3),
            pays: false,
            asked: false,
            given: 0,
            into: 0.0,
            still: None,
        }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Grind(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        Lay::of(area, &PLACE)
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 1.1 * dots * 4.0) as u32).clamp(256, 2048);
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.06 * dots) as u32;
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "bits", How::AsItIs, ((lay.meter.width() * 4.0 * dots) as u32).clamp(256, 2048)),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "chalk", How::AsItIs, ((58.0 / 64.0 * 1_024.0 * lay.k * dots) as u32).clamp(512, 1_024)),
            a.pic(ctx, "cut", How::AsItIs, ((42.0 / 64.0 * 1_024.0 * lay.k * dots) as u32).clamp(512, 1_024)),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.6 * dots) as u32).min(1300)),
            a.pic(ctx, "ways", How::AsItIs, ((area.height() * 1.5 * dots) as u32).min(2280)),
            a.pic(ctx, "back", How::AsItIs, sky),
            a.pic(ctx, "night", How::AsItIs, sky),
            a.pic(ctx, "dawn", How::AsItIs, sky),
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.6 * dots) as u32).min(720)),
        ];
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        self.wakes(k, house);
        if (k.kept, k.play) != self.kept {
            self.remembers(k);
        }
        self.still = None;
        self.pays = false;
        if spun {
            (self.spun, self.runs) = (k.clock, true);
            house.sound(Sound { name: "spin", loud: 0.8, pan: 0.0, cents: 0 });
        }
    }

    fn stays(&mut self, _k: &mut Kit) {
        self.runs = false;
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        self.wakes(k, house);
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        let side = lay.side();
        match beat {
            Beat::Serves { at, desk, late } => {
                let mut from = since;
                if *late > 0 {
                    // Half an hour goes by, or a whole one.
                    banked(k);
                    let to = (48 + late) as f32;
                    if to > self.to {
                        self.to = to;
                        house.sound(Sound { name: "tick", loud: 0.7, pan: -0.5, cents: 0 });
                        from += 0.24;
                    }
                } else {
                    from = from.max(self.spun + 0.27);
                }
                let n = at.count_ones();
                let apart = if n > 6 { 0.065 } else { 0.105 };
                for (n, i) in each(*at).enumerate() {
                    self.cups.push(Cup { size: desk[i], place: i, how: Comes::Down, since: from + n as f64 * apart, long: 0.19, there: false, struck: None, lit: None, goes: None });
                }
                (from - since) as f32 + n.saturating_sub(1) as f32 * apart as f32 + 0.19 + 0.10
            }
            Beat::Pours { from, at, .. } => {
                self.cups.retain(|c| c.place != *from as usize || c.goes.is_some());
                let to: Vec<usize> = each(*at).collect();
                self.pour = Some(Pour { from: *from as usize, to, since });
                house.sound(Sound { name: "lift", loud: 0.7, pan: 0.0, cents: 0 });
                pours(*at)
            }
            Beat::Makes { at, to, size, .. } => {
                // (What was called out for the one before goes, or this one's sum would lie on it.)
                k.hush();
                let to_ = *to as usize;
                for i in each(*at) {
                    let into = spot(to_) - spot(i);
                    if let Some(c) = self.at(i) {
                        c.goes = Some(Goes { since, long: MEET, into, fades: false });
                    }
                }
                house.sound(Sound { name: "slide", loud: 0.55, pan: 0.0, cents: climb(k.chain) / 2 });
                looked(*size, k.chain)
            }
            Beat::Golden { at, .. } => {
                self.cups.retain(|c| c.place != *at as usize || c.goes.is_some());
                self.home = Some((lay.at(*at as usize), since));
                self.made[GOLDEN as usize] = since;
                house.sound(Sound { name: "golden", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.flash(now, GOLD, 0.45, 0.5);
                k.fx.shake(now, 10.0, 0.6);
                2.45
            }
            Beat::Calls { .. } => {
                self.rings = Some(since);
                let last = self.night.is_some();
                // (Where what was paid last isn't.)
                k.sign_clear(if last { "LAST CALL!" } else { "MOM'S CALLING!" }, &[-0.4, 0.6, -1.4, 1.6], 1.05, lay);
                house.sound(Sound { name: "phone", loud: 0.95, pan: 0.3, cents: 0 });
                RINGS + 0.52
            }
            Beat::Payday { pays, day, .. } => {
                self.given = 0;
                self.pays = self.night.is_none();
                if *pays == 0 && *day == 0 {
                    // (It's paid the most there is already.)
                    self.cups.clear();
                    return f32::INFINITY;
                }
                k.say("PAYDAY!", lay.reels.center(), 1.15, GOLD);
                house.sound(Sound { name: "payday", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.flash(now, GOLD, 0.25, 0.35);
                k.fx.shake(now, 6.0, 0.4);
                f32::INFINITY
            }
            Beat::Over { paid } => {
                if *paid == 0 {
                    0.06
                } else {
                    k.banks(*paid, 0.2);
                    if next.is_empty() { 0.22 } else { 0.5 }
                }
            }
            Beat::Friday { hot } => {
                self.asked = *hot;
                house.sound(Sound { name: "whistle", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.flash(now, GOLD, 0.30, 0.4);
                f32::INFINITY
            }
            Beat::Night { hot, late, .. } => {
                self.night = Some(Late { hot: *hot, done: false });
                for c in self.cups.iter_mut().filter(|c| c.goes.is_none()) {
                    c.goes = Some(Goes { since: since + 0.02 * c.place as f64, long: 0.3, into: vec2(0.0, 0.5), fades: true });
                }
                k.fresh();
                k.counts_from(k.paid);
                k.cards_down();
                k.actor.feels(1);
                (self.hours, self.struck, self.into) = (0, -100.0, 0.0);
                (self.time, self.to) = (self.time.rem_euclid(48.0), (48 + late) as f32);
                house.music(Some("night"));
                house.sound(Sound { name: "punch", loud: 1.0, pan: -0.4, cents: 0 });
                k.say("OVERTIME", lay.reels.center(), 1.15, GOLD);
                k.fx.shake(now, 8.0, 0.4);
                k.fx.add(Bit { at: lay.meter.center(), size: (side, side * 4.0), born: now, life: 0.6, cell: bit::RING, c: LAMP, ..Default::default() });
                1.75
            }
            Beat::Most => {
                k.most(RULES.most);
                0.4
            }
        }
    }

    fn does(&self, _k: &Kit, beat: &Beat) -> Option<Cue> {
        let does = |act, after| Some(Cue { act, after, waited: 0.0 });
        let waits = |act, after, waited| Some(Cue { act, after, waited });
        match beat {
            // (What's left in the flask is his.)
            Beat::Pours { at, .. } => does(GULPS, pours(*at) + 0.55),
            Beat::Makes { size: 8..=9, .. } => does(CHEERS, MEET + 0.5),
            Beat::Golden { .. } => waits(CHEERS, 0.7, MOMENT),
            Beat::Calls { .. } => waits(PHONES, 0.65, 2.5 * BLINK),
            Beat::Payday { pays, day, .. } if *pays > 0 || *day > 0 => waits(CHEERS, 0.85, 2.5 * BLINK),
            _ => None,
        }
    }

    fn held(&self, beat: &Beat) -> bool {
        matches!(beat, Beat::Golden { .. } | Beat::Calls { .. } | Beat::Payday { .. })
    }

    fn takes(&self, k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Serves { .. } => 0.55,
            Beat::Pours { at, .. } => pours(*at),
            Beat::Makes { size, .. } => looked(*size, k.chain),
            Beat::Golden { .. } => 2.45,
            Beat::Calls { .. } => RINGS + 0.52,
            Beat::Payday { .. } => 1.5,
            Beat::Friday { .. } => f32::INFINITY,
            Beat::Night { .. } => 1.75,
            _ => 0.06,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Serves { desk, late, .. } => {
                if d.step == 0 && *late > 0 && t >= 0.20 {
                    d.step = 1;
                    if hour(*late) > self.hours {
                        self.strikes(k, hour(*late), now, lay, house);
                    }
                }
                if t >= d.long {
                    self.settles(desk);
                }
                t >= d.long
            }
            Beat::Pours { from, at, desk } => {
                let to: Vec<usize> = each(*at).collect();
                while (d.step as usize) < to.len() && t >= LIFT + (d.step as f32 + 0.70) * FILL {
                    let i = to[d.step as usize];
                    let size = desk[i];
                    if let Some(c) = self.at(i) {
                        (c.size, c.struck) = (size, Some(k.clock));
                    }
                    self.pops(k, i, size, now, lay);
                    house.sound(Sound { name: "fill", loud: 0.85, pan: 0.0, cents: climb(d.step as usize) });
                    d.step += 1;
                }
                if t >= d.long {
                    // (The rest of it's his.)
                    let last = to.last().copied().unwrap_or(*from as usize);
                    if let Some(him) = lay.him {
                        let from = lay.at(last) + vec2(-0.40, -0.52) * cup(lay);
                        k.flights.push(Flight { from, to: pos2(him.left() + him.width() * 0.46, him.top() + him.height() * 0.50), since: k.clock, long: 0.50, arch: 1.1, what: Flies::Symbol(FLASK, 0.9) });
                    }
                    self.pour = None;
                    self.settles(desk);
                }
                t >= d.long
            }
            Beat::Makes { at, to, size, times, pays } => {
                if d.step == 0 && t >= MEET {
                    d.step = 1;
                    let to = *to as usize;
                    self.cups.retain(|c| c.goes.is_none_or(|g| g.fades));
                    self.cups.push(Cup { struck: Some(k.clock), ..Cup::stands(*size, to) });
                    self.pops(k, to, *size, now, lay);
                    self.made[*size as usize] = k.clock;
                    self.on_time();
                    k.chain += 1;
                    let n = at.count_ones();
                    // (What they've won stands where the others were: what's been made of them is there to be seen.)
                    let gone: Vec<Pos2> = each(*at).filter(|i| *i != to).map(|i| lay.at(i)).collect();
                    let mut told = middle(lay, *at & !(1 << to));
                    if *pays > 0 {
                        let mid = if gone.len() > 1 { gone.iter().copied().min_by(|a, b| (*a - told).length().total_cmp(&(*b - told).length())).unwrap_or(told) } else { told };
                        told = k.tells(*pays, &gone, mid, 0.40 + 0.036 * *size as f32, 0.0, lay).at;
                        k.won += pays;
                        k.counts(k.paid + k.won, 0.25);
                    }
                    if n > 2 {
                        self.triple = (k.clock, n);
                    }
                    house.sound(Sound { name: "win", loud: 0.80, pan: 0.0, cents: climb(k.chain - 1) });
                    if n > 2 && *size > 3 {
                        // (In whichever half of the desk that sum and the cup aren't.)
                        let away = |y: f32| (lay.reels.center().y + y * lay.cell.y - told.y).abs().min((lay.reels.center().y + y * lay.cell.y - lay.at(to).y).abs() + lay.cell.y * 0.25);
                        let y = if away(1.0) > away(-1.0) + 1.0 { 1.0 } else { -1.0 };
                        k.hush();
                        k.say(["TRIPLE SHOT!", "QUAD SHOT!", "BOTTOMLESS!"][(n as usize - 3).min(2)], lay.reels.center() + vec2(0.0, y * lay.cell.y), 1.0, GOLD);
                    }
                    if k.chain == 4 && *size < 8 {
                        k.glad(CHEERS, 0.5, now);
                    }
                    match size {
                        7 => {
                            house.sound(Sound { name: "slam", loud: 0.7, pan: 0.0, cents: 0 });
                            k.fx.shake(now, 5.0, 0.3);
                        }
                        8 => {
                            house.sound(Sound { name: "slam", loud: 0.9, pan: 0.0, cents: 0 });
                            house.sound(Sound { name: "hiss", loud: 0.9, pan: 0.0, cents: 0 });
                            k.fx.shake(now, 9.0, 0.45);
                            k.fx.flash(now, GLOWS[8][1], 0.22, 0.3);
                            self.steam(k, lay.at(to), side * 1.6, 12, now);
                        }
                        9 => {
                            house.sound(Sound { name: "slam", loud: 1.0, pan: 0.0, cents: -200 });
                            house.sound(Sound { name: "toot", loud: 1.0, pan: 0.0, cents: 0 });
                            k.fx.shake(now, 14.0, 0.6);
                            k.fx.flash(now, GOLD, 0.35, 0.4);
                            k.fx.sparks(now, lay.at(to), 50, side * 8.0, side * 0.2, GOLD, 1.0, Layer::Over);
                        }
                        _ => k.fx.shake(now, 1.0 + 0.5 * *size as f32, 0.18),
                    }
                    let _ = times;
                }
                t >= d.long
            }
            Beat::Golden { at, pays, .. } => {
                if d.step == 0 && t >= 0.45 {
                    d.step = 1;
                    k.won += pays;
                    k.counts(k.paid + k.won, 0.9);
                    k.say(&commas(k.chips(*pays)), lay.reels.center() + vec2(0.0, side * 1.15), 0.95, GOLD);
                    self.loves(k, lay.reels.center() - vec2(0.0, side * 0.25), side, 20, 0.95);
                    k.fx.sparks(now, lay.reels.center(), 60, side * 9.0, side * 0.2, GOLD, 1.1, Layer::Over);
                }
                if d.step == 1 && t >= 2.08 {
                    d.step = 2;
                    let to = on(lay, STANDS.0);
                    self.loves(k, to, side * 0.8, 12, 0.35);
                    k.fx.add(Bit { at: to, size: (side * 0.4, side * 2.4), born: now, life: 0.5, cell: bit::RING, c: Color32::from_rgb(255, 130, 160), ..Default::default() });
                    house.sound(Sound { name: "heart", loud: 0.9, pan: 0.4, cents: 0 });
                }
                if t >= d.long {
                    self.home = None;
                }
                let _ = at;
                t >= d.long
            }
            Beat::Calls { from, desk } => {
                if d.step == 0 && t >= RINGS {
                    d.step = 1;
                    self.rings = None;
                    house.sound(Sound { name: "tidy", loud: 0.9, pan: 0.0, cents: 0 });
                    let mut cups = Vec::new();
                    for i in (0..CELLS).filter(|i| desk[*i] != 0) {
                        let was = from[i] as usize;
                        let along = if was < CELLS { spot(was) - spot(i) } else { Vec2::ZERO };
                        // (Those that stay where they are needn't move.)
                        let late = (spot(i).y * 4.0 + spot(i).x) as f64 * 0.008;
                        cups.push(if along == Vec2::ZERO { Cup::stands(desk[i], i) } else { Cup { how: Comes::Along(along), since: k.clock + late, long: 0.32, ..Cup::stands(desk[i], i) } });
                    }
                    // (Till each sets off it stands where it stood.)
                    self.cups = cups;
                }
                if t >= d.long {
                    self.settles(desk);
                }
                t >= d.long
            }
            Beat::Payday { pays, times, day } => {
                // Every cup there is, one after another, the smallest first: each hops, and is paid. (Each knows its turn before the one ahead of it is done: it's a run, and not a row of single ones.)
                let mut order: Vec<(u8, usize)> = self.cups.iter().filter(|c| c.goes.is_none()).map(|c| (c.size, c.place)).collect();
                order.sort();
                let gap = if *day == 0 { 0.105 } else { 0.070 };
                let turn = |n: usize| FIRST + n as f32 * gap;
                for (n, (_, i)) in order.iter().enumerate() {
                    let hops = turn(d.step as usize + n) - 0.11;
                    if let Some(c) = self.at(*i).filter(|c| t >= hops && c.lit.is_none()) {
                        c.lit = Some(d.since + hops as f64);
                    }
                }
                while !order.is_empty() && t >= turn(d.step as usize) {
                    let (size, i) = order.remove(0);
                    let at = lay.at(i);
                    // (All of them together are what the rules say, to the last hundredth.)
                    let owed = pays - self.given;
                    let one = if order.is_empty() { owed } else { (RULES.stands[size as usize - 1] as u64 * *times as u64).min(owed) };
                    self.given += one;
                    self.cups.retain(|c| c.place != i || c.goes.is_some());
                    k.tells_in(one, at, lay.cell.x * 0.80, 0.34 + 0.026 * size as f32, lay);
                    k.ghosts.push((at, size as usize - 1, now));
                    k.fx.sparks(now, at, 6 + size as usize, side * 4.0, side * 0.14, GOLD, 0.55, Layer::Board);
                    k.fx.add(Bit { at, size: (side * 0.5, side * 1.5), born: now, life: 0.32, cell: bit::RING, c: GOLD, a: 0.8, layer: Layer::Board, ..Default::default() });
                    house.sound(Sound { name: "ding", loud: 0.75, pan: spot(i).x * 0.2 - 0.3, cents: climb((d.step as usize * 10 / CELLS).min(9)) });
                    k.won += one;
                    k.counts(k.paid + k.won, 0.12);
                    if size >= 7 {
                        k.fx.shake(now, 4.0, 0.25);
                        house.sound(Sound { name: "slam", loud: 0.7, pan: 0.0, cents: 0 });
                    }
                    d.step += 1;
                }
                if !order.is_empty() {
                    return false;
                }
                // They're all paid: the day's crossed out, and it's another one.
                if d.long.is_infinite() {
                    d.long = t + if *day == 0 { 0.5 } else { 0.95 };
                }
                if *day > 0 && self.days < *day && t >= d.long - 0.75 {
                    let i = (*day - 1) as usize;
                    (self.days, self.crossed[i]) = (*day, k.clock);
                    let at = on(lay, LEAVES.2 + vec2((i as f32 - 2.0) * LEAVES.1, 0.0));
                    house.sound(Sound { name: "cross", loud: 0.95, pan: 0.0, cents: 0 });
                    k.fx.sparks(now, at, 16, side * 3.4, side * 0.13, RED, 0.6, Layer::Over);
                    k.fx.shake(now, 3.0, 0.2);
                    self.pays = false;
                    // (Another morning; but Friday's evening goes on.)
                    self.clock_on(if *day < WEEK { by_day(0) } else { 40.0 });
                }
                if t >= d.long && *day == 0 {
                    k.banks(k.won, 0.2);
                    if let Some(n) = &mut self.night {
                        n.done = true;
                    }
                }
                t >= d.long
            }
            Beat::Friday { .. } => {
                if d.step == 0 && t >= 0.75 {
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
        let clock = k.clock;
        let side = lay.side();
        // What's kept is another desk than the one that's seen (another bet's, or it's only just been looked up).
        if k.still && self.night.is_none() && (k.kept, k.play) != self.kept {
            self.remembers(k);
        }
        // The night's over: after a moment it's day again, and the desk's there as it was left.
        if !k.still {
            self.still = None;
        } else if self.night.is_some_and(|n| n.done) && clock - *self.still.get_or_insert(clock) > 0.9 {
            self.wakes(k, house);
        }
        let want = if self.night.is_some() { 1.0 } else { 0.0 };
        self.deep += (want - self.deep) * (1.0 - (-3.0 * dt).exp());
        if (want - self.deep).abs() < 0.004 {
            self.deep = want;
        }
        // The clock's hands: a cup more is half an hour, and a night goes by in a moment.
        let far = self.to - self.time;
        self.time += if far.abs() > 6.0 { far * (1.0 - (-3.6 * dt * k.pace()).exp()) } else { far * (1.0 - (-13.0 * dt * k.pace()).exp()) };
        if (self.to - self.time).abs() < 0.004 {
            self.time = self.to;
        }
        if self.night.is_some() {
            self.into = ((self.time - 48.0) / 2.0).max(0.0);
        }
        // (The light that runs over the desk stops as the first of them is put down.)
        if self.runs && self.cups.iter().any(|c| !c.there && clock >= c.since - 0.05) {
            self.runs = false;
        }
        self.cups.retain(|c| c.goes.is_none_or(|g| !g.fades || clock - g.since < g.long as f64));
        self.hearts.retain(|h| ((clock - h.since) as f32) < h.long);
        // What's put down is heard, and seen to.
        let mut heard = 0;
        for n in 0..self.cups.len() {
            let c = self.cups[n];
            if c.there || clock < c.since + c.long as f64 {
                continue;
            }
            self.cups[n].there = true;
            self.on_time();
            let (at, pan) = (lay.at(c.place), spot(c.place).x * 0.24 - 0.36);
            if c.size == THERMOS {
                house.sound(Sound { name: "flask", loud: 0.9, pan, cents: 0 });
                k.fx.add(Bit { at, size: (side * 0.4, side * 1.9), born: now, life: 0.45, cell: bit::RING, c: GLOWS[THERMOS as usize][1], a: 0.95, layer: Layer::Board, ..Default::default() });
                k.fx.sparks(now, at, 14, side * 4.0, side * 0.15, CREAM, 0.6, Layer::Board);
            } else if heard < 2 {
                heard += 1;
                house.sound(Sound { name: "cup", loud: 0.62, pan, cents: 240 - 70 * c.size as i32 });
            }
            k.fx.add(Bit { at: at + vec2(0.0, side * 0.24), size: (side * 0.5, side * 1.05), born: now, life: 0.26, cell: bit::RING, c: CREAM, a: 0.35, layer: Layer::Under, ..Default::default() });
            self.steam(k, at + vec2(0.0, side * 0.1), side, 2, now);
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, house: &mut dyn House) {
        self.backdrop(k, p, lay, hall, now);
        self.reels(k, p, lay, now);
        let (night, _) = self.rooms();
        if let Some(f) = k.art.here("frame", How::AsItIs) {
            pic(p, f.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, mix(Color32::WHITE, Color32::from_rgb(166, 172, 222), night * 0.8));
        }
        // Its name, over him.
        k.logo(p, lay, vec2(1_300.0, 776.0), lay.frame.right() + 6.0 * lay.k, PLACE.top / PLACE.him.y, now);
        self.calendar(k, p, lay, now, house);
        self.blackboard(k, p, lay);
        self.clock(k, p, lay, now);
        self.telephone(k, p, lay);
        self.label(k, p, lay);
        self.himself(k, p, lay, now);
        self.pours(k, p, lay, now);
        self.goes_home(k, p, lay, now);
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        if let Some(t) = k.art.here("ways", How::AsItIs) {
            let size = fits(vec2(760.0, 760.0), vec2(r.width() * 0.88, r.height() * 0.54));
            let at = pos2(r.center().x, r.top() + r.height() * 0.325 + 2.0 * (now as f32 * 1.4 + way as f32).sin() * s);
            pic(p, t.id(), Rect::from_min_size(pos2(way as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)), at, size * (1.0 + 0.03 * hot), 0.0, ink(Color32::WHITE, a));
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(240, 222, 204));
        let (first, cups, begins) = RULES.ways[way];
        // (To the nearest quarter of an hour.)
        let quarters = (begins[usize::from(self.asked)] + 250) / 500;
        let (h, m) = (quarters / 4, quarters % 4 * 15);
        let from = format!("He starts about {h}:{m:02} AM");
        k.way(p, r, z, WAYS[way].0, &format!("{first} cups, then {cups} a spin"), if self.asked { "Every spin is an hour" } else { WAYS[way].1 }, &from, soft, a, house);
        // How wild it is: as many cups of three.
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            for j in 0..3 {
                let at = pos2(r.center().x + (j as f32 - 1.0) * 42.0 * z, r.top() + r.height() * 0.925);
                pic(p, t.id(), sixteenth(0), at, Vec2::splat(48.0 * z), 0.0, ink(if j <= way { Color32::WHITE } else { Color32::from_gray(80) }, a));
            }
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            pic(p, t.id(), sixteenth(ENVELOPE), r.center(), fits(vec2(512.0, 512.0), r.size()), 0.03 * (now * 1.7).sin(), ink(Color32::WHITE, a));
        }
    }

    fn seated(&self) -> bool {
        self.night.is_some()
    }

    fn music(&self) -> &'static str {
        if self.night.is_some() { "night" } else { "office" }
    }

    fn badge(&self, way: u8) -> usize {
        // (The thermos; his alarm clock; and a pot that's on fire.)
        match way {
            1 => FLASK,
            2 => ALARM,
            3 => FIRE,
            _ => MUG,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "Two of a kind that touch become one.",
            "The desk stays the way you leave it.",
            "A full desk is a payday.",
            "Five paydays, and it's overtime.",
            "Overtime's paid by the hour.",
            "The thermos fills up all it touches.",
            "He tidies up when his mother calls.",
            "Three at once pay twice.",
            "Thirty hours in. Just getting warm.",
            "He's still practicing that knot.",
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What stands on the desk is whole on its coaster, in the very middle of it, and big enough to be told at a glance.
    #[test]
    fn it_stands_whole_on_its_coaster() {
        let sheet = image::load_from_memory(file("symbols").unwrap()).unwrap().into_rgba8();
        let n = sheet.width() as f32;
        for (w, h) in [(1288.0, 816.0), (640.0, 480.0), (420.0, 700.0)] {
            let lay = Lay::of(Rect::from_min_size(Pos2::ZERO, vec2(w, h)), &PLACE);
            let (mat, big) = (coaster(&lay, 5).size(), cup(&lay));
            for size in 1..=THERMOS {
                let r = sixteenth(size as usize - 1);
                let (x0, y0, side) = ((r.left() * n).round() as u32, (r.top() * n).round() as u32, (r.width() * n).round() as u32);
                let (mut seen, mut left, mut right, mut top, mut foot) = (0, side, 0, side, 0);
                for (x, y) in (0..side).flat_map(|y| (0..side).map(move |x| (x, y))) {
                    if sheet.get_pixel(x0 + x, y0 + y).0[3] > 60 {
                        (seen, left, right, top, foot) = (seen + 1, left.min(x), right.max(x + 1), top.min(y), foot.max(y + 1));
                    }
                }
                assert!(seen > 0, "{size} isn't in the sheet");
                let part = |v: u32| (v as f32 / side as f32 - 0.5) * big;
                let (off, whole) = (vec2(part(left) + part(right), part(top) + part(foot)) / 2.0, vec2(part(right) - part(left), part(foot) - part(top)));
                if w > 1000.0 {
                    println!("{size}: {:.3} by {:.3} of its coaster, {:.3} and {:.3} off its middle", whole.x / mat.x, whole.y / mat.y, off.x / mat.x, off.y / mat.y);
                }
                assert!(off.x.abs() < mat.x * 0.015 && off.y.abs() < mat.y * 0.015, "{size} isn't in the middle of its coaster: {off:?} of {mat:?}");
                assert!(whole.x < mat.x * 0.97 && whole.y < mat.y * 0.99, "{size} is bigger than its coaster: {whole:?} on {mat:?}");
                assert!((whole.x / mat.x).max(whole.y / mat.y) > 0.55, "{size} is too small to be seen at a glance: {whole:?} on {mat:?}");
            }
        }
    }

    /// The hour's told right all the way round the clock.
    #[test]
    fn the_clock_tells_the_time() {
        for (half, words) in [(0, "12:00 AM"), (2, "1:00 AM"), (6, "3:00 AM"), (7, "3:30 AM"), (18, "9:00 AM"), (24, "12:00 PM"), (34, "5:00 PM"), (47, "11:30 PM"), (48, "12:00 AM")] {
            assert_eq!(says(half), words);
        }
        assert_eq!(says(by_day(0) as u32), "9:00 AM");
        assert_eq!(says(by_day(CELLS) as u32), "5:00 PM");
    }
}
