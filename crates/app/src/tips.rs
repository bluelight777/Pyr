//! What a button is, in a card of its own (0.17.1; Blue, Dec 26, of the compact window's soundboard: "the tooltip looks pretty bad, make it look a lot better").
//! It was a slab of plain text as wide as it came: off the edge of the compact window, and over the very buttons it was about.
//!
//! A tip's still written as plain words, so a button's one line of code: what it is, with how it stands in brackets after it, then a line for whatever else it does:
//!
//! ```text
//! Soundboard (15%)
//! Mouse wheel: louder or softer
//! Right-click: volume and mute
//! ```
//!
//! The card stands over its button, never on it, and is never wider than the window.

use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, RectAlign, Response, Sense, Shape, Stroke, Tooltip, pos2, vec2};

use crate::theme;

/// The widest it gets, how far it stays off its button, and off the window's edges.
const WIDEST: f32 = 248.0;
const GAP: f32 = 9.0;
const EDGE: f32 = 8.0;
/// Round its words.
const PAD: f32 = 11.0;
/// How a thing stands goes in a pill beside its name if it's no longer than this; under it otherwise.
const SHORT: usize = 14;

/// What a line of it is about.
#[derive(Clone, Copy, Debug, PartialEq)]
enum With {
    Wheel,
    RightClick,
    /// Just something to know.
    Nothing,
}

/// What a tip says.
#[derive(Debug, PartialEq)]
struct Says<'a> {
    name: &'a str,
    now: Option<&'a str>,
    more: Vec<(With, &'a str)>,
}

fn read(tip: &str) -> Says<'_> {
    let mut lines = tip.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next().unwrap_or_default();
    let (name, now) = match first.strip_suffix(')').and_then(|f| f.split_once(" (")) {
        Some((n, x)) if !n.is_empty() => (n, Some(x)),
        _ => (first, None),
    };
    let mut more = Vec::new();
    let mut pill = None;
    if let Some(x) = now {
        if x.chars().count() <= SHORT { pill = Some(x) } else { more.push((With::Nothing, x)) }
    }
    more.extend(lines.map(|l| {
        for (with, starts) in [(With::Wheel, "Mouse wheel: "), (With::RightClick, "Right-click: ")] {
            if let Some(rest) = l.strip_prefix(starts) {
                return (with, rest);
            }
        }
        (With::Nothing, l)
    }));
    Says { name, now: pill, more }
}

/// Whether there's more to a tip than a line of words.
pub(crate) fn is_card(tip: &str) -> bool {
    let s = read(tip);
    s.now.is_some() || s.more.iter().any(|(w, _)| *w != With::Nothing)
}

/// What it is, over it: in place of `on_hover_text`.
pub(crate) fn over(resp: Response, tip: &str) -> Response {
    if !tip.is_empty() {
        card(Tooltip::for_enabled(&resp), &resp, tip);
    }
    resp
}

/// The same for a button in the big window: a card if there's more to say than a line, and words as ever if not.
pub(crate) fn on(resp: Response, tip: &str) -> Response {
    if is_card(tip) { over(resp, tip) } else { resp.on_hover_text(tip) }
}

pub(crate) fn first_up(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The mouse, and which part of it is meant.
fn mouse(p: &egui::Painter, c: Pos2, with: With, ink: Color32, lit: Color32) {
    let r = Rect::from_center_size(c, vec2(10.0, 14.0));
    let round = CornerRadius::same(5);
    if with == With::RightClick {
        p.rect_filled(Rect::from_min_max(pos2(c.x, r.top()), pos2(r.right(), r.top() + 6.5)), CornerRadius { nw: 0, ne: 5, sw: 0, se: 0 }, lit);
    }
    p.rect_stroke(r, round, Stroke::new(1.2f32, ink), egui::StrokeKind::Inside);
    if with == With::Wheel {
        p.rect_filled(Rect::from_center_size(pos2(c.x, r.top() + 4.6), vec2(2.6, 4.6)), CornerRadius::same(1), lit);
        for (dy, up) in [(-3.4, true), (3.4, false)] {
            let at = pos2(r.right() + 4.0, c.y + dy);
            let k = if up { -1.0 } else { 1.0 };
            p.add(Shape::convex_polygon(vec![at + vec2(-2.2, 0.0), at + vec2(2.2, 0.0), at + vec2(0.0, 2.4 * k)], lit, Stroke::NONE));
        }
    } else {
        p.line_segment([pos2(c.x, r.top() + 1.0), pos2(c.x, r.top() + 6.5)], Stroke::new(1.0f32, ink));
        p.line_segment([pos2(r.left() + 1.0, r.top() + 6.5), pos2(r.right() - 1.0, r.top() + 6.5)], Stroke::new(1.0f32, ink));
    }
}

/// How much of the window there is for it.
fn widest(ctx: &egui::Context) -> f32 {
    WIDEST.min(ctx.content_rect().width() - 2.0 * EDGE)
}

/// It's drawn if `tip` is open. Where it is, if it was.
fn card(mut tip: Tooltip<'_>, resp: &Response, words: &str) -> Option<Rect> {
    let says = read(words);
    let ctx = resp.ctx.clone();
    let room = widest(&ctx) - 2.0 * PAD;
    let fill = theme::mix(theme::ELEV(), theme::ELEV2(), 0.35);
    let edge = theme::mix(theme::LINE(), theme::EMBER(), 0.30);
    let name = ctx.fonts_mut(|f| f.layout(says.name.to_string(), theme::bold_font(14.0), theme::TEXT(), room));
    let accent = if says.now.is_some_and(|n| n.starts_with("muted")) { theme::LIVE() } else { theme::EMBER2() };
    let pill = says.now.map(|n| ctx.fonts_mut(|f| f.layout_no_wrap(first_up(n), theme::bold_font(12.0), accent)));
    // (Its words begin where its little mice end.)
    let mice = says.more.iter().any(|(w, _)| *w != With::Nothing);
    let indent = if mice { 25.0 } else { 0.0 };
    let more: Vec<_> = says.more.iter().map(|(w, l)| (*w, ctx.fonts_mut(|f| f.layout(first_up(l), theme::font(12.5), theme::BODY(), room - if *w == With::Nothing { 0.0 } else { indent })))).collect();
    let pill_w = pill.as_ref().map_or(0.0, |g| g.size().x + 14.0 + 12.0);
    let wide = more.iter().map(|(w, g)| g.size().x + if *w == With::Nothing { 0.0 } else { indent }).fold(name.size().x + pill_w, f32::max).min(room);
    let head = name.size().y.max(if pill.is_some() { 20.0 } else { 0.0 });
    let high = head + more.iter().map(|(_, g)| g.size().y.max(16.0) + 5.0).sum::<f32>() + if more.is_empty() { 0.0 } else { 3.0 };
    tip.popup = tip
        .popup
        .align(RectAlign::TOP)
        .align_alternatives(&[RectAlign::BOTTOM, RectAlign::TOP_START, RectAlign::TOP_END, RectAlign::BOTTOM_START, RectAlign::BOTTOM_END])
        .gap(GAP)
        .width(wide)
        .frame(egui::Frame::new().inner_margin(egui::Margin::same(PAD as i8)));
    tip.show(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(wide, high), Sense::hover());
        let all = r.expand(PAD);
        let p = ui.painter();
        let p = p.with_clip_rect(ctx.content_rect());
        p.add(egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(150) }.as_shape(all, 11.0));
        // The point of it, at the button it's about.
        let above = all.center().y < resp.rect.center().y;
        let x = resp.rect.center().x.clamp(all.left() + 16.0, all.right() - 16.0);
        let (y, k) = if above { (all.bottom(), 1.0) } else { (all.top(), -1.0) };
        p.rect_filled(all, 11.0, fill);
        p.rect_stroke(all, 11.0, Stroke::new(1.0f32, edge), egui::StrokeKind::Inside);
        p.add(Shape::convex_polygon(vec![pos2(x - 6.0, y - 1.0 * k), pos2(x + 6.0, y - 1.0 * k), pos2(x, y + 5.0 * k)], fill, Stroke::NONE));
        for dx in [-6.0f32, 6.0] {
            p.line_segment([pos2(x + dx, y - 0.5 * k), pos2(x, y + 5.0 * k)], Stroke::new(1.0f32, edge));
        }
        p.galley(pos2(r.left(), r.top() + (head - name.size().y) / 2.0), name.clone(), theme::TEXT());
        if let Some(g) = &pill {
            let b = Rect::from_min_size(pos2(r.right() - g.size().x - 14.0, r.top() + head / 2.0 - 10.0), vec2(g.size().x + 14.0, 20.0));
            p.rect_filled(b, 10.0, theme::mix(fill, accent, 0.18));
            p.text(b.center(), Align2::CENTER_CENTER, g.text(), theme::bold_font(12.0), accent);
        }
        let mut y = r.top() + head + 8.0;
        for (w, g) in &more {
            let h = g.size().y.max(16.0);
            let x = if *w == With::Nothing { r.left() } else { r.left() + indent };
            if *w != With::Nothing {
                mouse(&p, pos2(r.left() + 6.0, y + 8.0), *w, theme::MUTED(), theme::EMBER2());
            }
            p.galley(pos2(x, y + (h - g.size().y) / 2.0), g.clone(), theme::BODY());
            y += h + 5.0;
        }
        all
    })
    .map(|r| r.inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOARD: &str = "Soundboard (15%)\nMouse wheel: louder or softer\nRight-click: volume and mute";

    #[test]
    fn what_a_tip_says() {
        assert_eq!(read(BOARD), Says { name: "Soundboard", now: Some("15%"), more: vec![(With::Wheel, "louder or softer"), (With::RightClick, "volume and mute")] });
        assert_eq!(read("Disconnect"), Says { name: "Disconnect", now: None, more: vec![] });
        // (Too much for a pill: a line of its own.)
        assert_eq!(read("Soundboard (its sounds don't play in the AFK channel)"), Says { name: "Soundboard", now: None, more: vec![(With::Nothing, "its sounds don't play in the AFK channel")] });
        assert!(is_card(BOARD) && !is_card("Disconnect") && !is_card("End-to-end encrypted.\nCall code: 1234"));
        assert_eq!(first_up("louder"), "Louder");
    }

    /// It's inside the window, however narrow, and never on its button, wherever in the row that is.
    #[test]
    fn its_over_its_button_and_in_the_window() {
        let long = format!("Mute\n{}\nRight-click: microphone, noise suppression, volume", "Nobody hears you: your microphone's off in Windows, and it's to be turned on there before anybody can.");
        for w in [crate::compact::SLIM_LEAST.x, crate::compact::SLIM.x, 460.0, 1280.0] {
            for words in [BOARD, "Disconnect", "Soundboard (its sounds don't play in the AFK channel)", &long] {
                for at in [0.04f32, 0.25, 0.5, 0.75, 0.96] {
                    let ctx = egui::Context::default();
                    theme::install_fonts(&ctx, None);
                    let win = Rect::from_min_size(Pos2::ZERO, vec2(w, 600.0));
                    let mut seen = (Rect::NOTHING, Rect::NOTHING);
                    // (Its size is known from the frame before.)
                    for _ in 0..4 {
                        let _ = ctx.run(egui::RawInput { screen_rect: Some(win), ..Default::default() }, |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                let b = Rect::from_center_size(pos2(w * at, 566.0), vec2(38.0, 38.0));
                                let resp = ui.interact(b, ui.id().with("b"), Sense::click());
                                let c = card(Tooltip::for_widget(&resp), &resp, words).unwrap();
                                seen = (b, c);
                            });
                        });
                    }
                    let (b, c) = seen;
                    assert!(win.contains_rect(c), "{w} {at}: {c:?} of {words:?}");
                    assert!(!c.intersects(b), "{w} {at}: {c:?} is on {b:?}");
                    assert!(c.bottom() <= b.top() - 4.0 && c.width() <= WIDEST + 1.0, "{w} {at}: {c:?} over {b:?}");
                }
            }
        }
    }
}
