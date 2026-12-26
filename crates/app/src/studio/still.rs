//! A picture of something that's drawn with egui and isn't on anybody's screen: drawn in a context of its own, and put together by the processor. An AI that makes a skin sees it so
//! (`skins::as_worn`): at the shape the person's window has, or another, and as near as it likes; whatever page of Pyr they have before them, and with nothing of theirs in it.

use std::collections::HashMap;

use eframe::egui::epaint::{ClippedPrimitive, ImageData, Primitive, Vertex};
use eframe::egui::{self, Color32, ColorImage, Rect, TextureId, Vec2};

/// What's been drawn: its triangles, and the pictures that are on them.
pub struct Still {
    made: Vec<ClippedPrimitive>,
    pictures: HashMap<TextureId, ColorImage>,
    scale: f32,
}

/// Draws it, this big (points) and with so many dots to a point. Its letters are `like`'s; `pictures`: what's on it already goes by these.
pub fn drawn(like: &egui::Context, size: Vec2, scale: f32, pictures: Vec<(TextureId, ColorImage)>, mut draw: impl FnMut(&mut egui::Ui)) -> Still {
    let ctx = egui::Context::default();
    ctx.set_fonts(like.fonts(|f| f.definitions().clone()));
    ctx.set_theme(egui::ThemePreference::Dark);
    crate::theme::apply_style(&ctx);
    let (mut pictures, mut shapes): (HashMap<_, _>, _) = (pictures.into_iter().collect(), Vec::new());
    // (A few times: what's placed by how big something came out the time before is right by then, and the emoji are there.)
    for n in 0..4 {
        let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)), time: Some(1.0 + n as f64 / 10.0), max_texture_side: Some(8192), ..Default::default() };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let out = ctx.run(raw, |ctx| _ = egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| draw(ui)));
        for (id, d) in out.textures_delta.set {
            let ImageData::Color(new) = d.image;
            match d.pos.zip(pictures.get_mut(&id)) {
                Some(([x, y], old)) => {
                    let wide = old.size[0];
                    for (row, line) in new.pixels.chunks(new.size[0].max(1)).enumerate() {
                        let from = (y + row) * wide + x;
                        if let Some(to) = old.pixels.get_mut(from..from + line.len()) {
                            to.copy_from_slice(line);
                        }
                    }
                }
                None => _ = pictures.insert(id, (*new).clone()),
            }
        }
        shapes = out.shapes;
    }
    Still { made: ctx.tessellate(shapes, scale), pictures, scale }
}

/// Where something is, in so many parts of a dot: what's between two triangles that touch is in one of them, and never in both or in neither.
const PARTS: f32 = 256.0;
type At = [i64; 2];

/// Which side of the line from `a` to `b` it's on, and how far.
fn side(a: At, b: At, p: At) -> i64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

impl Still {
    /// So much of it as a picture: from that dot of it on, this wide and high.
    pub fn picture(&self, from: [u32; 2], [w, h]: [u32; 2]) -> image::RgbaImage {
        let mut out = vec![[0f32; 3]; w as usize * h as usize];
        let from = from.map(|v| v as f32);
        let blank = ColorImage::filled([1, 1], Color32::WHITE);
        for m in &self.made {
            // (What a window would draw by itself isn't here.)
            let Primitive::Mesh(mesh) = &m.primitive else { continue };
            let edge = |v: f32, of: usize, most: u32| ((v * self.scale).round() - from[of]).clamp(0.0, most as f32) as i64;
            let clip = [edge(m.clip_rect.min.x, 0, w), edge(m.clip_rect.min.y, 1, h), edge(m.clip_rect.max.x, 0, w), edge(m.clip_rect.max.y, 1, h)];
            if clip[0] >= clip[2] || clip[1] >= clip[3] {
                continue;
            }
            let on = self.pictures.get(&mesh.texture_id).unwrap_or(&blank);
            let at = |v: &Vertex| [((v.pos.x * self.scale - from[0]) * PARTS).round() as i64, ((v.pos.y * self.scale - from[1]) * PARTS).round() as i64];
            for t in mesh.indices.chunks_exact(3) {
                if let [Some(a), Some(b), Some(c)] = [0, 1, 2].map(|i| mesh.vertices.get(t[i] as usize)) {
                    fill(&mut out, w as usize, clip, [(at(a), a), (at(b), b), (at(c), c)], on);
                }
            }
        }
        image::RgbaImage::from_fn(w, h, |x, y| {
            let [r, g, b] = out[(y * w + x) as usize].map(|v| v.round().clamp(0.0, 255.0) as u8);
            image::Rgba([r, g, b, 255])
        })
    }
}

/// Puts a triangle on it, as a graphics card does: over what's there, as far as it isn't see-through.
fn fill(out: &mut [[f32; 3]], wide: usize, clip: [i64; 4], mut v: [(At, &Vertex); 3], on: &ColorImage) {
    let mut area = side(v[0].0, v[1].0, v[2].0);
    if area == 0 {
        return;
    }
    if area < 0 {
        v.swap(1, 2);
        area = -area;
    }
    let p = v.map(|v| v.0);
    let dot = PARTS as i64;
    let ends = |i: usize| (p.iter().map(|p| p[i]).min().unwrap_or(0).div_euclid(dot), p.iter().map(|p| p[i]).max().unwrap_or(0).div_euclid(dot) + 1);
    let ((x0, x1), (y0, y1)) = (ends(0), ends(1));
    let (x0, x1, y0, y1) = (x0.max(clip[0]), x1.min(clip[2]), y0.max(clip[1]), y1.min(clip[3]));
    // (Each line's opposite the corner it goes by. One that a dot's middle is right on has it if it's a left one, or the top.)
    let lines = [(p[1], p[2]), (p[2], p[0]), (p[0], p[1])];
    let least = lines.map(|(a, b)| if b[1] < a[1] || (b[1] == a[1] && b[0] > a[0]) { 0 } else { 1 });
    let color = v.map(|v| v.1.color.to_array().map(f32::from));
    let uv = v.map(|v| [v.1.uv.x, v.1.uv.y]);
    let one = color[0] == color[1] && color[1] == color[2];
    // (Most of what there is has one dot of its picture all over: a white one.)
    let same = uv[0] == uv[1] && uv[1] == uv[2];
    let flat = same.then(|| sample(on, uv[0]));
    for y in y0..y1 {
        let first = [x0 * dot + dot / 2, y * dot + dot / 2];
        let mut w = lines.map(|(a, b)| side(a, b, first));
        for x in x0..x1 {
            if (0..3).all(|i| w[i] >= least[i]) {
                let k = w.map(|w| w as f32 / area as f32);
                let mix = |of: &dyn Fn(usize) -> f32| k[0] * of(0) + k[1] * of(1) + k[2] * of(2);
                let c = if one { color[0] } else { std::array::from_fn(|i| mix(&|n| color[n][i])) };
                let t = flat.unwrap_or_else(|| sample(on, [mix(&|n| uv[n][0]), mix(&|n| uv[n][1])]));
                let seen = 1.0 - c[3] * t[3] / (255.0 * 255.0);
                let to = &mut out[y as usize * wide + x as usize];
                *to = std::array::from_fn(|i| c[i] * t[i] / 255.0 + to[i] * seen);
            }
            for i in 0..3 {
                w[i] -= (lines[i].1[1] - lines[i].0[1]) * dot;
            }
        }
    }
}

/// What's there of a picture, between the four of its dots that are nearest.
fn sample(on: &ColorImage, [u, v]: [f32; 2]) -> [f32; 4] {
    let [w, h] = on.size;
    let (x, y) = ((u * w as f32 - 0.5).clamp(0.0, w as f32 - 1.0), (v * h as f32 - 0.5).clamp(0.0, h as f32 - 1.0));
    let (x0, y0) = (x as usize, y as usize);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let at = |x: usize, y: usize| on.pixels[y.min(h - 1) * w + x.min(w - 1)].to_array().map(f32::from);
    let (a, b, c, d) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
    std::array::from_fn(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Align2, Mesh, Shape, pos2, vec2};

    fn like() -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        ctx
    }

    /// What's drawn is there: as wide as it is, in its own color, over what's under it as far as it isn't see-through; with a picture on it; and with letters.
    #[test]
    fn whats_drawn_is_on_the_picture() {
        let its = TextureId::User(7);
        let mut half = ColorImage::filled([2, 1], Color32::RED);
        half.pixels[1] = Color32::BLUE;
        let s = drawn(&like(), vec2(200.0, 100.0), 2.0, vec![(its, half)], |ui| {
            let p = ui.painter();
            p.rect_filled(Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0)), 0.0, Color32::from_rgb(10, 20, 30));
            p.rect_filled(Rect::from_min_size(pos2(10.0, 10.0), vec2(20.0, 20.0)), 0.0, Color32::from_rgb(200, 0, 0));
            p.rect_filled(Rect::from_min_size(pos2(20.0, 10.0), vec2(20.0, 20.0)), 0.0, Color32::from_rgba_premultiplied(0, 100, 0, 128));
            let mut m = Mesh::with_texture(its);
            m.add_rect_with_uv(Rect::from_min_size(pos2(60.0, 10.0), vec2(40.0, 20.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            p.add(Shape::mesh(m));
            p.with_clip_rect(Rect::from_min_size(pos2(120.0, 10.0), vec2(5.0, 90.0))).rect_filled(Rect::from_min_size(pos2(120.0, 10.0), vec2(40.0, 20.0)), 0.0, Color32::WHITE);
            p.text(pos2(100.0, 70.0), Align2::CENTER_CENTER, "Campfire", crate::theme::bold_font(20.0), Color32::WHITE);
        });
        let i = s.picture([0, 0], [400, 200]);
        let at = |x: u32, y: u32| { let p = i.get_pixel(x, y).0; [p[0], p[1], p[2]] };
        assert_eq!((at(2, 2), at(30, 30)), ([10, 20, 30], [200, 0, 0]));
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
        assert!(near(at(50, 30), [100, 100, 0]) && near(at(70, 30), [5, 110, 15]), "{:?} {:?}", at(50, 30), at(70, 30));
        assert!(near(at(125, 30), [255, 0, 0]) && near(at(195, 30), [0, 0, 255]) && at(160, 30)[0].abs_diff(at(160, 30)[2]) < 12, "{:?} {:?}", at(125, 30), at(160, 30));
        assert_eq!((at(245, 30), at(255, 30)), ([255; 3], [10, 20, 30]), "no wider than it's let be");
        let written = (110..290).flat_map(|x| (120..160).map(move |y| (x, y))).filter(|(x, y)| at(*x, *y)[0] > 200).count();
        assert!((300..4000).contains(&written), "{written}");
        // A part of it's the same, from there on.
        let part = s.picture([100, 20], [120, 60]);
        assert!(part.enumerate_pixels().all(|(x, y, p)| p == i.get_pixel(x + 100, y + 20)));
    }

    /// Where two triangles touch there's no line between them, neither darker nor lighter, however see-through they are and however they lie.
    #[test]
    fn theres_no_line_between_two_that_touch() {
        let half = Color32::from_rgba_premultiplied(100, 100, 100, 100);
        for (scale, corner) in [(1.0, pos2(90.3, 70.7)), (1.5, pos2(33.3, 88.1)), (2.0, pos2(50.0, 50.0))] {
            let s = drawn(&like(), vec2(100.0, 100.0), scale, Vec::new(), |ui| {
                let mut m = Mesh::default();
                for at in [pos2(0.0, 0.0), pos2(100.0, 0.0), pos2(100.0, 100.0), pos2(0.0, 100.0), corner] {
                    m.colored_vertex(at, half);
                }
                for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
                    m.add_triangle(a, b, 4);
                }
                ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::BLACK);
                ui.painter().add(Shape::mesh(m));
            });
            let n = (100.0 * scale) as u32;
            assert!(s.picture([0, 0], [n, n]).pixels().all(|p| p.0 == [100, 100, 100, 255]), "at {scale}");
        }
    }
}
