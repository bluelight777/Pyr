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
