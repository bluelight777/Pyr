//! What Pyr Casino's made of (0.16.30). Blue, Dec 24, of the lobby: "this looks cheap, please improve the graphics on
//! Pyr Casino"; and of the Games button and the menu it opens: "for whatever reason this button pleases me, please work
//! that into the new design". So every page is made as that menu is: warm dark lacquer lit by an ember from one corner, a
//! thin gold line round it, tall gold lettering, a colour for each kind of game, and real art. All of it in the casino's
//! own colours, whatever skin Pyr wears.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::hash::Hash;
use std::sync::atomic::{AtomicU32, Ordering};

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Vec2, pos2, vec2};

use super::{col, mix};
use crate::theme;

/// The lacquer, down a panel: the Games menu's own.
pub const TOP: Color32 = Color32::from_rgb(38, 20, 17);
pub const FOOT: Color32 = Color32::from_rgb(13, 8, 10);
/// Words on gold.
pub const INK: Color32 = Color32::from_rgb(0x2a, 0x10, 0x04);
/// How round a panel's corners are.
pub const ROUND: f32 = 16.0;

// ---- The light ----

/// Where the light over the casino is, across the window: one light, that everything metal answers. (Blue, Dec 24, of a medal
/// and two plates: "if these are metallic why aren't they shining".)
static LIGHT: AtomicU32 = AtomicU32::new(0);

pub fn light() -> f32 {
    f32::from_bits(LIGHT.load(Ordering::Relaxed))
}

/// Moves it on: it drifts from one side of `page` to the other by itself, and comes after the mouse while that's moving.
pub fn move_light(ctx: &egui::Context, page: Rect) {
    let (t, dt, mouse) = ctx.input(|i| (i.time, i.stable_dt.min(0.1), (i.pointer.time_since_last_movement() < 2.5).then(|| i.pointer.latest_pos()).flatten()));
    let drift = page.left() + page.width() * (0.5 + 0.46 * (t * 0.37).sin() as f32);
    let (to, quick) = mouse.filter(|m| page.contains(*m)).map_or((drift, 0.9), |m| (m.x, 5.0));
    let was = light();
    let was = if page.x_range().contains(was) { was } else { drift };
    LIGHT.store((was + (to - was) * (1.0 - (-dt * quick).exp())).to_bits(), Ordering::Relaxed);
}

/// How brightly a streak `wide` across shows `far` from its middle.
fn streak(far: f32, wide: f32) -> f32 {
    (-(far / wide).powi(2)).exp()
}

/// The light on a piece of metal in `r`, a fraction across and down it: a hard streak, a softer one round it, and a thin one
/// beside them, all leaning a little (0 to 1).
pub fn sheen(r: Rect, x: f32, y: f32) -> f32 {
    // (A small piece is crossed by it in the time a big one is: it's a good way off.)
    let at = 0.5 + (light() - r.center().x) / (r.width() * 0.5 + 190.0);
    let far = x + (0.5 - y) * 0.30 * (r.height() / r.width()).min(1.0).max(0.25) - at;
    (0.95 * streak(far, 0.055) + 0.42 * streak(far, 0.19) + 0.45 * streak(far - 0.15, 0.022)).min(1.0)
}

/// Four thin points of light, `k` bright: where an edge catches it.
pub fn glint(p: &Painter, at: Pos2, size: f32, k: f32) {
    if k <= 0.02 {
        return;
    }
    let white = |a: f32| { let v = (255.0 * a * k.min(1.0)) as u8; Color32::from_rgba_premultiplied(v, (v as f32 * 0.98) as u8, (v as f32 * 0.90) as u8, 0) };
    let long = size * (0.55 + 0.45 * k.min(1.0));
    for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
        let mut m = egui::Mesh::default();
        let n = d.rot90() * (size * 0.085);
        for (q, a) in [(at, 1.0), (at + d * long, 0.0), (at + n, 0.25), (at - d * long, 0.0), (at - n, 0.25)] {
            m.colored_vertex(q, white(a));
        }
        for (a, b) in [(1, 2), (2, 3), (3, 4), (4, 1)] {
            m.add_triangle(0, a, b);
        }
        p.add(Shape::mesh(m));
    }
    super::radial(p, at, size * 0.42, white(0.75), Color32::TRANSPARENT);
}

/// `c` with `k` of `light` added to it.
pub fn add(c: Color32, light: Color32, k: f32) -> Color32 {
    let l = |a: u8, b: u8| (a as f32 + b as f32 * k).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_premultiplied(l(c.r(), light.r()), l(c.g(), light.g()), l(c.b(), light.b()), c.a())
}

/// Between a list of colours, each at its place from 0 to 1.
pub fn along(stops: &[(f32, Color32)], at: f32) -> Color32 {
    let (first, last) = (stops[0], stops[stops.len() - 1]);
    if at <= first.0 {
        return first.1;
    }
    for w in stops.windows(2) {
        if at <= w[1].0 {
            return mix(w[0].1, w[1].1, (at - w[0].0) / (w[1].0 - w[0].0).max(1e-4));
        }
    }
    last.1
}

/// `r`, its corners rounded by `round`, each place in it in the colour `c` gives it (how far across and down it is, 0 to
/// 1), worked out at `cols` places across and as many down as its shape needs.
pub fn fill(p: &Painter, r: Rect, round: f32, cols: usize, c: impl Fn(f32, f32) -> Color32) {
    p.add(Shape::mesh(filled(r, round, cols, c)));
}

fn filled(r: Rect, round: f32, cols: usize, c: impl Fn(f32, f32) -> Color32) -> egui::Mesh {
    const BEND: usize = 7;
    let round = round.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let cols = cols.max(1);
    // Its rows: close together where the corners bend, spread out between them.
    let mut rows: Vec<(f32, f32)> = Vec::with_capacity(2 * BEND + 16);
    let bend = |i: usize| (i as f32 / BEND as f32 * FRAC_PI_2).sin_cos();
    for i in 0..=BEND {
        let (s, k) = bend(i);
        rows.push((r.top() + round * (1.0 - k), round * (1.0 - s)));
    }
    let middle = r.height() - 2.0 * round;
    // (Something low, a plate or a button, has its whole shape in a few points: a row for each two and a half of them.)
    let steps = if r.height() < 64.0 { (middle / 2.5).ceil().clamp(1.0, 24.0) } else { (middle / 22.0).ceil().clamp(1.0, 14.0) } as usize;
    rows.extend((1..steps).map(|i| (r.top() + round + middle * i as f32 / steps as f32, 0.0)));
    for i in (0..=BEND).rev() {
        let (s, k) = bend(i);
        rows.push((r.bottom() - round * (1.0 - k), round * (1.0 - s)));
    }
    let mut m = egui::Mesh::default();
    let (w, h) = (r.width().max(1.0), r.height().max(1.0));
    for (n, (y, inset)) in rows.iter().enumerate() {
        for i in 0..=cols {
            let x = egui::lerp(r.left() + inset..=r.right() - inset, i as f32 / cols as f32);
            m.colored_vertex(pos2(x, *y), c((x - r.left()) / w, (y - r.top()) / h));
        }
        if n > 0 {
            let across = cols as u32 + 1;
            let (a, b) = ((n as u32 - 1) * across, n as u32 * across);
            for i in 0..cols as u32 {
                m.add_triangle(a + i, a + i + 1, b + i);
                m.add_triangle(a + i + 1, b + i + 1, b + i);
            }
        }
    }
    m
}

/// The way round `r`, its corners rounded by `round`: each place on it, which way is out, and how far round it is (0 to 1),
/// clockwise from the left end of its top.
fn round_trip(r: Rect, round: f32) -> Vec<(Pos2, Vec2, f32)> {
    const BEND: usize = 8;
    let round = round.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let mut way: Vec<(Pos2, Vec2)> = Vec::new();
    let (l, t, b, rt) = (r.left(), r.top(), r.bottom(), r.right());
    // (Each side, then the corner it ends at.)
    let sides = [
        (pos2(l + round, t), pos2(rt - round, t), vec2(0.0, -1.0), pos2(rt - round, t + round), -FRAC_PI_2),
        (pos2(rt, t + round), pos2(rt, b - round), vec2(1.0, 0.0), pos2(rt - round, b - round), 0.0),
        (pos2(rt - round, b), pos2(l + round, b), vec2(0.0, 1.0), pos2(l + round, b - round), FRAC_PI_2),
        (pos2(l, b - round), pos2(l, t + round), vec2(-1.0, 0.0), pos2(l + round, t + round), 2.0 * FRAC_PI_2),
    ];
    for (from, to, out, middle, a0) in sides {
        let n = ((to - from).length() / 16.0).ceil().clamp(1.0, 64.0) as usize;
        way.extend((0..n).map(|i| (from + (to - from) * (i as f32 / n as f32), out)));
        for i in 0..BEND {
            let (s, c) = (a0 + i as f32 / BEND as f32 * FRAC_PI_2).sin_cos();
            way.push((middle + vec2(c, s) * round, vec2(c, s)));
        }
    }
    let mut gone = 0.0;
    let mut long = vec![0.0];
    for i in 1..=way.len() {
        gone += (way[i % way.len()].0 - way[i - 1].0).length();
        long.push(gone);
    }
    let mut out: Vec<(Pos2, Vec2, f32)> = way.iter().zip(&long).map(|((at, o), d)| (*at, *o, d / gone.max(1.0))).collect();
    out.push((way[0].0, way[0].1, 1.0));
    out
}

/// A line `width` thick along the inside of `r`'s edge, its corners rounded by `round`, each place on it in the colour `c`
/// gives it (which way is out there, and how far round it is).
pub fn rim(p: &Painter, r: Rect, round: f32, width: f32, c: impl Fn(Pos2, Vec2, f32) -> Color32) {
    let soft = 0.75 / p.ctx().pixels_per_point().max(0.5);
    let mut m = egui::Mesh::default();
    for (i, (at, out, s)) in round_trip(r, round).into_iter().enumerate() {
        let col = c(at, out, s);
        for (off, col) in [(soft, Color32::TRANSPARENT), (0.0, col), (-width, col), (-width - soft, Color32::TRANSPARENT)] {
            m.colored_vertex(at + out * off, col);
        }
        if i > 0 {
            let (a, b) = (4 * (i as u32 - 1), 4 * i as u32);
            for k in 0..3 {
                m.add_triangle(a + k, b + k, a + k + 1);
                m.add_triangle(b + k, b + k + 1, a + k + 1);
            }
        }
    }
    p.add(Shape::mesh(m));
}

/// The gold line round things: the light's from above, so its top's bright about the middle and its foot's in shadow. `lit`:
/// how brightly (0 as it is, 1 pointed at).
pub fn gold_rim(p: &Painter, r: Rect, round: f32, width: f32, lit: f32) {
    let reach = r.width() * 0.32 + 130.0;
    rim(p, r, round, width, |at, out, _| {
        let near = streak(at.x - light(), reach);
        let k = 0.08 + (-out.y).max(0.0) * (0.18 + 0.62 * near) + out.y.max(0.0) * 0.30 * near + 0.10 * near;
        mix(col::GOLD_DARK, col::GOLD2, (k + 0.5 * lit).min(1.0)).gamma_multiply(0.8 + 0.2 * lit)
    });
}

/// A panel of the casino's lacquer over a soft shadow, lit from its top left by `glow`, with its gold line.
pub fn panel(p: &Painter, r: Rect, round: f32, glow: Color32, lit: f32) {
    shadow(p, r, round, 0.75 + 0.25 * lit);
    lacquer(p, r, round, glow, 1.0 + 0.5 * lit);
    gold_rim(p, r, round, 1.5, lit);
}

/// Its shadow, down from it.
pub fn shadow(p: &Painter, r: Rect, round: f32, k: f32) {
    p.add(egui::epaint::RectShape::filled(r.translate(vec2(0.0, 8.0)).shrink(2.0), CornerRadius::same(round as u8), Color32::from_black_alpha((190.0 * k) as u8)).with_blur_width(26.0));
}

/// The lacquer by itself.
pub fn lacquer(p: &Painter, r: Rect, round: f32, glow: Color32, strong: f32) {
    // (The light reaches as far whatever the panel's shape.)
    let reach = (r.width() * 0.55).clamp(180.0, 620.0);
    fill(p, r, round, 14, |x, y| {
        let base = mix(TOP, FOOT, y);
        let d = vec2(x * r.width() - 0.16 * r.width().min(900.0), y * r.height()).length() / reach;
        let k = (1.0 - d).max(0.0);
        add(base, glow, 0.17 * strong * k * k)
    });
    // Its polish: a breath of light along the top edge, inside the line.
    let shine = Rect::from_min_max(r.min + vec2(round, 1.6), pos2(r.right() - round, r.top() + 3.0));
    let half = shine.center().x;
    super::hgrad(p, Rect::from_min_max(shine.min, pos2(half, shine.bottom())), Color32::TRANSPARENT, Color32::from_white_alpha(26));
    super::hgrad(p, Rect::from_min_max(pos2(half, shine.top()), shine.max), Color32::from_white_alpha(26), Color32::TRANSPARENT);
}

// ---- Lettering ----

/// What lettering's cast in: its colours from its top to its foot, its edge, and the light round it.
pub struct Metal {
    pub face: &'static [(f32, Color32)],
    pub edge: Color32,
    pub glow: Color32,
}

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub static GOLD: Metal = Metal {
    face: &[(0.0, c(255, 247, 218)), (0.28, c(255, 222, 138)), (0.52, c(240, 176, 66)), (0.56, c(196, 122, 30)), (0.78, c(244, 184, 72)), (1.0, c(255, 232, 170))],
    edge: c(58, 26, 6),
    glow: c(255, 140, 40),
};
/// Hotter, for what burns.
pub static EMBER: Metal = Metal {
    face: &[(0.0, c(255, 244, 200)), (0.3, c(255, 206, 104)), (0.55, c(255, 138, 40)), (0.6, c(214, 78, 18)), (0.82, c(255, 146, 46)), (1.0, c(255, 206, 120))],
    edge: c(66, 16, 4),
    glow: c(255, 92, 20),
};
/// The posters' names.
pub static PEARL: Metal = Metal {
    face: &[(0.0, c(255, 255, 255)), (0.5, c(246, 240, 230)), (0.56, c(214, 204, 190)), (1.0, c(255, 252, 244))],
    edge: c(12, 6, 6),
    glow: c(0, 0, 0),
};

/// Lettering in metal at `at`, standing a little off the page: its face from light to dark and back, an edge under it, light
/// round it (`glow`, 0 for none), and a gleam that goes across it (`gleam`: how far, 0 to 1). Where it was put.
#[allow(clippy::too_many_arguments)]
pub fn metal(p: &Painter, at: Pos2, align: Align2, text: &str, font: FontId, m: &Metal, glow: f32, gleam: Option<f32>) -> Rect {
    let size = font.size;
    let ppp = p.ctx().pixels_per_point();
    let galley = p.layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let r = align.anchor_size(at, galley.size());
    // (On whole pixels, so it's sharp.)
    let from = pos2((r.left() * ppp).round() / ppp, (r.top() * ppp).round() / ppp);
    let [tw, th] = p.ctx().fonts(|f| f.font_image_size());
    let norm = vec2(1.0 / tw.max(1) as f32, 1.0 / th.max(1) as f32);
    // Its letters, each a square of the font's picture.
    let mut letters: Vec<(Rect, Rect)> = Vec::new();
    for row in &galley.rows {
        let mesh = &row.visuals.mesh;
        let range = row.visuals.glyph_vertex_range.clone();
        for q in mesh.vertices.get(range).unwrap_or_default().chunks_exact(4) {
            let (a, b) = (q[0], q[3]);
            let put = |v: Pos2| from + row.pos.to_vec2() + v.to_vec2();
            letters.push((Rect::from_min_max(put(a.pos), put(b.pos)), Rect::from_min_max((a.uv.to_vec2() * norm).to_pos2(), (b.uv.to_vec2() * norm).to_pos2())));
        }
    }
    if letters.is_empty() {
        return r;
    }
    // How high the tall ones stand (a comma's below them, and doesn't count).
    let tallest = letters.iter().map(|l| l.0.height()).fold(0.0, f32::max);
    let tall = || letters.iter().filter(|l| l.0.height() > 0.6 * tallest);
    let (top, foot) = (tall().map(|l| l.0.top()).fold(f32::MAX, f32::min), tall().map(|l| l.0.bottom()).fold(f32::MIN, f32::max));
    let (left, right) = (letters.iter().map(|l| l.0.left()).fold(f32::MAX, f32::min), letters.iter().map(|l| l.0.right()).fold(f32::MIN, f32::max));
    let mut mesh = egui::Mesh::default();
    let mut stamp = |off: Vec2, colour: Color32| {
        for (q, uv) in &letters {
            let i = mesh.vertices.len() as u32;
            for (x, y, u, v) in [(q.left(), q.top(), uv.left(), uv.top()), (q.right(), q.top(), uv.right(), uv.top()), (q.left(), q.bottom(), uv.left(), uv.bottom()), (q.right(), q.bottom(), uv.right(), uv.bottom())] {
                mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x, y) + off, uv: pos2(u, v), color: colour });
            }
            mesh.indices.extend([i, i + 1, i + 2, i + 1, i + 3, i + 2]);
        }
    };
    if glow > 0.0 {
        for (far, a) in [(0.17, 0.028), (0.11, 0.045), (0.06, 0.07)] {
            for i in 0..12 {
                let (s, c) = (i as f32 / 12.0 * TAU).sin_cos();
                stamp(vec2(c, s) * size * far, m.glow.gamma_multiply(a * glow));
            }
        }
    }
    // Its dark edge all round, and its side, down from it.
    let thin = (size * 0.022).clamp(0.7, 1.6);
    for i in 0..8 {
        let (s, c) = (i as f32 / 8.0 * TAU).sin_cos();
        stamp(vec2(c, s) * thin, m.edge.gamma_multiply(0.5));
    }
    let deep = ((size * 0.055 * ppp).round() as i32).clamp(1, 7);
    for i in (1..=deep).rev() {
        stamp(vec2(0.0, i as f32 / ppp + thin * 0.4), mix(m.edge, Color32::BLACK, 0.45 * i as f32 / deep as f32));
    }
    // Its face, cut across where its colour turns, and down where the gleam is.
    let high = (foot - top).max(1.0);
    let lit = if glow > 0.0 { 0.62 } else { 0.40 };
    let face = |x: f32, y: f32| {
        let base = along(m.face, ((y - top) / high).clamp(0.0, 1.0));
        // (The light over it, leaning as the letters' own shine does.)
        let far = x + (foot - y) * 0.35 - light();
        let base = mix(base, Color32::from_rgb(255, 255, 246), lit * streak(far, size * 0.55) + 0.3 * lit * streak(far, size * 1.7));
        match gleam {
            Some(k) => {
                let slant = (x - left) + (foot - y) * 0.5;
                let across = (right - left) + high * 0.5;
                let d = (slant - (k * 1.3 - 0.15) * across).abs() / (size * 0.55);
                mix(base, Color32::from_rgb(255, 255, 244), 0.85 * (1.0 - d).max(0.0))
            }
            None => base,
        }
    };
    let cols = 4;
    for (q, uv) in &letters {
        let mut ys = vec![q.top()];
        ys.extend(m.face.iter().map(|s| top + s.0 * high).filter(|y| *y > q.top() + 0.01 && *y < q.bottom() - 0.01));
        ys.push(q.bottom());
        let first = mesh.vertices.len() as u32;
        for y in &ys {
            let v = egui::remap(*y, q.top()..=q.bottom(), uv.top()..=uv.bottom());
            for i in 0..=cols {
                let k = i as f32 / cols as f32;
                let x = egui::lerp(q.left()..=q.right(), k);
                mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x, *y), uv: pos2(egui::lerp(uv.left()..=uv.right(), k), v), color: face(x, *y) });
            }
        }
        let across = cols as u32 + 1;
        for n in 0..ys.len() as u32 - 1 {
            for i in 0..cols as u32 {
                let a = first + n * across + i;
                mesh.indices.extend([a, a + 1, a + across, a + 1, a + across + 1, a + across]);
            }
        }
    }
    p.add(Shape::mesh(mesh));
    Rect::from_min_max(pos2(left, top), pos2(right, foot))
}

/// How far a gleam's got: across in a second, every `every` seconds, `off` into it (none while it's away).
pub fn gleam(t: f64, every: f64, off: f64) -> Option<f32> {
    let k = ((t + off) % every) as f32;
    (k < 1.1).then_some(k / 1.1)
}

// ---- Buttons ----

/// Gold, pressed out of the page: the one thing to do here.
pub fn gold_button(ui: &mut egui::Ui, r: Rect, id: impl Hash, text: &str, size: f32) -> Response {
    let resp = ui.interact(r, ui.id().with(("gold", id)), Sense::click());
    gold_face(ui.painter(), &resp, r, 10.0);
    let down = resp.is_pointer_button_down_on();
    let at = r.center() + vec2(0.0, if down { 1.0 } else { 0.0 });
    let p = ui.painter();
    let g = p.layout_no_wrap(text.to_string(), theme::bold_font(size), Color32::PLACEHOLDER);
    // (Pressed into the gold: a light edge under the dark letters.)
    p.galley(at - g.size() / 2.0 + vec2(0.0, 1.0), g.clone(), Color32::from_rgba_unmultiplied(255, 244, 204, 120));
    p.galley(at - g.size() / 2.0, g, INK);
    said(&resp, text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Its gold, with nothing on it.
pub fn gold_face(p: &Painter, resp: &Response, r: Rect, round: f32) {
    let ctx = p.ctx();
    let hot = ctx.animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
    let down = resp.is_pointer_button_down_on();
    let r = r.translate(vec2(0.0, if down { 1.0 } else { 0.0 }));
    if hot > 0.0 {
        p.add(egui::epaint::RectShape::filled(r.expand(1.0), CornerRadius::same(round as u8 + 2), col::EMBER.gamma_multiply(0.42 * hot)).with_blur_width(16.0));
    }
    if !down {
        p.add(egui::epaint::RectShape::filled(r.translate(vec2(0.0, 3.0)), CornerRadius::same(round as u8), Color32::from_black_alpha(150)).with_blur_width(6.0));
    }
    const FACE: [(f32, Color32); 6] = [(0.0, c(255, 240, 192)), (0.1, c(255, 224, 146)), (0.5, c(244, 190, 78)), (0.54, c(226, 160, 48)), (0.9, c(240, 182, 74)), (1.0, c(198, 134, 36))];
    // A gleam across it as it's pointed at.
    let swept = ctx.animate_value_with_time(resp.id.with("swept"), if resp.hovered() { 1.0 } else { 0.0 }, 0.55);
    let gleam = resp.hovered() && swept < 1.0;
    fill(p, r, round, 28, |x, y| {
        let mut k = along(&FACE, y);
        if down {
            k = mix(k, c(150, 92, 22), 0.28);
        } else if hot > 0.0 {
            k = mix(k, c(255, 246, 214), 0.16 * hot);
        }
        k = mix(k, Color32::from_rgb(255, 253, 240), 0.42 * sheen(r, x, y));
        if gleam {
            let d = ((x + (1.0 - y) * 0.12) - (swept * 1.5 - 0.2)).abs() / 0.12;
            k = mix(k, Color32::WHITE, 0.6 * (1.0 - d).max(0.0));
        }
        k
    });
    rim(p, r, round, 1.0, |_, out, _| mix(c(120, 72, 14), c(255, 250, 226), 0.5 - 0.5 * out.y));
}

/// Lacquer with a gold line: everything else there is to press.
pub fn dark_button(ui: &mut egui::Ui, r: Rect, id: impl Hash, text: &str, size: f32) -> Response {
    let resp = ui.interact(r, ui.id().with(("dark", id)), Sense::click());
    let hot = dark_face(ui.painter(), &resp, r, 10.0);
    let down = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    ui.painter().text(r.center() + vec2(0.0, down), Align2::CENTER_CENTER, text, theme::bold_font(size), mix(col::GOLD2, Color32::WHITE, 0.6 * hot));
    said(&resp, text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Its lacquer, with nothing on it. How far it's lit.
pub fn dark_face(p: &Painter, resp: &Response, r: Rect, round: f32) -> f32 {
    let hot = p.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
    let down = resp.is_pointer_button_down_on();
    let r = r.translate(vec2(0.0, if down { 1.0 } else { 0.0 }));
    // (The Games button's own browns, lit and not.)
    let (top, foot) = (mix(c(50, 34, 28), c(84, 60, 40), hot), mix(c(36, 25, 22), c(62, 46, 34), hot));
    fill(p, r, round, 1, |_, y| if down { mix(foot, FOOT, 0.4) } else { mix(top, foot, y) });
    gold_rim(p, r, round, 1.0, 0.7 * hot);
    hot
}

/// Nothing to press just now: its words, and why it's quiet.
pub fn quiet_button(p: &Painter, r: Rect, text: &str, size: f32) {
    fill(p, r, 10.0, 1, |_, y| mix(c(34, 24, 22), c(26, 18, 17), y));
    rim(p, r, 10.0, 1.0, |_, _, _| col::GOLD_DARK.gamma_multiply(0.45));
    p.text(r.center(), Align2::CENTER_CENTER, text, theme::bold_font(size), col::MUTED);
}

fn said(resp: &Response, text: &str) {
    let on = resp.enabled();
    let text = text.to_string();
    resp.widget_info(move || egui::WidgetInfo::labeled(egui::WidgetType::Button, on, &text));
}

// ---- Windows ----

/// A window of the casino's in the middle of `page`, `size` big, the page dimmed behind it: its name in metal, a line under that, a cross to
/// shut it (or Esc, or a click beside it), and `inside` in what's left. Whether it's still open.
pub fn window(ctx: &egui::Context, page: Rect, id: &'static str, size: Vec2, name: &str, about: &str, inside: impl FnOnce(&mut egui::Ui, Rect)) -> bool {
    let size = size.min(page.size() - vec2(16.0, 16.0)).max(vec2(260.0, 160.0));
    let come = ctx.animate_bool_with_time(egui::Id::new((id, "come")), true, 0.14);
    let r = Rect::from_center_size(page.center() + vec2(0.0, 10.0 * (1.0 - come)), size);
    let mut open = true;
    egui::Area::new(egui::Id::new(id)).order(egui::Order::Foreground).fixed_pos(page.min).constrain(false).show(ctx, |ui| {
        ui.set_clip_rect(page);
        // (What's beside it can't be clicked through to.)
        let beside = ui.interact(page, ui.id().with("beside"), Sense::click());
        ui.painter().rect_filled(page, CornerRadius::ZERO, Color32::from_black_alpha((150.0 * come) as u8));
        ui.interact(r, ui.id().with("body"), Sense::click());
        ui.set_opacity(come);
        let p = ui.painter().clone();
        panel(&p, r, ROUND, col::GOLD, 0.30);
        metal(&p, r.left_top() + vec2(26.0, 38.0), Align2::LEFT_CENTER, name, theme::display_font("anton", 28.0), &GOLD, 0.7, None);
        let g = super::lobby::fitted(&p, about, theme::font(15.0), col::MUTED, r.width() - 52.0, 1);
        p.galley(r.left_top() + vec2(26.0, 66.0 - g.size().y / 2.0), g, col::MUTED);
        let x = Rect::from_center_size(r.right_top() + vec2(-32.0, 32.0), vec2(34.0, 34.0));
        let cross = ui.interact(x, ui.id().with("shut"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Close (Esc)");
        let hot = dark_face(&p, &cross, x, 9.0);
        let ink = mix(col::MUTED, Color32::WHITE, hot);
        for d in [vec2(5.0, 5.0), vec2(5.0, -5.0)] {
            p.line_segment([x.center() - d, x.center() + d], egui::Stroke::new(2.0f32, ink));
        }
        inside(ui, Rect::from_min_max(r.min + vec2(26.0, 90.0), r.max - vec2(26.0, 26.0)));
        if cross.clicked() || beside.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
    });
    open
}

/// Something to slide: a groove filled with gold as far as `k` (0 to 1), and a knob on it. Whether it was moved.
pub fn slider(ui: &mut egui::Ui, r: Rect, id: impl Hash, k: &mut f32) -> bool {
    let resp = ui.interact(r.expand2(vec2(10.0, 8.0)), ui.id().with(("slide", id)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let was = *k;
    if let Some(q) = resp.interact_pointer_pos() {
        *k = ((q.x - r.left()) / r.width()).clamp(0.0, 1.0);
    }
    let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered() || resp.dragged(), 0.12);
    let p = ui.painter();
    let groove = Rect::from_center_size(r.center(), vec2(r.width(), 10.0));
    progress(p, groove, (*k).max(0.02), col::GOLD);
    let c = pos2(r.left() + r.width() * *k, r.center().y);
    let big = 12.0 + 1.5 * hot;
    p.circle_filled(c + vec2(0.0, 2.0), big + 1.0, Color32::from_black_alpha(140));
    let knob = Rect::from_center_size(c, vec2(2.0 * big, 2.0 * big));
    fill(p, knob, big, 8, |x, y| mix(mix(Color32::from_rgb(255, 244, 206), Color32::from_rgb(196, 122, 30), y), Color32::WHITE, 0.6 * sheen(knob, x, y)));
    rim(p, knob, big, 1.25, |_, out, _| mix(Color32::from_rgb(96, 50, 8), Color32::from_rgb(255, 250, 226), 0.5 - 0.5 * out.y));
    resp.widget_info(|| egui::WidgetInfo::slider(true, *k as f64, ""));
    (*k - was).abs() > f32::EPSILON
}

// ---- Small things ----

/// How far something's got: a groove, and what fills it in `colour`, its end alight.
pub fn progress(p: &Painter, r: Rect, k: f32, colour: Color32) {
    let round = r.height() / 2.0;
    fill(p, r, round, 1, |_, y| mix(c(8, 5, 6), c(30, 20, 18), y));
    rim(p, r, round, 1.0, |_, out, _| if out.y < 0.0 { Color32::from_black_alpha(150) } else { Color32::from_white_alpha(18) });
    let k = k.clamp(0.0, 1.0);
    if k <= 0.0 {
        return;
    }
    let full = Rect::from_min_size(r.min, vec2((r.width() * k).max(r.height()), r.height())).shrink(1.0);
    let (light, dark) = (mix(colour, Color32::WHITE, 0.45), mix(colour, Color32::BLACK, 0.28));
    fill(p, full, round - 1.0, 8, |x, y| mix(mix(mix(dark, colour, x), light, 0.75 * (1.0 - y)), Color32::WHITE, 0.35 * ((x - 0.8) / 0.2).clamp(0.0, 1.0) * (1.0 - y)));
    if k < 1.0 {
        let end = pos2(full.right() - 1.0, full.center().y);
        super::radial(p, end, r.height() * 1.6, colour.gamma_multiply(0.55), Color32::TRANSPARENT);
    }
}

/// A word on a small tag: what a game has (its fill), or how it stands.
pub fn tag(p: &Painter, at: Pos2, text: &str, fill_with: Color32, ink: Color32) -> Rect {
    let g = p.layout_no_wrap(text.to_string(), theme::bold_font(12.0), ink);
    let r = Rect::from_min_size(at, vec2(g.size().x + 16.0, 23.0));
    p.add(egui::epaint::RectShape::filled(r.translate(vec2(0.0, 1.0)), CornerRadius::same(11), Color32::from_black_alpha(130)).with_blur_width(4.0));
    fill(p, r, 11.5, 1, |_, y| mix(mix(fill_with, Color32::WHITE, 0.16), mix(fill_with, Color32::BLACK, 0.2), y));
    p.galley(r.center() - g.size() / 2.0, g, ink);
    r
}

/// Under a heading: its colour, then gold thinning out to nothing, with a small diamond where they meet.
pub fn flourish(p: &Painter, left: f32, right: f32, y: f32, colour: Color32) {
    let turn = left + 64.0;
    p.rect_filled(Rect::from_min_max(pos2(left, y - 1.0), pos2(turn - 8.0, y + 1.0)), CornerRadius::same(1), colour);
    super::hgrad(p, Rect::from_min_max(pos2(turn + 8.0, y - 0.5), pos2(right, y + 0.5)), col::GOLD.gamma_multiply(0.6), Color32::TRANSPARENT);
    let d = 4.0;
    p.add(Shape::convex_polygon(vec![pos2(turn, y - d), pos2(turn + d, y), pos2(turn, y + d), pos2(turn - d, y)], col::GOLD2, egui::Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(what: impl Fn(&Painter)) -> Vec<egui::Mesh> {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut out = Vec::new();
        for _ in 0..2 {
            let full = ctx.run(Default::default(), |ctx| what(&ctx.layer_painter(egui::LayerId::background())));
            out = full.shapes.into_iter().filter_map(|s| if let Shape::Mesh(m) = s.shape { Some((*m).clone()) } else { None }).collect();
        }
        out
    }

    /// A panel's its own size, its corners cut, and every place in it solid.
    #[test]
    fn a_panel_is_filled_to_its_edge() {
        let r = Rect::from_min_size(pos2(20.0, 30.0), vec2(300.0, 120.0));
        let m = filled(r, 16.0, 14, |_, _| Color32::WHITE);
        let b = m.calc_bounds();
        assert!((b.min - r.min).length() < 0.01 && (b.max - r.max).length() < 0.01, "{b:?}");
        assert!(m.vertices.iter().all(|v| v.color == Color32::WHITE));
        // Nothing in the corner itself.
        let corner = r.min + vec2(16.0, 16.0);
        assert!(m.vertices.iter().filter(|v| v.pos.x < corner.x && v.pos.y < corner.y).all(|v| (v.pos - corner).length() < 16.1));
        // One too small for its corners is still what it's asked to be.
        let small = Rect::from_min_size(pos2(0.0, 0.0), vec2(8.0, 6.0));
        assert!((filled(small, 16.0, 1, |_, _| Color32::WHITE).calc_bounds().size() - small.size()).length() < 0.01);
    }

    /// The way round a panel comes back to where it began, and out is out.
    #[test]
    fn the_gold_line_goes_all_the_way_round() {
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 90.0));
        let way = round_trip(r, 16.0);
        assert!((way[0].0 - way[way.len() - 1].0).length() < 0.01 && way[0].2 == 0.0 && way[way.len() - 1].2 == 1.0);
        for w in way.windows(2) {
            assert!((w[1].0 - w[0].0).length() < 20.0 && w[1].2 >= w[0].2, "{w:?}");
        }
        for (at, out, _) in way {
            assert!(!r.shrink(0.01).contains(at + out * 0.5) || (out.x != 0.0 && out.y != 0.0), "{at:?} {out:?}");
            assert!((out.length() - 1.0).abs() < 0.01);
        }
    }

    /// Metal lettering's as wide as its words, light at the top and darker lower down; and a gleam goes from one end of it to
    /// the other.
    #[test]
    fn lettering_is_light_above_and_dark_below() {
        // (The light well away from it.)
        LIGHT.store(9_000.0f32.to_bits(), Ordering::Relaxed);
        let at = std::cell::Cell::new(Rect::NOTHING);
        let face = |gleam: Option<f32>| {
            drawn(|p| at.set(metal(p, pos2(40.0, 60.0), Align2::LEFT_CENTER, "1,000,000", theme::display_font("anton", 60.0), &GOLD, 1.0, gleam))).pop().unwrap()
        };
        let m = face(None);
        let r = at.get();
        assert!(r.width() > 150.0 && r.height() > 40.0 && r.left() >= 39.0, "{r:?}");
        let sum = |c: Color32| c.r() as u32 + c.g() as u32 + c.b() as u32;
        // (Its face is the last of it.)
        let own: Vec<_> = m.vertices[m.vertices.len() - 9 * 4..].iter().collect();
        assert!(own.iter().any(|v| sum(v.color) > 680));
        let bright = |m: &egui::Mesh, x: std::ops::Range<f32>| m.vertices.iter().filter(|v| x.contains(&v.pos.x)).map(|v| sum(v.color)).max().unwrap();
        let (early, late) = (face(Some(0.12)), face(Some(0.88)));
        let (l, rt) = (r.left()..r.left() + 0.25 * r.width(), r.right() - 0.25 * r.width()..r.right());
        assert!(bright(&early, l.clone()) > bright(&late, l) && bright(&late, rt.clone()) > bright(&early, rt));
    }

    /// The light goes from one side to the other by itself, and a plate's brightest where it is.
    #[test]
    fn metal_is_brightest_under_the_light() {
        let r = Rect::from_min_size(pos2(100.0, 0.0), vec2(120.0, 28.0));
        let brightest = |at: f32| {
            LIGHT.store(at.to_bits(), Ordering::Relaxed);
            (0..=100).map(|i| i as f32 / 100.0).max_by(|a, b| sheen(r, *a, 0.5).total_cmp(&sheen(r, *b, 0.5))).unwrap()
        };
        let (left, middle, right) = (brightest(90.0), brightest(160.0), brightest(230.0));
        assert!(left < middle && (middle - 0.5).abs() < 0.03 && right > middle, "{left} {middle} {right}");
        LIGHT.store(4_000.0f32.to_bits(), Ordering::Relaxed);
        assert!((0..=10).all(|i| sheen(r, i as f32 / 10.0, 0.5) < 0.02), "nothing shines with the light away");
        // By itself, over a while, it's been to both sides of the page.
        let ctx = egui::Context::default();
        let page = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 600.0));
        let mut seen = Vec::new();
        for i in 0..1200 {
            let _ = ctx.run(egui::RawInput { time: Some(i as f64 * 0.05), screen_rect: Some(page), ..Default::default() }, |ctx| move_light(ctx, page));
            seen.push(light());
        }
        let (least, most) = (seen.iter().copied().fold(f32::MAX, f32::min), seen.iter().copied().fold(f32::MIN, f32::max));
        assert!(least < 300.0 && most > 700.0 && seen.windows(2).all(|w| (w[1] - w[0]).abs() < 60.0), "{least} to {most}");
        LIGHT.store(9_000.0f32.to_bits(), Ordering::Relaxed);
    }

    /// Words can be read on what they're written on (4.5 to 1).
    #[test]
    fn words_stand_out() {
        let lum = |c: Color32| {
            let l = |v: u8| { let v = v as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
            0.2126 * l(c.r()) + 0.7152 * l(c.g()) + 0.0722 * l(c.b())
        };
        let apart = |a: Color32, b: Color32| { let (a, b) = (lum(a), lum(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) };
        assert!(apart(INK, c(226, 160, 48)) > 4.5, "on gold");
        for on in [TOP, FOOT, c(50, 34, 28)] {
            for ink in [col::GOLD2, col::TEXT, col::MUTED] {
                assert!(apart(ink, on) > 4.5, "{ink:?} on {on:?}: {}", apart(ink, on));
            }
        }
        assert!(apart(col::MUTED, c(34, 24, 22)) > 4.5, "a quiet button's words");
    }
}
