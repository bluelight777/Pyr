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
