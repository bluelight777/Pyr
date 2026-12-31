//! What Pyr Casino's made of (0.16.29). Blue, Dec 24, of the lobby: "this looks cheap, please improve the graphics on
//! Pyr Casino"; and of the Games button and the menu it opens: "for whatever reason this button pleases me, please work
//! that into the new design". So every page is made as that menu is: warm dark lacquer lit by an ember from one corner, a
//! thin gold line round it, tall gold lettering, a colour for each kind of game, and real art. All of it in the casino's
//! own colours, whatever skin Pyr wears.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::hash::Hash;
use std::sync::Arc;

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
/// and two plates: "if these are metallic why aren't they shining".) Everything's drawn on one thread, so it's that thread's own: for the
/// tests' sake, which draw several pages at once, each moving it.
pub fn light() -> f32 {
    LIGHT.get()
}

thread_local! {
    static LIGHT: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

/// Moves it on: it drifts from one side of `page` to the other by itself, and comes after the mouse while that's moving.
pub fn move_light(ctx: &egui::Context, page: Rect) {
    let (t, dt, mouse) = ctx.input(|i| (i.time, i.stable_dt.min(0.1), (i.pointer.time_since_last_movement() < 2.5).then(|| i.pointer.latest_pos()).flatten()));
    let drift = page.left() + page.width() * (0.5 + 0.46 * (t * 0.37).sin() as f32);
    let (to, quick) = mouse.filter(|m| page.contains(*m)).map_or((drift, 0.9), |m| (m.x, 5.0));
    let was = light();
    let was = if page.x_range().contains(was) { was } else { drift };
    LIGHT.set(was + (to - was) * (1.0 - (-dt * quick).exp()));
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

/// Whether nothing of `r`, with `more` round it, is where `p` draws: it's scrolled off the page. (0.16.29: every poster in the lobby, every name on one
/// and every line round one was worked out in every frame, wherever the page was scrolled to.)
pub fn off(p: &Painter, r: Rect, more: f32) -> bool {
    !p.clip_rect().intersects(r.expand(more))
}

/// `r`, its corners rounded by `round`, each place in it in the colour `c` gives it (how far across and down it is, 0 to
/// 1), worked out at `cols` places across and as many down as its shape needs.
pub fn fill(p: &Painter, r: Rect, round: f32, cols: usize, c: impl Fn(f32, f32) -> Color32) {
    if off(p, r, 1.0) {
        return;
    }
    p.add(Shape::mesh(filled(r, round, cols, soft(p), c)));
}

/// Half a pixel of the screen: as far inside its edge, and outside it, as a shape of ours is let go in. (egui does that for what it draws itself, but a mesh is
/// cut off hard: a staircase, on anything round. The poker table's gold rim was one, and every bot's tag had them at its ends. What ends where a pixel does
/// is as sharp as it was.)
pub fn soft(p: &Painter) -> f32 {
    0.5 / p.ctx().pixels_per_point().max(0.5)
}

fn filled(r: Rect, round: f32, cols: usize, soft: f32, c: impl Fn(f32, f32) -> Color32) -> egui::Mesh {
    const BEND: usize = 7;
    let soft = soft.min(0.25 * r.width()).min(0.25 * r.height()).max(0.0);
    let round = (round.min(r.width() / 2.0).min(r.height() / 2.0) - soft).max(0.0);
    let cols = cols.max(1);
    // (What's solid of it; its edge fades from there.)
    let solid = r.shrink(soft);
    // Its rows: close together where the corners bend, spread out between them. (And which way is out, at the left end of each.)
    let mut rows: Vec<(f32, f32, Vec2)> = Vec::with_capacity(2 * BEND + 16);
    let bend = |i: usize| (i as f32 / BEND as f32 * FRAC_PI_2).sin_cos();
    for i in 0..=BEND {
        let (s, k) = bend(i);
        rows.push((solid.top() + round * (1.0 - k), round * (1.0 - s), vec2(-s, -k)));
    }
    let middle = solid.height() - 2.0 * round;
    // (Something low, a plate or a button, has its whole shape in a few points: a row for each two and a half of them.)
    let steps = if r.height() < 64.0 { (middle / 2.5).ceil().clamp(1.0, 24.0) } else { (middle / 22.0).ceil().clamp(1.0, 14.0) } as usize;
    rows.extend((1..steps).map(|i| (solid.top() + round + middle * i as f32 / steps as f32, 0.0, vec2(-1.0, 0.0))));
    for i in (0..=BEND).rev() {
        let (s, k) = bend(i);
        rows.push((solid.bottom() - round * (1.0 - k), round * (1.0 - s), vec2(-s, k)));
    }
    let mut m = egui::Mesh::default();
    let (w, h) = (r.width().max(1.0), r.height().max(1.0));
    for (n, (y, inset, _)) in rows.iter().enumerate() {
        for i in 0..=cols {
            let x = egui::lerp(solid.left() + inset..=solid.right() - inset, i as f32 / cols as f32);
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
    if soft > 0.0 {
        // Its edge, all the way round from the left end of its top: each place on it, and that place again further out, where it's gone.
        let (last, at) = (rows.len() - 1, |n: usize, i: usize| (n * (cols + 1) + i) as u32);
        let mut edge: Vec<(u32, Vec2)> = (0..=cols).map(|i| (at(0, i), vec2(0.0, -1.0))).collect();
        edge.extend((1..last).map(|n| (at(n, cols), vec2(-rows[n].2.x, rows[n].2.y))));
        edge.extend((0..=cols).rev().map(|i| (at(last, i), vec2(0.0, 1.0))));
        edge.extend((1..last).rev().map(|n| (at(n, 0), rows[n].2)));
        let (first, all) = (m.vertices.len() as u32, edge.len() as u32);
        for (i, (on, out)) in edge.iter().enumerate() {
            m.colored_vertex(m.vertices[*on as usize].pos + *out * 2.0 * soft, Color32::TRANSPARENT);
            let next = (i as u32 + 1) % all;
            m.add_triangle(*on, first + i as u32, first + next);
            m.add_triangle(*on, first + next, edge[next as usize].0);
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
    if off(p, r, 2.0) {
        return;
    }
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

/// A ring of metal round `c`, its outer edge `r` out and `wide` across, in `colour`: round in section, so it's light where it looks up and
/// dark where it looks down, with the light over the casino across it.
pub fn ring(p: &Painter, c: Pos2, r: f32, wide: f32, colour: Color32) {
    if off(p, Rect::from_center_size(c, Vec2::splat(2.0 * r)), 2.0) {
        return;
    }
    const N: usize = 64;
    let soft = 0.75 / p.ctx().pixels_per_point().max(0.5);
    let solid = colour.a() as f32 / 255.0;
    let own = Color32::from_rgba_unmultiplied(colour.to_srgba_unmultiplied()[0], colour.to_srgba_unmultiplied()[1], colour.to_srgba_unmultiplied()[2], 255);
    let (light, dark) = (mix(own, Color32::from_rgb(255, 250, 236), 0.62), mix(own, Color32::BLACK, 0.62));
    let all = Rect::from_center_size(c, vec2(2.0 * r, 2.0 * r));
    let mut m = egui::Mesh::default();
    for i in 0..=N {
        let (y, x) = (i as f32 / N as f32 * TAU).sin_cos();
        let out = vec2(x, y);
        // (`face`: how far the metal looks out there, 1 at its outer edge and -1 at its inner.)
        let shade = |face: f32| {
            let up = (-y * face * 0.75 - x * face * 0.35 + 0.30).clamp(-1.0, 1.0);
            let base = if up > 0.0 { mix(own, light, up) } else { mix(own, dark, -up) };
            mix(base, Color32::WHITE, 0.75 * sheen(all, 0.5 + x / 2.0, 0.5 + y / 2.0) * (1.0 - 0.5 * face.abs())).gamma_multiply(solid)
        };
        for (far, colour) in [(r + soft, Color32::TRANSPARENT), (r, shade(0.95)), (r - wide * 0.5, shade(0.0)), (r - wide, shade(-0.95)), (r - wide - soft, Color32::TRANSPARENT)] {
            m.colored_vertex(c + out * far.max(0.0), colour);
        }
        if i > 0 {
            let (a, b) = (5 * (i as u32 - 1), 5 * i as u32);
            for k in 0..4 {
                m.add_triangle(a + k, b + k, a + k + 1);
                m.add_triangle(b + k, b + k + 1, a + k + 1);
            }
        }
    }
    p.add(Shape::mesh(m));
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
/// The ranks' names, each in its own metal.
pub static BRONZE: Metal = Metal {
    face: &[(0.0, c(255, 226, 200)), (0.30, c(236, 164, 112)), (0.53, c(192, 116, 66)), (0.57, c(132, 70, 32)), (0.80, c(206, 132, 82)), (1.0, c(255, 214, 180))],
    edge: c(46, 20, 8),
    glow: c(220, 120, 60),
};
pub static SILVER: Metal = Metal {
    face: &[(0.0, c(255, 255, 255)), (0.30, c(226, 232, 242)), (0.53, c(172, 182, 198)), (0.57, c(116, 126, 144)), (0.80, c(192, 202, 218)), (1.0, c(250, 252, 255))],
    edge: c(22, 26, 36),
    glow: c(150, 176, 220),
};
pub static PLATINUM: Metal = Metal {
    face: &[(0.0, c(236, 255, 252)), (0.30, c(158, 240, 228)), (0.53, c(84, 200, 186)), (0.57, c(36, 134, 124)), (0.80, c(104, 214, 200)), (1.0, c(222, 255, 250))],
    edge: c(6, 40, 38),
    glow: c(70, 220, 200),
};
pub static DIAMOND: Metal = Metal {
    face: &[(0.0, c(240, 248, 255)), (0.30, c(170, 208, 255)), (0.53, c(98, 154, 246)), (0.57, c(46, 92, 188)), (0.80, c(118, 170, 250)), (1.0, c(228, 242, 255))],
    edge: c(8, 22, 58),
    glow: c(90, 150, 255),
};
/// Baccarat's banker's (the player's is DIAMOND).
pub static RUBY: Metal = Metal {
    face: &[(0.0, c(255, 234, 228)), (0.30, c(255, 172, 160)), (0.53, c(244, 84, 78)), (0.57, c(176, 24, 32)), (0.80, c(248, 100, 92)), (1.0, c(255, 216, 208))],
    edge: c(44, 4, 8),
    glow: c(255, 96, 80),
};
/// What's lost.
pub static ASH: Metal = Metal {
    face: &[(0.0, c(236, 226, 222)), (0.30, c(190, 172, 166)), (0.53, c(142, 122, 116)), (0.57, c(96, 78, 74)), (0.80, c(156, 136, 130)), (1.0, c(222, 208, 202))],
    edge: c(24, 14, 12),
    glow: c(90, 60, 50),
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
    lettering(p, at, align, text, font, m.face, m.edge, m.glow, glow, gleam)
}

/// The metal somebody's own colour would be: gold for a gold, pearl for a white, and any other one from its light to its dark and back; and its edge.
pub fn cast_in(colour: Color32) -> (Vec<(f32, Color32)>, Color32) {
    let (r, g, b) = (colour.r() as f32, colour.g() as f32, colour.b() as f32);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    if most > 0.0 && least / most > 0.86 {
        return (PEARL.face.to_vec(), PEARL.edge);
    }
    // (Its hue between orange and lemon, and a good deal of it: they were all to be gold.)
    if r >= g && g >= b && g / r > 0.62 && g / r < 0.94 && b / r < 0.72 {
        return (GOLD.face.to_vec(), GOLD.edge);
    }
    // (Bright enough to be read on the dark, whatever it was.)
    let up = mix(colour, Color32::WHITE, ((150.0 - most) / 255.0).max(0.0));
    let (light, dark) = (|k| mix(up, Color32::WHITE, k), |k| mix(up, Color32::BLACK, k));
    (vec![(0.0, light(0.74)), (0.30, light(0.36)), (0.53, up), (0.57, dark(0.30)), (0.80, light(0.10)), (1.0, light(0.58))], dark(0.84))
}

/// The same, from its colours themselves.
#[allow(clippy::too_many_arguments)]
pub fn lettering(p: &Painter, at: Pos2, align: Align2, text: &str, font: FontId, colours: &[(f32, Color32)], edge: Color32, shine: Color32, glow: f32, gleam: Option<f32>) -> Rect {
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
    let where_it_is = Rect::from_min_max(pos2(left, top), pos2(right, foot));
    if off(p, where_it_is, size) {
        return where_it_is;
    }
    #[cfg(test)]
    super::pics::asked::says(text, where_it_is.intersect(p.clip_rect()));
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
                stamp(vec2(c, s) * size * far, shine.gamma_multiply(a * glow));
            }
        }
    }
    // Its dark edge all round, and its side, down from it.
    let thin = (size * 0.022).clamp(0.7, 1.6);
    for i in 0..8 {
        let (s, c) = (i as f32 / 8.0 * TAU).sin_cos();
        stamp(vec2(c, s) * thin, edge.gamma_multiply(0.5));
    }
    let deep = ((size * 0.055 * ppp).round() as i32).clamp(1, 7);
    for i in (1..=deep).rev() {
        stamp(vec2(0.0, i as f32 / ppp + thin * 0.4), mix(edge, Color32::BLACK, 0.45 * i as f32 / deep as f32));
    }
    // Its face, cut across where its colour turns, and down where the gleam is.
    let high = (foot - top).max(1.0);
    let lit = if glow > 0.0 { 0.62 } else { 0.40 };
    let face = |x: f32, y: f32| {
        let base = along(colours, ((y - top) / high).clamp(0.0, 1.0));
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
        ys.extend(colours.iter().map(|s| top + s.0 * high).filter(|y| *y > q.top() + 0.01 && *y < q.bottom() - 0.01));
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
    where_it_is
}

/// The casino's own gold coin, `r` to its edge, turning over in the air (`spin`: how far, in radians) and leaning (`lean`), so `solid`. Whether its picture's there
/// yet.
pub fn coin(p: &Painter, c: Pos2, r: f32, spin: f32, lean: f32, solid: f32) -> bool {
    const ACROSS: u32 = 8;
    const FRAMES: u32 = 16;
    // (Its pictures no bigger than they're drawn, or it's all sparkles.)
    let Some(t) = super::pics::tex(p.ctx(), "coin", (r * 2.06 * ACROSS as f32) as u32) else { return false };
    let i = ((spin / std::f32::consts::PI).rem_euclid(1.0) * FRAMES as f32) as u32 % FRAMES;
    let cell = vec2(1.0 / ACROSS as f32, 1.0 / (FRAMES / ACROSS) as f32);
    let uv = Rect::from_min_size(pos2((i % ACROSS) as f32 * cell.x, (i / ACROSS) as f32 * cell.y), cell).shrink2(cell * 0.006);
    let (s, co) = lean.sin_cos();
    let mut m = egui::Mesh::with_texture(t.id());
    for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        let d = vec2(x * 2.0 - 1.0, y * 2.0 - 1.0) * r * 1.03;
        m.vertices.push(egui::epaint::Vertex { pos: c + vec2(d.x * co - d.y * s, d.x * s + d.y * co), uv: uv.min + vec2(x, y) * uv.size(), color: Color32::WHITE.gamma_multiply(solid) });
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
    true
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
    #[cfg(test)]
    super::pics::asked::plate(r.intersect(p.clip_rect()));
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
    #[cfg(test)]
    super::pics::asked::plate(r.intersect(p.clip_rect()));
    let hot = p.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
    let down = resp.is_pointer_button_down_on();
    let r = r.translate(vec2(0.0, if down { 1.0 } else { 0.0 }));
    // (The Games button's own browns, lit and not.)
    let (top, foot) = (mix(c(50, 34, 28), c(84, 60, 40), hot), mix(c(36, 25, 22), c(62, 46, 34), hot));
    fill(p, r, round, 1, |_, y| if down { mix(foot, FOOT, 0.4) } else { mix(top, foot, y) });
    gold_rim(p, r, round, 1.0, 0.7 * hot);
    hot
}

/// Enamel in `colour`, set in gold and pressed out of the page as gold is: what to do at a table, each in its own colour.
pub fn enamel(p: &Painter, resp: &Response, r: Rect, round: f32, colour: Color32) {
    #[cfg(test)]
    super::pics::asked::plate(r.intersect(p.clip_rect()));
    let hot = p.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
    let down = resp.is_pointer_button_down_on();
    let r = r.translate(vec2(0.0, if down { 1.0 } else { 0.0 }));
    if hot > 0.0 {
        p.add(egui::epaint::RectShape::filled(r.expand(1.0), CornerRadius::same(round as u8 + 2), mix(colour, Color32::WHITE, 0.15).gamma_multiply(0.45 * hot)).with_blur_width(16.0));
    }
    if !down {
        p.add(egui::epaint::RectShape::filled(r.translate(vec2(0.0, 3.0)), CornerRadius::same(round as u8), Color32::from_black_alpha(170)).with_blur_width(6.0));
    }
    let (white, black) = (Color32::from_rgb(255, 250, 240), Color32::BLACK);
    let face = [(0.0, mix(colour, white, 0.50)), (0.08, mix(colour, white, 0.24)), (0.48, mix(colour, white, 0.03)), (0.53, mix(colour, black, 0.13)), (0.90, mix(colour, black, 0.24)), (1.0, mix(colour, black, 0.48))];
    fill(p, r, round, 24, |x, y| {
        let k = along(&face, y);
        let k = if down { mix(k, black, 0.18) } else { mix(k, white, 0.10 * hot) };
        mix(k, Color32::WHITE, 0.26 * sheen(r, x, y))
    });
    gold_rim(p, r, round, 1.25, 0.25 + 0.75 * hot);
}

/// Words on enamel: white, with a dark edge under them.
pub fn on_enamel(p: &Painter, at: Pos2, text: &str, size: f32, ink: Color32) {
    p.text(at + vec2(0.0, 1.25), Align2::CENTER_CENTER, text, theme::bold_font(size), Color32::from_black_alpha(130));
    p.text(at, Align2::CENTER_CENTER, text, theme::bold_font(size), ink);
}

/// What there is to press at a table: gold for the one thing to do, lacquer for what's beside it (`face` a see-through white), enamel for a
/// choice with a colour of its own. `sub`: a line under its words. Whether it was pressed.
pub fn action(ui: &mut egui::Ui, r: Rect, id: impl Hash, text: &str, sub: Option<&str>, face: Color32, enabled: bool) -> bool {
    let resp = ui.interact(r, ui.id().with(("action", id)), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter().clone();
    let gold = face == col::GOLD || face == col::GOLD2;
    let ink = if !enabled {
        fill(&p, r, 12.0, 1, |_, y| mix(c(34, 24, 22), c(26, 18, 17), y));
        rim(&p, r, 12.0, 1.0, |_, _, _| col::GOLD_DARK.gamma_multiply(0.45));
        col::MUTED.gamma_multiply(0.75)
    } else if gold {
        gold_face(&p, &resp, r, 12.0);
        INK
    } else if face.a() < 255 {
        dark_face(&p, &resp, r, 12.0);
        col::GOLD2
    } else {
        enamel(&p, &resp, r, 12.0, face);
        Color32::WHITE
    };
    let at = r.center() + vec2(0.0, if enabled && resp.is_pointer_button_down_on() { 1.0 } else { 0.0 });
    // (As big as fits.)
    let words = |text: &str, size: f32, bold: bool, ink: Color32| {
        let font = |s: f32| if bold { theme::bold_font(s) } else { theme::font(s) };
        let g = p.layout_no_wrap(text.to_string(), font(size), ink);
        let room = r.width() - 12.0;
        if g.size().x <= room { g } else { p.layout_no_wrap(text.to_string(), font((size * room / g.size().x).max(10.0)), ink) }
    };
    match sub {
        Some(sub) => {
            let (a, b) = (words(text, 17.0, true, ink), words(sub, 13.5, false, ink.gamma_multiply(if gold { 0.9 } else { 0.85 })));
            p.galley(at + vec2(-a.size().x / 2.0, -9.0 - a.size().y / 2.0), a, ink);
            p.galley(at + vec2(-b.size().x / 2.0, 11.5 - b.size().y / 2.0), b, ink);
        }
        None => {
            let a = words(text, 17.0, true, ink);
            p.galley(at - a.size() / 2.0, a, ink);
        }
    }
    said(&resp, text);
    enabled && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A small game's button, as `action`'s are, for one that's watched by whoever draws it (it has a menu, or a key): gold for the main one.
pub fn face_of(p: &Painter, resp: &Response, r: Rect, text: &str, main: bool, enabled: bool) {
    let ink = if !enabled {
        fill(p, r, 12.0, 1, |_, y| mix(c(34, 24, 22), c(26, 18, 17), y));
        rim(p, r, 12.0, 1.0, |_, _, _| col::GOLD_DARK.gamma_multiply(0.45));
        col::MUTED.gamma_multiply(0.75)
    } else if main {
        gold_face(p, resp, r, 12.0);
        INK
    } else {
        dark_face(p, resp, r, 12.0);
        col::GOLD2
    };
    let down = if enabled && resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    let wide = p.layout_no_wrap(text.to_string(), theme::bold_font(17.0), ink).size().x;
    let size = if wide > r.width() - 12.0 { (17.0 * (r.width() - 12.0) / wide).max(11.0) } else { 17.0 };
    p.text(r.center() + vec2(0.0, down), Align2::CENTER_CENTER, text, theme::bold_font(size), ink);
    said(resp, text);
}

/// What there is to do next, over the tray's edge at `tray`: on a dark slip of its own, so it's read whatever of the table it's over (at blackjack, the rail's
/// stitches).
pub fn hint(p: &Painter, tray: Rect, text: &str) {
    let room = tray.width() - 60.0;
    let lay = |size: f32| super::lobby::fitted(p, text, theme::font(size), col::TEXT, room, 1);
    let g = Some(lay(15.0)).filter(|g| !g.elided).unwrap_or_else(|| lay(13.0));
    let r = Rect::from_center_size(pos2(tray.center().x, tray.top() - 18.0), g.size() + vec2(26.0, 7.0));
    p.rect_filled(r, CornerRadius::same((r.height() / 2.0) as u8), Color32::from_black_alpha(175));
    p.galley(r.center() - g.size() / 2.0, g, col::TEXT);
}

/// The tray along a table's foot: the chips to bet with, and what there is to press.
pub fn tray(p: &Painter, r: Rect) {
    shadow(p, r, 18.0, 0.6);
    fill(p, r, 18.0, 1, |_, y| mix(TOP, FOOT, y).gamma_multiply(0.97));
    gold_rim(p, r, 18.0, 1.5, 0.0);
}

/// An open seat's: to sit in it, or (`bot`) to have a bot sit in it.
pub fn seat_button(ui: &mut egui::Ui, r: Rect, id: impl Hash, bot: bool) -> Response {
    let resp = ui.interact(r, ui.id().with(("seat", id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    let hot = dark_face(p, &resp, r, r.height() / 2.0);
    let ink = if bot { mix(Color32::from_rgb(0xc8, 0xbc, 0xb0), Color32::WHITE, hot) } else { mix(col::GOLD2, Color32::WHITE, 0.5 * hot) };
    let text = if bot { "+ Bot" } else { "Sit" };
    p.text(r.center(), Align2::CENTER_CENTER, text, theme::bold_font((r.height() * 0.56).clamp(12.5, 17.0)), ink);
    said(&resp, text);
    resp
}

/// Who's in a seat, under it: the plate their name's on (`lit`: mine, or whose turn it is).
pub fn name_plate(p: &Painter, r: Rect, lit: bool) {
    let round = (r.height() / 2.0).min(12.0);
    fill(p, r, round, 1, |_, y| mix(TOP, FOOT, y).gamma_multiply(0.95));
    gold_rim(p, r, round, if lit { 1.75 } else { 1.0 }, if lit { 1.0 } else { 0.0 });
}

/// A small button with a picture on it (`on` while what it opens is open): what colour to draw that in.
pub fn icon_button(ui: &mut egui::Ui, r: Rect, id: impl Hash, on: bool, tip: &str) -> (Response, Color32) {
    let resp = ui.interact(r, ui.id().with(("icon", id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let ink = if on {
        gold_face(ui.painter(), &resp, r, 9.0);
        INK
    } else {
        let hot = dark_face(ui.painter(), &resp, r, 9.0);
        mix(col::TEXT, Color32::WHITE, hot)
    };
    said(&resp, tip);
    (if tip.is_empty() { resp } else { resp.on_hover_text(tip) }, ink)
}

/// The dark a bar along the top of a page is on, down from it, with its gold line.
pub fn top_bar(p: &Painter, bar: Rect) {
    super::vgrad(p, bar, Color32::from_rgb(28, 16, 16), Color32::from_rgb(14, 8, 10));
    p.rect_filled(Rect::from_min_max(pos2(bar.left(), bar.bottom() - 1.0), bar.max), CornerRadius::ZERO, col::GOLD_DARK);
}

/// Nothing to press just now: its words, and why it's quiet.
pub fn quiet_button(p: &Painter, r: Rect, text: &str, size: f32) {
    #[cfg(test)]
    super::pics::asked::plate(r.intersect(p.clip_rect()));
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

/// How long whatever this is has been up, in seconds: from the frame it was first drawn in, or drawn again after it was gone. (egui's own `animate_bool`
/// is there at once the first time it's asked.)
pub fn up_for(ctx: &egui::Context, id: egui::Id) -> f32 {
    let (now, pass) = (ctx.input(|i| i.time), super::size::pass(ctx));
    ctx.data_mut(|d| {
        let kept = d.get_temp_mut_or_insert_with(id, || (now, pass));
        if kept.1 + 1 < pass {
            kept.0 = now;
        }
        kept.1 = pass;
        (now - kept.0) as f32
    })
}

/// How far it's come in, over `secs`: quickly at first, and there's a frame for each step of it.
pub fn coming(ctx: &egui::Context, id: egui::Id, secs: f32) -> f32 {
    let k = (up_for(ctx, id) / secs).min(1.0);
    if k < 1.0 {
        ctx.request_repaint();
    }
    1.0 - (1.0 - k).powi(3)
}

/// What something that opens over a page goes by: that page's own. (egui keeps what's on its way from dark to lit in one list for all of them: the same window
/// open on two of them had one light between its two buttons.)
pub fn own(ctx: &egui::Context, id: impl Hash) -> egui::Id {
    egui::Id::new(id).with(ctx.viewport_id())
}

/// A window of the casino's in the middle of `page`, `size` big, the page dimmed behind it: its name in metal, a line under that, a cross to
/// shut it (or Esc, or a click beside it), and `inside` in what's left. Whether it's still open.
pub fn window(ctx: &egui::Context, page: Rect, id: &'static str, size: Vec2, name: &str, about: &str, inside: impl FnOnce(&mut egui::Ui, Rect)) -> bool {
    window_whole(ctx, page, id, size, name, about, 1.0, |ui, r| inside(ui, Rect::from_min_max(r.min + vec2(26.0, 90.0), r.max - vec2(26.0, 26.0))))
}

/// The same, with all of it to draw on: `inside` is given the whole window, and its name, the line under that (over so much of the window's width) and the
/// cross go over what's there.
#[allow(clippy::too_many_arguments)]
pub fn window_whole(ctx: &egui::Context, page: Rect, id: &'static str, size: Vec2, name: &str, about: &str, over: f32, inside: impl FnOnce(&mut egui::Ui, Rect)) -> bool {
    let size = size.min(page.size() - vec2(16.0, 16.0)).max(vec2(260.0, 160.0));
    let come = coming(ctx, egui::Id::new((id, "up")), 0.18);
    let r = Rect::from_center_size(page.center() + vec2(0.0, 14.0 * (1.0 - come)), size);
    let mut open = true;
    egui::Area::new(own(ctx, id)).order(egui::Order::Foreground).fixed_pos(page.min).constrain(false).show(ctx, |ui| {
        ui.set_clip_rect(page);
        // (What's beside it can't be clicked through to; nor does the wheel move the page behind it: it's as big as all that to egui too.)
        let beside = ui.allocate_rect(page, Sense::click());
        ui.painter().rect_filled(page, CornerRadius::ZERO, Color32::from_black_alpha((150.0 * come) as u8));
        #[cfg(test)]
        super::pics::asked::behind();
        ui.interact(r, ui.id().with("body"), Sense::click());
        ui.set_opacity(come);
        let p = ui.painter().clone();
        panel(&p, r, ROUND, col::GOLD, 0.30);
        inside(ui, r);
        metal(&p, r.left_top() + vec2(26.0, 38.0), Align2::LEFT_CENTER, name, theme::display_font("anton", 28.0), &GOLD, 0.7, None);
        let g = super::lobby::fitted(&p, about, theme::font(15.0), col::MUTED, r.width() * over - 52.0, 1);
        p.galley(r.left_top() + vec2(26.0, 66.0 - g.size().y / 2.0), g, col::MUTED);
        let shut = cross(ui, Rect::from_center_size(r.right_top() + vec2(-32.0, 32.0), vec2(34.0, 34.0)));
        if shut.clicked() || beside.clicked() || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            open = false;
        }
    });
    open
}

/// What's said in a window of the casino's, whatever skin the rest of Pyr's in: its words, the quieter ones, and the faintest.
pub const SAID: Color32 = Color32::from_rgb(0xf3, 0xe8, 0xd9);
pub const QUIET: Color32 = Color32::from_rgb(0xc2, 0xb0, 0x9c);
pub const FAINT: Color32 = Color32::from_rgb(0x9a, 0x88, 0x78);

/// egui's own buttons, fields, boxes to tick and words, in the casino's colours, and big enough to read.
pub fn dress(ui: &mut egui::Ui) {
    let s = ui.style_mut();
    s.spacing.item_spacing = vec2(9.0, 9.0);
    s.spacing.button_padding = vec2(13.0, 6.0);
    s.spacing.interact_size.y = 34.0;
    s.spacing.slider_width = 230.0;
    (s.spacing.icon_width, s.spacing.icon_width_inner) = (22.0, 14.0);
    s.text_styles.insert(egui::TextStyle::Body, theme::font(15.5));
    s.text_styles.insert(egui::TextStyle::Button, theme::bold_font(15.0));
    s.text_styles.insert(egui::TextStyle::Small, theme::font(13.5));
    let v = &mut s.visuals;
    v.dark_mode = true;
    v.override_text_color = None;
    let set = |w: &mut egui::style::WidgetVisuals, fill: Color32, edge: Color32, wide: f32, ink: Color32| {
        (w.bg_fill, w.weak_bg_fill) = (fill, fill);
        w.bg_stroke = egui::Stroke::new(wide, edge);
        w.fg_stroke = egui::Stroke::new(1.5f32, ink);
        w.corner_radius = CornerRadius::same(9);
        w.expansion = 0.0;
    };
    let edge = col::GOLD_DARK;
    set(&mut v.widgets.noninteractive, FOOT, edge.gamma_multiply(0.7), 1.0, SAID);
    set(&mut v.widgets.inactive, c(48, 28, 23), edge, 1.0, SAID);
    set(&mut v.widgets.hovered, c(76, 46, 30), col::GOLD, 1.25, Color32::WHITE);
    set(&mut v.widgets.active, c(104, 64, 32), col::GOLD2, 1.25, Color32::WHITE);
    set(&mut v.widgets.open, c(76, 46, 30), col::GOLD, 1.0, Color32::WHITE);
    v.selection.bg_fill = c(150, 96, 28);
    // (Round the box that's being written in too: it was white, the one cold line in the room.)
    v.selection.stroke = egui::Stroke::new(1.25f32, col::GOLD2);
    v.extreme_bg_color = c(14, 8, 9);
    v.text_edit_bg_color = None;
    v.weak_text_color = Some(QUIET);
    v.hyperlink_color = col::GOLD2;
    v.slider_trailing_fill = true;
}

/// What egui opens by itself while `page` is drawn, a few words over a button first of all, is in the casino's colours too, whatever skin the rest of
/// Pyr's in: with Blue's own on they came up as slabs of dark blue on the brown and gold. Pyr's are back after it.
pub fn dressed<R>(ctx: &egui::Context, page: impl FnOnce() -> R) -> R {
    #[derive(Clone)]
    struct Kept {
        of: Arc<egui::Style>,
        ours: Arc<egui::Style>,
    }
    let (id, pyrs) = (egui::Id::new("casino-dressed"), ctx.style());
    let kept = ctx.data(|d| d.get_temp::<Kept>(id)).filter(|k| Arc::ptr_eq(&k.of, &pyrs));
    let ours = kept.map(|k| k.ours).unwrap_or_else(|| {
        let ours = Arc::new(over_a_page(&pyrs));
        ctx.data_mut(|d| d.insert_temp(id, Kept { of: pyrs.clone(), ours: ours.clone() }));
        ours
    });
    ctx.set_style(ours);
    let out = page();
    ctx.set_style(pyrs);
    out
}

fn over_a_page(of: &egui::Style) -> egui::Style {
    let mut s = of.clone();
    s.spacing.menu_margin = egui::Margin::symmetric(13, 10);
    // (Lines no longer than are easily read.)
    s.spacing.tooltip_width = 340.0;
    let v = &mut s.visuals;
    v.window_fill = c(33, 19, 16);
    v.window_stroke = egui::Stroke::new(1.25f32, mix(col::GOLD_DARK, col::GOLD, 0.25));
    v.menu_corner_radius = CornerRadius::same(10);
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 22, spread: 0, color: Color32::from_black_alpha(190) };
    v.override_text_color = None;
    v.widgets.noninteractive.fg_stroke.color = SAID;
    s
}

/// A window of the casino's that can be moved, with egui's own pieces in it (`dress`): its name in metal, a cross to shut it (or Esc), and
/// `inside`, `width` wide. `how`: where it opens, over what.
pub fn win<R>(ctx: &egui::Context, id: &'static str, name: &str, width: f32, open: &mut bool, how: impl FnOnce(egui::Window<'_>) -> egui::Window<'_>, inside: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    footed(ctx, id, name, width, open, how, inside, None)
}

/// What's always in sight at a window's foot, under what may have to scroll: how high it is, and what draws it, given what the rest came to.
type Foot<'a, R> = (f32, &'a mut dyn FnMut(&mut egui::Ui, &R));

#[allow(clippy::too_many_arguments)]
fn footed<R>(ctx: &egui::Context, id: &'static str, name: &str, width: f32, open: &mut bool, how: impl FnOnce(egui::Window<'_>) -> egui::Window<'_>, inside: impl FnOnce(&mut egui::Ui) -> R, foot: Option<Foot<'_, R>>) -> Option<R> {
    let key = own(ctx, ("casino-win", id));
    let window = egui::Window::new(name).id(key).title_bar(false).collapsible(false).resizable(false).frame(bare());
    let (inner, shut) = how(window).show(ctx, |ui| framed(ui, key, name, width, room(ctx), inside, foot))?.inner?;
    if shut || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        *open = false;
    }
    Some(inner)
}

/// (Each viewport's own: the casino made bigger is one of its own inside the window's, and what's kept is kept for both. Giving chips to somebody in a voice
/// channel, on the window's, opened where the page would be in the other's places.)
fn page_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::new(("casino-page-rect", ctx.viewport_id()))
}

/// Told by the casino's page, each frame: where it is.
pub fn set_page(ctx: &egui::Context, r: Rect) {
    // (Asked first: whoever has egui's data in hand can't ask egui anything else.)
    let (id, now) = (page_id(ctx), super::size::pass(ctx));
    ctx.data_mut(|d| d.insert_temp(id, (r, now)));
}

/// The casino's page while it's up, for what opens in the middle of it; the whole window where it isn't (chips are given from a server's members too).
pub fn page(ctx: &egui::Context) -> Rect {
    let (id, now) = (page_id(ctx), super::size::pass(ctx));
    ctx.data(|d| d.get_temp::<(Rect, u64)>(id)).filter(|k| k.1 + 1 >= now).map_or(ctx.content_rect(), |k| k.0)
}

/// A window that's to be answered before going on: in the middle of the page, which is dimmed behind it and hears nothing meanwhile. (They opened in the
/// middle of all of Pyr, over the channels, with the lobby as bright as ever round them. A click beside one doesn't shut it: there may be a good deal
/// filled in. Its cross does, and Esc.)
pub fn dialog<R>(ctx: &egui::Context, id: &'static str, name: &str, width: f32, open: &mut bool, inside: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    asked(ctx, id, name, width, open, inside, None)
}

/// One that's filled in: a button at its foot does it, in sight however much there is to fill in. What it says, and whether there's enough filled in to
/// press it, are what `inside` comes to. Whether it was. (New table is higher than most pages the casino's made bigger on, and couldn't be moved or
/// scrolled: its button and its cross were both off the page.)
pub fn form(ctx: &egui::Context, id: &'static str, name: &str, width: f32, open: &mut bool, inside: impl FnOnce(&mut egui::Ui) -> (&'static str, bool)) -> bool {
    let mut pressed = false;
    let mut button = |ui: &mut egui::Ui, (words, enough): &(&'static str, bool)| {
        ui.add_space(10.0);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 44.0), egui::Layout::right_to_left(egui::Align::Center), |ui| pressed |= main_button(ui, words, *enough));
    };
    asked(ctx, id, name, width, open, inside, Some((64.0, &mut button)));
    pressed
}

fn asked<R>(ctx: &egui::Context, id: &'static str, name: &str, width: f32, open: &mut bool, inside: impl FnOnce(&mut egui::Ui) -> R, foot: Option<Foot<'_, R>>) -> Option<R> {
    let page = page(ctx);
    // (All of them the same: the page stays as dark as it is while one gives way to the next.)
    let come = coming(ctx, egui::Id::new("casino-dialog-up"), 0.18);
    // (And it's the one dark for all of them: each had its own, and egui shows nothing of one in its first frame. The page was bright for a moment between them.)
    egui::Area::new(egui::Id::new("casino-dialog-dark")).order(egui::Order::Middle).fixed_pos(page.min).constrain(false).fade_in(false).show(ctx, |ui| {
        ui.set_clip_rect(page);
        ui.painter().rect_filled(page, CornerRadius::ZERO, Color32::from_black_alpha((150.0 * come) as u8));
        #[cfg(test)]
        super::pics::asked::behind();
        ui.allocate_rect(page, Sense::click_and_drag());
    });
    footed(ctx, id, name, width, open, |w| w.order(egui::Order::Foreground).anchor(Align2::CENTER_CENTER, page.center() - ctx.content_rect().center()), inside, foot)
}

/// The room between a window's edge and what's in it.
const IN: egui::Margin = egui::Margin { left: 24, right: 24, top: 16, bottom: 22 };

/// The frame a window (or one of Pyr's dialogs) has when `framed` draws its own: only the room at its edges.
pub fn bare() -> egui::Frame {
    egui::Frame::new().inner_margin(IN)
}

/// How high what's in a window of the casino's can be with all of the window on the page, a little of which is seen round it.
pub fn room(ctx: &egui::Context) -> f32 {
    // (Its name's 38, and 13 under it.)
    (page(ctx).height() - 20.0 - (IN.top + IN.bottom) as f32 - 51.0).max(90.0)
}

/// What's in a window of the casino's, with its frame behind it, its name in metal and the cross to shut it: what `inside` came to, and
/// whether the cross was pressed. More of it than there's `room` for scrolls, with the `foot` under it.
pub fn framed<R>(ui: &mut egui::Ui, key: egui::Id, name: &str, width: f32, room: f32, inside: impl FnOnce(&mut egui::Ui) -> R, foot: Option<Foot<'_, R>>) -> (R, bool) {
    let ctx = ui.ctx().clone();
    // (Its panel's drawn before what's in it, so as big as it was last time: never seen the first, while egui's finding out.)
    let was: Option<Vec2> = ctx.data(|d| d.get_temp(key));
    // (Never wider than there's room for; and as wide as what's in it turned out to need, if that's more than it's given. How wide that is was once taken
    // from the window, which so stayed as wide as it had ever been, on a page that had got narrower too.)
    // (Nor than the page has, where that's what it's over: a form lay on the list of channels.)
    let most = (ctx.content_rect().width() - 70.0).min(page(&ctx).width() - 64.0).max(220.0);
    let base = width.min(most);
    let needs: f32 = ctx.data(|d| d.get_temp::<(f32, f32)>(key.with("wide"))).filter(|k| k.0 == base).map_or(0.0, |k| k.1);
    let width = needs.clamp(base, most);
    ui.set_width(width);
    let corner = ui.max_rect().min - vec2(IN.left as f32, IN.top as f32);
    // (All of it: what's in a window is only drawn inside its margins.)
    let mut p = ui.painter().clone();
    p.set_clip_rect(ctx.content_rect());
    if let Some(size) = was {
        let r = Rect::from_min_size(corner, size);
        shadow(&p, r, ROUND, 1.0);
        panel(&p, r, ROUND, col::GOLD, 0.30);
    }
    dress(ui);
    let (head, _) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
    let name = name.to_uppercase();
    let wide = p.layout_no_wrap(name.clone(), theme::display_font("anton", 25.0), Color32::WHITE).size().x;
    metal(&p, head.left_center(), Align2::LEFT_CENTER, &name, theme::display_font("anton", 25.0 * ((width - 50.0) / wide.max(1.0)).min(1.0)), &GOLD, 0.6, None);
    let shut = cross(ui, Rect::from_center_size(pos2(head.right() - 15.0, head.center().y), vec2(32.0, 32.0))).clicked();
    ui.add_space(4.0);
    // (As high as it was the last time, all of it. The first, nobody sees it. And what's in it is the same whether it scrolls or not: a part that was opened
    // where it fitted was shut again as it began to scroll, and so fitted, and was open. That went on for ever. One that scrolls goes on scrolling till it's
    // well within the room, for the like of a list that takes all there is of it.)
    let (was_high, scrolled): (f32, bool) = ctx.data(|d| d.get_temp(key.with("high"))).unwrap_or_default();
    let room = room - foot.as_ref().map_or(0.0, |f| f.0);
    let scrolls = was_high > if scrolled { room - 12.0 } else { room };
    let inside = |ui: &mut egui::Ui| ui.scope_builder(egui::UiBuilder::new().id(key.with("inside")), inside).inner;
    let (out, came) = if scrolls {
        ui.allocate_ui(vec2(width, room), |ui| {
            let all = egui::ScrollArea::vertical().id_salt(key.with("scroll")).max_height(room).auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(width - 14.0);
                inside(ui)
            });
            (all.inner, vec2(all.content_size.x + 14.0, all.content_size.y))
        })
        .inner
    } else {
        let all = ui.scope(inside);
        (all.inner, all.response.rect.size())
    };
    if (was_high - came.y).abs() > 0.5 || scrolled != scrolls {
        ctx.data_mut(|d| d.insert_temp(key.with("high"), (came.y, scrolls)));
        ctx.request_repaint();
    }
    if came.x > width + 0.5 && width < most {
        ctx.data_mut(|d| d.insert_temp(key.with("wide"), (base, came.x)));
        ctx.request_repaint();
    }
    if let Some((_, foot)) = foot {
        foot(ui, &out);
    }
    let size = ui.min_rect().max + vec2(IN.right as f32, IN.bottom as f32) - corner;
    if was != Some(size) {
        ctx.data_mut(|d| d.insert_temp(key, size));
        ctx.request_repaint();
    }
    (out, shut)
}

/// A card on a page with egui's own pieces on it (`dress`): lacquer behind whatever `inside` is, as wide as there's room for.
pub fn card<R>(ui: &mut egui::Ui, key: impl Hash, colour: Color32, inside: impl FnOnce(&mut egui::Ui) -> R) -> R {
    const EDGE: Vec2 = vec2(24.0, 16.0);
    let (ctx, key) = (ui.ctx().clone(), egui::Id::new(("casino-card", key)));
    let (at, wide) = (ui.cursor().min, ui.available_width());
    // (Drawn before what's on it, so as high as that was the last time.)
    let was: Option<f32> = ctx.data(|d| d.get_temp(key));
    if let Some(high) = was {
        let r = Rect::from_min_size(at, vec2(wide, high));
        shadow(ui.painter(), r, ROUND, 0.8);
        panel(ui.painter(), r, ROUND, colour, 0.15);
    }
    let room = Rect::from_min_size(at + EDGE, vec2(wide - 2.0 * EDGE.x, f32::INFINITY));
    let out = ui.scope_builder(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        dress(ui);
        inside(ui)
    });
    let high = out.response.rect.bottom() + EDGE.y - at.y;
    if was.is_none_or(|w| (w - high).abs() > 0.5) {
        ctx.data_mut(|d| d.insert_temp(key, high));
        ctx.request_repaint();
    }
    ui.add_space(EDGE.y);
    out.inner
}

/// A chapter in a window: its name, gold thinning out after it.
pub fn chapter(ui: &mut egui::Ui, name: &str, lit: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let ink = if lit { col::GOLD2 } else { SAID };
    let g = ui.painter().layout_no_wrap(name.to_uppercase(), theme::display_font("bebas", 19.0), ink);
    let at = pos2(r.left(), r.center().y + 1.0 - g.size().y / 2.0);
    super::hgrad(ui.painter(), Rect::from_min_max(pos2(r.left() + g.size().x + 12.0, r.center().y), pos2(r.right(), r.center().y + 1.0)), col::GOLD.gamma_multiply(0.45), Color32::TRANSPARENT);
    ui.painter().galley(at, g, ink);
}

/// A line of a form: what it's of, and what there is to choose, each line's under the one above; more than there's room for beside each other goes on
/// under the first of them.
pub fn line<R>(ui: &mut egui::Ui, of: &str, ink: Color32, wide: f32, inside: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(wide, 34.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, of, theme::font(15.5), ink);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 34.0), egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), inside).inner
    })
    .inner
}

/// One of a few to choose from, side by side: the chosen one's gold, the others quiet till they're pointed at. (As egui's own
/// `selectable_value`: it says when it's changed.)
pub fn option<T: PartialEq>(ui: &mut egui::Ui, current: &mut T, this: T, text: impl Into<String>) -> Response {
    let (text, on) = (text.into(), *current == this);
    let g = ui.painter().layout_no_wrap(text.clone(), theme::bold_font(15.0), Color32::PLACEHOLDER);
    let (r, resp) = ui.allocate_exact_size(vec2((g.size().x + 24.0).max(38.0), 34.0), Sense::click());
    let mut resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered() && !on, 0.12);
    let p = ui.painter();
    if on {
        gold_face(p, &resp, r, 9.0);
        p.galley(r.center() - g.size() / 2.0, g, INK);
    } else {
        fill(p, r, 9.0, 1, |_, y| mix(mix(c(46, 28, 24), c(27, 16, 16), y), col::GOLD, 0.14 * hot * (1.0 - y)));
        rim(p, r, 9.0, 1.0, |_, _, _| mix(col::GOLD_DARK.gamma_multiply(0.6), col::GOLD, hot));
        p.galley(r.center() - g.size() / 2.0, g, mix(QUIET, Color32::WHITE, hot));
    }
    if resp.clicked() && !on {
        *current = this;
        resp.mark_changed();
    }
    let enabled = ui.is_enabled();
    resp.widget_info(move || egui::WidgetInfo::selected(egui::WidgetType::RadioButton, enabled, on, &text));
    resp
}

/// The one thing to do in a window: a gold button as wide as its words, or quiet while there's nothing for it to do. Whether it's been pressed.
pub fn main_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    let wide = ui.painter().layout_no_wrap(text.to_string(), theme::bold_font(16.5), Color32::WHITE).size().x + 46.0;
    let (r, _) = ui.allocate_exact_size(vec2(wide.min(ui.available_width().max(80.0)), 44.0), Sense::hover());
    if !enabled {
        quiet_button(ui.painter(), r, text, 16.5);
        return false;
    }
    gold_button(ui, r, ("main", text), text, 16.5).clicked()
}

/// The thing to do in a line of a form: gold, as high as the line, or quiet while there's nothing for it to do. Whether it's been pressed.
pub fn line_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    let wide = ui.painter().layout_no_wrap(text.to_string(), theme::bold_font(15.0), Color32::WHITE).size().x + 32.0;
    let (r, _) = ui.allocate_exact_size(vec2(wide, 34.0), Sense::hover());
    if !enabled {
        quiet_button(ui.painter(), r, text, 15.0);
        return false;
    }
    gold_button(ui, r, ("line", text), text, 15.0).clicked()
}

/// One of a few to pick from: what it is, and how much of it, on lacquer; `lit` while it's the one.
pub fn pick(ui: &mut egui::Ui, r: Rect, id: impl Hash, name: &str, much: &str, lit: bool) -> Response {
    let resp = ui.interact(r, ui.id().with(("pick", id)), Sense::click());
    let on = ui.ctx().animate_bool_with_time(resp.id.with("lit"), lit, 0.14);
    let p = ui.painter();
    if on > 0.0 {
        p.add(egui::epaint::RectShape::filled(r.expand(1.0), CornerRadius::same(13), col::GOLD.gamma_multiply(0.30 * on)).with_blur_width(14.0));
    }
    let hot = dark_face(p, &resp, r, 12.0);
    if on > 0.0 {
        let on_it = |x: f32, y: f32| mix(Color32::TRANSPARENT, Color32::from_rgb(214, 134, 40), 0.26 * on * (1.0 - y) + 0.20 * on * sheen(r, x, y));
        fill(p, r, 12.0, 16, on_it);
        gold_rim(p, r, 12.0, 1.0 + 0.75 * on, on);
    }
    let down = vec2(0.0, if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 });
    p.text(pos2(r.center().x, r.top() + r.height() * 0.30) + down, Align2::CENTER_CENTER, name, theme::font(14.0), mix(QUIET, Color32::WHITE, 0.5 * on.max(hot)));
    p.text(pos2(r.center().x, r.top() + r.height() * 0.67) + down, Align2::CENTER_CENTER, much, theme::bold_font(18.0), mix(col::GOLD2, Color32::WHITE, 0.7 * hot));
    said(&resp, &format!("{name}, {much}"));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The cross that shuts something.
pub fn cross(ui: &mut egui::Ui, x: Rect) -> Response {
    let resp = ui.interact(x, ui.id().with("shut"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Close (Esc)");
    let p = ui.painter();
    let ink = mix(col::MUTED, Color32::WHITE, dark_face(p, &resp, x, 9.0));
    let far = x.width() * 0.15;
    for d in [vec2(far, far), vec2(far, -far)] {
        p.line_segment([x.center() - d, x.center() + d], egui::Stroke::new(2.0f32, ink));
    }
    said(&resp, "Close");
    resp
}

/// Something to slide: a groove filled with gold as far as `k` (0 to 1), and a knob on it. Whether it was moved.
pub fn slider(ui: &mut egui::Ui, r: Rect, id: impl Hash, k: &mut f32) -> bool {
    slide(ui, r, id, k).0
}

/// The same: whether it was moved, and whether it's been let go of (or moved by a key: the arrows, a twentieth at a time, once it's tabbed to).
pub fn slide(ui: &mut egui::Ui, r: Rect, id: impl Hash, k: &mut f32) -> (bool, bool) {
    let resp = ui.interact(r.expand2(vec2(10.0, 8.0)), ui.id().with(("slide", id)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let was = *k;
    if let Some(q) = resp.interact_pointer_pos() {
        *k = ((q.x - r.left()) / r.width()).clamp(0.0, 1.0);
    }
    let mut keys = 0;
    if resp.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        keys = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as i32 - i.num_presses(egui::Key::ArrowLeft) as i32);
        *k = (*k + keys as f32 * 0.05).clamp(0.0, 1.0);
    }
    let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered() || resp.dragged() || resp.has_focus(), 0.12);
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
    ((*k - was).abs() > f32::EPSILON, resp.drag_stopped() || resp.clicked() || keys != 0)
}

/// Something that's on or off: what it is, a line about it, and a switch at its right end, on a panel of its own (all of it's pressed).
pub fn switch(ui: &mut egui::Ui, r: Rect, id: impl Hash, on: &mut bool, name: &str, about: &str) {
    let resp = ui.interact(r, ui.id().with(("switch", id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        *on = !*on;
    }
    let ctx = ui.ctx().clone();
    let k = ctx.animate_bool_with_time(resp.id.with("on"), *on, 0.14);
    let hot = ctx.animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
    let p = ui.painter();
    panel(p, r, 12.0, col::GOLD, 0.25 * k + 0.35 * hot);
    let s = Rect::from_center_size(pos2(r.right() - 46.0, r.center().y), vec2(56.0, 30.0));
    fill(p, s, 15.0, 1, |_, y| mix(mix(c(10, 6, 7), c(38, 26, 23), y), mix(c(255, 206, 104), c(200, 124, 30), y), k));
    rim(p, s, 15.0, 1.25, |_, out, _| mix(col::GOLD_DARK, col::GOLD2, 0.25 + 0.5 * k * (-out.y).max(0.0)));
    let knob = Rect::from_center_size(pos2(egui::lerp(s.left() + 15.0..=s.right() - 15.0, k), s.center().y), vec2(24.0, 24.0));
    p.circle_filled(knob.center() + vec2(0.0, 1.5), 12.5, Color32::from_black_alpha(130));
    fill(p, knob, 12.0, 6, |x, y| mix(mix(mix(c(170, 150, 138), Color32::WHITE, k), mix(c(110, 92, 84), c(226, 206, 170), k), y), Color32::WHITE, 0.5 * sheen(knob, x, y)));
    let room = s.left() - 14.0 - r.left() - 18.0;
    let g = super::lobby::fitted(p, name, theme::bold_font(16.5), col::TEXT, room, 1);
    p.galley(pos2(r.left() + 18.0, r.center().y - 11.0 - g.size().y / 2.0), g, col::TEXT);
    let g = super::lobby::whole(p, &super::lobby::clauses(about), theme::font(14.5), col::MUTED, room, 1);
    let whole = g.text() == about && !g.elided;
    p.galley(pos2(r.left() + 18.0, r.center().y + 12.0 - g.size().y / 2.0), g, col::MUTED);
    let resp = if whole { resp } else { resp.on_hover_text(about) };
    let on = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, name));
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

/// Tags one after another from `from`, on another line where the next would go past `right`. Where the next would go.
pub fn tags<'a>(p: &Painter, from: Pos2, right: f32, all: impl IntoIterator<Item = (&'a str, Color32)>) -> Pos2 {
    let mut at = from;
    for (text, colour) in all {
        let wide = p.layout_no_wrap(text.to_string(), theme::bold_font(12.0), Color32::WHITE).size().x + 16.0;
        if at.x > from.x && at.x + wide > right {
            at = pos2(from.x, at.y + 27.0);
        }
        at.x = tag(p, at, text, colour, Color32::WHITE).right() + 5.0;
    }
    at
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

/// How many times as light one color is as another, as an eye has it (4.5 at the least for words, by the web's rules).
#[cfg(test)]
pub(super) fn apart(a: Color32, b: Color32) -> f32 {
    let lum = |c: Color32| {
        let l = |v: u8| { let v = v as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
        0.2126 * l(c.r()) + 0.7152 * l(c.g()) + 0.0722 * l(c.b())
    };
    let (a, b) = (lum(a), lum(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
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

    /// (0.16.29) Every window the casino opens is in its own look (`win`, `window`); but for the slots', which stay as they are (Blue: "don't
    /// overhaul the slots yet").
    #[test]
    fn no_window_of_the_casinos_is_in_the_old_look() {
        let all = [
            ("poker/mod", include_str!("../poker/mod.rs")),
            ("poker/newtable", include_str!("../poker/newtable.rs")),
            ("poker/staff", include_str!("../poker/staff.rs")),
            ("poker/cms", include_str!("../poker/cms.rs")),
            ("poker/table", include_str!("../poker/table.rs")),
            ("poker/tourneys", include_str!("../poker/tourneys.rs")),
            ("poker/cast", include_str!("../poker/cast.rs")),
            ("casino/bonfire", include_str!("bonfire.rs")),
            ("casino/mod", include_str!("mod.rs")),
            ("casino/stake", include_str!("stake.rs")),
            ("casino/pages", include_str!("pages.rs")),
            ("casino/size", include_str!("size.rs")),
            ("casino/keys", include_str!("keys.rs")),
        ];
        for (name, code) in all {
            // (Its tests have a dialog of Pyr's in them, to be over the casino.)
            let code = if name == "casino/size" { code.split("#[cfg(test)]").next().unwrap_or_default() } else { code };
            assert!(!code.contains("egui::Window::new(") && !code.contains("egui::Modal::new("), "{name} opens one of its own");
            assert!(!code.contains("primary_button(") && !code.contains("dialogs::title("), "{name} has Pyr's own in it");
        }
    }

    /// A few words over a button of the casino's come in its colours, whatever skin's on; and Pyr's own are back once its page is drawn.
    #[test]
    fn whats_said_over_a_button_is_in_its_colours() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let words = "Fold, call, raise and the rest on keys of your own";
        let mut seen = [false; 2];
        for (casinos, seen) in [true, false].into_iter().zip(&mut seen) {
            for i in 0..40 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1_000.0, 700.0))),
                    time: Some((i + if casinos { 0 } else { 100 }) as f64 * 0.1),
                    max_texture_side: Some(8192),
                    events: if i == 0 { vec![egui::Event::PointerMoved(pos2(400.0, 300.0))] } else { Vec::new() },
                    ..Default::default()
                };
                let out = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let pyrs = ctx.style();
                        let button = |ui: &mut egui::Ui| {
                            let r = Rect::from_center_size(pos2(400.0, 300.0), vec2(120.0, 40.0));
                            ui.interact(r, egui::Id::new(("a button", casinos)), Sense::click()).on_hover_text(words);
                        };
                        if casinos { dressed(ctx, || button(ui)) } else { button(ui) }
                        assert!(Arc::ptr_eq(&pyrs, &ctx.style()), "Pyr's own are back");
                    });
                });
                // (It comes up softly: looked at once it's there.)
                if i < 30 {
                    continue;
                }
                let shapes: Vec<_> = out.shapes.iter().map(|s| &s.shape).collect();
                let Some(t) = shapes.iter().find_map(|s| if let Shape::Text(t) = s { (t.galley.text() == words).then_some(t) } else { None }) else { continue };
                let ink = if t.galley.job.sections[0].format.color == Color32::PLACEHOLDER { t.fallback_color } else { t.galley.job.sections[0].format.color };
                // (A card and its shadow are one shape in another.)
                let cards = shapes.iter().flat_map(|s| if let Shape::Vec(all) = s { all.iter().collect() } else { vec![*s] });
                let on = cards.filter_map(|s| if let Shape::Rect(r) = s { Some(r) } else { None }).find(|r| r.blur_width == 0.0 && r.rect.width() < 420.0 && r.rect.contains_rect(t.visual_bounding_rect()));
                let on = on.expect("the words lie on a card");
                assert_eq!(on.fill == c(33, 19, 16) && ink == SAID, casinos, "{:?} on {:?}", ink, on.fill);
                assert!(apart(ink, on.fill) > 4.5, "they can be read: {:.1}", apart(ink, on.fill));
                *seen = true;
            }
        }
        assert_eq!(seen, [true; 2], "they came up");
    }

    /// A window comes to rest, whatever's in it and however high the page is. (A part that was opened, and was then higher than there's room for; and a list
    /// that takes all the room it's given: each had the window scroll in one frame and not in the next, for ever.)
    #[test]
    fn a_window_comes_to_rest() {
        for what in ["a part that opens", "a list", "a list as high as it is", "more than there's room for"] {
            for high in (400..=1_000).step_by(12) {
                let ctx = egui::Context::default();
                theme::install(&ctx);
                let mut sizes = Vec::new();
                for i in 0..70 {
                    let page = Rect::from_min_size(egui::Pos2::ZERO, vec2(1_280.0, high as f32));
                    let _ = ctx.run(egui::RawInput { screen_rect: Some(page), time: Some(i as f64 / 60.0), ..Default::default() }, |ctx| {
                        let list = |ui: &mut egui::Ui, area: egui::ScrollArea| {
                            ui.allocate_space(vec2(400.0, 300.0));
                            area.show(ui, |ui| (0..20).for_each(|_| _ = ui.allocate_space(vec2(ui.available_width(), 52.0))));
                        };
                        win(ctx, "at rest", "At rest", 480.0, &mut true, |w| w, |ui| match what {
                            "a part that opens" => {
                                ui.allocate_space(vec2(400.0, 300.0));
                                egui::CollapsingHeader::new("Check it yourself").open((i == 20).then_some(true)).show(ui, |ui| ui.allocate_space(vec2(400.0, 300.0)));
                            }
                            "a list" => list(ui, egui::ScrollArea::vertical().max_height(340.0)),
                            "a list as high as it is" => list(ui, egui::ScrollArea::vertical().min_scrolled_height(340.0).max_height(340.0)),
                            _ => _ = ui.allocate_space(vec2(400.0, 900.0)),
                        });
                    });
                    let key = own(&ctx, ("casino-win", "at rest"));
                    sizes.push(ctx.data(|d| d.get_temp::<Vec2>(key)).unwrap_or_default());
                }
                assert!(sizes[50..].windows(2).all(|s| s[0] == s[1]), "{what}, on a page {high} high: {:?}", &sizes[60..]);
                let shown = sizes[69].y;
                assert!(shown <= high as f32 && shown > 300.0, "{what}, on a page {high} high: {shown}");
                // (The part's open, and all of it's there where there's room.)
                assert!(what != "a part that opens" || shown > 640.0 || high < 800, "{what}, on a page {high} high: {shown}");
            }
        }
    }

    /// (Dec 25) Whoever has egui's data, its input or what it remembers in hand (`ctx.data(|d| ...)`) and asks it anything else meanwhile waits for themselves,
    /// for ever, and all of Pyr with them. It's been written once, and a test that never ended told of it.
    #[test]
    fn nothing_asks_egui_while_it_has_it_in_hand() {
        fn sources(dir: &std::path::Path, all: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    sources(&p, all);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    all.push(p);
                }
            }
        }
        let mut all = Vec::new();
        sources(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut all);
        // (On a PC where the program was brought and not its source there's nothing to look through.)
        for path in &all {
            let code: String = std::fs::read_to_string(path).unwrap().lines().map(|l| l.split("//").next().unwrap_or_default()).collect::<Vec<_>>().join("\n");
            for call in ["data", "data_mut", "input", "input_mut", "memory", "memory_mut", "output", "output_mut", "options", "options_mut", "fonts", "graphics", "graphics_mut"] {
                for (at, begins) in [format!(".{call}(|"), format!(".{call}(move |")].iter().flat_map(|w| code.match_indices(w.as_str())) {
                    let rest = &code[at + begins.len()..];
                    let (mut deep, mut end) = (1, rest.len());
                    for (i, c) in rest.char_indices() {
                        deep += match c {
                            '(' => 1,
                            ')' => -1,
                            _ => 0,
                        };
                        if deep == 0 {
                            end = i;
                            break;
                        }
                    }
                    let inside = &rest[..end];
                    // (By way of a `ui` or a painter it's asked as well, and by asking a box whether it's being written in.)
                    // (`self.ui` is Pyr's own: what's open, not one of egui's.)
                    let word = |w: &str| inside.match_indices(w).any(|(i, _)| !inside[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') && !inside[i + w.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'));
                    let asks = word("ctx") || word("ui") || inside.contains(".ctx()") || inside.contains("painter()") || inside.contains("_focus()");
                    assert!(!asks, "{}: .{call}(|{}", path.display(), inside.chars().take(160).collect::<String>());
                }
            }
        }
    }

    /// A window of the casino's comes in, each time it's opened, and is there from then on. (It was there at once: egui's own way of doing that begins at the
    /// end the first time, and whoever wrote it never saw it move.)
    #[test]
    fn a_window_comes_in_each_time_its_opened() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut at = 0.0;
        let mut frame = |open: bool, after: f64| {
            at += after;
            let mut come = None;
            let _ = ctx.run(egui::RawInput { time: Some(at), ..Default::default() }, |ctx| {
                if open {
                    come = Some(coming(ctx, egui::Id::new("a window"), 0.18));
                }
            });
            come
        };
        for time in ["the first time", "once more"] {
            assert_eq!(frame(true, 0.016), Some(0.0), "{time}");
            let on_the_way: Vec<f32> = (0..4).map(|_| frame(true, 0.03).unwrap()).collect();
            assert!(on_the_way.windows(2).all(|w| w[0] < w[1]) && on_the_way[0] > 0.1 && on_the_way[3] < 1.0, "{time}: {on_the_way:?}");
            assert_eq!(frame(true, 0.2), Some(1.0), "{time}");
            assert_eq!(frame(true, 5.0), Some(1.0), "{time}");
            assert_eq!(frame(false, 0.016), None);
            assert_eq!(frame(false, 0.016), None);
        }
    }

    /// (Dec 25) Cosmic Jackpot's "500,000×" stuck out of its tile: tags that don't fit beside each other go under, and none leaves the tile.
    #[test]
    fn tags_stay_on_their_tile() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        for wide in [140.0f32, 176.0, 260.0] {
            let mut end = Pos2::ZERO;
            let out = ctx.run(Default::default(), |ctx| {
                let p = ctx.layer_painter(egui::LayerId::background());
                end = tags(&p, pos2(20.0, 20.0), 20.0 + wide, [("TUMBLES · 500× BOMBS", Color32::RED), ("500,000×", Color32::BLUE)]);
            });
            let words: Vec<Rect> = out.shapes.iter().filter_map(|s| if let Shape::Text(t) = &s.shape { Some(t.visual_bounding_rect()) } else { None }).collect();
            assert_eq!(words.len(), 2);
            assert!(words[1].right() < 20.0 + wide && !words[0].intersects(words[1]), "{wide}: {words:?}");
            assert_eq!(words[1].top() > words[0].bottom(), wide < 250.0, "{wide}: {words:?}");
        }
    }

    /// (Dec 25) Fairness, in the bar across the lobby, the VIP Club, the leaderboard and the rest, opened nothing: its window was drawn in the
    /// games alone. What the bar opens is drawn by the function every one of the casino's pages goes through.
    #[test]
    fn what_the_bar_opens_is_drawn_on_every_page() {
        let code = include_str!("../poker/mod.rs");
        let page = &code[code.find("pub fn poker_page(").expect("the page they all go through")..];
        let page = &page[..page.find("\n    }\n").unwrap()];
        assert!(page.contains("self.fairness_window(") && page.contains("self.cast_windows("), "{page}");
        assert_eq!(include_str!("mod.rs").matches("self.fairness_window(").count(), 0, "drawn twice in a game");
    }

    /// One that can be moved: its frame goes round all of what's in it, however wide that turns out to be; its cross is at its corner; Esc and the
    /// cross shut it, and nothing else hears that Esc.
    #[test]
    fn a_window_goes_round_what_is_in_it() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut time = 0.0;
        let mut show = |open: &mut bool, events: Vec<egui::Event>, wide: f32| {
            time += 0.1;
            let input = egui::RawInput { time: Some(time), events, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), ..Default::default() };
            let (mut inside, mut heard) = (Rect::NOTHING, false);
            let full = ctx.run(input, |ctx| {
                if *open {
                    win(ctx, "trial", "A trial", 300.0, open, |w| w.fixed_pos(pos2(100.0, 100.0)), |ui| inside = ui.allocate_exact_size(vec2(wide, 200.0), Sense::hover()).0);
                }
                heard = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            });
            // (Its panel: the widest thing drawn that's all solid.)
            let panel = full.shapes.iter().filter_map(|s| if let Shape::Mesh(m) = &s.shape { solid(m) } else { None }).fold(Rect::NOTHING, |a, b| if b.area() > a.area() || !a.is_positive() { b } else { a });
            (inside, panel, heard)
        };
        for wide in [260.0f32, 420.0] {
            let mut open = true;
            (0..4).for_each(|_| _ = show(&mut open, vec![], wide));
            let (inside, panel, _) = show(&mut open, vec![], wide);
            assert!(open && inside.is_positive() && panel.contains_rect(inside.expand(20.0)) && panel.width() < inside.width().max(300.0) + 52.0, "{wide}: {panel:?} round {inside:?}");
            let press = |p: Pos2, pressed: bool| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            let cross = panel.right_top() + vec2(-39.0, 35.0);
            show(&mut open, vec![egui::Event::PointerMoved(cross)], wide);
            show(&mut open, vec![press(cross, true)], wide);
            show(&mut open, vec![press(cross, false)], wide);
            assert!(!open, "{wide}: its cross at {cross:?}");
            open = true;
            (0..3).for_each(|_| _ = show(&mut open, vec![], wide));
            let esc = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
            let (_, _, heard) = show(&mut open, vec![esc], wide);
            assert!(!open && !heard, "{wide}: Esc");
        }
    }

    /// One that was open on a wide page and is opened again on a narrower one isn't as wide as it was. (Its sides were off the page.)
    #[test]
    fn a_window_gets_narrower_with_its_page() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut time = 0.0;
        let mut wide = |page: f32, needs: f32| {
            let mut got = 0.0;
            for _ in 0..6 {
                time += 0.05;
                let _ = ctx.run(egui::RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(page, 800.0))), ..Default::default() }, |ctx| {
                    dialog(ctx, "trial", "A trial", 640.0, &mut true, |ui| {
                        got = ui.available_width();
                        ui.allocate_exact_size(vec2(needs, 200.0), Sense::hover());
                    });
                });
            }
            got
        };
        assert_eq!([wide(1_200.0, 100.0), wide(645.0, 100.0), wide(484.0, 100.0), wide(1_200.0, 100.0)], [640.0, 575.0, 414.0, 640.0]);
        // And one whose insides need more has it, as far as there's page.
        assert_eq!([wide(1_200.0, 700.0), wide(745.0, 700.0), wide(1_200.0, 100.0)], [700.0, 675.0, 700.0]);
    }

    /// (What an outside reader found, Dec 25.) However much there is to fill in and however small the page, all of the window's on it, with its cross and the
    /// button that does it; and what there's no room for is scrolled to.
    #[test]
    fn a_form_never_goes_off_the_page() {
        for (high, page) in [(150.0, vec2(900.0, 700.0)), (640.0, vec2(900.0, 900.0)), (700.0, vec2(745.0, 597.0)), (700.0, vec2(645.0, 517.0)), (700.0, vec2(484.0, 388.0))] {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let whole = Rect::from_min_size(Pos2::ZERO, page);
            let mut time = 0.0;
            let mut show = |open: &mut bool, events: Vec<egui::Event>| {
                time += 0.05;
                let (mut pressed, mut last) = (false, Rect::NOTHING);
                let full = ctx.run(egui::RawInput { time: Some(time), events, screen_rect: Some(whole), ..Default::default() }, |ctx| {
                    if *open {
                        pressed |= form(ctx, "trial", "A trial", 640.0, open, |ui| {
                            ui.allocate_exact_size(vec2(100.0, high), Sense::hover());
                            last = ui.allocate_exact_size(vec2(60.0, 20.0), Sense::hover()).0;
                            ("Do it", true)
                        });
                    }
                });
                fn words(s: &Shape, all: &mut Vec<(String, Rect)>) {
                    match s {
                        Shape::Text(t) => all.push((t.galley.text().to_string(), t.visual_bounding_rect())),
                        Shape::Vec(v) => v.iter().for_each(|s| words(s, all)),
                        _ => {}
                    }
                }
                let mut all = Vec::new();
                full.shapes.iter().for_each(|s| words(&s.shape, &mut all));
                let button = all.iter().find(|w| w.0 == "Do it").map_or(Rect::NOTHING, |w| w.1);
                // (Its panel: the biggest thing drawn that's all solid.)
                let panel = full.shapes.iter().filter_map(|s| if let Shape::Mesh(m) = &s.shape { solid(m) } else { None }).fold(Rect::NOTHING, |a, b| if b.area() > a.area() || !a.is_positive() { b } else { a });
                (panel, pressed, last, button)
            };
            let mut open = true;
            (0..8).for_each(|_| _ = show(&mut open, vec![]));
            let (panel, _, last, button) = show(&mut open, vec![]);
            assert!(whole.contains_rect(panel) && panel.is_positive(), "{high} on {page:?}: {panel:?}");
            assert!(panel.contains_rect(button) && button.top() > panel.bottom() - 70.0, "{high} on {page:?}: its button at {button:?} in {panel:?}");
            let fits = high < page.y - 200.0;
            assert_eq!(panel.contains_rect(last), fits, "{high} on {page:?}: {last:?} in {panel:?}");
            if !fits {
                let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -2_000.0), modifiers: Default::default() };
                show(&mut open, vec![egui::Event::PointerMoved(panel.center()), wheel]);
                (0..30).for_each(|_| _ = show(&mut open, vec![]));
                let (panel, _, last, _) = show(&mut open, vec![]);
                assert!(panel.contains_rect(last) && last.bottom() < panel.bottom() - 70.0, "{high} on {page:?}: scrolled, {last:?} in {panel:?}");
            }
            let press = |p: Pos2, pressed: bool| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            let mut click = |at: Pos2, open: &mut bool| {
                show(open, vec![egui::Event::PointerMoved(at)]);
                show(open, vec![press(at, true)]);
                show(open, vec![press(at, false)]).1
            };
            assert!(click(button.center(), &mut open) && open, "{high} on {page:?}: its button");
            assert!(!click(panel.right_top() + vec2(-39.0, 35.0), &mut open) && !open, "{high} on {page:?}: its cross");
        }
    }

    /// How big a mesh is that's solid but for its soft edge.
    fn solid(m: &egui::Mesh) -> Option<Rect> {
        let there = |v: &&egui::epaint::Vertex| v.color != Color32::TRANSPARENT;
        m.vertices.iter().filter(there).all(|v| v.color.a() == 255).then(|| m.vertices.iter().filter(there).fold(Rect::NOTHING, |b, v| b.union(Rect::from_min_max(v.pos, v.pos))))
    }

    /// A panel's its own size, its corners cut, and every place in it solid.
    #[test]
    fn a_panel_is_filled_to_its_edge() {
        let r = Rect::from_min_size(pos2(20.0, 30.0), vec2(300.0, 120.0));
        let m = filled(r, 16.0, 14, 0.0, |_, _| Color32::WHITE);
        let b = m.calc_bounds();
        assert!((b.min - r.min).length() < 0.01 && (b.max - r.max).length() < 0.01, "{b:?}");
        assert!(m.vertices.iter().all(|v| v.color == Color32::WHITE));
        // Nothing in the corner itself.
        let corner = r.min + vec2(16.0, 16.0);
        assert!(m.vertices.iter().filter(|v| v.pos.x < corner.x && v.pos.y < corner.y).all(|v| (v.pos - corner).length() < 16.1));
        // One too small for its corners is still what it's asked to be.
        let small = Rect::from_min_size(pos2(0.0, 0.0), vec2(8.0, 6.0));
        assert!((filled(small, 16.0, 1, 0.0, |_, _| Color32::WHITE).calc_bounds().size() - small.size()).length() < 0.01);
    }

    /// Its edge fades, half a pixel in to half a pixel out, all the way round and at its corners too: cut off hard it was a staircase at every one of them.
    #[test]
    fn a_panels_edge_is_let_go_softly() {
        for (r, round, cols) in [
            (Rect::from_min_size(pos2(20.0, 30.0), vec2(300.0, 120.0)), 16.0, 14),
            (Rect::from_min_size(pos2(0.3, 0.7), vec2(110.0, 18.6)), 9.3, 1),
            (Rect::from_min_size(pos2(5.0, 5.0), vec2(40.0, 40.0)), 0.0, 1),
        ] {
            let soft = 0.5;
            let m = filled(r, round, cols, soft, |_, _| Color32::WHITE);
            let (gone, solid): (Vec<_>, Vec<_>) = m.vertices.iter().partition(|v| v.color == Color32::TRANSPARENT);
            let round_of = |all: &[&egui::epaint::Vertex]| all.iter().fold(Rect::NOTHING, |b, v| b.union(Rect::from_min_max(v.pos, v.pos)));
            let (inner, outer) = (round_of(&solid), round_of(&gone));
            assert!((inner.min - r.shrink(soft).min).length() < 0.01 && (inner.max - r.shrink(soft).max).length() < 0.01, "{r:?}: {inner:?}");
            assert!((outer.min - r.expand(soft).min).length() < 0.01 && (outer.max - r.expand(soft).max).length() < 0.01, "{r:?}: {outer:?}");
            // Whatever's solid at the very edge has a soft neighbour just past it: no edge of a triangle that only one has is between two solid places.
            let mut sides: std::collections::HashMap<(u32, u32), u32> = Default::default();
            for t in m.indices.chunks(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *sides.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
            for ((a, b), n) in sides {
                let (a, b) = (m.vertices[a as usize], m.vertices[b as usize]);
                let bare = n == 1 && a.color != Color32::TRANSPARENT && b.color != Color32::TRANSPARENT && (a.pos - b.pos).length() > 0.01;
                assert!(!bare, "{r:?}: cut off hard from {:?} to {:?}", a.pos, b.pos);
            }
        }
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
        LIGHT.set(9_000.0);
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
            LIGHT.set(at);
            (0..=100).map(|i| i as f32 / 100.0).max_by(|a, b| sheen(r, *a, 0.5).total_cmp(&sheen(r, *b, 0.5))).unwrap()
        };
        let (left, middle, right) = (brightest(90.0), brightest(160.0), brightest(230.0));
        assert!(left < middle && (middle - 0.5).abs() < 0.03 && right > middle, "{left} {middle} {right}");
        LIGHT.set(4_000.0);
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
        LIGHT.set(9_000.0);
    }

    /// Words can be read on what they're written on (4.5 to 1).
    #[test]
    fn words_stand_out() {
        assert!(apart(INK, c(226, 160, 48)) > 4.5, "on gold");
        for on in [TOP, FOOT, c(50, 34, 28)] {
            for ink in [col::GOLD2, col::TEXT, col::MUTED] {
                assert!(apart(ink, on) > 4.5, "{ink:?} on {on:?}: {}", apart(ink, on));
            }
        }
        assert!(apart(col::MUTED, c(34, 24, 22)) > 4.5, "a quiet button's words");
    }
}
