//! Neon Ronin, as it's seen: a street at night with the rain coming down, and an old man with a sword and a cup of tea beside the reels.
//!
//! What it has in common with the other machines is in `kit.rs`, and its reels in `reels.rs`. Its own are the duels: where fists land the whole reel turns into two blades, one over the other, each with its
//! number on it; one cut, and the winner's banner hangs down all of the reel. In the dojo it stays for three rounds: that's how many lanterns there are on it.

use std::collections::VecDeque;

use egui::{Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::ronin::{BLOSSOM, Beat, CELLS, COLS, FISTS, GATE, HOLDS, KATANA, LANTERN, LINES, ONI, Places, ROWS, RULES, STREAK, sharp};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{Sky, WHOLE, back, comes, ink, light, mix, out, over, pic, pic4, quad, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, crackle, uv};
use crate::kit::{MOMENT, Cue, Doing, GLAD, Kit, Lay, Look, Place, Scene, climb, fits, hash, sixteenth};
use crate::num::commas;
use crate::reels::{LEAP, Pays, Reels, Way, joins, ray};
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "plate" => kept("ronin/plate.webp"),
        "letters" => kept("ronin/letters.webp"),
        "symbols" => kept("ronin/symbols.webp"),
        "numbers" => kept("ronin/numbers.webp"),
        "titles" => kept("ronin/titles.webp"),
        "signs" => kept("ronin/signs.webp"),
        "frame" => kept("ronin/frame.webp"),
        "logo" => kept("ronin/logo.webp"),
        "back" => kept("ronin/back.webp"),
        "back2" => kept("ronin/back2.webp"),
        "him" => kept("ronin/him.webp"),
        _ => return None,
    })
}

/// Its film.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("ronin/him.mp4"))
}

include!("../assets/ronin/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 206, 96);
const PINK: Color32 = Color32::from_rgb(255, 74, 190);
const CYAN: Color32 = Color32::from_rgb(70, 226, 255);
const RED: Color32 = Color32::from_rgb(232, 40, 62);
const BLUE: Color32 = Color32::from_rgb(48, 122, 232);
const NIGHT: Color32 = Color32::from_rgb(14, 8, 30);
const PETAL: Color32 = Color32::from_rgb(255, 176, 214);

/// In the sheet: the drum of the thunder hall.
const DRUM: usize = 12;
/// What he does when something's well done: he salutes it with the blade.
const SALUTES: usize = 1;

include!("../assets/ronin/plate.rs");

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 1890.0, y: 1746.0 },
    window: Rect { min: Pos2 { x: 292.0, y: 262.0 }, max: Pos2 { x: 1601.0, y: 1600.0 } },
    cols: COLS,
    rows: ROWS,
    sum: Pos2 { x: 945.0, y: 1652.0 },
    meter: Rect { min: Pos2 { x: 200.0, y: 1622.0 }, max: Pos2 { x: 570.0, y: 1732.0 } },
    him: Vec2 { x: 720.0, y: 1094.0 },
    top: 127.0,
    ends: 0.845,
    lap: 190.0,
    tall: 0.79,
    left: false,
};

/// How high the plate at his feet is, of the page's height.
const GAUGE: f32 = 0.100;

/// The three halls, as they're said.
const WAYS: [(&str, &str); 3] = [("The bamboo hall", "Plenty of fights, small blades."), ("The lantern hall", "Some of everything."), ("The thunder hall", "Few fights, and big ones.")];

/// A duel, from its beginning (seconds): the numbers are there, his is worth what it's worth, the cut, and it's over. The first of a spin takes its time.
const SLOW: [f32; 4] = [0.52, 0.80, 1.22, 1.86];
const FAST: [f32; 4] = [0.34, 0.52, 0.78, 1.32];
/// And how long they face each other before the first of them.
const FACES: f32 = 0.72;

/// What runs past in the reels, about as often as it falls.
fn strip(n: u64) -> (u8, u32) {
    const MANY: [u8; 40] = [0, 1, 1, 2, 2, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 7, 7, 7, 7, 7, 7, 8, 8, 8, 8, 8, 10, 11, 9, 5, 6, 7, 8];
    (MANY[(n % 40) as usize], 0)
}

fn each(at: Places) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |i| at & (1 << i) != 0)
}

/// A shape with four corners (round, from its upper left), each of its own colour.
fn four(m: &mut Mesh, at: [Pos2; 4], c: [Color32; 4]) {
    let i = m.vertices.len() as u32;
    let dot = uv(bit::DOT).center();
    m.vertices.extend(at.iter().zip(c).map(|(p, c)| egui::epaint::Vertex { pos: *p, uv: dot, color: c }));
    m.indices.extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
}

/// Somebody's reel, won.
#[derive(Clone, Copy, Debug, Default)]
struct Won {
    /// What's on it (0: nobody's), and what was before the last duel.
    n: u32,
    was: u32,
    /// It's the Ronin's own.
    his: bool,
    since: f64,
    /// For so many rounds yet, with this one (0: it's only for the spin); and since when it's one less.
    holds: u32,
    less: f64,
}

/// Two of them at it.
#[derive(Clone, Copy, Debug)]
struct Duel {
    reel: usize,
    his: u32,
    sharp: u32,
    theirs: u32,
    wins: bool,
    since: f64,
    times: [f32; 4],
}

pub struct Ronin {
    reels: Reels,
    /// How many he's won in a row; how many times over his number's worth, and since when that's so.
    run: u32,
    times: (u32, f64),
    /// (What was kept as that was looked at last.)
    kept: u64,
    won: [Won; COLS],
    /// Reels that somebody wants to fight for, since then; and the one that's fought for now.
    faces: (u8, f64),
    duel: Option<Duel>,
    /// Banners coming down, as their time's up: which reel, whose, since when.
    falls: Vec<(usize, bool, f64)>,
    /// Lines that pay: which, how far along it, since when, what colour.
    lines: Vec<Pays>,
    /// Which round it is in there, of how many; and how far in it is, as it's seen.
    dojo: Option<(u32, u32)>,
    inside: f32,
    /// How far its own scene has come in behind it all, evenly from 0 to 1.
    scene: f32,
    /// As it's asked which hall: so many reels are won already.
    begins: u32,
}

impl Ronin {
    /// So many in a row, as it was kept for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = k.kept;
        self.runs(k, k.kept as u32);
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        self.run as u64
    }

    /// He's won so many in a row.
    fn runs(&mut self, k: &Kit, run: u32) {
        self.run = run;
        if self.times.0 != sharp(run) {
            self.times = (sharp(run), k.clock);
        }
    }

    /// All of a reel.
    fn whole(lay: &Lay, c: usize) -> Rect {
        Rect::from_min_size(pos2(lay.reels.left() + c as f32 * lay.cell.x, lay.reels.top()), vec2(lay.cell.x, lay.reels.height()))
    }

    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d) = (lay.area, smooth(self.scene, 0.0, 1.0));
        let (Some(fx), Some(back)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let within = (d > 0.0).then(|| k.art.here("back2", How::AsItIs)).flatten();
        let b = if within.is_some() { d } else { 0.0 };
        let time = now as f32;
        // (Down the street and in at the door: the hall has a picture of its own, open on both sides to a garden in the rain.)
        let sways = hall + vec2((now * 0.11).sin() as f32 * area.width() * 0.006, 0.0);
        let street = Sky::new(Rect::from_center_size(area.center() - vec2(0.0, area.height() * 0.05 * d), area.size() * (1.03 + 0.34 * d)).translate(sways));
        let dojo = Sky::new(Rect::from_center_size(area.center(), area.size() * (1.03 + 0.08 * d)).translate(sways));
        if b < 1.0 {
            street.draws(p, back.id(), Color32::WHITE);
        }
        if let Some(x) = within {
            dojo.draws(p, x.id(), ink(Color32::WHITE, b));
        }
        // The moon, the lanterns and the neon: some of it isn't quite sure of itself.
        let (moon, warm, amber) = (Color32::from_rgb(190, 205, 255), Color32::from_rgb(255, 170, 90), Color32::from_rgb(255, 140, 60));
        let mut m = Mesh::with_texture(fx.id());
        for (sky, a, lights) in [
            (street, 1.0 - b, &[(0.583f32, 0.250f32, 0.62f32, moon), (0.098, 0.470, 0.34, warm), (0.250, 0.515, 0.20, warm), (0.891, 0.480, 0.34, warm), (0.720, 0.530, 0.20, warm), (0.170, 0.290, 0.30, CYAN), (0.338, 0.230, 0.20, PINK), (0.374, 0.365, 0.24, CYAN), (0.314, 0.530, 0.26, PINK), (0.622, 0.355, 0.18, CYAN), (0.586, 0.450, 0.16, amber)][..]),
            (dojo, b, &[(0.885, 0.310, 0.46, moon), (0.080, 0.305, 0.36, warm), (0.165, 0.430, 0.24, warm), (0.283, 0.405, 0.30, warm), (0.356, 0.465, 0.20, warm), (0.643, 0.465, 0.20, warm), (0.720, 0.405, 0.30, warm), (0.085, 0.553, 0.14, warm)][..]),
        ] {
            for (i, (x, y, big, c)) in lights.iter().enumerate() {
                let t = time * (1.3 + i as f32 * 0.31) + i as f32 * 2.0;
                let blinks = if (*c == CYAN || *c == PINK) && (time * 0.31 + i as f32 * 0.37).fract() > 0.93 && (now * 23.0) as u32 % 3 == 0 { 0.2 } else { 1.0 };
                quad(&mut m, uv(bit::SOFT), sky.at(*x, *y), Vec2::splat(sky.tall() * big), 0.0, light(*c, (0.20 + 0.05 * t.sin()) * blinks * a));
            }
        }
        // (Under the beams it runs the length of the hall, on both sides, and in the boards at the front.)
        if b > 0.0 {
            for (i, (from, to, c)) in [((0.045f32, 0.0f32), (0.256f32, 0.270f32), PINK), ((0.143, 0.0), (0.257, 0.184), CYAN), ((0.275, 0.294), (0.340, 0.376), PINK), ((0.277, 0.214), (0.341, 0.320), CYAN), ((0.953, 0.0), (0.747, 0.268), PINK), ((0.857, 0.0), (0.747, 0.178), CYAN), ((0.729, 0.288), (0.661, 0.375), PINK), ((0.727, 0.210), (0.660, 0.320), CYAN), ((0.302, 1.0), (0.333, 0.93), PINK), ((0.690, 1.0), (0.664, 0.94), PINK)].into_iter().enumerate() {
                let (from, to) = (dojo.at(from.0, from.1), dojo.at(to.0, to.1));
                let blinks = if (time * 0.23 + i as f32 * 0.41).fract() > 0.95 && (now * 21.0) as u32 % 3 == 0 { 0.25 } else { 1.0 };
                let a = (0.40 + 0.06 * (time * 2.1 + i as f32).sin()) * blinks * b;
                quad(&mut m, uv(bit::SOFT), from + (to - from) * 0.5, vec2((to - from).length() * 1.25, dojo.tall() * 0.075), (to - from).angle(), light(c, a));
            }
        }
        p.add(Shape::mesh(m));
        // Rain, near and far, and petals that don't mind it.
        let mut m = Mesh::with_texture(fx.id());
        let slant = 0.16f32;
        let falls = k.airs.go("rain", now, 1.0 + 0.5 * d as f64);
        for i in 0..70u64 {
            let far = 0.45 + 0.55 * hash(i, 1);
            let t = (falls * (1.5 + 0.9 * far as f64) + hash(i, 2) as f64 * 9.0).fract() as f32;
            let x = area.left() + area.width() * (hash(i, 3) * 1.2 - 0.05) - slant * area.height() * t;
            let y = area.top() - 40.0 + (area.height() + 80.0) * t;
            quad(&mut m, uv(bit::DOT), pos2(x, y), vec2(1.1 + 0.9 * far, area.height() * (0.035 + 0.05 * far)), slant, light(Color32::from_rgb(170, 196, 255), 0.16 * far * (1.0 - b)));
        }
        // (In the hall it's only out in the garden that it rains.)
        if b > 0.0 {
            for i in 0..44u64 {
                let far = 0.4 + 0.6 * hash(i, 41);
                let t = (now * (1.3 + 0.8 * far as f64) + hash(i, 42) as f64 * 9.0).fract() as f32;
                let (left, right, top, foot) = if i % 2 == 0 { (0.045, 0.235, 0.24, 0.72) } else { (0.822, 0.938, 0.20, 0.74) };
                let at = dojo.at(left + (right - left) * hash(i, 43), top + (foot - top) * t);
                quad(&mut m, uv(bit::DOT), at, vec2(0.9 + 0.6 * far, dojo.tall() * (0.022 + 0.030 * far)), slant, light(Color32::from_rgb(190, 212, 255), 0.26 * far * b * (t * std::f32::consts::PI).sin()));
            }
        }
        let wind = k.airs.go("petals", now, 1.0 + 1.2 * d as f64);
        for i in 0..26u64 {
            let t = (wind * (0.045 + 0.05 * hash(i, 5) as f64) + hash(i, 6) as f64).fract() as f32;
            let sway = (now as f32 * (0.8 + hash(i, 7)) + i as f32).sin();
            let at = pos2(area.left() + area.width() * (1.1 * hash(i, 8) - 0.22 * t + 0.02 * sway), area.top() + area.height() * (1.08 * t - 0.04));
            let turn = now as f32 * (0.9 + hash(i, 9)) + i as f32;
            quad(&mut m, uv(bit::DOT), at, vec2(area.height() * 0.017, area.height() * (0.004 + 0.007 * turn.sin().abs())), turn * 0.7, ink(PETAL, 0.75 * (t * std::f32::consts::PI).sin()));
        }
        p.add(Shape::mesh(m));
    }

    fn window(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (r, side, d) = (lay.reels, lay.side(), smooth(self.inside, 0.0, 1.0));
        let in_it = r.expand2(vec2(10.0, 8.0) * lay.k);
        let clip = p.with_clip_rect(in_it.intersect(p.clip_rect()));
        let (hi, lo) = (mix(Color32::from_rgb(34, 18, 66), Color32::from_rgb(96, 14, 34), d), mix(Color32::from_rgb(12, 7, 30), Color32::from_rgb(30, 5, 18), d));
        pic4(&clip, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), in_it, [hi, hi, lo, lo]);
        let mut m = Mesh::with_texture(fx.id());
        for (x, c) in [(r.left(), CYAN), (r.right(), CYAN)] {
            quad(&mut m, uv(bit::SOFT), pos2(x, r.center().y), vec2(side * 1.5, r.height() * 1.3), 0.0, light(c, 0.13 + 0.02 * (now as f32 * 1.7).sin()));
        }
        quad(&mut m, uv(bit::SOFT), pos2(r.center().x, r.top()), vec2(r.width() * 1.2, side * 1.3), 0.0, light(PINK, 0.15));
        clip.add(Shape::mesh(m));
        for c in 1..COLS {
            let x = r.left() + c as f32 * lay.cell.x;
            clip.rect_filled(Rect::from_min_max(pos2(x - 1.0, in_it.top()), pos2(x + 1.0, in_it.bottom())), 0.0, Color32::from_white_alpha(14));
        }
        // The reel that might bring the gate it takes.
        let enough = if self.dojo.is_some() { 1 } else { 2 };
        let gates = self.reels.cells.iter().enumerate().filter(|(i, c)| c.sym == GATE && self.won[i / ROWS].n == 0 && self.reels.stands(i / ROWS)).count();
        if gates >= enough && let Some(c) = (0..COLS).find(|c| !self.reels.stands(*c)) {
            let q = Self::whole(lay, c);
            let a = 0.42 + 0.16 * (now as f32 * 14.0).sin();
            pic4(&clip, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), q, [light(PINK, a), light(PINK, a), light(CYAN, a * 0.5), light(CYAN, a * 0.5)]);
        }
        k.fx.draw(&clip, fx.id(), Layer::Under, now);
        let covered = |c: usize| self.won[c].n > 0 || self.duel.is_some_and(|d| d.reel == c);
        self.reels.draw_joined(
            k,
            &clip,
            lay,
            now,
            |s| {
                let mut w = Way { big: 0.92, hide: covered(s.col), ..Way::default() };
                match s.sym {
                    FISTS => {
                        let hot = self.faces.0 & 1 << s.col != 0;
                        (w.big, w.glow, w.rays) = (if hot { 1.14 + 0.06 * (now as f32 * 18.0).sin() } else { 1.04 }, Some((Color32::from_rgb(255, 150, 60), 2.0)), Some(Color32::from_rgb(255, 150, 60).gamma_multiply(0.6)));
                    }
                    GATE => (w.big, w.glow, w.rays) = (1.06, Some((PINK, 2.0)), Some(PINK.gamma_multiply(0.6))),
                    BLOSSOM => (w.big, w.glow, w.turn) = (0.98, Some((GOLD, 1.7)), 0.08 * (now as f32 * 1.5).sin()),
                    KATANA => w.glow = Some((CYAN.gamma_multiply(0.35), 1.6)),
                    ONI => w.glow = Some((RED.gamma_multiply(0.35), 1.6)),
                    _ => {}
                }
                w
            },
            |p, fx| joins(p, fx, lay, &self.lines, k.clock, |l, x| lay.at(x * ROWS + LINES[l][x] as usize)),
        );
        // Those that somebody has, and the one that's fought for.
        for c in 0..COLS {
            if self.won[c].n > 0 && self.duel.is_none_or(|d| d.reel != c) {
                self.banner(k, &clip, lay, c, now);
            }
        }
        self.falls(k, &clip, lay, now);
        if let Some(d) = &self.duel {
            // (Everything else can wait.)
            let t = (k.clock - d.since) as f32;
            let a = over(t, 0.0, 0.2) * (1.0 - over(t, d.times[2] + 0.1, d.times[3]));
            for c in (0..COLS).filter(|c| *c != d.reel) {
                clip.rect_filled(Self::whole(lay, c), 0.0, ink(NIGHT, 0.50 * a));
            }
            self.fight(k, &clip, lay, d, now);
        }
        k.fx.draw(&clip, fx.id(), Layer::Board, now);
    }

    /// A reel that's won: a banner down all of it, and what it counts.
    fn banner(&self, k: &Kit, p: &Painter, lay: &Lay, c: usize, now: f64) {
        let w = &self.won[c];
        let t = (k.clock - w.since) as f32;
        let r = Self::whole(lay, c).shrink2(vec2(3.0, 2.0) * lay.k);
        self.cloth(k, p, lay, r, w.his, 1.0, now, c as u64);
        let count = out(over(t, 0.0, 0.35));
        let n = w.was + ((w.n - w.was) as f32 * count).round() as u32;
        let jump = 1.0 + 0.45 * (1.0 - back(over(t, 0.0, 0.40)));
        let lines = self.lines.iter().any(|(_, reels, since, _)| *reels > c && (0.0..0.4).contains(&((k.clock - since) as f32)));
        // (Nothing's worth nothing: it has no number till it counts.)
        if n > 0 {
            self.worth(k, p, r.center(), r.width() * 0.90, n, jump * if lines { 1.0 + 0.05 * (now as f32 * 24.0).sin() } else { 1.0 }, now);
        }
        // A lantern for each round he has it yet.
        if w.holds > 0
            && let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs))
        {
            let big = lay.side() * 0.42;
            for i in 0..HOLDS {
                let at = pos2(r.center().x + (i as f32 - (HOLDS as f32 - 1.0) / 2.0) * big * 0.86, r.center().y + lay.side() * 0.60);
                let on = i < w.holds;
                let last = w.holds == 1 && on;
                let u = if i == w.holds { over((k.clock - w.less) as f32, 0.0, 0.35) } else { 1.0 };
                if on {
                    pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 2.1), 0.0, light(Color32::from_rgb(255, 120, 60), if last { 0.45 + 0.35 * (now as f32 * 8.0).sin() } else { 0.55 }));
                }
                let c = if on { Color32::WHITE } else { mix(Color32::WHITE, Color32::from_rgb(58, 44, 62), u) };
                pic(p, syms.id(), sixteenth(LANTERN as usize), at, Vec2::splat(big), 0.06 * (now as f32 * 2.0 + i as f32).sin(), c);
            }
        }
    }

    /// One whose time's up comes down.
    fn falls(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        for (c, his, since) in &self.falls {
            let t = (k.clock - since) as f32;
            let r = Self::whole(lay, *c).shrink2(vec2(3.0, 2.0) * lay.k);
            let down = r.height() * 1.1 * over(t, 0.05, 0.55).powi(2);
            let q = p.with_clip_rect(r.intersect(p.clip_rect()));
            self.cloth(k, &q, lay, r.translate(vec2(0.0, down)), *his, 1.0 - over(t, 0.35, 0.6), now, *c as u64);
        }
    }

    /// The cloth of it: whose it is, and that it's wild.
    #[allow(clippy::too_many_arguments)]
    fn cloth(&self, k: &Kit, p: &Painter, lay: &Lay, r: Rect, his: bool, a: f32, now: f64, seed: u64) {
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (hi, lo, rim) = if his { (Color32::from_rgb(196, 24, 52), Color32::from_rgb(58, 4, 26), GOLD) } else { (Color32::from_rgb(30, 92, 190), Color32::from_rgb(8, 16, 58), Color32::from_rgb(176, 212, 255)) };
        let q = p.with_clip_rect(r.intersect(p.clip_rect()));
        pic4(&q, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), r, [ink(hi, a), ink(hi, a), ink(lo, a), ink(lo, a)]);
        let side = lay.side();
        pic(&q, fx.id(), uv(bit::RAYS), r.center(), Vec2::splat(side * 5.0), now as f32 * 0.25 + seed as f32, light(rim, 0.22 * a));
        for y in [0.115f32, 0.885] {
            let at = pos2(r.center().x, r.top() + r.height() * y);
            pic(&q, fx.id(), uv(bit::SOFT), at, Vec2::splat(side * 1.5), 0.0, light(rim, 0.35 * a));
            pic(&q, syms.id(), sixteenth(BLOSSOM as usize), at, Vec2::splat(side * 0.86), 0.10 * (now as f32 * 1.4 + seed as f32 + y * 9.0).sin(), ink(Color32::WHITE, a));
        }
        for (y, turn) in [(0.285f32, 0.0f32), (0.715, std::f32::consts::PI)] {
            pic(&q, syms.id(), sixteenth(KATANA as usize), pos2(r.center().x, r.top() + r.height() * y), Vec2::splat(side * 0.80), turn, ink(Color32::WHITE, 0.55 * a));
        }
        crackle(&q, fx.id(), r.center(), r.width() * 0.52, now, seed * 97 + 5, 2, side * 0.012, if his { GOLD } else { CYAN }, 0.7 * a);
        let round = CornerRadius::same((8.0 * lay.k) as u8);
        p.rect_stroke(r, round, Stroke::new((6.0 * lay.k).max(1.5), ink(rim, a)), StrokeKind::Inside);
    }

    /// So many times over, as big as fits.
    #[allow(clippy::too_many_arguments)]
    fn worth(&self, k: &Kit, p: &Painter, at: Pos2, wide: f32, n: u32, big: f32, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let text = format!("x{n}");
        let high = (wide / k.glyphs.wide(&text, 1.0)).min(wide * 0.62);
        pic(p, fx.id(), uv(bit::SOFT), at, vec2(wide * 1.9, high * 2.8), 0.0, ink(Color32::BLACK, 0.62));
        pic(p, fx.id(), uv(bit::SOFT), at, vec2(wide * 1.5, high * 2.2), 0.0, light(GOLD, 0.22 + 0.06 * (now as f32 * 3.0).sin()));
        k.number(p, &text, at, high * big, 1.0);
    }

    /// Two blades, one over the other, and one cut.
    fn fight(&self, k: &Kit, p: &Painter, lay: &Lay, d: &Duel, now: f64) {
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let t = (k.clock - d.since) as f32;
        let [there, sharpened, cut, _] = d.times;
        let r = Self::whole(lay, d.reel).shrink2(vec2(3.0, 2.0) * lay.k);
        let side = lay.side();
        let stood = self.won[d.reel];
        if stood.n > 0 {
            // (Somebody who has it is dared: his banner's behind them.)
            self.cloth(k, p, lay, r, stood.his, 1.0, now, d.reel as u64);
        }
        let open = back(over(t, 0.0, 0.26));
        let gone = smooth(t, cut, cut + 0.42);
        // Where the one ends and the other begins: aslant, and after the cut it's all the winner's.
        let far = r.height() * 0.62 * gone;
        let mid = r.center().y + if d.wins { far } else { -far };
        let lean = r.width() * 0.34;
        let q = p.with_clip_rect(Rect::from_center_size(r.center(), vec2(r.width() * open.clamp(0.0, 1.0), r.height())).intersect(p.clip_rect()));
        let mut m = Mesh::with_texture(fx.id());
        let (red, dark) = (Color32::from_rgb(214, 26, 56), Color32::from_rgb(74, 4, 28));
        let (blue, deep) = (Color32::from_rgb(34, 104, 214), Color32::from_rgb(8, 18, 66));
        let a = if stood.n > 0 { 1.0 - gone } else { 1.0 };
        let (l, x) = (r.left(), r.right());
        let edge = |x: f32| mid - lean * ((x - r.center().x) / r.width());
        four(&mut m, [r.min, pos2(x, r.top()), pos2(x, edge(x).max(r.top())), pos2(l, edge(l).max(r.top()))], [ink(red, a), ink(red, a), ink(dark, a), ink(dark, a)]);
        four(&mut m, [pos2(l, edge(l).min(r.bottom())), pos2(x, edge(x).min(r.bottom())), r.max, pos2(l, r.bottom())], [ink(deep, a), ink(deep, a), ink(blue, a), ink(blue, a)]);
        q.add(Shape::mesh(m));
        // Light behind each, and the edge between them.
        for (y, c, on) in [(0.26f32, Color32::from_rgb(255, 120, 90), d.wins), (0.74, CYAN, !d.wins)] {
            pic(&q, fx.id(), uv(bit::RAYS), pos2(r.center().x, r.top() + r.height() * y), Vec2::splat(side * 3.4), now as f32 * 0.6, light(c, 0.34 * a * if on { 1.0 } else { 1.0 - gone }));
        }
        if gone < 1.0 {
            // (From beside the reel to beside it: its ends are soft.)
            let (from, to) = (l - side * 0.3, x + side * 0.3);
            ray(&q, fx.id(), &[pos2(from, edge(from)), pos2(to, edge(to))], side * 0.05, PINK, 0.95 * (1.0 - gone), 1.0, (now as f32 * 1.4).fract());
        }
        // The numbers run, and stand.
        let rolls = |seed: u64| {
            let list = RULES.blades[0];
            list[(hash((t * 24.0) as u64 + seed * 131, d.reel as u64 + 7) * list.len() as f32) as usize % list.len()].0
        };
        let wide = r.width() * 0.88;
        for (mine, n, y0) in [(true, d.his, 0.26f32), (false, d.theirs, 0.74)] {
            let lost = mine != d.wins;
            let a = if lost { 1.0 - over(t, cut, cut + 0.22) } else { 1.0 };
            if a <= 0.0 {
                continue;
            }
            let stood_at = there - if mine { 0.0 } else { 0.10 };
            let shown = if t < stood_at { rolls(u64::from(mine)) } else if mine && t >= sharpened { n * d.sharp } else { n };
            let y = r.top() + r.height() * if lost { y0 + if mine { -0.10 } else { 0.10 } * out(over(t, cut, cut + 0.3)) } else { y0 + (0.5 - y0) * smooth(t, cut + 0.10, cut + 0.46) };
            let text = format!("x{shown}");
            let high = (wide / k.glyphs.wide(&text, 1.0)).min(wide * 0.56) * a.max(0.3);
            let bump = if t < stood_at { 0.90 } else { 1.0 + 0.40 * (1.0 - back(over(t, stood_at, stood_at + 0.26))) + if mine && d.sharp > 1 { 0.45 * (1.0 - back(over(t, sharpened, sharpened + 0.26))) * over(t, sharpened, sharpened + 0.01) } else { 0.0 } };
            let at = pos2(r.center().x, y);
            pic(&q, fx.id(), uv(bit::SOFT), at, vec2(wide * 1.7, high * 2.6), 0.0, ink(Color32::BLACK, 0.55 * a));
            k.number(&q, &text, at, high * bump, a);
            // His blade is worth as many times over as he's won in a row: that flies into his number.
            if mine && d.sharp > 1 && t >= stood_at && t < sharpened + 0.02 {
                let u = smooth(t, sharpened - 0.16, sharpened);
                let from = at + vec2(0.0, high * 1.05);
                let q2 = from + (at - from) * u;
                k.number(&q, &format!("x{}", d.sharp), q2, high * 0.56 * back(over(t, stood_at, stood_at + 0.14)) * (1.0 - 0.4 * u), 1.0);
            }
        }
        // Whose is which: his sword over the one, theirs under the other.
        for (y, turn, a) in [(0.075f32, 0.0f32, if d.wins { 1.0 } else { 1.0 - gone }), (0.925, std::f32::consts::PI, if d.wins { 1.0 - gone } else { 1.0 })] {
            pic(&q, syms.id(), sixteenth(KATANA as usize), pos2(r.center().x, r.top() + r.height() * y), Vec2::splat(side * 0.74), turn, ink(Color32::WHITE, 0.95 * a * (1.0 - smooth(t, cut + 0.2, cut + 0.5))));
        }
        // They touch, and touch again, before it's decided.
        if t > there && t < cut {
            crackle(&q, fx.id(), r.center(), r.width() * 0.42, now, d.reel as u64 + 3, 4, side * 0.018, Color32::WHITE, 0.9);
        }
        p.rect_stroke(Rect::from_center_size(r.center(), vec2(r.width() * open.max(0.02), r.height())), CornerRadius::same((8.0 * lay.k) as u8), Stroke::new((6.0 * lay.k).max(1.5), mix(Color32::WHITE, GOLD, gone)), StrokeKind::Inside);
    }

    /// How many times over his number's worth, and what one more would make it. (With no room for him it's on the counter, unless that says which round it is.)
    fn plate(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let q = match lay.at_the_feet(GAUGE) {
            Some(q) => q,
            None if self.dojo.is_none() => lay.meter,
            None => return,
        };
        let words = match self.run {
            0 => "win a duel for x2".to_string(),
            n if n + 1 < STREAK => format!("{n} in a row, x{} next", n + 2),
            n => format!("{n} in a row"),
        };
        k.gauge(p, q, &format!("x{}", self.times.0), self.times.1, self.run as f32 / (STREAK - 1) as f32, &words, [Color32::from_rgb(74, 22, 92), Color32::from_rgb(196, 24, 52)], now);
    }

    fn himself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let foot = pos2(r.center().x - r.width() * 0.02, r.bottom() - r.height() * 0.034);
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.05), r.size() * vec2(1.3, 1.0), 0.0, light(mix(Color32::from_rgb(120, 90, 220), RED, self.inside), 0.24 + 0.03 * (now as f32 * 1.3).sin()));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.85, r.width() * 0.15), 0.0, ink(Color32::BLACK, 0.8));
        if k.actor.draws(p, r, now, Color32::WHITE) {
            return;
        }
        let Some(t) = k.art.here("him", How::AsItIs) else { return };
        let h = r.height() * 0.80;
        // (His picture's the other way about.)
        let turned = Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0));
        pic(p, t.id(), turned, pos2(r.center().x, foot.y - h / 2.0), vec2(h * 900.0 / 1_598.0, h * (1.0 + 0.008 * (now as f32 * 1.8).sin())), 0.0, Color32::WHITE);
    }
}

impl Scene for Ronin {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/ronin/numbers.json"),
        titles: include_str!("../assets/ronin/titles.json"),
        plate: Some(SLAB),
        letters: Some(("letters", include_str!("../assets/ronin/letters.json"))),
        signs: include_str!("../assets/ronin/signs.json"),
        signed: &["FIGHT!", "LAST ROUND", "ENTER THE DOJO", "+2 ROUNDS", "K.O.!"],
        gold: GOLD,
        night: NIGHT,
        lights: [PINK, GOLD, CYAN, Color32::from_rgb(190, 110, 255), Color32::from_rgb(255, 226, 120)],
        sign: 2,
        asks: "Whoever wins a reel in there holds it for three rounds. Which hall? Each is worth the same.",
        home: "You kept your honor",
    };
    const CAST: Cast = Cast { film: "him", pieces: include_str!("../assets/ronin/him.json"), moods: &[Mood { stands: "stands", into: &[None], sways: 0.0 }], acts: &[Act(&["cuts"]), Act(&["salutes"])], joy: Some(SALUTES) };

    fn new() -> Ronin {
        // (Something to look at before the first spin.)
        const FIRST: [u8; CELLS] = [8, 5, 0, 7, 3, 6, 2, 9, 4, 8, 1, 7, 10, 5, 0, 3, 9, 6, 11, 7, 5, 8, 2, 4, 6];
        Ronin { reels: Reels::new(COLS, ROWS, strip, |i| (FIRST[i], 0)), run: 0, times: (1, -10.0), kept: 0, won: [Won::default(); COLS], faces: (0, 0.0), duel: None, falls: Vec::new(), lines: Vec::new(), dojo: None, inside: 0.0, scene: 0.0, begins: 0 }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Ronin(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        let lay = Lay::of(area, &PLACE).clear_of_the_feet(GAUGE);
        // (Which one it is stands on the counter then.)
        if self.dojo.is_some() { lay.past_the_meter() } else { lay }
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 1.25 * dots * 4.0) as u32).clamp(256, 2_048);
        let soon = k.asking() || self.scene > 0.0;
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.2 * dots) as u32;
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.5 * dots) as u32).min(1_300)),
            a.pic(ctx, "back", How::AsItIs, sky),
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.5 * dots) as u32).min(900)),
        ];
        // (The hall. It comes up slowly, over what's sharp already: it needn't be as big, and it's there by the time it's seen.)
        if soon {
            a.pic(ctx, "back2", How::AsItIs, sky.min(2_560));
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        self.lines.clear();
        self.falls.clear();
        (self.won, self.faces, self.duel) = ([Won::default(); COLS], (0, 0.0), None);
        if self.dojo.take().is_some() {
            house.music(Some("street"));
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
        if self.dojo.is_some() {
            self.leaves(k, false, house);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, _next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        match beat {
            Beat::Stops { grid, stands, holds } => {
                k.fresh();
                self.lines.clear();
                (0..COLS).filter(|c| stands[*c] > 0).for_each(|c| self.won[c].holds = holds[c]);
                // (One gate short of enough: what's left to come takes its time.)
                let enough = if self.dojo.is_some() { 1 } else { 2 };
                let gates = |c: usize| (0..c).filter(|c| stands[*c] == 0 && grid[c * ROWS..c * ROWS + ROWS].contains(&GATE)).count();
                let first = (0..COLS).find(|c| gates(*c) >= enough).unwrap_or(COLS);
                let runs: Vec<usize> = (0..COLS).filter(|c| stands[*c] == 0).collect();
                let slow = if self.dojo.is_some() { 0.40 } else { 0.75 };
                self.reels.stops(grid, None, since, |c| {
                    let n = runs.iter().filter(|x| **x < c).count();
                    0.12 + n as f64 * 0.16 + runs.iter().filter(|x| **x < c && **x + 1 >= first).count() as f64 * slow
                })
            }
            Beat::Faces { reels } => {
                self.faces = (*reels, since);
                for c in (0..COLS).filter(|c| reels & 1 << c != 0) {
                    let r = Self::whole(lay, c);
                    let at = (0..ROWS).find(|r| self.reels.cells[c * ROWS + r].sym == FISTS && self.won[c].n == 0).map_or(r.center(), |r| lay.at(c * ROWS + r));
                    k.fx.add(Bit { at, size: (lay.side() * 0.6, lay.side() * 2.6), born: now, life: 0.5, cell: bit::RING, c: GOLD, layer: Layer::Board, ..Default::default() });
                    k.fx.sparks(now, at, 16, lay.side() * 6.0, lay.side() * 0.17, GOLD, 0.6, Layer::Board);
                }
                k.say("FIGHT!", lay.reels.center(), 1.0, GOLD);
                k.fx.shake(now, 4.0, 0.3);
                house.sound(Sound { name: "draw", loud: 1.0, pan: 0.1, cents: 0 });
                FACES
            }
            Beat::Duel { reel, his, sharp, theirs, wins, .. } => {
                let first = self.duel.is_none();
                let times = if first { SLOW } else { FAST };
                self.duel = Some(Duel { reel: *reel as usize, his: *his, sharp: *sharp, theirs: *theirs, wins: *wins, since, times });
                house.sound(Sound { name: "face", loud: 0.9, pan: *reel as f32 * 0.2 - 0.4, cents: 0 });
                f32::INFINITY
            }
            Beat::Wins { wins } => {
                (self.duel, self.faces) = (None, (0, 0.0));
                k.chain += 1;
                let n = wins.len();
                let most = wins.iter().map(|w| w.reels).max().unwrap_or(3) as usize;
                house.sound(Sound { name: "win", loud: 0.9, pan: 0.0, cents: climb((most - 3) * 2 + (n / 3).min(5)) });
                0.95 + 0.04 * (most - 1) as f32 + 0.085 * (n - 1) as f32
            }
            Beat::Over { won } => {
                self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                (self.duel, self.faces) = (None, (0, 0.0));
                self.lines.clear();
                if self.dojo.is_some() {
                    for w in self.won.iter_mut().filter(|w| w.n > 0 && w.holds > 0) {
                        (w.holds, w.less) = (w.holds - 1, since);
                    }
                }
                if *won >= GLAD {
                    k.glad(SALUTES, 0.6, now);
                }
                if *won == 0 {
                    0.10
                } else {
                    k.banks(*won, 0.25);
                    0.32
                }
            }
            Beat::Bows { reels } => {
                for c in (0..COLS).filter(|c| reels & 1 << c != 0) {
                    self.falls.push((c, self.won[c].his, since));
                    self.won[c] = Won::default();
                }
                house.sound(Sound { name: "bows", loud: 0.7, pan: 0.0, cents: 0 });
                0.30
            }
            Beat::Gates { at, pays } => {
                if *pays > 0 {
                    k.say(&commas(k.chips(*pays)), lay.reels.center(), 1.0, GOLD);
                    k.banks(*pays, 0.5);
                }
                k.glad(SALUTES, 0.9, now);
                0.55 + at.count_ones() as f32 * 0.24
            }
            Beat::Dojo { stand } => {
                self.begins = *stand;
                house.sound(Sound { name: "dojo", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::In { rounds, stands, .. } => {
                k.cards_down();
                self.dojo = Some((0, *rounds));
                self.won = std::array::from_fn(|c| Won { n: stands[c], was: 0, his: true, since: since + 0.5, holds: HOLDS, less: since });
                self.runs(k, 0);
                k.fx.flash(now, RED, 0.5, 0.7);
                house.sound(Sound { name: "in", loud: 1.0, pan: 0.0, cents: 0 });
                house.music(Some("dojo"));
                1.7
            }
            Beat::Round { n, of } => {
                k.fresh();
                k.counts_from(k.paid);
                self.dojo = Some((*n, *of));
                self.reels.spins(since, (0..COLS).filter(|c| self.won[*c].n > 0).fold(0, |m, c| m | 1 << c));
                house.sound(Sound { name: "spin", loud: 0.55, pan: 0.0, cents: 0 });
                if n == of {
                    k.say("LAST ROUND", lay.reels.center(), 1.0, GOLD);
                    house.sound(Sound { name: "last", loud: 0.9, pan: 0.0, cents: 0 });
                    1.0
                } else {
                    0.25
                }
            }
            Beat::More { rounds } => {
                k.say(&format!("+{rounds} ROUNDS"), lay.reels.center(), 1.1, GOLD);
                k.glad(SALUTES, 0.6, now);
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
        // (He draws as they face each other, and cuts in the first of the duels: that one waits for him.)
        matches!(beat, Beat::Duel { .. }).then_some(Cue { act: 0, after: SLOW[2], waited: MOMENT })
    }

    // (One fight, one cut.)
    fn same(&self, before: &Beat, beat: &Beat) -> bool {
        matches!((before, beat), (Beat::Duel { .. }, Beat::Duel { .. }))
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Stops { .. } => 0.9,
            Beat::Faces { .. } => FACES,
            Beat::Duel { .. } => FAST[3],
            Beat::Wins { .. } => 1.1,
            Beat::Bows { .. } => 0.30,
            Beat::Gates { .. } => 1.0,
            Beat::Dojo { .. } => f32::INFINITY,
            Beat::In { .. } => 1.7,
            Beat::Round { .. } => 0.25,
            Beat::More { .. } => 1.1,
            _ => 0.1,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Duel { reel, wins, now: on, run, his, sharp: over_, .. } => {
                let Some(duel) = self.duel else { return true };
                let c = *reel as usize;
                let [there, sharpened, cut, long] = duel.times;
                let r = Self::whole(lay, c);
                let pan = c as f32 * 0.2 - 0.4;
                if d.step == 0 && t >= there {
                    d.step = 1;
                    house.sound(Sound { name: "stands", loud: 0.9, pan, cents: 0 });
                    k.fx.shake(now, 3.0, 0.2);
                }
                if d.step == 1 && t >= sharpened {
                    d.step = 2;
                    if *over_ > 1 {
                        house.sound(Sound { name: "sharp", loud: 0.9, pan, cents: climb((*over_ as usize - 2) * 2) });
                        k.fx.sparks(now, pos2(r.center().x, r.top() + r.height() * 0.26), 18, side * 5.0, side * 0.17, GOLD, 0.6, Layer::Board);
                    }
                }
                if d.step == 2 && t >= cut {
                    // (He cuts when he cuts: the numbers wait for him.)
                    if k.waits(now) {
                        self.duel = Some(Duel { since: k.clock - cut as f64, ..duel });
                        return false;
                    }
                    d.step = 3;
                    (self.duel, d.since) = (Some(Duel { since: k.clock - cut as f64, ..duel }), k.clock - cut as f64);
                    let mid = r.center();
                    let c_ = if *wins { GOLD } else { CYAN };
                    k.fx.flash(now, Color32::WHITE, 0.22, 0.16);
                    k.fx.shake(now, if *on >= 25 { 13.0 } else { 8.0 }, 0.34);
                    k.fx.add(Bit { at: mid, size: (side * 5.4, side * 6.4), turn: -0.42, born: now, life: 0.26, cell: bit::STREAK, c: Color32::WHITE, ..Default::default() });
                    k.fx.add(Bit { at: mid, size: (side * 0.6, side * 4.0), born: now, life: 0.42, cell: bit::RING, c: c_, layer: Layer::Over, ..Default::default() });
                    k.fx.sparks(now, mid, 34, side * 9.0, side * 0.19, c_, 0.7, Layer::Over);
                    // The one that's lost goes in pieces.
                    let (a, b) = if *wins { (0.55, 1.0) } else { (0.0, 0.45) };
                    for j in 0..16u64 {
                        let at = pos2(r.left() + r.width() * hash(j, now.to_bits() % 97), r.top() + r.height() * (a + (b - a) * hash(j, 41)));
                        let v = vec2(hash(j, 42) - 0.5, hash(j, 43) - 0.7) * side * 6.0;
                        k.fx.add(Bit { at, vel: v, fall: side * 14.0, size: (side * 0.26, side * 0.10), turn: j as f32, spin: 8.0 * (hash(j, 44) - 0.5), born: now, life: 0.8, cell: bit::SPLINTER, c: if *wins { BLUE } else { RED }, light: false, layer: Layer::Board, ..Default::default() });
                    }
                    house.sound(Sound { name: if *wins { "cut" } else { "lost" }, loud: 1.0, pan, cents: 0 });
                    if *on >= 25 && (*wins && his * over_ >= 25 || !*wins) {
                        k.say("K.O.!", lay.reels.center(), 1.05, GOLD);
                        house.sound(Sound { name: "slam", loud: 0.8, pan: 0.0, cents: 0 });
                    }
                    self.runs(k, *run);
                    return false;
                }
                if d.step == 3 && t >= long {
                    let was = self.won[c].n;
                    self.won[c] = Won { n: *on, was: if was > 0 { was } else { *on }, his: *wins, since: k.clock, holds: if self.dojo.is_some() { HOLDS } else { 0 }, less: 0.0 };
                    self.faces.0 &= !(1 << c);
                    if was > 0 {
                        house.sound(Sound { name: "sharp", loud: 0.9, pan, cents: 700 });
                    }
                    // (The next one's quicker; with none to come it's over as the lines begin.)
                    d.step = 4;
                    return true;
                }
                false
            }
            Beat::Wins { wins } => {
                while (d.step as usize) < wins.len() && t >= 0.085 * d.step as f32 {
                    let w = &wins[d.step as usize];
                    let c = Self::LOOK.lights[d.step as usize % 5];
                    self.lines.push((w.line as usize, w.reels as usize, k.clock, c));
                    for x in 0..w.reels as usize {
                        let i = x * ROWS + LINES[w.line as usize][x] as usize;
                        if self.won[x].n == 0 && self.reels.cells[i].lit.is_none() {
                            // (As the light comes by.)
                            let then = x as f64 * LEAP;
                            self.reels.cells[i].lit = Some(k.clock + then);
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
                if t >= d.long {
                    self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                }
                t >= d.long
            }
            Beat::Gates { at, .. } => {
                let n = (t / 0.24) as u32;
                while d.step <= n && d.step < at.count_ones() {
                    if let Some(i) = each(*at).nth(d.step as usize) {
                        self.reels.cells[i].lit = Some(k.clock);
                        k.fx.add(Bit { at: lay.at(i), size: (side * 0.6, side * 2.6), born: now, life: 0.5, cell: bit::RING, c: PINK, layer: Layer::Board, ..Default::default() });
                        k.fx.sparks(now, lay.at(i), 20, side * 6.0, side * 0.18, PINK, 0.7, Layer::Board);
                        house.sound(Sound { name: "gate", loud: 1.0, pan: 0.0, cents: climb(d.step as usize) });
                    }
                    d.step += 1;
                }
                if t >= d.long {
                    self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                }
                t >= d.long
            }
            Beat::Dojo { .. } => {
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
        let want = if self.dojo.is_some() { 1.0 } else { 0.0 };
        self.inside += (want - self.inside) * (1.0 - (-2.2 * dt).exp());
        self.scene = comes(self.scene, want, dt * k.pace());
        // (Another bet has a run of its own: it's there as soon as that's looked at.)
        if k.still && self.kept != k.kept && self.dojo.is_none() {
            self.remembers(k);
        }
        let clock = k.clock;
        self.falls.retain(|f| clock - f.2 < 0.6);
        let side = lay.side();
        for c in self.reels.lands(k.clock) {
            let pan = c as f32 / 4.0 * 0.8 - 0.4;
            house.sound(Sound { name: "land", loud: 0.7, pan, cents: c as i32 * 45 });
            for r in 0..ROWS {
                let i = c * ROWS + r;
                match self.reels.cells[i].sym {
                    FISTS => {
                        house.sound(Sound { name: "fists", loud: 0.9, pan, cents: 0 });
                        k.fx.sparks(now, lay.at(i), 14, side * 5.0, side * 0.18, GOLD, 0.7, Layer::Board);
                        k.fx.shake(now, 3.0, 0.2);
                    }
                    GATE => {
                        let n = self.reels.cells.iter().enumerate().filter(|(i, c)| c.sym == GATE && self.won[i / ROWS].n == 0 && self.reels.stands(i / ROWS)).count();
                        house.sound(Sound { name: "gate", loud: 0.9, pan, cents: climb(n.saturating_sub(1)) });
                        k.fx.add(Bit { at: lay.at(i), size: (side * 0.5, side * 2.0), born: now, life: 0.45, cell: bit::RING, c: PINK, a: 0.9, layer: Layer::Board, ..Default::default() });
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
            // Its tubes, and its lanterns.
            let on = |x: f32, y: f32| lay.frame.min + vec2(x, y) * lay.k;
            let hum = 0.9 + 0.1 * (now as f32 * 2.3).sin();
            let c = mix(CYAN, RED, self.inside);
            for x in [240.0, 1650.0] {
                pic(p, fx.id(), uv(bit::SOFT), on(x, 930.0), vec2(230.0, 1_700.0) * lay.k, 0.0, light(c, 0.30 * hum));
            }
            pic(p, fx.id(), uv(bit::SOFT), on(945.0, 212.0), vec2(1_700.0, 220.0) * lay.k, 0.0, light(PINK, 0.34 * hum));
            for (i, x) in [78.0f32, 1_812.0].into_iter().enumerate() {
                pic(p, fx.id(), uv(bit::SOFT), on(x, 385.0), Vec2::splat(420.0 * lay.k), 0.0, light(Color32::from_rgb(255, 110, 70), 0.34 + 0.08 * (now as f32 * 3.1 + i as f32 * 2.0).sin()));
            }
        }
        if let Some((n, of)) = self.dojo {
            // Which round it is, on the counter.
            k.plate(p, lay.meter, &format!("Round {} of {of}", n.max(1)));
        }
        // Its name, over his head.
        k.logo(p, lay, vec2(1_300.0, 864.0), lay.frame.right() - 60.0 * lay.k, PLACE.top / PLACE.him.y, now);
        self.himself(k, p, lay, now);
        self.plate(k, p, lay, now);
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        let (Some(syms), Some(fx)) = (k.art.here("symbols", How::AsItIs), k.art.here("fx", How::AsItIs)) else { return };
        // The gate, and what's behind it: many small blades, or few and big.
        let mid = pos2(r.center().x, r.top() + r.height() * 0.32);
        pic(p, fx.id(), uv(bit::SOFT), mid, vec2(r.width() * 1.3, r.height() * 0.62), 0.0, light([PINK, GOLD, CYAN][way], (0.22 + 0.10 * hot) * a));
        pic(p, syms.id(), sixteenth(GATE as usize), mid - vec2(0.0, r.height() * 0.035), Vec2::splat(r.width() * (0.80 + 0.03 * hot)), 0.0, ink(Color32::WHITE, a));
        let all: &[(f32, f32, f32)] = match way {
            0 => &[(-0.30, 0.50, 0.30), (0.30, 0.50, 0.30), (-0.10, 0.545, 0.32), (0.12, 0.44, 0.28), (-0.14, 0.40, 0.26)],
            1 => &[(-0.24, 0.50, 0.42), (0.24, 0.50, 0.42), (0.0, 0.42, 0.40)],
            _ => &[(0.0, 0.46, 0.74)],
        };
        for (n, (x, y, big)) in all.iter().enumerate() {
            let at = pos2(r.center().x + x * r.width(), r.top() + y * r.height());
            let which = if way == 2 { DRUM } else { FISTS as usize };
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * r.width() * 1.5), 0.0, ink(NIGHT, 0.55 * a));
            pic(p, syms.id(), sixteenth(which), at, Vec2::splat(big * r.width() * (1.0 + 0.05 * hot * (now as f32 * 9.0 + n as f32).sin())), 0.0, ink(Color32::WHITE, a));
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(222, 212, 240));
        let most = RULES.blades[1 + way].iter().map(|b| b.0).max().unwrap_or(1);
        k.way(p, r, z, WAYS[way].0, &format!("{} rounds", RULES.rounds[way]), WAYS[way].1, &format!("Blades of up to x{most}"), soft, a, house);
        if self.begins > 0 {
            k.too(p, r, z, "Two reels are yours", a);
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("him", How::AsItIs) {
            let size = fits(vec2(900.0, 1_598.0), r.size());
            pic(p, t.id(), WHOLE, r.center(), size, 0.02 * (now * 1.3).sin(), ink(Color32::WHITE, a));
        }
    }

    fn seated(&self) -> bool {
        self.dojo.is_some()
    }

    fn music(&self) -> &'static str {
        if self.dojo.is_some() { "dojo" } else { "street" }
    }

    fn badge(&self, way: u8) -> usize {
        // (A lantern, the gate, and the thunder drum.)
        match way {
            1 => 8,
            2 => GATE as usize,
            3 => DRUM,
            _ => FISTS as usize,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "Two fists on a reel: a duel. The winner multiplies it.",
            "Every duel is fifty-fifty. He's at peace with that.",
            "Win duels in a row, and his blade counts for more.",
            "They only fight when there's something to fight for.",
            "Three gates, and he takes off his sandals.",
            "In the dojo, whoever wins a reel holds it for three rounds.",
            "A hundred duels, and his tea's still hot.",
        ]
    }
}
