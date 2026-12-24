//! A custom status, like Discord's (0.16.25, Blue, with a picture of its window: "add this too."): a few
//! words and emoji on what's going on with me, shown by my name to everyone who can see me, till I clear it
//! or its time's up.
//!
//! It's set from my picture at the bottom left. People see it under my name in the member list and the
//! friends list, and as a thought by my picture on my profile. The engine keeps it and tells the servers
//! that know of it (`Engine::say_custom_status`, `CUSTOM_STATUS_FEATURE`); one that runs an older Pyr
//! doesn't show it, and the window says so.
//!
//! (gorpnostic made one too, in his pull request: the picture was his, and the offer on my own card, the click
//! that changes it there, a new thing to say each day, and Edit Profile are.)

use chrono::{Local, TimeZone};
use eframe::egui::{self, Align, Align2, Color32, Layout, Rect, RichText, Sense, Stroke, pos2, vec2};
use pyr_engine::state::AppState;
use pyr_proto::control::{CUSTOM_STATUS_FEATURE, CUSTOM_STATUS_MAX, CustomStatus, Member};

use crate::app::{Act, Dialog, Presence, PyrApp, avatar, status_dot};
use crate::dialogs::{field_label, title};
use crate::emoji::{self, Laid};
use crate::{icons, theme};

/// What to say, when nothing's been said: another one each day.
fn idea() -> &'static str {
    const IDEAS: [&str; 7] = [
        "What are you up to?",
        "Best thing you ate this week?",
        "What's stuck in your head?",
        "What are you playing?",
        "How's the weather there?",
        "What are you putting off?",
        "Seen anything good lately?",
    ];
    IDEAS[(pyr_proto::now_ms() / 86_400_000).rem_euclid(7) as usize]
}

/// How long it stays: the window's Clear after.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum After {
    /// Till I clear it.
    Never,
    Minutes(u32),
    /// Till midnight, here.
    Today,
    /// Till the time it already has: its words are being changed, and that isn't.
    At(i64),
}

/// Those to choose from.
const AFTER: [(After, &str); 5] =
    [(After::Never, "Don't clear"), (After::Minutes(30), "30 minutes"), (After::Minutes(60), "1 hour"), (After::Minutes(240), "4 hours"), (After::Today, "Today")];

impl After {
    /// When one saved at `now` goes (both ms since 1970).
    pub fn until(self, now: i64) -> Option<i64> {
        match self {
            After::Never => None,
            After::Minutes(m) => Some(now + i64::from(m) * 60_000),
            After::Today => Some(midnight(now)),
            After::At(t) => Some(t),
        }
    }
}

fn local(ms: i64) -> chrono::DateTime<Local> {
    Local.timestamp_millis_opt(ms).single().unwrap_or_else(Local::now)
}

/// The end of the day that `now` is in, here.
fn midnight(now: i64) -> i64 {
    let day = local(now).date_naive().succ_opt().and_then(|d| d.and_hms_opt(0, 0, 0));
    // (Where clocks go forward at midnight, that day starts an hour later.)
    let starts = |t: chrono::NaiveDateTime| Local.from_local_datetime(&t).earliest();
    day.and_then(|t| starts(t).or_else(|| starts(t + chrono::Duration::hours(1)))).map_or(now + 86_400_000, |t| t.timestamp_millis())
}

/// Till when it stands, in words (all of these are within a day: the time's enough).
pub fn till(until: Option<i64>) -> String {
    match until {
        None => "Until you clear it".into(),
        Some(t) => {
            let at = local(t).format("%-I:%M %p").to_string();
            if at == "12:00 AM" { "Until midnight".into() } else { format!("Until {at}") }
        }
    }
}

/// What someone says is going on, as it shows here: mine as I set it on this PC, nothing from someone I've
/// blocked.
pub fn of<'a>(st: &'a AppState, m: &'a Member, now: i64) -> Option<&'a str> {
    if m.user_id == st.my_uid {
        mine(st, now).map(|c| c.text.as_str())
    } else if st.blocked.contains(&m.user_id) {
        None
    } else {
        m.saying(now)
    }
}

/// Mine, while it stands.
pub fn mine(st: &AppState, now: i64) -> Option<&CustomStatus> {
    st.my_custom.as_ref().filter(|c| c.stands(now))
}

/// Room around the words in a thought.
const PAD: egui::Vec2 = vec2(11.0, 8.0);

/// How big a thought is with these words in it.
pub fn thought_size(words: &Laid) -> egui::Vec2 {
    (words.size() + PAD * 2.0).max(vec2(34.0, 34.0))
}

/// How a thought looks: someone's own, only an offer to say something, or (`Lit`) under the pointer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Said,
    Offer,
    Lit,
}

/// Someone's words as a thought, its corner at `at`: a bubble, and two small ones down to their picture at
/// its left.
pub fn thought(p: &egui::Painter, at: egui::Pos2, words: &Laid, look: Look) -> Rect {
    let r = Rect::from_min_size(at, thought_size(words));
    let (fill, line) = match look {
        Look::Said => (theme::ELEV(), theme::LINE()),
        Look::Offer => (theme::SIDE(), theme::DIM().gamma_multiply(0.7)),
        Look::Lit => (theme::ELEV2(), theme::LINE()),
    };
    let line = Stroke::new(1.0f32, line);
    p.circle(pos2(r.left() - 5.5, r.bottom() + 5.0), 3.2, fill, line);
    p.circle(pos2(r.left() + 4.0, r.bottom() - 1.0), 6.0, fill, line);
    p.rect(r, theme::r(12), fill, line, egui::StrokeKind::Inside);
    // (The nearer small one runs into the bubble: no line between them.)
    p.circle_filled(pos2(r.left() + 5.5, r.bottom() - 3.5), 4.2, fill);
    words.paint(p, r.center() - words.size() / 2.0);
    r
}

/// The top of someone's card: where their picture goes, and whether mine was clicked, to say something
/// else.
pub struct OnCard {
    pub at: egui::Pos2,
    pub clicked: bool,
}

/// The top of a profile card (260 across): room for their picture, 72 by 72, and what they say by it. On
/// mine there's an offer to say something while I say nothing, and a click on either sets it.
pub fn on_card(ui: &mut egui::Ui, st: &AppState, uid: &str, member: Option<&Member>) -> OnCard {
    let me = uid == st.my_uid;
    let says = member.and_then(|m| of(st, m, pyr_proto::now_ms()));
    let Some(words) = says.or(me.then(idea)) else {
        let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
        return OnCard { at: r.min, clicked: false };
    };
    let ink = if says.is_some() { theme::TEXT() } else { theme::MUTED() };
    let words = Laid::new(ui.painter(), words, theme::font(13.0), ink, 260.0 - 86.0 - 2.0 * PAD.x, 5);
    let size = thought_size(&words);
    let (r, _) = ui.allocate_exact_size(vec2(260.0, (size.y + 12.0).max(72.0)), Sense::hover());
    let at = pos2(r.left() + 86.0, r.top() + 4.0);
    let resp = ui.interact(Rect::from_min_size(at, size), ui.id().with("says"), if me { Sense::click() } else { Sense::hover() });
    let look = if me && resp.hovered() { Look::Lit } else if says.is_some() { Look::Said } else { Look::Offer };
    thought(ui.painter(), at, &words, look);
    let clicked = if me {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if says.is_some() { "Change your status" } else { "Set a custom status" }).clicked()
    } else {
        if let Some(t) = says.filter(|_| words.cut()) {
            resp.on_hover_text(emoji::without_emoji(t));
        }
        false
    };
    OnCard { at: r.min, clicked }
}

/// A wide button in the accent with an icon before its words.
pub(crate) fn icon_primary(ui: &mut egui::Ui, text: &str, draw: impl FnOnce(&egui::Painter, Rect, Color32)) -> egui::Response {
    let resp = ui.add(theme::primary_button("").min_size(vec2(ui.available_width(), 32.0)));
    let ink = theme::on_ember();
    let g = ui.painter().layout_no_wrap(text.to_string(), theme::bold_font(14.0), ink);
    let w = 15.0 + 8.0 + g.size().x;
    let x = resp.rect.center().x - w / 2.0;
    draw(ui.painter(), Rect::from_center_size(pos2(x + 7.5, resp.rect.center().y), vec2(15.0, 15.0)), ink);
    ui.painter().galley(pos2(x + 23.0, resp.rect.center().y - g.size().y / 2.0), g, ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One of a few to choose from, side by side. Whether it was clicked.
fn chip(ui: &mut egui::Ui, text: &str, on: bool) -> bool {
    let ink = if on { theme::on_ember() } else { theme::TEXT() };
    let words = ui.painter().layout_no_wrap(text.to_string(), if on { theme::bold_font(13.0) } else { theme::font(13.0) }, ink);
    let (r, resp) = ui.allocate_exact_size(vec2(words.size().x + 24.0, 29.0), Sense::click());
    let fill = if on { theme::EMBER() } else if resp.hovered() { theme::HOVER() } else { theme::ELEV() };
    ui.painter().rect_filled(r, theme::r(14), fill);
    ui.painter().galley(r.center() - words.size() / 2.0, words, ink);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The row of my status menu with it: what I say now and till when, with a cross to clear it, or the offer
/// to. `Some(true)`: open its window; `Some(false)`: clear it.
pub fn menu_row(ui: &mut egui::Ui, st: &AppState) -> Option<bool> {
    let now = pyr_proto::now_ms();
    let mine = mine(st, now);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    let bin = Rect::from_center_size(pos2(r.right() - 17.0, r.center().y), vec2(24.0, 24.0));
    let clear = mine.map(|_| ui.interact(bin, resp.id.with("clear"), Sense::click()).on_hover_text("Clear status"));
    let on_clear = clear.as_ref().is_some_and(|c| c.hovered());
    let p = ui.painter();
    if resp.hovered() || on_clear {
        p.rect_filled(r, theme::r(6), theme::HOVER());
    }
    icons::smile(p, Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(16.0, 16.0)), theme::MUTED());
    let (x, w) = (r.left() + 32.0, r.width() - 32.0 - if mine.is_some() { 36.0 } else { 8.0 });
    let (first, second) = match mine {
        Some(c) => (c.text.as_str(), till(c.until)),
        None => ("Set a custom status", idea().into()),
    };
    emoji::paint_text(p, pos2(x, r.center().y - 8.0), Align2::LEFT_CENTER, first, theme::bold_font(13.5), theme::TEXT(), Some(w));
    p.text(pos2(x, r.center().y + 9.0), Align2::LEFT_CENTER, second, theme::font(11.5), theme::MUTED());
    if mine.is_some() {
        icons::close(p, bin.shrink(6.0), if on_clear { theme::TEXT() } else { theme::DIM() });
    }
    if clear.is_some_and(|c| c.clicked()) {
        Some(false)
    } else {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked().then_some(true)
    }
}

impl PyrApp {
    /// Opens Set a custom status, with the one that stands in it to change.
    pub(crate) fn open_custom_status(&mut self, st: &AppState) {
        let (text, after) = match mine(st, pyr_proto::now_ms()) {
            Some(c) => (c.text.clone(), c.until.map_or(After::Never, After::At)),
            None => (String::new(), After::Never),
        };
        self.ui.dialog = Some(Dialog::CustomStatus { text, after });
    }

    /// Set a custom status: how it'll look, its words, how long it stays.
    pub(crate) fn custom_status_dialog(&mut self, ui: &mut egui::Ui, st: &AppState, mut text: String, mut after: After, acts: &mut Vec<Act>, close: &mut bool) {
        let now = pyr_proto::now_ms();
        // (The time it had went by with the window open.)
        if matches!(after, After::At(t) if t <= now) {
            after = After::Never;
        }
        crate::compact::dialog_width(ui, 440.0);
        title(ui, "Set a custom status");
        ui.add_space(4.0);
        self.custom_status_preview(ui, st, &text);
        ui.horizontal(|ui| {
            ui.vertical(|ui| field_label(ui, "What's going on?"));
            // (How much more fits, once that's little.)
            let left = CUSTOM_STATUS_MAX.saturating_sub(text.chars().count());
            if left <= 20 {
                ui.with_layout(Layout::right_to_left(Align::Max), |ui| {
                    ui.add_space(46.0);
                    ui.label(RichText::new(format!("{left} left")).size(12.0).color(if left == 0 { theme::LIVE() } else { theme::DIM() }));
                });
            }
        });
        let (enter, id) = self.custom_status_box(ui, st, &mut text, acts);
        field_label(ui, "Clear after");
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            if let After::At(t) = after {
                chip(ui, &till(Some(t)), true);
            }
            for (a, name) in AFTER {
                if chip(ui, name, after == a) {
                    after = a;
                    ui.memory_mut(|m| m.request_focus(id));
                }
            }
        });
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            if ui.add(theme::primary_button("Save").min_size(vec2(100.0, 34.0))).clicked() || enter {
                acts.push(Act::SayCustom { text: Some(text.clone()), until: after.until(now) });
                *close = true;
            }
            if ui.button("Cancel").clicked() {
                *close = true;
            }
            if mine(st, now).is_some() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let b = ui.add(egui::Button::new(RichText::new("Clear status").color(theme::LIVE())).frame(false));
                    if b.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        acts.push(Act::SayCustom { text: None, until: None });
                        *close = true;
                    }
                });
            }
        });
        if let Some(note) = crate::app::not_yet_on(st, CUSTOM_STATUS_FEATURE) {
            ui.add_space(8.0);
            ui.label(RichText::new(note).size(12.0).color(theme::DIM()));
        }
        if !*close {
            self.ui.dialog = Some(Dialog::CustomStatus { text, after });
        }
    }

    /// How it'll look: my picture, and what I'm typing as a thought by it.
    fn custom_status_preview(&mut self, ui: &mut egui::Ui, st: &AppState, text: &str) {
        let w = ui.available_width();
        // (As people get it: on one line, nothing unseen in it.)
        let said = CustomStatus::new(text, None);
        let (words, ink) = said.as_ref().map_or((idea(), theme::DIM()), |c| (c.text.as_str(), theme::TEXT()));
        let words = Laid::new(ui.painter(), words, theme::font(14.0), ink, w - 78.0 - 16.0 - 2.0 * PAD.x, 4);
        let size = thought_size(&words);
        let (r, _) = ui.allocate_exact_size(vec2(w, (size.y + 40.0).max(76.0)), Sense::hover());
        ui.painter().rect_filled(r, theme::r(8), theme::SIDE_DARK());
        let c = pos2(r.left() + 37.0, r.top() + 38.0);
        let face = self.my_face_moving(ui.ctx(), true);
        avatar(ui.painter(), c, 21.0, &st.my_uid, &st.my_name, false, theme::SIDE_DARK(), face);
        status_dot(ui.painter(), c + vec2(15.5, 15.5), Presence::mine(st), theme::SIDE_DARK());
        thought(ui.painter(), pos2(r.left() + 78.0, r.top() + 13.0), &words, if said.is_some() { Look::Said } else { Look::Offer });
    }

    /// Its words: a box with the emoji in color, and the emoji button by it. Whether Enter was pressed in
    /// it, and the box's id.
    fn custom_status_box(&mut self, ui: &mut egui::Ui, st: &AppState, text: &mut String, acts: &mut Vec<Act>) -> (bool, egui::Id) {
        let id = egui::Id::new("custom-status-text");
        let was_picking = crate::dialogs::picking_emoji(ui.ctx(), "custom-status");
        ui.horizontal(|ui| {
            // (The box's own margins are around its width.)
            let w = (ui.available_width() - 44.0 - 20.0).max(80.0);
            let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                let job = crate::chat::composer_job(buf.as_str(), wrap);
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let out = egui::TextEdit::singleline(text)
                .id(id)
                .hint_text(idea())
                .char_limit(CUSTOM_STATUS_MAX)
                .desired_width(w)
                .min_size(vec2(0.0, 38.0))
                .vertical_align(Align::Center)
                .margin(egui::Margin::symmetric(10, 6))
                .font(theme::font(14.5))
                .layouter(&mut layouter)
                .show(ui);
            // The emoji themselves, over the room the text leaves for them.
            let found = emoji::find_all(out.galley.text());
            let starts: Vec<usize> = found.iter().map(|f| f.0).collect();
            let p = ui.painter().with_clip_rect(out.text_clip_rect);
            for (r, f) in emoji::placed(&out.galley, &starts).into_iter().zip(&found) {
                if r.is_positive() {
                    emoji::paint(&p, r.translate(out.galley_pos.to_vec2()), &f.2, &mut |_| None);
                }
            }
            crate::textbox::menu(ui, &out.response, text, true);
            if let Some(e) = self.emoji_beside(ui, st, "custom-status", acts) {
                crate::dialogs::insert_at_cursor(ui.ctx(), id, text, &e);
                // (Not past what may be said: what's typed stops there by itself.)
                *text = text.chars().take(CUSTOM_STATUS_MAX).collect();
                ui.memory_mut(|m| m.request_focus(id));
            }
        });
        let picking = crate::dialogs::picking_emoji(ui.ctx(), "custom-status");
        // (Enter in the emoji picker's search picks one there. The cursor's in the box from the start.)
        let enter = !was_picking && !picking && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if !enter && !picking && !was_picking && ui.memory(|m| m.focused().is_none()) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        (enter, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_when_it_was_said_to() {
        let now = 1_766_500_000_000;
        assert_eq!(After::Never.until(now), None);
        assert_eq!(After::Minutes(30).until(now), Some(now + 1_800_000));
        assert_eq!(After::Minutes(240).until(now), Some(now + 14_400_000));
        // Today's is the coming midnight here, whatever the time zone and the time.
        for h in 0..26 {
            let t = now + h * 3_600_000 + 1;
            let end = After::Today.until(t).unwrap();
            assert!(end > t && end - t <= 25 * 3_600_000, "{h}");
            assert_eq!(local(end - 1).date_naive(), local(t).date_naive(), "{h}");
            assert_ne!(local(end).date_naive(), local(t).date_naive(), "{h}");
            assert_eq!(till(Some(end)), "Until midnight", "{h}");
        }
        assert_eq!(After::At(5).until(now), Some(5));
        assert_eq!(till(None), "Until you clear it");
        assert!(till(Some(now)).starts_with("Until ") && till(Some(now)).ends_with('M'));
    }

    /// Mine shows as I set it here, theirs as their server says, and nothing of someone I've blocked.
    #[test]
    fn whose_shows() {
        let mut st = AppState { my_uid: "me".into(), ..Default::default() };
        let said = |t: &str, until| CustomStatus::new(t, until);
        let m = |id: &str, custom| Member { user_id: id.into(), online: true, custom, ..Default::default() };
        let me = m("me", said("what the server has", None));
        assert_eq!(of(&st, &me, 10), None);
        st.my_custom = said("cooking 🍝", Some(20));
        assert_eq!((of(&st, &me, 10), of(&st, &me, 20)), (Some("cooking 🍝"), None));
        let gonz = m("gonz", said("at work", Some(20)));
        assert_eq!((of(&st, &gonz, 10), of(&st, &gonz, 20)), (Some("at work"), None));
        st.blocked.insert("gonz".into());
        assert_eq!(of(&st, &gonz, 10), None);
    }
}
