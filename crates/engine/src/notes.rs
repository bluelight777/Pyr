//! What's said outside Pyr's window of a message that pings me (0.17.1): who wrote, where, and what, on a line. It goes to the desktop while Pyr's window
//! isn't in front: from the icon by the clock on Windows, by the desktop's own notices on Linux. (Blue, Dec 26: "when someone gets a message it doesn't
//! always give a notification in Pyr". Behind another window there was its sound, and nothing to see but a dot on the taskbar.)

use pyr_proto::control::{Attachment, ChannelId, Message};

/// How much is said of what's written (a notice has room for a few lines).
const MOST: usize = 180;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// Where a click on it goes: which server, and which conversation there, if it's of one.
    pub server: String,
    pub channel: Option<ChannelId>,
    /// "Mara", "Mara in Raid night", "Mara in #general".
    pub title: String,
    pub text: String,
    /// And that without a word of what's written.
    pub bare: String,
    /// It's to me: a direct message, a group's, one that mentions me, somebody asking me something.
    pub to_me: bool,
}

impl Note {
    /// Of a message in a conversation called `place` (none: a direct message).
    pub(crate) fn of(server: &str, m: &Message, who: &str, place: Option<&str>, private: bool, mention: bool) -> Note {
        let bare = if private {
            "Sent you a message."
        } else if mention {
            "Mentioned you."
        } else {
            "New message."
        };
        Note {
            server: server.to_string(),
            channel: Some(m.channel_id),
            title: place.map_or_else(|| who.to_string(), |p| format!("{who} in {p}")),
            text: says(m).unwrap_or_else(|| bare.to_string()),
            bare: bare.to_string(),
            to_me: private || mention,
        }
    }

    /// Something that isn't a message's: somebody asks me to come along, or to be friends.
    pub(crate) fn asks(server: &str, who: String, what: String) -> Note {
        Note { server: server.to_string(), channel: None, title: who, text: what.clone(), bare: what, to_me: true }
    }

    /// Of what came while there was no connection: from these people in their own conversations with me (or groups), and in these channels. It's known by
    /// what's newest in each, and not by its words.
    pub(crate) fn missed(server: &str, channel: ChannelId, people: &[String], channels: &[String]) -> Note {
        const WHILE: &str = "while Pyr was reconnecting.";
        let (title, text) = match (people, channels) {
            ([one], []) => (one.clone(), format!("Sent you a message {WHILE}")),
            ([], [one]) => (one.clone(), format!("New messages came in {WHILE}")),
            _ => {
                let all: Vec<&str> = people.iter().chain(channels).map(String::as_str).collect();
                let (named, more) = (&all[..all.len().min(3)], all.len().saturating_sub(3));
                let named = if more > 0 { format!("{} and {more} more", named.join(", ")) } else { and(named) };
                ("New messages".to_string(), format!("They came in {WHILE} {named}."))
            }
        };
        Note { server: server.to_string(), channel: Some(channel), title, bare: text.clone(), text, to_me: !people.is_empty() }
    }

    /// As it's said where others may see it, or nothing of what's written is to be shown.
    pub(crate) fn without_words(self) -> Note {
        Note { text: self.bare.clone(), ..self }
    }
}

fn and(names: &[&str]) -> String {
    match names {
        [all @ .., last] if !all.is_empty() => format!("{} and {last}", all.join(", ")),
        _ => names.concat(),
    }
}

/// What's in it, in a line (none: it can't be read here, or not yet).
fn says(m: &Message) -> Option<String> {
    let text = line(&m.content);
    if gif(&text) {
        return Some("Sent a GIF.".into());
    }
    if !text.is_empty() {
        return Some(text);
    }
    let files: Vec<&Attachment> = m.attachments.iter().collect();
    let kind = |of: &str| !files.is_empty() && files.iter().all(|a| a.parts == 0 && a.mime.starts_with(of));
    Some(match files.as_slice() {
        [] => return None,
        [f] if f.parts > 0 => {
            let said = crate::studio::sent(&f.name);
            let mut c = said.chars();
            c.next().map_or(String::new(), |first| first.to_uppercase().chain(c).collect())
        }
        [_] if kind("video/") => "Sent a video.".into(),
        [_] if kind("audio/") => "Sent a sound.".into(),
        [_] => "Sent a picture.".into(),
        all if kind("image/") => format!("Sent {} pictures.", all.len()),
        all => format!("Sent {} files.", all.len()),
    })
}

/// What's written, on one line and no longer than there's room for, and without the marks for bold and the like.
fn line(content: &str) -> String {
    // (The language named after a block of code's three marks isn't something they wrote.)
    let mut plain = String::with_capacity(content.len().min(4 * MOST));
    for (i, part) in content.split("```").enumerate() {
        let part = match part.split_once('\n') {
            Some((lang, code)) if i % 2 == 1 && !lang.is_empty() && lang.chars().all(|c| c.is_ascii_alphanumeric() || "+-#".contains(c)) => code,
            _ => part,
        };
        plain.push_str(part);
        plain.push(' ');
    }
    let plain = plain.replace("**", "").replace("~~", "").replace('`', "");
    let mut out = String::new();
    for word in plain.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
        if out.chars().count() > MOST {
            return out.chars().take(MOST - 1).chain(['…']).collect();
        }
    }
    out
}

/// Whether that's a GIF's address and nothing else: it shows as the GIF.
fn gif(text: &str) -> bool {
    let Some(at) = text.strip_prefix("https://").filter(|t| !t.contains(' ')) else { return false };
    let (host, path) = at.split_once('/').unwrap_or((at, ""));
    let of = |site: &str| host == site || host.strip_suffix(site).is_some_and(|h| h.ends_with('.'));
    of("giphy.com") || of("tenor.com") || path.split(['?', '#']).next().is_some_and(|p| p.to_ascii_lowercase().ends_with(".gif"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(content: &str, files: &[(&str, &str, u32)]) -> Message {
        let m = serde_json::json!({ "id": 7, "channel_id": 3, "author": "kit", "content": content, "created_at": 1 });
        let mut m: Message = serde_json::from_value(m).unwrap();
        m.attachments = files.iter().map(|(name, mime, parts)| Attachment { id: "f".into(), name: (*name).into(), mime: (*mime).into(), size: 1, width: 0, height: 0, parts: *parts, expired: false }).collect();
        m
    }

    #[test]
    fn who_where_and_what() {
        let n = Note::of("camp", &msg("Are you **coming**?\n\nWe start at `9`", &[]), "Mara", None, true, false);
        assert_eq!((n.title.as_str(), n.text.as_str(), n.to_me), ("Mara", "Are you coming? We start at 9", true));
        assert_eq!((n.server.as_str(), n.channel), ("camp", Some(3)));
        let n = Note::of("camp", &msg("hi", &[]), "Mara", Some("#general"), false, false);
        assert_eq!((n.title.as_str(), n.to_me), ("Mara in #general", false));
        assert!(Note::of("camp", &msg("@Theo hi", &[]), "Mara", Some("#general"), false, true).to_me);
        // Nothing of what's written, and still who and where.
        let n = n.without_words();
        assert_eq!((n.title.as_str(), n.text.as_str()), ("Mara in #general", "New message."));
    }

    #[test]
    fn what_there_is_to_say_of_one_with_no_words() {
        let said = |m: &Message| Note::of("camp", m, "Mara", None, true, false).text;
        assert_eq!(said(&msg("", &[("a.png", "image/png", 0)])), "Sent a picture.");
        assert_eq!(said(&msg("", &[("a.png", "image/png", 0), ("b.png", "image/png", 0)])), "Sent 2 pictures.");
        assert_eq!(said(&msg("", &[("a.mp4", "video/mp4", 0)])), "Sent a video.");
        assert_eq!(said(&msg("", &[("notes.zip", "application/zip", 2)])), "Sent a file: notes.zip");
        assert_eq!(said(&msg("https://media.giphy.com/media/abc/giphy.gif?w=1&h=1", &[])), "Sent a GIF.");
        assert_eq!(said(&msg("https://tenor.com/view/x-123", &[])), "Sent a GIF.");
        assert_eq!(said(&msg("https://nottenor.com/view", &[])), "https://nottenor.com/view");
        assert_eq!(said(&msg("look https://i.example.com/a.gif", &[])), "look https://i.example.com/a.gif");
        // One that can't be opened here (yet): that there's one.
        assert_eq!(said(&msg("", &[])), "Sent you a message.");
    }

    #[test]
    fn a_long_one_is_cut_and_code_is_only_its_code() {
        let long = "wood ".repeat(400);
        let l = line(&long);
        assert!(l.chars().count() == MOST && l.ends_with('…') && l.starts_with("wood wood"), "{l}");
        assert_eq!(line(&"é".repeat(500)).chars().count(), MOST);
        assert_eq!(line("see:\n```rust\nlet x = 1;\n```\nok"), "see: let x = 1; ok");
        assert_eq!(line("```\nplain words\n```"), "plain words");
        assert_eq!(line("snake_case and 2 * 3"), "snake_case and 2 * 3");
    }

    #[test]
    fn what_came_while_it_was_reconnecting() {
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let n = Note::missed("camp", 3, &s(&["Mara"]), &[]);
        assert_eq!((n.title.as_str(), n.text.as_str(), n.to_me), ("Mara", "Sent you a message while Pyr was reconnecting.", true));
        let n = Note::missed("camp", 3, &[], &s(&["#general"]));
        assert_eq!((n.title.as_str(), n.text.as_str(), n.to_me), ("#general", "New messages came in while Pyr was reconnecting.", false));
        let n = Note::missed("camp", 3, &s(&["Mara"]), &s(&["#general"]));
        assert_eq!((n.title.as_str(), n.text.as_str()), ("New messages", "They came in while Pyr was reconnecting. Mara and #general."));
        let n = Note::missed("camp", 3, &s(&["Mara", "Kit"]), &s(&["#general", "#clips", "#news"]));
        assert_eq!(n.text, "They came in while Pyr was reconnecting. Mara, Kit, #general and 2 more.");
    }
}
