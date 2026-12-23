//! Forwarding a message (0.16.26), like Discord's. Blue, Dec 22: "give me the ability to forward messages,
//! make it work similar to Discord for Pyr."
//!
//! Forward, by Reply over a message and in its menu, opens the window here: my conversations, channels and
//! friends on every server I'm on, to search and pick up to five of, what's being forwarded, and room for a
//! few words of my own to go after it. What's forwarded shows with "Forwarded" over it, a line along it, and
//! under it when it was first written and the channel it's from, for those who can open that. The sending is
//! the engine's (`pyr_engine::forward`).

use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, Key, Rect, RichText, Sense, Stroke, pos2, vec2};
use pyr_engine::forward::{MOST_PLACES, Place};
use pyr_engine::state::{AppState, ServerView};
use pyr_proto::control::{ChannelId, ChannelKind, Group, Lock, Message, RelationKind, UserId};
use pyr_proto::sealed::Forwarded;

use crate::app::{Act, Dialog, Presence, PyrApp, avatar};
use crate::dialogs::{input, title};
use crate::emoji::{self, Laid};
use crate::{icons, theme};

/// Somewhere it can go, as the window lists it.
#[derive(Clone, Debug)]
pub struct Row {
    pub key: String,
    pub place: Place,
    pub name: String,
    pub server: String,
    what: What,
    /// Files can go there: a direct message or group, on a server that takes them.
    pub files: bool,
}

#[derive(Clone, Debug)]
enum What {
    Text,
    Voice,
    Person(UserId),
    Group(Group),
}

/// How high a place in the list is.
const ROW: f32 = 44.0;

/// Whether a message can be forwarded: it was opened, and there's something in it that's still there.
pub fn can(m: &Message) -> bool {
    matches!(m.lock, Lock::Plain | Lock::Open) && (!m.content.trim().is_empty() || m.attachments.iter().any(|a| !a.expired))
}

/// A server's people are all listed when there are this many at most; on a bigger one they're found by name.
const FEW: usize = 60;

/// Where a message of server `from` can go, what `q` looks for in it: conversations first, the latest at the
/// top, then the channels, then friends I haven't written to and the rest of the people on its server. While
/// something's looked for, what starts with it comes first, and everyone I share a server with is there too.
pub fn places(st: &AppState, from: &str, q: &str) -> Vec<Row> {
    let q = q.trim().trim_start_matches(['#', '@']).to_lowercase();
    let mut out: Vec<(i64, i64, String, Row)> = Vec::new();
    let mut have: Vec<&str> = Vec::new();
    let servers = || st.servers.iter().filter(|s| s.status.is_connected());
    for s in servers() {
        let here = s.key == from;
        let far = !here as i64;
        let mut put = |rank: i64, order: i64, place: Place, name: String, what: What, files: bool| {
            out.push((rank, order, name.to_lowercase(), Row { key: s.key.clone(), place, name, server: s.name.clone(), what, files }));
        };
        for d in &s.dms {
            have.push(&d.with);
            // (One nobody's written in yet isn't a conversation to go on with: they're among the friends.)
            let Some(last) = d.last_message else { continue };
            if !st.blocked.contains(&d.with) {
                put(far, -last, Place::Channel(d.id), s.member_name(&d.with), What::Person(d.with.clone()), crate::chat::files_go_here(s, d.id));
            }
        }
        for g in &s.groups {
            put(far, -g.last_message.unwrap_or(0), Place::Channel(g.id), s.group_name(g, &st.my_uid), What::Group(g.clone()), crate::chat::files_go_here(s, g.id));
        }
        for (i, c) in s.channels.iter().enumerate().filter(|(_, c)| s.can_post(c.id)) {
            let (rank, what) = if c.kind == ChannelKind::Voice { (4, What::Voice) } else { (2, What::Text) };
            put(rank + far, i as i64, Place::Channel(c.id), c.name.clone(), what, false);
        }
    }
    // Everyone else, once each: friends, the people it's among, and when someone's looked for, whoever's on a
    // server with me.
    let first = servers().filter(|s| s.key == from).chain(servers().filter(|s| s.key != from));
    let mut met: Vec<&str> = Vec::new();
    for s in first {
        for m in s.members.values() {
            let friend = st.relation(&m.user_id) == Some(RelationKind::Friend);
            let known = m.user_id == st.my_uid || m.bot || st.blocked.contains(&m.user_id) || met.contains(&m.user_id.as_str());
            // (A conversation of ours that's been written in is listed already.)
            let listed = have.contains(&m.user_id.as_str()) && servers().any(|s| s.dm_with(&m.user_id).is_some_and(|d| d.last_message.is_some()));
            let near = s.key == from && s.members.len() <= FEW;
            if known || listed || !(friend || near || !q.is_empty()) || !s.has(pyr_proto::control::DMS_FEATURE) {
                continue;
            }
            met.push(&m.user_id);
            let name = s.member_name(&m.user_id);
            let files = s.has(pyr_proto::control::DM_FILES_FEATURE) && s.has(pyr_proto::control::SEALED_FEATURE);
            let what = What::Person(m.user_id.clone());
            out.push((if friend { 6 } else { 7 }, 0, name.to_lowercase(), Row { key: s.key.clone(), place: Place::Person(m.user_id.clone()), name, server: s.name.clone(), what, files }));
        }
    }
    if !q.is_empty() {
        // How well it fits: its name starts so, a word of it does, it's in it somewhere, or it's its server.
        let fit = |r: &Row, name: &str| {
            let bare = name.trim_start_matches(|c: char| !c.is_alphanumeric());
            if bare.starts_with(&q) || name.starts_with(&q) {
                0
            } else if name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(&q)) {
                1
            } else if name.contains(&q) {
                2
            } else if r.server.to_lowercase().contains(&q) {
                3
            } else {
                9
            }
        };
        out = out.into_iter().map(|(rank, order, name, r)| (fit(&r, &name) * 100 + rank, order, name, r)).filter(|x| x.0 < 900).collect();
    }
    out.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
    out.into_iter().map(|x| x.3).collect()
}

/// What a message is besides its words, in a few: "3 pictures", "holiday.mp4 (31.1 MB)".
fn besides(m: &Message) -> Option<String> {
    let files: Vec<_> = m.attachments.iter().filter(|a| a.parts > 0).collect();
    let (_, gifs) = crate::server_gifs::split(&m.content);
    let pictures = m.attachments.len() - files.len() + gifs.len();
    let mut out = Vec::new();
    match pictures {
        0 => {}
        1 => out.push("1 picture".to_string()),
        n => out.push(format!("{n} pictures")),
    }
    out.extend(files.iter().map(|f| format!("{} ({})", f.name, crate::chat::size_text(f.size))));
    (!out.is_empty()).then(|| out.join(" · "))
}

impl PyrApp {
    /// Opens Forward to for a message.
    pub(crate) fn open_forward(&mut self, key: &str, m: &Message) {
        self.ui.dialog = Some(Dialog::Forward { key: key.to_string(), message: Arc::new(m.clone()), picked: Vec::new(), search: String::new(), note: String::new() });
    }

    /// Forward to: where, what, and a few words with it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn forward_dialog(
        &mut self,
        ui: &mut egui::Ui,
        st: &AppState,
        key: String,
        message: Arc<Message>,
        mut picked: Vec<(String, Place)>,
        mut search: String,
        mut note: String,
        acts: &mut Vec<Act>,
        close: &mut bool,
    ) {
        ui.set_width(440.0);
        let Some(s) = st.server(&key) else {
            *close = true;
            return;
        };
        title(ui, "Forward to");
        let has_files = message.attachments.iter().any(|a| a.parts > 0);
        let find = input(ui, &mut search, "Find a channel, a person or a group");
        // Enter ticks the first one found; with nothing being looked for, it sends. (Enter takes the box's
        // focus away, which is how it's known to have been pressed there.)
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        let entered = enter && find.lost_focus();
        if ui.memory(|m| m.focused().is_none()) {
            find.request_focus();
        }
        ui.add_space(6.0);
        let rows = places(st, &key, &search);
        let several = st.servers.iter().filter(|s| s.status.is_connected()).count() > 1;
        let mut send = false;
        let mut toggle = None;
        if entered {
            if search.trim().is_empty() {
                send = !picked.is_empty();
            } else {
                toggle = rows.iter().position(|r| r.files || !has_files);
                search.clear();
            }
            find.request_focus();
        }
        ui.scope(|ui| {
            // (Each row up against the next, so there's nowhere between two that a click does nothing; and half
            // a one at the bottom, so it's plain there are more.)
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical().max_height(ROW * 5.5).min_scrolled_height(120.0).auto_shrink([false, false]).show_rows(ui, ROW, rows.len().max(1), |ui, range| {
                if rows.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Nothing by that name.").color(theme::DIM()));
                }
                for i in range {
                    let Some(r) = rows.get(i) else { continue };
                    let on = picked.iter().any(|p| p.0 == r.key && p.1 == r.place);
                    let open = (r.files || !has_files) && (on || picked.len() < MOST_PLACES);
                    if self.forward_row(ui, st, r, on, open, several, has_files && !r.files) {
                        toggle = Some(i);
                    }
                }
            });
        });
        if let Some(r) = toggle.and_then(|i| rows.get(i)) {
            let place = (r.key.clone(), r.place.clone());
            if picked.contains(&place) {
                picked.retain(|p| *p != place);
            } else if picked.len() < MOST_PLACES {
                picked.push(place);
            }
        }
        ui.add_space(10.0);
        self.forward_preview(ui, s, &message);
        ui.add_space(8.0);
        let words = input(ui, &mut note, "Add a message, if you like");
        if enter && words.lost_focus() {
            send = !picked.is_empty();
            words.request_focus();
        }
        ui.add_space(12.0);
        let all = places(st, &key, "");
        let names: Vec<String> = picked.iter().map(|p| all.iter().find(|r| r.key == p.0 && r.place == p.1).map_or_else(|| place_name(st, p), |r| r.shown())).collect();
        ui.horizontal(|ui| {
            let ready = !picked.is_empty();
            let label = if picked.len() > 1 { format!("Forward to {}", picked.len()) } else { "Forward".into() };
            send |= ui.add_enabled(ready, theme::primary_button(&label).min_size(vec2(120.0, 34.0))).clicked();
            if ui.button("Cancel").clicked() {
                *close = true;
            }
            let (text, color) = match picked.len() {
                0 => (format!("Pick up to {MOST_PLACES}"), theme::DIM()),
                MOST_PLACES => (format!("{} (that's as many as go at once)", names.join(", ")), theme::MUTED()),
                _ => (names.join(", "), theme::MUTED()),
            };
            let w = ui.available_width();
            emoji::label_line(ui, &text, theme::font(12.0), color, w, &mut |_| None);
        });
        if send && !picked.is_empty() {
            let said = if names.len() == 1 { format!("Forwarded to {}.", emoji::without_emoji(&names[0])) } else { format!("Forwarded to {} places.", names.len()) };
            acts.push(Act::Forward { key: key.clone(), message: message.clone(), to: picked.clone(), note: note.clone() });
            acts.push(Act::Toast(said, false));
            *close = true;
        }
        if !*close {
            self.ui.dialog = Some(Dialog::Forward { key, message, picked, search, note });
        }
    }

    /// One place it can go. `open`: it can be picked (or unpicked) now. `no_files`: it can't, since files don't
    /// go there. Whether it was clicked.
    #[allow(clippy::too_many_arguments)]
    fn forward_row(&mut self, ui: &mut egui::Ui, st: &AppState, r: &Row, on: bool, open: bool, several: bool, no_files: bool) -> bool {
        let (all, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), if open { Sense::click() } else { Sense::hover() });
        let row = all.shrink2(vec2(0.0, 3.0));
        if on {
            theme::selected(ui.painter(), row, 6, theme::ELEV2());
        } else if resp.hovered() && open {
            ui.painter().rect_filled(row, theme::r(6), theme::HOVER());
        }
        let c = pos2(row.left() + 21.0, row.center().y);
        let ink = if open { theme::TEXT() } else { theme::DIM() };
        let icon = Rect::from_center_size(c, vec2(18.0, 18.0));
        match (&r.what, st.server(&r.key)) {
            (What::Person(uid), Some(s)) => {
                let face = self.face(ui.ctx(), s, uid);
                avatar(ui.painter(), c, 14.0, uid, &r.name, false, theme::ELEV(), face);
                let there = Presence::in_server(s, uid);
                if there.here() {
                    crate::app::status_dot(ui.painter(), c + vec2(10.0, 10.0), there, theme::ELEV());
                }
            }
            (What::Group(g), Some(s)) => {
                let p = ui.painter().clone();
                crate::calls::group_picture(self, &p, ui.ctx(), s, g, &st.my_uid, c, 14.0, theme::ELEV());
            }
            (What::Voice, _) => icons::speaker(ui.painter(), icon, theme::MUTED()),
            _ => icons::hash(ui.painter(), icon, theme::MUTED()),
        }
        // A tick box on the right, and its server before it (or why it can't go there).
        let b = Rect::from_center_size(pos2(row.right() - 18.0, row.center().y), vec2(20.0, 20.0));
        if open {
            ui.painter().rect_filled(b, theme::r(5), if on { theme::EMBER() } else { theme::MAIN() });
            ui.painter().rect_stroke(b, theme::r(5), Stroke::new(1.0_f32, if on { theme::EMBER() } else { theme::LINE() }), egui::StrokeKind::Inside);
            if on {
                icons::tick(ui.painter(), b.shrink(3.0), theme::on_ember());
            }
        }
        let mut right = b.left() - 10.0;
        let beside = if no_files { "Files only go to people and groups".to_string() } else if several { r.server.clone() } else { String::new() };
        if !beside.is_empty() {
            let g = Laid::new(ui.painter(), &beside, theme::font(12.0), theme::DIM(), row.width() * 0.42, 1);
            g.paint(ui.painter(), pos2(right - g.size().x, row.center().y - g.size().y / 2.0));
            right -= g.size().x + 10.0;
        }
        let left = row.left() + 44.0;
        emoji::paint_text(ui.painter(), pos2(left, row.center().y), Align2::LEFT_CENTER, &r.name, theme::font(14.5), ink, Some((right - left).max(40.0)));
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, open, on, &r.name));
        open && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    /// What's being forwarded: its first words, and its first picture.
    fn forward_preview(&mut self, ui: &mut egui::Ui, s: &ServerView, m: &Message) {
        let w = ui.available_width();
        let (text, _) = crate::server_gifs::split(&m.content);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let besides = besides(m);
        let picture = m.attachments.iter().find(|a| a.parts == 0);
        let room = w - 28.0 - if picture.is_some() { 56.0 } else { 0.0 };
        let words = (!text.is_empty()).then(|| Laid::new(ui.painter(), &text, theme::font(13.5), theme::BODY(), room, 2));
        let more = besides.map(|b| Laid::new(ui.painter(), &b, theme::font(12.0), theme::MUTED(), room, 1));
        let h: f32 = [&words, &more].into_iter().flatten().map(|l| l.size().y).sum::<f32>() + if words.is_some() && more.is_some() { 4.0 } else { 0.0 };
        let (r, _) = ui.allocate_exact_size(vec2(w, (h + 20.0).max(if picture.is_some() { 60.0 } else { 38.0 })), Sense::hover());
        ui.painter().rect_filled(r, theme::r(8), theme::SIDE_DARK());
        bar(ui.painter(), Rect::from_min_max(r.min + vec2(9.0, 9.0), pos2(r.left() + 12.0, r.bottom() - 9.0)));
        let mut y = r.center().y - h / 2.0;
        for l in [&words, &more].into_iter().flatten() {
            l.paint(ui.painter(), pos2(r.left() + 20.0, y));
            y += l.size().y + 4.0;
        }
        if let Some(a) = picture {
            let at = Rect::from_center_size(pos2(r.right() - 32.0, r.center().y), vec2(44.0, 44.0));
            let bytes = match self.engine.file(&s.key, &a.id) {
                pyr_engine::files::FileState::Ready(b) => Some(b),
                _ => None,
            };
            let t = ui.input(|i| i.time);
            match self.images.get_still(ui.ctx(), &format!("fwd:{}", a.id), bytes, 160).frame(t) {
                Some((tex, size)) => {
                    let uv = crate::chat::cover_uv(at, size);
                    ui.painter().add(egui::epaint::RectShape::filled(at, theme::r(6), Color32::WHITE).with_texture(tex, uv));
                }
                None => {
                    ui.painter().rect_filled(at, theme::r(6), theme::ELEV());
                }
            }
        }
    }

    /// Draws what was forwarded (`body`) as that: "Forwarded" over it, a line along it, and under it when it
    /// was written and where. The channel it's from opens with a click, for who can see it.
    pub(crate) fn forwarded(&mut self, ui: &mut egui::Ui, s: &ServerView, f: &Forwarded, body: impl FnOnce(&mut Self, &mut egui::Ui)) {
        forwarded_label(ui);
        let mut go = None;
        ui.horizontal_top(|ui| {
            let line = ui.painter().add(egui::Shape::Noop);
            let left = ui.cursor().left();
            ui.add_space(12.0);
            let inner = ui.vertical(|ui| {
                body(self, ui);
                go = source(ui, s, f);
            });
            let r = inner.response.rect;
            ui.painter().set(line, bar_shape(Rect::from_min_max(pos2(left, r.top() + 1.0), pos2(left + 3.0, r.bottom() - 1.0))));
        });
        if let Some(channel) = go {
            self.ui.server = Some(s.key.clone());
            self.ui.dm = None;
            self.ui.channel.insert(s.key.clone(), channel);
            self.ui.call_view = false;
            self.ui.go_to = f.message.map(|message| crate::chat::GoTo { key: s.key.clone(), channel, message, pages: 0 });
        }
    }
}

impl Row {
    /// Its name as it's said: a channel's with its "#".
    fn shown(&self) -> String {
        match self.what {
            What::Text => format!("#{}", self.name),
            _ => self.name.clone(),
        }
    }
}

/// The name of a place that's no longer listed.
fn place_name(st: &AppState, p: &(String, Place)) -> String {
    match (&p.1, st.server(&p.0)) {
        (Place::Person(uid), Some(s)) => s.member_name(uid),
        (Place::Channel(c), Some(s)) => s.channel(*c).map_or_else(|| "a conversation".into(), |c| c.name.clone()),
        _ => "somewhere that's gone".into(),
    }
}

/// "Forwarded", over a message from somewhere else.
pub(crate) fn forwarded_label(ui: &mut egui::Ui) {
    // (A line of its own height, not a row of buttons'.)
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 16.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let (r, _) = ui.allocate_exact_size(vec2(13.0, 16.0), Sense::hover());
            icons::forward(ui.painter(), Rect::from_center_size(r.center(), vec2(13.0, 13.0)), theme::MUTED());
            ui.label(RichText::new("Forwarded").italics().size(12.5).color(theme::MUTED()));
        });
    });
}

/// When what was forwarded was written, and the channel it's from, if I can see that. The channel, clicked.
fn source(ui: &mut egui::Ui, s: &ServerView, f: &Forwarded) -> Option<ChannelId> {
    let channel = f.channel.and_then(|c| s.channel(c));
    if f.at <= 0 && channel.is_none() {
        return None;
    }
    ui.add_space(1.0);
    let mut words = channel.map(|c| if c.kind == ChannelKind::Text { format!("#{}", c.name) } else { c.name.clone() }).into_iter().collect::<Vec<_>>();
    if f.at > 0 {
        words.push(crate::chat::when(f.at));
    }
    let words = Laid::new(ui.painter(), &words.join("  ·  "), theme::font(12.0), theme::MUTED(), (ui.available_width() - 20.0).max(60.0), 1);
    let more = if channel.is_some() { 14.0 } else { 0.0 };
    let (r, resp) = ui.allocate_exact_size(words.size() + vec2(more, 2.0), if channel.is_some() { Sense::click() } else { Sense::hover() });
    let lit = channel.is_some() && resp.hovered();
    if lit {
        ui.painter().rect_filled(r.expand2(vec2(5.0, 1.0)), theme::r(4), theme::ELEV());
    }
    words.paint(ui.painter(), pos2(r.left(), r.center().y - words.size().y / 2.0));
    let channel = channel?;
    // (An arrow to the right: there.)
    let a = pos2(r.right() - 4.0, r.center().y);
    let ink = Stroke::new(1.6_f32, if lit { theme::TEXT() } else { theme::MUTED() });
    ui.painter().add(egui::Shape::line(vec![a + vec2(-3.0, -4.0), a + vec2(1.0, 0.0), a + vec2(-3.0, 4.0)], ink));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Go to that channel").clicked().then_some(channel.id)
}

/// The line along what's forwarded.
fn bar_shape(r: Rect) -> egui::Shape {
    egui::Shape::rect_filled(r, theme::r(2), theme::LINE())
}

fn bar(p: &egui::Painter, r: Rect) {
    p.add(bar_shape(r));
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_engine::state::ConnStatus;
    use pyr_proto::control::{Attachment, Channel, DM_FILES_FEATURE, DMS_FEATURE, Dm, Member, SEALED_FEATURE};

    fn member(uid: &str, name: &str) -> Member {
        serde_json::from_value(serde_json::json!({ "user_id": uid, "name": name, "role": "member", "online": true, "joined_at": 0 })).unwrap()
    }

    fn channel(id: ChannelId, name: &str, kind: ChannelKind, post: bool) -> Channel {
        serde_json::from_value(serde_json::json!({ "id": id, "name": name, "kind": kind, "position": id, "read_only": !post })).unwrap()
    }

    fn server(key: &str, name: &str, channels: Vec<Channel>, people: &[(&str, &str)]) -> ServerView {
        let mut s = ServerView::new(key.into(), name.into(), "127.0.0.1:1".into());
        s.status = ConnStatus::Connected;
        s.features = [DMS_FEATURE, DM_FILES_FEATURE, SEALED_FEATURE].map(String::from).to_vec();
        s.channels = channels;
        for (u, n) in people {
            s.members.insert(u.to_string(), member(u, n));
        }
        s.members.insert("me".into(), member("me", "Me"));
        s.me = Some(member("me", "Me"));
        s
    }

    fn state() -> AppState {
        use ChannelKind::{Text, Voice};
        let mut camp = server(
            "camp",
            "Camp",
            vec![channel(1, "\u{1F525} general", Text, true), channel(2, "news", Text, false), channel(3, "Lounge", Voice, true), channel(4, "clips", Text, true)],
            &[("ann", "Ann"), ("bob", "Bob"), ("cat", "Cat"), ("dan", "Dan"), ("bot", "Claude")],
        );
        camp.members.get_mut("bot").unwrap().bot = true;
        camp.dms = vec![
            Dm { id: 10, with: "ann".into(), last_message: Some(50), last_from: None },
            Dm { id: 11, with: "bob".into(), last_message: Some(90), last_from: None },
            Dm { id: 12, with: "cat".into(), last_message: None, last_from: None },
        ];
        camp.relations.insert("cat".into(), RelationKind::Friend);
        let mut cove = server("cove", "Cove", vec![channel(1, "general", Text, true)], &[("ann", "Ann"), ("cat", "Cat")]);
        cove.dms = vec![Dm { id: 7, with: "ann".into(), last_message: Some(999), last_from: None }];
        let away = ServerView { status: ConnStatus::Connecting, ..server("away", "Away", vec![channel(1, "general", Text, true)], &[]) };
        AppState { my_uid: "me".into(), my_name: "Me".into(), servers: vec![cove, camp, away], ..Default::default() }
    }

    fn names(rows: &[Row]) -> Vec<String> {
        rows.iter().map(|r| format!("{}@{}", r.shown(), r.server)).collect()
    }

    /// Conversations first (this server's, the latest at the top), then channels I can write in, then friends
    /// I've no conversation with and the others here; nothing of a server that isn't connected, no bots, nobody
    /// blocked, each once.
    #[test]
    fn everywhere_it_can_go() {
        let mut st = state();
        assert_eq!(
            names(&places(&st, "camp", "")),
            ["Bob@Camp", "Ann@Camp", "Ann@Cove", "#\u{1F525} general@Camp", "#clips@Camp", "#general@Cove", "Lounge@Camp", "Cat@Camp", "Dan@Camp"]
        );
        // From Cove, Dan (only on Camp) is there to be looked for; and in a crowd, only friends are listed.
        assert_eq!(names(&places(&st, "cove", ""))[0], "Ann@Cove");
        assert!(!names(&places(&st, "cove", "")).contains(&"Dan@Camp".to_string()) && names(&places(&st, "cove", "dan")) == ["Dan@Camp"]);
        for i in 0..FEW {
            st.servers[1].members.insert(format!("u{i}"), member(&format!("u{i}"), &format!("Someone {i}")));
        }
        assert_eq!(names(&places(&st, "camp", "")).last().unwrap(), "Cat@Camp");
        let cat = places(&st, "cove", "").pop().unwrap();
        assert_eq!((cat.place, cat.key.as_str(), cat.files), (Place::Person("cat".into()), "cove", true));
        // Files go to people and groups alone.
        for r in places(&st, "camp", "") {
            assert_eq!(r.files, matches!(r.what, What::Person(_)), "{}", r.name);
        }
        st.blocked.insert("ann".into());
        assert!(!names(&places(&st, "camp", "a")).iter().any(|n| n.starts_with("Ann")));
    }

    /// What's looked for: names that start with it, then a word in them that does, then anywhere in them, then a
    /// server's; and then anyone I share a server with can be found.
    #[test]
    fn looked_for() {
        let st = state();
        let find = |q: &str| names(&places(&st, "camp", q));
        assert_eq!(find("#GEN"), ["#\u{1F525} general@Camp", "#general@Cove"]);
        assert_eq!(find("da"), ["Dan@Camp"]);
        assert_eq!(find("@bob"), ["Bob@Camp"]);
        assert_eq!(find("an")[..3], ["Ann@Camp", "Ann@Cove", "Dan@Camp"]);
        assert_eq!(find("cove"), ["Ann@Cove", "#general@Cove"]);
        assert!(find("claude").is_empty() && find("news").is_empty() && find("zzz").is_empty());
    }

    #[test]
    fn what_can_be_forwarded() {
        let mut m: Message = serde_json::from_value(serde_json::json!({ "id": 1, "channel_id": 1, "author": "ann", "content": "hi", "created_at": 5 })).unwrap();
        assert!(can(&m));
        for l in [Lock::Waiting, Lock::Forged, Lock::Damaged] {
            m.lock = l;
            assert!(!can(&m));
        }
        m.lock = Lock::Open;
        m.content = "  ".into();
        assert!(!can(&m));
        let file = |expired| Attachment { id: "f".into(), name: "holiday.mp4".into(), mime: "video/mp4".into(), size: 31_100_000, width: 0, height: 0, parts: 4, expired };
        m.attachments = vec![file(true)];
        assert!(!can(&m), "nothing's left of it");
        m.attachments = vec![file(false), Attachment { parts: 0, ..file(false) }];
        assert!(can(&m));
        assert_eq!(besides(&m).as_deref(), Some("1 picture \u{b7} holiday.mp4 (31.1 MB)"));
    }
}
