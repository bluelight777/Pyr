//! The top of a server's sidebar, like Discord's: its name, and a menu of what can be done with it
//! under it; and the headings of its channel categories, which close when they're clicked.

use std::f32::consts::FRAC_PI_2;

use eframe::egui::{self, Align, Align2, Layout, Rect, Sense, Stroke, pos2, vec2};
use pyr_engine::state::{AppState, ServerView};
use pyr_proto::control::{Channel, ChannelKind, perm};

use crate::app::{Act, ChannelAccess, Dialog, PyrApp, icon_button};
use crate::{icons, theme};

/// What a category's called in `Settings::closed_categories`.
fn category(key: &str, kind: ChannelKind) -> String {
    format!("{key} {}", if kind == ChannelKind::Voice { "voice" } else { "text" })
}

pub(crate) fn is_closed(st: &AppState, key: &str, kind: ChannelKind) -> bool {
    st.settings.closed_categories.contains(&category(key, kind))
}

/// Closes a category, or opens it again.
pub(crate) fn toggle(s: &mut pyr_engine::config::Settings, key: &str, kind: ChannelKind) {
    let c = category(key, kind);
    if !s.closed_categories.remove(&c) {
        s.closed_categories.insert(c);
    }
}

/// Whether a channel's left out of the list: its category's closed, or it's muted and those are
/// hidden. Never one that's open or that I'm in a call in, or that has something new for me.
pub(crate) fn left_out(st: &AppState, s: &ServerView, c: &Channel, open: bool) -> bool {
    let mentioned = s.mentions.get(&c.id).is_some_and(|n| *n > 0);
    let in_it = st.call.as_ref().is_some_and(|x| x.server_key == s.key && x.channel_id == c.id);
    if open || in_it || mentioned {
        return false;
    }
    // (Muted by itself: with the whole server muted they'd all be gone.)
    let muted = st.muted_channels.contains(&(s.key.clone(), c.id));
    if muted && st.settings.hide_muted.contains(&s.key) {
        return true;
    }
    is_closed(st, &s.key, c.kind) && (muted || !s.unread.contains(&c.id))
}

/// Whether some of the list may be left out (then it can't be dragged into another order: where
/// the others are couldn't be seen).
pub(crate) fn partial(st: &AppState, key: &str, kind: ChannelKind) -> bool {
    is_closed(st, key, kind) || st.settings.hide_muted.contains(key)
}

/// A row of the menu, its icon at the right.
fn item(ui: &mut egui::Ui, text: &str, draw: impl FnOnce(&egui::Painter, Rect, egui::Color32)) -> bool {
    let resp = ui.button(text);
    paint_icon(ui, &resp, theme::MUTED(), draw);
    if resp.clicked() {
        ui.close();
    }
    resp.clicked()
}

fn paint_icon(ui: &egui::Ui, resp: &egui::Response, c: egui::Color32, draw: impl FnOnce(&egui::Painter, Rect, egui::Color32)) {
    let c = if resp.hovered() { theme::on_ember() } else { c };
    draw(ui.painter(), Rect::from_center_size(pos2(resp.rect.right() - 18.0, resp.rect.center().y), vec2(16.0, 16.0)), c);
}

/// A server in a few lines, to paste somewhere. (Not its address: that's what an invite's for.)
fn info(s: &ServerView) -> String {
    let n = |k: ChannelKind| s.channels.iter().filter(|c| c.kind == k).count();
    let online = s.members.values().filter(|m| m.online).count();
    let mut out = format!("{}\n", s.name);
    if !s.info.description.is_empty() {
        out += &format!("{}\n", s.info.description);
    }
    out += &format!("{} members, {online} online\n{} text channels, {} voice channels", s.members.len(), n(ChannelKind::Text), n(ChannelKind::Voice));
    if let Some(o) = s.members.values().find(|m| m.role == pyr_proto::control::Role::Owner) {
        out += &format!("\nOwner: {}", o.name);
    }
    out
}

impl PyrApp {
    pub(crate) fn server_header(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        let all = ui.max_rect().expand2(vec2(16.0, 0.0));
        let resp = ui.interact(all, ui.id().with("server-name"), Sense::click());
        #[cfg(feature = "shots")]
        ui.data_mut(|d| d.insert_temp(egui::Id::new("server-menu"), egui::Popup::default_response_id(&resp)));
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
        if open || resp.hovered() {
            ui.painter().rect_filled(all, 0.0, theme::HOVER());
        }
        ui.horizontal_centered(|ui| {
            let room = ui.available_width() - 26.0 - 30.0;
            let name = crate::emoji::label_line(ui, &s.name, theme::bold_font(15.5), theme::TEXT(), room, &mut |_| None);
            let turn = ui.ctx().animate_bool_with_time(resp.id.with("turn"), open, 0.12);
            let at = Rect::from_center_size(pos2(name.rect.right() + 14.0, all.center().y), vec2(12.0, 12.0));
            icons::chevron(ui.painter(), at, if open || resp.hovered() { theme::TEXT() } else { theme::MUTED() }, turn * 2.0 * FRAC_PI_2);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, 26.0, "Invite people", false, |p, r, c| icons::plus(p, r, c, 2.0)).clicked() {
                    acts.extend(crate::dialogs::open_invite(&mut self.ui.dialog, &s.key));
                }
            });
        });
        ui.painter().line_segment([all.left_bottom(), all.right_bottom()], Stroke::new(1.0f32, theme::SHADOW_LINE()));
        egui::Popup::menu(&resp).align(egui::RectAlign::BOTTOM).gap(6.0).width(224.0).show(|ui| {
            crate::menu::style(ui);
            self.server_items(ui, st, s, acts);
        });
    }

    fn server_items(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        let key = &s.key;
        if item(ui, "Invite people", icons::add_person) {
            acts.extend(crate::dialogs::open_invite(&mut self.ui.dialog, key));
        }
        // (The first of its pages I may see.)
        let tab = [(s.can(perm::MANAGE_SERVER), 0), (s.can(perm::MANAGE_ROLES), 1), (s.can(perm::MANAGE_EMOJI), 2), (s.can_see_audit_log(), 8)].into_iter().find(|t| t.0);
        if let Some((_, tab)) = tab {
            if item(ui, "Server settings", icons::gear) {
                self.ui.dialog = Some(Dialog::ServerSettings { key: key.clone(), name: s.name.clone(), tab });
            }
        }
        if s.can(perm::MANAGE_CHANNELS) && item(ui, "Create channel", |p, r, c| icons::plus(p, r, c, 1.8)) {
            self.ui.dialog = Some(Dialog::CreateChannel { key: key.clone(), kind: ChannelKind::Text, name: String::new(), access: ChannelAccess::default() });
        }
        if !s.status.is_connected() && item(ui, "Reconnect", |p, r, c| icons::refresh(p, r, c, 0.0)) {
            acts.push(Act::Retry(key.clone()));
        }
        ui.separator();
        if item(ui, "Notification settings", icons::bell) {
            self.ui.dialog = Some(Dialog::Settings { tab: 4 });
        }
        let muted = st.muted_servers.contains(key);
        if crate::menu::check(ui, muted, "Mute server", false).on_hover_text("No message sounds or unread dots (mentions still ping)").clicked() {
            acts.push(Act::MuteChat { key: key.clone(), channel: None, muted: !muted });
        }
        let hiding = st.settings.hide_muted.contains(key);
        if crate::menu::check(ui, hiding, "Hide muted channels", false).on_hover_text("Channels you've muted leave the list (they come back when someone mentions you)").clicked() {
            acts.push(Act::HideMuted { key: key.clone(), hide: !hiding });
        }
        ui.separator();
        if item(ui, "Edit profile", icons::pencil) {
            self.ui.dialog = Some(Dialog::Settings { tab: 0 });
        }
        if item(ui, "Copy server info", icons::info) {
            acts.push(Act::Copy(info(s)));
        }
        ui.separator();
        let leave = crate::menu::danger(ui, "Leave server");
        let ink = if leave.hovered() { egui::Color32::WHITE } else { theme::LIVE() };
        icons::leave(ui.painter(), Rect::from_center_size(pos2(leave.rect.right() - 18.0, leave.rect.center().y), vec2(16.0, 16.0)), ink);
        if leave.clicked() {
            self.ui.dialog = Some(Dialog::LeaveServer { key: key.clone(), name: s.name.clone() });
            ui.close();
        }
    }

    /// A category's heading: click it to close the category, or open it again. `away`: how many
    /// people are in voice channels it isn't showing.
    pub(crate) fn category_heading(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, kind: ChannelKind, away: usize, acts: &mut Vec<Act>) {
        let closed = is_closed(st, &s.key, kind);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
        let resp = ui.interact(r, ui.id().with(("category", kind == ChannelKind::Voice)), Sense::click());
        let c = if resp.hovered() { theme::TEXT() } else { theme::DIM() };
        let turn = ui.ctx().animate_bool_with_time(resp.id.with("turn"), closed, 0.12);
        icons::chevron(ui.painter(), Rect::from_center_size(pos2(r.left() + 9.0, r.center().y), vec2(9.0, 9.0)), c, -FRAC_PI_2 * turn);
        let label = if kind == ChannelKind::Text { "TEXT CHANNELS" } else { "VOICE CHANNELS" };
        let t = ui.painter().text(pos2(r.left() + 18.0, r.center().y), Align2::LEFT_CENTER, label, theme::bold_font(11.5), c);
        if away > 0 {
            let at = pos2(t.right() + 16.0, r.center().y);
            icons::people(ui.painter(), Rect::from_center_size(at, vec2(13.0, 13.0)), theme::ONLINE());
            ui.painter().text(at + vec2(10.0, 0.0), Align2::LEFT_CENTER, away.to_string(), theme::bold_font(11.5), theme::ONLINE());
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            acts.push(Act::ToggleCategory { key: s.key.clone(), kind });
        }
        if s.can(perm::MANAGE_CHANNELS) {
            let at = Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), vec2(20.0, 20.0));
            let mut right = ui.new_child(egui::UiBuilder::new().max_rect(at));
            if icon_button(&mut right, 20.0, "Create channel", false, |p, r, c| icons::plus(p, r, c, 1.8)).clicked() {
                self.ui.dialog = Some(Dialog::CreateChannel { key: s.key.clone(), kind, name: String::new(), access: ChannelAccess::default() });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_category_keeps_whats_new_and_whats_open() {
        let mut st = AppState::default();
        let mut s = ServerView::new("k".into(), "K".into(), String::new());
        let c = |id: i64, kind: ChannelKind| Channel { id, name: "c".into(), kind, ..Default::default() };
        let (text, voice) = (c(1, ChannelKind::Text), c(2, ChannelKind::Voice));
        assert!(!left_out(&st, &s, &text, false));
        toggle(&mut st.settings, "k", ChannelKind::Text);
        assert!(left_out(&st, &s, &text, false) && !left_out(&st, &s, &voice, false));
        assert!(!left_out(&st, &s, &text, true), "the open one stays");
        s.unread.insert(1);
        assert!(!left_out(&st, &s, &text, false), "so does one with something new");
        st.muted_channels.insert(("k".into(), 1));
        assert!(left_out(&st, &s, &text, false), "unless it's muted");
        s.mentions.insert(1, 1);
        assert!(!left_out(&st, &s, &text, false), "but a mention's always seen");
        // Hiding muted ones: only those muted by themselves, in an open category too.
        s.mentions.clear();
        toggle(&mut st.settings, "k", ChannelKind::Text);
        assert!(!left_out(&st, &s, &text, false));
        st.settings.hide_muted.insert("k".into());
        assert!(left_out(&st, &s, &text, false) && !left_out(&st, &s, &voice, false));
        st.muted_servers.insert("k".into());
        assert!(!left_out(&st, &s, &voice, false), "a muted server isn't emptied");
    }
}
