//! What the machines on the stage have in common (0.18): a clock that can be hurried, beats that are shown one after another, a grid that falls and bursts, somebody who stands beside it, a sum that
//! counts up, words that come and go, a celebration, and the cards that ask how it goes on. What's a machine's own is its [`Scene`]; [`Show`] is the two put together, and that's a [`Game`].
//!
//! (Zeus on Tilt was here first, and has all of this by itself.)

use std::collections::VecDeque;

use egui::{Align2, Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;

use crate::actor::{ASIDE, Actor, BRISK, Cast};
use crate::art::{Art, How};
use crate::brush::{Airs, WHOLE, back, ink, light, mix, out, over, pic, quad, ribbon, smooth};
use crate::fx::{Fx, Layer, bit, uv};
use crate::num::{Glyphs, Letters, Rolls, brief, commas, told};
use crate::slab::{Slab, caps};
use crate::{Game, House, Is, Sound};

/// The steps of a scale, for sounds that climb (hundredths of a halftone).
pub const CLIMB: [i32; 10] = [0, 200, 400, 700, 900, 1_200, 1_400, 1_600, 1_900, 2_100];

/// Step `n` of it, and its last for all after that.
pub fn climb(n: usize) -> i32 {
    CLIMB[n.min(CLIMB.len() - 1)]
}

/// A number from 0 to 1 that's always the same for the same two.
pub fn hash(a: u64, b: u64) -> f32 {
    let mut x = a.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ b.wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
    x ^= x >> 31;
    x = x.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    ((x >> 40) & 0xff_ffff) as f32 / 16_777_216.0
}

/// How much of a bubble's time it's quiet, before the next one comes.
const QUIET: f32 = 0.36;

/// Bubbles that take their time: the `i`th of them, by a sum of seconds (see [`Airs`]). Each has a time of its own, of `long` seconds (from, to), and for a good third of it there's none.
/// Which one it is (each has a place of its own: none is moved while it's seen), and how far along, from 0 to 1.
pub fn simmers(air: f64, i: u64, long: (f32, f32)) -> Option<(u64, f32)> {
    let x = air / (long.0 + (long.1 - long.0) * hash(i, 611)) as f64 + hash(i, 612) as f64;
    let which = i * 4_099 + x.floor() as u64;
    let u = (x.fract() as f32 - QUIET * (0.08 + 0.84 * hash(which, 613))) / (1.0 - QUIET);
    (u > 0.0 && u < 1.0).then_some((which, u))
}

/// How far something's gone that lets go at `from` (of 1) and goes on evenly after that.
pub fn lets_go(u: f32, from: f32) -> f32 {
    let (v, slow) = (((u - from) / (1.0 - from)).clamp(0.0, 1.0), 0.35);
    (if v < slow { v * v / (2.0 * slow) } else { v - slow / 2.0 }) / (1.0 - slow / 2.0)
}

/// As big as fits in `room`, in its own shape.
pub fn fits(size: Vec2, room: Vec2) -> Vec2 {
    size * (room.x / size.x).min(room.y / size.y).max(0.0)
}

/// A symbol's place in a sheet of sixteen.
pub fn sixteenth(i: usize) -> Rect {
    Rect::from_min_size(pos2((i % 4) as f32 / 4.0, (i / 4) as f32 / 4.0), Vec2::splat(0.25)).shrink(1.0 / 2048.0)
}

/// Pieces of a picture, one under another: as the packer wrote them down (`{"size": [w, h], "rows": [[x, y, w, h], …]}`), and how big it is.
pub fn rows(json: &str) -> (Vec<Rect>, Vec2) {
    let v: serde_json::Value = serde_json::from_str(json).expect("the pieces' list");
    let f = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0) as f32;
    let size = vec2(f(&v["size"][0]), f(&v["size"][1]));
    (v["rows"].as_array().expect("the pieces").iter().map(|r| Rect::from_min_size(pos2(f(&r[0]) / size.x, f(&r[1]) / size.y), vec2(f(&r[2]) / size.x, f(&r[3]) / size.y))).collect(), size)
}

// ---------------------------------------------------------------------- what's a machine's own in all that

/// Its look, in the parts all of them have.
pub struct Look {
    /// Its files, by name: "fx", "symbols", "numbers", "titles" and "signs" are what's looked for here.
    pub file: fn(&str) -> Option<&'static [u8]>,
    pub numbers: &'static str,
    pub titles: &'static str,
    pub signs: &'static str,
    /// What its signs say, in the order they're in their picture: said by [`Kit::say`], they're drawn as those.
    pub signed: &'static [&'static str],
    /// Its brightest: what's won is lit in it.
    pub gold: Color32,
    /// Its darkest: what's asked and what's celebrated comes up over that.
    pub night: Color32,
    /// The light behind each celebration, from the least.
    pub lights: [Color32; 5],
    /// What there is over the cards, and what they ask.
    pub sign: usize,
    pub asks: &'static str,
    /// What a bonus that was paid for and came to less is told by.
    pub home: &'static str,
    /// The plate its words and its sums stand on, a piece of its own frame (its picture is "plate"). None: it draws one of its own.
    pub plate: Option<Slab>,
    /// The letters its words are painted in: which picture they're in, and how they lie there.
    pub letters: Option<(&'static str, &'static str)>,
}

/// Where everything is.
#[derive(Clone, Copy, Debug)]
pub struct Lay {
    pub area: Rect,
    pub frame: Rect,
    pub reels: Rect,
    pub cell: Vec2,
    pub rows: usize,
    /// Where the pictures of whoever stands there go, if there's room for them.
    pub him: Option<Rect>,
    /// How big a dot of the frame's picture is.
    pub k: f32,
    /// Where what's been won is said.
    pub sum: Pos2,
    /// Where what's kept is seen.
    pub meter: Rect,
    /// From where to where (across) what's been won has its line to itself: on the frame, and beside what else lies there.
    pub along: [f32; 2],
}

/// Where things are in the frame's own picture, and in that of whoever stands beside it.
pub struct Place {
    pub frame: Vec2,
    pub window: Rect,
    pub cols: usize,
    pub rows: usize,
    pub sum: Pos2,
    pub meter: Rect,
    /// How big their picture is, how far down it they begin, how far into its width they end as they stand (from the frame's side), and how far from the reels they begin.
    pub him: Vec2,
    pub top: f32,
    pub ends: f32,
    pub lap: f32,
    /// How much of the page's height they are.
    pub tall: f32,
    /// They stand to the left of it.
    pub left: bool,
}

/// How much of their picture's width there is before whoever stands there begins, and the least a frame is of what it could be, for them to be there.
const EDGE: f32 = 0.165;
const LEAST: f32 = 0.76;

/// How tall words on a plate are, of its face's height: in one line, or in each of two; and how far one line is under the other, in heights of its own.
const ONE_LINE: f32 = 0.55;
const TWO_LINES: f32 = 0.355;
const LINE: f32 = 1.30;

/// What's at a page's foot, out from under the app's round button: beside it or over it, whichever is the shorter way, and all of it on the page.
pub fn clear(page: Rect, q: Rect) -> Rect {
    let (at, round) = crate::button(page);
    let (beside, over) = (crate::beside_the_button(page) - 6.0, at.y - round - 6.0);
    let q = q.translate(vec2((page.right() - 6.0 - q.right()).min(0.0), (page.bottom() - 6.0 - q.bottom()).min(0.0)));
    let (left, up) = (q.right() - beside, q.bottom() - over);
    if left <= 0.0 || up <= 0.0 {
        q
    } else if left < up {
        q.translate(vec2(-left, 0.0))
    } else {
        q.translate(vec2(0.0, -up))
    }
}

impl Lay {
    pub fn of(area: Rect, s: &Place) -> Lay {
        let (w, h) = (area.width(), area.height());
        // As tall as there's room for, and no wider. The frame gives way, by no more than so much, for whoever stands beside it: they're there whole, and with less room than that they aren't, rather than half of them.
        let most = (h * 0.99 / s.frame.y).min(w / s.frame.x);
        let tall = h * s.tall * s.him.y / (s.him.y - s.top).max(1.0);
        let wide = tall * s.him.x / s.him.y;
        // (What's theirs, and what's the frame's: up to where they begin, with what hangs out on the other side of it.)
        let (theirs, upto, back) = (wide * (s.ends - EDGE), s.lap + if s.left { s.frame.x - s.window.left() } else { s.window.right() }, (-s.meter.left()).max(0.0));
        let whole = (w - theirs) / (upto + back);
        let him = whole >= most * LEAST;
        let k = if him { most.min(whole) } else { most };
        let frame = s.frame * k;
        let all = if him { (upto * k + theirs).max(frame.x) } else { frame.x };
        let from = area.left() + ((w - all - back * k) / 2.0).max(0.0) + if him { back * k } else { 0.0 };
        let x = if s.left && him { from + all - frame.x } else { from };
        // (With nobody beside it it goes on under the app's round button, and there are plates at its foot: it stands so much higher then, as far as there's room.)
        let (at, round) = crate::button(area);
        let up = if x + frame.x > crate::beside_the_button(area) - 6.0 { (area.bottom() - at.y + round + 4.0).min(h * 0.99 - frame.y).max(0.0) } else { 0.0 };
        let frame = Rect::from_min_size(pos2(x, area.bottom() - frame.y - up), frame);
        let on = |r: Rect| Rect::from_min_max(frame.min + r.min.to_vec2() * k, frame.min + r.max.to_vec2() * k);
        let reels = on(s.window);
        let him = him.then(|| {
            let x = if s.left { reels.left() - s.lap * k + wide * EDGE - wide } else { reels.right() + s.lap * k - wide * EDGE };
            Rect::from_min_size(pos2(x, area.bottom() - tall), vec2(wide, tall))
        });
        Lay { area, frame, reels, cell: vec2(reels.width() / s.cols as f32, reels.height() / s.rows as f32), rows: s.rows, him, k, sum: frame.min + s.sum.to_vec2() * k, meter: on(s.meter), along: [frame.left(), frame.right()] }
    }

    /// The same where the meter's on the sum's line, at its left.
    pub fn past_the_meter(self) -> Lay {
        Lay { along: [self.meter.right(), self.along[1]], ..self }
    }

    /// The same where another plate lies on the sum's line, at whichever end of it. (One that's over the reels' foot isn't on it.)
    pub fn clear_of(self, r: Rect) -> Lay {
        let [from, to] = self.along;
        let along = match r.bottom() > self.reels.bottom() {
            true if r.center().x < self.sum.x => [from.max(r.right()), to],
            true => [from, to.min(r.left())],
            false => [from, to],
        };
        Lay { along, ..self }
    }

    /// The same where there's a plate `high` at the feet of whoever stands there; with no room for them it's the meter's place that it's in.
    pub fn clear_of_the_feet(self, high: f32) -> Lay {
        match self.at_the_feet(high) {
            Some(r) => self.clear_of(r),
            None => self.past_the_meter(),
        }
    }

    /// From where to where the sum's plate may reach that goes down to `foot`: there, on the page, and out from under the app's round button.
    fn line(&self, foot: f32) -> (f32, f32) {
        let (edge, (at, round)) = (10.0 * self.k, crate::button(self.area));
        let to = if foot > at.y - round { crate::beside_the_button(self.area) - 6.0 } else { self.area.right() };
        (self.along[0].max(self.area.left()) + edge, self.along[1].min(to) - edge)
    }

    pub fn at(&self, i: usize) -> Pos2 {
        self.reels.min + vec2((i / self.rows) as f32 + 0.5, (i % self.rows) as f32 + 0.5) * self.cell
    }

    pub fn side(&self) -> f32 {
        self.cell.y.min(self.cell.x)
    }

    /// Where a plate goes at the feet of whoever stands there: `high` of the page's height, and as long as they're wide, but clear of the app's round button.
    pub fn at_the_feet(&self, high: f32) -> Option<Rect> {
        let r = self.him?;
        let h = self.area.height() * high;
        Some(clear(self.area, Rect::from_center_size(pos2(r.center().x, r.bottom() - h * 0.62), vec2((r.width() * 0.72).max(h * 3.4), h))))
    }

    /// The board shakes, and all that's on it; whoever stands there goes with the `hall`.
    pub fn shaken(self, off: Vec2, hall: Vec2) -> Lay {
        Lay { frame: self.frame.translate(off), reels: self.reels.translate(off), him: self.him.map(|r| r.translate(hall)), sum: self.sum + off, meter: self.meter.translate(off), along: self.along.map(|x| x + off.x), ..self }
    }
}

// ---------------------------------------------------------------------- what falls

/// How fast things fall: rows a second, a second.
const PULL: f32 = 62.0;

#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub sym: u8,
    pub worth: u32,
    /// It falls from so many rows over its place, from then on (the game's clock); and whether it's been heard to land.
    pub from: f32,
    pub at: f64,
    pub landed: bool,
    /// It's winning, since then; it was struck, then; it's falling out, since then; it isn't there.
    pub lit: Option<f64>,
    pub struck: Option<f64>,
    pub out: Option<f64>,
    pub gone: bool,
}

pub const NOTHING: Cell = Cell { sym: 0, worth: 0, from: 0.0, at: 0.0, landed: true, lit: None, struck: None, out: None, gone: true };

impl Cell {
    pub fn of(sym: u8) -> Cell {
        Cell { sym, gone: false, ..NOTHING }
    }

    pub fn lands(&self) -> f64 {
        self.at + (2.0 * self.from / PULL).sqrt() as f64
    }

    /// How far off its place it is, in rows, and how it's stretched by falling and squashed by landing. (`soft`: 1 for stone, more for jelly.)
    pub fn off(&self, clock: f64, soft: f32) -> (f32, Vec2) {
        if let Some(o) = self.out {
            let t = (clock - o).max(0.0) as f32;
            return (0.5 * PULL * t * t, vec2(1.0, 1.0));
        }
        let t = (clock - self.at) as f32;
        let whole = (2.0 * self.from / PULL).sqrt();
        if t <= 0.0 {
            return (-self.from, Vec2::splat(1.0));
        }
        if t < whole {
            let v = PULL * t * soft;
            return (-(self.from - 0.5 * PULL * t * t), vec2(1.0 - 0.0025 * v, 1.0 + 0.0035 * v));
        }
        let u = t - whole;
        let hard = (self.from / 5.0).clamp(0.25, 1.0);
        let k = (-10.0 * u / soft.sqrt()).exp() * hard;
        let s = 0.13 * soft * k * (17.0 * u).cos();
        (-0.10 * k * (15.0 * u).sin().abs(), vec2(1.0 + s, 1.0 - s))
    }
}

/// How dark it is round what wins: it gets dark as the first of them lights up, and it's light again a moment after the last has gone out.
#[derive(Default)]
pub struct Dusk(std::cell::Cell<(f64, f32)>);

/// How long that takes, in seconds.
const DUSK: f32 = 0.12;

impl Dusk {
    /// How dark it is by now, 0 to 1. (`lit`: whether anything's winning.)
    pub fn now(&self, clock: f64, lit: bool) -> f32 {
        let (was, dusk) = self.0.get();
        let gone = (clock - was) as f32 / DUSK;
        // (After a while in which it wasn't drawn it's as it is.)
        let now = if (0.0..4.0).contains(&gone) { (dusk + if lit { gone } else { -gone }).clamp(0.0, 1.0) } else { lit as u8 as f32 };
        self.0.set((clock, now));
        now
    }
}

/// Columns of them.
pub struct Board {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Cell>,
    dusk: Dusk,
}

/// What's just come to rest: the columns that are whole now, and each by itself.
#[derive(Default)]
pub struct Landed {
    pub cols: Vec<usize>,
    pub cells: Vec<usize>,
}

impl Board {
    pub fn new(cols: usize, rows: usize, first: impl Fn(usize) -> u8) -> Board {
        Board { cols, rows, cells: (0..cols * rows).map(|i| Cell::of(first(i))).collect(), dusk: Dusk::default() }
    }

    /// Puts a whole new grid over its places, column after column (`late`: how much later than that each column comes, in seconds). How long till it all lies there.
    pub fn drops(&mut self, grid: &[u8], since: f64, late: impl Fn(usize) -> f64) -> f32 {
        for c in 0..self.cols {
            for r in 0..self.rows {
                let i = c * self.rows + r;
                let up = (self.rows - 1 - r) as f32;
                self.cells[i] = Cell { sym: grid[i], from: self.rows as f32 + 0.3 + up * 0.32, at: since + late(c) + c as f64 * 0.062 + up as f64 * 0.010, landed: false, gone: false, ..NOTHING };
            }
        }
        (self.cells.iter().map(|c| c.lands()).fold(0.0, f64::max) - since) as f32 + 0.09
    }

    /// What's left falls into the holes, and more comes in over it.
    pub fn falls(&mut self, grid: &[u8], since: f64) -> f32 {
        let (was, rows) = (self.cells.clone(), self.rows);
        for c in 0..self.cols {
            let mut low = rows;
            for r in (0..rows).rev() {
                let i = c * rows + r;
                if !was[i].gone {
                    low -= 1;
                    let to = c * rows + low;
                    self.cells[to] = Cell { sym: grid[to], from: (low - r) as f32, at: since + (rows - 1 - low) as f64 * 0.014, landed: low == r, lit: None, out: None, ..was[i] };
                }
            }
            for r in 0..low {
                let i = c * rows + r;
                let up = (low - 1 - r) as f32;
                self.cells[i] = Cell { sym: grid[i], from: low as f32 + 0.35 + up * 0.22, at: since + 0.05 + c as f64 * 0.018 + up as f64 * 0.012, landed: false, gone: false, ..NOTHING };
            }
        }
        (self.cells.iter().map(|c| c.lands()).fold(0.0, f64::max) - since).max(0.0) as f32 + 0.07
    }

    /// All of it falls out, from the left.
    pub fn leaves(&mut self, clock: f64) {
        let rows = self.rows;
        for (i, c) in self.cells.iter_mut().enumerate() {
            if !c.gone && c.out.is_none() {
                c.out = Some(clock + (i / rows) as f64 * 0.026 + (rows - 1 - i % rows) as f64 * 0.012);
                c.lit = None;
            }
        }
    }

    /// When the last of what's falling out is out of the way (as good as).
    pub fn left_by(&self) -> f64 {
        self.cells.iter().filter_map(|c| c.out).fold(0.0f64, f64::max) + 0.14
    }

    /// It's all back as it was: the round wasn't to be.
    pub fn back(&mut self, clock: f64) {
        for c in &mut self.cells {
            if c.out.take().is_some() {
                (c.from, c.at, c.landed) = (self.rows as f32 + 1.0, clock, false);
            }
        }
    }

    /// What's come to rest since this was last asked.
    pub fn lands(&mut self, clock: f64) -> Landed {
        let mut l = Landed::default();
        for i in 0..self.cells.len() {
            let c = self.cells[i];
            if c.landed || c.gone || c.out.is_some() || clock < c.lands() {
                continue;
            }
            self.cells[i].landed = true;
            if i % self.rows == self.rows - 1 && c.from > 3.0 {
                l.cols.push(i / self.rows);
            }
            l.cells.push(i);
        }
        l
    }

    /// Whether anything here is winning just now.
    pub fn lit(&self) -> bool {
        self.cells.iter().any(|c| c.lit.is_some() && !c.gone)
    }

    /// How dark it is round what wins just now, 0 to 1.
    pub fn dusk(&self, clock: f64) -> f32 {
        self.dusk.now(clock, self.cells.iter().any(|c| !c.gone && c.lit.is_some_and(|since| clock >= since)))
    }
}

// ---------------------------------------------------------------------- what's won

/// Which celebration a win of so many times the bet has (hundredths): 0 for none.
pub fn party_level(x100: u64) -> usize {
    crate::zeus::party_level(x100)
}

/// How long it's counted, by its level.
const COUNTS: [f32; 6] = [1.1, 3.6, 5.2, 7.0, 9.5, 13.0];

/// A win that's celebrated.
pub struct Party {
    /// Hundredths of the bet it goes up to.
    to: u64,
    since: f64,
    long: f32,
    /// It was cut short, or it's all counted: since then.
    done: Option<f64>,
    pub level: usize,
    /// It's called this, whatever it comes to: one of the signs ([`Kit::crowned`]).
    crown: Option<usize>,
    /// Which firework was heard to burst last, at each place they go up from.
    banged: [Option<u64>; SHOTS[5]],
}

/// Something that flies from one place to another.
pub struct Flight {
    pub from: Pos2,
    pub to: Pos2,
    pub since: f64,
    pub long: f32,
    /// How high it goes over the straight way, in parts of a symbol.
    pub arch: f32,
    pub what: Flies,
}

#[derive(Clone, Copy)]
pub enum Flies {
    /// One of the symbols (of the sheet's sixteen), so big.
    Symbol(usize, f32),
    Light(Color32),
    /// A number out of the numbers' picture: so many times.
    Times(u32),
}

/// Words that come up over the reels, and go.
pub struct Says {
    text: String,
    at: Pos2,
    since: f64,
    big: f32,
    /// How big what's written under it is, in heights of its own.
    under: Vec2,
    c: Color32,
}

/// What some places have won together, to be told over them: how much (in hundredths of the bet), their middles, the one it stands on best, and how big it is where there's room for it (in sides of a place).
pub struct Sum {
    pub x100: u64,
    pub over: Vec<Pos2>,
    pub mid: Pos2,
    pub big: f32,
}

/// Where a sum has come up, how high it is, and what it says.
pub struct Stands {
    pub at: Pos2,
    pub high: f32,
    pub text: String,
}

/// How long a sum stands over the reels.
pub const SAID: f64 = 0.95;

/// Whether it's written in the golden digits.
fn is_sum(text: &str) -> bool {
    text.chars().all(|c| "0123456789,.x+KMB".contains(c))
}

/// A sum that's wider than so many places is a long one.
const LONG: f32 = 2.5;

/// How far one sum is from the next one at its side, at the least, in rows.
const APART: f32 = 0.34;

/// How far a sum has risen by then, in sides of a place: a little as it comes up, and on as it goes.
pub fn rises(t: f32) -> f32 {
    0.16 * out(over(t, 0.0, 0.3)) + 0.18 * over(t, 0.55, SAID as f32)
}

/// How much of that's still seen.
const RISEN: f32 = 0.25;

/// Where the middle of something may be that's half as big as that, if all of it is to be over the reels, as far as it rises there (`side`: of a place).
pub fn over_the(reels: Rect, half: Vec2, side: f32) -> Rect {
    let (min, max) = (reels.min + half + vec2(0.0, side * RISEN), reels.max - half);
    let fits = |a: f32, b: f32| if a <= b { (a, b) } else { ((a + b) / 2.0, (a + b) / 2.0) };
    let (x, y) = (fits(min.x, max.x), fits(min.y, max.y));
    Rect::from_min_max(pos2(x.0, y.0), pos2(x.1, y.1))
}

/// How clear of the sums that stand there already (`there`: where, and half as big as each is) one would be at that place, half as big as that: from 1 on with a gap all round; under 0 it lies on one, or so near
/// its side that both are read as one number.
fn clearance(there: &[(Pos2, Vec2)], at: Pos2, half: Vec2, row: f32) -> f32 {
    // (They rise while they stand there, the first of them first: that wants a little more room up and down. And side by side they want a gap between them: "6" and "840" were read as 6,840.)
    let all = there.iter().map(|(on, big)| {
        let (off, room) = ((*on - at).abs(), *big + half);
        // (Where there's no room for the gaps, better close to another than on it, or so near its side that both are one number.)
        let worse = if off.x < room.x && off.y < room.y { 10.0 } else if off.x < room.x + row * 0.25 && off.y < room.y * 0.5 { 5.0 } else { 0.0 };
        (off.x / (room.x + row * APART)).max(off.y / (room.y + row * 0.10)) - worse
    });
    all.fold(1.05, f32::min)
}

/// Where to write what some places have won together (`over`: their middles): on one of them, or between two of its reel's, clear of the sums that stand there already (`there`: where, and half as big as
/// each is), and as near `mid` as that allows. Lines share their places more often than not, and a number on top of a number can't be read. And nowhere but in `on`: a sum that got out of the others' way
/// stood on the band over the reels, and "192" and "159,115 WAYS" were read as "1925 WAYS".
pub fn clear_of(there: &[(Pos2, Vec2)], over: &[Pos2], mid: Pos2, half: Vec2, row: f32, on: Rect) -> Pos2 {
    let clear = |at: Pos2| clearance(there, at, half, row);
    let mid = on.clamp(mid);
    let mut best = (f32::NEG_INFINITY, mid);
    const BESIDE: [(f32, f32); 9] = [(0.0, 0.0), (0.0, -0.5), (0.0, 0.5), (-0.5, 0.0), (0.5, 0.0), (-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)];
    let between = over.iter().flat_map(|c| BESIDE.map(|(x, y)| (on.clamp(*c + vec2(x, y) * row), (x.abs() + y.abs()) * 0.5)));
    let how_good = |at: Pos2, less: f32| clear(at) * 10.0 - (at - mid).length() / row * 0.5 - less;
    for (at, less) in std::iter::once((mid, 0.0)).chain(between) {
        let good = how_good(at, less);
        if good > best.0 {
            best = (good, at);
        }
    }
    // (No room by any of its own places: wherever there's some, the nearest to them.)
    if clear(best.1) < 1.0 && !over.is_empty() {
        let near = Rect::from_points(over).expand(row * 3.0).intersect(on);
        for i in 0..=24 {
            for j in 0..=24 {
                let at = on.clamp(pos2(egui::lerp(near.x_range(), i as f32 / 24.0), egui::lerp(near.y_range(), j as f32 / 24.0)));
                let far = over.iter().map(|c| (*c - at).length()).fold(f32::INFINITY, f32::min) / row;
                let good = how_good(at, far);
                if good > best.0 {
                    best = (good, at);
                }
            }
        }
    }
    best.1
}

/// The sum under the reels: what it says (`more`: how many times over), how wide and how high that is, and the plate it's on.
pub struct Summed {
    pub text: String,
    pub more: Option<String>,
    pub wide: f32,
    pub high: f32,
    pub plate: Rect,
}

/// What a sum takes up, with what's written under it (`under`: how big that is, in heights of the sum): the middle of it all, and half as much.
fn hung(at: Pos2, half: Vec2, under: Vec2) -> (Pos2, Vec2) {
    (at + vec2(0.0, half.y * under.y), vec2(half.x.max(half.y * under.x), half.y * (1.0 + under.y)))
}

/// How sums are said where they'd lie on each other as big as they're to be, one way after another till nothing's on anything: a little smaller; short, if that says all of it ("116M"); and short and smaller, no
/// more than it takes.
const CLOSER: [(bool, f32); 10] = [(false, 0.92), (false, 0.85), (true, 1.0), (true, 0.92), (true, 0.85), (true, 0.78), (true, 0.70), (true, 0.62), (true, 0.55), (true, 0.48)];

/// One beat being shown.
pub struct Doing<B> {
    pub beat: B,
    pub since: f64,
    pub long: f32,
    /// How far through what happens in it we are.
    pub step: u32,
}

/// Something whoever stands there does in a beat: which of theirs, and how long after its beginning (by the clock) they come to what that's about; and for how long the beat waits for them at the most, in seconds
/// ([`Kit::waits`]; 0: not at all). They do it only if they can be there in time: what's shown goes on without them else, and nobody's hammer comes down a second after its thunder. (Where it's pressed on, whoever's
/// winding up already goes with it, as much faster.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub act: usize,
    pub after: f32,
    pub waited: f32,
}

/// For how long whoever stands there is waited for: in what comes again and again, no longer than a blink; and in what's rare, and all about them, for a moment.
pub(crate) const BLINK: f32 = 0.40;
pub(crate) const MOMENT: f32 = 2.0;
/// What a spin begins with, while the reels still turn: they turn on for as long as that.
pub(crate) const AWHILE: f32 = 1.5;
/// How much later than what's shown somebody may come to it who isn't waited for.
pub(crate) const MISSED: f64 = 0.30;
/// How far ahead, by the clock, they're told of it.
pub(crate) const AHEAD: f32 = 4.0;

/// Which beat this is, of all there've been; and of which whoever stands there has been told.
#[derive(Default)]
pub(crate) struct Told {
    pub nth: u64,
    called: u64,
}

impl Told {
    /// Whether they know of the `nth` beat, or of one after it: if that moves they have to hear of it, however far off it is now.
    pub(crate) fn knows(&self, nth: u64) -> bool {
        self.called >= nth
    }

    /// They're told of what they do in the `nth` beat, that's to come to what it's about `when`; or, if they know it, that it's then now.
    pub(crate) fn of(&mut self, nth: u64, cue: Cue, when: f64, now: f64, actor: &mut Actor) {
        let waited = cue.waited as f64;
        if self.called == nth {
            actor.moves(nth, when, waited);
        } else if !actor.told() && !actor.first(self.nth, cue.act, (waited > 0.0).then_some(when + waited)) {
            // (Who couldn't be in time is asked again as it's nearer: it may come later than it seemed.)
            if if waited > 0.0 { actor.does(nth, cue.act, when, waited, now) } else { actor.would(nth, cue.act, when, MISSED, now) } {
                self.called = nth;
            }
        }
    }

    /// The next beat's on.
    pub(crate) fn on(&mut self) {
        self.nth += 1;
    }

    /// It's somebody else who stands there now: they haven't heard of anything yet, nor of what's theirs in the beat that's on.
    pub(crate) fn anew(&mut self) {
        self.called = self.called.min(self.nth.saturating_sub(1));
    }

    /// What was next for them, in that beat, isn't any more. (If they've let it be, and it comes after all, they've to hear of it again: but not of what's gone on without them, in the beat that's on.)
    pub(crate) fn is_off(&mut self, nth: u64, actor: &Actor) -> bool {
        if actor.next().is_none() && !actor.began(nth) && nth > self.nth {
            self.called = self.called.min(nth - 1);
        }
        actor.next() != Some(nth)
    }
}

/// How much faster it all goes where every spin's quick; and while it's pressed on, till that beat's over.
pub(crate) const QUICK: f32 = 1.8;
/// The most a frame may take, in seconds. What's longer than that isn't a frame: nobody looked, and nothing's gone on meanwhile.
pub(crate) const LOOKS: f64 = 0.1;
pub(crate) const HURRIES: f32 = 2.8;
/// A spin that's come to so many hundredths of the bet is something to be glad of, for whoever stands there ([`Kit::glad`]).
pub(crate) const GLAD: u64 = 500;

/// All that a machine has of what they have in common.
pub struct Kit {
    pub look: &'static Look,
    pub art: Art,
    pub fx: Fx,
    pub glyphs: Glyphs,
    titles: (Vec<Rect>, Vec2),
    signs: (Vec<Rect>, Vec2),
    letters: Option<(&'static str, Letters)>,
    pub actor: Actor,
    /// What hangs in the air, and doesn't always go as fast.
    pub airs: Airs,
    /// The game's own clock (it goes faster when that's wanted), and the time it was last looked at.
    pub clock: f64,
    last: Option<f64>,
    /// How long it stood still before this frame, because nobody looked.
    pub(crate) slept: f64,
    /// Every spin's quick.
    pub quick: bool,
    hurry: bool,
    /// Chips a spin, as it's set now; and what the round on the stage is played for: its sums stay what they are, whatever I set for the next one while they stand there.
    pub bet: u64,
    pub at: u64,
    /// What the machine keeps for me at that, and which of the ways to spin that goes with. (What the house has said since a round began is in `next`: that's what it is once that's been seen.)
    pub kept: u64,
    pub play: u8,
    next: u64,
    /// Wins in a row, for the sounds that climb.
    pub chain: usize,
    /// What this spin's won by itself, and times what; and what the whole round's paid (hundredths of the bet).
    pub won: u64,
    pub mult: u32,
    pub paid: u64,
    /// The sum as it's shown: from what, to what, since when, for how long.
    count: (u64, u64, f64, f32),
    /// The cards are up, since then; and the one that was picked, then; and that, till the page has heard of it.
    choice: Option<f64>,
    picked: Option<(usize, f64)>,
    told: Option<u8>,
    /// What comes after the beat that's being shown is here already; and it was as it would have been asked how it goes on: there's nothing to pick then.
    more: bool,
    /// Which beat's on, of all there've been.
    pub(crate) beat: u64,
    known: bool,
    /// When it was asked, in seconds.
    asked_at: f64,
    party: Option<Party>,
    /// What was paid for the bonus this time, in hundredths of the bet (0: it came by itself, or it's a spin).
    pub cost: u64,
    /// Whether what this round comes to has been celebrated.
    partied: bool,
    asked: bool,
    pub flights: Vec<Flight>,
    says: Vec<Says>,
    /// What's just burst: its light, a moment longer than it (where, which, since when).
    pub ghosts: Vec<(Pos2, usize, f64)>,
    /// How dark it is behind the cards, or behind what's said of a big win (a game's own name makes way for theirs).
    pub dark: f32,
    /// The ways to go on are on the machine itself just now ([`Scene::choices`]): nothing's dark behind them; and how much each of them is pointed at.
    pub open: bool,
    pub hot: [f32; WAYS],
    /// How many spins everybody's made since each of the jackpots was last taken, where there are some that grow: as it is now, or as it was when they set out for one.
    pub pots: [u64; 3],
    /// Which of the ways to spin was picked on the machine itself, till the page has heard of it.
    pub calls: Option<u8>,
    /// It's been set going on the machine itself, till the page has heard of it: as good as the button. And how much what there is to pull at is pointed at.
    pub pulled: bool,
    pub grip: f32,
    held: bool,
    /// What this round's won has a name of its own (one of the signs), and is celebrated as at least that.
    pub crowned: Option<(usize, usize)>,
    /// What whoever stands there does when they're glad of it (as they were last asked to, in this round).
    cheer: Option<usize>,
    /// What this round's won is being celebrated since then, and they haven't come round to being glad of that.
    joins: Option<f64>,
    /// The spins go by themselves: what's asked in the middle of them may be answered by itself, too ([`Scene::alone`]).
    pub alone: bool,
    /// Nothing's being shown, and nothing's asked: it's waiting for the next spin.
    pub still: bool,
    /// Whoever's been taken out of the casino's cast ([`Game::away`]).
    pub away: Vec<&'static str>,
}

impl Kit {
    pub(crate) fn new(look: &'static Look, cast: &'static Cast) -> Kit {
        Kit {
            airs: Airs::default(),
            look,
            art: Art::new(look.file),
            fx: Fx::default(),
            glyphs: Glyphs::read(look.numbers),
            titles: rows(look.titles),
            signs: rows(look.signs),
            letters: look.letters.map(|l| (l.0, Letters::read(l.1))),
            actor: Actor::new(cast),
            clock: 0.0,
            last: None,
            slept: 0.0,
            quick: false,
            hurry: false,
            bet: 100,
            at: 100,
            kept: 0,
            next: 0,
            play: 0,
            chain: 0,
            won: 0,
            mult: 0,
            paid: 0,
            count: (0, 0, 0.0, 0.1),
            choice: None,
            picked: None,
            told: None,
            more: false,
            beat: 0,
            known: false,
            asked_at: 0.0,
            party: None,
            cost: 0,
            partied: true,
            asked: false,
            flights: Vec::new(),
            says: Vec::new(),
            ghosts: Vec::new(),
            dark: 0.0,
            open: false,
            hot: [0.0; WAYS],
            pots: [0; 3],
            calls: None,
            pulled: false,
            grip: 0.0,
            held: false,
            crowned: None,
            cheer: None,
            joins: None,
            alone: false,
            still: true,
            away: Vec::new(),
        }
    }

    /// So many hundredths of the bet, in chips: of what the round on the stage is played for.
    pub fn chips(&self, x100: u64) -> u64 {
        pyr_poker::casino::show::chips(self.at, x100)
    }

    /// And of what's set for the next one: what there is to be won on the machine.
    pub fn stake(&self, x100: u64) -> u64 {
        pyr_poker::casino::show::chips(self.bet, x100)
    }

    pub fn pace(&self) -> f32 {
        if self.hurry { HURRIES } else { self.strides() }
    }

    /// The pace where nobody's pressing it on.
    pub(crate) fn strides(&self) -> f32 {
        if self.quick { QUICK } else { 1.0 }
    }

    /// Whoever stands there is glad of it (something of theirs that's nothing to the game: it comes to what it's about in `after`), if they've nothing else to do and haven't only just done something.
    pub(crate) fn glad(&mut self, act: usize, after: f32, now: f64) {
        self.glad_of(act, self.clock + after as f64, now);
    }

    /// The same, of what's to come `at` then, by the clock.
    pub(crate) fn glad_of(&mut self, act: usize, at: f64, now: f64) {
        let when = now + (at - self.clock).max(0.0) / self.pace() as f64;
        self.cheer = Some(act);
        self.actor.glad(act, when, now);
    }

    /// And at the end of it all, whatever they've just done.
    pub(crate) fn bows(&mut self, act: usize, after: f32, now: f64) {
        let when = now + (after / self.pace()) as f64;
        self.cheer = Some(act);
        self.actor.bows(act, when, now);
    }

    /// What's shown still waits for whoever stands there to come to what's theirs in it. (For no longer than its [`Cue`] says, and not at all where it's hurried on: it goes on without them, then.)
    pub(crate) fn waits(&mut self, now: f64) -> bool {
        self.waits_for(0.0, now)
    }

    /// A bonus has been called out for so long (`t`): do its cards come? Whoever stands beside it is glad of it first, if they're on their way to that, and its sign stands there for as long as that takes. (It's called
    /// out at once: who's just bought it sees that something's come of that.)
    pub(crate) fn called_out(&mut self, t: f32, long: f32, now: f64) -> bool {
        let waits = self.waits(now);
        let look = self.look;
        // (Its own, the one that was said last: what's been sent away before it stays away.)
        if let Some(s) = self.says.iter_mut().rev().find(|s| look.signed.contains(&s.text.as_str())).filter(|_| waits) {
            s.since = s.since.max(self.clock - 0.75);
        }
        !waits && t >= long && !self.did(0.2, now)
    }

    /// The same, of something that takes so `long` itself till it's where they come to it (what's thrown is on its way for a moment).
    pub(crate) fn waits_for(&mut self, long: f32, now: f64) -> bool {
        self.actor.waited(self.beat, long / self.pace(), self.hurry, false, now)
    }

    /// The next beat waits for them, before it begins: till it's no more than so `long` to what's theirs in that. (As it'll go then. A press is for the wait: they're quicker about winding up as long as that
    /// lasts, and no longer.)
    pub(crate) fn next_waits(&mut self, long: f32, now: f64) -> bool {
        self.actor.waited(self.beat + 1, long / self.strides(), self.hurry, true, now)
    }

    /// How long it is, in seconds, till they come to what's theirs in this beat (0: they have, or they don't do anything).
    pub(crate) fn left(&self, now: f64) -> f32 {
        self.actor.left(self.beat, now)
    }

    /// Whether whoever stands there came to what's theirs no longer ago than that: then what comes of it comes out of their hands. (If they couldn't be there it comes by itself.)
    pub(crate) fn did(&self, secs: f64, now: f64) -> bool {
        self.actor.came_ago(now) < secs
    }

    /// Or they do in a moment.
    pub(crate) fn comes(&self, now: f64) -> bool {
        self.did(0.20, now) || self.left(now) > 0.0
    }

    /// Nothing's won yet in this spin.
    pub fn fresh(&mut self) {
        (self.won, self.mult, self.chain) = (0, 0, 0);
        self.says.clear();
        self.flights.clear();
    }

    pub fn say(&mut self, text: &str, at: Pos2, big: f32, c: Color32) {
        self.says.push(Says { text: text.into(), at, since: self.clock, big, under: Vec2::ZERO, c });
    }

    /// What some places have won together (`over`: their middles) comes up on one of them, as near `mid` as there's room among the sums that stand there already. `hang` is how much is to be
    /// written under it, in heights of its own. Where it's come up, for that.
    pub fn tells(&mut self, x100: u64, over: &[Pos2], mid: Pos2, big: f32, hang: f32, lay: &Lay) -> Stands {
        self.tells_all(&[Sum { x100, over: over.to_vec(), mid, big }], |_, high| vec2(0.0, high * hang), lay).remove(0)
    }

    /// The same of all that's been won together, at once. `under`: how big what's to be written under each of them is, if that sum's so high. As big as they're to be, and written out, where none of that lies on
    /// anything else; and else as [`CLOSER`] has it.
    pub fn tells_all(&mut self, sums: &[Sum], under: impl Fn(usize, f32) -> Vec2, lay: &Lay) -> Vec<Stands> {
        let (side, row) = (lay.side(), lay.cell.y);
        let half = |text: &str, big: f32| vec2(self.glyphs.wide(text, big), big) * side * 0.5;
        let there = self.standing(lay);
        // (One way to lay them out: said `short` or not, so much `less` big, and whether they know from the start how wide what's under them is. How clear of everything the worst of them is, too.)
        let lays = |short: bool, less: f32, knows: bool| {
            let (mut found, mut all, mut worst) = (there.clone(), there.clone(), f32::INFINITY);
            let mut stand = Vec::with_capacity(sums.len());
            for (i, s) in sums.iter().enumerate() {
                let n = self.chips(s.x100);
                let text = Some(brief(n)).filter(|t| short && self.glyphs.has(t)).unwrap_or_else(|| commas(n));
                let big = (s.big * less).min(self.no_wider(lay, &text) / side);
                let (half, high) = (half(&text, big), big * side);
                let under = under(i, high) / high.max(1.0);
                // (All of it over the reels, not over what's beside them: a long one at the edge comes in a little.)
                let (down, room) = hung(Pos2::ZERO, half, if knows { under } else { vec2(0.0, under.y) });
                let down = down.to_vec2();
                let over: Vec<Pos2> = s.over.iter().map(|c| *c + down).collect();
                let at = clear_of(&found, &over, s.mid + down, room, row, over_the(lay.reels, room, side)) - down;
                found.push((at + down, room));
                let is = hung(at, half, under);
                worst = worst.min(clearance(&all, is.0, is.1, row));
                all.push(is);
                stand.push(Says { text, at, since: self.clock, big, under, c: self.look.gold });
            }
            (worst, stand)
        };
        let ways = [(false, 1.0, false), (false, 1.0, true)].into_iter().chain(CLOSER.map(|(short, less)| (short, less, true)));
        let mut best: Option<(f32, Vec<Says>)> = None;
        for (short, less, knows) in ways {
            let way = lays(short, less, knows);
            if best.as_ref().is_none_or(|b| way.0 > b.0) {
                best = Some(way);
            }
            if best.as_ref().is_some_and(|b| b.0 >= 0.0) {
                break;
            }
        }
        let stand = best.map_or(Vec::new(), |b| b.1);
        let told = stand.iter().map(|s| Stands { at: s.at, high: s.big * side, text: s.text.clone() }).collect();
        self.says.extend(stand);
        told
    }

    /// What's won on a place that has others all round it, each with a sum of its own: this one's no wider than that. Written out where it fits, said short where that says all of it ("18K"), and only then smaller.
    pub fn tells_in(&mut self, x100: u64, at: Pos2, wide: f32, big: f32, lay: &Lay) {
        let n = self.chips(x100);
        let fits = |text: &str| self.glyphs.wide(text, big) * lay.side() <= wide;
        let short = || Some(brief(n)).filter(|t| self.glyphs.has(t));
        let text = Some(commas(n)).filter(|t| fits(t)).or_else(short).unwrap_or_else(|| commas(n));
        let big = big.min(wide / (self.glyphs.wide(&text, 1.0) * lay.side()).max(0.1));
        self.says.push(Says { text, at, since: self.clock, big, under: Vec2::ZERO, c: self.look.gold });
    }

    /// What takes up room over the reels just now, each by its middle and half its size: the sums that stand there, and a sign, which is to be read too.
    fn standing(&self, lay: &Lay) -> Vec<(Pos2, Vec2)> {
        let stands = |s: &Says| {
            let t = self.clock - s.since;
            if let Some(i) = self.look.signed.iter().position(|x| *x == s.text) {
                let place = self.sign_at(s.at, s.big, i, lay).0;
                return (t < 0.8).then(|| (place.center(), place.size() / 2.0));
            }
            let (at, half) = hung(s.at, vec2(self.glyphs.wide(&s.text, s.big), s.big) * lay.side() * 0.5, s.under);
            // (They've risen by the time what's next comes up, and that rises after them: they take up all of the way.)
            let up = vec2(0.0, lay.side() * rises(t.max(0.3) as f32) / 2.0);
            (t < SAID && is_sum(&s.text)).then(|| (at - up, half + up))
        };
        self.says.iter().filter_map(stands).collect()
    }

    /// One of the signs, at the first of these heights (in rows from the middle of the reels) where it lies on nothing that's still there; or at the first of them all.
    pub fn sign_clear(&mut self, text: &str, rows: &[f32], big: f32, lay: &Lay) {
        let there = self.standing(lay);
        let at = |row: f32| lay.reels.center() + vec2(0.0, row * lay.cell.y);
        let clear = |row: f32| {
            let place = self.look.signed.iter().position(|x| *x == text).map(|i| self.sign_at(at(row), big, i, lay).0);
            place.is_none_or(|p| clearance(&there, p.center(), p.size() / 2.0, lay.cell.y) >= 0.0)
        };
        let row = rows.iter().copied().find(|row| clear(*row)).or(rows.first().copied()).unwrap_or(0.0);
        self.say(text, at(row), big, self.look.gold);
    }

    /// Where one of the signs is said, how much room there is for it, and how much of that it takes: all of it over the reels, wherever it's said.
    fn sign_at(&self, at: Pos2, big: f32, i: usize, lay: &Lay) -> (Rect, Vec2, f32) {
        let (room, most) = (vec2(lay.reels.width() * 0.80, lay.reels.height() * 0.30), big.min(1.2));
        let half = fits(self.signs.0[i].size() * self.signs.1, room) * most * 0.52;
        let on = Rect::from_center_size(lay.reels.center(), (lay.reels.size() - half * 2.0).max(Vec2::ZERO));
        (Rect::from_center_size(on.clamp(at), half * 2.0), room, most)
    }

    /// How high a sum may be so that it's no wider than the reels.
    fn no_wider(&self, lay: &Lay, text: &str) -> f32 {
        lay.reels.width() * 0.98 / self.glyphs.wide(text, 1.0).max(0.1)
    }

    /// Where a sum's written that's to be there, so high: no wider than the reels, and a long one (a million's) all of it over them. (On the first of them it lay half over the frame.) A short one stays where it's
    /// said, but for the page's edge: "x5" over the first reel was off it by a little, on a page of 4 to 3.
    pub fn fitted(&self, lay: &Lay, text: &str, at: Pos2, high: f32) -> (Pos2, f32) {
        let high = high.min(self.no_wider(lay, text));
        let half = self.glyphs.wide(text, high) / 2.0;
        let on = if half * 2.0 > lay.side() * LONG && lay.reels.contains(at) { lay.reels } else { lay.area };
        (pos2(at.x.clamp(on.left() + half, (on.right() - half).max(on.left() + half)), at.y), high)
    }

    /// What was said last isn't there yet: it comes up so much later (by the clock).
    pub fn later(&mut self, secs: f64) {
        if let Some(s) = self.says.last_mut() {
            s.since += secs;
        }
    }

    /// The signs that stand there already make way for what comes now.
    pub fn hush(&mut self) {
        for s in self.says.iter_mut().filter(|s| self.look.signed.contains(&s.text.as_str())) {
            s.since = s.since.min(self.clock - 0.93);
        }
    }

    /// That isn't said any more: something else is, right there.
    pub fn unsay(&mut self, text: &str) {
        self.says.retain(|s| s.text.as_str() != text);
    }

    /// The sum goes up to that, in so long.
    pub fn counts(&mut self, to: u64, long: f32) {
        self.count = (self.counted(), to, self.clock, long);
    }

    /// The sum is that, at once.
    pub fn counts_from(&mut self, now: u64) {
        self.count = (now, now, self.clock, 0.01);
    }

    /// What the sum says just now.
    pub fn counted(&self) -> u64 {
        let (a, b, since, long) = self.count;
        let u = out(((self.clock - since) as f32 / long).clamp(0.0, 1.0));
        if u >= 1.0 { b } else { (a as f64 + (b as f64 - a as f64) * u as f64) as u64 }
    }

    /// This spin's come to so much: it goes on what the round's paid.
    pub fn banks(&mut self, x100: u64, long: f32) {
        self.paid += x100;
        self.won = 0;
        self.counts(self.paid, long);
    }

    /// The round's come to the most there is: that's what it pays, so it's all that's shown, whatever that last win would have made it.
    pub fn most(&mut self, x100: u64) {
        self.paid = (self.paid + std::mem::take(&mut self.won)).min(x100);
        self.counts(self.paid, 0.1);
    }

    /// The cards come up: how it goes on is asked. (Not if that's here already. It was said on another page, or it was heard as my connection went.) A press was for what came before it: it isn't rushed itself, so
    /// that whoever's still tapping along has seen what's asked before they've answered it.
    pub fn asks(&mut self) {
        if self.more {
            (self.choice, self.known) = (None, true);
        } else {
            (self.choice, self.known, self.hurry) = (Some(self.clock), false, false);
            self.asked_at = self.last.unwrap_or(0.0);
        }
    }

    /// It's been asked for so many seconds (not by the clock: who's tapping along taps as fast as ever, however fast that goes).
    pub(crate) fn asked_long(&self) -> f64 {
        self.last.unwrap_or(0.0) - self.asked_at
    }

    pub fn asking(&self) -> bool {
        self.choice.is_some()
    }

    /// One's been picked, and it's had its moment; or what comes of it is here without that.
    pub fn answered(&self) -> bool {
        self.known || self.choice.is_some() && self.picked.map_or(self.more, |(_, at)| self.clock - at > 0.55)
    }

    pub fn cards_down(&mut self) {
        (self.choice, self.picked, self.known) = (None, None, false);
    }

    /// For how long it's been asked.
    pub fn asked_for(&self) -> f32 {
        self.choice.map_or(0.0, |at| (self.clock - at) as f32)
    }

    /// Which way was picked, and how long ago.
    pub fn picked(&self) -> Option<(usize, f32)> {
        self.picked.map(|(way, at)| (way, (self.clock - at) as f32))
    }

    /// How big a win that is. Where the bonus was paid for, that's by what's left with its price off it.
    fn level_of(&self, paid: u64) -> usize {
        match self.cost {
            0 => party_level(paid),
            cost if paid <= cost => 0,
            cost => party_level(paid - cost).max(1),
        }
    }

    /// A round that's come to so much is celebrated, if it's worth it. (What a bonus that was paid for came to is said, and only that where it's no more than its price. One that came to nothing has shown it already.)
    fn party_of(&mut self, paid: u64, house: &mut dyn House) {
        let crowned = self.crowned.take();
        let level = self.level_of(paid).max(crowned.map_or(0, |c| c.1));
        if level > 0 || (self.cost > 0 && paid > 0) {
            self.party = Some(Party { to: paid, since: self.clock, long: COUNTS[level], done: None, level, crown: crowned.map(|c| c.0), banged: [None; SHOTS[5]] });
            house.sound(Sound { name: ["gather", "big1", "big2", "big3", "big4", "big5"][level], loud: 1.0, pan: 0.0, cents: 0 });
            self.joins = self.last.filter(|_| level > 0);
        }
    }

    /// There's nothing to be seen of it just now: its pictures aren't there yet, or they're read again (the graphics card has begun anew). All of it stands still meanwhile, and so does whoever stands there: `ticks`
    /// takes it for the time in which nobody looked.
    pub(crate) fn unseen(&mut self, now: f64) {
        self.last.get_or_insert(now);
    }

    /// All that goes by itself, on to `now`.
    fn ticks(&mut self, now: f64) -> f32 {
        let gone = (now - self.last.unwrap_or(now)).max(0.0);
        let dt = gone.min(LOOKS) as f32;
        self.last = Some(now);
        self.clock += (dt * self.pace()) as f64;
        // (Nobody's looked for a while, and the clock stood still: so did whoever stands there.)
        self.slept = gone - dt as f64;
        if self.slept > 0.0 {
            self.actor.sleeps(self.slept);
            self.joins = self.joins.map(|on| on + self.slept);
            // (Nor has anybody seen what's asked meanwhile: a tap out of that time isn't an answer.)
            self.asked_at += self.slept;
        }
        self.actor.brisk = if self.quick { BRISK } else { 1.0 };
        self.actor.rush = (self.pace() / self.strides()) as f64;
        // (Who had something in hand as it began is glad of what's celebrated yet, once they're through with that: it's counted for a while.)
        if let Some(on) = self.joins {
            let left = self.party.as_ref().filter(|p| p.done.is_none()).map_or(0.0, |p| (p.long as f64 - (self.clock - p.since)) / self.pace() as f64);
            if left <= 0.0 || self.actor.joins(self.cheer, now - on, left, now) {
                self.joins = None;
            }
        }
        self.fx.step(now);
        let want = if self.party.is_some() || (self.choice.is_some() && !self.open) { 1.0 } else { 0.0 };
        self.dark += (want - self.dark) * (1.0 - (-7.0 * dt).exp());
        if let Some(p) = &mut self.party {
            if p.done.is_none() && (self.clock - p.since) as f32 >= p.long {
                p.done = Some(self.clock);
            }
            if p.done.is_some_and(|d| self.clock - d > 2.4) {
                self.party = None;
            }
        }
        let clock = self.clock;
        self.says.retain(|s| clock - s.since < 1.4);
        self.ghosts.retain(|g| now - g.2 < 0.17);
        self.flights.retain(|f| ((clock - f.since) as f32) < f.long);
        dt
    }

    // ------------------------------------------------------------------ how that's drawn

    /// A number out of its own numbers, with something dark under it.
    pub fn number(&self, p: &Painter, text: &str, at: Pos2, high: f32, a: f32) {
        let Some(n) = self.art.here("numbers", How::AsItIs) else { return };
        crate::put::note("number", Rect::from_center_size(at, vec2(self.glyphs.wide(text, high), high)), text);
        self.glyphs.draw(p, &n, text, at + vec2(high * 0.05, high * 0.07), high * 1.03, ink(Color32::BLACK, 0.55 * a), |_| (1.0, Vec2::ZERO, 1.0));
        self.glyphs.draw(p, &n, text, at, high, ink(Color32::WHITE, a), |_| (1.0, Vec2::ZERO, 1.0));
    }

    /// A number that rolls over about `at`, as high as `most` where the room's wide enough for it.
    pub fn rolls(&self, p: &Painter, n: &Rolls, now: f64, (at, most, room): (Pos2, f32, f32), a: f32) {
        let Some(tex) = self.art.here("numbers", How::AsItIs) else { return };
        let high = most.min(room / self.glyphs.even(&commas(n.most())).max(0.1));
        self.glyphs.rolled(p, &tex, n, now, (at + vec2(high * 0.05, high * 0.07), most * 1.03, room * 1.03), ink(Color32::BLACK, 0.55 * a));
        self.glyphs.rolled(p, &tex, n, now, (at, most, room), ink(Color32::WHITE, a));
    }

    /// The sum as it's shown just now, and its plate, if there's anything to show.
    pub fn summed(&self, lay: &Lay) -> Option<Summed> {
        let shown = self.chips(self.counted());
        if shown == 0 {
            return None;
        }
        // (Under the reels, and not over what lies on them: as big as there's room for there, but never small.)
        let edge = 4.0 * lay.k;
        let under = lay.sum.y > lay.reels.center().y;
        let room = if under { (lay.area.bottom() - edge - lay.reels.bottom()) / SUM } else { f32::INFINITY };
        let (at, high) = (lay.sum, (128.0 * lay.k).min(room.max(92.0 * lay.k)));
        let text = commas(shown);
        let more = (self.mult > 1 && self.won > 0).then(|| format!("{}x", self.mult));
        let wide = |high: f32| self.glyphs.wide(&text, high) + more.as_ref().map_or(0.0, |m| self.glyphs.wide(m, high * 0.92) + high * 0.5);
        let long = |high: f32| self.look.plate.map_or(wide(high) + high * 1.3, |s| s.around(wide(high) + high * 0.45, high * SUM));
        // (All of it on the page, however low the frame's edge is.)
        let y = |tall: f32| if under { at.y.max(lay.reels.bottom() + tall / 2.0) } else { at.y }.min(lay.area.bottom() - tall / 2.0 - edge);
        // (And clear of what else lies on its line: one that's too long for its place goes over to where there's room, and one there's no room for at all is written smaller. A billion covered how many candles
        // were lit.)
        let (from, to) = lay.line(y(high * SUM) + high * SUM / 2.0);
        let high = high * ((to - from) / long(high)).clamp(0.1, 1.0);
        let size = vec2(long(high), high * SUM);
        let x = if lay.frame.x_range().contains(at.x) { at.x.clamp(from + size.x / 2.0, (to - size.x / 2.0).max(from + size.x / 2.0)) } else { at.x };
        let (wide, plate) = (wide(high), Rect::from_center_size(pos2(x, y(size.y)), size));
        Some(Summed { text, more, wide, high, plate })
    }

    /// What flies, and the sum on its plate.
    pub fn sum(&self, p: &Painter, lay: &Lay, own: impl Fn(&Kit, &Painter, Rect) -> bool) {
        let Some(fx) = self.art.here("fx", How::AsItIs) else { return };
        let side = lay.side();
        for f in &self.flights {
            let u = over((self.clock - f.since) as f32, 0.0, f.long);
            let e = u * u * (3.0 - 2.0 * u);
            let mid = f.from + (f.to - f.from) * e + vec2(0.0, -side * f.arch * (u * std::f32::consts::PI).sin());
            match f.what {
                Flies::Symbol(i, big) => {
                    if let Some(s) = self.art.here("symbols", How::AsItIs) {
                        pic(p, fx.id(), uv(bit::SOFT), mid, Vec2::splat(side * big * 1.8), 0.0, light(self.look.gold, 0.35));
                        pic(p, s.id(), sixteenth(i), mid, Vec2::splat(side * big * (1.0 - 0.3 * u)), 0.0, Color32::WHITE);
                    }
                }
                Flies::Light(c) => {
                    pic(p, fx.id(), uv(bit::SPARK), mid, Vec2::splat(side * 0.7), 0.0, light(c, 1.0));
                    pic(p, fx.id(), uv(bit::SOFT), mid, Vec2::splat(side * 0.9), 0.0, light(c, 0.7 * (1.0 - u)));
                }
                Flies::Times(n) => self.number(p, &format!("{n}x"), mid, side * 0.62, 1.0),
            }
        }
        let Some(Summed { text, more, wide, high, plate }) = self.summed(lay) else { return };
        let mut at = plate.center();
        if own(self, p, plate) {
            crate::put::note("plate", plate, "");
        } else {
            at.y = self.slab(p, plate, 1.0).map_or(at.y, |f| f.center().y);
        }
        // It jumps as it grows.
        let t = (self.clock - self.count.2) as f32;
        let jump = if self.count.1 > self.count.0 { 0.16 * (1.0 - over(t, 0.0, 0.28)) } else { 0.0 };
        let Some(n) = self.art.here("numbers", How::AsItIs) else { return };
        let x = at.x - more.as_ref().map_or(0.0, |m| (self.glyphs.wide(m, high * 0.92) + high * 0.5) / 2.0);
        self.glyphs.draw(p, &n, &text, pos2(x, at.y), high * (1.0 + jump), Color32::WHITE, |_| (1.0, Vec2::ZERO, 1.0));
        if let Some(m) = more {
            let mx = at.x + wide / 2.0 - self.glyphs.wide(&m, high * 0.92) / 2.0;
            self.glyphs.draw(p, &n, &m, pos2(mx, at.y), high * 0.92, mix(Color32::WHITE, self.look.lights[1], 0.25), |_| (1.0, Vec2::ZERO, 1.0));
        }
    }

    /// Words that come up, and go.
    pub fn words(&self, p: &Painter, lay: &Lay, house: &mut dyn House) {
        for s in &self.says {
            let t = (self.clock - s.since) as f32;
            let big = back(over(t, 0.0, 0.22));
            let sign = self.look.signed.iter().position(|x| *x == s.text);
            let (stay, long) = if sign.is_some() { (0.85, 1.2) } else { (0.55, SAID as f32) };
            let a = 1.0 - over(t, stay, long);
            if t < 0.0 || a <= 0.0 {
                continue;
            }
            if let Some(i) = sign {
                let (place, room, most) = self.sign_at(s.at, s.big, i, lay);
                if t > 0.16 && a > 0.3 {
                    crate::put::note("sign", place, &s.text);
                }
                self.sign(p, i, place.center(), room, big * most, a);
                continue;
            }
            let at = s.at - vec2(0.0, lay.side() * rises(t));
            let high = lay.side() * s.big * big;
            if is_sum(&s.text) {
                let (at, most) = self.fitted(lay, &s.text, at, lay.side() * s.big);
                if t > 0.16 && a > 0.3 {
                    crate::put::note("sum", Rect::from_center_size(at, vec2(self.glyphs.wide(&s.text, most), most)), &s.text);
                }
                self.number(p, &s.text, at, most * big, a);
            } else {
                p.text(at, Align2::CENTER_CENTER, &s.text, house.font(high, true), ink(s.c, a));
            }
        }
    }

    /// One of its signs, as big as fits in `room`.
    pub fn sign(&self, p: &Painter, i: usize, at: Pos2, room: Vec2, big: f32, a: f32) {
        let (Some(fx), Some(signs), Some(r)) = (self.art.here("fx", How::AsItIs), self.art.here("signs", How::AsItIs), self.signs.0.get(i)) else { return };
        let size = fits(r.size() * self.signs.1, room) * big;
        pic(p, fx.id(), uv(bit::SOFT), at, size * vec2(1.5, 2.6), 0.0, ink(Color32::BLACK, 0.55 * a));
        pic(p, signs.id(), *r, at, size, 0.0, ink(Color32::WHITE, a));
    }

    /// The machine's own plate, all of it in `r`: where its face is. (`None`: it has none, or it isn't here yet.)
    pub fn slab(&self, p: &Painter, r: Rect, a: f32) -> Option<Rect> {
        let s = self.look.plate.as_ref()?;
        let (t, fx) = (self.art.here("plate", How::AsItIs)?, self.art.here("fx", How::AsItIs)?);
        crate::put::note("plate", r, "");
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.14), r.size() * vec2(1.14, 1.55), 0.0, ink(Color32::BLACK, 0.55 * a));
        s.draw(p, t.id(), r, ink(Color32::WHITE, a));
        Some(s.face(r))
    }

    /// Words as they're painted there: their capitals `high`, or less, so that they're no wider than `room`; how high that is, and how wide they are.
    fn lettered(&self, text: &str, high: f32, room: f32) -> Option<(String, f32, f32)> {
        let l = &self.letters.as_ref()?.1;
        let text = caps(text);
        let high = l.fits(&text, high, room.max(1.0));
        let wide = l.wide(&text, high);
        Some((text, high, wide))
    }

    /// The same in one line, or in two if they're bigger that way, on a face so `tall`. (Broken where the two are most alike in length.)
    fn laid(&self, text: &str, tall: f32, room: f32) -> Option<(Vec<String>, f32, f32)> {
        let one = self.lettered(text, tall * ONE_LINE, room)?;
        let two = text.match_indices(' ').filter_map(|(i, _)| {
            let (a, b) = (self.lettered(&text[..i], tall * TWO_LINES, room)?, self.lettered(&text[i + 1..], tall * TWO_LINES, room)?);
            let high = a.1.min(b.1);
            Some((vec![a.0, b.0], high, (a.2 * high / a.1).max(b.2 * high / b.1)))
        });
        two.filter(|t| t.1 > one.1 * 1.12).max_by(|a, b| a.1.total_cmp(&b.1).then(b.2.total_cmp(&a.2))).or(Some((vec![one.0], one.1, one.2)))
    }

    /// Lines painted one under another, the middle of them in the middle of `on`.
    fn lines(&self, p: &Painter, lines: &[String], on: Rect, high: f32, a: f32) {
        for (i, l) in lines.iter().enumerate() {
            let y = (i as f32 - (lines.len() - 1) as f32 / 2.0) * high * LINE;
            self.painted(p, l, on.translate(vec2(0.0, y)), high, a);
        }
    }

    /// Words painted in the middle of `on`, as big as fits there, their capitals no taller than `high`. (Not with letters it hasn't got.)
    pub fn painted(&self, p: &Painter, text: &str, on: Rect, high: f32, a: f32) -> bool {
        self.tinted(p, text, on, high, ink(Color32::WHITE, a))
    }

    /// The same in another colour.
    pub fn tinted(&self, p: &Painter, text: &str, on: Rect, high: f32, c: Color32) -> bool {
        let (Some((text, high, _)), Some((name, l))) = (self.lettered(text, high, on.width()), &self.letters) else { return false };
        if !l.has(&text) {
            crate::put::note("lacks", on, &text);
            return false;
        }
        let Some(t) = self.art.here(name, How::AsItIs) else { return false };
        l.draw(p, &t, &text, on.center(), high, 0.0, c);
        true
    }

    /// How wide words are in its letters.
    pub fn wide(&self, text: &str, high: f32) -> f32 {
        self.letters.as_ref().map_or(0.0, |(_, l)| l.wide(&caps(text), high))
    }

    /// How far along something is that's kept, on the machine's plate: how many times over it counts now (that jumps as it changes, `since` then), how full it is, and what's written beside it.
    #[allow(clippy::too_many_arguments)]
    pub fn gauge(&self, p: &Painter, q: Rect, number: &str, since: f64, full: f32, words: &str, c: [Color32; 2], now: f64) {
        let (Some(fx), Some(face)) = (self.art.here("fx", How::AsItIs), self.slab(p, q, 1.0)) else { return };
        let h = face.height();
        // It fills with light, from its left end.
        if full > 0.0 {
            let r = Rect::from_min_size(face.min, vec2((face.width() * full.min(1.0)).max(h * 0.40), h)).shrink(h * 0.05);
            let c = mix(c[0], c[1], full);
            p.rect_filled(r, CornerRadius::same((h * 0.14).min(120.0) as u8), ink(c, 0.86));
            pic(&p.with_clip_rect(face.intersect(p.clip_rect())), fx.id(), uv(bit::SOFT), r.right_center(), vec2(h * 0.9, h * 1.7), 0.0, light(mix(c, Color32::WHITE, 0.35), 0.55 + 0.10 * (now as f32 * 3.0).sin()));
        }
        // The number that counts, and what it's of, side by side in the middle of it. (The number gives way first, so that the words can be read.)
        let gap = h * 0.28;
        let mut laid = None;
        for big in [0.84, 0.76, 0.68, 0.60] {
            let wide = self.glyphs.wide(number, q.height() * big);
            laid = self.laid(words, h, face.width() - h * 0.30 - wide - gap).map(|l| (q.height() * big, wide, l));
            if laid.as_ref().is_some_and(|l| l.2.1 > h * 0.37) {
                break;
            }
        }
        let Some((high, wide, (lines, tall, long))) = laid else { return };
        let left = face.center().x - (wide + gap + long) / 2.0;
        self.lines(p, &lines, Rect::from_min_size(pos2(left + wide + gap, face.top()), vec2(long + 1.0, h)), tall, 1.0);
        let t = (self.clock - since) as f32;
        // (It comes in bigger than its plate is high: all of it's on the page then too, however low the plate lies.)
        let big = high * (1.0 + 0.9 * (1.0 - back(over(t, 0.0, 0.45))));
        let at = pos2(left + wide / 2.0, face.center().y.min(p.clip_rect().bottom() - big / 2.0 - 1.0));
        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(h * 2.2), 0.0, light(self.look.gold, 0.16 + 0.06 * (now as f32 * 3.0).sin() + 0.6 * (1.0 - over(t, 0.0, 0.8))));
        self.number(p, number, at, big, 1.0);
    }

    /// Something written on the machine's plate.
    pub fn plate(&self, p: &Painter, r: Rect, text: &str) {
        if let Some(face) = self.slab(p, r, 1.0)
            && let Some((lines, high, _)) = self.laid(text, face.height(), face.width() - face.height() * 0.20)
        {
            self.lines(p, &lines, face, high, 1.0);
        }
    }

    /// Numbers in the machine's own numerals and the words between them in its letters, side by side about `at`, no wider than `room`: "12 spins", "5x to 100x".
    pub fn gives(&self, p: &Painter, text: &str, at: Pos2, high: f32, room: f32, a: f32) {
        let Some((name, letters)) = &self.letters else { return };
        if let (Some(n), Some(l)) = (self.art.here("numbers", How::AsItIs), self.art.here(name, How::AsItIs)) {
            told(p, (&self.glyphs, &n), (letters, &l), text, at, high, room, a);
        }
    }

    /// What's written on a card that asks for a way to go on: what it's called, on the machine's own plate; what it gives; how it feels, where there's room for that; and what else is to be known.
    #[allow(clippy::too_many_arguments)]
    pub fn way(&self, p: &Painter, r: Rect, z: f32, name: &str, gives: &str, feels: &str, says: &str, soft: Color32, a: f32, house: &dyn House) {
        let (on, count, lines) = on_card(r, z);
        if let Some(face) = self.slab(p, on, a)
            && let Some((lines, high, _)) = self.laid(name, face.height() * 1.10, face.width() * 0.95)
        {
            self.lines(p, &lines, face, high, a);
        }
        // (What it gives has a number in it, mostly: words alone are smaller.)
        let high = if gives.contains(|c: char| c.is_ascii_digit()) { 47.0 } else { 33.0 };
        self.gives(p, gives, pos2(r.center().x, r.top() + r.height() * count), high * z, r.width() * 0.88, a);
        says_on(p, r, z, count, &lines, [says, feels], ink(soft, a), house);
    }

    /// And a last line at the foot of it, in the machine's letters, for what's special.
    pub fn too(&self, p: &Painter, r: Rect, z: f32, text: &str, a: f32) {
        self.painted(p, text, Rect::from_center_size(pos2(r.center().x, r.top() + r.height() * 0.921), vec2(r.width() * 0.88, 30.0 * z)), 18.0 * z, a);
    }

    /// Where the machine's name goes: over the head of whoever stands there (`top`: how far down in their pictures that is), from `left` to the page's right edge. As big as there's room for, and all of it on the page.
    pub fn name(&self, lay: &Lay, size: Vec2, left: f32, top: f32, now: f64) -> Option<Rect> {
        let him = lay.him?;
        let room = Rect::from_min_max(pos2(left, lay.area.top() + 9.0), pos2(lay.area.right() - 9.0, him.top() + him.height() * top + 3.0));
        let size = fits(size, room.size().max(Vec2::ZERO));
        (size.x > 90.0).then(|| Rect::from_center_size(pos2(room.right() - (size.x / 2.0).max(room.width().min(size.x * 1.25) / 2.0), room.top() + size.y / 2.0 + 2.0 * (now as f32 * 0.9).sin()), size))
    }

    /// The machine's name there.
    pub fn logo(&self, p: &Painter, lay: &Lay, size: Vec2, left: f32, top: f32, now: f64) {
        if let (Some(r), Some(l)) = (self.name(lay, size, left, top, now), self.art.here("logo", How::AsItIs)) {
            crate::put::note("name", r, "");
            pic(p, l.id(), WHOLE, r.center(), r.size(), 0.0, ink(Color32::WHITE, 1.0 - self.dark));
        }
    }

    /// The celebration, over everything.
    fn party_shows(&mut self, ui: &mut Ui, p: &Painter, area: Rect, now: f64, house: &mut dyn House, home: &mut dyn FnMut(&Kit, &Painter, Rect, f32, f32)) {
        let Some(party) = &self.party else { return };
        let (Some(fx), Some(titles)) = (self.art.here("fx", How::AsItIs), self.art.here("titles", How::AsItIs)) else { return };
        let t = (self.clock - party.since) as f32;
        let u = if party.done.is_some() { 1.0 } else { over(t, 0.0, party.long) };
        // (Slow, then faster and faster, then it settles.)
        let shown = (party.to as f64 * smooth(u.powf(1.35), 0.0, 1.0) as f64) as u64;
        let level = if party.done.is_some() || party.crown.is_some() { party.level } else { self.level_of(shown).max(1).min(party.level) };
        let a = self.dark * party.done.map_or(1.0, |d| 1.0 - over((self.clock - d) as f32, 2.0, 2.4));
        p.rect_filled(area, 0.0, ink(self.look.night, 0.76 * a));
        let c = area.center() - vec2(0.0, area.height() * 0.04);
        let tint = self.look.lights[level.saturating_sub(1)];
        let cheers = if level > 0 { 1.0 } else { 0.35 };
        for (k, s, b) in [(1.0f32, 1.5f32, 0.50f32 * cheers), (-0.6, 1.1, 0.35 * cheers)] {
            pic(p, fx.id(), uv(bit::RAYS), c, Vec2::splat(area.width().max(area.height()) * s), now as f32 * 0.22 * k, light(tint, b * a));
        }
        pic(p, fx.id(), uv(bit::SOFT), c, area.size() * vec2(1.0, 1.1), 0.0, light(tint, 0.30 * a));
        self.fireworks(p, &fx, area, level, t, a);
        self.coins(p, area, now, level, t, a);
        self.bangs(level, t, a, house);
        let Some(party) = &self.party else { return };
        let pop = back(over(t, 0.0, 0.35));
        // (A jackpot has its own name; what's won besides, one by how much it is.)
        let named = party.crown.and_then(|i| Some((self.art.here("signs", How::AsItIs)?, *self.signs.0.get(i)?, self.signs.1)));
        if level > 0 {
            let (from, r, whole) = named.unwrap_or_else(|| (titles.clone(), self.titles.0[level - 1], self.titles.1));
            let size = fits(r.size() * whole, vec2(area.width() * 0.66, area.height() * 0.32));
            let pulse = 1.0 + 0.015 * (now as f32 * 5.0).sin();
            pic(p, from.id(), r, c - vec2(0.0, area.height() * 0.15), size * pulse * pop, 0.0, ink(Color32::WHITE, a));
        } else {
            home(self, p, Rect::from_center_size(c - vec2(0.0, area.height() * 0.20), vec2(area.width() * 0.34, area.height() * 0.44) * pop.max(0.01)), now as f32, a);
            let big = (area.height() * 0.050).min(area.width() * 0.045);
            let (on, a) = (Rect::from_center_size(c + vec2(0.0, area.height() * 0.055), vec2(area.width() * 0.90, big * 1.4)), a * over(t, 0.1, 0.4));
            if !self.painted(p, self.look.home, on, big * 0.76, a) {
                p.text(on.center(), Align2::CENTER_CENTER, self.look.home, house.font(big, true), ink(Color32::from_rgb(240, 236, 250), a));
            }
        }
        let text = commas(self.chips(shown));
        let high = (area.height() * 0.17).min(area.width() * 0.80 / (self.glyphs.wide(&commas(self.chips(party.to)), 1.0)).max(1.0));
        let at = c + vec2(0.0, area.height() * 0.17);
        let up = if party.done.is_some() { 1.0 } else { 1.0 + 0.02 * (now as f32 * 26.0).sin() };
        self.number(p, &text, at, high * up, a);
        let x = format!("{}x", if shown >= 10_000 { commas(shown / 100) } else { format!("{}.{}", shown / 100, shown % 100 / 10) });
        self.number(p, &x, at + vec2(0.0, high * 0.92), high * 0.42, a);
        if ui.interact(area, ui.id().with("stage-party"), Sense::click()).clicked() {
            self.hurries();
        }
    }

    /// It's all to go faster till this beat's over; a celebration's count is over, and then the celebration.
    fn hurries(&mut self) {
        match &mut self.party {
            Some(p) if p.done.is_none() => p.done = Some(self.clock),
            Some(_) => self.party = None,
            None => self.hurry = true,
        }
    }

    /// Coins going up from below, and down again; those that are nearer are bigger, and go by in front of the others. And where it's huge, some that come down right before your eyes, at the sides, where they hide nothing.
    fn coins(&self, p: &Painter, area: Rect, now: f64, level: usize, t: f32, a: f32) {
        let Some(tex) = self.art.here("coins", How::AsItIs) else { return };
        let mut m = Mesh::with_texture(tex.id());
        let many = [0, 26, 44, 64, 90, 120][level];
        for i in 0..many as u64 {
            let every = 1.7 + 0.9 * hash(i, 60);
            let at = t - hash(i, 61) * every;
            if at < 0.0 {
                continue;
            }
            let round = (at / every) as u64;
            let u = at % every;
            let side = if hash(i, 62) < 0.5 { 0.0 } else { 1.0 };
            let x0 = area.left() + area.width() * side;
            let vx = (0.18 + 0.62 * hash(i, 63 + round)) * area.width() * if side < 0.5 { 1.0 } else { -1.0 } * 0.62;
            let vy = -(1.15 + 0.55 * hash(i, 64 + round)) * area.height();
            let pos = pos2(x0 + vx * u, area.bottom() + 20.0 + vy * u + 0.5 * 1.55 * area.height() * u * u);
            let big = area.height() * (0.030 + 0.034 * i as f32 / many as f32);
            if pos.y > area.bottom() + 20.0 + big {
                continue;
            }
            quad(&mut m, turned(now as f32 * (1.1 + 0.9 * hash(i, 66)) + hash(i, 68)), pos, Vec2::splat(big / COIN), 0.9 * hash(i, 67) - 0.45, ink(Color32::WHITE, a));
        }
        for i in 0..[0, 0, 0, 0, 8, 14][level] as u64 {
            let every = 2.6 + 1.4 * hash(i, 80);
            let at = t - 0.6 - hash(i, 81) * every;
            if at < 0.0 {
                continue;
            }
            let k = i * 31 + (at / every) as u64;
            let (u, big) = (at % every / every, area.height() * (0.10 + 0.07 * hash(i, 82)));
            let aside = area.width() * 0.13 * hash(k, 83);
            let x = if i % 2 == 0 { area.left() + aside } else { area.right() - aside };
            let pos = pos2(x, area.top() - big + (area.height() + 2.0 * big) * (0.55 * u + 0.45 * u * u));
            quad(&mut m, turned(now as f32 * (0.55 + 0.4 * hash(i, 84)) + hash(i, 85)), pos, Vec2::splat(big / COIN), 0.8 * hash(i, 86) - 0.4, ink(Color32::WHITE, a));
        }
        if !m.is_empty() {
            p.add(Shape::mesh(m));
        }
    }

    /// Every firework's heard as it bursts, from where it is, and no two of them alike.
    fn bangs(&mut self, level: usize, t: f32, a: f32, house: &mut dyn House) {
        let Some(party) = &mut self.party else { return };
        for (i, last) in party.banged.iter_mut().enumerate().take(SHOTS[level]) {
            let Some((k, u)) = burst(i as u64, SHOTS[level], t) else { continue };
            if u >= RISES && *last != Some(k) {
                *last = Some(k);
                if u < RISES + 0.15 && a > 0.4 {
                    house.sound(Sound { name: "burst", loud: 0.30 + 0.22 * hash(k, 74), pan: 1.5 * (aside(k) - 0.5), cents: [0, 300, -300][k as usize % 3] });
                }
            }
        }
    }

    /// Fireworks behind what it says, where it's huge: one goes up, bursts, and hangs there falling; then another somewhere else.
    fn fireworks(&self, p: &Painter, fx: &TextureHandle, area: Rect, level: usize, t: f32, a: f32) {
        let many = SHOTS[level];
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..many as u64 {
            let Some((k, u)) = burst(i, many, t) else { continue };
            let mid = area.min + area.size() * vec2(aside(k), 0.10 + 0.32 * hash(k, 72));
            let c = if k % 2 == 0 { self.look.gold } else { self.look.lights[(k / 2 % 5) as usize] };
            let (high, bright) = (area.height(), mix(c, Color32::WHITE, 0.45));
            let line = uv(bit::CORE).shrink2(vec2(0.0, 0.07));
            if u < RISES {
                // (Up, slower and slower, with its tail behind it.)
                let foot = pos2(mid.x + area.width() * 0.08 * (hash(k, 73) - 0.5), area.bottom());
                let there = |u: f32| foot + (mid - foot) * out((u / RISES).max(0.0));
                let way: Vec<_> = (0..7).map(|q| q as f32 / 6.0).map(|q| (there(u - 0.20 * q), high * 0.008 * (1.0 - q), light(self.look.gold, 0.85 * a * (1.0 - q)))).collect();
                ribbon(&mut m, line, &way);
                quad(&mut m, uv(bit::SPARK), there(u), Vec2::splat(high * 0.050), 0.0, light(bright, a));
                continue;
            }
            let v = u - RISES;
            // (The flash of it, and what it lights of the sky.)
            quad(&mut m, uv(bit::SOFT), mid, Vec2::splat(high * 0.85), 0.0, light(bright, 0.75 * a * (1.0 - over(v, 0.0, 0.18)).powi(2)));
            quad(&mut m, uv(bit::SOFT), mid, Vec2::splat(high * 1.05), 0.0, light(c, 0.34 * a * (1.0 - over(v, 0.0, 0.9)).powi(2)));
            let left = 1.0 - over(v, 0.50, HANGS);
            for j in 0..SPARKS {
                // (Two shells of them, one inside the other: that one's gold. Each draws its light behind it, long as it flies and shorter as it hangs.)
                let inner = j % 3 == 0;
                let way = std::f32::consts::TAU * (j as f32 + 0.6 * hash(k, 200 + j)) / SPARKS as f32;
                let far = high * if inner { 0.12 + 0.06 * hash(k, 300 + j) } else { 0.25 + 0.07 * hash(k, 300 + j) };
                let there = |v: f32| mid + Vec2::angled(way) * far * (1.0 - (-3.2 * v.max(0.0)).exp()) + vec2(0.0, high * 0.10 * v.max(0.0).powi(2));
                let (own, white) = if inner { (self.look.gold, mix(self.look.gold, Color32::WHITE, 0.45)) } else { (c, bright) };
                let twinkle = if v > 0.75 { 0.55 + 0.45 * (v * 46.0 + j as f32 * 2.4).sin() } else { 1.0 };
                let tail: Vec<_> = (0..6).map(|q| q as f32 / 5.0).map(|q| (there(v - (0.14 + 0.22 * left) * q), high * 0.0062 * (1.0 - 0.8 * q), light(own, 0.95 * a * left * (1.0 - q)))).collect();
                ribbon(&mut m, line, &tail);
                quad(&mut m, uv(bit::SPARK), there(v), Vec2::splat(high * 0.040 * (0.45 + 0.55 * left)), 0.0, light(white, a * left * twinkle));
                if v > 0.6 && hash(k + j, (v * 14.0) as u64) > 0.93 {
                    quad(&mut m, uv(bit::GLINT), there(v), Vec2::splat(high * 0.075), 0.0, light(white, a * left));
                }
            }
        }
        if !m.is_empty() {
            p.add(Shape::mesh(m));
        }
    }
}

/// How many fireworks go up at a time, by how big it is.
const SHOTS: [usize; 6] = [0, 0, 0, 0, 3, 5];

/// And of how many sparks each is.
const SPARKS: u64 = 57;

/// How far from the left a firework bursts, of the whole width.
fn aside(k: u64) -> f32 {
    0.07 + 0.86 * hash(k, 71)
}

/// How much of one of the coin's pictures is coin.
const COIN: f32 = 0.94;

/// The coin's picture when it's turned so many times round (its back is like its front).
fn turned(times: f32) -> Rect {
    let i = ((times * 2.0).rem_euclid(1.0) * 40.0) as usize % 40;
    Rect::from_min_size(pos2((i % 8) as f32 / 8.0, (i / 8) as f32 / 5.0), vec2(1.0 / 8.0, 1.0 / 5.0)).shrink2(vec2(0.5 / 1280.0, 0.5 / 800.0))
}

/// How long a firework goes up, and how long what's left of it hangs there.
const RISES: f32 = 0.62;
const HANGS: f32 = 1.75;

/// Which firework the `i`th of so many is, `t` after it's all begun, and for how long it's been going.
fn burst(i: u64, many: usize, t: f32) -> Option<(u64, f32)> {
    let every = RISES + HANGS + 0.35;
    let at = t - 0.15 - every * i as f32 / many as f32;
    (at >= 0.0).then(|| (i * 101 + (at / every) as u64 * 17, at % every)).filter(|(_, u)| *u < RISES + HANGS)
}

// ---------------------------------------------------------------------- the two put together

/// How high the plate under the sum is, by its numbers.
const SUM: f32 = 1.42;

/// The most ways there are to go on, or things there are to press on a machine.
const WAYS: usize = 4;

/// What's a machine's own.
pub trait Scene: Sized + 'static {
    type Beat: Clone + std::fmt::Debug + 'static;
    const LOOK: Look;
    /// Whoever stands there, and all they do.
    const CAST: Cast;
    fn new() -> Self;
    /// Its part of a round's beats.
    fn beats(b: Beats) -> Vec<Self::Beat>;
    fn lays(&self, area: Rect) -> Lay;
    /// The lay its pictures are made for: where the frame moves in the course of things, that's how it is at its biggest.
    fn sizes(&self, area: Rect) -> Lay {
        self.lays(area)
    }
    /// Its pictures are asked for, all of them at once, whichever come first: whether they're all there.
    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool;
    /// A round's been asked for: what's on the reels goes, and what's left of a bonus. (`spun`: it begins with a spin.)
    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House);
    /// The house said no.
    fn stays(&mut self, k: &mut Kit);
    /// It's all over, and the last card's going: whatever still stands as it did in a bonus goes home now, by itself, and not only once the next round's asked for. (The mole "came back up", it said on the card,
    /// and there he stood, down in the gold.)
    fn homes(&mut self, k: &mut Kit, house: &mut dyn House);
    /// The next beat begins (`next`: those after it). How long it takes (for ever: [`goes_on`](Scene::goes_on) says when it's over).
    fn begins(&mut self, k: &mut Kit, beat: &Self::Beat, next: &VecDeque<Self::Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32;
    /// Goes on with what's being shown. Whether it's over. (`more`: what comes after it is here.)
    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Self::Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool;
    /// What whoever stands there does in that beat, if it's about something of theirs. They're told of it as the beats before it go by, because they need a second or two for it; and once more as it begins.
    fn does(&self, _k: &Kit, _beat: &Self::Beat) -> Option<Cue> {
        None
    }
    /// That beat's all about them, and it comes out of nowhere, or nearly (a trick as the reels begin to turn, a bonus that's been bought): what's before it goes on till they're ready for it, for as long as its cue
    /// says at the most, and only then does it begin. (Where something of it's to be seen before they come to theirs, it sees to that itself: [`Kit::waits`].)
    fn held(&self, _beat: &Self::Beat) -> bool {
        false
    }
    /// What they did in the beat before this one goes for this one as well (two in one breath).
    fn same(&self, _before: &Self::Beat, _beat: &Self::Beat) -> bool {
        false
    }
    /// About how long that beat takes, for that: rather less than more.
    fn takes(&self, _k: &Kit, _beat: &Self::Beat) -> f32 {
        0.4
    }
    /// What goes by itself.
    fn steps(&mut self, k: &mut Kit, dt: f32, now: f64, lay: &Lay, house: &mut dyn House);
    /// All of it, back to front, but what's won and what's asked. (`hall`: how far what's behind it all is shaken.)
    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, house: &mut dyn House);
    /// What's on one of the cards that ask: in `r`, at a scale of `s`, `hot` as it's pointed at, so much of it there.
    #[allow(clippy::too_many_arguments)]
    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House);
    /// Whoever comes home with less than was paid, in `r`.
    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32);
    /// Where the ways to go on are, if they're on the machine itself (the scene draws them): as many as there are. None: they're on the cards.
    fn choices(&self, _k: &Kit, _lay: &Lay) -> Option<Vec<Rect>> {
        None
    }
    /// The way it goes on by itself while the spins go by themselves, and after how many seconds of asking.
    fn alone(&self, _k: &Kit) -> Option<(usize, f32)> {
        None
    }
    /// What the big button says while it's asked, and which way that is.
    fn button(&self, _k: &Kit) -> Option<(&'static str, usize)> {
        None
    }
    /// What it has on the graphics card besides the kit's isn't there any more ([`Game::forgets`]).
    fn forgets(&mut self) {}
    /// What there is to press on the machine itself while nothing's asked (no more than [`WAYS`]).
    fn presses(&self, _k: &Kit, _lay: &Lay) -> Vec<Rect> {
        Vec::new()
    }
    /// One of those is pressed.
    fn pressed(&mut self, _k: &mut Kit, _i: usize, _now: f64, _lay: &Lay, _house: &mut dyn House) {}
    /// Something on it to take hold of and pull at while nothing's asked, and where that is; and what comes of it. (If it's as good as the button: [`Kit::pulled`].)
    fn grips(&self, _k: &Kit, _lay: &Lay) -> Option<Rect> {
        None
    }
    fn gripped(&mut self, _k: &mut Kit, _how: Grip, _now: f64, _lay: &Lay, _house: &mut dyn House) {}
    /// The bonus is on.
    fn seated(&self) -> bool;
    fn music(&self) -> &'static str;
    /// What the sum under the reels stands on, if it's something of its own: `r` is as much as the digits need. (If not, it's a dark one with a gold edge.)
    fn plaque(&self, _k: &Kit, _p: &Painter, _r: Rect) -> bool {
        false
    }
    /// The sign over the three cards that ask how it goes on.
    fn sign(&self, k: &Kit) -> usize {
        k.look.sign
    }
    /// The picture that goes with one of its ways to play: which of the sheet's sixteen.
    fn badge(&self, way: u8) -> usize;
    /// What there is to say with nothing going on.
    fn quips(&self) -> &'static [&'static str];
    /// Which of those tell of somebody who plays at the casino's tables, and who that is (by their key there): with them taken out that one's left out too.
    fn tells_of(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }
    /// Somebody's been taken out of the casino's cast, or put back: whoever's away now.
    fn without(&mut self, _away: &[&'static str]) {}
}

/// How what there is to take hold of is held: that far from where it was taken; let go of, after that; or no more than pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    Held(Vec2),
    Goes,
    Tapped,
}

pub struct Show<S: Scene> {
    pub kit: Kit,
    pub scene: S,
    beats: VecDeque<S::Beat>,
    doing: Option<Doing<S::Beat>>,
    /// When the one that's on is over, by the clock, as whoever stands there was told last (never: that's not known).
    till: f64,
    /// It's been told to go home since the last beats came.
    homed: bool,
    told: Told,
    /// What's theirs in the beat that's on, and when that is by the clock; and the pace they've heard of: whether it's being pressed on, and whether every spin's quick.
    cue: Option<(Cue, f64)>,
    heard: (bool, bool),
    /// The next beat's held till they're ready for it ([`Scene::held`]); and what was before it.
    holds: bool,
    last: Option<S::Beat>,
}

/// How long the last card's stood there, with all of it told, before the machine goes home behind it. (The card itself goes from the second on.)
pub(crate) const HOMES: f64 = 1.85;
/// And how long what won an everyday spin is lit up, once it's over, before the light's back on all of them.
pub(crate) const SEEN: f64 = 1.6;

impl<S: Scene> Default for Show<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: Scene> Show<S> {
    pub fn new() -> Show<S> {
        Show { kit: Kit::new(const { &S::LOOK }, const { &S::CAST }), scene: S::new(), beats: VecDeque::new(), doing: None, till: 0.0, homed: true, told: Told::default(), cue: None, heard: (false, false), holds: false, last: None }
    }

    /// (For the lab, which has beats of its own.)
    pub fn told(&mut self, beats: impl IntoIterator<Item = S::Beat>) {
        // (Out of nowhere, as the lab has them.)
        if self.is() == Is::Still {
            self.kit.at = self.kit.bet;
        }
        (self.kit.asked, self.kit.partied) = (false, false);
        self.homed = false;
        self.beats.extend(beats);
    }

    fn begins(&mut self, spun: bool, cost: u64, house: &mut dyn House) {
        let k = &mut self.kit;
        (k.asked, k.at) = (true, k.bet);
        k.fresh();
        (k.paid, k.cost, k.party, k.partied) = (0, cost, None, true);
        k.counts_from(0);
        k.cards_down();
        (k.told, k.crowned, k.cheer, k.joins) = (None, None, None, None);
        // (What they were still going to be glad of was the round before this one.)
        if !k.actor.told() {
            k.actor.lets_be();
        }
        self.scene.leaves(k, spun, house);
    }

    fn picks(&mut self, way: usize, house: &mut dyn House) {
        let k = &mut self.kit;
        (k.picked, k.told, k.asked) = (Some((way, k.clock)), Some(way as u8), true);
        house.sound(Sound { name: "pick", loud: 1.0, pan: 0.0, cents: way as i32 * 200 });
    }

    /// Whoever stands there is told of the next thing that's theirs to do, if it's near: it's so `long` till the beat after this one is over.
    fn calls(&mut self, beat: &S::Beat, long: f32, now: f64) {
        // (By the clock; and in seconds. It's only pressed on till this beat's over.)
        let (mut before, mut t, mut secs, strides) = (beat, long, long / self.kit.pace(), self.kit.strides());
        for (i, beat) in self.beats.iter().enumerate() {
            let nth = self.told.nth + 1 + i as u64;
            if t > AHEAD && !self.told.knows(nth) {
                return;
            }
            if let Some(cue) = self.scene.does(&self.kit, beat).filter(|_| !self.scene.same(before, beat)) {
                let when = now + (secs + cue.after / strides) as f64;
                return self.told.of(nth, cue, when, now, &mut self.kit.actor);
            }
            let takes = self.scene.takes(&self.kit, beat);
            (t, secs) = (t + takes, secs + takes / strides);
            before = beat;
        }
    }

    /// The next beat's all about whoever stands there, and they aren't ready for it yet.
    fn waits(&mut self, before: Option<&S::Beat>, now: f64) -> bool {
        let Some(beat) = self.beats.front().filter(|b| self.scene.held(b)) else { return false };
        let Some(cue) = self.scene.does(&self.kit, beat).filter(|_| !before.is_some_and(|b| self.scene.same(b, beat))) else { return false };
        // (They hear of it here if they haven't yet, there was nothing before it; and if they have, that it's now.)
        if !std::mem::replace(&mut self.holds, true) {
            self.told.of(self.told.nth + 1, cue, now + (cue.after / self.kit.strides()) as f64, now, &mut self.kit.actor);
        }
        self.kit.next_waits(cue.after, now)
    }

    /// (For the tests.) It's all over, and what stood as it did in a bonus has gone home.
    #[cfg(test)]
    pub(crate) fn is_home(&self) -> bool {
        self.homed
    }

    /// They're told once more of what's to come, in the middle of a beat, as it is by now.
    fn again(&mut self, now: f64) {
        let Some(d) = self.doing.take() else { return };
        let (clock, nth) = (self.kit.clock, self.told.nth);
        if let Some((cue, at)) = self.cue.filter(|c| clock < c.1 && !self.told.knows(nth + 1)) {
            self.told.of(nth, cue, now + (at - clock) / self.kit.pace() as f64, now, &mut self.kit.actor);
        }
        let long = if d.long.is_finite() { d.long } else { self.scene.takes(&self.kit, &d.beat) };
        self.calls(&d.beat, (d.since + long as f64 - clock).max(0.0) as f32, now);
        self.doing = Some(d);
    }

    /// Goes on to `now`: the beats, and all that's moving.
    pub(crate) fn steps(&mut self, now: f64, lay: &Lay, house: &mut dyn House) {
        let dt = self.kit.ticks(now);
        // (Where there's no room for them beside it, or no film of them, there's nothing to wait for.)
        self.kit.actor.there = lay.him.is_some() && !self.kit.actor.filmless();
        // (Unless it's been said somewhere else: what's come of that is here by then.)
        if self.kit.alone && self.is() == Is::Asks && self.beats.is_empty() {
            if let Some((way, _)) = self.scene.alone(&self.kit).filter(|(_, after)| self.kit.asked_for() >= *after) {
                self.picks(way, house);
            }
        }
        // (It's pressed on, or it's quick from here on, or neither any more: they hear of it, and go with it. Whoever let go of the button in the middle of a spin saw the sword come down long before its win.)
        let paced = (self.kit.hurry, self.kit.quick);
        if std::mem::replace(&mut self.heard, paced) != paced {
            self.kit.actor.repaced(now);
            self.again(now);
        }
        let (next, was) = (self.kit.actor.next().filter(|b| *b != ASIDE), self.kit.actor.cuts);
        self.kit.actor.steps(now);
        self.scene.steps(&mut self.kit, dt, now, lay, house);
        // (Somebody else stands there all at once, who knows of nothing yet. What was held for whoever stood there is held for them: Loki came just as his own trick was, and snapped his fingers after it.)
        let cuts = self.kit.actor.cuts;
        if cuts != was {
            self.told.anew();
            self.holds = false;
        }
        // (Several may be over between one frame and the next.)
        let mut before: Option<S::Beat> = self.last.take();
        for _ in 0..8 {
            if let Some(mut d) = self.doing.take() {
                self.kit.more = !self.beats.is_empty();
                if !self.scene.goes_on(&mut self.kit, &mut d, !self.beats.is_empty(), now, lay, house) {
                    // (It's grown, or it's over sooner: what comes after it comes then, and they have to hear of that before they've swung at nothing.)
                    let ends = d.since + d.long as f64;
                    if ends.is_finite() && (ends - self.till).abs() > 0.05 {
                        self.till = ends;
                        self.calls(&d.beat, (ends - self.kit.clock).max(0.0) as f32, now);
                    }
                    self.doing = Some(d);
                    break;
                }
                (self.kit.hurry, self.heard.0) = (false, false);
                #[cfg(test)]
                crate::actor::TOOK.with_borrow_mut(|t| t.push((self.scene.takes(&self.kit, &d.beat), (self.kit.clock - d.since) as f32)));
                before = Some(d.beat);
            }
            if self.waits(before.as_ref(), now) {
                self.last = before.take();
                break;
            }
            // (A press while it was held was for the wait, and that's over with it. What was waited for is seen as it's meant to be, or as fast as somebody wants it who presses again.)
            if std::mem::take(&mut self.holds) {
                (self.kit.hurry, self.heard.0) = (false, false);
            }
            let Some(beat) = self.beats.pop_front() else { break };
            let since = self.kit.clock;
            let cue = self.scene.does(&self.kit, &beat).filter(|_| !before.as_ref().is_some_and(|b| self.scene.same(b, &beat)));
            self.cue = cue.map(|c| (c, since + c.after as f64));
            self.told.on();
            #[cfg(test)]
            self.kit.actor.asked(cue, self.told.nth, &beat);
            self.kit.beat = self.told.nth;
            if let Some(cue) = cue {
                let when = now + (cue.after / self.kit.pace()) as f64;
                self.told.of(self.told.nth, cue, when, now, &mut self.kit.actor);
            }
            let long = self.scene.begins(&mut self.kit, &beat, &self.beats, now, lay, house);
            self.till = since + long as f64;
            self.calls(&beat, if long.is_finite() { long } else { self.scene.takes(&self.kit, &beat) }, now);
            self.doing = Some(Doing { beat, since, long, step: 0 });
        }
        // (They've begun with what was next, or that's off: they've ears for what comes after it. Or somebody else has come, just now or in what's begun since.)
        if self.kit.actor.cuts != cuts {
            self.told.anew();
        }
        if self.kit.actor.cuts != was || next.is_some_and(|b| self.told.is_off(b, &self.kit.actor)) {
            self.again(now);
        }
        if self.doing.is_none() && self.beats.is_empty() && !self.kit.asked {
            // (All of it's been seen: what's kept is what there is now. A bonus went home to how it was before it, for a moment.)
            self.kit.kept = self.kit.next;
        }
        if self.doing.is_none() && self.beats.is_empty() && !self.kit.asked && !self.kit.partied {
            self.kit.partied = true;
            // (All of it: what the last spin won as well, if the machine hasn't put that on the rest.)
            self.kit.party_of(self.kit.paid + self.kit.won, house);
        }
        let k = &mut self.kit;
        let goes = k.party.as_ref().is_none_or(|p| p.done.is_some_and(|d| k.clock - d > HOMES));
        if !self.homed && self.doing.is_none() && self.beats.is_empty() && !k.asked && k.partied && k.choice.is_none() && goes {
            self.homed = true;
            self.scene.homes(k, house);
        }
        self.kit.still = self.is() == Is::Still;
    }

    /// The ways to go on that are on the machine itself: they're pointed at and pressed there.
    fn open(&mut self, ui: &mut Ui, at: &[Rect], house: &mut dyn House) {
        let (t, free) = (self.kit.asked_for(), self.kit.picked.is_none());
        let mut pressed = None;
        for (i, r) in at.iter().enumerate().take(WAYS) {
            let resp = ui.interact(*r, ui.id().with(("stage-way", i)), Sense::click());
            self.kit.hot[i] = ui.ctx().animate_bool_with_time(ui.id().with(("stage-way-hot", i)), resp.hovered() && free, 0.12);
            if free && resp.clicked() && t > 0.35 {
                pressed = Some(i);
            }
            if free {
                resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
        }
        if let Some(i) = pressed {
            self.picks(i, house);
        }
    }

    /// What there is to press on it while nothing's asked, and nothing's celebrated over it.
    fn presses(&mut self, ui: &mut Ui, lay: &Lay, now: f64, house: &mut dyn House) {
        if self.kit.choice.is_some() || self.kit.party.is_some() {
            return;
        }
        let mut pressed = None;
        for (i, r) in self.scene.presses(&self.kit, lay).into_iter().enumerate().take(WAYS) {
            let resp = ui.interact(r, ui.id().with(("stage-press", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            self.kit.hot[i] = ui.ctx().animate_bool_with_time(ui.id().with(("stage-press-hot", i)), resp.hovered(), 0.12);
            if resp.clicked() {
                pressed = Some(i);
            }
        }
        if let Some(i) = pressed {
            self.scene.pressed(&mut self.kit, i, now, lay, house);
        }
        let grips = self.scene.grips(&self.kit, lay);
        let mut hot = false;
        if let Some(r) = grips {
            let resp = ui.interact(r, ui.id().with("stage-grip"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Grab);
            hot = resp.hovered() || resp.is_pointer_button_down_on();
            let way = ui.input(|i| Some(i.pointer.latest_pos()? - i.pointer.press_origin()?));
            let how = match way {
                _ if resp.clicked() => Some(Grip::Tapped),
                _ if resp.drag_stopped() => Some(Grip::Goes),
                Some(by) if resp.is_pointer_button_down_on() => Some(Grip::Held(by)),
                _ => None,
            };
            if let Some(how) = how {
                if matches!(how, Grip::Held(_)) {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                self.scene.gripped(&mut self.kit, how, now, lay, house);
            } else if self.kit.held {
                // (Let go of where nobody saw it: that isn't a pull.)
                self.scene.gripped(&mut self.kit, Grip::Goes, now, lay, house);
                self.kit.pulled = false;
            }
            self.kit.held = matches!(how, Some(Grip::Held(_)));
        } else {
            self.kit.held = false;
        }
        self.kit.grip = ui.ctx().animate_bool_with_time(ui.id().with("stage-grip-hot"), hot, 0.12);
    }

    /// The cards that ask how it goes on.
    fn cards(&mut self, ui: &mut Ui, p: &Painter, area: Rect, lay: &Lay, now: f64, house: &mut dyn House) {
        if self.kit.choice.is_none() {
            return;
        }
        if let Some(at) = self.scene.choices(&self.kit, lay) {
            return self.open(ui, &at, house);
        }
        let k = &self.kit;
        let Some(since) = k.choice else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let t = (k.clock - since) as f32;
        crate::put::note("over", area, "");
        p.rect_filled(area, 0.0, ink(k.look.night, 0.82 * k.dark));
        k.sign(p, self.scene.sign(k), pos2(area.center().x, area.top() + area.height() * 0.105), vec2(area.width() * 0.62, area.height() * 0.140), back(over(t, 0.0, 0.3)), 1.0);
        let s = (area.width() / 1500.0).min(area.height() / 860.0);
        p.text(pos2(area.center().x, area.top() + area.height() * 0.205), Align2::CENTER_CENTER, k.look.asks, house.font(24.0 * s.max(0.55), false), ink(Color32::from_rgb(232, 228, 246), over(t, 0.15, 0.4)));
        let gap = 34.0 * s;
        let card = vec2(((area.width() * 0.90 - 2.0 * gap) / 3.0).min(400.0 * s), area.height() * 0.70);
        let left = area.center().x - (card.x * 3.0 + gap * 2.0) / 2.0;
        let mut pressed = None;
        for i in 0..3 {
            let up = back(over(t, 0.12 + 0.09 * i as f32, 0.46 + 0.09 * i as f32));
            let mid = pos2(left + card.x / 2.0 + i as f32 * (card.x + gap), area.top() + area.height() * 0.605 + (1.0 - up) * area.height() * 0.5);
            let r = Rect::from_center_size(mid, card);
            let resp = ui.interact(r, ui.id().with(("stage-way", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let mut hot = ui.ctx().animate_bool_with_time(ui.id().with(("stage-way-hot", i)), resp.hovered() && k.picked.is_none(), 0.12);
            let (mut big, mut a) = (1.0 + 0.03 * hot, 1.0);
            if let Some((way, at)) = k.picked {
                let u = over((k.clock - at) as f32, 0.0, 0.5);
                if way == i { (big, hot) = (1.0 + 0.10 * back(u), 1.0) } else { a = 1.0 - out(u) }
            }
            if a > 0.02 {
                let r = Rect::from_center_size(mid, card * big);
                let glow = k.look.lights[[1, 2, 4][i]];
                leaf(p, fx.id(), r, s, k.look.night, k.look.gold, glow, hot, a);
                pic(&p.with_clip_rect(r.shrink(4.0 * s).intersect(p.clip_rect())), fx.id(), uv(bit::RAYS), pos2(r.center().x, r.top() + r.height() * 0.335), Vec2::splat(r.width() * 1.5), now as f32 * 0.12, light(glow, 0.20 * a));
                self.scene.card(k, p, r, i, s, hot, a, now, house);
            }
            if resp.clicked() && t > 0.35 && k.picked.is_none() {
                pressed = Some(i);
            }
        }
        if let Some(i) = pressed {
            self.picks(i, house);
        }
    }
}

/// (For the tests.) These beats come out of nowhere: how long the `nth` of them was held for whoever stands there, how long it took from when it began (in seconds), and whether they came to what's theirs in it.
/// Once it's been held for so long somebody presses on, for as long as it is. (`who`: the way to play, for who's there; and for how long they've stood there.)
#[cfg(test)]
pub(crate) fn held<S: Scene>(beats: &[S::Beat], nth: usize, who: (u8, f64), quick: bool, presses: Option<f64>) -> (f64, f64, bool) {
    struct Nobody;
    impl House for Nobody {
        fn film(&mut self, _name: &'static str) -> Option<Box<dyn crate::Film>> {
            None
        }
        fn sound(&mut self, _s: Sound) {}
        fn music(&mut self, _name: Option<&'static str>) {}
        fn font(&self, size: f32, _bold: bool) -> egui::FontId {
            egui::FontId::proportional(size)
        }
    }
    crate::actor::HITS.take();
    crate::actor::HELD.take();
    let mut g = Show::<S>::new();
    let lay = g.scene.lays(Rect::from_min_size(Pos2::ZERO, vec2(1288.0, 813.0)));
    crate::Game::sets(&mut g, 100, 0, who.0, quick);
    let (frame, mut now, mut waited, mut took) = (1.0 / 60.0, 0.0, 0.0, 0.0);
    while now < who.1 {
        now += frame;
        g.steps(now, &lay, &mut Nobody);
    }
    g.told(beats.iter().cloned());
    while g.told.nth as usize <= nth + 1 && (g.doing.is_some() || !g.beats.is_empty()) {
        now += frame;
        assert!(now < 300.0, "it's never over");
        let next = g.told.nth as usize == nth && g.holds;
        if next && presses.is_some_and(|p| waited >= p) {
            g.kit.hurries();
        }
        waited += if next { frame } else { 0.0 };
        g.steps(now, &lay, &mut Nobody);
        took += if g.told.nth as usize == nth + 1 && g.doing.is_some() { frame } else { 0.0 };
    }
    (waited, took, crate::actor::HITS.with_borrow(|h| h.iter().any(|h| h.0 as usize == nth + 1)))
}

/// The card itself: dark, with a glow of its own at the top and a gold edge, and a finer one inside that.
#[allow(clippy::too_many_arguments)]
pub fn leaf(p: &Painter, fx: egui::TextureId, r: Rect, s: f32, night: Color32, gold: Color32, glow: Color32, hot: f32, a: f32) {
    let round = |d: f32| CornerRadius::same((26.0 * s - d).clamp(1.0, 120.0) as u8);
    let edge = (2.5 + 2.0 * hot) * s.max(0.6);
    pic(p, fx, uv(bit::SOFT), r.center() + vec2(0.0, 16.0 * s), r.size() * vec2(1.35, 1.22), 0.0, ink(Color32::BLACK, 0.55 * a));
    pic(p, fx, uv(bit::SOFT), r.center(), r.size() * vec2(1.7, 1.45), 0.0, light(glow, (0.24 + 0.34 * hot) * a));
    p.rect_filled(r, round(0.0), ink(mix(night, Color32::WHITE, 0.08), 0.97 * a));
    // (Its own light falls on it from above, and it's darker towards its foot.)
    let inside = r.shrink(edge);
    let own = p.with_clip_rect(inside.intersect(p.clip_rect()));
    pic(&own, fx, uv(bit::SOFT), pos2(r.center().x, r.top() + r.height() * 0.30), r.size() * vec2(1.8, 1.1), 0.0, light(glow, (0.16 + 0.10 * hot) * a));
    let deep = |a: f32| ink(mix(night, Color32::BLACK, 0.72), a);
    let foot = Rect::from_min_max(pos2(inside.left(), r.top() + r.height() * 0.52), pos2(inside.right(), inside.bottom() - 24.0 * s));
    let mut m = Mesh::default();
    for (y, c) in [(foot.top(), deep(0.0)), (foot.bottom(), deep(0.62 * a))] {
        m.colored_vertex(pos2(foot.left(), y), c);
        m.colored_vertex(pos2(foot.right(), y), c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    p.add(Shape::mesh(m));
    let last = CornerRadius { nw: 0, ne: 0, ..round(edge) };
    p.rect_filled(Rect::from_min_max(foot.left_bottom(), inside.max), last, deep(0.62 * a));
    p.rect_stroke(r, round(0.0), Stroke::new(edge, ink(mix(gold, Color32::WHITE, 0.4 * hot), a)), StrokeKind::Inside);
    let fine = 8.0 * s.max(0.5);
    p.rect_stroke(r.shrink(fine), round(fine), Stroke::new(1.0_f32, ink(gold, (0.30 + 0.25 * hot) * a)), StrokeKind::Inside);
}

/// Where things are on a card that asks for a way to go on, `z` big: the plate its name's on; how far down what it gives is, and the line under that and the one between them. (On a small page there's no room for that last one. On one that's narrow and tall the cards are, too: a name goes on two lines there.)
pub fn on_card(r: Rect, z: f32) -> (Rect, f32, Vec<f32>) {
    let slim = r.height() > r.width() * 2.2;
    let both = r.height() * 0.043 > 19.0 * z * 1.25;
    let on = Rect::from_center_size(pos2(r.center().x, r.top() + r.height() * 0.656), vec2(r.width() * 0.92, if slim { 84.0 } else { 58.0 } * z));
    if both { (on, 0.752, vec![0.862, 0.819]) } else { (on, 0.766, vec![0.856]) }
}

/// A line on a card, about its middle: how far down (a fraction of it), how big, how it's coloured.
pub fn line(p: &Painter, r: Rect, y: f32, text: &str, size: f32, bold: bool, c: Color32, house: &dyn House) {
    // (No wider than the card: smaller, then.)
    let wide = p.layout_no_wrap(text.into(), house.font(size, bold), c).size().x;
    let size = size * (r.width() * 0.88 / wide.max(1.0)).min(1.0);
    p.text(pos2(r.center().x, r.top() + r.height() * y), Align2::CENTER_CENTER, text, house.font(size, bold), c);
}

/// What's said on a card that asks for a way to go on, under what it gives (`count` down it) and over what's at its foot, `z` big: a row each, `lines` down it (`on_card`), the most telling first.
/// Where a row would be too small to be read, it's as big as can be read, on two rows if it takes them. (On half a page the cards are narrow: their words were written seven points high, and most of
/// the card stood empty.)
#[allow(clippy::too_many_arguments)]
pub fn says_on(p: &Painter, r: Rect, z: f32, count: f32, lines: &[f32], all: [&str; 2], c: Color32, house: &dyn House) {
    let all = &all[..lines.len().min(2)];
    let wide = r.width() * 0.88;
    let size = 19.0 * z;
    let one = all.iter().map(|text| size * (wide / p.layout_no_wrap(text.to_string(), house.font(size, false), c).size().x.max(1.0)).min(1.0)).fold(size, f32::min);
    if one < READ {
        let (top, foot) = (r.top() + r.height() * count + 26.0 * z, r.top() + r.height() * 0.925 - 24.0 * z);
        let gap = |size: f32| size * 0.25;
        // The biggest they fit in, on two lines each at the most.
        let biggest = |all: &[&str]| {
            let mut size = size.max(13.0);
            while size > one + 0.4 {
                let own: Vec<_> = all
                    .iter()
                    .rev()
                    .map(|text| {
                        let mut job = egui::text::LayoutJob::simple(text.to_string(), house.font(size, false), c, wide);
                        job.halign = egui::Align::Center;
                        p.layout_job(job)
                    })
                    .collect();
                let high = own.iter().map(|g| g.size().y).sum::<f32>() + gap(size) * (own.len() as f32 - 1.0);
                if high <= foot - top && own.iter().all(|g| g.rows.len() <= 2 && g.size().x <= wide + 0.5) {
                    return Some((size, high, own));
                }
                size -= 0.5;
            }
            None
        };
        // (With four games open at once there isn't room for both: then it's what it does that's said, and not how it feels. And where one goes on from the number over it, in small letters, it's that one:
        // "5x to 100x / for each thing that floats in".)
        let alone = match all {
            [_, b] if b.starts_with(char::is_uppercase) => Some(&all[..1]),
            [_, b] if b.starts_with(char::is_lowercase) => Some(&all[1..]),
            _ => None,
        };
        let both = biggest(all);
        let best = alone.filter(|_| both.as_ref().is_none_or(|b| b.0 < READ)).and_then(biggest).or(both);
        if let Some((size, high, own)) = best {
            let mut y = (top + foot - high) / 2.0;
            for g in own {
                let at = pos2(r.center().x, y);
                y += g.size().y + gap(size);
                crate::put::note("says", g.rect.translate(at.to_vec2()), &size.to_string());
                p.galley(at, g, c);
            }
            return;
        }
    }
    for (y, text) in lines.iter().zip(all) {
        crate::put::note("says", Rect::from_center_size(pos2(r.center().x, r.top() + r.height() * y), vec2(wide, 1.0)), &one.to_string());
        line(p, r, *y, text, size, false, c, house);
    }
}

/// How small the smallest is that's easily read, in points.
pub const READ: f32 = 11.0;

impl<S: Scene> Game for Show<S> {
    fn is(&self) -> Is {
        let k = &self.kit;
        if k.choice.is_some() && k.picked.is_none() {
            Is::Asks
        } else if k.asked || self.doing.is_some() || !self.beats.is_empty() || k.party.is_some() || !k.partied {
            Is::Going
        } else {
            Is::Still
        }
    }

    fn spins(&mut self, house: &mut dyn House) {
        self.begins(true, 0, house);
    }

    fn buys(&mut self, cost: u64, house: &mut dyn House) {
        self.begins(false, cost, house);
    }

    fn refused(&mut self) {
        self.kit.asked = false;
        // (What I said hasn't been heard: it's asked again, and all that's there stays as it is. Ember's whole board came down anew under the cards, and High Note's curtains went up once more.)
        if self.kit.picked.take().is_some() {
            self.kit.told = None;
            return;
        }
        self.scene.stays(&mut self.kit);
    }

    fn comes(&mut self, beats: Beats) {
        self.told(S::beats(beats));
    }

    fn picks(&mut self, way: usize, house: &mut dyn House) {
        if self.is() == Is::Asks {
            Show::picks(self, way, house);
        }
    }

    fn said(&mut self) -> Option<u8> {
        self.kit.told.take()
    }

    fn hurries(&mut self) {
        self.kit.hurries();
    }

    fn alone(&mut self, on: bool) {
        self.kit.alone = on;
    }

    fn forgets(&mut self) {
        self.kit.art.forgets();
        self.kit.actor.forgets();
        self.scene.forgets();
    }

    fn pots(&mut self, since: [u64; 3]) {
        self.kit.pots = since;
    }

    fn away(&mut self, who: &[&'static str]) {
        if self.kit.away != who {
            self.kit.away = who.to_vec();
            self.scene.without(who);
        }
    }

    fn calls(&mut self) -> Option<u8> {
        self.kit.calls.take()
    }

    fn pulled(&mut self) -> bool {
        std::mem::take(&mut self.kit.pulled)
    }

    fn button(&self) -> Option<(&'static str, usize)> {
        // (Somebody who's pressing to hurry the reels along doesn't answer with it: there's time to see what's asked first.)
        self.scene.button(&self.kit).filter(|_| self.kit.picked.is_none() && self.kit.asked_long() > 0.5)
    }

    fn sets(&mut self, bet: u64, kept: u64, play: u8, quick: bool) {
        (self.kit.bet, self.kit.quick, self.kit.next) = (bet, quick, kept);
        if self.is() == Is::Still {
            (self.kit.kept, self.kit.play) = (kept, play);
        }
    }

    fn paid(&self) -> u64 {
        self.kit.paid + self.kit.won
    }

    fn seated(&self) -> bool {
        self.scene.seated()
    }

    fn show(&mut self, ui: &mut Ui, area: Rect, now: f64, house: &mut dyn House) -> bool {
        let ctx = ui.ctx().clone();
        let p = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        p.rect_filled(area, 0.0, S::LOOK.night);
        let lay = self.scene.lays(area);
        // (All asked for at once, whichever come first.)
        let dots = ctx.pixels_per_point();
        let by = self.scene.sizes(area);
        let own = self.scene.pics(&mut self.kit, &ctx, &by);
        let a = &mut self.kit.art;
        let words = ((by.reels.width() * dots) as u32).clamp(500, 1508);
        let mut all = vec![a.pic(&ctx, "fx", How::AsItIs, 0), a.pic(&ctx, "numbers", How::AsItIs, 0), a.pic(&ctx, "titles", How::AsItIs, words), a.pic(&ctx, "signs", How::AsItIs, words)];
        if let Some(s) = &S::LOOK.plate {
            // (As sharp as the biggest of them is there.)
            let high = (128.0 * by.k * SUM).max(by.meter.height()) * dots;
            all.push(a.pic(&ctx, "plate", How::AsItIs, ((s.size.x * high / s.size.y) as u32).clamp(256, s.size.x as u32)));
        }
        // (The scene may have asked for them already, for what it writes itself.)
        if let Some((name, l)) = &self.kit.letters {
            let high = (by.meter.height() * 0.40).max(area.height() * 0.040);
            all.push(self.kit.art.any(&ctx, name, How::AsItIs, l.dots(high * dots)));
        }
        let a = &mut self.kit.art;
        // (As many dots as the bigger of them take, eight across.)
        a.pic(&ctx, "coins", How::AsItIs, ((area.height() * 0.10 * dots) as u32 * 8).clamp(256, 1280));
        if !own || all.iter().any(Option::is_none) {
            self.kit.unseen(now);
            return false;
        }
        self.kit.open = self.kit.choice.is_some() && self.scene.choices(&self.kit, &lay).is_some();
        self.steps(now, &lay, house);
        self.kit.actor.films(&ctx, now, house);
        let hall = self.kit.fx.quakes(now);
        let lay = lay.shaken(self.kit.fx.off(now), hall);
        crate::put::note("shakes", Rect::from_min_size(Pos2::ZERO, self.kit.fx.off(now).abs()), "");
        self.scene.draws(&mut self.kit, &p, &lay, hall, now, house);
        let fx = all[0].as_ref().unwrap().id();
        self.kit.fx.draw(&p, fx, Layer::Over, now);
        let scene = &self.scene;
        self.kit.sum(&p, &lay, |k, p, r| scene.plaque(k, p, r));
        self.kit.words(&p, &lay, house);
        self.kit.fx.draw_flash(&p, area, now);
        self.presses(ui, &lay, now, house);
        self.cards(ui, &p, area, &lay, now, house);
        let scene = &self.scene;
        self.kit.party_shows(ui, &p, area, now, house, &mut |k, p, r, t, a| scene.home(k, p, r, t, a));
        true
    }

    fn music(&self) -> &'static str {
        self.scene.music()
    }

    fn accent(&self) -> Color32 {
        S::LOOK.lights[1]
    }

    fn symbol(&mut self, ctx: &Context, cell: usize, dots: u32) -> Option<(egui::TextureId, Rect)> {
        // (As the reels have it, if they do.)
        let t = self.kit.art.any(ctx, "symbols", How::AsItIs, (dots * 4).clamp(256, 2048))?;
        Some((t.id(), sixteenth(cell)))
    }

    fn badge(&mut self, ctx: &Context, way: u8, dots: u32) -> Option<(egui::TextureId, Rect)> {
        let cell = self.scene.badge(way);
        self.symbol(ctx, cell, dots)
    }

    fn quip(&self, now: f64) -> &'static str {
        let (all, of) = (self.scene.quips(), self.scene.tells_of());
        let at = (now / 9.0) as usize;
        let told = |q: &str| of.iter().any(|(words, who)| *words == q && self.kit.away.contains(who));
        (0..all.len()).map(|i| all[(at + i) % all.len()]).find(|q| !told(q)).unwrap_or(all[at % all.len()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_poker::casino::show::{frost, lives, moon, ronin};

    /// Lines share their places, and what each has won is written over it: up to four of them on the same page, and never one on top of another.
    #[test]
    fn sums_dont_lie_on_each_other() {
        // (As on the page: how big a place is, how tall the digits, and how wide the longest of them is for its height.)
        let machines: [(&[[u8; 5]], Vec2, f32, usize); 4] =
            [(&moon::LINES, vec2(163.0, 165.0), 0.46, 4), (&ronin::LINES, vec2(150.0, 150.0), 0.46, 4), (&frost::LINES, vec2(150.0, 150.0), 0.42, 3), (&lives::LINES, vec2(150.0, 150.0), 0.42, 3)];
        for (lines, cell, big, most) in machines {
            for wide in [1.1, 2.0, 2.7] {
                let page = Rect::from_min_size(Pos2::ZERO, vec2(5.0, 3.0) * cell);
                let half = vec2(wide, 1.0) * big * cell.min_elem() * 0.5;
                let (mut all, mut bad, mut run) = (0, 0, 0);
                for seed in 0..4_000u64 {
                    let pick = |n: u64, of: usize| ((hash(seed, n) * of as f32) as usize).min(of - 1);
                    let many = 2 + pick(9, most - 1);
                    let mut there: Vec<(Pos2, Vec2)> = Vec::new();
                    let mut used: Vec<usize> = Vec::new();
                    while used.len() < many {
                        let line = (pick(used.len() as u64, lines.len())..).map(|l| l % lines.len()).find(|l| !used.contains(l)).unwrap();
                        used.push(line);
                        let reels = 3 + pick(20 + used.len() as u64, 3);
                        let over: Vec<Pos2> = (0..reels).map(|x| pos2(x as f32 + 0.5, lines[line][x] as f32 + 0.5)).map(|p| (p.to_vec2() * cell).to_pos2()).collect();
                        let at = clear_of(&there, &over, over[(reels - 1) / 2], half, cell.y, over_the(page, half, cell.min_elem()));
                        there.push((at, half));
                    }
                    all += 1;
                    let lies = |a: &(Pos2, Vec2), b: &(Pos2, Vec2)| Rect::from_center_size(a.0, a.1 * 2.0).shrink(1.0).intersects(Rect::from_center_size(b.0, b.1 * 2.0).shrink(1.0));
                    bad += (0..many).any(|i| (0..i).any(|j| lies(&there[i], &there[j]))) as u32;
                    // (Two on a line with hardly a gap are read as one number.)
                    let runs = |a: &(Pos2, Vec2), b: &(Pos2, Vec2)| (a.0.y - b.0.y).abs() < half.y && (a.0.x - b.0.x).abs() < half.x * 2.0 + cell.y * 0.25;
                    run += (0..many).any(|i| (0..i).any(|j| runs(&there[i], &there[j]))) as u32;
                }
                assert!(bad * 200 <= all, "{bad} of {all} pages with {wide} wide sums have two that lie on each other");
                assert!(run * 100 <= all, "{run} of {all} pages with {wide} wide sums have two that are read as one");
            }
        }
        // (Dec 28) Where the ways are written under each sum, those keep clear too: "1,728" stood on "96 WAYS". Up to four kinds at once (what wins begins on the first reel).
        let (cell, hang, mut all, mut bad) = (vec2(163.0, 150.0), 0.42, 0, 0);
        for seed in 0..12_000u64 {
            let pick = |n: u64, of: usize| ((hash(seed, n) * of as f32) as usize).min(of - 1);
            let many = 2 + pick(9, 3);
            let grid: Vec<usize> = (0..24).map(|i| if i < 4 { i % many } else if hash(seed, 60 + i as u64) < 0.25 { 9 } else { pick(100 + i as u64, 6) }).collect();
            let mut there: Vec<(Pos2, Vec2)> = Vec::new();
            for kind in 0..many {
                let has = |x: usize| (0..4).filter(|y| [kind, 9].contains(&grid[x * 4 + *y])).collect::<Vec<usize>>();
                let reels = (0..6).take_while(|x| !has(*x).is_empty()).count();
                if reels < 3 {
                    continue;
                }
                let over: Vec<Pos2> = (0..reels).flat_map(|x| has(x).into_iter().map(move |y| pos2((x as f32 + 0.5) * cell.x, (y as f32 + 0.5) * cell.y))).collect();
                let mid = (over.iter().fold(Vec2::ZERO, |a, b| a + b.to_vec2()) / over.len() as f32).to_pos2();
                let mid = over.iter().copied().min_by(|a, b| (*a - mid).length().total_cmp(&(*b - mid).length())).unwrap();
                let big = 0.54 + 0.24 * hash(seed, 30 + kind as u64);
                let half = vec2(1.1 + 1.4 * hash(seed, 40 + kind as u64), 1.0) * big * cell.min_elem() * 0.5;
                let (down, whole) = (vec2(0.0, half.y * hang), half * vec2(1.0, 1.0 + hang));
                let over: Vec<Pos2> = over.into_iter().map(|c| c + down).collect();
                let page = Rect::from_min_size(Pos2::ZERO, vec2(6.0, 4.0) * cell);
                let at = clear_of(&there, &over, mid + down, whole, cell.y, over_the(page, whole, cell.min_elem()));
                // (Dec 28) None of it on the band over the reels, nor under them: not as it rises either.
                let (from, to) = (Rect::from_center_size(at, whole * 2.0), Rect::from_center_size(at - vec2(0.0, cell.min_elem() * rises(0.75)), whole * 2.0));
                assert!(page.expand(0.1).contains_rect(from) && page.expand(cell.min_elem() * 0.02).contains_rect(to), "{seed}: {from:?}, risen {to:?}");
                there.push((at, whole));
            }
            if there.len() < 2 {
                continue;
            }
            all += 1;
            let lies = |a: &(Pos2, Vec2), b: &(Pos2, Vec2)| Rect::from_center_size(a.0, a.1 * 2.0).shrink(2.0).intersects(Rect::from_center_size(b.0, b.1 * 2.0).shrink(2.0));
            bad += (0..there.len()).any(|i| (0..i).any(|j| lies(&there[i], &there[j]))) as u32;
        }
        println!("{bad} of {all} pages of ways have two that lie on each other");
        assert!(bad * 150 <= all, "{bad} of {all} pages of ways have two that lie on each other");
        assert_eq!(hung(pos2(10.0, 20.0), vec2(4.0, 2.0), vec2(0.0, 0.5)), (pos2(10.0, 21.0), vec2(4.0, 3.0)));
        assert_eq!(hung(pos2(10.0, 20.0), vec2(4.0, 2.0), vec2(3.0, 0.5)), (pos2(10.0, 21.0), vec2(6.0, 3.0)), "a sign that's wider than its sum");
        // One by itself stands where it's wanted.
        let over = [pos2(75.0, 75.0), pos2(225.0, 75.0), pos2(375.0, 225.0)];
        assert_eq!(clear_of(&[], &over, over[1], vec2(60.0, 30.0), 150.0, Rect::EVERYTHING), over[1]);
    }
}
