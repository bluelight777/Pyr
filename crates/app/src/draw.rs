//! Drawing on a screen share, here on the screen (0.16.22, Blue: "Allow people to draw on
//! someone's screen in Pyr. ... 3 different thicknesses of lines and 5 different awesome colors
//! to choose from"; then "Make it so that someone has to allow someone to write on their screen",
//! "everyone has to give permission in a given session"). Watching a share, a pencil shows by its
//! full screen button: the first click asks its sharer, who gets a card (Allow, Not now;
//! `corner_invites`); once they let me, the pen's in my hand, and what I draw on the picture lands
//! on the same spot of their screen, and in front of everyone watching, for as long as we're both
//! in the call. The sharer's own button there opens their share's menu: who may draw, taken back
//! with a click, and whether people may ask at all. (The lines, and how long they stay:
//! `pyr_engine::ink`.)
//!
//! Since 0.17.3 the pen makes more than lines ([`Tool`]: arrows, boxes, circles, words typed on the
//! picture), in any colour and size, and what I drew can be taken back.

use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{self, Color32, CursorIcon, Key, Modifiers, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_engine::Engine;
use pyr_engine::ink::{self, Nib};
use pyr_engine::ink_text;
use pyr_engine::state::{AppState, ServerView, VideoKey};
use pyr_proto::control::{SCREEN_DRAW_FEATURE, SessionId};
use pyr_proto::media::track;

use crate::app::{Act, PyrApp};
use crate::board_art::{self, Is};
use crate::{icons, theme};

/// The toolbar: how wide each thing on it is, what's between two groups of them, and at its ends.
pub(crate) const TOOL: f32 = 30.0;
pub(crate) const SWATCH: f32 = 26.0;
pub(crate) const MIX: f32 = SWATCH;
/// (The drops of ink, and a little at their ends.)
pub(crate) const SIZES: f32 = board_art::DROPS_WIDE + 12.0;
pub(crate) const BUTTON: f32 = 28.0;
pub(crate) const GAP: f32 = 17.0;
pub(crate) const ENDS: f32 = 12.0;
pub(crate) const ROW: f32 = 44.0;
/// Which colour's picked when it's my own, past Pyr's.
const OWN: u8 = ink::COLORS.len() as u8;
/// Colours to start one's own from.
pub(crate) const QUICK: [[u8; 3]; 8] = [[255, 255, 255], [16, 16, 20], [255, 122, 26], [255, 120, 200], [20, 184, 166], [52, 98, 255], [150, 90, 50], [150, 150, 160]];
/// How long a drawer's name stays by what they drew, after the pen's up.
const NAME_STAYS: f32 = 1.2;
/// How long I'm shown waiting for an answer, after asking to draw (their card lasts as long).
pub(crate) const ASK_LASTS: f32 = 60.0;

pub(crate) fn pen_color(i: u8) -> Color32 {
    color(ink::COLORS[(i as usize).min(ink::COLORS.len() - 1)].0)
}

pub(crate) fn color([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// The pen as the settings have it.
fn nib_of(s: &pyr_engine::config::Settings) -> Nib {
    Nib { rgb: ink::COLORS.get(s.pen_color as usize).map_or(s.pen_rgb, |c| c.0), size: s.pen_size }
}

/// What the pen makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    Pen,
    Line,
    Arrow,
    Box,
    Ring,
    Text,
    /// On a whiteboard: take hold of things, and rub them out.
    Hand,
    Rubber,
}

impl Tool {
    const ALL: [Tool; 6] = [Tool::Pen, Tool::Line, Tool::Arrow, Tool::Box, Tool::Ring, Tool::Text];
    /// On a whiteboard.
    pub(crate) const BOARD: [Tool; 8] = [Tool::Pen, Tool::Line, Tool::Arrow, Tool::Box, Tool::Ring, Tool::Text, Tool::Hand, Tool::Rubber];

    pub(crate) fn of(i: u8, all: &[Tool]) -> Tool {
        all.get(i as usize).copied().unwrap_or(Tool::Pen)
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Tool::Pen => "Pen (1)",
            Tool::Line => "Line (2)\nShift keeps it straight",
            Tool::Arrow => "Arrow (3)\nShift keeps it straight",
            Tool::Box => "Box (4)\nShift makes it square",
            Tool::Ring => "Circle (5)\nShift makes it round",
            Tool::Text => "Text (6)\nClick on the picture and type",
            Tool::Hand => "Move (7)\nDrag a corner to make it bigger, Delete to take it off",
            Tool::Rubber => "Eraser (8)",
        }
    }

    fn icon(self) -> fn(&Painter, Rect, Color32) {
        match self {
            Tool::Pen => icons::pencil,
            Tool::Line => icons::tool_line,
            Tool::Arrow => icons::tool_arrow,
            Tool::Box => icons::tool_box,
            Tool::Ring => icons::tool_ring,
            Tool::Text => icons::tool_text,
            Tool::Hand => icons::tool_hand,
            Tool::Rubber => icons::tool_rubber,
        }
    }

    pub(crate) fn shape(self) -> Option<ink::Shape> {
        match self {
            Tool::Line => Some(ink::Shape::Line),
            Tool::Arrow => Some(ink::Shape::Arrow),
            Tool::Box => Some(ink::Shape::Box),
            Tool::Ring => Some(ink::Shape::Ring),
            Tool::Pen | Tool::Text | Tool::Hand | Tool::Rubber => None,
        }
    }
}

/// What I'm in the middle of with the pen.
#[derive(Default)]
pub(crate) struct Hand {
    /// A shape being pulled: from where, and what was last sent of it (to where, held even, when).
    pull: Option<((f32, f32), Option<(Pos2, bool, Instant)>)>,
    words: Option<Writing>,
    /// My own colour (hue, saturation, brightness) and the size, while they're being picked: kept in the
    /// settings once they are.
    mix: Option<[f32; 3]>,
    size: Option<u8>,
}

/// Words being typed on a share.
struct Writing {
    on: VideoKey,
    at: (f32, f32),
    text: String,
    /// What was last sent of it, and when.
    sent: Option<(String, Nib, Instant)>,
}

/// Something in hand's sent again this often though nothing's changed: a line nobody hears of is taken for
/// left.
pub(crate) const STILL_HERE: f32 = 2.0;

/// A colour from its hue, saturation and brightness (each 0 to 1), and back.
pub(crate) fn from_hsv([h, s, v]: [f32; 3]) -> [u8; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    [5.0f32, 3.0, 1.0].map(|n| {
        let k = (n + h) % 6.0;
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    })
}

pub(crate) fn to_hsv(c: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(|c| c as f32 / 255.0);
    let (v, low) = (r.max(g).max(b), r.min(g).min(b));
    let d = v - low;
    let h = if d == 0.0 {
        0.0
    } else if v == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if v == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, if v > 0.0 { d / v } else { 0.0 }, v]
}

/// What I can do on this share: nothing (its server passes no drawings on, before 0.16.22, or its
/// sharer takes no asking), ask to draw, or draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum MayDraw {
    #[default]
    No,
    Ask,
    Yes,
}

pub(crate) fn may_draw(s: &ServerView, session: SessionId, me: SessionId) -> MayDraw {
    let Some(t) = s.voice.get(&session).and_then(|p| p.tracks.iter().find(|t| t.id == track::SCREEN)).filter(|t| t.draw && s.has(SCREEN_DRAW_FEATURE)) else {
        return MayDraw::No;
    };
    if t.draw_by.contains(&me) { MayDraw::Yes } else { MayDraw::Ask }
}

/// Whether I'm still waiting for a yes to drawing on `on`'s share: I asked (`asked`: whose, and
/// when), less than their card's minute ago, and nobody's said no since (`no`: whose screen it was
/// about, and when).
fn waiting(on: VideoKey, asked: Option<(VideoKey, Instant)>, no: Option<(SessionId, Instant)>, now: Instant) -> bool {
    asked.is_some_and(|(k, at)| {
        k == on && now.saturating_duration_since(at).as_secs_f32() < ASK_LASTS && !no.is_some_and(|(who, when)| who == on.session && when >= at)
    })
}

/// Where a point on the picture is, `img` being where the picture is shown.
pub(crate) fn spot(img: Rect, at: Pos2) -> (f32, f32) {
    let v = at - img.min;
    ((v.x / img.width().max(1.0)).clamp(0.0, 1.0), (v.y / img.height().max(1.0)).clamp(0.0, 1.0))
}

/// Where a line needs a dot to be round: its ends, and where it turns sharply (a line's corners
/// are cut flat otherwise).
pub(crate) fn round_at(p: &[Pos2]) -> Vec<Pos2> {
    let mut out = Vec::new();
    out.extend(p.first().copied());
    for w in p.windows(3) {
        let (a, b) = ((w[1] - w[0]).normalized(), (w[2] - w[1]).normalized());
        if a.dot(b) < 0.85 {
            out.push(w[1]);
        }
    }
    if p.len() > 1 {
        out.extend(p.last().copied());
    }
    out
}

/// So many corners made round are all there are on a whiteboard at a time: a line that turns at every point (nobody's hand
/// draws one) would take more dots than the graphics card has room for.
pub(crate) const CORNERS: usize = 5000;

/// The dots a line needs to be round ([`round_at`]): its ends, and corners as long as there are any `left`.
pub(crate) fn round_in(p: &[Pos2], left: &mut usize) -> Vec<Pos2> {
    let mut all = round_at(p);
    if all.len() > 2 {
        let last = all.len() - 1;
        all.swap(1, last);
        let corners = (all.len() - 2).min(*left);
        *left -= corners;
        all.truncate(2 + corners);
    }
    all
}

/// A line's points on the picture at one size, kept while it doesn't change (smoothing every line
/// every frame is what would cost, on a busy share).
#[derive(Default)]
pub struct PathCache(std::collections::HashMap<(SessionId, SessionId, u16), (u32, [u32; 2], Vec<Pos2>)>);

impl PathCache {
    fn points(&mut self, on: SessionId, l: &ink::Line, size: Vec2) -> Vec<Pos2> {
        let key = (on, l.from, l.id);
        let is = (l.rev, [size.x.to_bits(), size.y.to_bits()]);
        if let Some((n, s, p)) = self.0.get(&key) {
            if (*n, *s) == is {
                return p.clone();
            }
        }
        let p: Vec<Pos2> = ink::path(l, size.x, size.y).into_iter().map(|(x, y)| pos2(x, y)).collect();
        self.0.insert(key, (is.0, is.1, p.clone()));
        p
    }

    /// Lines not on `on`'s share any more let go.
    fn keep(&mut self, on: SessionId, seen: &[(SessionId, u16)]) {
        self.0.retain(|(o, f, id), _| *o != on || seen.contains(&(*f, *id)));
    }
}

/// A line cut where it turns back on itself (egui draws a spike there otherwise): each piece on to where the
/// next starts.
pub(crate) fn pieces(p: &[Pos2]) -> Vec<&[Pos2]> {
    let (mut out, mut from) = (Vec::new(), 0);
    for i in 1..p.len().saturating_sub(1) {
        if (p[i] - p[i - 1]).normalized().dot((p[i + 1] - p[i]).normalized()) < 0.3 {
            out.push(&p[from..=i]);
            from = i;
        }
    }
    out.push(&p[from..]);
    out
}

/// Lines of one colour drawn one after another (each its points, half its thickness, and its edge): one edge
/// round all of them, then their colour.
fn paint_lines(p: &Painter, lines: &[(Vec<Pos2>, f32, f32)], rgb: [u8; 3]) {
    let dots: Vec<Vec<Pos2>> = lines.iter().map(|(pts, ..)| round_at(pts)).collect();
    for (with_edge, c) in [(1.0, ink::edge_color(rgb)), (0.0, rgb)].map(|(e, c)| (e, color(c))) {
        for ((pts, half, edge), dots) in lines.iter().zip(&dots) {
            let half = half + edge * with_edge;
            for piece in pieces(pts).into_iter().filter(|x| x.len() > 1) {
                p.add(Shape::line(piece.to_vec(), Stroke::new(half * 2.0, c)));
            }
            for q in dots {
                p.circle_filled(*q, half, c);
            }
        }
    }
}

/// The letters words on a share are in (the same as on the sharer's own screen: `ink_text`).
pub(crate) fn letters(px: f32) -> egui::FontId {
    theme::display_font("archivo-black", px)
}

/// How high (in pixels an em) the big letters are that words are painted with. For every size it's asked for, egui keeps a
/// picture of each letter, all on one sheet that only grows: words pulled bigger by their corner went through hundreds of
/// sizes, and a quarter of a gigabyte stayed. So past the first of these there are only these, and words in between are made
/// to fit.
const LETTERS_KEPT: [f32; 6] = [48.0, 68.0, 96.0, 136.0, 192.0, 256.0];

/// The letters that words `px` pixels an em are painted with: as high, or a little higher.
fn letters_kept(px: f32) -> f32 {
    let [first, .., last] = LETTERS_KEPT;
    if px <= first { px.ceil().max(1.0) } else { LETTERS_KEPT.into_iter().find(|k| *k >= px).unwrap_or(last) }
}

/// `text` in the letters of [`letters`], `px` points an em.
pub(crate) fn words(ctx: &egui::Context, text: String, px: f32, c: Color32) -> Arc<egui::Galley> {
    let ppp = ctx.pixels_per_point();
    let kept = letters_kept(px * ppp) / ppp;
    let g = ctx.fonts_mut(|f| f.layout_no_wrap(text, letters(kept), c));
    let k = px / kept;
    if (k - 1.0).abs() < 0.001 {
        return g;
    }
    let mut words = egui::epaint::TextShape::new(Pos2::ZERO, g, c);
    words.transform(egui::emath::TSTransform::from_scaling(k));
    // (Where each letter is, too: whoever types in them is somewhere among them.)
    for row in &mut Arc::make_mut(&mut words.galley).rows {
        for l in &mut Arc::make_mut(&mut row.row).glyphs {
            l.pos = (l.pos.to_vec2() * k).to_pos2();
            for v in [&mut l.advance_width, &mut l.line_height, &mut l.font_ascent, &mut l.font_height, &mut l.font_impl_ascent, &mut l.font_impl_height] {
                *v *= k;
            }
        }
    }
    words.galley
}

/// Words, their top left corner at `at`: their edge, then themselves; `k` of them still to be seen.
fn paint_words(p: &Painter, text: &str, at: Pos2, px: f32, rgb: [u8; 3], k: f32) {
    let g = words(p.ctx(), ink_text::writable(text), px, Color32::PLACEHOLDER);
    let by = ink::letters_edge(px);
    let edge = color(ink::edge_color(rgb)).gamma_multiply(k * k);
    for (x, y) in ink_text::ROUND {
        p.galley_with_override_text_color(at + vec2(x, y) * by, g.clone(), edge);
    }
    p.galley_with_override_text_color(at, g, color(rgb).gamma_multiply(k));
}

/// Somebody's name by what they're drawing at `at`, inside `shows`.
pub(crate) fn name_by(p: &Painter, shows: Rect, at: Pos2, name: String, c: Color32) {
    let g = p.layout_no_wrap(name, theme::bold_font(12.0), Color32::WHITE);
    let r = Rect::from_min_size(at + vec2(12.0, -30.0), g.size() + vec2(14.0, 6.0));
    let r = r.translate(vec2((shows.right() - 6.0 - r.right()).min(0.0), (shows.top() + 6.0 - r.top()).max(0.0)));
    p.rect_filled(r, crate::theme::r(6), Color32::from_black_alpha(170));
    p.rect_stroke(r, crate::theme::r(6), Stroke::new(1.5f32, c), StrokeKind::Inside);
    p.galley(r.min + vec2(7.0, 3.0), g, Color32::WHITE);
}

/// Something on the toolbar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Item {
    Tool(Tool),
    /// The tool in hand, on a tile too small for all of them: a click takes the next.
    Next,
    Color(u8),
    Mix,
    Size,
    /// A picture put on it (a whiteboard's).
    Picture,
    Undo,
    Redo,
    Clear,
    Stop,
}

impl Item {
    fn is_paint(self) -> bool {
        matches!(self, Item::Color(_) | Item::Mix)
    }
}

/// How big the colours and the drops of ink are, on a toolbar of so many rows.
fn paints_k(rows: usize) -> f32 {
    if rows > 1 { 0.92 } else { 1.0 }
}

/// The toolbar's rows on `area`: one where there's room, two on a narrow tile, and on a small one only the
/// tool in hand and the colours.
fn rows(area: Rect) -> Vec<Vec<Vec<(Item, f32)>>> {
    let tools: Vec<_> = Tool::ALL.into_iter().map(|t| (Item::Tool(t), TOOL)).collect();
    let mut colors: Vec<_> = (0..OWN).map(|c| (Item::Color(c), SWATCH)).collect();
    colors.push((Item::Mix, MIX));
    let size = vec![(Item::Size, SIZES)];
    let ends = vec![(Item::Undo, BUTTON), (Item::Clear, BUTTON), (Item::Stop, BUTTON)];
    let one = vec![tools.clone(), colors.clone(), size.clone(), ends.clone()];
    let two = vec![vec![tools, ends], vec![colors.clone(), size]];
    if area.width() >= wide(&one) + 40.0 {
        vec![one]
    } else if area.height() >= 260.0 && area.width() >= two.iter().map(|r| wide(r)).fold(0.0, f32::max) + 16.0 {
        two
    } else {
        vec![vec![vec![(Item::Next, TOOL)], colors, vec![(Item::Stop, BUTTON)]]]
    }
}

pub(crate) fn wide(row: &[Vec<(Item, f32)>]) -> f32 {
    ENDS * 2.0 + GAP * row.len().saturating_sub(1) as f32 + row.iter().flatten().map(|i| i.1).sum::<f32>()
}

/// The toolbar's rect in `area` (the tile, or the whole screen: `full`), over the picture's foot; on a
/// narrow one, above the name and the buttons there (the zoom's too, 0.16.24).
pub(crate) fn bar_rect(area: Rect, full: bool) -> Rect {
    let rows = rows(area);
    let w = rows.iter().map(|r| wide(r)).fold(0.0, f32::max).min(area.width() - 16.0);
    // (Beside it: the name on the left, the buttons on the right.)
    let (beside, up) = if full { (638.0, 66.0) } else { (528.0, 52.0) };
    let lift = if area.width() < w + beside { up } else { 10.0 };
    let h = if rows.len() > 1 { ROW * 2.0 - 10.0 } else { ROW };
    let r = Rect::from_center_size(pos2(area.center().x, area.bottom() - lift - h / 2.0), vec2(w, h));
    r.translate(vec2(0.0, (area.top() + 8.0 - r.top()).max(0.0)))
}

/// Whether a tile's too small to draw on.
pub(crate) fn too_small(area: Rect) -> bool {
    area.width() < 300.0 || area.height() < 170.0
}

/// Where everything on the toolbar at `r` is, and the lines between its groups (none by the colours: their box has edges
/// of its own).
pub(crate) fn laid_out(rows: &[Vec<Vec<(Item, f32)>>], r: Rect) -> (Vec<(Item, Rect)>, Vec<Pos2>) {
    let high = (r.height() - if rows.len() > 1 { 8.0 } else { 0.0 }) / rows.len() as f32;
    let (mut items, mut lines) = (Vec::new(), Vec::new());
    let edged = |g: &[(Item, f32)]| g.iter().any(|(i, _)| i.is_paint());
    for (n, row) in rows.iter().enumerate() {
        let mid = r.center().y + (n as f32 - (rows.len() - 1) as f32 / 2.0) * high;
        // (Two rows: what's between their two groups widens, so both are as wide.)
        let gap = GAP + (r.width() - wide(row)).max(0.0) / (row.len() - 1).max(1) as f32;
        let mut x = r.left() + ENDS;
        for (g, group) in row.iter().enumerate() {
            if g > 0 {
                if !edged(group) && !edged(&row[g - 1]) {
                    lines.push(pos2(x + gap / 2.0, mid));
                }
                x += gap;
            }
            for &(item, w) in group {
                items.push((item, Rect::from_center_size(pos2(x + w / 2.0, mid), vec2(w, high.min(34.0)))));
                x += w;
            }
        }
    }
    (items, lines)
}

/// What was picked on the toolbar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Pick {
    Tool(Tool),
    Color(u8),
    /// My own colour, and whether it's settled on (not while it's still being pulled about).
    Mix([f32; 3], bool),
    Size(u8, bool),
    Picture,
    Undo,
    Redo,
    Clear,
    /// The pen put down.
    Stop,
}

/// How a toolbar's things are now.
pub(crate) struct Bar<'a> {
    pub tool: Tool,
    /// The colours on it, and what each is called; which one's picked (past them: my own).
    pub colors: &'a [([u8; 3], &'a str)],
    pub picked: u8,
    pub nib: Nib,
    /// My own colour.
    pub own: [f32; 3],
    /// How high the picture is.
    pub high: f32,
    /// The paper it's drawn on; none on somebody's screen.
    pub paper: Option<Color32>,
}

/// The toolbar at `r`, its things in `rows`: what the pen makes, its colour and size, taking back, and an end to
/// it. What was picked.
pub(crate) fn toolbar(ui: &mut egui::Ui, r: Rect, rows: &[Vec<Vec<(Item, f32)>>], bar: Bar, id: egui::Id) -> Option<Pick> {
    let Bar { tool, colors, picked: picked_color, nib, own, high, paper } = bar;
    let past = colors.len() as u8;
    let p = ui.painter().clone();
    let round = crate::theme::r(22);
    p.rect_filled(r, round, Color32::from_black_alpha(215));
    p.rect_stroke(r, round, Stroke::new(1.0f32, theme::LINE()), StrokeKind::Inside);
    // (The box takes the pointer: no drawing under the toolbar.)
    ui.interact(r, id.with("bar"), Sense::click_and_drag());
    let (items, lines) = laid_out(rows, r);
    for at in lines {
        p.line_segment([at - vec2(0.0, 11.0), at + vec2(0.0, 11.0)], Stroke::new(1.0f32, Color32::from_white_alpha(40)));
    }
    let mut picked = None;
    let k = paints_k(rows.len());
    if let Some(all) = items.iter().filter(|x| x.0.is_paint()).map(|x| x.1).reduce(|a, b| a.union(b)) {
        board_art::color_box(&p, all, k);
    }
    for (n, (item, b)) in items.into_iter().enumerate() {
        let sense = if item == Item::Size { Sense::click_and_drag() } else { Sense::click() };
        let resp = ui.interact(b, id.with(("item", n)), sense).on_hover_cursor(CursorIcon::PointingHand);
        let c = b.center();
        // (A tool or a button: its icon, on a lighter ground when it's the one in hand.)
        let icon = |draw: fn(&Painter, Rect, Color32), on: bool, size: f32| {
            let ground = Rect::from_center_size(c, Vec2::splat(b.width().min(b.height()) - 2.0));
            if on || resp.hovered() {
                p.rect_filled(ground, crate::theme::r(8), Color32::from_white_alpha(if on { 48 } else { 24 }));
            }
            draw(&p, Rect::from_center_size(c, Vec2::splat(size)), if on || resp.hovered() { Color32::WHITE } else { theme::TEXT().gamma_multiply(0.85) });
        };
        let is = |on: bool| if on { Is::Picked } else if resp.hovered() { Is::Under } else { Is::There };
        let clicked = resp.clicked();
        match item {
            Item::Tool(t) => {
                icon(t.icon(), t == tool, 17.0);
                picked = clicked.then_some(Pick::Tool(t)).or(picked);
                resp.on_hover_text(t.name());
            }
            Item::Next => {
                icon(tool.icon(), true, 17.0);
                let next = Tool::ALL[(tool as usize + 1) % Tool::ALL.len()];
                picked = clicked.then_some(Pick::Tool(next)).or(picked);
                resp.on_hover_text(format!("{}\nClick for the next", tool.name()));
            }
            Item::Color(i) => {
                board_art::square(&p, c, color(colors[i as usize].0), k, is(i == picked_color));
                picked = clicked.then_some(Pick::Color(i)).or(picked);
                resp.on_hover_text(colors[i as usize].1);
            }
            Item::Mix => {
                // (Every colour there is, round my own.)
                let on = picked_color >= past;
                board_art::every(&p, c, color(from_hsv(own)), k, is(on));
                if clicked && !on {
                    picked = Some(Pick::Color(past));
                }
                let resp = resp.on_hover_text("Any color");
                let popup = egui::Popup::from_toggle_button_response(&resp)
                    .id(id.with("mix"))
                    .align(egui::RectAlign::TOP)
                    .gap(12.0)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                if let Some(Some((hsv, settled))) = popup.show(|ui| mixer(ui, own)).map(|r| r.inner) {
                    picked = Some(Pick::Mix(hsv, settled));
                }
            }
            Item::Size => picked = drops(ui, &p, b, &resp, nib, high, paper, k, id.with("drops")).or(picked),
            Item::Undo => {
                icon(icons::undo, false, 16.0);
                picked = clicked.then_some(Pick::Undo).or(picked);
                resp.on_hover_text("Undo (Ctrl+Z)");
            }
            Item::Redo => {
                icon(icons::redo, false, 16.0);
                picked = clicked.then_some(Pick::Redo).or(picked);
                resp.on_hover_text("Redo (Ctrl+Y)");
            }
            Item::Picture => {
                icon(icons::image, false, 17.0);
                picked = clicked.then_some(Pick::Picture).or(picked);
                resp.on_hover_text("Add a picture (9)\nOr paste one, or drop it on the board");
            }
            Item::Clear => {
                icon(icons::trash, false, 15.0);
                picked = clicked.then_some(Pick::Clear).or(picked);
                resp.on_hover_text("Clear what I drew");
            }
            Item::Stop => {
                icon(icons::close, false, 13.0);
                picked = clicked.then_some(Pick::Stop).or(picked);
                resp.on_hover_text("Stop drawing (Esc)");
            }
        }
    }
    picked
}

/// How thick the pen draws: drops of its ink, each one's line twice as thick as the last's.
/// A click on one takes it; pulled along them, it's anything between. Over the one pointed at, the line it draws.
#[allow(clippy::too_many_arguments)]
fn drops(ui: &egui::Ui, p: &Painter, b: Rect, resp: &egui::Response, nib: Nib, high: f32, paper: Option<Color32>, k: f32, id: egui::Id) -> Option<Pick> {
    let ctx = ui.ctx();
    // (One colour goes over into the next.)
    let fades = |i: u8, v: u8| ctx.animate_value_with_time(id.with(("ink", i)), v as f32, 0.15).round() as u8;
    let ink_now = color(nib.rgb);
    let ink_now = Color32::from_rgb(fades(0, ink_now.r()), fades(1, ink_now.g()), fades(2, ink_now.b()));
    let at = board_art::drops(b, k);
    let held = resp.is_pointer_button_down_on();
    let (mut size, mut picked, mut tip) = (nib.size, None, None);
    let pointer = resp.interact_pointer_pos().filter(|_| held || resp.drag_stopped() || resp.clicked());
    if let Some(x) = pointer.map(|q| q.x) {
        // (Pulled, or only pressed: once it's let go of, where it was pressed isn't known any more.)
        let mut pulled = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        if held {
            let (now, from) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.press_origin()));
            pulled = !now && (pulled || from.is_some_and(|f| (f.x - x).abs() > 4.0));
            ctx.data_mut(|d| d.insert_temp(id, pulled));
        }
        size = if pulled { board_art::size_at(&at, b, x) } else { board_art::STOPS[board_art::drop_at(&at, x)] };
        picked = Some(Pick::Size(size, !held));
        tip = Some((if pulled { x.clamp(at[0].0, at[4].0) } else { at[board_art::nearest(size)].0 }, size, true));
    }
    let mine = board_art::nearest(size);
    let under = resp.hover_pos().filter(|_| pointer.is_none()).map(|q| board_art::drop_at(&at, q.x));
    for (n, (x, wide)) in at.into_iter().enumerate() {
        // (Mine's as big as it's set to, between two of them too.)
        let (is, wide) = if n == mine { (Is::Picked, board_art::wide_for(size) * k) } else { (if under == Some(n) { Is::Under } else { Is::There }, wide) };
        board_art::drop_of(p, pos2(x, b.center().y), wide, ink_now, k, is);
    }
    // The line it draws, over the drop: pointed at, held, or changed by its keys.
    let now = ui.input(|i| i.time);
    let (was, since) = ctx.data(|d| d.get_temp::<(u8, f64)>(id.with("was"))).unwrap_or((nib.size, f64::MIN));
    let since = if was == nib.size { since } else { now };
    ctx.data_mut(|d| d.insert_temp(id.with("was"), (nib.size, since)));
    let changed = now - since < 0.9;
    if changed {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    tip = tip.or_else(|| under.map(|n| (at[n].0, if n == mine { size } else { board_art::STOPS[n] }, true))).or_else(|| changed.then(|| (at[mine].0, size, false)));
    let shown = ctx.animate_bool_with_time(id.with("shown"), tip.is_some(), 0.1);
    match tip {
        Some(t) => ctx.data_mut(|d| d.insert_temp(id.with("tip"), t)),
        None => tip = ctx.data(|d| d.get_temp(id.with("tip"))),
    }
    if let Some((x, size, pointed_at)) = tip.filter(|_| shown > 0.0) {
        let mut p = p.clone();
        p.multiply_opacity(shown);
        let half = (ink::thick(size) * high / 2.0).max(0.6);
        let edge = paper.is_none().then(|| color(ink::edge_color(nib.rgb)));
        // (Its keys are told to whoever's there with the mouse, and not again to who's just pressed them.)
        let keys = pointed_at.then_some("or press [ and ]");
        board_art::line_card(&p, pos2(x, b.center().y - 20.0 * k + (1.0 - shown) * 4.0), ui.clip_rect(), ink_now, half, paper, edge, board_art::NAMES[board_art::nearest(size)], keys);
    }
    picked
}

/// Picking any colour: how much of it and how bright on the square, which on the bar under it, and some to
/// start from. What it is now if it's changed, and whether it's been let go of.
fn mixer(ui: &mut egui::Ui, [h, s, v]: [f32; 3]) -> Option<([f32; 3], bool)> {
    let mut out = None;
    let w = 216.0;
    ui.set_width(w);
    ui.spacing_mut().item_spacing = vec2(0.0, 10.0);
    // Where it's held in `r`, across and down (0 to 1), and whether it's been let go.
    let held = |resp: &egui::Response, r: Rect| {
        let on = resp.is_pointer_button_down_on();
        let at = resp.interact_pointer_pos().filter(|_| on || resp.clicked() || resp.drag_stopped())?;
        Some((((at.x - r.left()) / r.width()).clamp(0.0, 1.0), ((at.y - r.top()) / r.height()).clamp(0.0, 1.0), !on))
    };
    let knob = |p: &Painter, at: Pos2, c: Color32| {
        p.circle_filled(at, 8.0, Color32::from_black_alpha(130));
        p.circle_filled(at, 7.0, Color32::WHITE);
        p.circle_filled(at, 5.0, c);
    };
    let (sq, resp) = ui.allocate_exact_size(vec2(w, 132.0), Sense::click_and_drag());
    let (hue, hue_resp) = ui.allocate_exact_size(vec2(w, 14.0), Sense::click_and_drag());
    let p = ui.painter().clone();
    // (Its colours blend evenly both ways: fine enough squares of them, and the corners don't show.)
    let mut m = egui::Mesh::default();
    const N: u32 = 16;
    for y in 0..=N {
        for x in 0..=N {
            let (a, b) = (x as f32 / N as f32, y as f32 / N as f32);
            m.colored_vertex(sq.min + vec2(a, b) * sq.size(), color(from_hsv([h, a, 1.0 - b])));
            if x > 0 && y > 0 {
                let i = y * (N + 1) + x;
                m.add_triangle(i, i - 1, i - N - 1);
                m.add_triangle(i - 1, i - N - 2, i - N - 1);
            }
        }
    }
    p.add(Shape::mesh(m));
    p.rect_stroke(sq, 0.0, Stroke::new(1.0f32, Color32::from_white_alpha(40)), StrokeKind::Outside);
    let mut m = egui::Mesh::default();
    for i in 0..=36u32 {
        let x = hue.left() + hue.width() * i as f32 / 36.0;
        let c = color(from_hsv([i as f32 / 36.0, 1.0, 1.0]));
        m.colored_vertex(pos2(x, hue.top() + 2.0), c);
        m.colored_vertex(pos2(x, hue.bottom() - 2.0), c);
        if i > 0 {
            m.add_triangle(i * 2 - 2, i * 2 - 1, i * 2);
            m.add_triangle(i * 2 - 1, i * 2 + 1, i * 2);
        }
    }
    p.add(Shape::mesh(m));
    if let Some((x, y, settled)) = held(&resp, sq) {
        out = Some(([h, x, 1.0 - y], settled));
    }
    if let Some((x, _, settled)) = held(&hue_resp, hue) {
        // (A grey has no hue to see: moved along here, it gets some.)
        let (s, v) = if s < 0.05 || v < 0.05 { (0.8, 1.0) } else { (s, v) };
        out = Some(([x.min(0.999), s, v], settled));
    }
    let (h, s, v) = out.map_or((h, s, v), |(c, _)| (c[0], c[1], c[2]));
    knob(&p, sq.min + vec2(s, 1.0 - v) * sq.size(), color(from_hsv([h, s, v])));
    knob(&p, pos2(hue.left() + hue.width() * h, hue.center().y), color(from_hsv([h, 1.0, 1.0])));
    let (row, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
    let step = w / QUICK.len() as f32;
    for (i, c) in QUICK.into_iter().enumerate() {
        let b = Rect::from_center_size(pos2(row.left() + step * (i as f32 + 0.5), row.center().y), Vec2::splat(20.0));
        let resp = ui.interact(b, ui.id().with(("quick", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        board_art::square(&p, b.center(), color(c), 1.0, if resp.hovered() { Is::Under } else { Is::There });
        if resp.clicked() {
            out = Some((to_hsv(c), true));
        }
    }
    out
}

/// Where the picture's just been pressed. (A tap on a touchpad can be down and up again between two frames: that's pressed too, for a dot or for
/// words, though nothing's held any more.)
pub(crate) fn pressed_on(ctx: &egui::Context, picture: &egui::Response) -> Option<Pos2> {
    let (pressed, from) = ctx.input(|x| (x.pointer.primary_pressed(), x.pointer.press_origin()));
    if picture.is_pointer_button_down_on() { from.filter(|_| pressed) } else { picture.interact_pointer_pos().filter(|_| pressed && picture.clicked()) }
}

/// Words being typed at `at`, `px` pixels an em: a box with nothing to see of it but where I am in it (the words are
/// painted as everyone sees them). `fit`: as much of them as may be there. `begun`: it had the keys before. True once they
/// go to something else.
#[allow(clippy::too_many_arguments)]
pub(crate) fn type_at(ui: &mut egui::Ui, ctx: &egui::Context, text: &mut String, fit: fn(&str) -> String, at: Pos2, px: f32, rgb: [u8; 3], clip: Rect, id: egui::Id, begun: bool) -> bool {
    let (wide, high) = ink_text::size(text, px);
    let room = Rect::from_min_size(at, vec2(wide + px, high));
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room));
    inside.set_clip_rect(clip.intersect(ui.clip_rect()));
    inside.visuals_mut().text_cursor.stroke = Stroke::new((px * 0.06).clamp(2.0, 4.0), color(rgb));
    let mut unseen = |ui: &egui::Ui, t: &dyn egui::TextBuffer, _: f32| words(ui.ctx(), t.as_str().to_string(), px, Color32::TRANSPARENT);
    let resp = inside.add(
        egui::TextEdit::multiline(text)
            .id(id)
            .frame(false)
            .margin(egui::Margin::ZERO)
            .desired_width(wide + px)
            .desired_rows(1)
            .return_key(egui::KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
            .layouter(&mut unseen),
    );
    if resp.changed() {
        *text = fit(&ink_text::writable(text));
    }
    if text.is_empty() {
        let c = color(rgb).gamma_multiply(0.35);
        ui.painter().galley(at + vec2(px * 0.12, 0.0), words(ctx, "Type".into(), px, c), c);
    }
    let elsewhere = begun && ctx.memory(|m| m.focused()).is_some_and(|f| f != id);
    if !elsewhere {
        resp.request_focus();
    }
    elsewhere
}

/// How a button on the picture looks: the pen in hand, not mine to draw with yet, waiting for an
/// answer, or drawing switched off.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Plain,
    On,
    Ask,
    Waiting,
    Off,
}

/// A round button on the picture (the pen's, the sharer's menu's), as the full screen one is.
fn button(ui: &mut egui::Ui, b: Rect, id: egui::Id, look: Look, line: Color32, tip: &str) -> egui::Response {
    let resp = ui.interact(b, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter();
    p.rect_filled(b, crate::theme::r(6), Color32::from_black_alpha(if resp.hovered() { 210 } else { 150 }));
    let (c, line) = match look {
        Look::On => (theme::EMBER2(), line),
        Look::Plain => (theme::TEXT(), line),
        Look::Ask => (theme::TEXT(), theme::TEXT().gamma_multiply(0.5)),
        Look::Waiting => (theme::MUTED(), Color32::TRANSPARENT),
        Look::Off => (theme::TEXT().gamma_multiply(0.5), theme::TEXT().gamma_multiply(0.3)),
    };
    icons::pen(p, b.shrink(b.width() * 0.2), c, line);
    if look == Look::Waiting {
        // (Three dots where it'll write, one brighter at a time.)
        let t = ui.input(|i| i.time) as f32;
        for i in 0..3 {
            let on = ((t * 1.6) as i32 % 3) == i;
            let at = pos2(b.left() + b.width() * (0.32 + 0.16 * i as f32), b.bottom() - b.height() * 0.24);
            p.circle_filled(at, b.width() * 0.045, theme::TEXT().gamma_multiply(if on { 1.0 } else { 0.35 }));
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
    }
    if look == Look::Off {
        p.line_segment([b.left_top() + Vec2::splat(b.width() * 0.24), b.right_bottom() - Vec2::splat(b.width() * 0.24)], Stroke::new(2.0f32, theme::LIVE()));
    }
    resp.on_hover_text(tip)
}

/// The pen, in one of Pyr's windows: its own, or one a share's out in by itself (0.17.3, popped.rs).
#[derive(Default)]
pub struct Pens {
    /// It's in hand on this screen share (0.16.22), and drawing on it now.
    pub pen: Option<VideoKey>,
    pub down: Option<VideoKey>,
    /// Whose share I asked to draw on, and when, until they answer.
    pub asked: Option<(VideoKey, Instant)>,
    pub paths: PathCache,
    pub(crate) hand: Hand,
}

/// What a share shown here needs for its drawings.
pub(crate) struct ShareInk {
    pub key: VideoKey,
    /// Where its picture is, all of it: past `area`'s edges, gone in (see `zoom`).
    pub img: Rect,
    /// The tile, or the whole screen: the toolbar and buttons go in it.
    pub area: Rect,
    /// What I can do on it (see [`may_draw`]).
    pub may: MayDraw,
    /// Its server passes drawings on.
    pub feature: bool,
    pub mine: bool,
    /// The pointer's on the tile (its buttons show).
    pub pointer: bool,
    /// The whole screen.
    pub full: bool,
    /// Where its button goes, when it isn't by the corner of `area` (0.17.3).
    pub button: Option<Rect>,
}

impl PyrApp {
    /// [`share_ink`] in Pyr's own window.
    pub(crate) fn share_ink(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, st: &AppState, i: ShareInk, acts: &mut Vec<Act>) -> bool {
        share_ink(&mut self.ui.pens, &self.engine, ui, ctx, st, i, acts)
    }
}

/// The drawings on a share, over its picture, and drawing on it: the pen button and, with the
/// pen, the toolbar and the drawing itself (or, on my own, the switch for whether people may).
/// True while the pen has the picture: a click there draws.
#[allow(clippy::too_many_arguments)]
pub(crate) fn share_ink(pens: &mut Pens, engine: &Engine, ui: &mut egui::Ui, ctx: &egui::Context, st: &AppState, i: ShareInk, acts: &mut Vec<Act>) -> bool {
    let id = ui.id().with(("ink", i.key.session, i.full));
    paint_drawings(&mut pens.paths, engine, ui, ctx, st, i.key.session, i.img, i.area);
    let size = if i.full { 42.0 } else { 34.0 };
    let button_at = i.button.unwrap_or_else(|| {
        let from = if i.full { vec2(-108.0, -58.0) } else { vec2(-84.0, -44.0) };
        Rect::from_min_size(i.area.right_bottom() + from, Vec2::splat(size))
    });
    if i.mine {
        let id = id.with("who");
        // (An id of its own: sharing the button's, egui takes the click that opens it for one
        // on a menu open already, and closes it.)
        let menu = id.with("menu");
        // (Open, it stays with the pointer on its menu.)
        if i.feature && (i.pointer || egui::Popup::is_id_open(ctx, menu)) {
            let let_in = st.call.as_ref().and_then(|c| st.server(&c.server_key)).map_or(0, |s| s.voice.get(&i.key.session).map_or(0, |p| p.tracks.iter().map(|t| t.draw_by.len()).sum::<usize>()));
            let (look, tip) = match (st.settings.share_draw, let_in) {
                (false, _) => (Look::Off, "Nobody can ask to draw on your screen. Click to change that.".to_string()),
                (true, 0) => (Look::Plain, "People watching can ask to draw on your screen. Click to see who can.".to_string()),
                (true, 1) => (Look::On, "One person can draw on your screen. Click to see who.".to_string()),
                (true, n) => (Look::On, format!("{n} people can draw on your screen. Click to see who.")),
            };
            let resp = button(ui, button_at, id, look, pen_color(0), &tip);
            egui::Popup::menu(&resp).id(menu).show(|ui| {
                if let Some(call) = st.call.as_ref() {
                    crate::app::share_menu_items(ui, st, call, acts);
                }
            });
        }
        return false;
    }
    let may = if i.feature { i.may } else { MayDraw::No };
    let server = st.call.as_ref().and_then(|c| st.server(&c.server_key));
    let asked = waiting(i.key, pens.asked, server.and_then(|s| s.draw_no), Instant::now());
    if may == MayDraw::Yes && asked {
        // (I asked, and they let me: the pen's in my hand.)
        pens.asked = None;
        pens.pen = Some(i.key);
    }
    let can = may == MayDraw::Yes;
    let mut pen = pens.pen == Some(i.key);
    if pen && !can {
        // (Its sharer took it back, or it ended.)
        pens.pen = None;
        pen = false;
    }
    if may == MayDraw::Ask && (i.pointer || asked) {
        let who = server.and_then(|s| s.voice.get(&i.key.session).map(|p| s.member_name(&p.user_id))).unwrap_or_default();
        let (look, tip) = if asked { (Look::Waiting, format!("Waiting for {who} to say yes")) } else { (Look::Ask, format!("Ask {who} to let you draw on their screen")) };
        if button(ui, button_at, id.with("ask"), look, color(nib_of(&st.settings).rgb), &tip).clicked() && !asked {
            pens.asked = Some((i.key, Instant::now()));
            acts.push(Act::AskDraw(i.key.session));
        }
    }
    // (On a small tile the pen waits: no room for its tools, and a click there makes the tile big.)
    let small = !i.full && too_small(i.area);
    if small && pens.down != Some(i.key) && pens.hand.words.is_none() {
        return false;
    }
    let look = if pen { Look::On } else { Look::Plain };
    if can && (i.pointer || pen) && button(ui, button_at, id.with("pen"), look, color(nib_of(&st.settings).rgb), if pen { "Stop drawing (Esc)" } else { "Draw on their screen" }).clicked() {
        pen = !pen;
        pens.pen = pen.then_some(i.key);
    }
    if pen && ctx.input_mut(|x| x.consume_key(Modifiers::NONE, Key::Escape)) {
        // (What's in hand goes first, then the pen.)
        if pens.hand.words.take().is_some() || pens.hand.pull.take().is_some() {
            pens.down = None;
            acts.push(Act::DrawDrop);
        } else {
            pens.pen = None;
            pen = false;
        }
    }
    if pens.hand.words.as_ref().is_some_and(|w| w.on == i.key) && !pen || pens.hand.words.as_ref().is_some_and(|w| pen && w.on != i.key) {
        put_down_words(&mut pens.hand, acts);
    }
    if !pen {
        if pens.down == Some(i.key) {
            pens.down = None;
            acts.push(if pens.hand.pull.take().is_some() { Act::DrawDrop } else { Act::DrawEnd });
        }
        return false;
    }
    let set = &st.settings;
    let mut nib = nib_of(set);
    let own = pens.hand.mix.unwrap_or_else(|| to_hsv(set.pen_rgb));
    if pens.hand.mix.is_some() && set.pen_color >= OWN {
        nib.rgb = from_hsv(own);
    }
    nib.size = pens.hand.size.unwrap_or(nib.size);
    let tool = Tool::of(set.pen_tool, &Tool::ALL);
    let on = i.key.session;
    // The picture takes the pointer: pressed on it, it draws. (With the colours open, a press only closes
    // those.)
    let resp = ui.interact(i.img.intersect(i.area), id.with("paper"), Sense::click_and_drag());
    let pressed = ctx.input(|x| x.pointer.primary_pressed());
    if let Some(at) = pressed_on(ctx, &resp).filter(|_| !egui::Popup::is_id_open(ctx, id.with("mix"))) {
        let spot_at = spot(i.img, at);
        put_down_words(&mut pens.hand, acts);
        if tool == Tool::Text {
            // (Typed from where I clicked: the click's the middle of the line's height.)
            let up = ink::letters(ink::thick(nib.size)) * 0.55;
            pens.hand.words = Some(Writing { on: i.key, at: (spot_at.0, (spot_at.1 - up).max(0.0)), text: String::new(), sent: None });
        } else {
            pens.down = Some(i.key);
            if tool == Tool::Pen {
                acts.push(Act::DrawStart { on, nib, at: spot_at });
            } else {
                pens.hand.pull = Some((spot_at, None));
            }
        }
    }
    if pens.down == Some(i.key) {
        // (Every place the pointer went since the last frame, not only where it is now: a
        // quick line stays round.)
        let (moves, down, now_at, even) = ctx.input(|x| {
            let m: Vec<Pos2> = x.events.iter().filter_map(|e| if let egui::Event::PointerMoved(p) = e { Some(*p) } else { None }).collect();
            (m, x.pointer.primary_down(), x.pointer.latest_pos(), x.modifiers.shift)
        });
        if let (Some((from, sent)), Some(shape)) = (&mut pens.hand.pull, tool.shape()) {
            let to = now_at.or(sent.map(|s| s.0)).unwrap_or(i.img.min);
            let points = shape.points(*from, spot(i.img, to), i.img.aspect_ratio(), ink::thick(nib.size), even);
            let started = i.img.min + vec2(from.0, from.1) * i.img.size();
            // (Hardly pulled at all: a click, and no shape.)
            let far = started.distance(to) > 5.0;
            let same = sent.is_some_and(|(p, e, at)| (p, e) == (to, even) && at.elapsed().as_secs_f32() < STILL_HERE);
            if !down {
                acts.push(if far { Act::DrawWhole { on, nib, points, text: None, done: true } } else { Act::DrawDrop });
                (pens.down, pens.hand.pull) = (None, None);
            } else if far && !same {
                *sent = Some((to, even, Instant::now()));
                acts.push(Act::DrawWhole { on, nib, points, text: None, done: false });
            }
        } else {
            if !moves.is_empty() && !pressed {
                acts.push(Act::DrawTo(moves.into_iter().map(|p| spot(i.img, p)).collect()));
            }
            if !down {
                pens.down = None;
                acts.push(Act::DrawEnd);
            }
        }
        ctx.request_repaint();
    }
    if resp.hovered() {
        ctx.set_cursor_icon(if tool == Tool::Text { CursorIcon::Text } else { CursorIcon::Crosshair });
        // (How thick it draws, round the pointer.)
        if let Some(at) = ctx.input(|x| x.pointer.latest_pos()).filter(|_| tool != Tool::Text) {
            let half = ink::thick(nib.size) * i.img.height() / 2.0;
            if half > 3.0 && pens.down.is_none() {
                ui.painter().circle_stroke(at, half + 1.0, Stroke::new(1.0f32, Color32::from_black_alpha(140)));
                ui.painter().circle_stroke(at, half, Stroke::new(1.0f32, Color32::from_white_alpha(210)));
            }
        }
    }
    write_on(&mut pens.hand, ui, ctx, &i, nib, id, acts);
    // (Out of the way while a line's being drawn: nothing's hidden under it.)
    if pens.down == Some(i.key) {
        return true;
    }
    let mut pick = toolbar(ui, bar_rect(i.area, i.full), &rows(i.area), Bar { tool, colors: &ink::COLORS, picked: set.pen_color, nib, own, high: i.img.height(), paper: None }, id);
    // (By the keyboard too, unless something's being typed.)
    if pick.is_none() && !ctx.wants_keyboard_input() {
        const NUMBERS: [Key; 6] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6];
        pick = ctx.input_mut(|x| {
            if x.consume_key(Modifiers::COMMAND, Key::Z) {
                return Some(Pick::Undo);
            }
            for (by, key) in [(-20i32, Key::OpenBracket), (20, Key::CloseBracket)] {
                if x.consume_key(Modifiers::NONE, key) {
                    return Some(Pick::Size((nib.size as i32 + by).clamp(0, 255) as u8, true));
                }
            }
            NUMBERS.iter().zip(Tool::ALL).find(|(k, _)| x.consume_key(Modifiers::NONE, **k)).map(|(_, t)| Pick::Tool(t))
        });
    }
    let mut new = None;
    match pick {
        Some(Pick::Tool(t)) => {
            put_down_words(&mut pens.hand, acts);
            new = Some(pyr_engine::config::Settings { pen_tool: t as u8, ..set.clone() });
        }
        Some(Pick::Color(c)) => new = Some(pyr_engine::config::Settings { pen_color: c, ..set.clone() }),
        Some(Pick::Mix(hsv, settled)) => {
            // (Kept as it was picked: a grey's hue isn't in the colour itself.)
            pens.hand.mix = Some(hsv);
            if settled {
                new = Some(pyr_engine::config::Settings { pen_color: OWN, pen_rgb: from_hsv(hsv), ..set.clone() });
            }
        }
        Some(Pick::Size(n, settled)) => {
            pens.hand.size = (!settled).then_some(n);
            if settled {
                new = Some(pyr_engine::config::Settings { pen_size: n, ..set.clone() });
            }
        }
        Some(Pick::Undo) => {
            // (Words being typed are the last thing I did.)
            acts.push(if pens.hand.words.take().is_some() { Act::DrawDrop } else { Act::DrawUndo { on, all: false } });
        }
        Some(Pick::Clear) => {
            pens.hand.words = None;
            acts.push(Act::DrawUndo { on, all: true });
        }
        Some(Pick::Stop) => pens.pen = None,
        Some(Pick::Picture | Pick::Redo) | None => {}
    }
    if let Some(s) = new {
        acts.push(Act::Settings(s));
    }
    true
}

/// The words being typed on this share: a box with nothing to see of it but where I am in it, over the
/// words themselves as everyone sees them.
fn write_on(hand: &mut Hand, ui: &mut egui::Ui, ctx: &egui::Context, i: &ShareInk, nib: Nib, id: egui::Id, acts: &mut Vec<Act>) {
    let Some(w) = hand.words.as_mut().filter(|w| w.on == i.key) else { return };
    let enter = ctx.input_mut(|x| !x.modifiers.shift && x.consume_key(Modifiers::NONE, Key::Enter));
    let px = ink::letters(ink::thick(nib.size)) * i.img.height();
    let at = i.img.min + vec2(w.at.0, w.at.1) * i.img.size();
    let clip = i.img.intersect(i.area);
    // (Typed somewhere else, the chat say: done here. Clicked on the toolbar: still typing.)
    let elsewhere = type_at(ui, ctx, &mut w.text, pyr_proto::draw::words, at, px, nib.rgb, clip, id.with("words"), w.sent.is_some());
    let same = w.sent.as_ref().is_some_and(|(t, n, at)| (t, *n) == (&w.text, nib) && at.elapsed().as_secs_f32() < STILL_HERE);
    if !same {
        let had = w.sent.as_ref().is_some_and(|s| !s.0.is_empty());
        w.sent = Some((w.text.clone(), nib, Instant::now()));
        if !w.text.is_empty() {
            acts.push(Act::DrawWhole { on: i.key.session, nib, points: vec![w.at], text: Some(w.text.clone()), done: false });
        } else if had {
            acts.push(Act::DrawDrop);
        }
        ctx.request_repaint();
    }
    ctx.request_repaint_after(std::time::Duration::from_secs_f32(STILL_HERE));
    if enter || elsewhere {
        put_down_words(hand, acts);
    }
}

/// The words being typed are as they should be.
fn put_down_words(hand: &mut Hand, acts: &mut Vec<Act>) {
    let Some(w) = hand.words.take() else { return };
    match w.sent {
        Some((_, nib, _)) if !w.text.trim().is_empty() => acts.push(Act::DrawWhole { on: w.on.session, nib, points: vec![w.at], text: Some(w.text), done: true }),
        _ => acts.push(Act::DrawDrop),
    }
}

/// The lines drawn on `on`'s share, over its picture at `img` (what of it is in `area`), and who's
/// drawing.
#[allow(clippy::too_many_arguments)]
fn paint_drawings(cache: &mut PathCache, engine: &Engine, ui: &egui::Ui, ctx: &egui::Context, st: &AppState, on: SessionId, img: Rect, area: Rect) {
    let shows = img.intersect(area);
    let p = ui.painter().with_clip_rect(shows.intersect(ui.clip_rect()));
    let now = Instant::now();
    let mut thinning = false;
    // (Each drawer's last line, for their name by it while they draw.)
    let mut drawing: Vec<(SessionId, Pos2, Color32)> = Vec::new();
    let mut seen = Vec::new();
    // (Lines of one colour, until one of another or words come.)
    let mut alike: (Vec<(Vec<Pos2>, f32, f32)>, [u8; 3]) = Default::default();
    let any = engine.each_line(on, |l, k| {
        seen.push((l.from, l.id));
        if l.text.is_some() || l.color != alike.1 {
            paint_lines(&p, &std::mem::take(&mut alike.0), alike.1);
            alike.1 = l.color;
        }
        if let (Some(t), Some(&(x, y))) = (&l.text, l.points.first()) {
            paint_words(&p, t, img.min + vec2(x, y) * img.size(), ink::letters(l.thick) * img.height(), l.color, k);
        } else {
            let (half, edge) = ink::thickness(l, k, img.height());
            let pts = cache.points(on, l, img.size()).into_iter().map(|q| img.min + q.to_vec2()).collect();
            alike.0.push((pts, half, edge));
        }
        thinning |= k < 1.0;
        if !l.done || now.saturating_duration_since(l.at).as_secs_f32() < NAME_STAYS {
            drawing.retain(|(f, ..)| *f != l.from);
            if let Some(&(x, y)) = l.points.last() {
                drawing.push((l.from, img.min + vec2(x * img.width(), y * img.height()), color(l.color)));
            }
        }
    });
    paint_lines(&p, &alike.0, alike.1);
    cache.keep(on, &seen);
    let my = st.call.as_ref().map(|c| c.session);
    let server = st.call.as_ref().and_then(|c| st.server(&c.server_key));
    for (from, at, c) in drawing.into_iter().filter(|(f, ..)| Some(*f) != my) {
        // (Drawing where I'm not looking, gone in: their name isn't by it.)
        if !shows.expand(24.0).contains(at) {
            continue;
        }
        let Some(name) = server.and_then(|s| s.voice.get(&from).map(|v| s.member_name(&v.user_id))) else { continue };
        name_by(&p, shows, at, name, c);
    }
    if thinning {
        ctx.request_repaint();
    } else if any {
        // (So they start to go on time, even on a still picture.)
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// (The whiteboards' toolbar too.)
#[cfg(test)]
pub(crate) fn the_paints_fit(rows: &[Vec<Vec<(Item, f32)>>], bar: Rect) {
    let (items, k) = (laid_out(rows, bar).0, paints_k(rows.len()));
    let paint = items.iter().filter(|x| x.0.is_paint()).map(|x| x.1).reduce(|a, b| a.union(b)).unwrap();
    let drops = items.iter().find(|x| x.0 == Item::Size).map(|x| x.1);
    let held: Vec<Rect> = [Some(paint), drops].into_iter().flatten().map(|r| board_art::round_it(r, k)).collect();
    for (n, r) in held.iter().enumerate() {
        assert!(bar.shrink(1.0).contains_rect(*r), "{r:?} past the ends of {bar:?}");
        assert!(held[..n].iter().all(|o| o.right() + 5.0 <= r.left()), "{held:?} run together");
        // (The other things, as big as they're drawn: their ground when they're pointed at.)
        for (i, b) in items.iter().filter(|x| !x.0.is_paint() && x.0 != Item::Size) {
            let b = Rect::from_center_size(b.center(), Vec2::splat(b.width().min(b.height()) - 2.0));
            assert!(!r.intersects(b), "{i:?} at {b:?} on {r:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_on_the_picture_is_the_same_part_of_it_anywhere() {
        // (The same spot on a small tile, on the whole screen, and on a tile with black beside
        // the picture.)
        for img in [
            Rect::from_min_size(pos2(100.0, 50.0), vec2(640.0, 360.0)),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(2560.0, 1440.0)),
            Rect::from_min_size(pos2(300.0, 0.0), vec2(500.0, 900.0)),
            // (Gone in on it, 0.16.24: most of it past the tile's edges.)
            Rect::from_min_size(pos2(-2105.0, -930.0), vec2(5120.0, 2880.0)),
        ] {
            let at = img.min + vec2(img.width() * 0.25, img.height() * 0.8);
            let (x, y) = spot(img, at);
            assert!((x - 0.25).abs() < 1e-4 && (y - 0.8).abs() < 1e-4, "{img:?}: {x}, {y}");
            // (Past its edge: on its edge.)
            assert_eq!(spot(img, img.min - vec2(40.0, 40.0)), (0.0, 0.0));
            assert_eq!(spot(img, img.max + vec2(40.0, 40.0)), (1.0, 1.0));
        }
    }

    /// The toolbar stays on the tile at every size it shows at, off the name (bottom left) and
    /// the buttons (bottom right).
    #[test]
    fn the_toolbar_fits_on_the_tile_clear_of_its_name_and_buttons() {
        for (w, h) in [(360.0, 220.0), (480.0, 270.0), (640.0, 360.0), (866.0, 690.0), (900.0, 500.0), (1130.0, 640.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            let area = Rect::from_min_size(pos2(20.0, 20.0), vec2(w, h));
            let bar = bar_rect(area, false);
            assert!(!too_small(area) && area.contains_rect(bar), "{w}x{h}: {bar:?}");
            let name = Rect::from_min_size(area.left_bottom() + vec2(10.0, -34.0), vec2(160.0, 24.0));
            let buttons = Rect::from_min_max(area.right_bottom() + vec2(-84.0, -44.0), area.right_bottom() + vec2(-10.0, -10.0));
            assert!(!bar.intersects(name) && !bar.intersects(buttons), "{w}x{h}: {bar:?} on {name:?} or {buttons:?}");
            // (Everything on it fits: the boxes laid out from the left.)
            let (items, _) = laid_out(&rows(area), bar);
            for (n, (item, r)) in items.iter().enumerate() {
                assert!(bar.contains_rect(*r), "{w}x{h}: {item:?} at {r:?} on {bar:?}");
                assert!(items[..n].iter().all(|(_, o)| !o.shrink(0.1).intersects(*r)), "{w}x{h}: {item:?} on another");
            }
            for needed in [Item::Color(0), Item::Mix, Item::Stop] {
                assert!(items.iter().any(|(i, _)| *i == needed), "{w}x{h}: no {needed:?}");
            }
            assert!(h < 260.0 || Tool::ALL.into_iter().all(|t| items.iter().any(|(i, _)| *i == Item::Tool(t))), "{w}x{h}: not every tool");
        }
    }

    /// The colours' box and the drops have room on every toolbar: off its ends, off each other and off the other row's
    /// things, the one that's picked with its ring round it.
    #[test]
    fn the_colors_and_the_drops_have_room() {
        for (w, h) in [(300.0, 170.0), (340.0, 262.0), (480.0, 270.0), (640.0, 360.0), (900.0, 500.0), (2560.0, 1440.0)] {
            let area = Rect::from_min_size(pos2(20.0, 20.0), vec2(w, h));
            let (all, bar) = (rows(area), bar_rect(area, false));
            the_paints_fit(&all, bar);
        }
    }

    /// Asked, I wait a minute for a yes (as long as their card stays), or until they (or the
    /// server) say no: the pencil doesn't go on waiting after that, and I can ask again.
    #[test]
    fn waiting_for_a_yes_ends_with_a_no() {
        let t = Instant::now();
        let at = |s: u64| t + std::time::Duration::from_secs(s);
        let (on, other) = (VideoKey { session: 4, track: track::SCREEN }, VideoKey { session: 5, track: track::SCREEN });
        assert!(!waiting(on, None, None, t), "I haven't asked");
        assert!(waiting(on, Some((on, t)), None, at(1)) && waiting(on, Some((on, t)), None, at(59)));
        assert!(!waiting(on, Some((on, t)), None, at(61)), "their card's gone");
        assert!(!waiting(other, Some((on, t)), None, at(1)), "it's the one I asked I wait for");
        assert!(!waiting(on, Some((on, t)), Some((4, at(3))), at(4)), "they said no");
        assert!(waiting(on, Some((on, t)), Some((5, at(3))), at(4)), "someone else's no isn't theirs");
        assert!(waiting(on, Some((on, at(30))), Some((4, at(3))), at(31)), "asked again since");
    }

    /// A share among the small tiles under the big one: the pen isn't in its way.
    #[test]
    fn nobody_draws_on_a_thumbnail() {
        assert!(too_small(Rect::from_min_size(pos2(0.0, 0.0), vec2(222.0, 125.0))));
    }

    #[test]
    fn a_colour_comes_back_from_its_hue() {
        for c in QUICK.into_iter().chain(ink::COLORS.map(|c| c.0)) {
            assert_eq!(from_hsv(to_hsv(c)), c);
        }
        assert_eq!((from_hsv([0.0, 1.0, 1.0]), from_hsv([1.0 / 3.0, 1.0, 1.0]), from_hsv([2.0 / 3.0, 1.0, 0.5])), ([255, 0, 0], [0, 255, 0], [0, 0, 128]));
    }

    /// The words on my picture are as wide and high as on the sharer's own screen, which paints them itself.
    #[test]
    fn words_are_as_big_here_as_on_their_screen() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            for (text, px) in [("Look here", 40.0), ("AVATAR To.\nsecond line", 72.0), ("Größe здесь", 31.0), ("Look here", 20.4), ("Look\nhere", 700.0)] {
                let g = words(ctx, text.into(), px, Color32::WHITE);
                let (w, h) = ink_text::size(text, px);
                let off = (g.size() - vec2(w, h)).abs().max_elem();
                assert!(off < 2.0_f32.max(px * 0.02), "{text}: {:?} here, {w} by {h} there", g.size());
                // (And each letter's where it's painted.)
                for r in &g.rows {
                    let ends = r.glyphs.last().unwrap().max_x();
                    assert!((ends - r.size.x).abs() < 0.5, "{text}: the last letter ends at {ends}, its row at {}", r.size.x);
                }
            }
        });
    }

    /// A press is told of once, where it was: held, or over again before the next frame (a tap on a touchpad, which did nothing); and one that's on
    /// something else, never.
    #[test]
    fn a_tap_is_a_press() {
        let ctx = egui::Context::default();
        let press = |at, down| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() };
        let (on, off) = (pos2(60.0, 60.0), pos2(300.0, 60.0));
        let mut time = 0.0;
        let mut frame = |events: Vec<egui::Event>| {
            time += 1.0;
            let mut told = None;
            let _ = ctx.run(egui::RawInput { time: Some(time), events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let picture = ui.interact(Rect::from_min_size(pos2(10.0, 10.0), vec2(200.0, 200.0)), ui.id().with("paper"), Sense::click_and_drag());
                    told = pressed_on(ctx, &picture);
                });
            });
            told
        };
        for (at, is) in [(on, Some(on)), (off, None)] {
            assert_eq!(frame(vec![egui::Event::PointerMoved(at)]), None);
            assert_eq!(frame(vec![press(at, true)]), is, "held");
            assert_eq!(frame(Vec::new()), None);
            assert_eq!(frame(vec![press(at, false)]), None);
            assert_eq!(frame(vec![press(at, true), press(at, false)]), is, "a tap");
            assert_eq!(frame(Vec::new()), None);
        }
    }

    /// Words pulled bigger by their corner, to as big as they get: that doesn't fill egui's sheet of letters.
    #[test]
    fn words_of_any_size_take_little_room() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let input = || egui::RawInput { max_texture_side: Some(8192), ..Default::default() };
        let mut high = 0;
        for n in 0..400 {
            let px = 12.0 * 1.016f32.powi(n);
            let _ = ctx.run(input(), |ctx| {
                let g = words(ctx, "Boat day! Sunday, 10:30 at the lake".into(), px, Color32::WHITE);
                assert!((g.size().y / px - ink_text::size("B", px).1 / px).abs() < 0.03, "{px}: {:?}", g.size());
            });
            high = ctx.fonts(|f| f.font_image_size())[1];
        }
        assert!(high <= 512, "8192 by {high}");
        let kept: std::collections::BTreeSet<u32> = (1..4000).map(|px| letters_kept(px as f32 / 3.0) as u32).collect();
        assert!(kept.len() <= 48 + LETTERS_KEPT.len() && kept.last() == Some(&256));
        assert!((1..700).all(|px| letters_kept(px as f32 / 3.0) >= px as f32 / 3.0), "made smaller, not blown up");
    }

    #[test]
    fn a_line_is_cut_where_it_turns_back() {
        let arrow = [pos2(0.0, 0.0), pos2(50.0, 0.0), pos2(40.0, -8.0), pos2(50.0, 0.0), pos2(40.0, 8.0)];
        assert_eq!(pieces(&arrow).iter().map(|p| p.len()).collect::<Vec<_>>(), [2, 2, 2, 2]);
        assert_eq!(pieces(&[pos2(0.0, 0.0), pos2(9.0, 1.0), pos2(19.0, 3.0)]).len(), 1);
        assert_eq!(pieces(&[pos2(1.0, 1.0)]).len(), 1, "a dot");
    }

    #[test]
    fn a_sharp_corner_is_made_round_and_a_gentle_curve_isnt() {
        let corner = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0)];
        assert_eq!(round_at(&corner).len(), 3, "its ends and the corner");
        let curve: Vec<Pos2> = (0..40).map(|i| { let a = i as f32 * 0.05; pos2(100.0 * a.cos(), 100.0 * a.sin()) }).collect();
        assert_eq!(round_at(&curve).len(), 2, "its ends only");
        assert_eq!(round_at(&[pos2(1.0, 1.0)]).len(), 1, "a dot");
    }

    /// A line that turns at every point has its ends, and no more corners than there's room for.
    #[test]
    fn there_are_only_so_many_dots() {
        let zigzag: Vec<Pos2> = (0..4000).map(|i| pos2(i as f32, (i % 2) as f32 * 30.0)).collect();
        let mut left = CORNERS;
        let mut all = 0;
        for _ in 0..30 {
            let d = round_in(&zigzag, &mut left);
            assert_eq!(d[..2], [zigzag[0], zigzag[3999]]);
            all += d.len();
        }
        assert_eq!((all, left), (CORNERS + 60, 0));
        assert_eq!((round_in(&zigzag[..1], &mut left).len(), round_in(&zigzag[..2], &mut left).len()), (1, 2));
    }
}
