//! The casino's pictures, drawn here (crisp at any size, nothing to ship): Pyr Sevens' symbols
//! (painted once with tiny-skia, gradients and all, then kept as textures), dice, and the small
//! pictures on the floor's game tiles.

use eframe::egui::{self, Align2, Color32, ColorImage, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions, pos2, vec2};
use pyr_poker::casino::slots;
use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, Point, RadialGradient, SpreadMode, Stroke as SkStroke, Transform};

use super::col;
use crate::theme;

const PX: u32 = 192;

/// A dealing shoe, from over it (0.16.29; it was a brown box with a card on it): black lacquer edged in brass, the house's mark on its lid, the next cards
/// lying in its mouth, `cw` wide, the top one's middle at `mouth`. That's where they come out of.
pub fn shoe(p: &egui::Painter, mouth: Pos2, cw: f32) {
    use super::look;
    let ch = 1.4 * cw;
    let lid = Rect::from_min_max(mouth - vec2(0.80 * cw, 1.20 * ch), mouth + vec2(0.80 * cw, 0.02 * ch));
    let round = 0.15 * cw;
    look::shadow(p, lid.expand2(vec2(1.0, 0.0)), round, 0.85);
    // The plate they run out on.
    let lip = Rect::from_min_max(pos2(mouth.x - 0.66 * cw, lid.bottom() - 0.2 * ch), mouth + vec2(0.66 * cw, 0.60 * ch));
    look::fill(p, lip, 0.10 * cw, 1, |_, y| super::mix(Color32::from_rgb(44, 28, 24), Color32::from_rgb(18, 11, 12), y));
    look::gold_rim(p, lip, 0.10 * cw, 1.0, 0.0);
    for under in [2.0, 1.0, 0.0] {
        crate::poker::cards::back(p, Rect::from_center_size(mouth + vec2(0.0, -0.022 * ch * under), vec2(cw, ch)), "");
    }
    // The lid, over the half of them that's still inside, and its shadow on the rest.
    super::vgrad(p, Rect::from_min_max(pos2(lip.left(), lid.bottom()), pos2(lip.right(), lid.bottom() + 0.16 * ch)), Color32::from_black_alpha(150), Color32::TRANSPARENT);
    let (top, foot) = (Color32::from_rgb(74, 44, 36), Color32::from_rgb(20, 11, 13));
    look::fill(p, lid, round, 18, |x, y| super::mix(super::mix(top, foot, y.sqrt()), Color32::WHITE, 0.05 + 0.24 * look::sheen(lid, x, y)));
    look::gold_rim(p, lid, round, (0.035 * cw).max(1.25), 0.45);
    look::rim(p, lid.shrink(0.12 * cw), 0.08 * cw, 1.0, |_, out, _| col::GOLD.gamma_multiply(0.38 - 0.22 * out.y));
    // (Its near edge, where the cards go under: brass.)
    let edge = Rect::from_min_max(pos2(lid.left() + 0.10 * cw, lid.bottom() - 0.07 * ch), pos2(lid.right() - 0.10 * cw, lid.bottom() - 0.02 * ch));
    look::fill(p, edge, 0.5 * edge.height(), 12, |x, y| super::mix(super::mix(Color32::from_rgb(255, 226, 150), Color32::from_rgb(134, 84, 26), y), Color32::WHITE, 0.5 * look::sheen(edge, x, y)));
    crate::poker::mark::icon(p, lid.center() - vec2(0.0, 0.05 * ch), 0.62 * cw, col::GOLD2.gamma_multiply(0.80));
}

fn paint_solid(r: u8, g: u8, b: u8, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(r, g, b, a);
    p.anti_alias = true;
    p
}

fn radial_paint(cx: f32, cy: f32, rad: f32, stops: &[(f32, [u8; 4])]) -> Paint<'static> {
    let mut p = Paint::default();
    p.anti_alias = true;
    let st = stops.iter().map(|(t, c)| GradientStop::new(*t, Color::from_rgba8(c[0], c[1], c[2], c[3]))).collect();
    if let Some(sh) = RadialGradient::new(Point::from_xy(cx - rad * 0.3, cy - rad * 0.35), Point::from_xy(cx, cy), rad, st, SpreadMode::Pad, Transform::identity()) {
        p.shader = sh;
    }
    p
}

fn linear_paint(x0: f32, y0: f32, x1: f32, y1: f32, stops: &[(f32, [u8; 4])]) -> Paint<'static> {
    let mut p = Paint::default();
    p.anti_alias = true;
    let st = stops.iter().map(|(t, c)| GradientStop::new(*t, Color::from_rgba8(c[0], c[1], c[2], c[3]))).collect();
    if let Some(sh) = LinearGradient::new(Point::from_xy(x0, y0), Point::from_xy(x1, y1), st, SpreadMode::Pad, Transform::identity()) {
        p.shader = sh;
    }
    p
}

fn circle(pm: &mut Pixmap, x: f32, y: f32, r: f32, paint: &Paint, t: Transform) {
    let mut pb = PathBuilder::new();
    pb.push_circle(x, y, r);
    if let Some(path) = pb.finish() {
        pm.fill_path(&path, paint, FillRule::Winding, t, None);
    }
}

fn oval(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, paint: &Paint, t: Transform) {
    let mut pb = PathBuilder::new();
    if let Some(r) = tiny_skia::Rect::from_xywh(x - w / 2.0, y - h / 2.0, w, h) {
        pb.push_oval(r);
    }
    if let Some(path) = pb.finish() {
        pm.fill_path(&path, paint, FillRule::Winding, t, None);
    }
}

fn poly(pm: &mut Pixmap, pts: &[(f32, f32)], paint: &Paint, t: Transform) {
    let mut pb = PathBuilder::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        if i == 0 {
            pb.move_to(*x, *y);
        } else {
            pb.line_to(*x, *y);
        }
    }
    pb.close();
    if let Some(path) = pb.finish() {
        pm.fill_path(&path, paint, FillRule::Winding, t, None);
    }
}

fn stroke_path(pm: &mut Pixmap, pb: PathBuilder, paint: &Paint, width: f32, t: Transform) {
    if let Some(path) = pb.finish() {
        let s = SkStroke { width, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
        pm.stroke_path(&path, paint, &s, t, None);
    }
}

/// A symbol on a 200-unit square.
fn draw_symbol(sym: u8) -> Option<ColorImage> {
    let mut pm = Pixmap::new(PX, PX)?;
    let k = PX as f32 / 200.0;
    let t = Transform::from_scale(k, k);
    let white = paint_solid(255, 255, 255, 200);
    match sym {
        slots::CHERRY => {
            let stem = paint_solid(0x2e, 0x7d, 0x32, 255);
            let mut pb = PathBuilder::new();
            pb.move_to(72.0, 118.0);
            pb.quad_to(80.0, 70.0, 118.0, 38.0);
            pb.move_to(132.0, 124.0);
            pb.quad_to(128.0, 80.0, 118.0, 38.0);
            stroke_path(&mut pm, pb, &stem, 7.0, t);
            let leaf = linear_paint(118.0, 30.0, 165.0, 55.0, &[(0.0, [0x5c, 0xc0, 0x4a, 255]), (1.0, [0x1d, 0x6b, 0x2a, 255])]);
            let mut pb = PathBuilder::new();
            pb.move_to(118.0, 40.0);
            pb.quad_to(140.0, 18.0, 170.0, 40.0);
            pb.quad_to(145.0, 62.0, 118.0, 40.0);
            pb.close();
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, &leaf, FillRule::Winding, t, None);
            }
            for (x, y) in [(68.0, 138.0), (134.0, 144.0)] {
                circle(&mut pm, x, y + 4.0, 38.0, &paint_solid(0, 0, 0, 70), t);
                circle(&mut pm, x, y, 38.0, &radial_paint(x, y, 46.0, &[(0.0, [0xff, 0x6b, 0x6b, 255]), (0.55, [0xd4, 0x14, 0x2a, 255]), (1.0, [0x6e, 0x05, 0x12, 255])]), t);
                oval(&mut pm, x - 12.0, y - 14.0, 16.0, 10.0, &white, t);
            }
        }
        slots::LEMON => {
            let body = radial_paint(100.0, 100.0, 85.0, &[(0.0, [0xff, 0xf6, 0x9a, 255]), (0.6, [0xf7, 0xd2, 0x1e, 255]), (1.0, [0xb8, 0x8a, 0x00, 255])]);
            let mut pb = PathBuilder::new();
            pb.move_to(22.0, 104.0);
            pb.cubic_to(30.0, 40.0, 170.0, 40.0, 178.0, 96.0);
            pb.cubic_to(170.0, 160.0, 30.0, 165.0, 22.0, 104.0);
            pb.close();
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, &paint_solid(0, 0, 0, 60), FillRule::Winding, Transform::from_translate(0.0, 5.0).post_scale(k, k), None);
                pm.fill_path(&path, &body, FillRule::Winding, t, None);
            }
            oval(&mut pm, 72.0, 78.0, 40.0, 14.0, &white, t);
            circle(&mut pm, 20.0, 104.0, 7.0, &paint_solid(0xc9, 0x9a, 0x00, 255), t);
            circle(&mut pm, 180.0, 96.0, 7.0, &paint_solid(0xc9, 0x9a, 0x00, 255), t);
        }
        slots::PLUM => {
            circle(&mut pm, 100.0, 116.0, 64.0, &paint_solid(0, 0, 0, 70), t);
            circle(&mut pm, 100.0, 110.0, 64.0, &radial_paint(100.0, 110.0, 76.0, &[(0.0, [0xd6, 0x7a, 0xff, 255]), (0.55, [0x7b, 0x24, 0xb8, 255]), (1.0, [0x33, 0x08, 0x5a, 255])]), t);
            let mut pb = PathBuilder::new();
            pb.move_to(100.0, 52.0);
            pb.quad_to(118.0, 110.0, 100.0, 168.0);
            stroke_path(&mut pm, pb, &paint_solid(0x3d, 0x0c, 0x66, 140), 4.0, t);
            let leaf = linear_paint(100.0, 30.0, 150.0, 55.0, &[(0.0, [0x6c, 0xd0, 0x5a, 255]), (1.0, [0x1d, 0x6b, 0x2a, 255])]);
            let mut pb = PathBuilder::new();
            pb.move_to(100.0, 50.0);
            pb.quad_to(118.0, 18.0, 150.0, 28.0);
            pb.quad_to(132.0, 58.0, 100.0, 50.0);
            pb.close();
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, &leaf, FillRule::Winding, t, None);
            }
            oval(&mut pm, 74.0, 84.0, 26.0, 14.0, &white, t);
        }
        slots::GRAPES => {
            let berries = [(80.0, 70.0), (120.0, 70.0), (60.0, 102.0), (100.0, 102.0), (140.0, 102.0), (80.0, 134.0), (120.0, 134.0), (100.0, 164.0)];
            for (x, y) in berries {
                circle(&mut pm, x, y + 4.0, 23.0, &paint_solid(0, 0, 0, 60), t);
            }
            for (x, y) in berries {
                circle(&mut pm, x, y, 23.0, &radial_paint(x, y, 28.0, &[(0.0, [0xd8, 0xff, 0x9a, 255]), (0.6, [0x6c, 0xbf, 0x2e, 255]), (1.0, [0x2a, 0x5e, 0x0e, 255])]), t);
                oval(&mut pm, x - 7.0, y - 8.0, 9.0, 6.0, &white, t);
            }
            let mut pb = PathBuilder::new();
            pb.move_to(100.0, 48.0);
            pb.quad_to(104.0, 30.0, 118.0, 18.0);
            stroke_path(&mut pm, pb, &paint_solid(0x6b, 0x45, 0x1e, 255), 7.0, t);
        }
        slots::BELL => {
            let gold = radial_paint(100.0, 95.0, 95.0, &[(0.0, [0xff, 0xf3, 0xb0, 255]), (0.5, [0xf2, 0xbf, 0x2a, 255]), (1.0, [0x8a, 0x5a, 0x00, 255])]);
            let mut pb = PathBuilder::new();
            pb.move_to(100.0, 22.0);
            pb.cubic_to(62.0, 24.0, 52.0, 70.0, 52.0, 110.0);
            pb.cubic_to(52.0, 136.0, 34.0, 146.0, 28.0, 156.0);
            pb.line_to(172.0, 156.0);
            pb.cubic_to(166.0, 146.0, 148.0, 136.0, 148.0, 110.0);
            pb.cubic_to(148.0, 70.0, 138.0, 24.0, 100.0, 22.0);
            pb.close();
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, &paint_solid(0, 0, 0, 70), FillRule::Winding, Transform::from_translate(0.0, 5.0).post_scale(k, k), None);
                pm.fill_path(&path, &gold, FillRule::Winding, t, None);
            }
            oval(&mut pm, 100.0, 156.0, 150.0, 16.0, &linear_paint(25.0, 156.0, 175.0, 156.0, &[(0.0, [0x8a, 0x5a, 0x00, 255]), (0.5, [0xff, 0xe0, 0x6a, 255]), (1.0, [0x8a, 0x5a, 0x00, 255])]), t);
            circle(&mut pm, 100.0, 172.0, 15.0, &radial_paint(100.0, 172.0, 18.0, &[(0.0, [0xff, 0xf0, 0xa0, 255]), (1.0, [0x9a, 0x6a, 0x08, 255])]), t);
            oval(&mut pm, 80.0, 70.0, 14.0, 44.0, &paint_solid(255, 255, 255, 120), t);
        }
        slots::BAR => {
            let mut pb = PathBuilder::new();
            if let Some(r) = tiny_skia::Rect::from_xywh(14.0, 60.0, 172.0, 80.0) {
                pb.push_rect(r);
            }
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, &paint_solid(0, 0, 0, 80), FillRule::Winding, Transform::from_translate(0.0, 5.0).post_scale(k, k), None);
                pm.fill_path(&path, &linear_paint(0.0, 60.0, 0.0, 140.0, &[(0.0, [0x3a, 0x3a, 0x44, 255]), (1.0, [0x0a, 0x0a, 0x10, 255])]), FillRule::Winding, t, None);
                let s = SkStroke { width: 7.0, ..Default::default() };
                pm.stroke_path(&path, &linear_paint(0.0, 60.0, 200.0, 140.0, &[(0.0, [0xff, 0xe3, 0x8a, 255]), (0.5, [0xc8, 0x8a, 0x1a, 255]), (1.0, [0xff, 0xe3, 0x8a, 255])]), &s, t, None);
            }
        }
        slots::DIAMOND => {
            let facets: [(&[(f32, f32)], [u8; 4]); 7] = [
                (&[(40.0, 70.0), (70.0, 38.0), (85.0, 70.0)], [0x9a, 0xe6, 0xff, 255]),
                (&[(70.0, 38.0), (130.0, 38.0), (115.0, 70.0), (85.0, 70.0)], [0xd0, 0xf6, 0xff, 255]),
                (&[(130.0, 38.0), (160.0, 70.0), (115.0, 70.0)], [0x6a, 0xc6, 0xf6, 255]),
                (&[(40.0, 70.0), (85.0, 70.0), (100.0, 172.0)], [0x2a, 0x86, 0xd8, 255]),
                (&[(85.0, 70.0), (115.0, 70.0), (100.0, 172.0)], [0x58, 0xb4, 0xf4, 255]),
                (&[(115.0, 70.0), (160.0, 70.0), (100.0, 172.0)], [0x18, 0x5c, 0xb0, 255]),
                (&[(40.0, 70.0), (160.0, 70.0), (160.0, 72.0), (40.0, 72.0)], [0xff, 0xff, 0xff, 200]),
            ];
            poly(&mut pm, &[(40.0, 75.0), (70.0, 43.0), (130.0, 43.0), (160.0, 75.0), (100.0, 177.0)], &paint_solid(0, 0, 0, 70), t);
            for (pts, c) in facets {
                poly(&mut pm, pts, &paint_solid(c[0], c[1], c[2], c[3]), t);
            }
            // A sparkle.
            poly(&mut pm, &[(132.0, 30.0), (136.0, 46.0), (152.0, 50.0), (136.0, 54.0), (132.0, 70.0), (128.0, 54.0), (112.0, 50.0), (128.0, 46.0)], &paint_solid(255, 255, 255, 230), t);
        }
        slots::SEVEN => {
            let seven: [(f32, f32); 8] = [(38.0, 30.0), (164.0, 30.0), (164.0, 56.0), (104.0, 172.0), (66.0, 172.0), (124.0, 64.0), (64.0, 64.0), (58.0, 80.0)];
            let shadow = Transform::from_translate(3.0, 6.0).post_scale(k, k);
            poly(&mut pm, &seven, &paint_solid(0, 0, 0, 90), shadow);
            let mut pb = PathBuilder::new();
            for (i, (x, y)) in seven.iter().enumerate() {
                if i == 0 {
                    pb.move_to(*x, *y);
                } else {
                    pb.line_to(*x, *y);
                }
            }
            pb.close();
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, &linear_paint(0.0, 30.0, 0.0, 172.0, &[(0.0, [0xff, 0x6a, 0x5a, 255]), (0.5, [0xe0, 0x12, 0x24, 255]), (1.0, [0x8a, 0x02, 0x10, 255])]), FillRule::Winding, t, None);
                let s = SkStroke { width: 8.0, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
                pm.stroke_path(&path, &linear_paint(0.0, 30.0, 200.0, 172.0, &[(0.0, [0xff, 0xf0, 0xa8, 255]), (0.5, [0xd9, 0x9a, 0x1a, 255]), (1.0, [0xff, 0xe3, 0x8a, 255])]), &s, t, None);
            }
            poly(&mut pm, &[(46.0, 36.0), (156.0, 36.0), (156.0, 42.0), (46.0, 42.0)], &paint_solid(255, 255, 255, 140), t);
        }
        slots::WILD => {
            // Pyr's flame, glowing.
            circle(&mut pm, 100.0, 104.0, 92.0, &radial_paint(100.0, 110.0, 96.0, &[(0.0, [0xff, 0xb0, 0x40, 150]), (1.0, [0xff, 0x60, 0x10, 0])]), t);
            let mut pb = PathBuilder::new();
            pb.move_to(100.0, 14.0);
            pb.cubic_to(126.0, 52.0, 162.0, 76.0, 150.0, 128.0);
            pb.cubic_to(142.0, 162.0, 120.0, 178.0, 100.0, 178.0);
            pb.cubic_to(72.0, 178.0, 48.0, 158.0, 50.0, 124.0);
            pb.cubic_to(52.0, 98.0, 70.0, 84.0, 76.0, 62.0);
            pb.cubic_to(86.0, 80.0, 92.0, 90.0, 94.0, 104.0);
            pb.cubic_to(110.0, 82.0, 110.0, 48.0, 100.0, 14.0);
            pb.close();
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, &linear_paint(0.0, 14.0, 0.0, 178.0, &[(0.0, [0xff, 0xf3, 0x9a, 255]), (0.45, [0xff, 0x9a, 0x1a, 255]), (1.0, [0xd4, 0x2a, 0x0a, 255])]), FillRule::Winding, t, None);
            }
            let mut pb = PathBuilder::new();
            pb.move_to(100.0, 92.0);
            pb.cubic_to(116.0, 112.0, 128.0, 130.0, 118.0, 154.0);
            pb.cubic_to(110.0, 170.0, 88.0, 170.0, 82.0, 152.0);
            pb.cubic_to(78.0, 136.0, 92.0, 124.0, 100.0, 92.0);
            pb.close();
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, &paint_solid(0xff, 0xf8, 0xd0, 235), FillRule::Winding, t, None);
            }
        }
        _ => {
            // The star.
            circle(&mut pm, 100.0, 100.0, 94.0, &radial_paint(100.0, 100.0, 96.0, &[(0.0, [0xff, 0xe6, 0x7a, 140]), (1.0, [0xff, 0xb0, 0x20, 0])]), t);
            let mut pts = Vec::new();
            for i in 0..10 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 82.0 } else { 36.0 };
                pts.push((100.0 + a.cos() * r, 104.0 + a.sin() * r));
            }
            poly(&mut pm, &pts.iter().map(|(x, y)| (x + 3.0, y + 5.0)).collect::<Vec<_>>(), &paint_solid(0, 0, 0, 80), t);
            let mut pb = PathBuilder::new();
            for (i, (x, y)) in pts.iter().enumerate() {
                if i == 0 {
                    pb.move_to(*x, *y);
                } else {
                    pb.line_to(*x, *y);
                }
            }
            pb.close();
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, &radial_paint(100.0, 100.0, 90.0, &[(0.0, [0xff, 0xfa, 0xd0, 255]), (0.5, [0xff, 0xc8, 0x2a, 255]), (1.0, [0xb0, 0x6a, 0x00, 255])]), FillRule::Winding, t, None);
                let s = SkStroke { width: 4.0, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
                pm.stroke_path(&path, &paint_solid(0xff, 0xf6, 0xc8, 255), &s, t, None);
            }
        }
    }
    Some(ColorImage::from_rgba_premultiplied([PX as usize, PX as usize], pm.data()))
}

/// A symbol's texture (drawn the first time it's needed).
pub fn symbol(ctx: &egui::Context, sym: u8) -> Option<TextureHandle> {
    let id = egui::Id::new(("pyr-slot-symbol", sym));
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(t);
    }
    let img = draw_symbol(sym)?;
    let t = ctx.load_texture(format!("slot-{sym}"), img, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

/// A symbol in `r`, with the words the picture doesn't carry (BAR, WILD). Meshy's pictures
/// (`casino::pics`) for all but the BAR; drawn ones while they're read, and for the BAR.
pub fn paint_symbol(p: &egui::Painter, r: Rect, sym: u8, tint: Color32) {
    // (The sheet: cherry, lemon, plum, grapes, bell, diamond, seven, flame, star.)
    let cell = match sym {
        slots::CHERRY | slots::LEMON | slots::PLUM | slots::GRAPES | slots::BELL => Some(sym as usize),
        slots::DIAMOND => Some(5),
        slots::SEVEN => Some(6),
        slots::WILD => Some(7),
        slots::STAR => Some(8),
        _ => None,
    };
    if let Some(c) = cell
        && super::pics::cell(p, p.ctx(), "sevens-symbols", c, r.expand(r.width() * 0.06), (r.width() * 3.3) as u32, tint)
    {
        if sym == slots::WILD {
            let s = r.width();
            let band = Rect::from_center_size(r.center() + vec2(0.0, s * 0.36), vec2(s * 0.62, s * 0.19));
            p.rect_filled(band, egui::CornerRadius::same((s * 0.06) as u8), tint_mul(Color32::from_rgb(0x6a, 0x0a, 0x10), tint));
            p.rect_stroke(band, egui::CornerRadius::same((s * 0.06) as u8), egui::Stroke::new(1.0f32, tint_mul(col::GOLD, tint)), egui::StrokeKind::Inside);
            p.text(band.center(), Align2::CENTER_CENTER, "WILD", theme::bold_font(s * 0.14), tint_mul(col::GOLD2, tint));
        }
        return;
    }
    if let Some(t) = symbol(p.ctx(), sym) {
        p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
    }
    let s = r.width();
    match sym {
        slots::BAR => {
            p.text(r.center() + vec2(0.0, 1.0), Align2::CENTER_CENTER, "BAR", theme::bold_font(s * 0.27), tint_mul(Color32::WHITE, tint));
        }
        slots::WILD => {
            let band = Rect::from_center_size(r.center() + vec2(0.0, s * 0.33), vec2(s * 0.7, s * 0.2));
            p.rect_filled(band, egui::CornerRadius::same((s * 0.06) as u8), tint_mul(Color32::from_rgb(0x6a, 0x0a, 0x10), tint));
            p.text(band.center(), Align2::CENTER_CENTER, "WILD", theme::bold_font(s * 0.15), tint_mul(col::GOLD2, tint));
        }
        _ => {}
    }
}

fn tint_mul(c: Color32, tint: Color32) -> Color32 {
    let f = |a: u8, b: u8| ((a as u16 * b as u16) / 255) as u8;
    Color32::from_rgba_unmultiplied(f(c.r(), tint.r()), f(c.g(), tint.g()), f(c.b(), tint.b()), f(c.a(), tint.a()))
}

/// A die showing `n` (1 to 6), turned `angle` radians, `size` across.
pub fn die(p: &egui::Painter, c: Pos2, size: f32, n: u8, angle: f32, color: Color32) {
    let h = size / 2.0;
    let rot = |v: egui::Vec2| {
        let (s, co) = angle.sin_cos();
        vec2(v.x * co - v.y * s, v.x * s + v.y * co)
    };
    // A rounded square, as a polygon.
    let mut pts = Vec::new();
    let rr = size * 0.18;
    for (cx, cy, a0) in [(h - rr, h - rr, 0.0f32), (-(h - rr), h - rr, 90.0), (-(h - rr), -(h - rr), 180.0), (h - rr, -(h - rr), 270.0)] {
        for k in 0..=6 {
            let a = (a0 + k as f32 * 15.0).to_radians();
            pts.push(c + rot(vec2(cx + a.cos() * rr, cy + a.sin() * rr)));
        }
    }
    let shadow: Vec<Pos2> = pts.iter().map(|q| *q + vec2(3.0, 5.0)).collect();
    p.add(Shape::convex_polygon(shadow, Color32::from_black_alpha(90), Stroke::NONE));
    p.add(Shape::convex_polygon(pts, color, Stroke::new(1.0f32, Color32::from_black_alpha(60))));
    let light = color.r() as u32 * 299 + color.g() as u32 * 587 + color.b() as u32 * 114 > 150_000;
    let ink = if light { Color32::from_rgb(0x1c, 0x18, 0x18) } else { Color32::from_rgb(0xfa, 0xf6, 0xee) };
    let pip = |x: f32, y: f32| p.circle_filled(c + rot(vec2(x, y) * size * 0.27), size * 0.085, ink);
    match n {
        1 => {
            p.circle_filled(c, size * 0.13, if light { col::RED } else { ink });
        }
        2 => {
            pip(-1.0, -1.0);
            pip(1.0, 1.0);
        }
        3 => {
            pip(-1.0, -1.0);
            pip(0.0, 0.0);
            pip(1.0, 1.0);
        }
        4 => {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                pip(x, y);
            }
        }
        5 => {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (0.0, 0.0), (-1.0, 1.0), (1.0, 1.0)] {
                pip(x, y);
            }
        }
        _ => {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)] {
                pip(x, y);
            }
        }
    }
}

/// A keno ball with its number: gold for one of mine, ivory for the rest. It's lit from over its left shoulder, as everything here is, and `turn` is how far round
/// it still is from having its number upright (it rolls to its place). (It was three flat rings one in another, on the small ones hardly bigger than the number.)
pub fn ball(p: &egui::Painter, c: Pos2, r: f32, n: u8, hit: bool, turn: f32) {
    use super::look;
    if look::off(p, Rect::from_center_size(c, egui::Vec2::splat(2.0 * r)), 0.5 * r) {
        return;
    }
    const N: u32 = 48;
    /// How far out its number's own white goes.
    const SPOT: f32 = 0.62;
    let rgb = Color32::from_rgb;
    // From the side away from the light to where that falls on it.
    let body = if hit {
        [(0.0, rgb(0x52, 0x28, 0x04)), (0.34, rgb(0xa8, 0x62, 0x10)), (0.60, rgb(0xea, 0xa6, 0x30)), (0.84, rgb(0xff, 0xde, 0x86)), (1.0, rgb(0xff, 0xf7, 0xd8))]
    } else {
        [(0.0, rgb(0x50, 0x44, 0x3e)), (0.34, rgb(0x9a, 0x8d, 0x80)), (0.60, rgb(0xd9, 0xcf, 0xbf)), (0.84, rgb(0xf9, 0xf4, 0xe8)), (1.0, Color32::WHITE)]
    };
    let lit = |x: f32, y: f32| {
        let z = (1.0 - x * x - y * y).max(0.0).sqrt();
        0.5 + 0.5 * (-0.42 * x - 0.58 * y + 0.70 * z)
    };
    // Its shadow, on what it stands on.
    super::radial(p, c + vec2(0.05, 0.26) * r, 1.2 * r, Color32::from_black_alpha(200), Color32::TRANSPARENT);
    let soft = look::soft(p) / r;
    let mut m = egui::Mesh::default();
    let white = |k: f32| super::mix(rgb(0xc9, 0xbf, 0xb2), rgb(0xff, 0xfe, 0xfa), ((k - 0.42) / 0.40).clamp(0.0, 1.0));
    m.colored_vertex(c, white(lit(0.0, 0.0)));
    // (Each ring: how far out, and whether it's of the white; the last is past its edge, where it's gone.)
    let rings = [(0.31, true), (SPOT, true), (SPOT, false), (0.76, false), (0.87, false), (0.95, false), (1.0 - soft, false), (1.0 + soft, false)];
    for (k, (far, of_white)) in rings.into_iter().enumerate() {
        for i in 0..N {
            let (y, x) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            let at = lit(x * far, y * far);
            let colour = if k + 1 == rings.len() { Color32::TRANSPARENT } else if of_white { white(at) } else { look::along(&body, at) };
            m.colored_vertex(c + vec2(x, y) * far * r, colour);
        }
        let b = 1 + k as u32 * N;
        for i in 0..N {
            let j = (i + 1) % N;
            if k == 0 {
                m.add_triangle(0, b + i, b + j);
            } else {
                m.add_triangle(b - N + i, b + i, b + j);
                m.add_triangle(b - N + i, b + j, b - N + j);
            }
        }
    }
    p.add(Shape::mesh(m));
    p.circle_stroke(c, SPOT * r, Stroke::new((0.075 * r).max(1.1), if hit { col::RED } else { rgb(0x9a, 0x7a, 0x4a) }));
    let ink = rgb(0x1a, 0x14, 0x12);
    let g = p.layout_no_wrap(n.to_string(), theme::bold_font(0.84 * r), ink);
    p.add(egui::epaint::TextShape::new(c - g.size() / 2.0, g, ink).with_angle_and_anchor(turn, Align2::CENTER_CENTER));
    // The light on it.
    super::radial(p, c - vec2(0.42, 0.52) * r, 0.30 * r, Color32::from_white_alpha(225), Color32::TRANSPARENT);
}

