//! Whiteboards, here on the screen (0.17.3, gorpnostic: "each user has a whiteboard, you can click on their image or face
//! in the call and they have a whiteboard button in the top right ... you can draw on it and stuff, add images").
//! Everyone in the call has one: opened from their tile it takes the big spot, and the whole screen if asked. It's
//! drawn on with the pen's tools ([`crate::draw`]), and what's on it can be taken hold of, moved, made bigger and
//! rubbed out. What's on them, and how that gets to everyone: `pyr_engine::whiteboard`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui::{self, Color32, CursorIcon, Key, Modifiers, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_engine::config::Settings;
use pyr_engine::ink::{self, Nib};
use pyr_engine::ink_text;
use pyr_engine::state::{AppState, VideoKey};
use pyr_engine::whiteboard::{Board, Do};
use pyr_proto::control::{PLAY_FEATURE, SessionId};
use pyr_proto::whiteboard::{ASPECT, Body, Id, Item, LEAST, MAX_PIC, MOST, PicId};

use crate::app::{Act, PyrApp};
use crate::board_art::{self, Lies};
use crate::draw::{self, Bar, Item as Thing, Pick, Tool};
use crate::stage::Tile;
use crate::{icons, theme};

/// A board's place among the call's tiles: no track anyone sends.
pub(crate) const TRACK: u8 = 200;

pub(crate) fn key(session: SessionId) -> VideoKey {
    VideoKey { session, track: TRACK }
}

/// The colours on the toolbar: ones that read on white paper and on black. (The first is black on white and white on
/// black: [`on_paper`].)
const COLORS: [([u8; 3], &str); 6] =
    [([0x1c, 0x19, 0x21], "Ink"), ([0xf0, 0x2d, 0x4b], "Flare"), ([0xff, 0x8a, 0x1f], "Ember"), ([0x17, 0xb3, 0x5a], "Fern"), ([0x2f, 0x7b, 0xff], "Ice"), ([0xa2, 0x4b, 0xff], "Nova")];
/// White or black, dotted or plain.
const PAPERS: u8 = 4;
/// A line's points are at least this far apart (of the page's width): what's between is smoothed anyway.
const APART: f32 = 0.0018;
/// A line longer than this goes on as another.
const LONG: usize = 3800;
/// Someone's name stays by what they drew for so long.
const NAME_STAYS: Duration = Duration::from_millis(1200);
/// How near something the pointer has to be to be on it.
const NEAR: f32 = 7.0;

fn dark(paper: u8) -> bool {
    paper % PAPERS >= 2
}

/// (As the boards are in their pictures: `board_art`.)
fn paper_color(paper: u8) -> Color32 {
    if dark(paper) { Color32::from_rgb(0x29, 0x2c, 0x30) } else { Color32::from_rgb(0xfb, 0xfa, 0xf9) }
}

/// A colour as it is on this paper: black on black is white, and white on white black.
fn on_paper(c: [u8; 3], paper: u8) -> [u8; 3] {
    let light = (c[0] as u32 * 30 + c[1] as u32 * 59 + c[2] as u32 * 11) / 100;
    match dark(paper) {
        true if light < 48 => [0xf2, 0xef, 0xf4],
        false if light > 236 => COLORS[0].0,
        _ => c,
    }
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// What I'm in the middle of with the pointer.
enum Doing {
    Line { id: Id, last: (f32, f32), points: usize },
    Shape { id: Id, from: (f32, f32), sent: Option<(Pos2, bool)> },
    Rub { last: Pos2 },
    /// Things moved, or made bigger about a corner that stays: from where, and how they were.
    Move { from: Pos2, was: Vec<(Id, (f32, f32), f32)>, begun: bool },
    Size { from: Pos2, fixed: Pos2, was: Vec<(Id, (f32, f32), f32)> },
    /// A frame round what's to be picked.
    Frame { from: Pos2, had: Vec<Id> },
}

/// Words being typed on it.
struct Writing {
    id: Id,
    at: (f32, f32),
    k: f32,
    text: String,
    rgb: [u8; 3],
    size: u8,
    /// They were there before.
    old: bool,
    sent: Option<(String, [u8; 3], u8)>,
}

#[derive(Default)]
pub(crate) struct BoardUi {
    /// Whose is open, in the call I'm in as this session.
    open: Option<(SessionId, SessionId)>,
    /// Whose board I'm doing something on, and what.
    on: Option<SessionId>,
    doing: Option<Doing>,
    words: Option<Writing>,
    picked: Vec<Id>,
    mix: Option<[f32; 3]>,
    size: Option<u8>,
    /// Lines smoothed, kept while they don't change (their points from the page's corner, before they're moved).
    paths: HashMap<(SessionId, Id), (usize, [u32; 2], Vec<Pos2>)>,
    pics: HashMap<PicId, Option<egui::TextureHandle>>,
    /// Those that have been read since, on threads of their own.
    read: Arc<Mutex<Vec<Read>>>,
    /// The blackboard's grain, in what's drawn on it with chalk.
    chalk: Option<egui::TextureHandle>,
    /// The frame a big one was last shown in (files dropped then are for it), and the one any was painted in.
    shown: u64,
    painted: u64,
    v: crate::chat::VKey,
    paste: PasteKeys,
}

/// A picture that's been read for a board (none: it's not one).
type Read = (PicId, Option<egui::TextureHandle>);

impl BoardUi {
    /// Whose board is open, `me` being who I am in the call.
    pub(crate) fn shows(&self, me: SessionId) -> Option<SessionId> {
        self.open.filter(|o| o.0 == me).map(|o| o.1)
    }

    /// The graphics card has none of its pictures any more: they're made again.
    pub(crate) fn forget_pictures(&mut self) {
        self.pics.clear();
        self.chalk = None;
    }

    pub(crate) fn takes_drops(&self, ctx: &egui::Context) -> bool {
        self.shown != 0 && self.shown + 1 >= ctx.cumulative_pass_nr()
    }

    /// Every frame: once there's no board to be seen, its pictures and lines aren't kept either.
    pub(crate) fn rest(&mut self, pass: u64) {
        if self.painted != 0 && self.painted + 2 < pass {
            (self.paths, self.pics, self.read, self.painted) = Default::default();
        }
    }
}

/// Ctrl+V for a picture: egui says nothing of one that's pasted, so it's the keys themselves that tell (as in the chat's
/// box).
#[derive(Default)]
struct PasteKeys {
    down: bool,
    /// They told of this press already.
    told: bool,
}

impl PasteKeys {
    /// Whether they've just been pressed. `down`: they're seen to be held now. `let_go`: a V has been let go of that egui
    /// kept to itself (where nobody can be asked what's held, that's all there is). Once a press, either way.
    fn pressed(&mut self, down: bool, let_go: bool) -> bool {
        let by_keys = !std::mem::replace(&mut self.down, down) && down;
        self.told |= by_keys;
        let pressed = by_keys || (let_go && !self.told);
        if let_go {
            self.told = false;
        }
        pressed
    }
}

/// A picture made ready for a board, on a thread of its own: whose, where, its bytes and its shape, or why not.
struct Brought {
    on: SessionId,
    at: Option<(f32, f32)>,
    picture: Result<(Arc<Vec<u8>>, u32, u32), String>,
}

static BROUGHT: Mutex<Vec<Brought>> = Mutex::new(Vec::new());
/// The most a picture on a board is across, or high.
const PICTURE: u32 = 1280;

fn made_ready(bytes: &[u8]) -> Result<(Arc<Vec<u8>>, u32, u32), String> {
    let small = crate::images::small_still(bytes, PICTURE, MAX_PIC as u64)?;
    let (w, h) = crate::images::dimensions(&small).ok_or("That picture couldn't be read.")?;
    Ok((Arc::new(small), w, h))
}

/// A picture for `on`'s board: made small enough to send, then put on it (at `at`, or in the middle).
pub(crate) fn bring(ctx: &egui::Context, on: SessionId, at: Option<(f32, f32)>, bytes: Vec<u8>) {
    let ctx = ctx.clone();
    let _ = std::thread::Builder::new().name("pyr-board-picture".into()).spawn(move || {
        let picture = made_ready(&bytes);
        BROUGHT.lock().unwrap_or_else(|e| e.into_inner()).push(Brought { on, at, picture });
        ctx.request_repaint();
    });
}

/// The middle of a picture that's on a board (none: it isn't one).
fn middle(i: &Item) -> Option<(f32, f32)> {
    let Body::Picture { wide, aspect, .. } = i.body else { return None };
    Some((i.at.0 + i.k * wide / 2.0, i.at.1 + i.k * wide / aspect.max(0.01) * ASPECT / 2.0))
}

/// Where a new picture's middle goes, to be at `mid`: a little beside, if there's one in that very place already (pasted twice
/// without the pointer having moved, only the last would be seen, as if the first had never come).
fn beside(mut mid: (f32, f32), there: &[(f32, f32)]) -> (f32, f32) {
    let step = |x: f32| if x > 0.6 { -0.03 } else { 0.03 };
    let by = (step(mid.0), step(mid.1));
    for _ in 0..12 {
        if !there.iter().any(|t| (t.0 - mid.0).abs() < 0.012 && (t.1 - mid.1).abs() < 0.012) {
            break;
        }
        mid = (mid.0 + by.0, mid.1 + by.1);
    }
    mid
}

/// What's on the clipboard: pictures copied as files, or one by itself.
fn bring_copied(ctx: &egui::Context, on: SessionId, at: Option<(f32, f32)>) {
    let ctx = ctx.clone();
    let _ = std::thread::Builder::new().name("pyr-board-paste".into()).spawn(move || {
        let files: Vec<Vec<u8>> = crate::images::clipboard_files().into_iter().map(|f| f.1).filter(|b| pyr_proto::control::sniff_image(b).is_some()).collect();
        let all = if files.is_empty() { crate::images::clipboard_png().into_iter().collect() } else { files };
        for b in all {
            bring(&ctx, on, at, b);
        }
    });
}

/// How wide a picture `w` by `h` pixels is on the page at first: no bigger than it is, nor than most of it.
fn first_size(w: u32, h: u32) -> f32 {
    let aspect = w as f32 / h.max(1) as f32;
    (w as f32 / 1400.0).clamp(0.05, 0.42).min(0.62 * aspect / ASPECT).max(0.01)
}

/// Where a place on the page is, past its edges too.
fn part(page: Rect, p: Pos2) -> (f32, f32) {
    ((p.x - page.left()) / page.width().max(1.0), (p.y - page.top()) / page.height().max(1.0))
}

fn at_on(page: Rect, (x, y): (f32, f32)) -> Pos2 {
    page.min + vec2(x, y) * page.size()
}

/// How high words are, in pixels an em; and half a line's thickness.
fn letters(size: u8, k: f32, page: Rect) -> f32 {
    ink::letters(ink::thick(size)) * k * page.height()
}

fn half(size: u8, k: f32, page: Rect) -> f32 {
    (ink::thick(size) * k * page.height() / 2.0).max(0.6)
}

/// The room a thing takes on the screen.
fn room(i: &Item, page: Rect) -> Rect {
    let to = |p: (f32, f32)| at_on(page, (i.at.0 + p.0 * i.k, i.at.1 + p.1 * i.k));
    match &i.body {
        Body::Line { points, size, .. } => {
            let mut r = Rect::NOTHING;
            points.iter().for_each(|p| r.extend_with(to(*p)));
            r.expand(half(*size, i.k, page))
        }
        Body::Words { text, size, .. } => Rect::from_min_size(to((0.0, 0.0)), ink_text::size(text, letters(*size, i.k, page)).into()),
        Body::Picture { wide, aspect, .. } => {
            let w = wide * i.k * page.width();
            Rect::from_min_size(to((0.0, 0.0)), vec2(w, w / aspect))
        }
    }
}

fn from_step(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let (d, l) = (b - a, (b - a).length_sq());
    let t = if l > 0.0 { ((p - a).dot(d) / l).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + d * t)
}

/// Whether `p` is on a thing, or within `near` of its line.
fn hits(i: &Item, page: Rect, p: Pos2, near: f32) -> bool {
    if !room(i, page).expand(near).contains(p) {
        return false;
    }
    let Body::Line { points, size, .. } = &i.body else { return true };
    let to = |p: &(f32, f32)| at_on(page, (i.at.0 + p.0 * i.k, i.at.1 + p.1 * i.k));
    let reach = half(*size, i.k, page) + near;
    points.first().is_some_and(|a| to(a).distance(p) <= reach) || points.windows(2).any(|w| from_step(p, to(&w[0]), to(&w[1])) <= reach)
}

/// The thing at `p`: the highest one there; failing that, the smallest whose room it's in (the middle of a box, say).
fn thing_at(b: &Board, page: Rect, p: Pos2) -> Option<Id> {
    let all = b.items();
    all.iter().rev().find(|k| hits(&k.item, page, p, NEAR)).map(|k| k.item.id).or_else(|| {
        let inside = all.iter().map(|k| (room(&k.item, page), k.item.id)).filter(|(r, _)| r.contains(p));
        inside.min_by(|a, b| a.0.area().total_cmp(&b.0.area())).map(|x| x.1)
    })
}

/// Things made `s` times as big, `fixed` staying where it is (a part of the page).
fn sized(was: &[(Id, (f32, f32), f32)], fixed: (f32, f32), s: f32) -> Vec<(Id, (f32, f32), f32)> {
    // (As far as the smallest and the biggest of them can go.)
    let (low, high) = was.iter().fold((0.0f32, f32::MAX), |(l, h), w| (l.max(LEAST / w.2), h.min(MOST / w.2)));
    let s = s.max(low).min(high.max(low));
    was.iter().map(|(id, at, k)| (*id, (fixed.0 + (at.0 - fixed.0) * s, fixed.1 + (at.1 - fixed.1) * s), k * s)).collect()
}

/// The toolbar's rows, `w` wide.
fn rows(w: f32) -> Vec<Vec<Vec<(Thing, f32)>>> {
    let tool = |t: &Tool| (Thing::Tool(*t), draw::TOOL);
    let draws: Vec<_> = Tool::BOARD[..6].iter().map(tool).collect();
    let mut holds: Vec<_> = Tool::BOARD[6..].iter().map(tool).collect();
    holds.push((Thing::Picture, draw::TOOL));
    let mut colors: Vec<_> = (0..COLORS.len() as u8).map(|c| (Thing::Color(c), draw::SWATCH)).collect();
    colors.push((Thing::Mix, draw::MIX));
    let size = vec![(Thing::Size, draw::SIZES)];
    let back = vec![(Thing::Undo, draw::BUTTON), (Thing::Redo, draw::BUTTON)];
    let one = vec![draws.clone(), holds.clone(), colors.clone(), size.clone(), back.clone()];
    if w >= draw::wide(&one) + 24.0 { vec![one] } else { vec![vec![draws, holds, back], vec![colors, size]] }
}

/// Where a board's parts are in `area`: its page (with room for its frame round it), and its toolbar.
fn laid(area: Rect) -> (Rect, Rect, Vec<Vec<Vec<(Thing, f32)>>>) {
    let rows = rows(area.width());
    let w = rows.iter().map(|r| draw::wide(r)).fold(0.0, f32::max);
    let h = if rows.len() > 1 { draw::ROW * 2.0 - 10.0 } else { draw::ROW };
    let bar = Rect::from_center_size(pos2(area.center().x, area.bottom() - 8.0 - h / 2.0), vec2(w, h));
    let space = Rect::from_min_max(area.min + vec2(12.0, 44.0), pos2(area.right() - 12.0, bar.top() - 8.0));
    (board_art::page_in(space), bar, rows)
}

/// Whether there's no room to do anything on it: it's only to look at.
fn too_small(area: Rect) -> bool {
    area.width() < 440.0 || area.height() < 290.0
}

/// A line without an edge: it's on paper, not over somebody's screen. (`corners`: as [`draw::round_in`] has it.)
fn paint_line(p: &Painter, pts: &[Pos2], half: f32, c: Color32, corners: &mut usize) {
    for piece in draw::pieces(pts).into_iter().filter(|x| x.len() > 1) {
        p.add(Shape::line(piece.to_vec(), Stroke::new(half * 2.0, c)));
    }
    for q in draw::round_in(pts, corners) {
        p.circle_filled(q, half, c);
    }
}

/// The paper, and its dots. (`hung`: on a board on the wall, which is there already.)
fn paint_paper(p: &Painter, page: Rect, paper: u8, hung: bool) {
    if !hung {
        p.rect_filled(page, 0, paper_color(paper));
    }
    if paper % 2 == 0 && page.width() > 300.0 {
        let c = if dark(paper) { Color32::from_white_alpha(34) } else { Color32::from_black_alpha(52) };
        let (step, r) = (page.width() / 40.0, (page.width() / 1400.0).clamp(0.6, 1.6));
        let mut m = egui::Mesh::default();
        for y in 1..(page.height() / step).ceil() as u32 {
            for x in 1..40 {
                m.add_colored_rect(Rect::from_center_size(page.min + vec2(x as f32, y as f32) * step, Vec2::splat(r * 2.0)), c);
            }
        }
        p.add(Shape::mesh(m));
    }
}

/// A board as a picture, 1920 across.
fn as_picture(items: &[Item], paper: u8, pics: &HashMap<PicId, Arc<Vec<u8>>>) -> Option<image::RgbaImage> {
    use tiny_skia::{Color, FilterQuality, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Transform};
    let page = Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0));
    let mut px = Pixmap::new(1920, 1080)?;
    let c = paper_color(paper);
    px.fill(Color::from_rgba8(c.r(), c.g(), c.b(), 255));
    for i in items {
        let r = room(i, page);
        match &i.body {
            Body::Line { rgb, size, points } => {
                let raw: Vec<(f32, f32)> = points.iter().map(|q| at_on(page, (i.at.0 + q.0 * i.k, i.at.1 + q.1 * i.k)).into()).collect();
                let pts = ink::smooth(&raw);
                let mut b = PathBuilder::new();
                let Some(first) = pts.first() else { continue };
                b.move_to(first.0, first.1);
                // (A dot's a line of hardly any length.)
                pts.iter().skip(1).for_each(|q| b.line_to(q.0, q.1));
                if pts.len() == 1 {
                    b.line_to(first.0 + 0.01, first.1);
                }
                let mut paint = Paint::default();
                let [r, g, bl] = on_paper(*rgb, paper);
                paint.set_color_rgba8(r, g, bl, 255);
                paint.anti_alias = true;
                let stroke = tiny_skia::Stroke { width: half(*size, i.k, page) * 2.0, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
                if let Some(path) = b.finish() {
                    px.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                }
            }
            Body::Words { rgb, size, text } => {
                let mut mask = vec![0u8; 1920 * 1080];
                ink_text::cover(text, letters(*size, i.k, page), (r.left(), r.top()), 1920, 1080, &mut mask);
                let c = on_paper(*rgb, paper);
                for (d, m) in px.data_mut().chunks_exact_mut(4).zip(&mask).filter(|(_, m)| **m > 0) {
                    for n in 0..3 {
                        d[n] = ((d[n] as u32 * (255 - *m as u32) + c[n] as u32 * *m as u32) / 255) as u8;
                    }
                }
            }
            Body::Picture { pic, .. } => {
                let Some(img) = pics.get(pic).and_then(|b| crate::images::load_limited(b).ok()) else { continue };
                let mut img = img.to_rgba8();
                img.pixels_mut().for_each(|p| (0..3).for_each(|n| p[n] = (p[n] as u32 * p[3] as u32 / 255) as u8));
                let (w, h) = img.dimensions();
                let Some(from) = tiny_skia::IntSize::from_wh(w, h).and_then(|s| Pixmap::from_vec(img.into_raw(), s)) else { continue };
                let to = Transform::from_row(r.width() / w as f32, 0.0, 0.0, r.height() / h as f32, r.left(), r.top());
                px.draw_pixmap(0, 0, from.as_ref(), &PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() }, to, None);
            }
        }
    }
    image::RgbaImage::from_raw(1920, 1080, px.take())
}

/// A button over a board or a tile.
fn small_button(ui: &mut egui::Ui, b: Rect, id: egui::Id, icon: impl FnOnce(&Painter, Rect, Color32), on: bool, tip: &str) -> bool {
    let resp = ui.interact(b, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if on || resp.hovered() {
        ui.painter().rect_filled(b, theme::r(7), if on { theme::lit() } else { theme::ELEV2() });
    }
    icon(ui.painter(), b.shrink(b.width() * 0.23), if on { theme::EMBER2() } else if resp.hovered() { theme::TEXT() } else { theme::MUTED() });
    resp.on_hover_text(tip).clicked()
}

/// What was asked for on a board's own buttons.
#[derive(Default)]
struct Asked {
    close: bool,
    full: bool,
}

/// Who can't see a whiteboard, the call's others being `names`: their Pyr is older than they are.
fn cant_see(names: &[String]) -> Option<String> {
    Some(match names {
        [] => return None,
        [a] => format!("{a} needs a newer Pyr to see it"),
        [a, b] => format!("{a} and {b} need a newer Pyr to see it"),
        [a, rest @ ..] => format!("{a} and {} others need a newer Pyr to see it", rest.len()),
    })
}

impl PyrApp {
    /// Whether this person's whiteboard can be opened: the call's server passes on what's done to it, and their Pyr has
    /// one (mine has).
    pub(crate) fn boards_here(&self, st: &AppState, session: SessionId, uid: &str) -> bool {
        let Some((me, s)) = st.call.as_ref().and_then(|c| Some((c.session, st.server(&c.server_key)?))) else { return false };
        s.has(PLAY_FEATURE) && !s.is_bot(uid) && !st.blocked.contains(uid) && (session == me || self.engine.board_known(session))
    }

    pub(crate) fn open_board(&mut self, session: SessionId) {
        let Some(me) = self.engine.shared.state.read_recursive().call.as_ref().map(|c| c.session) else { return };
        self.ui.board.open = Some((me, session));
        self.ui.focus = Some(key(session));
    }

    /// The whiteboard button on someone's tile: with the pointer on them, or lit while there's something on theirs.
    pub(crate) fn board_button(&mut self, ui: &mut egui::Ui, st: &AppState, t: &Tile, rect: Rect) {
        let Some(me) = st.call.as_ref().map(|c| c.session) else { return };
        let whose = t.key.session;
        let (some, busy) = self
            .engine
            .board(whose, |b| (!b.items().is_empty(), b.items().iter().any(|k| k.item.stamp.by != me && k.touched.elapsed() < NAME_STAYS)))
            .unwrap_or_default();
        let open = self.ui.board.shows(me) == Some(whose);
        // (Always on the big one: clicked on, that's what they're there for.)
        if !(some || open || rect.height() > 300.0 || ui.rect_contains_pointer(rect)) {
            return;
        }
        let size = if rect.height() > 160.0 { 34.0 } else { 26.0 };
        // (Beside AFK, for who's away.)
        let right = rect.right() - 10.0 - if t.afk { if rect.height() > 160.0 { 80.0 } else { 54.0 } } else { 0.0 };
        let b = Rect::from_min_size(pos2(right - size, rect.top() + 10.0), Vec2::splat(size));
        let resp = ui.interact(b, ui.id().with(("board", whose)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter_at(rect);
        p.rect_filled(b, theme::r(6), Color32::from_black_alpha(if resp.hovered() { 210 } else { 150 }));
        icons::whiteboard(&p, b.shrink(size * 0.21), if some || open { theme::EMBER2() } else { theme::TEXT() });
        if busy {
            // (Someone's drawing on it.)
            p.circle_filled(b.right_top() + vec2(-3.0, 3.0), 4.5, theme::ONLINE());
            ui.ctx().request_repaint_after(NAME_STAYS);
        }
        let name = if t.is_me { "Your whiteboard".to_string() } else { format!("{}'s whiteboard", t.name) };
        if resp.on_hover_text(if open { "Close the whiteboard".into() } else { name }).clicked() {
            if open {
                self.close_board();
            } else {
                self.open_board(whose);
            }
        }
    }

    pub(crate) fn close_board(&mut self) {
        let b = &mut self.ui.board;
        if let Some((_, whose)) = b.open.take() {
            if self.ui.focus == Some(key(whose)) {
                self.ui.focus = None;
            }
        }
        b.picked.clear();
    }

    /// Somebody's board among the call's tiles.
    pub(crate) fn board_tile(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, st: &AppState, t: &Tile, rect: Rect, acts: &mut Vec<Act>) {
        let whose = t.key.session;
        let resp = crate::stage::on_the_page(ui, t.key, rect, Sense::click());
        if too_small(rect) {
            let paper = self.engine.board(whose, |b| b.paper()).unwrap_or(0);
            let p = ui.painter_at(rect);
            p.rect_filled(rect, theme::r(12), paper_color(paper));
            let page = crate::stage::fit(rect.shrink(4.0), vec2(ASPECT, 1.0), false).0;
            self.paint_board(ui, ctx, st, whose, page, paper, false);
            let g = ui.painter().layout_no_wrap(if t.is_me { "Your whiteboard".into() } else { format!("{}'s whiteboard", t.name) }, theme::bold_font(12.0), Color32::WHITE);
            let r = Rect::from_min_size(rect.left_bottom() + vec2(8.0, -30.0), vec2((g.size().x + 14.0).min(rect.width() - 16.0), 22.0));
            p.rect_filled(r, theme::r(6), Color32::from_black_alpha(170));
            p.with_clip_rect(r).galley(r.min + vec2(7.0, 11.0 - g.size().y / 2.0), g, Color32::WHITE);
            if resp.hovered() {
                p.rect_stroke(rect, theme::r(12), Stroke::new(1.0f32, theme::LINE()), StrokeKind::Inside);
            }
            if resp.clicked() {
                self.ui.focus = Some(t.key);
            }
            return;
        }
        ui.painter().rect_filled(rect, theme::r(12), theme::TILE());
        // (With nothing in hand Escape closes it, as it gets out of a share.)
        self.ui.esc.shows(t.key, rect);
        let asked = self.board_view(ui, ctx, st, t.key.session, rect, false, acts);
        if asked.close {
            self.close_board();
        }
        if asked.full {
            self.ui.fullscreen = Some(t.key);
        }
    }

    /// A board filling the screen. False once it's left.
    pub(crate) fn board_full(&mut self, ctx: &egui::Context, st: &AppState, whose: SessionId, acts: &mut Vec<Act>) -> bool {
        let there = st.call.as_ref().and_then(|c| st.server(&c.server_key).map(|s| s.voice.get(&whose).is_some_and(|v| v.channel_id == c.channel_id))) == Some(true);
        let mut leave = !there;
        if there {
            if !self.ui.fullscreen_on {
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
                self.ui.fullscreen_on = true;
            }
            let busy = self.ui.board.words.is_some() || self.ui.board.doing.is_some() || !self.ui.board.picked.is_empty();
            leave = !busy && crate::esc::pressed(ctx);
            egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::STAGE())).show(ctx, |ui| {
                let asked = self.board_view(ui, ctx, st, whose, ui.max_rect(), true, acts);
                leave |= asked.full || asked.close;
                if asked.close {
                    self.close_board();
                }
            });
        }
        if leave {
            self.ui.fullscreen = None;
            self.ui.fullscreen_on = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        true
    }

    /// A picture on a board, ready to paint: none while it's on its way.
    fn board_tex(&mut self, ctx: &egui::Context, id: PicId) -> Option<egui::TextureId> {
        let BoardUi { pics, read, .. } = &mut self.ui.board;
        pics.extend(read.lock().unwrap_or_else(|e| e.into_inner()).drain(..));
        if let Some(t) = pics.get(&id) {
            return t.as_ref().map(|t| t.id());
        }
        let bytes = self.engine.board_picture(id).ok()?;
        // (Read on a thread of its own; nothing to show till then.)
        pics.insert(id, None);
        let (ctx, to) = (ctx.clone(), read.clone());
        let _ = std::thread::Builder::new().name("pyr-board-read".into()).spawn(move || {
            // (Somebody else's Pyr made it: no bigger than one of ours would.)
            let small = crate::images::dimensions(&bytes).is_some_and(|(w, h)| w.max(h) <= PICTURE);
            let read = small.then(|| crate::images::load_limited(&bytes).ok()).flatten().map(|i| {
                let i = i.to_rgba8();
                let c = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw());
                ctx.load_texture("whiteboard-picture", c, egui::TextureOptions::LINEAR)
            });
            to.lock().unwrap_or_else(|e| e.into_inner()).push((id, read));
            ctx.request_repaint();
        });
        None
    }

    /// What's on a board, on its page at `page`; and (`big`: it's open, on its board on the wall) who's drawing on it now.
    #[allow(clippy::too_many_arguments)]
    fn paint_board(&mut self, ui: &egui::Ui, ctx: &egui::Context, st: &AppState, whose: SessionId, page: Rect, paper: u8, big: bool) {
        let p = ui.painter().with_clip_rect(page.intersect(ui.clip_rect()));
        paint_paper(&p, page, paper, big);
        // (The pictures first: reading one asks the engine, which has the boards then.)
        let pics: Vec<PicId> = self.engine.board(whose, |b| b.items().iter().filter_map(|k| if let Body::Picture { pic, .. } = &k.item.body { Some(*pic) } else { None }).collect()).unwrap_or_default();
        let texs: HashMap<PicId, Result<egui::TextureId, f32>> = pics
            .into_iter()
            .map(|id| (id, self.board_tex(ctx, id).ok_or_else(|| self.engine.board_picture(id).map_or_else(|k| k, |_| 1.0))))
            .collect();
        // (No others are kept: those that have been taken off it, and another board's.)
        self.ui.board.pics.retain(|id, _| texs.contains_key(id));
        self.ui.board.painted = ctx.cumulative_pass_nr();
        let me = st.call.as_ref().map(|c| c.session);
        let mut by: Vec<(SessionId, Pos2, Color32)> = Vec::new();
        let BoardUi { paths, chalk, .. } = &mut self.ui.board;
        // (On the blackboard it's chalk; on a small one there'd be nothing to see of its grain.)
        let grain = (big && dark(paper)).then(|| board_art::grain_in(ctx, chalk));
        let mut corners = draw::CORNERS;
        self.engine.board(whose, |b| {
            paths.retain(|(o, id), _| *o == whose && b.get(*id).is_some());
            for k in b.items() {
                let i = &k.item;
                let r = room(i, page);
                let mut tint = theme::EMBER();
                match &i.body {
                    Body::Line { rgb: c, size, points } => {
                        tint = rgb(on_paper(*c, paper));
                        // (Moved about, it's the same line: it's smoothed once.)
                        let big = page.size() * i.k;
                        let is = (points.len(), [big.x.to_bits() ^ k.rev.wrapping_mul(0x9e37_79b9), big.y.to_bits()]);
                        let kept = paths.get(&(whose, i.id)).is_some_and(|x| (x.0, x.1) == is);
                        if !kept {
                            let raw: Vec<(f32, f32)> = points.iter().map(|q| (q.0 * big.x, q.1 * big.y)).collect();
                            let smooth = ink::thin_out(&ink::smooth(&raw), 0.25).into_iter().map(|(x, y)| pos2(x, y)).collect();
                            paths.insert((whose, i.id), (is.0, is.1, smooth));
                        }
                        if !r.intersects(page) {
                            continue;
                        }
                        let off = at_on(page, i.at).to_vec2();
                        let pts: Vec<Pos2> = paths[&(whose, i.id)].2.iter().map(|q| *q + off).collect();
                        match grain {
                            Some(g) => board_art::chalk(&p, g, page, &pts, half(*size, i.k, page), tint, &mut corners),
                            None => paint_line(&p, &pts, half(*size, i.k, page), tint, &mut corners),
                        }
                    }
                    Body::Words { rgb: c, size, text } => {
                        tint = rgb(on_paper(*c, paper));
                        let g = draw::words(ctx, ink_text::writable(text), letters(*size, i.k, page), Color32::PLACEHOLDER);
                        p.galley_with_override_text_color(r.min, g, tint);
                    }
                    Body::Picture { pic, .. } => match texs.get(pic) {
                        Some(Ok(t)) => {
                            p.image(*t, r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        // (On its way: its place, and how much of it has come.)
                        x => {
                            let come = if let Some(Err(k)) = x { *k } else { 0.0 };
                            let c = if dark(paper) { Color32::from_white_alpha(22) } else { Color32::from_black_alpha(18) };
                            p.rect_filled(r, 4, c);
                            let bar = Rect::from_center_size(r.center(), vec2((r.width() * 0.6).min(160.0), 5.0));
                            p.rect_filled(bar, 3, c);
                            p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * come, 5.0)), 3, theme::EMBER());
                        }
                    },
                }
                if big && Some(i.stamp.by) != me && k.touched.elapsed() < NAME_STAYS {
                    let at = match &i.body {
                        Body::Line { points, .. } => points.last().map_or(r.right_top(), |q| at_on(page, (i.at.0 + q.0 * i.k, i.at.1 + q.1 * i.k))),
                        _ => r.right_top(),
                    };
                    by.retain(|x| x.0 != i.stamp.by);
                    by.push((i.stamp.by, at, tint));
                }
            }
        });
        let server = st.call.as_ref().and_then(|c| st.server(&c.server_key));
        for (who, at, c) in by {
            let Some(name) = server.and_then(|s| s.voice.get(&who).map(|v| s.member_name(&v.user_id))) else { continue };
            draw::name_by(&p, page, at, name, c);
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    /// The board, its toolbar and its buttons in `area`, and what I do on it.
    #[allow(clippy::too_many_arguments)]
    fn board_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, st: &AppState, whose: SessionId, area: Rect, full: bool, acts: &mut Vec<Act>) -> Asked {
        let mut asked = Asked::default();
        let Some(me) = st.call.as_ref().map(|c| c.session) else { return asked };
        let mine = whose == me;
        let server = st.call.as_ref().and_then(|c| st.server(&c.server_key));
        let named = |who: &SessionId| server.and_then(|s| s.voice.get(who).filter(|v| !s.is_bot(&v.user_id)).map(|v| s.member_name(&v.user_id)));
        let name = named(&whose).unwrap_or_default();
        // (A moderator's muted me: I can't draw either.)
        let hushed = server.and_then(|s| s.voice.get(&me)).is_some_and(pyr_engine::whiteboard::hushed);
        let id = egui::Id::new(("whiteboard", whose, full));
        let (open, paper, some) = self.engine.board(whose, |b| (b.open(), b.paper(), !b.items().is_empty())).unwrap_or((true, 0, false));
        let can = (mine || open) && !hushed;
        self.ui.board.shown = ctx.cumulative_pass_nr();
        if self.ui.board.on != Some(whose) {
            // (Another one: what I was doing on the last is done.)
            if let Some(last) = self.ui.board.on.replace(whose) {
                self.end_words(last, acts);
            }
            (self.ui.board.doing, self.ui.board.picked) = Default::default();
        }

        // ---- whose it is, and its buttons
        let (page, bar, rows) = laid(area);
        let label = if mine { "Your whiteboard".to_string() } else { format!("{name}'s whiteboard") };
        let line = Rect::from_min_max(area.min + vec2(14.0, 7.0), pos2(area.right() - 10.0, area.top() + 37.0));
        icons::whiteboard(ui.painter(), Rect::from_center_size(line.left_center() + vec2(9.0, 0.0), Vec2::splat(18.0)), theme::EMBER2());
        let mut x = line.right();
        let mut top = |ui: &mut egui::Ui, n: u8, icon: &dyn Fn(&Painter, Rect, Color32), on: bool, tip: &str| {
            x -= 30.0;
            let hit = small_button(ui, Rect::from_min_size(pos2(x, line.top()), Vec2::splat(30.0)), id.with(("top", n)), icon, on, tip);
            x -= 4.0;
            hit
        };
        asked.close = top(ui, 0, &icons::close, false, "Close the whiteboard");
        asked.full = top(ui, 1, &|p, r, c| icons::fullscreen(p, r, c, full), false, if full { "Exit full screen (Esc)" } else { "Full screen" });
        if some && can && top(ui, 2, &icons::trash, false, if mine { "Clear the whiteboard\nCtrl+Z brings it back" } else { "Clear what I put here\nCtrl+Z brings it back" }) {
            self.end_words(whose, acts);
            self.ui.board.picked.clear();
            acts.push(Act::Board(whose, vec![Do::Clear]));
        }
        if some && top(ui, 3, &icons::copy, false, "Copy it as a picture") {
            self.copy_board(whose, paper);
        }
        if mine && can {
            if top(ui, 4, &icons::palette_mono, false, "Change the board") {
                acts.push(Act::Board(whose, vec![Do::Paper((paper + 1) % PAPERS)]));
            }
            let tip = if open { "Everyone in the call can draw here. Click to keep it to yourself." } else { "Only you can draw here. Click to let everyone." };
            if top(ui, 5, &|p, r, c| if open { icons::unlock(p, r, c) } else { icons::lock(p, r, c) }, !open, tip) {
                acts.push(Act::Board(whose, vec![Do::Open(!open)]));
            }
        }
        let p = ui.painter().with_clip_rect(Rect::from_min_max(line.min, pos2(x, line.bottom())).intersect(ui.clip_rect()));
        let label = p.text(line.left_center() + vec2(26.0, 0.0), egui::Align2::LEFT_CENTER, label, theme::bold_font(14.0), theme::TEXT());
        // (Somebody there can't see any of this: so nobody wonders why they don't answer.)
        let blind: Vec<String> = self.engine.boards_unseen().iter().filter_map(named).collect();
        if let Some(t) = cant_see(&blind) {
            let g = p.layout_no_wrap(t, theme::font(12.5), theme::MUTED());
            let at = pos2(label.right() + 14.0, line.center().y - g.size().y / 2.0);
            // (All of it, or it's under the pointer on whose board it is.)
            if at.x + g.size().x <= x - 8.0 {
                p.galley(at, g, theme::MUTED());
            } else {
                let more = ui.interact(label.expand(4.0), id.with("unseen"), Sense::hover());
                p.text(pos2(label.right() + 8.0, line.center().y), egui::Align2::LEFT_CENTER, "…", theme::font(14.0), theme::MUTED());
                more.on_hover_text(g.text().to_string());
            }
        }

        // ---- the board on its wall, and the page on it
        let wall = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        board_art::hang(&wall, page, dark(paper), paper_color(paper));
        self.paint_board(ui, ctx, st, whose, page, paper, true);
        // (On an empty one, a word of welcome in the hand it'll be written on with: gone as soon as something's on it.)
        let empty = ctx.animate_bool_with_time(id.with("empty"), !some && self.ui.board.words.is_none(), 0.25);
        if empty > 0.0 {
            let mut p = wall.clone();
            p.multiply_opacity(empty);
            let (c, small) = if dark(paper) { (Color32::from_rgb(0xe9, 0xe7, 0xe2), Color32::from_white_alpha(150)) } else { (Color32::from_rgb(0x3b, 0x38, 0x44), Color32::from_black_alpha(140)) };
            let foot = board_art::written(&p, page, mine, c).unwrap_or(page.center().y);
            let line = format!("Draw, type, or drop a picture. It's gone when {} the call.", if mine { "you leave".into() } else { format!("{name} leaves") });
            p.text(pos2(page.center().x, foot + page.height() * 0.035), egui::Align2::CENTER_TOP, line, theme::font((page.width() * 0.016).clamp(12.0, 18.0)), small);
        }
        if !can {
            (self.ui.board.doing, self.ui.board.words) = Default::default();
            self.ui.board.picked.clear();
            self.ledge(ui, page, paper, rgb(on_paper(COLORS[0].0, paper)), None, id);
            let why = if hushed { pyr_engine::whiteboard::HUSHED.to_string() } else { format!("Only {name} can draw on this one") };
            ui.painter().text(bar.center(), egui::Align2::CENTER_CENTER, why, theme::font(13.0), theme::MUTED());
            return asked;
        }
        self.board_pictures(ui, ctx, st, whose, page, acts);
        self.board_hand(ui, ctx, st, me, whose, page, paper, id, &rows, bar, acts);
        asked
    }

    /// What lies on the board's ledge: a pen in the colour I draw in, and an eraser. Picked up with a click (`in_hand`: which
    /// I have already; none where I can't draw).
    fn ledge(&self, ui: &egui::Ui, page: Rect, paper: u8, ink: Color32, in_hand: Option<Tool>, id: egui::Id) -> Option<Tool> {
        let mut taken = None;
        for (what, tool) in [(Lies::Pen, Tool::Pen), (Lies::Eraser, Tool::Rubber)] {
            let r = board_art::lies_at(page, dark(paper), what);
            let mut up = 0.0;
            if let Some(now) = in_hand {
                let id = id.with(("ledge", tool as u8));
                let resp = ui.interact(r.expand2(vec2(4.0, 5.0)), id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                up = ui.ctx().animate_bool_with_time(id, resp.hovered() || now == tool, 0.12) * (r.height() * 0.22).clamp(1.5, 6.0);
                if resp.on_hover_text(tool.name()).clicked() {
                    taken = Some(tool);
                }
            }
            board_art::lie(ui.painter(), page, dark(paper), what, ink, up);
        }
        taken
    }

    /// Pictures dropped or pasted on it, and those made ready since.
    fn board_pictures(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, st: &AppState, whose: SessionId, page: Rect, acts: &mut Vec<Act>) {
        let pointer = ctx.input(|i| i.pointer.latest_pos()).filter(|p| page.contains(*p)).map(|p| part(page, p));
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            ui.painter().rect_filled(page, 0, theme::EMBER().gamma_multiply(0.25));
            ui.painter().rect_stroke(page, 0, Stroke::new(3.0f32, theme::EMBER()), StrokeKind::Inside);
            let b = Rect::from_center_size(page.center(), vec2(300.0, 56.0));
            ui.painter().rect_filled(b, theme::r(12), theme::EMBER());
            ui.painter().text(b.center(), egui::Align2::CENTER_CENTER, "Drop pictures on the board", theme::bold_font(16.0), theme::on_ember());
        }
        for f in ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files)) {
            let bytes = f.bytes.map(|b| b.to_vec()).or_else(|| crate::images::read_files(&[f.path?]).pop().map(|x| x.1));
            match bytes.filter(|b| pyr_proto::control::sniff_image(b).is_some()) {
                Some(b) => bring(ctx, whose, pointer, b),
                None => acts.push(Act::Refused("Only pictures go on a whiteboard.".into())),
            }
        }
        let come: Vec<Brought> = {
            let mut q = BROUGHT.lock().unwrap_or_else(|e| e.into_inner());
            let (now, later) = std::mem::take(&mut *q).into_iter().partition(|b| b.on == whose);
            *q = later;
            now
        };
        for (n, b) in come.into_iter().enumerate() {
            match b.picture {
                Err(e) => acts.push(Act::Refused(e)),
                Ok((bytes, w, h)) => {
                    let Some(me) = st.call.as_ref().map(|c| c.session) else { continue };
                    let (wide, aspect) = (first_size(w, h), (w as f32 / h.max(1) as f32).clamp(0.01, 100.0));
                    // (Several at once: each a little beside the last.)
                    let (x, y) = b.at.unwrap_or((0.5, 0.5));
                    let mid = beside((x + n as f32 * 0.03, y + n as f32 * 0.03), &self.engine.board(whose, |b| b.items().iter().filter_map(|k| middle(&k.item)).collect::<Vec<_>>()).unwrap_or_default());
                    let at = (mid.0 - wide / 2.0, mid.1 - wide / aspect * ASPECT / 2.0);
                    let id = self.engine.board_id(me);
                    self.end_words(whose, acts);
                    acts.push(Act::Board(whose, vec![Do::Step, Do::Picture { id, bytes, at, wide, aspect }]));
                    // (In my hand, to put where it goes.)
                    if n == 0 {
                        self.ui.board.picked.clear();
                    }
                    self.ui.board.picked.push(id);
                    acts.push(Act::Settings(Settings { board_tool: 6, ..st.settings.clone() }));
                }
            }
        }
    }

    /// The words being typed are as they should be.
    fn end_words(&mut self, on: SessionId, acts: &mut Vec<Act>) {
        let Some(w) = self.ui.board.words.take() else { return };
        // (Nothing in them, and they weren't there before: as if they'd never been.)
        if w.sent.is_some() && !w.old && w.text.trim().is_empty() {
            acts.push(Act::Board(on, vec![Do::Drop]));
        }
    }

    /// What I do on the page with the pointer and the keys, and the toolbar.
    #[allow(clippy::too_many_arguments)]
    fn board_hand(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, st: &AppState, me: SessionId, whose: SessionId, page: Rect, paper: u8, id: egui::Id, rows: &[Vec<Vec<(Thing, f32)>>], bar: Rect, acts: &mut Vec<Act>) {
        let engine = self.engine.clone();
        let set = &st.settings;
        let past = COLORS.len() as u8;
        let own = self.ui.board.mix.unwrap_or_else(|| draw::to_hsv(set.board_rgb));
        let mut nib = Nib { rgb: COLORS.get(set.board_color as usize).map_or(set.board_rgb, |c| c.0), size: self.ui.board.size.unwrap_or(set.board_size) };
        if self.ui.board.mix.is_some() && set.board_color >= past {
            nib.rgb = draw::from_hsv(own);
        }
        let tool = Tool::of(set.board_tool, &Tool::BOARD);
        let paper_id = id.with("page");
        let resp = ui.interact(page, paper_id, Sense::click_and_drag());
        let (pressed, down, now_at, shift) = ctx.input(|x| (x.pointer.primary_pressed(), x.pointer.primary_down(), x.pointer.latest_pos(), x.modifiers.shift));
        let mut out: Vec<Do> = Vec::new();

        // What's picked, as it is now (others may have taken some of it off).
        if tool != Tool::Hand {
            self.ui.board.picked.clear();
        }
        let held: Vec<Item> = engine.board(whose, |b| self.ui.board.picked.iter().filter_map(|i| b.get(*i)).map(|k| k.item.clone()).collect()).unwrap_or_default();
        // (One that's only just been put there isn't on the board till this frame's done.)
        let frame = held.iter().map(|i| room(i, page)).reduce(|a, b| a.union(b));
        let corners = frame.map(|f| {
            let f = f.expand(6.0);
            [(f.left_top(), f.right_bottom()), (f.right_top(), f.left_bottom()), (f.right_bottom(), f.left_top()), (f.left_bottom(), f.right_top())]
        });
        let corner_at = |p: Pos2| corners.and_then(|c| c.into_iter().find(|(c, _)| c.distance(p) < 11.0));
        let places = |v: &[Item]| v.iter().map(|i| (i.id, i.at, i.k)).collect::<Vec<_>>();

        // ---- pressed
        let mut words_at = None;
        if let Some(at) = draw::pressed_on(ctx, &resp).filter(|_| !egui::Popup::is_id_open(ctx, id.with("mix"))) {
            self.end_words(whose, acts);
            // (The page has the keys now: what's typed isn't the chat's.)
            resp.request_focus();
            let spot = draw::spot(page, at);
            match tool {
                Tool::Pen => {
                    let line = engine.board_id(me);
                    out.extend([Do::Step, Do::Put { id: line, at: (0.0, 0.0), k: 1.0, body: Body::Line { rgb: nib.rgb, size: nib.size, points: vec![spot] } }]);
                    self.ui.board.doing = Some(Doing::Line { id: line, last: spot, points: 1 });
                }
                Tool::Line | Tool::Arrow | Tool::Box | Tool::Ring => self.ui.board.doing = Some(Doing::Shape { id: engine.board_id(me), from: spot, sent: None }),
                Tool::Text => words_at = Some(at),
                Tool::Rubber => {
                    out.push(Do::Step);
                    self.ui.board.doing = Some(Doing::Rub { last: at });
                }
                Tool::Hand => {
                    let on = engine.board(whose, |b| thing_at(b, page, at)).flatten();
                    self.ui.board.doing = Some(if let Some((corner, fixed)) = corner_at(at) {
                        out.push(Do::Step);
                        Doing::Size { from: corner, fixed, was: places(&held) }
                    } else if let Some(on) = on {
                        let had = self.ui.board.picked.contains(&on);
                        if shift && had {
                            self.ui.board.picked.retain(|i| *i != on);
                        } else if !had {
                            if !shift {
                                self.ui.board.picked.clear();
                            }
                            self.ui.board.picked.push(on);
                        }
                        let now: Vec<Item> = engine.board(whose, |b| self.ui.board.picked.iter().filter_map(|i| b.get(*i)).map(|k| k.item.clone()).collect()).unwrap_or_default();
                        Doing::Move { from: at, was: places(&now), begun: false }
                    } else if frame.is_some_and(|f| held.len() > 1 && f.contains(at)) {
                        Doing::Move { from: at, was: places(&held), begun: false }
                    } else {
                        if !shift {
                            self.ui.board.picked.clear();
                        }
                        Doing::Frame { from: at, had: self.ui.board.picked.clone() }
                    });
                }
            }
        }
        // (Twice on words: to change them.)
        if tool == Tool::Hand && resp.double_clicked() {
            words_at = resp.interact_pointer_pos();
            self.ui.board.doing = None;
        }
        if let Some(at) = words_at {
            let there = engine.board(whose, |b| thing_at(b, page, at).and_then(|i| b.get(i)).map(|k| k.item.clone())).flatten();
            if let Some(Item { id, at, k, body: Body::Words { rgb, size, text }, .. }) = there {
                self.ui.board.words = Some(Writing { id, at, k, sent: Some((text.clone(), rgb, size)), text, rgb, size, old: true });
                self.ui.board.picked.clear();
                out.push(Do::Step);
                ctx.memory_mut(|m| m.request_focus(id_of_words(paper_id)));
            } else if tool == Tool::Text {
                // (The click's the middle of the line's height.)
                let spot = draw::spot(page, at);
                let up = ink::letters(ink::thick(nib.size)) * 0.55;
                self.ui.board.words = Some(Writing { id: engine.board_id(me), at: (spot.0, (spot.1 - up).max(0.0)), k: 1.0, text: String::new(), rgb: nib.rgb, size: nib.size, old: false, sent: None });
            }
        }

        // ---- held, moved, let go
        let mut done = false;
        let mut frame_now = None;
        match &mut self.ui.board.doing {
            Some(Doing::Line { id, last, points }) => {
                let moves: Vec<Pos2> = ctx.input(|x| x.events.iter().filter_map(|e| if let egui::Event::PointerMoved(p) = e { Some(*p) } else { None }).collect());
                let mut new = Vec::new();
                for (n, m) in moves.iter().enumerate().filter(|_| !pressed) {
                    let s = draw::spot(page, *m);
                    let end = !down && n + 1 == moves.len();
                    if ((s.0 - last.0) * ASPECT).hypot(s.1 - last.1) >= APART * if end { 0.2 } else { 1.0 } {
                        new.push(s);
                        *last = s;
                    }
                }
                *points += new.len();
                if !new.is_empty() {
                    let tip = new[new.len() - 1];
                    out.push(Do::More { id: *id, points: new });
                    if *points > LONG {
                        (*id, *points) = (engine.board_id(me), 1);
                        out.push(Do::Put { id: *id, at: (0.0, 0.0), k: 1.0, body: Body::Line { rgb: nib.rgb, size: nib.size, points: vec![tip] } });
                    }
                }
                done = !down;
            }
            Some(Doing::Shape { id, from, sent }) => {
                let to = now_at.unwrap_or(page.min);
                // (Hardly pulled at all: a click, and no shape.)
                let far = at_on(page, *from).distance(to) > 5.0;
                if let Some(shape) = tool.shape().filter(|_| far && *sent != Some((to, shift))) {
                    if sent.replace((to, shift)).is_none() {
                        out.push(Do::Step);
                    }
                    let points = shape.points(*from, draw::spot(page, to), ASPECT, ink::thick(nib.size), shift);
                    out.push(Do::Put { id: *id, at: (0.0, 0.0), k: 1.0, body: Body::Line { rgb: nib.rgb, size: nib.size, points } });
                }
                done = !down;
            }
            Some(Doing::Rub { last }) => {
                if let Some(to) = now_at {
                    let steps = (last.distance(to) / 6.0).ceil().clamp(1.0, 200.0) as usize;
                    let way: Vec<Pos2> = (0..=steps).map(|n| last.lerp(to, n as f32 / steps as f32)).collect();
                    let gone = engine.board(whose, |b| b.items().iter().filter(|k| way.iter().any(|q| hits(&k.item, page, *q, NEAR))).map(|k| k.item.id).collect::<Vec<_>>()).unwrap_or_default();
                    if !gone.is_empty() {
                        out.push(Do::Remove(gone));
                    }
                    *last = to;
                }
                done = !down;
            }
            Some(Doing::Move { from, was, begun }) => {
                if let Some(to) = now_at.filter(|to| *begun || from.distance(*to) > 3.0) {
                    if !std::mem::replace(begun, true) {
                        out.push(Do::Step);
                    }
                    let d = (to - *from) / page.size();
                    // (Never all the way off the page.)
                    if page.expand(40.0).contains(to) {
                        out.push(Do::Place(was.iter().map(|(i, at, k)| (*i, (at.0 + d.x, at.1 + d.y), *k)).collect()));
                    }
                }
                done = !down;
            }
            Some(Doing::Size { from, fixed, was }) => {
                if let Some(to) = now_at {
                    let whole = *from - *fixed;
                    let s = (to - *fixed).dot(whole) / whole.length_sq().max(1.0);
                    out.push(Do::Place(sized(was, part(page, *fixed), s)));
                }
                done = !down;
            }
            Some(Doing::Frame { from, had }) => {
                if let Some(to) = now_at {
                    let r = Rect::from_two_pos(*from, to);
                    frame_now = Some(r);
                    let mut picked = had.clone();
                    if r.width() + r.height() > 6.0 {
                        let more = engine.board(whose, |b| b.items().iter().filter(|k| r.contains(room(&k.item, page).center())).map(|k| k.item.id).collect::<Vec<_>>()).unwrap_or_default();
                        picked.extend(more.into_iter().filter(|i| !had.contains(i)));
                    }
                    self.ui.board.picked = picked;
                }
                done = !down;
            }
            None => {}
        }
        if self.ui.board.doing.is_some() {
            ctx.request_repaint();
        }
        if done {
            self.ui.board.doing = None;
        }

        // ---- words
        let free = ctx.memory(|m| m.focused()).is_none_or(|f| f == paper_id);
        if let Some(w) = self.ui.board.words.as_mut() {
            let (enter, esc) = ctx.input_mut(|x| (!x.modifiers.shift && x.consume_key(Modifiers::NONE, Key::Enter), x.consume_key(Modifiers::NONE, Key::Escape)));
            let begun = w.sent.is_some() && ctx.memory(|m| m.focused()) != Some(paper_id);
            let elsewhere = draw::type_at(ui, ctx, &mut w.text, pyr_proto::whiteboard::words, at_on(page, w.at), letters(w.size, w.k, page), on_paper(w.rgb, paper), page, id_of_words(paper_id), begun);
            let is = (w.text.clone(), w.rgb, w.size);
            if w.sent.as_ref() != Some(&is) {
                if w.sent.is_none() {
                    out.push(Do::Step);
                }
                if !w.text.is_empty() {
                    out.push(Do::Put { id: w.id, at: w.at, k: w.k, body: Body::Words { rgb: w.rgb, size: w.size, text: w.text.clone() } });
                } else if w.sent.as_ref().is_some_and(|s| !s.0.is_empty()) {
                    out.push(Do::Remove(vec![w.id]));
                }
                w.sent = Some(is);
            }
            if esc {
                if w.sent.is_some() {
                    out.push(Do::Drop);
                }
                self.ui.board.words = None;
            } else if enter || elsewhere {
                acts.push(Act::Board(whose, std::mem::take(&mut out)));
                self.end_words(whose, acts);
            }
        }

        // ---- what's picked, and the pointer
        let p = ui.painter().with_clip_rect(page.expand(12.0).intersect(ui.clip_rect()));
        if let Some(f) = frame.filter(|_| tool == Tool::Hand) {
            if held.len() > 1 {
                for i in &held {
                    p.rect_stroke(room(i, page).expand(2.0), 2, Stroke::new(1.0f32, theme::EMBER().gamma_multiply(0.6)), StrokeKind::Outside);
                }
            }
            p.rect_stroke(f.expand(6.0), 2, Stroke::new(1.5f32, theme::EMBER()), StrokeKind::Middle);
            for (c, _) in corners.into_iter().flatten() {
                p.rect_filled(Rect::from_center_size(c, Vec2::splat(9.0)), 2, Color32::WHITE);
                p.rect_stroke(Rect::from_center_size(c, Vec2::splat(9.0)), 2, Stroke::new(1.5f32, theme::EMBER()), StrokeKind::Middle);
            }
        }
        if let Some(r) = frame_now {
            p.rect(r, 2, theme::EMBER().gamma_multiply(0.12), Stroke::new(1.0f32, theme::EMBER()), StrokeKind::Middle);
        }
        if let Some(at) = now_at.filter(|_| resp.hovered() || self.ui.board.doing.is_some()) {
            let ring = |r: f32| {
                p.circle_stroke(at, r + 1.0, Stroke::new(1.0f32, Color32::from_white_alpha(150)));
                p.circle_stroke(at, r, Stroke::new(1.0f32, Color32::from_black_alpha(170)));
            };
            ctx.set_cursor_icon(match tool {
                Tool::Text => CursorIcon::Text,
                Tool::Hand => match corner_at(at) {
                    Some((c, f)) => if (c.x - f.x) * (c.y - f.y) > 0.0 { CursorIcon::ResizeNwSe } else { CursorIcon::ResizeNeSw },
                    None if engine.board(whose, |b| thing_at(b, page, at).is_some()) == Some(true) => CursorIcon::Move,
                    None => CursorIcon::Default,
                },
                _ => CursorIcon::Crosshair,
            });
            let thick = half(nib.size, 1.0, page);
            match tool {
                Tool::Rubber => ring(NEAR + 2.0),
                Tool::Text | Tool::Hand => {}
                _ if thick > 3.0 && self.ui.board.doing.is_none() => ring(thick),
                _ => {}
            }
        }

        // ---- the toolbar, and the keys
        let ink = on_paper(nib.rgb, paper);
        let looks = Bar { tool, colors: &COLORS.map(|(c, n)| (on_paper(c, paper), n)), picked: set.board_color, nib: Nib { rgb: ink, ..nib }, own, high: page.height(), paper: Some(paper_color(paper)) };
        let taken = self.ledge(ui, page, paper, rgb(ink), Some(tool), id);
        let mut pick = draw::toolbar(ui, bar, rows, looks, id).or(taken.map(Pick::Tool));
        // (Whoever has the keys: a V typed in the words that have just been ended is let go of here.)
        let let_go = crate::chat::paste_swallowed(ctx, &mut self.ui.board.v);
        if free && self.ui.board.words.is_none() && pick.is_none() {
            const NUMBERS: [Key; 9] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
            let (key, delete, all, esc) = ctx.input_mut(|x| {
                let key = if x.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || x.consume_key(Modifiers::COMMAND, Key::Y) {
                    Some(Pick::Redo)
                } else if x.consume_key(Modifiers::COMMAND, Key::Z) {
                    Some(Pick::Undo)
                } else if x.consume_key(Modifiers::NONE, Key::OpenBracket) {
                    Some(Pick::Size(nib.size.saturating_sub(20), true))
                } else if x.consume_key(Modifiers::NONE, Key::CloseBracket) {
                    Some(Pick::Size(nib.size.saturating_add(20), true))
                } else {
                    NUMBERS.iter().position(|k| x.consume_key(Modifiers::NONE, *k)).map(|n| Tool::BOARD.get(n).map_or(Pick::Picture, |t| Pick::Tool(*t)))
                };
                (key, x.consume_key(Modifiers::NONE, Key::Delete) || x.consume_key(Modifiers::NONE, Key::Backspace), x.consume_key(Modifiers::COMMAND, Key::A), !self.ui.board.picked.is_empty() && x.consume_key(Modifiers::NONE, Key::Escape))
            });
            pick = key;
            if esc {
                self.ui.board.picked.clear();
            }
            if delete && !self.ui.board.picked.is_empty() {
                out.extend([Do::Step, Do::Remove(std::mem::take(&mut self.ui.board.picked))]);
            }
            if all {
                self.ui.board.picked = engine.board(whose, |b| b.items().iter().map(|k| k.item.id).collect()).unwrap_or_default();
                pick = Some(Pick::Tool(Tool::Hand));
            }
            self.board_paste(ctx, me, whose, page, nib, let_go, &mut out);
        }
        // What's picked is changed with a colour or a size too; and so are words being typed.
        let mut repaint = |ui: &mut BoardUi, c: Option<[u8; 3]>, s: Option<u8>| {
            if let Some(w) = &mut ui.words {
                (w.rgb, w.size) = (c.unwrap_or(w.rgb), s.unwrap_or(w.size));
            }
            let mut step = vec![Do::Step];
            for i in &held {
                let mut body = i.body.clone();
                if let Body::Line { rgb, size, .. } | Body::Words { rgb, size, .. } = &mut body {
                    (*rgb, *size) = (c.unwrap_or(*rgb), s.unwrap_or(*size));
                    step.push(Do::Put { id: i.id, at: i.at, k: i.k, body });
                }
            }
            if step.len() > 1 {
                out.extend(step);
            }
        };
        let mut new = None;
        match pick {
            Some(Pick::Tool(t)) => {
                new = Some(Settings { board_tool: Tool::BOARD.iter().position(|x| *x == t).unwrap_or(0) as u8, ..set.clone() });
            }
            Some(Pick::Color(c)) => {
                repaint(&mut self.ui.board, Some(COLORS.get(c as usize).map_or(set.board_rgb, |c| c.0)), None);
                new = Some(Settings { board_color: c, ..set.clone() });
            }
            Some(Pick::Mix(hsv, settled)) => {
                self.ui.board.mix = Some(hsv);
                if settled {
                    let c = draw::from_hsv(hsv);
                    repaint(&mut self.ui.board, Some(c), None);
                    new = Some(Settings { board_color: past, board_rgb: c, ..set.clone() });
                }
            }
            Some(Pick::Size(n, settled)) => {
                self.ui.board.size = (!settled).then_some(n);
                if settled {
                    repaint(&mut self.ui.board, None, Some(n));
                    new = Some(Settings { board_size: n, ..set.clone() });
                }
            }
            Some(Pick::Picture) => crate::images::pick_async(crate::images::PickFor::Whiteboard(whose), true, ctx),
            Some(Pick::Undo) => out.push(if self.ui.board.words.take().is_some_and(|w| w.sent.is_some()) { Do::Drop } else { Do::Undo }),
            Some(Pick::Redo) => out.push(Do::Redo),
            Some(Pick::Clear | Pick::Stop) | None => {}
        }
        if !out.is_empty() {
            acts.push(Act::Board(whose, out));
        }
        if let Some(s) = new {
            // (Another tool: the words are done.)
            if s.board_tool != set.board_tool {
                self.end_words(whose, acts);
            }
            acts.push(Act::Settings(s));
        }
    }

    /// Ctrl+V: a picture that's been copied, or words. `let_go`: see `PasteKeys::pressed`.
    #[allow(clippy::too_many_arguments)]
    fn board_paste(&mut self, ctx: &egui::Context, me: SessionId, whose: SessionId, page: Rect, nib: Nib, let_go: bool, out: &mut Vec<Do>) {
        let at = ctx.input(|i| i.pointer.latest_pos()).filter(|p| page.contains(*p)).map(|p| part(page, p));
        let text = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None }));
        if let Some(t) = text.map(|t| pyr_proto::whiteboard::words(&ink_text::writable(t.trim()))).filter(|t| !t.is_empty()) {
            let id = self.engine.board_id(me);
            out.extend([Do::Step, Do::Put { id, at: at.unwrap_or((0.3, 0.45)), k: 1.0, body: Body::Words { rgb: nib.rgb, size: nib.size, text: t } }]);
        }
        // (egui says nothing of a picture that's pasted: as in the chat's box.)
        let down = ctx.input(|i| i.modifiers.command) && crate::chat::paste_keys_down();
        if self.ui.board.paste.pressed(down, let_go) {
            bring_copied(ctx, whose, at);
        }
    }

    /// All of it, as a picture on the clipboard.
    fn copy_board(&self, whose: SessionId, paper: u8) {
        let items: Vec<Item> = self.engine.board(whose, |b| b.items().iter().map(|k| k.item.clone()).collect()).unwrap_or_default();
        let e = self.engine.clone();
        let _ = std::thread::Builder::new().name("pyr-board-copy".into()).spawn(move || {
            let pics = items.iter().filter_map(|i| if let Body::Picture { pic, .. } = &i.body { Some((*pic, e.board_picture(*pic).ok()?)) } else { None }).collect();
            let copied = as_picture(&items, paper, &pics).ok_or("it couldn't be made".to_string()).and_then(|img| {
                let mut png = Vec::new();
                img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string())?;
                crate::images::copy_picture("whiteboard.png", &png)
            });
            match copied {
                Ok(()) => e.shared.state.write().toast("Whiteboard copied: paste it anywhere.", false),
                Err(why) => e.shared.state.write().refused(format!("Couldn't copy the whiteboard: {why}")),
            }
            (e.shared.repaint)();
        });
    }
}

fn id_of_words(page: egui::Id) -> egui::Id {
    page.with("words")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: Rect = Rect { min: pos2(100.0, 50.0), max: pos2(1700.0, 950.0) };

    fn item(n: u32, at: (f32, f32), k: f32, body: Body) -> Item {
        Item { id: Id { who: 1, n }, stamp: Default::default(), z: n.into(), at, k, body }
    }
    fn line(points: Vec<(f32, f32)>) -> Body {
        Body::Line { rgb: [0xf0, 0x2d, 0x4b], size: 100, points }
    }

    /// The page, the toolbar and the buttons over it keep clear of each other, whatever room there is.
    #[test]
    fn a_boards_parts_fit() {
        for (w, h) in [(440.0, 290.0), (560.0, 400.0), (700.0, 420.0), (936.0, 490.0), (1300.0, 800.0), (2560.0, 1440.0)] {
            let area = Rect::from_min_size(pos2(20.0, 30.0), vec2(w, h));
            assert!(!too_small(area));
            let (page, bar, rows) = laid(area);
            assert!(area.contains_rect(page) && area.contains_rect(bar) && page.top() >= area.top() + 44.0 && page.bottom() < bar.top(), "{w}x{h}: {page:?} {bar:?}");
            // (Its frame too, clear of the buttons over it and the toolbar under it.)
            let all = board_art::frame(page);
            assert!(area.expand(0.1).contains_rect(all) && all.top() >= area.top() + 43.9 && all.bottom() <= bar.top() - 7.9, "{w}x{h}: {all:?} {bar:?}");
            draw::the_paints_fit(&rows, bar);
            assert!((page.aspect_ratio() - ASPECT).abs() < 0.01 && page.height() > 100.0, "{w}x{h}: {page:?}");
            let (items, _) = draw::laid_out(&rows, bar);
            for (n, (i, r)) in items.iter().enumerate() {
                assert!(bar.contains_rect(*r) && items[..n].iter().all(|(_, o)| !o.shrink(0.1).intersects(*r)), "{w}x{h}: {i:?}");
            }
            assert_eq!(items.len(), 8 + 1 + 7 + 1 + 2);
        }
    }

    #[test]
    fn a_thing_is_where_its_drawn() {
        let i = item(1, (0.1, 0.2), 2.0, line(vec![(0.0, 0.0), (0.2, 0.0)]));
        // (From a tenth across and a fifth down, and twice as long as it was drawn.)
        assert!(hits(&i, PAGE, at_on(PAGE, (0.3, 0.2)), 2.0) && !hits(&i, PAGE, at_on(PAGE, (0.3, 0.25)), 2.0));
        assert!(!hits(&i, PAGE, at_on(PAGE, (0.05, 0.2)), 2.0));
        let r = room(&i, PAGE);
        assert!((r.width() - 640.0 - 2.0 * half(100, 2.0, PAGE)).abs() < 0.1, "{r:?}");
        let pic = item(2, (0.5, 0.5), 1.0, Body::Picture { pic: [0; 8], wide: 0.25, aspect: 2.0 });
        assert_eq!(room(&pic, PAGE), Rect::from_min_size(pos2(900.0, 500.0), vec2(400.0, 200.0)));
        assert!(hits(&pic, PAGE, pos2(1000.0, 600.0), 0.0));
        // A picture's no bigger at first than it is, and never most of the page.
        assert!(first_size(64, 64) < 0.06 && first_size(1280, 720) == 0.42);
        assert!(first_size(200, 1280) / (200.0 / 1280.0) * ASPECT <= 0.63);
    }

    /// Made bigger by a corner, what's across from it stays, and so does how things are to each other.
    #[test]
    fn made_bigger_the_far_corner_stays() {
        let was = [(Id { who: 1, n: 1 }, (0.2, 0.2), 1.0), (Id { who: 1, n: 2 }, (0.4, 0.6), 0.5)];
        let now = sized(&was, (0.2, 0.2), 2.0);
        assert_eq!((now[0].1, now[0].2, now[1].2), ((0.2, 0.2), 2.0, 1.0));
        assert!((now[1].1.0 - 0.6).abs() < 1e-5 && (now[1].1.1 - 1.0).abs() < 1e-5);
        // (Pulled past the corner: small, never inside out.)
        for s in [-3.0, 0.0, 1e9] {
            let r = sized(&was, (0.2, 0.2), s);
            assert!(r.iter().all(|x| x.2 >= LEAST * 0.999 && x.2 <= MOST * 1.001 && x.1.0.is_finite()), "{r:?}");
        }
    }

    /// Ctrl+V, and again, and again: a picture each time, whichever way it's seen.
    #[test]
    fn every_paste_brings_a_picture() {
        // The keys themselves are seen, held for a few frames (and on X11 the V let go of as well).
        for x11 in [false, true] {
            let mut k = PasteKeys::default();
            let mut came = 0;
            for _ in 0..3 {
                for f in 0..6 {
                    came += k.pressed(f < 4, x11 && f == 4) as u32;
                }
            }
            assert_eq!(came, 3);
        }
        // Nobody can be asked what's held (Wayland): once it's let go of.
        let mut k = PasteKeys::default();
        assert_eq!((0..12).filter(|f| k.pressed(false, f % 4 == 3)).count(), 3);
    }

    /// A V let go of is a paste only with Ctrl: held then, or a moment before. Typed in the words that Enter has just ended, or in
    /// another program, it isn't: what was copied last isn't shown to everyone in the call by itself.
    #[test]
    fn a_v_thats_typed_is_no_paste() {
        let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        let v = |pressed: bool, modifiers: egui::Modifiers| egui::Event::Key { key: egui::Key::V, physical_key: None, pressed, repeat: false, modifiers };
        // Each frame: when, whether Ctrl's held at the end of it, and what came. Whether any of them says it's a paste.
        let says = |frames: &[(f64, bool, Vec<egui::Event>)]| {
            let (ctx, mut k) = (egui::Context::default(), crate::chat::VKey::default());
            let mut said = 0;
            for (time, held, events) in frames {
                let modifiers = if *held { ctrl } else { Default::default() };
                let _ = ctx.run(egui::RawInput { time: Some(*time), events: events.clone(), modifiers, ..Default::default() }, |ctx| said += crate::chat::paste_swallowed(ctx, &mut k) as u32);
            }
            said
        };
        let none = Default::default();
        // Typed here, or pressed where it wasn't seen.
        assert_eq!(says(&[(1.0, false, vec![v(true, none)]), (1.1, false, vec![v(false, none)])]), 0);
        assert_eq!(says(&[(1.0, false, vec![]), (1.1, false, vec![v(false, none)])]), 0);
        // Ctrl+V: V let go of first, Ctrl first, both at once between two frames; and again after each.
        assert_eq!(says(&[(1.0, true, vec![]), (1.1, true, vec![v(false, ctrl)]), (1.2, false, vec![])]), 1);
        assert_eq!(says(&[(1.0, true, vec![]), (1.1, false, vec![]), (1.15, false, vec![v(false, none)])]), 1);
        assert_eq!(says(&[(1.0, false, vec![v(false, ctrl)]), (1.5, false, vec![v(false, ctrl)])]), 2);
        // Long after Ctrl; and a V that's been seen pressed is a letter, whatever's held as it's let go of.
        assert_eq!(says(&[(1.0, true, vec![]), (3.0, false, vec![v(false, none)])]), 0);
        assert_eq!(says(&[(1.0, false, vec![v(true, none)]), (1.1, true, vec![v(false, ctrl)])]), 0);
    }

    /// Pasted again with the pointer where it was: beside the first, not over it; and never off the page.
    #[test]
    fn two_pictures_are_two_to_be_seen() {
        for at in [(0.5, 0.5), (0.1, 0.9), (0.97, 0.03)] {
            let mut there = vec![(0.3, 0.3)];
            for n in 0..8 {
                let m = beside(at, &there);
                assert!(there.iter().all(|t| (t.0 - m.0).abs() > 0.012 || (t.1 - m.1).abs() > 0.012), "{n}: {m:?}");
                assert!((0.0..=1.0).contains(&m.0) && (0.0..=1.0).contains(&m.1), "{m:?}");
                there.push(m);
            }
        }
        let i = Item { id: Id { who: 1, n: 1 }, stamp: Default::default(), z: 0, at: (0.2, 0.3), k: 0.5, body: Body::Picture { pic: [0; 8], wide: 0.4, aspect: 2.0 } };
        let m = middle(&i).unwrap();
        assert!((m.0 - 0.3).abs() < 1e-6 && (m.1 - (0.3 + 0.5 * 0.2 * ASPECT / 2.0)).abs() < 1e-6, "{m:?}");
    }

    #[test]
    fn whoever_cant_see_it_is_named() {
        let n = |all: &[&str]| cant_see(&all.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(n(&[]), None);
        assert_eq!(n(&["Mara"]).unwrap(), "Mara needs a newer Pyr to see it");
        assert_eq!(n(&["Mara", "Theo"]).unwrap(), "Mara and Theo need a newer Pyr to see it");
        assert_eq!(n(&["Mara", "Theo", "Juno", "Kit"]).unwrap(), "Mara and 3 others need a newer Pyr to see it");
    }

    /// With no board to be seen for a few frames its pictures go; while there's one they stay.
    #[test]
    fn a_board_thats_closed_lets_its_pictures_go() {
        let mut b = BoardUi::default();
        let ctx = egui::Context::default();
        let tex = ctx.load_texture("x", egui::ColorImage::filled([4, 4], Color32::RED), Default::default());
        let old = b.read.clone();
        b.pics.insert([1; 8], Some(tex));
        for pass in [100, 101, 102] {
            b.painted = pass;
            b.rest(pass);
            b.rest(pass + 1);
        }
        assert_eq!(b.pics.len(), 1);
        b.rest(105);
        assert!(b.pics.is_empty() && !Arc::ptr_eq(&b.read, &old), "one that's only just been read goes too");
        b.rest(106);
    }

    #[test]
    fn ink_reads_on_any_paper() {
        let light = |c: [u8; 3]| c.iter().map(|x| *x as i32).sum::<i32>() / 3;
        for paper in 0..PAPERS {
            let c = paper_color(paper);
            for (ink, name) in COLORS.into_iter().chain([([255, 255, 255], "white"), ([0, 0, 0], "black")]) {
                let far = (0..3).map(|n| (on_paper(ink, paper)[n] as i32 - [c.r(), c.g(), c.b()][n] as i32).abs()).max().unwrap();
                assert!(far > 100, "{name} on {paper}");
            }
        }
        assert!(light(on_paper(COLORS[0].0, 0)) < 40 && light(on_paper(COLORS[0].0, 2)) > 220);
    }

    /// Copied as a picture it has everything on it, where it was. (`PYR_BOARD_PNG`: kept there, to look at.)
    #[test]
    fn a_board_as_a_picture() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(80, 40, image::Rgba([10, 200, 90, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let (bytes, w, h) = made_ready(&png).unwrap();
        assert_eq!((w, h), (80, 40));
        let ring = ink::Shape::Ring.points((0.6, 0.1), (0.8, 0.4), ASPECT, 0.01, false);
        let items = [
            item(1, (0.0, 0.0), 1.0, line(vec![(0.1, 0.1), (0.3, 0.1)])),
            item(2, (0.05, 0.3), 1.0, line(ring)),
            item(3, (0.1, 0.5), 1.5, Body::Words { rgb: COLORS[0].0, size: 120, text: "Hello\nthere".into() }),
            item(4, (0.6, 0.6), 1.0, Body::Picture { pic: [7; 8], wide: 0.25, aspect: 2.0 }),
        ];
        for paper in [1, 3] {
            let img = as_picture(&items, paper, &[([7; 8], bytes.clone())].into()).unwrap();
            if let Ok(to) = std::env::var("PYR_BOARD_PNG") {
                img.save(format!("{to}-{paper}.png")).unwrap();
            }
            let at = |x: f32, y: f32| { let p = img.get_pixel((x * 1920.0) as u32, (y * 1080.0) as u32); [p[0], p[1], p[2]] };
            let c = paper_color(paper);
            assert_eq!((at(0.2, 0.1), at(0.5, 0.9)), ([0xf0, 0x2d, 0x4b], [c.r(), c.g(), c.b()]));
            assert_eq!(at(0.7, 0.7), [10, 200, 90]);
            let r = room(&items[2], Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0)));
            let ink = on_paper(COLORS[0].0, paper);
            let inked = img.enumerate_pixels().filter(|(x, y, p)| r.contains(pos2(*x as f32, *y as f32)) && p.0[..3] == ink).count();
            assert!(inked > 2000, "{inked}");
        }
    }
}
