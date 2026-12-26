//! Polls in the chat (0.17.0): a message that goes `📊 **question**`, then its answers line by line, each after its number. The Polls plugin
//! writes one, and so can anyone by hand, or a bot. It's shown as a poll: a press votes, and each answer fills up with those who are for it.
//!
//! The votes are the message's own reactions with those numbers. So whoever's on an older Pyr sees the words, and votes by pressing a number
//! under them.

use eframe::egui::{self, Id, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::state::{AppState, ServerView};
use pyr_proto::control::{Message, Reaction};

use crate::app::{Act, PyrApp, avatar};
use crate::{emoji, icons, theme};

const NUMBERS: [&str; 9] = ["1️⃣", "2️⃣", "3️⃣", "4️⃣", "5️⃣", "6️⃣", "7️⃣", "8️⃣", "9️⃣"];

/// How wide one is at most, and how many of those who're for an answer are seen beside it.
const WIDE: f32 = 440.0;
const FACES: usize = 4;
/// How long whoever asked is still at pressing the numbers for the others to find (seconds): each of those comes on its own.
const PRESSING: f64 = 1.5;

#[derive(Debug, PartialEq)]
pub struct Poll<'a> {
    pub question: &'a str,
    pub answers: Vec<&'a str>,
}

/// Which number something begins with (from 0), and what comes after it. (With the mark that asks for a color emoji, or without.)
fn numbered(s: &str) -> Option<(usize, &str)> {
    let n = s.chars().next()?.to_digit(10).filter(|n| *n > 0)?;
    let rest = &s[1..];
    let rest = rest.strip_prefix('\u{fe0f}').unwrap_or(rest).strip_prefix('\u{20e3}')?;
    Some((n as usize - 1, rest.trim_start_matches('\u{fe0f}').trim()))
}

/// The poll a message is, if it's one and nothing besides. (One of a server's GIFs in it is shown under what's written: that's a message as any other, with its numbers under it.)
pub fn of(text: &str) -> Option<Poll<'_>> {
    let mut lines = text.trim().strip_prefix('📊')?.lines().map(str::trim);
    if !pyr_proto::control::server_gif_tokens(text).is_empty() {
        return None;
    }
    let question = lines.next()?.trim_start_matches('\u{fe0f}').trim();
    let question = question.strip_prefix("**").and_then(|q| q.strip_suffix("**")).unwrap_or(question).trim();
    let mut answers = Vec::new();
    for line in lines.filter(|l| !l.is_empty()) {
        match numbered(line) {
            Some((n, words)) if n == answers.len() && !words.is_empty() => answers.push(words),
            _ => return None,
        }
    }
    (!question.is_empty() && answers.len() > 1).then_some(Poll { question, answers })
}

/// Which of a poll's `n` answers a reaction's for.
fn answer_of(emoji: &str, n: usize) -> Option<usize> {
    numbered(emoji).filter(|(i, rest)| *i < n && rest.is_empty()).map(|(i, _)| i)
}

/// Whether a reaction's one of a poll's votes, and is in the poll and not under it.
pub fn is_vote(emoji: &str, p: &Poll) -> bool {
    answer_of(emoji, p.answers.len()).is_some()
}

/// Who has pressed what: for each answer, those who have.
fn pressed(m: &Message, n: usize) -> Vec<Vec<&String>> {
    let mut by: Vec<Vec<&String>> = vec![Vec::new(); n];
    for r in &m.reactions {
        if let Some(i) = answer_of(&r.emoji, n) {
            for u in &r.users {
                if !by[i].contains(&u) {
                    by[i].push(u);
                }
            }
        }
    }
    by
}

/// Who's for each answer. Whoever asked pressed all the numbers, for the others to find (`react` in the plugin): that's no vote. Theirs is when
/// it's one alone. (`still`: they may be at pressing them yet.)
fn votes<'a>(m: &'a Message, n: usize, still: bool) -> Vec<Vec<&'a String>> {
    let mut by = pressed(m, n);
    if still || by.iter().filter(|v| v.iter().any(|u| **u == m.author)).count() != 1 {
        by.iter_mut().for_each(|v| v.retain(|u| **u != m.author));
    }
    by
}

/// What pressing answer `i` does: which numbers of mine come (true) and go. A vote's for one answer: it moves to the one that's pressed, and
/// pressed again it's taken back. (Whoever asked has all of them pressed again then.)
fn press(m: &Message, n: usize, me: &str, i: usize) -> Vec<(String, bool)> {
    let mine: Vec<bool> = pressed(m, n).iter().map(|v| v.iter().any(|u| *u == me)).collect();
    let back = mine[i] && mine.iter().filter(|m| **m).count() == 1;
    let wanted = |k: usize| if back { m.author == me } else { k == i };
    let said = |k: usize, add: bool| {
        // (By the very emoji that's there: with the mark or without.)
        let there = m.reactions.iter().find(|r| answer_of(&r.emoji, n) == Some(k) && (add || r.users.iter().any(|u| u == me)));
        there.map_or_else(|| NUMBERS[k].to_string(), |r| r.emoji.clone())
    };
    let come = (0..n).filter(|k| wanted(*k) && !mine[*k]).map(|k| (said(k, true), true));
    let go = (0..n).filter(|k| !wanted(*k) && mine[*k]).map(|k| (said(k, false), false));
    come.chain(go).collect()
}

/// A message as `who` would have sent it, with what's under it: for where there's none in a channel (the Studio, a test).
pub fn message(who: &str, text: &str, under: &[(&str, &[&str])]) -> Message {
    let reactions = under.iter().map(|(e, us)| Reaction { emoji: e.to_string(), users: us.iter().map(|u| u.to_string()).collect() }).collect();
    Message {
        id: 0,
        channel_id: 0,
        author: who.into(),
        content: text.into(),
        created_at: 0,
        edited_at: None,
        reply_to: None,
        reactions,
        attachments: Vec::new(),
        sealed: None,
        lock: Default::default(),
        held: Vec::new(),
        lost: 0,
        links: Vec::new(),
        forward: None,
    }
}

/// What's remembered of one that's on screen: how many numbers whoever asked had pressed, when that last went up, when I last pressed an answer,
/// and which.
#[derive(Clone, Copy)]
struct Seen {
    asked: usize,
    up: f64,
    at: f64,
    which: usize,
}

impl PyrApp {
    /// A message that's a poll, as one. (`m`: none for one that's still on its way. `live`: it can be pressed.)
    pub(crate) fn poll_card(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, m: Option<&Message>, poll: &Poll, live: bool, acts: &mut Vec<Act>) {
        let n = poll.answers.len();
        let id = Id::new(("poll", &s.key, m.map(|m| m.id)));
        let now = ui.input(|i| i.time);
        let mut seen = Seen { asked: usize::MAX, up: f64::MIN, at: f64::MIN, which: 0 };
        let (mut by, mut mine) = (vec![Vec::new(); n], None);
        if let Some(m) = m {
            seen = ui.data(|d| d.get_temp(id)).unwrap_or(seen);
            let asked = pressed(m, n).iter().filter(|v| v.iter().any(|u| **u == m.author)).count();
            // (Not when it was me who pressed one here just now: that's a vote.)
            if asked > seen.asked && now - seen.at > 5.0 {
                seen.up = now;
            }
            seen.asked = asked;
            let still = now - seen.up < PRESSING;
            if still {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((seen.up + PRESSING - now).max(0.05)));
            }
            by = votes(m, n, still);
            mine = by.iter().position(|v| v.iter().any(|u| **u == st.my_uid));
        }
        let all: usize = by.iter().map(Vec::len).sum();
        let most = by.iter().map(Vec::len).max().unwrap_or(0);
        let ctx = ui.ctx().clone();
        let key = s.key.clone();
        let mut chosen = None;
        egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(theme::r(10)).inner_margin(egui::Margin { left: 14, right: 14, top: 12, bottom: 10 }).show(ui, |ui| {
            ui.set_width((WIDE - 28.0).min(ui.available_width() - 28.0).max(120.0));
            ui.spacing_mut().item_spacing.y = 6.0;
            let wide = ui.available_width();
            let words = emoji::Laid::new(ui.painter(), poll.question, theme::bold_font(15.5), theme::TEXT(), wide - 28.0, 12);
            let (r, _) = ui.allocate_exact_size(vec2(wide, words.size().y.max(20.0)), Sense::hover());
            let icon = Rect::from_center_size(pos2(r.left() + 9.0, r.top() + words.first_line() / 2.0), vec2(18.0, 18.0));
            crate::studio::little::icon(ui.painter(), icon, "poll", theme::EMBER2());
            words.paint_with(ui.painter(), pos2(r.left() + 28.0, r.top()), &mut |id| self.custom_emoji_tex(&ctx, &key, id));
            ui.add_space(3.0);
            for (i, answer) in poll.answers.iter().enumerate() {
                let who = &by[i];
                let (chose, ahead) = (mine == Some(i), who.len() == most && most > 0);
                // How many there are, and the faces of the first few, at its right.
                let number = ui.painter().layout_no_wrap(who.len().to_string(), theme::bold_font(14.0), if chose { theme::EMBER2() } else if all > 0 { theme::TEXT() } else { theme::DIM() });
                let faces = if wide > 240.0 { who.len().min(FACES) } else { 0 };
                let right = 12.0 + number.size().x + if faces > 0 { 8.0 + 18.0 + (faces - 1) as f32 * 13.0 } else { 0.0 };
                let words = emoji::Laid::new(ui.painter(), answer, if ahead { theme::bold_font(14.0) } else { theme::font(14.5) }, theme::TEXT(), (wide - right - 50.0).max(40.0), 20);
                let (r, resp) = ui.allocate_exact_size(vec2(wide, (words.size().y + 16.0).max(36.0)), if live { Sense::click() } else { Sense::hover() });
                resp.widget_info(|| {
                    let votes = if who.len() == 1 { "1 vote".to_string() } else { format!("{} votes", who.len()) };
                    egui::WidgetInfo::selected(egui::WidgetType::RadioButton, live, chose, format!("{answer}, {votes}"))
                });
                let hot = ctx.animate_bool_with_time(resp.id.with("hot"), live && resp.hovered(), 0.08);
                let on = ctx.animate_bool_with_time(id.with(("on", i)), chose, 0.16);
                let part = if all == 0 { 0.0 } else { who.len() as f32 / all as f32 };
                let part = ctx.animate_value_with_time(id.with(("part", i)), part, 0.35);
                let (p, round) = (ui.painter().with_clip_rect(r.expand(3.0).intersect(ui.clip_rect())), theme::r(8));
                p.rect_filled(r, round, theme::mix(theme::mix(theme::ELEV(), theme::MAIN(), 0.75), theme::ELEV2(), hot));
                if part > 0.001 {
                    // (Its own corners at the left, and straight where it ends.)
                    let to = r.left() + (r.width() * part).max(4.0);
                    let fill = p.with_clip_rect(Rect::from_min_max(r.min, pos2(to, r.bottom())).intersect(p.clip_rect()));
                    fill.rect_filled(r, round, theme::EMBER().gamma_multiply(if chose || ahead { 0.36 } else { 0.2 } + 0.06 * hot));
                    if part < 0.995 {
                        p.vline(to - 0.5, r.top()..=r.bottom(), Stroke::new(1.0f32, theme::EMBER().gamma_multiply(0.35)));
                    }
                }
                if on > 0.0 {
                    p.rect_stroke(r, round, Stroke::new(1.5f32, theme::EMBER().gamma_multiply(on)), StrokeKind::Inside);
                }
                // Pressed: it says so at once, before the vote's come back from the server.
                let since = (now - seen.at) as f32;
                if live && seen.which == i && (0.0..0.4).contains(&since) {
                    let t = since / 0.4;
                    p.rect_stroke(r.expand(2.5 * t), round, Stroke::new(2.0f32, theme::EMBER2().gamma_multiply(1.0 - t)), StrokeKind::Outside);
                    ctx.request_repaint();
                }
                // The mark: a ring to press, and a check in it that lands with a little too much, and settles.
                let c = pos2(r.left() + 21.0, r.center().y);
                p.circle_stroke(c, 8.5, Stroke::new(1.5f32, theme::mix(theme::DIM(), theme::EMBER(), hot.max(on))));
                if on > 0.0 {
                    let big = 1.0 + 0.35 * (on * std::f32::consts::PI).sin();
                    p.circle_filled(c, 9.0 * on * big, theme::EMBER());
                    icons::tick(&p, Rect::from_center_size(c, vec2(12.0, 12.0) * on * big), theme::on_ember());
                }
                words.paint_with(&p, pos2(r.left() + 40.0, r.center().y - words.size().y / 2.0), &mut |id| self.custom_emoji_tex(&ctx, &key, id));
                let x = r.right() - 12.0 - number.size().x;
                p.galley(pos2(x, r.center().y - number.size().y / 2.0), number, theme::TEXT());
                for (k, u) in who.iter().take(faces).enumerate().rev() {
                    let c = pos2(x - 8.0 - 9.0 - (faces - 1 - k) as f32 * 13.0, r.center().y);
                    let face = self.face(&ctx, s, u);
                    p.circle_filled(c, 10.5, theme::ELEV());
                    avatar(&p, c, 9.0, u, &s.member_name(u), false, theme::ELEV(), face);
                }
                if let Some(m) = m.filter(|_| live && resp.secondary_clicked()) {
                    self.ui.sel.open_menu(&ctx, crate::links::links_in(answer).into_iter().next(), m.id);
                }
                if live {
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.clicked() {
                        chosen = Some(i);
                    }
                    if !who.is_empty() {
                        let first: Vec<String> = who.iter().take(20).map(|u| s.member_name(u)).collect();
                        let rest = who.len() - first.len();
                        let names = if rest > 0 { format!("{} and {rest} more", first.join(", ")) } else { first.join(", ") };
                        resp.on_hover_ui(|ui| _ = emoji::label(ui, &names, theme::font(13.0), theme::TEXT(), Some(280.0), &mut |_| None));
                    }
                }
            }
            let said = match all {
                _ if m.is_none() => "On its way…".to_string(),
                0 if live => "No votes yet. Press one.".to_string(),
                0 => "No votes yet".to_string(),
                1 => "1 vote".to_string(),
                _ => format!("{all} votes"),
            };
            ui.label(RichText::new(said).font(theme::font(12.0)).color(theme::MUTED()));
        });
        if let Some(m) = m {
            if let Some(i) = chosen {
                (seen.at, seen.which, seen.up) = (now, i, f64::MIN);
                acts.extend(press(m, n, &st.my_uid, i).into_iter().map(|(emoji, add)| Act::React { key: key.clone(), id: m.id, emoji, add }));
                ctx.request_repaint();
            }
            ui.data_mut(|d| d.insert_temp(id, seen));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(under: &[(&str, &[&str])]) -> Message {
        super::message("blue", "📊 **Which night?**\n1️⃣ Friday\n2️⃣ Saturday\n3️⃣ Sunday", under)
    }

    #[test]
    fn a_poll_is_one_that_says_so_and_nothing_else() {
        let p = of("📊 **Which night?**\n1️⃣ Friday\n2️⃣ Saturday 🎉").unwrap();
        assert_eq!(p, Poll { question: "Which night?", answers: vec!["Friday", "Saturday 🎉"] });
        // By hand: no stars, a blank line, and the numbers without the mark that colors them.
        let p = of("  📊 Which night?\n\n1\u{20e3}  Friday\n2\u{20e3}Saturday\n").unwrap();
        assert_eq!((p.question, p.answers), ("Which night?", vec!["Friday", "Saturday"]));
        for no in [
            "",
            "📊",
            "📊 **Which night?**",
            "📊 **Which night?**\n1️⃣ Friday",
            "**Which night?**\n1️⃣ Friday\n2️⃣ Saturday",
            "📊 **Which night?**\n1️⃣ Friday\n3️⃣ Sunday",
            "📊 **Which night?**\n2️⃣ Saturday\n1️⃣ Friday",
            "📊 **Which night?**\n1️⃣ Friday\n2️⃣",
            "📊 **Which night?**\n1️⃣ Friday\n2️⃣ Saturday\nI can't on Friday",
            "📊\n1️⃣ Friday\n2️⃣ Saturday",
            "📊 The numbers are in: 1 and 2\n1 of these\n2 of those",
        ] {
            assert_eq!(of(no), None, "{no}");
        }
        let nine: String = NUMBERS.iter().map(|n| format!("\n{n} one of them")).collect();
        assert_eq!(of(&format!("📊 **Pick**{nine}")).unwrap().answers.len(), 9);
        assert_eq!(of(&format!("📊 **Pick**{nine}\n🔟 the tenth")), None);
        // With one of a server's GIFs in it, it's a message as any other: the numbers to press are under it.
        let gif = pyr_proto::control::server_gif_token("wave", &"a1".repeat(32));
        assert!(!pyr_proto::control::server_gif_tokens(&gif).is_empty() && of(&format!("📊 **Pick**\n1️⃣ this\n2️⃣ {gif}")).is_none());
    }

    /// Whoever asked has pressed all the numbers, for the others to find: that's nobody's vote. Theirs is when it's one alone, and not while
    /// they're coming one after another.
    #[test]
    fn the_numbers_put_there_to_be_pressed_are_nobodys_vote() {
        let count = |m: &Message, still: bool| votes(m, 3, still).iter().map(Vec::len).collect::<Vec<_>>();
        let asked = message(&[("1️⃣", &["blue"]), ("2️⃣", &["blue"]), ("3️⃣", &["blue"])]);
        assert_eq!(count(&asked, false), [0, 0, 0]);
        let voted = message(&[("1️⃣", &["blue", "mara"]), ("2️⃣", &["blue", "juno", "theo"]), ("3️⃣", &["blue"]), ("🔥", &["wren"])]);
        assert_eq!(count(&voted, false), [1, 2, 0]);
        let coming = message(&[("1️⃣", &["blue"])]);
        assert_eq!((count(&coming, true), count(&coming, false)), (vec![0, 0, 0], vec![1, 0, 0]));
        // One and the same number, written in both ways: a voter's counted once.
        let twice = message(&[("2️⃣", &["mara"]), ("2\u{20e3}", &["mara", "juno"])]);
        assert_eq!(count(&twice, false), [0, 2, 0]);
        assert!(is_vote("3️⃣", &of(&asked.content).unwrap()) && !is_vote("4️⃣", &of(&asked.content).unwrap()) && !is_vote("🔥", &of(&asked.content).unwrap()));
    }

    /// A vote's for one answer: it moves, and pressed again it's taken back. Followed through as the server would, for one who votes and for
    /// the one who asked.
    #[test]
    fn a_vote_moves_and_is_taken_back() {
        let mut m = message(&[("1️⃣", &["blue"]), ("2\u{20e3}", &["blue"]), ("3️⃣", &["blue"])]);
        let mut on = |me: &str, i: usize| {
            for (emoji, add) in press(&m, 3, me, i) {
                match m.reactions.iter_mut().find(|r| r.emoji == emoji) {
                    Some(r) if add => r.users.push(me.into()),
                    Some(r) => r.users.retain(|u| u != me),
                    None => m.reactions.push(Reaction { emoji, users: vec![me.into()] }),
                }
                m.reactions.retain(|r| !r.users.is_empty());
            }
            votes(&m, 3, false).iter().map(|v| v.iter().map(|u| u.as_str()).collect::<Vec<_>>().join("+")).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(on("mara", 0), "mara  ");
        assert_eq!(on("mara", 1), " mara ", "it moves");
        assert_eq!(on("mara", 1), "  ", "taken back");
        assert_eq!(on("mara", 1), " mara ");
        assert_eq!(on("blue", 1), " blue+mara ", "whoever asked votes too");
        assert_eq!(on("blue", 2), " mara blue");
        assert_eq!(on("blue", 2), " mara ", "and takes it back");
        assert_eq!(m.reactions.iter().filter(|r| r.users.iter().any(|u| u == "blue")).count(), 3, "all the numbers are there to press again");
        assert!(m.reactions.iter().all(|r| r.emoji != "2️⃣"), "the one that was there, not another that looks like it: {:?}", m.reactions);
    }
}
