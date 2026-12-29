//! Sticky Fingers, as it's seen: a wall of twenty safe deposit boxes in an old lady's kitchen, a sack that gets fuller beside it, and a thief who has been meaning to bring up the robbery for six
//! years.
//!
//! What it has in common with the other machines is in `kit.rs`. What's here is its own: the doors (their dials go round and they spring open, so they aren't the kit's falling symbols), what sticks to his
//! fingers, the sack and the lantern that hang there, and what happens in each of its beats.

use std::collections::VecDeque;

use egui::{Color32, Context, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::sticky::{BOXES, Beat, Boxes, COLS, CROWN, DIAMOND, EMERALD, GOLD as BARS, KEY, KEYS, PEARLS, Places, RACCOON, ROWS, RUBY, RULES, SOUP, TEAPOT, worth};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{WHOLE, back, cover, ink, light, mix, over, pic, pic4, quad, shines, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, uv};
use crate::kit::{Cue, Doing, Flies, Flight, Kit, Lay, Look, Place, Scene, climb, fits, hash, sixteenth};
use crate::num::{Letters, commas, short};
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "symbols" => kept("sticky/symbols.webp"),
        "doors" => kept("sticky/doors.webp"),
        "sacks" => kept("sticky/sacks.webp"),
        "numbers" => kept("sticky/numbers.webp"),
        "brass" => kept("sticky/letters.webp"),
        "plate" => kept("sticky/plate.webp"),
        "letters" => kept("sticky/gilt.webp"),
        "titles" => kept("sticky/titles.webp"),
        "signs" => kept("sticky/signs.webp"),
        "frame" => kept("sticky/frame.webp"),
        "logo" => kept("sticky/logo.webp"),
        "ways" => kept("sticky/ways.webp"),
        "back" => kept("sticky/back.webp"),
        "night" => kept("sticky/night.webp"),
        "him" => kept("sticky/him.webp"),
        _ => return None,
    })
}

/// Its film.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("sticky/him.mp4"))
}

include!("../assets/sticky/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 204, 84);
const JAM: Color32 = Color32::from_rgb(214, 26, 50);
const ROSE: Color32 = Color32::from_rgb(255, 128, 138);
const FIRE: Color32 = Color32::from_rgb(255, 156, 74);
const MOON: Color32 = Color32::from_rgb(150, 186, 255);
const NIGHT: Color32 = Color32::from_rgb(24, 18, 20);
const CREAM: Color32 = Color32::from_rgb(255, 242, 222);
const STEEL: Color32 = Color32::from_rgb(150, 176, 206);
const IRON: Color32 = Color32::from_rgb(34, 32, 36);

/// The two lights of each thing that can lie in a box, by its number.
const GLOWS: [[Color32; 2]; 12] = [
    [CREAM, CREAM],
    [Color32::from_rgb(150, 172, 198), Color32::from_rgb(228, 240, 255)],
    [Color32::from_rgb(214, 128, 82), Color32::from_rgb(255, 206, 170)],
    [Color32::from_rgb(226, 160, 172), Color32::from_rgb(255, 224, 230)],
    [Color32::from_rgb(22, 150, 84), Color32::from_rgb(126, 240, 176)],
    [Color32::from_rgb(214, 24, 46), Color32::from_rgb(255, 118, 126)],
    [Color32::from_rgb(238, 164, 30), Color32::from_rgb(255, 220, 110)],
    [Color32::from_rgb(104, 176, 236), Color32::from_rgb(214, 242, 255)],
    [Color32::from_rgb(246, 176, 40), Color32::from_rgb(255, 222, 120)],
    [Color32::from_rgb(150, 138, 146), Color32::from_rgb(238, 232, 240)],
    [Color32::from_rgb(232, 138, 42), Color32::from_rgb(255, 206, 120)],
    [Color32::from_rgb(250, 196, 70), Color32::from_rgb(255, 236, 150)],
];

/// What one of each is called, and more of them.
const NAMES: [[&str; 2]; 8] = [["teapot", "teapots"], ["watch", "watches"], ["necklace", "necklaces"], ["emerald", "emeralds"], ["ruby", "rubies"], ["gold bar", "gold bars"], ["diamond", "diamonds"], ["crown", "crowns"]];

/// What there is in the sheet besides what lies in the boxes (that comes first, by its number).
const PAW: usize = 11;
const POT: usize = 12;
const LANTERN: usize = 13;
const VAULT: usize = 14;
const FULL: usize = 15;

/// The doors' sheet, by its places: a door by day and one by night, the back of one, and what a box is like inside: by day, by night, and with nothing in it.
const SHUT_DAY: usize = 0;
const SHUT_NIGHT: usize = 1;
const VELVET: usize = 3;
const RED: usize = 4;
const DARK: usize = 5;

/// It's open, and there's nothing in it any more.
const EMPTY: u8 = 255;

/// What he does.
const CHEERS: usize = 0;
const SOUPS: usize = 1;
const GRABS: usize = 2;

include!("../assets/sticky/plate.rs");

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 2324.0, y: 1633.0 },
    window: Rect { min: Pos2 { x: 613.0, y: 289.0 }, max: Pos2 { x: 2110.0, y: 1381.0 } },
    cols: COLS,
    rows: ROWS,
    sum: Pos2 { x: 1362.0, y: 1440.0 },
    // (What's written under the sack.)
    meter: Rect { min: Pos2 { x: 12.0, y: 822.0 }, max: Pos2 { x: 392.0, y: 912.0 } },
    him: Vec2 { x: 720.0, y: 1092.0 },
    top: 200.0,
    ends: 0.84,
    lap: 40.0,
    tall: 0.70,
    left: false,
};
/// The brass plate over the doors: the middle of its face, the bow it's bent on (how far under it that has its middle), and how much of the face is free, between its rims and its rivets.
const PLATE: (Pos2, f32) = (Pos2 { x: 1361.0, y: 127.0 }, 1180.0);
const FACE: Vec2 = Vec2 { x: 456.0, y: 92.0 };
/// What's cut into it, in two lines: how far off its middle each stands, and how high its capitals are at the most. (One by itself is in the middle.)
const LINES: [(f32, f32); 2] = [(-21.0, 39.0), (25.5, 27.0)];
/// Where the sack hangs.
const HANGS: Rect = Rect { min: Pos2 { x: 12.0, y: 296.0 }, max: Pos2 { x: 392.0, y: 804.0 } };

/// How big a box is, and what lies in it, for the height of its row.
const BOX: f32 = 1.045;
const THING: f32 = 0.84;
/// (Raccoons sit on the sill, so big, and that's how far down their picture they end.)
const SITS: (f32, f32) = (0.90, 0.957);
/// In a door's picture: the part of it that swings, the hole behind it, and the middle of the dial and how big it is.
const LEAF: Rect = Rect { min: Pos2 { x: 0.089, y: 0.082 }, max: Pos2 { x: 0.935, y: 0.918 } };
const HOLE: Rect = Rect { min: Pos2 { x: 0.070, y: 0.070 }, max: Pos2 { x: 0.934, y: 0.934 } };
const DIAL: (Vec2, f32) = (Vec2 { x: 0.273, y: 0.506 }, 0.1215);

/// How long a door takes to slam, and to spring open.
const SHUT: f32 = 0.11;
const SWING: f32 = 0.16;
/// How far round it goes when it's open (a little more than square to the wall), and how much nearer that brings its edge.
const OPEN: f32 = 1.60;
const NEAR: f32 = 0.167;
/// How often a dial goes round in a second.
const SPEED: f32 = 2.6;

/// How each way through the night's said.
const WAYS: [(&str, &str); 3] = [("The silver", "Plenty of it about."), ("The jewels", "A bit of both."), ("The crown", "Rare, and worth a fortune.")];

/// One of the boxes: what's in it, and what its door does.
#[derive(Clone, Copy, Debug)]
struct Door {
    /// What's behind it (0: it stays shut), and what was before it shut.
    what: u8,
    was: u8,
    /// It shuts from then on, if it was open. Its dial goes round, and comes to rest then: and it springs open, or doesn't. (Never: that isn't known yet.)
    shuts: f64,
    rests: f64,
    /// Its dial's gone round since then; and how far it's to go besides, so that it comes to rest upright (in turns).
    turns: f64,
    more: f32,
    /// It's been heard as it shut, and as it came to rest.
    shut: bool,
    rested: bool,
    /// What's in it sticks to his fingers, since then.
    stuck: Option<f64>,
}

impl Door {
    /// With that in it, and as if it had never moved.
    fn stands(what: u8) -> Door {
        Door { what, was: what, shuts: -100.0, rests: -100.0, turns: -100.0, more: 0.0, shut: true, rested: true, stuck: None }
    }

    /// How far open it is, and what's seen in there.
    fn seen(&self, clock: f64) -> (f32, u8) {
        let t = (clock - self.rests) as f32;
        if t >= 0.0 && self.what != 0 {
            let (u, after) = (over(t, 0.0, SWING), (t - SWING).max(0.0));
            return (u * (1.7 - 0.7 * u) + 0.075 * (after * 28.0).sin() * (-8.0 * after).exp(), self.what);
        }
        let u = over((clock - self.shuts) as f32, 0.0, SHUT);
        (if self.was == 0 || t >= 0.0 { 0.0 } else { 1.0 - u * u }, self.was)
    }

    /// How far round its dial is (in turns; upright at rest).
    fn turn(&self, clock: f64) -> f32 {
        if clock >= self.rests {
            return 0.0;
        }
        let gone = (clock - self.turns).max(0.0) as f32;
        if self.rests.is_infinite() {
            return -SPEED * gone;
        }
        let (left, all) = ((self.rests - clock) as f32, (self.rests - self.turns).max(0.01) as f32);
        slows(left) + self.more * smooth(left / all, 0.0, 1.0)
    }

    /// It shuts then (if it's open), its dial goes round, and there it stops, with that behind it.
    fn goes(&mut self, clock: f64, shuts: f64, rests: f64, what: u8) {
        if self.rests.is_infinite() {
            // (It's been going round all along: from where it is now, on to its place.)
            let here = self.turn(clock);
            (self.turns, self.rests, self.what) = (clock, rests, what);
            self.more = nearest(here - slows((rests - clock) as f32));
        } else {
            let was = self.what;
            *self = Door { what, was, shuts, rests, turns: shuts, more: if rests.is_infinite() { 0.0 } else { nearest(-slows((rests - shuts) as f32)) }, shut: was == 0, rested: false, stuck: None };
        }
    }
}

/// How far a dial has to go yet, when it's to be still in so long: at its own speed till just before.
fn slows(left: f32) -> f32 {
    SPEED * left * left / (left + 0.15)
}

/// Part of a turn, the shorter way round.
fn nearest(turns: f32) -> f32 {
    turns - turns.round()
}

/// The heist, while it's shown.
#[derive(Clone, Copy, Debug)]
struct Heist {
    spins: u32,
    left: u32,
    /// How many walls he's cleaned out, and one more; and when that last changed.
    walls: u32,
    since: f64,
}

pub struct Sticky {
    doors: [Door; BOXES],
    /// It was spun then, and what comes of it hasn't been seen yet.
    spun: f64,
    first: bool,
    /// What he's after, how many of it are his, how many times over they're worth; and what one more would pay is said till it's paid.
    kind: u8,
    n: u32,
    times: u32,
    /// They're being paid, since then; and how dark it is round them.
    paid: Option<f64>,
    dusk: crate::kit::Dusk,
    /// The sack: how much is seen to be in it, how much there'll be, and when each thing that's on its way there gets to it.
    holds: u32,
    goal: u32,
    coming: Vec<f64>,
    /// (What was kept as that was looked up.)
    kept: (u64, u8),
    /// It's full, whatever's kept (that's been paid for); it's torn, since then; and a new one's been hung there, since then.
    full: bool,
    torn: Option<f64>,
    hung: f64,
    /// How far it leans on its rope, and how fast.
    swing: (f32, f32),
    night: Option<Heist>,
    /// The night's asked about: a big one.
    asked: bool,
    /// How much of the night there is, as it's seen.
    deep: f32,
    /// The raccoon has a look out of that box, since then; and when it will again.
    peep: Option<(usize, f64)>,
    next: f64,
    /// The game's been still, since then.
    still: Option<f64>,
    /// What's cut into brass is written with these.
    letters: Letters,
}

fn each(at: Places) -> impl Iterator<Item = usize> {
    (0..BOXES).filter(move |i| at >> i & 1 != 0)
}

/// Where a box is, in boxes across and down.
fn spot(i: usize) -> Vec2 {
    vec2((i / ROWS) as f32, (i % ROWS) as f32)
}

/// From the left to the right.
fn pan(i: usize) -> f32 {
    spot(i).x * 0.2 - 0.4
}

/// A place in the frame's picture, on the page.
fn on(lay: &Lay, at: Pos2) -> Pos2 {
    lay.frame.min + at.to_vec2() * lay.k
}

fn part(lay: &Lay, r: Rect) -> Rect {
    Rect::from_min_max(on(lay, r.min), on(lay, r.max))
}

/// One of the six in the doors' sheet, and one of the sacks.
fn sixth(i: usize, of: Vec2) -> Rect {
    Rect::from_min_size(pos2((i % 3) as f32 / 3.0, (i / 3) as f32 / 2.0), vec2(1.0 / 3.0, 0.5)).shrink2(vec2(0.6, 0.6) / of)
}

const DOORS: Vec2 = Vec2 { x: 1536.0, y: 1024.0 };
const SACKS: Vec2 = Vec2 { x: 1536.0, y: 1368.0 };

/// A box, all of it.
fn whole(lay: &Lay, i: usize) -> Rect {
    // (A hair wider than they're high: side by side they leave nothing between them.)
    Rect::from_center_size(lay.at(i), vec2((lay.cell.x * 1.012).min(lay.side() * BOX * 1.08), lay.side() * BOX))
}

/// A part of that, by where it is in its picture.
fn within(b: Rect, r: Rect) -> Rect {
    Rect::from_min_max(b.min + r.min.to_vec2() * b.size(), b.min + r.max.to_vec2() * b.size())
}

/// Where what's in a box is drawn, and how big: in the very middle of it; but a raccoon sits on the sill.
fn lies(lay: &Lay, i: usize, what: u8) -> (Pos2, f32) {
    if what == RACCOON {
        let s = lay.side() * SITS.0;
        (pos2(lay.at(i).x, within(whole(lay, i), HOLE).bottom() - (SITS.1 - 0.5) * s), s)
    } else {
        (lay.at(i), lay.side() * THING)
    }
}

/// A door that's so far open, hung on its right side: seen from straight before its box. (Once it's right round there's only its edge to see: that's drawn in plain shapes, whose own edges are smooth.)
fn leaf(m: &mut Mesh, edges: &mut Vec<Shape>, b: Rect, open: f32, front: usize, c: Color32) {
    const STRIPS: usize = 8;
    let (sin, cos) = (open * OPEN).sin_cos();
    let (l, mid) = (within(b, LEAF), b.center());
    let place = |u: f32, y: f32| {
        let near = 1.0 / (1.0 - NEAR * u * sin);
        mid + vec2((l.right() - mid.x) - u * l.width() * cos, y - mid.y) * near
    };
    if place(1.0, mid.y).x > l.right() - l.width() * 0.04 {
        let (back, rim, lit, bolt) = if front == SHUT_NIGHT {
            (Color32::from_rgb(84, 56, 20), Color32::from_rgb(190, 142, 62), Color32::from_rgb(255, 226, 150), Color32::from_rgb(150, 158, 170))
        } else {
            (Color32::from_rgb(40, 47, 56), Color32::from_rgb(112, 126, 142), Color32::from_rgb(198, 212, 226), Color32::from_rgb(214, 168, 74))
        };
        let a = c.a() as f32 / 255.0;
        // (Its back, from the hinges to its free edge; and that edge, which is as thick as the door is, and nearest of all.)
        let (h0, h1, f0, f1) = (place(0.0, l.top()), place(0.0, l.bottom()), place(1.0, l.top()), place(1.0, l.bottom()));
        let thick = vec2(b.width() * 0.036, 0.0);
        edges.push(Shape::convex_polygon(vec![h0, f0, f1, h1], ink(back, a), Stroke::NONE));
        edges.push(Shape::convex_polygon(vec![f0, f0 + thick, f1 + thick, f1], ink(rim, a), Stroke::NONE));
        let line = (b.width() * 0.009).max(0.7);
        edges.push(Shape::line_segment([f0 + vec2(line * 0.5, line), f1 + vec2(line * 0.5, -line)], Stroke::new(line, ink(lit, a * 0.85))));
        let q = Rect::from_center_size(pos2(f0.x + thick.x * 0.55, mid.y), vec2(thick.x * 0.72, b.height() * 0.10));
        edges.push(Shape::rect_filled(q, thick.x * 0.25, ink(bolt, a)));
        return;
    }
    let cell = sixth(front, DOORS);
    let shade = 1.0 - 0.50 * sin * sin;
    let c = Color32::from_rgba_premultiplied((c.r() as f32 * shade) as u8, (c.g() as f32 * shade) as u8, (c.b() as f32 * shade) as u8, c.a());
    let base = m.vertices.len() as u32;
    for i in 0..=STRIPS {
        let u = i as f32 / STRIPS as f32;
        let x = LEAF.right() - u * LEAF.width();
        for (y, v) in [(l.top(), LEAF.top()), (l.bottom(), LEAF.bottom())] {
            m.vertices.push(egui::epaint::Vertex { pos: place(u, y), uv: cell.min + vec2(x, v) * cell.size(), color: c });
        }
    }
    for i in 0..STRIPS as u32 {
        let a = base + i * 2;
        m.indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
    }
}

/// The dial of a door that's shut, so far round.
fn dial(m: &mut Mesh, b: Rect, turns: f32, front: usize, c: Color32) {
    const SIDES: u32 = 28;
    let cell = sixth(front, DOORS);
    let (sin, cos) = (turns * std::f32::consts::TAU).sin_cos();
    let base = m.vertices.len() as u32;
    let put = |m: &mut Mesh, d: Vec2| {
        // (What's seen there is what was that much further back.)
        let from = vec2(d.x * cos + d.y * sin, d.y * cos - d.x * sin);
        m.vertices.push(egui::epaint::Vertex { pos: b.min + (DIAL.0 + d) * b.size(), uv: cell.min + (DIAL.0 + from) * cell.size(), color: c });
    };
    put(m, Vec2::ZERO);
    for i in 0..SIDES {
        let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
        put(m, vec2(a.cos(), a.sin()) * DIAL.1);
    }
    for i in 0..SIDES {
        m.indices.extend([base, base + 1 + i, base + 1 + (i + 1) % SIDES]);
    }
}

fn named(kind: u8, n: u32) -> &'static str {
    NAMES[(kind.clamp(TEAPOT, CROWN) - 1) as usize][usize::from(n != 1)]
}

impl Sticky {
    fn places(&self, what: u8) -> Places {
        (0..BOXES).filter(|i| self.doors[*i].what == what).fold(0, |m, i| m | 1 << i)
    }

    fn stuck(&self) -> Places {
        (0..BOXES).filter(|i| self.doors[*i].stuck.is_some()).fold(0, |m, i| m | 1 << i)
    }

    /// What's in the boxes is that, whatever's been seen of it.
    fn settles(&mut self, boxes: &Boxes) {
        for (d, b) in self.doors.iter_mut().zip(boxes) {
            if d.what != *b && !(d.what == EMPTY && *b == 0) {
                *d = Door { stuck: d.stuck, ..Door::stands(*b) };
            }
        }
    }

    /// He's got nothing yet.
    fn begins_anew(&mut self) {
        (self.kind, self.n, self.times, self.paid) = (0, 0, self.night.map_or(1, |n| n.walls), None);
        self.doors.iter_mut().for_each(|d| d.stuck = None);
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        self.goal as u64
    }

    /// The sack as it was kept for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = (k.kept, k.play);
        let holds = (k.kept as u32).min(RULES.sack);
        if self.torn.is_some() || self.full {
            (self.torn, self.full, self.hung) = (None, false, k.clock);
        }
        (self.holds, self.goal) = (holds, holds);
        self.coming.clear();
    }

    /// It's day again.
    fn wakes(&mut self, k: &mut Kit, house: &mut dyn House) {
        if self.night.take().is_some() {
            house.music(Some("day"));
            k.actor.feels(0);
            self.begins_anew();
            for (i, d) in self.doors.iter_mut().enumerate() {
                let at = k.clock + spot(i).x as f64 * 0.03;
                d.goes(k.clock, at, at + 0.30, 0);
            }
            self.remembers(k);
        }
    }

    /// That's his now.
    fn sticks(&mut self, k: &mut Kit, i: usize, now: f64, lay: &Lay, house: &mut dyn House) {
        let what = self.doors[i].what;
        self.doors[i].stuck = Some(k.clock);
        self.n += 1;
        let (at, side, c) = (lay.at(i), lay.side(), GLOWS[(what as usize).min(11)]);
        house.sound(Sound { name: "splat", loud: 0.75, pan: pan(i), cents: climb(self.n as usize / 2).min(1_400) });
        k.fx.add(Bit { at, size: (side * 0.6, side * 1.5), born: now, life: 0.30, cell: bit::RING, c: GOLD, a: 0.85, layer: Layer::Board, ..Default::default() });
        k.fx.sparks(now, at, 8, side * 3.6, side * 0.14, c[1], 0.5, Layer::Board);
        // The jam goes everywhere.
        let from = print(lay, i);
        for j in 0..6 {
            let a = (j as f32 + k.fx.dice().range(0.0, 1.0)) / 6.0 * std::f32::consts::TAU;
            let (v, big) = (k.fx.dice().range(0.8, 2.0) * side, k.fx.dice().range(0.04, 0.09) * side);
            k.fx.add(Bit { at: from, vel: vec2(a.cos(), a.sin()) * v, fall: side * 9.0, size: (big, big * 0.4), born: now, life: 0.45, cell: bit::DOT, c: JAM, light: false, layer: Layer::Board, ..Default::default() });
        }
        if what == RACCOON {
            self.times += self.night.map_or(1, |n| n.walls);
            house.sound(Sound { name: "chitter", loud: 0.9, pan: pan(i), cents: 0 });
            k.flights.push(Flight { from: at, to: on(lay, PLATE.0), since: k.clock + 0.10, long: 0.50, arch: 0.5, what: Flies::Times(self.times) });
            k.fx.add(Bit { at, size: (side * 0.8, side * 2.2), born: now, life: 0.45, cell: bit::RING, c: ROSE, layer: Layer::Board, ..Default::default() });
        }
    }

    /// What he has goes off to there, one after another (from the first box to the last): when each of them's there.
    fn carries(&mut self, k: &mut Kit, at: Places, to: Pos2, apart: f64, long: f32, lay: &Lay) -> Vec<f64> {
        let mut there = Vec::new();
        for (j, i) in each(at).enumerate() {
            let d = &mut self.doors[i];
            if d.what == 0 || d.what == EMPTY {
                continue;
            }
            let (from, s) = lies(lay, i, d.what);
            let since = k.clock + j as f64 * apart;
            k.flights.push(Flight { from, to, since, long, arch: 0.7, what: Flies::Symbol(d.what as usize - 1, s / lay.side()) });
            (d.what, d.stuck) = (EMPTY, None);
            there.push(since + long as f64);
        }
        there
    }

    // ---------------------------------------------------------------- how it's drawn

    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let area = lay.area;
        let (Some(fx), Some(day)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let r = Rect::from_center_size(area.center(), area.size() * 1.03).translate(hall + vec2((now * 0.10).sin() as f32 * area.width() * 0.005, (now * 0.08).cos() as f32 * area.height() * 0.004));
        let uv_ = cover(vec2(16.0, 9.0), r, (0.5, 0.5));
        if self.deep < 1.0 {
            pic(p, day.id(), uv_, r.center(), r.size(), 0.0, Color32::WHITE);
        }
        if let Some(t) = k.art.here("night", How::AsItIs).filter(|_| self.deep > 0.0) {
            pic(p, t.id(), uv_, r.center(), r.size(), 0.0, ink(Color32::WHITE, self.deep));
        }
        // (A place in the room's picture, on the page.)
        let at = |x: f32, y: f32| r.min + vec2((x - uv_.left()) / uv_.width(), (y - uv_.top()) / uv_.height()) * r.size();
        let big = r.height() / uv_.height();
        // The fire in the stove, and the lamp.
        let flick = 0.5 + 0.28 * (now as f32 * 9.1).sin() * (now as f32 * 5.3).cos() + 0.22 * (now as f32 * 3.7).sin();
        pic(p, fx.id(), uv(bit::SOFT), at(0.163, 0.73), Vec2::splat(big * (0.52 + 0.05 * flick)), 0.0, light(FIRE, (0.34 + 0.16 * flick) * (1.0 - 0.35 * self.deep)));
        pic(p, fx.id(), uv(bit::SOFT), at(0.752, 0.22), Vec2::splat(big * 0.75), 0.0, light(FIRE, 0.22 * (1.0 - self.deep)));
        pic(p, fx.id(), uv(bit::SOFT), at(0.96, 0.32), Vec2::splat(big * 0.95), 0.0, light(MOON, 0.12 + 0.14 * self.deep));
        // It's a little darker behind the wall, so that what's in it is what's looked at.
        pic(p, fx.id(), uv(bit::SOFT), lay.frame.center() + vec2(100.0, 0.0) * lay.k, lay.frame.size() * vec2(1.45, 1.5), 0.0, ink(NIGHT, 0.34));
        let mut m = Mesh::with_texture(fx.id());
        // What rises from the pot.
        for i in 0..5u64 {
            let t = (now * 0.16 + i as f64 * 0.2).fract() as f32;
            let to = at(0.14 + 0.012 * (now as f32 * 0.9 + i as f32 * 1.7).sin() * (1.0 + t), 0.545 - 0.20 * t);
            quad(&mut m, uv(bit::SMOKE + (i % 3) as u8), to, Vec2::splat(big * (0.05 + 0.10 * t)), i as f32 + t, light(CREAM, 0.16 * (t * std::f32::consts::PI).sin()));
        }
        // Snow at the window by day, and what's in the air of the kitchen.
        for i in 0..18u64 {
            let t = (now * (0.10 + 0.08 * hash(i, 1) as f64) + hash(i, 2) as f64).fract() as f32;
            let to = at(0.922 + 0.075 * hash(i, 3) + 0.006 * (now as f32 + i as f32).sin(), 0.16 + 0.48 * t);
            quad(&mut m, uv(bit::SOFT), to, Vec2::splat(big * (0.006 + 0.007 * hash(i, 4))), 0.0, light(CREAM, 0.9 * (t * std::f32::consts::PI).sin() * (1.0 - self.deep)));
        }
        for i in 0..26u64 {
            let t = (now * (0.010 + 0.014 * hash(i, 5) as f64) + hash(i, 6) as f64).fract() as f32;
            let to = pos2(area.left() + area.width() * (hash(i, 7) + 0.04 * ((now * 0.21) as f32 + i as f32).sin()), area.bottom() - area.height() * (0.05 + 0.95 * t));
            let a = (0.5 + 0.5 * ((now * 0.7) as f32 + i as f32 * 2.1).sin()) * (t * 6.0).min(1.0) * (1.0 - t).min(0.4) * 1.3;
            quad(&mut m, uv(bit::SOFT), to, Vec2::splat(area.height() * (0.006 + 0.010 * hash(i, 8))), 0.0, light(mix(CREAM, MOON, self.deep), a * 0.42));
        }
        p.add(Shape::mesh(m));
    }

    /// The wall of boxes, and what's in them.
    fn wall(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(doors)) = (k.art.here("fx", How::AsItIs), k.art.here("doors", How::AsItIs)) else { return };
        let (Some(syms), Some(white)) = (k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        let (r, clock, side) = (lay.reels, k.clock, lay.side());
        let dot = Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO);
        let ground = r.expand2(vec2(14.0, 22.0) * lay.k);
        let (hi, lo) = (Color32::from_rgb(26, 28, 34), Color32::from_rgb(12, 12, 16));
        pic4(p, fx.id(), dot, ground, [hi, hi, lo, lo]);
        let clip = p.with_clip_rect(ground.intersect(p.clip_rect()));
        let (mut walls, mut under, mut things, mut whites, mut prints, mut shades, mut leaves) =
            (Mesh::with_texture(doors.id()), Mesh::with_texture(fx.id()), Mesh::with_texture(syms.id()), Mesh::with_texture(white.id()), Mesh::with_texture(syms.id()), Mesh::with_texture(fx.id()), Mesh::with_texture(doors.id()));
        let mut edges = Vec::new();
        // (By night they're brass, and lined with red.)
        let looks = |day: usize, night: usize| [(day, if self.deep >= 1.0 { 0.0 } else { 1.0 }), (night, self.deep)].into_iter().filter(|(_, a)| *a > 0.0);
        let lit = self.paid.filter(|_| self.stuck() != 0).map(|s| (clock - s) as f32);
        let dusk = self.dusk.now(clock, lit.is_some());
        for (i, d) in self.doors.iter().enumerate() {
            let mut b = whole(lay, i);
            let (mut open, mut what) = d.seen(clock);
            let since = (clock - d.rests) as f32;
            if let Some((_, from)) = self.peep.filter(|q| q.0 == i && open <= 0.0) {
                // (Somebody has a look round, and is gone again.)
                let t = (clock - from) as f32;
                open = 0.60 * smooth(t, 0.0, 0.35) * (1.0 - smooth(t, PEEPS - 0.16, PEEPS));
                what = RACCOON;
            }
            if open <= 0.0 {
                if d.what == 0 && (0.0..0.17).contains(&since) && d.shuts > 0.0 {
                    // (It rattles, but it stays shut.)
                    b = b.translate(vec2((since * 95.0).sin() * side * 0.011 * (1.0 - since / 0.17), 0.0));
                }
                for (cell, a) in looks(SHUT_DAY, SHUT_NIGHT) {
                    quad(&mut walls, sixth(cell, DOORS), b.center(), b.size(), 0.0, ink(Color32::WHITE, a));
                    let turn = d.turn(clock);
                    if turn != 0.0 {
                        dial(&mut leaves, b, turn, cell, ink(Color32::WHITE, a));
                    }
                }
                continue;
            }
            let nothing = what == EMPTY || what == 0;
            for (cell, a) in looks(VELVET, RED) {
                quad(&mut walls, sixth(cell, DOORS), b.center(), b.size(), 0.0, ink(Color32::WHITE, a));
            }
            if self.peep.is_some_and(|q| q.0 == i && d.seen(clock).0 <= 0.0) {
                quad(&mut walls, sixth(DARK, DOORS), b.center(), b.size(), 0.0, Color32::WHITE);
            }
            let hole = within(b, HOLE);
            // What's stuck lies in golden light; and there's light in each of them as it springs open.
            let c = GLOWS[if nothing { 0 } else { what as usize }];
            if let Some(s) = d.stuck {
                let t = (clock - s) as f32;
                let beat = 0.50 + 0.07 * (now as f32 * 2.4 + spot(i).x * 0.7 + spot(i).y).sin() + 0.5 * (1.0 - over(t, 0.0, 0.35));
                let paid = lit.map_or(0.0, |t| 0.5 * (1.0 - over(t, 0.25, 0.8)));
                quad(&mut under, uv(bit::SOFT), hole.center(), hole.size() * 1.55, 0.0, light(GOLD, (beat + paid) * over(t, 0.0, 0.08)));
            }
            if since >= 0.0 && since < 0.40 && !nothing {
                quad(&mut under, uv(bit::SOFT), hole.center(), hole.size() * 1.5, 0.0, light(c[1], 0.75 * (1.0 - over(since, 0.05, 0.40))));
            }
            if !nothing {
                let (mut at, s) = lies(lay, i, what);
                let mut big = if since >= 0.0 { 0.70 + 0.30 * back(over(since, 0.02, 0.24)) } else { 1.0 };
                let mut turn = 0.0;
                let mut bright = 0.0f32;
                if let Some(s_) = d.stuck {
                    let t = (clock - s_) as f32;
                    big *= 1.0 + 0.26 * (1.0 - back(over(t, 0.0, 0.26)));
                    bright = 0.85 * (1.0 - over(t, 0.0, 0.16));
                    if let Some(t) = lit {
                        // They hop, one after another, as they're paid.
                        let u = over(t - (spot(i).x + spot(i).y) * 0.028, 0.0, 0.30);
                        at.y -= side * 0.10 * (u * std::f32::consts::PI).sin();
                        big *= 1.0 + 0.07 * (u * std::f32::consts::PI).sin();
                        bright = bright.max(0.35 * (u * std::f32::consts::PI).sin());
                    }
                }
                if what == RACCOON {
                    turn = 0.035 * (now as f32 * 3.1 + i as f32).sin();
                } else if what == KEY {
                    turn = 0.06 * (now as f32 * 2.2 + i as f32).sin();
                    let a = 0.55 + 0.20 * (now as f32 * 3.4 + i as f32).sin();
                    quad(&mut under, uv(bit::SOFT), hole.center(), hole.size() * 1.25, 0.0, light(GOLD, a));
                }
                let foot = pos2(at.x, hole.bottom() - side * 0.045);
                quad(&mut under, uv(bit::SOFT), foot, vec2(s * 0.92, s * 0.26), 0.0, ink(Color32::BLACK, 0.55));
                // (What isn't his steps back while he's paid for what is.)
                let tint = if d.stuck.is_none() && what != KEY { Color32::from_gray((255.0 - 135.0 * dusk) as u8) } else { Color32::WHITE };
                let sheet = sixteenth(what as usize - 1);
                quad(&mut things, sheet, at, Vec2::splat(s * big), turn, tint);
                // Now and then one of them catches the light.
                let gleam = ((now * 0.12 + hash(i as u64, 40) as f64).fract() as f32 - 0.94) / 0.06;
                if gleam > 0.0 && what <= CROWN {
                    bright = bright.max(0.16 * (gleam * std::f32::consts::PI).sin());
                }
                if bright > 0.0 {
                    shines(&mut things, &mut whites, sheet, at, Vec2::splat(s * big), turn, bright);
                }
                if matches!(what, EMERALD | RUBY | BARS | DIAMOND | CROWN) {
                    let t = (now * 0.37 + hash(i as u64, 41) as f64).fract() as f32;
                    let n = (now * 0.37 + hash(i as u64, 41) as f64) as u64;
                    let to = at + vec2(hash(n, 42 + i as u64) - 0.5, hash(n, 43 + i as u64) - 0.62) * s * 0.55;
                    let a = (over(t, 0.0, 0.10) * (1.0 - over(t, 0.10, 0.28))).powi(2);
                    if a > 0.0 {
                        quad(&mut shades, uv(bit::GLINT), to, Vec2::splat(s * 0.42 * (0.6 + 0.4 * a)), t, light(Color32::WHITE, a));
                    }
                }
                if let Some(s_) = d.stuck {
                    let t = (clock - s_) as f32;
                    let pop = 1.0 + 0.9 * (1.0 - back(over(t, 0.0, 0.18)));
                    quad(&mut prints, sixteenth(PAW), print(lay, i), Vec2::splat(side * 0.36 * pop), (hash(i as u64, 44) - 0.5) * 0.9, ink(Color32::WHITE, over(t, 0.0, 0.05)));
                }
            }
            // Its door, and the shade that throws.
            let hinge = pos2(hole.right() - hole.width() * 0.05, hole.center().y);
            quad(&mut shades, uv(bit::SOFT), hinge, vec2(hole.width() * (0.42 + 0.9 * (1.0 - open.min(1.0))), hole.height() * 1.25), 0.0, ink(Color32::BLACK, 0.45));
            for (cell, a) in looks(SHUT_DAY, SHUT_NIGHT) {
                leaf(&mut leaves, &mut edges, b, open, cell, ink(Color32::WHITE, a));
            }
        }
        clip.add(Shape::mesh(walls));
        // A light goes over all of that metal now and then.
        let sweep = (now * 0.115).fract() as f32;
        let x = r.left() + r.width() * (-0.35 + 2.4 * sweep);
        pic(&clip, fx.id(), uv(bit::SOFT), pos2(x, r.center().y), vec2(r.height() * 0.46, r.height() * 2.6), 0.42, light(mix(STEEL, GOLD, self.deep), 0.34));
        k.fx.draw(&clip, fx.id(), Layer::Under, now);
        for m in [under, things, whites, prints, shades, leaves] {
            if !m.is_empty() {
                clip.add(Shape::mesh(m));
            }
        }
        clip.extend(edges);
        // The frame's shade on them.
        let top = Rect::from_min_size(ground.min, vec2(ground.width(), r.height() * 0.05));
        pic4(&clip, fx.id(), dot, top, [ink(Color32::BLACK, 0.60), ink(Color32::BLACK, 0.60), Color32::TRANSPARENT, Color32::TRANSPARENT]);
        k.fx.draw(&clip, fx.id(), Layer::Board, now);
    }

    /// Where what hangs beside the wall is: what it hangs from, the end of its rope, and how far it leans. (It's drawn up out of sight, by so much.)
    fn rope(&self, lay: &Lay, up: f32, now: f64) -> (Pos2, Pos2, f32) {
        let r = part(lay, HANGS);
        let top = pos2(r.center().x, lay.area.top() - 6.0);
        let a = self.swing.0 + 0.012 * (now * 1.1).sin() as f32;
        (top, top + vec2(-a.sin(), a.cos()) * (r.top() - top.y - up * (r.bottom() - top.y + 20.0)), a)
    }

    /// Where things go into it.
    fn mouth(&self, lay: &Lay) -> Pos2 {
        let r = part(lay, HANGS);
        pos2(r.center().x - r.width() * 0.04, r.top() + r.height() * 0.19)
    }

    /// The sack; or, by night, the lantern, for as long as there's oil in it. And how much there is.
    fn hangs(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(sacks), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("sacks", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let r = part(lay, HANGS);
        let rope = |from: Pos2, to: Pos2| {
            let wide = (9.0 * lay.k).max(1.5);
            p.line_segment([from, to], Stroke::new(wide, IRON));
            p.line_segment([from - vec2(wide * 0.22, 0.0), to - vec2(wide * 0.22, 0.0)], Stroke::new(wide * 0.30, Color32::from_rgb(104, 100, 108)));
        };
        if self.deep < 1.0 {
            let (top, end, a) = self.rope(lay, self.deep, now);
            rope(top, end);
            let t = (k.clock - self.hung) as f32;
            let holds = if self.full { RULES.sack } else { self.holds };
            // (The fuller, the bigger; and it bulges as something drops into it.)
            let i = if self.torn.is_some() { 5 } else { [18, 42, 68, 88].iter().filter(|n| holds >= **n).count() };
            let strains = self.full && self.torn.is_none();
            let burst = self.torn.map_or(0.0, |s| 1.0 - over((k.clock - s) as f32, 0.0, 0.4));
            let shiver = if strains { vec2((now as f32 * 61.0).sin(), (now as f32 * 47.0).cos()) * r.width() * 0.012 } else { Vec2::ZERO };
            let new = back(over(t, 0.0, 0.35));
            let bulge = 1.0 + 0.05 * (self.swing.1.abs() / 1.2).min(1.0) + if strains { 0.03 + 0.03 * (now as f32 * 13.0).sin() } else { 0.0 } + 0.18 * burst;
            let size = r.size() * bulge * (0.6 + 0.4 * new);
            let mid = end + vec2(-a.sin(), a.cos()) * size.y * 0.485 + shiver;
            pic(p, fx.id(), uv(bit::SOFT), mid + vec2(r.width() * 0.10, r.height() * 0.08), r.size() * vec2(1.35, 1.15), 0.0, ink(Color32::BLACK, 0.50 * (1.0 - self.deep)));
            if i >= 4 {
                let b = 0.42 + 0.14 * (now as f32 * 4.0).sin() + burst;
                pic(p, fx.id(), uv(bit::SOFT), mid + vec2(0.0, r.height() * 0.08), Vec2::splat(r.height() * 1.25), 0.0, light(GOLD, b * (1.0 - self.deep)));
            }
            pic(p, sacks.id(), sixth(i, SACKS), mid, size, a, ink(Color32::WHITE, over(t, 0.0, 0.1)));
        }
        if let Some(n) = self.night.filter(|_| self.deep > 0.0) {
            let (top, end, a) = self.rope(lay, 1.0 - self.deep, now);
            rope(top, end);
            let burns = if n.left == 0 { 0.30 } else { (n.left as f32 / 6.0).clamp(0.45, 1.0) };
            let flick = 1.0 + 0.10 * (now as f32 * 11.0).sin() * (now as f32 * 7.3).cos() + if n.left == 0 { 0.35 * (now as f32 * 17.0).sin() } else { 0.0 };
            let size = Vec2::splat(r.height() * 0.98);
            let mid = end + vec2(-a.sin(), a.cos()) * size.y * 0.49;
            let flame = mid + vec2(0.0, size.y * 0.05);
            pic(p, fx.id(), uv(bit::SOFT), flame, Vec2::splat(r.height() * 2.3), 0.0, light(FIRE, 0.50 * burns * flick));
            pic(p, syms.id(), sixteenth(LANTERN), mid, size, a, mix(Color32::from_gray(150), Color32::WHITE, burns));
            pic(p, fx.id(), uv(bit::SOFT), flame, Vec2::splat(r.height() * 0.62), 0.0, light(Color32::from_rgb(255, 214, 132), 0.75 * burns * flick));
        }
        // How much there is: things in the sack, or spins till morning.
        let q = lay.meter;
        match &self.night {
            Some(n) if self.deep > 0.35 => {
                let words = match n.left {
                    0 => "the last one",
                    1 => "spin left",
                    _ => "spins left",
                };
                k.gauge(p, q, &n.left.to_string(), n.since, n.left as f32 / n.spins.max(1) as f32, words, [Color32::from_rgb(120, 56, 18), Color32::from_rgb(208, 118, 34)], now);
            }
            _ => {
                let holds = if self.full { RULES.sack } else { self.holds };
                let words = if self.torn.is_some() { "it tore".to_string() } else { format!("of {}", RULES.sack) };
                k.gauge(p, q, &holds.to_string(), self.hung.max(-100.0), holds as f32 / RULES.sack as f32, &words, [Color32::from_rgb(120, 22, 36), Color32::from_rgb(214, 34, 56)], now);
            }
        }
    }

    /// What's cut into the brass, in two lines.
    fn says(&self, k: &Kit) -> [String; 2] {
        let keys = self.places(KEY).count_ones();
        let his = || format!("{} {}{}", self.n, named(self.kind, self.n).to_uppercase(), if self.times > 1 { format!(" x{}", self.times) } else { String::new() });
        // (Millions as short as they can be said: they'd be too small to be read.)
        let sum = |n: u64| if n < 1_000_000 { commas(n) } else { short(n) };
        let more = || if self.n < BOXES as u32 { format!("ONE MORE PAYS {}", sum(k.chips(worth(&RULES, self.kind, self.n + 1) * self.times as u64))) } else { String::new() };
        let two = |a: &str, b: &str| [a.to_string(), b.to_string()];
        match &self.night {
            Some(n) if self.n == BOXES as u32 => ["EVERY LAST BOX".into(), format!("IN WALL {}", n.walls)],
            Some(_) if self.n > 0 => [his(), more()],
            Some(n) if n.walls > 1 => [format!("WALL {}", n.walls), format!("EVERYTHING PAYS x{}", n.walls)],
            Some(_) => two("SHH", "SHE'S ASLEEP"),
            None if keys >= KEYS && k.asking() => two("THREE KEYS", "ARE THE HEIST"),
            None if self.paid.is_some() => [his(), "INTO THE SACK".into()],
            None if self.n > 0 => [his(), more()],
            None if keys + 1 == KEYS && !k.still => two("TWO KEYS", "A THIRD IS THE HEIST"),
            None if self.holds >= 85 && self.torn.is_none() => ["THE SACK'S BULGING".into(), format!("{} MORE AND IT TEARS", RULES.sack - self.holds.min(RULES.sack - 1))],
            None => two("THREE ALIKE", "AND HE GRABS THEM"),
        }
    }

    /// Where a line of it is, in the frame's own dots: its middle, how high its capitals are, and its bow.
    fn cut(&self, words: &str, line: usize, alone: bool) -> (Pos2, f32, f32) {
        let (y, high) = if alone { (0.0, LINES[0].1) } else { LINES[line] };
        (PLATE.0 + vec2(0.0, y), self.letters.fits(words, high, FACE.x), PLATE.1 - y)
    }

    fn label(&self, k: &Kit, p: &Painter, lay: &Lay) {
        let Some(t) = k.art.here("brass", How::AsItIs) else { return };
        let says = self.says(k);
        let alone = says[1].is_empty();
        for (i, words) in says.iter().enumerate().filter(|w| !w.1.is_empty()) {
            let (mid, high, bow) = self.cut(words, i, alone);
            self.letters.draw(p, &t, words, on(lay, mid), high * lay.k, bow * lay.k, Color32::WHITE);
        }
    }

    fn himself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let foot = pos2(r.left() + r.width() * 0.50, r.bottom() - r.height() * 0.028);
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.10), r.size() * vec2(1.25, 1.0), 0.0, light(mix(CREAM, FIRE, 0.35 + 0.65 * self.deep), 0.20 + 0.08 * self.deep + 0.03 * (now as f32 * 1.3).sin()));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.86, r.width() * 0.16), 0.0, ink(Color32::BLACK, 0.72));
        if k.actor.draws(p, r, now, mix(Color32::WHITE, Color32::from_rgb(232, 224, 240), self.deep)) {
            return;
        }
        // (No film here: he stands still, but for his breath.)
        let Some(t) = k.art.here("him", How::AsItIs) else { return };
        let size = r.size() * vec2(1.0, 1.0 + 0.006 * (now as f32 * 1.8).sin());
        pic(p, t.id(), WHOLE, pos2(r.center().x, r.bottom() - size.y / 2.0), size, 0.0, Color32::WHITE);
    }
}

/// Where the paw's print is, on what's stuck.
fn print(lay: &Lay, i: usize) -> Pos2 {
    let hole = within(whole(lay, i), HOLE);
    hole.max - vec2(0.17, 0.17) * lay.side()
}

/// For how long the raccoon has a look, when nobody's playing.
const PEEPS: f32 = 1.7;

/// When he grabs the first of them; and how long he takes for each, when there are few and when there are many.
const GRAB: f32 = 0.13;
fn each_takes(n: u32) -> f32 {
    if n > 6 { 0.035 } else { 0.07 }
}

/// When the sack tears; and when each thing that falls out of it is in its box, after that.
const TEARS: f32 = 0.62;
const POURS: (f32, f32) = (0.055, 0.42);

/// When the first of what's his at night is seen, how far apart they are.
const DUSK: f32 = 1.15;
const FOUND: f32 = 0.09;

/// How long he takes over a wall that's been cleaned out.
const CLEANS: f32 = 1.75;

impl Scene for Sticky {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/sticky/numbers.json"),
        titles: include_str!("../assets/sticky/titles.json"),
        plate: Some(SLAB),
        letters: Some(("letters", include_str!("../assets/sticky/gilt.json"))),
        signs: include_str!("../assets/sticky/signs.json"),
        signed: &["CLEANED OUT!", "THE HEIST", "SOUP TIME!", "THE SACK TORE!", "ONE MORE NIGHT!"],
        gold: GOLD,
        night: NIGHT,
        lights: [GOLD, ROSE, FIRE, MOON, STEEL],
        sign: 1,
        asks: "What's he after tonight? Every way is worth the same.",
        home: "Enough for soup",
    };
    const CAST: Cast = Cast {
        film: "him",
        pieces: include_str!("../assets/sticky/him.json"),
        moods: &[Mood { stands: "stands1", into: &[None, Some("1to2")], sways: 0.0 }, Mood { stands: "stands2", into: &[Some("2to1"), None], sways: 0.0 }],
        acts: &[Act(&[("cheers1", 58), ("cheers2", 42)]), Act(&[("soups1", 99), ("cheers2", 42)]), Act(&[("grabs1", 42), ("grabs2", 38)])],
        joy: Some(CHEERS),
    };

    fn new() -> Sticky {
        // (Something to look at before the first spin: one of nearly everything there is.)
        let mut doors = [Door::stands(0); BOXES];
        for (i, what) in [(1, TEAPOT), (3, RUBY), (4, CROWN), (6, SOUP), (9, RACCOON), (11, DIAMOND), (12, KEY), (14, PEARLS), (17, BARS), (19, EMERALD)] {
            doors[i] = Door::stands(what);
        }
        Sticky {
            doors,
            spun: -100.0,
            first: false,
            kind: 0,
            n: 0,
            times: 1,
            paid: None,
            dusk: Default::default(),
            holds: 0,
            goal: 0,
            coming: Vec::new(),
            kept: (u64::MAX, 0),
            full: false,
            torn: None,
            hung: -100.0,
            swing: (0.0, 0.0),
            night: None,
            asked: false,
            deep: 0.0,
            peep: None,
            next: 7.0,
            still: None,
            letters: Letters::read(include_str!("../assets/sticky/letters.json")),
        }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Sticky(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        Lay::of(area, &PLACE)
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 0.95 * dots * 4.0) as u32).clamp(256, 2048);
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.06 * dots) as u32;
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "doors", How::AsItIs, ((lay.side() * BOX * 3.0 * dots) as u32).clamp(256, 1536)),
            a.pic(ctx, "brass", How::AsItIs, ((LINES[0].1 / 112.0 * 2048.0 * 1.4 * lay.k * dots) as u32).clamp(256, 2048)),
            a.pic(ctx, "sacks", How::AsItIs, ((HANGS.width() * lay.k * 3.0 * dots) as u32).clamp(192, 1536)),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.6 * dots) as u32).min(1300)),
            a.pic(ctx, "ways", How::AsItIs, ((area.height() * 1.5 * dots) as u32).min(2280)),
            a.pic(ctx, "back", How::AsItIs, sky),
            a.pic(ctx, "night", How::AsItIs, sky),
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.6 * dots) as u32).min(720)),
        ];
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        self.wakes(k, house);
        if (k.kept, k.play) != self.kept || self.torn.is_some() || self.full {
            self.remembers(k);
        }
        (self.still, self.peep) = (None, None);
        (self.holds, self.next) = (self.goal, k.clock + 7.0);
        self.coming.clear();
        self.begins_anew();
        if spun {
            (self.spun, self.first) = (k.clock, true);
            for (i, d) in self.doors.iter_mut().enumerate() {
                d.goes(k.clock, k.clock + spot(i).x as f64 * 0.018, f64::INFINITY, 0);
            }
            house.sound(Sound { name: "spin", loud: 0.8, pan: 0.0, cents: 0 });
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        // (Nothing came of it: they stay shut.)
        for d in self.doors.iter_mut().filter(|d| d.rests.is_infinite()) {
            d.goes(k.clock, k.clock, k.clock + 0.3, 0);
        }
        self.first = false;
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        self.wakes(k, house);
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        let side = lay.side();
        match beat {
            Beat::Opens { at, boxes } => {
                let night = self.night.is_some();
                let first = std::mem::take(&mut self.first);
                if !first {
                    house.sound(Sound { name: "shut", loud: if self.n > 0 { 0.65 } else { 0.55 }, pan: 0.0, cents: 0 });
                }
                let mut from = if first { since.max(self.spun + 0.30) } else { since + (SHUT + 0.07) as f64 };
                let mut last = from;
                let n = at.count_ones();
                if n <= 6 {
                    // So few of them are left that each is worth a look, and the last ones more than that.
                    for (j, i) in each(*at).enumerate() {
                        self.doors[i].goes(since, since, from, boxes[i]);
                        last = from;
                        from += if n - j as u32 <= 3 { 0.24 } else { 0.11 };
                    }
                } else {
                    let (apart, row) = if first { (0.085, 0.020) } else { (0.045, 0.012) };
                    let mut keys = if night { 0 } else { self.places(KEY).count_ones() };
                    let mut teased = false;
                    for c in 0..COLS {
                        let all: Vec<usize> = (c * ROWS..(c + 1) * ROWS).filter(|i| at >> i & 1 != 0).collect();
                        for i in &all {
                            last = from + row * (i % ROWS) as f64;
                            self.doors[*i].goes(since, since, last, boxes[*i]);
                            keys += u32::from(!night && boxes[*i] == KEY);
                        }
                        if all.is_empty() {
                            continue;
                        }
                        // (There are two keys out: the rest of them take their time.)
                        from += apart;
                        if keys + 1 == KEYS && c + 1 < COLS {
                            from += if first { 0.34 } else { 0.18 };
                            if !std::mem::replace(&mut teased, true) {
                                house.sound(Sound { name: "tease", loud: 0.7, pan: 0.0, cents: 0 });
                            }
                        }
                    }
                }
                (last - since) as f32 + SWING + 0.07
            }
            Beat::Grabs { kind, at, .. } => {
                self.kind = *kind;
                let n = at.count_ones();
                GRAB + n as f32 * each_takes(n) + 0.20
            }
            Beat::Soup { at } => {
                k.hush();
                let i = *at as usize;
                k.say("SOUP TIME!", lay.reels.center() + vec2(0.0, lay.cell.y * if i % ROWS < 2 { 1.0 } else { -1.0 }), 1.0, GOLD);
                house.sound(Sound { name: "slurp", loud: 0.95, pan: pan(i), cents: 0 });
                k.fx.add(Bit { at: lay.at(i), size: (side * 0.6, side * 1.8), born: now, life: 0.4, cell: bit::RING, c: GLOWS[SOUP as usize][1], layer: Layer::Board, ..Default::default() });
                let to = lay.him.map_or(lay.reels.center(), |r| pos2(r.left() + r.width() * 0.44, r.top() + r.height() * 0.40));
                self.carries(k, 1 << i, to, 0.0, 0.55, lay);
                0.90
            }
            Beat::Pays { kind, n, times, pays } => {
                (self.kind, self.n, self.times, self.paid) = (*kind, *n, *times, Some(since));
                let mine: Vec<Pos2> = each(self.stuck()).map(|i| lay.at(i)).collect();
                let mid = (mine.iter().fold(Vec2::ZERO, |a, b| a + b.to_vec2()) / mine.len().max(1) as f32).to_pos2();
                k.hush();
                if *pays > 0 {
                    k.tells(*pays, &mine, mid, (0.50 + 0.035 * *n as f32).min(1.1), 0.0, lay);
                }
                house.sound(Sound { name: "win", loud: 0.85, pan: 0.0, cents: climb((*n as usize).saturating_sub(3)) });
                if *n >= 9 || *pays >= 1_500 {
                    house.sound(Sound { name: "slam", loud: 0.75, pan: 0.0, cents: 0 });
                    k.fx.shake(now, 5.0, 0.3);
                    k.glad(CHEERS, 0.5, now);
                }
                for at in &mine {
                    k.fx.sparks(now, *at, 4, side * 3.0, side * 0.12, GOLD, 0.5, Layer::Board);
                }
                // (By day it's as it lay there, and times what the raccoons make of it.)
                k.mult = 0;
                k.banks(*pays, 0.28);
                match &self.night {
                    Some(n) if n.left == 0 => 1.35,
                    Some(_) => 0.70,
                    None => 0.52,
                }
            }
            Beat::Sack { holds } => {
                self.goal = *holds;
                let to = self.mouth(lay);
                let there = self.carries(k, self.stuck(), to, 0.045, 0.42, lay);
                let last = there.last().map_or(0.0, |t| (t - since) as f32);
                self.coming = there;
                // (They're on their way: that needn't be waited for, but when the sack's about to tear.)
                if matches!(next.front(), Some(Beat::Tears { .. })) { last + 0.20 } else { 0.26 }
            }
            Beat::Tears { at, boxes, .. } => {
                self.begins_anew();
                self.full = true;
                house.sound(Sound { name: "stretch", loud: 0.9, pan: -0.5, cents: 0 });
                // What's to come out of it falls into the boxes one after another; the others stay shut.
                let n = at.count_ones();
                let mut j = 0;
                for i in 0..BOXES {
                    if boxes[i] == KEY {
                        continue;
                    }
                    let mine = at >> i & 1 != 0;
                    let rests = since + (TEARS + if mine { j as f32 * POURS.0 + POURS.1 - 0.13 } else { 0.35 }) as f64;
                    j += usize::from(mine);
                    self.doors[i].goes(since, since, rests, boxes[i]);
                }
                TEARS + n as f32 * POURS.0 + POURS.1 + 0.30
            }
            Beat::Over { paid } => {
                if *paid > 0 && next.is_empty() { 0.18 } else { 0.05 }
            }
            Beat::Heist { at, big } => {
                self.asked = *big;
                if *at == 0 {
                    house.sound(Sound { name: "keys", loud: 0.9, pan: 0.0, cents: 0 });
                }
                f32::INFINITY
            }
            Beat::Night { kind, spins, at, boxes, .. } => {
                self.night = Some(Heist { spins: *spins, left: *spins, walls: 1, since });
                self.begins_anew();
                self.kind = *kind;
                k.fresh();
                k.counts_from(k.paid);
                k.cards_down();
                k.actor.feels(1);
                house.music(Some("night"));
                house.sound(Sound { name: "vault", loud: 1.0, pan: 0.0, cents: 0 });
                k.say("THE HEIST", lay.reels.center(), 1.15, GOLD);
                k.fx.shake(now, 8.0, 0.45);
                k.fx.flash(now, MOON, 0.18, 0.4);
                self.finds(since + DUSK as f64, *at, boxes, since);
                DUSK + at.count_ones() as f32 * FOUND + 0.45
            }
            Beat::Turn { left } => {
                self.paid = None;
                if let Some(n) = &mut self.night {
                    (n.left, n.since) = (*left, since);
                }
                house.sound(Sound { name: if *left == 0 { "last" } else { "tick" }, loud: if *left == 0 { 0.9 } else { 0.6 }, pan: -0.4, cents: 0 });
                self.swing.1 += 0.25;
                if *left == 0 { 0.45 } else { 0.07 }
            }
            Beat::Keys { at, .. } => {
                k.hush();
                k.say("ONE MORE NIGHT!", lay.reels.center(), 1.0, GOLD);
                house.sound(Sound { name: "more", loud: 0.95, pan: 0.0, cents: 0 });
                let r = part(lay, HANGS);
                self.coming = self.carries(k, *at, pos2(r.center().x, r.top() + r.height() * 0.55), 0.10, 0.50, lay);
                0.50 + at.count_ones() as f32 * 0.10 + 0.35
            }
            Beat::Cleaned { .. } => {
                k.hush();
                k.say("CLEANED OUT!", lay.reels.center(), 1.2, GOLD);
                house.sound(Sound { name: "clean", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.flash(now, GOLD, 0.35, 0.45);
                k.fx.shake(now, 12.0, 0.6);
                f32::INFINITY
            }
            Beat::Most => {
                k.most(RULES.most);
                0.4
            }
        }
    }

    fn does(&self, _k: &Kit, beat: &Beat) -> Option<Cue> {
        let does = |act, after| Some(Cue { act, after, waited: 0.0 });
        match beat {
            // (Where it's worth having: his arms full of it at once, or a good deal by now.)
            Beat::Grabs { at, n, .. } if at.count_ones() >= 4 || *n >= 7 => does(GRABS, 0.45),
            Beat::Soup { .. } => does(SOUPS, 0.60),
            Beat::Tears { .. } => does(CHEERS, TEARS + 0.80),
            Beat::Cleaned { .. } => does(CHEERS, 0.80),
            _ => None,
        }
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Opens { .. } => 0.8,
            Beat::Grabs { at, .. } => GRAB + at.count_ones() as f32 * each_takes(at.count_ones()) + 0.20,
            Beat::Soup { .. } => 0.90,
            Beat::Pays { .. } => 0.52,
            Beat::Sack { .. } => 0.26,
            Beat::Tears { at, .. } => TEARS + at.count_ones() as f32 * POURS.0 + POURS.1 + 0.30,
            Beat::Over { .. } => 0.05,
            Beat::Heist { .. } => f32::INFINITY,
            Beat::Night { at, .. } => DUSK + at.count_ones() as f32 * FOUND + 0.45,
            Beat::Turn { left } => if *left == 0 { 0.45 } else { 0.07 },
            Beat::Keys { .. } => 0.95,
            Beat::Cleaned { .. } => CLEANS + 1.0,
            Beat::Most => 0.4,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Opens { boxes, .. } => {
                if t >= d.long {
                    self.settles(boxes);
                }
                t >= d.long
            }
            Beat::Grabs { at, n, times, pays, .. } => {
                let all: Vec<usize> = each(*at).collect();
                while (d.step as usize) < all.len() && t >= GRAB + d.step as f32 * each_takes(all.len() as u32) {
                    self.sticks(k, all[d.step as usize], now, lay, house);
                    d.step += 1;
                    if d.step as usize == all.len() && self.night.is_none() {
                        // What it's come to as it lies there; and times so many.
                        (k.won, k.mult) = (pays / *times as u64, *times);
                        k.counts(k.paid + k.won, 0.2);
                    }
                }
                if t >= d.long {
                    (self.n, self.times) = (*n, *times);
                }
                t >= d.long
            }
            Beat::Tears { kind, at, boxes } => {
                if d.step == 0 && t >= TEARS {
                    d.step = 1;
                    (self.torn, self.full, self.kind) = (Some(k.clock), false, *kind);
                    (self.holds, self.goal) = (0, 0);
                    self.swing.1 += 2.2;
                    k.say("THE SACK TORE!", lay.reels.center() - vec2(0.0, lay.cell.y * 0.5), 1.1, GOLD);
                    house.sound(Sound { name: "rip", loud: 1.0, pan: -0.5, cents: 0 });
                    house.sound(Sound { name: "pour", loud: 0.9, pan: -0.2, cents: 0 });
                    let from = part(lay, HANGS).center() + vec2(0.0, 0.1 * HANGS.height()) * lay.k;
                    k.fx.flash(now, GOLD, 0.30, 0.35);
                    k.fx.shake(now, 9.0, 0.5);
                    k.fx.sparks(now, from, 40, side * 7.0, side * 0.2, GOLD, 0.9, Layer::Over);
                    for (j, i) in each(*at).enumerate() {
                        let (to, s) = lies(lay, i, *kind);
                        k.flights.push(Flight { from, to, since: k.clock + (j as f32 * POURS.0) as f64, long: POURS.1, arch: 1.1, what: Flies::Symbol(*kind as usize - 1, s / side) });
                    }
                }
                let all: Vec<usize> = each(*at).collect();
                while d.step > 0 && (d.step as usize) <= all.len() && t >= TEARS + (d.step - 1) as f32 * POURS.0 + POURS.1 {
                    self.sticks(k, all[d.step as usize - 1], now, lay, house);
                    d.step += 1;
                }
                if t >= d.long {
                    self.settles(boxes);
                }
                t >= d.long
            }
            Beat::Heist { at, .. } => {
                let all: Vec<usize> = each(*at).collect();
                while (d.step as usize) < all.len() && t >= d.step as f32 * 0.17 {
                    let (i, n) = (all[d.step as usize], d.step as usize);
                    let at = lay.at(i);
                    self.doors[i].stuck = None;
                    house.sound(Sound { name: "key", loud: 1.0, pan: pan(i), cents: climb(n * 2) });
                    k.fx.add(Bit { at, size: (side * 0.6, side * 2.6), born: now, life: 0.6, cell: bit::RING, c: GOLD, layer: Layer::Over, ..Default::default() });
                    k.fx.sparks(now, at, 22, side * 5.0, side * 0.17, GOLD, 0.8, Layer::Over);
                    k.fx.shake(now, 4.0, 0.25);
                    d.step += 1;
                    if d.step as usize == all.len() {
                        house.sound(Sound { name: "keys", loud: 0.9, pan: 0.0, cents: 0 });
                    }
                }
                let when = if all.is_empty() { 0.50 } else { all.len() as f32 * 0.17 + 0.55 };
                if d.step as usize == all.len() && t >= when {
                    d.step += 1;
                    k.asks();
                }
                // (It's over once it's picked, and what comes of that has come.)
                k.answered() && more
            }
            Beat::Night { at, boxes, .. } => self.found(k, d.since + DUSK as f64, *at, boxes, &mut d.step, t >= d.long, now, lay, house),
            Beat::Keys { at, left } => {
                if t >= d.long
                    && let Some(n) = &mut self.night
                {
                    (n.left, n.spins) = (*left, n.spins + at.count_ones());
                }
                t >= d.long
            }
            Beat::Cleaned { walls, at, boxes } => {
                // All that he has goes into his own sack; every door slams; and the next wall's worth more.
                if d.step == 0 && t >= 0.55 {
                    d.step = 1;
                    let to = lay.him.map_or(pos2(lay.area.right(), lay.reels.center().y), |r| pos2(r.left() + r.width() * 0.62, r.top() + r.height() * 0.40));
                    self.coming = self.carries(k, self.stuck(), to, 0.030, 0.42, lay);
                    house.sound(Sound { name: "pour", loud: 0.9, pan: 0.4, cents: 0 });
                }
                if d.step == 1 && t >= CLEANS {
                    d.step = 2;
                    if let Some(n) = &mut self.night {
                        n.walls = *walls;
                    }
                    let kind = self.kind;
                    self.begins_anew();
                    self.kind = kind;
                    house.sound(Sound { name: "vault", loud: 0.9, pan: 0.0, cents: 200 });
                    k.fx.shake(now, 8.0, 0.35);
                    k.say(&format!("x{walls}"), lay.reels.center(), 1.7, GOLD);
                    self.finds(k.clock + 0.55, *at, boxes, k.clock);
                    d.long = t + 0.55 + at.count_ones() as f32 * FOUND + 0.45;
                }
                if d.step < 2 {
                    return false;
                }
                let (from, over_) = (d.since + (CLEANS + 0.55) as f64, t >= d.long);
                let mut step = d.step - 2;
                let done = self.found(k, from, *at, boxes, &mut step, over_, now, lay, house);
                d.step = step + 2;
                done
            }
            _ => t >= d.long,
        }
    }

    fn steps(&mut self, k: &mut Kit, dt: f32, now: f64, lay: &Lay, house: &mut dyn House) {
        let clock = k.clock;
        let side = lay.side();
        // What's kept is another sack than the one that's seen (another bet's, or it's only just been looked up).
        if k.still && self.night.is_none() && self.coming.is_empty() && self.torn.is_none() && !self.full && (k.kept, k.play) != self.kept {
            self.remembers(k);
        }
        if !k.still {
            self.still = None;
        } else {
            let long = clock - *self.still.get_or_insert(clock);
            // The night's over: after a moment it's day again. And there's a new sack where the old one tore.
            if self.night.is_some() && long > 0.9 {
                self.wakes(k, house);
            }
            if (self.torn.is_some() || self.full) && long > 0.8 {
                self.remembers(k);
                self.swing.1 += 0.8;
            }
        }
        let want = if self.night.is_some() { 1.0 } else { 0.0 };
        self.deep += (want - self.deep) * (1.0 - (-3.2 * dt).exp());
        if (want - self.deep).abs() < 0.004 {
            self.deep = want;
        }
        // It swings on its rope, less and less.
        let step = dt.min(0.05);
        self.swing.1 += (-36.0 * self.swing.0 - 2.0 * self.swing.1) * step;
        self.swing.1 = self.swing.1.clamp(-2.4, 2.4);
        self.swing.0 += self.swing.1 * step;
        // What's come to the sack drops into it. (By night it's a key for the lantern, or it's his own sack.)
        let before = self.coming.len();
        self.coming.retain(|t| *t > clock);
        let there = (before - self.coming.len()) as u32;
        if there > 0 {
            if self.night.is_none() {
                self.holds = if self.coming.is_empty() { self.goal } else { (self.holds + there).min(self.goal) };
                self.swing.1 += 0.34 * there as f32;
                house.sound(Sound { name: "loot", loud: 0.5, pan: -0.5, cents: climb((self.holds % 10) as usize) / 3 });
                k.fx.sparks(now, self.mouth(lay), 4, side * 2.4, side * 0.11, GOLD, 0.4, Layer::Over);
            } else {
                self.swing.1 += 0.30;
            }
        }
        // Each door's heard as it shuts, and as it springs open: not all of them, where they do it together.
        let (mut opens, mut latches) = (0, 0);
        for i in 0..BOXES {
            let d = self.doors[i];
            if !d.shut && clock >= d.shuts + SHUT as f64 {
                self.doors[i].shut = true;
            }
            if d.rested || clock < d.rests {
                continue;
            }
            self.doors[i].rested = true;
            let at = lay.at(i);
            match d.what {
                0 | EMPTY => {
                    if latches == 0 && self.first_of_column(i) {
                        latches += 1;
                        house.sound(Sound { name: "latch", loud: 0.32, pan: pan(i), cents: 0 });
                    }
                }
                what => {
                    if opens < 2 {
                        opens += 1;
                        house.sound(Sound { name: "open", loud: 0.60, pan: pan(i), cents: 40 * spot(i).y as i32 - 60 });
                    }
                    let c = GLOWS[what as usize];
                    k.fx.add(Bit { at, size: (side * 0.5, side * 1.3), born: now, life: 0.24, cell: bit::RING, c: c[1], a: 0.45, layer: Layer::Under, ..Default::default() });
                    match what {
                        KEY => {
                            house.sound(Sound { name: "key", loud: 0.95, pan: pan(i), cents: climb(self.places(KEY).count_ones().saturating_sub(1) as usize * 2) });
                            k.fx.sparks(now, at, 18, side * 4.5, side * 0.16, GOLD, 0.7, Layer::Board);
                            k.fx.add(Bit { at, size: (side * 0.5, side * 2.1), born: now, life: 0.5, cell: bit::RING, c: GOLD, layer: Layer::Board, ..Default::default() });
                        }
                        RACCOON => house.sound(Sound { name: "chitter", loud: 0.55, pan: pan(i), cents: 200 }),
                        SOUP => house.sound(Sound { name: "bowl", loud: 0.7, pan: pan(i), cents: 0 }),
                        _ => {}
                    }
                }
            }
        }
        // Somebody lives in there.
        if let Some((_, from)) = self.peep {
            if (clock - from) as f32 > PEEPS || !k.still {
                self.peep = None;
                self.next = clock + 5.0 + 6.0 * k.fx.dice().range(0.0, 1.0) as f64;
            }
        } else if k.still && self.night.is_none() && clock > self.next && !k.asking() {
            let shut: Vec<usize> = (0..BOXES).filter(|i| self.doors[*i].seen(clock).0 <= 0.0).collect();
            if shut.is_empty() {
                self.next = clock + 5.0;
            } else {
                self.peep = Some((shut[k.fx.dice().below(shut.len())], clock));
            }
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, _house: &mut dyn House) {
        self.backdrop(k, p, lay, hall, now);
        self.wall(k, p, lay, now);
        if let Some(f) = k.art.here("frame", How::AsItIs) {
            pic(p, f.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, mix(Color32::WHITE, Color32::from_rgb(178, 176, 216), self.deep * 0.8));
        }
        // Its name, over him: somebody's pulling at it from beyond the page's edge.
        let tug = (now as f32 * 0.35).fract();
        let tug = 3.0 * lay.k * (tug * 40.0).sin() * (1.0 - over(tug, 0.0, 0.16));
        if let (Some(r), Some(l)) = (k.name(lay, vec2(1_300.0, 655.0), lay.frame.right() - 40.0 * lay.k, PLACE.top / PLACE.him.y, now), k.art.here("logo", How::AsItIs)) {
            crate::put::note("name", r, "");
            pic(p, l.id(), WHOLE, r.center() + vec2(tug.clamp(0.0, 7.0), 0.0), r.size(), 0.0, ink(Color32::WHITE, 1.0 - k.dark));
        }
        self.hangs(k, p, lay, now);
        self.label(k, p, lay);
        self.himself(k, p, lay, now);
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        if let Some(t) = k.art.here("ways", How::AsItIs) {
            let size = fits(vec2(760.0, 760.0), vec2(r.width() * 0.88, r.height() * 0.54));
            let at = pos2(r.center().x, r.top() + r.height() * 0.325 + 2.0 * (now as f32 * 1.4 + way as f32).sin() * s);
            pic(p, t.id(), Rect::from_min_size(pos2(way as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)), at, size * (1.0 + 0.03 * hot), 0.0, ink(Color32::WHITE, a));
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(240, 224, 206));
        let w = RULES.ways[way];
        let (first, big) = (w.first[usize::from(self.asked)], self.asked);
        let begins = format!("{first} {} to begin with", named(w.kind, first));
        k.way(p, r, z, WAYS[way].0, &format!("{} spins", w.spins), &if big { format!("{} raccoons, too", RULES.gang) } else { WAYS[way].1.to_string() }, &begins, soft, a, house);
        // How wild it is: as many paws of three.
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            for j in 0..3 {
                let at = pos2(r.center().x + (j as f32 - 1.0) * 42.0 * z, r.top() + r.height() * 0.925);
                pic(p, t.id(), sixteenth(PAW), at, Vec2::splat(40.0 * z), 0.0, ink(if j <= way { Color32::WHITE } else { Color32::from_gray(70) }, a));
            }
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            pic(p, t.id(), sixteenth(SOUP as usize - 1), r.center(), fits(vec2(512.0, 512.0), r.size()), 0.03 * (now * 1.7).sin(), ink(Color32::WHITE, a));
        }
    }

    fn seated(&self) -> bool {
        self.night.is_some()
    }

    fn music(&self) -> &'static str {
        if self.night.is_some() { "night" } else { "day" }
    }

    fn badge(&self, way: u8) -> usize {
        // (The old lady's pot; the sack; the lantern; and the vault itself.)
        match way {
            1 => POT,
            2 => FULL,
            3 => LANTERN,
            4 => VAULT,
            _ => CROWN as usize - 1,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "Three alike, anywhere, and he grabs them.",
            "What he grabs sticks. The rest opens again.",
            "One more, and it all opens again.",
            "The raccoon goes for anything.",
            "Every raccoon's worth once more.",
            "Soup first. Then another go.",
            "A hundred things, and the sack tears.",
            "Three keys are the heist.",
            "That raccoon is with him.",
            "He came to rob the place, six years ago.",
            "Every chip in that sack, he won.",
        ]
    }
}

impl Sticky {
    /// Of its column, it's the first that comes to rest just then (one of them's heard for all).
    fn first_of_column(&self, i: usize) -> bool {
        (i / ROWS * ROWS..i).all(|j| (self.doors[j].rests - self.doors[i].rests).abs() > 0.2)
    }

    /// Every door shuts, and from then on those spring open one after another, with what's his from the first.
    fn finds(&mut self, from: f64, at: Places, boxes: &Boxes, since: f64) {
        for i in 0..BOXES {
            let n = each(at).position(|j| j == i);
            let rests = n.map_or(since + 0.45 + 0.03 * spot(i).x as f64, |n| from + n as f64 * FOUND as f64);
            self.doors[i].goes(since, since + 0.02 * spot(i).x as f64, rests, boxes[i]);
        }
    }

    /// And they stick, one after another. True once that's over.
    #[allow(clippy::too_many_arguments)]
    fn found(&mut self, k: &mut Kit, from: f64, at: Places, boxes: &Boxes, step: &mut u32, over_: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let all: Vec<usize> = each(at).collect();
        while (*step as usize) < all.len() && k.clock >= from + *step as f64 * FOUND as f64 + 0.14 {
            self.sticks(k, all[*step as usize], now, lay, house);
            *step += 1;
        }
        if over_ {
            self.settles(boxes);
        }
        over_
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What lies in a box is whole in it, in the very middle of it, and big enough to be told at a glance. (A raccoon sits on its sill.)
    #[test]
    fn it_lies_whole_in_its_box() {
        let sheet = image::load_from_memory(file("symbols").unwrap()).unwrap().into_rgba8();
        let n = sheet.width() as f32;
        for (w, h) in [(1288.0, 816.0), (640.0, 480.0), (420.0, 700.0)] {
            let lay = Lay::of(Rect::from_min_size(Pos2::ZERO, vec2(w, h)), &PLACE);
            let hole = within(whole(&lay, 6), HOLE);
            for what in TEAPOT..=KEY {
                let r = sixteenth(what as usize - 1);
                let (x0, y0, side) = ((r.left() * n).round() as u32, (r.top() * n).round() as u32, (r.width() * n).round() as u32);
                let (mut seen, mut left, mut right, mut top, mut foot) = (0, side, 0, side, 0);
                for (x, y) in (0..side).flat_map(|y| (0..side).map(move |x| (x, y))) {
                    if sheet.get_pixel(x0 + x, y0 + y).0[3] > 60 {
                        (seen, left, right, top, foot) = (seen + 1, left.min(x), right.max(x + 1), top.min(y), foot.max(y + 1));
                    }
                }
                assert!(seen > 0, "{what} isn't in the sheet");
                let (at, big) = lies(&lay, 6, what);
                let part = |v: u32| (v as f32 / side as f32 - 0.5) * big;
                let it = Rect::from_min_max(at + vec2(part(left), part(top)), at + vec2(part(right), part(foot)));
                if w > 1000.0 {
                    println!("{what}: {:.3} by {:.3} of its box, {:.3} and {:.3} off its middle", it.width() / hole.width(), it.height() / hole.height(), (it.center().x - hole.center().x) / hole.width(), (it.center().y - hole.center().y) / hole.height());
                }
                assert!((it.center().x - hole.center().x).abs() < hole.width() * 0.015, "{what} isn't in the middle of its box");
                if what == RACCOON {
                    assert!((it.bottom() - hole.bottom()).abs() < hole.height() * 0.012, "it doesn't sit on the sill: {it:?} in {hole:?}");
                } else {
                    assert!((it.center().y - hole.center().y).abs() < hole.height() * 0.015, "{what} isn't in the middle of its box");
                }
                assert!(it.width() < hole.width() * 0.995 && it.height() < hole.height() * 0.97, "{what} is bigger than its box: {it:?} in {hole:?}");
                assert!((it.width() / hole.width()).max(it.height() / hole.height()) > 0.70, "{what} is too small to be seen at a glance");
            }
        }
    }

    /// Whatever's cut into the brass over the doors is on its face: whole, clear of its rims and its rivets, and big enough to be read.
    #[test]
    fn its_words_stay_on_the_plate() {
        let frame = image::load_from_memory(file("frame").unwrap()).unwrap().into_rgb8();
        // (The face is bright, and what's round it is a dark groove.)
        let brass = |at: Pos2| *frame.get_pixel(at.x.round() as u32, at.y.round() as u32).0.iter().max().unwrap() > 100;
        let mut k = Kit::new(const { &Sticky::LOOK }, const { &Sticky::CAST });
        let mut s = Sticky::new();
        let mut said = std::collections::BTreeSet::new();
        let mut look = |s: &Sticky, k: &Kit| {
            let says = s.says(k);
            if !said.insert(says.clone()) {
                return;
            }
            let alone = says[1].is_empty();
            for (i, words) in says.iter().enumerate().filter(|w| !w.1.is_empty()) {
                assert!(s.letters.has(words), "not all of {words:?} can be written");
                let (mid, high, bow) = s.cut(words, i, alone);
                assert!(high >= 20.0, "{words:?} is too small to be read: {high}");
                let wide = s.letters.wide(words, high);
                assert!(wide <= FACE.x + 0.5 && (mid.y - PLATE.0.y).abs() + high / 2.0 <= FACE.y / 2.0, "{words:?} doesn't fit on it");
                // All round it, a hair further out than it is, there's nothing but brass.
                for n in 0..=60 {
                    for y in [-high / 2.0 - 4.0, 0.0, high / 2.0 + 4.0] {
                        let (t, r) = ((n as f32 / 60.0 - 0.5) * (wide + 8.0) / bow, bow - y);
                        let at = pos2(mid.x + r * t.sin(), mid.y + bow - r * t.cos());
                        assert!(brass(at), "{words:?} touches the rim at {at:?}");
                    }
                }
            }
            if !alone {
                let feet = |i: usize, way: f32| LINES[i].0 + way * s.cut(&says[i], i, false).1 / 2.0;
                assert!(feet(1, -1.0) - feet(0, 1.0) >= 8.0, "{says:?} stand on one another");
            }
        };
        // Before anything: how it's played, a sack that's nearly full, two keys, three of them.
        for holds in [0, 85, 91, 99] {
            s.holds = holds;
            look(&s, &k);
        }
        s.holds = 0;
        for keys in [2, 3] {
            s.doors = [Door::stands(0); BOXES];
            for d in &mut s.doors[..keys] {
                *d = Door::stands(KEY);
            }
            k.still = false;
            look(&s, &k);
        }
        k.asks();
        look(&s, &k);
        // What he has, by day and by night, at the least and the most there is to bet.
        let nights = [None, Some(1), Some(2), Some(9)].map(|w| w.map(|walls| Heist { spins: 10, left: 5, walls, since: 0.0 }));
        for bet in [10, 100, 1_000_000] {
            k.at = bet;
            for night in nights.iter() {
                s.night = *night;
                for (kind, n, times) in (TEAPOT..=CROWN).flat_map(|kind| (0..=BOXES as u32).flat_map(move |n| [1, 2, 4, 12].map(|t| (kind, n, t)))) {
                    (s.kind, s.n, s.times) = (kind, n, times);
                    for paid in [None, Some(0.0)] {
                        s.paid = paid;
                        look(&s, &k);
                    }
                }
            }
        }
        assert!(said.len() > 500, "only {} of them were looked at", said.len());
    }

    /// A dial never jumps, whenever it's known where it's to stop, and it stops upright.
    #[test]
    fn a_dial_never_jumps() {
        for late in [0.03, 0.11, 0.19, 0.32, 0.50, 1.10] {
            let mut d = Door::stands(CROWN);
            d.goes(10.0, 10.0, f64::INFINITY, 0);
            let (mut was, mut told) = (d.turn(10.0), false);
            for f in 1..200 {
                let clock = 10.0 + f as f64 / 120.0;
                if !told && clock >= 10.0 + late {
                    d.goes(clock, clock, clock + 0.3, RUBY);
                    told = true;
                    // (Where it goes on from is where it is.)
                    assert!(nearest(d.turn(clock) - was).abs() < 0.06, "it jumps by {} as it's told", d.turn(clock) - was);
                }
                let is = d.turn(clock);
                assert!(nearest(is - was).abs() < 0.06, "it jumps by {} at {clock} ({late})", is - was);
                was = is;
            }
            assert_eq!((was, d.seen(20.0).1), (0.0, RUBY));
        }
    }
}
