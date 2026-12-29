//! A casino's dice as they're seen from the rail: ruby cubes with white pips that tumble across the cloth, come back off the far wall, hop and lie still, with
//! the number that was rolled up. Drawn from their numbers each frame, whichever way they're turned. (They were flat squares that slid along and changed their
//! number as they went.)

use eframe::egui::{Color32, Mesh, Painter, Pos2, Shape, Stroke, Vec2, pos2, vec2};

/// How far from straight over it the table's seen: what lies flat is a little less high than it's wide, and a die shows its near side too.
const TILT: f32 = 0.54;
/// A die's edges are rounded by this much of its side.
const ROUND: f32 = 0.085;
/// Of a throw with a wall, how much of it is on the way there.
const THERE: f32 = 0.42;

pub const RUBY: Color32 = Color32::from_rgb(0xd2, 0x18, 0x2c);

/// Along the table to the right, down the page along it, and up from it.
type V3 = [f32; 3];

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Rolled by `by` along the table the way `way` goes: what's on top goes that way first.
fn rolled(v: V3, way: Vec2, by: f32) -> V3 {
    let (s, c) = by.sin_cos();
    let along = v[0] * way.x + v[1] * way.y;
    let side = -v[0] * way.y + v[1] * way.x;
    let (a, up) = (along * c + v[2] * s, v[2] * c - along * s);
    [a * way.x - side * way.y, a * way.y + side * way.x, up]
}

/// Turned by `by` where it lies.
fn spun(v: V3, by: f32) -> V3 {
    let (s, c) = by.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]]
}

/// How a die's turned: where its 3's side, its 2's and its 1's are (the 4, the 5 and the 6 are over from them).
#[derive(Clone, Copy, Debug)]
struct Turn([V3; 3]);

impl Turn {
    /// Lying with `n` up.
    fn lying(n: u8) -> Turn {
        let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        let not = |v: V3| [-v[0], -v[1], -v[2]];
        Turn(match n {
            1 => [x, y, z],
            2 => [x, z, not(y)],
            3 => [z, y, not(x)],
            4 => [not(z), y, x],
            5 => [x, not(z), y],
            _ => [x, not(y), not(z)],
        })
    }

    fn each(self, f: impl Fn(V3) -> V3) -> Turn {
        Turn(self.0.map(f))
    }

    /// The side `n` is on: which way it faces.
    fn side(&self, n: u8) -> V3 {
        let v = self.0[match n {
            3 | 4 => 0,
            2 | 5 => 1,
            _ => 2,
        }];
        if n > 3 { [-v[0], -v[1], -v[2]] } else { v }
    }

    /// What's up.
    #[cfg(test)]
    fn up(&self) -> u8 {
        (1..=6).max_by(|a, b| self.side(*a)[2].total_cmp(&self.side(*b)[2])).unwrap_or(1)
    }

    /// How far under its middle its lowest corner is, in its sides.
    fn under(&self) -> f32 {
        self.0.iter().map(|v| v[2].abs()).sum::<f32>() / 2.0
    }
}

/// A die somewhere: over which place on the cloth, how high over it, and how it's turned.
#[derive(Clone, Copy, Debug)]
pub struct Die {
    pub at: Pos2,
    /// In its sides, from the cloth to its lowest corner.
    pub up: f32,
    turn: Turn,
}

/// A hop that far through, `high` at its top.
fn hop(x: f32, high: f32) -> f32 {
    4.0 * x * (1.0 - x) * high
}

/// Lying at `at`, `n` up, turned by `by`.
pub fn lying(at: Pos2, n: u8, by: f32) -> Die {
    Die { at, up: 0.0, turn: Turn::lying(n).each(|v| spun(v, by)) }
}

/// A die that's thrown, `u` of the way (0 to 1): from `from`, off the wall at `wall` if there's one, to lie at `to` with `n` up, turned by `by`.
pub fn thrown(from: Pos2, wall: Option<Pos2>, to: Pos2, n: u8, by: f32, u: f32) -> Die {
    let rest = lying(to, n, by).turn;
    let way = |a: Pos2, b: Pos2| if a == b { vec2(1.0, 0.0) } else { (b - a).normalized() };
    // Coming down from the wall (or all of it, thrown straight there): `t` of that way.
    let last = |t: f32, from: Pos2, turns: f32| {
        // (It goes over side after side till it's on its last one, and slides a little on that.)
        let left = (1.0 - t / 0.80).max(0.0).powf(1.25) * turns * std::f32::consts::TAU;
        let along = 1.0 - (1.0 - (t / 0.92).min(1.0)).powi(2);
        let up = match t {
            t if t < 0.20 => 0.75 * (1.0 - (t / 0.20).powi(2)),
            t if t < 0.52 => hop((t - 0.20) / 0.32, 0.85),
            t if t < 0.74 => hop((t - 0.52) / 0.22, 0.30),
            _ => 0.0,
        };
        let round = 0.9 * (1.0 - (t / 0.92).min(1.0)).powi(2) * by.signum();
        Die { at: from + (to - from) * along, up, turn: rest.each(|v| rolled(spun(v, round), way(from, to), -left)) }
    };
    match wall {
        None => last(u.clamp(0.0, 1.0), from, 2.75),
        Some(wall) if u < THERE => {
            let t = (u / THERE).max(0.0);
            let met = last(0.0, wall, 1.5).turn;
            Die { at: from + (wall - from) * t, up: 0.5 + 0.25 * t + hop(t, 1.5), turn: met.each(|v| rolled(v, way(from, wall), -(1.0 - t) * 1.6 * std::f32::consts::TAU)) }
        }
        Some(wall) => last(((u - THERE) / (1.0 - THERE)).min(1.0), wall, 1.5),
    }
}

/// Where on a side its pips are, from its middle, in its sides.
fn pips(n: u8) -> &'static [(f32, f32)] {
    const D: f32 = 0.25;
    match n {
        1 => &[(0.0, 0.0)],
        2 => &[(-D, -D), (D, D)],
        3 => &[(-D, -D), (0.0, 0.0), (D, D)],
        4 => &[(-D, -D), (D, -D), (-D, D), (D, D)],
        5 => &[(-D, -D), (D, -D), (0.0, 0.0), (-D, D), (D, D)],
        _ => &[(-D, -D), (D, -D), (-D, 0.0), (D, 0.0), (-D, D), (D, D)],
    }
}

fn lit(c: Color32, by: f32) -> Color32 {
    let f = |v: u8| (v as f32 * by).min(255.0) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

/// Draws it, `size` a side, its shadow under it.
pub fn draw(p: &Painter, d: &Die, size: f32, color: Color32) {
    let (sin, cos) = TILT.sin_cos();
    let middle = d.at - vec2(0.0, (d.up + d.turn.under()) * sin * size);
    let on = |v: V3| middle + vec2(v[0], v[1] * cos - v[2] * sin) * size;
    let toward: V3 = [0.0, sin, cos];
    // (The room's lamp, over the table's far left; it's softer the higher the die is.)
    super::chips::shade(p, d.at + vec2(0.10 + 0.32 * d.up, 0.10 + 0.20 * d.up) * size, (0.78 + 0.10 * d.up) * size, (0.62 + 0.08 * d.up) * size, (150.0 / (1.0 + 0.9 * d.up)) as u8);
    let lamp: V3 = [-0.42, -0.30, 0.86];
    let from_lamp = vec2(-0.62, -0.78);
    // All of it, its corners round, as dark as its edges are where they turn away; its sides are on that.
    let corner = 0.5 - ROUND;
    let corners: Vec<Vec2> = (0..8)
        .map(|k| {
            let s = |bit: u8| if k >> bit & 1 == 1 { corner } else { -corner };
            let [a, b, c] = d.turn.0;
            on([0, 1, 2].map(|x| a[x] * s(0) + b[x] * s(1) + c[x] * s(2))) - middle
        })
        .collect();
    let round: Vec<Pos2> = (0..56)
        .map(|k| {
            let way = Vec2::angled(k as f32 / 56.0 * std::f32::consts::TAU);
            let far = corners.iter().copied().max_by(|a, b| a.dot(way).total_cmp(&b.dot(way))).unwrap_or_default();
            middle + far + way * ROUND * size
        })
        .collect();
    p.add(Shape::convex_polygon(round, lit(color, 0.56), Stroke::NONE));
    for n in 1..=6u8 {
        let out = d.turn.side(n);
        let faces = dot(out, toward);
        if faces < 0.02 {
            continue;
        }
        // Two ways along it.
        let (a, b) = (d.turn.side(if n == 3 || n == 4 { 2 } else { 3 }), d.turn.side(if n == 1 || n == 6 { 2 } else { 1 }));
        let spot = |x: f32, y: f32| on([0, 1, 2].map(|k| out[k] * 0.5 + a[k] * x + b[k] * y));
        let light = 0.52 + 0.62 * dot(out, lamp).max(0.0);
        let (half, r) = (0.5 - 0.035, 0.10);
        let edge: Vec<Pos2> = [(1.0, 1.0, 0.0f32), (-1.0, 1.0, 90.0), (-1.0, -1.0, 180.0), (1.0, -1.0, 270.0)]
            .into_iter()
            .flat_map(|(x, y, from)| {
                (0..=4).map(move |k| {
                    let (s, c) = (from + k as f32 * 22.5).to_radians().sin_cos();
                    (x * (half - r) + c * r, y * (half - r) + s * r)
                })
            })
            .map(|(x, y)| spot(x, y))
            .collect();
        p.add(Shape::convex_polygon(edge.clone(), lit(color, light), Stroke::NONE));
        // (It's clear: lighter in the corner the lamp comes in at, and a deeper red at the far one. A pixel in, so its edge is the side's own smooth one.)
        let mut m = Mesh::default();
        let mid = (edge.iter().fold(Vec2::ZERO, |s, q| s + q.to_vec2()) / edge.len() as f32).to_pos2();
        m.colored_vertex(mid, Color32::from_white_alpha(14));
        for q in &edge {
            let toward = (*q - mid).dot(from_lamp) / size;
            let c = if toward > 0.0 { Color32::from_white_alpha((toward * 150.0).min(80.0) as u8) } else { Color32::from_black_alpha((-toward * 120.0).min(70.0) as u8) };
            m.colored_vertex(*q - (*q - mid).normalized() / p.ctx().pixels_per_point(), c);
        }
        let k = edge.len() as u32;
        (0..k).for_each(|i| m.add_triangle(0, 1 + i, 1 + (i + 1) % k));
        p.add(Shape::mesh(m));
        let ink = lit(Color32::from_rgb(0xff, 0xfa, 0xf2), (0.62 + 0.42 * dot(out, lamp).max(0.0)).min(1.0));
        let big = if n == 1 { 0.125 } else { 0.088 };
        for &(x, y) in pips(n) {
            let round = |r: f32| -> Vec<Pos2> {
                (0..22)
                    .map(|k| {
                        let (s, c) = (k as f32 / 22.0 * std::f32::consts::TAU).sin_cos();
                        spot(x + c * r, y + s * r)
                    })
                    .collect()
            };
            p.add(Shape::convex_polygon(round(big + 0.016), lit(color, light * 0.62), Stroke::NONE));
            p.add(Shape::convex_polygon(round(big), ink, Stroke::NONE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: Pos2 = pos2(900.0, 700.0);
    const WALL: Pos2 = pos2(300.0, 120.0);
    const TO: Pos2 = pos2(520.0, 420.0);

    /// What was rolled is what's up once they lie still, both of them, off the wall or not; and two of one die's sides across from each other come to seven.
    #[test]
    fn what_was_rolled_is_up() {
        for n in 1..=6u8 {
            assert_eq!(Turn::lying(n).up(), n);
            for (by, wall) in [(-0.3, None), (0.42, None), (-0.3, Some(WALL)), (0.42, Some(WALL))] {
                for u in [0.93, 0.97, 1.0] {
                    let d = thrown(FROM, wall, TO, n, by, u);
                    assert_eq!((d.turn.up(), d.up), (n, 0.0), "{n} at {u}");
                }
                assert!((thrown(FROM, wall, TO, n, by, 1.0).at - TO).length() < 0.01);
            }
            for m in 1..=6u8 {
                let across = dot(Turn::lying(n).side(m), Turn::lying(n).side(7 - m));
                assert!((across + 1.0).abs() < 1e-5);
            }
        }
    }

    /// It's a cube however it's turned (its three ways square to each other, and not a mirror of a die), and it's always on the cloth or over it.
    #[test]
    fn it_stays_a_die() {
        let hand = |t: Turn| {
            let [a, b, c] = t.0;
            dot([a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], c)
        };
        for n in 1..=6u8 {
            for k in 0..=200 {
                let d = thrown(FROM, Some(WALL), TO, n, 0.42 - 0.72 * (k % 2) as f32, k as f32 / 200.0);
                let [a, b, c] = d.turn.0;
                for (x, y, is) in [(a, a, 1.0), (b, b, 1.0), (c, c, 1.0), (a, b, 0.0), (b, c, 0.0), (a, c, 0.0)] {
                    assert!((dot(x, y) - is).abs() < 1e-3, "{n} at {k}");
                }
                assert!((hand(d.turn) - hand(Turn::lying(1))).abs() < 1e-3, "{n} at {k}: it's a mirror's");
                assert!(d.up >= 0.0 && d.turn.under() >= 0.499, "{n} at {k}");
            }
        }
    }

    /// Nothing about it jumps from one picture to the next: not where it is, nor how high, nor how it's turned.
    #[test]
    fn it_never_jumps() {
        const FRAMES: usize = 69;
        for wall in [None, Some(WALL)] {
            for n in 1..=6u8 {
                let at = |k: usize| thrown(FROM, wall, TO, n, -0.3, k as f32 / FRAMES as f32);
                for k in 1..=FRAMES {
                    let (a, b) = (at(k - 1), at(k));
                    assert!((a.at - b.at).length() < 45.0, "{n} at {k}: {:?} to {:?}", a.at, b.at);
                    assert!((a.up - b.up).abs() < 0.25, "{n} at {k}: {} to {}", a.up, b.up);
                    let least = (0..3).map(|x| dot(a.turn.0[x], b.turn.0[x])).fold(1.0, f32::min);
                    assert!(least > 0.80, "{n} at {k}: turned by {:.0} degrees", least.acos().to_degrees());
                }
            }
        }
    }
}
