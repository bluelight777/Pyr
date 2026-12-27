//! (0.17.3) Bold and the rest, without typing their marks: a little bar over what's selected in the message box, as Discord's has, and
//! its keys (Ctrl+B, Ctrl+I, Ctrl+U). gorpnostic: "add formatting like discord". What they mean is markdown.rs's.

use std::ops::Range;

use eframe::egui::{self, Color32, Key, Modifiers, Pos2, Rect, Sense, Stroke, vec2};

use crate::theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Bold,
    Italic,
    Underline,
    Strike,
    Quote,
    Code,
    Spoiler,
}

impl Mark {
    const ALL: [Mark; 7] = [Mark::Bold, Mark::Italic, Mark::Underline, Mark::Strike, Mark::Quote, Mark::Code, Mark::Spoiler];

    fn says(self) -> &'static str {
        match self {
            Mark::Bold => "Bold (Ctrl+B)",
            Mark::Italic => "Italic (Ctrl+I)",
            Mark::Underline => "Underline (Ctrl+U)",
            Mark::Strike => "Strikethrough",
            Mark::Quote => "Quote",
            Mark::Code => "Code",
            Mark::Spoiler => "Spoiler: covered till it's clicked",
        }
    }
}

/// `text` with the characters `sel` marked, or not any more if they were; and what's selected then. (Nothing selected: the marks, and
/// the cursor between them.)
pub fn apply(text: &str, sel: Range<usize>, mark: Mark) -> (String, Range<usize>) {
    let chars: Vec<char> = text.chars().collect();
    let sel = sel.start.min(chars.len())..sel.end.min(chars.len());
    let part = |r: Range<usize>| chars[r].iter().collect::<String>();
    let picked = part(sel.clone());
    let (before, after) = (part(0..sel.start), part(sel.end..chars.len()));
    if mark == Mark::Quote {
        // (Whole lines.)
        let from = before.rfind('\n').map_or(0, |n| before[..=n].chars().count());
        let lines = part(from..sel.end);
        let was = lines.split('\n').all(|l| l.starts_with("> "));
        let now: Vec<String> = lines.split('\n').map(|l| if was { l[2..].to_string() } else { format!("> {l}") }).collect();
        let now = now.join("\n");
        let n = now.chars().count();
        return (format!("{}{now}{after}", part(0..from)), if sel.is_empty() { from + n..from + n } else { from..from + n });
    }
    let block = mark == Mark::Code && picked.contains('\n');
    let (open, close) = match mark {
        Mark::Bold => ("**", "**"),
        Mark::Italic => ("*", "*"),
        Mark::Underline => ("__", "__"),
        Mark::Strike => ("~~", "~~"),
        Mark::Code if block => ("```\n", "\n```"),
        Mark::Code | Mark::Quote => ("`", "`"),
        Mark::Spoiler => ("||", "||"),
    };
    let n = open.chars().count();
    // (One * beside the words is italic's; two are bold's, and three both.)
    let stars = |s: &str, end: bool| if end { s.chars().rev().take_while(|c| *c == '*').count() } else { s.chars().take_while(|c| *c == '*').count() };
    let has = |a: usize, b: usize| mark != Mark::Italic || (a % 2 == 1 && b % 2 == 1);
    if !picked.is_empty() && before.ends_with(open) && after.starts_with(close) && has(stars(&before, true), stars(&after, false)) {
        let sel = sel.start - n..sel.end - n;
        return (format!("{}{picked}{}", &before[..before.len() - open.len()], &after[close.len()..]), sel);
    }
    if picked.len() > open.len() + close.len() && picked.starts_with(open) && picked.ends_with(close) && has(stars(&picked, false), stars(&picked, true)) {
        let inner = &picked[open.len()..picked.len() - close.len()];
        return (format!("{before}{inner}{after}"), sel.start..sel.start + inner.chars().count());
    }
    // (Marks hold on to words: a space at either end stays outside.)
    let words = if block { picked.as_str() } else { picked.trim_matches([' ', '\n']) };
    let lead = &picked[..picked.find(words).unwrap_or(0)];
    let trail = &picked[lead.len() + words.len()..];
    let at = sel.start + lead.chars().count() + n;
    (format!("{before}{lead}{open}{words}{close}{trail}{after}"), at..at + words.chars().count())
}

fn selected(ctx: &egui::Context, id: egui::Id, text: &str) -> Range<usize> {
    let n = text.chars().count();
    let r = egui::text_edit::TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range());
    r.map_or(n..n, |r| r.primary.index.min(r.secondary.index).min(n)..r.primary.index.max(r.secondary.index).min(n))
}

fn mark(ctx: &egui::Context, id: egui::Id, text: &mut String, mark: Mark) {
    let (now, sel) = apply(text, selected(ctx, id, text), mark);
    *text = now;
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let at = egui::text::CCursor::new;
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(at(sel.start), at(sel.end))));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}

/// Before the box `id` is shown: its keys. (Ctrl+U would clear the line, as egui has it.)
pub fn keys(ctx: &egui::Context, id: egui::Id, text: &mut String) {
    if ctx.memory(|m| m.focused()) != Some(id) {
        return;
    }
    for (key, m) in [(Key::B, Mark::Bold), (Key::I, Mark::Italic), (Key::U, Mark::Underline)] {
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, key)) {
            mark(ctx, id, text, m);
        }
    }
    // Enter in a block of code that isn't closed yet is another line of it, not the message sent.
    if text.matches("```").count() % 2 == 1 {
        ctx.input_mut(|i| {
            for e in &mut i.events {
                if let egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } = e {
                    *modifiers = Modifiers::SHIFT;
                }
            }
        });
    }
}

/// After the box was shown, with something selected in it that starts at `at`: the bar over it.
pub fn bar(ctx: &egui::Context, id: egui::Id, focused: bool, at: Pos2, text: &mut String) {
    let place = id.with("format-bar");
    let was = ctx.data(|d| d.get_temp::<Rect>(place));
    let pointer = ctx.input(|i| i.pointer.interact_pos());
    let over = was.is_some_and(|r| pointer.is_some_and(|p| r.expand(3.0).contains(p)));
    let selecting = was.is_none() && ctx.input(|i| i.pointer.primary_down());
    if selected(ctx, id, text).is_empty() || selecting || !(focused || over) {
        ctx.data_mut(|d| d.remove::<Rect>(place));
        return;
    }
    let mut did = None;
    let shown = egui::Area::new(place).order(egui::Order::Foreground).pivot(egui::Align2::LEFT_BOTTOM).fixed_pos(at - vec2(8.0, 8.0)).constrain(true).show(ctx, |ui| {
        egui::Frame::new().fill(theme::ELEV2()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(theme::r(8)).inner_margin(3).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for m in Mark::ALL {
                    let (r, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, theme::r(6), theme::HOVER());
                    }
                    picture(ui.painter(), r, m, if resp.hovered() { theme::TEXT() } else { theme::MUTED() });
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(m.says()).clicked() {
                        did = Some(m);
                    }
                }
            });
        });
    });
    ctx.data_mut(|d| d.insert_temp(place, shown.response.rect));
    if let Some(m) = did {
        mark(ctx, id, text, m);
    }
}

/// What a button shows: the letter as it makes it, or a drawing.
fn picture(p: &egui::Painter, r: Rect, m: Mark, c: Color32) {
    let (o, thick) = (r.center(), Stroke::new(1.7f32, c));
    let letter = |s: &str, slanted: bool| {
        let mut f = egui::text::TextFormat::simple(theme::bold_font(15.0), c);
        f.italics = slanted;
        let mut job = egui::text::LayoutJob::default();
        job.append(s, 0.0, f);
        let g = p.layout_job(job);
        p.galley(o - g.size() / 2.0, g, c);
    };
    let line = |a: egui::Vec2, b: egui::Vec2| {
        p.line_segment([o + a, o + b], thick);
    };
    match m {
        Mark::Bold => letter("B", false),
        Mark::Italic => letter("I", true),
        Mark::Underline => {
            letter("U", false);
            line(vec2(-5.5, 8.5), vec2(5.5, 8.5));
        }
        Mark::Strike => {
            letter("S", false);
            line(vec2(-7.5, 0.5), vec2(7.5, 0.5));
        }
        Mark::Quote => {
            line(vec2(-7.0, -6.0), vec2(-7.0, 6.0));
            for (y, x) in [(-4.5, 7.0), (0.0, 7.0), (4.5, 3.0)] {
                line(vec2(-3.0, y), vec2(x, y));
            }
        }
        Mark::Code => {
            for s in [-1.0, 1.0] {
                line(vec2(s * 3.5, -5.0), vec2(s * 8.0, 0.0));
                line(vec2(s * 8.0, 0.0), vec2(s * 3.5, 5.0));
            }
        }
        Mark::Spoiler => {
            crate::icons::eye(p, Rect::from_center_size(o, vec2(17.0, 17.0)), c);
            line(vec2(-6.5, 6.5), vec2(6.5, -6.5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_go_on_and_come_off() {
        for m in Mark::ALL {
            let (on, sel) = apply("say héllo you", 4..9, m);
            let (off, back) = apply(&on, sel, m);
            assert_eq!(off, "say héllo you", "{m:?}: {on}");
            assert!(m == Mark::Quote || back == (4..9));
        }
        assert_eq!(apply("say hello you", 4..9, Mark::Bold), ("say **hello** you".into(), 6..11));
        // With the marks selected too.
        assert_eq!(apply("a **b** c", 2..7, Mark::Bold), ("a b c".into(), 2..3));
        // Italic on bold is both, and off again.
        assert_eq!(apply("**b**", 2..3, Mark::Italic), ("***b***".into(), 3..4));
        assert_eq!(apply("***b***", 3..4, Mark::Italic), ("**b**".into(), 2..3));
        // A word picked with the space after it.
        assert_eq!(apply("one two", 0..4, Mark::Strike), ("~~one~~ two".into(), 2..5));
        // Nothing selected: between the marks.
        assert_eq!(apply("a ", 2..2, Mark::Bold), ("a ****".into(), 4..4));
        // Lines.
        assert_eq!(apply("a\nb", 0..3, Mark::Code), ("```\na\nb\n```".into(), 4..7));
        assert_eq!(apply("x\na\nb", 3..5, Mark::Quote), ("x\n> a\n> b".into(), 2..9));
    }
}
