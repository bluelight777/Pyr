//! What the pen's toolbar and the whiteboards are made of (0.17.3, Blue, of the slider a line's thickness was picked with:
//! "this doesn't look good. fix this particular button and improve the whiteboard with higgsfield"; of the pens, the drops
//! and the paint he was shown for it: "I like the drops of ink the best, but it looks very similar to the color choices,
//! maybe you could put the color choices in a box?"; and of the drops on a dish as white as the paper: "I don't like that
//! this is all dark, but white where I select the line size"). So a colour's a square of paint in a tin, and a thickness a
//! round wet drop of ink in another: nobody takes the one for the other, and they're a set. A whiteboard hangs on the wall
//! in its frame, or it's a blackboard in a wooden one, chalk and all, with a pen in my colour and an eraser on its ledge.
//!
//! The pictures are Higgsfield's, cut by `tools/make-board-art.py`; the colours are put on them here.

use eframe::egui::{self, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_proto::whiteboard::ASPECT;

use crate::casino::sharp;
use crate::theme;

/// (Found by name with the casino's: read when they're first wanted, made as big as they're shown, let go of after.)
pub(crate) const PICS: &[(&str, &[u8])] = &[
    ("board-paints", include_bytes!("../assets/board/paints.webp")),
    ("board-white", include_bytes!("../assets/board/white.webp")),
    ("board-slate", include_bytes!("../assets/board/slate.webp")),
    ("board-things", include_bytes!("../assets/board/things.webp")),
    ("board-mine", include_bytes!("../assets/board/mine.webp")),
    ("board-theirs", include_bytes!("../assets/board/theirs.webp")),
];

/// A whole picture as big as `r`, and where it goes (on whole pixels). None till it's made.
fn whole(p: &Painter, name: &str, r: Rect) -> Option<(egui::TextureId, Rect)> {
    sharp::tex(p, name, (0, 1), r, (0.5, 0.5)).map(|(t, at)| (t.id(), at))
}

const ALL: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1.0, 1.0) };

// ---- the paint box and the drops of ink

/// The paints' sheet in points, and what's where on it (the same numbers as the tool that makes it): in its first row
/// each pan's paint, in the second its edge and its shine; then the drops' ink, and under that their shine; and the box,
/// its left end, a slice of its middle, and its right end.
const SHEET: Vec2 = vec2(168.0, 128.0);
const PAN: Vec2 = vec2(24.0, 28.0);
const PAN_IS: Vec2 = vec2(21.0, 23.4);
/// The last pan has every colour in it.
const EVERY: usize = 6;
const DROPS: [f32; 5] = [7.0, 10.5, 15.0, 20.5, 27.0];
const CELLS: [f32; 5] = [12.0, 16.0, 20.0, 24.0, 32.0];
const DROPS_AT: f32 = 56.0;
const DROP_ROW: f32 = 36.0;
const BOX_AT: Pos2 = pos2(112.0, 56.0);
const BOX_END: f32 = 5.5;
const BOX_MID: f32 = 8.0;
/// How high the two tins are, on a toolbar with room for them.
const HIGH: f32 = 36.0;
/// How far they go past what's in them, to either side.
const PAST: f32 = 5.0;
/// How light a tin is inside.
const TIN: u8 = 36;
/// Between two drops.
const BETWEEN: f32 = 8.0;
/// All the drops, and what's between them.
pub(crate) const DROPS_WIDE: f32 = 80.0 + BETWEEN * 4.0;

/// How thick each drop's line is, as the pen has its size: each twice as thick as the one before.
pub(crate) const STOPS: [u8; 5] = [20, 75, 130, 185, 240];
pub(crate) const NAMES: [&str; 5] = ["Extra thin", "Thin", "Medium", "Thick", "Extra thick"];

/// A piece of the sheet drawn at `to`, in a colour.
fn piece(m: &mut Mesh, part: Rect, to: Rect, c: Color32) {
    let uv = |p: Pos2| pos2(p.x / SHEET.x, p.y / SHEET.y);
    m.add_rect_with_uv(to, Rect::from_min_max(uv(part.min), uv(part.max)), c);
}

/// The paints' sheet, `k` times as big as it says.
fn sheet(p: &Painter, k: f32) -> Option<egui::TextureId> {
    whole(p, "board-paints", Rect::from_min_size(Pos2::ZERO, SHEET * k)).map(|t| t.0)
}

/// A shadow under something round-cornered.
fn under(p: &Painter, r: Rect, round: f32, down: i8, blur: u8, a: u8) {
    p.add(egui::Shadow { offset: [0, down], blur, spread: 0, color: Color32::from_black_alpha(a) }.as_shape(r, CornerRadius::same(round as u8)));
}

/// Black ink and paint are as dark as the tin they're in: a little light in them, and their shine shows.
fn lit(c: Color32) -> Color32 {
    if c.r().max(c.g()).max(c.b()) >= 70 {
        return c;
    }
    Color32::from_rgb(c.r().max(40), c.g().max(39), c.b().max(44))
}

/// What's round the paints, or round the drops: a little past them.
pub(crate) fn round_it(inside: Rect, k: f32) -> Rect {
    Rect::from_center_size(inside.center(), vec2(inside.width() + PAST * 2.0, HIGH * k))
}

/// The tin the colours are in, and the one the drops of ink are in, round what's `inside` it. Where it is.
pub(crate) fn tin(p: &Painter, inside: Rect, k: f32) -> Rect {
    let r = round_it(inside, k);
    under(p, r, 7.0 * k, 1, 5, 190);
    let Some(tex) = sheet(p, k) else {
        p.rect(r, 7.0 * k, Color32::from_gray(TIN), Stroke::new(1.0f32, Color32::from_gray(96)), StrokeKind::Inside);
        return r;
    };
    let mut m = Mesh::with_texture(tex);
    let end = BOX_END * k;
    let (at, h) = (BOX_AT, vec2(0.0, HIGH));
    let ends = [(at.x, BOX_END, r.left(), end), (at.x + BOX_END + 1.0, BOX_MID - 2.0, r.left() + end, r.width() - end * 2.0), (at.x + BOX_END + BOX_MID, BOX_END, r.right() - end, end)];
    for (x, w, to, wide) in ends {
        piece(&mut m, Rect::from_min_max(pos2(x, at.y), pos2(x + w, at.y + h.y)), Rect::from_min_size(pos2(to, r.top()), vec2(wide, r.height())), Color32::WHITE);
    }
    p.add(Shape::mesh(m));
    r
}

/// How something to pick looks: pointed at, or the one that's picked.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Is {
    There,
    Under,
    Picked,
}

/// A pan of paint in the box, its middle at `c`: the `n`th, in `paint`; without one, the pan with every colour in it, and
/// my own (`own`) in the middle of that.
pub(crate) fn pan(p: &Painter, c: Pos2, n: usize, paint: Option<Color32>, own: Option<Color32>, k: f32, is: Is) {
    let picked = is == Is::Picked;
    let r = Rect::from_center_size(c, PAN_IS * k * if picked { 1.05 } else { 1.0 });
    under(p, r, 3.0 * k, 1, 3, 170);
    let edge = match is {
        Is::There => Color32::from_gray(150),
        Is::Under => Color32::from_gray(222),
        Is::Picked => Color32::WHITE,
    };
    if let Some(tex) = sheet(p, k) {
        let n = if paint.is_some() { n.min(EVERY - 1) } else { EVERY };
        let cell = |row: f32| Rect::from_center_size(pos2((n as f32 + 0.5) * PAN.x, (row + 0.5) * PAN.y), PAN_IS);
        let mut m = Mesh::with_texture(tex);
        piece(&mut m, cell(0.0), r, paint.map_or(Color32::WHITE, lit));
        piece(&mut m, cell(1.0), r, edge);
        p.add(Shape::mesh(m));
    } else {
        p.rect(r, 3.0 * k, paint.map_or(Color32::from_gray(200), lit), Stroke::new(1.5 * k, edge), StrokeKind::Inside);
    }
    if let Some(own) = own {
        p.rect(Rect::from_center_size(c, Vec2::splat(10.0 * k)), 2.5 * k, lit(own), Stroke::new(1.3 * k, Color32::WHITE), StrokeKind::Outside);
    }
    if picked {
        p.rect_stroke(r.expand(1.6 * k), 5.0 * k, Stroke::new(1.8 * k, Color32::WHITE), StrokeKind::Outside);
    }
}

/// Where the drops are in `inside`, thinnest first: each one's middle, and how wide it is.
pub(crate) fn drops(inside: Rect, k: f32) -> [(f32, f32); 5] {
    let mut x = inside.center().x - DROPS_WIDE * k / 2.0;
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
    (DROPS[n] + (DROPS[n + 1] - DROPS[n]) * (s - a) / (b - a)).clamp(5.5, 27.6)
}

/// How bright a colour is to the eye, 0 to 255.
fn seen(c: Color32) -> f32 {
    c.r() as f32 * 0.30 + c.g() as f32 * 0.59 + c.b() as f32 * 0.11
}

/// The edge a drop has that's as dark as the tin it lies in (black ink's, as the black pan has one): the nearer the two
/// are, the more of it there is.
fn edge_of(ink: Color32) -> f32 {
    (1.0 - (seen(lit(ink)) - TIN as f32).abs() / 34.0).clamp(0.0, 1.0)
}

/// A drop of ink in the tin: the `n`th picture of one, `wide` across.
pub(crate) fn drop_of(p: &Painter, at: Pos2, n: usize, wide: f32, ink: Color32, k: f32, is: Is) {
    let r = Rect::from_center_size(at, Vec2::splat(wide));
    match is {
        Is::Picked => {
            p.circle_stroke(at, wide / 2.0 + 3.1 * k, Stroke::new(1.8 * k, Color32::WHITE));
        }
        Is::Under => {
            p.circle_stroke(at, wide / 2.0 + 3.1 * k, Stroke::new(1.2 * k, Color32::from_white_alpha(115)));
        }
        Is::There => {}
    }
    under(p, r, wide / 2.0, 1, 3, 190);
    if let Some(tex) = sheet(p, k) {
        let x = CELLS[..n].iter().sum::<f32>() + CELLS[n] / 2.0;
        let cell = |row: f32| Rect::from_center_size(pos2(x, DROPS_AT + (row + 0.5) * DROP_ROW), Vec2::splat(DROPS[n]));
        let mut m = Mesh::with_texture(tex);
        piece(&mut m, cell(0.0), r, lit(ink));
        piece(&mut m, cell(1.0), r, Color32::WHITE);
        p.add(Shape::mesh(m));
    } else {
        p.circle_filled(at, wide / 2.0, lit(ink));
    }
    let edge = edge_of(ink);
    if edge > 0.0 {
        p.circle_stroke(at, wide / 2.0 - 0.3 * k, Stroke::new(1.0 * k, Color32::from_gray(150).gamma_multiply(edge)));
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

struct Hung {
    picture: &'static str,
    /// How far its frame goes past the page: to the left, over it, to the right and under it, of the page's width.
    round: [f32; 4],
    /// Where what's on its ledge stands, under the page.
    ledge: f32,
}

const WHITE: Hung = Hung { picture: "board-white", round: [0.02612, 0.01468, 0.02676, 0.0341], ledge: 0.0203 };
const SLATE: Hung = Hung { picture: "board-slate", round: [0.03779, 0.02476, 0.0404, 0.03801], ledge: 0.0176 };

fn hung(dark: bool) -> &'static Hung {
    if dark { &SLATE } else { &WHITE }
}

/// The page in the middle of `space`, its frame inside it too: whichever of the boards has the wider one, so that another
/// paper isn't another page.
pub(crate) fn page_in(space: Rect) -> Rect {
    let [l, t, r, b] = [0, 1, 2, 3].map(|i| WHITE.round[i].max(SLATE.round[i]));
    let w = (space.width() / (1.0 + l + r)).min(space.height() / (1.0 / ASPECT + t + b)).max(1.0);
    let size = vec2(w, w / ASPECT);
    let all = size + vec2(l + r, t + b) * w;
    Rect::from_min_size(space.center() - all / 2.0 + vec2(l, t) * w, size)
}

/// A board and all its frame, round its page.
pub(crate) fn frame(page: Rect, dark: bool) -> Rect {
    let [l, t, r, b] = hung(dark).round;
    Rect::from_min_max(page.min - vec2(l, t) * page.width(), page.max + vec2(r, b) * page.width())
}

/// A soft light: brightest in the middle of `r`, gone at its edge.
fn glow(p: &Painter, r: Rect, c: Color32) {
    let mut m = Mesh::default();
    const RINGS: u32 = 6;
    const ROUND: u32 = 40;
    for ring in 0..=RINGS {
        let t = ring as f32 / RINGS as f32;
        // (Smooth where it begins and where it ends.)
        let much = 1.0 - t * t * (3.0 - 2.0 * t);
        for i in 0..ROUND {
            m.colored_vertex(r.center() + Vec2::angled(i as f32 / ROUND as f32 * std::f32::consts::TAU) * r.size() / 2.0 * t, c.gamma_multiply(much));
        }
    }
    for ring in 0..RINGS {
        for i in 0..ROUND {
            let (a, b, on) = (ring * ROUND + i, ring * ROUND + (i + 1) % ROUND, ROUND);
            m.add_triangle(a, b, a + on);
            m.add_triangle(b, b + on, a + on);
        }
    }
    p.add(Shape::mesh(m));
}

/// A board on the wall: the light on it, its shadow, its frame and its own ground (in `ground` till the picture's there).
pub(crate) fn hang(p: &Painter, page: Rect, dark: bool, ground: Color32) {
    let (r, w) = (frame(page, dark), page.width());
    glow(p, Rect::from_center_size(r.center() - vec2(0.0, w * 0.02), r.size() * vec2(1.5, 1.7)), Color32::from_white_alpha(16));
    let blur = (w * 0.035).clamp(10.0, 60.0);
    under(p, r.shrink2(vec2(w * 0.012, 0.0)), 4.0, (w * 0.014).clamp(4.0, 24.0) as i8, blur as u8, 150);
    let picture = hung(dark).picture;
    let there = whole(p, picture, r);
    // (One that's still to be made takes half a second: it comes up over the plain one, and doesn't jump out.)
    let up = p.ctx().animate_bool_with_time(egui::Id::new(("a board's picture", picture)), there.is_some(), 0.18);
    if there.is_none() || up < 1.0 {
        p.rect_filled(r, 3, if dark { Color32::from_rgb(0x5a, 0x35, 0x22) } else { Color32::from_gray(48) });
        p.rect_filled(page, 0, ground);
    }
    if let Some((tex, at)) = there {
        p.image(tex, at, ALL, Color32::WHITE.gamma_multiply(up));
    }
}

/// Has the picture of a board made that's about to be hung.
pub(crate) fn soon(p: &Painter, page: Rect, dark: bool) {
    sharp::ready(p, hung(dark).picture, (0, 1), frame(page, dark), (0.5, 0.5));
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
        (Lies::Pen, false) => 0.0125,
        (Lies::Pen, true) => 0.0110,
        (Lies::Eraser, false) => 0.0195,
        (Lies::Eraser, true) => 0.0170,
    };
    let x = page.left() + w * if what == Lies::Pen { 0.735 } else { 0.17 };
    let size = vec2(high * part.width() / part.height(), high);
    Rect::from_min_size(pos2(x - size.x / 2.0, page.bottom() + w * hung(dark).ledge - high), size)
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
/// stays where it is while one's drawn over it.)
pub(crate) fn chalk(p: &Painter, grain: egui::TextureId, page: Rect, pts: &[Pos2], half: f32, c: Color32) {
    let mut t = egui::epaint::Tessellator::new(p.ctx().pixels_per_point(), Default::default(), [1, 1], Vec::new());
    let mut m = Mesh::default();
    for piece in crate::draw::pieces(pts).into_iter().filter(|x| x.len() > 1) {
        t.tessellate_path(&egui::epaint::PathShape::line(piece.to_vec(), Stroke::new(half * 2.0, c)), &mut m);
    }
    for q in crate::draw::round_at(pts) {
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
        for k in [1.0, 0.86] {
            let at = drops(b, k);
            for (i, (x, wide)) in at.into_iter().enumerate() {
                assert!(x - wide / 2.0 >= b.left() && x + wide / 2.0 <= b.right(), "the drop {i} is off its tin");
                assert!((drop_at(&at, x - wide / 2.0), drop_at(&at, x + wide / 2.0), size_at(&at, b, x)) == (i, i, STOPS[i]), "the drop {i}");
                assert!(i == 0 || at[i - 1].0 + at[i - 1].1 / 2.0 + 6.0 < x - wide / 2.0, "two drops run together at {i}");
            }
            // Pulled along them, there's no going back and nothing left out at the ends.
            let all: Vec<u8> = (0..=136).map(|n| size_at(&at, b, b.left() - 6.0 + n as f32)).collect();
            assert!(all.windows(2).all(|w| w[0] <= w[1]) && (all[0], all[136]) == (0, 255), "{all:?}");
        }
        for n in 0..=255u8 {
            assert!(n == 0 || wide_for(n) >= wide_for(n - 1), "{n}");
        }
        assert!(STOPS.iter().zip(DROPS).all(|(s, d)| (wide_for(*s) - d).abs() < 0.01));
        // (What a whiteboard and a share start with.)
        assert_eq!((nearest(85), nearest(128)), (1, 2));
    }

    /// Whatever the ink, a drop of it can be told from the tin it lies in: by how bright it is, by its colour, or by the edge
    /// it has. (Blue, of the white dish it lay on before: "I don't like that this is all dark, but white where I select the
    /// line size". So the tin's dark, and black ink mustn't be lost in it.)
    #[test]
    fn every_ink_shows_in_the_tin() {
        let hard = |c: Color32| edge_of(c) < 0.5 && (seen(lit(c)) - TIN as f32).abs() < 17.0 && c.r().max(c.g()).max(c.b()) - c.r().min(c.g()).min(c.b()) < 60;
        for r in (0..=255u8).step_by(15) {
            for g in (0..=255u8).step_by(15) {
                for b in (0..=255u8).step_by(15) {
                    let c = Color32::from_rgb(r, g, b);
                    assert!(!hard(c), "{c:?} can't be seen: edge {}, {} to the eye", edge_of(c), seen(lit(c)));
                }
            }
        }
        assert!(edge_of(Color32::from_rgb(0x1c, 0x19, 0x21)) > 0.8, "black ink has its edge");
        assert!([Color32::WHITE, Color32::from_rgb(0xff, 0xd2, 0x1f), Color32::from_rgb(0xf2, 0x3f, 0x5b)].into_iter().all(|c| edge_of(c) == 0.0), "bright ones have none");
    }

    /// The sheet's as the tool cut it: paint in every pan, ink in every drop, the shine under each, and the box's ends.
    #[test]
    fn everythings_where_its_looked_for() {
        let read = |name: &str| image::load_from_memory(PICS.iter().find(|p| p.0 == name).unwrap().1).unwrap().into_rgba8();
        let img = read("board-paints");
        let k = img.width() as f32 / SHEET.x;
        assert_eq!(img.dimensions(), ((SHEET.x * k) as u32, (SHEET.y * k) as u32));
        let at = |p: Pos2| img.get_pixel((p.x * k) as u32, (p.y * k) as u32).0;
        for n in 0..=EVERY {
            let c = pos2((n as f32 + 0.5) * PAN.x, PAN.y / 2.0);
            assert!(at(c)[3] > 250, "no paint in the pan {n}");
            assert!(at(c + vec2(PAN_IS.x / 2.0 - 0.8, PAN.y))[3] > 200, "no edge round the pan {n}");
            assert!(at(pos2(n as f32 * PAN.x + 0.3, 1.0))[3] == 0, "the pan {n} runs into the next");
        }
        for n in 0..5 {
            let c = pos2(CELLS[..n].iter().sum::<f32>() + CELLS[n] / 2.0, DROPS_AT + DROP_ROW / 2.0);
            assert!(at(c)[3] > 250 && at(c + vec2(DROPS[n] * 0.46, 0.0))[3] > 150, "no drop {n}");
            assert!(at(c + vec2(DROPS[n] / 2.0 + 0.8, 0.0))[3] < 20, "the drop {n} is wider than it says");
        }
        assert!(at(BOX_AT + vec2(BOX_END + BOX_MID / 2.0, HIGH / 2.0))[3] > 250);
        // The boards' openings are the page's shape, and as light and as dark as the ink on them takes them for.
        for (h, dark) in [(&WHITE, false), (&SLATE, true)] {
            let img = read(h.picture);
            let page = Rect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 900.0));
            let r = frame(page, dark);
            assert!((r.aspect_ratio() - img.width() as f32 / img.height() as f32).abs() < 0.004, "{}: {} by {}", h.picture, r.aspect_ratio(), img.width() as f32 / img.height() as f32);
            let at = |p: Pos2| { let q = (p - r.min) / r.size(); img.get_pixel((q.x * img.width() as f32) as u32, (q.y * img.height() as f32) as u32).0 };
            for x in [0.004, 0.25, 0.5, 0.75, 0.996] {
                for y in [0.008, 0.5, 0.99] {
                    let c = at(pos2(1600.0 * x, 900.0 * y));
                    let l = (c[0] as u32 + c[1] as u32 + c[2] as u32) / 3;
                    assert!(c[3] == 255 && if dark { l < 95 } else { l > 236 }, "{} at {x}, {y}: {c:?}", h.picture);
                }
            }
        }
    }

    /// What's on a ledge stands on it, whole, and clear of the page and of what else is there.
    #[test]
    fn whats_on_the_ledge_stays_there() {
        for w in [420.0, 700.0, 1300.0, 2400.0] {
            let page = page_in(Rect::from_min_size(pos2(30.0, 60.0), vec2(w, w * 0.7)));
            for dark in [false, true] {
                let (all, pen, rubber) = (frame(page, dark), lies_at(page, dark, Lies::Pen), lies_at(page, dark, Lies::Eraser));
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
