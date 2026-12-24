//! Sound files in direct messages and groups, played in the chat (see `pyr_engine::songs`): a card that
//! shows how loud a song is along its length, to click anywhere in, with play, how loud, and Save. One that
//! can't be played keeps its file card, with a line on why.
//!
//! It plays on while the rest of the conversation's read, and stops where it is when the conversation's left.
//! How loud is the films' setting, and one thing plays at a time, films and YouTube and all.

use eframe::egui;
use egui::{Align2, Color32, CursorIcon, Painter, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};
use pyr_engine::songs::View;
use pyr_engine::state::{AppState, DmSave, ServerView};
use pyr_proto::control::{Attachment, ChannelId};

use crate::app::{Act, PyrApp};
use crate::chat::size_text;
use crate::films::{pause_sign, play_sign};
use crate::{icons, theme};

const CARD: Vec2 = vec2(432.0, 92.0);
/// Files up to this size are looked at by themselves (as pictures are); bigger ones, up to `LOOK_FREE`, only
/// outside a call; the rest when they're played.
const LOOK: u64 = 10 << 20;
const LOOK_FREE: u64 = 50 << 20;

fn clock(secs: f64) -> String {
    crate::films::clock((secs * 1e6) as i64)
}

/// The page that's open: a song plays on as long as it is.
pub type Place = (bool, bool, Option<String>, Option<ChannelId>, Option<(String, ChannelId)>);

impl PyrApp {
    fn place(&self) -> Place {
        let channel = self.ui.server.as_ref().and_then(|k| self.ui.channel.get(k)).copied();
        (self.ui.home, self.ui.plugins_open, self.ui.server.clone(), channel, self.ui.dm.clone())
    }

    /// A song in a message. Why not, if it can't be played (it's a file's card then).
    pub(crate) fn song_card(&mut self, ui: &mut Ui, st: &AppState, s: &ServerView, a: &Attachment, acts: &mut Vec<Act>) -> Option<String> {
        let view = self.engine.song(&a.id);
        if let Some(why) = view.as_ref().and_then(|v| v.failed.clone()) {
            return Some(why);
        }
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(CARD.x), CARD.y), Sense::hover());
        let near = self.ui.load_rect.is_none_or(|n| n.intersects(r));
        if near {
            self.engine.song_near(&a.id);
        }
        let small = a.size <= LOOK || (a.size <= LOOK_FREE && st.call.is_none());
        if view.is_none() && near && small && !self.engine.songs_busy() {
            self.engine.load_song(&s.key, a, false);
        }
        if ui.is_rect_visible(r) {
            let view = view.unwrap_or_default();
            if view.loading.is_some() || s.dm_saves.get(&a.id).is_some_and(|d| !d.finished && d.failed.is_none()) {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            }
            self.song(ui, r, st, &s.key, a, &view, s.dm_saves.get(&a.id), acts);
        }
        None
    }

    fn play_song(&mut self, server: &str, a: &Attachment, view: &View) {
        if !view.playing {
            self.tube = None;
            let engine = self.engine.clone();
            // (Which quiets songs too, but not this one: it goes on from where it is.)
            self.films.quiet(&engine, None);
        }
        if view.ready { self.engine.toggle_song(&a.id) } else { self.engine.load_song(server, a, true) }
        self.song_place = Some(self.place());
    }

    #[allow(clippy::too_many_arguments)]
    fn song(&mut self, ui: &mut Ui, r: Rect, st: &AppState, server: &str, a: &Attachment, view: &View, saving: Option<&DmSave>, acts: &mut Vec<Act>) {
        let p = ui.painter_at(r.expand(1.0));
        p.rect(r, theme::r(10), theme::ELEV(), Stroke::new(1.0f32, theme::LINE()), egui::StrokeKind::Inside);
        let id = ui.id().with(("song", &a.id));
        // Play, at the left.
        let b = Rect::from_center_size(pos2(r.left() + 38.0, r.center().y), Vec2::splat(46.0));
        let resp = ui.interact(b, id.with("play"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        round_button(&p, b, &resp, view, theme::EMBER(), theme::on_ember());
        if resp.clicked() {
            self.play_song(server, a, view);
        }
        // Save and the volume, at the right.
        let right = r.right() - 12.0;
        let top = r.top() + 23.0;
        self.save_button(ui, &p, Rect::from_center_size(pos2(right - 9.0, top), Vec2::splat(26.0)), id, server, a, saving, theme::MUTED(), acts);
        let sound = Rect::from_center_size(pos2(right - 37.0, top), Vec2::splat(26.0));
        let slider = Rect::from_min_max(pos2(sound.left() - 60.0, top - 9.0), pos2(sound.left() - 4.0, top + 9.0));
        self.song_loud(ui, &p, sound, slider, id, st, acts);
        // Its name, how loud it is along its length, and where it is.
        let x = b.right() + 14.0;
        let inner = right - x;
        one_line(&p, pos2(x, top), &a.name, theme::bold_font(14.0), theme::TEXT(), inner - 128.0);
        let wave = Rect::from_min_max(pos2(x, r.top() + 37.0), pos2(right, r.top() + 65.0));
        let to = self.scrub(ui, wave, id, a, view);
        let at = to.unwrap_or(view.at);
        let part = if view.length > 0.0 { (at / view.length) as f32 } else { 0.0 };
        if view.bars.is_empty() {
            line(&p, wave, view.loading.unwrap_or(part), theme::LINE(), theme::EMBER(), view.ready);
        } else {
            let n = view.bars.len();
            let step = inner / n as f32;
            let thick = (step * 0.62).clamp(1.5, 4.0);
            for (i, v) in view.bars.iter().enumerate() {
                let h = (v * wave.height()).max(3.0);
                let on = (i as f32 + 0.5) / n as f32 <= part;
                let bar = Rect::from_center_size(pos2(x + (i as f32 + 0.5) * step, wave.center().y), vec2(thick, h));
                p.rect_filled(bar, thick / 2.0, if on { theme::EMBER() } else { theme::DIM().gamma_multiply(0.75) });
            }
        }
        let y = r.bottom() - 15.0;
        // (A song of three minutes comes out a few samples short of them, and that's no 2:59.)
        let time = if view.ready { format!("{} / {}", clock(at), clock(view.length + 0.05)) } else if view.loading.is_some() { "Getting it…".into() } else { size_text(a.size) };
        p.text(pos2(x, y), Align2::LEFT_CENTER, time, theme::font(12.0), theme::MUTED());
        let (note, bad) = saved(saving).unwrap_or_else(|| if view.ready { (size_text(a.size), false) } else { Default::default() });
        p.text(pos2(right, y), Align2::RIGHT_CENTER, note, theme::font(12.0), if bad { theme::LIVE() } else { theme::DIM() });
    }

    /// Going somewhere in a song by its length in `r`: where it's being dragged to.
    fn scrub(&mut self, ui: &Ui, r: Rect, id: egui::Id, a: &Attachment, view: &View) -> Option<f64> {
        if !view.ready || view.length <= 0.0 {
            return None;
        }
        let resp = ui.interact(r.expand2(vec2(0.0, 4.0)), id.with("scrub"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        let x = resp.interact_pointer_pos()?.x;
        let to = ((x - r.left()) / r.width()).clamp(0.0, 1.0) as f64 * view.length;
        if resp.clicked() || resp.drag_stopped() {
            self.engine.seek_song(&a.id, to.min(view.length - 0.05).max(0.0));
            self.song_place = Some(self.place());
        }
        Some(to)
    }

    /// How loud, with a line for it: the films' setting, silent when they are.
    fn song_loud(&mut self, ui: &Ui, p: &Painter, b: Rect, slider: Rect, id: egui::Id, st: &AppState, acts: &mut Vec<Act>) {
        let v = self.films.turning.unwrap_or(st.settings.film_volume).clamp(0.0, 1.0);
        let quiet = self.films.muted || v <= 0.0;
        let resp = ui.interact(b, id.with("mute"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let c = if resp.hovered() { theme::EMBER() } else { theme::MUTED() };
        let mark = Rect::from_center_size(b.center(), Vec2::splat(18.0));
        if quiet { icons::speaker_off(p, mark, c) } else { icons::speaker(p, mark, c) }
        if resp.clicked() {
            self.films.muted = !self.films.muted;
        }
        let s = ui.interact(slider.expand2(vec2(3.0, 4.0)), id.with("volume"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        line(p, slider, if quiet { 0.0 } else { v }, theme::LINE(), theme::MUTED(), true);
        if let Some(at) = s.interact_pointer_pos() {
            let v = ((at.x - slider.left()) / slider.width()).clamp(0.0, 1.0);
            let done = s.drag_stopped() || s.clicked();
            self.films.muted = false;
            self.films.turning = (!done).then_some(v);
            if done {
                acts.push(Act::Settings(pyr_engine::config::Settings { film_volume: v, ..st.settings.clone() }));
            }
        }
        resp.on_hover_text(if quiet { "Unmute" } else { "Mute" });
    }

    #[allow(clippy::too_many_arguments)]
    fn save_button(&mut self, ui: &Ui, p: &Painter, b: Rect, id: egui::Id, server: &str, a: &Attachment, saving: Option<&DmSave>, c: Color32, acts: &mut Vec<Act>) {
        let resp = ui.interact(b, id.with("save"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let c = if resp.hovered() { theme::EMBER() } else { c };
        let mark = Rect::from_center_size(b.center(), Vec2::splat(17.0));
        let says = match saving {
            Some(d) if d.finished => {
                icons::tick(p, mark, c);
                if resp.clicked() {
                    crate::settings::show_in_folder(&d.path);
                }
                "Saved: show it in its folder"
            }
            Some(d) if d.failed.is_none() => {
                icons::close(p, mark, c);
                if resp.clicked() {
                    acts.push(Act::DismissDmSave { key: server.to_string(), id: a.id.clone() });
                }
                "Stop saving it"
            }
            _ => {
                icons::download(p, mark, c, 0.0);
                if resp.clicked() {
                    crate::images::save_file_async(server.to_string(), a.id.clone(), a.name.clone(), ui.ctx());
                }
                "Save"
            }
        };
        resp.on_hover_text(says);
    }

    /// Once the window's laid out: how loud it is, and a song whose conversation's been left stops there (nothing
    /// would be there to stop it with).
    pub(crate) fn songs_after(&mut self, st: &AppState, began: std::time::Instant) {
        self.engine.songs_laid_out(began);
        if self.song_place.is_none() {
            return;
        }
        let v = self.films.turning.unwrap_or(st.settings.film_volume).clamp(0.0, 1.0);
        // (The ear hears loudness as the square of it.)
        self.engine.song_volume(if self.films.muted { 0.0 } else { v * v });
        if self.song_place.as_ref() != Some(&self.place()) {
            self.song_place = None;
            self.engine.quiet_songs();
        }
    }
}

/// How saving it is going, and whether it went wrong.
fn saved(d: Option<&DmSave>) -> Option<(String, bool)> {
    let d = d?;
    Some(match &d.failed {
        Some(_) => ("Couldn't save it".into(), true),
        None if d.finished => ("Saved".into(), false),
        None => (format!("Saving… {}%", d.done * 100 / d.size.max(1)), false),
    })
}

/// A round button: play or pause, or how much of it has come.
fn round_button(p: &Painter, r: Rect, resp: &Response, view: &View, fill: Color32, ink: Color32) {
    let c = r.center();
    let radius = r.width() / 2.0;
    p.circle_filled(c, radius, if resp.is_pointer_button_down_on() { fill.gamma_multiply(0.85) } else { fill });
    if let Some(part) = view.loading {
        let ring = |to: f32| (0..=48).map(|i| c + (radius - 5.0) * Vec2::angled(-std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * to * i as f32 / 48.0)).collect::<Vec<_>>();
        p.add(egui::Shape::line(ring(1.0), Stroke::new(3.0f32, ink.gamma_multiply(0.25))));
        p.add(egui::Shape::line(ring(part.clamp(0.03, 1.0)), Stroke::new(3.0f32, ink)));
        return;
    }
    if view.playing { pause_sign(p, c, r.width() * 0.2, ink) } else { play_sign(p, c, r.width() * 0.17, ink) }
}

/// A line across the middle of `r`, `part` of it done, with a knob (`knob`) there.
fn line(p: &Painter, r: Rect, part: f32, rest: Color32, done: Color32, knob: bool) {
    let part = part.clamp(0.0, 1.0);
    let t = Rect::from_center_size(r.center(), vec2(r.width(), 4.0));
    p.rect_filled(t, 2.0, rest);
    if part > 0.0 {
        p.rect_filled(Rect::from_min_size(t.min, vec2((t.width() * part).max(4.0), 4.0)), 2.0, done);
    }
    if knob {
        p.circle_filled(pos2(t.left() + t.width() * part, t.center().y), 5.5, done);
    }
}

fn lay_line(p: &Painter, text: &str, font: egui::FontId, c: Color32, w: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, c);
    job.wrap = egui::text::TextWrapping::truncate_at_width(w.max(20.0));
    p.layout_job(job)
}

fn one_line(p: &Painter, at: egui::Pos2, text: &str, font: egui::FontId, c: Color32, w: f32) {
    let g = lay_line(p, text, font, c, w);
    p.galley(at - vec2(0.0, g.size().y / 2.0), g, c);
}

