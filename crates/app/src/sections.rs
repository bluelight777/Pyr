//! The parts of a server's channel list, text and voice, each under a heading that folds it away and
//! opens it again, as Discord's categories do (0.16.25, Blue: "allow channels to minimize/maximize like
//! Discord. when the channel is hidden, show the number of people in the call"; gorpnostic made them too, in
//! his pull request, and which channels stay in view is his).
//!
//! Folded, what's open stays in view, and the call you're in, and what has something new. The voice
//! channels' heading says how many people are in the calls it isn't showing: a green sign of them, and the
//! number. Which are folded is kept on this PC, for each server (`Engine::change_shown`).

use std::f32::consts::FRAC_PI_2;

use eframe::egui::{self, Align2, Rect, Sense, pos2, vec2};
use pyr_engine::state::{AppState, ServerView};
use pyr_proto::control::{Channel, ChannelKind, Member};

use crate::{icons, theme};

/// How tall a heading is.
const HEADER: f32 = 22.0;

/// A heading of the member list, and who's under it.
#[derive(Debug, PartialEq)]
pub struct People<'a> {
    pub label: String,
    pub people: Vec<&'a Member>,
    pub online: bool,
}

/// The member list's headings: under a role's name whoever is online and has it, the highest role first; under Online those
/// with no role; and everyone who isn't, under Offline. Somebody with several is under their highest one that's set to have
/// its people listed under it (`RoleDef::hoist`), and with none of those, under their highest. (To 0.16.27 only the roles
/// set so had a heading, and the rest were all just Online. Blue, with a picture of that over a Centurion: "This should
/// indicate the role".)
pub fn people<'a>(s: &ServerView, members: &[&'a Member]) -> Vec<People<'a>> {
    // (`roles_of`: the highest first.)
    let under = |m: &Member| {
        let roles = s.roles_of(&m.user_id);
        roles.iter().find(|r| r.hoist).or(roles.first()).map(|r| r.id)
    };
    let mut all: Vec<People> = Vec::new();
    let mut add = |label: String, people: Vec<&'a Member>, online: bool| {
        if !people.is_empty() {
            all.push(People { label, people, online });
        }
    };
    let here: Vec<(&'a Member, Option<_>)> = members.iter().filter(|m| m.online).map(|m| (*m, under(m))).collect();
    for r in &s.roles {
        add(r.name.to_uppercase(), here.iter().filter(|(_, id)| *id == Some(r.id)).map(|(m, _)| *m).collect(), true);
    }
    add("ONLINE".into(), here.iter().filter(|(_, id)| id.is_none()).map(|(m, _)| *m).collect(), true);
    add("OFFLINE".into(), members.iter().filter(|m| !m.online).copied().collect(), false);
    all
}

/// Whether a channel's left out of the list: its part of it is folded, or it's muted and those are hidden.
/// Never the one that's open, one I'm in a call in, or one that mentions me; nor, folded, one with something
/// new in it that isn't muted.
pub fn left_out(st: &AppState, s: &ServerView, c: &Channel, open: bool) -> bool {
    let mentioned = s.mentions.get(&c.id).is_some_and(|n| *n > 0);
    let in_it = st.call.as_ref().is_some_and(|x| x.server_key == s.key && x.channel_id == c.id);
    if open || in_it || mentioned {
        return false;
    }
    // (Muted by itself: with the whole server muted they'd all be gone.)
    let muted = st.muted_channels.contains(&(s.key.clone(), c.id));
    let shown = st.shown(&s.key);
    muted && shown.hide_muted || shown.folded(c.kind) && (muted || !s.unread.contains(&c.id))
}

/// How many people are in calls in the voice channels that are left `out` of the list (each once, however
/// many of theirs are in).
pub fn in_calls(s: &ServerView, out: impl Fn(&Channel) -> bool) -> usize {
    let mut who: Vec<&str> = s.voice.values().filter(|p| s.channels.iter().any(|c| c.id == p.channel_id && c.kind == ChannelKind::Voice && out(c))).map(|p| p.user_id.as_str()).collect();
    who.sort_unstable();
    who.dedup();
    who.len()
}

/// The heading of a part of the list: its arrow, its name, and for voice channels how many people are in
/// calls in the ones left `out`. Whether it was clicked, to fold it or open it; and where it is.
pub fn header(ui: &mut egui::Ui, s: &ServerView, kind: ChannelKind, folded: bool, out: impl Fn(&Channel) -> bool) -> (bool, Rect) {
    let voice = kind == ChannelKind::Voice;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), HEADER), Sense::click());
    let y = rect.center().y;
    let ink = if resp.hovered() { theme::TEXT() } else { theme::DIM() };
    let p = ui.painter();
    // The arrow turns as it folds.
    let shut = ui.ctx().animate_bool_with_time(resp.id.with("shut"), folded, 0.12);
    icons::chevron(p, Rect::from_center_size(pos2(rect.left() + 8.5, y), vec2(9.0, 9.0)), ink, -FRAC_PI_2 * shut);
    let name = p.text(pos2(rect.left() + 17.0, y), Align2::LEFT_CENTER, if voice { "VOICE CHANNELS" } else { "TEXT CHANNELS" }, theme::bold_font(11.5), ink);
    let n = if voice { in_calls(s, &out) } else { 0 };
    let mut tip = String::new();
    if n > 0 {
        let icon = Rect::from_center_size(pos2(name.right() + 15.0, y), vec2(14.0, 14.0));
        icons::people(p, icon, theme::ONLINE());
        p.text(pos2(icon.right() + 3.0, y), Align2::LEFT_CENTER, n.to_string(), theme::bold_font(11.5), theme::ONLINE());
        tip = who_is_in(s, &out);
    }
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::CollapsingHeader, true, if voice { "Voice channels" } else { "Text channels" }));
    (resp.clicked(), rect)
}

/// Who's in which of the channels left `out`, a line each, for the number's tip.
fn who_is_in(s: &ServerView, out: impl Fn(&Channel) -> bool) -> String {
    let mut lines = Vec::new();
    for c in s.channels.iter().filter(|c| c.kind == ChannelKind::Voice && out(c)) {
        let mut names: Vec<String> = s.voice_in(c.id).iter().map(|p| s.member_name(&p.user_id)).collect();
        names.dedup();
        if names.is_empty() {
            continue;
        }
        let more = names.len().saturating_sub(12);
        names.truncate(12);
        let and = if more > 0 { format!(" and {more} more") } else { String::new() };
        lines.push(format!("{}: {}{and}", c.name, names.join(", ")));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_proto::control::VoiceParticipant;

    #[test]
    fn folded_channels_keep_whats_open_and_whats_new() {
        let mut st = AppState::default();
        let mut s = ServerView::new("k".into(), "K".into(), String::new());
        let c = |id: i64, kind: ChannelKind| Channel { id, name: "c".into(), kind, ..Default::default() };
        let (text, voice) = (c(1, ChannelKind::Text), c(2, ChannelKind::Voice));
        assert!(!left_out(&st, &s, &text, false));
        st.shown.entry("k".into()).or_default().fold(ChannelKind::Text, true);
        assert!(left_out(&st, &s, &text, false) && !left_out(&st, &s, &voice, false));
        assert!(!left_out(&st, &s, &text, true), "the open one stays");
        s.unread.insert(1);
        assert!(!left_out(&st, &s, &text, false), "so does one with something new");
        st.muted_channels.insert(("k".into(), 1));
        assert!(left_out(&st, &s, &text, false), "unless it's muted");
        s.mentions.insert(1, 1);
        assert!(!left_out(&st, &s, &text, false), "but a mention's always seen");
        // Hiding muted ones: only those muted by themselves, whether their part's folded or not.
        s.mentions.clear();
        st.shown.entry("k".into()).or_default().fold(ChannelKind::Text, false);
        assert!(!left_out(&st, &s, &text, false));
        st.shown.entry("k".into()).or_default().hide_muted = true;
        assert!(left_out(&st, &s, &text, false) && !left_out(&st, &s, &voice, false));
        st.muted_servers.insert("k".into());
        assert!(!left_out(&st, &s, &voice, false), "a muted server isn't emptied");
    }

    /// Whoever's online is under their role's name; Online is for those with none.
    #[test]
    fn everyone_online_is_under_their_role() {
        use pyr_proto::control::{RoleDef, RoleId};
        let mut s = ServerView::new("k".into(), "Brethren".into(), String::new());
        // (As the server gives them: the highest first.)
        for (id, name, hoist) in [(5, "Event winner", false), (4, "Tribunus", true), (3, "Centurion", false), (2, "Recruit", true), (1, "Nobody's", true)] {
            s.roles.push(RoleDef { id, name: name.into(), color: 0, position: id as i32, perms: 0, hoist });
        }
        let mut add = |name: &str, online: bool, roles: &[RoleId]| {
            let m: Member = serde_json::from_value(serde_json::json!({"user_id": name, "name": name, "role": "member", "online": online, "roles": roles})).unwrap();
            s.members.insert(name.into(), m);
        };
        add("gonz", true, &[4]);
        // (A higher role that isn't set to have its people under it doesn't take them from one that is.)
        add("bongo", true, &[4, 5]);
        add("prog", true, &[3]);
        add("theo", true, &[3, 5]);
        add("rae", true, &[2, 4]);
        add("mara", true, &[]);
        // (A role that's gone from the server is none.)
        add("ivo", true, &[77]);
        add("kai", false, &[4]);
        let mut members: Vec<&Member> = s.members.values().collect();
        members.sort_by(|a, b| a.name.cmp(&b.name));
        let said: Vec<String> = people(&s, &members).iter().map(|g| format!("{} — {}: {}{}", g.label, g.people.len(), g.people.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(" "), if g.online { "" } else { " (away)" })).collect();
        assert_eq!(said, ["EVENT WINNER — 1: theo", "TRIBUNUS — 3: bongo gonz rae", "CENTURION — 1: prog", "ONLINE — 2: ivo mara", "OFFLINE — 1: kai (away)"]);
        // A server with no roles is Online and Offline, as ever.
        s.roles.clear();
        let members: Vec<&Member> = s.members.values().collect();
        assert_eq!(people(&s, &members).iter().map(|g| (g.label.as_str(), g.people.len())).collect::<Vec<_>>(), [("ONLINE", 7), ("OFFLINE", 1)]);
    }

    #[test]
    fn the_number_is_of_people_in_calls_here() {
        let mut s = ServerView::new("k".into(), "Test Camp".into(), String::new());
        assert_eq!(in_calls(&s, |_| true), 0);
        for (id, name, kind) in [(1, "general", ChannelKind::Text), (2, "Lounge", ChannelKind::Voice), (3, "Gaming", ChannelKind::Voice)] {
            s.channels.push(Channel { id, name: name.into(), kind, ..Default::default() });
        }
        let mut put = |session: u32, who: &str, channel_id: i64| {
            let p: VoiceParticipant = serde_json::from_value(serde_json::json!({"session": session, "user_id": who, "channel_id": channel_id, "self_mute": false, "self_deaf": false, "e2ee_pub": "", "e2ee_sig": ""})).unwrap();
            s.voice.insert(session, p);
        };
        put(1, "blue", 2);
        put(2, "mag", 2);
        put(3, "prog", 3);
        // (The same person from another PC is one; a call in a private conversation, or a channel I can't
        // see, isn't one of these.)
        put(4, "mag", 3);
        put(5, "gonz", 99);
        assert_eq!(in_calls(&s, |_| true), 3);
        assert_eq!(who_is_in(&s, |_| true).lines().count(), 2);
        // Only those in the channels that aren't shown are counted: the Lounge is (I'm in it, say).
        assert_eq!((in_calls(&s, |c| c.id != 2), who_is_in(&s, |c| c.id != 2).lines().count()), (2, 1));
        assert_eq!(in_calls(&s, |_| false), 0);
    }
}
