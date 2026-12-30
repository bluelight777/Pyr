//! Sparks, smoke, splinters and lightning. All of it is drawn out of one picture (assets/fx.webp), and none of it means anything: what a round won doesn't hang on it.

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, TextureId, Vec2, pos2, vec2};

use crate::brush::{Dice, bubble, ink, light, over, quad};

/// The little pictures, by their places in it.
pub mod bit {
    pub const SOFT: u8 = 0;
    pub const SPARK: u8 = 1;
    pub const GLINT: u8 = 2;
    pub const RING: u8 = 3;
    pub const SMOKE: u8 = 4;
    pub const STREAK: u8 = 7;
    pub const BAND: u8 = 8;
    pub const CORE: u8 = 9;
    pub const RAYS: u8 = 10;
    pub const SPLINTER: u8 = 11;
    pub const DOT: u8 = 12;
    pub const WISP: u8 = 13;
    pub const RAIN: u8 = 14;
    /// (A thing let loose with it is a bubble.)
    pub const HOOP: u8 = 15;
}

/// Where one of them is in the picture.
pub fn uv(cell: u8) -> Rect {
    let (x, y) = ((cell % 4) as f32 / 4.0, (cell / 4) as f32 / 4.0);
    Rect::from_min_size(pos2(x, y), Vec2::splat(0.25)).shrink(0.5 / 1024.0)
}

/// What a bubble's made of, for `brush::bubble`: a place that's all white, and a round glow.
pub fn glassy() -> (Pos2, Rect) {
    (uv(bit::CORE).center(), uv(bit::SOFT))
}

/// What's over what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Behind the symbols, over their ground.
    Under,
    /// Over the symbols.
    Board,
    /// Over all there is.
    Over,
}

#[derive(Clone, Copy, Debug)]
pub struct Bit {
    pub at: Pos2,
    pub vel: Vec2,
    /// Points a second a second, down.
    pub fall: f32,
    /// How much of its speed is gone after a second.
    pub drag: f32,
    /// How big it begins, and ends.
    pub size: (f32, f32),
    pub turn: f32,
    pub spin: f32,
    pub born: f64,
    pub life: f32,
    pub cell: u8,
    pub c: Color32,
    pub a: f32,
    /// Light (added), or a thing (over).
    pub light: bool,
    /// Drawn out along the way it goes, so many times.
    pub long: f32,
    pub layer: Layer,
}

impl Default for Bit {
    fn default() -> Self {
        Bit { at: Pos2::ZERO, vel: Vec2::ZERO, fall: 0.0, drag: 0.0, size: (10.0, 0.0), turn: 0.0, spin: 0.0, born: 0.0, life: 0.5, cell: bit::SPARK, c: Color32::WHITE, a: 1.0, light: true, long: 1.0, layer: Layer::Over }
    }
}

/// Lightning from one place to another.
#[derive(Clone, Copy, Debug)]
struct Bolt {
    from: Pos2,
    to: Pos2,
    born: f64,
    life: f32,
    seed: u64,
    wide: f32,
    c: Color32,
}

#[derive(Default)]
pub struct Fx {
    bits: Vec<Bit>,
    bolts: Vec<Bolt>,
    dice: Option<Dice>,
    shakes: Vec<(f64, f32, f32)>,
    /// How bright all of it is, for a moment: since when, how much, how long.
    flashes: Vec<(f64, f32, f32, Color32)>,
    last: f64,
}

/// No more than this many bits at once.
const MOST: usize = 1400;

impl Fx {
    pub fn dice(&mut self) -> &mut Dice {
        self.dice.get_or_insert(Dice(0x5eed))
    }

    pub fn add(&mut self, b: Bit) {
        if self.bits.len() < MOST {
            self.bits.push(b);
        }
    }

    /// Goes on to `now`.
    pub fn step(&mut self, now: f64) {
        let dt = (now - self.last).clamp(0.0, 0.05) as f32;
        self.last = now;
        self.bits.retain(|b| now - b.born < b.life as f64);
        self.bolts.retain(|b| now - b.born < b.life as f64);
        self.shakes.retain(|s| now - s.0 < s.2 as f64);
        self.flashes.retain(|f| now - f.0 < f.2 as f64);
        for b in &mut self.bits {
            if now < b.born {
                continue;
            }
            b.vel.y += b.fall * dt;
            b.vel *= (1.0 - b.drag * dt).max(0.0);
            b.at += b.vel * dt;
            b.turn += b.spin * dt;
        }
    }

    pub fn quiet(&self) -> bool {
        self.bits.is_empty() && self.bolts.is_empty() && self.shakes.is_empty() && self.flashes.is_empty()
    }

    /// It all jumps: so far at first, for so long.
    pub fn shake(&mut self, now: f64, far: f32, long: f32) {
        self.shakes.push((now, far, long));
    }

    pub fn flash(&mut self, now: f64, c: Color32, a: f32, long: f32) {
        self.flashes.push((now, a, long, c));
    }

    /// How far off its place the board is, and all that's on it.
    pub fn off(&self, now: f64) -> Vec2 {
        self.shakes.iter().map(|&(t0, far, long)| jolt((now - t0) as f32, long) * far).fold(Vec2::ZERO, |v, d| v + d)
    }

    /// How far off its place the hall is, and whoever stands in it: they only move with what's big. (A small win's
    /// knock is the board's own: he'd look as if his film skipped, each time.)
    pub fn quakes(&self, now: f64) -> Vec2 {
        self.shakes.iter().map(|&(t0, far, long)| jolt((now - t0) as f32, long) * far * ((far - 6.0) / 6.0).clamp(0.0, 1.0) * 0.4).fold(Vec2::ZERO, |v, d| v + d)
    }

    pub fn bolt(&mut self, now: f64, from: Pos2, to: Pos2, wide: f32, c: Color32, life: f32) {
        let seed = self.dice().next();
        self.bolts.push(Bolt { from, to, born: now, life, seed, wide, c });
    }

    /// Sparks flying from a place.
    #[allow(clippy::too_many_arguments)]
    pub fn sparks(&mut self, now: f64, at: Pos2, n: usize, speed: f32, size: f32, c: Color32, life: f32, layer: Layer) {
        for _ in 0..n {
            let (turn, k, s, l) = {
                let d = self.dice();
                (d.range(0.0, std::f32::consts::TAU), d.range(0.25, 1.0), d.range(0.5, 1.2), d.range(0.5, 1.0))
            };
            self.add(Bit { at, vel: Vec2::angled(turn) * speed * k, fall: speed * 1.6, drag: 1.8, size: (size * s, size * 0.2), born: now, life: life * l, cell: bit::SPARK, c, light: true, long: 2.2, layer, ..Default::default() });
        }
    }

    /// Something breaks: splinters of its colours, dust, a ring of light.
    pub fn smash(&mut self, now: f64, at: Pos2, size: f32, c: [Color32; 2], many: usize) {
        self.add(Bit { at, size: (size * 1.0, size * 3.6), born: now, life: 0.34, cell: bit::RING, c: c[1], a: 0.75, layer: Layer::Board, ..Default::default() });
        // (The paler its light, the less there is of it: five of them side by side were one white hole.)
        let pale = c[1].r().min(c[1].g()).min(c[1].b()) as f32 / 255.0;
        self.add(Bit { at, size: (size * 4.4, size * 2.0), born: now, life: 0.24, cell: bit::SOFT, c: c[1], a: 0.85 - 0.45 * pale, layer: Layer::Board, ..Default::default() });
        let turn = self.dice().range(0.0, 3.0);
        self.add(Bit { at, size: (size * 2.6, size * 4.0), turn, born: now, life: 0.20, cell: bit::RAYS, c: c[1], a: 0.6, layer: Layer::Board, ..Default::default() });
        for k in 0..2 {
            let (t, far) = (self.dice().range(0.0, 6.0), Vec2::angled(turn * 2.0 + k as f32 * 2.6) * size * 0.35);
            self.add(Bit { at: at + far, vel: far * 1.6, size: (size * 1.1, size * 2.4), turn: t, spin: 0.8, drag: 2.0, born: now, life: 0.42, cell: bit::SMOKE + k, c: c[1], a: 0.30, layer: Layer::Board, ..Default::default() });
        }
        for i in 0..many {
            let (turn, k, s, l, spin, t2) = {
                let d = self.dice();
                (d.range(0.0, std::f32::consts::TAU), d.range(0.35, 1.0), d.range(0.16, 0.46), d.range(0.45, 0.85), d.range(-14.0, 14.0), d.range(0.0, 6.0))
            };
            let go = Vec2::angled(turn) * size * 5.6 * k;
            self.add(Bit { at: at + Vec2::angled(turn) * size * 0.16, vel: go - vec2(0.0, size * 1.6), fall: size * 17.0, drag: 0.8, size: (size * s, size * s * 0.35), turn: t2, spin, born: now, life: l, cell: bit::SPLINTER, c: c[i % 2], light: false, layer: Layer::Board, ..Default::default() });
        }
        self.sparks(now, at, many / 2, size * 5.0, size * 0.15, c[1], 0.5, Layer::Board);
    }

    /// Where a bolt lands.
    pub fn strike(&mut self, now: f64, at: Pos2, size: f32, c: Color32) {
        self.add(Bit { at, size: (size * 3.2, size * 2.0), born: now, life: 0.24, cell: bit::SOFT, c, a: 1.0, ..Default::default() });
        self.add(Bit { at, size: (size * 0.6, size * 2.5), born: now, life: 0.38, cell: bit::RING, c, a: 0.9, ..Default::default() });
        let turn = self.dice().range(0.0, 3.0);
        self.add(Bit { at, size: (size * 2.6, size * 3.2), turn, born: now, life: 0.20, cell: bit::RAYS, c, a: 0.9, ..Default::default() });
        self.sparks(now, at, 22, size * 8.0, size * 0.17, c, 0.65, Layer::Over);
        for _ in 0..5 {
            let (turn, k, t2, cell) = {
                let d = self.dice();
                (d.range(0.0, std::f32::consts::TAU), d.range(0.2, 1.0), d.range(0.0, 6.0), bit::SMOKE + d.below(3) as u8)
            };
            self.add(Bit { at: at + Vec2::angled(turn) * size * 0.2, vel: Vec2::angled(turn) * size * 0.9 * k - vec2(0.0, size * 0.5), drag: 1.4, size: (size * 0.5, size * 1.2), turn: t2, spin: 0.6, born: now, life: 0.8, cell, c: Color32::from_rgb(150, 165, 205), a: 0.34, light: false, layer: Layer::Board, ..Default::default() });
        }
    }

    pub fn draw(&self, p: &Painter, tex: TextureId, layer: Layer, now: f64) {
        let mut m = Mesh::with_texture(tex);
        for b in self.bits.iter().filter(|b| b.layer == layer) {
            let t = (now - b.born) as f32;
            if t < 0.0 {
                continue;
            }
            let u = t / b.life;
            let size = b.size.0 + (b.size.1 - b.size.0) * if b.cell == bit::RING { 1.0 - (1.0 - u).powi(3) } else { u };
            // (There at once, gone little by little.)
            let a = b.a * over(u, 0.0, 0.06) * (1.0 - u * u);
            let c = if b.light { light(b.c, a) } else { ink(b.c, a) };
            let (turn, size) = if b.long > 1.0 && b.vel.length() > 1.0 { (b.vel.angle(), vec2(size * b.long, size)) } else { (b.turn, Vec2::splat(size)) };
            if b.cell == bit::HOOP {
                bubble(&mut m, glassy(), b.at, size, b.c, a);
                continue;
            }
            quad(&mut m, uv(b.cell), b.at, size, turn, c);
        }
        if !m.is_empty() {
            p.add(Shape::mesh(m));
        }
        if layer == Layer::Over {
            for b in &self.bolts {
                let t = (now - b.born) as f32;
                if t >= 0.0 {
                    let gone = over(t, b.life * 0.4, b.life);
                    // (Once it's thrown it's off to where it strikes: whoever threw it has their hand somewhere else by then.)
                    let from = b.from + (b.to - b.from) * (0.88 * over(t, 0.07, b.life * 0.85));
                    lightning(p, tex, from, b.to, b.seed.wrapping_add((t / 0.045) as u64 * 7_919), b.wide * (1.0 - 0.5 * gone), b.c, (1.0 - gone) * if (t / 0.03) as u32 % 5 == 3 { 0.6 } else { 1.0 }, over(t, 0.0, 0.06), 3);
                }
            }
        }
    }

    /// The light of its flashes over `r`.
    pub fn draw_flash(&self, p: &Painter, r: Rect, now: f64) {
        for (t0, a, long, c) in &self.flashes {
            let t = (now - t0) as f32;
            if t >= 0.0 {
                // (It swells for a picture before it's all there: at once, it'd be a flicker.)
                p.rect_filled(r, 0.0, light(*c, a * (0.35 + t * 40.0).min(1.0) * (1.0 - t / long).powi(2)));
            }
        }
    }
}

/// How a knock goes, `t` after it, over `long`: from nothing, there and back a few times, and still again. Slow enough
/// that sixty pictures a second show it as something moving, and never as a jump from one to the next.
fn jolt(t: f32, long: f32) -> Vec2 {
    if t <= 0.0 || t >= long {
        return Vec2::ZERO;
    }
    let k = (t * 30.0).min(1.0) * (1.0 - t / long).powi(2);
    vec2((t * 43.0).sin() * 0.80 + (t * 67.0).sin() * 0.35, (t * 53.0).sin() * 0.95 - (t * 79.0).sin() * 0.35) * k
}

/// The way lightning takes.
fn way(from: Pos2, to: Pos2, d: &mut Dice, rough: f32) -> Vec<Pos2> {
    let long = (to - from).length().max(1.0);
    let steps = ((long / 16.0).log2().ceil().clamp(1.0, 7.0)) as u32;
    let mut pts = vec![from, to];
    let mut off = long * rough;
    for _ in 0..steps {
        let mut next = Vec::with_capacity(pts.len() * 2);
        for w in pts.windows(2) {
            let side = (w[1] - w[0]).normalized().rot90();
            next.push(w[0]);
            next.push(w[0] + (w[1] - w[0]) * d.range(0.42, 0.58) + side * d.range(-off, off));
        }
        next.push(to);
        pts = next;
        off *= 0.52;
    }
    pts
}

fn ribbon(m: &mut Mesh, pts: &[Pos2], wide: f32, cell: u8, c: Color32) {
    let uv = uv(cell);
    let n = pts.len();
    for (i, pt) in pts.iter().enumerate() {
        let a = pts[i.saturating_sub(1)];
        let b = pts[(i + 1).min(n - 1)];
        let side = (b - a).normalized().rot90() * wide / 2.0;
        // (Thin at its ends.)
        let k = (0.35 + 3.0 * (i.min(n - 1 - i)) as f32 / n as f32).min(1.0);
        let at = m.vertices.len() as u32;
        let u = uv.center().x;
        m.vertices.push(egui::epaint::Vertex { pos: *pt + side * k, uv: pos2(u, uv.top()), color: c });
        m.vertices.push(egui::epaint::Vertex { pos: *pt - side * k, uv: pos2(u, uv.bottom()), color: c });
        if i + 1 < n {
            m.indices.extend_from_slice(&[at, at + 1, at + 2, at + 1, at + 3, at + 2]);
        }
    }
}

/// Lightning as it is for one moment: `seed` says which way it takes, `far` how much of the way it's come.
#[allow(clippy::too_many_arguments)]
pub fn lightning(p: &Painter, tex: TextureId, from: Pos2, to: Pos2, seed: u64, wide: f32, c: Color32, a: f32, far: f32, branches: usize) {
    if a <= 0.0 {
        return;
    }
    let mut d = Dice(seed);
    let mut pts = way(from, to, &mut d, 0.10);
    let keep = ((pts.len() as f32 * far).ceil() as usize).clamp(2, pts.len());
    pts.truncate(keep);
    let mut m = Mesh::with_texture(tex);
    let white = crate::brush::mix(c, Color32::WHITE, 0.8);
    let mut twigs = Vec::new();
    for _ in 0..branches {
        let i = 1 + d.below(pts.len().saturating_sub(2).max(1));
        let dir = (to - from).angle() + d.range(0.35, 0.95) * if d.f() < 0.5 { -1.0 } else { 1.0 };
        let end = pts[i.min(pts.len() - 1)] + Vec2::angled(dir) * (to - from).length() * d.range(0.10, 0.30);
        twigs.push(way(pts[i.min(pts.len() - 1)], end, &mut d, 0.14));
    }
    ribbon(&mut m, &pts, wide * 9.0, bit::BAND, light(c, 0.30 * a));
    ribbon(&mut m, &pts, wide * 3.6, bit::BAND, light(c, 0.75 * a));
    for t in &twigs {
        ribbon(&mut m, t, wide * 3.6, bit::BAND, light(c, 0.35 * a));
        ribbon(&mut m, t, wide * 1.3, bit::BAND, light(white, 0.7 * a));
    }
    ribbon(&mut m, &pts, wide * 1.7, bit::BAND, light(white, a));
    p.add(Shape::mesh(m));
}

/// A little lightning round a thing: from place to place on a circle of `r` about `at`.
#[allow(clippy::too_many_arguments)]
pub fn crackle(p: &Painter, tex: TextureId, at: Pos2, r: f32, now: f64, seed: u64, n: usize, wide: f32, c: Color32, a: f32) {
    for i in 0..n {
        // (Each comes and goes by itself.)
        let step = (now * (6.0 + i as f64 * 1.7) + seed as f64 * 0.37) as u64;
        let mut d = Dice(seed.wrapping_mul(31).wrapping_add(step).wrapping_mul(977).wrapping_add(i as u64));
        if d.f() < 0.45 {
            continue;
        }
        let t = d.range(0.0, std::f32::consts::TAU);
        let b = t + d.range(0.5, 1.5);
        lightning(p, tex, at + Vec2::angled(t) * r * d.range(0.8, 1.05), at + Vec2::angled(b) * r * d.range(0.8, 1.1), d.next(), wide, c, a * d.range(0.5, 1.0), 1.0, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn knocked(far: f32, long: f32) -> Fx {
        let mut fx = Fx::default();
        fx.shake(5.0, far, long);
        fx
    }

    /// The biggest step from one picture to the next, at sixty a second, wherever the pictures fall.
    fn step(at: impl Fn(f64) -> Vec2) -> f32 {
        (0..800).map(|i| 4.98 + i as f64 / 600.0).map(|t| (at(t + 1.0 / 60.0) - at(t)).length()).fold(0.0, f32::max)
    }

    /// A knock starts from nothing, and it's seen to go there and back: it doesn't jump from one picture to the next.
    #[test]
    fn a_knock_moves_and_never_jumps() {
        for (far, long, most) in [(2.5, 0.20, 0.65), (4.0, 0.22, 0.65), (7.0, 0.40, 0.85), (20.0, 0.95, 1.05)] {
            let fx = knocked(far, long);
            assert_eq!((fx.off(5.0), fx.off(5.0 + long as f64)), (Vec2::ZERO, Vec2::ZERO));
            let (goes, step) = ((0..600).map(|i| fx.off(5.0 + i as f64 / 600.0).length()).fold(0.0, f32::max), step(|t| fx.off(t)));
            assert!(goes > far * 0.8 && step < far * most, "{far} for {long}: it goes {goes}, and {step} at once");
        }
    }

    /// Whoever stands there, and the hall, aren't moved by a win, and are by what's big: less than the board is.
    #[test]
    fn a_win_leaves_him_standing() {
        for far in [1.5, 2.5, 4.0, 6.0] {
            let fx = knocked(far, 0.22);
            assert!((0..60).all(|i| fx.quakes(5.0 + i as f64 / 240.0) == Vec2::ZERO), "{far} moves him");
        }
        let fx = knocked(20.0, 0.95);
        let most = |f: &dyn Fn(f64) -> Vec2| (0..600).map(|i| f(5.0 + i as f64 / 600.0).length()).fold(0.0, f32::max);
        let (board, hall) = (most(&|t| fx.off(t)), most(&|t| fx.quakes(t)));
        assert!(hall > 4.0 && hall < board * 0.5, "the board goes {board}, the hall {hall}");
    }
}
