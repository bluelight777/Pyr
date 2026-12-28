//! Pyr's icons, put on the screen: each drawn once (icon_art.rs) at exactly the size it's shown
//! at, kept on a picture of them all, and tinted there. Crisp at any DPI, no icon font needed.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui::epaint::PathStroke;
use eframe::egui::{Color32, ColorImage, Id, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureId, TextureOptions, Vec2, pos2, vec2};

use crate::icon_art::{self, Art, GRID};

/// The side of the picture they're kept on, and the largest one kept there (a bigger one is
/// stretched to its size), in pixels.
const PAGE: usize = 1024;
const MOST: u32 = 256;

/// One drawn: its name, its size in pixels, and its line's thickness (hundredths of a grid unit).
type Key = (&'static str, u32, u32);

/// The picture the icons are kept on, filled in rows. Full, a new one's begun (what's already on
/// the old one this frame still shows: egui lets go of a picture after the frame).
#[derive(Default)]
struct Sheet {
    page: Option<TextureHandle>,
    kept: HashMap<Key, Rect>,
    x: usize,
    y: usize,
    row: usize,
}

impl Sheet {
    fn get(&mut self, p: &Painter, key: Key, size: [usize; 2], draw: impl FnOnce(&mut Art), k: f32) -> (TextureId, Rect) {
        if let (Some(t), Some(uv)) = (&self.page, self.kept.get(&key)) {
            return (t.id(), *uv);
        }
        let mut art = Art::new(size[0] as u32, size[1] as u32, k);
        draw(&mut art);
        if self.x + size[0] + 1 > PAGE {
            self.x = 1;
            self.y += self.row + 1;
            self.row = 0;
        }
        if self.page.is_none() || self.y + size[1] + 1 > PAGE {
            *self = Self { x: 1, y: 1, ..Default::default() };
            self.page = Some(p.ctx().load_texture("icons", ColorImage::filled([PAGE, PAGE], Color32::TRANSPARENT), TextureOptions::LINEAR));
        }
        let Some(t) = &mut self.page else { return (TextureId::default(), Rect::NOTHING) };
        t.set_partial([self.x, self.y], ColorImage::from_rgba_premultiplied(size, art.px.data()), TextureOptions::LINEAR);
        let side = PAGE as f32;
        let uv = Rect::from_min_size(pos2(self.x as f32 / side, self.y as f32 / side), vec2(size[0] as f32 / side, size[1] as f32 / side));
        self.x += size[0] + 1;
        self.row = self.row.max(size[1]);
        self.kept.insert(key, uv);
        (t.id(), uv)
    }
}

/// Forgets them all: they're drawn again as they're next shown. (The graphics card was opened anew, with nothing
/// on it: what they were kept on is gone.)
pub fn forget(ctx: &eframe::egui::Context) {
    ctx.data_mut(|d| d.remove::<Arc<Mutex<Sheet>>>(Id::new("icon-sheet")));
}

fn sheet(p: &Painter) -> Arc<Mutex<Sheet>> {
    p.ctx().data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Sheet>>>(Id::new("icon-sheet")).clone())
}

/// `name` in the square `r`, on whole pixels, tinted `c`; its line `w` thick (where it's asked),
/// turned by `turn` radians, clockwise.
fn put_as(p: &Painter, r: Rect, name: &'static str, c: Color32, w: f32, turn: f32) {
    let ppp = p.ctx().pixels_per_point();
    let shown = (r.width() * ppp).round().max(1.0);
    if c == Color32::TRANSPARENT || !shown.is_finite() || !r.center().is_finite() {
        return;
    }
    let n = (shown as u32).min(MOST);
    let k = n as f32 / GRID;
    let (tex, uv) = {
        let s = sheet(p);
        let mut s = s.lock().unwrap_or_else(|e| e.into_inner());
        s.get(p, (name, n, (w * 100.0).round() as u32), [n as usize; 2], |a| icon_art::draw(a, name, w), k)
    };
    let min = ((r.center().to_vec2() * ppp - Vec2::splat(shown / 2.0)).round() / ppp).to_pos2();
    let mut m = Mesh::with_texture(tex);
    m.add_rect_with_uv(Rect::from_min_size(min, Vec2::splat(shown / ppp)), uv, c);
    if turn != 0.0 {
        m.rotate(eframe::egui::emath::Rot2::from_angle(turn), min + Vec2::splat(shown / ppp / 2.0));
    }
    p.add(Shape::mesh(m));
}

fn put(p: &Painter, r: Rect, name: &'static str, c: Color32) {
    put_as(p, r, name, c, 0.0, 0.0);
}

/// The biggest square in the middle of `r`.
fn mid(r: Rect) -> Rect {
    Rect::from_center_size(r.center(), Vec2::splat(r.width().min(r.height())))
}

/// What's off: the icon with a gap through it, and the line in the gap.
fn crossed(p: &Painter, r: Rect, name: &'static str, c: Color32) {
    put(p, mid(r), name, c);
    put(p, mid(r), "slash", crate::theme::LIVE());
}

/// A microphone; `off`, crossed out.
pub fn mic(p: &Painter, r: Rect, c: Color32, off: bool) {
    if off { crossed(p, r, "mic-off", c) } else { put(p, mid(r), "mic", c) }
}

/// Headphones; `off`, crossed out.
pub fn headphones(p: &Painter, r: Rect, c: Color32, off: bool) {
    if off { crossed(p, r, "headphones-off", c) } else { put(p, mid(r), "headphones", c) }
}

/// A video camera; `off`, crossed out.
pub fn camera(p: &Painter, r: Rect, c: Color32, off: bool) {
    if off { crossed(p, r, "camera-off", c) } else { put(p, mid(r), "camera", c) }
}

/// A screen with an arrow going up out of it (share).
pub fn screen(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "screen", c);
}

/// A cog (settings).
pub fn gear(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "gear", c);
}

/// Hang up: the handset laid down, like Discord's.
pub fn hangup(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "hangup", c);
}

/// A phone handset tilted like a call button's, earpiece up and to the left (calling someone).
pub fn phone(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "phone", c);
}

/// A speaker with its sound coming out.
pub fn speaker(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "speaker", c);
}

/// A speaker with a slash: sound off.
pub fn speaker_off(p: &Painter, r: Rect, c: Color32) {
    crossed(p, r, "speaker-off", c);
}

/// A speaker with three waves, each in its own colour (how loud).
pub fn speaker_waves(p: &Painter, r: Rect, c: Color32, waves: [Color32; 3]) {
    put(p, mid(r), "speaker-body", c);
    for (name, c) in ["wave-1", "wave-2", "wave-3"].into_iter().zip(waves) {
        put(p, mid(r), name, c);
    }
}

/// A text channel.
pub fn hash(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "hash", c);
}

/// A plus, its lines `w` thick.
pub fn plus(p: &Painter, r: Rect, c: Color32, w: f32) {
    put_as(p, mid(r), "plus", c, w * GRID / mid(r).width().max(1.0), 0.0);
}

/// A cross (close).
pub fn close(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "close", c);
}

/// A padlock.
pub fn lock(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "lock", c);
}

/// A speech bubble.
pub fn chat(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "chat", c);
}

/// Two people.
pub fn people(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "people", c);
}

/// One person: a head and shoulders (My Account).
pub fn person(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "person", c);
}

/// A bell (notifications).
pub fn bell(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "bell", c);
}

/// An "i" in a ring (about).
pub fn info(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "info", c);
}

/// A magnifying glass (search).
pub fn search(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "search", c);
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
    put(p, mid(r), "add-person", c);
}

/// Three bars (the connection).
pub fn signal(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "signal", c);
}

/// An arrow turning back (reply).
pub fn reply(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "reply", c);
}

/// The same arrow going on (forward).
pub fn forward(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "forward", c);
}

/// A pencil (edit).
pub fn pencil(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "pencil", c);
}

/// A pencil, writing: `line` is what it's drawn.
pub fn pen(p: &Painter, r: Rect, c: Color32, line: Color32) {
    put(p, mid(r), "pen", c);
    put(p, mid(r), "scribble", line);
}

/// What the pen on a share can make (0.17.3): a straight line, an arrow, a box, a circle, words.
pub fn tool_line(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "tool-line", c);
}

pub fn tool_arrow(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "tool-arrow", c);
}

pub fn tool_box(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "tool-box", c);
}

pub fn tool_ring(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "tool-ring", c);
}

pub fn tool_text(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "tool-text", c);
}

/// On a whiteboard: an arrow that takes hold of things, and a rubber.
pub fn tool_hand(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "tool-hand", c);
}

pub fn tool_rubber(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "tool-rubber", c);
}

/// A board on its stand, something drawn on it.
pub fn whiteboard(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "whiteboard", c);
}

/// An arrow turning on (redo).
pub fn redo(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "redo", c);
}

/// A padlock that's open.
pub fn unlock(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "unlock", c);
}

/// An arrow turning back (undo).
pub fn undo(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "undo", c);
}

/// A small angle pointing down, turned by `turn` (radians, clockwise): what opens or closes.
pub fn chevron(p: &Painter, r: Rect, c: Color32, turn: f32) {
    put_as(p, mid(r), "chevron", c, 0.0, turn);
}

/// A bin (delete).
pub fn trash(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "trash", c);
}

/// Two pages, one over the other (copy).
pub fn copy(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "copy", c);
}

/// A clipboard (paste).
pub fn paste(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "paste", c);
}

/// Scissors (cut).
pub fn cut(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "cut", c);
}

/// A square with a dashed one round it (select all).
pub fn select(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "select", c);
}

/// Three dots (more).
pub fn more(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "more", c);
}

/// A ring with a line across it (block).
pub fn block(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "block", c);
}

/// An arrow out of a window (pop out, open elsewhere).
pub fn pop_out(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "pop-out", c);
}

/// An arrow back into the box: in Pyr's window again.
pub fn pop_in(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "pop-in", c);
}

/// A keyboard (a key of its own).
pub fn keyboard(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "keyboard", c);
}

/// An open book (the dictionary).
pub fn book(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "book", c);
}

/// The world (languages).
pub fn globe(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "globe", c);
}

/// A person with a minus beside them (kick, unfriend).
pub fn remove_person(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "remove-person", c);
}

/// A picture.
pub fn image(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "image", c);
}

/// Sound, as bars (noise suppression).
pub fn waveform(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "waveform", c);
}

/// A bell crossed out, all in the one colour (mute, in a menu).
pub fn bell_off(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "bell-off", c);
    put(p, mid(r), "slash", c);
}

/// A shield with a tick in it, as lines (safety codes).
pub fn safety(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "shield-line", c);
    put(p, mid(r), "shield-tick", c);
}

/// A smiling face (emoji).
pub fn smile(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "smile", c);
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

/// A crown in one colour, as wide as `r`, from its top.
pub fn crown(p: &Painter, r: Rect, c: Color32) {
    put(p, Rect::from_min_size(r.min, Vec2::splat(r.width())), "crown", c);
}

/// The Owner's crown by their name, in gold with three stones. `cx`: its middle; `top`: its top;
/// `k`: its size (1: the member list's, 18.9 by 12.8). Where to put it by a name: `crown_after`.
pub fn crown_jewelled(p: &Painter, cx: f32, top: f32, k: f32) {
    let ppp = p.ctx().pixels_per_point();
    let px = k * ppp;
    let (w, h) = icon_art::CROWN;
    let size = vec2((w * px).ceil().clamp(1.0, 600.0), (h * px).ceil().clamp(1.0, 600.0));
    let (tex, uv) = {
        let s = sheet(p);
        let mut s = s.lock().unwrap_or_else(|e| e.into_inner());
        s.get(p, ("crown-jewelled", (px * 100.0).round() as u32, 0), [size.x as usize, size.y as usize], icon_art::crown, px)
    };
    let min = (vec2(cx * ppp - w * px / 2.0, top * ppp).round() / ppp).to_pos2();
    let mut m = Mesh::with_texture(tex);
    m.add_rect_with_uv(Rect::from_min_size(min, size / ppp), uv, Color32::WHITE);
    p.add(Shape::mesh(m));
}

/// Where the Owner's crown goes after a name that ends at `x` on a row whose middle is `y`, and
/// how much room it takes there.
pub fn crown_after(p: &Painter, x: f32, y: f32, k: f32) -> f32 {
    crown_jewelled(p, x + 14.01 * k, y - 7.0 * k, k);
    24.0 * k
}

/// A cloud (renting a server).
pub fn cloud(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "cloud", c);
}

/// A rack server (a machine you already have), its first light on.
pub fn server(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "server", c);
    put(p, mid(r), "server-lamp", crate::theme::ONLINE());
}

/// Two chain links (joining with an invite link).
pub fn link(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "link", c);
}

/// A paper plane pointing right: send the message.
pub fn send(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "send", c);
}

/// Two arrows chasing each other round a circle (Check for updates). `turn` spins it, in
/// radians.
pub fn refresh(p: &Painter, r: Rect, c: Color32, turn: f32) {
    put_as(p, mid(r), "refresh", c, 0.0, turn);
}

/// A down arrow into a tray (an update to download). `drop` nudges the arrow down (0 to 1) for
/// a little bounce.
pub fn download(p: &Painter, r: Rect, c: Color32, drop: f32) {
    let r = mid(r);
    put(p, r, "tray", c);
    put(p, r.translate(vec2(0.0, drop.clamp(0.0, 1.0) * r.width() * 0.08)), "arrow-down", c);
}

/// A door frame with an arrow going out of it (leave).
pub fn leave(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "leave", c);
}

/// An exclamation mark in a ring (something went wrong).
pub fn alert(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "alert", c);
}

/// A jigsaw piece (Plugins).
pub fn puzzle(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "puzzle", c);
}

/// A tick (in a checkbox).
pub fn tick(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "tick", c);
}

/// A moon: what keeps quiet at night.
pub fn moon(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "moon", c);
}

/// A page of a calendar.
pub fn calendar(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "calendar", c);
}

/// A die.
pub fn dice(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "dice", c);
}

/// A tick in a circle (a finished step).
pub fn done(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "disc", c);
    put(p, mid(r), "disc-tick", Color32::from_rgb(0x1b, 0x14, 0x11));
}

/// A cross in a circle (a failed step).
pub fn failed(p: &Painter, r: Rect) {
    put(p, mid(r), "disc", crate::theme::LIVE());
    put(p, mid(r), "disc-cross", Color32::WHITE);
}

/// Four corner brackets: full screen (or, with `exit`, pointing inward to leave it).
pub fn fullscreen(p: &Painter, r: Rect, c: Color32, exit: bool) {
    let r = mid(r);
    put_as(p, r, if exit { "fullscreen-exit" } else { "fullscreen" }, c, 2.0 * GRID / r.width().max(1.0), 0.0);
}

/// A cup with two handles (something achieved).
pub fn trophy(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "trophy", c);
}

/// A present, tied with a bow.
pub fn gift(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "gift", c);
}

/// A glass on a stem, filled (a drink bought).
pub fn glass(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "glass", c);
}

/// A treasure chest.
pub fn chest(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "chest", c);
}

/// A five-pointed star, filled (a favorite) or outlined.
pub fn star(p: &Painter, r: Rect, c: Color32, filled: bool) {
    put(p, mid(r), if filled { "star" } else { "star-line" }, c);
}

/// A painter's palette with four dabs of paint (skins).
pub fn palette(p: &Painter, r: Rect) {
    put(p, mid(r), "palette", Color32::from_rgb(0xe9, 0xdc, 0xc8));
    let dabs = [Color32::from_rgb(0xe5, 0x48, 0x4d), Color32::from_rgb(0xff, 0xb3, 0x47), Color32::from_rgb(0x6c, 0xc0, 0x70), Color32::from_rgb(0x6a, 0x8c, 0xff)];
    for (name, c) in ["dab-0", "dab-1", "dab-2", "dab-3"].into_iter().zip(dabs) {
        put(p, mid(r), name, c);
    }
}

/// A painter's palette in one color, its dabs of paint cut out of it.
pub fn palette_mono(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "palette", c);
}

/// A rounded square: stop.
pub fn stop(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "stop", c);
}

/// The soundboard: a 2×2 board, three pads and a sound coming off where the fourth would be.
pub fn soundboard(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "soundboard", c);
}

/// A mixing desk's faders: three grooves, each with its cap at another height.
pub fn mixer(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "mixer", c);
}

/// A clock (what was used lately).
pub fn clock(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "clock", c);
}

/// GIF, in a frame.
pub fn gif(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "gif", c);
}

/// An eye (watching, a preview).
pub fn eye(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "eye", c);
}

/// Compact mode: a window, and the slim one it folds to.
pub fn compact(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "compact", c);
}

/// Back to the full window.
pub fn expand(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "expand", c);
}

/// A pin: upright once it's in, leaning while it isn't.
pub fn pin(p: &Painter, r: Rect, c: Color32, is_in: bool) {
    put_as(p, mid(r), "pin", c, 0.0, if is_in { 0.0 } else { PI / 4.0 });
}

/// A monitor on its stand (the share picker's).
pub fn monitor(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "monitor", c);
}

/// A window: its frame, its title bar and the three dots on it (the share picker's).
pub fn window(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "window", c);
}

/// Play.
pub fn play(p: &Painter, r: Rect, c: Color32) {
    put(p, mid(r), "play", c);
}

/// A shield with a tick (`warn`: an exclamation mark) in `mark`: filled, or only its outline.
pub fn shield(p: &Painter, r: Rect, c: Color32, mark: Color32, filled: bool, warn: bool) {
    put(p, mid(r), if filled { "shield" } else { "shield-line" }, c);
    put(p, mid(r), if warn { "shield-warn" } else { "shield-tick" }, mark);
}

/// A page with its corner folded: a file.
pub fn page(p: &Painter, r: Rect, fill: Color32, line: Color32) {
    // (As tall as `r`: the page is narrower than its square.)
    let r = Rect::from_center_size(r.center(), Vec2::splat(r.height() * GRID / 22.0));
    put(p, r, "page", fill);
    put(p, r, "page-line", line);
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
