//! What the pen's toolbar and the whiteboards are made of (0.17.3, Blue, of the slider a line's thickness was picked with:
//! "this doesn't look good. fix this particular button and improve the whiteboard with higgsfield"; of the pens, the drops
//! and the paint he was shown for it: "I like the drops of ink the best, but it looks very similar to the color choices,
//! maybe you could put the color choices in a box?"; and of both lying in painted tins: "I like how simplified the original
//! looks, the boxes with different colors have so much going on, can you keep the second design but make it more simplified
//! like the first"). So a colour's a plain square, all of them in one plain box, and a thickness is a plain round drop of
//! ink: nobody takes the one for the other, and nothing on the toolbar shines. A whiteboard has a slim frame and a ledge
//! with a pen in my colour and an eraser on it; a blackboard's frame is of wood, and what's drawn on it is chalk.
//!
//! The pen, the chalk, the erasers and the empty boards' words are Higgsfield's, cut by `tools/make-board-art.py`; the
//! colours are put on them here. The rest is drawn, as sharp as the screen it's on.

use eframe::egui::{self, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_proto::whiteboard::ASPECT;

use crate::casino::sharp;
use crate::theme;

/// (Found by name with the casino's: read when they're first wanted, made as big as they're shown, let go of after.)
pub(crate) const PICS: &[(&str, &[u8])] = &[
    ("board-things", include_bytes!("../assets/board/things.webp")),
    ("board-mine", include_bytes!("../assets/board/mine.webp")),
    ("board-theirs", include_bytes!("../assets/board/theirs.webp")),
];

/// A whole picture as big as `r`, and where it goes (on whole pixels). None till it's made.
fn whole(p: &Painter, name: &str, r: Rect) -> Option<(egui::TextureId, Rect)> {
    sharp::tex(p, name, (0, 1), r, (0.5, 0.5)).map(|(t, at)| (t.id(), at))
}

const ALL: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1.0, 1.0) };

// ---- the colours and the drops of ink

/// A colour's square, and how round its corners are.
const SQUARE: f32 = 18.0;
const CORNER: f32 = 5.0;
/// The box they're in: how high, and how far past them to either side.
const HIGH: f32 = 34.0;
const PAST: f32 = 4.0;
/// The drops, thinnest first, and what's between two.
const DROPS: [f32; 5] = [5.0, 8.0, 12.0, 17.0, 23.0];
const BETWEEN: f32 = 10.0;
/// All the drops, and what's between them.
pub(crate) const DROPS_WIDE: f32 = 65.0 + BETWEEN * 4.0;

/// How thick each drop's line is, as the pen has its size: each twice as thick as the one before.
pub(crate) const STOPS: [u8; 5] = [20, 75, 130, 185, 240];
pub(crate) const NAMES: [&str; 5] = ["Extra thin", "Thin", "Medium", "Thick", "Extra thick"];

/// A shadow under something round-cornered.
fn under(p: &Painter, r: Rect, round: f32, down: i8, blur: u8, a: u8) {
    p.add(egui::Shadow { offset: [0, down], blur, spread: 0, color: Color32::from_black_alpha(a) }.as_shape(r, CornerRadius::same(round as u8)));
}

/// What's round the colours: a little past them.
pub(crate) fn round_it(inside: Rect, k: f32) -> Rect {
    Rect::from_center_size(inside.center(), vec2(inside.width() + PAST * 2.0 * k, HIGH * k))
}

/// The box the colours are in, round what's `inside` it: only a lighter ground.
pub(crate) fn color_box(p: &Painter, inside: Rect, k: f32) {
    p.rect_filled(round_it(inside, k), theme::r(11), Color32::from_white_alpha(26));
}

/// How something to pick looks: pointed at, or the one that's picked.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Is {
    There,
    Under,
    Picked,
}

impl Is {
    /// The ring round it.
    fn ring(self, k: f32) -> Option<Stroke> {
        match self {
            Is::There => None,
            Is::Under => Some(Stroke::new(1.4 * k, Color32::from_white_alpha(120))),
            Is::Picked => Some(Stroke::new(1.8 * k, Color32::WHITE)),
        }
    }
}

/// How bright a colour is to the eye, 0 to 255.
fn seen(c: Color32) -> f32 {
    c.r() as f32 * 0.30 + c.g() as f32 * 0.59 + c.b() as f32 * 0.11
}

/// The fine edge a dark colour has, so that it isn't lost on a toolbar as dark as it is: black ink's all there, and what's
/// bright has none.
fn edge_of(c: Color32) -> Option<Stroke> {
    let much = ((92.0 - seen(c)) / 34.0).clamp(0.0, 1.0);
    (much > 0.0).then(|| Stroke::new(1.0f32, Color32::from_white_alpha((much * 96.0) as u8)))
}

/// A colour to pick, its middle at `c`: a plain square of it.
pub(crate) fn square(p: &Painter, c: Pos2, paint: Color32, k: f32, is: Is) {
    let r = Rect::from_center_size(c, Vec2::splat(SQUARE * k));
    p.rect(r, theme::r(CORNER as u8), paint, edge_of(paint).unwrap_or(Stroke::NONE), StrokeKind::Inside);
    ringed(p, r, k, is);
}

/// Every colour round a square, and `own`, the one that's made of them, in the middle of it.
pub(crate) fn every(p: &Painter, c: Pos2, own: Color32, k: f32, is: Is) {
    let r = Rect::from_center_size(c, Vec2::splat(SQUARE * k));
    let soft = 0.5 / p.ctx().pixels_per_point();
    let round = theme::r(CORNER as u8).nw as f32;
    // (Four edges, from outside in: nothing, its colour, its colour, nothing. So it's smooth where it begins and ends.)
    let hole = 3.4 * k;
    let edges = [(-soft, 0.0), (soft, 1.0), (hole - soft, 1.0), (hole + soft, 0.0)];
    const N: u32 = 96;
    let mut m = Mesh::default();
    for i in 0..=N {
        let turn = i as f32 / N as f32;
        let way = Vec2::angled((turn - 0.25) * std::f32::consts::TAU);
        let hue = Color32::from(egui::ecolor::Hsva::new(turn % 1.0, 0.82, 1.0, 1.0));
        for (inwards, much) in edges {
            m.colored_vertex(c + way * out_to(way, SQUARE * k / 2.0 - inwards, (round * k.min(1.0) - inwards).max(0.0)), hue.gamma_multiply(much));
        }
        if i > 0 {
            for e in 0..3 {
                let (a, b) = ((i - 1) * 4 + e, i * 4 + e);
                m.add_triangle(a, a + 1, b);
                m.add_triangle(a + 1, b + 1, b);
            }
        }
    }
    p.add(Shape::mesh(m));
    let own_r = Rect::from_center_size(c, Vec2::splat(8.0 * k));
    p.rect(own_r, theme::r(2), own, edge_of(own).unwrap_or(Stroke::NONE), StrokeKind::Inside);
    ringed(p, r, k, is);
}

/// How far it is from the middle of a square to its edge, going `way` (one long): it's `half` to its sides, and its
/// corners are `round`.
fn out_to(way: Vec2, half: f32, round: f32) -> f32 {
    let (x, y) = (way.x.abs().max(1e-6), way.y.abs().max(1e-6));
    let flat = half / x.max(y);
    // (Past where the corner begins on both sides, it's the corner's own circle.)
    let m = half - round;
    if (x * flat) <= m || (y * flat) <= m {
        return flat;
    }
    let along = (x + y) * m;
    along + (along * along - 2.0 * m * m + round * round).max(0.0).sqrt()
}

/// The ring round a square.
fn ringed(p: &Painter, r: Rect, k: f32, is: Is) {
    if let Some(ring) = is.ring(k) {
        p.rect_stroke(r.expand(2.2 * k), theme::r(CORNER as u8 + 2), ring, StrokeKind::Outside);
    }
}

/// Where the drops are in `inside`, thinnest first: each one's middle, and how wide it is. (A little to the left: the thin
/// ones are next to nothing to see, and the room beside them looks like more than it is.)
pub(crate) fn drops(inside: Rect, k: f32) -> [(f32, f32); 5] {
    let mut x = inside.center().x - (DROPS_WIDE / 2.0 + 3.0) * k;
    DROPS.map(|d| {
        let at = x + d * k / 2.0;
        x += (d + BETWEEN) * k;
        (at, d * k)
    })
}

/// The drop that's nearest a size.
pub(crate) fn nearest(size: u8) -> usize {
    (0..5).min_by_key(|i| STOPS[*i].abs_diff(size)).unwrap_or(0)
}

/// The drop at `x`.
pub(crate) fn drop_at(at: &[(f32, f32); 5], x: f32) -> usize {
    (0..4).find(|i| x < (at[*i].0 + at[*i].1 / 2.0 + at[*i + 1].0 - at[*i + 1].1 / 2.0) / 2.0).unwrap_or(4)
}

/// Pulled along the drops: any size there is, each drop's own at its middle.
pub(crate) fn size_at(at: &[(f32, f32); 5], inside: Rect, x: f32) -> u8 {
    let mut to = vec![(inside.left(), 0.0f32)];
    to.extend(at.iter().zip(STOPS).map(|(a, s)| (a.0, s as f32)));
    to.push((inside.right(), 255.0));
    let x = x.clamp(inside.left(), inside.right());
    let size = to.windows(2).find(|w| x <= w[1].0).map_or(255.0, |w| egui::remap_clamp(x, w[0].0..=w[1].0.max(w[0].0 + 0.01), w[0].1..=w[1].1));
    size.round() as u8
}

/// How wide a drop is for a size: as wide as the drops are at theirs, and between them in between.
pub(crate) fn wide_for(size: u8) -> f32 {
    let s = size as f32;
    let n = (0..3).find(|i| s < STOPS[*i + 1] as f32).unwrap_or(3);
    let (a, b) = (STOPS[n] as f32, STOPS[n + 1] as f32);
    (DROPS[n] + (DROPS[n + 1] - DROPS[n]) * (s - a) / (b - a)).clamp(4.0, 24.0)
}

/// A drop of ink, `wide` across: a plain round one.
pub(crate) fn drop_of(p: &Painter, at: Pos2, wide: f32, ink: Color32, k: f32, is: Is) {
    if let Some(ring) = is.ring(k) {
        p.circle_stroke(at, wide / 2.0 + 3.1 * k, ring);
    }
    p.circle_filled(at, wide / 2.0, ink);
    if let Some(edge) = edge_of(ink) {
        p.circle_stroke(at, wide / 2.0 - 0.5, edge);
    }
}

/// The line a size draws, on a card over the drop it's from: as thick as it'll be, on a piece of the board's own `paper`
/// (over somebody's screen there's none, and it has the `edge` it has there), and what it's called. `keys`: a small line
/// under the name.
#[allow(clippy::too_many_arguments)]
pub(crate) fn line_card(p: &Painter, tip: Pos2, within: Rect, ink: Color32, half: f32, paper: Option<Color32>, edge: Option<Color32>, name: &str, keys: Option<&str>) {
    let ground = Color32::from_rgb(0x17, 0x17, 0x1a);
    let name = p.layout_no_wrap(name.into(), theme::bold_font(13.0), Color32::from_rgb(0xec, 0xea, 0xf0));
    let keys = keys.map(|t| p.layout_no_wrap(t.into(), theme::font(11.0), Color32::from_rgb(0xa9, 0xa5, 0xb2)));
    let up = (8.0 - half * 0.18).max(2.5);
    let (keys_wide, keys_high) = keys.as_ref().map_or((0.0, 0.0), |g| (g.size().x, g.size().y + 1.0));
    // (The line, and the paper round it.)
    let sheet = vec2(60.0 + half * 2.0 + 20.0, up * 2.0 + half * 2.0 + 14.0);
    let size = vec2(sheet.x.max(name.size().x + 12.0).max(keys_wide + 12.0) + 14.0, sheet.y + name.size().y + keys_high + 19.0);
    let x = tip.x.clamp(within.left() + size.x / 2.0 + 4.0, (within.right() - size.x / 2.0 - 4.0).max(within.left() + size.x / 2.0 + 4.0));
    let r = Rect::from_min_max(pos2(x - size.x / 2.0, tip.y - 7.0 - size.y), pos2(x + size.x / 2.0, tip.y - 7.0));
    under(p, r, 10.0, 3, 14, 150);
    let hair = Stroke::new(1.0f32, Color32::from_white_alpha(34));
    p.rect(r, 10, ground, hair, StrokeKind::Inside);
    p.add(Shape::convex_polygon(vec![pos2(tip.x - 7.0, r.bottom() - 1.0), pos2(tip.x + 7.0, r.bottom() - 1.0), tip], ground, Stroke::NONE));
    p.line_segment([pos2(tip.x - 7.0, r.bottom() - 0.5), tip], hair);
    p.line_segment([pos2(tip.x + 7.0, r.bottom() - 0.5), tip], hair);
    let on = Rect::from_center_size(pos2(x, r.top() + 7.0 + sheet.y / 2.0), vec2(size.x - 14.0, sheet.y));
    if let Some(c) = paper {
        p.rect_filled(on, 5, c);
    }
    let pts: Vec<Pos2> = (0..=48).map(|i| i as f32 / 48.0).map(|t| pos2(x - 30.0 + 60.0 * t, on.center().y + (t * std::f32::consts::TAU).sin() * up)).collect();
    let line = |half: f32, c: Color32| {
        p.add(Shape::line(pts.clone(), Stroke::new(half * 2.0, c)));
        for q in [pts[0], pts[48]] {
            p.circle_filled(q, half, c);
        }
    };
    if let Some(e) = edge {
        line(half + 1.4, e);
    }
    line(half, ink);
    p.galley(pos2(x - name.size().x / 2.0, r.bottom() - name.size().y - keys_high - 6.0), name, Color32::PLACEHOLDER);
    if let Some(g) = keys {
        p.galley(pos2(x - g.size().x / 2.0, r.bottom() - g.size().y - 6.0), g, Color32::PLACEHOLDER);
    }
}

// ---- the boards

/// Parts of the page's width: how thick its frame is, how far the ledge goes down from the page, how high the ledge's front
/// is, and how far that goes past the frame's sides.
const FRAME: f32 = 0.0072;
const LEDGE: f32 = 0.0222;
const FRONT: f32 = 0.0068;
const PAST_IT: f32 = 0.0070;

/// The page in the middle of `space`, its frame inside it too.
pub(crate) fn page_in(space: Rect) -> Rect {
    let round = frame(Rect::from_min_size(Pos2::ZERO, vec2(1.0, 1.0 / ASPECT)));
    let w = (space.width() / round.width()).min(space.height() / round.height()).max(1.0);
    Rect::from_min_size(space.center() - round.center().to_vec2() * w, vec2(w, w / ASPECT))
}

/// A board and all its frame, round its page.
pub(crate) fn frame(page: Rect) -> Rect {
    let w = page.width();
    Rect::from_min_max(page.min - vec2(FRAME + PAST_IT, FRAME) * w, page.max + vec2(FRAME + PAST_IT, LEDGE) * w)
}

/// A board on the wall: its shadow, its frame and its ledge, and the page's own ground.
pub(crate) fn hang(p: &Painter, page: Rect, dark: bool, ground: Color32) {
    let w = page.width();
    let all = frame(page);
    // (The frame, the ledge behind what lies on it, and its front.)
    let [side, behind, front] = if dark { [0x5c4030, 0x4a3326, 0x79563f] } else { [0x46484f, 0x383a40, 0x5d6068] }.map(|c: u32| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8));
    let light = Stroke::new(1.0f32, Color32::from_white_alpha(38));
    let round = (w * 0.006).clamp(3.0, 9.0);
    let body = Rect::from_min_max(page.min - Vec2::splat(FRAME * w), pos2(page.right() + FRAME * w, all.bottom() - 2.0));
    under(p, body, round, (w * 0.010).clamp(3.0, 18.0) as i8, (w * 0.030).clamp(8.0, 50.0) as u8, 120);
    p.rect_filled(body, CornerRadius { nw: round as u8, ne: round as u8, sw: 0, se: 0 }, side);
    p.line_segment([pos2(body.left() + round, body.top() + 0.5), pos2(body.right() - round, body.top() + 0.5)], light);
    p.rect_filled(page, 0, ground);
    let lip = Rect::from_min_max(pos2(all.left(), all.bottom() - FRONT * w), all.max);
    p.rect_filled(Rect::from_min_max(pos2(body.left(), page.bottom()), pos2(body.right(), lip.top() + 1.0)), 0, behind);
    p.rect_filled(lip, (round * 0.5).max(2.0), front);
    p.line_segment([pos2(lip.left() + round * 0.5, lip.top() + 0.5), pos2(lip.right() - round * 0.5, lip.top() + 0.5)], light);
}

/// An empty board's words, written on it by hand, in the middle of the page: where they end. None till they're there.
pub(crate) fn written(p: &Painter, page: Rect, mine: bool, c: Color32) -> Option<f32> {
    let w = page.width() * 0.44;
    let r = Rect::from_center_size(page.center() - vec2(0.0, page.height() * 0.045), vec2(w, w * 356.0 / 1100.0));
    let (tex, at) = whole(p, if mine { "board-mine" } else { "board-theirs" }, r)?;
    p.image(tex, at, ALL, c);
    Some(r.bottom())
}

/// What lies on a board's ledge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lies {
    /// The pen: a marker with a cap in my colour, or a stick of chalk.
    Pen,
    Eraser,
}

/// The things' sheet: how big it is, and where each is on it (a pen's colour apart from the rest of it, under it).
const THINGS: Vec2 = vec2(640.0, 288.0);

fn thing(dark: bool, what: Lies) -> (Rect, bool) {
    let at = |row: f32, w: f32, h: f32| Rect::from_min_size(pos2(0.0, row * 72.0), vec2(w, h));
    match (what, dark) {
        (Lies::Pen, false) => (at(0.0, 290.0, 34.0), true),
        (Lies::Pen, true) => (at(1.0, 258.0, 34.0), true),
        (Lies::Eraser, false) => (at(2.0, 264.0, 60.0), false),
        (Lies::Eraser, true) => (at(3.0, 235.0, 60.0), false),
    }
}

/// Where something lies on the ledge.
pub(crate) fn lies_at(page: Rect, dark: bool, what: Lies) -> Rect {
    let (part, w) = (thing(dark, what).0, page.width());
    let high = w * match (what, dark) {
        (Lies::Pen, false) => 0.0112,
        (Lies::Pen, true) => 0.0098,
        (Lies::Eraser, _) => 0.0145,
    };
    let x = page.left() + w * if what == Lies::Pen { 0.735 } else { 0.17 };
    let size = vec2(high * part.width() / part.height(), high);
    Rect::from_min_size(pos2(x - size.x / 2.0, page.bottom() + w * (LEDGE - FRONT) + 0.5 - high), size)
}

/// A black marker's cap has a little light in it, or its shape's lost.
fn lit(c: Color32) -> Color32 {
    if c.r().max(c.g()).max(c.b()) >= 70 {
        return c;
    }
    Color32::from_rgb(c.r().max(40), c.g().max(39), c.b().max(44))
}

/// Something on the ledge, `up` lifted off it.
pub(crate) fn lie(p: &Painter, page: Rect, dark: bool, what: Lies, ink: Color32, up: f32) {
    let r = lies_at(page, dark, what);
    under(p, Rect::from_min_max(pos2(r.left() + 1.0, r.bottom() - r.height() * 0.45), r.max), r.height() * 0.2, 1, (3.0 + up) as u8, 190);
    let r = r.translate(vec2(0.0, -up));
    // (The sheet as big as it's drawn: what's on it is as many of its dots as it has.)
    let (part, colored) = thing(dark, what);
    let k = r.width() / part.width();
    let Some((tex, _)) = whole(p, "board-things", Rect::from_min_size(Pos2::ZERO, THINGS * k)) else { return };
    let mut m = Mesh::with_texture(tex);
    let mut add = |part: Rect, c: Color32| {
        let uv = |p: Pos2| pos2(p.x / THINGS.x, p.y / THINGS.y);
        m.add_rect_with_uv(r, Rect::from_min_max(uv(part.min), uv(part.max)), c);
    };
    if colored {
        add(part, lit(ink));
        add(part.translate(vec2(0.0, 36.0)), Color32::WHITE);
    } else {
        add(part, Color32::WHITE);
    }
    p.add(Shape::mesh(m));
}

// ---- chalk

/// How much of the page's width one tile of the slate's grain covers.
const GRAIN_WIDE: f32 = 0.15;
const GRAIN: usize = 256;

/// What the slate keeps of a line of chalk: grain, the same at every edge as at the one across from it.
fn grain() -> egui::ColorImage {
    // (The same grain every time: numbers from where a dot is.)
    let dice = |x: usize, y: usize, salt: u32| {
        let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ salt.wrapping_mul(0xc2b2_ae3d);
        h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
        ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
    };
    // (Noise `step` dots wide, smooth between them and round the edges.)
    let noise = |x: usize, y: usize, step: usize, salt: u32| {
        let n = GRAIN / step;
        let (i, j, fx, fy) = (x / step, y / step, (x % step) as f32 / step as f32, (y % step) as f32 / step as f32);
        let (fx, fy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let at = |a: usize, b: usize| dice((i + a) % n, (j + b) % n, salt);
        egui::lerp(egui::lerp(at(0, 0)..=at(1, 0), fx)..=egui::lerp(at(0, 1)..=at(1, 1), fx), fy)
    };
    let mut img = egui::ColorImage::filled([GRAIN, GRAIN], Color32::WHITE);
    for y in 0..GRAIN {
        for x in 0..GRAIN {
            let rough = noise(x, y, 2, 1) * 0.55 + noise(x, y, 4, 2) * 0.3 + noise(x, y, 32, 3) * 0.15;
            // (Mostly there, with holes where the slate's low.)
            let a = ((rough - 0.24) * 3.4).clamp(0.30, 1.0);
            img.pixels[y * GRAIN + x] = Color32::from_white_alpha((a * 255.0) as u8);
        }
    }
    img
}

/// The grain as a texture, kept in `kept`.
pub(crate) fn grain_in(ctx: &egui::Context, kept: &mut Option<egui::TextureHandle>) -> egui::TextureId {
    let options = egui::TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..egui::TextureOptions::LINEAR };
    kept.get_or_insert_with(|| ctx.load_texture("whiteboard-chalk", grain(), options)).id()
}

/// A line of chalk through `pts`: the same line, with the slate's grain in it. (The grain's the board's, not the line's: it
/// stays where it is while one's drawn over it. `corners`: as `draw::round_in` has it.)
pub(crate) fn chalk(p: &Painter, grain: egui::TextureId, page: Rect, pts: &[Pos2], half: f32, c: Color32, corners: &mut usize) {
    let mut t = egui::epaint::Tessellator::new(p.ctx().pixels_per_point(), Default::default(), [1, 1], Vec::new());
    let mut m = Mesh::default();
    for piece in crate::draw::pieces(pts).into_iter().filter(|x| x.len() > 1) {
        t.tessellate_path(&egui::epaint::PathShape::line(piece.to_vec(), Stroke::new(half * 2.0, c)), &mut m);
    }
    for q in crate::draw::round_in(pts, corners) {
        t.tessellate_circle(egui::epaint::CircleShape::filled(q, half, c), &mut m);
    }
    m.texture_id = grain;
    let k = 1.0 / (page.width() * GRAIN_WIDE).max(1.0);
    for v in &mut m.vertices {
        v.uv = ((v.pos - page.min) * k).to_pos2();
    }
    p.add(Shape::mesh(m));
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_engine::ink;

    /// Each drop's line is twice as thick as the one before it, and a drop's own size is what a click on it gives.
    #[test]
    fn every_drop_is_twice_the_last() {
        for w in STOPS.windows(2) {
            let more = ink::thick(w[1]) / ink::thick(w[0]);
            assert!((more - 2.0).abs() < 0.02, "{w:?}: {more}");
        }
        let b = Rect::from_min_size(pos2(40.0, 10.0), vec2(DROPS_WIDE + 12.0, 34.0));
        assert!((DROPS.iter().sum::<f32>() + BETWEEN * 4.0 - DROPS_WIDE).abs() < 0.01);
        for k in [1.0, 0.86] {
            let at = drops(b, k);
            for (i, (x, wide)) in at.into_iter().enumerate() {
                assert!(x - wide / 2.0 >= b.left() && x + wide / 2.0 <= b.right(), "the drop {i} is off its place");
                assert!((drop_at(&at, x - wide / 2.0), drop_at(&at, x + wide / 2.0), size_at(&at, b, x)) == (i, i, STOPS[i]), "the drop {i}");
                assert!(i == 0 || at[i - 1].0 + at[i - 1].1 / 2.0 + 6.0 < x - wide / 2.0, "two drops run together at {i}");
            }
            // Pulled along them, there's no going back and nothing left out at the ends.
            let all: Vec<u8> = (0..=130).map(|n| size_at(&at, b, b.left() - 6.0 + n as f32)).collect();
            assert!(all.windows(2).all(|w| w[0] <= w[1]) && (all[0], all[130]) == (0, 255), "{all:?}");
        }
        for n in 0..=255u8 {
            assert!(n == 0 || wide_for(n) >= wide_for(n - 1), "{n}");
        }
        assert!(STOPS.iter().zip(DROPS).all(|(s, d)| (wide_for(*s) - d).abs() < 0.01));
        // (What a whiteboard and a share start with.)
        assert_eq!((nearest(85), nearest(128)), (1, 2));
    }

    /// Whatever the ink, its square and its drops can be told from the toolbar they're on, over whatever that lies: by how
    /// bright they are, by their colour, or by the edge they have. (Blue, of the white dish they lay in once: "I don't like
    /// that this is all dark, but white where I select the line size". So it's dark, and black ink mustn't be lost on it.)
    #[test]
    fn every_ink_shows_on_the_toolbar() {
        let edge = |c: Color32| edge_of(c).map_or(0, |e| e.color.a());
        for r in (0..=255u8).step_by(15) {
            for g in (0..=255u8).step_by(15) {
                for b in (0..=255u8).step_by(15) {
                    let c = Color32::from_rgb(r, g, b);
                    // (Nearly black, to as light as it gets over a white screen.)
                    assert!(edge(c) >= 60 || seen(c) > 62.0, "{c:?} can't be seen: edge {}, {} to the eye", edge(c), seen(c));
                }
            }
        }
        assert_eq!(edge(Color32::from_rgb(0x1c, 0x19, 0x21)), 96, "black ink has its edge");
        assert!([Color32::WHITE, Color32::from_rgb(0xff, 0xd2, 0x1f), Color32::from_rgb(0xf2, 0x3f, 0x5b)].into_iter().all(|c| edge(c) == 0), "bright ones have none");
    }

    /// The colours, their box and the drops are plain: a flat square or a flat round of the very colour it draws in, no
    /// picture of one, no shine and no shadow. (Blue, of painted pans in a metal tin: "the boxes with different colors have
    /// so much going on".)
    #[test]
    fn the_toolbar_stays_plain() {
        let ctx = egui::Context::default();
        let ink = Color32::from_rgb(0x9a, 0x4d, 0xf6);
        let mut out = Vec::new();
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let from = |ctx: &egui::Context| ctx.graphics(|g| g.get(egui::LayerId::background()).map_or(0, |l| l.all_entries().count()));
            let before = from(ctx);
            color_box(&p, Rect::from_min_size(pos2(0.0, 0.0), vec2(182.0, 34.0)), 1.0);
            square(&p, pos2(20.0, 20.0), ink, 1.0, Is::There);
            drop_of(&p, pos2(60.0, 20.0), 12.0, ink, 1.0, Is::There);
            out = ctx.graphics(|g| g.get(egui::LayerId::background()).unwrap().all_entries().skip(before).map(|s| s.shape.clone()).collect());
        });
        assert_eq!(out.len(), 3, "{out:?}");
        for (n, s) in out.iter().enumerate() {
            let (fill, soft) = match s {
                Shape::Rect(r) => (r.fill, r.blur_width),
                Shape::Circle(c) => (c.fill, 0.0),
                other => panic!("{other:?} isn't plain"),
            };
            assert!(soft == 0.0 && (n == 0 || fill == ink), "{s:?}");
        }
    }

    /// Going round the square of every colour, its edge is where a square with round corners has it.
    #[test]
    fn the_square_of_every_color_is_square() {
        for (half, round) in [(9.0, 5.0), (9.0, 0.0), (5.6, 1.6)] {
            for i in 0..360 {
                let way = Vec2::angled((i as f32).to_radians());
                let at = way * out_to(way, half, round);
                let past = vec2(at.x.abs() - (half - round), at.y.abs() - (half - round));
                let off = if past.x > 0.0 && past.y > 0.0 { past.length() - round } else { past.x.max(past.y) - round };
                assert!(off.abs() < 0.01, "{half} {round}, at {i}: {at:?} is {off} off");
            }
        }
    }

    /// What's on a ledge stands on it, whole, and clear of the page and of what else is there.
    #[test]
    fn whats_on_the_ledge_stays_there() {
        for w in [420.0, 700.0, 1300.0, 2400.0] {
            let page = page_in(Rect::from_min_size(pos2(30.0, 60.0), vec2(w, w * 0.7)));
            for dark in [false, true] {
                let (all, pen, rubber) = (frame(page), lies_at(page, dark, Lies::Pen), lies_at(page, dark, Lies::Eraser));
                for r in [pen, rubber] {
                    assert!(all.contains_rect(r) && r.top() >= page.bottom() - 0.1 && r.left() > page.left() && r.right() < page.right(), "{w}: {r:?} on {all:?}");
                }
                assert!(!pen.intersects(rubber));
            }
        }
    }

    /// Chalk leaves some of itself out, and never so much that a line can't be read; and its tiles meet.
    #[test]
    fn chalk_can_be_read() {
        let g = grain();
        let a: Vec<f32> = g.pixels.iter().map(|c| c.a() as f32 / 255.0).collect();
        let mean = a.iter().sum::<f32>() / a.len() as f32;
        assert!((0.72..0.95).contains(&mean) && a.iter().any(|v| *v < 0.4), "{mean}");
        let step = |i: usize, j: usize| (a[i] - a[j]).abs();
        let inside: f32 = (0..GRAIN).map(|y| step(y * GRAIN + 100, y * GRAIN + 101)).sum();
        let over: f32 = (0..GRAIN).map(|y| step(y * GRAIN + GRAIN - 1, y * GRAIN)).sum();
        assert!(over < inside * 1.8 + 4.0, "the tiles don't meet: {over} against {inside}");
    }
}
