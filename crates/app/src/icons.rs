//! Small vector icons drawn with the painter (crisp at any DPI, no icon font needed).

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

use eframe::egui::epaint::PathStroke;
use eframe::egui::{Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

fn arc(c: Pos2, r: f32, a0: f32, a1: f32, n: usize) -> Vec<Pos2> {
    (0..=n).map(|i| {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        pos2(c.x + r * a.cos(), c.y + r * a.sin())
    })
    .collect()
}

fn slash(p: &Painter, r: Rect) {
    let s = r.size().x;
    let a = r.left_top() + vec2(s * 0.18, s * 0.18);
    let b = r.right_bottom() - vec2(s * 0.18, s * 0.18);
    p.line_segment([a, b], Stroke::new(s * 0.16, Color32::from_rgb(0x1e, 0x19, 0x16)));
    p.line_segment([a, b], Stroke::new(s * 0.09, crate::theme::LIVE()));
}

pub fn mic(p: &Painter, r: Rect, c: Color32, off: bool) {
    let s = r.width();
    let w = s * 0.11;
    let cx = r.center().x;
    let body = Rect::from_center_size(pos2(cx, r.top() + s * 0.36), vec2(s * 0.30, s * 0.46));
    p.rect_filled(body, CornerRadius::same((s * 0.15) as u8), c);
    let cup = arc(pos2(cx, r.top() + s * 0.42), s * 0.27, 0.0, PI, 16);
    p.add(Shape::line(cup, Stroke::new(w * 0.8, c)));
    p.line_segment([pos2(cx, r.top() + s * 0.69), pos2(cx, r.top() + s * 0.86)], Stroke::new(w * 0.8, c));
    p.line_segment([pos2(cx - s * 0.16, r.top() + s * 0.87), pos2(cx + s * 0.16, r.top() + s * 0.87)], Stroke::new(w * 0.8, c));
    if off {
        slash(p, r);
    }
}

pub fn headphones(p: &Painter, r: Rect, c: Color32, off: bool) {
    let s = r.width();
    let w = s * 0.09;
    let band = arc(pos2(r.center().x, r.top() + s * 0.55), s * 0.34, PI, TAU, 20);
    p.add(Shape::line(band, Stroke::new(w, c)));
    for dx in [-1.0f32, 1.0] {
        let cup = Rect::from_center_size(pos2(r.center().x + dx * s * 0.30, r.top() + s * 0.66), vec2(s * 0.17, s * 0.30));
        p.rect_filled(cup, CornerRadius::same((s * 0.06) as u8), c);
    }
    if off {
        slash(p, r);
    }
}

pub fn camera(p: &Painter, r: Rect, c: Color32, off: bool) {
    let s = r.width();
    let body = Rect::from_min_size(r.left_top() + vec2(s * 0.1, s * 0.28), vec2(s * 0.56, s * 0.44));
    p.rect_filled(body, CornerRadius::same((s * 0.08) as u8), c);
    let tri = vec![
        pos2(r.left() + s * 0.70, r.top() + s * 0.44),
        pos2(r.left() + s * 0.90, r.top() + s * 0.30),
        pos2(r.left() + s * 0.90, r.top() + s * 0.70),
        pos2(r.left() + s * 0.70, r.top() + s * 0.56),
    ];
    p.add(Shape::convex_polygon(tri, c, Stroke::NONE));
    if off {
        slash(p, r);
    }
}

/// A screen with an arrow going up out of it (share), in a light line.
pub fn screen(p: &Painter, r: Rect, c: Color32) {
    let s = r.width().min(r.height());
    let r = Rect::from_center_size(r.center(), vec2(s, s));
    let line = Stroke::new((s * 0.075).max(1.2), c);
    let mon = Rect::from_min_size(r.left_top() + vec2(s * 0.03, s * 0.12), vec2(s * 0.94, s * 0.62));
    p.rect_stroke(mon, CornerRadius::same((s * 0.12).round() as u8), line, StrokeKind::Inside);
    p.line_segment([pos2(r.center().x - s * 0.2, r.top() + s * 0.86), pos2(r.center().x + s * 0.2, r.top() + s * 0.86)], line);
    let at = mon.center();
    p.line_segment([at + vec2(0.0, s * 0.15), at - vec2(0.0, s * 0.14)], line);
    p.add(Shape::line(vec![at + vec2(-s * 0.13, -s * 0.02), at - vec2(0.0, s * 0.15), at + vec2(s * 0.13, -s * 0.02)], line));
}

pub fn gear(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let ctr = r.center();
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU;
        let d = vec2(a.cos(), a.sin());
        p.line_segment([ctr + d * s * 0.26, ctr + d * s * 0.42], Stroke::new(s * 0.13, c));
    }
    p.circle_stroke(ctr, s * 0.25, Stroke::new(s * 0.12, c));
}

/// A phone handset laid down, earpiece and mouthpiece at the bottom, on a 100-wide grid (its
/// middle at 50,28): a start point, then (control, control, end) per cubic curve, the right
/// half and then the left (the right one reflected).
const HANDSET: (Pos2, [[f32; 6]; 14]) = (
    pos2(50.0, 8.0),
    [
        [70.0, 8.0, 88.0, 14.0, 96.0, 27.0],
        [98.0, 32.0, 98.0, 38.5, 95.5, 43.0],
        [94.5, 47.0, 91.5, 48.5, 88.0, 48.5],
        [84.5, 48.5, 80.0, 48.4, 77.5, 48.0],
        [75.2, 47.6, 74.0, 46.0, 74.0, 43.5],
        [74.0, 40.5, 73.6, 37.5, 73.0, 35.0],
        [66.0, 30.0, 58.0, 27.0, 50.0, 27.0],
        [42.0, 27.0, 34.0, 30.0, 27.0, 35.0],
        [26.4, 37.5, 26.0, 40.5, 26.0, 43.5],
        [26.0, 46.0, 24.8, 47.6, 22.5, 48.0],
        [20.0, 48.4, 15.5, 48.5, 12.0, 48.5],
        [8.5, 48.5, 5.5, 47.0, 4.5, 43.0],
        [2.0, 38.5, 2.0, 32.0, 4.0, 27.0],
        [12.0, 14.0, 30.0, 8.0, 50.0, 8.0],
    ],
);

/// The handset's outline and its triangles, worked out once.
fn handset_shape() -> &'static (Vec<Pos2>, Vec<[u32; 3]>) {
    static SHAPE: OnceLock<(Vec<Pos2>, Vec<[u32; 3]>)> = OnceLock::new();
    SHAPE.get_or_init(|| {
        let pts = outline(HANDSET.0, &HANDSET.1);
        let tris = triangulate(&pts);
        (pts, tris)
    })
}

/// The handset, `scale` of `r` across, turned by `turn` about its middle: filled as triangles
/// and traced with a one-pixel line of the same color for a smooth edge (it isn't convex).
fn handset(p: &Painter, r: Rect, c: Color32, turn: f32, scale: f32) {
    let (pts, tris) = handset_shape();
    let u = r.width().min(r.height()) * scale / 94.0;
    let (sn, cs) = turn.sin_cos();
    let place = |q: Pos2| {
        let v = (q - pos2(50.0, 28.0)) * u;
        r.center() + vec2(v.x * cs - v.y * sn, v.x * sn + v.y * cs)
    };
    let placed: Vec<Pos2> = pts.iter().map(|&q| place(q)).collect();
    let mut mesh = Mesh::default();
    for &q in &placed {
        mesh.colored_vertex(q, c);
    }
    for t in tris {
        mesh.add_triangle(t[0], t[1], t[2]);
    }
    p.add(Shape::mesh(mesh));
    p.add(Shape::closed_line(placed, Stroke::new(1.0 / p.ctx().pixels_per_point(), c)));
}

/// Hang up: the handset laid down, like Discord's.
pub fn hangup(p: &Painter, r: Rect, c: Color32) {
    handset(p, r, c, 0.0, 0.96);
}

/// A phone handset tilted like a call button's, earpiece up and to the left (calling someone):
/// `hangup`'s handset, turned three eighths of a turn back.
pub fn phone(p: &Painter, r: Rect, c: Color32) {
    handset(p, r, c, -0.75 * PI, 0.84);
}

pub fn speaker(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let poly = vec![
        pos2(r.left() + s * 0.12, r.top() + s * 0.38),
        pos2(r.left() + s * 0.30, r.top() + s * 0.38),
        pos2(r.left() + s * 0.52, r.top() + s * 0.18),
        pos2(r.left() + s * 0.52, r.top() + s * 0.82),
        pos2(r.left() + s * 0.30, r.top() + s * 0.62),
        pos2(r.left() + s * 0.12, r.top() + s * 0.62),
    ];
    p.add(Shape::convex_polygon(poly, c, Stroke::NONE));
    let ctr = pos2(r.left() + s * 0.52, r.center().y);
    p.add(Shape::line(arc(ctr, s * 0.18, -0.9, 0.9, 10), Stroke::new(s * 0.08, c)));
    p.add(Shape::line(arc(ctr, s * 0.32, -0.9, 0.9, 12), Stroke::new(s * 0.08, c)));
}

/// A speaker with a slash: sound off.
pub fn speaker_off(p: &Painter, r: Rect, c: Color32) {
    speaker(p, r, c);
    slash(p, r);
}

pub fn hash(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let st = Stroke::new(s * 0.09, c);
    let (l, t) = (r.left(), r.top());
    p.line_segment([pos2(l + s * 0.42, t + s * 0.15), pos2(l + s * 0.32, t + s * 0.85)], st);
    p.line_segment([pos2(l + s * 0.70, t + s * 0.15), pos2(l + s * 0.60, t + s * 0.85)], st);
    p.line_segment([pos2(l + s * 0.18, t + s * 0.37), pos2(l + s * 0.86, t + s * 0.37)], st);
    p.line_segment([pos2(l + s * 0.14, t + s * 0.63), pos2(l + s * 0.82, t + s * 0.63)], st);
}

pub fn plus(p: &Painter, r: Rect, c: Color32, w: f32) {
    let ctr = r.center();
    let h = r.width() * 0.32;
    p.line_segment([ctr - vec2(h, 0.0), ctr + vec2(h, 0.0)], Stroke::new(w, c));
    p.line_segment([ctr - vec2(0.0, h), ctr + vec2(0.0, h)], Stroke::new(w, c));
}

pub fn close(p: &Painter, r: Rect, c: Color32) {
    let ctr = r.center();
    let h = r.width() * 0.26;
    p.line_segment([ctr - vec2(h, h), ctr + vec2(h, h)], Stroke::new(r.width() * 0.1, c));
    p.line_segment([ctr + vec2(-h, h), ctr + vec2(h, -h)], Stroke::new(r.width() * 0.1, c));
}

pub fn lock(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let body = Rect::from_min_size(r.left_top() + vec2(s * 0.2, s * 0.45), vec2(s * 0.6, s * 0.42));
    p.rect_filled(body, CornerRadius::same((s * 0.08) as u8), c);
    p.add(Shape::line(arc(pos2(r.center().x, r.top() + s * 0.45), s * 0.2, PI, TAU, 12), Stroke::new(s * 0.1, c)));
}

pub fn chat(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let b = Rect::from_min_size(r.left_top() + vec2(s * 0.12, s * 0.16), vec2(s * 0.76, s * 0.54));
    p.rect_filled(b, CornerRadius::same((s * 0.16) as u8), c);
    let tail = vec![pos2(b.left() + s * 0.18, b.bottom() - 1.0), pos2(b.left() + s * 0.12, b.bottom() + s * 0.18), pos2(b.left() + s * 0.36, b.bottom() - 1.0)];
    p.add(Shape::convex_polygon(tail, c, Stroke::NONE));
}

pub fn people(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    p.circle_filled(pos2(r.left() + s * 0.38, r.top() + s * 0.32), s * 0.14, c);
    p.add(Shape::convex_polygon(arc(pos2(r.left() + s * 0.38, r.top() + s * 0.82), s * 0.26, PI, TAU, 12), c, Stroke::NONE));
    p.circle_filled(pos2(r.left() + s * 0.70, r.top() + s * 0.36), s * 0.11, c);
    p.add(Shape::convex_polygon(arc(pos2(r.left() + s * 0.72, r.top() + s * 0.80), s * 0.19, PI, TAU, 10), c, Stroke::NONE));
}

/// One person: a head and shoulders (My Account).
pub fn person(p: &Painter, r: Rect, c: Color32) {
    let s = r.width().min(r.height());
    let ctr = r.center();
    p.circle_filled(ctr + vec2(0.0, -s * 0.17), s * 0.19, c);
    p.add(Shape::convex_polygon(arc(ctr + vec2(0.0, s * 0.47), s * 0.36, PI, TAU, 14), c, Stroke::NONE));
}

/// A bell (notifications).
pub fn bell(p: &Painter, r: Rect, c: Color32) {
    let s = r.width().min(r.height());
    let ctr = r.center();
    // The dome, its sides flaring out to the rim, and the clapper under it.
    let mut pts = arc(ctr + vec2(0.0, -s * 0.12), s * 0.26, PI, TAU, 12);
    pts.push(ctr + vec2(s * 0.28, s * 0.20));
    pts.push(ctr + vec2(s * 0.40, s * 0.30));
    pts.push(ctr + vec2(-s * 0.40, s * 0.30));
    pts.push(ctr + vec2(-s * 0.28, s * 0.20));
    p.add(Shape::convex_polygon(pts, c, Stroke::NONE));
    p.circle_filled(ctr + vec2(0.0, s * 0.38), s * 0.09, c);
    p.circle_filled(ctr + vec2(0.0, -s * 0.40), s * 0.06, c);
}

/// An "i" in a ring (about).
pub fn info(p: &Painter, r: Rect, c: Color32) {
    let s = r.width().min(r.height());
    let ctr = r.center();
    let w = (s * 0.1).max(1.3);
    p.circle_stroke(ctr, s * 0.42, Stroke::new(w, c));
    p.line_segment([ctr + vec2(0.0, -s * 0.04), ctr + vec2(0.0, s * 0.22)], Stroke::new(w * 1.15, c));
    p.circle_filled(ctr + vec2(0.0, -s * 0.2), w * 0.75, c);
}

/// A magnifying glass (search).
pub fn search(p: &Painter, r: Rect, c: Color32) {
    let s = r.width().min(r.height());
    let ctr = r.center() + vec2(-s * 0.08, -s * 0.08);
    let w = (s * 0.11).max(1.3);
    p.circle_stroke(ctr, s * 0.28, Stroke::new(w, c));
    p.line_segment([ctr + vec2(s * 0.2, s * 0.2), ctr + vec2(s * 0.44, s * 0.44)], Stroke::new(w * 1.2, c));
}

/// A magnifier with a plus in it: closer.
pub fn zoom_in(p: &Painter, r: Rect, c: Color32) {
    let s = r.width().min(r.height());
    let ctr = r.center() + vec2(-s * 0.08, -s * 0.08);
    let w = (s * 0.1).max(1.4);
    p.circle_stroke(ctr, s * 0.36, Stroke::new(w, c));
    p.line_segment([ctr + vec2(s * 0.27, s * 0.27), ctr + vec2(s * 0.56, s * 0.56)], Stroke::new(w * 1.4, c));
    p.line_segment([ctr - vec2(s * 0.17, 0.0), ctr + vec2(s * 0.17, 0.0)], Stroke::new(w, c));
    p.line_segment([ctr - vec2(0.0, s * 0.17), ctr + vec2(0.0, s * 0.17)], Stroke::new(w, c));
}

/// A person with a plus beside them (add people).
pub fn add_person(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    p.circle_filled(pos2(r.left() + s * 0.40, r.top() + s * 0.32), s * 0.15, c);
    p.add(Shape::convex_polygon(arc(pos2(r.left() + s * 0.40, r.top() + s * 0.84), s * 0.28, PI, TAU, 12), c, Stroke::NONE));
    let (cx, cy) = (r.left() + s * 0.80, r.top() + s * 0.40);
    let st = Stroke::new(s * 0.09, c);
    p.line_segment([pos2(cx - s * 0.13, cy), pos2(cx + s * 0.13, cy)], st);
    p.line_segment([pos2(cx, cy - s * 0.13), pos2(cx, cy + s * 0.13)], st);
}

pub fn signal(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    for (i, h) in [0.3f32, 0.55, 0.8].iter().enumerate() {
        let x = r.left() + s * (0.12 + i as f32 * 0.3);
        let bar = Rect::from_min_max(pos2(x, r.bottom() - s * h), pos2(x + s * 0.18, r.bottom()));
        p.rect_filled(bar, crate::theme::r(1), c);
    }
}

pub fn reply(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let pts = vec![
        pos2(r.left() + s * 0.85, r.top() + s * 0.78),
        pos2(r.left() + s * 0.80, r.top() + s * 0.55),
        pos2(r.left() + s * 0.62, r.top() + s * 0.42),
        pos2(r.left() + s * 0.22, r.top() + s * 0.42),
    ];
    p.add(Shape::line(pts, Stroke::new(s * 0.1, c)));
    p.add(Shape::line(
        vec![pos2(r.left() + s * 0.42, r.top() + s * 0.22), pos2(r.left() + s * 0.2, r.top() + s * 0.42), pos2(r.left() + s * 0.42, r.top() + s * 0.62)],
        Stroke::new(s * 0.1, c),
    ));
}

pub fn pencil(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    // (Along its length from the tip, and across it.)
    let tip = pos2(r.left() + s * 0.13, r.top() + s * 0.87);
    let at = |along: f32, across: f32| tip + vec2(along + across, across - along) * (s * std::f32::consts::FRAC_1_SQRT_2);
    let w = 0.125;
    p.add(Shape::convex_polygon(vec![at(0.0, 0.0), at(0.24, -w), at(0.72, -w), at(0.72, w), at(0.24, w)], c, Stroke::NONE));
    // Its eraser, a gap from it.
    p.add(Shape::convex_polygon(vec![at(0.79, -w), at(0.94, -w), at(0.94, w), at(0.79, w)], c, Stroke::NONE));
}

/// A small angle pointing down, turned by `turn` (radians, clockwise): what opens or closes.
pub fn chevron(p: &Painter, r: Rect, c: Color32, turn: f32) {
    let s = r.width().min(r.height());
    let rot = eframe::egui::emath::Rot2::from_angle(turn);
    let at = |x: f32, y: f32| r.center() + rot * vec2(s * x, s * y);
    p.add(Shape::line(vec![at(-0.42, -0.21), at(0.0, 0.21), at(0.42, -0.21)], Stroke::new((s * 0.16).max(1.5), c)));
}

pub fn trash(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let body = Rect::from_min_max(pos2(r.left() + s * 0.28, r.top() + s * 0.34), pos2(r.right() - s * 0.28, r.bottom() - s * 0.14));
    p.rect_filled(body, crate::theme::r(2), c);
    p.line_segment([pos2(r.left() + s * 0.2, r.top() + s * 0.26), pos2(r.right() - s * 0.2, r.top() + s * 0.26)], Stroke::new(s * 0.08, c));
    p.line_segment([pos2(r.center().x - s * 0.08, r.top() + s * 0.18), pos2(r.center().x + s * 0.08, r.top() + s * 0.18)], Stroke::new(s * 0.08, c));
}

pub fn smile(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let ctr = r.center();
    p.circle_stroke(ctr, s * 0.36, Stroke::new(s * 0.08, c));
    p.circle_filled(ctr + vec2(-s * 0.12, -s * 0.08), s * 0.05, c);
    p.circle_filled(ctr + vec2(s * 0.12, -s * 0.08), s * 0.05, c);
    p.add(Shape::line(arc(ctr + vec2(0.0, s * 0.02), s * 0.18, 0.4, PI - 0.4, 10), Stroke::new(s * 0.07, c)));
}

/// Pyr's campfire: the app icon's fire without its tile (the home button, the welcome screen).
/// Drawn from the same shapes as the icon (tools/make-icons.py), on the icon's 512 grid: two
/// logs crossed in an X seen from a little above, lit by the fire.
pub fn flame(p: &Painter, r: Rect) {
    let fire = fire();
    // The fire spans y 66-455 of the grid, flame tip to log ends: fit that to `r`, centred.
    let u = r.height() * 0.96 / 389.0;
    let at = |q: Pos2| r.center() + (q - pos2(256.0, 260.5)) * u;
    let hair = 1.0 / p.ctx().pixels_per_point();
    let cross = at(pos2(256.0, 384.0));
    let (half, radius) = (124.0 * u, 26.0 * u);
    let (sin, cos) = 17.0f32.to_radians().sin_cos();
    // B (near end at the lower left) lies under A.
    let b = (vec2(-cos, sin), vec2(sin, cos));
    log(p, cross, b, half, radius, None, hair);
    log(p, cross, (vec2(cos, sin), vec2(-sin, cos)), half, radius, None, hair);
    // The fire sits on top of the logs. egui only smooths the edges of convex shapes, and a flame is anything but; so each part
    // is filled as triangles, then traced with a one-pixel line of the same color.
    for (outline, tris, color) in [(&fire.flame, &fire.flame_tris, crate::theme::EMBER()), (&fire.core, &fire.core_tris, GOLD)] {
        let pts: Vec<Pos2> = outline.iter().map(|&q| at(q)).collect();
        let mut mesh = Mesh::default();
        for &q in &pts {
            mesh.colored_vertex(q, color);
        }
        for t in tris {
            mesh.add_triangle(t[0], t[1], t[2]);
        }
        p.add(Shape::mesh(mesh));
        p.add(Shape::closed_line(pts, Stroke::new(hair, color)));
    }
}

const GOLD: Color32 = Color32::from_rgb(0xff, 0xd2, 0x7a);
const BARK: Color32 = Color32::from_rgb(0x5a, 0x34, 0x20);
const WOOD: Color32 = Color32::from_rgb(0xc9, 0x98, 0x68);
/// Across a log, from its top edge (0) to its underside (1): where the fire catches it, the
/// side we see, the underside. LOG_SHADING in tools/make-icons.py.
const LOG_SHADING: [(f32, [u8; 3]); 4] =
    [(0.0, [0xe7, 0xa0, 0x61]), (0.22, [0xf0, 0xaa, 0x68]), (0.58, [0xb4, 0x74, 0x47]), (1.0, [0x6a, 0x3e, 0x26])];

fn log_shade(t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let i = LOG_SHADING.iter().position(|s| t <= s.0).unwrap_or(LOG_SHADING.len() - 1).max(1);
    let ((t0, c0), (t1, c1)) = (LOG_SHADING[i - 1], LOG_SHADING[i]);
    let k = (t - t0) / (t1 - t0);
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k).round() as u8;
    Color32::from_rgb(mix(c0[0], c1[0]), mix(c0[1], c1[1]), mix(c0[2], c1[2]))
}

/// One log: centred on `c`, `dir.0` pointing to its near end and `dir.1` to its underside,
/// `half` from its centre to each end. Its ends are circles seen at an angle, so ellipses
/// squashed along the log; the near one shows its cut face. Drawn from `from` along the log
/// (negative: toward the far end) to the near end; None draws all of it.
fn log(p: &Painter, c: Pos2, dir: (Vec2, Vec2), half: f32, r: f32, from: Option<f32>, hair: f32) {
    let (along, down) = dir;
    let kr = 0.53 * r;
    const STEPS: usize = 16;
    let mut shape: Vec<Vec2> = (0..=STEPS)
        .map(|i| -FRAC_PI_2 + PI * i as f32 / STEPS as f32)
        .map(|a| vec2(half + kr * a.cos(), r * a.sin()))
        .chain((0..=STEPS).map(|i| FRAC_PI_2 + PI * i as f32 / STEPS as f32).map(|a| vec2(-half + kr * a.cos(), r * a.sin())))
        .collect();
    if let Some(x0) = from {
        shape = clip(&shape, |q| q.x - x0);
    }
    let place = move |q: Vec2| c + along * q.x + down * q.y;
    // Lit top fading to the dark underside: a strip per stretch of LOG_SHADING, each colored
    // at its corners so the colors blend across it.
    let mut mesh = Mesh::default();
    for s in LOG_SHADING.windows(2) {
        let (y0, y1) = (r * (2.0 * s[0].0 - 1.0), r * (2.0 * s[1].0 - 1.0));
        let strip = clip(&clip(&shape, |q| q.y - y0), |q| y1 - q.y);
        if strip.len() < 3 {
            continue;
        }
        let first = mesh.vertices.len() as u32;
        for &q in &strip {
            mesh.colored_vertex(place(q), log_shade((q.y / r + 1.0) / 2.0));
        }
        for i in 1..strip.len() as u32 - 1 {
            mesh.add_triangle(first, first + i, first + i + 1);
        }
    }
    p.add(Shape::mesh(mesh));
    // a hairline round it, shaded the same way, for a smooth edge
    let outline: Vec<Pos2> = shape.iter().map(|&q| place(q)).collect();
    p.add(Shape::closed_line(outline, PathStroke::new_uv(hair, move |_, q: Pos2| log_shade(((q - c).dot(down) / r + 1.0) / 2.0))));
    // the cut face at the near end: a bark rim round pale wood
    let ellipse = |rx: f32, ry: f32| -> Vec<Pos2> {
        (0..32).map(|i| i as f32 / 32.0 * TAU).map(|a| place(vec2(half + rx * a.cos(), ry * a.sin()))).collect()
    };
    p.add(Shape::convex_polygon(ellipse(kr, r), BARK, Stroke::NONE));
    p.add(Shape::convex_polygon(ellipse(kr * 0.8, r * 0.84), WOOD, Stroke::NONE));
}

/// The part of a convex polygon where `side` is zero or more.
fn clip(poly: &[Vec2], side: impl Fn(Vec2) -> f32) -> Vec<Vec2> {
    let mut out = Vec::with_capacity(poly.len() + 2);
    for (i, &a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        let (sa, sb) = (side(a), side(b));
        if sa >= 0.0 {
            out.push(a);
        }
        if (sa >= 0.0) != (sb >= 0.0) {
            out.push(a + (b - a) * (sa / (sa - sb)));
        }
    }
    out
}

/// The flame and its gold heart in a 100 x 140 box, base centre at (50, 140): a start point,
/// then (control, control, end) per cubic curve. FLAME and CORE in tools/make-icons.py.
const FLAME: (Pos2, [[f32; 6]; 7]) = (
    pos2(50.0, 140.0),
    [
        [76.0, 140.0, 96.0, 121.0, 96.0, 96.0],
        [96.0, 74.0, 87.0, 60.0, 77.0, 46.0],
        [68.0, 33.0, 61.0, 19.0, 60.0, 0.0],
        [47.0, 13.0, 37.0, 31.0, 39.0, 58.0],
        [31.0, 53.0, 26.0, 45.0, 25.0, 33.0],
        [14.0, 46.0, 4.0, 65.0, 4.0, 96.0],
        [4.0, 121.0, 24.0, 140.0, 50.0, 140.0],
    ],
);
const CORE: (Pos2, [[f32; 6]; 5]) = (
    pos2(50.0, 135.0),
    [
        [63.0, 135.0, 72.0, 125.0, 72.0, 112.0],
        [72.0, 99.0, 63.0, 91.0, 56.0, 84.0],
        [51.0, 79.0, 48.0, 73.0, 47.0, 66.0],
        [40.0, 79.0, 28.0, 93.0, 28.0, 112.0],
        [28.0, 125.0, 37.0, 135.0, 50.0, 135.0],
    ],
);

/// The flame's outlines on the icon's grid (300 tall, base at 256,366) and their triangles,
/// worked out once.
struct Fire {
    flame: Vec<Pos2>,
    flame_tris: Vec<[u32; 3]>,
    core: Vec<Pos2>,
    core_tris: Vec<[u32; 3]>,
}

fn fire() -> &'static Fire {
    static FIRE: OnceLock<Fire> = OnceLock::new();
    FIRE.get_or_init(|| {
        let k = 300.0 / 140.0;
        let place = |start: Pos2, curves: &[[f32; 6]]| -> Vec<Pos2> {
            outline(start, curves).into_iter().map(|q| pos2(256.0 + (q.x - 50.0) * k, 66.0 + q.y * k)).collect()
        };
        let flame = place(FLAME.0, &FLAME.1);
        let core = place(CORE.0, &CORE.1);
        Fire { flame_tris: triangulate(&flame), flame, core_tris: triangulate(&core), core }
    })
}

/// Points along a closed run of cubic curves (the last one ends where the first starts).
fn outline(start: Pos2, curves: &[[f32; 6]]) -> Vec<Pos2> {
    const STEPS: usize = 12;
    let mut pts = vec![start];
    let mut p0 = start;
    for c in curves {
        let (p1, p2, p3) = (pos2(c[0], c[1]), pos2(c[2], c[3]), pos2(c[4], c[5]));
        for i in 1..=STEPS {
            let t = i as f32 / STEPS as f32;
            let s = 1.0 - t;
            pts.push((p0.to_vec2() * (s * s * s) + p1.to_vec2() * (3.0 * s * s * t) + p2.to_vec2() * (3.0 * s * t * t) + p3.to_vec2() * (t * t * t)).to_pos2());
        }
        p0 = p3;
    }
    pts.pop(); // back at the start
    pts
}

/// Triangles covering a simple polygon, by ear clipping (a few dozen points, done once).
fn triangulate(pts: &[Pos2]) -> Vec<[u32; 3]> {
    let cross = |a: Pos2, b: Pos2, c: Pos2| (b - a).x * (c - a).y - (b - a).y * (c - a).x;
    let mut ring: Vec<usize> = (0..pts.len()).collect();
    // Wind it so that corners pointing out turn the positive way.
    let area: f32 = (0..pts.len()).map(|i| cross(Pos2::ZERO, pts[i], pts[(i + 1) % pts.len()])).sum();
    if area < 0.0 {
        ring.reverse();
    }
    let mut tris = Vec::with_capacity(pts.len());
    while ring.len() > 3 {
        let m = ring.len();
        let ear = (0..m).find(|&i| {
            let (a, b, c) = (pts[ring[(i + m - 1) % m]], pts[ring[i]], pts[ring[(i + 1) % m]]);
            cross(a, b, c) > 0.0
                && !ring.iter().any(|&j| {
                    let q = pts[j];
                    q != a && q != b && q != c && cross(a, b, q) >= 0.0 && cross(b, c, q) >= 0.0 && cross(c, a, q) >= 0.0
                })
        });
        let Some(i) = ear else { break }; // not a simple polygon: draw what we have
        tris.push([ring[(i + m - 1) % m] as u32, ring[i] as u32, ring[(i + 1) % m] as u32]);
        ring.remove(i);
    }
    if ring.len() == 3 {
        tris.push([ring[0] as u32, ring[1] as u32, ring[2] as u32]);
    }
    tris
}

pub fn crown(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let base = Rect::from_min_max(pos2(r.left() + s * 0.15, r.top() + s * 0.55), pos2(r.right() - s * 0.15, r.bottom() - s * 0.18));
    p.rect_filled(base, crate::theme::r(1), c);
    for (x0, x1, tip) in [(0.15f32, 0.45f32, 0.30f32), (0.35, 0.65, 0.50), (0.55, 0.85, 0.70)] {
        let tri = vec![
            pos2(r.left() + s * x0, r.top() + s * 0.58),
            pos2(r.left() + s * tip, r.top() + s * 0.22),
            pos2(r.left() + s * x1, r.top() + s * 0.58),
        ];
        p.add(Shape::convex_polygon(tri, c, Stroke::NONE));
    }
}

/// The Owner's crown by their name, as 0.13.28 draws it (0.13.6: "a new drawn gold crown,
/// jewelled"), traced off its member list at six times the size: three gold points with a ball
/// on each, a band with a red stone between two blue ones, a glint down the middle point, all
/// outlined in dark brown, in a faint gold glow. `cx`: its middle; `top`: the top of its middle
/// ball's outline; `k`: its size (1: the member list's, 18.9 by 12.8 with its outline). Where
/// to put it by a name: `crown_after`.
pub fn crown_jewelled(p: &Painter, cx: f32, top: f32, k: f32) {
    let at = |u: f32, v: f32| pos2(cx + (u - 9.47) * k, top + v * k);
    let out = Color32::from_rgb(0x6a, 0x3c, 0x06);
    let w = Stroke::new(0.83 * k, out);
    // The glow: gold, faint, from the crown's middle out to 13.6 (its most 11.5% at the middle).
    {
        let c = at(9.47, 6.6);
        let r = 13.6 * k;
        let mut m = Mesh::default();
        let col = |a: f32| Color32::from_rgba_unmultiplied(255, 198, 65, (a * 255.0).round() as u8);
        let rings = [0.0f32, 0.17, 0.33, 0.5, 0.67, 0.83, 1.0];
        let n = 48;
        m.colored_vertex(c, col(0.115));
        for (j, &f) in rings.iter().enumerate().skip(1) {
            let a = 0.115 * (1.0 - f * f).max(0.0).powf(1.15);
            for i in 0..n {
                let t = std::f32::consts::TAU * i as f32 / n as f32;
                m.colored_vertex(c + vec2(t.cos(), t.sin()) * r * f, col(a));
            }
            let base = 1 + (j as u32 - 1) * n;
            for i in 0..n {
                let (a0, a1) = (base + i, base + (i + 1) % n);
                if j == 1 {
                    m.add_triangle(0, a0, a1);
                } else {
                    let (b0, b1) = (a0 - n, a1 - n);
                    m.add_triangle(b0, a0, a1);
                    m.add_triangle(b0, a1, b1);
                }
            }
        }
        p.add(Shape::mesh(m));
    }
    // The body: three points (their tips under the balls) down to the band; gold, light at the top
    // and darker toward the band (0.13.28's, row by row: 247,212,114 at 4.0 down to 227,165,52 at
    // 8.67), outlined over its edge. (Fitted to 0.13.28's at six times the size, pixel by pixel:
    // 1.25% of them off; and at its own size, the outline over the gold as 0.13.28's darkens it.)
    let pts = [(2.631, 10.315), (1.875, 3.83), (6.047, 7.001), (9.44, 1.845), (12.833, 7.001), (17.005, 3.83), (16.249, 10.315)];
    let grad = |v: f32| {
        let f = (v - 4.0) / 4.67;
        let ch = |a: f32, b: f32| (a + (b - a) * f).clamp(0.0, 255.0).round() as u8;
        Color32::from_rgb(ch(247.0, 227.0), ch(212.0, 165.0), ch(114.0, 52.0))
    };
    {
        let mut m = Mesh::default();
        for (u, v) in pts {
            m.colored_vertex(at(u, v), grad(v));
        }
        // (Four convex pieces: the left point, the middle point, the right point, and under them.)
        for t in [[0u32, 1, 2], [2, 3, 4], [4, 5, 6], [0, 2, 4], [0, 4, 6]] {
            m.add_triangle(t[0], t[1], t[2]);
        }
        p.add(Shape::mesh(m));
    }
    p.add(Shape::closed_line(pts.iter().map(|&(u, v)| at(u, v)).collect(), w));
    // The glint down the middle point's left side.
    p.line_segment([at(9.15, 3.67), at(7.45, 6.6)], Stroke::new(0.75 * k, Color32::from_rgba_unmultiplied(255, 255, 255, 140)));
    // The band, its top lighter, outlined over its edge (on whole pixels, as egui puts a
    // rectangle, and as 0.13.28's is: its edges crisp at its own size).
    let band = Rect::from_min_max(at(2.415, 9.415), at(16.585, 12.415));
    p.rect_filled(band, 0.0, Color32::from_rgb(0xf6, 0xc0, 0x3a));
    p.rect_filled(Rect::from_min_max(band.min, at(16.585, 10.83)), 0.0, Color32::from_rgb(0xfb, 0xd6, 0x66));
    p.rect_stroke(band, 0.0, w, StrokeKind::Middle);
    // The stones: blue, red (bigger), blue, each ringed in the outline's brown (a thinner ring), with
    // a light at its top left (white, two thirds through).
    for (u, r, ring, c) in [
        (5.6, 0.9, 0.72, Color32::from_rgb(0x3a, 0x7a, 0xff)),
        (9.47, 1.17, 0.68, Color32::from_rgb(0xe8, 0x2a, 0x4a)),
        (13.34, 0.9, 0.72, Color32::from_rgb(0x3a, 0x7a, 0xff)),
    ] {
        let o = at(u, 10.9);
        p.circle(o, r * k, c, Stroke::new(ring * k, out));
        p.circle_filled(o + vec2(-0.32, -0.45) * r * k, 0.45 * r * k, Color32::from_rgba_unmultiplied(255, 255, 255, 168));
    }
    // The balls on the points, ringed as the stones (egui rings a circle outside its edge).
    for (u, v) in [(1.86, 3.36), (9.47, 1.80), (17.08, 3.36)] {
        p.circle(at(u, v), 1.04 * k, Color32::from_rgb(0xff, 0xe6, 0x8a), Stroke::new(0.81 * k, out));
    }
}

/// Where the Owner's crown goes after a name that ends at `x` on a row whose middle is `y`, and
/// how much room it takes there (0.13.28's member list: its middle 14 after the name, the top of
/// its middle ball 8 over the row's middle).
pub fn crown_after(p: &Painter, x: f32, y: f32, k: f32) -> f32 {
    crown_jewelled(p, x + 14.01 * k, y - 8.0 * k, k);
    24.0 * k
}

/// A cloud (renting a server).
pub fn cloud(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let base = r.top() + s * 0.68;
    p.circle_filled(pos2(r.left() + s * 0.34, base - s * 0.12), s * 0.17, c);
    p.circle_filled(pos2(r.left() + s * 0.55, base - s * 0.22), s * 0.23, c);
    p.circle_filled(pos2(r.left() + s * 0.74, base - s * 0.10), s * 0.15, c);
    p.rect_filled(Rect::from_min_max(pos2(r.left() + s * 0.20, base - s * 0.14), pos2(r.left() + s * 0.86, base + s * 0.05)), CornerRadius::same((s * 0.09) as u8), c);
}

/// A rack server (a machine you already have).
pub fn server(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    for (i, y) in [0.20f32, 0.52].iter().enumerate() {
        let b = Rect::from_min_size(pos2(r.left() + s * 0.14, r.top() + s * y), vec2(s * 0.72, s * 0.26));
        p.rect_stroke(b, CornerRadius::same((s * 0.05) as u8), Stroke::new(s * 0.07, c), StrokeKind::Inside);
        p.circle_filled(pos2(b.right() - s * 0.14, b.center().y), s * 0.045, if i == 0 { crate::theme::ONLINE() } else { c });
        p.line_segment([pos2(b.left() + s * 0.12, b.center().y), pos2(b.left() + s * 0.34, b.center().y)], Stroke::new(s * 0.06, c));
    }
}

/// Two chain links (joining with an invite link).
pub fn link(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let stroke = Stroke::new(s * 0.10, c);
    // A capsule along the diagonal, as a closed outline.
    let capsule = |center: Pos2| {
        let (len, rad) = (s * 0.17, s * 0.15);
        let dir = vec2(1.0, -1.0).normalized();
        let n = vec2(dir.y, -dir.x);
        let a = center - dir * len;
        let b = center + dir * len;
        let base = n.y.atan2(n.x);
        let mut pts = Vec::new();
        for i in 0..=12 {
            let t = base + PI * i as f32 / 12.0;
            pts.push(b + vec2(t.cos(), t.sin()) * rad);
        }
        for i in 0..=12 {
            let t = base + PI + PI * i as f32 / 12.0;
            pts.push(a + vec2(t.cos(), t.sin()) * rad);
        }
        Shape::closed_line(pts, stroke)
    };
    p.add(capsule(r.center() + vec2(-s * 0.13, s * 0.13)));
    p.add(capsule(r.center() + vec2(s * 0.13, -s * 0.13)));
}

/// A paper plane pointing right: send the message.
pub fn send(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let ctr = r.center();
    let nose = ctr + vec2(s * 0.44, 0.0);
    let notch = ctr + vec2(-s * 0.16, 0.0);
    // Two wings meeting along the fold, clockwise (egui's preferred winding).
    p.add(Shape::convex_polygon(vec![nose, ctr + vec2(-s * 0.40, s * 0.38), notch], c, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![nose, notch, ctr + vec2(-s * 0.40, -s * 0.38)], c, Stroke::NONE));
}

/// Two arrows chasing each other round a circle (Check for updates). `turn` spins it, in
/// radians.
pub fn refresh(p: &Painter, r: Rect, c: Color32, turn: f32) {
    let s = r.width().min(r.height());
    let ctr = r.center();
    let rad = s * 0.32;
    let w = (s * 0.09).max(1.6);
    let at = |a: f32, k: f32| pos2(ctr.x + (rad + k) * a.cos(), ctr.y + (rad + k) * a.sin());
    for half in [0.0, PI] {
        let a0 = turn + half + 0.35;
        let a1 = turn + half + PI - 0.55;
        p.add(Shape::line(arc(ctr, rad, a0, a1, 12), Stroke::new(w, c)));
        // The arrowhead, pointing on round (clockwise on screen), wound clockwise.
        let h = s * 0.14;
        p.add(Shape::convex_polygon(vec![at(a1 + 0.42, 0.0), at(a1, -h), at(a1, h)], c, Stroke::NONE));
    }
}

/// A down arrow into a tray (an update to download). `drop` nudges the arrow down (0 to 1) for
/// a little bounce.
pub fn download(p: &Painter, r: Rect, c: Color32, drop: f32) {
    let s = r.width().min(r.height());
    let ctr = r.center();
    let w = (s * 0.13).max(1.4);
    let st = Stroke::new(w, c);
    let dy = drop.clamp(0.0, 1.0) * s * 0.08;
    let tip = ctr + vec2(0.0, s * 0.14 + dy);
    p.line_segment([ctr + vec2(0.0, -s * 0.40 + dy), tip], st);
    p.add(Shape::line(vec![tip + vec2(-s * 0.24, -s * 0.24), tip, tip + vec2(s * 0.24, -s * 0.24)], st));
    p.add(Shape::line(
        vec![ctr + vec2(-s * 0.40, s * 0.18), ctr + vec2(-s * 0.40, s * 0.40), ctr + vec2(s * 0.40, s * 0.40), ctr + vec2(s * 0.40, s * 0.18)],
        st,
    ));
}

/// A door frame with an arrow going out of it (leave).
pub fn leave(p: &Painter, r: Rect, c: Color32) {
    let s = r.width().min(r.height());
    let ctr = r.center();
    let w = (s * 0.11).max(1.3);
    let st = Stroke::new(w, c);
    // The frame, open on the right where the arrow goes out.
    p.add(Shape::line(
        vec![ctr + vec2(s * 0.06, -s * 0.24), ctr + vec2(s * 0.06, -s * 0.40), ctr + vec2(-s * 0.40, -s * 0.40), ctr + vec2(-s * 0.40, s * 0.40), ctr + vec2(s * 0.06, s * 0.40), ctr + vec2(s * 0.06, s * 0.24)],
        st,
    ));
    let tip = ctr + vec2(s * 0.42, 0.0);
    p.line_segment([ctr + vec2(-s * 0.16, 0.0), tip], st);
    p.add(Shape::line(vec![tip + vec2(-s * 0.18, -s * 0.18), tip, tip + vec2(-s * 0.18, s * 0.18)], st));
}

/// An exclamation mark in a ring (something went wrong).
pub fn alert(p: &Painter, r: Rect, c: Color32) {
    let s = r.width().min(r.height());
    let ctr = r.center();
    let w = (s * 0.11).max(1.3);
    p.circle_stroke(ctr, s * 0.42, Stroke::new(w, c));
    p.line_segment([ctr + vec2(0.0, -s * 0.22), ctr + vec2(0.0, s * 0.06)], Stroke::new(w * 1.1, c));
    p.circle_filled(ctr + vec2(0.0, s * 0.22), w * 0.75, c);
}

/// A jigsaw piece (Plugins).
pub fn puzzle(p: &Painter, r: Rect, c: Color32) {
    let s = r.width().min(r.height());
    let o = r.center() - vec2(s / 2.0, s / 2.0);
    let at = |x: f32, y: f32| o + vec2(x * s, y * s);
    // The body, a little rounded, with a round knob on a neck on top and on the right.
    let body = Rect::from_min_max(at(0.08, 0.32), at(0.70, 0.94));
    p.rect_filled(body, CornerRadius::same((s * 0.09) as u8), c);
    p.rect_filled(Rect::from_min_max(at(0.32, 0.18), at(0.46, 0.34)), CornerRadius::ZERO, c);
    p.circle_filled(at(0.39, 0.16), s * 0.13, c);
    p.rect_filled(Rect::from_min_max(at(0.68, 0.56), at(0.84, 0.70)), CornerRadius::ZERO, c);
    p.circle_filled(at(0.84, 0.63), s * 0.13, c);
}

/// A tick (in a checkbox).
pub fn tick(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let pts = vec![r.left_top() + vec2(s * 0.22, s * 0.52), r.left_top() + vec2(s * 0.42, s * 0.72), r.left_top() + vec2(s * 0.78, s * 0.30)];
    p.add(Shape::line(pts, Stroke::new(s * 0.14, c)));
}

/// A tick in a circle (a finished step).
pub fn done(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    p.circle_filled(r.center(), s * 0.45, c);
    let pts = vec![r.left_top() + vec2(s * 0.28, s * 0.52), r.left_top() + vec2(s * 0.44, s * 0.67), r.left_top() + vec2(s * 0.72, s * 0.36)];
    p.add(Shape::line(pts, Stroke::new(s * 0.11, Color32::from_rgb(0x1b, 0x14, 0x11))));
}

/// A cross in a circle (a failed step).
pub fn failed(p: &Painter, r: Rect) {
    let s = r.width();
    p.circle_filled(r.center(), s * 0.45, crate::theme::LIVE());
    let k = s * 0.17;
    let st = Stroke::new(s * 0.1, Color32::WHITE);
    p.line_segment([r.center() + vec2(-k, -k), r.center() + vec2(k, k)], st);
    p.line_segment([r.center() + vec2(-k, k), r.center() + vec2(k, -k)], st);
}

/// Four corner brackets: full screen (or, with `exit`, pointing inward to leave it).
pub fn fullscreen(p: &Painter, r: Rect, c: Color32, exit: bool) {
    let s = Stroke::new(2.0f32, c);
    let l = r.width() * 0.32;
    for (corner, dx, dy) in [
        (r.left_top(), 1.0, 1.0),
        (r.right_top(), -1.0, 1.0),
        (r.left_bottom(), 1.0, -1.0),
        (r.right_bottom(), -1.0, -1.0),
    ] {
        // The bend sits on the corner (enter) or a bracket's length in from it (exit).
        let k = if exit { corner + vec2(dx * l, dy * l) } else { corner };
        let (sx, sy) = if exit { (-dx, -dy) } else { (dx, dy) };
        p.line_segment([k, k + vec2(sx * l, 0.0)], s);
        p.line_segment([k, k + vec2(0.0, sy * l)], s);
    }
}

/// A five-pointed star, filled (a favorite) or outlined.
pub fn star(p: &Painter, r: Rect, c: Color32, filled: bool) {
    let ctr = r.center() + vec2(0.0, r.height() * 0.04);
    let outer = r.width().min(r.height()) * 0.5;
    let inner = outer * 0.42;
    let pts: Vec<Pos2> = (0..10)
        .map(|i| {
            let a = -FRAC_PI_2 + i as f32 * PI / 5.0;
            let rad = if i % 2 == 0 { outer } else { inner };
            pos2(ctr.x + rad * a.cos(), ctr.y + rad * a.sin())
        })
        .collect();
    if filled {
        // A fan from the middle (a star isn't convex, so one polygon would fill it wrong).
        let mut mesh = Mesh::default();
        mesh.colored_vertex(ctr, c);
        for q in &pts {
            mesh.colored_vertex(*q, c);
        }
        for i in 0..10u32 {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 10);
        }
        p.add(Shape::mesh(mesh));
    } else {
        p.add(Shape::closed_line(pts, Stroke::new((outer * 0.16).max(1.2), c)));
    }
}

/// A painter's palette with four dabs of paint (skins).
pub fn palette(p: &Painter, r: Rect) {
    let rad = r.width().min(r.height()) * 0.5;
    let c = r.center();
    p.circle_filled(c, rad, Color32::from_rgb(0xe9, 0xdc, 0xc8));
    // The thumb hole.
    p.circle_filled(c + vec2(rad * 0.38, rad * 0.38), rad * 0.2, crate::theme::ELEV2());
    let dabs = [Color32::from_rgb(0xe5, 0x48, 0x4d), Color32::from_rgb(0xff, 0xb3, 0x47), Color32::from_rgb(0x6c, 0xc0, 0x70), Color32::from_rgb(0x6a, 0x8c, 0xff)];
    for (i, col) in dabs.into_iter().enumerate() {
        let a = PI * (0.85 + i as f32 * 0.33);
        p.circle_filled(pos2(c.x + rad * 0.58 * a.cos(), c.y + rad * 0.58 * a.sin()), rad * 0.17, col);
    }
}

/// A painter's palette in one color, its thumb hole and dabs of paint cut out to `bg` (what's
/// under it): the rail's Skins button.
pub fn palette_mono(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let rad = r.width().min(r.height()) * 0.5;
    let ctr = r.center();
    p.circle_filled(ctr, rad, c);
    p.circle_filled(ctr + vec2(rad * 0.38, rad * 0.38), rad * 0.2, bg);
    for i in 0..4 {
        let a = PI * (0.85 + i as f32 * 0.33);
        p.circle_filled(pos2(ctr.x + rad * 0.58 * a.cos(), ctr.y + rad * 0.58 * a.sin()), rad * 0.15, bg);
    }
}

/// A rounded square: stop.
pub fn stop(p: &Painter, r: Rect, c: Color32) {
    let s = r.width().min(r.height());
    p.rect_filled(Rect::from_center_size(r.center(), vec2(s * 0.62, s * 0.62)), CornerRadius::same((s * 0.12) as u8), c);
}

/// The soundboard: a 2×2 board, three pads and a sound coming off where the fourth would be. All
/// of it in one square, so it sits in the middle of whatever it's on.
pub fn soundboard(p: &Painter, r: Rect, c: Color32) {
    let s = r.width().min(r.height()) * 0.92;
    let o = Rect::from_center_size(r.center(), vec2(s, s)).min;
    let pad = s * 0.42;
    let step = s - pad;
    let w = (s * 0.075).max(1.2);
    let round = CornerRadius::same((s * 0.1).round() as u8);
    for (i, j) in [(0, 0), (0, 1), (1, 1)] {
        let q = Rect::from_min_size(o + vec2(i as f32 * step, j as f32 * step), vec2(pad, pad));
        p.rect_stroke(q, round, Stroke::new(w, c), StrokeKind::Inside);
    }
    // Two waves out of the last one's inner corner, filling it to its edges.
    let k = o + vec2(step + w * 0.5, pad - w * 0.5);
    p.circle_filled(k + vec2(w * 0.35, -w * 0.35), w * 0.95, c);
    for rad in [pad * 0.52, pad - w] {
        p.add(Shape::line(arc(k, rad, -FRAC_PI_2, 0.0, 12), Stroke::new(w, c)));
    }
}

/// A mixing desk's faders: three grooves, each with its cap at another height.
pub fn mixer(p: &Painter, r: Rect, c: Color32) {
    let s = r.width().min(r.height());
    let r = Rect::from_center_size(r.center(), vec2(s, s));
    let w = (s * 0.09).max(1.2);
    for (i, at) in [0.62f32, 0.3, 0.5].into_iter().enumerate() {
        let x = r.left() + s * (0.2 + 0.3 * i as f32);
        let (top, bottom) = (r.top() + s * 0.08, r.bottom() - s * 0.08);
        p.line_segment([pos2(x, top), pos2(x, bottom)], Stroke::new(w, c.gamma_multiply(0.55)));
        let y = top + (bottom - top) * at;
        p.rect_filled(Rect::from_center_size(pos2(x, y), vec2(s * 0.26, s * 0.15)), CornerRadius::same((s * 0.04) as u8), c);
    }
}

pub fn clock(p: &Painter, r: Rect, c: Color32) {
    let s = Stroke::new(1.8f32, c);
    let rad = r.width().min(r.height()) / 2.0;
    p.circle_stroke(r.center(), rad - 1.0, s);
    p.line_segment([r.center(), r.center() + vec2(0.0, -rad * 0.55)], s);
    p.line_segment([r.center(), r.center() + vec2(rad * 0.45, rad * 0.2)], s);
}

pub fn gif(p: &Painter, r: Rect, c: Color32) {
    p.rect_stroke(r.shrink(1.0), 3.0, Stroke::new(1.6f32, c), StrokeKind::Inside);
    p.text(r.center(), eframe::egui::Align2::CENTER_CENTER, "GIF", crate::theme::bold_font(r.height() * 0.42), c);
}

pub fn eye(p: &Painter, r: Rect, c: Color32) {
    let s = Stroke::new(1.6f32, c);
    let (cx, cy, w, h) = (r.center().x, r.center().y, r.width() / 2.0, r.height() / 2.0);
    let top: Vec<Pos2> = (0..=12).map(|i| {
        let t = i as f32 / 12.0 * PI;
        pos2(cx - w * t.cos(), cy - h * 0.85 * t.sin())
    }).collect();
    let bottom: Vec<Pos2> = (0..=12).map(|i| {
        let t = i as f32 / 12.0 * PI;
        pos2(cx - w * t.cos(), cy + h * 0.85 * t.sin())
    }).collect();
    p.add(Shape::line(top, s));
    p.add(Shape::line(bottom, s));
    p.circle_filled(r.center(), h * 0.45, c);
}

/// A monitor on its stand (the share picker's, 0.13.14), in proportion to `r`.
pub fn monitor(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let stroke = Stroke::new((s * 0.09).max(1.4), c);
    let min = r.min + vec2(s * 0.06, s * 0.12);
    let screen = Rect::from_min_max(min, min + vec2(s * 0.88, s * 0.56));
    p.rect_stroke(screen, CornerRadius::same((s * 0.08) as u8), stroke, StrokeKind::Inside);
    let cx = (r.max.x + r.min.x) * 0.5;
    p.line_segment([pos2(cx, screen.max.y), pos2(cx, r.min.y + s * 0.82)], stroke);
    let y = r.min.y + s * 0.84;
    p.line_segment([pos2(cx - s * 0.22, y), pos2(cx + s * 0.22, y)], stroke);
}

/// A window: its frame, its title bar and the three dots on it (the share picker's, 0.13.14).
pub fn window(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let stroke = Stroke::new((s * 0.09).max(1.4), c);
    let min = r.min + vec2(s * 0.05, s * 0.14);
    let frame = Rect::from_min_max(min, min + vec2(s * 0.9, s * 0.72));
    p.rect_stroke(frame, CornerRadius::same((s * 0.1) as u8), stroke, StrokeKind::Inside);
    let y = s * 0.25 + min.y;
    p.line_segment([pos2(min.x, y), pos2(frame.max.x, y)], stroke);
    let dot = (s * 0.045).max(1.0);
    let first = min + vec2(s * 0.17, s * 0.13);
    p.circle_filled(first, dot, c);
    p.circle_filled(pos2(s * 0.3 + min.x, first.y), dot, c);
    p.circle_filled(pos2(s * 0.43 + min.x, first.y), dot, c);
}

/// A test picture's seven colour bars (the share picker's, 0.13.14), each overlapping the next by
/// half a pixel so no seam shows between them.
pub fn test_pattern(p: &Painter, r: Rect) {
    const BARS: [Color32; 7] = [
        Color32::from_rgb(0xe8, 0xe8, 0xe8),
        Color32::from_rgb(0xe8, 0xd0, 0x30),
        Color32::from_rgb(0x30, 0xc8, 0xd0),
        Color32::from_rgb(0x40, 0xc0, 0x40),
        Color32::from_rgb(0xd0, 0x40, 0xc8),
        Color32::from_rgb(0xd8, 0x40, 0x40),
        Color32::from_rgb(0x40, 0x50, 0xd8),
    ];
    let s = r.width();
    let x0 = s * 0.05 + r.min.x;
    let bar = ((s * 0.9 + x0) - x0) / 7.0;
    let y0 = s * 0.16 + r.min.y;
    let y1 = ((s * 0.68 + y0) - y0) + y0;
    for (i, c) in BARS.into_iter().enumerate() {
        let x = i as f32 * bar + x0;
        p.rect_filled(Rect::from_min_max(pos2(x, y0), pos2((0.5 + bar) + x, y1)), 0, c);
    }
}
