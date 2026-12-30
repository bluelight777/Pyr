//! Pictures and light on egui's painter: turned, squashed, tinted, and added to what's there.

use egui::epaint::Vertex;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, TextureId, Vec2, pos2, vec2};

/// All of a picture.
pub const WHOLE: Rect = Rect { min: Pos2 { x: 0.0, y: 0.0 }, max: Pos2 { x: 1.0, y: 1.0 } };

/// Light of this colour, so much of it: added to what's under it.
pub fn light(c: Color32, a: f32) -> Color32 {
    let k = |v: u8| (v as f32 * a.max(0.0)).min(255.0) as u8;
    Color32::from_rgba_premultiplied(k(c.r()), k(c.g()), k(c.b()), 0)
}

/// This colour, so much of it there: over what's under it.
pub fn ink(c: Color32, a: f32) -> Color32 {
    let a = a.clamp(0.0, 1.0);
    let k = |v: u8| (v as f32 * a) as u8;
    Color32::from_rgba_premultiplied(k(c.r()), k(c.g()), k(c.b()), (c.a() as f32 * a) as u8)
}

/// Between two.
pub fn mix(a: Color32, b: Color32, k: f32) -> Color32 {
    let k = k.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
    Color32::from_rgba_premultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

/// A picture's place in a mesh of its texture's: about its middle, turned by `turn`.
pub fn quad(m: &mut Mesh, uv: Rect, at: Pos2, size: Vec2, turn: f32, c: Color32) {
    let (s, k) = turn.sin_cos();
    let h = size / 2.0;
    let i = m.vertices.len() as u32;
    for (x, y, u, v) in [(-h.x, -h.y, uv.left(), uv.top()), (h.x, -h.y, uv.right(), uv.top()), (h.x, h.y, uv.right(), uv.bottom()), (-h.x, h.y, uv.left(), uv.bottom())] {
        m.vertices.push(Vertex { pos: pos2(at.x + x * k - y * s, at.y + x * s + y * k), uv: pos2(u, v), color: c });
    }
    m.indices.extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
}

/// A bubble of glass: what's seen through it is tinted a little, its skin is brightest below, and a light sits on it up on the left. It's made of corners and not of a picture of a ring: at ten dots across, a picture's thin line breaks up, and flickers as it drifts. `white` is a place in the mesh's texture that's all white, `soft` a round glow in it.
pub fn bubble(m: &mut Mesh, (white, soft): (Pos2, Rect), at: Pos2, size: Vec2, c: Color32, a: f32) {
    let half = size / 2.0;
    let least = half.x.min(half.y);
    if a <= 0.0 || least < 0.4 {
        return;
    }
    let n = (half.max_elem() * 2.6).clamp(10.0, 32.0) as u32;
    // (Its edge is one dot soft, its skin a dot or two thick.)
    let edge = (0.8 / least).min(0.6);
    let outer = 1.0 - edge / 2.0;
    let inner = (outer - (1.5 / least).clamp(0.10, 0.45)).max(0.0);
    let skin = mix(c, Color32::WHITE, 0.45);
    let first = m.vertices.len() as u32;
    // From its middle out: how far, the colour, and how much of it above and below.
    let rings = [(0.0, c, 0.08, 0.14), (inner * 0.75, c, 0.10, 0.24), (inner, skin, 0.20, 0.42), (outer, skin, 0.52, 0.80), (outer + edge, skin, 0.0, 0.0)];
    for (far, c, above, below) in rings {
        for i in 0..n {
            let go = Vec2::angled(i as f32 / n as f32 * std::f32::consts::TAU);
            let low = 0.5 + 0.5 * (0.34 * go.x + 0.94 * go.y);
            m.vertices.push(Vertex { pos: at + go * half * far, uv: white, color: ink(c, a * (above + (below - above) * low)) });
        }
    }
    for r in 0..rings.len() as u32 - 1 {
        for i in 0..n {
            let (p, q) = (first + r * n + i, first + r * n + (i + 1) % n);
            m.indices.extend_from_slice(&[p, q, p + n, q, q + n, p + n]);
        }
    }
    quad(m, soft, at - half * vec2(0.36, 0.40), half * vec2(0.86, 0.60), -0.6, ink(Color32::WHITE, 0.85 * a));
    quad(m, soft, at + half * vec2(0.32, 0.42), half * vec2(0.70, 0.40), -0.6, ink(skin, 0.45 * a));
}

/// A line that bends, through these places: at each of them so wide to either side, and that colour. `uv` is a picture of a line that lies flat.
pub fn ribbon(m: &mut Mesh, uv: Rect, way: &[(Pos2, f32, Color32)]) {
    let first = m.vertices.len() as u32;
    for (i, &(at, wide, color)) in way.iter().enumerate() {
        let along = way[(i + 1).min(way.len() - 1)].0 - way[i.saturating_sub(1)].0;
        let aside = if along.length_sq() > 1e-6 { along.normalized().rot90() * wide } else { Vec2::ZERO };
        for (pos, v) in [(at - aside, uv.top()), (at + aside, uv.bottom())] {
            m.vertices.push(Vertex { pos, uv: pos2(uv.center().x, v), color });
        }
    }
    for i in 0..way.len().saturating_sub(1) as u32 {
        let k = first + 2 * i;
        m.indices.extend_from_slice(&[k, k + 1, k + 2, k + 1, k + 3, k + 2]);
    }
}

/// The most white light there's on something that's struck or lit: with more, it's a white hole in the shape of it, and not what it is.
pub const FLASH: f32 = 0.55;

/// A thing that catches the light (`a`: 0 to 1): it's brighter in colours of its own, and a little whiter. What's pale by itself is still to be seen for what it is. (White light alone made a flat white shape of it, and so did as
/// much of its own as there was.)
pub fn shines(things: &mut Mesh, whites: &mut Mesh, uv: Rect, at: Pos2, size: Vec2, turn: f32, a: f32) {
    let (own, white) = lit(a);
    quad(things, uv, at, size, turn, own);
    quad(whites, uv, at, size, turn, white);
}

/// The same for one that's drawn by itself; `things` and `whites`: the two sheets it's on.
#[allow(clippy::too_many_arguments)]
pub fn flares(p: &Painter, things: TextureId, whites: TextureId, uv: Rect, at: Pos2, size: Vec2, turn: f32, a: f32) {
    let (own, white) = lit(a);
    pic(p, things, uv, at, size, turn, own);
    pic(p, whites, uv, at, size, turn, white);
}

/// How much of its own colours and how much white that is. (A gleam in passing is all there; a flash is held back.)
fn lit(a: f32) -> (Color32, Color32) {
    let a = a.clamp(0.0, 1.0);
    (light(Color32::WHITE, 1.25 * a / (1.0 + 1.27 * a)), ink(Color32::WHITE, 0.20 * a))
}

/// A thing that goes (`a`: from 1 to nothing): it's there still, thinner and thinner, and brighter in colours of its own. (As light alone it was a flat white shape on whatever's bright already.)
pub fn goes(things: &mut Mesh, uv: Rect, at: Pos2, size: Vec2, turn: f32, a: f32) {
    quad(things, uv, at, size, turn, ink(Color32::WHITE, a));
    quad(things, uv, at, size, turn, light(Color32::WHITE, 0.45 * a));
}

/// One picture.
pub fn pic(p: &Painter, tex: TextureId, uv: Rect, at: Pos2, size: Vec2, turn: f32, c: Color32) {
    let mut m = Mesh::with_texture(tex);
    quad(&mut m, uv, at, size, turn, c);
    p.add(Shape::mesh(m));
}

/// One in a place of its own, upright, and only what's within `open` of it (its corners, going round to the right, and none of them dented in): what goes by behind something that's painted on
/// the picture under it.
pub fn pic_in(p: &Painter, tex: TextureId, uv: Rect, r: Rect, open: &[Pos2], c: Color32) {
    let mut all = vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    for (i, a) in open.iter().enumerate() {
        let b = open[(i + 1) % open.len()];
        let inside = |q: Pos2| (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x);
        let mut left = Vec::with_capacity(all.len() + 1);
        for (j, q) in all.iter().enumerate() {
            let next = all[(j + 1) % all.len()];
            let (s, t) = (inside(*q), inside(next));
            if s >= 0.0 {
                left.push(*q);
            }
            if (s >= 0.0) != (t >= 0.0) {
                left.push(*q + (next - *q) * (s / (s - t)));
            }
        }
        all = left;
        if all.len() < 3 {
            return;
        }
    }
    let mut m = Mesh::with_texture(tex);
    for pos in &all {
        let part = (*pos - r.min) / r.size();
        m.vertices.push(Vertex { pos: *pos, uv: uv.min + part * uv.size(), color: c });
    }
    for i in 2..all.len() as u32 {
        m.indices.extend_from_slice(&[0, i - 1, i]);
    }
    p.add(Shape::mesh(m));
}

/// How far things have gone that don't always go as fast, by their names. (Where it's the time that's gone by times a speed, all of it is somewhere else as soon as that speed changes, and the
/// further off the longer the game's been open: Zeus's clouds raced across the sky for as long as his storm grew.)
#[derive(Default)]
pub struct Airs(std::cell::RefCell<Vec<(&'static str, f64, f64)>>);

impl Airs {
    /// Goes on to `now`, at `speed` (seconds of its own a second), and says how far it's come.
    pub fn go(&self, what: &'static str, now: f64, speed: f64) -> f64 {
        let mut all = self.0.borrow_mut();
        if let Some(a) = all.iter_mut().find(|a| a.0 == what) {
            a.2 += (now - a.1).max(0.0) * speed;
            a.1 = now;
            return a.2;
        }
        all.push((what, now, now * speed));
        now * speed
    }
}

/// One in a place of its own, upright, its four corners each a colour (top left, top right, bottom right, bottom left).
pub fn pic4(p: &Painter, tex: TextureId, uv: Rect, r: Rect, c: [Color32; 4]) {
    let mut m = Mesh::with_texture(tex);
    for (pos, uv, c) in [(r.left_top(), uv.left_top(), c[0]), (r.right_top(), uv.right_top(), c[1]), (r.right_bottom(), uv.right_bottom(), c[2]), (r.left_bottom(), uv.left_bottom(), c[3])] {
        m.vertices.push(Vertex { pos, uv, color: c });
    }
    m.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    p.add(Shape::mesh(m));
}

/// The part of a picture so big that covers `r`: cut to its shape about `focus` (a fraction across and down).
pub fn cover(size: Vec2, r: Rect, focus: (f32, f32)) -> Rect {
    let (want, have) = (r.width() / r.height().max(1.0), size.x / size.y.max(1.0));
    let k = if have > want { vec2(want / have, 1.0) } else { vec2(1.0, have / want) };
    let x = (focus.0 - k.x / 2.0).clamp(0.0, 1.0 - k.x);
    let y = (focus.1 - k.y / 2.0).clamp(0.0, 1.0 - k.y);
    Rect::from_min_size(pos2(x, y), k)
}

/// A painted background, sixteen by nine, that covers a place on the page: cut at its sides or at its top and foot, as a page is seldom of just that shape. It knows where on the page what's in it is, so that
/// a lamp's light lies on the lamp at every size.
#[derive(Clone, Copy)]
pub struct Sky {
    pub r: Rect,
    part: Rect,
}

impl Sky {
    pub fn new(r: Rect) -> Sky {
        Sky { r, part: cover(vec2(16.0, 9.0), r, (0.5, 0.5)) }
    }

    /// Where on the page that is which is so far across and down the picture.
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.r.min + self.r.size() * (vec2(x, y) - self.part.min.to_vec2()) / self.part.size()
    }

    /// How high the whole of the picture would be.
    pub fn tall(&self) -> f32 {
        self.r.height() / self.part.height()
    }

    pub fn moved(&self, by: Vec2) -> Sky {
        Sky { r: self.r.translate(by), part: self.part }
    }

    pub fn draws(&self, p: &Painter, tex: TextureId, c: Color32) {
        pic(p, tex, self.part, self.r.center(), self.r.size(), 0.0, c);
    }

    /// What's between two heights of it (what the page would cut at top and foot too), with a colour at either: so one picture goes over softly into another.
    pub fn band(&self, p: &Painter, tex: TextureId, (from, to): (f32, f32), (top, foot): (Color32, Color32)) {
        let part = Rect::from_min_max(pos2(self.part.left(), from), pos2(self.part.right(), to));
        let r = Rect::from_min_max(pos2(self.r.left(), self.at(0.0, from).y), pos2(self.r.right(), self.at(0.0, to).y));
        pic4(p, tex, part, r, [top, top, foot, foot]);
    }

    /// The picture as a net, each knot of it in a colour by where that is in the picture and on the page (both 0 to 1, across and down): so one scene comes in over another from somewhere. `flat`: not the
    /// picture but light or shade over it, from the place in `tex` that's plain white.
    pub fn net(&self, p: &Painter, tex: TextureId, flat: Option<Pos2>, c: impl Fn(Pos2, Vec2) -> Color32) {
        const ACROSS: u32 = 72;
        const DOWN: u32 = 40;
        let mut m = Mesh::with_texture(tex);
        for j in 0..=DOWN {
            for i in 0..=ACROSS {
                let on = vec2(i as f32 / ACROSS as f32, j as f32 / DOWN as f32);
                let at = self.part.min + self.part.size() * on;
                m.vertices.push(Vertex { pos: self.r.min + self.r.size() * on, uv: flat.unwrap_or(at), color: c(at, on) });
            }
        }
        for j in 0..DOWN {
            for i in 0..ACROSS {
                let (a, b) = (j * (ACROSS + 1) + i, (j + 1) * (ACROSS + 1) + i);
                m.indices.extend([a, a + 1, b, b, a + 1, b + 1]);
            }
        }
        p.add(Shape::mesh(m));
    }
}

/// How far a bonus's own scene has come in (0 to 1), a moment later: slowly enough to be seen, and quicker out again.
pub fn comes(scene: f32, want: f32, dt: f32) -> f32 {
    if want > scene { (scene + dt / 1.9).min(want) } else { (scene - dt / 1.1).max(want) }
}

/// Where that is which has come so far (0 to 1) along a way from point to point.
pub fn along(way: &[(f32, f32)], u: f32) -> (f32, f32) {
    let s = u.clamp(0.0, 1.0) * (way.len() - 1) as f32;
    let i = (s as usize).min(way.len() - 2);
    let (a, b, f) = (way[i], way[i + 1], s - i as f32);
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
}

/// From 0 to 1 as `t` goes from `a` to `b`.
pub fn over(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a).max(1e-6)).clamp(0.0, 1.0)
}

/// The same, easy at both ends.
pub fn smooth(t: f32, a: f32, b: f32) -> f32 {
    let u = over(t, a, b);
    u * u * (3.0 - 2.0 * u)
}

/// Out fast, in slow.
pub fn out(u: f32) -> f32 {
    1.0 - (1.0 - u.clamp(0.0, 1.0)).powi(3)
}

/// Past its place, and back to it.
pub fn back(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * u * u * u + 1.7 * u * u
}

/// A quick source of numbers for sparks and the like: nothing a round hangs on.
#[derive(Clone, Debug)]
pub struct Dice(pub u64);

impl Dice {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0xa076_1d64_78bd_642f);
        let t = (self.0 as u128) * ((self.0 ^ 0xe703_7ed1_a0b4_28db) as u128);
        ((t >> 64) as u64) ^ (t as u64)
    }

    /// From 0 to 1.
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) as usize * n) >> 32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What hangs in the air never jumps as its speed changes, however long the game's been open.
    #[test]
    fn airs_never_jump() {
        let airs = Airs::default();
        let (mut now, mut was) = (20_000.0, None::<f64>);
        for i in 0..600 {
            let speed = 1.0 + 1.6 * smooth(i as f32, 100.0, 300.0) as f64;
            let at = airs.go("clouds", now, speed);
            assert!(was.is_none_or(|w| (0.0..=2.7 / 60.0).contains(&(at - w))), "{was:?} to {at}");
            (was, now) = (Some(at), now + 1.0 / 60.0);
        }
        assert_eq!(airs.go("dust", now, 2.0), now * 2.0, "each has its own");
    }

    /// (And nothing on the machines is where it is by the time times a speed that changes.)
    #[test]
    fn nothing_drifts_by_a_clock_times_a_speed_that_changes() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for dir in [src.clone(), src.join("zeus")] {
            for f in std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "rs")) {
                for (n, line) in std::fs::read_to_string(&f).unwrap().lines().enumerate() {
                    let by_the_clock = line.contains(concat!("(now", " * (")) || line.contains(concat!("(now", " as f32 * "));
                    assert!(!(by_the_clock && line.contains(".fract()") && line.contains(concat!("* (1.0", " + "))), "{}:{}: {line}", f.display(), n + 1);
                }
            }
        }
    }

    /// What's cut off a picture is what's outside, and what's left of it is where it was.
    #[test]
    fn a_picture_behind_something_keeps_its_place() {
        let ctx = egui::Context::default();
        let r = Rect::from_min_size(pos2(100.0, 50.0), vec2(200.0, 100.0));
        let cuts = |open: &[Pos2]| {
            let out = ctx.run(egui::RawInput::default(), |ctx| pic_in(&ctx.layer_painter(egui::LayerId::background()), TextureId::default(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 0.5)), r, open, Color32::WHITE));
            out.shapes.iter().filter_map(|s| if let Shape::Mesh(m) = &s.shape { Some(m.vertices.clone()) } else { None }).flatten().collect::<Vec<_>>()
        };
        let all = |x0: f32, x1: f32| [pos2(x0, 0.0), pos2(x1, 0.0), pos2(x1, 400.0), pos2(x0, 400.0)];
        let half = cuts(&all(0.0, 200.0));
        assert_eq!(half.len(), 4);
        for v in &half {
            assert!(v.pos.x <= 200.0 && (v.uv.x - (v.pos.x - 100.0) / 200.0).abs() < 1e-5 && (v.uv.y - (v.pos.y - 50.0) / 200.0).abs() < 1e-5, "{v:?}");
        }
        assert_eq!(cuts(&all(0.0, 900.0)).len(), 4, "all of it");
        assert!(cuts(&all(400.0, 900.0)).is_empty(), "none of it");
    }
}
