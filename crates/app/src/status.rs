//! A custom status, like Discord's: a line of your own that shows under your name, set from the
//! menu on your picture, your own profile card, or Settings. It can go by itself after a while.
//! What the servers do with it: `CUSTOM_STATUS_FEATURE`.

use chrono::{Local, TimeZone};
use eframe::egui::{self, Align2, Color32, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::state::AppState;
use pyr_proto::control::{CUSTOM_STATUS_FEATURE, CUSTOM_STATUS_MAX, Member};

use crate::app::{Act, Dialog, Presence, PyrApp, avatar, status_dot};
use crate::{icons, theme};

/// When a status goes by itself: what's offered, in the order it is.
const CLEAR: [&str; 5] = ["Don't clear", "30 minutes", "1 hour", "4 hours", "Today"];
/// As it was: a status being changed that already goes at some time.
const AS_IT_WAS: u8 = CLEAR.len() as u8;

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

/// Someone's status as it shows here (nobody's I've blocked). Mine is what's set on this PC, or on
/// another of mine.
pub(crate) fn of<'a>(st: &'a AppState, m: &'a Member) -> &'a str {
    if m.user_id == st.my_uid && !st.settings.status_text.is_empty() {
        return &st.settings.status_text;
    }
    let blocked = st.relation(&m.user_id) == Some(pyr_proto::control::RelationKind::Blocked);
    if blocked { "" } else { &m.status }
}

/// Which of my servers don't pass a status on yet, in words (none: they all do).
fn older(st: &AppState) -> Option<String> {
    let old: Vec<&str> = st.servers.iter().filter(|s| s.status.is_connected() && !s.has(CUSTOM_STATUS_FEATURE)).map(|s| s.name.as_str()).collect();
    match old.as_slice() {
        [] => None,
        [one] => Some(format!("{one} runs an older Pyr: people there won't see it until that server is updated.")),
        [one, rest @ ..] => Some(format!("{one} and {} more run an older Pyr: people there won't see it until those servers are updated.", rest.len())),
    }
}

/// When a status set `now` with `clear` goes (ms since 1970; 0: it doesn't).
fn until(clear: u8, now: i64, was: i64) -> i64 {
    const MIN: i64 = 60_000;
    match clear {
        1 => now + 30 * MIN,
        2 => now + 60 * MIN,
        3 => now + 240 * MIN,
        // (Midnight here; where the clocks skip it, a day from now.)
        4 => Local
            .timestamp_millis_opt(now)
            .single()
            .and_then(|t| t.date_naive().succ_opt()?.and_hms_opt(0, 0, 0)?.and_local_timezone(Local).earliest())
            .map_or(now + 1440 * MIN, |t| t.timestamp_millis()),
        AS_IT_WAS => was,
        _ => 0,
    }
}

/// "at 5:30 PM", or with its day when that isn't today.
fn at_time(ms: i64) -> String {
    let Some(t) = Local.timestamp_millis_opt(ms).single() else { return String::new() };
    let today = t.date_naive() == Local::now().date_naive();
    t.format(if today { "at %-I:%M %p" } else { "%a at %-I:%M %p" }).to_string()
}

/// The dialog for setting it, with what it is now.
pub(crate) fn dialog(st: &AppState) -> Dialog {
    let (text, until) = (st.settings.status_text.clone(), st.settings.status_until);
    Dialog::CustomStatus { text, until, clear: if until != 0 { AS_IT_WAS } else { 0 } }
}

/// A thought, in a bubble with two little ones leading to it from a picture on its left. `hollow`:
/// it's only an offer to say something. Its place, clickable.
pub(crate) fn bubble(ui: &mut egui::Ui, text: &str, hollow: bool, width: f32, sense: Sense) -> egui::Response {
    let font = theme::font(13.0);
    let fill = if hollow { theme::SIDE() } else { theme::ELEV() };
    let ink = if hollow { theme::MUTED() } else { theme::TEXT() };
    // (Drawn after what's in it is measured.)
    let under = ui.painter().add(egui::Shape::Noop);
    let little = ui.painter().add(egui::Shape::Noop);
    let little2 = ui.painter().add(egui::Shape::Noop);
    let inner = egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 12, top: 8, bottom: 8 }).outer_margin(egui::Margin { left: 12, right: 0, top: 0, bottom: 8 }).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.horizontal(|ui| {
            let mut room = width - 36.0;
            if hollow {
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 7.0, theme::MUTED());
                for d in [vec2(4.0, 0.0), vec2(0.0, 4.0)] {
                    ui.painter().line_segment([r.center() - d, r.center() + d], Stroke::new(1.8f32, theme::SIDE()));
                }
                room -= 20.0;
            }
            crate::emoji::label(ui, text, font, ink, Some(room), &mut |_| None);
        });
    });
    let all = inner.response.rect;
    let r = Rect::from_min_max(all.min + vec2(12.0, 0.0), all.max - vec2(0.0, 8.0));
    let resp = ui.interact(r, ui.id().with("status-bubble"), sense);
    let lit = sense.senses_click() && resp.hovered();
    let fill = if lit { theme::ELEV2() } else { fill };
    let line = Stroke::new(1.0f32, if hollow { theme::DIM().gamma_multiply(0.7) } else { theme::LINE() });
    ui.painter().set(under, egui::epaint::RectShape::new(r, theme::r(14), fill, line, StrokeKind::Inside));
    ui.painter().set(little, egui::epaint::CircleShape { center: pos2(r.left() + 3.0, r.bottom() + 1.0), radius: 5.0, fill, stroke: line });
    ui.painter().set(little2, egui::epaint::CircleShape { center: pos2(r.left() - 6.0, r.bottom() + 6.0), radius: 2.8, fill, stroke: line });
    if lit { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// A row of choices, one lit: which was clicked.
fn chips(ui: &mut egui::Ui, all: &[(u8, String)], on: u8) -> Option<u8> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (id, text) in all {
            let on = *id == on;
            let g = ui.painter().layout_no_wrap(text.clone(), theme::font(13.0), if on { theme::on_ember() } else { theme::BODY() });
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 22.0, 30.0), Sense::click());
            let fill = if on { theme::EMBER() } else if resp.hovered() { theme::ELEV2() } else { theme::ELEV() };
            ui.painter().rect_filled(r, theme::r(15), fill);
            ui.painter().galley(r.center() - g.size() / 2.0, g, theme::TEXT());
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                picked = Some(*id);
            }
        }
    });
    picked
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

/// The top of the menu on my picture: my status, or an offer to set one. True when clicked.
pub(crate) fn menu_row(ui: &mut egui::Ui, st: &AppState) -> bool {
    let text = st.settings.status_text.as_str();
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, theme::r(6), theme::HOVER());
    }
    icons::smile(ui.painter(), Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(17.0, 17.0)), theme::MUTED());
    let room = Some(r.width() - 44.0);
    let (first, second) = if text.is_empty() {
        ("Set a custom status".to_string(), idea().to_string())
    } else {
        let when = st.settings.status_until;
        (text.to_string(), if when == 0 { "Your status. Click to change it".into() } else { format!("Clears {}", at_time(when)) })
    };
    crate::emoji::paint_text(ui.painter(), pos2(r.left() + 32.0, r.center().y - 8.0), Align2::LEFT_CENTER, &first, theme::bold_font(13.5), theme::TEXT(), room);
    crate::emoji::paint_text(ui.painter(), pos2(r.left() + 32.0, r.center().y + 9.0), Align2::LEFT_CENTER, &second, theme::font(11.5), theme::MUTED(), room);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A profile card's bubble, beside its picture: what they say, or on mine an offer to say
/// something. True when mine's clicked.
pub(crate) fn on_card(ui: &mut egui::Ui, st: &AppState, uid: &str, member: Option<&Member>) -> bool {
    let mine = uid == st.my_uid;
    let said = member.map_or("", |m| of(st, m));
    if said.is_empty() && !mine {
        return false;
    }
    let w = ui.available_width();
    if said.is_empty() {
        return bubble(ui, idea(), true, w, Sense::click()).on_hover_text("Set a custom status").clicked();
    }
    let resp = bubble(ui, said, false, w, if mine { Sense::click() } else { Sense::hover() });
    mine && resp.on_hover_text("Change your status").clicked()
}

impl PyrApp {
    /// Setting it. Comes back true when it's done with.
    pub(crate) fn custom_status_dialog(&mut self, ui: &mut egui::Ui, st: &AppState, mut text: String, was: i64, mut clear: u8, opened: bool, acts: &mut Vec<Act>) -> bool {
        let mut close = false;
        ui.set_width(440.0);
        crate::dialogs::title(ui, "Set a custom status");
        ui.add_space(6.0);
        // How it'll look, as it's typed.
        egui::Frame::new().fill(theme::SIDE_DARK()).corner_radius(theme::r(10)).inner_margin(16).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(56.0, 60.0), Sense::hover());
                let face = self.my_face_moving(ui.ctx(), true);
                let c = pos2(r.center().x, r.bottom() - 28.0);
                avatar(ui.painter(), c, 26.0, &st.my_uid, &st.my_name, false, theme::SIDE_DARK(), face);
                status_dot(ui.painter(), c + vec2(19.0, 19.0), Presence::mine(st), theme::SIDE_DARK());
                ui.vertical(|ui| {
                    let shown = pyr_proto::control::clean_custom_status(&text);
                    let empty = shown.is_empty();
                    bubble(ui, if empty { idea() } else { &shown }, empty, ui.available_width(), Sense::hover());
                });
            });
        });
        crate::dialogs::field_label(ui, "What's going on?");
        let picker = egui::Id::new(("channel-emoji-open", "status"));
        let picking = |ui: &egui::Ui| ui.data(|d| d.get_temp::<bool>(picker)).unwrap_or(false);
        let was_picking = picking(ui);
        let r = ui.scope(|ui| {
            ui.set_max_width(420.0);
            self.channel_name_input(ui, st, "status", &mut text, idea(), acts)
        });
        let r = r.inner;
        if opened {
            r.request_focus();
        }
        if let Some((i, _)) = text.char_indices().nth(CUSTOM_STATUS_MAX) {
            text.truncate(i);
        }
        let enter = !was_picking && !picking(ui) && ui.input(|i| i.key_pressed(egui::Key::Enter));
        crate::dialogs::field_label(ui, "Clear after");
        ui.add_space(2.0);
        let mut all: Vec<(u8, String)> = CLEAR.iter().enumerate().map(|(i, t)| (i as u8, t.to_string())).collect();
        if was != 0 {
            all.insert(0, (AS_IT_WAS, format!("As it was ({})", at_time(was))));
        }
        if let Some(c) = chips(ui, &all, clear) {
            clear = c;
        }
        if let Some(why) = older(st) {
            ui.add_space(8.0);
            ui.add(egui::Label::new(RichText::new(why).size(12.5).color(theme::MUTED())).wrap());
        }
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            if ui.add(theme::primary_button("Save").min_size(vec2(100.0, 34.0))).clicked() || enter {
                acts.push(Act::SetCustomStatus { until: until(clear, pyr_proto::now_ms(), was), text: text.clone() });
                close = true;
            }
            if ui.button("Cancel").clicked() {
                close = true;
            }
            if !st.settings.status_text.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Clear status").color(theme::LIVE())).frame(false)).clicked() {
                        acts.push(Act::SetCustomStatus { text: String::new(), until: 0 });
                        close = true;
                    }
                });
            }
        });
        if !close {
            self.ui.dialog = Some(Dialog::CustomStatus { text, until: was, clear });
        }
        close
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_when_it_says() {
        let now = pyr_proto::now_ms();
        assert_eq!((until(0, now, 7), until(AS_IT_WAS, now, 7)), (0, 7));
        assert_eq!((until(1, now, 0) - now, until(2, now, 0) - now, until(3, now, 0) - now), (1_800_000, 3_600_000, 14_400_000));
        // Today: the next midnight, never more than a day (and an hour, when the clocks go back).
        let today = until(4, now, 0);
        assert!(today > now && today - now <= 25 * 3_600_000);
        assert_eq!(Local.timestamp_millis_opt(today - 1).unwrap().date_naive(), Local.timestamp_millis_opt(now).unwrap().date_naive());
    }

    #[test]
    fn mine_shows_at_once_and_a_blocked_persons_never() {
        let mut st = AppState { my_uid: "me".into(), ..Default::default() };
        let m = |uid: &str, status: &str| Member { user_id: uid.into(), status: status.into(), ..Default::default() };
        assert_eq!(of(&st, &m("me", "from my other PC")), "from my other PC");
        st.settings.status_text = "here".into();
        assert_eq!(of(&st, &m("me", "from my other PC")), "here");
        assert_eq!(of(&st, &m("them", "hello")), "hello");
    }
}
