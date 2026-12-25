//! Films sent in a conversation, played right there (0.16.25, Blue, with a picture of an .mp4 that was only
//! a card with Save on it: "make it so I can see the .mp4").
//!
//! A film shows its first picture with a play button over it, and its name, its size and Save under it, as
//! any file has. Played, it has a bar to go to any part of it, how loud it is, and full screen. One plays at
//! a time, and one that's scrolled away, or left for another conversation, waits where it was.
//!
//! What plays it is the engine's (`pyr_engine::clip`). One that can't be played is a file's card as before,
//! with a line on why.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, CornerRadius, Key, Modifiers, Rect, Sense, Stroke, Vec2, pos2, vec2};
use pyr_engine::Engine;
use pyr_engine::clip::{Player, Sent, Shape, State, Trouble, mp4};
use pyr_engine::state::{AppState, ServerView};
use pyr_proto::control::Attachment;

use crate::app::{Act, PyrApp};
use crate::{icons, theme};

/// As big as a film's picture gets in the chat.
const MOST: Vec2 = vec2(480.0, 360.0);
/// The narrowest it goes in: its bar has to fit.
const LEAST: f32 = 300.0;
/// Its name and Save, under it.
const FOOT: f32 = 50.0;
/// Its bar goes this long after the pointer's last move, while it plays.
const LINGER: f32 = 2.2;

/// The films that are open, by their files' ids.
#[derive(Default)]
pub struct Films {
    open: HashMap<String, Film>,
    /// Those that can't be played, and why.
    cant: HashMap<String, String>,
    /// The one filling the screen: its server, and the file.
    full: Option<(String, Attachment)>,
    full_on: bool,
    pub(crate) muted: bool,
    /// How loud, while it's being turned (then it's in the settings).
    pub(crate) turning: Option<f32>,
}

/// What came of looking into a film.
type Found = Arc<Mutex<Option<Result<Arc<mp4::Film>, Trouble>>>>;

struct Film {
    sent: Arc<Sent>,
    film: Option<Arc<mp4::Film>>,
    /// Being looked into.
    asked: Option<Found>,
    /// Play was pressed before it could.
    wanted: bool,
    player: Option<Player>,
    /// Where it is while it has no player.
    at: i64,
    /// Held by its bar: where, and whether it goes on when it's let go.
    held: Option<(i64, bool)>,
    /// When it was last on the screen: the pass, and the time.
    pass: u64,
    drawn: Instant,
}

impl Films {
    /// Whether one fills the screen.
    pub fn covering(&self) -> bool {
        self.full.is_some()
    }

    /// The one that fills the screen goes back to its conversation.
    pub fn leave(&mut self) {
        self.full = None;
    }

    /// Something else plays: the one that's playing waits, and one that was to play as soon as it could
    /// doesn't any more. (`but`: that something, when it's a film itself.)
    pub fn quiet(&mut self, engine: &Engine, but: Option<&str>) {
        engine.quiet_songs();
        for (_, f) in self.open.iter_mut().filter(|(id, _)| but != Some(id.as_str())) {
            if let Some(p) = f.player.as_ref().filter(|p| p.playing()) {
                p.play(false);
            }
            f.unwanted(engine);
        }
    }
}

/// One plays at a time: whether everything else waits now, for a film that was `pressed`, or that `starts` by
/// itself (it was waited for, till all of it was read). It `plays`, or `waits` to.
fn takes_over(pressed: bool, starts: bool, plays: bool, waits: bool) -> bool {
    (plays && (pressed || starts)) || (waits && pressed)
}

/// "0:07", "12:30", "1:02:03".
pub fn clock(us: i64) -> String {
    let s = us.max(0) / 1_000_000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// How big a film that's `w` by `h` shows in `room` across, and the box it goes in.
fn boxed(w: f32, h: f32, room: f32) -> (Vec2, Vec2) {
    // (Not known yet: the commonest shape there is, as big as it goes.)
    let (w, h) = if w > 0.0 && h > 0.0 { (w, h) } else { (1600.0, 900.0) };
    let most = vec2(MOST.x.min(room.max(160.0)), MOST.y);
    // (Little ones aren't blown up, but to the narrowest there is.)
    let k = (most.x / w).min(most.y / h).min((LEAST / w).max(1.0));
    let pic = vec2(w * k, h * k).round().max(vec2(16.0, 16.0));
    (pic, vec2(pic.x.max(LEAST.min(most.x)), pic.y))
}

/// A film's picture in `r`, turned as it says. (`round`: the box's corners.)
fn paint(p: &egui::Painter, r: Rect, tex: egui::TextureId, turn: u8, round: CornerRadius) {
    if turn == 0 {
        p.add(egui::epaint::RectShape::filled(r, round, Color32::WHITE).with_texture(tex, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
        return;
    }
    // Which corner of the picture as it's stored goes to each corner here: top left, top right, bottom
    // right, bottom left.
    let uv = match turn {
        1 => [(0.0, 1.0), (0.0, 0.0), (1.0, 0.0), (1.0, 1.0)],
        2 => [(1.0, 1.0), (0.0, 1.0), (0.0, 0.0), (1.0, 0.0)],
        _ => [(1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)],
    };
    let mut m = egui::Mesh::with_texture(tex);
    for (c, (u, v)) in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].into_iter().zip(uv) {
        m.vertices.push(egui::epaint::Vertex { pos: c, uv: pos2(u, v), color: Color32::WHITE });
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}

/// Whether what fills the screen is being left: Escape, or F. (The key's taken: ask only while something does.
/// 0.16.25 asked in every frame, film or not, so Escape closed nothing else in Pyr; it was caught before it went
/// out.)
pub fn leaves(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape) || i.consume_key(Modifiers::NONE, Key::F))
}

/// The shade behind a film's bar: darker towards its bottom.
fn shade(p: &egui::Painter, r: Rect, how: f32) {
    let dark = Color32::from_black_alpha((190.0 * how) as u8);
    let mut m = egui::Mesh::default();
    for (c, col) in [(r.left_top(), Color32::TRANSPARENT), (r.right_top(), Color32::TRANSPARENT), (r.right_bottom(), dark), (r.left_bottom(), dark)] {
        m.colored_vertex(c, col);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}

pub fn play_sign(p: &egui::Painter, c: egui::Pos2, s: f32, ink: Color32) {
    p.add(egui::Shape::convex_polygon(vec![c + vec2(-0.72 * s, -s), c + vec2(s, 0.0), c + vec2(-0.72 * s, s)], ink, Stroke::NONE));
}

pub fn pause_sign(p: &egui::Painter, c: egui::Pos2, s: f32, ink: Color32) {
    for x in [-0.55, 0.55] {
        p.rect_filled(Rect::from_center_size(c + vec2(x * s, 0.0), vec2(0.5 * s, 1.8 * s)), 1.0, ink);
    }
}

/// An arrow going round to its start: play it again.
fn again_sign(p: &egui::Painter, c: egui::Pos2, s: f32, ink: Color32) {
    let at = |a: f32| c + s * egui::Vec2::angled(a);
    let (from, to) = (-1.0f32, 4.0f32);
    p.add(egui::Shape::line((0..=24).map(|i| at(from + (to - from) * i as f32 / 24.0)).collect(), Stroke::new(s * 0.24, ink)));
    let tip = at(from);
    p.add(egui::Shape::convex_polygon(vec![tip + vec2(-0.62 * s, -0.12 * s), tip + vec2(0.16 * s, -0.62 * s), tip + vec2(0.24 * s, 0.34 * s)], ink, Stroke::NONE));
}

pub fn spinner(ui: &egui::Ui, c: egui::Pos2, r: f32) {
    let a0 = ui.input(|i| i.time) as f32 * 4.5;
    ui.painter().add(egui::Shape::line((0..16).map(|i| c + r * egui::Vec2::angled(a0 + i as f32 * 0.28)).collect(), Stroke::new(3.0f32, Color32::from_white_alpha(225))));
    ui.ctx().request_repaint_after(Duration::from_millis(33));
}

/// What was asked of a film by its controls.
#[derive(Default)]
struct Asked {
    toggle: bool,
    full: bool,
    /// Dragged on its bar: where to, and whether it was let go.
    to: Option<(f32, bool)>,
    volume: Option<(f32, bool)>,
    mute: bool,
}

impl Film {
    /// It isn't to play as soon as it can any more, if it was.
    fn unwanted(&mut self, engine: &Engine) {
        if std::mem::take(&mut self.wanted) && self.player.is_none() {
            engine.film_stopped(&self.sent);
        }
    }

    /// How it's going, where it is, and how long it is.
    fn now(&self) -> (State, i64, i64) {
        let length = self.film.as_ref().map_or(0, |f| f.length);
        match &self.player {
            Some(p) => {
                let s = p.seen();
                (s.state, s.at, length)
            }
            None => (State::Paused, self.at, length),
        }
    }

    fn shape(&self) -> Option<Shape> {
        self.film.as_ref()?.shape()
    }
}

impl PyrApp {
    /// A film in a message: playing where it is, with its name and Save under it. Why not, if it can't be
    /// (it's a file's card then).
    pub(crate) fn film_card(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, a: &Attachment, acts: &mut Vec<Act>) -> Option<String> {
        if let Some(why) = self.films.cant.get(&a.id) {
            return Some(why.clone());
        }
        let shape = self.films.open.get(&a.id).and_then(Film::shape);
        // (Its size came with the message, from 0.16.25 on: nothing moves when it opens.)
        let (w, h) = shape.map_or((a.width as f32, a.height as f32), |x| (x.width as f32, x.height as f32));
        let (pic, frame) = boxed(w, h, ui.available_width());
        let (all, _) = ui.allocate_exact_size(frame + vec2(0.0, FOOT), Sense::hover());
        let area = Rect::from_min_size(all.min, frame);
        let p = ui.painter().clone();
        let top = CornerRadius { sw: 0, se: 0, ..theme::r(8) };
        p.rect(all, theme::r(8), theme::ELEV(), Stroke::new(1.0f32, theme::LINE()), egui::StrokeKind::Inside);
        p.rect_filled(area, top, Color32::BLACK);
        self.film_foot(ui, s, a, Rect::from_min_max(area.left_bottom(), all.max), acts);
        // Far from the screen: just its place. It's opened when it comes near.
        if self.ui.load_rect.is_some_and(|r| !r.intersects(all)) {
            return None;
        }
        if !self.films.open.contains_key(&a.id) {
            match self.engine.open_film(&s.key, &a.id) {
                Ok(sent) => {
                    let new = Film { sent, film: None, asked: None, wanted: false, player: None, at: 0, held: None, pass: 0, drawn: Instant::now() };
                    self.films.open.insert(a.id.clone(), new);
                }
                Err(why) => {
                    self.films.cant.insert(a.id.clone(), why.clone());
                    return Some(why);
                }
            }
        }
        if let Some(why) = self.look_into(ui.ctx(), &a.id) {
            return Some(why);
        }
        let rect = Rect::from_center_size(area.center(), pic);
        let corners = if pic.x >= frame.x { top } else { CornerRadius::ZERO };
        let asked = self.film_picture(ui, st, &a.id, area, rect, corners, false);
        self.film_does(st, &s.key, a, asked, acts);
        None
    }

    /// Finds out what's in it, if that isn't known yet. Why it can't be played, if it can't.
    fn look_into(&mut self, ctx: &egui::Context, id: &str) -> Option<String> {
        let engine = self.engine.clone();
        let f = self.films.open.get_mut(id)?;
        (f.pass, f.drawn) = (ctx.cumulative_pass_nr(), Instant::now());
        // (Looked into as it's first seen; read through once it's to be played, if there's more of it than that.)
        let more = f.film.as_ref().is_some_and(|x| !x.whole) && f.wanted;
        if (f.film.is_none() || more) && f.asked.is_none() {
            let slot = Found::default();
            f.asked = Some(slot.clone());
            let done = move |got| *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(got);
            if more { engine.read_film(&f.sent, done) } else { engine.peek_film(&f.sent, done) }
        }
        let got = f.asked.as_ref().and_then(|a| a.lock().unwrap_or_else(|e| e.into_inner()).take());
        let trouble = match got {
            Some(Ok(film)) => {
                (f.film, f.asked) = (Some(film), None);
                None
            }
            // (Left before it was all read: it's read when it's played again.)
            Some(Err(Trouble::Stopped)) if f.film.is_some() => {
                f.asked = None;
                None
            }
            Some(Err(t)) => Some(t),
            None => match f.player.as_ref().map(|p| p.seen().state) {
                Some(State::Failed(t)) => Some(t),
                _ => None,
            },
        };
        let trouble = trouble?;
        tracing::info!("a film in a conversation can't be played: {trouble:?}");
        let why = trouble.words();
        self.films.open.remove(id);
        self.films.cant.insert(id.to_string(), why.clone());
        Some(why)
    }

    /// Its picture in `rect` (in a box that's `area`), and its controls over it: what was asked of it.
    #[allow(clippy::too_many_arguments)]
    fn film_picture(&mut self, ui: &mut egui::Ui, st: &AppState, id: &str, area: Rect, rect: Rect, corners: CornerRadius, full: bool) -> Asked {
        let mut asked = Asked::default();
        let Some(f) = self.films.open.get(id) else { return asked };
        let (key, turn) = (f.sent.key, f.shape().map_or(0, |s| s.turn));
        let (state, at, length) = f.now();
        let (held, wanted, ready, done) = (f.held, f.wanted, f.film.as_ref().is_some_and(|x| x.whole), f.sent.parts.done());
        let looked = f.film.is_some();
        let playing = f.player.as_ref().is_some_and(Player::playing) && state != State::Over;
        let started = f.player.is_some();
        let texture = self.texture(key);
        let base = ui.id().with(("film", id, full));
        let resp = ui.interact(area, base, Sense::click());
        let p = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        if let Some((tex, _)) = texture {
            paint(&p, rect, tex, turn, corners);
        }
        let c = area.center();
        // Its bar: there while it isn't playing, and while the pointer moves over it.
        let over = ui.rect_contains_pointer(area);
        let still = ui.input(|i| i.pointer.time_since_last_movement());
        let bar_on = ready && started && (!playing || held.is_some() || self.films.turning.is_some() || (over && still < LINGER));
        let how = ui.ctx().animate_bool_with_time(base.with("bar"), bar_on, 0.15);
        if full && playing && !bar_on {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        } else if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.double_clicked() {
            asked.full = true;
        }
        if resp.clicked() {
            asked.toggle = true;
        }
        if how > 0.0 {
            let low = Rect::from_min_max(pos2(area.left(), (area.bottom() - 84.0).max(area.top())), area.max);
            shade(&p, low, how);
            self.film_bar(ui, &p, st, base, area, (at, length, held, playing), how, full, &mut asked);
            if playing {
                // (The time moves on, and the bar goes once the pointer's still.)
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
        }
        // Over the middle: play it, play it again, or it's coming.
        let coming = matches!(state, State::Waiting | State::Starting) && started && playing || wanted && !ready;
        if coming || !looked {
            spinner(ui, c, 20.0);
            if looked && !ready {
                p.text(c + vec2(0.0, 38.0), Align2::CENTER_CENTER, "Getting it ready…", theme::font(12.0), Color32::from_white_alpha(200));
            } else if !started && done > 0.0 && done < 1.0 && ready {
                p.text(c + vec2(0.0, 38.0), Align2::CENTER_CENTER, format!("{:.0}%", done * 100.0), theme::font(12.0), Color32::from_white_alpha(200));
            }
        } else if !playing && held.is_none() {
            let hot = resp.hovered();
            p.circle_filled(c, 30.0, if hot { theme::EMBER() } else { Color32::from_rgba_unmultiplied(12, 10, 10, 190) });
            p.circle_stroke(c, 30.0, Stroke::new(2.0f32, Color32::from_white_alpha(if hot { 230 } else { 150 })));
            if state == State::Over {
                again_sign(&p, c, 11.5, Color32::WHITE);
            } else {
                play_sign(&p, c, 11.5, Color32::WHITE);
            }
            if !started && length > 0 {
                // How long it is, before it's been played.
                let g = p.layout_no_wrap(clock(length), theme::bold_font(12.0), Color32::WHITE);
                let r = Rect::from_min_size(area.right_bottom() - g.size() - vec2(20.0, 16.0), g.size() + vec2(12.0, 6.0));
                p.rect_filled(r, theme::r(5), Color32::from_black_alpha(185));
                p.galley(r.min + vec2(6.0, 3.0), g, Color32::WHITE);
            }
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, if playing { "Pause the film" } else { "Play the film" }));
        asked
    }

    /// The bar along a film's bottom: where it is and going elsewhere in it, play, how loud, full screen.
    #[allow(clippy::too_many_arguments)]
    fn film_bar(&mut self, ui: &mut egui::Ui, p: &egui::Painter, st: &AppState, base: egui::Id, area: Rect, now: (i64, i64, Option<(i64, bool)>, bool), how: f32, full: bool, asked: &mut Asked) {
        let (at, length, held, playing) = now;
        let k = if full { 1.25 } else { 1.0 };
        let ink = |hot: bool| Color32::from_white_alpha((how * if hot { 255.0 } else { 215.0 }) as u8);
        let row = area.bottom() - 19.0 * k;
        // Where it is.
        let line = Rect::from_min_max(pos2(area.left() + 12.0 * k, row - 23.0 * k), pos2(area.right() - 12.0 * k, row - 19.0 * k));
        let grab = ui.interact(line.expand2(vec2(6.0, 8.0)), base.with("line"), Sense::click_and_drag());
        let hot = grab.hovered() || held.is_some();
        let spot = |x: f32| ((x - line.left()) / line.width().max(1.0)).clamp(0.0, 1.0);
        if let Some(x) = grab.interact_pointer_pos().map(|q| q.x) {
            // (A click is a drag that didn't go anywhere: it's let go where it was pressed.)
            asked.to = Some((spot(x), grab.drag_stopped() || grab.clicked()));
        } else if held.is_some() {
            asked.to = Some((held.map_or(0.0, |h| h.0 as f32 / length.max(1) as f32), true));
        }
        let shown = held.map_or(at, |h| h.0);
        let done = if length > 0 { (shown as f32 / length as f32).clamp(0.0, 1.0) } else { 0.0 };
        let thick = if hot { line.expand2(vec2(0.0, 1.0)) } else { line };
        p.rect_filled(thick, 3.0, Color32::from_white_alpha((70.0 * how) as u8));
        let x = line.left() + line.width() * done;
        p.rect_filled(Rect::from_min_max(thick.min, pos2(x, thick.bottom())), 3.0, theme::EMBER().gamma_multiply(how));
        if hot {
            p.circle_filled(pos2(x, line.center().y), 7.0 * k, Color32::WHITE.gamma_multiply(how));
        }
        if let Some(q) = grab.hover_pos().filter(|_| length > 0) {
            // What time the pointer's at.
            let g = p.layout_no_wrap(clock((f64::from(spot(q.x)) * length as f64) as i64), theme::bold_font(11.5 * k), Color32::WHITE);
            let c = pos2(theme::within(q.x, area.left() + 26.0, area.right() - 26.0), line.top() - 16.0 * k);
            let r = Rect::from_center_size(c, g.size() + vec2(12.0, 6.0));
            p.rect_filled(r, theme::r(5), Color32::from_black_alpha(215));
            p.galley(r.min + vec2(6.0, 3.0), g, Color32::WHITE);
        }
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        // One of its buttons: `name` for whoever can't see it.
        let button = |ui: &mut egui::Ui, x: f32, name: &'static str| {
            let r = Rect::from_center_size(pos2(x, row), vec2(28.0 * k, 28.0 * k));
            let b = ui.interact(r, base.with(name), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            b.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
            (r, b)
        };
        let (r, b) = button(ui, area.left() + 22.0 * k, if playing { "Pause" } else { "Play" });
        if playing { pause_sign(p, r.center(), 6.5 * k, ink(b.hovered())) } else { play_sign(p, r.center(), 6.5 * k, ink(b.hovered())) }
        asked.toggle |= b.clicked();
        p.text(pos2(area.left() + 42.0 * k, row), Align2::LEFT_CENTER, format!("{} / {}", clock(shown), clock(length)), theme::font(12.5 * k), ink(false));
        let (r, b) = button(ui, area.right() - 22.0 * k, if full { "Exit full screen" } else { "Full screen" });
        icons::fullscreen(p, r.shrink(6.5 * k), ink(b.hovered()), full);
        asked.full |= b.on_hover_text(if full { "Exit full screen (Esc)" } else { "Full screen" }).clicked();
        // How loud: the sign, and once it's pointed at, a line to turn it on.
        let (r, b) = button(ui, area.right() - 54.0 * k, "Mute");
        let volume = self.films.turning.unwrap_or(st.settings.film_volume).clamp(0.0, 1.0);
        let quiet = self.films.muted || volume <= 0.0;
        if quiet { icons::speaker_off(p, r.shrink(5.5 * k), ink(b.hovered())) } else { icons::speaker(p, r.shrink(5.5 * k), ink(b.hovered())) }
        asked.mute |= b.clicked();
        let slide = Rect::from_min_max(pos2(r.left() - 78.0 * k, row - 2.0), pos2(r.left() - 6.0 * k, row + 2.0));
        // (It comes out for the sign, and stays while the pointer's on either.)
        let was_out = ui.ctx().data(|d| d.get_temp::<bool>(base.with("out"))).unwrap_or(false);
        let zone = Rect::from_min_max(pos2(slide.left() - 8.0, r.top()), r.right_bottom());
        let near = ui.rect_contains_pointer(if was_out { zone } else { r }) || self.films.turning.is_some();
        ui.ctx().data_mut(|d| d.insert_temp(base.with("out"), near));
        let out = ui.ctx().animate_bool_with_time(base.with("loud"), near, 0.12);
        if out > 0.0 && area.width() > 260.0 {
            let g = ui.interact(slide.expand2(vec2(6.0, 12.0)), base.with("volume"), Sense::click_and_drag());
            if let Some(q) = g.interact_pointer_pos() {
                asked.volume = Some((((q.x - slide.left()) / slide.width()).clamp(0.0, 1.0), g.drag_stopped() || g.clicked()));
            }
            let v = if quiet { 0.0 } else { volume };
            p.rect_filled(slide, 2.0, Color32::from_white_alpha((80.0 * how * out) as u8));
            let x = slide.left() + slide.width() * v;
            p.rect_filled(Rect::from_min_max(slide.min, pos2(x, slide.bottom())), 2.0, Color32::from_white_alpha((235.0 * how * out) as u8));
            p.circle_filled(pos2(x, row), 5.5 * k, Color32::WHITE.gamma_multiply(how * out));
        }
    }

    /// Does what was asked of a film.
    fn film_does(&mut self, st: &AppState, server: &str, a: &Attachment, asked: Asked, acts: &mut Vec<Act>) {
        if asked.mute {
            self.films.muted = !self.films.muted;
        }
        if let Some((v, done)) = asked.volume {
            self.films.muted = false;
            self.films.turning = (!done).then_some(v);
            if done {
                let mut s = st.settings.clone();
                s.film_volume = v;
                acts.push(Act::Settings(s));
            }
        }
        // (The ear hears loudness as the square of it.)
        let v = asked.volume.map_or(self.films.turning.unwrap_or(st.settings.film_volume), |v| v.0).clamp(0.0, 1.0);
        let loud = if self.films.muted { 0.0 } else { v * v };
        if asked.full {
            self.films.full = if self.films.full.is_some() { None } else { Some((server.to_string(), a.clone())) };
        }
        let Some(f) = self.films.open.get_mut(&a.id) else { return };
        if let Some(p) = &f.player {
            p.volume(loud);
        }
        if let Some((to, done)) = asked.to {
            let at = (f64::from(to) * f.film.as_ref().map_or(0, |x| x.length) as f64) as i64;
            if let Some(p) = &f.player {
                let going = f.held.map_or(p.playing() && p.seen().state != State::Over, |h| h.1);
                // (It stands still under the pointer, showing where it'd go on from.)
                if f.held.is_none_or(|h| (h.0 - at).abs() > 40_000) || done {
                    p.play(done && going);
                    p.go_to(at);
                }
                f.held = (!done).then_some((at, going));
            }
        }
        let start = (asked.toggle || f.wanted) && f.player.is_none();
        if asked.toggle {
            if let Some(p) = &f.player {
                let on = !p.playing() || p.seen().state == State::Over;
                p.play(on);
            }
        }
        if start {
            // (Pressed before it's known what's in it, all of it: it plays as soon as it is.)
            let film = f.film.clone().filter(|x| x.whole);
            f.wanted = film.is_none();
            if f.wanted {
                f.sent.hurry();
            }
            if let Some(film) = film {
                let from = if f.at >= film.length - 200_000 { 0 } else { f.at };
                f.player = Some(self.engine.play_film(&f.sent, film, from, loud));
            }
        }
        if takes_over(asked.toggle, start, f.player.as_ref().is_some_and(Player::playing), f.wanted) {
            self.tube = None;
            self.films.quiet(&self.engine, Some(&a.id));
        }
    }

    /// Under a film: its name, its size, and Save.
    fn film_foot(&mut self, ui: &mut egui::Ui, s: &ServerView, a: &Attachment, r: Rect, acts: &mut Vec<Act>) {
        let mut row = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(12.0, 6.0))).id_salt(("film-foot", &a.id)).layout(egui::Layout::right_to_left(egui::Align::Center)));
        crate::chat::file_save(&mut row, s, a, acts);
        row.add_space(8.0);
        row.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add_space(1.0);
            ui.add(egui::Label::new(egui::RichText::new(&a.name).font(theme::bold_font(13.5)).color(theme::TEXT())).truncate()).on_hover_text(&a.name);
            let (line, bad) = crate::chat::file_line(s, a);
            ui.add(egui::Label::new(egui::RichText::new(line).size(12.0).color(if bad { theme::LIVE() } else { theme::DIM() })).truncate());
        });
        if s.dm_saves.get(&a.id).is_some_and(|d| !d.finished && d.failed.is_none()) {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
    }

    /// A film filling the whole screen. False (and out of it) when there's none.
    pub(crate) fn film_full_ui(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) -> bool {
        let there = self.films.full.clone().filter(|(k, a)| self.films.open.contains_key(&a.id) && st.server(k).is_some());
        let Some((server, a)) = there.filter(|_| !leaves(ctx)) else {
            self.films.full = None;
            if std::mem::take(&mut self.films.full_on) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            }
            return false;
        };
        if !std::mem::replace(&mut self.films.full_on, true) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
        if self.look_into(ctx, &a.id).is_some() {
            return true;
        }
        let shape = self.films.open.get(&a.id).and_then(Film::shape).unwrap_or(Shape { width: 16, height: 9, turn: 0 });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ctx, |ui| {
            let area = ui.max_rect();
            let k = (area.width() / shape.width.max(1) as f32).min(area.height() / shape.height.max(1) as f32);
            let rect = Rect::from_center_size(area.center(), vec2(shape.width as f32, shape.height as f32) * k);
            let mut asked = self.film_picture(ui, st, &a.id, area, rect, CornerRadius::ZERO, true);
            let (space, back, on, up, down) = ctx.input_mut(|i| {
                let mut hit = |k| i.consume_key(Modifiers::NONE, k);
                (hit(Key::Space) || hit(Key::K), hit(Key::ArrowLeft), hit(Key::ArrowRight), hit(Key::ArrowUp), hit(Key::ArrowDown))
            });
            asked.toggle |= space;
            if back || on {
                if let Some(f) = self.films.open.get(&a.id) {
                    let (_, at, length) = f.now();
                    let to = (at + if on { 5_000_000 } else { -5_000_000 }).clamp(0, length);
                    asked.to = Some((to as f32 / length.max(1) as f32, true));
                }
            }
            if up || down {
                let v = st.settings.film_volume + if up { 0.1 } else { -0.1 };
                asked.volume = Some((v.clamp(0.0, 1.0), true));
            }
            self.film_does(st, &server, &a, asked, acts);
        });
        true
    }

    /// Once the window's laid out: a film that isn't on the screen any more waits where it is, and after a
    /// while it's let go of. (Not while the window itself is out of sight: then it goes on.)
    pub(crate) fn films_after(&mut self, ctx: &egui::Context) {
        // (It's to be laid out again before it's shown: what's on it is known then.)
        if ctx.will_discard() {
            return;
        }
        let pass = ctx.cumulative_pass_nr();
        let engine = self.engine.clone();
        self.films.open.retain(|_, f| {
            if f.pass == pass {
                return true;
            }
            f.held = None;
            f.unwanted(&engine);
            let away = f.drawn.elapsed();
            if let Some(p) = &f.player {
                if p.playing() {
                    p.play(false);
                }
                if away > Duration::from_secs(20) {
                    f.at = p.seen().at;
                    f.player = None;
                    engine.film_stopped(&f.sent);
                }
            }
            away < Duration::from_secs(600)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_as_people_say_them() {
        assert_eq!([0, 7_400_000, 750_000_000, 3_723_000_000].map(clock), ["0:00", "0:07", "12:30", "1:02:03"]);
        assert_eq!(clock(-5), "0:00");
    }

    /// One that's pressed, or starts late, is the only one that plays; one that only goes on, or is paused, or is
    /// still waited for, leaves the rest be. (One that started late played over whatever had been pressed since.)
    #[test]
    fn one_film_plays_at_a_time() {
        assert!(takes_over(true, true, true, false), "pressed, and it plays");
        assert!(takes_over(true, true, false, true), "pressed, and it's still being read");
        assert!(takes_over(false, true, true, false), "read at last: it starts");
        assert!(!takes_over(false, true, false, true), "still being read");
        assert!(!takes_over(false, false, true, false), "it only goes on");
        assert!(!takes_over(true, false, false, false), "paused");
    }

    /// A film's its own shape in the chat, within its box; a tall one's box has room for its bar, and what
    /// isn't known yet has the commonest shape's place.
    #[test]
    fn a_film_fits_the_chat() {
        assert_eq!(boxed(1920.0, 1080.0, 900.0), (vec2(480.0, 270.0), vec2(480.0, 270.0)));
        assert_eq!(boxed(0.0, 0.0, 900.0), boxed(1920.0, 1080.0, 900.0));
        let (pic, all) = boxed(1080.0, 1920.0, 900.0);
        assert_eq!((pic, all), (vec2(203.0, 360.0), vec2(LEAST, 360.0)));
        // A narrow chat, and a little film.
        let (pic, all) = boxed(1920.0, 1080.0, 300.0);
        assert!(pic.x <= 300.0 && all.x <= 300.0 && (pic.x / pic.y - 16.0 / 9.0).abs() < 0.02);
        assert_eq!(boxed(160.0, 120.0, 900.0).0, vec2(300.0, 225.0));
        assert_eq!(boxed(400.0, 300.0, 900.0).0, vec2(400.0, 300.0));
    }
}
