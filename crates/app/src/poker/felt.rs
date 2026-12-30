//! The table itself, drawn properly: the room's light, a padded leather rail lit from above, a
//! brass trim, and cloth with a weave (a texture made once per look, stretched over the oval).

use std::sync::mpsc;

use eframe::egui::{self, Color32, ColorImage, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions, pos2, vec2};
use egui::epaint::Vertex;

const TAU: f32 = std::f32::consts::TAU;

/// The cloth's colors: (under the lamp, at the rail).
pub fn cloth(id: &str) -> (Color32, Color32) {
    match id {
        "felt_campfire" => (Color32::from_rgb(0xb2, 0x48, 0x22), Color32::from_rgb(0x3c, 0x0f, 0x08)),
        "felt_royal" => (Color32::from_rgb(0x2c, 0x6a, 0xc8), Color32::from_rgb(0x0a, 0x1d, 0x48)),
        "felt_crimson" => (Color32::from_rgb(0xb0, 0x1e, 0x36), Color32::from_rgb(0x3a, 0x05, 0x10)),
        "felt_obsidian" => (Color32::from_rgb(0x3c, 0x3e, 0x48), Color32::from_rgb(0x0b, 0x0b, 0x10)),
        // The tiers' own (0.13.5): Blaze, Wildfire and Starfire.
        "felt_blaze" => (Color32::from_rgb(0xd8, 0x8a, 0x1a), Color32::from_rgb(0x4a, 0x22, 0x04)),
        "felt_wildfire" => (Color32::from_rgb(0x1a, 0xa8, 0x5a), Color32::from_rgb(0x04, 0x3a, 0x1c)),
        "felt_starfire" => (Color32::from_rgb(0x3a, 0x5a, 0xd8), Color32::from_rgb(0x0c, 0x14, 0x4c)),
        // The two that only come out of a prize box (0.16.29: they'd been left out of here, and were Classic Green).
        "felt_amethyst" => (Color32::from_rgb(0x86, 0x44, 0xd6), Color32::from_rgb(0x26, 0x0a, 0x4e)),
        "felt_blackgold" => (Color32::from_rgb(0x3a, 0x32, 0x24), Color32::from_rgb(0x0a, 0x08, 0x06)),
        // The store's (0.16.32). The last two aren't plain cloth: see `woven`.
        "felt_lagoon" => (Color32::from_rgb(0x1c, 0xa4, 0xb0), Color32::from_rgb(0x04, 0x2c, 0x40)),
        "felt_wine" => (Color32::from_rgb(0x7a, 0x1c, 0x4a), Color32::from_rgb(0x22, 0x05, 0x18)),
        "felt_velvet" => (Color32::from_rgb(0x32, 0x30, 0x8c), Color32::from_rgb(0x09, 0x07, 0x2a)),
        "felt_galaxy" => (Color32::from_rgb(0x34, 0x1e, 0x62), Color32::from_rgb(0x07, 0x05, 0x1a)),
        // Classic green (everyone starts with it).
        _ => (Color32::from_rgb(0x1f, 0x9a, 0x5c), Color32::from_rgb(0x06, 0x36, 0x20)),
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A small hash, for the cloth's grain.
fn hash(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Something soft and never the same twice, from 0 to 1: noise at three sizes, one on another.
fn cloud(x: f32, y: f32) -> f32 {
    let at = |x: f32, y: f32| {
        let (i, j) = (x.floor(), y.floor());
        let (u, v) = (smooth(x - i), smooth(y - j));
        let h = |a: f32, b: f32| hash((a as i32 + 9_000) as u32, (b as i32 + 9_000) as u32);
        let (top, foot) = (h(i, j) + (h(i + 1.0, j) - h(i, j)) * u, h(i, j + 1.0) + (h(i + 1.0, j + 1.0) - h(i, j + 1.0)) * u);
        top + (foot - top) * v
    };
    at(x, y) * 0.55 + at(x * 2.1 + 7.3, y * 2.1 + 1.7) * 0.30 + at(x * 4.3 + 3.1, y * 4.3 + 9.2) * 0.15
}

/// What's in the cloth besides its colour (`c`, there), `u` and `v` across and down it (-1 to 1), `edge` how far to the rail: velvet's pressed by the hands that
/// have been over it, and the night sky has what the night sky has.
fn woven(id: &str, c: Color32, u: f32, v: f32, edge: f32) -> Color32 {
    match id {
        "felt_velvet" => {
            let k = cloud(u * 5.0 + 0.9 * cloud(u * 3.0, v * 3.0), v * 2.7);
            // (Where the nap's turned to the light, it shines.)
            let shine = smooth((k - 0.42) * 3.2) * (1.0 - 0.65 * edge);
            mix(mix(c, Color32::BLACK, 0.20), Color32::from_rgb(0x9a, 0x9c, 0xff), 0.34 * shine)
        }
        "felt_galaxy" => {
            // The arm of it across the table, from corner to corner, with its dust.
            let arm = (-((v * 0.52 + u * 0.36 + 0.22 * (cloud(u * 2.4, v * 1.6) - 0.5)) / 0.26).powi(2)).exp();
            let (gas, dust) = (cloud(u * 4.6 + 2.0, v * 2.6), cloud(u * 7.0 + 5.0, v * 4.0 + 3.0));
            let lit = arm * (0.35 + 0.65 * gas) * (1.0 - 0.55 * smooth((dust - 0.52) * 4.0)) * (1.0 - 0.45 * edge);
            let c = mix(c, mix(Color32::from_rgb(0xe0, 0x4e, 0xb8), Color32::from_rgb(0x4c, 0x8a, 0xff), smooth((gas - 0.3) * 2.0)), 0.62 * lit);
            mix(c, Color32::from_rgb(0xff, 0xe6, 0xd2), 0.30 * smooth((lit - 0.55) * 2.4))
        }
        _ => c,
    }
}

/// The stars in the night sky's cloth: where (0 to 1), how big and how bright.
fn stars() -> impl Iterator<Item = (f32, f32, f32, f32)> {
    (0..150u32).map(|i| {
        let h = |k: u32| hash(i * 7 + k, i * 13 + 5 * k);
        let big = h(3).powi(5);
        (h(1), h(2), 0.55 + 1.5 * big, 0.35 + 0.65 * h(4))
    })
}

/// The cloth as a picture: lit in the middle, darker toward the rail, with a fine weave and
/// the room's mark printed on it.
pub fn cloth_image(id: &str) -> ColorImage {
    cloth_so_big(id, WHOLE)
}

/// How many points a cloth's picture is, and one that's to be had at once: what's in it can be told, without its weave or its stars.
const WHOLE: (usize, usize) = (768, 400);
const QUICK: (usize, usize) = (96, 50);

fn cloth_so_big(id: &str, (w, h): (usize, usize)) -> ColorImage {
    let fine = (w, h) == WHOLE;
    let (lit, dark) = cloth(id);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let u = x as f32 / (w - 1) as f32 * 2.0 - 1.0;
            let v = y as f32 / (h - 1) as f32 * 2.0 - 1.0;
            // The lamp is a little above the middle.
            let d = (u * u * 0.9 + (v + 0.18) * (v + 0.18) * 1.1).sqrt();
            let mut c = woven(id, mix(lit, dark, smooth(d * 0.95)), u, v, smooth(d * 0.95));
            if !fine {
                px.push(c);
                continue;
            }
            // Weave: fine diagonal threads, and grain.
            let thread = (((x + y) % 3) as f32 - 1.0) * 0.012 + (((x + 2 * h - y) % 4) as f32 - 1.5) * 0.008;
            let grain = (hash(x as u32, y as u32) - 0.5) * 0.07;
            let k = 1.0 + thread + grain;
            c = Color32::from_rgb((c.r() as f32 * k).clamp(0.0, 255.0) as u8, (c.g() as f32 * k).clamp(0.0, 255.0) as u8, (c.b() as f32 * k).clamp(0.0, 255.0) as u8);
            px.push(c);
        }
    }
    if fine && id == "felt_galaxy" {
        for (x, y, r, a) in stars() {
            let (cx, cy) = (x * w as f32, y * h as f32);
            for j in (cy - 3.0).max(0.0) as usize..((cy + 4.0) as usize).min(h) {
                for i in (cx - 3.0).max(0.0) as usize..((cx + 4.0) as usize).min(w) {
                    let k = a * (-((i as f32 - cx).powi(2) + (j as f32 - cy).powi(2)) / (r * r)).exp();
                    px[j * w + i] = mix(px[j * w + i], Color32::from_rgb(0xf6, 0xf2, 0xff), k);
                }
            }
        }
    }
    ColorImage::new([w, h], px)
}

/// A table's cloth, as it's drawn with. Its weave takes a while to make, and the store's two take several times that: it's made beside the drawing, and
/// what's drawn till it's there is the same cloth without its weave.
pub struct Cloth {
    pub id: String,
    pub tex: TextureHandle,
    coming: Option<mpsc::Receiver<ColorImage>>,
}

impl Cloth {
    pub fn new(ctx: &egui::Context, id: &str) -> Cloth {
        let (done, coming) = mpsc::channel();
        let (it, again) = (id.to_string(), ctx.clone());
        let making = std::thread::Builder::new().name("pyr-cloth".into()).spawn(move || {
            if done.send(cloth_image(&it)).is_ok() {
                again.request_repaint();
            }
        });
        // (No thread to be had: here, then.)
        let now = if making.is_ok() { cloth_so_big(id, QUICK) } else { cloth_image(id) };
        Cloth { id: id.into(), tex: ctx.load_texture(format!("poker-cloth-{id}"), now, TextureOptions::LINEAR), coming: making.is_ok().then_some(coming) }
    }

    /// The whole of it, once it's been made.
    pub fn come(&mut self) {
        if let Some(Ok(whole)) = self.coming.as_ref().map(|c| c.try_recv()) {
            self.tex.set(whole, TextureOptions::LINEAR);
            self.coming = None;
        }
    }
}

/// A point on a rounded oval (a superellipse) at angle `t`.
pub fn on_oval(c: Pos2, a: f32, b: f32, t: f32) -> Pos2 {
    let (cs, sn) = (t.cos(), t.sin());
    let e = 2.0 / 3.2;
    c + vec2(a * cs.signum() * cs.abs().powf(e), b * sn.signum() * sn.abs().powf(e))
}

/// How high the top of that oval is at `x` (its middle's height, past its ends).
pub fn top_at(c: Pos2, a: f32, b: f32, x: f32) -> f32 {
    c.y - b * (1.0 - ((x - c.x) / a).abs().min(1.0).powf(3.2)).powf(1.0 / 3.2)
}

/// How wide the table's rail is, for cloth `a` across the half.
pub fn rail(a: f32) -> f32 {
    (a * 0.075).clamp(22.0, 40.0)
}

const STEPS: usize = 160;

/// The room round the table: dark, with warm lamplight falling on the table's middle.
pub fn room(p: &Painter, r: Rect, center: Pos2, warm: Color32) {
    p.rect_filled(r, 0, Color32::from_rgb(0x0b, 0x0a, 0x0c));
    let mut m = Mesh::default();
    let rings = [(0.0, warm), (0.45, mix(warm, Color32::from_rgb(0x0b, 0x0a, 0x0c), 0.55)), (1.0, Color32::from_rgb(0x0b, 0x0a, 0x0c))];
    let ra = r.width() * 0.62;
    let rb = r.height() * 0.66;
    m.colored_vertex(center, rings[0].1);
    for (k, col) in &rings[1..] {
        for i in 0..STEPS {
            let t = i as f32 / STEPS as f32 * TAU;
            m.colored_vertex(center + vec2(t.cos() * ra * k, t.sin() * rb * k), *col);
        }
    }
    let ring = |n: usize, i: usize| (1 + n * STEPS + i % STEPS) as u32;
    for i in 0..STEPS {
        m.add_triangle(0, ring(0, i), ring(0, i + 1));
        m.add_triangle(ring(0, i), ring(1, i), ring(1, i + 1));
        m.add_triangle(ring(0, i), ring(1, i + 1), ring(0, i + 1));
    }
    p.with_clip_rect(r).add(Shape::mesh(m));
}

/// The lamp over the table on whatever's under it: the dark, clear about `center` and black out by the walls.
pub fn dusk(p: &Painter, r: Rect, center: Pos2) {
    let mut m = Mesh::default();
    let (ra, rb) = (r.width() * 0.70, r.height() * 0.86);
    let rings = [(0.0, 40u8), (0.45, 70), (0.72, 150), (1.0, 222)];
    for (k, dark) in rings {
        for i in 0..STEPS {
            let (y, x) = (i as f32 / STEPS as f32 * TAU).sin_cos();
            m.colored_vertex(center + vec2(x * ra * k, y * rb * k), Color32::from_black_alpha(dark));
        }
    }
    // (And past the last of them, to the corners.)
    for i in 0..STEPS {
        let (y, x) = (i as f32 / STEPS as f32 * TAU).sin_cos();
        m.colored_vertex(center + vec2(x * ra * 3.0, y * rb * 3.0), Color32::from_black_alpha(222));
    }
    for n in 0..rings.len() as u32 {
        for i in 0..STEPS as u32 {
            let j = (i + 1) % STEPS as u32;
            let (a, b) = (n * STEPS as u32, (n + 1) * STEPS as u32);
            m.add_triangle(a + i, b + i, b + j);
            m.add_triangle(a + i, b + j, a + j);
        }
    }
    p.with_clip_rect(r.intersect(p.clip_rect())).add(Shape::mesh(m));
}

/// A ring of the oval between two sizes, colored per point.
fn band(m: &mut Mesh, c: Pos2, (a0, b0): (f32, f32), (a1, b1): (f32, f32), col0: impl Fn(f32) -> Color32, col1: impl Fn(f32) -> Color32) {
    let base = m.vertices.len() as u32;
    for i in 0..STEPS {
        let t = i as f32 / STEPS as f32 * TAU;
        m.colored_vertex(on_oval(c, a0, b0, t), col0(t));
        m.colored_vertex(on_oval(c, a1, b1, t), col1(t));
    }
    for i in 0..STEPS as u32 {
        let j = (i + 1) % STEPS as u32;
        let (o0, i0, o1, i1) = (base + 2 * i, base + 2 * i + 1, base + 2 * j, base + 2 * j + 1);
        m.add_triangle(o0, i0, o1);
        m.add_triangle(i0, i1, o1);
    }
}

/// A ring of the oval laid on what's under it, both its edges let go over a pixel of the screen (`soft`: half of one). (Brass between a dark rail and dark cloth, cut
/// off hard, was a staircase all the way round the poker table.)
fn inlay(m: &mut Mesh, soft: f32, c: Pos2, (a0, b0): (f32, f32), (a1, b1): (f32, f32), col0: impl Fn(f32) -> Color32, col1: impl Fn(f32) -> Color32) {
    let soft = soft.min(0.4 * (a0 - a1).abs());
    let by = |(a, b): (f32, f32), far: f32| (a + far, b + far);
    let gone = |_: f32| Color32::TRANSPARENT;
    band(m, c, by((a0, b0), soft), by((a0, b0), -soft), gone, &col0);
    band(m, c, by((a0, b0), -soft), by((a1, b1), soft), &col0, &col1);
    band(m, c, by((a1, b1), soft), by((a1, b1), -soft), &col1, gone);
}

/// A little table with a cloth on it (a look to choose), `a` across the half and `b` down it.
pub fn little(p: &Painter, c: Pos2, a: f32, b: f32, id: &str) {
    let (lit, dark) = cloth(id);
    let light = |t: f32| 0.5 - 0.5 * t.sin();
    let ring = |f: f32| (a * (1.0 - f * b / a), b * (1.0 - f));
    let (leather, sheen, edge) = (Color32::from_rgb(0x30, 0x20, 0x19), Color32::from_rgb(0x9a, 0x76, 0x5e), Color32::from_rgb(0x0c, 0x08, 0x07));
    let mut m = Mesh::default();
    let soft = crate::casino::look::soft(p);
    band(&mut m, c + vec2(0.0, 5.0), (a + 7.0, b + 7.0), (a - 4.0, b - 4.0), |_| Color32::TRANSPARENT, |_| Color32::from_black_alpha(170));
    // The cloth, lit a little above its middle, out to under the brass.
    let lamp = c - vec2(0.0, b * 0.14);
    let first = m.vertices.len() as u32;
    m.colored_vertex(lamp, mix(lit, Color32::WHITE, 0.10));
    let (ca, cb) = ring(0.29);
    let under = ring(0.265);
    for i in 0..STEPS {
        let q = on_oval(c, under.0, under.1, i as f32 / STEPS as f32 * TAU);
        m.colored_vertex(lamp + (q - lamp) * 0.55, mix(lit, dark, 0.35));
        m.colored_vertex(q, mix(lit, dark, 0.92));
    }
    for i in 0..STEPS as u32 {
        let j = (i + 1) % STEPS as u32;
        let (a0, a1, b0, b1) = (first + 1 + 2 * i, first + 2 + 2 * i, first + 1 + 2 * j, first + 2 + 2 * j);
        m.add_triangle(first, a0, b0);
        m.add_triangle(a0, a1, b1);
        m.add_triangle(a0, b1, b0);
    }
    // The rail round it, and the brass between them.
    band(&mut m, c, (a + soft, b + soft), (a - soft, b - soft), |_| Color32::TRANSPARENT, |_| edge);
    band(&mut m, c, (a - soft, b - soft), ring(0.11), |_| edge, move |t| mix(leather, sheen, light(t)));
    band(&mut m, c, ring(0.11), ring(0.25), move |t| mix(leather, sheen, light(t)), |_| edge);
    let brass = if id == "felt_blackgold" { Color32::from_rgb(0xff, 0xd0, 0x62) } else { Color32::from_rgb(0xe8, 0xc0, 0x6a) };
    let low = Color32::from_rgb(0x6a, 0x4a, 0x1e);
    inlay(&mut m, soft, c, ring(0.24), ring(0.29), move |t| mix(low, brass, 0.25 + 0.75 * light(t)), move |t| mix(low, brass, 0.6 * light(t)));
    p.add(Shape::mesh(m));
    // (What's in it that isn't its colour.)
    let on = |x: f32, y: f32| pos2(c.x + x * ca * 0.86, c.y + y * cb * 0.86);
    if id == "felt_galaxy" {
        let mut m = Mesh::default();
        const N: u32 = 18;
        for i in 0..=N {
            let x = i as f32 / N as f32 * 1.7 - 0.85;
            let (y, k) = (-0.62 * x, (1.0 - (x / 0.85).powi(2)).max(0.0));
            let col = mix(Color32::from_rgb(0xe0, 0x5e, 0xc8), Color32::from_rgb(0x5c, 0x96, 0xff), (x + 0.85) / 1.7);
            for (o, a) in [(-0.36, 0.0), (0.0, 0.62), (0.36, 0.0)] {
                m.colored_vertex(on(x, y + o), col.gamma_multiply(a * k));
            }
            if i > 0 {
                let b = 3 * (i - 1);
                for k in 0..2 {
                    m.add_triangle(b + k, b + k + 1, b + k + 3);
                    m.add_triangle(b + k + 1, b + k + 4, b + k + 3);
                }
            }
        }
        p.add(Shape::mesh(m));
        for (x, y, r, k) in stars().take(46) {
            let (x, y) = (x * 2.0 - 1.0, y * 2.0 - 1.0);
            if x * x + y * y < 0.92 {
                p.circle_filled(on(x, y), 0.30 * r * a / 58.0 + 0.25, Color32::from_white_alpha((255.0 * k) as u8));
            }
        }
    } else if id == "felt_velvet" {
        for (x, y, r) in [(-0.42f32, -0.18f32, 0.34f32), (0.30, 0.10, 0.40), (-0.05, 0.42, 0.26), (0.56, -0.36, 0.22)] {
            crate::casino::radial(p, on(x, y), r * ca, Color32::from_rgba_unmultiplied(0x9a, 0x9c, 0xff, 60), Color32::TRANSPARENT);
        }
    }
    // The line where the bets go.
    let ink = if id == "felt_blackgold" { Color32::from_rgba_unmultiplied(0xff, 0xd0, 0x62, 120) } else { Color32::from_white_alpha(56) };
    p.add(Shape::line((0..=STEPS).map(|i| on_oval(c, ca * 0.70, cb * 0.62, i as f32 / STEPS as f32 * TAU)).collect(), Stroke::new(1.0f32, ink)));
}

/// The table's far side from close to, as somebody stands at it: the rail across `r`, `wide` of it (its top at `r`'s own where `cx` is, a little nearer to
/// either side of that), the brass along it, and the cloth (`tex`) before it, lit about `cx`. It thins out to nothing at the sides and the foot.
pub fn ledge(p: &Painter, r: Rect, cx: f32, wide: f32, tex: &TextureHandle) {
    const N: usize = 56;
    let half = (cx - r.left()).max(r.right() - cx).max(1.0);
    let x = |i: usize| r.left() + r.width() * i as f32 / N as f32;
    let bow = |x: f32| 10.0 * ((x - cx) / half).powi(2);
    let near = |x: f32| (-((x - cx) / (0.66 * half)).powi(2)).exp();
    let there = |x: f32| smooth((x - r.left()) / 34.0) * smooth((r.right() - x) / 34.0);
    let strip = |m: &mut Mesh, (y0, y1): (f32, f32), c0: &dyn Fn(f32) -> Color32, c1: &dyn Fn(f32) -> Color32| {
        let base = m.vertices.len() as u32;
        for i in 0..=N {
            let x = x(i);
            m.colored_vertex(pos2(x, r.top() + bow(x) + y0), c0(x).gamma_multiply(there(x)));
            m.colored_vertex(pos2(x, r.top() + bow(x) + y1), c1(x).gamma_multiply(there(x)));
            if i < N {
                let k = base + 2 * i as u32;
                m.add_triangle(k, k + 1, k + 2);
                m.add_triangle(k + 1, k + 3, k + 2);
            }
        }
    };
    // The cloth: its own weave, its lit part under whoever's there, the rail's shadow along the top of it.
    let soft = crate::casino::look::soft(p);
    let (top, foot) = (wide + 2.0, r.height());
    const DOWN: usize = 12;
    let mut m = Mesh::with_texture(tex.id());
    for j in 0..=DOWN {
        let v = j as f32 / DOWN as f32;
        for i in 0..=N {
            let x = x(i);
            let shade = 0.42 + 0.58 * smooth((v * (foot - top)) / 22.0);
            let k = (0.34 + 0.86 * near(x)) * shade;
            let g = (255.0 * k).min(255.0) as u8;
            let c = Color32::from_rgb(g, g, g).gamma_multiply(there(x) * smooth((1.0 - v) / 0.42));
            m.vertices.push(Vertex { pos: pos2(x, r.top() + bow(x) + top + v * (foot - top)), uv: pos2(0.5 + (x - cx) / 1000.0, 0.27 + 0.20 * v), color: c });
            if i < N && j < DOWN {
                let a = (j * (N + 1) + i) as u32;
                let b = a + N as u32 + 1;
                m.add_triangle(a, a + 1, b);
                m.add_triangle(a + 1, b + 1, b);
            }
        }
    }
    p.add(Shape::mesh(m));
    // The rail: as the table's, padded leather lit from over it.
    let (leather, sheen, dark) = (Color32::from_rgb(0x2a, 0x1c, 0x16), Color32::from_rgb(0x92, 0x6c, 0x54), Color32::from_rgb(0x0c, 0x08, 0x07));
    let lit = |k: f32| move |x: f32| mix(dark, mix(leather, sheen, k), 0.30 + 0.70 * near(x));
    let edge = |_: f32| dark;
    let mut m = Mesh::default();
    let gone = |_: f32| Color32::TRANSPARENT;
    strip(&mut m, (-7.0, 0.0), &gone, &|_| Color32::from_black_alpha(120));
    strip(&mut m, (-soft, soft), &gone, &edge);
    strip(&mut m, (soft, 0.10 * wide), &edge, &lit(0.30));
    strip(&mut m, (0.10 * wide, 0.36 * wide), &lit(0.30), &lit(1.0));
    strip(&mut m, (0.36 * wide, 0.74 * wide), &lit(1.0), &lit(0.30));
    strip(&mut m, (0.74 * wide, wide), &lit(0.30), &edge);
    let (low, high) = (Color32::from_rgb(0x6a, 0x4a, 0x1e), Color32::from_rgb(0xff, 0xdc, 0x8c));
    let (over, middle, under) = (|x: f32| mix(low, high, 0.15 + 0.85 * near(x)), |x: f32| mix(low, high, 0.10 + 0.75 * near(x)), |x: f32| mix(dark, low, 0.3 + 0.7 * near(x)));
    strip(&mut m, (wide - 0.5 - soft, wide - 0.5 + soft), &gone, &over);
    strip(&mut m, (wide - 0.5 + soft, wide + 1.2), &over, &middle);
    strip(&mut m, (wide + 1.2, wide + 3.4 - soft), &middle, &under);
    strip(&mut m, (wide + 3.4 - soft, wide + 3.4 + soft), &under, &gone);
    p.add(Shape::mesh(m));
    // Its stitches.
    let mut at = r.left() + 8.0;
    while at < r.right() - 8.0 {
        let c = Color32::from_rgb(0xe8, 0xd2, 0xb0).gamma_multiply(0.24 * there(at) * (0.3 + 0.7 * near(at)));
        p.line_segment([pos2(at, r.top() + bow(at) + 0.17 * wide), pos2(at + 6.0, r.top() + bow(at + 6.0) + 0.17 * wide)], Stroke::new(1.0f32, c));
        at += 11.0;
    }
}

/// How far in from the rail the brass reaches: the cloth's own edge.
const BRASS: f32 = 4.0;

/// The table: its shadow, the cloth (`tex`), the rail, the trim over where they meet, and the line where bets go.
pub fn table(p: &Painter, c: Pos2, a: f32, b: f32, tex: &TextureHandle) {
    let rail = rail(a);
    // A soft shadow on the floor.
    let mut m = Mesh::default();
    band(&mut m, c + vec2(0.0, 18.0), (a + rail + 34.0, b + rail + 38.0), (a + rail - 4.0, b + rail - 2.0), |_| Color32::TRANSPARENT, |_| Color32::from_black_alpha(170));
    p.add(Shape::mesh(m));
    let mut fill = Mesh::default();
    fill.colored_vertex(c + vec2(0.0, 18.0), Color32::from_black_alpha(170));
    let base = fill.vertices.len() as u32;
    for i in 0..STEPS {
        let t = i as f32 / STEPS as f32 * TAU;
        fill.colored_vertex(on_oval(c + vec2(0.0, 18.0), a + rail - 4.0, b + rail - 2.0, t), Color32::from_black_alpha(170));
    }
    for i in 0..STEPS as u32 {
        fill.add_triangle(0, base + i, base + (i + 1) % STEPS as u32);
    }
    p.add(Shape::mesh(fill));

    // The cloth, out to under the brass, and the rail's shadow on it.
    let soft = crate::casino::look::soft(p);
    let (ca, cb) = (a - BRASS, b - BRASS);
    let mut m = Mesh::with_texture(tex.id());
    m.vertices.push(Vertex { pos: c, uv: pos2(0.5, 0.5), color: Color32::WHITE });
    for i in 0..STEPS {
        let t = i as f32 / STEPS as f32 * TAU;
        let q = on_oval(c, ca + 2.0, cb + 2.0, t);
        let uv = pos2(0.5 + (q.x - c.x) / ca * 0.5, 0.5 + (q.y - c.y) / cb * 0.5);
        m.vertices.push(Vertex { pos: q, uv, color: Color32::WHITE });
    }
    for i in 0..STEPS as u32 {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % STEPS as u32);
    }
    p.add(Shape::mesh(m));
    let mut m = Mesh::default();
    let shade = |_: f32| Color32::from_black_alpha(110);
    band(&mut m, c, (ca + 2.0, cb + 2.0), (ca, cb), shade, shade);
    band(&mut m, c, (ca, cb), (ca - 26.0, cb - 22.0), shade, |_| Color32::TRANSPARENT);
    p.add(Shape::mesh(m));

    // The rail: padded leather, rounded in section (dark at both edges, a sheen along the
    // top), lit from above (the far side catches more light).
    let light = |t: f32| 0.55 + 0.45 * (-t.sin()).max(0.0) - 0.25 * t.sin().max(0.0);
    let leather = Color32::from_rgb(0x2a, 0x1c, 0x16);
    let sheen = Color32::from_rgb(0x7a, 0x5a, 0x48);
    let edge_dark = Color32::from_rgb(0x0c, 0x08, 0x07);
    let lit = |k: f32, t: f32| mix(edge_dark, mix(leather, sheen, k), light(t));
    let mut m = Mesh::default();
    let ring = |f: f32| (a + rail * f, b + rail * f);
    band(&mut m, c, (a + rail + soft, b + rail + soft), (a + rail - soft, b + rail - soft), |_| Color32::TRANSPARENT, |_| edge_dark);
    band(&mut m, c, (a + rail - soft, b + rail - soft), ring(0.82), |_| edge_dark, move |t| lit(0.25, t));
    band(&mut m, c, ring(0.82), ring(0.55), move |t| lit(0.25, t), move |t| lit(0.95, t));
    band(&mut m, c, ring(0.55), ring(0.2), move |t| lit(0.95, t), move |t| lit(0.35, t));
    band(&mut m, c, ring(0.2), ring(0.0), move |t| lit(0.35, t), |_| edge_dark);
    p.add(Shape::mesh(m));
    // Stitches along the rail.
    let stitch = Color32::from_rgba_unmultiplied(0xe8, 0xd2, 0xb0, 34);
    for i in 0..STEPS {
        if i % 2 == 0 {
            let t0 = i as f32 / STEPS as f32 * TAU;
            let t1 = (i as f32 + 0.6) / STEPS as f32 * TAU;
            p.line_segment([on_oval(c, a + rail * 0.86, b + rail * 0.86, t0), on_oval(c, a + rail * 0.86, b + rail * 0.86, t1)], Stroke::new(1.0f32, stitch));
        }
    }

    // Brass trim, over where the rail and the cloth meet.
    let mut m = Mesh::default();
    let brass_lo = Color32::from_rgb(0x6a, 0x4a, 0x1e);
    let brass_hi = Color32::from_rgb(0xe8, 0xc0, 0x6a);
    inlay(&mut m, soft, c, (a + 1.0, b + 1.0), (ca, cb), move |t| mix(brass_lo, brass_hi, light(t) * 0.9), move |t| mix(brass_lo, brass_hi, light(t) * 0.5));
    p.add(Shape::mesh(m));

    // The line where bets go, printed on the cloth.
    let ink = Color32::from_white_alpha(30);
    let mut pts: Vec<Pos2> = (0..=STEPS).map(|i| on_oval(c, ca * 0.74, cb * 0.68, i as f32 / STEPS as f32 * TAU)).collect();
    pts.dedup();
    p.add(Shape::line(pts, Stroke::new(1.5f32, ink)));
}

/// The room's print on the cloth, about `c` and no more than `high`: its mark (see `mark`), its name spaced out as a casino's is, and what's played. Where it
/// is. (0.16.29: one over the other they were half under my own cards and the dealer's button.)
pub fn print(p: &Painter, c: Pos2, high: f32, name: &str, rules: &str) -> egui::Rect {
    let k = (high / 34.0).clamp(0.6, 1.25);
    let spaced: String = name.chars().map(|ch| if ch == ' ' { "\u{2003}".to_string() } else { format!("{ch}\u{200A}") }).collect();
    let name = p.layout_no_wrap(spaced.trim_end().to_string(), crate::theme::bold_font(14.0 * k), Color32::from_white_alpha(46));
    let rules = p.layout_no_wrap(rules.to_string(), crate::theme::font(12.0 * k), Color32::from_white_alpha(50));
    let (mark, gap) = (32.0 * k, 9.0 * k);
    let words = name.size().x.max(rules.size().x);
    let at = egui::Rect::from_center_size(c, vec2(mark + gap + words, 32.0 * k));
    super::mark::paint(p, pos2(at.left() + mark / 2.0, c.y), mark, Color32::from_white_alpha(44));
    let x = at.left() + mark + gap;
    p.galley(pos2(x, c.y - 8.0 * k - name.size().y / 2.0), name, Color32::WHITE);
    p.galley(pos2(x, c.y + 8.5 * k - rules.size().y / 2.0), rules, Color32::WHITE);
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every felt there is to have looks like itself: one that only a prize box gives was the same green as the one everybody has.
    #[test]
    fn every_felt_and_every_frame_is_its_own() {
        use pyr_poker::progress::{COSMETICS, Kind};
        let felts: Vec<_> = COSMETICS.iter().filter(|c| c.kind == Kind::Felt).map(|c| (c.id, cloth(c.id))).collect();
        let frames: Vec<_> = COSMETICS.iter().filter(|c| c.kind == Kind::Frame && c.id != "frame_none").map(|c| (c.id, super::super::table::frame_color(c.id).unwrap_or_else(|| panic!("{} has no colour", c.id)))).collect();
        assert!(felts.len() >= 10 && frames.len() >= 15);
        for i in 0..felts.len() {
            assert!((0..i).all(|j| felts[i].1 != felts[j].1), "{} looks like another", felts[i].0);
        }
        for i in 0..frames.len() {
            assert!((0..i).all(|j| frames[i].1 != frames[j].1 || frames[i].0.starts_with("tier") != frames[j].0.starts_with("tier")), "{} looks like another", frames[i].0);
        }
    }

    /// The two that aren't plain cloth: what's in them can be seen, it's never so light that a chip or a word's lost on it, and it goes dark at the rail as
    /// the others do.
    #[test]
    fn what_is_woven_in_can_be_seen() {
        let lum = |c: Color32| 0.3 * c.r() as f32 + 0.59 * c.g() as f32 + 0.11 * c.b() as f32;
        for (id, spread) in [("felt_velvet", 9.0), ("felt_galaxy", 12.0), ("", 0.0)] {
            let img = cloth_image(id);
            let mid: Vec<f32> = (120..280).step_by(4).flat_map(|y| (200..568).step_by(4).map(move |x| (x, y))).map(|(x, y)| lum(img.pixels[y * img.size[0] + x])).collect();
            let mean = mid.iter().sum::<f32>() / mid.len() as f32;
            let off = (mid.iter().map(|l| (l - mean).powi(2)).sum::<f32>() / mid.len() as f32).sqrt();
            assert!(off >= spread, "{id}: {off} about {mean}");
            assert!(mean < 125.0, "{id}: too light, {mean}");
            let rail = (0..768).step_by(8).map(|x| lum(img.pixels[2 * 768 + x])).sum::<f32>() / 96.0;
            assert!(rail < 0.75 * mean, "{id}: {rail} at the rail, {mean} in the middle");
        }
    }

    /// What's drawn at once is the cloth that's coming: as light and of the same colour, all over it. And it's little work: not a tenth of the whole.
    #[test]
    fn the_quick_cloth_is_the_whole_one() {
        for id in ["", "felt_blackgold", "felt_velvet", "felt_galaxy"] {
            let (quick, whole) = (cloth_so_big(id, QUICK), cloth_image(id));
            assert!(quick.pixels.len() * 10 < whole.pixels.len());
            let mean = |img: &ColorImage, x0: f32, y0: f32| {
                let [w, h] = img.size;
                let at = |k: f32, n: usize| (k * n as f32) as usize;
                let mut sum = [0.0f32; 3];
                let mut n = 0.0;
                for y in at(y0, h)..at(y0 + 0.25, h) {
                    for x in at(x0, w)..at(x0 + 0.25, w) {
                        let c = img.pixels[y * w + x];
                        sum = [sum[0] + c.r() as f32, sum[1] + c.g() as f32, sum[2] + c.b() as f32];
                        n += 1.0;
                    }
                }
                sum.map(|s| s / n)
            };
            for (x, y) in (0..4).flat_map(|y| (0..4).map(move |x| (x as f32 / 4.0, y as f32 / 4.0))) {
                let (a, b) = (mean(&quick, x, y), mean(&whole, x, y));
                assert!((0..3).all(|k| (a[k] - b[k]).abs() < 6.0), "{id} at {x}, {y}: {a:?}, and then {b:?}");
            }
        }
    }

    /// It's there at once, and whole a moment later.
    #[test]
    fn a_cloth_comes_whole() {
        let ctx = egui::Context::default();
        let mut c = Cloth::new(&ctx, "felt_velvet");
        assert_eq!(c.tex.size(), [QUICK.0, QUICK.1]);
        let since = std::time::Instant::now();
        while c.coming.is_some() && since.elapsed().as_secs() < 20 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            c.come();
        }
        assert_eq!(c.tex.size(), [WHOLE.0, WHOLE.1]);
    }

    /// What a graphics card makes of the meshes `draw` draws, in red, `w` by `h`: it looks at the middle of each pixel, so a mesh has no soft edges but its own.
    /// (What's textured is black here.)
    fn seen(w: usize, h: usize, draw: impl Fn(&Painter, &TextureHandle)) -> Vec<f32> {
        fn meshes(s: &Shape, all: &mut Vec<std::sync::Arc<Mesh>>) {
            match s {
                Shape::Mesh(m) => all.push(m.clone()),
                Shape::Vec(v) => v.iter().for_each(|s| meshes(s, all)),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32))), ..Default::default() };
        let out = ctx.run(input, |ctx| {
            let tex = ctx.load_texture("cloth", ColorImage::filled([4, 4], Color32::WHITE), TextureOptions::LINEAR);
            draw(&ctx.layer_painter(egui::LayerId::background()), &tex);
        });
        let mut all = Vec::new();
        out.shapes.iter().for_each(|s| meshes(&s.shape, &mut all));
        assert!(!all.is_empty());
        let mut red = vec![0.0f32; w * h];
        for m in all {
            let bare = m.texture_id != egui::TextureId::default();
            for t in m.indices.chunks(3) {
                let v = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
                let side = |a: Pos2, b: Pos2, q: Pos2| (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x);
                let whole = side(v[0].pos, v[1].pos, v[2].pos);
                if whole.abs() < 1e-6 {
                    continue;
                }
                let span = |f: fn(Pos2) -> f32, most: usize| {
                    let all = [f(v[0].pos), f(v[1].pos), f(v[2].pos)];
                    (all.iter().fold(f32::MAX, |a, b| a.min(*b)).floor().max(0.0) as usize, (all.iter().fold(0.0f32, |a, b| a.max(*b)).ceil().max(0.0) as usize).min(most))
                };
                let ((x0, x1), (y0, y1)) = (span(|q| q.x, w), span(|q| q.y, h));
                for y in y0..y1 {
                    for x in x0..x1 {
                        let q = pos2(x as f32 + 0.5, y as f32 + 0.5);
                        let k = [side(v[1].pos, v[2].pos, q) / whole, side(v[2].pos, v[0].pos, q) / whole, side(v[0].pos, v[1].pos, q) / whole];
                        if k.iter().any(|k| *k < 0.0) {
                            continue;
                        }
                        let of = |f: fn(Color32) -> u8| (0..3).map(|i| k[i] * f(v[i].color) as f32 / 255.0).sum::<f32>();
                        let (r, a) = (if bare { 0.0 } else { of(|c| c.r()) }, of(|c| c.a()));
                        red[y * w + x] = r + red[y * w + x] * (1.0 - a);
                    }
                }
            }
        }
        red
    }

    /// The gold round the cloth is a line, not a staircase (Dec 29: both its edges were one, on the poker table, on the New table card's little one and along Take
    /// a seat's rail). Going along it a pixel at a time, how much gold there is changes a little at a time: at a step a whole pixel of it came or went.
    #[test]
    fn the_gold_rim_has_no_stairs() {
        let check = |what: &str, red: &[f32], w: usize, along: std::ops::Range<usize>, near: usize, at: &dyn Fn(f32) -> f32| {
            let much: Vec<f32> = along
                .map(|x| {
                    let y = at(x as f32 + 0.5);
                    (0..=2 * near).map(|i| red[(y as usize + i - near) * w + x]).sum()
                })
                .collect();
            let most = much.iter().fold(0.0f32, |a, b| a.max(*b));
            let step = much.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
            assert!(most > 1.2, "{what}: there's gold ({most})");
            assert!(step < 0.34, "{what}: {step} of a pixel of gold at once");
        };
        let on = |c: Pos2, a: f32, b: f32| move |x: f32| c.y - b * (1.0 - ((x - c.x).abs() / a).powf(3.2)).powf(1.0 / 3.2);
        let c = pos2(400.3, 230.4);
        let red = seen(800, 460, |p, tex| table(p, c, 330.0, 170.0, tex));
        check("the table", &red, 800, 160..640, 6, &on(c, 328.5, 168.5));
        let c = pos2(150.2, 80.6);
        let red = seen(300, 160, |p, _| little(p, c, 126.0, 48.0, ""));
        check("the little one", &red, 300, 60..240, 3, &on(c, 126.0 - 0.265 * 48.0, 48.0 - 0.265 * 48.0));
        let red = seen(420, 130, |p, tex| ledge(p, Rect::from_min_size(pos2(0.0, 10.0), vec2(420.0, 110.0)), 250.0, 24.0, tex));
        check("Take a seat", &red, 420, 50..370, 4, &|x| 10.0 + 10.0 * ((x - 250.0) / 250.0f32).powi(2) + 25.4);
    }

    #[test]
    fn cloth_is_lit_in_the_middle() {
        let img = cloth_image("");
        let at = |x: usize, y: usize| {
            let c = img.pixels[y * img.size[0] + x];
            c.r() as u32 + c.g() as u32 + c.b() as u32
        };
        let mid: u32 = (0..20).map(|i| at(380 + i, 160)).sum();
        let edge: u32 = (0..20).map(|i| at(5 + i, 200)).sum();
        assert!(mid > edge * 2, "{mid} {edge}");
    }
}
