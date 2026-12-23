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

use std::time::Instant;

use eframe::egui::{self, Color32, CursorIcon, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_engine::ink;
use pyr_engine::state::{AppState, ServerView, VideoKey};
use pyr_proto::control::{SCREEN_DRAW_FEATURE, SessionId};
use pyr_proto::media::track;

use crate::app::{Act, PyrApp};
use crate::{icons, theme};

/// The toolbar: how big, and its colours' and thicknesses' boxes.
const BAR: Vec2 = vec2(342.0, 44.0);
const SWATCH: f32 = 30.0;
const WIDTH_BOX: f32 = 34.0;
/// How long a drawer's name stays by what they drew, after the pen's up.
const NAME_STAYS: f32 = 1.2;
/// How long I'm shown waiting for an answer, after asking to draw (their card lasts as long).
pub(crate) const ASK_LASTS: f32 = 60.0;

pub(crate) fn pen_color(i: u8) -> Color32 {
    let [r, g, b] = ink::COLORS[(i as usize).min(ink::COLORS.len() - 1)].0;
    Color32::from_rgb(r, g, b)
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
fn spot(img: Rect, at: Pos2) -> (f32, f32) {
    let v = at - img.min;
    ((v.x / img.width().max(1.0)).clamp(0.0, 1.0), (v.y / img.height().max(1.0)).clamp(0.0, 1.0))
}

/// Where a line needs a dot to be round: its ends, and where it turns sharply (a line's corners
/// are cut flat otherwise).
fn round_at(p: &[Pos2]) -> Vec<Pos2> {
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

/// A line's points on the picture at one size, kept while it doesn't change (smoothing every line
/// every frame is what would cost, on a busy share).
#[derive(Default)]
pub struct PathCache(std::collections::HashMap<(SessionId, SessionId, u16), (usize, [u32; 2], Vec<Pos2>)>);

impl PathCache {
    fn points(&mut self, on: SessionId, l: &ink::Line, size: Vec2) -> Vec<Pos2> {
        let key = (on, l.from, l.id);
        let is = (l.points.len(), [size.x.to_bits(), size.y.to_bits()]);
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

/// A line (its points from the picture's top left corner, at `origin`), its dark edge first.
fn paint_line(p: &Painter, points: &[Pos2], origin: Pos2, half: f32, edge: f32, color: Color32) {
    let pts: Vec<Pos2> = points.iter().map(|q| origin + q.to_vec2()).collect();
    let dots = round_at(&pts);
    let [r, g, b] = ink::EDGE_COLOR;
    for (half, color) in [(half + edge, Color32::from_rgb(r, g, b)), (half, color)] {
        if pts.len() > 1 {
            p.add(Shape::line(pts.clone(), Stroke::new(half * 2.0, color)));
        }
        for q in &dots {
            p.circle_filled(*q, half, color);
        }
    }
}

/// The toolbar's rect in `area` (the tile, or the whole screen: `full`), over the picture's foot; on a
/// narrow one, above the name and the buttons there (the zoom's too, 0.16.24).
pub(crate) fn bar_rect(area: Rect, full: bool) -> Rect {
    let (narrow, up) = if full { (980.0, 66.0) } else { (870.0, 52.0) };
    let lift = if area.width() < narrow { up } else { 10.0 };
    let w = BAR.x.min(area.width() - 16.0);
    let r = Rect::from_center_size(pos2(area.center().x, area.bottom() - lift - BAR.y / 2.0), vec2(w, BAR.y));
    r.translate(vec2(0.0, (area.top() + 8.0 - r.top()).max(0.0)))
}

/// Which colour or thickness is picked, or `None` to put the pen down.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pick {
    Color(u8),
    Width(u8),
    Stop,
}

/// The toolbar: five colours, three thicknesses, and an end to it. What was clicked.
fn toolbar(ui: &mut egui::Ui, area: Rect, full: bool, color: u8, width: u8, id: egui::Id) -> Option<Pick> {
    let r = bar_rect(area, full);
    let p = ui.painter().clone();
    p.rect_filled(r, crate::theme::r(22), Color32::from_black_alpha(200));
    p.rect_stroke(r, crate::theme::r(22), Stroke::new(1.0f32, theme::LINE()), StrokeKind::Inside);
    // (The box takes the pointer: no drawing under the toolbar.)
    ui.interact(r, id.with("bar"), Sense::click_and_drag());
    let mut picked = None;
    let mut x = r.left() + 12.0;
    let mid = r.center().y;
    for (i, (_, name)) in ink::COLORS.iter().enumerate() {
        let b = Rect::from_center_size(pos2(x + SWATCH / 2.0, mid), Vec2::splat(SWATCH));
        let resp = ui.interact(b, id.with(("color", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(*name);
        let on = color as usize == i;
        let c = pen_color(i as u8);
        if on {
            p.circle_stroke(b.center(), 13.0, Stroke::new(2.0f32, Color32::WHITE));
        } else if resp.hovered() {
            p.circle_stroke(b.center(), 12.0, Stroke::new(1.0f32, Color32::from_white_alpha(120)));
        }
        p.circle_filled(b.center(), if on { 10.0 } else { 9.0 }, c);
        if resp.clicked() {
            picked = Some(Pick::Color(i as u8));
        }
        x += SWATCH;
    }
    let divider = |x: f32| p.line_segment([pos2(x, mid - 11.0), pos2(x, mid + 11.0)], Stroke::new(1.0f32, Color32::from_white_alpha(40)));
    x += 8.0;
    divider(x);
    x += 8.0;
    for (i, (_, name)) in ink::WIDTHS.iter().enumerate() {
        let b = Rect::from_center_size(pos2(x + WIDTH_BOX / 2.0, mid), Vec2::splat(WIDTH_BOX - 4.0));
        let resp = ui.interact(b, id.with(("width", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(format!("{name} line"));
        let on = width as usize == i;
        if on || resp.hovered() {
            p.rect_filled(b, crate::theme::r(8), Color32::from_white_alpha(if on { 46 } else { 22 }));
        }
        // (Each as thick as it looks, in the colour it draws in.)
        p.circle_filled(b.center(), [2.5, 5.0, 8.5][i.min(2)], pen_color(color));
        if resp.clicked() {
            picked = Some(Pick::Width(i as u8));
        }
        x += WIDTH_BOX;
    }
    x += 8.0;
    divider(x);
    x += 8.0;
    let b = Rect::from_center_size(pos2(x + 15.0, mid), Vec2::splat(26.0));
    let resp = ui.interact(b, id.with("stop"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Stop drawing (Esc)");
    if resp.hovered() {
        p.rect_filled(b, crate::theme::r(8), Color32::from_white_alpha(28));
    }
    icons::close(&p, b.shrink(7.0), theme::TEXT());
    if resp.clicked() {
        picked = Some(Pick::Stop);
    }
    picked
}

/// A pencil, writing: what the pen's buttons show (`ink`: the line it's drawn).
fn pen_icon(p: &Painter, r: Rect, c: Color32, line: Color32) {
    let s = r.width();
    let at = |x: f32, y: f32| pos2(r.left() + x * s, r.top() + y * s);
    // Its body, lying across, and its point.
    let (a, b) = (at(0.33, 0.62), at(0.80, 0.15));
    let along = (b - a).normalized();
    let side = along.rot90() * s * 0.105;
    p.add(Shape::convex_polygon(vec![a + side, b + side, b - side, a - side], c, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![a + side, a - side, a - along * s * 0.22], c.gamma_multiply(0.75), Stroke::NONE));
    p.line_segment([b - along * s * 0.10 + side, b - along * s * 0.10 - side], Stroke::new((s * 0.05).max(1.0), Color32::from_black_alpha(140)));
    // What it's writing: a wave under it.
    let wave: Vec<Pos2> = (0..=10).map(|i| { let t = i as f32 / 10.0; at(0.10 + t * 0.62, 0.88 + (t * std::f32::consts::TAU * 1.5).sin() * 0.05) }).collect();
    p.add(Shape::line(wave, Stroke::new((s * 0.08).max(1.5), line)));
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
    pen_icon(p, b.shrink(b.width() * 0.2), c, line);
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
}

impl PyrApp {
    /// The drawings on a share, over its picture, and drawing on it: the pen button and, with the
    /// pen, the toolbar and the drawing itself (or, on my own, the switch for whether people may).
    /// True while the pen has the picture: a click there draws.
    pub(crate) fn share_ink(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, st: &AppState, i: ShareInk, acts: &mut Vec<Act>) -> bool {
        let id = ui.id().with(("ink", i.key.session, i.full));
        self.paint_drawings(ui, ctx, st, i.key.session, i.img, i.area);
        let size = if i.full { 42.0 } else { 34.0 };
        let button_at = if i.full {
            Rect::from_min_size(i.area.right_bottom() + vec2(-108.0, -58.0), Vec2::splat(size))
        } else {
            Rect::from_min_size(i.area.right_bottom() + vec2(-84.0, -44.0), Vec2::splat(size))
        };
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
        let asked = waiting(i.key, self.ui.asked_draw, server.and_then(|s| s.draw_no), Instant::now());
        if may == MayDraw::Yes && asked {
            // (I asked, and they let me: the pen's in my hand.)
            self.ui.asked_draw = None;
            self.ui.pen = Some(i.key);
        }
        let can = may == MayDraw::Yes;
        let mut pen = self.ui.pen == Some(i.key);
        if pen && !can {
            // (Its sharer took it back, or it ended.)
            self.ui.pen = None;
            pen = false;
        }
        if may == MayDraw::Ask && (i.pointer || asked) {
            let who = server.and_then(|s| s.voice.get(&i.key.session).map(|p| s.member_name(&p.user_id))).unwrap_or_default();
            let (look, tip) = if asked { (Look::Waiting, format!("Waiting for {who} to say yes")) } else { (Look::Ask, format!("Ask {who} to let you draw on their screen")) };
            if button(ui, button_at, id.with("ask"), look, pen_color(st.settings.pen_color), &tip).clicked() && !asked {
                self.ui.asked_draw = Some((i.key, Instant::now()));
                acts.push(Act::AskDraw(i.key.session));
            }
        }
        let look = if pen { Look::On } else { Look::Plain };
        if can && (i.pointer || pen) && button(ui, button_at, id.with("pen"), look, pen_color(st.settings.pen_color), if pen { "Stop drawing (Esc)" } else { "Draw on their screen" }).clicked() {
            pen = !pen;
            self.ui.pen = pen.then_some(i.key);
        }
        if pen && ctx.input_mut(|x| x.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.ui.pen = None;
            pen = false;
        }
        if !pen {
            if self.ui.pen_down == Some(i.key) {
                self.ui.pen_down = None;
                acts.push(Act::DrawEnd);
            }
            return false;
        }
        // The picture takes the pointer: pressed on it, it draws.
        let resp = ui.interact(i.img.intersect(i.area), id.with("paper"), Sense::click_and_drag());
        let pressed = ctx.input(|x| x.pointer.primary_pressed());
        if pressed && resp.is_pointer_button_down_on() {
            if let Some(at) = ctx.input(|x| x.pointer.press_origin()) {
                self.ui.pen_down = Some(i.key);
                acts.push(Act::DrawStart { on: i.key.session, color: st.settings.pen_color, width: st.settings.pen_width, at: spot(i.img, at) });
            }
        }
        if self.ui.pen_down == Some(i.key) {
            // (Every place the pointer went since the last frame, not only where it is now: a
            // quick line stays round.)
            let (moves, down) = ctx.input(|x| {
                let m: Vec<Pos2> = x.events.iter().filter_map(|e| if let egui::Event::PointerMoved(p) = e { Some(*p) } else { None }).collect();
                (m, x.pointer.primary_down())
            });
            if !moves.is_empty() && !pressed {
                acts.push(Act::DrawTo(moves.into_iter().map(|p| spot(i.img, p)).collect()));
            }
            if !down {
                self.ui.pen_down = None;
                acts.push(Act::DrawEnd);
            }
            ctx.request_repaint();
        }
        if resp.hovered() {
            ctx.set_cursor_icon(CursorIcon::Crosshair);
            // (How thick it draws, round the pointer.)
            if let Some(at) = ctx.input(|x| x.pointer.latest_pos()) {
                let half = ink::WIDTHS[(st.settings.pen_width as usize).min(ink::WIDTHS.len() - 1)].0 * i.img.height() / 2.0;
                if half > 3.0 && self.ui.pen_down.is_none() {
                    ui.painter().circle_stroke(at, half + 1.0, Stroke::new(1.0f32, Color32::from_black_alpha(140)));
                    ui.painter().circle_stroke(at, half, Stroke::new(1.0f32, Color32::from_white_alpha(210)));
                }
            }
        }
        // (Out of the way while a line's being drawn: nothing's hidden under it.)
        if self.ui.pen_down == Some(i.key) {
            return true;
        }
        match toolbar(ui, i.area, i.full, st.settings.pen_color, st.settings.pen_width, id) {
            Some(Pick::Color(c)) => acts.push(Act::Settings(pyr_engine::config::Settings { pen_color: c, ..st.settings.clone() })),
            Some(Pick::Width(w)) => acts.push(Act::Settings(pyr_engine::config::Settings { pen_width: w, ..st.settings.clone() })),
            Some(Pick::Stop) => self.ui.pen = None,
            None => {}
        }
        true
    }

    /// The lines drawn on `on`'s share, over its picture at `img` (what of it is in `area`), and who's
    /// drawing.
    fn paint_drawings(&mut self, ui: &egui::Ui, ctx: &egui::Context, st: &AppState, on: SessionId, img: Rect, area: Rect) {
        let shows = img.intersect(area);
        let p = ui.painter().with_clip_rect(shows.intersect(ui.clip_rect()));
        let now = Instant::now();
        let mut thinning = false;
        // (Each drawer's last line, for their name by it while they draw.)
        let mut drawing: Vec<(SessionId, Pos2, Color32)> = Vec::new();
        let mut seen = Vec::new();
        let cache = &mut self.ui.ink_paths;
        let any = self.engine.each_line(on, |l, k| {
            seen.push((l.from, l.id));
            let (half, edge) = ink::thickness(l, k, img.height());
            paint_line(&p, &cache.points(on, l, img.size()), img.min, half, edge, pen_color(l.color));
            thinning |= k < 1.0;
            if !l.done || now.saturating_duration_since(l.at).as_secs_f32() < NAME_STAYS {
                drawing.retain(|(f, ..)| *f != l.from);
                if let Some(&(x, y)) = l.points.last() {
                    drawing.push((l.from, img.min + vec2(x * img.width(), y * img.height()), pen_color(l.color)));
                }
            }
        });
        self.ui.ink_paths.keep(on, &seen);
        let my = st.call.as_ref().map(|c| c.session);
        let server = st.call.as_ref().and_then(|c| st.server(&c.server_key));
        for (from, at, c) in drawing.into_iter().filter(|(f, ..)| Some(*f) != my) {
            // (Drawing where I'm not looking, gone in: their name isn't by it.)
            if !shows.expand(24.0).contains(at) {
                continue;
            }
            let Some(name) = server.and_then(|s| s.voice.get(&from).map(|v| s.member_name(&v.user_id))) else { continue };
            let g = p.layout_no_wrap(name, theme::bold_font(12.0), Color32::WHITE);
            let r = Rect::from_min_size(at + vec2(12.0, -30.0), g.size() + vec2(14.0, 6.0));
            let r = r.translate(vec2((shows.right() - 6.0 - r.right()).min(0.0), (shows.top() + 6.0 - r.top()).max(0.0)));
            p.rect_filled(r, crate::theme::r(6), Color32::from_black_alpha(170));
            p.rect_stroke(r, crate::theme::r(6), Stroke::new(1.5f32, c), StrokeKind::Inside);
            p.galley(r.min + vec2(7.0, 3.0), g, Color32::WHITE);
        }
        if thinning {
            ctx.request_repaint();
        } else if any {
            // (So they start to go on time, even on a still picture.)
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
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
        for (w, h) in [(360.0, 220.0), (480.0, 270.0), (640.0, 360.0), (900.0, 500.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            let area = Rect::from_min_size(pos2(20.0, 20.0), vec2(w, h));
            let bar = bar_rect(area, false);
            assert!(area.contains_rect(bar), "{w}x{h}: {bar:?}");
            let name = Rect::from_min_size(area.left_bottom() + vec2(10.0, -34.0), vec2(160.0, 24.0));
            let buttons = Rect::from_min_max(area.right_bottom() + vec2(-84.0, -44.0), area.right_bottom() + vec2(-10.0, -10.0));
            assert!(!bar.intersects(name) && !bar.intersects(buttons), "{w}x{h}: {bar:?} on {name:?} or {buttons:?}");
            // (Everything on it fits: the boxes laid out from the left.)
            let used = 12.0 + SWATCH * ink::COLORS.len() as f32 + 16.0 + WIDTH_BOX * ink::WIDTHS.len() as f32 + 16.0 + 30.0 + 12.0;
            assert!(used <= bar.width() + 0.5, "{w}x{h}: {used} wide in {}", bar.width());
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

    #[test]
    fn a_sharp_corner_is_made_round_and_a_gentle_curve_isnt() {
        let corner = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0)];
        assert_eq!(round_at(&corner).len(), 3, "its ends and the corner");
        let curve: Vec<Pos2> = (0..40).map(|i| { let a = i as f32 * 0.05; pos2(100.0 * a.cos(), 100.0 * a.sin()) }).collect();
        assert_eq!(round_at(&curve).len(), 2, "its ends only");
        assert_eq!(round_at(&[pos2(1.0, 1.0)]).len(), 1, "a dot");
    }
}
