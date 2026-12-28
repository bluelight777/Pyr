//! Reels that spin (0.18): columns of symbols that run down past their window, each to a stop of its own.
//!
//! What runs past is one strip, from what lay there, by whatever comes, to what's to lie there: it's moved on by whole symbols in all, so there's never a jump in it, not as it sets off, not as the house has
//! said what it comes to, and not as it stands. (When it's to stand is put off by a hair for that: a thirtieth of a second at the most.) It runs on over its place a little, and springs back.

use egui::{Color32, Mesh, Painter, Pos2, Shape, Vec2, pos2, vec2};

use crate::art::How;
use crate::brush::{FLASH, back, ink, light, out, over, quad};
use crate::fx::{bit, uv};
use crate::kit::{Cell, Kit, Lay, hash, sixteenth};

/// How fast they run (rows a second), and how long they take to get to that.
const RUNS: f64 = 25.0;
const RAMP: f64 = 0.13;
/// The least it runs, however soon it's known what it comes to.
const LEAST: f64 = 0.42;

#[derive(Clone, Copy, Debug)]
struct Run {
    since: f64,
    /// How many symbols it's to be moved on by in all, once that's known.
    far: Option<i64>,
    stands: bool,
    /// When it came to stand.
    stood: f64,
    /// What runs by on it: the same on two of them that are in step.
    seed: u64,
    key: u64,
}

pub struct Reels {
    pub cols: usize,
    pub rows: usize,
    /// What lies there once they stand.
    pub cells: Vec<Cell>,
    old: Vec<(u8, u32)>,
    runs: Vec<Run>,
    /// What runs past: a symbol (and a price on it) from a number.
    strip: fn(u64) -> (u8, u32),
}

/// One symbol to be seen.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    /// Which place it's come to, if it has; and all there is to know of it there.
    pub i: Option<usize>,
    pub cell: Option<Cell>,
    pub col: usize,
    pub sym: u8,
    pub worth: u32,
    pub at: Pos2,
    /// How fast it goes by: 0 it stands, 1 it's a blur.
    pub fast: f32,
}

/// How one's to be drawn, where it isn't like the others.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub big: f32,
    pub turn: f32,
    pub tint: Color32,
    /// A light behind it: what colour, how big (in symbols); and rays.
    pub glow: Option<(Color32, f32)>,
    pub rays: Option<Color32>,
    pub hide: bool,
    /// Which of the sheet's sixteen it's drawn as, if that isn't its own.
    pub show: Option<u8>,
}

impl Default for Way {
    fn default() -> Self {
        Way { big: 0.90, turn: 0.0, tint: Color32::WHITE, glow: None, rays: None, hide: false, show: None }
    }
}

/// How far it's gone after so long.
fn travel(t: f64) -> f64 {
    if t <= 0.0 { 0.0 } else if t < RAMP { RUNS * t * t / (2.0 * RAMP) } else { RUNS * (t - RAMP / 2.0) }
}

/// And how long it takes to go so far.
fn takes(far: f64) -> f64 {
    let ramp = RUNS * RAMP / 2.0;
    if far < ramp { (2.0 * RAMP * far / RUNS).sqrt() } else { far / RUNS + RAMP / 2.0 }
}

/// The last of the strip that's in sight by now, on a reel that's been off since then.
fn in_sight(since: f64, clock: f64) -> i64 {
    (travel(clock - since) + 1.0).floor() as i64
}

impl Reels {
    pub fn new(cols: usize, rows: usize, strip: fn(u64) -> (u8, u32), first: impl Fn(usize) -> (u8, u32)) -> Reels {
        let cells: Vec<Cell> = (0..cols * rows).map(|i| Cell { worth: first(i).1, ..Cell::of(first(i).0) }).collect();
        Reels { cols, rows, old: cells.iter().map(|c| (c.sym, c.worth)).collect(), cells, runs: (0..cols as u64).map(|key| Run { since: -10.0, far: None, stands: true, stood: -10.0, seed: 1, key }).collect(), strip }
    }

    /// They set off, from the left; but those that are held (a bit for each).
    pub fn spins(&mut self, clock: f64, held: u32) {
        for c in (0..self.cols).filter(|c| held & 1 << c == 0) {
            let r = &mut self.runs[c];
            // (One that's off already goes on as it is.)
            if !r.stands {
                continue;
            }
            for i in c * self.rows..(c + 1) * self.rows {
                self.old[i] = (self.cells[i].sym, self.cells[i].worth);
                (self.cells[i].lit, self.cells[i].struck) = (None, None);
            }
            *r = Run { since: clock + c as f64 * 0.045, far: None, stands: false, stood: 0.0, seed: r.seed + 1, key: c as u64 };
        }
    }

    /// The first `n` of them are in step from now on: whatever runs by on the first is on the others, too. (What's to be seen on those is another thing from one moment to the next: there's a light over them
    /// as that's done. It's for reels that are running, and haven't been told what they come to.)
    pub fn links(&mut self, n: usize) {
        for c in 1..n.min(self.cols) {
            if !self.runs[0].stands && !self.runs[c].stands && self.runs[c].far.is_none() {
                (self.runs[c].since, self.runs[c].seed, self.runs[c].key) = (self.runs[0].since, self.runs[0].seed, 0);
            }
        }
    }

    /// That's what they come to; `at`: how much later than the first each is to stand, at the soonest from now (in seconds). How long till the last of them does.
    pub fn stops(&mut self, grid: &[u8], worth: Option<&[u32]>, clock: f64, at: impl Fn(usize) -> f64) -> f32 {
        let mut last = clock;
        for c in 0..self.cols {
            for i in c * self.rows..(c + 1) * self.rows {
                self.cells[i] = Cell { worth: worth.map_or(0, |w| w[i]), ..Cell::of(grid[i]) };
            }
            let r = &mut self.runs[c];
            if r.stands {
                continue;
            }
            let stand = (clock + at(c)).max(r.since + LEAST);
            // (By whole symbols: as many as it takes to be there then, or a hair later; and none that's to be seen already turns into another.)
            let far = ((travel(stand - r.since) - 1e-6).ceil() as i64).max(in_sight(r.since, clock) + self.rows as i64);
            r.far = Some(far);
            last = last.max(r.since + takes(far as f64));
        }
        (last - clock) as f32 + 0.10
    }

    /// It's all as it was: the round wasn't to be.
    pub fn back(&mut self, clock: f64) {
        for c in 0..self.cols {
            if self.runs[c].stands {
                continue;
            }
            for i in c * self.rows..(c + 1) * self.rows {
                self.cells[i] = Cell { worth: self.old[i].1, ..Cell::of(self.old[i].0) };
            }
            let r = &mut self.runs[c];
            r.far = Some((travel(clock + 0.2 + c as f64 * 0.06 - r.since).ceil() as i64).max(in_sight(r.since, clock) + self.rows as i64));
        }
    }

    /// The columns that have come to stand since this was last asked.
    pub fn lands(&mut self, clock: f64) -> Vec<usize> {
        let mut out = Vec::new();
        for (c, r) in self.runs.iter_mut().enumerate() {
            if r.stands {
                continue;
            }
            if let Some(far) = r.far
                && clock >= r.since + takes(far as f64)
            {
                (r.stands, r.stood) = (true, r.since + takes(far as f64));
                out.push(c);
            }
        }
        out
    }

    pub fn stands(&self, c: usize) -> bool {
        self.runs[c].stands
    }

    pub fn running(&self) -> bool {
        self.runs.iter().any(|r| !r.stands)
    }

    /// Whether anything here is winning just now.
    pub fn lit(&self) -> bool {
        self.cells.iter().any(|c| c.lit.is_some())
    }

    /// How far off its place a column is as it springs back, in rows.
    pub fn springs(&self, c: usize, clock: f64) -> f32 {
        let r = &self.runs[c];
        let u = (clock - r.stood) as f32;
        if r.stands && u < 0.6 { 0.24 * (-12.0 * u).exp() * (22.0 * u).sin() } else { 0.0 }
    }

    /// How far what a reel comes to is from its place just now, in rows (less than none: over it); nothing as long as it isn't known what that is. For what's too big to be a symbol, and comes down with one.
    pub fn off(&self, c: usize, clock: f64) -> Option<f32> {
        let r = &self.runs[c];
        if r.stands { Some(self.springs(c, clock)) } else { r.far.map(|far| (travel(clock - r.since).min(far as f64) - far as f64) as f32) }
    }

    /// The `p`-th of what runs by on a reel, where it's neither what lay there nor what's to.
    fn runs_by(&self, r: &Run, p: i64) -> (u8, u32) {
        (self.strip)((hash(r.seed * 4_096 + p as u64, r.key + 11) * 1e6) as u64)
    }

    /// All that's to be seen, from the left, each column from its top.
    pub fn each(&self, lay: &Lay, clock: f64, mut f: impl FnMut(Seen)) {
        for c in 0..self.cols {
            let r = &self.runs[c];
            let x = lay.reels.left() + (c as f32 + 0.5) * lay.cell.x;
            let at = |y: f32| pos2(x, lay.reels.top() + (y + 0.5) * lay.cell.y);
            if r.stands {
                let off = self.springs(c, clock);
                // (What's over it looks in as it runs on.)
                if off > 0.01 {
                    let (sym, worth) = self.runs_by(r, r.far.unwrap_or(0) + 1);
                    f(Seen { i: None, cell: None, col: c, sym, worth, at: at(off - 1.0), fast: 0.0 });
                }
                for row in 0..self.rows {
                    let i = c * self.rows + row;
                    let cell = self.cells[i];
                    f(Seen { i: Some(i), cell: Some(cell), col: c, sym: cell.sym, worth: cell.worth, at: at(row as f32 + off), fast: 0.0 });
                }
                continue;
            }
            let gone = travel(clock - r.since);
            let gone = r.far.map_or(gone, |f| gone.min(f as f64));
            let fast = ((clock - r.since) / RAMP).clamp(0.0, 1.0) as f32;
            let (first, last) = ((gone - self.rows as f64).ceil() as i64, (gone + 1.0).floor() as i64);
            for p in (first..=last).rev() {
                let y = (gone - p as f64) as f32;
                let (sym, worth) = match r.far {
                    _ if p <= 0 => self.old[c * self.rows + (-p).min(self.rows as i64 - 1) as usize],
                    Some(far) if p > far - self.rows as i64 && p <= far => {
                        let s = &self.cells[c * self.rows + (far - p) as usize];
                        (s.sym, s.worth)
                    }
                    _ => self.runs_by(r, p),
                };
                f(Seen { i: None, cell: None, col: c, sym, worth, at: at(y), fast });
            }
        }
    }

    /// Draws them, as they're drawn on every machine; `way`: what's different about one.
    pub fn draw(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64, way: impl Fn(&Seen) -> Way) {
        let (Some(fx), Some(syms), Some(white)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        let (mut under, mut all, mut whites) = (Mesh::with_texture(fx.id()), Mesh::with_texture(syms.id()), Mesh::with_texture(white.id()));
        let (side, lit, clock) = (lay.side(), self.lit(), k.clock);
        self.each(lay, clock, |s| {
            let w = way(&s);
            if w.hide || s.cell.is_some_and(|c| c.gone) {
                return;
            }
            let (mut big, mut turn, mut bright, mut dim) = (side * w.big, w.turn, 0.0f32, 1.0f32);
            if let Some(c) = &s.cell {
                if let Some(since) = c.lit {
                    let t = (clock - since) as f32;
                    big *= 1.0 + 0.15 * back(over(t, 0.0, 0.24)) + 0.035 * (t * 9.0).sin() * over(t, 0.24, 0.4);
                    turn += 0.05 * (t * 9.0).sin();
                    bright = 0.8 * (1.0 - over(t, 0.0, 0.25));
                } else if lit {
                    dim = 0.40;
                }
                if let Some(since) = c.struck {
                    let t = (clock - since) as f32;
                    big *= 1.0 + 0.55 * (1.0 - out(over(t, 0.0, 0.26)));
                    bright = bright.max(1.0 - over(t, 0.02, 0.34));
                }
            }
            if s.fast < 0.3 {
                quad(&mut under, uv(bit::SOFT), s.at + vec2(side * 0.03, side * 0.30), vec2(side * 0.95, side * 0.42), 0.0, ink(Color32::BLACK, 0.45));
            }
            if let Some((c, far)) = w.glow {
                quad(&mut under, uv(bit::SOFT), s.at, Vec2::splat(side * far), 0.0, light(c, dim));
            }
            if let Some(c) = w.rays {
                quad(&mut under, uv(bit::RAYS), s.at, Vec2::splat(side * 1.8), now as f32 * 0.5 + s.at.x, light(c, dim));
            }
            let tint = if dim < 1.0 { Color32::from_rgb((w.tint.r() as f32 * dim) as u8, (w.tint.g() as f32 * dim) as u8, (w.tint.b() as f32 * dim) as u8) } else { w.tint };
            let cell = sixteenth(w.show.unwrap_or(s.sym) as usize);
            if s.fast > 0.35 {
                // (Running: drawn out, with itself before it and after it.)
                let long = vec2(big, big * (1.0 + 0.30 * s.fast));
                for (dy, a) in [(-0.34f32, 0.26f32), (0.34, 0.26), (0.0, 0.80)] {
                    quad(&mut all, cell, s.at + vec2(0.0, dy * side * s.fast), long, 0.0, ink(tint, a));
                }
            } else {
                quad(&mut all, cell, s.at, Vec2::splat(big), turn, tint);
            }
            if bright > 0.0 {
                quad(&mut whites, cell, s.at, Vec2::splat(big), turn, light(Color32::WHITE, bright.min(FLASH)));
            }
        });
        for m in [under, all, whites] {
            if !m.is_empty() {
                p.add(Shape::mesh(m));
            }
        }
    }
}

/// A line through the places it goes by, as light: how wide, how far along it a gleam is (0 to 1).
pub fn ray(p: &Painter, fx: egui::TextureId, at: &[Pos2], wide: f32, c: Color32, a: f32, gleam: f32) {
    let mut m = Mesh::with_texture(fx);
    let all: f32 = at.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    let mut gone = 0.0;
    for w in at.windows(2) {
        let d = w[1] - w[0];
        let (long, turn) = (d.length(), d.angle());
        let mid = w[0] + d / 2.0;
        for (k, c, a) in [(2.6f32, c, 0.55 * a), (1.0, Color32::WHITE, 0.85 * a)] {
            quad(&mut m, uv(bit::DOT).shrink2(uv(bit::DOT).size() * vec2(0.49, 0.10)), mid, vec2(long + wide * 0.6, wide * k), turn, light(c, a));
        }
        let g = gleam * all - gone;
        if (0.0..long).contains(&g) {
            quad(&mut m, uv(bit::SPARK), w[0] + d / long * g, Vec2::splat(wide * 9.0), 0.0, light(Color32::WHITE, a));
        }
        gone += long;
    }
    p.add(Shape::mesh(m));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Rect, Vec2 as V};

    fn strip(n: u64) -> (u8, u32) {
        ((n % 9) as u8, 0)
    }

    fn lay() -> Lay {
        let reels = Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 400.0));
        Lay { area: reels, frame: reels, reels, cell: V::splat(100.0), rows: 4, him: None, k: 1.0, sum: pos2(0.0, 0.0), meter: reels }
    }

    /// From one moment to the next every symbol is moved on by as much as the reel goes, and none jumps: as it sets off from what lay there, as it's known what it comes to, and as it stands; and there it lies as
    /// it was told.
    #[test]
    fn a_strip_never_jumps() {
        for round in 0..200u64 {
            let mut r = Reels::new(5, 4, strip, |i| ((i % 9) as u8, 0));
            let lay = lay();
            let (mut clock, dt) = (3.0 + round as f64 * 0.013, [1.0 / 60.0, 1.0 / 144.0, 1.0 / 90.0][round as usize % 3]);
            let grid: Vec<u8> = (0..20).map(|i| ((i * 7 + round) % 9) as u8).collect();
            let see = |r: &Reels, clock: f64| {
                let mut v: Vec<Vec<(f32, u8)>> = vec![Vec::new(); 5];
                r.each(&lay, clock, |s| v[s.col].push((s.at.y, s.sym)));
                v
            };
            let first = see(&r, clock);
            assert!((0..5).all(|c| (0..4).all(|k| first[c][k] == (50.0 + 100.0 * k as f32, ((c * 4 + k) % 9) as u8))));
            r.spins(clock, 0);
            let (mut was, mut stood, told_at) = (see(&r, clock), 0, clock + 0.02 + 0.9 * hash(round, 1) as f64);
            let mut told = false;
            while stood < 5 {
                clock += dt;
                if !told && clock >= told_at {
                    told = true;
                    r.stops(&grid, None, clock, |c| 0.1 + c as f64 * 0.16);
                }
                stood += r.lands(clock).len();
                let is = see(&r, clock);
                for c in 0..5 {
                    // (Wherever a symbol is now, it was that far up a moment ago, or out of sight.)
                    let most = (RUNS * dt * 100.0 + 30.0) as f32;
                    for (y, s) in &was[c] {
                        // (What's over the top of them by all but a hair goes as they stand.)
                        if *y + most < 400.0 && *y > -45.0 {
                            assert!(is[c].iter().any(|(z, q)| q == s && *z >= *y - 30.0 && *z <= *y + most), "{round}: {s} at {y} in reel {c}: {:?} and then {:?}", was[c], is[c]);
                        }
                    }
                    // (And there's never a hole.)
                    let mut ys: Vec<f32> = is[c].iter().map(|x| x.0).collect();
                    ys.sort_by(f32::total_cmp);
                    assert!(ys[0] <= 51.0 + 30.0 && ys[ys.len() - 1] >= 349.0 - 30.0 && ys.windows(2).all(|w| (w[1] - w[0] - 100.0).abs() < 0.1), "{round}: {ys:?}");
                }
                was = is;
                assert!(clock < 12.0);
            }
            clock += 1.0;
            let there = see(&r, clock);
            assert!((0..5).all(|c| (0..4).all(|k| there[c][k].1 == grid[c * 4 + k] && (there[c][k].0 - 50.0 - 100.0 * k as f32).abs() < 0.2)), "{there:?}");
        }
    }

    /// Those that are in step show the same from then on, whatever comes by, and stand together; and the others go their own way.
    #[test]
    fn some_go_in_step() {
        let (mut r, lay) = (Reels::new(5, 4, strip, |i| ((i % 9) as u8, 0)), lay());
        r.spins(4.0, 0);
        r.links(3);
        let see = |r: &Reels, clock: f64| {
            let mut v: Vec<Vec<(f32, u8)>> = vec![Vec::new(); 5];
            r.each(&lay, clock, |s| v[s.col].push((s.at.y, s.sym)));
            v
        };
        let grid: Vec<u8> = (0..20).map(|i| if i < 12 { (i % 4) as u8 } else { 8 }).collect();
        // (Once what lay there is gone by.)
        for f in 24..200 {
            let clock = 4.0 + f as f64 / 60.0;
            if f == 40 {
                r.stops(&grid, None, clock, |c| 0.1 + c.saturating_sub(2) as f64 * 0.2);
            }
            let (stood, is) = (r.lands(clock), see(&r, clock));
            assert!(is[1] == is[0] && is[2] == is[0], "{clock}: {is:?}");
            assert!(stood.is_empty() || !stood.contains(&0) || stood.contains(&1) && stood.contains(&2), "{stood:?}");
            if f < 40 {
                assert!(is[3] != is[0]);
            }
        }
        assert!(!r.running() && r.cells[8].sym == 0);
    }

    /// They stand one after another, when they're told to or a moment later, and never sooner than they've run for a bit; one that's held doesn't move; and refused, all of it's as it was.
    #[test]
    fn they_stand_in_time() {
        let mut r = Reels::new(5, 3, strip, |i| ((i % 5) as u8, i as u32));
        r.spins(10.0, 0b100);
        assert!(r.stands(2) && !r.stands(1) && r.running());
        let long = r.stops(&[1; 15], None, 10.05, |c| 0.6 + c as f64 * 0.2);
        assert!((1.4..1.6).contains(&long), "{long}");
        let mut at = [0.0f64; 5];
        for i in 0..2_000 {
            let clock = 10.05 + i as f64 / 1_000.0;
            for c in r.lands(clock) {
                at[c] = clock - 10.05;
            }
        }
        for c in [0, 1, 3, 4] {
            let want = 0.6 + c as f64 * 0.2;
            assert!((want - 0.001..want + 0.045).contains(&at[c]), "{c}: {at:?}");
        }
        assert!(at[2] == 0.0 && !r.running() && r.springs(4, 10.05 + at[4] + 0.05) > 0.05 && r.springs(4, 20.0) == 0.0);
        r.spins(30.0, 0);
        r.back(30.2);
        let was: Vec<u8> = r.cells.iter().map(|c| c.sym).collect();
        r.lands(33.0);
        assert!(!r.running() && was == [1; 15]);
    }
}
