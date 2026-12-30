//! The tables to pick from, along the top of a table game (0.13.4): "TABLES pick one", then a
//! card a table, with its name, YOU'RE HERE or how many seats are open, its bets and a dot a
//! seat (green where someone sits). As 0.13.28 draws them, measured off its screen; better than
//! 0.13.28 in one thing: a table's bets never run over its seats (Crown Room's did), they're said
//! shorter where they'd have to. On a page too narrow for all of them the strip's own word makes room, and the rest are come to by the arrows at its end (or the
//! wheel). (Dec 29: in a small window two of dominó's five tables weren't on it at all.)

use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, Galley, Pos2, Rect, Sense, Stroke, pos2, vec2};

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
/// Where the first one starts, after the strip's word; and with nothing before it.
const FROM: f32 = 96.0;
const EDGE: f32 = 14.0;
/// How wide a card is that has a name like Crown Room's, and its bets beside seven seats, whole and at their full size.
const ROOMY: f32 = 194.0;
/// Each of the two arrows at the cards' end, and what they take of the strip.
const ARROW: egui::Vec2 = vec2(30.0, 44.0);
const ARROWS: f32 = GAP + 2.0 * ARROW.x + 6.0;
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
    row(ui, strip, &tables.iter().map(says).collect::<Vec<_>>(), seats, at, salt, keep)
}

/// A table's card with its bets on it.
fn says(t: &Pick) -> Card {
    // (A craps table's point after its bets, as 0.13.28 says it: "Bets 10–1,000  ·  point 4".)
    let note = t.note.as_ref().map(|n| format!("  ·  {n}")).unwrap_or_default();
    let says = vec![
        format!("Bets {}–{}{note}", chips_text(t.min), chips_text(t.max)),
        format!("{}–{}{note}", chips_text(t.min), chips_text(t.max)),
        format!("{}–{}{note}", chips_short(t.min), chips_short(t.max)),
        format!("{}–{}", chips_short(t.min), chips_short(t.max)),
    ];
    Card { id: t.id, name: t.name.clone(), says, seated: t.seated }
}

/// How wide each of `n` cards is in a strip with `room` for them, and how many of them there's room for.
fn share(room: f32, n: usize) -> (f32, usize) {
    let w = ((room + GAP) / n.max(1) as f32 - GAP).clamp(CARD_W.0, CARD_W.1);
    (w, (((room + GAP) / (w + GAP) + 1e-3).floor() as usize).min(n))
}

/// How a strip's laid out: where its cards begin (after its own word, or not), how wide each is, how many are seen at once, and whether there are more of them than
/// that.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Laid {
    word: bool,
    from: f32,
    w: f32,
    seen: usize,
    more: bool,
}

fn laid(wide: f32, keep: f32, n: usize) -> Laid {
    let keep = keep.max(EDGE);
    let (w, seen) = share(wide - FROM - keep, n);
    if seen == n && w >= ROOMY {
        return Laid { word: true, from: FROM, w, seen, more: false };
    }
    // (On a narrow page the cards have the word's room too.)
    let (w, seen) = share(wide - EDGE - keep, n);
    if seen == n {
        return Laid { word: false, from: EDGE, w, seen, more: false };
    }
    let room = wide - EDGE - keep - ARROWS;
    let seen = (((room + GAP) / (CARD_W.0 + GAP) + 1e-3).floor() as usize).max(1);
    Laid { word: false, from: EDGE, w: ((room + GAP) / seen as f32 - GAP).min(CARD_W.1), seen, more: true }
}

/// Where a strip that has more tables than it shows has got to: the first it shows, the table I was at then, and how far the wheel's been turned since it last
/// went on.
#[derive(Clone, Copy, Default)]
struct Along {
    first: usize,
    at: Option<u64>,
    wheel: f32,
}

impl Along {
    /// `seen` of `tables` are shown: the one I'm `at` among them as I come to it, and after that it's as I've moved it. (0.18.1: as I come to it is once its card's
    /// there. One I've had set up is mine before the list has it, and when that came the strip took it for one I'd long been at: YOU'RE HERE was off its end.)
    fn follow(&mut self, tables: &[Card], seen: usize, at: Option<u64>) {
        let place = tables.iter().position(|t| Some(t.id) == at);
        self.first = first_shown(self.first, seen, tables.len(), place.filter(|_| self.at != at));
        if at.is_none() || place.is_some() {
            self.at = at;
        }
    }
}

/// The first card to show of `n`, `seen` at once, from `first` on: moved no further than it takes for the `i`th to be among them.
fn first_shown(first: usize, seen: usize, n: usize, i: Option<usize>) -> usize {
    let first = match i {
        Some(i) if i < first => i,
        Some(i) if i >= first + seen => i + 1 - seen,
        _ => first,
    };
    first.min(n.saturating_sub(seen))
}

/// What's written on a card `w` wide, each as big as it can be with none of it into anything else: its name, the word on its pill, what's said under them, and
/// how far apart its seats' dots are.
fn written(p: &egui::Painter, t: &Card, seats: usize, on: bool, w: f32) -> (Arc<Galley>, Arc<Galley>, Arc<Galley>, f32) {
    let lay = |words: &str, size: f32| p.layout_no_wrap(words.to_string(), theme::bold_font(size), Color32::PLACEHOLDER);
    let open = seats.saturating_sub(t.seated);
    let left = |pill: &Galley| w - 14.0 - 8.0 - (pill.size().x + 14.0) - 10.0;
    let mut pill = if on { lay("YOU'RE HERE", 11.5) } else if open == 0 { lay("FULL", 11.5) } else { lay(&format!("{open} OPEN"), 11.5) };
    if on && lay(&t.name, 17.0).size().x > left(&pill) {
        // (Shorter, so the name's whole.)
        pill = lay("HERE", 11.5);
    }
    // (And a long name's a little smaller before any of it is left out.)
    let name = [17.0, 16.0, 15.0, 14.0].into_iter().map(|size| lay(&t.name, size)).find(|g| g.size().x <= left(&pill));
    let name = name.unwrap_or_else(|| fitted(p, &t.name, theme::bold_font(14.0), Color32::PLACEHOLDER, left(&pill), 1));
    // Its bets, as short as they must be to stay clear of the dots; and where the shortest don't, the dots are closer together.
    let room = |apart: f32| w - 14.0 - 8.0 - (seats.max(1) - 1) as f32 * apart - 0.36 * apart - 16.0;
    for apart in [14.0, 12.5, 11.0] {
        if let Some(g) = t.says.iter().map(|s| lay(s, 14.5)).find(|g| g.size().x <= room(apart)) {
            return (name, pill, g, apart);
        }
    }
    let least = fitted(p, t.says.last().map_or("", |s| s), theme::bold_font(14.5), Color32::PLACEHOLDER, room(11.0), 1);
    (name, pill, least, 11.0)
}

/// The strip itself (0.16.29: in the lobby's lacquer, its words big enough to read, a name never under what's beside it).
pub fn row(ui: &mut egui::Ui, strip: Rect, tables: &[Card], seats: usize, at: Option<u64>, salt: &str, keep: f32) -> Option<u64> {
    let whole = ui.painter().clone();
    let Laid { word, from, w, seen, more } = laid(strip.width(), keep, tables.len());
    if word {
        whole.text(pos2(strip.left() + 18.0, strip.center().y), Align2::LEFT_CENTER, "TABLES", theme::display_font("bebas", 25.0), col::GOLD2);
    }
    // Which of them are seen: the one I'm at among them when I come to it.
    let id = ui.id().with((salt, "along"));
    let mut along: Along = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    along.follow(tables, seen, at);
    let cards = Rect::from_min_size(pos2(strip.left() + from, strip.top()), vec2(seen as f32 * (w + GAP) - GAP, STRIP_H));
    if more {
        let last = tables.len() - seen;
        for (by, words, there) in [(-1i32, "‹", along.first > 0), (1, "›", along.first < last)] {
            let r = Rect::from_min_size(pos2(cards.right() + GAP + if by > 0 { ARROW.x + 6.0 } else { 0.0 }, strip.center().y - ARROW.y / 2.0), ARROW);
            if !there {
                look::quiet_button(&whole, r, words, 22.0);
            } else if look::dark_button(ui, r, (salt, by), words, 22.0).on_hover_text("More tables").clicked() {
                along.first = along.first.saturating_add_signed(by as isize).min(last);
            }
        }
        // (Or by the wheel, over it.)
        along.wheel = if ui.rect_contains_pointer(strip) { along.wheel + ui.input(|i| i.smooth_scroll_delta.x + i.smooth_scroll_delta.y) } else { 0.0 };
        while along.wheel.abs() >= 40.0 {
            along.first = along.first.saturating_add_signed(if along.wheel > 0.0 { -1 } else { 1 }).min(last);
            along.wheel -= 40.0 * along.wheel.signum();
        }
    }
    ui.data_mut(|d| d.insert_temp(id, along));
    let slid = ui.ctx().animate_value_with_time(id.with("slid"), along.first as f32, 0.18);
    // (While they slide, those that come and go are cut off at the cards' own end.)
    let p = if more { whole.with_clip_rect(cards.expand2(vec2(3.0, 0.0)).intersect(whole.clip_rect())) } else { whole };
    let mut clicked = None;
    for (i, t) in tables.iter().enumerate() {
        let r = Rect::from_min_size(pos2(cards.left() + (i as f32 - slid) * (w + GAP), strip.top() + (STRIP_H - CARD_H) / 2.0), vec2(w, CARD_H));
        let there = r.intersect(p.clip_rect());
        if !there.is_positive() {
            continue;
        }
        let on = Some(t.id) == at;
        let resp = ui.interact(there, ui.id().with((salt, t.id)), Sense::click());
        let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered() && !on, 0.12);
        let warm = if on { 0.34 } else { 0.10 * hot };
        look::fill(&p, r, 12.0, 1, |_, y| mix(mix(look::TOP, look::FOOT, y), col::GOLD, warm * (1.0 - 0.6 * y)));
        look::gold_rim(&p, r, 12.0, if on { 1.75 } else { 1.0 }, if on { 1.0 } else { 0.7 * hot });
        // YOU'RE HERE, or the seats open (FULL when none).
        let (name, g, says, apart) = written(&p, t, seats, on, w);
        let ink = if on { look::INK } else { Color32::WHITE };
        let fill = if on { col::GOLD2 } else if t.seated >= seats { Color32::from_rgb(0x8a, 0x24, 0x1c) } else { Color32::from_rgb(0x1e, 0x6a, 0x3e) };
        let pill = Rect::from_min_size(pos2(r.right() - 10.0 - g.size().x - 14.0, r.top() + 8.0), vec2(g.size().x + 14.0, 20.0));
        look::fill(&p, pill, 10.0, 1, |_, y| mix(mix(fill, Color32::WHITE, 0.14), mix(fill, Color32::BLACK, 0.16), y));
        p.galley(pill.center() - g.size() / 2.0, g, ink);
        p.galley(pos2(r.left() + 14.0, pill.center().y - name.size().y / 2.0), name, if on { col::GOLD2 } else { Color32::WHITE });
        // A dot a seat, the taken ones green.
        for i in 0..seats {
            let dot = pos2(r.right() - 16.0 - (seats - 1 - i) as f32 * apart, r.bottom() - 17.0);
            if i < t.seated {
                p.circle_filled(dot, 0.357 * apart, Color32::from_rgb(0x3a, 0xe0, 0x7a));
            } else {
                p.circle_stroke(dot, 0.314 * apart, Stroke::new(1.25f32, Color32::from_white_alpha(120)));
            }
        }
        // Its bets.
        let color = if on { Color32::from_rgb(0xff, 0xe6, 0xa8) } else { Color32::from_rgb(0xe6, 0xbc, 0x5c) };
        p.galley(pos2(r.left() + 14.0, r.bottom() - 17.0 - says.size().y / 2.0), says, color);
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

    /// The house's own tables as the server opens them: how many seats they have, what's kept free at the strip's right, and each one's name and what's said
    /// under it.
    fn house() -> Vec<(usize, f32, Vec<Card>)> {
        let bets = |name: &str, min: u64, max: u64| Pick { id: min, name: name.into(), min, max, seated: 0, note: None };
        let dominos = [("Café Habana", "Pairs", 100), ("El Malecón", "Solo", 500), ("Tropicana", "Pairs", 5_000), ("Crown Room", "Pairs", 100_000), ("El Presidente", "Pairs", 1_000_000)];
        vec![
            (7, ANOTHER_W + 24.0, [bets("Hearth", 10, 1_000), bets("High Limit", 500, 100_000), bets("Crown Room", 10_000, 10_000_000)].iter().map(says).collect()),
            (5, 12.0, [bets("Lucky Sevens", 10, 1_000), bets("High Rollers", 500, 100_000), bets("Sky Rollers", 10_000, 10_000_000)].iter().map(says).collect()),
            (4, 160.0, dominos.map(|(name, kind, ante)| Card { id: ante, name: name.into(), says: vec![format!("{kind} · ante {}", chips_text(ante)), format!("{kind} · {}", chips_short(ante))], seated: 0 }).into()),
        ]
    }

    /// (Dec 29, a small window: "500–100K" ran into the seats beside it, and Crown Room was "Crown …".) On every page a table's given, each of the house's
    /// tables has its name and its bets whole, clear of its pill and of its seats, whoever's at it.
    #[test]
    fn a_tables_card_can_be_read_in_a_small_window() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.debug_painter();
            for (seats, keep, tables) in house() {
                for wide in (860..2300).step_by(12) {
                    let Laid { w, word, .. } = laid(wide as f32, keep, tables.len());
                    assert!(!word || w >= ROOMY);
                    for (t, seated, on) in tables.iter().flat_map(|t| [(t, 0, false), (t, seats, false), (t, seats - 1, true)]) {
                        let t = Card { id: t.id, name: t.name.clone(), says: t.says.clone(), seated };
                        let (name, pill, says, apart) = written(&p, &t, seats, on, w);
                        let what = format!("{} at {wide}, a card of {w}", t.name);
                        assert!(!name.elided && 14.0 + name.size().x + 8.0 <= w - 24.0 - pill.size().x + 0.1, "{what}: its name");
                        let dots = w - 16.0 - (seats - 1) as f32 * apart - 0.36 * apart;
                        assert!(!says.elided && 14.0 + says.size().x + 7.9 <= dots, "{what}: {:?} is {} wide, its dots from {dots}", says.text(), says.size().x);
                        assert!(name.size().y >= 14.0 && 2.0 * 0.357 * apart < apart);
                    }
                }
            }
        });
    }

    /// (Dec 29) Every table can be come to on every page, however many there are; the one I'm at is among those that are seen; and what's laid out ends where the
    /// button at the strip's right begins.
    #[test]
    fn every_table_can_be_come_to() {
        for (keep, wide) in [12.0f32, 160.0, 174.0].into_iter().flat_map(|keep| (640..2300).step_by(20).map(move |w| (keep, w as f32))) {
            for n in 1..=14usize {
                let it = laid(wide, keep, n);
                let what = format!("{n} of them in {wide}, {keep} kept: {it:?}");
                assert_eq!(it.more, it.seen < n, "{what}");
                assert!(it.w >= CARD_W.0 - 0.1 && it.w <= CARD_W.1, "{what}");
                let end = it.from + it.seen as f32 * (it.w + GAP) - GAP + if it.more { ARROWS } else { 0.0 };
                assert!(end <= wide - keep.max(EDGE) + 0.5, "{what}: it ends at {end}");
                // (One at a time to the last, and back to the one I'm at.)
                let mut first = 0;
                let mut met = vec![false; n];
                for _ in 0..n {
                    met[first..(first + it.seen).min(n)].fill(true);
                    first = first_shown(first + 1, it.seen, n, None);
                }
                assert!(met.iter().all(|m| *m) && first + it.seen >= n, "{what}");
                for i in 0..n {
                    for from in 0..n {
                        let first = first_shown(from, it.seen, n, Some(i));
                        assert!((first..first + it.seen).contains(&i) && first + it.seen <= n.max(it.seen), "{what}: {i} from {from}");
                    }
                }
            }
        }
        // His own window as it is on this PC: dominó's five and the strip's word, as ever.
        assert!(laid(1290.0, 160.0, 5).word && laid(1290.0, 174.0, 3).word);
    }

    /// A table of my own is on the strip as I'm sat at it, though the list has it only a moment later; and looking along the strip after that is left alone.
    #[test]
    fn my_own_new_table_is_on_the_strip() {
        let some = |ids: &[u64]| ids.iter().map(|id| Card { id: *id, name: format!("Table {id}"), says: vec!["20 to 200".into()], seated: 1 }).collect::<Vec<_>>();
        let (five, six) = (some(&[1, 2, 3, 4, 5]), some(&[1, 2, 3, 4, 5, 9]));
        let mut along = Along::default();
        along.follow(&five, 5, Some(2));
        assert_eq!((along.first, along.at), (0, Some(2)));
        // (mine's asked for and there, and the list hasn't got it yet)
        along.follow(&five, 5, Some(9));
        along.follow(&five, 5, Some(9));
        along.follow(&six, 5, Some(9));
        assert_eq!(along.first, 1, "it's off the strip's end");
        // (a look back along the strip isn't pulled away)
        along.first = 0;
        along.follow(&six, 5, Some(9));
        assert_eq!(along.first, 0);
        // Up from it and down again: it's come to again.
        along.follow(&six, 5, None);
        along.follow(&six, 5, Some(9));
        assert_eq!(along.first, 1);
    }
}
