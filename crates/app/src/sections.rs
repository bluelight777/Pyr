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
use pyr_proto::control::{Channel, ChannelKind};

use crate::{icons, theme};

/// How tall a heading is.
const HEADER: f32 = 22.0;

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
