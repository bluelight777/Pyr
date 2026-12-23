//! What's said on a share you're watching (0.16.24): its size and pictures a second, as ever, and when
//! few come, why. Its sender knows, and says so in the video (`pyr_engine::video::note`). Pointing at it
//! says the rest: Blue, Dec 23, of Gonz's share at "720p · 8 fps": "this is what Gonz's is running at right
//! now", and nobody could tell what was slow without commands run on his PC.

use pyr_engine::video::note::{Note, Why};

pub struct Said {
    /// On the share.
    pub label: String,
    /// It's held back by something: not as it should be.
    pub held: bool,
    /// Pointed at.
    pub more: String,
}

/// Fewer pictures a second than this are looked into.
const FEW: f32 = 24.0;

/// For the share of `name`, `height` rows of it, `fps` pictures a second shown here. `room`: the label can
/// be long. `who`: whose road a session's is ("your", "Mag's").
pub fn said(name: &str, height: u32, fps: f32, note: Option<&Note>, room: bool, who: impl Fn(u32) -> Option<String>) -> Said {
    let plain = format!("{height}p · {fps:.0} fps");
    let Some(n) = note else {
        let more = format!("{name}'s screen, {height}p, {fps:.0} pictures a second.\nTheir Pyr is older than 0.16.24, so it doesn't say how it's going.");
        return Said { label: plain, held: false, more };
    };
    let few = fps < FEW.min(n.fps as f32 * 0.8);
    let whose = n.whose.and_then(&who);
    let road = match n.road.as_str() {
        "" => String::new(),
        "loss" => format!("{name}'s connection is losing some of what it sends."),
        "viewer_loss" => format!("{} connection is losing some of what's sent.", capital(whose.as_deref().unwrap_or("a viewer's"))),
        r if r.starts_with("viewer") => format!("{} connection can't take more right now.", capital(whose.as_deref().unwrap_or("a viewer's"))),
        _ => format!("{name}'s connection can't take more right now."),
    };
    let (short, why) = match n.why {
        // (Fewer than were sent get here: the road between, or this PC.)
        Why::Fine if few => ("", format!("{name} is sending {} a second, and only {fps:.0} get here in time.", n.sent)),
        Why::Fine | Why::Else => ("", String::new()),
        Why::Still => ("still", "Not much is moving on it, so only a few pictures are sent.".to_string()),
        Why::Capture => {
            let shows = n.shown.map_or("more".to_string(), |s| format!("{s} pictures a second"));
            ("busy graphics card", format!("The screen shows {shows}, and {} can be captured: {name}'s graphics card is busy.", n.came))
        }
        Why::Encoder => ("slow to encode", format!("{name}'s PC can't encode it any faster: {} pictures a second were captured.", n.came)),
        Why::Road => ("slow connection", if road.is_empty() { format!("{name}'s connection is behind.") } else { road.clone() }),
    };
    let held = matches!(n.why, Why::Capture | Why::Encoder | Why::Road) && few;
    let label = match n.why {
        Why::Still if few => format!("{height}p · still"),
        _ if held && room => format!("{plain} · {short}"),
        _ => plain,
    };
    let mut more = vec![format!("{name}'s screen, {} × {}, sent at {height}p", n.size.0, n.size.1)];
    more.push(format!("{} of {} pictures a second · {:.1} of {:.1} Mbps", n.sent, n.fps, n.kbps as f32 / 1000.0, n.of_kbps as f32 / 1000.0));
    if !why.is_empty() {
        more.push(why);
    }
    // (Softer than it could be, though its pictures all come.)
    if !road.is_empty() && !matches!(n.why, Why::Road | Why::Still) {
        more.push(road);
    }
    let by = match n.by.as_str() {
        "" | "the processor" => "encoded by the processor".to_string(),
        card => format!("encoded by {card}{}", if n.way.is_empty() || n.way == "steady" { String::new() } else { format!(" ({})", n.way) }),
    };
    more.push(format!("Pyr {} · {by}{}", n.pyr, if n.eyes == "copy" { " · copied from the screen" } else { "" }));
    Said { label, held, more: more.join("\n") }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(why: Why, came: u32, sent: u32) -> Note {
        Note {
            pyr: "0.16.24".into(),
            why,
            came,
            sent,
            fps: 30,
            eyes: "windows".into(),
            by: "AMD".into(),
            way: "best".into(),
            size: (2560, 1440),
            kbps: 1900,
            of_kbps: 4000,
            ..Default::default()
        }
    }

    fn who(s: u32) -> Option<String> {
        [(4, "your"), (5, "Mag's")].iter().find(|p| p.0 == s).map(|p| p.1.to_string())
    }

    /// Gonz's share, Dec 23, as it would have been said each time.
    #[test]
    fn a_share_says_whats_slow_about_it() {
        // On 0.16.22: 8 a second, his setting 720p at 30.
        let n = Note { shown: Some(58), ..note(Why::Capture, 8, 8) };
        let s = said("Gonz", 720, 8.0, Some(&n), true, who);
        assert_eq!((s.label.as_str(), s.held), ("720p · 8 fps · busy graphics card", true));
        assert!(s.more.contains("The screen shows 58 pictures a second, and 8 can be captured: Gonz's graphics card is busy."), "{}", s.more);
        // On 0.16.23 at 1080p: his connection, or whoever's it was.
        for (road, whose, says) in [
            ("queue", None, "Gonz's connection can't take more right now."),
            ("viewer", Some(5), "Mag's connection can't take more right now."),
            ("viewer", Some(4), "Your connection can't take more right now."),
            ("viewer", Some(9), "A viewer's connection can't take more right now."),
            ("viewer_loss", Some(5), "Mag's connection is losing some of what's sent."),
        ] {
            let n = Note { road: road.into(), whose, ..note(Why::Road, 60, 15) };
            let s = said("Gonz", 1080, 15.0, Some(&n), true, who);
            assert_eq!(s.label, "1080p · 15 fps · slow connection");
            assert!(s.more.contains(says) && s.more.contains("15 of 30 pictures a second · 1.9 of 4.0 Mbps"), "{}", s.more);
            assert_eq!(s.more.matches("connection").count(), 1, "said once: {}", s.more);
        }
        // No room for it on a small one.
        let n = Note { road: "late".into(), ..note(Why::Road, 60, 15) };
        assert_eq!(said("Gonz", 1080, 15.0, Some(&n), false, who).label, "1080p · 15 fps");
    }

    #[test]
    fn a_still_screen_and_a_good_share_arent_called_slow() {
        let s = said("Gonz", 720, 8.0, Some(&note(Why::Still, 8, 8)), true, who);
        assert_eq!((s.label.as_str(), s.held), ("720p · still", false));
        assert!(s.more.contains("Not much is moving"));
        let s = said("Gonz", 1080, 30.0, Some(&note(Why::Fine, 60, 30)), true, who);
        assert_eq!((s.label.as_str(), s.held), ("1080p · 30 fps", false));
        assert!(s.more.ends_with("Pyr 0.16.24 · encoded by AMD (best)"), "{}", s.more);
        // Sent well, and it doesn't get here so.
        let s = said("Gonz", 1080, 11.0, Some(&note(Why::Fine, 60, 30)), true, who);
        assert!(s.more.contains("Gonz is sending 30 a second, and only 11 get here in time."));
        // A softer picture, all its pictures there.
        let s = said("Gonz", 1080, 30.0, Some(&Note { road: "viewer".into(), whose: Some(5), ..note(Why::Fine, 60, 30) }), true, who);
        assert!(!s.held && s.more.contains("Mag's connection can't take more right now."), "{}", s.more);
    }

    #[test]
    fn an_older_pyrs_share_is_shown_as_ever() {
        let s = said("Gonz", 720, 8.0, None, true, who);
        assert_eq!((s.label.as_str(), s.held), ("720p · 8 fps", false));
        assert!(s.more.contains("older than 0.16.24"));
    }
}
