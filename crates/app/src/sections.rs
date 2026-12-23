//! The parts of a server's channel list, text and voice, each under a heading that folds it away and
//! opens it again, as Discord's categories do (0.16.25, Blue: "allow channels to minimize/maximize like
//! Discord. when the channel is hidden, show the number of people in the call").
//!
//! Folded, the text channels leave the one you're reading, and any with something new, in view. The voice
//! channels go altogether, and the heading says how many people are in calls there: a green sign of them,
//! and the number. (The call you're in is still in the panel at the bottom left, wherever you are.) Which
//! are folded is kept on this PC, for each server (`Engine::change_shown`).

use eframe::egui::{self, Align2, Color32, Rect, Sense, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_proto::control::ChannelKind;

use crate::{icons, theme};

/// How tall a heading is.
const HEADER: f32 = 22.0;

/// Whether a channel stays in view with its part of the list folded: the text channel you're reading, and
/// one with something new in it.
pub fn stays(kind: ChannelKind, reading: bool, news: bool) -> bool {
    kind == ChannelKind::Text && (reading || news)
}

/// How many people are in calls in the voice channels I can see here (each once, however many of theirs
/// are in).
pub fn in_calls(s: &ServerView) -> usize {
    let mut who: Vec<&str> = s.voice.values().filter(|p| s.channels.iter().any(|c| c.id == p.channel_id && c.kind == ChannelKind::Voice)).map(|p| p.user_id.as_str()).collect();
    who.sort_unstable();
    who.dedup();
    who.len()
}

/// The heading of a part of the list: its arrow, its name, and for voice channels folded away how many
/// people are in calls in them. Whether it was clicked, to fold it or open it; and where it is.
pub fn header(ui: &mut egui::Ui, s: &ServerView, kind: ChannelKind, folded: bool) -> (bool, Rect) {
    let voice = kind == ChannelKind::Voice;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), HEADER), Sense::click());
    let y = rect.center().y;
    let hot = resp.hovered();
    // (Something said in a voice channel's chat, out of sight: its name's as bright as an unread one's.)
    let news = voice && folded && s.channels.iter().any(|c| c.kind == kind && (s.unread.contains(&c.id) || s.mentions.get(&c.id).is_some_and(|n| *n > 0)));
    let ink = if hot || news { theme::TEXT() } else { theme::DIM() };
    let p = ui.painter();
    // The arrow turns as it folds.
    let shut = ui.ctx().animate_bool_with_time(resp.id.with("shut"), folded, 0.12);
    arrow(p, pos2(rect.left() + 8.5, y), -std::f32::consts::FRAC_PI_2 * shut, 1.0, ink);
    let name = p.text(pos2(rect.left() + 16.0, y), Align2::LEFT_CENTER, if voice { "VOICE CHANNELS" } else { "TEXT CHANNELS" }, theme::bold_font(11.5), ink);
    let n = if voice && folded { in_calls(s) } else { 0 };
    let mut tip = String::new();
    if n > 0 {
        let icon = Rect::from_center_size(pos2(name.right() + 15.0, y), vec2(14.0, 14.0));
        icons::people(p, icon, theme::ONLINE());
        p.text(pos2(icon.right() + 3.0, y), Align2::LEFT_CENTER, n.to_string(), theme::bold_font(11.5), theme::ONLINE());
        tip = who_is_in(s);
    }
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::CollapsingHeader, true, if voice { "Voice channels" } else { "Text channels" }));
    (resp.clicked(), rect)
}

/// Who's in which channel, a line each, for the number's tip.
fn who_is_in(s: &ServerView) -> String {
    let mut lines = Vec::new();
    for c in s.channels.iter().filter(|c| c.kind == ChannelKind::Voice) {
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

/// The arrow by a name that opens and shuts something: pointing down, or `turn`ed from there.
pub fn arrow(p: &egui::Painter, c: egui::Pos2, turn: f32, size: f32, ink: Color32) {
    let (sn, cs) = turn.sin_cos();
    let at = |x: f32, y: f32| c + vec2(x * cs - y * sn, x * sn + y * cs) * size;
    p.line(vec![at(-3.2, -1.7), at(0.0, 1.7), at(3.2, -1.7)], egui::Stroke::new(1.4f32 * size.max(1.0), ink));
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_proto::control::{Channel, VoiceParticipant};

    #[test]
    fn folded_text_channels_keep_what_you_read_and_whats_new() {
        assert!(stays(ChannelKind::Text, true, false) && stays(ChannelKind::Text, false, true));
        assert!(!stays(ChannelKind::Text, false, false));
        // (Voice channels go altogether: their heading says who's there.)
        assert!([(true, true), (true, false), (false, true), (false, false)].iter().all(|(r, n)| !stays(ChannelKind::Voice, *r, *n)));
    }

    #[test]
    fn the_number_is_of_people_in_calls_here() {
        let mut s = ServerView::new("k".into(), "Test Camp".into(), String::new());
        assert_eq!(in_calls(&s), 0);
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
        assert_eq!(in_calls(&s), 3);
        assert_eq!(who_is_in(&s).lines().count(), 2);
    }
}
