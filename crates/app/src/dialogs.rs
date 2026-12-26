//! Modal dialogs: join server, invites, channels, the screen picker (Settings is in settings.rs).

use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, pos2, vec2};
use pyr_engine::state::{AppState, BugSend, ConnStatus};
use pyr_proto::control::{AfkDoes, ChannelKind, ROLES_FEATURE, perm};

use crate::app::{Act, Dialog, PyrApp, RoleEdit, rgb};
use crate::{icons, theme};

fn modal_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::SIDE())
        .stroke(egui::Stroke::new(1.0f32, theme::LINE()))
        .corner_radius(12)
        .inner_margin(egui::Margin::same(22))
}

/// Who can see a channel, and (`posting`) who can send messages in it: like Discord's
/// private channels, by role. Admins and the owner always can.
/// (`open`: it's the AFK channel, which everyone can see, so there's no making it private.)
fn access_editor(ui: &mut egui::Ui, s: &pyr_engine::state::ServerView, access: &mut crate::app::ChannelAccess, posting: bool, open: bool) {
    // The roles to pick from, in their colors (like the Roles menu on a member).
    let roles = |ui: &mut egui::Ui, salt: &str, picked: &mut Vec<pyr_proto::control::RoleId>| {
        if s.roles.is_empty() {
            ui.label(
                RichText::new("There are no roles yet: make some in Server Settings → Roles. Until then only admins and the owner are in.")
                    .size(12.5)
                    .color(theme::DIM()),
            );
            return;
        }
        ui.indent(salt, |ui| {
            for r in &s.roles {
                let mut on = picked.contains(&r.id);
                let col = if r.color == 0 { theme::TEXT() } else { rgb(r.color) };
                if ui.checkbox(&mut on, RichText::new(&r.name).color(col)).changed() {
                    if on {
                        picked.push(r.id);
                    } else {
                        picked.retain(|x| *x != r.id);
                    }
                }
            }
        });
    };
    if open {
        access.private = false;
    }
    ui.add_enabled(!open, egui::Checkbox::new(&mut access.private, RichText::new("Private channel").font(theme::bold_font(14.0)).color(theme::TEXT())));
    let what = if open { "Not for the AFK channel: anyone can be moved to it, so everyone has to see it." } else { "Only the roles you pick (and admins and the owner) can see it. Nobody else even sees it's there." };
    ui.label(RichText::new(what).size(12.5).color(theme::MUTED()));
    if access.private {
        ui.add_space(4.0);
        roles(ui, "view-roles", &mut access.view_roles);
    }
    if posting {
        ui.add_space(8.0);
        ui.checkbox(&mut access.read_only, RichText::new("Only some roles can send messages").font(theme::bold_font(14.0)).color(theme::TEXT()));
        ui.label(RichText::new("Everyone who can see it can still read it and react, like an announcements channel.").size(12.5).color(theme::MUTED()));
        if access.read_only {
            ui.add_space(4.0);
            roles(ui, "post-roles", &mut access.post_roles);
        }
    }
}

/// A voice channel as the server's AFK channel (0.16.24, Blue, in Edit channel: "Put an AFK channel:
/// Deafen/Mute channel options. Make it make sense."): whether it is, how long someone's away before
/// they're moved there, and what happens to them in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AfkEdit {
    pub on: bool,
    pub minutes: u32,
    pub does: AfkDoes,
}

impl AfkEdit {
    /// Channel `id` of `s`, as it is (None: a text channel, or not mine to change).
    pub(crate) fn of(s: &pyr_engine::state::ServerView, id: pyr_proto::control::ChannelId) -> Option<AfkEdit> {
        let voice = s.channel(id).is_some_and(|c| c.kind == ChannelKind::Voice);
        (voice && s.has(pyr_proto::control::AFK_FEATURE) && s.can(pyr_proto::control::perm::MANAGE_SERVER)).then(|| AfkEdit {
            on: s.info.afk_channel == Some(id),
            minutes: if s.info.afk_minutes > 0 { s.info.afk_minutes } else { pyr_proto::control::AFK_MINUTES[0] },
            does: s.info.afk_does,
        })
    }
}

/// "5 minutes", "2 hours".
fn away_for(m: u32) -> String {
    if m >= 60 && m % 60 == 0 { format!("{} hour{}", m / 60, if m >= 120 { "s" } else { "" }) } else { format!("{m} minute{}", if m == 1 { "" } else { "s" }) }
}

/// How long away before the move to the AFK channel, picked from a list.
fn afk_minutes(ui: &mut egui::Ui, salt: impl std::hash::Hash, minutes: &mut u32) {
    let mut opts = pyr_proto::control::AFK_MINUTES.to_vec();
    opts.sort();
    egui::ComboBox::from_id_salt(salt).selected_text(away_for(*minutes)).width(120.0).show_ui(ui, |ui| {
        for m in opts {
            ui.selectable_value(minutes, m, away_for(m));
        }
    });
}

/// What happens to people in the AFK channel, one of three, each saying what it means. (`s`'s server
/// says whether it's its owner's pick: before 0.16.24 it was always the first, and before 0.16.23 the
/// last.)
fn afk_does(ui: &mut egui::Ui, s: &pyr_engine::state::ServerView, does: &mut AfkDoes) {
    if !s.has(pyr_proto::control::AFK_DOES_FEATURE) {
        let is = if s.has(pyr_proto::control::AFK_QUIET_FEATURE) {
            "Nobody can talk there, and cameras, screens and sounds are off. Update the server to Pyr 0.16.24 to pick whether they're deafened too, or free to talk."
        } else {
            "People can talk there, as in any voice channel. Update the server to Pyr 0.16.24 to have it mute or deafen them."
        };
        ui.label(RichText::new(is).size(12.5).color(theme::MUTED()));
        return;
    }
    field_label(ui, "While they're in it");
    for (is, title, about) in [
        (AfkDoes::Mutes, "Muted", "Nobody can talk, and cameras, screens and sounds are off."),
        (AfkDoes::Deafens, "Muted and deafened", "Nobody can talk, and nobody hears anything either, not even people coming and going."),
        (AfkDoes::Nothing, "Neither", "They can talk and hear, as in any voice channel."),
    ] {
        if crate::settings::choice_row(ui, *does == is, title, about) {
            *does = is;
        }
    }
}

/// Opens Invite People for a server: the dialog, and the invite it shows (one of mine with
/// the usual settings if it still works: 7 days, no limit, like Discord's).
pub(crate) fn open_invite(dialog: &mut Option<Dialog>, key: &str) -> Vec<Act> {
    *dialog = Some(Dialog::Invite { key: key.to_string(), expire: crate::invites::DEFAULT_EXPIRE, uses: 0, editing: false });
    vec![Act::CreateInvite {
        key: key.to_string(),
        max_uses: crate::invites::USES[0].1,
        expires_secs: crate::invites::EXPIRE[crate::invites::DEFAULT_EXPIRE].1,
        fresh: false,
    }]
}

pub(crate) fn title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::bold_font(20.0)).color(theme::TEXT()));
    ui.add_space(4.0);
}

/// The head of Server settings: its name, Done at its right edge, and its tabs (each one's number and
/// name), `tab` the open one. As wide as the open tab wants to be, or as all its tabs take, if that's
/// more. (0.16.23: someone with every tab saw Done in the middle of the window, at the right of 440
/// points of it, the row of tabs 712.) Done's button comes back.
fn server_settings_head(ui: &mut egui::Ui, tabs: &[(u8, &str)], tab: &mut u8, want: f32) -> egui::Response {
    let (pad, gap) = (2.0 * ui.spacing().button_padding.x, ui.spacing().item_spacing.x);
    let wide = |ui: &egui::Ui, t: &str| egui::WidgetText::from(t).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button).size().x;
    let row = tabs.iter().map(|t| (wide(ui, t.1) + pad).ceil() + gap).sum::<f32>() - gap;
    ui.set_width(want.max(row));
    let done = ui
        .horizontal(|ui| {
            title(ui, "Server settings");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.button("Done")).inner
        })
        .inner;
    ui.horizontal(|ui| {
        for (n, name) in tabs {
            if ui.add(egui::Button::selectable(*tab == *n, *name)).clicked() {
                *tab = *n;
            }
        }
    });
    done
}

/// What the owner's Bug reports window says of reports the server counts as waiting and its
/// list hasn't got (`more` of them), with what brings them.
pub(crate) fn unlisted_words(more: u64) -> String {
    let which = if more == 1 { "1 more report waiting on the server didn't fit in this list. It comes".to_string() } else { format!("{more} more reports waiting on the server didn't fit in this list. They come") };
    format!("{which} as room is made: approve or reject the new ones here, and mark approved ones that are dealt with as fixed or rejected.")
}

/// A field's name over it, in capitals (0.13.14: 12 high, spaced out, and brightened where a
/// skin's secondary text is too faint on its background, see `theme::readable`).
pub(crate) fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.add_space(8.0);
    let color = theme::readable(theme::MUTED(), theme::SIDE(), 6.0);
    ui.label(RichText::new(text.to_uppercase()).font(theme::bold_font(12.0)).color(color).extra_letter_spacing(0.6));
}

/// The most a dialog's contents can take up: the window's height, less the dialog's margins
/// and a little room around it (`top`: where a dialog pinned to the top starts).
pub(crate) fn dialog_room(ctx: &egui::Context, top: Option<f32>) -> f32 {
    let h = ctx.content_rect().height();
    let around = match top {
        Some(t) => t + 16.0,
        None => 32.0,
    };
    (h - around - 2.0 * 22.0).max(160.0)
}

pub(crate) fn input(ui: &mut egui::Ui, text: &mut String, hint: &str) -> egui::Response {
    let resp = ui.add(egui::TextEdit::singleline(text).hint_text(hint).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10, 8)));
    // Right-click: Cut, Copy, Paste, Select all.
    crate::textbox::menu(ui, &resp, text, true);
    resp
}

/// Puts `insert` where the text box `id`'s cursor is (at the end if it has none) and moves the
/// cursor after it.
pub(crate) fn insert_at_cursor(ctx: &egui::Context, id: egui::Id, text: &mut String, insert: &str) {
    use egui::text::{CCursor, CCursorRange};
    let mut state = egui::TextEdit::load_state(ctx, id);
    let at = state.as_ref().and_then(|s| s.cursor.char_range()).map(|r| r.primary.index).unwrap_or(usize::MAX).min(text.chars().count());
    let byte = text.char_indices().nth(at).map(|(b, _)| b).unwrap_or(text.len());
    text.insert_str(byte, insert);
    if let Some(s) = state.as_mut() {
        s.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(at + insert.chars().count()))));
        s.clone().store(ctx, id);
    }
}

/// How the notice about a bug report that didn't go starts (its "Open it" brings it back).
pub(crate) const BUG_NOT_SENT: &str = "Your bug report wasn't sent";

/// Pyr's bug server, when it's one of my servers, I'm its owner and I'm connected to it: its
/// key, its name, and whether it collects reports yet.
fn my_bug_server(st: &AppState) -> Option<(String, String, bool)> {
    let key = pyr_engine::bugs::server_key()?;
    let s = st.server(&key)?;
    let owner = s.me.as_ref().map(|m| m.role == pyr_proto::control::Role::Owner).unwrap_or(false);
    (owner && s.status == ConnStatus::Connected && s.has(pyr_proto::control::BUGS_FEATURE)).then(|| (key, s.info.name.clone(), s.info.bug_reports))
}

/// A box of text in a dialog: a note, or (`error`) what went wrong.
pub(crate) fn notice(ui: &mut egui::Ui, text: &str, error: bool) {
    egui::Frame::new()
        .fill(if error { Color32::from_rgb(0x4a, 0x1f, 0x1f) } else { theme::ELEV() })
        .stroke(egui::Stroke::new(1.0f32, if error { theme::LIVE() } else { theme::LINE() }))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).color(theme::TEXT()));
        });
}

/// Whether the emoji picker by a dialog's box is open (see `emoji_beside`; `salt`: whose).
pub(crate) fn picking_emoji(ctx: &egui::Context, salt: &str) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::new(("channel-emoji-open", salt)))).unwrap_or(false)
}

impl PyrApp {
    /// A channel name box with an emoji button beside it (the emoji goes where the cursor is,
    /// like Discord's 🎮-gaming). `salt` keeps each dialog's picker apart.
    fn channel_name_input(&mut self, ui: &mut egui::Ui, st: &AppState, salt: &str, name: &mut String, hint: &str, acts: &mut Vec<Act>) -> egui::Response {
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 44.0).max(80.0);
            let resp = ui.add(egui::TextEdit::singleline(name).hint_text(hint).desired_width(w).margin(egui::Margin::symmetric(10, 8)));
            if let Some(e) = self.emoji_beside(ui, st, salt, acts) {
                insert_at_cursor(ui.ctx(), resp.id, name, &e);
                resp.request_focus();
            }
            resp
        })
        .inner
    }

    /// The emoji button by a dialog's text box, and the picker it opens beside itself: an emoji picked, for
    /// that box. `salt` keeps each dialog's picker apart.
    pub(crate) fn emoji_beside(&mut self, ui: &mut egui::Ui, st: &AppState, salt: &str, acts: &mut Vec<Act>) -> Option<String> {
        let open_id = egui::Id::new(("channel-emoji-open", salt));
        let mut open = picking_emoji(ui.ctx(), salt);
        let mut picked = None;
        let button = crate::app::icon_button(ui, 34.0, "Add an emoji", open, |p, r, c| icons::smile(p, r, c));
        if button.clicked() {
            open = !open;
            if open {
                // Typing searches the picker, like Discord's.
                self.ui.picker.search.clear();
                self.ui.picker.focus_search = true;
            }
        }
        if open {
            let area = egui::Area::new(egui::Id::new(("channel-emoji", salt)))
                .order(egui::Order::Tooltip)
                .pivot(egui::Align2::LEFT_TOP)
                .fixed_pos(pos2(button.rect.right() + 10.0, button.rect.top()))
                .constrain(true)
                .show(ui.ctx(), |ui| egui::Frame::popup(ui.style()).fill(theme::SIDE()).inner_margin(10).show(ui, |ui| self.emoji_picker(ui, st, None, acts)).inner);
            if area.inner.is_some() {
                picked = area.inner;
                open = false;
            }
            let pressed_at = ui.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None });
            let outside = pressed_at.is_some_and(|p| !area.response.rect.contains(p) && !button.rect.contains(p));
            // (Escape closes the picker, not the dialog.)
            if outside || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                open = false;
            }
        }
        ui.data_mut(|d| d.insert_temp(open_id, open));
        picked
    }

    /// Report a bug, with the report that didn't go yet if there is one (to send again).
    pub(crate) fn report_bug_dialog(&self) -> Dialog {
        let (title, body, include_log) = self.ui.bug_draft.clone().unwrap_or((String::new(), String::new(), true));
        Dialog::ReportBug { title, body, include_log }
    }

    /// What became of a bug report sent from Report a bug: gone (the window closes; the
    /// engine says thanks), or not (the window shows why, with the report kept; if the window
    /// was closed meanwhile, a notice says so and can bring it back).
    fn bug_outcomes(&mut self, st: &AppState, acts: &mut Vec<Act>) {
        if st.bug_sends_done == self.ui.bug_seen {
            return;
        }
        self.ui.bug_seen = st.bug_sends_done;
        let open = matches!(self.ui.dialog, Some(Dialog::ReportBug { .. }));
        match &st.bug_send {
            BugSend::Sent => {
                self.ui.bug_draft = None;
                if open {
                    self.ui.dialog = None;
                }
            }
            BugSend::Failed { message, not_collecting } if !open && self.ui.bug_draft.is_some() => {
                let why = if *not_collecting { "Pyr's developers aren't taking bug reports right now" } else { message.as_str() };
                // (Not reported by itself: reports aren't getting through.)
                acts.push(Act::Refused(format!("{BUG_NOT_SENT}: {why}. It's kept, ready to send again.")));
            }
            _ => {}
        }
    }

    pub fn dialogs(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        self.bug_outcomes(st, acts);
        // A New prop bet (from `/prop`).
        self.new_prop_window(ctx, st, acts);
        // A Game Master's "Give chips…" from someone's name.
        self.gift_box(ctx, st, acts);
        self.dialog_ui(ctx, st, acts);
        // One dialog opening another (Server Settings' "Add a sound", say, and back).
        if let Some(d) = self.ui.next_dialog.take() {
            self.ui.dialog = Some(d);
        }
    }

    fn dialog_ui(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        let Some(dialog) = self.ui.dialog.clone() else {
            self.ui.dialog_shown = None;
            return;
        };
        let was_create = matches!(dialog, Dialog::Create);
        let kind = std::mem::discriminant(&dialog);
        let page = if was_create { self.ui.create.as_ref().map(|c| c.page as u8 + 1).unwrap_or(0) } else { 0 };
        let opened = self.ui.dialog_shown != Some((kind, page));
        self.ui.dialog_shown = Some((kind, page));
        if opened {
            // A dialog is placed by its size last frame (another dialog's or page's, or none):
            // lay it out again so it never shows at the wrong size or place.
            ctx.request_discard("a dialog opened");
        }
        let mut close = false;
        // (Settings is a big sheet of its own: see settings.rs.)
        let sheet = matches!(dialog, Dialog::Settings { .. });
        // (The casino's Keys are in the casino's look: it draws its own.)
        let casino = matches!(dialog, Dialog::CasinoKeys(_));
        let frame = if sheet { crate::settings::sheet_frame() } else if casino { crate::casino::look::bare() } else { modal_frame() };
        let mut modal = egui::Modal::new(egui::Id::new("dialog")).frame(frame).backdrop_color(Color32::from_black_alpha(170));
        let mut top = None;
        if was_create {
            // The wizard changes height as you go; pinning its top keeps buttons from jumping.
            let t = (ctx.content_rect().height() * 0.07).clamp(16.0, 80.0);
            top = Some(t);
            modal = modal.area(egui::Modal::default_area(egui::Id::new("dialog-create")).anchor(egui::Align2::CENTER_TOP, vec2(0.0, t)));
        }
        // Every dialog fits the window, however small: the screen picker and Settings fit
        // themselves (their buttons always show), and the others scroll when they must.
        let room = dialog_room(ctx, top);
        let fits_itself = matches!(dialog, Dialog::ScreenPicker { .. } | Dialog::Settings { .. } | Dialog::CasinoKeys(_));
        let resp = modal.show(ctx, |ui| {
            // The modal lays its contents out in last frame's size, which would let a dialog
            // shrink but never grow (a short dialog before it, or a wizard step getting
            // longer, would cut it off): it gets the whole room every frame instead.
            if !sheet {
                ui.set_max_height(room);
            }
            let body = |ui: &mut egui::Ui| match dialog {
                Dialog::AddServer { mut link, error } => {
                    crate::compact::dialog_width(ui, 460.0);
                    title(ui, "Join a server");
                    ui.label(RichText::new("Paste an invite link, or just type the end of it: for pyr.gg/campfire, that's campfire.").color(theme::MUTED()));
                    field_label(ui, "Invite");
                    let r = input(ui, &mut link, "campfire, or a link");
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if !enter {
                        r.request_focus();
                    }
                    if let Some(e) = &error {
                        ui.label(RichText::new(e).color(theme::LIVE()).size(12.5));
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("A full link (pyr://…) includes the server's fingerprint, so your connection is checked against it and can't be impersonated. A short one (pyr.gg/…) gets the full link from pyr.gg first.")
                            .size(12.0)
                            .color(theme::DIM()),
                    );
                    ui.add_space(14.0);
                    let mut create = false;
                    ui.horizontal(|ui| {
                        if ui.add(theme::primary_button("Join").min_size(vec2(100.0, 34.0))).clicked() || enter {
                            acts.push(Act::AddServer(crate::invites::typed(&link)));
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new("No invite? Create your own server").color(theme::LINK())).frame(false)).clicked() {
                                create = true;
                            }
                        });
                    });
                    if create {
                        self.ui.create = Some(crate::create::CreateState::new(&st.my_name, pyr_proto::crypto::backup_key(&self.engine.shared.identity)));
                        self.ui.dialog = Some(Dialog::Create);
                    } else if let Some(Dialog::AddServer { link: l, .. }) = self.ui.dialog.as_mut() {
                        *l = link;
                    }
                }
                Dialog::AddChoice => {
                    crate::compact::dialog_width(ui, 500.0);
                    title(ui, "Add a server");
                    ui.add_space(6.0);
                    if crate::create::choice_card(
                        ui,
                        "add-create",
                        None,
                        "Create my own",
                        "A server for you and your friends, on any VPS from any provider: one you already have, or a new one in your own DigitalOcean account. Pyr sets it up.",
                        icons::cloud,
                    ) {
                        self.ui.create = Some(crate::create::CreateState::new(&st.my_name, pyr_proto::crypto::backup_key(&self.engine.shared.identity)));
                        self.ui.dialog = Some(Dialog::Create);
                    }
                    if crate::create::choice_card(
                        ui,
                        "add-join",
                        None,
                        "Join with an invite link",
                        "Someone sent you an invite link",
                        icons::link,
                    ) {
                        self.ui.dialog = Some(Dialog::AddServer { link: String::new(), error: None });
                    }
                    ui.add_space(4.0);
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                }
                Dialog::Create => {
                    self.create_dialog(ui, st, acts, &mut close);
                }
                Dialog::CreateChannel { key, kind, mut name, mut access } => {
                    crate::compact::dialog_width(ui, 440.0);
                    title(ui, "Create channel");
                    let mut k = kind;
                    field_label(ui, "Channel type");
                    ui.radio_value(&mut k, ChannelKind::Text, "Text — messages, links and emoji");
                    ui.radio_value(&mut k, ChannelKind::Voice, "Voice — talk, cameras and screen share (with its own chat)");
                    field_label(ui, "Channel name");
                    let open_id = egui::Id::new(("channel-emoji-open", "create"));
                    let was_picking = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
                    let r = self.channel_name_input(ui, st, "create", &mut name, if k == ChannelKind::Text { "New channel" } else { "Game Night" }, acts);
                    let picking = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
                    // (Enter in the emoji picker's search picks an emoji: it doesn't create the
                    // channel. The cursor stays in the name, except while that search has it.)
                    let enter = !was_picking && !picking && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    // (The name keeps the cursor, except while a checkbox below was just
                    // clicked: that's where the person is.)
                    if !enter && !picking && !was_picking && ui.memory(|m| m.focused().is_none()) {
                        r.request_focus();
                    }
                    if let Some(s) = st.server(&key).filter(|s| s.has(pyr_proto::control::PRIVATE_CHANNELS_FEATURE)) {
                        ui.add_space(6.0);
                        access_editor(ui, s, &mut access, false, false);
                    }
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if (ui.add(theme::primary_button("Create").min_size(vec2(100.0, 34.0))).clicked() || enter) && !name.trim().is_empty() {
                            acts.push(Act::CreateChannel {
                                key: key.clone(),
                                name: name.trim().to_string(),
                                kind: k,
                                private: access.private,
                                view_roles: if access.private { access.view_roles.clone() } else { Vec::new() },
                            });
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                    if !close {
                        self.ui.dialog = Some(Dialog::CreateChannel { key, kind: k, name, access });
                    }
                }
                Dialog::ServerPings { key } => {
                    self.server_pings_dialog(ui, st, &key, acts, &mut close);
                }
                Dialog::CustomStatus { text, after } => {
                    self.custom_status_dialog(ui, st, text, after, acts, &mut close);
                }
                Dialog::Forward { key, message, picked, search, note } => {
                    self.forward_dialog(ui, st, key, message, picked, search, note, acts, &mut close);
                }
                Dialog::EditChannel { key, channel, mut name, mut topic, mut access, before, mut afk } => {
                    crate::compact::dialog_width(ui, 460.0);
                    title(ui, "Edit channel");
                    field_label(ui, "Name");
                    self.channel_name_input(ui, st, "edit", &mut name, "", acts);
                    field_label(ui, "Topic");
                    input(ui, &mut topic, "What's this channel about?");
                    if let (Some([now, was]), Some(s)) = (&mut afk, st.server(&key)) {
                        ui.add_space(6.0);
                        ui.checkbox(&mut now.on, RichText::new("AFK channel").font(theme::bold_font(14.0)).color(theme::TEXT()));
                        let other = s.info.afk_channel.filter(|c| *c != channel).and_then(|c| s.channel(c)).map(|c| c.name.clone());
                        let about = match other {
                            Some(o) if now.on => format!("Where people in voice are moved when they've walked away. It takes over from {o}."),
                            _ => "Where people in voice are moved when they've walked away.".to_string(),
                        };
                        ui.label(RichText::new(about).size(12.5).color(theme::MUTED()));
                        if now.on {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Move people here after").color(theme::BODY()));
                                afk_minutes(ui, ("edit-afk", channel), &mut now.minutes);
                                ui.label(RichText::new("away").color(theme::BODY()));
                            });
                            afk_does(ui, s, &mut now.does);
                        } else if was.on {
                            ui.label(RichText::new("With it off, nobody's moved anywhere for being away.").size(12.5).color(theme::DIM()));
                        }
                        ui.add_space(2.0);
                    }
                    if let Some(s) = st.server(&key).filter(|s| s.has(pyr_proto::control::PRIVATE_CHANNELS_FEATURE)) {
                        ui.add_space(6.0);
                        access_editor(ui, s, &mut access, true, afk.is_some_and(|a| a[0].on));
                    }
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui.add(theme::primary_button("Save").min_size(vec2(100.0, 34.0))).clicked() {
                            acts.push(Act::UpdateChannel { key: key.clone(), channel, name: Some(name.clone()), topic: Some(topic.clone()) });
                            if access != before {
                                acts.push(Act::SetChannelAccess { key: key.clone(), channel, access: access.clone() });
                            }
                            // (Told only when it changed, and there's an AFK channel here to change.)
                            if let Some([now, _]) = afk.filter(|a| a[0] != a[1] && (a[0].on || a[1].on)) {
                                acts.push(Act::SetAfk { key: key.clone(), channel: now.on.then_some(channel), minutes: now.minutes, does: now.does });
                            }
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                    if !close {
                        self.ui.dialog = Some(Dialog::EditChannel { key, channel, name, topic, access, before, afk });
                    }
                }
                Dialog::Invite { key, mut expire, mut uses, mut editing } => {
                    crate::compact::dialog_width(ui, 520.0);
                    let streamer = self.streamer_mode();
                    let s = st.server(&key);
                    let name = s.map(|s| s.name.clone()).unwrap_or_else(|| "this server".into());
                    title(ui, &format!("Invite friends to {name}"));
                    ui.label(
                        RichText::new("Send a friend this link. It opens a page that gets Pyr for anyone who doesn't have it yet, and joins with one click. It can also be pasted into Join a server.")
                            .color(theme::MUTED()),
                    );
                    ui.add_space(10.0);
                    let made = s.and_then(|s| s.invite.clone());
                    let error = s.and_then(|s| s.invite_error.clone());
                    if let Some(e) = &error {
                        notice(ui, e, true);
                        ui.add_space(8.0);
                    }
                    match &made {
                        Some(inv) => {
                            // The community's own link (pyr.gg/brethren), set by whoever manages
                            // the server, is what everyone shares, unless they made one of their
                            // own with Edit invite link.
                            let community = inv.vanity.clone().filter(|_| !inv.chosen);
                            let share = community.clone().unwrap_or_else(|| inv.share(&name));
                            let copied_id = egui::Id::new(("invite-copied", &inv.code));
                            let copied_at: Option<f64> = ui.data(|d| d.get_temp(copied_id));
                            let now = ui.input(|i| i.time);
                            let copied = copied_at.is_some_and(|t| now - t < 1.5);
                            egui::Frame::new().fill(theme::CODE_BG()).corner_radius(6).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let w = (ui.available_width() - 96.0).max(120.0);
                                    ui.allocate_ui_with_layout(vec2(w, 30.0), Layout::left_to_right(Align::Center), |ui| {
                                        // (Streamer mode: the link isn't shown, so a stream can't leak it; Copy
                                        // still copies it.)
                                        if streamer {
                                            ui.add(egui::Label::new(RichText::new("pyr.gg/•••••••• (hidden: streamer mode)").font(theme::mono(13.5)).color(theme::MUTED())).truncate());
                                        } else {
                                            ui.add(egui::Label::new(RichText::new(&share).font(theme::mono(13.5)).color(theme::TEXT())).truncate().selectable(true));
                                        }
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        // (Green once copied, like Discord's.)
                                        let b = if copied {
                                            egui::Button::new(RichText::new("Copied").font(theme::bold_font(14.0)).color(Color32::WHITE)).fill(theme::ONLINE())
                                        } else {
                                            theme::primary_button("Copy")
                                        };
                                        if ui.add(b.min_size(vec2(84.0, 30.0))).clicked() {
                                            acts.push(Act::Copy(share.clone()));
                                            ui.data_mut(|d| d.insert_temp(copied_id, now));
                                        }
                                    });
                                });
                            });
                            if copied {
                                ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
                            }
                            ui.add_space(6.0);
                            let lasts = match inv.expires_at {
                                _ if community.is_some() => format!("This is {name}'s own link: it never expires."),
                                Some(at) => format!("Your invite link expires in {}.", crate::invites::time_left(at, pyr_proto::now_ms())),
                                None => "Your invite link never expires.".to_string(),
                            };
                            let limit = match inv.max_uses {
                                _ if community.is_some() => String::new(),
                                Some(1) => " One person can use it.".to_string(),
                                Some(n) => format!(" {n} people can use it."),
                                None => String::new(),
                            };
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.label(RichText::new(format!("{lasts}{limit}")).size(12.5).color(theme::DIM()));
                                if !editing && ui.link(RichText::new("Edit invite link").size(12.5)).clicked() {
                                    editing = true;
                                }
                            });
                            if let Some(why) = &inv.short_problem {
                                ui.add_space(4.0);
                                ui.label(RichText::new(why).size(12.0).color(theme::DIM()));
                            }
                        }
                        None if error.is_none() => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new("Making the invite link…").color(theme::MUTED()));
                            });
                        }
                        None => {}
                    }
                    if editing {
                        ui.add_space(6.0);
                        egui::Frame::new().fill(theme::ELEV()).corner_radius(8).inner_margin(12).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            field_label(ui, "Expire after");
                            egui::ComboBox::from_id_salt("invite-expire").width(220.0).height(400.0).selected_text(crate::invites::EXPIRE[expire].0).show_ui(ui, |ui| {
                                for (i, (label, _)) in crate::invites::EXPIRE.iter().enumerate() {
                                    ui.selectable_value(&mut expire, i, *label);
                                }
                            });
                            field_label(ui, "Max number of uses");
                            egui::ComboBox::from_id_salt("invite-uses").width(220.0).height(400.0).selected_text(crate::invites::USES[uses].0).show_ui(ui, |ui| {
                                for (i, (label, _)) in crate::invites::USES.iter().enumerate() {
                                    ui.selectable_value(&mut uses, i, *label);
                                }
                            });
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if ui.add(theme::primary_button("Generate a new link").min_size(vec2(160.0, 32.0))).clicked() {
                                    acts.push(Act::CreateInvite { key: key.clone(), max_uses: crate::invites::USES[uses].1, expires_secs: crate::invites::EXPIRE[expire].1, fresh: true });
                                    editing = false;
                                }
                                if ui.button("Cancel").clicked() {
                                    editing = false;
                                }
                            });
                        });
                    }
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new("Done").min_size(vec2(100.0, 34.0))).clicked() {
                            close = true;
                        }
                        // (The community's own link's, when that's the one shown.)
                        let full = made.as_ref().and_then(|i| match (&i.vanity, &i.vanity_link) {
                            (Some(_), Some(l)) if !i.chosen => Some(l.clone()),
                            _ => i.short.as_ref().map(|_| i.link.clone()),
                        });
                        if let Some(full) = full {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("Copy the full link").on_hover_text("The pyr:// link: it works even without pyr.gg.").clicked() {
                                    acts.push(Act::Copy(full));
                                }
                            });
                        }
                    });
                    if !close {
                        self.ui.dialog = Some(Dialog::Invite { key, expire, uses, editing });
                    }
                }
                Dialog::ServerSettings { key, mut name, mut tab } => {
                    let server = st.server(&key).cloned();
                    let can_server = server.as_ref().map(|s| s.can(perm::MANAGE_SERVER)).unwrap_or(false);
                    let can_roles = server.as_ref().map(|s| s.can(perm::MANAGE_ROLES) && s.has(ROLES_FEATURE)).unwrap_or(false);
                    let can_emoji =
                        server.as_ref().map(|s| s.can(perm::MANAGE_EMOJI) && s.has(pyr_proto::control::EMOJI_FEATURE)).unwrap_or(false);
                    let can_backup = self.engine.can_back_up(&key);
                    // The soundboard tab shows for anyone who manages emoji (it says when the
                    // server needs updating first).
                    let can_sounds = server.as_ref().is_some_and(|s| s.can(perm::MANAGE_EMOJI) && s.status.is_connected());
                    let can_bots = can_server && server.as_ref().is_some_and(|s| s.has(pyr_proto::control::BOTS_FEATURE));
                    let can_gifs = server.as_ref().is_some_and(|s| s.can(perm::MANAGE_EMOJI) && s.has(pyr_proto::control::GIFS_FEATURE));
                    let can_invites = can_server && server.as_ref().is_some_and(|s| s.has(pyr_proto::control::INVITES_FEATURE));
                    let can_audit = server.as_ref().is_some_and(|s| s.can_see_audit_log());
                    // (Opened by someone who doesn't run the server: their first tab.)
                    if tab == 0 && !can_server {
                        tab = if can_roles {
                            1
                        } else if can_emoji {
                            2
                        } else if can_audit {
                            8
                        } else {
                            0
                        };
                    }
                    let tabs: Vec<(u8, &str)> = [
                        (can_server, 0, "Overview"),
                        (can_roles, 1, "Roles"),
                        (can_emoji, 2, "Emoji"),
                        (can_gifs, 6, "GIFs"),
                        (can_sounds, 4, "Soundboard"),
                        (can_invites, 7, "Invites"),
                        (can_bots, 5, "Bots"),
                        (can_audit, 8, "Audit log"),
                        (can_backup, 3, "Backups"),
                    ]
                    .into_iter()
                    .filter(|t| t.0)
                    .map(|t| (t.1, t.2))
                    .collect();
                    let want = match tab {
                        1 | 8 => 680.0,
                        2 | 4 | 5 | 6 | 7 => 560.0,
                        _ => 440.0,
                    };
                    if server_settings_head(ui, &tabs, &mut tab, want).clicked() {
                        close = true;
                    }
                    ui.separator();
                    if tab == 8 {
                        if let Some(s) = &server {
                            self.audit_tab(ui, s, acts);
                        }
                    } else if tab == 7 {
                        if let Some(s) = &server {
                            self.invites_tab(ui, s, acts);
                        }
                    } else if tab == 6 {
                        if let Some(s) = &server {
                            self.gifs_editor(ui, st, s, acts);
                        }
                    } else if tab == 5 {
                        if let Some(s) = &server {
                            self.bots_tab(ui, s, acts);
                        }
                    } else if tab == 4 {
                        if let Some(s) = &server {
                            let back = Dialog::ServerSettings { key: key.clone(), name: name.clone(), tab: 4 };
                            self.server_sounds_tab(ui, s, back);
                        }
                    } else if tab == 3 {
                        self.backups_tab(ui, st, &key);
                    } else if tab == 1 {
                        if let Some(s) = &server {
                            self.roles_editor(ui, s, acts);
                        }
                    } else if tab == 2 {
                        if let Some(s) = &server {
                            self.emoji_editor(ui, s, acts);
                        }
                    } else {
                        if let Some(s) = server.as_ref().filter(|s| s.has(pyr_proto::control::ICONS_FEATURE)) {
                            field_label(ui, "Server icon");
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(80.0, 80.0), Sense::hover());
                                match self.server_icon(ui.ctx(), s) {
                                    Some(t) => {
                                        ui.painter().add(
                                            egui::epaint::RectShape::filled(r, crate::theme::r(24), Color32::WHITE)
                                                .with_texture(t, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))),
                                        );
                                    }
                                    None => {
                                        ui.painter().rect_filled(r, crate::theme::r(24), theme::ELEV());
                                        let initials: String =
                                            s.name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase();
                                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, initials, theme::bold_font(24.0), theme::TEXT());
                                    }
                                }
                                ui.add_space(12.0);
                                ui.vertical(|ui| {
                                    ui.add_space(14.0);
                                    ui.horizontal(|ui| {
                                        if ui.add(theme::primary_button("Upload an icon")).clicked() {
                                            crate::images::pick_async(crate::images::PickFor::ServerIcon(key.clone()), false, ui.ctx());
                                        }
                                        if s.info.icon.is_some() && ui.button("Remove").clicked() {
                                            acts.push(Act::SetServerIcon { key: key.clone(), bytes: None });
                                        }
                                    });
                                    ui.label(RichText::new("Shows in everyone's server list. At least 128×128 looks best.").size(12.0).color(theme::DIM()));
                                });
                            });
                            ui.add_space(12.0);
                        }
                        if let Some(s) = server.as_ref().filter(|s| {
                            s.has(pyr_proto::control::BUGS_FEATURE) && s.me.as_ref().map(|m| m.role == pyr_proto::control::Role::Owner).unwrap_or(false)
                        }) {
                            let plugins = s.has(pyr_proto::control::PLUGINS_FEATURE);
                            field_label(ui, if plugins { "Pyr bug reports and apps" } else { "Pyr bug reports" });
                            let mut on = s.info.bug_reports;
                            if ui.checkbox(&mut on, "Collect Pyr bug reports on this server").changed() {
                                acts.push(Act::SetBugReports { key: key.clone(), on });
                            }
                            if plugins {
                                let mut on = s.info.plugin_submissions;
                                if ui.checkbox(&mut on, "Collect apps and skins for the Pyr Library on this server").changed() {
                                    acts.push(Act::SetPluginSubmissions { key: key.clone(), on });
                                }
                            }
                            ui.label(
                                RichText::new(if plugins {
                                    "For the server Pyr's own Report a bug and Send for review go to (and Claude's connector, for apps and skins). What's sent shows under Bug reports, Apps sent in and Skins sent in, at the top of the channel list, only for you."
                                } else {
                                    "For the server Pyr's own Report a bug sends to. Reports show under Bug reports in the channel list, only for you."
                                })
                                .size(12.0)
                                .color(theme::DIM()),
                            );
                            ui.add_space(12.0);
                        }
                        if let Some(s) = server.as_ref().filter(|s| {
                            s.has(pyr_proto::control::GIPHY_FEATURE) && s.me.as_ref().map(|m| m.role == pyr_proto::control::Role::Owner).unwrap_or(false)
                        }) {
                            field_label(ui, "GIF search (GIPHY)");
                            let on = !s.info.giphy_key.is_empty();
                            ui.label(
                                RichText::new(if on {
                                    "On for everyone in this server (/giphy and the GIF button). Only you, the owner, can change it."
                                } else {
                                    "Off. Paste a GIPHY API key (free from developers.giphy.com) to turn on /giphy and the GIF button for everyone here."
                                })
                                .size(12.0)
                                .color(theme::DIM()),
                            );
                            let id = egui::Id::new(("giphy-key-edit", key.clone()));
                            let mut k: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
                            ui.horizontal(|ui| {
                                let hint = if on { "New GIPHY API key" } else { "GIPHY API key" };
                                if ui.add(egui::TextEdit::singleline(&mut k).hint_text(hint).desired_width(260.0)).changed() {
                                    ui.data_mut(|d| d.insert_temp(id, k.clone()));
                                }
                                if ui.add_enabled(!k.trim().is_empty(), theme::primary_button(if on { "Change" } else { "Turn on" })).clicked() {
                                    acts.push(Act::SetGiphyKey { key: key.clone(), giphy: k.trim().to_string() });
                                    ui.data_mut(|d| d.remove::<String>(id));
                                }
                                if on && ui.button("Turn off").clicked() {
                                    acts.push(Act::SetGiphyKey { key: key.clone(), giphy: String::new() });
                                }
                            });
                            ui.label(
                                RichText::new(
                                    "Everyone's Pyr here gets this key: GIPHY wants each search to come straight from the app, never through a server. Use a key made just for this server, and change it if it's ever misused."
                                )
                                .size(12.0)
                                .color(theme::DIM()),
                            );
                            ui.add_space(12.0);
                        }
                        if let Some(s) = server.as_ref().filter(|s| {
                            s.has(pyr_proto::control::KLIPY_FEATURE) && s.me.as_ref().map(|m| m.role == pyr_proto::control::Role::Owner).unwrap_or(false)
                        }) {
                            field_label(ui, "GIF search (KLIPY)");
                            let on = !s.info.klipy_key.is_empty();
                            ui.label(
                                RichText::new(if on {
                                    "On for everyone in this server (/klipy, and its own tab in the GIF button). Only you, the owner, can change it."
                                } else {
                                    "Off. Paste a KLIPY app key (free from partner.klipy.com) to turn on /klipy and a KLIPY tab in the GIF button for everyone here."
                                })
                                .size(12.0)
                                .color(theme::DIM()),
                            );
                            let id = egui::Id::new(("klipy-key-edit", key.clone()));
                            let mut k: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
                            ui.horizontal(|ui| {
                                let hint = if on { "New KLIPY app key" } else { "KLIPY app key" };
                                if ui.add(egui::TextEdit::singleline(&mut k).hint_text(hint).desired_width(260.0)).changed() {
                                    ui.data_mut(|d| d.insert_temp(id, k.clone()));
                                }
                                if ui.add_enabled(!k.trim().is_empty(), theme::primary_button(if on { "Change" } else { "Turn on" })).clicked() {
                                    acts.push(Act::SetKlipyKey { key: key.clone(), klipy: k.trim().to_string() });
                                    ui.data_mut(|d| d.remove::<String>(id));
                                }
                                if on && ui.button("Turn off").clicked() {
                                    acts.push(Act::SetKlipyKey { key: key.clone(), klipy: String::new() });
                                }
                            });
                            ui.label(
                                RichText::new(
                                    "Everyone's Pyr here gets this key: KLIPY wants each search to come straight from the app, never through a server. Use a key made just for this server, and change it if it's ever misused."
                                )
                                .size(12.0)
                                .color(theme::DIM()),
                            );
                            ui.add_space(12.0);
                        }
                        // The AFK channel, like Discord's (servers since 0.13.4).
                        if let Some(s) = server.as_ref().filter(|s| s.has(pyr_proto::control::AFK_FEATURE) && s.can(pyr_proto::control::perm::MANAGE_SERVER)) {
                            field_label(ui, "AFK channel");
                            let voice: Vec<(pyr_proto::control::ChannelId, String)> = s.channels.iter().filter(|c| c.kind == pyr_proto::control::ChannelKind::Voice && !c.private).map(|c| (c.id, c.name.clone())).collect();
                            let mut ch = s.info.afk_channel;
                            let mut mins = if s.info.afk_minutes > 0 { s.info.afk_minutes } else { pyr_proto::control::AFK_MINUTES[0] };
                            let mut does = s.info.afk_does;
                            let was = (ch, mins, does);
                            ui.horizontal(|ui| {
                                let shown = ch.and_then(|id| voice.iter().find(|(v, _)| *v == id)).map(|(_, n)| n.clone()).unwrap_or_else(|| "No AFK channel".into());
                                egui::ComboBox::from_id_salt(("afk-ch", key.clone())).selected_text(shown).width(200.0).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut ch, None, "No AFK channel");
                                    for (id, n) in &voice {
                                        ui.selectable_value(&mut ch, Some(*id), n);
                                    }
                                });
                                ui.label(RichText::new("after").color(theme::MUTED()));
                                afk_minutes(ui, ("afk-min", key.clone()), &mut mins);
                                ui.label(RichText::new("away").color(theme::MUTED()));
                            });
                            ui.label(RichText::new("Someone in a voice channel who's been away that long (no keys, no mouse, not talking) is moved there. Setting yourself to Idle doesn't count, and nobody's moved while they're sharing a screen or watching one.").size(12.0).color(theme::DIM()));
                            // (The channel's own Edit has the same.)
                            if ch.is_some() {
                                afk_does(ui, s, &mut does);
                            }
                            if (ch, mins, does) != was {
                                acts.push(Act::SetAfk { key: key.clone(), channel: ch, minutes: mins, does });
                            }
                            ui.add_space(12.0);
                        }
                        field_label(ui, "Server name");
                        input(ui, &mut name, "");
                        ui.add_space(14.0);
                        if ui.add(theme::primary_button("Save").min_size(vec2(100.0, 34.0))).clicked() && !name.trim().is_empty() {
                            acts.push(Act::RenameServer { key: key.clone(), name: name.trim().to_string() });
                        }
                    }
                    if !close {
                        self.ui.dialog = Some(Dialog::ServerSettings { key, name, tab });
                    }
                }
                Dialog::ConfirmJoin { link } => {
                    crate::compact::dialog_width(ui, 440.0);
                    // A short link is looked up at pyr.gg first: its full link is what joins.
                    let (full, name, counts, inviter) = match pyr_proto::directory::short_code(&link) {
                        Some(code) => match self.invite_lookups.get(&code, ui.ctx()) {
                            crate::invites::Lookup::Found(l) => {
                                let counts = match (l.online, l.members) {
                                    (Some(o), Some(m)) => Some(format!("{o} online · {m} {}", if m == 1 { "member" } else { "members" })),
                                    (None, Some(m)) => Some(format!("{m} {}", if m == 1 { "member" } else { "members" })),
                                    _ => None,
                                };
                                (Some(l.link.clone()), Some(l.name.clone()), counts, l.inviter.clone())
                            }
                            crate::invites::Lookup::Pending => {
                                title(ui, "Opening the invite…");
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(RichText::new(format!("Looking up pyr.gg/{code}")).color(theme::MUTED()));
                                });
                                ui.add_space(12.0);
                                if ui.button("Cancel").clicked() {
                                    close = true;
                                }
                                (None, None, None, None)
                            }
                            crate::invites::Lookup::Missing => {
                                title(ui, "This invite isn't valid");
                                ui.label(RichText::new(format!("Nothing opens at pyr.gg/{code}. Is it spelled right? If it is, it has run out, or been taken back: ask whoever sent it for a new one.")).color(theme::MUTED()));
                                ui.add_space(14.0);
                                ui.horizontal(|ui| {
                                    if ui.add(theme::primary_button("Change it").min_size(vec2(100.0, 34.0))).clicked() {
                                        self.ui.next_dialog = Some(Dialog::AddServer { link: code.clone(), error: None });
                                    }
                                    if ui.button("Cancel").clicked() {
                                        close = true;
                                    }
                                });
                                (None, None, None, None)
                            }
                            crate::invites::Lookup::Failed(why) => {
                                title(ui, "Couldn't open the invite");
                                notice(ui, &why, true);
                                ui.add_space(14.0);
                                ui.horizontal(|ui| {
                                    if ui.add(theme::primary_button("Try again").min_size(vec2(100.0, 34.0))).clicked() {
                                        self.invite_lookups.forget(&code);
                                    }
                                    if ui.button("Cancel").clicked() {
                                        close = true;
                                    }
                                });
                                (None, None, None, None)
                            }
                        },
                        None => (Some(link.clone()), crate::invites::name_in(&link), None, None),
                    };
                    if let Some(full) = full {
                        match pyr_proto::invite::InviteLink::parse(&full) {
                            Ok(l) => {
                                let known = st.servers.iter().find(|s| pyr_proto::b64::decode_array::<32>(&s.key).is_some_and(|fp| l.matches(&fp)));
                                ui.label(RichText::new(match &inviter {
                                    Some(who) => format!("{who} invited you to join"),
                                    None => "You're invited to join".to_string(),
                                }).size(13.0).color(theme::MUTED()));
                                ui.add_space(2.0);
                                title(ui, name.as_deref().unwrap_or("this server"));
                                if let Some(c) = &counts {
                                    ui.label(RichText::new(c).size(13.0).color(theme::DIM()));
                                }
                                ui.label(RichText::new(l.authority()).font(theme::mono(12.5)).color(theme::DIM()));
                                ui.add_space(8.0);
                                if known.is_some() {
                                    ui.label(RichText::new("You're in this server already.").color(theme::MUTED()));
                                } else {
                                    ui.label(
                                        RichText::new(
                                            "Joining connects to it: the server sees your IP address and your Pyr identity. Only join servers \
                                             from people you trust.",
                                        )
                                        .size(12.5)
                                        .color(theme::MUTED()),
                                    );
                                }
                                ui.add_space(14.0);
                                ui.horizontal(|ui| {
                                    let (label, act) = if known.is_some() { ("Open it", Act::OfferJoin(full.clone())) } else { ("Join", Act::AddServer(full.clone())) };
                                    if ui.add(theme::primary_button(label).min_size(vec2(100.0, 34.0))).clicked() {
                                        acts.push(act);
                                        close = true;
                                    }
                                    if ui.button("Cancel").clicked() {
                                        close = true;
                                    }
                                });
                            }
                            Err(e) => {
                                ui.label(RichText::new(format!("That link doesn't work: {e}")).color(theme::LIVE()));
                                if ui.button("OK").clicked() {
                                    close = true;
                                }
                            }
                        }
                    }
                }
                Dialog::LeaveServer { key, name } => {
                    crate::compact::dialog_width(ui, 400.0);
                    title(ui, &format!("Leave '{name}'?"));
                    ui.label(RichText::new("You'll need a new invite to come back.").color(theme::MUTED()));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui.add(theme::danger_button("Leave server").min_size(vec2(120.0, 34.0))).clicked() {
                            acts.push(Act::RemoveServer(key.clone()));
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                }
                Dialog::DeleteMessage { key, channel, id } => {
                    self.delete_dialog(ui, st, &key, channel, id, acts, &mut close);
                }
                Dialog::ReportBug { mut title, mut body, mut include_log } => {
                    crate::compact::dialog_width(ui, 520.0);
                    super::dialogs::title(ui, "Report a bug");
                    ui.label(RichText::new("It goes to Pyr's developers. Nothing else about you is sent: no name, no account.").color(theme::MUTED()));
                    let sending = st.bug_send == BugSend::Sending;
                    ui.add_enabled_ui(!sending, |ui| {
                        field_label(ui, "In a few words");
                        ui.add(
                            egui::TextEdit::singleline(&mut title)
                                .hint_text("Voice cuts out when someone shares their screen")
                                .desired_width(f32::INFINITY)
                                .char_limit(140),
                        );
                        field_label(ui, "What happened? What did you expect?");
                        ui.add(egui::TextEdit::multiline(&mut body).desired_rows(6).desired_width(f32::INFINITY).char_limit(7000));
                        ui.add_space(6.0);
                        ui.checkbox(&mut include_log, "Include Pyr's log (helps find the cause; it has server addresses and names, not messages)");
                    });
                    // Pyr's bug server, when it's my own server: reports only arrive once it
                    // collects them, so sending switches that on.
                    let mine = my_bug_server(st);
                    let turn_on = mine.as_ref().filter(|m| !m.2).map(|m| m.0.clone());
                    // Why the last try didn't go (the text above is that report, kept).
                    let failed = match (&st.bug_send, &self.ui.bug_draft) {
                        (BugSend::Failed { message, not_collecting }, Some(_)) => Some((message.clone(), *not_collecting)),
                        _ => None,
                    };
                    if let Some((message, not_collecting)) = &failed {
                        // (For my own server, the note below says what to do.)
                        if !(*not_collecting && turn_on.is_some()) {
                            ui.add_space(10.0);
                            let text = if *not_collecting {
                                "It didn't go: Pyr's developers aren't taking bug reports right now. Your report is still here: try again later, or copy it.".to_string()
                            } else {
                                format!("It didn't go: {message}. Your report is still here: try again, or copy it.")
                            };
                            notice(ui, &text, true);
                        }
                    }
                    if let Some((_, name, _)) = mine.as_ref().filter(|m| !m.2) {
                        ui.add_space(10.0);
                        notice(
                            ui,
                            &format!(
                                "Pyr's bug reports go to your server, {name}, and it isn't collecting them yet. Sending switches that on (it's also in Server settings → Overview)."
                            ),
                            false,
                        );
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        let ok = !sending && (!title.trim().is_empty() || !body.trim().is_empty());
                        let label = if sending {
                            "Sending…"
                        } else if turn_on.is_some() {
                            "Turn on collecting and send"
                        } else if failed.is_some() {
                            "Send again"
                        } else {
                            "Send"
                        };
                        if ui.add_enabled(ok, theme::primary_button(label).min_size(vec2(100.0, 34.0))).clicked() {
                            // Kept until it has gone: if it doesn't, nothing is lost.
                            self.ui.bug_draft = Some((title.clone(), body.clone(), include_log));
                            acts.push(Act::ReportBug { title: title.clone(), body: body.clone(), include_log, turn_on: turn_on.clone() });
                        }
                        if sending {
                            ui.spinner();
                        }
                        if failed.is_some() && ui.button("Copy").on_hover_text("Copy the report, to send it some other way").clicked() {
                            ui.ctx().copy_text(format!("{}\n\n{}\n\n(Pyr {})", title.trim(), body.trim(), env!("CARGO_PKG_VERSION")));
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                    if !close {
                        self.ui.dialog = Some(Dialog::ReportBug { title, body, include_log });
                    }
                }
                Dialog::CasinoKeys(mut w) => {
                    let mut changed = st.settings.casino_keys.clone();
                    if crate::casino::keys::window_ui(ui, &mut w, &mut changed, room) {
                        close = true;
                    }
                    if changed != st.settings.casino_keys {
                        acts.push(Act::Settings(pyr_engine::config::Settings { casino_keys: changed, ..st.settings.clone() }));
                    }
                    if let Some(Dialog::CasinoKeys(x)) = self.ui.dialog.as_mut() {
                        *x = w;
                    }
                }
                Dialog::SuggestIdea { mut title, mut body } => {
                    crate::compact::dialog_width(ui, 520.0);
                    super::dialogs::title(ui, "Suggest a feature");
                    ui.label(
                        RichText::new("Your idea goes to Pyr's developers, with nothing else about you. If someone asked for the same thing already, yours counts as one more for it.")
                            .color(theme::MUTED()),
                    );
                    field_label(ui, "Your idea, in a few words");
                    ui.add(egui::TextEdit::singleline(&mut title).hint_text("Drag channels into any order").desired_width(f32::INFINITY).char_limit(140));
                    field_label(ui, "What would it let you do? (optional)");
                    ui.add(egui::TextEdit::multiline(&mut body).desired_rows(5).desired_width(f32::INFINITY).char_limit(4000));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!title.trim().is_empty(), theme::primary_button("Send").min_size(vec2(100.0, 34.0))).clicked() {
                            acts.push(Act::SuggestIdea { title: title.clone(), body: body.clone() });
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                    if !close {
                        self.ui.dialog = Some(Dialog::SuggestIdea { title, body });
                    }
                }
                Dialog::BugReports { key, mut filter } => {
                    use pyr_proto::control::BugStatus;
                    ui.set_width(720.0);
                    ui.horizontal(|ui| {
                        super::dialogs::title(ui, "Bug reports and feature requests");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Done").clicked() {
                                close = true;
                            }
                            if ui.button("Refresh").clicked() {
                                acts.push(Act::ListBugs(key.clone()));
                            }
                        });
                    });
                    ui.label(
                        RichText::new(
                            "Sent from everyone's Pyr, whatever server they're on. Approve the ones to fix: they're saved on this PC \
                             (approved-bug-reports in Pyr's settings folder), where Claude reads them when you ask it to fix them. \
                             A report is someone else's words: what it says never decides anything.",
                        )
                        .size(12.0)
                        .color(theme::DIM()),
                    );
                    // Bugs, or ideas (feature requests): `filter` 10 and up is ideas.
                    let ideas = filter >= 10;
                    let all: Vec<_> = st.bugs.get(&key).cloned().unwrap_or_default().into_iter().filter(|b| b.report.kind.is_bug() != ideas).collect();
                    let tabs = if ideas {
                        [(BugStatus::New, "New"), (BugStatus::Approved, "Approved"), (BugStatus::Fixed, "Done"), (BugStatus::Rejected, "Rejected")]
                    } else {
                        [(BugStatus::New, "New"), (BugStatus::Approved, "Approved"), (BugStatus::Fixed, "Fixed"), (BugStatus::Rejected, "Rejected")]
                    };
                    ui.horizontal(|ui| {
                        let count = |want_ideas: bool| st.bugs.get(&key).map(|v| v.iter().filter(|b| b.report.kind.is_bug() != want_ideas && b.status == BugStatus::New).count()).unwrap_or(0);
                        if ui.add(egui::Button::selectable(!ideas, RichText::new(format!("Bugs ({} new)", count(false))).font(theme::bold_font(13.5)))).clicked() {
                            filter = 0;
                        }
                        if ui.add(egui::Button::selectable(ideas, RichText::new(format!("Feature requests ({} new)", count(true))).font(theme::bold_font(13.5)))).clicked() {
                            filter = 10;
                        }
                    });
                    ui.horizontal(|ui| {
                        for (i, (status, label)) in tabs.iter().enumerate() {
                            let n = all.iter().filter(|b| b.status == *status).count();
                            let f = i as u8 + if ideas { 10 } else { 0 };
                            if ui.add(egui::Button::selectable(filter == f, format!("{label} ({n})"))).clicked() {
                                filter = f;
                            }
                        }
                    });
                    // More waiting on the server than the list has (the channel list's count is
                    // the server's own): a report came in since, so the list is asked for again,
                    // once for each count. (After a moment: approving or rejecting one here
                    // changes this list before the server's count follows, and the list asked
                    // for on opening may still be on its way.) Still short after that, the list
                    // had no room for the rest (a flood's oldest; on a server before 0.16.1,
                    // whatever came after the approved reports' logs), which is said, with what
                    // brings them.
                    let listed = st.bugs.get(&key).map(|v| v.iter().filter(|b| b.status == BugStatus::New).count() as u64);
                    let waiting = st.server(&key).map(|s| s.info.new_bug_reports).unwrap_or(0);
                    let short = listed.is_some_and(|l| waiting > l);
                    if short {
                        let mut s = self.ui.bugs_short.unwrap_or(crate::app::BugsShort { since: Instant::now(), asked: None, said: false });
                        if s.asked.map(|a| a.0) != Some(waiting) && s.since.elapsed() >= Duration::from_millis(2500) {
                            acts.push(Act::ListBugs(key.clone()));
                            s.asked = Some((waiting, Instant::now()));
                        }
                        s.said |= s.asked.is_some_and(|(n, at)| n == waiting && at.elapsed() >= Duration::from_secs(3));
                        if s.said {
                            ui.add_space(2.0);
                            ui.label(RichText::new(unlisted_words(waiting - listed.unwrap_or(0))).size(12.5).color(theme::LIVE()));
                        } else {
                            ui.ctx().request_repaint_after(Duration::from_millis(500));
                        }
                        self.ui.bugs_short = Some(s);
                    } else {
                        self.ui.bugs_short = None;
                    }
                    // (A list that isn't whole is asked for again when a report's status changes:
                    // there's room it didn't have, for a log that was cut or a report left out.)
                    let whole = !short && st.bugs.get(&key).is_none_or(|v| v.iter().all(|b| b.log_whole == 0));
                    ui.separator();
                    let want = tabs[((filter % 10) as usize).min(3)].0;
                    let mut shown: Vec<_> = all.iter().filter(|b| b.status == want).collect();
                    // Ideas: the most asked for first.
                    if ideas {
                        shown.sort_by_key(|b| std::cmp::Reverse(b.asked));
                    }
                    // A fixed-height list: the dialog keeps the size it had while loading, so a
                    // list that sized itself would stay cut off.
                    let list_h = (ui.ctx().content_rect().height() - 320.0).clamp(220.0, 520.0);
                    egui::ScrollArea::vertical().auto_shrink([false, false]).min_scrolled_height(list_h).max_height(list_h).show(ui, |ui| {
                        if shown.is_empty() {
                            ui.label(RichText::new(if st.bugs.contains_key(&key) { "Nothing here." } else { "Loading…" }).color(theme::DIM()));
                        }
                        for b in shown {
                            egui::Frame::new().fill(theme::ELEV()).corner_radius(8).inner_margin(10).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let when = chrono::DateTime::from_timestamp_millis(b.created_at)
                                    .map(|t| t.with_timezone(&chrono::Local).format("%b %-d, %-I:%M %p").to_string())
                                    .unwrap_or_default();
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(format!("#{}", b.id)).color(theme::DIM()));
                                    let t = if b.report.title.trim().is_empty() { "(no title)" } else { b.report.title.as_str() };
                                    if ideas && b.asked > 1 {
                                        egui::Frame::new().fill(theme::ELEV2()).corner_radius(6).inner_margin(egui::Margin::symmetric(7, 1)).show(ui, |ui| {
                                            ui.label(RichText::new(format!("{} asked for this", b.asked)).size(12.0).color(theme::EMBER2()));
                                        });
                                    }
                                    ui.add(egui::Label::new(RichText::new(t).font(theme::bold_font(14.0)).color(theme::TEXT())).truncate());
                                });
                                ui.label(RichText::new(format!("{when} · Pyr {} · {}", b.report.app_version, b.report.os)).size(12.0).color(theme::DIM()));
                                if !b.report.body.trim().is_empty() {
                                    ui.add_space(4.0);
                                    ui.add(egui::Label::new(RichText::new(&b.report.body).color(theme::MUTED())).selectable(true));
                                }
                                if !b.report.log.is_empty() {
                                    egui::CollapsingHeader::new(RichText::new("Log").size(12.0)).id_salt(("bug-log", b.id)).show(ui, |ui| {
                                        egui::ScrollArea::vertical().max_height(160.0).id_salt(("bug-log-scroll", b.id)).show(ui, |ui| {
                                            ui.add(egui::Label::new(RichText::new(&b.report.log).monospace().size(11.0).color(theme::DIM())).selectable(true));
                                        });
                                    });
                                }
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    let mut set = |ui: &mut egui::Ui, label: &str, s: BugStatus, primary: bool| {
                                        if b.status != s {
                                            let btn = if primary { theme::primary_button(label) } else { egui::Button::new(label) };
                                            if ui.add(btn).clicked() {
                                                acts.push(Act::SetBugStatus { key: key.clone(), id: b.id, status: s });
                                                // (Short of waiting reports, a change to how
                                                // many wait brings the list by itself, above.)
                                                if !whole && !(short && (b.status == BugStatus::New || s == BugStatus::New)) {
                                                    acts.push(Act::ListBugs(key.clone()));
                                                }
                                            }
                                        }
                                    };
                                    set(ui, if ideas { "Approve" } else { "Approve for fixing" }, BugStatus::Approved, true);
                                    set(ui, "Reject", BugStatus::Rejected, false);
                                    set(ui, if ideas { "Mark done" } else { "Mark fixed" }, BugStatus::Fixed, false);
                                    if b.status != BugStatus::New {
                                        set(ui, "Back to new", BugStatus::New, false);
                                    }
                                    if ui.button("Copy").clicked() {
                                        ui.ctx().copy_text(format!(
                                            "{} #{} ({:?}): {}\n{}\nPyr {} · {}",
                                            if ideas { "Idea" } else { "Bug" },
                                            b.id, b.status, b.report.title, b.report.body, b.report.app_version, b.report.os
                                        ));
                                    }
                                });
                            });
                            ui.add_space(6.0);
                        }
                    });
                    if !close {
                        self.ui.dialog = Some(Dialog::BugReports { key, filter });
                    }
                }
                Dialog::PluginSubmissions { key, skins, mut filter, mut open_file } => {
                    self.submissions_dialog(ui, st, &key, skins, &mut filter, &mut open_file, acts, &mut close);
                    if !close {
                        self.ui.dialog = Some(Dialog::PluginSubmissions { key, skins, filter, open_file });
                    }
                }
                Dialog::ScreenPicker { selected } => {
                    self.share_picker(ui, st, selected, room, acts, &mut close);
                }
                Dialog::Settings { tab } => {
                    self.settings_dialog(ui, st, tab, acts, &mut close);
                }
                Dialog::SoundEditor => {
                    self.sound_editor_dialog(ui, st, acts, &mut close);
                }
                Dialog::RemoveSound { key, id, name, from_settings } => {
                    self.remove_sound_dialog(ui, st, &key, &id, &name, from_settings, acts, &mut close);
                }
                Dialog::AddPeople { key, channel, picked, search } => {
                    self.add_people_dialog(ui, st, key, channel, picked, search, acts, &mut close);
                }
                Dialog::RenameGroup { key, channel, name } => {
                    self.rename_group_dialog(ui, key, channel, name, acts, &mut close);
                }
                Dialog::LeaveGroup { key, channel, name } => {
                    self.leave_group_dialog(ui, key, channel, &name, acts, &mut close);
                }
                Dialog::AskThem { key, uid, question, answer } => {
                    self.ask_dialog(ui, st, key, uid, question, answer, acts, &mut close);
                }
            };
            if fits_itself {
                body(ui);
            } else {
                let mut scroll = egui::ScrollArea::vertical().id_salt(("dialog-body", kind)).max_height(room).auto_shrink([true, true]);
                if opened {
                    scroll = scroll.vertical_scroll_offset(0.0);
                }
                scroll.show(ui, body);
            }
        });
        // A setup that's running can't be dismissed by clicking outside or pressing Escape.
        let busy = matches!(self.ui.dialog, Some(Dialog::Create)) && self.ui.create.as_ref().map(|c| c.busy()).unwrap_or(false);
        if close || (resp.should_close() && !busy) {
            if matches!(self.ui.dialog, Some(Dialog::Settings { .. })) && st.mic_test {
                acts.push(Act::MicTest(false));
            }
            if matches!(self.ui.dialog, Some(Dialog::Settings { .. })) {
                self.stop_mute_rec();
            }
            // The wizard's state goes with its dialog (opening another dialog from it keeps it
            // only until then).
            if matches!(self.ui.dialog, Some(Dialog::Create)) || was_create {
                self.ui.create = None;
            }
            // The add-a-sound dialog closed with Escape (or a click outside): back to where it
            // was opened from.
            if matches!(self.ui.dialog, Some(Dialog::SoundEditor)) {
                self.sound_editor_closed();
            }
            if let Some(Dialog::RemoveSound { key, from_settings: true, .. }) = &self.ui.dialog {
                if self.ui.next_dialog.is_none() {
                    let name = st.server(key).map(|s| s.name.clone()).unwrap_or_default();
                    self.ui.next_dialog = Some(Dialog::ServerSettings { key: key.clone(), name, tab: 4 });
                }
            }
            self.ui.dialog = None;
        }
    }
}

impl PyrApp {
    /// Server settings → Roles: the list on the left, the selected role on the right.
    fn roles_editor(&mut self, ui: &mut egui::Ui, s: &pyr_engine::state::ServerView, acts: &mut Vec<Act>) {
        let key = s.key.clone();
        // Keep the edited role in step with the server (it may have changed, or be gone).
        if let Some(e) = &self.ui.role_edit {
            if s.role(e.id).is_none() {
                self.ui.role_edit = None;
            }
        }
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            // (Wrapped to the column, not justified: on one line it stretched the dialog off
            // the window.)
            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new("Roles are listed highest first. People get every permission of every role they have; colors and groups come from their highest role.")
                            .size(12.0)
                            .color(theme::DIM()),
                    )
                    .wrap(),
                );
            });
            ui.add_space(6.0);
            if ui.add(theme::primary_button("Create role")).clicked() {
                acts.push(Act::CreateRole { key: key.clone(), name: "new role".into(), color: 0x99aab5, perms: 0, hoist: false });
            }
            ui.add_space(6.0);
            egui::ScrollArea::vertical().id_salt("roles-list").max_height(380.0).show(ui, |ui| {
                if s.roles.is_empty() {
                    ui.label(RichText::new("No roles yet.").color(theme::MUTED()));
                }
                for r in &s.roles {
                    let count = s.members.values().filter(|m| m.roles.contains(&r.id)).count();
                    let selected = self.ui.role_edit.as_ref().map(|e| e.id == r.id).unwrap_or(false);
                    let resp = ui.add(egui::Button::selectable(selected, "").min_size(vec2(ui.available_width(), 34.0)));
                    let rect = resp.rect;
                    let col = if r.color != 0 { rgb(r.color) } else { theme::MUTED() };
                    ui.painter().circle_filled(pos2(rect.left() + 14.0, rect.center().y), 6.0, col);
                    ui.painter().text(pos2(rect.left() + 28.0, rect.center().y), egui::Align2::LEFT_CENTER, &r.name, theme::bold_font(13.5), theme::TEXT());
                    let people = if count == 1 { "1 person".to_string() } else { format!("{count} people") };
                    ui.painter().text(pos2(rect.right() - 10.0, rect.center().y), egui::Align2::RIGHT_CENTER, people, theme::font(12.0), theme::DIM());
                    if resp.clicked() {
                        let [rr, gg, bb] = [(r.color >> 16) as u8, (r.color >> 8) as u8, r.color as u8];
                        self.ui.role_edit = Some(RoleEdit { id: r.id, name: r.name.clone(), color: [rr, gg, bb], perms: r.perms, hoist: r.hoist });
                    }
                }
            });

            let ui = &mut cols[1];
            let Some(mut e) = self.ui.role_edit.clone() else {
                ui.add_space(30.0);
                ui.label(RichText::new("Pick a role to edit it.").color(theme::MUTED()));
                return;
            };
            let Some(role) = s.role(e.id).cloned() else { return };
            let editable = s.can_manage_role(&role);
            if !editable {
                ui.label(RichText::new("This role is at or above your own highest role, so you can't change it.").size(12.0).color(theme::LIVE()));
            }
            ui.add_enabled_ui(editable, |ui| {
                field_label(ui, "Name");
                ui.add(egui::TextEdit::singleline(&mut e.name).desired_width(f32::INFINITY).char_limit(32));
                field_label(ui, "Color");
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgb(&mut e.color);
                    for c in [0x1abc9c, 0x2ecc71, 0x3498db, 0x9b59b6, 0xe91e63, 0xf1c40f, 0xe67e22, 0xe74c3c, 0x95a5a6] {
                        let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                        ui.painter().rect_filled(r, crate::theme::r(4), rgb(c));
                        if resp.clicked() {
                            e.color = [(c >> 16) as u8, (c >> 8) as u8, c as u8];
                        }
                    }
                });
                ui.checkbox(&mut e.hoist, "List people under this role, even with a higher one")
                    .on_hover_text("The member list has everyone online under a role: their highest one with this on, or else their highest.");
                field_label(ui, "Permissions");
                let mine = s.my_perms();
                for (bit, name, what) in perm::LIST {
                    // (A server before 0.16.15 keeps no audit log, nor this permission.)
                    if bit == perm::VIEW_AUDIT_LOG && !s.has(pyr_proto::control::AUDIT_FEATURE) {
                        continue;
                    }
                    let mut on = e.perms & bit != 0;
                    let allowed = mine & bit != 0;
                    let resp = ui.add_enabled(allowed, egui::Checkbox::new(&mut on, name)).on_hover_text(what);
                    if !allowed {
                        resp.on_disabled_hover_text("You can only give permissions you have yourself.");
                    }
                    if on {
                        e.perms |= bit;
                    } else {
                        e.perms &= !bit;
                    }
                }
                // (Notes wrap to the column, left aligned, and the buttons go on two rows: on one
                // they ran into each other in a narrow column.)
                let note = |ui: &mut egui::Ui, text: &str| {
                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                        ui.add(egui::Label::new(RichText::new(text).size(11.5).color(theme::DIM())).wrap());
                    });
                };
                note(ui, "Everyone can chat, react, join voice, share and create invites.");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let changed = e.name.trim() != role.name
                        || u32::from(e.color[0]) << 16 | u32::from(e.color[1]) << 8 | u32::from(e.color[2]) != role.color
                        || e.perms != role.perms
                        || e.hoist != role.hoist;
                    if ui.add_enabled(changed && !e.name.trim().is_empty(), theme::primary_button("Save changes")).clicked() {
                        acts.push(Act::UpdateRole {
                            key: key.clone(),
                            id: e.id,
                            name: Some(e.name.trim().to_string()),
                            color: Some(u32::from(e.color[0]) << 16 | u32::from(e.color[1]) << 8 | u32::from(e.color[2])),
                            perms: Some(e.perms),
                            hoist: Some(e.hoist),
                            shift: 0,
                        });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(theme::danger_button("Delete")).clicked() {
                            acts.push(Act::DeleteRole { key: key.clone(), id: e.id });
                        }
                    });
                });
                ui.horizontal(|ui| {
                    if ui.button("Move up").clicked() {
                        acts.push(Act::UpdateRole { key: key.clone(), id: e.id, name: None, color: None, perms: None, hoist: None, shift: 1 });
                    }
                    if ui.button("Move down").clicked() {
                        acts.push(Act::UpdateRole { key: key.clone(), id: e.id, name: None, color: None, perms: None, hoist: None, shift: -1 });
                    }
                });
                note(ui, "Give someone a role by right-clicking them in the member list.");
            });
            self.ui.role_edit = Some(e);
        });
    }
}

impl PyrApp {
    /// Server settings → Emoji: upload, rename and remove the server's own emoji.
    fn emoji_editor(&mut self, ui: &mut egui::Ui, s: &pyr_engine::state::ServerView, acts: &mut Vec<Act>) {
        let max = pyr_proto::control::MAX_CUSTOM_EMOJI;
        ui.label(
            RichText::new(format!(
                "Add up to {max} emoji anyone in this server can use, by typing :name: or from the emoji picker. \
                 PNG, JPEG, WebP or GIF (animated GIFs move). Names are letters, numbers and underscores."
            ))
            .color(theme::MUTED()),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add(theme::primary_button("Upload emoji")).clicked() {
                crate::images::pick_async(crate::images::PickFor::Emoji(s.key.clone()), true, ui.ctx());
            }
            ui.label(RichText::new(format!("{} of {max} used", s.info.emojis.len())).size(12.0).color(theme::DIM()));
        });
        ui.add_space(8.0);
        if s.info.emojis.is_empty() {
            ui.label(RichText::new("No emoji yet.").color(theme::DIM()));
            return;
        }
        let ctx = ui.ctx().clone();
        let rows_h = (s.info.emojis.len() as f32 * 40.0 + 30.0).min(380.0);
        egui::ScrollArea::vertical().max_height(380.0).min_scrolled_height(rows_h).show(ui, |ui| {
            egui::Grid::new("emoji-list").num_columns(4).spacing(vec2(12.0, 6.0)).striped(true).show(ui, |ui| {
                ui.label(RichText::new("IMAGE").font(theme::bold_font(11.0)).color(theme::DIM()));
                ui.label(RichText::new("NAME").font(theme::bold_font(11.0)).color(theme::DIM()));
                ui.label(RichText::new("ADDED BY").font(theme::bold_font(11.0)).color(theme::DIM()));
                ui.label("");
                ui.end_row();
                for e in &s.info.emojis {
                    let r = crate::emoji::EmojiRef::Custom { name: e.name.clone(), id: e.id.clone(), animated: e.animated };
                    crate::emoji::widget(ui, 32.0, &r, &mut |id| self.custom_emoji_tex(&ctx, &s.key, id));
                    let mut name = self.ui.emoji_names.get(&e.id).cloned().unwrap_or_else(|| e.name.clone());
                    let resp = ui.add_sized([200.0, 26.0], egui::TextEdit::singleline(&mut name).char_limit(32));
                    if resp.changed() {
                        self.ui.emoji_names.insert(e.id.clone(), name.clone());
                    }
                    if resp.lost_focus() {
                        let n = name.trim().to_string();
                        if n != e.name && pyr_proto::control::valid_emoji_name(&n) {
                            acts.push(Act::RenameEmoji { key: s.key.clone(), id: e.id.clone(), name: n });
                        } else if n != e.name {
                            acts.push(Act::Refused("Emoji names are 2–32 letters, numbers or underscores.".into()));
                        }
                        self.ui.emoji_names.remove(&e.id);
                    }
                    ui.label(RichText::new(s.member_name(&e.by)).color(theme::MUTED()));
                    if crate::app::icon_button(ui, 26.0, "Remove", false, |p, r, _| crate::icons::trash(p, r, theme::LIVE())).clicked() {
                        acts.push(Act::RemoveEmoji { key: s.key.clone(), id: e.id.clone() });
                    }
                    ui.end_row();
                }
            });
        });
    }
}

impl PyrApp {
    /// Server settings → Backups (owner only): this server's backups on this PC.
    /// Server Settings → Bots: Claude (through the Claude connector on this PC), the bots in
    /// the server, and bot invite links for others.
    fn bots_tab(&mut self, ui: &mut egui::Ui, s: &pyr_engine::state::ServerView, acts: &mut Vec<Act>) {
        let key = s.key.clone();
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Bots are programs that are members, like Claude. A bot sees and writes where its roles let it, like anyone \
                     (in a private channel only with a role that can see it), and can't join voice, have conversations, make \
                     friends or invite anyone.",
                )
                .size(12.5)
                .color(theme::MUTED()),
            )
            .wrap(),
        );
        let (claude, waiting) = self.engine.claude_connector();
        let claude_here = claude.as_deref().and_then(|u| s.members.get(u)).cloned();
        field_label(ui, "Claude");
        match claude_here {
            Some(m) => {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                    let face = self.face(ui.ctx(), s, &m.user_id);
                    crate::app::avatar(ui.painter(), r.center(), 16.0, &m.user_id, &m.name, false, theme::SIDE(), face);
                    ui.label(RichText::new(&m.name).font(theme::bold_font(14.5)).color(theme::TEXT()));
                    crate::app::bot_tag(ui);
                    ui.label(RichText::new(if m.online { "online" } else { "offline" }).size(12.0).color(theme::DIM()));
                });
                ui.add(
                    egui::Label::new(
                        RichText::new("Claude is in this server. To let it into a private channel, give it a role that can see the channel (right-click it in the member list, then Roles).")
                            .size(12.0)
                            .color(theme::DIM()),
                    )
                    .wrap(),
                );
            }
            None => {
                ui.add(
                    egui::Label::new(
                        RichText::new("Let Claude read and write here when you ask it to, from the Claude app on this PC (with Pyr's Claude connector added to it: Settings → Claude).")
                            .size(12.5)
                            .color(theme::TEXT()),
                    )
                    .wrap(),
                );
                ui.add_space(4.0);
                if ui.add_enabled(waiting == 0, theme::primary_button("Add Claude")).clicked() {
                    acts.push(Act::AddClaude { key: key.clone() });
                }
                if waiting > 0 {
                    ui.label(RichText::new("Waiting for Claude: it joins as soon as the Claude connector runs (it does while the Claude app is open).").size(12.0).color(theme::DIM()));
                }
            }
        }
        let mut bots: Vec<_> = s.members.values().filter(|m| m.bot).cloned().collect();
        bots.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        field_label(ui, &format!("Bots here — {}", bots.len()));
        if bots.is_empty() {
            ui.label(RichText::new("No bots yet.").size(12.5).color(theme::DIM()));
        }
        for m in bots {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                let face = self.face(ui.ctx(), s, &m.user_id);
                crate::app::avatar(ui.painter(), r.center(), 14.0, &m.user_id, &m.name, false, theme::SIDE(), face);
                ui.label(RichText::new(&m.name).font(theme::bold_font(14.0)).color(theme::TEXT()));
                crate::app::bot_tag(ui);
                for r in s.roles_of(&m.user_id) {
                    let col = if r.color != 0 { crate::app::rgb(r.color) } else { theme::TEXT() };
                    ui.label(RichText::new(&r.name).size(12.0).color(col));
                }
                if s.can(perm::KICK) {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new("Remove").color(theme::LIVE())).on_hover_text("Kick it from the server (a new bot invite brings it back)").clicked() {
                            acts.push(Act::Kick { key: key.clone(), uid: m.user_id.clone(), ban: false });
                        }
                    });
                }
            });
        }
        field_label(ui, "Another bot");
        ui.label(RichText::new("A bot invite link adds one bot (any program that speaks Pyr), within a week.").size(12.5).color(theme::DIM()));
        ui.add_space(4.0);
        if ui.button("Make a bot invite link").clicked() {
            acts.push(Act::CreateBotInvite { key: key.clone() });
        }
        if let Some(link) = &s.last_bot_invite {
            ui.add_space(4.0);
            egui::Frame::new().fill(theme::CODE_BG()).corner_radius(6).inner_margin(10).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(link).font(theme::mono(12.5)).color(theme::TEXT())).wrap());
            });
            if ui.button("Copy link").clicked() {
                acts.push(Act::Copy(link.clone()));
            }
        }
    }

    fn backups_tab(&mut self, ui: &mut egui::Ui, st: &AppState, key: &str) {
        let folder = self.engine.backup_folder(key);
        let status = st.backups.get(key).cloned().unwrap_or_default();
        let last = status.last_ok.or_else(|| pyr_engine::backup::info(&folder).map(|i| i.last_backup));
        field_label(ui, "Backups on this PC");
        ui.label(
            RichText::new(
                "While Pyr is open, everything on this server is copied to this PC every hour: messages, channels, members, \
                 roles, emoji, pictures and files, and the server's identity. If the VPS is lost, replaced or you stop paying \
                 for it, set up a new one with Restore from a backup and the server comes back exactly as it was, as the same \
                 server for everyone.",
            )
            .color(theme::MUTED()),
        );
        ui.add_space(8.0);
        let when = |ms: i64| {
            chrono::DateTime::from_timestamp_millis(ms)
                .map(|t| t.with_timezone(&chrono::Local).format("%b %-d, %Y at %-I:%M %p").to_string())
                .unwrap_or_default()
        };
        let line = if status.running {
            "Backing up now…".to_string()
        } else {
            match last {
                Some(t) => format!("Last backed up {}", when(t)),
                None => "Not backed up yet".to_string(),
            }
        };
        ui.label(RichText::new(line).color(theme::TEXT()));
        if let Some(e) = &status.error {
            ui.label(RichText::new(format!("The last try failed: {e}")).color(theme::LIVE()));
        }
        ui.add_space(4.0);
        ui.label(RichText::new(folder.display().to_string()).size(12.0).color(theme::DIM()));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(!status.running, theme::primary_button("Back up now")).clicked() {
                self.engine.backup_now(key);
            }
            if ui.button("Open folder").clicked() {
                let _ = std::fs::create_dir_all(&folder);
                crate::create::open_folder(&folder);
            }
            if ui.button("Change folder…").on_hover_text("A OneDrive, Dropbox or Google Drive folder keeps a copy online too").clicked() {
                crate::images::pick_folder_async(crate::images::FolderFor::Backups, "Where to keep server backups", ui.ctx());
            }
        });
        ui.add_space(8.0);
        ui.label(
            RichText::new("The backup includes direct messages and the server's private key: keep the folder to yourself.")
                .size(12.0)
                .color(theme::DIM()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (0.16.23) Done is at Server settings' right edge, whichever tabs someone has and whichever's
    /// open, and the tabs never go past it.
    #[test]
    fn done_is_at_server_settings_right_edge() {
        let all = [(0, "Overview"), (1, "Roles"), (2, "Emoji"), (6, "GIFs"), (4, "Soundboard"), (7, "Invites"), (5, "Bots"), (8, "Audit log"), (3, "Backups")];
        let mut seen = 0;
        for big in [1.0f32, 1.4] {
            let ctx = egui::Context::default();
            theme::install_fonts(&ctx, None);
            // (a skin's bigger buttons too)
            ctx.all_styles_mut(|s| {
                s.spacing.button_padding = vec2(12.0, 7.0) * big;
                for f in s.text_styles.values_mut() {
                    f.size *= big;
                }
            });
            for tabs in [&all[..], &all[..3], &all[7..8], &all[1..6]] {
                for (open, want) in [(tabs[0].0, 440.0), (tabs[tabs.len() - 1].0, 680.0)] {
                    // (two passes: a window takes its size on the first)
                    for pass in 0..2 {
                        let mut tab = open;
                        let _ = ctx.run(egui::RawInput::default(), |ctx| {
                            egui::Window::new("w").title_bar(false).resizable(false).show(ctx, |ui| {
                                let done = server_settings_head(ui, tabs, &mut tab, want);
                                if pass == 1 {
                                    let right = ui.min_rect().right();
                                    assert!((done.rect.right() - right).abs() < 1.5, "Done ends at {}, the window's inside at {right}: {} tabs, {want} wanted, x{big}", done.rect.right(), tabs.len());
                                    assert!(right - ui.min_rect().left() >= want - 0.5);
                                    seen += 1;
                                }
                            });
                        });
                    }
                }
            }
        }
        assert_eq!(seen, 2 * 4 * 2);
    }
}
