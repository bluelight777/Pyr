//! The looks there are to be seen in at a table that move (0.16.31; which there are, and what each takes: `pyr_poker::progress` and `store`): the fire somebody
//! burns in when they're all in, the light that's on them as they win, and the rings that aren't of one metal. Everybody at the table sees them.

use std::f32::consts::{PI, TAU};

use eframe::egui::{Color32, Mesh, Painter, Pos2, Shape, Stroke, pos2, vec2};

use crate::casino::{look, mix, radial};

/// Light of `c`'s colour, added to what's under it.
pub(crate) fn added(c: Color32, a: f32) -> Color32 {
    let v = |x: u8| (x as f32 * a.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_premultiplied(v(c.r()), v(c.g()), v(c.b()), 0)
}

/// `c`, so solid.
fn so(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// 0 at 0, 1 at 1, smoothly.
pub(crate) fn sm(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A number from 0 to 1, the same for the same `n`.
pub(crate) fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

// ---- All in ----

/// The fires.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fire {
    /// Everybody's.
    #[default]
    Ember,
    Azure,
    Witch,
    /// With lightning in it.
    Violet,
    /// Its sparks are stars.
    WhiteGold,
}

/// A fire's colours: its three rows of tongues, the back one first, each at the foot, half way up and near the tip; the light round it all; and its sparks, round
/// and in their middle.
struct Burns {
    rows: [[Color32; 3]; 3],
    round: Color32,
    spark: Color32,
    white: Color32,
}

impl Fire {
    /// By a look's id; anything else, everybody's.
    pub fn of(id: &str) -> Fire {
        match id {
            "fire_azure" => Fire::Azure,
            "fire_witch" => Fire::Witch,
            "fire_violet" => Fire::Violet,
            "fire_whitegold" => Fire::WhiteGold,
            _ => Fire::Ember,
        }
    }

    fn burns(self) -> Burns {
        match self {
            Fire::Ember => Burns {
                rows: [[rgb(237, 76, 15), rgb(219, 51, 10), rgb(158, 20, 8)], [rgb(255, 143, 31), rgb(250, 102, 18), rgb(230, 56, 10)], [rgb(255, 235, 158), rgb(255, 199, 76), rgb(255, 133, 31)]],
                round: rgb(255, 96, 20),
                spark: rgb(255, 150, 40),
                white: rgb(255, 226, 150),
            },
            Fire::Azure => Burns {
                rows: [[rgb(16, 62, 226), rgb(10, 40, 190), rgb(8, 18, 124)], [rgb(38, 148, 255), rgb(22, 110, 250), rgb(12, 62, 222)], [rgb(216, 248, 255), rgb(120, 216, 255), rgb(42, 150, 255)]],
                round: rgb(28, 104, 255),
                spark: rgb(78, 170, 255),
                white: rgb(216, 242, 255),
            },
            Fire::Witch => Burns {
                rows: [[rgb(22, 146, 34), rgb(12, 108, 28), rgb(8, 60, 26)], [rgb(92, 236, 48), rgb(50, 204, 42), rgb(20, 142, 38)], [rgb(236, 255, 170), rgb(168, 255, 92), rgb(82, 234, 52)]],
                round: rgb(64, 222, 56),
                spark: rgb(132, 255, 92),
                white: rgb(232, 255, 192),
            },
            Fire::Violet => Burns {
                rows: [[rgb(112, 20, 206), rgb(82, 12, 168), rgb(44, 8, 106)], [rgb(196, 76, 255), rgb(152, 46, 246), rgb(96, 20, 204)], [rgb(255, 226, 255), rgb(236, 160, 255), rgb(188, 88, 255)]],
                round: rgb(148, 48, 255),
                spark: rgb(196, 110, 255),
                white: rgb(246, 224, 255),
            },
            Fire::WhiteGold => Burns {
                rows: [[rgb(250, 184, 66), rgb(236, 142, 34), rgb(190, 88, 14)], [rgb(255, 230, 148), rgb(255, 204, 96), rgb(246, 152, 44)], [rgb(255, 255, 246), rgb(255, 248, 210), rgb(255, 220, 134)]],
                round: rgb(255, 206, 110),
                spark: rgb(255, 226, 140),
                white: rgb(255, 255, 240),
            },
        }
    }
}

/// A soft round light laid over what's under it, in its own colour whatever that is: `c` in the middle, nothing `r` out.
pub(crate) fn halo(p: &Painter, at: Pos2, r: f32, c: Color32, a: f32) {
    const N: u32 = 32;
    let c = |k: f32| so(c, a.clamp(0.0, 1.0) * k);
    let mut m = Mesh::default();
    m.colored_vertex(at, c(1.0));
    for ring in [0.45f32, 1.0] {
        for i in 0..N {
            let (y, x) = (i as f32 / N as f32 * TAU).sin_cos();
            m.colored_vertex(at + vec2(x, y) * r * ring, if ring < 1.0 { c(0.36) } else { Color32::TRANSPARENT });
        }
    }
    for i in 0..N {
        let j = (i + 1) % N;
        m.add_triangle(0, 1 + i, 1 + j);
        m.add_triangle(1 + i, 1 + N + i, 1 + j);
        m.add_triangle(1 + j, 1 + N + i, 1 + N + j);
    }
    p.add(Shape::mesh(m));
}

/// Fire round a ring, and sparks going up from it: somebody's all in. Three rows of it, the back one tall and dark, the front one low and
/// bright, each tongue leaning and leaping by itself; it burns from the ring's edge, so it's behind whoever's in it.
pub(crate) fn flames(p: &Painter, at: Pos2, r: f32, t: f32, seed: u32, a: f32, fire: Fire) {
    let c = fire.burns();
    halo(p, at - vec2(0.0, 0.2 * r), r * 2.0, c.round, 0.42 * a);
    let mut m = Mesh::default();
    // (how many, how high, how wide, how fast, how solid)
    let rows: [(u32, f32, f32, f32, f32); 3] = [(26, 0.95, 0.20, 5.2, 0.88), (30, 0.66, 0.15, 7.1, 0.92), (34, 0.36, 0.10, 9.4, 0.95)];
    for (row, ((n, high, wide, quick, solid), c)) in rows.into_iter().zip(c.rows).enumerate() {
        for i in 0..n {
            let h = hash(seed * 131 + row as u32 * 977 + i * 17 + 5);
            let ang = (i as f32 + 0.7 * h) / n as f32 * TAU;
            let dir = vec2(ang.cos(), ang.sin());
            // (tallest over the top, next to nothing low down, where their name is)
            let place = ((1.15 - dir.y) / 2.15).clamp(0.0, 1.0).powf(0.8);
            if place < 0.10 {
                continue;
            }
            let leap = 0.62 + 0.24 * (t * quick * (0.8 + 0.5 * h) + i as f32 * 2.3).sin() + 0.14 * (t * quick * 1.7 + i as f32 * 4.1).sin();
            let lean = 0.22 * (t * 2.3 + i as f32 * 1.3 + row as f32).sin();
            let up = (dir * 0.52 + vec2(lean, -0.86)).normalized() * r * high * leap * place * (0.62 + 0.5 * h);
            let foot = at + dir * r * 0.98;
            let side = vec2(-dir.y, dir.x) * r * wide * (0.8 + 0.4 * h);
            let bend = vec2(up.y, -up.x) * 0.16 * (t * quick * 0.6 + i as f32).sin();
            let b = m.vertices.len() as u32;
            for (q, k, al) in [(foot - side, 0, 1.0), (foot + side, 0, 1.0), (foot + up * 0.42 - side * 0.72 + bend, 1, 0.95), (foot + up * 0.42 + side * 0.72 + bend, 1, 0.95), (foot + up * 0.76 - side * 0.30 + bend * 1.6, 2, 0.62), (foot + up * 0.76 + side * 0.30 + bend * 1.6, 2, 0.62), (foot + up + bend * 1.2, 2, 0.0)] {
                m.colored_vertex(q, so(c[k], solid * al * a));
            }
            for v in [[0, 1, 2], [1, 3, 2], [2, 3, 4], [3, 5, 4], [4, 5, 6]] {
                m.add_triangle(b + v[0], b + v[1], b + v[2]);
            }
        }
    }
    p.add(Shape::mesh(m));
    if fire == Fire::Violet {
        lightning(p, at, r, t, seed, a);
    }
    for i in 0..12u32 {
        let h = hash(seed * 57 + i * 29 + 1);
        let life = t * (0.50 + 0.35 * h) + h * 9.0;
        let k = life.fract();
        let ang = PI * (1.05 + 0.9 * hash(seed + i * 91 + (life as u32 % 64) * 7));
        let from = at + vec2(ang.cos(), ang.sin()) * r;
        let spark = from + vec2((k * 7.0 + h * 6.0).sin() * r * 0.12, -k * r * 1.25);
        let lit = a * (1.0 - k).powf(0.6);
        halo(p, spark, r * 0.085 * (1.15 - k), c.spark, 0.75 * lit);
        if fire == Fire::WhiteGold {
            // (Stars: each turns bright once on its way.)
            look::glint(p, spark, r * (0.10 + 0.16 * h), lit * (0.35 + 0.65 * (k * PI).sin()));
        } else {
            p.circle_filled(spark, r * 0.026 * (1.2 - k), so(c.white, lit));
        }
    }
}

/// Lightning about a ring: two forks at a time, each there for a moment.
fn lightning(p: &Painter, at: Pos2, r: f32, t: f32, seed: u32, a: f32) {
    for i in 0..3u32 {
        let beat = t * 2.6 + i as f32 * 0.41 + hash(seed + i) * 5.0;
        let (n, k) = (beat as u32 % 4_096, beat.fract());
        // (There for a third of its beat, brightest as it strikes, and again as it goes.)
        let lit = a * if k < 0.10 { 1.0 } else if k < 0.17 { 0.35 } else if k < 0.24 { 0.8 } else { (1.0 - (k - 0.24) / 0.14).max(0.0) * 0.6 };
        if lit <= 0.02 {
            continue;
        }
        let from = PI * (1.12 + 0.76 * hash(seed * 7 + n * 13 + i * 101));
        let mut q = at + vec2(from.cos(), from.sin()) * r * 0.98;
        let mut dir = vec2(from.cos() * 0.8, from.sin() - 0.25).normalized();
        let mut way = vec![q];
        for j in 0..6u32 {
            let turn = (hash(n * 31 + i * 57 + j * 11) - 0.5) * 1.7;
            dir = vec2(dir.x * turn.cos() - dir.y * turn.sin(), dir.x * turn.sin() + dir.y * turn.cos());
            dir = (dir + vec2(from.cos(), from.sin()) * 0.55).normalized();
            q += dir * r * (0.13 + 0.10 * hash(n + j * 5));
            way.push(q);
        }
        p.add(Shape::line(way.clone(), Stroke::new(0.085 * r, so(rgb(186, 96, 255), 0.45 * lit))));
        p.add(Shape::line(way.clone(), Stroke::new(0.030 * r, so(rgb(250, 238, 255), lit))));
        // (A smaller one off its middle.)
        let (m, d) = (way[3], way[4] - way[3]);
        let off = vec2(-d.y, d.x) * if i % 2 == 0 { 0.9 } else { -0.9 };
        p.add(Shape::line(vec![m, m + d * 0.5 + off * 0.6, m + d * 1.1 + off], Stroke::new(0.020 * r, so(rgb(238, 210, 255), 0.8 * lit))));
        halo(p, way[0], r * 0.30, rgb(190, 110, 255), 0.55 * lit);
    }
}

// ---- Won ----

/// The lights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Light {
    /// Everybody's.
    #[default]
    Gold,
    Ruby,
    Ice,
    /// Curtains of it over them, as in the far north.
    Aurora,
    /// Wings of fire, opening behind them.
    Phoenix,
}

impl Light {
    /// By a look's id; anything else, everybody's.
    pub fn of(id: &str) -> Light {
        match id {
            "light_ruby" => Light::Ruby,
            "light_ice" => Light::Ice,
            "light_aurora" => Light::Aurora,
            "light_phoenix" => Light::Phoenix,
            _ => Light::Gold,
        }
    }

    /// Its rays, in turn; what's round them; and their ring.
    fn colours(self) -> ([Color32; 2], Color32, Color32) {
        match self {
            Light::Gold => ([rgb(255, 208, 104); 2], rgb(255, 204, 96), rgb(0xff, 0xd3, 0x4a)),
            Light::Ruby => ([rgb(255, 64, 82), rgb(255, 150, 124)], rgb(255, 56, 72), rgb(255, 96, 104)),
            Light::Ice => ([rgb(146, 218, 255), rgb(236, 248, 255)], rgb(118, 200, 255), rgb(180, 234, 255)),
            Light::Aurora => ([rgb(96, 255, 196), rgb(168, 130, 255)], rgb(92, 232, 204), rgb(150, 255, 214)),
            Light::Phoenix => ([rgb(255, 170, 60), rgb(255, 96, 34)], rgb(255, 128, 40), rgb(255, 190, 84)),
        }
    }
}

/// The light on somebody who's won, `a` bright: behind them, and turning slowly.
pub(super) fn shone(p: &Painter, at: Pos2, r0: f32, t: f32, a: f32, light: Light) {
    let (rays_in, round, ring) = light.colours();
    match light {
        Light::Phoenix => {
            rays(p, at + vec2(0.0, -0.25 * r0), r0 * 2.0, t, 0.34 * a, rays_in);
            wings(p, at, r0, t, a);
        }
        Light::Aurora => {
            rays(p, at + vec2(0.0, -0.25 * r0), r0 * 2.1, t, 0.30 * a, rays_in);
            curtains(p, at, r0, t, a);
        }
        _ => rays(p, at + vec2(0.0, -0.25 * r0), r0 * 2.35, t, 0.62 * a, rays_in),
    }
    halo(p, at, r0 * 1.9, round, 0.42 * a);
    if light == Light::Ice {
        // (Frost, falling slowly.)
        for i in 0..14u32 {
            let h = hash(i * 37 + 11);
            let k = (t * (0.10 + 0.08 * h) + h * 5.0).fract();
            let q = at + vec2((hash(i * 91 + 3) - 0.5) * 3.4 * r0 + (t * 0.8 + h * 9.0).sin() * 0.08 * r0, (-1.9 + 2.9 * k) * r0);
            look::glint(p, q, r0 * (0.07 + 0.10 * h), a * (k * PI).sin() * 0.9);
        }
    }
    p.circle_filled(at, r0 * 1.085, ring.gamma_multiply(a));
}

/// Rays of light turning slowly behind somebody who's won.
fn rays(p: &Painter, at: Pos2, r: f32, t: f32, a: f32, c: [Color32; 2]) {
    let mut m = Mesh::default();
    const N: u32 = 14;
    for i in 0..N {
        let k = hash(i * 7 + 3);
        let dir = t * 0.22 + (i as f32 + 0.35 * k) / N as f32 * TAU;
        let (wide, long) = (0.085 + 0.07 * k, r * if i % 2 == 0 { 1.0 } else { 0.74 } * (0.88 + 0.12 * k));
        let go = |turn: f32, d: f32| at + vec2((dir + turn).cos(), (dir + turn).sin()) * d;
        let b = m.vertices.len() as u32;
        // (Laid over, not added: gold light added to green felt is green.)
        let lit = |a: f32| so(c[(i % 2) as usize], a);
        m.colored_vertex(at, lit(a));
        m.colored_vertex(go(0.0, long * 0.5), lit(a * 0.60));
        m.colored_vertex(go(-wide, long * 0.6), Color32::TRANSPARENT);
        m.colored_vertex(go(wide, long * 0.6), Color32::TRANSPARENT);
        m.colored_vertex(go(0.0, long), Color32::TRANSPARENT);
        for v in [[0, 1, 2], [0, 3, 1], [1, 4, 2], [1, 3, 4]] {
            m.add_triangle(b + v[0], b + v[1], b + v[2]);
        }
    }
    p.add(Shape::mesh(m));
}

/// Three curtains of northern light over somebody's shoulders, green at their feet and violet as they go up.
fn curtains(p: &Painter, at: Pos2, r: f32, t: f32, a: f32) {
    const N: u32 = 30;
    for (n, (foot, top)) in [(rgb(70, 255, 170), rgb(120, 90, 255)), (rgb(90, 230, 255), rgb(206, 96, 255)), (rgb(120, 255, 150), rgb(80, 150, 255))].into_iter().enumerate() {
        let o = n as f32 * 2.1;
        let mut m = Mesh::default();
        for i in 0..=N {
            let x = i as f32 / N as f32 * 2.0 - 1.0;
            let wave = (x * 3.4 + t * 0.7 + o).sin() * 0.16 + (x * 7.1 - t * 0.9 + o * 2.0).sin() * 0.07;
            let edge = (1.0 - x.abs()).powf(0.7);
            let bright = a * edge * (0.45 + 0.35 * (x * 9.0 + t * 1.3 + o).sin() + 0.20 * (x * 17.0 - t * 2.1).sin()).max(0.08);
            let (px, y) = (at.x + (x * 2.05 + 0.10 * (t * 0.4 + o).sin()) * r, at.y - (0.42 + 0.20 * n as f32 - 0.55 * (1.0 - x * x) + wave) * r);
            let high = (1.15 + 0.35 * (x * 5.0 + t * 0.8 + o).sin()) * r;
            m.colored_vertex(pos2(px, y), Color32::TRANSPARENT);
            m.colored_vertex(pos2(px + 0.02 * r, y - 0.10 * high), so(foot, 0.62 * bright));
            m.colored_vertex(pos2(px + 0.06 * r, y - 0.50 * high), so(mix(foot, top, 0.6), 0.30 * bright));
            m.colored_vertex(pos2(px + 0.12 * r, y - high), Color32::TRANSPARENT);
            if i > 0 {
                let b = 4 * (i - 1);
                for k in 0..3 {
                    m.add_triangle(b + k, b + k + 1, b + k + 4);
                    m.add_triangle(b + k + 1, b + k + 5, b + k + 4);
                }
            }
        }
        p.add(Shape::mesh(m));
    }
}

/// A pair of wings, of fire, opened as far as `a` and beating slowly.
fn wings(p: &Painter, at: Pos2, r: f32, t: f32, a: f32) {
    let beat = 0.5 + 0.5 * (t * 1.7).sin();
    let open = sm(a) * (0.90 + 0.10 * beat);
    halo(p, at - vec2(0.0, 0.5 * r), r * 2.3, rgb(255, 110, 30), 0.30 * a);
    // Each side's feathers, the furthest back and longest first: three rows of them, as a bird's are.
    let rows: [(u32, f32, f32, [Color32; 3]); 3] = [
        (8, 2.15, 0.150, [rgb(214, 58, 18), rgb(196, 34, 16), rgb(120, 12, 16)]),
        (7, 1.62, 0.140, [rgb(255, 140, 34), rgb(246, 88, 22), rgb(206, 40, 18)]),
        (6, 1.08, 0.125, [rgb(255, 240, 190), rgb(255, 206, 96), rgb(255, 142, 40)]),
    ];
    let mut m = Mesh::default();
    for side in [-1.0f32, 1.0] {
        for (row, (n, long, wide, c)) in rows.iter().enumerate() {
            for i in 0..*n {
                let u = i as f32 / (*n - 1) as f32;
                // (From straight up beside their head round to out and a little down.)
                let ang = (-1.42 + 1.50 * u * open + 0.06 * (t * 1.7 + i as f32 * 0.5).sin()) + 0.10 * (1.0 - open);
                let dir = vec2(side * ang.cos(), ang.sin());
                let len = r * long * open * (1.0 - 0.38 * (u - 0.25).abs()) * (0.97 + 0.03 * (t * 5.0 + i as f32 * 2.0).sin());
                let root = at + vec2(side * (0.34 + 0.30 * u) * r, (-0.52 + 0.42 * u) * r);
                let n = vec2(-dir.y, dir.x) * side;
                let b = m.vertices.len() as u32;
                // A feather: a blade, bent back towards its tip.
                let bend = |k: f32| n * len * 0.16 * k * k;
                let half = r * wide;
                for (k, w, shade, al) in [(0.0, 0.45, 0usize, 0.95), (0.35, 1.0, 0, 0.95), (0.72, 0.85, 1, 0.85), (0.92, 0.42, 2, 0.60)] {
                    let q = root + dir * len * k + bend(k);
                    m.colored_vertex(q - n * half * w, so(mix(c[shade], c[2], 0.25), al * a));
                    m.colored_vertex(q, so(mix(c[shade], Color32::WHITE, 0.12), al * a));
                    m.colored_vertex(q + n * half * w, so(mix(c[shade], c[2], 0.45), al * a));
                }
                m.colored_vertex(root + dir * len + bend(1.0), so(c[2], 0.0));
                for j in 0..3u32 {
                    let (x, y) = (b + 3 * j, b + 3 * (j + 1));
                    for k in 0..2 {
                        m.add_triangle(x + k, x + k + 1, y + k);
                        m.add_triangle(x + k + 1, y + k + 1, y + k);
                    }
                }
                m.add_triangle(b + 9, b + 10, b + 12);
                m.add_triangle(b + 10, b + 11, b + 12);
                let _ = row;
            }
        }
    }
    p.add(Shape::mesh(m));
    for i in 0..10u32 {
        let h = hash(i * 53 + 9);
        let k = (t * (0.35 + 0.25 * h) + h * 4.0).fract();
        let q = at + vec2((hash(i * 17 + 1) - 0.5) * 4.0 * r, (0.2 - 2.1 * k) * r);
        halo(p, q, r * 0.09 * (1.2 - k), rgb(255, 150, 50), 0.7 * a * (1.0 - k) * (k * 6.0).min(1.0));
        p.circle_filled(q, r * 0.022 * (1.2 - k), so(rgb(255, 236, 180), a * (1.0 - k) * (k * 6.0).min(1.0)));
    }
}

// ---- Rings ----

/// Somebody's ring, its outer edge `r` out and `wide` across, in `colour`; and what goes round it, if it's one that isn't still (`id`: a look's).
pub fn ring(p: &Painter, c: Pos2, r: f32, wide: f32, id: &str, colour: Color32, t: f32) {
    let solid = colour.a() as f32 / 255.0;
    match id {
        "frame_comet" => {
            look::ring(p, c, r, wide, rgb(54, 74, 122).gamma_multiply(solid));
            // The comet: a white head, and its tail nearly half way round.
            let head = t * 1.15;
            tail(p, c, r - wide * 0.5, wide * 0.9, head, 2.9, |k| so(mix(rgb(56, 110, 255), rgb(196, 232, 255), k), solid * k * k));
            let at = c + vec2(head.cos(), head.sin()) * (r - wide * 0.5);
            halo(p, at, wide * 2.2, rgb(130, 190, 255), 0.75 * solid);
            p.circle_filled(at, wide * 0.52, so(Color32::WHITE, solid));
        }
        "frame_prism" => {
            look::ring(p, c, r, wide, rgb(214, 208, 236).gamma_multiply(solid));
            // Every colour there is, going round it.
            const N: usize = 60;
            let mut m = Mesh::default();
            for i in 0..=N {
                let u = i as f32 / N as f32;
                let (y, x) = (u * TAU).sin_cos();
                let hue = (u + t * 0.09).rem_euclid(1.0);
                let col = so(rainbow(hue), 0.62 * solid);
                m.colored_vertex(c + vec2(x, y) * (r - wide * 0.08), col);
                m.colored_vertex(c + vec2(x, y) * (r - wide * 0.92), col);
                if i > 0 {
                    let b = 2 * (i as u32 - 1);
                    m.add_triangle(b, b + 1, b + 2);
                    m.add_triangle(b + 1, b + 3, b + 2);
                }
            }
            p.add(Shape::mesh(m));
            for i in 0..2 {
                let a = -t * 0.8 + i as f32 * PI;
                look::glint(p, c + vec2(a.cos(), a.sin()) * (r - wide * 0.5), wide * 2.4, 0.75 * solid);
            }
        }
        "frame_phoenix" => {
            // Small fire licking out of it, its tips going round with a wave of heat.
            let mut m = Mesh::default();
            const N: u32 = 44;
            for i in 0..N {
                let h = hash(i * 23 + 7);
                let ang = (i as f32 + 0.5 * h) / N as f32 * TAU;
                let dir = vec2(ang.cos(), ang.sin());
                let wave = 0.55 + 0.45 * (ang * 3.0 - t * 3.2).sin();
                let up = wide * (0.75 + 1.25 * wave) * (0.75 + 0.35 * (t * (6.0 + 3.0 * h) + h * 9.0).sin());
                let (foot, side) = (c + dir * (r - wide * 0.35), vec2(-dir.y, dir.x) * wide * 0.62);
                let tip = foot + (dir + vec2(0.0, -0.45)).normalized() * up;
                let b = m.vertices.len() as u32;
                m.colored_vertex(foot - side, so(rgb(255, 120, 30), 0.85 * solid));
                m.colored_vertex(foot + side, so(rgb(255, 170, 60), 0.85 * solid));
                m.colored_vertex(tip, so(rgb(220, 40, 14), 0.0));
                m.add_triangle(b, b + 1, b + 2);
            }
            p.add(Shape::mesh(m));
            look::ring(p, c, r, wide, rgb(255, 176, 66).gamma_multiply(solid));
            tail(p, c, r - wide * 0.5, wide * 0.7, t * 0.9, 2.0, |k| so(rgb(255, 244, 200), 0.75 * solid * k * k));
        }
        _ => look::ring(p, c, r, wide, colour),
    }
}

/// A band round `c`, `r` out and `wide` across, ending at `head` and `long` back from there (radians), as `colour` has it (0 at its tail's end, 1 at its head).
fn tail(p: &Painter, c: Pos2, r: f32, wide: f32, head: f32, long: f32, colour: impl Fn(f32) -> Color32) {
    const N: usize = 36;
    let mut m = Mesh::default();
    for i in 0..=N {
        let k = i as f32 / N as f32;
        let a = head - long * (1.0 - k);
        let (dir, w) = (vec2(a.cos(), a.sin()), wide * (0.25 + 0.75 * k) / 2.0);
        m.colored_vertex(c + dir * (r + w), colour(k));
        m.colored_vertex(c + dir * (r - w), colour(k));
        if i > 0 {
            let b = 2 * (i as u32 - 1);
            m.add_triangle(b, b + 1, b + 2);
            m.add_triangle(b + 1, b + 3, b + 2);
        }
    }
    p.add(Shape::mesh(m));
}

/// Round the colours: `h` from 0 to 1. (Light ones: what a crystal throws.)
pub(crate) fn rainbow(h: f32) -> Color32 {
    let v = |o: f32| (150.0 + 105.0 * ((h + o) * TAU).cos()).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(v(0.0), v(0.667), v(0.333))
}

/// Sparks going up from the foot of `r`, `n` of them, in `colour`.
pub(crate) fn sparks(p: &Painter, r: eframe::egui::Rect, colour: Color32, n: u32, t: f32, a: f32) {
    if a <= 0.02 {
        return;
    }
    for i in 0..n {
        let h = hash(i * 31 + 7);
        let life = t * (0.16 + 0.14 * h) + h * 7.0;
        let k = life.fract();
        let x = r.left() + r.width() * (0.12 + 0.76 * hash(i * 17 + (life as u32 % 512) * 5 + 3)) + (k * 6.0 + h * 9.0).sin() * 8.0;
        let q = pos2(x, r.bottom() - r.height() * k);
        let lit = a * (k * 6.0).min(1.0) * (1.0 - k).powf(0.8);
        radial(p, q, 6.0 * (1.25 - k), added(colour, 0.55 * lit), Color32::TRANSPARENT);
        p.circle_filled(q, 1.25 * (1.2 - k), mix(colour, Color32::WHITE, 0.6).gamma_multiply(lit));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_poker::progress::{COSMETICS, Kind, Unlock};

    /// Every fire and every light there is to have is one of its own, and nobody's is taken for somebody else's.
    #[test]
    fn each_is_its_own() {
        let ids = |k: Kind| COSMETICS.iter().filter(|c| c.kind == k).collect::<Vec<_>>();
        for (i, c) in ids(Kind::Fire).iter().enumerate() {
            assert_eq!(matches!(c.unlock, Unlock::Always), Fire::of(c.id) == Fire::Ember, "{}", c.id);
            assert!(ids(Kind::Fire)[..i].iter().all(|o| Fire::of(o.id) != Fire::of(c.id)), "{}", c.id);
        }
        for (i, c) in ids(Kind::Light).iter().enumerate() {
            assert_eq!(matches!(c.unlock, Unlock::Always), Light::of(c.id) == Light::Gold, "{}", c.id);
            assert!(ids(Kind::Light)[..i].iter().all(|o| Light::of(o.id) != Light::of(c.id)), "{}", c.id);
        }
        // (Nobody's picked one, or it's one a newer server has: everybody's.)
        assert_eq!((Fire::of(""), Light::of("light_of_my_life")), (Fire::Ember, Light::Gold));
    }

    /// The colours go all the way round, and none of them's dark.
    #[test]
    fn a_prism_has_every_colour() {
        assert_eq!(rainbow(0.0), rainbow(1.0));
        for i in 0..60 {
            let c = rainbow(i as f32 / 60.0);
            assert!(c.r().max(c.g()).max(c.b()) > 190, "{i}: {c:?}");
        }
    }
}
