//! The menu under a server's name (0.16.25, Blue, with a picture of it: "make this menu under the server
//! name"): click the name, or the arrow by it, and it drops down under them, as Discord's does. What
//! people may do there, how the server is on this PC (its notifications, muted, its muted channels
//! hidden), my profile, what the server is, and leaving it.
//!
//! What I may not do isn't there: Server settings for those with something to run in them, Create channel
//! for those who may. Its two boxes are ticked without closing it. (gorpnostic made one too, in his pull request:
//! the picture was his, and Reconnect and what's copied are.)

use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, pos2, vec2};
use pyr_engine::config::Pings;
use pyr_engine::state::{AppState, ServerView};
use pyr_proto::control::{ChannelKind, perm};

use crate::app::{Act, ChannelAccess, Dialog, PyrApp};
use crate::{icons, theme};

/// How tall one of its rows is.
const ROW: f32 = 30.0;

/// The tab of Server settings that's mine to use: what runs the server, its roles, its emoji and sounds,
/// or its audit log. None: none of it is.
pub fn settings_tab(s: &ServerView) -> Option<u8> {
    if s.can(perm::MANAGE_SERVER) {
        Some(0)
    } else if s.can(perm::MANAGE_ROLES) {
        Some(1)
    } else if s.can(perm::MANAGE_EMOJI) {
        Some(2)
    } else if s.can_see_audit_log() {
        Some(8)
    } else {
        None
    }
}

/// What Copy server info copies: the server in a few lines, to paste somewhere. (Not where it is: that's
/// what an invite's for.)
pub fn info_text(s: &ServerView) -> String {
    let n = |k: ChannelKind| s.channels.iter().filter(|c| c.kind == k).count();
    let many = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    let mut t = vec![s.name.clone()];
    if !s.info.description.is_empty() {
        t.push(s.info.description.clone());
    }
    t.push(format!("{}, {} online", many(s.members.len(), "member"), s.members.values().filter(|m| m.online).count()));
    t.push(format!("{}, {}", many(n(ChannelKind::Text), "text channel"), many(n(ChannelKind::Voice), "voice channel")));
    if let Some(o) = s.members.values().find(|m| m.role == pyr_proto::control::Role::Owner) {
        t.push(format!("Owner: {}", o.name));
    }
    if !s.version.is_empty() {
        t.push(format!("Pyr {}", s.version));
    }
    t.join("\n")
}

/// One of its rows: what it says, its picture on the right, red for what can't be undone.
fn row(ui: &mut egui::Ui, text: &str, red: bool, icon: impl FnOnce(&egui::Painter, Rect, Color32)) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let hot = resp.hovered();
    let (fill, ink, pic) = match (hot, red) {
        (true, true) => (theme::LIVE(), Color32::WHITE, Color32::WHITE),
        (true, false) => (theme::EMBER(), theme::on_ember(), theme::on_ember()),
        (false, true) => (Color32::TRANSPARENT, theme::LIVE(), theme::LIVE()),
        (false, false) => (Color32::TRANSPARENT, theme::TEXT(), theme::MUTED()),
    };
    let p = ui.painter();
    p.rect_filled(r, crate::theme::r(6), fill);
    p.text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, text, theme::font(14.0), ink);
    icon(p, Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), vec2(18.0, 18.0)), pic);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn line(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().line_segment([pos2(r.left() + 8.0, r.center().y), pos2(r.right() - 8.0, r.center().y)], Stroke::new(1.0f32, theme::LINE()));
}

impl PyrApp {
    /// The server's name at the top of its channel list, with the arrow that says there's a menu under it,
    /// in `r` (its left part: what's to the right of `right` is something else's). Clicked: the menu.
    pub(crate) fn server_name(&mut self, ui: &mut egui::Ui, s: &ServerView, r: Rect, right: f32) {
        let mine = Rect::from_min_max(r.min, pos2(right, r.bottom()));
        let resp = ui.interact(mine, ui.id().with("server-name"), Sense::click());
        let open = self.ui.server_menu.as_deref() == Some(s.key.as_str());
        let p = ui.painter();
        if resp.hovered() || open {
            p.rect_filled(r, 0.0, theme::HOVER().gamma_multiply(if open { 0.8 } else { 0.5 }));
        }
        // (The arrow right after the name, however long; the name cut short to leave it room.)
        let x = r.left() + 16.0;
        let mut job = egui::text::LayoutJob::simple_singleline(s.name.clone(), theme::bold_font(15.5), theme::TEXT());
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - x - 30.0).max(40.0));
        let g = p.layout_job(job);
        let end = x + g.size().x;
        p.galley(pos2(x, r.center().y - g.size().y / 2.0), g, theme::TEXT());
        let turn = ui.ctx().animate_bool_with_time(resp.id.with("turn"), open, 0.14);
        let at = Rect::from_center_size(pos2(end + 14.0, r.center().y), vec2(12.0, 12.0));
        icons::chevron(p, at, if resp.hovered() || open { theme::TEXT() } else { theme::MUTED() }, std::f32::consts::PI * turn);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.ui.server_menu = if open { None } else { Some(s.key.clone()) };
        }
        self.ui.server_name_at = Some(r);
    }

    /// The menu under the server's name, while it's open.
    pub(crate) fn server_menu(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        let Some(key) = self.ui.server_menu.clone() else { return };
        // (Another server chosen, a page or a window over it, or the server gone: it's shut.)
        let Some(s) = st.server(&key).filter(|_| self.ui.server.as_deref() == Some(key.as_str()) && !self.ui.home && !self.ui.plugins_open && self.ui.dialog.is_none()) else {
            self.ui.server_menu = None;
            return;
        };
        let Some(under) = self.ui.server_name_at else { return };
        let shown = st.shown(&key);
        let muted = st.muted_servers.contains(&key);
        let mut done = false;
        let area = egui::Area::new(egui::Id::new("server-menu")).order(egui::Order::Foreground).fixed_pos(pos2(under.left() + 8.0, under.bottom() + 6.0)).constrain(true).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).fill(theme::SIDE_DARK()).inner_margin(6).corner_radius(8).show(ui, |ui| {
                // (As wide as the channel list, or as its longest words need: some skins' letters are wide.)
                let need = ["Notification settings", "Hide muted channels"].map(|t| ui.painter().layout_no_wrap(t.into(), theme::font(14.0), theme::TEXT()).size().x + 56.0);
                ui.set_width((under.width() - 16.0 - 14.0).max(need[0]).max(need[1]));
                ui.spacing_mut().item_spacing.y = 1.0;
                if row(ui, "Invite people", false, icons::add_person) {
                    acts.extend(crate::dialogs::open_invite(&mut self.ui.dialog, &key));
                    done = true;
                }
                if let Some(tab) = settings_tab(s) {
                    if row(ui, "Server settings", false, icons::gear) {
                        self.ui.dialog = Some(Dialog::ServerSettings { key: key.clone(), name: s.name.clone(), tab });
                        done = true;
                    }
                }
                if s.can(perm::MANAGE_CHANNELS) && row(ui, "Create channel", false, |p, r, c| icons::plus(p, r.shrink(3.0), c, 1.8)) {
                    self.ui.dialog = Some(Dialog::CreateChannel { key: key.clone(), kind: ChannelKind::Text, name: String::new(), access: ChannelAccess::default() });
                    done = true;
                }
                if !s.status.is_connected() && row(ui, "Reconnect", false, |p, r, c| icons::refresh(p, r, c, 0.0)) {
                    acts.push(Act::Retry(key.clone()));
                    done = true;
                }
                line(ui);
                if row(ui, "Notification settings", false, icons::bell) {
                    self.ui.dialog = Some(Dialog::ServerPings { key: key.clone() });
                    done = true;
                }
                if crate::menu::check(ui, muted, "Mute server", false).on_hover_text("No message sounds or unread dots (mentions still ping)").clicked() {
                    acts.push(Act::MuteChat { key: key.clone(), channel: None, muted: !muted });
                }
                if crate::menu::check(ui, shown.hide_muted, "Hide muted channels", false).on_hover_text("The channels you've muted here aren't listed (one that mentions you comes back)").clicked() {
                    acts.push(Act::HideMuted { key: key.clone(), on: !shown.hide_muted });
                }
                line(ui);
                if row(ui, "Edit profile", false, |p, r, c| icons::pencil(p, r, c)) {
                    self.ui.dialog = Some(Dialog::Settings { tab: 0 });
                    done = true;
                }
                if row(ui, "Copy server info", false, icons::info) {
                    acts.push(Act::Copy(info_text(s)));
                    acts.push(Act::Toast(format!("Copied {}'s info.", s.name), false));
                    done = true;
                }
                line(ui);
                if row(ui, "Leave server", true, icons::leave) {
                    self.ui.dialog = Some(Dialog::LeaveServer { key: key.clone(), name: s.name.clone() });
                    done = true;
                }
            });
        });
        // A click anywhere else shuts it, and Escape (the name's own click is its own).
        let elsewhere = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p) && !under.contains(p)));
        if done || elsewhere || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.ui.server_menu = None;
        }
    }

    /// What this server pings me for (its Notification settings).
    pub(crate) fn server_pings_dialog(&mut self, ui: &mut egui::Ui, st: &AppState, key: &str, acts: &mut Vec<Act>, close: &mut bool) {
        let Some(s) = st.server(key) else {
            *close = true;
            return;
        };
        crate::compact::dialog_width(ui, 440.0);
        crate::dialogs::title(ui, "Notification settings");
        crate::emoji::label_line(ui, &format!("What {} pings you for.", s.name), theme::font(14.0), theme::MUTED(), 440.0, &mut |_| None);
        ui.add_space(10.0);
        let now = st.shown(key).pings;
        for (p, name, what) in [
            (Pings::All, "Every message", "A ping for each new message."),
            (Pings::Mentions, "Only @mentions", "A ping when someone mentions you. Other new messages still show their dot."),
            (Pings::Nothing, "Nothing", "No pings, mentions either. New messages still show their dot."),
        ] {
            if choice(ui, now == p, name, what) && now != p {
                acts.push(Act::ServerPings { key: key.to_string(), pings: p });
            }
        }
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Direct messages and calls ping as ever.").color(theme::DIM()).size(12.5));
        // The channels muted one by one, to hear from them again.
        let quiet: Vec<_> = s.channels.iter().filter(|c| st.muted_channels.contains(&(key.to_string(), c.id))).collect();
        if !quiet.is_empty() {
            ui.add_space(12.0);
            crate::dialogs::field_label(ui, "Muted channels");
            egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                for c in quiet {
                    ui.horizontal(|ui| {
                        crate::emoji::label_line(ui, &c.name, theme::font(14.0), theme::TEXT(), 320.0, &mut |_| None);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Unmute").clicked() {
                                acts.push(Act::MuteChat { key: key.to_string(), channel: Some(c.id), muted: false });
                            }
                        });
                    });
                }
            });
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if ui.add(theme::primary_button("Done").min_size(vec2(100.0, 34.0))).clicked() {
                *close = true;
            }
            if ui.button("Pyr's sounds and volume").clicked() {
                self.ui.dialog = Some(Dialog::Settings { tab: crate::settings::NOTIFICATIONS });
            }
        });
    }
}

/// One of a few to choose from, with a line on what it does. Whether it was clicked.
fn choice(ui: &mut egui::Ui, on: bool, name: &str, what: &str) -> bool {
    let w = ui.available_width();
    let g = ui.painter().layout(what.to_string(), theme::font(12.5), theme::MUTED(), w - 58.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 34.0 + g.size().y), Sense::click());
    let hot = resp.hovered();
    let p = ui.painter();
    p.rect_filled(r, crate::theme::r(8), if on { theme::ELEV2() } else if hot { theme::HOVER() } else { theme::ELEV() });
    if on {
        p.rect_stroke(r, crate::theme::r(8), Stroke::new(1.5f32, theme::EMBER()), egui::StrokeKind::Inside);
    }
    let c = pos2(r.left() + 20.0, r.center().y);
    p.circle_stroke(c, 7.5, Stroke::new(1.5f32, if on { theme::EMBER() } else { theme::DIM() }));
    if on {
        p.circle_filled(c, 4.0, theme::EMBER());
    }
    p.text(pos2(r.left() + 40.0, r.top() + 17.0), Align2::LEFT_CENTER, name, theme::bold_font(14.0), theme::TEXT());
    p.galley(pos2(r.left() + 40.0, r.top() + 28.0), g, theme::MUTED());
    ui.add_space(6.0);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_info_copied_says_what_the_server_is_and_no_invite() {
        let mut s = ServerView::new("a-key".into(), "Campfire".into(), "camp.example:7777".into());
        assert_eq!(info_text(&s), "Campfire\n0 members, 0 online\n0 text channels, 0 voice channels");
        s.version = "0.16.25".into();
        s.info.description = "Marshmallows".into();
        for (id, online) in [("a", true), ("b", false), ("c", true)] {
            s.members.insert(id.into(), pyr_proto::control::Member { user_id: id.into(), name: id.into(), online, ..Default::default() });
        }
        s.members.get_mut("b").unwrap().role = pyr_proto::control::Role::Owner;
        s.channels.push(pyr_proto::control::Channel { id: 1, name: "general".into(), ..Default::default() });
        let t = info_text(&s);
        assert_eq!(t, "Campfire\nMarshmallows\n3 members, 2 online\n1 text channel, 0 voice channels\nOwner: b\nPyr 0.16.25");
        // Nothing in it says where the server is, nor lets anyone in.
        assert!(!t.contains("camp.example") && !t.contains("a-key") && !t.contains("://"));
    }

    /// Server settings opens at what's mine to use there, and isn't offered to who has none of it.
    #[test]
    fn server_settings_opens_where_i_have_something_to_do() {
        let mut s = ServerView::new("k".into(), "Campfire".into(), String::new());
        s.me = Some(pyr_proto::control::Member { user_id: "me".into(), ..Default::default() });
        assert_eq!(settings_tab(&s), None);
        s.me.as_mut().unwrap().role = pyr_proto::control::Role::Owner;
        assert_eq!(settings_tab(&s), Some(0));
    }
}
