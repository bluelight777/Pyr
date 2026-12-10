//! Server Settings → Audit log (0.16.15), like Discord's: what's been done to the server, who
//! did it and what changed, newest first. For the owner, admins, and roles given View audit log
//! (a Tribunus, Officers): servers since 0.16.15 keep it ([`AUDIT_FEATURE`]).

use eframe::egui::{self, RichText, Sense, vec2};
use egui::text::{LayoutJob, TextFormat};
use pyr_engine::state::ServerView;
use pyr_proto::control::{AUDIT_FEATURE, AUDIT_KEEP_DAYS, AUDIT_PAGE, AuditAction, AuditChange, AuditEntry};

use crate::app::Act;
use crate::theme;

/// An entry's line: who did it, what they did, and to what ("Gonz", "kicked", "Eve").
pub(crate) fn sentence(s: &ServerView, e: &AuditEntry) -> (String, String, String) {
    // A member by their name now; one who's gone by the name they had then.
    let who = |uid: &str, then: &str| {
        s.members
            .get(uid)
            .map(|m| m.name.clone())
            .filter(|n| !n.is_empty())
            .or_else(|| Some(then.to_string()).filter(|n| !n.is_empty()))
            .unwrap_or_else(|| "someone who's gone".to_string())
    };
    let by = who(&e.by, &e.by_name);
    let off = e.changes.first().is_some_and(|c| c.after == "off");
    use AuditAction as A;
    let words = match e.action {
        A::MemberMute if off => "took off the server mute of",
        A::MemberDeafen if off => "took off the server deafen of",
        a => a.words(),
    };
    let target = match e.action {
        A::MemberKick | A::MemberBan | A::MemberRank | A::MemberRoles | A::MemberMute | A::MemberDeafen | A::MemberMove | A::MessageDelete => {
            who(&e.target, &e.target_name)
        }
        A::InviteCreate | A::InviteRevoke => e.target.clone(),
        A::BotInvite | A::ServerUpdate | A::ServerIcon => String::new(),
        _ => e.target_name.clone(),
    };
    (by, words.to_string(), target)
}

/// One thing that changed, as a line: "Name: war-room → war-council", "Given: Officers".
pub(crate) fn change_line(c: &AuditChange) -> String {
    match (c.before.is_empty(), c.after.is_empty()) {
        (false, false) => format!("{}: {} → {}", c.what, c.before, c.after),
        (true, false) => format!("{}: {}", c.what, c.after),
        (false, true) => format!("{}: {} → none", c.what, c.before),
        (true, true) => c.what.clone(),
    }
}

/// The changes worth a line of their own (a mute's on or off is in its sentence already).
fn shown_changes(e: &AuditEntry) -> &[AuditChange] {
    match e.action {
        AuditAction::MemberMute | AuditAction::MemberDeafen => &[],
        _ => &e.changes,
    }
}

impl crate::app::PyrApp {
    /// Server Settings → Audit log: who did what, newest first, filtered by who and by what,
    /// a page at a time.
    pub(crate) fn audit_tab(&mut self, ui: &mut egui::Ui, s: &ServerView, acts: &mut Vec<Act>) {
        let key = s.key.clone();
        if !s.has(AUDIT_FEATURE) {
            crate::dialogs::notice(ui, "This server's Pyr is older than 0.16.15: it keeps no audit log until it's updated.", false);
            return;
        }
        let view = s.audit.clone().unwrap_or_default();
        // Read afresh when the tab opens (it wasn't drawn the pass before), and every half
        // minute while only the newest page shows (one with older pages read stays put).
        let pass = ui.ctx().cumulative_pass_nr();
        let (drawn_id, asked_id) = (egui::Id::new(("audit-drawn", &key)), egui::Id::new(("audit-asked", &key)));
        let now = ui.input(|i| i.time);
        let drawn: Option<u64> = ui.data(|d| d.get_temp(drawn_id));
        let asked: Option<f64> = ui.data(|d| d.get_temp(asked_id));
        ui.data_mut(|d| d.insert_temp(drawn_id, pass));
        let opened = drawn.is_none_or(|p| p + 1 < pass);
        if opened || (view.entries.len() <= AUDIT_PAGE && !view.loading && asked.is_none_or(|t| now - t > 30.0)) {
            ui.data_mut(|d| d.insert_temp(asked_id, now));
            acts.push(Act::AuditLog { key: key.clone(), by: view.by.clone(), action: view.action, older: false });
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(30));

        ui.label(
            RichText::new(format!(
                "What's been done to this server, newest first: who did it, and what changed. Kept for {AUDIT_KEEP_DAYS} days. \
                 The owner and admins see it, and roles given View audit log."
            ))
            .size(12.5)
            .color(theme::MUTED()),
        );
        ui.add_space(8.0);
        // Who, and what.
        let mut by = view.by.clone();
        let mut action = view.action;
        ui.horizontal(|ui| {
            let mut people: Vec<(String, String)> = s.members.values().map(|m| (m.name.clone(), m.user_id.clone())).collect();
            people.sort_by_key(|(n, _)| n.to_lowercase());
            let shown = match &by {
                None => "Everyone".to_string(),
                Some(uid) => people.iter().find(|(_, u)| u == uid).map(|(n, _)| n.clone()).unwrap_or_else(|| s.member_name(uid)),
            };
            egui::ComboBox::from_id_salt(("audit-by", &key)).selected_text(shown).width(200.0).height(320.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut by, None, "Everyone");
                for (name, uid) in &people {
                    ui.selectable_value(&mut by, Some(uid.clone()), name);
                }
            });
            let shown = action.map(|a| a.name()).unwrap_or("All actions");
            egui::ComboBox::from_id_salt(("audit-what", &key)).selected_text(shown).width(220.0).height(320.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut action, None, "All actions");
                for a in AuditAction::ALL {
                    ui.selectable_value(&mut action, Some(a), a.name());
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(!view.loading, egui::Button::new("Refresh")).clicked() {
                    ui.data_mut(|d| d.insert_temp(asked_id, now));
                    acts.push(Act::AuditLog { key: key.clone(), by: by.clone(), action, older: false });
                }
                if view.loading {
                    ui.spinner();
                }
            });
        });
        if by != view.by || action != view.action {
            ui.data_mut(|d| d.insert_temp(asked_id, now));
            acts.push(Act::AuditLog { key: key.clone(), by: by.clone(), action, older: false });
        }
        ui.add_space(8.0);
        if let Some(e) = &s.audit_error {
            crate::dialogs::notice(ui, e, true);
            ui.add_space(6.0);
        }
        if view.entries.is_empty() {
            let words = if view.loading {
                "Reading the audit log…"
            } else if view.by.is_some() || view.action.is_some() {
                "Nothing like that in the audit log."
            } else {
                "Nothing's been done yet: what admins and moderators do here shows up as they do it."
            };
            ui.label(RichText::new(words).color(theme::MUTED()));
            return;
        }
        egui::ScrollArea::vertical().max_height(440.0).auto_shrink([false, true]).show(ui, |ui| {
            for e in &view.entries {
                self.audit_row(ui, s, e);
                ui.add_space(6.0);
            }
            if view.more {
                ui.add_space(2.0);
                ui.vertical_centered(|ui| {
                    if ui.add_enabled(!view.loading, egui::Button::new(if view.loading { "Reading…" } else { "Load older" })).clicked() {
                        acts.push(Act::AuditLog { key: key.clone(), by: view.by.clone(), action: view.action, older: true });
                    }
                });
            }
        });
    }

    /// One entry: their picture, "Gonz kicked Eve", when, and what changed.
    fn audit_row(&mut self, ui: &mut egui::Ui, s: &ServerView, e: &AuditEntry) {
        let (by, words, target) = sentence(s, e);
        egui::Frame::new().fill(theme::ELEV()).corner_radius(theme::r(8)).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                let face = self.face(ui.ctx(), s, &e.by);
                crate::app::avatar(ui.painter(), r.center(), 16.0, &e.by, &by, false, theme::ELEV(), face);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    let bold = TextFormat { font_id: theme::bold_font(13.5), color: theme::TEXT(), ..Default::default() };
                    let plain = TextFormat { font_id: theme::font(13.5), color: theme::MUTED(), ..Default::default() };
                    let mut job = LayoutJob::default();
                    job.append(&by, 0.0, bold.clone());
                    job.append(&format!(" {words}"), 0.0, plain);
                    if !target.is_empty() {
                        job.append(&format!(" {target}"), 0.0, bold);
                    }
                    job.wrap.max_width = ui.available_width();
                    ui.label(job);
                    ui.label(RichText::new(crate::chat::when(e.at)).size(11.5).color(theme::DIM()));
                    for c in shown_changes(e) {
                        ui.add(egui::Label::new(RichText::new(change_line(c)).size(12.5).color(theme::BODY())).wrap());
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_proto::control::{Member, Role};

    fn entry(action: AuditAction, by: &str, by_name: &str, target: &str, target_name: &str, changes: Vec<AuditChange>) -> AuditEntry {
        AuditEntry { id: 1, at: 0, by: by.into(), by_name: by_name.into(), action, target: target.into(), target_name: target_name.into(), changes }
    }

    #[test]
    fn entries_read_as_sentences() {
        let mut s = ServerView::new("k".into(), "Brethren".into(), "a".into());
        for (uid, name) in [("u1", "Gonz"), ("u2", "Eve")] {
            s.members.insert(uid.into(), Member { user_id: uid.into(), name: name.into(), role: Role::Member, ..Default::default() });
        }
        // Who's here by their name now; who's gone by the name they had.
        let kick = entry(AuditAction::MemberKick, "u1", "Old name", "u3", "Troll", vec![]);
        assert_eq!(sentence(&s, &kick), ("Gonz".into(), "kicked".into(), "Troll".into()));
        let gone = entry(AuditAction::ChannelDelete, "u9", "Marcus", "5", "war-council", vec![]);
        assert_eq!(sentence(&s, &gone), ("Marcus".into(), "deleted the channel".into(), "war-council".into()));
        let mute = entry(AuditAction::MemberMute, "u1", "", "u2", "", vec![AuditChange::new("Server muted", "", "off")]);
        assert_eq!(sentence(&s, &mute).1, "took off the server mute of");
        assert!(shown_changes(&mute).is_empty());
        let icon = entry(AuditAction::ServerIcon, "u1", "", "", "", vec![]);
        assert_eq!(sentence(&s, &icon).2, "");
        // What changed, a line each.
        assert_eq!(change_line(&AuditChange::new("Name", "war-room", "war-council")), "Name: war-room → war-council");
        assert_eq!(change_line(&AuditChange::new("Given", "", "Officers")), "Given: Officers");
        assert_eq!(change_line(&AuditChange::new("Seen by", "Officers", "")), "Seen by: Officers → none");
    }
}
