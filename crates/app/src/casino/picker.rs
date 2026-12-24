//! The tables to pick from, along the top of a table game (0.13.4): "TABLES pick one", then a
//! card a table, with its name, YOU'RE HERE or how many seats are open, its bets and a dot a
//! seat (green where someone sits). As 0.13.28 draws them, measured off its screen; better than
//! 0.13.28 in one thing: a table's bets never run over its seats (Crown Room's did), they're said
//! shorter where they'd have to.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, pos2, vec2};

use super::lobby::fitted;
use super::{col, look, mix};
use crate::poker::cards::{chips_short, chips_text};
use crate::theme;

/// The strip's height (the table below starts under it).
pub const STRIP_H: f32 = 72.0;
const CARD_H: f32 = 58.0;
const GAP: f32 = 10.0;
/// The narrowest and the widest a table's card is.
const CARD_W: (f32, f32) = (186.0, 268.0);
/// Where the first one starts.
const FROM: f32 = 96.0;
/// The "+ Another table" button's width (blackjack's).
pub const ANOTHER_W: f32 = 150.0;

/// A table on the strip.
pub struct Pick {
    pub id: u64,
    pub name: String,
    pub min: u64,
    pub max: u64,
    /// People and bots sitting.
    pub seated: usize,
    /// Something to say after its bets (a craps table's point: "point 4").
    pub note: Option<String>,
}

/// One table's card: its name, what's said of it (from the longest way of saying it to the shortest), who's sitting.
pub struct Card {
    pub id: u64,
    pub name: String,
    pub says: Vec<String>,
    pub seated: usize,
}

/// Draws the strip's words and cards (`seats` a table), leaving `keep` at the strip's right for
/// a button of the game's own. Returns the table clicked, never the one I'm at.
pub fn cards(ui: &mut egui::Ui, strip: Rect, tables: &[Pick], seats: usize, at: Option<u64>, salt: &str, keep: f32) -> Option<u64> {
    let them: Vec<Card> = tables
        .iter()
        .map(|t| {
            // (A craps table's point after its bets, as 0.13.28 says it: "Bets 10–1,000  ·  point 4".)
            let note = t.note.as_ref().map(|n| format!("  ·  {n}")).unwrap_or_default();
            let says = vec![
                format!("Bets {}–{}{note}", chips_text(t.min), chips_text(t.max)),
                format!("{}–{}{note}", chips_text(t.min), chips_text(t.max)),
                format!("{}–{}{note}", chips_short(t.min), chips_short(t.max)),
                format!("{}–{}", chips_short(t.min), chips_short(t.max)),
            ];
            Card { id: t.id, name: t.name.clone(), says, seated: t.seated }
        })
        .collect();
    row(ui, strip, &them, seats, at, salt, keep)
}

/// How wide each of `n` cards is in a strip with `room` for them, and how many of them there's room for.
fn share(room: f32, n: usize) -> (f32, usize) {
    let w = ((room + GAP) / n.max(1) as f32 - GAP).clamp(CARD_W.0, CARD_W.1);
    (w, (((room + GAP) / (w + GAP) + 1e-3).floor() as usize).min(n))
}

/// The strip itself (0.16.29: in the lobby's lacquer, its words big enough to read, a name never under what's beside it).
pub fn row(ui: &mut egui::Ui, strip: Rect, tables: &[Card], seats: usize, at: Option<u64>, salt: &str, keep: f32) -> Option<u64> {
    let p = ui.painter().clone();
    p.text(pos2(strip.left() + 18.0, strip.center().y), Align2::LEFT_CENTER, "TABLES", theme::display_font("bebas", 25.0), col::GOLD2);
    let mut clicked = None;
    let (w, n) = share(strip.width() - FROM - keep.max(14.0), tables.len());
    for (i, t) in tables.iter().take(n).enumerate() {
        let r = Rect::from_min_size(pos2(strip.left() + FROM + i as f32 * (w + GAP), strip.top() + (STRIP_H - CARD_H) / 2.0), vec2(w, CARD_H));
        let on = Some(t.id) == at;
        let resp = ui.interact(r, ui.id().with((salt, t.id)), Sense::click());
        let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered() && !on, 0.12);
        let warm = if on { 0.34 } else { 0.10 * hot };
        look::fill(&p, r, 12.0, 1, |_, y| mix(mix(look::TOP, look::FOOT, y), col::GOLD, warm * (1.0 - 0.6 * y)));
        look::gold_rim(&p, r, 12.0, if on { 1.75 } else { 1.0 }, if on { 1.0 } else { 0.7 * hot });
        // YOU'RE HERE, or the seats open (FULL when none).
        let open = seats.saturating_sub(t.seated);
        let ink = if on { look::INK } else { Color32::WHITE };
        let (words, fill) = if on { ("YOU'RE HERE".to_string(), col::GOLD2) } else if open == 0 { ("FULL".to_string(), Color32::from_rgb(0x8a, 0x24, 0x1c)) } else { (format!("{open} OPEN"), Color32::from_rgb(0x1e, 0x6a, 0x3e)) };
        let name_w = p.layout_no_wrap(t.name.clone(), theme::bold_font(17.0), ink).size().x;
        let mut g = p.layout_no_wrap(words, theme::bold_font(11.5), ink);
        if on && 14.0 + name_w + 8.0 + g.size().x + 14.0 + 10.0 > w {
            // (Shorter, so the name's whole.)
            g = p.layout_no_wrap("HERE".to_string(), theme::bold_font(11.5), ink);
        }
        let pill = Rect::from_min_size(pos2(r.right() - 10.0 - g.size().x - 14.0, r.top() + 8.0), vec2(g.size().x + 14.0, 20.0));
        look::fill(&p, pill, 10.0, 1, |_, y| mix(mix(fill, Color32::WHITE, 0.14), mix(fill, Color32::BLACK, 0.16), y));
        p.galley(pill.center() - g.size() / 2.0, g, ink);
        let name = fitted(&p, &t.name, theme::bold_font(17.0), if on { col::GOLD2 } else { Color32::WHITE }, pill.left() - 8.0 - r.left() - 14.0, 1);
        p.galley(pos2(r.left() + 14.0, pill.center().y - name.size().y / 2.0), name, Color32::WHITE);
        // A dot a seat, the taken ones green.
        let dot = |i: usize| pos2(r.right() - 16.0 - (seats - 1 - i) as f32 * 14.0, r.bottom() - 17.0);
        for i in 0..seats {
            if i < t.seated {
                p.circle_filled(dot(i), 5.0, Color32::from_rgb(0x3a, 0xe0, 0x7a));
            } else {
                p.circle_stroke(dot(i), 4.4, Stroke::new(1.25f32, Color32::from_white_alpha(120)));
            }
        }
        // Its bets, as short as they must be to stay clear of the dots.
        let room = dot(0).x - 5.0 - 8.0 - (r.left() + 14.0);
        let color = if on { Color32::from_rgb(0xff, 0xe6, 0xa8) } else { Color32::from_rgb(0xe6, 0xbc, 0x5c) };
        let lay = |s: &String| p.layout_no_wrap(s.clone(), theme::bold_font(14.5), color);
        if let Some(g) = t.says.iter().map(&lay).find(|g| g.size().x <= room).or_else(|| t.says.last().map(&lay)) {
            p.galley(pos2(r.left() + 14.0, r.bottom() - 17.0 - g.size().y / 2.0), g, color);
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
            clicked = Some(t.id);
        }
    }
    clicked
}

/// Blackjack's "+ Another table", at the strip's right: whether it was clicked.
pub fn another(ui: &mut egui::Ui, strip: Rect, tip: &str) -> bool {
    let r = Rect::from_min_size(Pos2::new(strip.right() - 14.0 - ANOTHER_W, strip.center().y - 22.0), vec2(ANOTHER_W, 44.0));
    look::dark_button(ui, r, "table-another", "+ Another table", 15.5).on_hover_text(tip).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cards share the strip out between them, no narrower than they can be read, and none of them past its end.
    #[test]
    fn the_cards_share_the_strip() {
        for room in [300.0f32, 640.0, 900.0, 1040.0, 1500.0] {
            for n in 1..=6 {
                let (w, shown) = share(room, n);
                assert!((CARD_W.0..=CARD_W.1).contains(&w) && shown <= n);
                assert!(shown as f32 * (w + GAP) - GAP <= room + 0.5, "{n} in {room}: {shown} of {w}");
                assert!(shown == n || w == CARD_W.0, "{n} in {room}: only the narrowest are left out");
            }
        }
    }

    #[test]
    fn a_card_fits_the_strip() {
        const { assert!(STRIP_H - CARD_H >= 12.0) };
    }
}
