//! Text chat: message list (grouping, replies, reactions, edits) and the composer.

use std::time::{Duration, Instant};

use chrono::{Datelike, Local, TimeZone};
use eframe::egui::{self, Align, Color32, CornerRadius, Key, KeyboardShortcut, Layout, Modifiers, Rect, RichText, Sense, Stroke, pos2, vec2};
use pyr_engine::state::{AppState, ChannelLog, ServerView};
use pyr_proto::control::{Attachment, ChannelId, ChannelKind, FILES_FEATURE, Message, MessageId, perm};

use crate::app::{Act, PyrApp, avatar, icon_button, name_color};
use crate::{icons, markdown, theme};

const GROUP_WINDOW_MS: i64 = 7 * 60 * 1000;

fn local(ms: i64) -> chrono::DateTime<Local> {
    Local.timestamp_millis_opt(ms).single().unwrap_or_else(Local::now)
}

pub fn when(ms: i64) -> String {
    let t = local(ms);
    let today = Local::now().date_naive();
    let d = t.date_naive();
    let time = t.format("%-I:%M %p").to_string();
    if d == today {
        format!("Today at {time}")
    } else if Some(d) == today.pred_opt() {
        format!("Yesterday at {time}")
    } else {
        format!("{}/{}/{} {time}", d.month(), d.day(), d.year())
    }
}

/// "Oct 11, 2026": when someone joined a server.
pub fn member_since(ms: i64) -> String {
    local(ms).format("%b %-d, %Y").to_string()
}

fn day_label(ms: i64) -> String {
    let t = local(ms);
    let today = Local::now().date_naive();
    let d = t.date_naive();
    if d == today {
        "Today".into()
    } else if Some(d) == today.pred_opt() {
        "Yesterday".into()
    } else {
        t.format("%B %-d, %Y").to_string()
    }
}

fn snippet(s: &str, n: usize) -> String {
    // (A poll, by what it asks.)
    let one_line: String = crate::polls::of(s).map_or_else(|| s.replace('\n', " "), |p| format!("📊 {}", p.question));
    if one_line.chars().count() > n { format!("{}…", one_line.chars().take(n).collect::<String>()) } else { one_line }
}

/// Where a conversation is scrolled to, from one frame to the next. Like Discord: at the
/// newest messages it stays there as messages, pictures and GIFs come in; scrolled up, the
/// message at the top stays put while things above it (older messages, pictures loading)
/// change size, instead of the view jumping.
#[derive(Clone, Debug)]
pub struct ChatScroll {
    /// The scroll area's id (its offset is kept by egui).
    pub id: egui::Id,
    /// At the newest messages.
    pub stuck: bool,
    /// The message at the top of the view, and how far its top is from the view's top.
    pub anchor: Option<(MessageId, f32)>,
    /// Shown yet (see `REVEAL_WAIT`), and since when it's been laid out.
    pub shown: bool,
    pub since: Instant,
    /// How tall it was laid out last time (the conversation itself, not the room above it).
    pub h: f32,
    /// (0.16.17) The room left above a conversation shorter than the window, so it sits at the
    /// bottom, against the box you write in, as Discord's does (Blue: "why is there a big space
    /// in my an Sir Alpha's conversation on the bottom"): laid out with it the next time.
    pub room: f32,
}

/// A message's height as it was last laid out, and what it was laid out for (its width, whether
/// it was grouped under the one before, its contents and the fonts): a message far off the
/// screen takes that much room without being laid out again, so a long conversation scrolls
/// as smoothly as a short one (like Discord's, which only draws what's near the screen).
#[derive(Clone, Copy, Debug)]
pub struct MsgHeight {
    h: f32,
    w: f32,
    grouped: bool,
    sig: u64,
    fonts: u64,
}

/// (0.16.26) A message to go to in a conversation, and how many pages before it have been asked for.
#[derive(Clone, Debug)]
pub struct GoTo {
    pub key: String,
    pub channel: ChannelId,
    pub message: MessageId,
    pub pages: u32,
    pub asked: Instant,
}

/// How far back a message's looked for (50 messages a page), and how long it's lit once it's found.
const GO_BACK: u32 = 40;
const LIT: f32 = 2.2;
/// How long it's looked for: past that (the server was away, say) the conversation's left where it is.
const LOOKED_FOR: Duration = Duration::from_secs(60);

/// What in a message decides its height (besides the width and the fonts).
fn msg_sig(m: &Message) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    m.content.hash(&mut h);
    m.edited_at.hash(&mut h);
    m.reply_to.hash(&mut h);
    for r in &m.reactions {
        r.emoji.hash(&mut h);
        r.users.len().hash(&mut h);
    }
    for a in &m.attachments {
        a.id.hash(&mut h);
        (a.parts, a.expired).hash(&mut h);
    }
    m.lost.hash(&mut h);
    m.forward.is_some().hash(&mut h);
    std::mem::discriminant(&m.lock).hash(&mut h);
    h.finish()
}

/// Measuring (an A/B): `PYR_CHAT_TIMING=1` logs how long the messages take to lay out each
/// frame; `PYR_CHAT_ALL=1` lays every message out every frame, as before.
fn chat_diag() -> (bool, bool) {
    static D: std::sync::OnceLock<(bool, bool)> = std::sync::OnceLock::new();
    *D.get_or_init(|| (std::env::var("PYR_CHAT_TIMING").is_ok_and(|v| v == "1"), std::env::var("PYR_CHAT_ALL").is_ok_and(|v| v == "1")))
}

/// Frames timed (see `chat_diag`): how many, their total and longest time (ms), and messages
/// laid out and passed over.
static TIMED: std::sync::Mutex<(u32, f64, f64, u64, u64)> = std::sync::Mutex::new((0, 0.0, 0.0, 0, 0));

/// Messages this far (a screen's height) above or below the screen are laid out anyway, so
/// what scrolls into view has always been measured just before.
fn near_screen(clip: Rect) -> Rect {
    clip.expand2(vec2(0.0, clip.height().max(400.0)))
}

/// The longest a conversation just opened is kept from showing while GIFs on screen whose
/// size isn't known yet load (only those: everything else has its size before it loads).
const REVEAL_WAIT: Duration = Duration::from_millis(1500);

/// Where a conversation should be scrolled to after laying it out (`drawn`: where this pass
/// drew it; `placed`: each message's top and bottom): the newest messages if you were there, else
/// wherever keeps your top message in place, and as far from it as you scrolled meanwhile. `bar`:
/// by its scroll bar, whose place is wherever it's been put.
///
/// (0.16.29. Scrolling, the place it had come to was taken as it was, whatever had come in above in the same pass: with
/// older messages arriving that was the top of them, where older ones still are asked for, and so on up. The wheel met
/// it now and then; the middle button, which never stops, every time.)
fn steady_scroll(out: &egui::scroll_area::ScrollAreaOutput<()>, drawn: f32, memo: Option<&ChatScroll>, placed: &[(MessageId, f32, f32)], bar: bool) -> f32 {
    let max = (out.content_size.y - out.inner_rect.height()).max(0.0);
    let now = out.state.offset.y;
    let Some(memo) = memo else { return max };
    let went = if (now - drawn).abs() > 0.5 { now - drawn } else { 0.0 };
    if memo.stuck && went == 0.0 {
        return max;
    }
    match memo.anchor.filter(|_| !bar).and_then(|(id, from_top)| placed.iter().find(|m| m.0 == id).map(|m| m.1 - from_top)) {
        Some(at) => (at + went).clamp(0.0, max),
        None => now.clamp(0.0, max),
    }
}

/// How a conversation's to be laid out next, after this pass of it (see `steady_scroll` and `bottom_fit`).
struct Next {
    /// How tall the conversation is, the room to leave above it, and where it's scrolled to.
    body: f32,
    room: f32,
    offset: f32,
    /// Whether this pass showed it in the wrong place (what's above changed size, or came in): it's to be drawn again before anything's seen,
    /// so nothing jumps.
    misplaced: bool,
}

/// `room`: what this pass left above it; `going`: where it's being taken, if it is (to a message).
fn next(out: &egui::scroll_area::ScrollAreaOutput<()>, drawn: f32, room: f32, memo: Option<&ChatScroll>, placed: &[(MessageId, f32, f32)], going: Option<f32>, bar: bool) -> Next {
    let at = going.unwrap_or_else(|| steady_scroll(out, drawn, memo, placed, bar));
    let (body, room_next, offset) = bottom_fit(out.content_size.y, room, out.inner_rect.height(), at);
    Next { body, room: room_next, offset, misplaced: (offset - out.state.offset.y).abs() > 0.5 && (going.is_none() || (out.state.offset.y - drawn).abs() <= 0.5) }
}

/// The message at the top of the view once it's scrolled to `offset`, and how far its top is from the view's (`shift`: how much lower the next
/// pass puts them all).
fn at_the_top(placed: &[(MessageId, f32, f32)], shift: f32, offset: f32) -> Option<(MessageId, f32)> {
    placed.iter().find(|m| m.2 + shift > offset).map(|m| (m.0, m.1 + shift - offset))
}

/// (0.16.17) A conversation shorter than the window sits at its bottom, against the box you write
/// in, as Discord's does (Blue: "why is there a big space in my an Sir Alpha's conversation on the
/// bottom"): from how tall this pass laid it out (`content`, with `room` above it) in a view `view`
/// tall, and where it'd be scrolled to otherwise (`steady`): the conversation's own height, the
/// room the next pass leaves above it (a whole pixel short of the view's height: a fraction over
/// would bring up the scroll bar), and where it's scrolled to.
fn bottom_fit(content: f32, room: f32, view: f32, steady: f32) -> (f32, f32, f32) {
    let body = (content - room).max(0.0);
    let room_next = (view - body).max(0.0).floor();
    let offset = if room_next > 0.0 {
        // Shorter than the window: all of it, at the bottom.
        0.0
    } else if room > 0.0 {
        // Just grown past the window (a short one is always at its newest messages): the newest
        // messages, with no room above any more.
        (body - view).max(0.0)
    } else {
        steady
    };
    (body, room_next, offset)
}

/// Where a conversation's shown: a page of its own, beside the call it belongs to, or in compact mode's window
/// (whose page has the top it needs).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Where {
    Page,
    Call,
    Compact,
}

impl PyrApp {
    pub(crate) fn chat_view(
        &mut self,
        ui: &mut egui::Ui,
        st: &AppState,
        s: &ServerView,
        channel: ChannelId,
        within: Where,
        acts: &mut Vec<Act>,
    ) {
        let in_call_panel = within != Where::Page;
        // A direct message shows like a text channel named after the other person; a group,
        // after itself.
        let dm_with = s.dm(channel).map(|d| d.with.clone());
        let group = s.group(channel).cloned();
        let ch = s.channel(channel).cloned().or_else(|| {
            let name = match (&dm_with, &group) {
                (Some(w), _) => format!("@{}", s.member_name(w)),
                (None, Some(g)) => s.group_name(g, &st.my_uid),
                _ => return None,
            };
            Some(pyr_proto::control::Channel { id: channel, kind: ChannelKind::Text, name, ..Default::default() })
        });
        let Some(ch) = ch else { return };
        let key = s.key.clone();
        let names = mention_names(s);

        // History + read markers
        let log = s.logs.get(&channel);
        let loaded = log.map(|l| l.loaded).unwrap_or(false);
        if s.status.is_connected() && !loaded && !log.map(|l| l.loading).unwrap_or(false) && !self.ui.requested.contains(&(key.clone(), channel)) {
            self.ui.requested.insert((key.clone(), channel));
            acts.push(Act::LoadHistory { key: key.clone(), channel, older: false });
        }
        if loaded {
            self.ui.requested.remove(&(key.clone(), channel));
        }
        // This is what's on screen (the call's chat beside the call included): what comes in
        // here counts as read while the window is in front, and anywhere else as unread. Said
        // again while it has unread messages, which clears them once the window is in front.
        let here = (key.clone(), channel);
        // (Compact mode's window, opened out for Settings, say: it's only behind them, and nobody asked for it. Nor is it read with the settings over it.)
        if !self.compact.aside() && !matches!(self.ui.dialog, Some(crate::app::Dialog::Settings { .. })) {
            self.ui.reads = Some(self.ui.chat_scroll.get(&here).is_some_and(|m| m.shown && !m.stuck));
            if s.unread.contains(&channel) || s.mentions.contains_key(&channel) || self.ui.active_view.as_ref() != Some(&here) {
                acts.push(Act::SetActive { key: key.clone(), channel });
                self.ui.active_view = Some(here);
            }
        }
        if !in_call_panel && dm_with.is_none() && group.is_none() {
            self.ui.channel.insert(key.clone(), channel);
        }

        // Header
        if within != Where::Compact {
            egui::TopBottomPanel::top(ui.id().with("chat-header"))
                .exact_height(48.0)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(theme::inner(theme::MAIN(), true)).inner_margin(egui::Margin::symmetric(16, 0)))
                .show_inside(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        if let Some(g) = &group {
                            let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                            let p = ui.painter().clone();
                            crate::calls::group_picture(self, &p, ui.ctx(), s, g, &st.my_uid, r.center(), 13.0, theme::MAIN());
                            let w = (ui.available_width() - 200.0).max(80.0);
                            crate::emoji::label_line(ui, &ch.name, theme::bold_font(15.5), theme::TEXT(), w, &mut |_| None);
                            ui.label(RichText::new(if g.members.len() == 1 { "1 member".to_string() } else { format!("{} members", g.members.len()) }).size(12.5).color(theme::DIM()));
                        } else if let Some(w) = &dm_with {
                            // Their picture and name: click for their profile, like Discord's.
                            let (r, pic) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                            let face = self.face(ui.ctx(), s, w);
                            avatar(ui.painter(), r.center(), 12.0, w, &s.member_name(w), false, theme::MAIN(), face);
                            let named = ui.add(egui::Label::new(RichText::new(s.member_name(w)).font(theme::bold_font(15.5)).color(theme::TEXT())).sense(Sense::click()));
                            self.profile_toggle(&pic.union(named), st, s, w, acts);
                            crate::trust::badge(ui, st, w, &s.member_name(w), 15.0);
                            let presence = crate::app::Presence::in_server(s, w);
                            if presence.here() {
                                crate::app::status_dot(ui.painter(), ui.min_rect().right_center() + vec2(10.0, 0.0), presence, theme::MAIN());
                            }
                        } else {
                            let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                            if ch.kind == ChannelKind::Voice {
                                icons::chat(ui.painter(), r, theme::DIM());
                            } else {
                                icons::hash(ui.painter(), r, theme::DIM());
                            }
                            if ch.private {
                                let lr = Rect::from_center_size(r.right_top() + vec2(-1.0, 4.0), vec2(12.0, 12.0));
                                ui.painter().circle_filled(lr.center() + vec2(0.0, 1.0), 6.5, theme::inner(theme::MAIN(), true));
                                icons::lock(ui.painter(), lr, theme::DIM());
                            }
                            let ctx = ui.ctx().clone();
                            crate::emoji::name_line(ui, &ch.name, theme::bold_font(15.5), theme::TEXT(), None, &mut |id| self.custom_emoji_tex(&ctx, &key, id));
                        }
                        if !ch.topic.is_empty() && !in_call_panel {
                            let (sep, _) = ui.allocate_exact_size(vec2(1.0, 22.0), Sense::hover());
                            ui.painter().rect_filled(sep, 0, theme::LINE());
                            ui.add(egui::Label::new(RichText::new(&ch.topic).size(13.0).color(theme::MUTED())).truncate());
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if in_call_panel {
                                if icon_button(ui, 28.0, "Close chat", false, |p, r, c| icons::close(p, r, c)).clicked() {
                                    self.ui.call_chat_open = false;
                                }
                            } else if dm_with.is_none() && group.is_none() {
                                let open = self.ui.members_open;
                                if icon_button(ui, 30.0, if open { "Hide member list" } else { "Show member list" }, open, |p, r, c| icons::people(p, r, c)).clicked() {
                                    self.ui.members_open = !open;
                                }
                                if self.plugin_column_hidden(ui.ctx()) && icon_button(ui, 30.0, "Show your plugins' panels", false, |p, r, c| icons::puzzle(p, r, c)).clicked() {
                                    let ctx = ui.ctx().clone();
                                    self.show_plugin_column(&ctx);
                                }
                            } else {
                                // A group's people (beside its chat), and adding people: to the group,
                                // or to make one from this conversation (like Discord's).
                                if group.is_some() {
                                    let open = self.ui.members_open;
                                    if icon_button(ui, 30.0, if open { "Hide members" } else { "Show members" }, open, |p, r, c| icons::people(p, r, c)).clicked() {
                                        self.ui.members_open = !open;
                                    }
                                }
                                let can_add = crate::calls::can_group(s)
                                    && group.as_ref().map(|g| g.members.len() < pyr_proto::control::MAX_GROUP).unwrap_or(true)
                                    && dm_with.as_ref().is_none_or(|w| !st.blocked.contains(w));
                                if can_add && icon_button(ui, 30.0, "Add people", false, |p, r, c| icons::add_person(p, r, c)).clicked() {
                                    self.ui.dialog = Some(crate::app::Dialog::AddPeople { key: s.key.clone(), channel: Some(channel), picked: Vec::new(), search: String::new() });
                                }
                                // Calls, like Discord's: voice, and video (not while you're in it).
                                let blocked = dm_with.as_ref().is_some_and(|w| st.blocked.contains(w));
                                let can_call = s.has(pyr_proto::control::DM_CALLS_FEATURE) && s.status.is_connected() && !blocked;
                                let in_it = st.call.as_ref().is_some_and(|c| c.server_key == s.key && c.channel_id == channel);
                                if can_call && !in_it {
                                    // (0.16.16: none with the camera chosen as Off)
                                    if !st.settings.camera_off() && icon_button(ui, 30.0, "Start a video call", false, |p, r, c| icons::camera(p, r, c, false)).clicked() {
                                        acts.push(Act::CallDm { key: s.key.clone(), channel, video: true });
                                    }
                                    if icon_button(ui, 30.0, "Start a voice call", false, |p, r, c| icons::phone(p, r, c)).clicked() {
                                        acts.push(Act::CallDm { key: s.key.clone(), channel, video: false });
                                    }
                                }
                                // Not made sure of yet: the shield, for making sure it's them.
                                if let Some(w) = dm_with.as_ref().filter(|w| !st.verified.contains_key(*w) && !blocked) {
                                    let name = s.member_name(w);
                                    let b = icon_button(ui, 30.0, &format!("Make sure it's {name}"), false, |p, r, c| crate::trust::shield_icon(p, r, c));
                                    egui::Popup::menu(&b).align(egui::RectAlign::BOTTOM_END).width(300.0).show(|ui| {
                                        crate::menu::style(ui);
                                        // (Not a menu's justified layout: it spreads the words of a
                                        // wrapped notice apart.)
                                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                            if self.trust_section(ui, st, s, w, acts) {
                                                ui.close();
                                            }
                                        });
                                    });
                                }
                            }
                        });
                    });
                    let r = ui.max_rect();
                    ui.painter().line_segment([pos2(r.left() - 16.0, r.bottom()), pos2(r.right() + 16.0, r.bottom())], Stroke::new(1.0f32, theme::SHADOW_LINE()));
                });

        }
        // Someone's in this conversation's call and you aren't: join it.
        if (dm_with.is_some() || group.is_some()) && within != Where::Call {
            self.dm_call_banner(ui, st, s, channel, acts);
        }
        // A group's people, down the right.
        if let Some(g) = group.as_ref().filter(|_| self.ui.members_open && !in_call_panel) {
            egui::SidePanel::right(ui.id().with("group-members"))
                .exact_width(220.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(theme::panel(theme::SIDE(), true)))
                .show_inside(ui, |ui| self.group_members_panel(ui, st, s, g, acts));
        }

        // Composer at the bottom
        egui::TopBottomPanel::bottom(ui.id().with("composer"))
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::inner(theme::MAIN(), true)).inner_margin(if within == Where::Compact { egui::Margin { left: 10, right: 18, top: 0, bottom: 10 } } else { egui::Margin { left: 16, right: 16, top: 0, bottom: 18 } }))
            .show_inside(ui, |ui| match dm_with.as_ref().filter(|w| st.blocked.contains(*w)) {
                Some(w) => {
                    egui::Frame::new().fill(theme::ELEV()).corner_radius(8).inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("You can't send messages to someone you've blocked.").color(theme::MUTED()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("Unblock").clicked() {
                                    acts.push(Act::Unblock(w.clone()));
                                }
                            });
                        });
                    });
                }
                None => self.composer(ui, st, s, &ch, acts),
            });

        // Messages
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::inner(theme::MAIN(), true))).show_inside(ui, |ui| {
            let Some(log) = s.logs.get(&channel) else {
                ui.centered_and_justified(|ui| ui.label(RichText::new("Loading…").color(theme::DIM())));
                return;
            };
            // Kept steady: at the newest messages, or on the message you were reading, whatever
            // loads above or below (see `ChatScroll`).
            let memo_key = (key.clone(), channel);
            let memo = self.ui.chat_scroll.get(&memo_key).cloned();
            // Just opened: laid out unseen until what's on screen has its size (see below).
            let hidden = memo.as_ref().is_none_or(|m| !m.shown);
            self.ui.gifs_waiting = 0;
            // Where this pass draws (what the last one left).
            let drawn = memo.as_ref().and_then(|m| egui::scroll_area::State::load(ui.ctx(), m.id)).map(|st| st.offset.y).unwrap_or(0.0);
            // The room above it, when it's shorter than the window (see `ChatScroll::room`).
            let room = memo.as_ref().map(|m| m.room).unwrap_or(0.0);
            // Where each message is: (id, top, bottom), from the top of the list.
            let mut placed: Vec<(MessageId, f32, f32)> = Vec::new();
            let panel = ui.max_rect();
            // The messages' background, under everything in them: pressing and dragging on it
            // selects text (see `select.rs`); right-click opens the message menu.
            let mut select_bg: Option<egui::Response> = None;
            let timer = Instant::now();
            let out = crate::glide::list()
                .id_salt(("msgs", &key, channel))
                .scroll_bar_visibility(if hidden {
                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden
                } else {
                    egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
                })
                // Dragging selects text here, like on a web page (not scrolling, as on a phone).
                .scroll_source(egui::scroll_area::ScrollSource { drag: false, ..Default::default() })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if hidden {
                        ui.set_invisible();
                    }
                    // Message text is selected across the whole conversation, not label by label
                    // (names and times aren't selectable on their own).
                    ui.style_mut().interaction.selectable_labels = false;
                    let bg = ui.interact(ui.clip_rect(), ui.id().with("select"), Sense::click_and_drag());
                    if let Some(url) = self.ui.sel.input(ui, &bg, &memo_key) {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    }
                    select_bg = Some(bg);
                    let origin = ui.cursor().top();
                    // Pictures load only near the screen. The first time this conversation is
                    // drawn, this pass's place isn't where it'll be shown (that's the newest
                    // messages, set right after), so none load from it.
                    let clip = ui.clip_rect();
                    self.ui.load_rect = Some(if memo.is_some() { clip.expand2(vec2(0.0, clip.height())) } else { Rect::NOTHING });
                    self.ui.chat_area = Some((ui.ctx().cumulative_pass_nr(), clip));
                    if room > 0.0 {
                        ui.add_space(room);
                    }
                    ui.add_space(8.0);
                    if log.complete || log.messages.is_empty() && log.loaded {
                        match (&dm_with, &group) {
                            (Some(w), _) => self.dm_intro(ui, s, w),
                            (None, Some(g)) => self.group_intro(ui, st, s, g),
                            _ => self.channel_intro(ui, &ch),
                        }
                    } else if log.loading {
                        ui.vertical_centered(|ui| ui.label(RichText::new("Loading older messages…").color(theme::DIM())));
                    }
                    let mut prev: Option<&Message> = None;
                    let msgs = &log.messages;
                    // The red "NEW" line above the first message that came while you weren't
                    // looking (it stays until you leave the conversation or write in it).
                    let mut new_line = s.new_since.get(&channel).copied();
                    let mut i = 0;
                    while i < msgs.len() {
                        let m = &msgs[i];
                        // Messages from people I blocked fold into one line, like Discord.
                        if st.blocked.contains(&m.author) {
                            let mut j = i;
                            while j < msgs.len() && st.blocked.contains(&msgs[j].author) {
                                j += 1;
                            }
                            let open = self.ui.shown_blocked.contains(&m.id);
                            let n = j - i;
                            ui.horizontal(|ui| {
                                ui.add_space(22.0);
                                let label = format!("{n} blocked message{}", if n == 1 { "" } else { "s" });
                                ui.label(RichText::new(label).size(13.0).color(theme::DIM()));
                                let b = ui.add(egui::Label::new(RichText::new(if open { "Hide" } else { "Show" }).size(13.0).color(theme::LINK())).sense(Sense::click()));
                                if b.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    if open {
                                        self.ui.shown_blocked.remove(&m.id);
                                    } else {
                                        self.ui.shown_blocked.insert(m.id);
                                    }
                                }
                            });
                            if open {
                                for mm in &msgs[i..j] {
                                    let top = ui.cursor().top() - origin;
                                    self.message_or_room(ui, st, s, log, mm, false, &names, acts, &memo_key);
                                    placed.push((mm.id, top, ui.cursor().top() - origin));
                                }
                            }
                            prev = None;
                            i = j;
                            continue;
                        }
                        i += 1;
                        let new_day = prev.map(|p| local(p.created_at).date_naive() != local(m.created_at).date_naive()).unwrap_or(true);
                        if new_day {
                            day_divider(ui, &day_label(m.created_at));
                        }
                        let first_new = new_line.is_some_and(|since| m.id >= since && m.author != st.my_uid);
                        if first_new {
                            new_divider(ui);
                            new_line = None;
                        }
                        // After the "NEW" line the name and picture show again: who wrote it.
                        let grouped = !new_day
                            && !first_new
                            && m.reply_to.is_none()
                            && prev.map(|p| p.author == m.author && m.created_at - p.created_at < GROUP_WINDOW_MS).unwrap_or(false);
                        let top = ui.cursor().top() - origin;
                        self.message_or_room(ui, st, s, log, m, grouped, &names, acts, &memo_key);
                        placed.push((m.id, top, ui.cursor().top() - origin));
                        prev = Some(m);
                    }
                    for p in &log.pending {
                        self.pending_message(ui, st, &key, channel, p, acts);
                    }
                    ui.add_space(6.0);
                    // (By the middle button a link opens, as on a web page; anywhere else it's the start of a glide.)
                    match crate::glide::Glide::pressed(ui).and_then(|p| self.ui.sel.link_at(&memo_key, p)) {
                        Some(url) => ui.ctx().open_url(egui::OpenUrl::new_tab(url)),
                        None => self.ui.glide.here(ui, ("messages", &key, channel)),
                    }
                });
            self.ui.load_rect = None;
            if chat_diag().0
                && let Ok(mut t) = TIMED.lock()
            {
                let ms = timer.elapsed().as_secs_f64() * 1000.0;
                t.0 += 1;
                t.1 += ms;
                t.2 = t.2.max(ms);
                if t.0 >= 120 {
                    tracing::info!("chat timing: {} frames, {:.2} ms a frame on average, {:.2} ms at most, {:.1} messages laid out and {:.1} passed over a frame", t.0, t.1 / t.0 as f64, t.2, t.3 as f64 / t.0 as f64, t.4 as f64 / t.0 as f64);
                    *t = (0, 0.0, 0.0, 0, 0);
                }
            }
            // Right-click on the messages: Copy (what's selected), Copy link, and the message's own.
            if let Some(bg) = select_bg.filter(|_| self.ui.sel.menu.is_some()) {
                let open = bg.context_menu(|ui| {
                    crate::menu::style(ui);
                    self.message_menu(ui, st, s, log, acts)
                }).is_some();
                if !open {
                    self.ui.sel.menu = None;
                    self.ui.menu_picture = None;
                }
            }
            // The conversation itself, the room the next pass leaves above it, and where it's
            // scrolled to (see `bottom_fit`).
            let view = out.inner_rect.height();
            let going = self.go_to_step(log, &memo_key, &placed, view, acts);
            // (egui's own name for the bar down the side.)
            let bar = ui.ctx().is_being_dragged(out.id.with(1usize));
            let Next { body, room: room_next, offset, misplaced } = next(&out, drawn, room, memo.as_ref(), &placed, going, bar);
            // Laid out differently next time: drawn again before anything shows, as when misplaced.
            let relaid = (room_next - room).abs() > 0.5;
            if (offset - out.state.offset.y).abs() > 0.5 {
                let mut state = out.state;
                state.offset.y = offset;
                state.store(ui.ctx(), out.id);
            }
            // Shown once the GIFs on screen have their sizes (or after a moment), so the first
            // thing you see is the conversation as it stays, not one that jumps as GIFs load.
            let since = memo.as_ref().map(|m| m.since).unwrap_or_else(Instant::now);
            // (And laid out the same as last time: the first frame shown is the one that stays.)
            let settled = memo.as_ref().is_some_and(|m| (m.h - body).abs() < 0.5) && self.ui.gifs_waiting == 0;
            let shown = !hidden || (memo.is_some() && (settled || since.elapsed() >= REVEAL_WAIT));
            if hidden && shown {
                ui.ctx().request_repaint();
            }
            if (misplaced || relaid) && !hidden {
                ui.ctx().request_discard("conversation kept steady while it loads");
            }
            if !shown {
                // (Just where "Loading…" was while the messages were on their way.)
                let mut over = ui.new_child(egui::UiBuilder::new().max_rect(panel));
                over.centered_and_justified(|ui| ui.label(RichText::new("Loading…").color(theme::DIM())));
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
            // (As it'll be laid out next: with `room_next` above it.)
            let max = (room_next + body - view).max(0.0);
            let shift = room_next - room;
            let anchor = at_the_top(&placed, shift, offset);
            // (0.17.1) Scrolled up, and something's come in below: a button says so, and goes there.
            let mut stuck = offset >= max - 1.0;
            if shown && !stuck && new_below(ui, panel, came_since(s, log, &st.my_uid, &st.blocked)) {
                stuck = true;
                ui.ctx().request_repaint();
            }
            self.ui.chat_scroll.insert(memo_key, ChatScroll { id: out.id, stuck, anchor, shown, since, h: body, room: room_next });
            if offset < 40.0 && !log.complete && log.loaded && !log.loading && body > view {
                acts.push(Act::LoadHistory { key: key.clone(), channel, older: true });
            }
        });
    }

    /// Opens a conversation, whatever's over it now, and goes to a message in it if there's one to go to.
    /// `private`: it's a direct message or a group, which are on Home.
    pub(crate) fn go_to_message(&mut self, key: &str, channel: ChannelId, message: Option<MessageId>, private: bool) {
        if private {
            // (I stay at my game or my table while I'm on Home, as when Home's clicked: it only stops filling
            // the screen, or the window.)
            self.poker.casino.fullscreen = false;
            self.poker.casino.stage_off |= self.staged();
        } else if self.poker.open.is_some() {
            self.close_poker();
        }
        (self.ui.plugins_open, self.ui.call_view, self.ui.home, self.ui.fullscreen) = (false, false, private, None);
        if private {
            self.ui.dm = Some((key.to_string(), channel));
        } else {
            self.ui.server = Some(key.to_string());
            self.ui.channel.insert(key.to_string(), channel);
        }
        self.compact.show_chat();
        self.ui.go_to = message.map(|message| GoTo { key: key.to_string(), channel, message, pages: 0, asked: Instant::now() });
    }

    /// Going to a message (0.16.26): where the conversation's to be scrolled for it, once it's loaded; what's
    /// before it's asked for till then. One that's gone, or too far back, is said.
    fn go_to_step(&mut self, log: &ChannelLog, here: &(String, ChannelId), placed: &[(MessageId, f32, f32)], view: f32, acts: &mut Vec<Act>) -> Option<f32> {
        self.ui.go_to.take_if(|g| g.asked.elapsed() > LOOKED_FOR);
        let g = self.ui.go_to.as_mut().filter(|g| g.key == here.0 && g.channel == here.1)?;
        if let Some(&(id, top, bottom)) = placed.iter().find(|p| p.0 == g.message) {
            self.ui.go_to = None;
            self.ui.lit = Some((id, Instant::now()));
            // (A third of the way down, or its top at the top when it's taller than there's room for.)
            return Some((top - ((view - (bottom - top)) * 0.35).max(0.0)).max(0.0));
        }
        if !log.loaded || log.loading {
            return None;
        }
        let before = log.messages.first().is_some_and(|m| m.id > g.message) && !log.complete;
        if before && g.pages < GO_BACK {
            g.pages += 1;
            acts.push(Act::LoadHistory { key: g.key.clone(), channel: g.channel, older: true });
            return None;
        }
        acts.push(Act::Toast(if before { "That message is a long way back: scroll up to look for it." } else { "That message isn't there any more." }.into(), false));
        self.ui.go_to = None;
        None
    }

    /// A message; or, far off the screen with its height known, just the room it takes (see
    /// `MsgHeight`). The one being edited, and any the text selection takes in, are always
    /// laid out (their text is copied from what's drawn).
    #[allow(clippy::too_many_arguments)]
    fn message_or_room(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, log: &ChannelLog, m: &Message, grouped: bool, names: &[String], acts: &mut Vec<Act>, chat: &(String, ChannelId)) {
        let y = ui.cursor().top();
        let w = ui.available_width();
        let fonts = theme::fonts_made();
        let sig = msg_sig(m);
        let known = self.ui.msg_heights.get(chat).and_then(|hs| hs.get(&m.id)).copied().filter(|k| k.grouped == grouped && k.sig == sig && k.fonts == fonts && (k.w - w).abs() < 0.5);
        let near = near_screen(ui.clip_rect());
        if let Some(k) = known
            && (y + k.h < near.top() || y > near.bottom())
            && self.ui.editing.as_ref().is_none_or(|(id, _)| *id != m.id)
            && !self.ui.sel.spans(chat, m.id)
            && !chat_diag().1
        {
            ui.add_space(k.h);
            if chat_diag().0 && let Ok(mut t) = TIMED.lock() {
                t.4 += 1;
            }
            return;
        }
        if chat_diag().0 && let Ok(mut t) = TIMED.lock() {
            t.3 += 1;
        }
        // (What's in a message is its own, see `menu::own`, while others come in and go by: the menu on a name, a film's slider that's in hand, the
        // box it's being changed in. It takes the room it would have taken here.)
        let mut its = ui.new_child(egui::UiBuilder::new().id(ui.id().with(("message", m.id))));
        self.message(&mut its, st, s, log, m, grouped, names, acts);
        let h = its.cursor().top() - y;
        ui.add_space(h);
        self.ui.msg_heights.entry(chat.clone()).or_default().insert(m.id, MsgHeight { h, w, grouped, sig, fonts });
    }

    /// The right-click menu over the messages (what it was opened on is `UiState::sel.menu`):
    /// Copy for selected text, Copy link and Open link over a link, then the message's own.
    fn message_menu(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, log: &ChannelLog, acts: &mut Vec<Act>) {
        let Some(menu) = self.ui.sel.menu.clone() else {
            ui.close();
            return;
        };
        let mut above = false;
        if let Some(text) = &menu.copy {
            if crate::menu::item(ui, icons::copy, "Copy").clicked() {
                ui.ctx().copy_text(text.clone());
                ui.close();
            }
            above = true;
        }
        if let Some(url) = &menu.link {
            if crate::menu::item(ui, icons::link, "Copy link").clicked() {
                ui.ctx().copy_text(url.clone());
                ui.close();
            }
            if crate::menu::item(ui, icons::pop_out, "Open link").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url.clone()));
                ui.close();
            }
            above = true;
        }
        let Some(m) = menu.msg.and_then(|id| log.find(id)) else {
            if !above {
                ui.close();
            }
            return;
        };
        if above {
            ui.separator();
        }
        self.message_items(ui, st, s, m, acts);
    }

    /// What can be done with a message: right-clicked, or from the three dots over it. A few emoji to react
    /// with at once; then answering it; what's in it; and deleting it.
    fn message_items(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, m: &Message, acts: &mut Vec<Act>) {
        let key = s.key.clone();
        let mine = m.author == st.my_uid;
        // Moderators can't delete other people's direct messages.
        let admin = s.can(perm::MANAGE_MESSAGES) && !s.is_private(m.channel_id);
        ui.horizontal(|ui| {
            let quick = quick_emoji(st, s, 5);
            ui.spacing_mut().item_spacing.x = 4.0;
            let side = ((ui.available_width() - 4.0 * 4.0) / 5.0).clamp(34.0, 44.0);
            for (text, e, label) in quick {
                if self.quick_react(ui, st, s, m, vec2(side, 36.0), true, (&text, &e, &label), acts) {
                    ui.close();
                }
            }
        });
        ui.add_space(2.0);
        if crate::menu::item(ui, icons::smile, "Add reaction").clicked() {
            self.ui.react_picker = Some(m.id);
            self.ui.picker.search.clear();
            self.ui.picker.focus_search = true;
            ui.close();
        }
        if crate::menu::item(ui, icons::reply, "Reply").clicked() {
            self.ui.reply = Some((m.id, s.member_name(&m.author)));
            ui.close();
        }
        if crate::forward::can(m) && crate::menu::item(ui, icons::forward, "Forward").clicked() {
            self.open_forward(&key, m);
            ui.close();
        }
        if mine && editable(m) && crate::menu::item(ui, icons::pencil, "Edit message").clicked() {
            self.ui.editing = Some((m.id, m.content.clone()));
            ui.close();
        }
        let gifs = crate::giphy::gif_links(&m.content);
        if !m.content.is_empty() || !gifs.is_empty() || !m.attachments.is_empty() {
            ui.separator();
        }
        if !m.content.is_empty() && crate::menu::item(ui, icons::copy, "Copy text").clicked() {
            ui.ctx().copy_text(m.content.clone());
            ui.close();
        }
        if let Some(g) = gifs.first() {
            let fav = crate::giphy::is_favorite(&st.settings.gif_favorites, g);
            let star: crate::menu::Icon = if fav { |p, r, c| icons::star(p, r, c, true) } else { |p, r, c| icons::star(p, r, c, false) };
            if crate::menu::item(ui, star, if fav { "Remove GIF from favorites" } else { "Add GIF to favorites" }).clicked() {
                let shown = self.ui.gif_sizes.get(g);
                self.toggle_gif_favorite(st, crate::giphy::favorite_from_link(g, shown), acts);
                ui.close();
            }
        }
        // A picture someone sent, made one of the server's GIFs (by who keeps them). (Not a GIF
        // from GIPHY or KLIPY: their rules forbid keeping copies of their GIFs.)
        let picked = self.ui.menu_picture.as_ref().and_then(|(id, _)| m.attachments.iter().find(|a| a.id == *id));
        // A picture right-clicked: copy it, save it or open it (like Discord's Copy Image).
        if let Some(pic) = picked {
            if let pyr_engine::files::FileState::Ready(b) = self.engine.file(&s.key, &pic.id) {
                if crate::menu::item(ui, icons::copy, "Copy picture").clicked() {
                    acts.extend(b.bytes().map(|bytes| Act::CopyPicture { name: pic.name.clone(), bytes }));
                    ui.close();
                }
                if crate::menu::item(ui, |p, r, c| icons::download(p, r, c, 0.0), "Save picture as…").clicked() {
                    acts.extend(b.bytes().map(|bytes| Act::SaveImage { name: pic.name.clone(), bytes }));
                    ui.close();
                }
            }
            if crate::menu::item(ui, icons::image, "Open picture").clicked() {
                self.ui.viewer = Some((s.key.clone(), pic.clone()));
                self.ui.viewer_play = ViewerPlay::default();
                ui.close();
            }
        }
        let pic = picked.or(if m.attachments.len() == 1 { m.attachments.first() } else { None });
        if let (Some(pic), true) = (pic, crate::server_gifs::can_manage(s)) {
            if crate::menu::item(ui, icons::gif, "Add picture to the server's GIFs").on_hover_text(format!("For everyone on {} to send from the GIF picker", s.name)).clicked() {
                match self.engine.file(&s.key, &pic.id) {
                    pyr_engine::files::FileState::Ready(b) => {
                        acts.extend(b.bytes().map(|b| Act::AddServerGif { key: key.clone(), name: crate::server_gifs::name_from(&pic.name), bytes: b.to_vec() }))
                    }
                    _ => acts.push(Act::Refused("The picture hasn't loaded yet: try again in a moment.".into())),
                }
                ui.close();
            }
        }
        self.plugin_items(ui, st, s, m);
        if mine || admin {
            ui.separator();
            if crate::menu::danger_item(ui, icons::trash, "Delete message").clicked() {
                // Holding Shift deletes at once, as with the trash button.
                if ui.input(|i| i.modifiers.shift) || !st.settings.confirm_delete {
                    acts.push(Act::Delete { key, id: m.id });
                } else {
                    self.ui.dialog = Some(crate::app::Dialog::DeleteMessage { key, channel: m.channel_id, id: m.id });
                }
                ui.close();
            }
        }
    }

    /// One emoji to react to `m` with at a click, or to take my reaction back with (`boxed`: on a tile, as in
    /// the menu). Returns whether it was clicked.
    #[allow(clippy::too_many_arguments)]
    fn quick_react(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, m: &Message, size: egui::Vec2, boxed: bool, (text, e, label): (&str, &crate::emoji::EmojiRef, &str), acts: &mut Vec<Act>) -> bool {
        let mine = m.reactions.iter().any(|r| r.emoji == text && r.users.iter().any(|u| u == &st.my_uid));
        let (r, resp) = ui.allocate_exact_size(size, Sense::click());
        let hot = resp.hovered();
        if mine {
            ui.painter().rect_filled(r, crate::theme::r(6), theme::EMBER().gamma_multiply(if hot { 0.4 } else { 0.25 }));
        } else if hot || boxed {
            ui.painter().rect_filled(r, crate::theme::r(6), if hot { theme::HOVER() } else { theme::ELEV() });
        }
        // (It grows a little under the pointer.)
        let side = size.min_elem() * (0.64 + 0.14 * ui.ctx().animate_bool_with_time(resp.id.with("grow"), hot, 0.08));
        let ctx = ui.ctx().clone();
        crate::emoji::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(side, side)), e, &mut |id| self.custom_emoji_tex(&ctx, &s.key, id));
        let clicked = resp.on_hover_text(label).on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
        if clicked {
            acts.push(Act::React { key: s.key.clone(), id: m.id, emoji: text.to_string(), add: !mine });
        }
        clicked
    }

    /// The top of a group's conversation: its picture and name.
    fn group_intro(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, g: &pyr_proto::control::Group) {
        let name = s.group_name(g, &st.my_uid);
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.vertical(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(80.0, 80.0), Sense::hover());
                let p = ui.painter().clone();
                crate::calls::group_picture(self, &p, ui.ctx(), s, g, &st.my_uid, r.center(), 40.0, theme::MAIN());
                ui.add_space(8.0);
                crate::emoji::label(ui, &name, theme::bold_font(26.0), theme::TEXT(), None, &mut |_| None);
                // (Said as it is: encrypted wherever the server encrypts messages.)
                let text = if s.has(pyr_proto::control::SEALED_FEATURE) {
                    format!("Welcome to the beginning of this group. Only the {} people in it can see it: it's end-to-end encrypted.", g.members.len())
                } else {
                    format!(
                        "Welcome to the beginning of this group. Only the {} people in it can see it (and the server it's on: it runs an older Pyr, so it isn't end-to-end encrypted).",
                        g.members.len()
                    )
                };
                ui.label(RichText::new(text).color(theme::MUTED()));
            });
        });
        ui.add_space(12.0);
    }

    fn dm_intro(&mut self, ui: &mut egui::Ui, s: &ServerView, with: &str) {
        let name = s.member_name(with);
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.vertical(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(80.0, 80.0), Sense::hover());
                let face = self.face(ui.ctx(), s, with);
                avatar(ui.painter(), r.center(), 40.0, with, &name, false, theme::MAIN(), face);
                ui.add_space(8.0);
                ui.label(RichText::new(&name).font(theme::bold_font(26.0)).color(theme::TEXT()));
                let text = if s.has(pyr_proto::control::SEALED_FEATURE) {
                    format!("This is the beginning of your direct message history with {name}. It's end-to-end encrypted: only the two of you can read it.")
                } else {
                    format!(
                        "This is the beginning of your direct message history with {name}. Other members can't see it (the server it's on can: it runs an older Pyr, so it isn't end-to-end encrypted)."
                    )
                };
                ui.label(RichText::new(text).color(theme::MUTED()));
            });
        });
        ui.add_space(12.0);
    }

    fn channel_intro(&self, ui: &mut egui::Ui, ch: &pyr_proto::control::Channel) {
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.vertical(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 32.0, theme::ELEV2());
                if ch.kind == ChannelKind::Voice {
                    icons::chat(ui.painter(), r.shrink(18.0), theme::TEXT());
                } else {
                    icons::hash(ui.painter(), r.shrink(16.0), theme::TEXT());
                }
                if ch.private {
                    let lr = Rect::from_center_size(r.right_top() + vec2(-8.0, 10.0), vec2(20.0, 20.0));
                    ui.painter().circle_filled(lr.center() + vec2(0.0, 1.0), 13.0, theme::MAIN());
                    ui.painter().circle_filled(lr.center() + vec2(0.0, 1.0), 11.0, theme::ELEV2());
                    icons::lock(ui.painter(), lr.shrink(3.0), theme::TEXT());
                }
                ui.add_space(8.0);
                let title = if ch.kind == ChannelKind::Voice { format!("{} chat", ch.name) } else { format!("Welcome to #{}!", ch.name) };
                let w = ui.available_width();
                crate::emoji::label(ui, &title, theme::bold_font(26.0), theme::TEXT(), Some(w), &mut |_| None);
                let sub = if ch.kind == ChannelKind::Voice {
                    "Messages here stay with the voice channel — handy for links while you talk.".to_string()
                } else {
                    format!("This is the start of the #{} {}channel.", ch.name, if ch.private { "private " } else { "" })
                };
                // The channel's topic first, when it has one (it's also in the header).
                if !ch.topic.trim().is_empty() {
                    ui.add(egui::Label::new(RichText::new(ch.topic.trim()).size(15.0).color(theme::TEXT())).wrap());
                    ui.add_space(2.0);
                }
                let w = ui.available_width();
                crate::emoji::label(ui, &sub, theme::font(14.5), theme::MUTED(), Some(w), &mut |_| None);
            });
        });
        ui.add_space(12.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn message(
        &mut self,
        ui: &mut egui::Ui,
        st: &AppState,
        s: &ServerView,
        log: &pyr_engine::state::ChannelLog,
        m: &Message,
        grouped: bool,
        names: &[String],
        acts: &mut Vec<Act>,
    ) {
        let key = s.key.clone();
        let mine = m.author == st.my_uid;
        let author = s.members.get(&m.author);
        let name = s.member_name(&m.author);
        let mention = !mine && s.message_pings_me(m);
        let bg_idx = ui.painter().add(egui::Shape::Noop);
        let top = ui.cursor().top();
        ui.add_space(if grouped { 1.0 } else { 10.0 });

        // Reply reference
        if let Some(rid) = m.reply_to {
            let (text, ruid) = match log.find(rid) {
                Some(r) => (format!("{}  {}", s.member_name(&r.author), snippet(&r.content, 80)), Some(r.author.clone())),
                None => ("Original message was deleted or is older".to_string(), None),
            };
            ui.horizontal(|ui| {
                ui.add_space(36.0);
                let (r, _) = ui.allocate_exact_size(vec2(30.0, 16.0), Sense::hover());
                ui.painter().add(egui::Shape::line(
                    vec![pos2(r.left() + 2.0, r.bottom() + 6.0), pos2(r.left() + 2.0, r.center().y), pos2(r.right(), r.center().y)],
                    Stroke::new(2.0f32, theme::LINE()),
                ));
                if let Some(u) = &ruid {
                    let (ar, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    let face = self.face(ui.ctx(), s, u);
                    avatar(ui.painter(), ar.center(), 8.0, u, &s.member_name(u), false, theme::MAIN(), face);
                }
                // (Its emoji in color, like the message itself.)
                let ctx = ui.ctx().clone();
                let w = ui.available_width();
                crate::emoji::label_line(ui, &text, theme::font(12.5), theme::MUTED(), w, &mut |id| self.custom_emoji_tex(&ctx, &key, id));
            });
        }

        let editing = self.ui.editing.as_ref().filter(|(id, _)| *id == m.id).map(|(_, t)| t.clone());
        ui.horizontal_top(|ui| {
            ui.add_space(16.0);
            if grouped {
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 18.0), Sense::hover());
                if ui.rect_contains_pointer(Rect::from_min_max(pos2(ui.max_rect().left(), r.top()), pos2(ui.max_rect().right(), r.bottom() + 4.0))) {
                    let t = local(m.created_at).format("%-I:%M").to_string();
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, t, theme::font(10.5), theme::DIM());
                }
            } else {
                let (r, pic) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
                let face = self.face_moving(ui.ctx(), s, &m.author, pic.hovered());
                avatar(ui.painter(), r.center(), 20.0, &m.author, &name, false, theme::MAIN(), face);
                self.profile_toggle(&pic, st, s, &m.author, acts);
                // Right-click: what you can do with them, as in the voice channel.
                egui::Popup::context_menu(&pic).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    crate::menu::style(ui);
                    if self.person_options(ui, st, s, &m.author, acts) {
                        ui.close();
                    }
                });
            }
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width() - 16.0);
                if !grouped {
                    ui.horizontal(|ui| {
                        let col = author.map(|a| name_color(s, &m.author, a.role)).unwrap_or(theme::TEXT());
                        let named = ui.add(egui::Label::new(RichText::new(&name).font(theme::bold_font(14.5)).color(col)).sense(Sense::click()));
                        self.profile_toggle(&named, st, s, &m.author, acts);
                        egui::Popup::context_menu(&named).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                            crate::menu::style(ui);
                            if self.person_options(ui, st, s, &m.author, acts) {
                                ui.close();
                            }
                        });
                        if author.is_some_and(|a| a.bot) {
                            crate::app::bot_tag(ui);
                        }
                        crate::trust::badge(ui, st, &m.author, &name, 14.0);
                        ui.label(RichText::new(crate::chat::when(m.created_at)).size(11.5).color(theme::DIM()));
                    });
                }
                match m.forward.as_ref().filter(|_| m.lock == pyr_proto::control::Lock::Open) {
                    Some(f) => self.forwarded(ui, s, f, |app, ui| app.message_body(ui, st, s, m, names, None, acts)),
                    None => self.message_body(ui, st, s, m, names, editing, acts),
                }
                // (A poll's votes are in the poll.)
                let poll = crate::polls::of(&m.content).filter(|_| self.ui.editing.as_ref().is_none_or(|(id, _)| *id != m.id));
                let under: Vec<_> = m.reactions.iter().filter(|r| !poll.as_ref().is_some_and(|p| crate::polls::is_vote(&r.emoji, p))).collect();
                if !under.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for r in under {
                            let me_in = r.users.iter().any(|u| u == &st.my_uid);
                            let ctx = ui.ctx().clone();
                            let pill = crate::emoji_picker::reaction_pill(ui, &r.emoji, r.users.len(), me_in, &mut |id| {
                                self.custom_emoji_tex(&ctx, &key, id)
                            });
                            let names: Vec<String> = r.users.iter().map(|u| s.member_name(u)).collect();
                            // Who reacted, with the emoji drawn as itself (as text it can come out as
                            // a box).
                            let who = format!("{} reacted with {}", names.join(", "), r.emoji);
                            let ctx = ui.ctx().clone();
                            let pill = pill.on_hover_ui(|ui| {
                                crate::emoji::label(ui, &who, theme::font(13.0), theme::TEXT(), Some(280.0), &mut |id| {
                                    self.custom_emoji_tex(&ctx, &key, id)
                                });
                            });
                            if pill.clicked() {
                                acts.push(Act::React { key: key.clone(), id: m.id, emoji: r.emoji.clone(), add: !me_in });
                            }
                        }
                    });
                }
            });
        });
        ui.add_space(2.0);
        let rect = Rect::from_min_max(pos2(ui.max_rect().left(), top), pos2(ui.max_rect().right(), ui.cursor().top()));
        self.ui.sel.row(&(key.clone(), m.channel_id), m.id, rect);
        let hovered = ui.rect_contains_pointer(rect) || self.ui.react_picker == Some(m.id) || self.ui.more_menu == Some(m.id);
        let lit = self.ui.lit.filter(|l| l.0 == m.id).map_or(0.0, |l| 1.0 - l.1.elapsed().as_secs_f32() / LIT).max(0.0);
        if lit > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        let bg = if lit > 0.0 {
            // (Just gone to: it stays a moment, and fades.)
            theme::EMBER().gamma_multiply(0.16 * (lit * 2.0).min(1.0))
        } else if mention {
            theme::means_me()
        } else if hovered || self.ui.sel.menu.as_ref().is_some_and(|w| w.msg == Some(m.id)) {
            // (Its menu open: it stays lit, to see which it's about.)
            theme::HOVER()
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().set(bg_idx, egui::Shape::rect_filled(rect, 0, bg));
        if mention {
            ui.painter().line_segment([rect.left_top(), rect.left_bottom()], Stroke::new(2.0f32, theme::GLOW()));
        }

        // Hover tools
        if hovered && self.ui.editing.as_ref().map(|(id, _)| *id != m.id).unwrap_or(true) {
            // Moderators can't delete other people's direct messages.
            let admin = s.can(perm::MANAGE_MESSAGES) && !s.is_private(m.channel_id);
            let forward = crate::forward::can(m);
            let edit = mine && editable(m);
            // Holding Shift, there's a bin too, that deletes at once (else deleting is under the dots).
            let now = (mine || admin) && ui.input(|i| i.modifiers.shift);
            let quick = quick_emoji(st, s, 3);
            let n = quick.len() + 3 + forward as usize + edit as usize + now as usize;
            // (Between the emoji and the rest, a line with room about it.)
            let line = 9.0;
            let w = n as f32 * 30.0 + line + 8.0;
            let tools = Rect::from_min_size(pos2(rect.right() - w - 16.0, rect.top() - 12.0), vec2(w, 34.0));
            let shadow = egui::Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(70) };
            ui.painter().add(shadow.as_shape(tools, crate::theme::r(8)));
            ui.painter().rect_filled(tools, crate::theme::r(8), theme::ELEV());
            ui.painter().rect_stroke(tools, crate::theme::r(8), Stroke::new(1.0f32, theme::LINE()), egui::StrokeKind::Inside);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(tools.shrink2(vec2(4.0, 3.0))).layout(Layout::left_to_right(Align::Center)));
            child.spacing_mut().item_spacing.x = 2.0;
            for (text, e, label) in &quick {
                self.quick_react(&mut child, st, s, m, vec2(28.0, 28.0), false, (text, e, label), acts);
            }
            let (l, _) = child.allocate_exact_size(vec2(line - 2.0, 20.0), Sense::hover());
            child.painter().line_segment([l.center_top(), l.center_bottom()], Stroke::new(1.0f32, theme::LINE()));
            if icon_button(&mut child, 28.0, "Add reaction", self.ui.react_picker == Some(m.id), icons::smile).clicked() {
                self.ui.react_picker = if self.ui.react_picker == Some(m.id) { None } else { Some(m.id) };
                self.ui.picker.search.clear();
                self.ui.picker.focus_search = true;
            }
            if edit && icon_button(&mut child, 28.0, "Edit", false, icons::pencil).clicked() {
                self.ui.editing = Some((m.id, m.content.clone()));
            }
            if icon_button(&mut child, 28.0, "Reply", false, icons::reply).clicked() {
                self.ui.reply = Some((m.id, name.clone()));
            }
            if forward && icon_button(&mut child, 28.0, "Forward", false, icons::forward).clicked() {
                self.open_forward(&key, m);
            }
            if now {
                let (r, resp) = child.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                child.painter().rect_filled(r, crate::theme::r(6), theme::LIVE());
                icons::trash(child.painter(), r.shrink(28.0 * 0.2), Color32::WHITE);
                if resp.on_hover_text("Delete now").clicked() {
                    acts.push(Act::Delete { key: key.clone(), id: m.id });
                }
            }
            let open = self.ui.more_menu == Some(m.id);
            let more = icon_button(&mut child, 28.0, "More", open, icons::more);
            if more.clicked() {
                self.ui.more_menu = Some(m.id);
                self.ui.menu_picture = None;
            }
            // (An id of its own: how many buttons there are changes with Shift.)
            let shown = egui::Popup::menu(&more).id(egui::Id::new(("message-more", m.id))).align(egui::RectAlign::BOTTOM_END).gap(4.0).show(|ui| {
                crate::menu::style(ui);
                self.message_items(ui, st, s, m, acts);
            });
            if shown.is_none() && self.ui.more_menu == Some(m.id) && !more.clicked() {
                self.ui.more_menu = None;
            }
            if self.ui.react_picker == Some(m.id) {
                let id = ui.id().with(("react", m.id));
                let area = egui::Area::new(id)
                    .order(egui::Order::Foreground)
                    .pivot(egui::Align2::RIGHT_TOP)
                    .fixed_pos(kept_inside(ui.ctx(), id, egui::Align2::RIGHT_TOP, pos2(tools.right(), tools.bottom() + 4.0)))
                    .constrain(true)
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style()).fill(theme::SIDE()).inner_margin(10).show(ui, |ui| {
                            if let Some(e) = self.emoji_picker(ui, st, Some(&key), acts) {
                                let already = m.reactions.iter().any(|r| r.emoji == e && r.users.iter().any(|u| u == &st.my_uid));
                                acts.push(Act::React { key: key.clone(), id: m.id, emoji: e, add: !already });
                                self.ui.react_picker = None;
                            }
                        });
                    });
                if pressed_outside(ui, &area.response, tools) || crate::esc::pressed(ui.ctx()) {
                    self.ui.react_picker = None;
                }
            }
        }
    }

    /// What a message says: its words (or the box they're being changed in: `editing`) and what they show,
    /// and its pictures and files.
    #[allow(clippy::too_many_arguments)]
    fn message_body(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, m: &Message, names: &[String], editing: Option<String>, acts: &mut Vec<Act>) {
        let key = s.key.clone();
        let mine = m.author == st.my_uid;
        match editing {
            Some(mut text) => {
                let resp = ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .desired_rows(1)
                        .desired_width(f32::INFINITY)
                        .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)),
                );
                if self.ui.editing.as_ref().map(|(_, t)| t != &text).unwrap_or(false) {
                    self.ui.editing = Some((m.id, text.clone()));
                }
                if !resp.has_focus() && !resp.lost_focus() {
                    resp.request_focus();
                }
                let enter = ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
                ui.label(RichText::new("escape to cancel • enter to save").size(11.0).color(theme::DIM()));
                if crate::esc::pressed(ui.ctx()) {
                    self.ui.editing = None;
                } else if enter {
                    if text.trim() != m.content.trim() && !text.trim().is_empty() {
                        let cards = self.cards_for(text.trim(), &m.links);
                        acts.push(Act::Edit { key: key.clone(), id: m.id, text: text.trim().to_string(), cards });
                    }
                    self.ui.editing = None;
                }
            }
            None if locked_note(m).is_some() => {
                // End-to-end encrypted, and not opened (yet).
                let (note, bad) = locked_note(m).unwrap_or_default();
                let color = if bad { theme::LIVE() } else { theme::DIM() };
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(12.0, 14.0), egui::Sense::hover());
                    icons::lock(ui.painter(), r, color);
                    ui.label(RichText::new(note).italics().size(13.0).color(color));
                });
            }
            None => {
                // The server's own GIFs it sends show as pictures (their tokens left out
                // of the text).
                let (rest, server_gifs) = crate::server_gifs::split(&m.content);
                let content = if server_gifs.is_empty() { m.content.clone() } else { rest };
                // A prop's message is its card (with Pyr Prop Bets installed): its lines aren't
                // shown as text too. Without it, its line and Install.
                let props_here = s.has(pyr_proto::control::PROPS_FEATURE) && !crate::props::ids_in(&content).is_empty();
                let cards = props_here && self.prop_bets_installed();
                let shown_text = if cards {
                    crate::props::without_links(&content)
                } else if props_here {
                    crate::props::without_link_lines(&content)
                } else {
                    content.clone()
                };
                let gifs = crate::giphy::gif_links(&content);
                let only_gif = self.only_gif(&content, &gifs);
                if let Some(poll) = crate::polls::of(&m.content) {
                    self.poll_card(ui, st, s, Some(m), &poll, true, acts);
                } else if !shown_text.is_empty() && !only_gif {
                    let ctx = ui.ctx().clone();
                    // (Out of `self` while drawn: the emoji lookup borrows it too.)
                    let mut sel = std::mem::take(&mut self.ui.sel);
                    let chat = (key.clone(), m.channel_id);
                    let at = markdown::Selectable { sel: &mut sel, chat: &chat, msg: m.id };
                    markdown::show_selectable(ui, &shown_text, theme::BODY(), names, &mut |id| self.custom_emoji_tex(&ctx, &key, id), at);
                    self.ui.sel = sel;
                }
                for (name, id) in &server_gifs {
                    self.server_gif_embed(ui, s, name, id);
                }
                for g in &gifs {
                    self.gif_embed(ui, st, g, m.id, acts);
                }
                // Invite links get a card with Join, like Discord's.
                for link in crate::invites::links_in(&content) {
                    self.invite_embed(ui, st, &link, acts);
                }
                // (0.16.5) And YouTube links, the video's preview (unless turned off).
                if self.ui.youtube_previews {
                    for v in crate::youtube::links_in(&content) {
                        self.youtube_embed(ui, st, &v, &key, m.channel_id, m.id);
                    }
                }
                // And any other page, what it says about itself.
                self.link_cards(ui, s, m);
                // And games' invites: the game's card with Join (0.13.18).
                for (game, room) in crate::play_invites::links_in(&content).into_iter().take(2) {
                    self.play_invite_embed(ui, st, &game, &room, mine, acts);
                }
                // And prop bets: the prop's card (the server keeps it), or Install.
                if cards {
                    for id in crate::props::ids_in(&content).into_iter().take(2) {
                        self.prop_card(ui, st, s, id, acts);
                    }
                } else if props_here {
                    self.prop_install_line(ui);
                }
                if m.edited_at.is_some() {
                    ui.label(RichText::new("(edited)").size(10.5).color(theme::DIM()));
                }
            }
        }
        if !m.attachments.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for a in &m.attachments {
                    self.attachment(ui, st, s, a, m.id, acts);
                }
            });
        }
        lost_note(ui, m);
    }

    fn pending_message(
        &mut self,
        ui: &mut egui::Ui,
        st: &AppState,
        key: &str,
        channel: ChannelId,
        p: &pyr_engine::state::PendingMessage,
        acts: &mut Vec<Act>,
    ) {
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            ui.add_space(62.0);
            ui.vertical(|ui| {
                let col = if p.failed.is_some() { theme::LIVE() } else { theme::DIM() };
                if p.forward.is_some() {
                    crate::forward::forwarded_label(ui);
                }
                if let (Some(poll), Some(s)) = (crate::polls::of(&p.content), st.server(key)) {
                    self.poll_card(ui, st, s, None, &poll, false, acts);
                } else if !p.content.is_empty() {
                    let ctx = ui.ctx().clone();
                    let k = key.to_string();
                    markdown::show(ui, &p.content, col, &mention_names(s_of(st, key)), &mut |id| self.custom_emoji_tex(&ctx, &k, id));
                }
                if !p.files.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for (i, (name, bytes)) in p.files.iter().enumerate() {
                            let k = format!("pending:{}:{i}", p.nonce);
                            let t = ui.input(|i| i.time);
                            let (r, _) = ui.allocate_exact_size(vec2(120.0, 90.0), Sense::hover());
                            match self.images.get(ui.ctx(), &k, Some(bytes.clone()), 400).frame(t) {
                                Some((tex, size)) => {
                                    let (fit, uv) = fit_in(r, size);
                                    let mut mesh = egui::Mesh::with_texture(tex);
                                    mesh.add_rect_with_uv(fit, uv, Color32::WHITE.gamma_multiply(0.6));
                                    ui.painter().add(egui::Shape::mesh(mesh));
                                }
                                None => {
                                    ui.painter().rect_filled(r, crate::theme::r(6), theme::ELEV());
                                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, name, theme::font(11.0), theme::DIM());
                                }
                            }
                        }
                    });
                }
                if let Some(progress) = &p.progress {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(progress).size(11.5).color(theme::DIM()));
                    });
                }
                if let Some(err) = &p.failed {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("Not sent: {err}")).size(11.5).color(theme::LIVE()));
                        if ui.small_button("Retry").clicked() {
                            let cards = if p.forward.is_none() { self.cards_for(&p.content, &[]) } else { None };
                            acts.push(Act::SendAgain { key: key.to_string(), channel, nonce: p.nonce.clone(), cards });
                        }
                        if ui.small_button("Discard").clicked() {
                            acts.push(Act::DiscardPending { key: key.to_string(), channel, nonce: p.nonce.clone() });
                        }
                    });
                }
            });
        });
    }

    fn composer(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, ch: &pyr_proto::control::Channel, acts: &mut Vec<Act>) {
        let key = s.key.clone();
        // Typing indicator
        let now = Instant::now();
        let typers: Vec<String> = s
            .typing
            .get(&ch.id)
            .map(|m| m.iter().filter(|(u, t)| **u != st.my_uid && now.duration_since(**t) < Duration::from_secs(7)).map(|(u, _)| s.member_name(u)).collect())
            .unwrap_or_default();
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        if !typers.is_empty() {
            let text = match typers.len() {
                1 => format!("{} is typing…", typers[0]),
                2 => format!("{} and {} are typing…", typers[0], typers[1]),
                _ => "Several people are typing…".to_string(),
            };
            let t = ui.input(|i| i.time) as f32;
            for k in 0..3 {
                let a = ((t * 5.0 - k as f32 * 0.8).sin() * 0.5 + 0.5) * 0.7 + 0.3;
                ui.painter().circle_filled(pos2(r.left() + 6.0 + k as f32 * 7.0, r.center().y), 2.5, theme::MUTED().gamma_multiply(a));
            }
            ui.painter().text(pos2(r.left() + 28.0, r.center().y), egui::Align2::LEFT_CENTER, text, theme::font(12.5), theme::MUTED());
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }

        // A read-only channel (an announcements channel, say), like Discord's: only some roles
        // can write in it, everyone who can see it can read it.
        if !s.can_post(ch.id) {
            egui::Frame::new().fill(theme::ELEV().gamma_multiply(0.6)).corner_radius(8).inner_margin(egui::Margin::symmetric(14, 13)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    icons::lock(ui.painter(), r, theme::DIM());
                    ui.add_space(4.0);
                    ui.label(RichText::new("You don't have permission to send messages in this channel.").size(14.0).color(theme::DIM()));
                });
            });
            return;
        }

        // Files going out from here, each with its progress and Cancel.
        dm_sends_strip(ui, s, ch.id, acts);
        let draft_key = (key.clone(), ch.id);
        let mut draft = self.ui.drafts.get(&draft_key).cloned().unwrap_or_default();
        let before = draft.clone();
        let connected = s.status.is_connected();
        let files_ok = s.has(FILES_FEATURE);
        egui::Frame::new().fill(theme::ELEV()).corner_radius(8).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
            // Images waiting to be sent.
            let mut remove: Option<usize> = None;
            if let Some(files) = self.ui.attach.get(&draft_key).cloned().filter(|f| !f.is_empty()) {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for (i, Attached { name, bytes, key, turning }) in files.iter().enumerate() {
                        let (r, _) = ui.allocate_exact_size(vec2(110.0, 96.0), Sense::hover());
                        ui.painter().rect_filled(r, crate::theme::r(6), theme::SIDE());
                        let img = r.shrink(6.0).with_max_y(r.bottom() - 20.0);
                        let t = ui.input(|i| i.time);
                        if !turning && let Some((tex, size)) = self.images.get(ui.ctx(), key, Some(bytes.clone()), 400).frame(t) {
                            let (fit, uv) = fit_in(img, size);
                            let mut mesh = egui::Mesh::with_texture(tex);
                            mesh.add_rect_with_uv(fit, uv, Color32::WHITE);
                            ui.painter().add(egui::Shape::mesh(mesh));
                        }
                        let label = ui.fonts_mut(|f| {
                            f.layout(name.clone(), theme::font(11.0), theme::MUTED(), r.width() - 10.0)
                        });
                        ui.painter().galley(pos2(r.left() + 5.0, r.bottom() - 17.0), label, theme::MUTED());
                        let x = Rect::from_min_size(r.right_top() + vec2(-24.0, 4.0), vec2(20.0, 20.0));
                        let xr = ui.interact(x, ui.id().with(("unattach", i)), Sense::click());
                        ui.painter().circle_filled(x.center(), 10.0, if xr.hovered() { theme::LIVE() } else { Color32::from_black_alpha(170) });
                        icons::close(ui.painter(), x.shrink(5.0), Color32::WHITE);
                        if xr.on_hover_text("Remove").clicked() {
                            remove = Some(i);
                        }
                    }
                });
                ui.add_space(4.0);
            }
            if let (Some(i), Some(files)) = (remove, self.ui.attach.get_mut(&draft_key)) {
                files.remove(i);
            }
            if let Some((_, who)) = &self.ui.reply {
                let who = who.clone();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Replying to ").size(12.5).color(theme::MUTED()));
                    ui.label(RichText::new(who).font(theme::bold_font(12.5)).color(theme::TEXT()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, 20.0, "Cancel reply", false, |p, r, c| icons::close(p, r, c)).clicked() {
                            self.ui.reply = None;
                        }
                    });
                });
            }
            // Typing "@": people, roles and @everyone to pick from (arrows + Enter/Tab, or click).
            // Typing ":smi": emoji. Typing "/giphy cats": GIFs.
            let composer_id = egui::Id::new(("composer", &key, ch.id));
            // Typing "/giphy" (or "/giphy cats", or /klipy) brings up the GIF search, the words
            // going into its search box.
            if let Some((q, from)) = gif_query(&draft) {
                self.open_gif_picker(q, from);
                draft.clear();
            }
            if !self.ui.gif_picker && (self.ui.giphy.searched.is_some() || self.ui.klipy.searched.is_some()) {
                self.ui.giphy.reset();
                self.ui.klipy.reset();
            }
            // Typing "/": add-ons' commands (Tab fills in the first, a click any).
            if let Some(partial) = draft.strip_prefix('/').filter(|p| !p.contains(char::is_whitespace)) {
                let mut cmds = self.plugins.commands_like(partial);
                if s.has(pyr_proto::control::PROPS_FEATURE) && self.prop_bets_installed() && "prop".starts_with(&partial.to_lowercase()) {
                    cmds.insert(0, ("prop".into(), "Open a prop bet for everyone here, with Pyr Casino chips: /prop Will it rain? | Yes | No".into()));
                }
                if !cmds.is_empty() {
                    let mut fill = None;
                    if ui.ctx().memory(|m| m.focused()) == Some(composer_id) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
                        fill = Some(cmds[0].0.clone());
                    }
                    egui::Frame::new().fill(theme::ELEV()).corner_radius(8).inner_margin(6).stroke(Stroke::new(1.0f32, theme::LINE())).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("COMMANDS").font(theme::bold_font(11.0)).color(theme::DIM()));
                        for (name, help) in &cmds {
                            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                            if resp.hovered() {
                                ui.painter().rect_filled(r, crate::theme::r(5), theme::HOVER());
                            }
                            let g = ui.painter().layout_no_wrap(format!("/{name}"), theme::bold_font(14.0), theme::TEXT());
                            let w = g.size().x;
                            ui.painter().galley(pos2(r.left() + 8.0, r.center().y - g.size().y / 2.0), g, theme::TEXT());
                            ui.painter().text(pos2(r.left() + 18.0 + w, r.center().y), egui::Align2::LEFT_CENTER, help, theme::font(12.5), theme::DIM());
                            if resp.clicked() {
                                fill = Some(name.clone());
                            }
                        }
                    });
                    if let Some(name) = fill {
                        draft = format!("/{name} ");
                        // Put the cursor at the end, after the space.
                        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), composer_id).unwrap_or_default();
                        let end = draft.chars().count();
                        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(end))));
                        state.store(ui.ctx(), composer_id);
                        ui.ctx().memory_mut(|m| m.request_focus(composer_id));
                    }
                }
            }
            let suggestions = {
                let m = mention_suggestions(s, &draft);
                if m.is_empty() { emoji_suggestions(s, &draft, st.settings.emoji_tone) } else { m }
            };
            if suggestions.is_empty() {
                self.ui.mention_sel = 0;
            } else {
                self.ui.mention_sel = self.ui.mention_sel.min(suggestions.len() - 1);
                let mut pick = None;
                if ui.ctx().memory(|m| m.focused()) == Some(composer_id) {
                    ui.input_mut(|i| {
                        if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                            self.ui.mention_sel = (self.ui.mention_sel + 1) % suggestions.len();
                        }
                        if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                            self.ui.mention_sel = (self.ui.mention_sel + suggestions.len() - 1) % suggestions.len();
                        }
                        if i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Tab) {
                            pick = Some(self.ui.mention_sel);
                        }
                    });
                }
                let header = match (&suggestions[0].emoji, emoji_token(&draft)) {
                    (Some(_), Some((_, p))) => format!("EMOJI MATCHING :{}", p.to_uppercase()),
                    _ => "MENTION".to_string(),
                };
                egui::Frame::new().fill(theme::ELEV()).corner_radius(8).inner_margin(6).stroke(Stroke::new(1.0f32, theme::LINE())).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(header).font(theme::bold_font(11.0)).color(theme::DIM()));
                    for (i, sg) in suggestions.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
                        if resp.hovered() {
                            self.ui.mention_sel = i;
                        }
                        if i == self.ui.mention_sel {
                            ui.painter().rect_filled(r, crate::theme::r(5), theme::HOVER());
                        }
                        let mut x = r.left() + 8.0;
                        if let Some(e) = &sg.emoji {
                            let ctx = ui.ctx().clone();
                            let er = Rect::from_center_size(pos2(x + 11.0, r.center().y), vec2(22.0, 22.0));
                            crate::emoji::paint(ui.painter(), er, e, &mut |id| self.custom_emoji_tex(&ctx, &key, id));
                            x += 30.0;
                        }
                        if let Some(uid) = &sg.uid {
                            let face = self.face(ui.ctx(), s, uid);
                            avatar(ui.painter(), pos2(x + 10.0, r.center().y), 10.0, uid, &sg.label, false, theme::ELEV(), face);
                            x += 28.0;
                        }
                        let galley = ui.painter().layout_no_wrap(sg.label.clone(), theme::bold_font(14.0), sg.color);
                        let w = galley.size().x;
                        ui.painter().galley(pos2(x, r.center().y - galley.size().y / 2.0), galley, sg.color);
                        ui.painter().text(pos2(x + w + 10.0, r.center().y), egui::Align2::LEFT_CENTER, &sg.detail, theme::font(12.5), theme::DIM());
                        if resp.clicked() {
                            pick = Some(i);
                        }
                    }
                });
                if let Some(i) = pick {
                    if suggestions[i].emoji.is_some() {
                        complete_emoji(&mut draft, &suggestions[i].insert);
                    } else {
                        complete_mention(&mut draft, &suggestions[i].insert);
                    }
                    self.ui.mention_sel = 0;
                    // Put the cursor after the name.
                    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), composer_id).unwrap_or_default();
                    let end = draft.chars().count();
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(end))));
                    state.store(ui.ctx(), composer_id);
                    ui.ctx().memory_mut(|m| m.request_focus(composer_id));
                }
            }
            // A correction offered over a word: Tab takes the first, Escape waves them away.
            if suggestions.is_empty() && self.ui.offer.is_some() {
                // (Escape takes the focus from the box before anything's asked: so it's not asked for here.)
                let focused = ui.ctx().memory(|m| m.focused()) == Some(composer_id);
                let (tab, esc) = ui.input_mut(|i| (focused && i.consume_key(Modifiers::NONE, Key::Tab), i.consume_key(Modifiers::NONE, Key::Escape)));
                if let Some(o) = self.ui.offer.take_if(|_| tab || esc) {
                    match o.fixes.first().filter(|_| tab) {
                        Some(fix) => correct(ui.ctx(), composer_id, &mut draft, &o, fix),
                        None => self.ui.spell.leave(&o.word),
                    }
                }
            }
            ui.horizontal(|ui| {
                // (The hint is plain text, which can't show emoji: they're left out of the name.)
                let name = crate::emoji::without_emoji(&ch.name);
                let hint = if !connected {
                    "Reconnecting…".to_string()
                } else if !s.has(pyr_proto::control::SEALED_FEATURE) {
                    // (Said where it's typed: what's sent here isn't end-to-end encrypted.)
                    "Not end-to-end encrypted: this server runs an older Pyr".to_string()
                } else if name.is_empty() {
                    "Send a message".to_string()
                } else if ch.kind == ChannelKind::Voice || ch.name.starts_with('@') || s.group(ch.id).is_some() {
                    format!("Message {name}")
                } else {
                    format!("Message #{name}")
                };
                if files_go_here(s, ch.id) {
                    // Direct messages and groups: files of any kind (pictures that fit still go
                    // with the message).
                    if icon_button(ui, 30.0, "Attach images or files, up to 2 GB (or drop them here)", false, |p, r, c| {
                        icons::plus(p, r, c, 2.0)
                    })
                    .clicked()
                    {
                        crate::images::pick_files_async(key.clone(), ch.id, ui.ctx());
                    }
                } else if files_ok
                    && icon_button(ui, 30.0, "Attach images (or paste or drop them here)", false, |p, r, c| icons::plus(p, r, c, 2.0)).clicked()
                {
                    crate::images::pick_async(crate::images::PickFor::Attach(key.clone(), ch.id), true, ui.ctx());
                }
                // Room for the GIF, emoji and send buttons on the right, and those of plugins that are on (0.17.0): as many as
                // leave enough to type in.
                let mut theirs = self.plugins.scripts.buttons();
                theirs.truncate(((ui.available_width() - 114.0 - 220.0) / 38.0).clamp(0.0, 6.0) as usize);
                let width = ui.available_width() - 114.0 - 38.0 * theirs.len() as f32;
                // (Cut short where it doesn't fit: it's one line, however narrow the window.)
                let mut hint = egui::text::LayoutJob::simple_singleline(hint, theme::font(14.5), theme::DIM());
                hint.wrap = egui::text::TextWrapping::truncate_at_width(width.max(20.0));
                let hint = ui.fonts_mut(|f| f.layout_job(hint));
                let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                    let job = composer_job(buf.as_str(), wrap);
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                // A right-click inside selected text keeps it selected (egui would move the
                // cursor to the click), so the menu can cut or copy it.
                let kept_selection = if ui.input(|i| i.pointer.secondary_pressed()) {
                    egui::text_edit::TextEditState::load(ui.ctx(), composer_id).and_then(|s| s.cursor.char_range()).filter(|r| !r.is_empty())
                } else {
                    None
                };
                let out = ui
                    .add_enabled_ui(connected, |ui| {
                        egui::TextEdit::multiline(&mut draft)
                            .id(composer_id)
                            .hint_text(hint)
                            .desired_rows(1)
                            .desired_width(width)
                            .frame(false)
                            .font(theme::font(14.5))
                            .layouter(&mut layouter)
                            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
                            // (While Tab takes what's offered, it doesn't go on to the next button too.)
                            .lock_focus(self.ui.offer.is_some() || !suggestions.is_empty())
                            .show(ui)
                    })
                    .inner;
                let resp = out.response.clone();
                let pointer_char = |ui: &egui::Ui| {
                    ui.input(|i| i.pointer.interact_pos()).map(|p| out.galley.cursor_from_pos(p - out.galley_pos).index)
                };
                if let Some(sel) = kept_selection {
                    let (a, b) = (sel.primary.index.min(sel.secondary.index), sel.primary.index.max(sel.secondary.index));
                    if pointer_char(ui).map(|at| a <= at && at <= b).unwrap_or(false) {
                        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), composer_id).unwrap_or_default();
                        state.cursor.set_char_range(Some(sel));
                        state.store(ui.ctx(), composer_id);
                    }
                }
                // Spellcheck: a red squiggle under misspelled words (not the one being typed).
                let spell_on = st.settings.spellcheck && self.ui.spell.ready(&st.settings.spell_language, ui.ctx());
                if spell_on && !out.galley.text().is_empty() {
                    self.ui.spell.know(s, &st.settings.spell_words);
                    let at = out.cursor_range.filter(|_| resp.has_focus()).map(|c| c.primary.index);
                    // (A word you clicked, or went back to, isn't being typed.)
                    let typing = self.ui.typed.typing(&draft_key, out.galley.text(), at);
                    let bad = self.ui.spell.misspelled(out.galley.text(), at.filter(|_| typing));
                    let painter = ui.painter().with_clip_rect(out.text_clip_rect.expand(3.0));
                    crate::spell::paint_squiggles(&painter, &out.galley, out.galley_pos, &bad);
                    // (0.16.26) And over the one you've just finished, or gone to, what it was likely meant to be.
                    let busy = self.ui.composer_emoji || self.ui.gif_picker || self.ui.dialog.is_some() || self.ui.composer_menu.is_some();
                    let over = self.ui.offer.as_ref().is_some_and(|o| ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| o.rect.expand(4.0).contains(p)));
                    if at.is_some() || !over {
                        let alone = out.cursor_range.is_some_and(|c| c.is_empty());
                        let word = at.filter(|_| alone && !busy && st.settings.spell_offers).and_then(|at| self.ui.spell.offered(out.galley.text(), &bad, at));
                        let was = self.ui.offer.take().map_or(Rect::NOTHING, |o| o.rect);
                        self.ui.offer = word.and_then(|(range, word)| {
                            let fixes = self.ui.spell.suggest(&word, ui.ctx())?.iter().take(4).cloned().collect::<Vec<_>>();
                            (!fixes.is_empty()).then_some(crate::spell::Offer { range, word, fixes, rect: was })
                        });
                    }
                    if let Some(o) = self.ui.offer.as_mut() {
                        let word = out.galley.pos_from_cursor(egui::text::CCursor::new(o.range.start)).translate(out.galley_pos.to_vec2());
                        let took = crate::spell::offer(ui, o, pos2(word.left().max(out.text_clip_rect.left()), word.top().max(out.text_clip_rect.top())));
                        match took {
                            Some(crate::spell::Took::Fix(fix)) => {
                                if let Some(o) = self.ui.offer.take() {
                                    correct(ui.ctx(), composer_id, &mut draft, &o, &fix);
                                }
                            }
                            Some(crate::spell::Took::Word) => {
                                let mut set = st.settings.clone();
                                set.spell_words.push(o.word.clone());
                                acts.push(Act::Settings(set));
                                self.ui.offer = None;
                                ui.ctx().memory_mut(|m| m.request_focus(composer_id));
                            }
                            None => {}
                        }
                    }
                } else {
                    self.ui.offer = None;
                }
                // Right-click: what's under the pointer decides the menu (corrections for a
                // misspelled word, Cut and Copy for selected text).
                if resp.secondary_clicked() {
                    let text = out.galley.text().to_string();
                    let chars: Vec<char> = text.chars().collect();
                    let selection = egui::text_edit::TextEditState::load(ui.ctx(), composer_id)
                        .and_then(|s| s.cursor.char_range())
                        .map(|r| r.primary.index.min(r.secondary.index)..r.primary.index.max(r.secondary.index))
                        .filter(|r| !r.is_empty() && r.end <= chars.len());
                    let word = pointer_char(ui)
                        .filter(|_| spell_on)
                        .and_then(|at| crate::spell::word_at(&text, at))
                        .map(|r| (r.clone(), chars[r].iter().collect::<String>()))
                        .filter(|(_, w)| !self.ui.spell.correct(w));
                    self.ui.composer_menu = Some(ComposerMenu { word, selection });
                }
                let menu = resp.context_menu(|ui| {
                    crate::menu::style(ui);
                    ui.set_min_width(240.0);
                    let menu = self.ui.composer_menu.clone().unwrap_or_default();
                    let put_cursor = |ui: &egui::Ui, at: usize| {
                        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), composer_id).unwrap_or_default();
                        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(at))));
                        state.store(ui.ctx(), composer_id);
                        ui.ctx().memory_mut(|m| m.request_focus(composer_id));
                    };
                    if let Some((range, word)) = &menu.word {
                        let fixes = self.ui.spell.suggest(word, ui.ctx()).map(<[String]>::to_vec);
                        if fixes.as_ref().is_none_or(|f| f.is_empty()) {
                            ui.label(RichText::new(if fixes.is_none() { "…" } else { "No spelling suggestions" }).color(theme::DIM()));
                        }
                        for fix in &fixes.unwrap_or_default() {
                            let still_there = draft.chars().skip(range.start).take(range.len()).collect::<String>() == *word;
                            if crate::menu::word(ui, fix).clicked() && still_there {
                                replace_chars(&mut draft, range.clone(), fix);
                                put_cursor(ui, range.start + fix.chars().count());
                                ui.close();
                            }
                        }
                        ui.separator();
                        if crate::menu::item(ui, |p, r, c| icons::plus(p, r, c, 2.0), "Add to dictionary").clicked() {
                            let mut set = st.settings.clone();
                            if !set.spell_words.iter().any(|w| w.eq_ignore_ascii_case(word)) {
                                set.spell_words.push(word.clone());
                            }
                            acts.push(Act::Settings(set));
                            ui.close();
                        }
                        ui.separator();
                    }
                    if menu_check(ui, Some(icons::book), "Spellcheck", st.settings.spellcheck, false).clicked() {
                        acts.push(Act::Settings(pyr_engine::config::Settings { spellcheck: !st.settings.spellcheck, ..st.settings.clone() }));
                        ui.close();
                    }
                    if st.settings.spellcheck && menu_check(ui, Some(icons::pencil), "Suggest corrections as I type", st.settings.spell_offers, false).clicked() {
                        acts.push(Act::Settings(pyr_engine::config::Settings { spell_offers: !st.settings.spell_offers, ..st.settings.clone() }));
                        ui.close();
                    }
                    crate::menu::sub(ui, icons::globe, "Languages", |ui| {
                        crate::menu::style(ui);
                        ui.set_min_width(200.0);
                        let current = crate::spell::lang(&st.settings.spell_language).code;
                        for l in crate::spell::LANGS {
                            if menu_check(ui, None, l.name, l.code == current, true).clicked() {
                                acts.push(Act::Settings(pyr_engine::config::Settings {
                                    spell_language: l.code.to_string(),
                                    spellcheck: true,
                                    ..st.settings.clone()
                                }));
                                ui.close();
                            }
                        }
                    });
                    ui.separator();
                    if let Some(sel) = menu.selection.clone().filter(|r| r.end <= draft.chars().count()) {
                        let picked: String = draft.chars().skip(sel.start).take(sel.len()).collect();
                        if crate::menu::item_keys(ui, crate::icons::cut, "Cut", "Ctrl+X").clicked() {
                            ui.ctx().copy_text(picked.clone());
                            replace_chars(&mut draft, sel.clone(), "");
                            put_cursor(ui, sel.start);
                            ui.close();
                        }
                        if crate::menu::item_keys(ui, crate::icons::copy, "Copy", "Ctrl+C").clicked() {
                            ui.ctx().copy_text(picked);
                            ui.close();
                        }
                    }
                    if crate::menu::item_keys(ui, crate::icons::paste, "Paste", "Ctrl+V").clicked() {
                        // Text goes in at the cursor (over selected text); a picture is attached.
                        match arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok()).filter(|t| !t.is_empty()) {
                            Some(t) => {
                                let at = egui::text_edit::TextEditState::load(ui.ctx(), composer_id)
                                    .and_then(|s| s.cursor.char_range())
                                    .map(|r| r.primary.index.min(r.secondary.index)..r.primary.index.max(r.secondary.index))
                                    .unwrap_or_else(|| { let n = draft.chars().count(); n..n });
                                let at = at.start.min(draft.chars().count())..at.end.min(draft.chars().count());
                                replace_chars(&mut draft, at.clone(), &t);
                                if self.ui.link_previews {
                                    self.ui.links.writing(&draft, true);
                                }
                                put_cursor(ui, at.start + t.chars().count());
                            }
                            None if files_ok => {
                                paste_files(self, &draft_key, crate::images::upload_limit(s), ui.ctx(), acts);
                                ui.ctx().memory_mut(|m| m.request_focus(composer_id));
                            }
                            None => {}
                        }
                        ui.close();
                    }
                });
                if menu.is_none() {
                    self.ui.composer_menu = None;
                }
                // Color emoji over the spaces the layout left for them.
                {
                    let found = crate::emoji::find_all(out.galley.text());
                    if !found.is_empty() {
                        let starts: Vec<usize> = found.iter().map(|f| f.0).collect();
                        let ctx = ui.ctx().clone();
                        let painter = ui.painter().with_clip_rect(out.text_clip_rect);
                        for (r, f) in crate::emoji::placed(&out.galley, &starts).into_iter().zip(&found) {
                            if r.is_positive() {
                                crate::emoji::paint(&painter, r.translate(out.galley_pos.to_vec2()), &f.2, &mut |id| {
                                    self.custom_emoji_tex(&ctx, &key, id)
                                });
                            }
                        }
                    }
                }
                if self.ui.editing.is_none()
                    && !self.ui.composer_emoji
                    && !self.ui.gif_picker
                    && self.ui.react_picker.is_none()
                    && self.ui.dialog.is_none()
                    && self.ui.viewer.is_none()
                    && !resp.has_focus()
                    && ui.ctx().memory(|m| m.focused().is_none())
                {
                    resp.request_focus();
                }
                // A link in it has its card made meanwhile, to go with it.
                if resp.changed() && self.ui.link_previews {
                    let pasted = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
                    self.ui.links.writing(&draft, pasted);
                }
                // Ctrl+V with an image on the clipboard: egui only reports text pastes, so
                // look at the keys ourselves: held, asked of the desktop (X11, Windows), or
                // (0.16.18, Wayland, where they can't be asked) the V let go of after a press
                // egui kept as a paste. Once a press, either way.
                let swallowed = paste_swallowed(ui.ctx(), &mut self.ui.v_key);
                if files_ok && resp.has_focus() {
                    let down = ui.input(|i| i.modifiers.command) && paste_keys_down();
                    let by_keys = down && !self.ui.paste_down;
                    if by_keys || (swallowed && !self.ui.pasted_by_keys) {
                        if !by_keys {
                            tracing::info!("paste: Ctrl+V seen let go of (the keys weren't seen down)");
                        }
                        paste_files(self, &draft_key, crate::images::upload_limit(s), ui.ctx(), acts);
                    }
                    self.ui.pasted_by_keys |= by_keys;
                    self.ui.paste_down = down;
                }
                if swallowed {
                    self.ui.pasted_by_keys = false;
                }
                let tip = if s.has(pyr_proto::control::KLIPY_FEATURE) && !s.info.klipy_key.is_empty() {
                    "Search GIFs (or type /giphy or /klipy)"
                } else {
                    "Search GIFs (or type /giphy)"
                };
                let gb = icon_button(ui, 30.0, tip, self.ui.gif_picker, |p, r, c| icons::gif(p, r.shrink(1.0), c));
                if gb.clicked() {
                    if self.ui.gif_picker {
                        self.ui.gif_picker = false;
                    } else {
                        self.open_gif_picker(String::new(), None);
                    }
                }
                let eb = icon_button(ui, 30.0, "Emoji", self.ui.composer_emoji, |p, r, c| icons::smile(p, r, c));
                if eb.clicked() {
                    self.ui.composer_emoji = !self.ui.composer_emoji;
                    self.ui.gif_picker = false;
                    self.ui.picker.search.clear();
                    self.ui.picker.focus_search = true;
                }
                self.plugin_buttons(ui, st, s, ch, &theirs);
                let files = self.ui.attach.get(&draft_key).cloned().unwrap_or_default();
                // Send, at the far right (lit up once there's something to send).
                let ready = connected && (!draft.trim().is_empty() || !files.is_empty());
                let sb = send_button(ui, ready);
                // Any Enter press counts (even one egui takes for a repeat because it missed a key
                // release, e.g. to a file dialog).
                let enter = ui.input(|i| {
                    i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if !modifiers.shift))
                });
                let send = resp.has_focus() && enter || sb.clicked() && connected;
                // "/giphy …", "/klipy …" (or a bare "/gif") is a GIF search, never a message.
                let gif_command = gif_query(draft.trim()).or_else(|| (draft.trim() == "/gif").then(|| (String::new(), None)));
                // "/roll 2d6": an add-on's command. It answers on its own thread, and the answer
                // is sent here as my message.
                let addon_command = self.plugins.command_in(draft.trim());
                // "/prop Will it rain? | Yes | No": the New prop bet window, filled in.
                let prop_command = s.has(pyr_proto::control::PROPS_FEATURE).then(|| prop_query(draft.trim())).flatten();
                if send && let Some((question, outcomes)) = prop_command {
                    if self.prop_bets_installed() {
                        acts.push(Act::NewProp { key: key.clone(), channel: ch.id, question, outcomes });
                        draft.clear();
                    } else {
                        // (Kept in the box, to send once it's installed.)
                        acts.push(Act::Toast("Prop bets come with Pyr Prop Bets, from the Pyr Library: install it there.".into(), false));
                        self.show_prop_bets_in_library();
                    }
                } else if send && let Some((addon, name, args)) = addon_command {
                    let reply_to = self.ui.reply.take().map(|(id, _)| id);
                    acts.push(Act::AddonCommand { addon, name, args, key: key.clone(), channel: ch.id, reply_to });
                    draft.clear();
                    resp.request_focus();
                } else if send && let Some((q, from)) = gif_command {
                    self.open_gif_picker(q, from);
                    draft.clear();
                } else if send && (!draft.trim().is_empty() || !files.is_empty()) {
                    let reply_to = self.ui.reply.take().map(|(id, _)| id);
                    let text = expand_shortcodes(s, draft.trim(), st.settings.emoji_tone);
                    self.ui.attach.remove(&draft_key);
                    let files = files.into_iter().map(|a| (a.name, std::sync::Arc::unwrap_or_clone(a.bytes))).collect();
                    let cards = self.cards_for(&text, &[]);
                    acts.push(Act::Send { key: key.clone(), channel: ch.id, text, reply_to, files, cards });
                    draft.clear();
                    resp.request_focus();
                } else if sb.clicked() {
                    resp.request_focus();
                }
                // (The box has lost the focus by the time Escape's heard of: it's had back, to go on typing without the reply.)
                if self.ui.reply.is_some() && (resp.has_focus() || resp.lost_focus()) && crate::esc::pressed(ui.ctx()) {
                    self.ui.reply = None;
                    resp.request_focus();
                }
                if self.ui.gif_picker {
                    let id = egui::Id::new(("composer-gif", &key, ch.id));
                    let area = egui::Area::new(id)
                        .order(egui::Order::Foreground)
                        .pivot(egui::Align2::RIGHT_BOTTOM)
                        .fixed_pos(kept_inside(ui.ctx(), id, egui::Align2::RIGHT_BOTTOM, pos2(sb.rect.right() + 6.0, gb.rect.top() - 12.0)))
                        .constrain(true)
                        .show(ui.ctx(), |ui| egui::Frame::popup(ui.style()).fill(theme::SIDE()).inner_margin(10).show(ui, |ui| self.gif_picker(ui, st, s, acts)).inner);
                    if let Some(url) = area.inner {
                        let reply_to = self.ui.reply.take().map(|(id, _)| id);
                        // A favorite picture (a meme, say) goes as a picture: from its copy here.
                        if crate::giphy::local_favorite(&url).is_some() {
                            match crate::giphy::kept_picture(&st.settings.gif_favorites, &url) {
                                Some(file) => acts.push(Act::Send { key: key.clone(), channel: ch.id, text: String::new(), reply_to, files: vec![file], cards: None }),
                                None => acts.push(Act::Refused("That favorite picture isn't on this PC any more.".into())),
                            }
                        } else {
                            acts.push(Act::Send { key: key.clone(), channel: ch.id, text: url, reply_to, files: Vec::new(), cards: None });
                        }
                        self.ui.gif_picker = false;
                        ui.ctx().memory_mut(|m| m.request_focus(composer_id));
                    }
                    if pressed_outside(ui, &area.response, gb.rect) || crate::esc::pressed(ui.ctx()) {
                        self.ui.gif_picker = false;
                        ui.ctx().memory_mut(|m| m.request_focus(composer_id));
                    }
                }
                if self.ui.composer_emoji {
                    let id = egui::Id::new(("composer-emoji", &key, ch.id));
                    let area = egui::Area::new(id)
                        .order(egui::Order::Foreground)
                        .pivot(egui::Align2::RIGHT_BOTTOM)
                        .fixed_pos(kept_inside(ui.ctx(), id, egui::Align2::RIGHT_BOTTOM, pos2(sb.rect.right() + 6.0, eb.rect.top() - 12.0)))
                        .constrain(true)
                        .show(ui.ctx(), |ui| {
                            egui::Frame::popup(ui.style()).fill(theme::SIDE()).inner_margin(10).show(ui, |ui| self.emoji_picker(ui, st, Some(&key), acts)).inner
                        });
                    if let Some(e) = area.inner {
                        // In at the cursor.
                        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), composer_id).unwrap_or_default();
                        let at = state.cursor.char_range().map(|r| r.primary.index).unwrap_or(draft.chars().count()).min(draft.chars().count());
                        let byte = draft.char_indices().nth(at).map(|(b, _)| b).unwrap_or(draft.len());
                        draft.insert_str(byte, &e);
                        let end = at + e.chars().count();
                        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(end))));
                        state.store(ui.ctx(), composer_id);
                        if !ui.input(|i| i.modifiers.shift) {
                            self.ui.composer_emoji = false;
                        }
                        ui.ctx().memory_mut(|m| m.request_focus(composer_id));
                    }
                    if pressed_outside(ui, &area.response, eb.rect) || crate::esc::pressed(ui.ctx()) {
                        self.ui.composer_emoji = false;
                    }
                }
            });
        });
        if draft.is_empty() {
            self.ui.esc.nothing_in(egui::Id::new(("composer", &key, ch.id)));
        }
        if draft != before {
            if !draft.is_empty() && self.ui.last_typing.map(|t| t.elapsed() > Duration::from_secs(3)).unwrap_or(true) {
                self.ui.last_typing = Some(Instant::now());
                acts.push(Act::Typing { key: key.clone(), channel: ch.id });
            }
            self.ui.drafts.insert(draft_key, draft);
        }
    }
}

/// What the message box's right-click menu was opened on.
#[derive(Clone, Default)]
pub struct ComposerMenu {
    /// The misspelled word under the pointer: where it is (chars), and the word.
    pub word: Option<(std::ops::Range<usize>, String)>,
    /// Selected text (chars), for Cut and Copy.
    pub selection: Option<std::ops::Range<usize>>,
}

/// Puts `fix` in place of the word it's offered for in the box `id`, if that's still there. The cursor stays where
/// it was in what's written.
fn correct(ctx: &egui::Context, id: egui::Id, draft: &mut String, o: &crate::spell::Offer, fix: &str) {
    if draft.chars().skip(o.range.start).take(o.range.len()).collect::<String>() == o.word {
        let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
        let at = state.cursor.char_range().map_or(o.range.end, |c| c.primary.index);
        let end = o.range.start + fix.chars().count();
        let at = if at > o.range.end { at - o.range.end + end } else { end };
        replace_chars(draft, o.range.clone(), fix);
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(at))));
        state.store(ctx, id);
    }
    ctx.memory_mut(|m| m.request_focus(id));
}

/// Put `with` in place of the characters `range` of `text`.
fn replace_chars(text: &mut String, range: std::ops::Range<usize>, with: &str) {
    let byte = |i: usize| text.char_indices().nth(i).map(|(b, _)| b).unwrap_or(text.len());
    let (a, b) = (byte(range.start), byte(range.end));
    text.replace_range(a..b, with);
}

/// `n` emoji to react with at a click: those used last that this server has, then the usual ones. Each as it's
/// sent, its picture, and its name.
fn quick_emoji(st: &AppState, s: &ServerView, n: usize) -> Vec<(String, crate::emoji::EmojiRef, String)> {
    use crate::emoji::EmojiRef;
    let mut out: Vec<(String, EmojiRef, String)> = Vec::with_capacity(n);
    let usual = ["\u{1f44d}", "\u{2764}\u{fe0f}", "\u{1f602}", "\u{1f525}", "\u{1f389}"];
    for t in st.settings.recent_emoji.iter().map(String::as_str).chain(usual) {
        if out.len() == n {
            break;
        }
        let chars: Vec<char> = t.chars().collect();
        let Some((_, e)) = crate::emoji::match_at(&chars, 0) else { continue };
        let label = match &e {
            EmojiRef::Custom { id, .. } if !s.info.emojis.iter().any(|c| c.id == *id) => continue,
            EmojiRef::Custom { name, .. } => format!(":{name}:"),
            EmojiRef::Unicode(_) => crate::emoji::short_name(t).unwrap_or_else(|| t.to_string()),
        };
        if out.iter().all(|o| o.0 != t) {
            out.push((t.to_string(), e, label));
        }
    }
    out
}

/// A menu row with a checkbox (or, for one of several, a round radio mark) on its right, like
/// Discord's.
pub(crate) fn menu_check(ui: &mut egui::Ui, icon: Option<crate::menu::Icon>, label: &str, on: bool, radio: bool) -> egui::Response {
    // Room on the right for the box.
    let resp = match icon {
        Some(icon) => crate::menu::item_keys(ui, icon, label, "      "),
        None => ui.add(egui::Button::new(label).right_text("      ")),
    };
    let b = Rect::from_center_size(pos2(resp.rect.right() - 16.0, resp.rect.center().y), vec2(16.0, 16.0));
    let p = ui.painter();
    match (radio, on) {
        (false, true) => {
            p.rect_filled(b, crate::theme::r(4), theme::EMBER());
            icons::tick(p, b, Color32::WHITE);
        }
        (false, false) => {
            p.rect_stroke(b, crate::theme::r(4), Stroke::new(1.5f32, theme::MUTED()), egui::StrokeKind::Inside);
        }
        (true, on) => {
            p.circle_stroke(b.center(), 7.0, Stroke::new(1.5f32, if on { theme::EMBER() } else { theme::MUTED() }));
            if on {
                p.circle_filled(b.center(), 3.8, theme::EMBER());
            }
        }
    }
    resp
}

/// The paper plane at the right of the message box.
fn send_button(ui: &mut egui::Ui, ready: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), if ready { Sense::click() } else { Sense::hover() });
    if ready && resp.hovered() {
        ui.painter().rect_filled(rect, crate::theme::r(6), theme::ELEV2());
    }
    let color = if !ready {
        theme::DIM()
    } else if resp.hovered() {
        theme::EMBER2()
    } else {
        theme::EMBER()
    };
    icons::send(ui.painter(), rect.shrink(7.0), color);
    if ready {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Send message (Enter)")
    } else {
        resp.on_hover_text("Send message")
    }
}

/// An image waiting to be sent with a draft.
#[derive(Clone)]
pub struct Attached {
    pub name: String,
    pub bytes: std::sync::Arc<Vec<u8>>,
    /// Its name in `Images`, worked out from what's in it. (0.16.24: once. It was every time the
    /// window was laid out, all of it hashed and copied twice, which made typing under a big
    /// picture heavy.)
    key: String,
    /// A phone's photo that lies in its file, and is being stood up: it's here in its place, not shown till that's done, and goes as it is if it's sent before.
    turning: bool,
}

impl Attached {
    fn new(name: String, bytes: std::sync::Arc<Vec<u8>>, turning: bool) -> Attached {
        Attached { key: format!("draft:{}:{}", pyr_proto::release::sha256_hex(&bytes), bytes.len()), name, bytes, turning }
    }
}

/// A photo that was being stood up is, in the place it has had since it was chosen (see `images::take_stood`).
pub fn stands_up(attach: &mut std::collections::HashMap<(String, ChannelId), Vec<Attached>>, (draft, key, up): crate::images::Stood) {
    let Some(a) = attach.get_mut(&draft).and_then(|l| l.iter_mut().find(|a| a.turning && a.key == key)) else { return };
    *a = match up {
        Some((bytes, ext)) => Attached::new(crate::images::renamed(&a.name, ext), std::sync::Arc::new(bytes), false),
        None => Attached { turning: false, ..a.clone() },
    };
}

/// Add an image to a channel's draft, after checking it (up to `limit` bytes: see
/// `images::upload_limit`). A picture over it is made smaller to fit, and added when it's ready
/// (see `images::take_shrunk`), instead of being refused.
pub fn add_attachment(
    attach: &mut std::collections::HashMap<(String, ChannelId), Vec<Attached>>,
    draft: &(String, ChannelId),
    name: String,
    bytes: Vec<u8>,
    limit: u64,
    ctx: &egui::Context,
    acts: &mut Vec<Act>,
) {
    if attach.get(draft).is_some_and(|l| l.len() >= pyr_proto::control::MAX_ATTACHMENTS_PER_MESSAGE) {
        acts.push(Act::Refused("You can send up to 10 images at a time.".into()));
        return;
    }
    if crate::images::can_shrink(&bytes, limit) {
        acts.push(Act::Toast(format!("{name} is over {} MB: making it smaller to fit…", limit >> 20), false));
        crate::images::shrink_to_fit_async(draft.clone(), name, bytes, limit, ctx);
        return;
    }
    if let Err(e) = crate::images::check_attachment(&name, &bytes, limit) {
        // (A file that can't be sent: no bug.)
        acts.push(Act::Refused(e));
        return;
    }
    let new = Attached::new(name, std::sync::Arc::new(bytes), false);
    // (A phone's photo that lies in its file: standing it up takes a third of a second.)
    let turning = crate::images::lies(&new.bytes);
    if turning {
        crate::images::stand_up_async(draft.clone(), new.key.clone(), new.bytes.clone(), limit, ctx);
    }
    attach.entry(draft.clone()).or_default().push(Attached { turning, ..new });
}

/// What's on the clipboard, attached: files copied (a GIF copied in File Explorer stays
/// moving), or else a picture (pasted as a PNG).
fn paste_files(app: &mut PyrApp, draft: &(String, ChannelId), limit: u64, ctx: &egui::Context, acts: &mut Vec<Act>) {
    let files = crate::images::clipboard_files();
    if files.is_empty() {
        if let Some(png) = crate::images::clipboard_png() {
            add_attachment(&mut app.ui.attach, draft, "pasted-image.png".into(), png, limit, ctx, acts);
        }
        return;
    }
    for (name, bytes) in files {
        add_attachment(&mut app.ui.attach, draft, name, bytes, limit, ctx, acts);
    }
}

/// Whether V was let go of this frame without its press having been seen: egui keeps a paste's
/// press (Ctrl+V) to itself, text or not, so it was one. (0.16.18: on Wayland the keys can't be
/// asked of the desktop, as `paste_keys_down` asks X, which sees only its own windows' keys, so a
/// picture copied there never pasted. Prog, on Omarchy: "I have trouble both pasting an image in
/// here".)
///
/// (0.17.3) Only with Ctrl (or Cmd) held then, or a moment before: a V typed somewhere else, a box that has just closed or another
/// program, and let go of here is nobody's paste. (Every frame, whether what it says is used or not.)
pub(crate) fn paste_swallowed(ctx: &egui::Context, v: &mut VKey) -> bool {
    const MOMENT: f64 = 1.0;
    ctx.input(|i| {
        if i.modifiers.command {
            v.till = i.time + MOMENT;
        }
        let mut swallowed = false;
        for e in &i.events {
            if let egui::Event::Key { key: egui::Key::V, pressed, modifiers, .. } = e {
                if *pressed {
                    v.seen = true;
                } else {
                    swallowed |= !std::mem::take(&mut v.seen) && (modifiers.command || i.time < v.till);
                }
            }
        }
        swallowed
    })
}

/// What's been seen of the V key and of Ctrl, for `paste_swallowed`.
#[derive(Default)]
pub struct VKey {
    /// It was pressed, and hasn't been let go of since.
    seen: bool,
    /// Ctrl was held a moment ago, still, until then (egui's time).
    till: f64,
}

/// V and Ctrl (or Cmd) are held right now.
pub(crate) fn paste_keys_down() -> bool {
    use device_query::Keycode;
    // (Linux, 0.16.7: through x11rb, never Xlib's; none held without an X server, where
    // `DeviceState::new` ended Pyr.)
    #[cfg(target_os = "linux")]
    let keys = pyr_engine::hotkey::x11keys::keys_now();
    #[cfg(not(target_os = "linux"))]
    let keys = {
        use device_query::{DeviceQuery, DeviceState};
        DeviceState::new().get_keys()
    };
    keys.contains(&Keycode::V)
}

/// Fit an image of `size` inside `r`, centred, keeping its shape.
pub fn fit_in(r: Rect, size: egui::Vec2) -> (Rect, Rect) {
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if size.x <= 0.0 || size.y <= 0.0 {
        return (r, uv);
    }
    let s = (r.width() / size.x).min(r.height() / size.y);
    (Rect::from_center_size(r.center(), size * s), uv)
}

/// What goes when a message is deleted, besides its words: its pictures and reactions, and
/// replies that will say it's gone.
fn goes_with_it(m: &Message, log: &ChannelLog) -> Option<String> {
    let pictures = m.attachments.len() + crate::giphy::gif_links(&m.content).len();
    let reactions: usize = m.reactions.iter().map(|r| r.users.len()).sum();
    let replies = log.messages.iter().filter(|x| x.reply_to == Some(m.id)).count();
    let mut parts = Vec::new();
    match pictures {
        0 => {}
        1 => parts.push("Its picture".to_string()),
        n => parts.push(format!("Its {n} pictures")),
    }
    match reactions {
        0 => {}
        1 => parts.push("1 reaction".to_string()),
        n => parts.push(format!("{n} reactions")),
    }
    let mut out = String::new();
    if !parts.is_empty() {
        let one = parts.len() == 1 && (pictures == 1 || reactions == 1);
        out = format!("{} {} with it.", parts.join(" and "), if one { "goes" } else { "go" });
    }
    if replies > 0 {
        if !out.is_empty() {
            out.push(' ');
        }
        out += &match replies {
            1 => "The reply to it will say it was deleted.".to_string(),
            n => format!("The {n} replies to it will say it was deleted."),
        };
    }
    (!out.is_empty()).then_some(out)
}

impl PyrApp {
    /// "Delete message": like Discord's, but the message shows as it is (pictures and all), it
    /// says what goes with it and, for someone else's, whose it is; Enter deletes, Escape keeps.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn delete_dialog(
        &mut self,
        ui: &mut egui::Ui,
        st: &AppState,
        key: &str,
        channel: ChannelId,
        id: MessageId,
        acts: &mut Vec<Act>,
        close: &mut bool,
    ) {
        crate::compact::dialog_width(ui, 460.0);
        // Gone already (deleted elsewhere, or the server's gone): nothing to ask.
        let Some((s, log, m)) = st.server(key).and_then(|s| s.logs.get(&channel).and_then(|l| l.find(id).map(|m| (s, l, m)))) else {
            *close = true;
            return;
        };
        let mine = m.author == st.my_uid;
        let place = if s.is_private(channel) {
            "this conversation".to_string()
        } else {
            s.channel(channel).map(|c| format!("#{}", c.name)).unwrap_or_else(|| "the channel".into())
        };
        crate::dialogs::title(ui, "Delete message");
        let ask = if mine {
            format!("Are you sure you want to delete this message? It goes for everyone in {place}.")
        } else {
            format!("This is {}'s message. Deleting it takes it away for everyone in {place}.", s.member_name(&m.author))
        };
        ui.label(RichText::new(ask).color(theme::MUTED()));
        ui.add_space(12.0);
        egui::Frame::new()
            .fill(theme::MAIN())
            .stroke(Stroke::new(1.0f32, theme::LINE()))
            .corner_radius(8)
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
                    self.message_preview(ui, st, s, log, m);
                });
            });
        if let Some(goes) = goes_with_it(m, log) {
            ui.add_space(8.0);
            ui.label(RichText::new(goes).size(12.5).color(theme::MUTED()));
        }
        ui.add_space(10.0);
        ui.label(RichText::new("TIP").font(theme::bold_font(11.0)).color(theme::ONLINE()));
        ui.label(RichText::new("Hold Shift when you click Delete to delete straight away, without this question.").size(12.5).color(theme::BODY()));
        ui.add_space(14.0);
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        ui.horizontal(|ui| {
            let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
            if ui.add(egui::Button::new("Cancel").min_size(vec2(w, 36.0))).clicked() {
                *close = true;
            }
            if ui.add(theme::danger_button("Delete").min_size(vec2(w, 36.0))).clicked() || enter {
                acts.push(Act::Delete { key: key.to_string(), id });
                *close = true;
            }
        });
    }

    /// A message as the chat shows it, for the delete question (clicking it does nothing).
    fn message_preview(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, log: &ChannelLog, m: &Message) {
        let key = s.key.clone();
        let name = s.member_name(&m.author);
        if let Some(rid) = m.reply_to {
            let text = match log.find(rid) {
                Some(r) => format!("Replying to {}: {}", s.member_name(&r.author), snippet(&r.content, 60)),
                None => "Replying to a message that was deleted or is older".to_string(),
            };
            ui.add(egui::Label::new(RichText::new(text).size(12.0).color(theme::DIM())).truncate());
            ui.add_space(4.0);
        }
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
            let face = self.face(ui.ctx(), s, &m.author);
            avatar(ui.painter(), r.center(), 20.0, &m.author, &name, false, theme::MAIN(), face);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width());
                ui.horizontal(|ui| {
                    let col = s.members.get(&m.author).map(|a| name_color(s, &m.author, a.role)).unwrap_or(theme::TEXT());
                    ui.label(RichText::new(&name).font(theme::bold_font(14.5)).color(col));
                    ui.label(RichText::new(when(m.created_at)).size(11.5).color(theme::DIM()));
                });
                if m.forward.is_some() {
                    crate::forward::forwarded_label(ui);
                }
                let gifs = crate::giphy::gif_links(&m.content);
                let only_gif = self.only_gif(&m.content, &gifs);
                let poll = crate::polls::of(&m.content);
                if let Some(poll) = &poll {
                    self.poll_card(ui, st, s, Some(m), poll, false, &mut Vec::new());
                } else if !m.content.is_empty() && !only_gif {
                    let ctx = ui.ctx().clone();
                    let names = mention_names(s);
                    markdown::show(ui, &m.content, theme::BODY(), &names, &mut |id| self.custom_emoji_tex(&ctx, &key, id));
                }
                for g in &gifs {
                    self.gif_embed_sized(ui, g, vec2(240.0, 160.0), None);
                }
                if m.edited_at.is_some() {
                    ui.label(RichText::new("(edited)").size(10.5).color(theme::DIM()));
                }
                if !m.attachments.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        for a in &m.attachments {
                            if a.parts > 0 {
                                // (Saved from the message itself.)
                                ui.label(RichText::new(format!("{} ({})", a.name, size_text(a.size))).size(13.0).color(theme::MUTED()));
                            } else {
                                self.attachment_sized(ui, s, a, vec2(240.0, 160.0), false, &[]);
                            }
                        }
                    });
                }
                lost_note(ui, m);
                let under: Vec<_> = m.reactions.iter().filter(|r| !poll.as_ref().is_some_and(|p| crate::polls::is_vote(&r.emoji, p))).collect();
                if !under.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for r in under {
                            let me_in = r.users.iter().any(|u| u == &st.my_uid);
                            let ctx = ui.ctx().clone();
                            let _ = crate::emoji_picker::reaction_pill(ui, &r.emoji, r.users.len(), me_in, &mut |id| {
                                self.custom_emoji_tex(&ctx, &key, id)
                            });
                        }
                    });
                }
            });
        });
    }

    /// An image or GIF in a message; click to see it full size. Pointed at, it has the
    /// favorite star in its corner, like a GIF from GIPHY or KLIPY: a favorite picture (a meme,
    /// say) is kept on this PC, in the GIF picker's Favorites, ready to send on any server.
    fn attachment(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, a: &Attachment, msg: MessageId, acts: &mut Vec<Act>) {
        if a.parts > 0 {
            // (0.16.25: a film plays where it is. One that can't is a file, and says why.)
            // (And so does a song.)
            let why = if a.expired {
                Some(None)
            } else if pyr_engine::clip::is_film(&a.name) {
                self.film_card(ui, st, s, a, acts).map(Some)
            } else if pyr_engine::songs::is_song(&a.name, a.size) {
                self.song_card(ui, st, s, a, acts).map(Some)
            } else if crate::studio::share::is_one(&a.name) {
                // (0.17.0: something from the Studio, to try.)
                self.try_card(ui, s, a, false, acts);
                None
            } else {
                Some(None)
            };
            if let Some(why) = why {
                dm_file_card(ui, s, a, acts, why.as_deref());
            }
            return;
        }
        let starred = self.attachment_sized(ui, s, a, vec2(400.0, 300.0), true, &st.settings.gif_favorites);
        // Right-clicked: its message's menu, about this picture.
        if self.ui.menu_picture.as_ref().is_some_and(|(id, fresh)| *fresh && *id == a.id) {
            self.ui.menu_picture = Some((a.id.clone(), false));
            self.ui.sel.open_menu(ui.ctx(), None, msg);
        }
        let Some((url, bytes)) = starred else { return };
        match st.settings.gif_favorites.iter().find(|f| f.url == url) {
            // Starred again: out it goes.
            Some(f) => self.toggle_gif_favorite(st, f.clone(), acts),
            None => match crate::giphy::favorite_picture(&bytes, &a.name, Some((a.width, a.height))) {
                Ok(f) => self.toggle_gif_favorite(st, f, acts),
                Err(e) => acts.push(Act::Toast(e, true)),
            },
        }
    }

    /// An image or GIF at most `max` big; `open`: clicking shows it full size, and pointing at
    /// it shows the favorite star (filled when it's one of `favs`). Returns the picture's
    /// favorite link and what's in it when its star was clicked.
    fn attachment_sized(
        &mut self,
        ui: &mut egui::Ui,
        s: &ServerView,
        a: &Attachment,
        max: egui::Vec2,
        open: bool,
        favs: &[crate::giphy::GifFavorite],
    ) -> Option<(String, std::sync::Arc<Vec<u8>>)> {
        let mut starred = None;
        let (w, h) = if a.width > 0 && a.height > 0 { (a.width as f32, a.height as f32) } else { (320.0, 200.0) };
        let max = vec2(max.x.min(ui.available_width().max(120.0)), max.y);
        // Small images keep their size; big ones shrink to fit. Tiny ones get a minimum.
        let scale = (max.x / w).min(max.y / h).min(1.0);
        let size = vec2((w * scale).max(48.0), (h * scale).max(48.0));
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        // Far from the screen: just its space. It's fetched when it comes near, so opening a
        // conversation doesn't load every picture in it at once.
        if self.ui.load_rect.is_some_and(|r| !r.intersects(rect)) && !self.images.has(&a.id) {
            ui.painter().rect_filled(rect, crate::theme::r(6), theme::ELEV());
            return None;
        }
        let state = self.engine.file(&s.key, &a.id);
        let bytes = match &state {
            pyr_engine::files::FileState::Ready(b) => Some(b.clone()),
            _ => None,
        };
        let t = ui.input(|i| i.time);
        // Moving pictures play by Settings → Appearance: always, while pointed at, or never;
        // and only while Pyr's window is in front.
        let pointed = ui.rect_contains_pointer(rect);
        let plays = self.ui.anim_on
            && match self.ui.play_gifs.as_str() {
                "never" => false,
                "hover" => pointed,
                _ => true,
            };
        let tex = self.images.get(ui.ctx(), &a.id, bytes.clone(), crate::images::side_for(size.max_elem(), ui.ctx().pixels_per_point()));
        let moving = tex.frame_count() > 1;
        match (tex.frame(if plays { self.ui.anim_clock } else { 0.0 }), &state) {
            (Some((id, isize)), _) => {
                let (fit, uv) = fit_in(rect, isize);
                ui.painter().add(
                    egui::epaint::RectShape::filled(fit, crate::theme::r(6), Color32::WHITE).with_texture(id, uv),
                );
                // Waiting to be played: say it moves.
                if moving && !plays {
                    gif_badge(ui.painter(), fit);
                }
                // The favorite star while it's pointed at (its link is worked out from what's
                // in it, once).
                if let (true, Some(b)) = (open && ui.rect_contains_pointer(fit), &bytes) {
                    let k = (s.key.clone(), a.id.clone());
                    let url = match self.ui.picture_favs.get(&k) {
                        Some(u) => u.clone(),
                        None => {
                            let u = b.bytes().map(|b| crate::giphy::picture_favorite_link(&b)).unwrap_or_default();
                            self.ui.picture_favs.insert(k, u.clone());
                            u
                        }
                    };
                    if !url.is_empty() && gif_star(ui, fit, ("picture-star", &a.id), crate::giphy::is_favorite(favs, &url)) {
                        starred = b.bytes().map(|b| (url, b));
                    }
                }
            }
            (None, pyr_engine::files::FileState::Failed(e)) => {
                ui.painter().rect_filled(rect, crate::theme::r(6), theme::ELEV());
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Image unavailable", theme::font(12.0), theme::DIM());
                let _ = e;
            }
            _ => {
                ui.painter().rect_filled(rect, crate::theme::r(6), theme::ELEV());
                let c = rect.center();
                let a0 = t as f32 * 4.0;
                ui.painter().add(egui::Shape::line(
                    (0..12).map(|i| c + 9.0 * egui::Vec2::angled(a0 + i as f32 * 0.4)).collect(),
                    Stroke::new(2.5f32, theme::DIM()),
                ));
                ui.ctx().request_repaint_after(Duration::from_millis(50));
            }
        }
        let resp = resp.on_hover_text(format!("{}  ·  {}", a.name, human_size(a.size)));
        if open && resp.secondary_clicked() {
            self.ui.menu_picture = Some((a.id.clone(), true));
        }
        if open && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if open && resp.clicked() && starred.is_none() {
            self.ui.viewer = Some((s.key.clone(), a.clone()));
            self.ui.viewer_play = ViewerPlay::default();
        }
        starred
    }

    /// The full-size image viewer (click outside or press Esc to close).
    pub fn viewer(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        let Some((key, a)) = self.ui.viewer.clone() else { return };
        // Who keeps the server's GIFs can make this one of them.
        let gifs_of = st.server(&key).filter(|s| crate::server_gifs::can_manage(s)).map(|s| s.name.clone());
        let mut close = crate::esc::pressed(ctx);
        let state = self.engine.file(&key, &a.id);
        let bytes = match &state {
            pyr_engine::files::FileState::Ready(b) => Some(b.clone()),
            _ => None,
        };
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::new("image-viewer")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, backdrop) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_black_alpha(215));
            let area = r.shrink2(vec2(r.width() * 0.05, 70.0)).translate(vec2(0.0, -10.0));
            let now = ui.input(|i| i.time);
            // (A moving one apart from its place in the chat behind this, which goes on at its own.)
            let moves = bytes.as_ref().is_some_and(|b| self.ui.picture_moves(&a.id, b));
            let id = if moves { format!("{}, looked at", a.id) } else { a.id.clone() };
            let tex = self.images.get(ui.ctx(), &id, bytes.clone(), crate::images::full_side());
            let mut img_rect = Rect::NOTHING;
            // A moving picture plays here whatever Settings say, at the speed picked, and can
            // be paused and stepped through a frame at a time.
            let n = tex.frame_count();
            let vp = &mut self.ui.viewer_play;
            if let (Some(last), false) = (vp.last, vp.paused) {
                vp.pos += (now - last) * vp.speed as f64;
            }
            vp.last = Some(now);
            let shown = if n > 1 { tex.index_at(vp.pos) } else { 0 };
            if let Some((id, size, delay)) = tex.frame_at(shown) {
                // Up to its real size, never stretched beyond it.
                let s = (area.width() / size.x).min(area.height() / size.y).min(1.0);
                img_rect = Rect::from_center_size(area.center(), size * s);
                ui.painter().image(id, img_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                if n > 1 && !vp.paused {
                    ui.ctx().request_repaint_after((delay / 2).min(Duration::from_millis(40)).max(Duration::from_millis(10)));
                }
            } else {
                ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, "Loading…", theme::font(15.0), theme::MUTED());
            }
            // Right-clicked: copy it or save it.
            if let (Some(b), true) = (&bytes, img_rect.is_positive()) {
                ui.interact(img_rect, egui::Id::new("viewer-picture"), Sense::click()).context_menu(|ui| {
                    crate::menu::style(ui);
                    if crate::menu::item(ui, icons::copy, "Copy picture").clicked() {
                        acts.extend(b.bytes().map(|bytes| Act::CopyPicture { name: a.name.clone(), bytes }));
                        ui.close();
                    }
                    if crate::menu::item(ui, |p, r, c| crate::icons::download(p, r, c, 0.0), "Save picture as…").clicked() {
                        acts.extend(b.bytes().map(|bytes| Act::SaveImage { name: a.name.clone(), bytes }));
                        ui.close();
                    }
                });
            }
            if n > 1 {
                // Where each frame starts, to step to it.
                let starts: Vec<f64> = (0..n)
                    .scan(0.0f64, |at, i| {
                        let here = *at;
                        *at += tex.shows(i).as_secs_f64();
                        Some(here)
                    })
                    .collect();
                // (A narrow window has room for it without how fast it plays.)
                let wide = r.width() >= 440.0;
                let bar = Rect::from_center_size(pos2(r.center().x, r.bottom() - 84.0), vec2(if wide { 420.0 } else { 236.0 }, 36.0));
                ui.painter().rect_filled(bar, crate::theme::r(10), Color32::from_black_alpha(170));
                let mut row = ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(10.0, 4.0))).layout(Layout::left_to_right(Align::Center)));
                // (The keys are the viewer's: they don't reach the message box under it.)
                let (step_back, toggle, step_on) = ui.input_mut(|i| {
                    (i.consume_key(Modifiers::NONE, Key::ArrowLeft), i.consume_key(Modifiers::NONE, Key::Space), i.consume_key(Modifiers::NONE, Key::ArrowRight))
                });
                let mut go_to: Option<usize> = None;
                if row.button("⏮").on_hover_text("A frame back (←)").clicked() || step_back {
                    go_to = Some((shown + n - 1) % n);
                }
                let label = if vp.paused { "▶" } else { "⏸" };
                if row.button(label).on_hover_text(if vp.paused { "Play (Space)" } else { "Pause (Space)" }).clicked() || toggle {
                    vp.paused = !vp.paused;
                }
                if row.button("⏭").on_hover_text("A frame on (→)").clicked() || step_on {
                    go_to = Some((shown + 1) % n);
                }
                if let Some(i) = go_to {
                    vp.paused = true;
                    vp.pos = starts[i] + 0.0005;
                }
                row.add_space(8.0);
                for sp in [0.25f32, 0.5, 1.0, 2.0].into_iter().filter(|_| wide) {
                    let text = if sp == 1.0 { "1×".to_string() } else { format!("{sp}×") };
                    if row.add(egui::Button::selectable(vp.speed == sp, text)).on_hover_text("How fast it plays").clicked() {
                        vp.speed = sp;
                    }
                }
                row.add_space(8.0);
                row.label(RichText::new(format!("{} / {n}", shown + 1)).font(theme::mono(12.0)).color(theme::MUTED()));
            }
            // Name, size, Save and Close along the bottom.
            let bar = Rect::from_min_max(pos2(r.left(), r.bottom() - 56.0), r.max);
            let narrow = r.width() < 700.0;
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(if narrow { 10.0 } else { 24.0 }, 10.0))).layout(Layout::left_to_right(Align::Center)));
            let about = format!("{} · {}×{}", human_size(a.size), a.width, a.height);
            // (In a narrow window the buttons take all of the bottom: what it is goes along the top.)
            if !narrow {
                child.label(RichText::new(&a.name).font(theme::bold_font(14.0)).color(theme::TEXT()));
                child.label(RichText::new(about).size(12.5).color(theme::MUTED()));
            } else {
                let p = ui.painter();
                let (at, room) = (r.left_top() + vec2(14.0, crate::titlebar::HEIGHT + 18.0), Some(r.width() - 28.0));
                crate::emoji::paint_text(p, at, egui::Align2::LEFT_CENTER, &a.name, theme::bold_font(14.0), theme::TEXT(), room);
                crate::emoji::paint_text(p, at + vec2(0.0, 17.0), egui::Align2::LEFT_CENTER, &about, theme::font(12.0), theme::MUTED(), room);
            }
            child.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    close = true;
                }
                if let Some(b) = &bytes {
                    if ui.button("Save as…").clicked() {
                        acts.extend(b.bytes().map(|bytes| Act::SaveImage { name: a.name.clone(), bytes }));
                    }
                    if ui.button("Copy").on_hover_text("Copy the picture, to paste anywhere").clicked() {
                        acts.extend(b.bytes().map(|bytes| Act::CopyPicture { name: a.name.clone(), bytes }));
                    }
                    if let Some(server) = &gifs_of {
                        if ui.button(if narrow { "Add to GIFs" } else { "Add to the server's GIFs" }).on_hover_text(format!("For everyone on {server} to send from the GIF picker")).clicked() {
                            acts.extend(b.bytes().map(|b| Act::AddServerGif { key: key.clone(), name: crate::server_gifs::name_from(&a.name), bytes: b.to_vec() }));
                        }
                    }
                }
            });
            if backdrop.clicked() && !img_rect.contains(ui.input(|i| i.pointer.interact_pos()).unwrap_or_default()) && !bar.contains(ui.input(|i| i.pointer.interact_pos()).unwrap_or_default()) {
                close = true;
            }
        });
        if close {
            self.ui.viewer = None;
        }
    }
}

/// A moving picture in the viewer: paused or playing, where in its loop (seconds) and how
/// fast.
pub struct ViewerPlay {
    pub paused: bool,
    pub pos: f64,
    pub speed: f32,
    pub last: Option<f64>,
}

impl Default for ViewerPlay {
    fn default() -> Self {
        ViewerPlay { paused: false, pos: 0.0, speed: 1.0, last: None }
    }
}

/// "GIF" in the corner of a moving picture that isn't playing (pointing at it plays it, or
/// it's set not to).
pub(crate) fn gif_badge(p: &egui::Painter, r: Rect) {
    let b = Rect::from_min_size(r.left_top() + vec2(6.0, 6.0), vec2(30.0, 17.0));
    p.rect_filled(b, crate::theme::r(4), Color32::from_black_alpha(170));
    p.text(b.center(), egui::Align2::CENTER_CENTER, "GIF", theme::bold_font(10.5), Color32::WHITE);
}

pub fn human_size(n: u64) -> String {
    if n >= 1 << 20 {
        format!("{:.1} MB", n as f64 / (1 << 20) as f64)
    } else {
        format!("{} KB", (n / 1024).max(1))
    }
}

/// A press this frame that's outside a pop-up (`area`: what showing its `Area` gave back) and
/// outside what opens it (`opener`), by where the pop-up really is. Not by the area's own
/// `contains_pointer`: egui notes an `Area` that's given a place and kept inside the window at
/// the place it was given, not where it ended up, so a press on the part that was moved in
/// counted as outside. (Blue, Nov 19: for a message low in the window the reactions' picker is
/// moved up to fit, and pressing one of the emoji in its top, the server's own among them,
/// closed it instead of reacting.)
fn pressed_outside(ui: &egui::Ui, area: &egui::Response, opener: Rect) -> bool {
    ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.rect.contains(p) && !opener.contains(p)))
}

/// Where to ask egui for a pop-up (the `Area` `id`, its `pivot` corner at `at`) so that it's
/// inside the window as it is: `at`, moved by as much as the pop-up would stick out at the size
/// it had last frame (the first time it shows there's none: `at` itself, and egui moves it in).
/// Asked for where it ends up, egui's note of it is right (see `pressed_outside`), so what's
/// under the part that would have been moved in can't be pointed at or pressed through it.
fn kept_inside(ctx: &egui::Context, id: egui::Id, pivot: egui::Align2, at: egui::Pos2) -> egui::Pos2 {
    let Some(size) = ctx.memory(|m| m.area_rect(id)).map(|r| r.size()) else { return at };
    let (within, rect) = (ctx.content_rect(), pivot.anchor_size(at, size));
    // (As egui does it: inside, unless it's bigger than the window.)
    let over = ((size.x - within.width()).max(0.0), (size.y - within.height()).max(0.0));
    let x = rect.left().min(within.right() + over.0 - size.x).max(within.left() - over.0);
    let y = rect.top().min(within.bottom() + over.1 - size.y).max(within.top() - over.1);
    at + (pos2(x, y) - rect.min)
}

/// Discord's red "NEW" line: where the messages you hadn't seen start.
/// How many have come to a conversation that weren't seen: those from its "NEW" line on, but mine and those of people I've blocked. (None once they've been read, though the line's
/// still there.)
fn came_since(s: &ServerView, log: &ChannelLog, me: &str, blocked: &std::collections::HashSet<String>) -> usize {
    let channel = log.messages.last().map_or(0, |m| m.channel_id);
    if !s.unread.contains(&channel) {
        return 0;
    }
    let Some(since) = s.new_since.get(&channel) else { return 0 };
    log.messages.iter().rev().take_while(|m| m.id >= *since).filter(|m| m.author != me && !blocked.contains(&m.author)).count()
}

/// "2 new messages", at the bottom of the conversation's part of the window. Whether it's been clicked.
fn new_below(ui: &egui::Ui, panel: Rect, n: usize) -> bool {
    let id = ui.id().with("new below");
    let up = ui.ctx().animate_bool_with_time(id, n > 0, 0.18);
    if n == 0 {
        return false;
    }
    let words = crate::trail::words(crate::trail::For::All, n as u32);
    let ink = theme::on_ember();
    let words = ui.painter().layout_no_wrap(words, theme::bold_font(13.0), ink);
    let size = vec2(words.size().x + 46.0, 30.0);
    let r = Rect::from_center_size(pos2(panel.center().x, panel.bottom() - 27.0 + 10.0 * (1.0 - up)), size);
    let resp = ui.interact(r, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter().clone().with_clip_rect(panel);
    let round = egui::CornerRadius::same(15);
    p.add(egui::Shadow { offset: [0, 3], blur: 14, spread: 0, color: Color32::from_black_alpha((110.0 * up) as u8) }.as_shape(r, round));
    let fill = if resp.is_pointer_button_down_on() { theme::EMBER().lerp_to_gamma(Color32::BLACK, 0.12) } else if resp.hovered() { theme::EMBER().lerp_to_gamma(Color32::WHITE, 0.12) } else { theme::EMBER() };
    p.rect_filled(r, round, fill.gamma_multiply(up));
    p.galley_with_override_text_color(pos2(r.left() + 15.0, r.center().y - words.size().y / 2.0), words, ink.gamma_multiply(up));
    // An arrow down.
    let (c, line) = (pos2(r.right() - 19.0, r.center().y), Stroke::new(2.0f32, ink.gamma_multiply(up)));
    p.line_segment([c - vec2(0.0, 5.0), c + vec2(0.0, 5.0)], line);
    p.line_segment([c + vec2(-4.0, 1.0), c + vec2(0.0, 5.0)], line);
    p.line_segment([c + vec2(4.0, 1.0), c + vec2(0.0, 5.0)], line);
    resp.clicked()
}

fn new_divider(ui: &mut egui::Ui) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
    let c = r.center();
    let galley = ui.painter().layout_no_wrap("NEW".to_string(), theme::bold_font(10.0), Color32::WHITE);
    let tag = Rect::from_min_size(pos2(r.right() - 16.0 - galley.size().x - 10.0, c.y - 7.0), vec2(galley.size().x + 10.0, 14.0));
    ui.painter().line_segment([pos2(r.left() + 16.0, c.y), pos2(tag.left(), c.y)], Stroke::new(1.0f32, theme::LIVE()));
    // A notch pointing at the line, then the tag.
    ui.painter().add(egui::Shape::convex_polygon(
        vec![pos2(tag.left() - 5.0, c.y), pos2(tag.left() + 1.0, tag.top()), pos2(tag.left() + 1.0, tag.bottom())],
        theme::LIVE(),
        Stroke::NONE,
    ));
    ui.painter().rect_filled(tag, crate::theme::r(3), theme::LIVE());
    ui.painter().galley(tag.center() - galley.size() / 2.0, galley, Color32::WHITE);
}

fn day_divider(ui: &mut egui::Ui, label: &str) {
    ui.add_space(12.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    let tw = ui.fonts_mut(|f| f.layout_no_wrap(label.to_string(), theme::bold_font(11.5), Color32::WHITE).size().x);
    let c = r.center();
    ui.painter().line_segment([pos2(r.left() + 16.0, c.y), pos2(c.x - tw / 2.0 - 8.0, c.y)], Stroke::new(1.0f32, theme::LINE()));
    ui.painter().line_segment([pos2(c.x + tw / 2.0 + 8.0, c.y), pos2(r.right() - 16.0, c.y)], Stroke::new(1.0f32, theme::LINE()));
    ui.painter().text(c, egui::Align2::CENTER_CENTER, label, theme::bold_font(11.5), theme::DIM());
}

/// Everything an @mention can name here (lowercase): people, roles, everyone and here.
pub fn mention_names(s: &ServerView) -> Vec<String> {
    let mut v: Vec<String> = s.members.keys().map(|u| s.member_name(u).to_lowercase()).collect();
    v.extend(s.roles.iter().map(|r| r.name.to_lowercase()));
    v.push("everyone".into());
    v.push("here".into());
    v
}

pub(crate) fn s_of<'a>(st: &'a AppState, key: &str) -> &'a ServerView {
    static EMPTY: std::sync::OnceLock<ServerView> = std::sync::OnceLock::new();
    st.server(key).unwrap_or_else(|| EMPTY.get_or_init(|| ServerView::new(String::new(), String::new(), String::new())))
}

/// One choice in the @ list under the composer.
pub struct Suggestion {
    /// What goes into the message after the @.
    pub insert: String,
    pub label: String,
    pub detail: String,
    pub color: Color32,
    pub uid: Option<String>,
    /// For emoji suggestions: the picture.
    pub emoji: Option<crate::emoji::EmojiRef>,
}

/// The "@partial" being typed at the end of the message, if any: (byte offset of the @, the
/// partial text).
fn mention_token(draft: &str) -> Option<(usize, String)> {
    let at = draft.rfind('@')?;
    if draft[..at].chars().next_back().map(|c| !c.is_whitespace()).unwrap_or(false) {
        return None;
    }
    let partial = &draft[at + 1..];
    if partial.contains('\n') || partial.chars().count() > 32 || partial.ends_with("  ") {
        return None;
    }
    Some((at, partial.to_lowercase()))
}

/// People, roles and @everyone/@here matching what's typed after the @.
pub fn mention_suggestions(s: &ServerView, draft: &str) -> Vec<Suggestion> {
    let Some((_, partial)) = mention_token(draft) else { return Vec::new() };
    let mut out = Vec::new();
    let mut members: Vec<_> = s.members.values().collect();
    members.sort_by(|a, b| b.online.cmp(&a.online).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    for m in members {
        let name = s.member_name(&m.user_id);
        if name.to_lowercase().starts_with(&partial) {
            out.push(Suggestion {
                insert: name.clone(),
                label: name,
                detail: match (m.online, m.idle) {
                    (true, _) if m.afk => "AFK".into(),
                    (true, false) => "online".into(),
                    (true, true) => "idle".into(),
                    _ => String::new(),
                },
                color: name_color(s, &m.user_id, m.role),
                uid: Some(m.user_id.clone()),
                emoji: None,
            });
        }
    }
    for r in &s.roles {
        if r.name.to_lowercase().starts_with(&partial) {
            let color = if r.color != 0 { crate::app::rgb(r.color) } else { theme::TEXT() };
            out.push(Suggestion { insert: r.name.clone(), label: format!("@{}", r.name), detail: "role".into(), color, uid: None, emoji: None });
        }
    }
    if s.can(perm::MENTION_EVERYONE) {
        for (word, what) in [("everyone", "everyone in the server"), ("here", "everyone online")] {
            if word.starts_with(&partial) {
                out.push(Suggestion { insert: word.into(), label: format!("@{word}"), detail: what.into(), color: theme::GLOW(), uid: None, emoji: None });
            }
        }
    }
    // A finished mention ("@Bob " or exactly "@Bob" already picked) needs no list.
    if out.len() == 1 && out[0].insert.to_lowercase() == partial {
        out.clear();
    }
    out.truncate(8);
    out
}

/// Puts the chosen name in place of the "@partial" being typed.
pub fn complete_mention(draft: &mut String, insert: &str) {
    if let Some((at, _)) = mention_token(draft) {
        draft.truncate(at);
        draft.push('@');
        draft.push_str(insert);
        draft.push(' ');
    }
}

/// "/giphy" or "/giphy cats" (or "/gif cats") in the box: a GIF search, and its words. A bare
/// "/gif" isn't one yet, since it may be the start of "/giphy".
pub fn giphy_query(draft: &str) -> Option<String> {
    let rest = draft.strip_prefix("/giphy").or_else(|| draft.strip_prefix("/gif").filter(|r| r.starts_with(' ')))?;
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    Some(rest.trim().to_string())
}

/// A GIF search typed in the box: its words, and where to search ("/giphy" GIPHY, "/klipy"
/// KLIPY, "/gif" wherever the picker was last).
/// `/prop` (and what's typed after it: the question, then the outcomes after `|`).
pub fn prop_query(draft: &str) -> Option<(String, Vec<String>)> {
    let rest = draft.strip_prefix("/prop")?;
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some(pyr_poker::props::parse_command(rest.trim()))
}

pub fn gif_query(draft: &str) -> Option<(String, Option<crate::giphy::Provider>)> {
    use crate::giphy::Provider;
    if let Some(rest) = draft.strip_prefix("/klipy") {
        return (rest.is_empty() || rest.starts_with(' ')).then(|| (rest.trim().to_string(), Some(Provider::Klipy)));
    }
    let q = giphy_query(draft)?;
    Some((q, draft.starts_with("/giphy").then_some(Provider::Giphy)))
}

/// The ":partial" shortcode being typed at the end of the message: (byte offset of the
/// colon, the partial text).
fn emoji_token(draft: &str) -> Option<(usize, String)> {
    let colon = draft.rfind(':')?;
    if draft[..colon].chars().next_back().map(|c| !c.is_whitespace()).unwrap_or(false) {
        return None;
    }
    let partial = &draft[colon + 1..];
    if partial.chars().count() < 2 || partial.len() > 32 || !partial.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-')) {
        return None;
    }
    Some((colon, partial.to_lowercase()))
}

/// Emoji whose shortcode starts with (or contains) the ":partial" being typed.
pub fn emoji_suggestions(s: &ServerView, draft: &str, tone: u8) -> Vec<Suggestion> {
    let Some((_, partial)) = emoji_token(draft) else { return Vec::new() };
    let mut out = Vec::new();
    for c in &s.info.emojis {
        if c.name.to_lowercase().contains(&partial) {
            out.push(Suggestion {
                insert: crate::emoji_picker::custom_text(&c.name, &c.id, c.animated),
                label: format!(":{}:", c.name),
                detail: String::new(),
                color: theme::TEXT(),
                uid: None,
                emoji: Some(crate::emoji::EmojiRef::Custom { name: c.name.clone(), id: c.id.clone(), animated: c.animated }),
            });
        }
    }
    let mut scored: Vec<(u8, usize, Suggestion)> = Vec::new();
    for g in &crate::emoji::data().groups {
        for it in &g.items {
            let Some((rank, sc)) = it
                .s
                .iter()
                .filter_map(|sc| if sc.starts_with(&partial) { Some((0, sc)) } else if sc.contains(&partial) { Some((1, sc)) } else { None })
                .min_by_key(|x| (x.0, x.1.len()))
            else {
                continue;
            };
            let (text, _) = it.toned(tone);
            let Some(cell) = crate::emoji::cell_of(text) else { continue };
            scored.push((
                rank,
                sc.len(),
                Suggestion {
                    insert: text.to_string(),
                    label: format!(":{sc}:"),
                    detail: String::new(),
                    color: theme::TEXT(),
                    uid: None,
                    emoji: Some(crate::emoji::EmojiRef::Unicode(cell)),
                },
            ));
        }
    }
    scored.sort_by_key(|x| (x.0, x.1));
    out.extend(scored.into_iter().map(|x| x.2));
    out.truncate(8);
    out
}

/// Puts the chosen emoji in place of the ":partial" being typed.
pub fn complete_emoji(draft: &mut String, insert: &str) {
    if let Some((colon, _)) = emoji_token(draft) {
        draft.truncate(colon);
        draft.push_str(insert);
        draft.push(' ');
    }
}

/// Turns finished ":shortcodes:" (the server's own emoji too) into emoji when sending,
/// leaving code alone.
pub fn expand_shortcodes(s: &ServerView, text: &str, tone: u8) -> String {
    if !text.contains(':') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut in_code = false;
    let mut rest = text;
    while let Some(i) = rest.find([':', '`']) {
        let (before, after) = rest.split_at(i);
        out.push_str(before);
        if after.starts_with('`') {
            in_code = !in_code;
            out.push('`');
            rest = &after[1..];
            continue;
        }
        // after starts with ':'
        let body = &after[1..];
        let end = body.find(':');
        let word = end.map(|e| &body[..e]).filter(|w| !w.is_empty() && w.len() <= 32 && w.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-')));
        let (Some(w), false) = (word, in_code) else {
            out.push(':');
            rest = body;
            continue;
        };
        // Part of a custom emoji already written out (<:name:id>)? Leave it.
        if out.ends_with('<') || out.ends_with("<a") {
            out.push(':');
            rest = body;
            continue;
        }
        let custom = s.info.emojis.iter().find(|c| c.name == w);
        let uni = crate::emoji::data().by_short.get(&w.to_lowercase()).map(|(g, i)| &crate::emoji::data().groups[*g].items[*i]);
        match (custom, uni) {
            (Some(c), _) => out.push_str(&crate::emoji_picker::custom_text(&c.name, &c.id, c.animated)),
            (None, Some(it)) => out.push_str(it.toned(tone).0),
            _ => {
                out.push(':');
                rest = body;
                continue;
            }
        }
        rest = &body[w.len() + 1..];
    }
    out.push_str(rest);
    out
}

/// The message box's text layout: plain text, with room left for color emoji.
pub(crate) fn composer_job(text: &str, wrap: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap;
    let plain = egui::text::TextFormat::simple(theme::font(14.5), theme::TEXT());
    let (lead, rest) = crate::emoji::formats(14.5 * crate::emoji::SCALE);
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    for (start, n, _) in crate::emoji::find_all(text) {
        if start > i {
            job.append(&chars[i..start].iter().collect::<String>(), 0.0, plain.clone());
        }
        job.append(&chars[start].to_string(), 0.0, lead.clone());
        if n > 1 {
            job.append(&chars[start + 1..start + n].iter().collect::<String>(), 0.0, rest.clone());
        }
        i = start + n;
    }
    if i < chars.len() || chars.is_empty() {
        job.append(&chars[i..].iter().collect::<String>(), 0.0, plain);
    }
    job
}

/// The favorite star in a GIF's top corner, like Discord's: gold, outlined, or filled when it's
/// a favorite already. Returns whether it was clicked.
fn gif_star(ui: &mut egui::Ui, r: Rect, id: impl std::hash::Hash, fav: bool) -> bool {
    let sr = Rect::from_min_size(pos2(r.right() - 32.0, r.top() + 6.0), vec2(26.0, 26.0));
    let resp = ui.interact(sr, ui.id().with(id), Sense::click());
    let lit = resp.hovered();
    ui.painter().rect_filled(sr, crate::theme::r(7), if lit { theme::ELEV2() } else { Color32::from_black_alpha(150) });
    icons::star(ui.painter(), sr.shrink(if lit { 4.5 } else { 5.5 }), theme::GLOW(), fav);
    resp.on_hover_text(if fav { "Remove from favorites" } else { "Add to favorites" }).clicked()
}

impl PyrApp {
    /// A GIF from GIPHY or KLIPY in a message, playing. Pointed at, it has a star in its corner
    /// that keeps it in your favorites (the GIF picker's first tab), like Discord's.
    /// Right-clicked, it has its message's menu (with Copy link and the favorite item).
    fn gif_embed(&mut self, ui: &mut egui::Ui, st: &AppState, url: &str, msg: MessageId, acts: &mut Vec<Act>) {
        let fav = crate::giphy::is_favorite(&st.settings.gif_favorites, url);
        let (starred, menu) = self.gif_embed_sized(ui, url, vec2(320.0, 240.0), Some(fav));
        if starred {
            let shown = self.ui.gif_sizes.get(url);
            self.toggle_gif_favorite(st, crate::giphy::favorite_from_link(url, shown), acts);
        }
        if menu {
            self.ui.sel.open_menu(ui.ctx(), Some(url.to_string()), msg);
        }
    }

    /// Adds a GIF to your favorites, or takes it out if it's there.
    pub(crate) fn toggle_gif_favorite(&mut self, st: &AppState, fav: crate::giphy::GifFavorite, acts: &mut Vec<Act>) {
        let removing = crate::giphy::is_favorite(&st.settings.gif_favorites, &fav.url);
        match crate::giphy::toggle_favorite(&st.settings.gif_favorites, fav.clone()) {
            Ok(v) => {
                // (A kept picture taken out: its copy goes too.)
                if removing {
                    crate::giphy::forget_picture(&fav);
                }
                acts.push(Act::Settings(pyr_engine::config::Settings { gif_favorites: v, ..st.settings.clone() }));
            }
            Err(e) => {
                if !removing && !fav.file.is_empty() {
                    crate::giphy::forget_picture(&fav);
                }
                acts.push(Act::Toast(e, false));
            }
        }
    }

    /// Whether a GIF in a message can't be shown (it didn't download, or isn't a picture): like
    /// Discord, its message then shows the link as text, so a message that's only a GIF isn't
    /// left empty.
    fn gif_failed(&self, url: &str) -> bool {
        self.ui.gifs.failed(url) || self.images.failed(&format!("gif:{url}"))
    }

    /// A message's text is only this GIF's link (so the GIF shows instead of it).
    fn only_gif(&self, content: &str, gifs: &[String]) -> bool {
        gifs.len() == 1 && content.trim() == gifs[0] && !self.gif_failed(&gifs[0])
    }

    /// A GIF at most `max` big. `star`: it's in a message (clicking it opens it on its site, and
    /// pointing at it shows the favorite star, filled when it's a favorite already); `None`:
    /// just the picture. Returns whether the star was clicked, and whether the GIF was
    /// right-clicked.
    fn gif_embed_sized(&mut self, ui: &mut egui::Ui, url: &str, max: egui::Vec2, star: Option<bool>) -> (bool, bool) {
        let open = star.is_some();
        let (mut starred, mut menu) = (false, false);
        let fit = |size: egui::Vec2| size * (max.x / size.x).min(max.y / size.y).min(2.0);
        // Its space before it loads: the size its link says (see `Gif::posted`), else the size
        // it had the last time it was shown here, so nothing moves when it shows; else a guess.
        let known = crate::giphy::link_size(url).or_else(|| self.ui.gif_sizes.get(url));
        let space = known.map(fit).unwrap_or(vec2(200.0, 120.0));
        let k = format!("gif:{url}");
        let far = self.ui.load_rect.is_some_and(|r| !r.intersects(Rect::from_min_size(ui.cursor().min, space)));
        if far && !self.images.has(&k) {
            let (r, _) = ui.allocate_exact_size(space, Sense::hover());
            ui.painter().rect_filled(r, crate::theme::r(8), theme::ELEV());
            return (false, false);
        }
        let ctx = ui.ctx().clone();
        let dl = self.ui.gifs.get(url, self.engine.keeper(), move || ctx.request_repaint());
        // In chat, it plays by Settings → Appearance (always, pointed at, or never), and only
        // while Pyr's window is in front.
        let pointed = ui.rect_contains_pointer(Rect::from_min_size(ui.cursor().min, space));
        let plays = !open
            || (self.ui.anim_on
                && match self.ui.play_gifs.as_str() {
                    "never" => false,
                    "hover" => pointed,
                    _ => true,
                });
        let t = if plays { self.ui.anim_clock } else { 0.0 };
        // One that can't be shown leaves nothing here: its message shows the link instead (see
        // `gif_failed`).
        let mut moving = false;
        let shown = match dl {
            crate::giphy::Dl::Ready(bytes) => match self.images.get(ui.ctx(), &k, Some(bytes), 480) {
                crate::images::Tex::Failed => return (false, false),
                tex => {
                    moving = tex.frame_count() > 1;
                    tex.frame(t)
                }
            },
            crate::giphy::Dl::Loading => None,
            crate::giphy::Dl::Failed => return (false, false),
        };
        match shown {
            Some((tex, size)) => {
                self.ui.gif_sizes.set(url, size);
                // In the space it was given (fitted), or at its own size.
                let (r, resp) = ui.allocate_exact_size(if known.is_some() { space } else { fit(size) }, Sense::click());
                let (img, uv) = fit_in(r, size);
                ui.painter().add(egui::epaint::RectShape::filled(img, crate::theme::r(8), Color32::WHITE).with_texture(tex, uv));
                if moving && !plays {
                    gif_badge(ui.painter(), img);
                }
                let from = crate::giphy::media_provider(url).unwrap_or_default().name();
                menu = open && resp.secondary_clicked();
                if open && resp.on_hover_text(format!("GIF from {from} (click to open)")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url.split('#').next().unwrap_or(url)));
                }
                // The favorite star, in the top corner while the GIF's pointed at (over the GIF,
                // so it takes its own clicks).
                if let Some(fav) = star.filter(|_| ui.rect_contains_pointer(img)) {
                    starred = gif_star(ui, img, ("gif-star", url), fav);
                }
            }
            None => {
                // Its size isn't known yet: a conversation just opened waits a moment for it
                // (see `chat_view`).
                if known.is_none() {
                    self.ui.gifs_waiting += 1;
                }
                let (r, _) = ui.allocate_exact_size(space, Sense::hover());
                ui.painter().rect_filled(r, crate::theme::r(8), theme::ELEV());
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "Loading GIF…", theme::font(12.5), theme::DIM());
            }
        }
        (starred, menu)
    }

    /// Opens the GIF picker with these search words, its search box taking the cursor (on
    /// `from`'s tab; `None`: the one it was on last).
    fn open_gif_picker(&mut self, words: String, from: Option<crate::giphy::Provider>) {
        self.ui.gif_picker = true;
        self.ui.composer_emoji = false;
        self.ui.gif_search = words;
        self.ui.gif_focus = true;
        if let Some(p) = from {
            self.ui.gif_provider = p;
        }
        if from.is_some() || !self.ui.gif_search.trim().is_empty() {
            self.ui.gif_favs = false;
        }
    }

    /// The GIF search state of `p`'s tab.
    fn gif_search_of(&mut self, p: crate::giphy::Provider) -> &mut crate::giphy::GiphyUi {
        match p {
            crate::giphy::Provider::Giphy => &mut self.ui.giphy,
            crate::giphy::Provider::Klipy => &mut self.ui.klipy,
        }
    }

    /// The GIF picker, like Discord's: your favorite GIFs (the first tab), and a search box over
    /// what's trending or the results from GIPHY or KLIPY (a tab each, when the server has
    /// them). Returns the GIF to send.
    fn gif_picker(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) -> Option<String> {
        use crate::giphy::Provider;
        ui.set_width(picker_w(ui.ctx()));
        let mut send = None;
        let search_id = egui::Id::new("gif-search");
        let owner = s.me.as_ref().is_some_and(|m| m.role == pyr_proto::control::Role::Owner);
        let key_of = |p: Provider| match p {
            Provider::Giphy => crate::giphy::key(&s.info.giphy_key),
            Provider::Klipy => crate::klipy::key(&s.info.klipy_key),
        };
        let feature = |p: Provider| s.has(if p == Provider::Giphy { pyr_proto::control::GIPHY_FEATURE } else { pyr_proto::control::KLIPY_FEATURE });
        // A tab for each source that's on here (or that the owner could turn on).
        let tabs: Vec<Provider> = [Provider::Giphy, Provider::Klipy].into_iter().filter(|p| feature(*p) && (owner || key_of(*p).is_some())).collect();
        if !tabs.contains(&self.ui.gif_provider) {
            self.ui.gif_provider = tabs.iter().copied().find(|p| key_of(*p).is_some()).or(tabs.first().copied()).unwrap_or_default();
        }
        // No GIF search here: favorites are still yours to send.
        if tabs.is_empty() {
            self.ui.gif_favs = true;
        }
        // While typing in the search box: Up/Down (or Tab) choose a GIF, Enter sends it.
        let typing = ui.ctx().memory(|m| m.has_focus(search_id));
        let (mut go_next, mut go_prev, mut enter) = (false, false, false);
        if typing {
            ui.input_mut(|i| {
                go_next = i.consume_key(Modifiers::NONE, Key::ArrowDown) || i.consume_key(Modifiers::NONE, Key::Tab);
                go_prev = i.consume_key(Modifiers::NONE, Key::ArrowUp) || i.consume_key(Modifiers::SHIFT, Key::Tab);
                enter = i.consume_key(Modifiers::NONE, Key::Enter);
            });
        }
        // The tabs: Favorites first, then where GIFs are searched.
        ui.horizontal(|ui| {
            let b = ui.add(egui::Button::selectable(self.ui.gif_favs && !self.ui.gif_server, RichText::new("      Favorites").font(theme::bold_font(12.0))));
            icons::star(ui.painter(), Rect::from_center_size(pos2(b.rect.left() + 14.0, b.rect.center().y), vec2(11.0, 11.0)), theme::GLOW(), true);
            if b.clicked() && (!self.ui.gif_favs || self.ui.gif_server) {
                self.ui.gif_favs = true;
                self.ui.gif_server = false;
                self.ui.gif_search.clear();
                self.ui.gif_focus = true;
            }
            // The server's own GIFs, for everyone here.
            if s.has(pyr_proto::control::GIFS_FEATURE) {
                let on = self.ui.gif_server;
                if ui.add(egui::Button::selectable(on, RichText::new("This server").font(theme::bold_font(12.0)))).on_hover_text(format!("GIFs for everyone on {}", s.name)).clicked() && !on {
                    self.ui.gif_server = true;
                }
            }
            for p in &tabs {
                let on = !self.ui.gif_favs && !self.ui.gif_server && self.ui.gif_provider == *p;
                if ui.add(egui::Button::selectable(on, RichText::new(p.name()).font(theme::bold_font(12.0)))).clicked() && !on {
                    self.ui.gif_provider = *p;
                    self.ui.gif_favs = false;
                    self.ui.gif_server = false;
                    self.ui.gif_focus = true;
                }
            }
            if !self.ui.gif_favs && !self.ui.gif_server {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(format!("Powered by {}", self.ui.gif_provider.name())).font(theme::bold_font(10.5)).color(theme::MUTED()));
                });
            }
        });
        let provider = self.ui.gif_provider;
        ui.add_space(6.0);
        if self.ui.gif_server && s.has(pyr_proto::control::GIFS_FEATURE) {
            return self.server_gifs_tab(ui, s, acts);
        }
        self.ui.gif_server = false;
        // The search box (on Favorites, typing searches the last site used, like Discord's).
        if !tabs.is_empty() {
            // (KLIPY asks for exactly "Search KLIPY" here.)
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.ui.gif_search).hint_text(format!("Search {}", provider.name())).desired_width(picker_w(ui.ctx())).id(search_id),
            );
            if self.ui.gif_focus || (!r.has_focus() && ui.ctx().memory(|m| m.focused().is_none())) {
                r.request_focus();
                self.ui.gif_focus = false;
            }
            if self.ui.gif_favs && !self.ui.gif_search.trim().is_empty() {
                self.ui.gif_favs = false;
            }
            ui.add_space(8.0);
        }
        if self.ui.gif_favs {
            return self.gif_favorites(ui, st, s, (go_next, go_prev, enter), acts);
        }
        let query = self.ui.gif_search.clone();
        let words = crate::giphy::normalize(&query);
        let title = if words.is_empty() { "TRENDING GIFS".to_string() } else { format!("GIFS FOR \u{201c}{}\u{201d}", words.to_uppercase()) };
        ui.label(RichText::new(title).font(theme::bold_font(11.0)).color(theme::DIM()));
        ui.add_space(4.0);
        let Some(api_key) = key_of(provider) else {
            if !feature(provider) {
                ui.label(RichText::new("This server needs updating before it can have GIF search.").color(theme::MUTED()));
            } else if owner {
                let (text, hint, id) = match provider {
                    Provider::Giphy => (
                        "GIF search is off on your server. Paste a GIPHY API key (free from developers.giphy.com) to turn it on for everyone here:",
                        "GIPHY API key",
                        ui.id().with("giphy-key-setup"),
                    ),
                    Provider::Klipy => (
                        "KLIPY is off on your server. Paste a KLIPY app key (free from partner.klipy.com) to turn it on for everyone here:",
                        "KLIPY app key",
                        ui.id().with("klipy-key-setup"),
                    ),
                };
                ui.label(RichText::new(text).color(theme::MUTED()));
                let mut k: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
                ui.horizontal(|ui| {
                    if ui.add(egui::TextEdit::singleline(&mut k).hint_text(hint).desired_width(300.0)).changed() {
                        ui.data_mut(|d| d.insert_temp(id, k.clone()));
                    }
                    if ui.add_enabled(!k.trim().is_empty(), theme::primary_button("Turn on")).clicked() {
                        acts.push(match provider {
                            Provider::Giphy => Act::SetGiphyKey { key: s.key.clone(), giphy: k.trim().to_string() },
                            Provider::Klipy => Act::SetKlipyKey { key: s.key.clone(), klipy: k.trim().to_string() },
                        });
                        ui.data_mut(|d| d.remove::<String>(id));
                    }
                });
                ui.label(
                    RichText::new(format!(
                        "Everyone's Pyr here gets this key: {} wants each search to come straight from the app, never through a server. Use a key made just for this server.",
                        provider.name()
                    ))
                    .size(12.0)
                    .color(theme::DIM()),
                );
            } else {
                ui.label(
                    RichText::new("GIF search isn't set up on this server yet. The server's owner can turn it on in Server settings.")
                        .color(theme::MUTED()),
                );
            }
            return None;
        };
        // One letter isn't worth a search (each one uses up some of the key's allowance).
        if words.chars().count() == 1 {
            ui.label(RichText::new(format!("Keep typing to search {}…", provider.name())).color(theme::MUTED()));
            return None;
        }
        let ctx = ui.ctx().clone();
        self.gif_search_of(provider).update(provider, &query, &api_key, move || ctx.request_repaint());
        let gifs = match self.gif_search_of(provider).current() {
            Some(crate::giphy::Search::Ready(v)) => v,
            Some(crate::giphy::Search::Failed(e)) => {
                ui.label(RichText::new(e).color(theme::LIVE()));
                return None;
            }
            _ => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(format!("Searching {}…", provider.name())).color(theme::MUTED()));
                });
                ui.ctx().request_repaint_after(Duration::from_millis(100));
                return None;
            }
        };
        if gifs.is_empty() {
            ui.label(RichText::new("No GIFs found. Try other words.").color(theme::MUTED()));
            return None;
        }
        let n = gifs.len();
        let mut sel = self.gif_search_of(provider).sel.min(n - 1);
        if go_next {
            sel = (sel + 1) % n;
        }
        if go_prev {
            sel = (sel + n - 1) % n;
        }
        self.gif_search_of(provider).sel = sel;
        let favs = &st.settings.gif_favorites;
        let tiles: Vec<Tile> = gifs
            .iter()
            .map(|g| Tile { show: &g.preview, fallback: &g.preview, w: g.preview_w, h: g.preview_h, title: &g.title, fav: crate::giphy::is_favorite(favs, &g.url) })
            .collect();
        let (clicked, starred) = self.gif_grid(ui, ("gif-grid", provider.name()), &tiles, sel, go_next || go_prev);
        if let Some(g) = starred.and_then(|i| gifs.get(i)) {
            self.toggle_gif_favorite(st, g.favorite(), acts);
        }
        if let Some(g) = enter.then_some(sel).or(clicked).and_then(|i| gifs.get(i)) {
            send = Some(g.posted());
            // KLIPY counts what's shared (and what it was found by).
            if g.provider == Provider::Klipy {
                crate::klipy::share(&api_key, &g.slug, &words);
            }
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Click a GIF to send it  ·  its star keeps it in Favorites  ·  ↑ ↓ and Enter").size(11.0).color(theme::DIM()));
        send
    }

    /// The GIF picker's Favorites tab: your favorite GIFs, newest first (from any server, and
    /// sent to any). Returns the one to send.
    fn gif_favorites(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, keys: (bool, bool, bool), acts: &mut Vec<Act>) -> Option<String> {
        let (go_next, go_prev, enter) = keys;
        let favs = &st.settings.gif_favorites;
        ui.label(RichText::new("FAVORITES").font(theme::bold_font(11.0)).color(theme::DIM()));
        ui.add_space(4.0);
        if favs.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new("No favorites yet. Point at any GIF or picture (a meme, say), here or in chat, and click the star in its corner to keep it here.")
                    .color(theme::MUTED()),
            );
            ui.add_space(8.0);
            return None;
        }
        let n = favs.len();
        let mut sel = self.ui.gif_fav_sel.min(n - 1);
        if go_next {
            sel = (sel + 1) % n;
        }
        if go_prev {
            sel = (sel + n - 1) % n;
        }
        self.ui.gif_fav_sel = sel;
        let tiles: Vec<Tile> = favs
            .iter()
            .map(|f| Tile {
                show: if f.preview.is_empty() { &f.url } else { &f.preview },
                fallback: &f.url,
                w: f32::from(f.w),
                h: f32::from(f.h),
                title: &f.title,
                fav: true,
            })
            .collect();
        let (clicked, starred) = self.gif_grid(ui, "gif-favorites", &tiles, sel, go_next || go_prev);
        if let Some(f) = starred.and_then(|i| favs.get(i)) {
            self.toggle_gif_favorite(st, f.clone(), acts);
        }
        let send = enter.then_some(sel).or(clicked).and_then(|i| favs.get(i)).map(|f| {
            // KLIPY counts what's shared, when it's on here and its name for the GIF is known.
            if crate::giphy::media_provider(&f.url) == Some(crate::giphy::Provider::Klipy) && !f.slug.is_empty() && s.has(pyr_proto::control::KLIPY_FEATURE) {
                if let Some(k) = crate::klipy::key(&s.info.klipy_key) {
                    crate::klipy::share(&k, &f.slug, "");
                }
            }
            f.url.clone()
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Click one to send it  ·  its star takes it out  ·  ↑ ↓ and Enter").size(11.0).color(theme::DIM()));
        send
    }

    /// The GIF picker's grid: two columns, each GIF at its own height (like Discord's picker),
    /// each going under the shorter column, in the order given (KLIPY's must stay as KLIPY sends
    /// them). Returns the GIF clicked and the one whose star was clicked.
    fn gif_grid(&mut self, ui: &mut egui::Ui, id: impl std::hash::Hash, tiles: &[Tile], sel: usize, to_sel: bool) -> (Option<usize>, Option<usize>) {
        const GAP: f32 = 6.0;
        let picker = picker_w(ui.ctx());
        let col_w = (picker - GAP) / 2.0;
        let mut col_h = [0.0f32; 2];
        let places: Vec<(usize, f32, f32)> = tiles
            .iter()
            .map(|t| {
                // Its shape: as given, else as it was when last shown, else a guess.
                let size = (t.w > 0.0 && t.h > 0.0).then(|| vec2(t.w, t.h)).or_else(|| self.ui.gif_sizes.get(t.fallback));
                let h = size.map_or(col_w * 0.75, |s| (col_w * s.y / s.x.max(1.0)).clamp(60.0, 360.0));
                let c = usize::from(col_h[1] < col_h[0]);
                let y = col_h[c];
                col_h[c] += h + GAP;
                (c, y, h)
            })
            .collect();
        let total = (col_h[0].max(col_h[1]) - GAP).max(0.0);
        let (mut clicked, mut starred) = (None, None);
        egui::ScrollArea::vertical().id_salt(id).max_height(crate::compact::popup_height(ui.ctx(), 340.0, 170.0)).auto_shrink([false, true]).show(ui, |ui| {
            let (area, _) = ui.allocate_exact_size(vec2(picker, total), Sense::hover());
            for (i, (t, &(c, y, h))) in tiles.iter().zip(&places).enumerate() {
                let r = Rect::from_min_size(area.min + vec2(c as f32 * (col_w + GAP), y), vec2(col_w, h));
                let resp = ui.interact(r, ui.id().with(("gif", i)), Sense::click());
                if i == sel && to_sel {
                    ui.scroll_to_rect(r, None);
                }
                if !ui.is_rect_visible(r) {
                    continue;
                }
                ui.painter().rect_filled(r, crate::theme::r(6), theme::ELEV());
                // Its small version, else the GIF itself.
                let ctx = ui.ctx().clone();
                let mut src = t.show;
                let mut dl = self.ui.gifs.get(src, self.engine.keeper(), move || ctx.request_repaint());
                if matches!(dl, crate::giphy::Dl::Failed) && t.fallback != t.show {
                    let ctx = ui.ctx().clone();
                    src = t.fallback;
                    dl = self.ui.gifs.get(src, self.engine.keeper(), move || ctx.request_repaint());
                }
                if let crate::giphy::Dl::Ready(bytes) = dl {
                    let time = ui.input(|i| i.time);
                    if let Some((tex, size)) = self.images.get(ui.ctx(), &format!("gif:{src}"), Some(bytes), 260).frame(time) {
                        if t.w <= 0.0 || t.h <= 0.0 {
                            self.ui.gif_sizes.set(t.fallback, size);
                        }
                        ui.painter().add(egui::epaint::RectShape::filled(r, crate::theme::r(6), Color32::WHITE).with_texture(tex, cover_uv(r, size)));
                    }
                }
                let inside = ui.rect_contains_pointer(r);
                if i == sel || inside {
                    ui.painter().rect_stroke(r, crate::theme::r(6), Stroke::new(2.0f32, theme::EMBER()), egui::StrokeKind::Inside);
                }
                let resp = if t.title.is_empty() { resp } else { resp.on_hover_text(t.title) };
                if resp.clicked() {
                    clicked = Some(i);
                }
                if inside && gif_star(ui, r, ("gif-tile-star", i), t.fav) {
                    starred = Some(i);
                }
            }
        });
        (clicked, starred)
    }
}

/// The GIF picker's width.
const PICKER_W: f32 = 460.0;

/// How wide the picker is: less in a window (compact mode's) that hasn't room for it all.
pub(crate) fn picker_w(ctx: &egui::Context) -> f32 {
    crate::compact::popup_width(ctx, PICKER_W, 16.0)
}

/// One GIF in the picker's grid.
struct Tile<'a> {
    /// What's shown: a small version, or `fallback` (the GIF itself) if that can't be had.
    show: &'a str,
    fallback: &'a str,
    /// Its size, for its shape (0 when unknown).
    w: f32,
    h: f32,
    title: &'a str,
    fav: bool,
}

/// The part of a picture of `size` that fills `r` (its shape kept, the overflow cut off evenly).
pub(crate) fn cover_uv(r: Rect, size: egui::Vec2) -> Rect {
    let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if size.x <= 0.0 || size.y <= 0.0 || r.height() <= 0.0 {
        return full;
    }
    let (ra, ia) = (r.width() / r.height(), size.x / size.y);
    if ia > ra {
        let w = ra / ia;
        Rect::from_min_max(pos2((1.0 - w) / 2.0, 0.0), pos2((1.0 + w) / 2.0, 1.0))
    } else {
        let h = ia / ra;
        Rect::from_min_max(pos2(0.0, (1.0 - h) / 2.0), pos2(1.0, (1.0 + h) / 2.0))
    }
}

#[cfg(test)]
mod bottom_fit_tests {
    use super::bottom_fit;

    #[test]
    fn a_short_conversation_sits_at_the_bottom() {
        // Laid out the first time with no room above it: 300 tall in a view 1000 tall.
        assert_eq!(bottom_fit(300.0, 0.0, 1000.0, 0.0), (300.0, 700.0, 0.0));
        // Laid out again with that room above it: it fills the view, at the bottom, and stays.
        assert_eq!(bottom_fit(1000.0, 700.0, 1000.0, 0.0), (300.0, 700.0, 0.0));
        // A message comes (40 more): less room, nothing to scroll.
        assert_eq!(bottom_fit(1040.0, 700.0, 1000.0, 40.0), (340.0, 660.0, 0.0));
        // (Never a fraction over the view, or the scroll bar would show.)
        let (body, room, _) = bottom_fit(300.4, 0.0, 1000.0, 0.0);
        assert!(room + body <= 1000.0 && room + body > 999.0, "{room} + {body}");
    }

    #[test]
    fn grown_past_the_window_it_scrolls_from_its_newest() {
        // 990 of it with 10 of room; 60 more come: 1050 in a view 1000 tall, at its newest.
        assert_eq!(bottom_fit(1060.0, 10.0, 1000.0, 60.0), (1050.0, 0.0, 50.0));
        // From then on, where it's scrolled to, as a long one always was.
        assert_eq!(bottom_fit(1050.0, 0.0, 1000.0, 20.0), (1050.0, 0.0, 20.0));
        // The window made taller than it: room again, all of it at the bottom.
        assert_eq!(bottom_fit(1050.0, 0.0, 1200.0, 0.0), (1050.0, 150.0, 0.0));
    }
}

#[cfg(test)]
mod delete_tests {
    use super::*;
    use pyr_proto::control::Reaction;

    fn msg(id: MessageId, reply_to: Option<MessageId>) -> Message {
        Message {
            id,
            channel_id: 1,
            author: "a".into(),
            content: "hi".into(),
            created_at: 0,
            edited_at: None,
            reply_to,
            reactions: Vec::new(),
            attachments: Vec::new(),
            sealed: None,
            lock: Default::default(),
            held: Vec::new(),
            lost: 0,
            links: Vec::new(),
            forward: None,
        }
    }

    fn picture() -> Attachment {
        Attachment { id: "f".into(), name: "dog.png".into(), mime: "image/png".into(), size: 10, width: 4, height: 4, parts: 0, expired: false }
    }

    #[test]
    fn the_delete_question_says_what_goes_with_the_message() {
        let mut log = ChannelLog::default();
        let mut m = msg(5, None);
        log.upsert(m.clone());
        assert_eq!(goes_with_it(&m, &log), None);
        m.attachments.push(picture());
        assert_eq!(goes_with_it(&m, &log).as_deref(), Some("Its picture goes with it."));
        m.reactions.push(Reaction { emoji: "😘".into(), users: vec!["b".into()] });
        assert_eq!(goes_with_it(&m, &log).as_deref(), Some("Its picture and 1 reaction go with it."));
        m.attachments.push(picture());
        m.reactions.push(Reaction { emoji: "🔥".into(), users: vec!["b".into(), "c".into()] });
        assert_eq!(goes_with_it(&m, &log).as_deref(), Some("Its 2 pictures and 3 reactions go with it."));
        m.attachments.clear();
        m.content = "https://media.giphy.com/media/abc/giphy.gif".into();
        log.upsert(msg(6, Some(5)));
        log.upsert(msg(7, Some(5)));
        log.upsert(msg(8, Some(6)));
        let said = goes_with_it(&m, &log).unwrap();
        assert!(said.ends_with("The 2 replies to it will say it was deleted."), "{said}");
        let just_reactions = Message { reactions: vec![Reaction { emoji: "👍".into(), users: vec!["b".into()] }], ..msg(9, None) };
        assert_eq!(goes_with_it(&just_reactions, &log).as_deref(), Some("1 reaction goes with it."));
    }
}

#[cfg(test)]
mod reading_tests {
    use super::*;

    /// How many are said to have come in below: those from the "NEW" line on that others wrote, and none once they've been read, though the line's there still.
    #[test]
    fn whats_come_in_below_is_counted() {
        let msg = |id: MessageId, author: &str| serde_json::from_value::<Message>(serde_json::json!({ "id": id, "channel_id": 7, "author": author, "content": "hi", "created_at": 1 })).unwrap();
        let (mut s, mut log) = (ServerView::new("camp".into(), "Camp".into(), String::new()), ChannelLog::default());
        for (id, who) in [(1, "mara"), (2, "mara"), (3, "me"), (4, "pest"), (5, "theo")] {
            log.upsert(msg(id, who));
        }
        let blocked = std::collections::HashSet::from(["pest".to_string()]);
        let n = |s: &ServerView| came_since(s, &log, "me", &blocked);
        assert_eq!(n(&s), 0);
        s.unread.insert(7);
        s.new_since.insert(7, 2);
        assert_eq!(n(&s), 2, "Mara's second and Theo's: not mine, nor one of somebody I've blocked");
        s.unread.remove(&7);
        assert_eq!(n(&s), 0);
        assert_eq!(came_since(&s, &ChannelLog::default(), "me", &blocked), 0);
    }

    /// A page doesn't say for itself that there's no conversation on it to be read: the Library, the Studio, every game that's played in Pyr and all that fills the screen never did, and what came
    /// to the one that had been open went as read, with no sound (Blue, Dec 26). It's what's drawn that counts, and it's only the conversation that says so.
    #[test]
    fn only_whats_drawn_is_read() {
        let app = include_str!("app.rs");
        let (before, pages, after) = (app.find("self.ui.reads = None;").unwrap(), app.find("self.pages(ctx, st, acts);").unwrap(), app.find("match self.ui.reads {").unwrap());
        assert!(before < pages && pages < after && after - before < 1200, "asked anew around every page there is");
        let says = |src: &str| src.matches(concat!("ui.reads = ", "Some(")).count();
        assert_eq!((says(include_str!("chat.rs")), says(app), says(include_str!("home.rs")), says(include_str!("compact.rs")), says(include_str!("plugins/ui.rs"))), (1, 0, 0, 0, 0));
    }
}

#[cfg(test)]
mod pop_up_tests {
    use super::*;

    /// A pop-up asked for low in the window and kept inside it, as the reactions' picker is for
    /// a message near the bottom: a press on the part of it that was moved in is inside it.
    #[test]
    fn a_press_on_the_part_of_a_pop_up_that_was_moved_in_is_inside_it() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let opener = Rect::from_min_size(pos2(700.0, 500.0), vec2(30.0, 30.0));
        let (pivot, at) = (egui::Align2::RIGHT_TOP, pos2(730.0, 534.0));
        let press = |p: egui::Pos2| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() };
        let release = |p: egui::Pos2| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() };
        // `kept`: asked for where it fits (`kept_inside`), as the pickers are; or where it was
        // wanted, left to egui to move in.
        for kept in [false, true] {
            let ctx = egui::Context::default();
            // A frame: the pop-up, 300 high, wanted from 534 down (so it has to be 234 higher
            // to end at the window's bottom). Where it is, whether a press this frame was
            // outside it, and what egui's own `contains_pointer` says.
            let frame = |events: Vec<egui::Event>| {
                let mut out = None;
                let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let id = egui::Id::new("pop-up");
                        let pos = if kept { kept_inside(ui.ctx(), id, pivot, at) } else { at };
                        let area = egui::Area::new(id).order(egui::Order::Foreground).pivot(pivot).fixed_pos(pos).constrain(true).show(ui.ctx(), |ui| {
                            ui.allocate_exact_size(vec2(200.0, 300.0), Sense::click());
                        });
                        out = Some((area.response.rect, pressed_outside(ui, &area.response, opener), area.response.contains_pointer()));
                    });
                });
                out.unwrap()
            };
            frame(vec![]);
            frame(vec![]);
            let (rect, _, _) = frame(vec![]);
            assert!((rect.bottom() - 600.0).abs() < 1.0 && (rect.top() - 300.0).abs() < 1.0 && (rect.right() - 730.0).abs() < 1.0, "{rect:?}: moved up to fit");
            let pressed_at = |p: egui::Pos2| {
                frame(vec![egui::Event::PointerMoved(p)]);
                let got = frame(vec![press(p)]);
                frame(vec![release(p)]);
                got
            };
            // In its top, above where it was wanted: inside. (Left to egui to move in, egui's
            // own answer there is no, which is what closed the picker; asked for where it
            // fits, egui's is right too.)
            let (_, outside, egui_says) = pressed_at(pos2(650.0, rect.top() + 20.0));
            assert!(!outside, "a press at the top of it is inside it");
            assert_eq!(egui_says, kept, "egui's own note of the pop-up (if this fails for false, egui changed: its answer may do)");
            // In its bottom: inside. On what opens it: not outside. Anywhere else: outside.
            let (_, outside, egui_says) = pressed_at(pos2(650.0, 590.0));
            assert!(!outside && egui_says);
            assert!(!pressed_at(opener.center()).1);
            assert!(pressed_at(pos2(100.0, 100.0)).1);
            assert!(pressed_at(pos2(650.0, rect.top() - 20.0)).1);
            // No press: nothing to close it.
            assert!(!frame(vec![egui::Event::PointerMoved(pos2(100.0, 100.0))]).1);
        }
        // Where it's asked for: as wanted when it fits or its size isn't known yet; moved in by
        // what would stick out, from whichever corner it hangs; left alone when it can't fit.
        let ctx = egui::Context::default();
        let id = egui::Id::new("other");
        let show = |size: egui::Vec2, pivot: egui::Align2, at: egui::Pos2| {
            let mut got = at;
            for _ in 0..3 {
                let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ctx| {
                    got = kept_inside(ctx, id, pivot, at);
                    egui::Area::new(id).pivot(pivot).fixed_pos(got).constrain(true).show(ctx, |ui| {
                        ui.allocate_exact_size(size, Sense::hover());
                    });
                });
            }
            got
        };
        let near = |a: egui::Pos2, b: egui::Pos2| (a - b).length() < 1.0;
        assert!(near(show(vec2(200.0, 300.0), egui::Align2::RIGHT_TOP, pos2(730.0, 100.0)), pos2(730.0, 100.0)), "it fits: as wanted");
        assert!(near(show(vec2(200.0, 300.0), egui::Align2::RIGHT_TOP, pos2(730.0, 534.0)), pos2(730.0, 300.0)), "up by what would stick out");
        assert!(near(show(vec2(200.0, 300.0), egui::Align2::RIGHT_BOTTOM, pos2(730.0, 120.0)), pos2(730.0, 300.0)), "down, hung from its bottom corner");
        assert!(near(show(vec2(200.0, 300.0), egui::Align2::RIGHT_TOP, pos2(120.0, 100.0)), pos2(200.0, 100.0)), "right, when it would go off the left");
        assert!(near(show(vec2(200.0, 700.0), egui::Align2::RIGHT_TOP, pos2(730.0, 534.0)), pos2(730.0, -100.0)) || near(show(vec2(200.0, 700.0), egui::Align2::RIGHT_TOP, pos2(730.0, 534.0)), pos2(730.0, 0.0)), "taller than the window: as egui places it");
    }
}

/// (0.16.29) Scrolling a conversation while older messages come in over what's shown.
#[cfg(test)]
mod steady_tests {
    use super::*;
    use crate::glide::{self, Glide};
    use egui::{Event, PointerButton};

    /// A conversation as the page lays one out: 50 older messages come in at its top a few frames after it's scrolled near it, as from a server.
    struct Talk {
        ctx: egui::Context,
        glide: Glide,
        time: f64,
        /// Each message and how tall it is, from the oldest there.
        rows: Vec<(MessageId, f32)>,
        memo: Option<ChatScroll>,
        /// How many frames older ones take to come, and how many are left till they do.
        takes: u32,
        coming: Option<u32>,
        loads: u32,
        offset: f32,
    }

    impl Talk {
        /// A frame, and where each message was in what it showed at the end of it.
        fn frame(&mut self, events: Vec<Event>) -> Vec<(MessageId, f32)> {
            self.time += 1.0 / 60.0;
            if let Some(n) = &mut self.coming {
                *n -= 1;
                if *n == 0 {
                    let first = self.rows[0].0;
                    self.rows.splice(0..0, (first - 50..first).map(|id| (id, 30.0 + (id * 37 % 61) as f32)));
                    self.coming = None;
                    self.loads += 1;
                }
            }
            let mut raw = egui::RawInput { time: Some(self.time), screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0))), events, ..Default::default() };
            self.glide.hear(self.ctx.cumulative_pass_nr(), &mut raw);
            let ctx = self.ctx.clone();
            let mut shown = Vec::new();
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                    let memo = self.memo.clone();
                    let drawn = memo.as_ref().and_then(|m| egui::scroll_area::State::load(ctx, m.id)).map_or(0.0, |s| s.offset.y);
                    let room = memo.as_ref().map_or(0.0, |m| m.room);
                    let mut placed = Vec::new();
                    let out = glide::list().scroll_source(egui::scroll_area::ScrollSource { drag: false, ..Default::default() }).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add_space(room);
                        let origin = ui.min_rect().top();
                        for (id, tall) in &self.rows {
                            let top = ui.cursor().top() - origin;
                            ui.allocate_exact_size(vec2(ui.available_width(), *tall), Sense::hover());
                            placed.push((*id, top, top + tall));
                        }
                        self.glide.here(ui, "talk");
                    });
                    let bar = ctx.is_being_dragged(out.id.with(1usize));
                    let n = next(&out, drawn, room, memo.as_ref(), &placed, None, bar);
                    if (n.offset - out.state.offset.y).abs() > 0.5 {
                        let mut state = out.state;
                        state.offset.y = n.offset;
                        state.store(ctx, out.id);
                    }
                    if (n.misplaced || (n.room - room).abs() > 0.5) && memo.is_some() {
                        ctx.request_discard("conversation kept steady");
                    }
                    let max = (n.room + n.body - out.inner_rect.height()).max(0.0);
                    let anchor = at_the_top(&placed, n.room - room, n.offset);
                    self.memo = Some(ChatScroll { id: out.id, stuck: n.offset >= max - 1.0, anchor, shown: true, since: Instant::now(), h: n.body, room: n.room });
                    self.offset = n.offset;
                    if n.offset < 40.0 && self.coming.is_none() && self.rows[0].0 > 1_000 {
                        self.coming = Some(self.takes);
                    }
                    shown = placed.iter().map(|m| (m.0, m.1 - drawn)).collect();
                });
            });
            shown
        }

        /// `frames` of them, each message's move from one to the next no more than `most` and never up (`way` 1) or down (-1). How far they went.
        fn steady(&mut self, frames: usize, most: f32, way: f32) -> f32 {
            let mut was = self.frame(vec![]);
            let mut far = 0.0;
            for i in 0..frames {
                let now = self.frame(vec![]);
                let (id, y) = *was.iter().find(|m| m.1 > 100.0).expect("something on the screen");
                let by = (now.iter().find(|m| m.0 == id).expect("it's still there").1 - y) * way;
                assert!((-0.6..=most).contains(&by), "frame {i}: message {id} went {by}, after {} loads", self.loads);
                far += by;
                was = now;
            }
            far
        }
    }

    fn talk(takes: u32) -> Talk {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let rows = (100_000..100_050).map(|id| (id, 30.0 + (id * 37 % 61) as f32)).collect();
        let mut t = Talk { ctx, glide: Glide::default(), time: 0.0, rows, memo: None, takes, coming: None, loads: 0, offset: 0.0 };
        (0..4).for_each(|_| drop(t.frame(vec![])));
        assert!(t.memo.as_ref().unwrap().stuck, "it opens at the newest");
        t
    }

    fn middle(pos: egui::Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos, button: PointerButton::Middle, pressed, modifiers: Default::default() }
    }

    /// Gliding up by the middle button, every message goes by, one after another, however many come in over them: none are jumped over, and no
    /// more are asked for than are looked through. (They were: each 50 that came put it at the top of them, which asked for 50 more, up to the
    /// very first.)
    #[test]
    fn gliding_up_through_older_messages_skips_none() {
        // (Fast, and waiting at the top for them; and slowly, still on its way up when they come.)
        for (takes, to, frames) in [(6, 170.0, 1_200), (2, 250.0, 3_600)] {
            let mut t = talk(takes);
            let at = pos2(300.0, 300.0);
            t.frame(vec![Event::PointerMoved(at)]);
            t.frame(vec![middle(at, true)]);
            t.frame(vec![middle(at, false)]);
            t.frame(vec![Event::PointerMoved(pos2(300.0, to))]);
            let far = t.steady(frames, 30.0, 1.0);
            assert!(t.loads >= 3 && far > 8_000.0, "it went on up: {far} in {} loads", t.loads);
            assert!((t.loads as f32) < 2.0 + far / 2_500.0, "{} loads for {far}", t.loads);
            // And back down.
            t.frame(vec![Event::PointerMoved(pos2(300.0, 385.0))]);
            assert!(t.steady(200, 30.0, -1.0) > 1_000.0);
        }
    }

    /// The same by the wheel, whose scrolling is spread over the frames the messages come in.
    #[test]
    fn the_wheel_skips_none_either() {
        for (takes, notch) in [(6, 220.0), (2, 45.0)] {
            let mut t = talk(takes);
            t.frame(vec![Event::PointerMoved(pos2(300.0, 200.0))]);
            let mut far = 0.0;
            while t.loads < 4 {
                t.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, notch), modifiers: Default::default() }]);
                far += t.steady(4, 1.2 * notch, 1.0);
                assert!(far < 60_000.0);
            }
            assert!(far > 6_000.0, "four loads in {far}");
        }
    }

    /// Left alone, it stays where it is as older ones come in, and at the newest as those do.
    #[test]
    fn left_alone_it_stays() {
        let mut t = talk(6);
        for _ in 0..40 {
            let id = t.rows.last().unwrap().0 + 1;
            t.rows.push((id, 44.0));
            t.frame(vec![]);
            let shown = t.frame(vec![]);
            assert!((shown.last().unwrap().1 + 44.0 - 400.0).abs() < 1.0, "the newest is at the bottom");
        }
        t.frame(vec![Event::PointerMoved(pos2(300.0, 200.0))]);
        while t.coming.is_none() {
            t.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, 300.0), modifiers: Default::default() }]);
        }
        let loads = t.loads;
        t.coming = Some(60);
        (0..40).for_each(|_| drop(t.frame(vec![])));
        assert_eq!(t.steady(60, 0.6, 1.0).abs().round(), 0.0);
        assert_eq!(t.loads, loads + 1);
    }
}

#[cfg(test)]
mod attached_tests {
    use super::*;
    use std::collections::HashMap;

    /// (0.18.1) A phone's photo stands up in the chat, whichever way it lies in its file; and pictures stay in the order they were chosen in, though standing one up takes as long as it takes.
    #[test]
    fn photos_stand_up_in_their_places() {
        let ctx = egui::Context::default();
        let (mut attach, mut acts) = (HashMap::new(), Vec::new());
        let draft = ("k".to_string(), 7);
        let photo = |w: u32, h: u32, way: u8| crate::images::a_phones(&image::RgbImage::from_pixel(w, h, image::Rgb([90, 120, 60])), Some(way));
        for (name, bytes) in [("IMG_1.JPG", photo(900, 600, 6)), ("IMG_2.JPG", photo(60, 40, 1)), ("IMG_3.jpeg", photo(30, 20, 8)), ("IMG_4.JPG", photo(900, 600, 6))] {
            add_attachment(&mut attach, &draft, name.into(), bytes, 25 << 20, &ctx, &mut acts);
        }
        let list = |attach: &HashMap<(String, ChannelId), Vec<Attached>>| -> Vec<(String, bool, (u32, u32))> { attach[&draft].iter().map(|a| (a.name.clone(), a.turning, crate::images::dimensions(&a.bytes).unwrap())).collect() };
        let is = |name: &str, turning: bool, w: u32, h: u32| (name.to_string(), turning, (w, h));
        assert_eq!(list(&attach), [is("IMG_1.JPG", true, 900, 600), is("IMG_2.JPG", false, 60, 40), is("IMG_3.jpeg", true, 30, 20), is("IMG_4.JPG", true, 900, 600)]);
        let end = Instant::now() + Duration::from_secs(60);
        while attach[&draft].iter().any(|a| a.turning) {
            assert!(Instant::now() < end, "{:?}", list(&attach));
            std::thread::sleep(Duration::from_millis(2));
            crate::images::take_stood().into_iter().for_each(|up| stands_up(&mut attach, up));
        }
        assert_eq!(list(&attach), [is("IMG_1.jpg", false, 600, 900), is("IMG_2.JPG", false, 60, 40), is("IMG_3.jpg", false, 20, 30), is("IMG_4.jpg", false, 600, 900)]);
        assert!(acts.is_empty());
        // One that couldn't be stood up stays as it is; and one whose draft has gone meanwhile is nobody's.
        let l = attach.get_mut(&draft).unwrap();
        l[1].turning = true;
        let key = l[1].key.clone();
        stands_up(&mut attach, (draft.clone(), key.clone(), None));
        assert_eq!(list(&attach)[1], is("IMG_2.JPG", false, 60, 40));
        attach.clear();
        stands_up(&mut attach, (draft.clone(), key, None));
        assert!(attach.is_empty());
    }
}

#[cfg(test)]
mod emoji_text_tests {
    use super::*;

    fn server() -> ServerView {
        let mut s = ServerView::new("k".into(), "S".into(), String::new());
        s.info.emojis.push(pyr_proto::control::CustomEmoji { id: "abcdefgh12".into(), name: "party_cat".into(), animated: false, by: String::new() });
        s
    }

    #[test]
    fn shortcodes_become_emoji_when_sent() {
        let s = server();
        assert_eq!(expand_shortcodes(&s, "hi :joy: and :party_cat:!", 0), "hi 😂 and <:party_cat:abcdefgh12>!");
        assert_eq!(expand_shortcodes(&s, "time 12:30:45 `:joy:` :nope:", 0), "time 12:30:45 `:joy:` :nope:");
        assert_eq!(expand_shortcodes(&s, "<:party_cat:abcdefgh12>", 0), "<:party_cat:abcdefgh12>");
        assert_eq!(expand_shortcodes(&s, ":thumbsup:", 3), "👍🏽");
    }

    #[test]
    fn emoji_and_giphy_suggestions() {
        let s = server();
        let v = emoji_suggestions(&s, "hey :part", 0);
        assert!(v.iter().any(|x| x.label == ":party_cat:"), "{:?}", v.iter().map(|x| &x.label).collect::<Vec<_>>());
        assert!(v.len() > 1);
        assert!(emoji_suggestions(&s, "12:30", 0).is_empty());
        let mut d = "hey :part".to_string();
        complete_emoji(&mut d, "🎉");
        assert_eq!(d, "hey 🎉 ");
        assert_eq!(giphy_query("/giphy cute cats").as_deref(), Some("cute cats"));
        assert_eq!(giphy_query("/giphy").as_deref(), Some(""));
        assert_eq!(giphy_query("/giphyx"), None);
        assert_eq!(giphy_query("hello"), None);
        // "/gif" might be the start of "/giphy": not a search until a space follows.
        assert_eq!(giphy_query("/gif"), None);
        assert_eq!(giphy_query("/gif dogs").as_deref(), Some("dogs"));
        assert_eq!(giphy_query("/gifts for mom"), None);
        use crate::giphy::Provider;
        assert_eq!(gif_query("/klipy cute cats"), Some(("cute cats".into(), Some(Provider::Klipy))));
        assert_eq!(gif_query("/klipy"), Some((String::new(), Some(Provider::Klipy))));
        assert_eq!(gif_query("/klipyx"), None);
        assert_eq!(gif_query("/giphy dogs"), Some(("dogs".into(), Some(Provider::Giphy))));
        assert_eq!(gif_query("/gif dogs"), Some(("dogs".into(), None)));
        assert_eq!(gif_query("hello /klipy"), None);
        assert_eq!(prop_query("/prop"), Some((String::new(), vec![])));
        assert_eq!(prop_query("/prop Rain? | Yes | No"), Some(("Rain?".into(), vec!["Yes".into(), "No".into()])));
        assert_eq!(prop_query("/props"), None);
        assert_eq!(prop_query("hi /prop"), None);
    }
}

/// Whether a message can be edited here: not one that's encrypted and wasn't opened.
fn editable(m: &Message) -> bool {
    // (Nor one forwarded: it says what somebody wrote somewhere else.)
    matches!(m.lock, pyr_proto::control::Lock::Plain | pyr_proto::control::Lock::Open) && m.forward.is_none()
}

/// Whether files of any kind can be sent here: a direct message or group, on a server that
/// takes them (0.13.13) and encrypts messages.
pub fn files_go_here(s: &ServerView, channel: ChannelId) -> bool {
    s.has(pyr_proto::control::DM_FILES_FEATURE) && s.has(pyr_proto::control::SEALED_FEATURE) && (s.dm(channel).is_some() || s.group(channel).is_some())
}

/// A size, as people say it: 820 KB, 12.3 MB, 1.4 GB.
pub fn size_text(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.0} KB", b / 1e3)
    } else {
        format!("{bytes} bytes")
    }
}

/// A file's icon: a page with its corner folded, and what kind it is on it.
fn file_icon(p: &egui::Painter, r: Rect, name: &str, c: Color32) {
    icons::page(p, r, theme::ELEV2(), c);
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_uppercase()).filter(|e| e.len() <= 4).unwrap_or_default();
    if !ext.is_empty() {
        p.text(pos2(r.center().x, r.bottom() - r.height() * 0.3), egui::Align2::CENTER_CENTER, ext, theme::bold_font(r.width() * 0.26), c);
    }
}

/// A thin progress bar across `r`, `done` of the way.
fn progress_bar(p: &egui::Painter, r: Rect, done: f32, col: Color32) {
    p.rect_filled(r, CornerRadius::same(2), theme::SIDE());
    let w = r.width() * done.clamp(0.0, 1.0);
    if w > 0.5 {
        p.rect_filled(Rect::from_min_size(r.min, vec2(w, r.height())), CornerRadius::same(2), col);
    }
}

/// Files I'm sending in this conversation (0.13.13): each with its name, how far it's got and
/// Cancel; one that stopped says why, with Dismiss.
fn dm_sends_strip(ui: &mut egui::Ui, s: &ServerView, channel: ChannelId, acts: &mut Vec<Act>) {
    let sends: Vec<_> = s.dm_sends.iter().filter(|d| d.channel_id == channel).cloned().collect();
    if sends.is_empty() {
        return;
    }
    for d in sends {
        egui::Frame::new().fill(theme::ELEV()).corner_radius(8).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(26.0, 32.0), Sense::hover());
                file_icon(ui.painter(), r.shrink2(vec2(2.0, 1.0)), &d.name, if d.failed.is_some() { theme::LIVE() } else { theme::MUTED() });
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 90.0).max(80.0));
                    ui.add(egui::Label::new(RichText::new(&d.name).font(theme::bold_font(13.5)).color(theme::TEXT())).truncate());
                    let (line, col) = match (&d.failed, &d.waiting) {
                        (Some(e), _) => (format!("Didn't send: {e}"), theme::LIVE()),
                        (None, Some(w)) => (format!("{} of {} · {w}", size_text(d.sent), size_text(d.size)), theme::MUTED()),
                        (None, None) => (format!("Sending… {} of {}", size_text(d.sent), size_text(d.size)), theme::MUTED()),
                    };
                    ui.add(egui::Label::new(RichText::new(line).size(12.0).color(col)).wrap());
                    if d.failed.is_none() {
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
                        progress_bar(ui.painter(), r, d.sent as f32 / d.size.max(1) as f32, theme::EMBER());
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if d.failed.is_some() { "Dismiss" } else { "Cancel" };
                    if ui.button(label).clicked() {
                        acts.push(Act::CancelDmFile { key: s.key.clone(), id: d.id });
                    }
                });
            });
        });
        ui.add_space(4.0);
    }
    if s.dm_sends.iter().any(|d| d.failed.is_none()) {
        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }
}

/// What a file's card says under its name: its size, and how saving it goes. Whether that's trouble.
pub(crate) fn file_line(s: &ServerView, a: &Attachment) -> (String, bool) {
    if a.expired {
        return (format!("{} · expired (files are kept 7 days)", size_text(a.size)), false);
    }
    let saving = s.dm_saves.get(&a.id);
    let line = match saving {
        Some(d) if d.finished => format!("{} · saved", size_text(a.size)),
        Some(d) if d.failed.is_some() => format!("Couldn't save it: {}", d.failed.clone().unwrap_or_default()),
        Some(d) => match &d.waiting {
            Some(w) => format!("{} of {} · {w}", size_text(d.done), size_text(a.size)),
            None => format!("Saving… {} of {}", size_text(d.done), size_text(a.size)),
        },
        None => format!("{} · end-to-end encrypted", size_text(a.size)),
    };
    (line, saving.is_some_and(|d| d.failed.is_some()))
}

/// A file's Save, or Cancel while it's being saved, or Show in folder once it is.
pub(crate) fn file_save(ui: &mut egui::Ui, s: &ServerView, a: &Attachment, acts: &mut Vec<Act>) {
    if a.expired {
        return;
    }
    let saving = s.dm_saves.get(&a.id);
    match saving {
        Some(d) if d.finished => {
            if ui.button("Show in folder").clicked() {
                crate::settings::show_in_folder(&d.path);
            }
        }
        Some(d) if d.failed.is_none() => {
            if ui.button("Cancel").clicked() {
                acts.push(Act::DismissDmSave { key: s.key.clone(), id: a.id.clone() });
            }
        }
        _ => {
            let label = if saving.is_some() { "Try again" } else { "Save" };
            if ui.add(theme::primary_button(label)).clicked() {
                crate::images::save_file_async(s.key.clone(), a.id.clone(), a.name.clone(), ui.ctx());
            }
        }
    }
}

/// A file sent in a direct message or group (0.13.13): its name, size, and Save (it's
/// written where you pick as it comes, with its progress); expired after 7 days. `note`: a line more, on
/// why a film isn't played (0.16.25).
fn dm_file_card(ui: &mut egui::Ui, s: &ServerView, a: &Attachment, acts: &mut Vec<Act>, note: Option<&str>) {
    let saving = s.dm_saves.get(&a.id).cloned();
    egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0_f32, theme::LINE())).corner_radius(8).inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(360.0_f32.min(ui.available_width()));
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(30.0, 38.0), Sense::hover());
            file_icon(ui.painter(), r.shrink2(vec2(2.0, 1.0)), &a.name, if a.expired { theme::DIM() } else { theme::EMBER() });
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 80.0).max(80.0));
                ui.add(egui::Label::new(RichText::new(&a.name).font(theme::bold_font(14.0)).color(if a.expired { theme::MUTED() } else { theme::TEXT() })).truncate())
                    .on_hover_text(&a.name);
                let (line, bad) = file_line(s, a);
                ui.add(egui::Label::new(RichText::new(line).size(12.0).color(if bad { theme::LIVE() } else { theme::DIM() })).wrap());
                if let Some(why) = note {
                    ui.add(egui::Label::new(RichText::new(why).size(12.0).color(theme::MUTED())).wrap());
                }
                if let Some(d) = saving.as_ref().filter(|d| !d.finished && d.failed.is_none()) {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
                    progress_bar(ui.painter(), r, d.done as f32 / a.size.max(1) as f32, theme::EMBER());
                    ui.ctx().request_repaint_after(Duration::from_millis(250));
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| file_save(ui, s, a, acts));
        });
    });
}

/// A picture the message was sent with that the server doesn't have.
fn lost_note(ui: &mut egui::Ui, m: &Message) {
    if m.lost > 0 {
        ui.label(RichText::new("A picture was sent here, but it didn't come through.").italics().size(13.0).color(theme::DIM()));
    }
}

/// What an encrypted message that wasn't opened shows instead, and whether it's a warning.
fn locked_note(m: &Message) -> Option<(&'static str, bool)> {
    use pyr_proto::control::Lock;
    match m.lock {
        Lock::Plain | Lock::Open => None,
        Lock::Waiting => Some(("Encrypted. Waiting for its key from someone who has it…", false)),
        Lock::Forged => Some(("Encrypted, but not as its author wrote it: changed on the way, so it isn't shown.", true)),
        Lock::Damaged => Some(("Encrypted, and it doesn't open.", true)),
    }
}
