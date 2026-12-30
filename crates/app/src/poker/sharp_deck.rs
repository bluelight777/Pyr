//! The deck everybody plays with, Sharp (0.16.31): made to be read. Blue, Dec 25, with a picture of his own hand in the Four Houses
//! (`deck`), a mint jack on black beside a dark six on ivory, both of clubs: "it's hard to know what I have cause the cards are so non
//! traditional. I want good looking cards, but easy to read as well as a poker player". Of two looks he took what's between them: the fat
//! corner of the one, the pips and the royals both ways up of the other.
//!
//! Every card's the same white in the same gold. A suit's one colour on every card it's on: in the corner, in the pips, on a royal as on a
//! seven, so what's suited looks it. A small card (a seat's, one in a hand's story) is its corner, bigger, and its suit once more: that's what's
//! read, and a royal's still a royal behind it. In a deck of four colours the royals of diamonds are dressed in blue: in red they'd be taken for hearts.
//!
//! How the pictures were made is in `rebuild/tools/cards`.

use eframe::egui::{self, Align2, Color32, CornerRadius, Painter, Pos2, Rect, Vec2, pos2, vec2};
use pyr_poker::cards::Card;

use super::cards;
use super::deck::whole;
use crate::casino::{look, sharp};

macro_rules! deck {
    ($($name:literal),* $(,)?) => {
        &[$((concat!("sharp-", $name), include_bytes!(concat!("../../assets/cards/sharp/", $name, ".webp")))),*]
    };
}

/// Its pictures: a card with nothing on it, the aces, the royals; the ranks and the suits side by side, and what's white round a royal's.
pub(crate) const PICS: &[(&str, &[u8])] = deck![
    "blank", "ace-c", "ace-d", "ace-h", "ace-s", "ace-c4", "ace-d4", "jc", "jd", "jh", "js", "jd4", "qc", "qd", "qh", "qs", "qd4", "kc", "kd", "kh", "ks", "kd4", "ranks-black", "ranks-red", "ranks-green",
    "ranks-blue", "ranks-edge", "suits", "suits-edge",
];

/// Its corners are this round, and its gold this far in and this wide: shares of its width, as everything here is.
const ROUND: f32 = 0.09;
const GOLD_IN: f32 = 0.018;
const GOLD_WIDE: f32 = 0.018;
/// Where the corner's rank goes and its suit (their pictures' places on the card), and the point they grow from on a small one.
const RANK: Rect = Rect { min: pos2(0.0435, 0.0534), max: pos2(0.4035, 0.5134) };
const SUIT: Rect = Rect { min: pos2(0.0685, 0.4162), max: pos2(0.3785, 0.7262) };
const FROM: Pos2 = pos2(0.056, 0.0784);
/// A suit's picture is this wide, and the suit in it this much of that.
const CELL: f32 = 0.31;
const IN_CELL: f32 = 0.268 / CELL;

/// How much bigger than its share a card's corner is, `px` of the screen's points across, `seen` of that to be seen before the next card of the hand: never so
/// big that what it says is under that. (Over [`ALONE`], there's no room for anything else.)
fn corner(px: f32, seen: f32) -> f32 {
    egui::remap_clamp(px, 56.0..=96.0, 1.5..=1.0).min((seen - 0.02 - FROM.x) / (WIDEST - FROM.x)).max(0.8)
}
/// Where the widest rank there is ends on a card, its corner its own size.
const WIDEST: f32 = 0.382;
const ALONE: f32 = 1.06;

/// What a card's made of. (Suits are clubs, diamonds, hearts, spades; ranks from the 2. `four`: clubs are green and diamonds blue.)
struct Pieces {
    /// The ace or the royal it is; a number's blank.
    ground: &'static str,
    /// The ranks in its ink, and the suit it is of the six side by side.
    ranks: &'static str,
    suit: u32,
    royal: bool,
}

fn pieces(card: Card, four: bool) -> Pieces {
    const ROYALS: [[&str; 5]; 3] = [["sharp-jc", "sharp-jd", "sharp-jh", "sharp-js", "sharp-jd4"], ["sharp-qc", "sharp-qd", "sharp-qh", "sharp-qs", "sharp-qd4"], ["sharp-kc", "sharp-kd", "sharp-kh", "sharp-ks", "sharp-kd4"]];
    const ACES: [&str; 6] = ["sharp-ace-c", "sharp-ace-d", "sharp-ace-h", "sharp-ace-s", "sharp-ace-c4", "sharp-ace-d4"];
    let (r, s) = (card.rank() as usize, (card.suit() as usize).min(3));
    let own = four && s < 2;
    Pieces {
        ground: match r {
            0..=8 => "sharp-blank",
            9..=11 => ROYALS[r - 9][if own && s == 1 { 4 } else { s }],
            _ => ACES[if own { 4 + s } else { s }],
        },
        ranks: if own { ["sharp-ranks-green", "sharp-ranks-blue"][s] } else { ["sharp-ranks-black", "sharp-ranks-red", "sharp-ranks-red", "sharp-ranks-black"][s] },
        suit: if own { [5, 4][s] } else { [3, 1, 0, 2][s] },
        royal: (9..12).contains(&r),
    }
}

/// Where a number's pips go: (across, down) in shares of its width and height, and how big they are. Clear of the corner, two rows of them and
/// one between; those under the middle are the other way up.
fn pips(rank: u8) -> (&'static [(f32, f32)], f32) {
    const L: f32 = 0.545;
    const C: f32 = 0.690;
    const R: f32 = 0.835;
    const T: f32 = 0.145;
    const B: f32 = 1.0 - T;
    const M: f32 = 0.5;
    const U: f32 = T + (B - T) / 3.0;
    const D: f32 = 1.0 - U;
    const UP: f32 = (T + M) / 2.0;
    const DOWN: f32 = 1.0 - UP;
    const TEN_UP: f32 = (T + U) / 2.0;
    const TEN_DOWN: f32 = 1.0 - TEN_UP;
    let at: &[(f32, f32)] = match rank + 2 {
        2 => &[(C, T), (C, B)],
        3 => &[(C, T), (C, M), (C, B)],
        4 => &[(L, T), (R, T), (L, B), (R, B)],
        5 => &[(L, T), (R, T), (C, M), (L, B), (R, B)],
        6 => &[(L, T), (R, T), (L, M), (R, M), (L, B), (R, B)],
        7 => &[(L, T), (R, T), (C, UP), (L, M), (R, M), (L, B), (R, B)],
        8 => &[(L, T), (R, T), (C, UP), (L, M), (R, M), (C, DOWN), (L, B), (R, B)],
        9 => &[(L, T), (R, T), (L, U), (R, U), (C, M), (L, D), (R, D), (L, B), (R, B)],
        _ => &[(L, T), (R, T), (C, TEN_UP), (L, U), (R, U), (L, D), (R, D), (C, TEN_DOWN), (L, B), (R, B)],
    };
    (at, if rank + 2 < 9 { 0.192 } else { 0.168 })
}

/// A pip's picture `(x, y)` on a card in `on`.
fn pip(on: Rect, (x, y): (f32, f32), size: f32) -> Rect {
    Rect::from_center_size(on.min + vec2(x * on.width(), y * on.height()), Vec2::splat(size / IN_CELL * on.width()))
}

/// Beside a corner that's `grown`, on a card with no room for pips: its suit once more at the foot, as big as there's room for there. (The other of the two
/// looks he had to pick from: "A is easy to read, I like that".) All of it's in the `seen` of the card there is to see; where that's too little for it, there's none.
fn beside(on: Rect, grown: f32, seen: f32) -> Option<Rect> {
    const EDGE: f32 = 0.065;
    let right = (1.0 - EDGE).min(seen - 0.04);
    let size = right - (FROM.x + (WIDEST - FROM.x) * grown + 0.02);
    let c = pos2(right - size / 2.0, 1.4 - EDGE - size / 2.0);
    (size >= 0.19).then(|| Rect::from_center_size(on.min + c.to_vec2() * on.width(), Vec2::splat(size / IN_CELL * on.width())))
}

/// A place on a card (in shares of its width) that's `grown` times its size, on one that's in `on`.
fn at(on: Rect, q: Rect, grown: f32) -> Rect {
    let to = |c: Pos2| on.min + (FROM + (c - FROM) * grown).to_vec2() * on.width();
    Rect::from_min_max(to(q.min), to(q.max))
}

/// The same place, the card turned round.
fn round_the_other_way(on: Rect, q: Rect) -> Rect {
    let to = |c: Pos2| on.center() + (on.center() - c);
    Rect::from_min_max(to(q.max), to(q.min))
}

/// Has a card's pictures made that'll be shown in `r` soon (it's still turning over, or on its way): there at once when it's seen.
pub fn soon(p: &Painter, r: Rect, card: Card, four: bool, seen: (f32, f32)) {
    let (on, _) = whole(r);
    let it = pieces(card, four);
    let grown = corner(on.width() * p.ctx().pixels_per_point(), seen.0);
    let middle = (0.5, 0.5);
    let _ = sharp::tex(p, if grown > ALONE && !it.royal { "sharp-blank" } else { it.ground }, (0, 1), on, middle);
    let _ = sharp::tex(p, it.ranks, (card.rank() as u32, 13), at(on, RANK, grown), middle);
    let _ = sharp::tex(p, "sharp-suits", (it.suit, 6), at(on, SUIT, grown), middle);
    if it.royal {
        let _ = sharp::tex(p, "sharp-ranks-edge", (card.rank() as u32 - 9, 3), at(on, RANK, grown), middle);
        let _ = sharp::tex(p, "sharp-suits-edge", (SHAPES[card.suit() as usize & 3], 4), at(on, SUIT, grown), middle);
    } else if grown > ALONE {
        let _ = beside(on, grown, seen.1).and_then(|there| sharp::tex(p, "sharp-suits", (it.suit, 6), there, middle));
    } else if card.rank() < 9 {
        let _ = sharp::tex(p, "sharp-suits", (it.suit, 6), pip(on, (0.5, 0.5), pips(card.rank()).1), middle);
    }
}

/// Which of the four shapes a suit is, side by side: hearts, diamonds, spades, clubs.
const SHAPES: [u32; 4] = [3, 1, 0, 2];

/// Which way up a picture goes.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Up,
    /// Its foot at the top.
    Over,
    /// Turned round.
    Round,
}

/// A card face up in `r`. `dim`: not part of the winning hand, or folded.
pub fn face(p: &Painter, r: Rect, card: Card, four: bool, dim: bool) {
    face_seen(p, r, card, four, dim, (1.0, 1.0));
}

/// The same, one of a hand's that lie on each other (`cards::face_seen`).
pub fn face_seen(p: &Painter, r: Rect, card: Card, four: bool, dim: bool, seen: (f32, f32)) {
    let (on, turning) = whole(r);
    let w = on.width();
    let round = CornerRadius::same((r.width().min(w) * ROUND).round() as u8);
    p.rect_filled(r.translate(vec2(0.0, r.height() * 0.03)), round, Color32::from_black_alpha(80));
    // (Edge on: nothing to read.)
    if r.width() < 6.0 {
        p.rect_filled(r, round, WHITE);
        return;
    }
    let it = pieces(card, four);
    // (Squeezed as it turns, all of it about its middle.)
    let k = r.width() / w;
    let onto = |q: Rect| if turning { Rect::from_min_max(pos2(r.left() + (q.left() - on.left()) * k, q.top()), pos2(r.left() + (q.right() - on.left()) * k, q.bottom())) } else { q };
    let put = |name: &str, cell: (u32, u32), q: Rect, way: Way| {
        let Some((t, there)) = sharp::tex(p, name, cell, q, (0.5, 0.5)) else { return false };
        let uv = match way {
            Way::Up => Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Way::Over => Rect::from_min_max(pos2(0.0, 1.0), pos2(1.0, 0.0)),
            Way::Round => Rect::from_min_max(pos2(1.0, 1.0), Pos2::ZERO),
        };
        p.image(t.id(), onto(there), uv, Color32::WHITE);
        true
    };
    let ink = cards::suit_color(card.suit(), four);
    let grown = corner(w * p.ctx().pixels_per_point(), seen.0);
    let alone = grown > ALONE;
    if !put(if alone && !it.royal { "sharp-blank" } else { it.ground }, (0, 1), if turning { on } else { r }, Way::Up) {
        // (Its picture's still being made: a plain card meanwhile.)
        p.rect_filled(r, round, WHITE);
        p.rect_stroke(r.shrink(GOLD_IN * w), round, egui::Stroke::new(GOLD_WIDE * w * k.max(0.4), GOLD), egui::StrokeKind::Inside);
    }
    let (rank, suit) = (at(on, RANK, grown), at(on, SUIT, grown));
    // (What it is can be read from the first, its pictures made or not: a royal was a white card till they were.)
    let put_suit = |there: Rect, way: Way| {
        if !put("sharp-suits", (it.suit, 6), there, way) && !turning && way == Way::Up {
            cards::suit(p, Rect::from_center_size(there.center(), there.size() * IN_CELL), card.suit(), ink);
        }
    };
    let put_rank = |there: Rect, way: Way| {
        if !put(it.ranks, (card.rank() as u32, 13), there, way) && !turning && way == Way::Up {
            p.text(there.center(), Align2::CENTER_CENTER, cards::rank_text(card.rank()), crate::theme::display_font("archivo-black", 0.42 * w * grown), ink);
        }
    };
    if it.royal {
        // (White round both of them before either's drawn: they're over somebody.)
        let ways = [Some((rank, suit, Way::Up)), (!alone).then(|| (round_the_other_way(on, rank), round_the_other_way(on, suit), Way::Round))];
        for (rank, suit, way) in ways.into_iter().flatten() {
            put("sharp-ranks-edge", (card.rank() as u32 - 9, 3), rank, way);
            put("sharp-suits-edge", (SHAPES[card.suit() as usize & 3], 4), suit, way);
            put_suit(suit, way);
            put_rank(rank, way);
        }
    } else if card.rank() < 9 && !alone {
        let (spots, size) = pips(card.rank());
        for &spot in spots {
            let there = pip(on, spot, size);
            if !put("sharp-suits", (it.suit, 6), there, if spot.1 > 0.5 { Way::Over } else { Way::Up }) && !turning {
                cards::suit(p, Rect::from_center_size(there.center(), there.size() * IN_CELL), card.suit(), ink);
            }
        }
    }
    if !it.royal {
        if alone && let Some(there) = beside(on, grown, seen.1) {
            put("sharp-suits", (it.suit, 6), there, Way::Up);
        }
        put_suit(suit, Way::Up);
        put_rank(rank, Way::Up);
    }
    if dim {
        p.rect_filled(r, round, Color32::from_black_alpha(125));
    } else if !turning && w >= 58.0 {
        shine(p, on, card.rank() == 12 && !alone);
    }
}

/// The light over the casino on a card's gold, and on an ace's own suit as it goes by.
fn shine(p: &Painter, r: Rect, ace: bool) {
    let w = r.width();
    let near = |x: f32, wide: f32| (-((x - look::light()) / wide).powi(2)).exp();
    if near(look::light().clamp(r.left(), r.right()), 0.45 * w) < 0.02 {
        return;
    }
    look::rim(p, r.shrink(GOLD_IN * w), (ROUND - GOLD_IN) * w, GOLD_WIDE * w, |q, _, _| {
        // (It leans, as it does on all the casino's metal.)
        let v = 185.0 * near(q.x + 0.22 * (q.y - r.center().y), 0.30 * w);
        Color32::from_rgba_premultiplied(v as u8, (v * 0.93) as u8, (v * 0.72) as u8, 0)
    });
    if ace {
        let on = r.min + vec2(0.55, 0.93) * w;
        look::glint(p, on, 0.13 * w, 0.8 * near(on.x, 0.10 * w));
    }
}

const WHITE: Color32 = Color32::from_rgb(0xfd, 0xfc, 0xf8);
const GOLD: Color32 = Color32::from_rgb(0xd9, 0xa8, 0x3c);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::casino::pics;

    fn picture(name: &str) -> image::RgbaImage {
        image::load_from_memory(pics::bytes(name).unwrap_or_else(|| panic!("no {name}")).1).unwrap().into_rgba8()
    }

    /// What's solid of the `which`th of `of` side by side in a picture: its ink, in the middle, and the box it fills (shares of its cell).
    fn ink_of(all: &image::RgbaImage, which: u32, of: u32) -> ([f32; 3], Rect) {
        let (left, wide) = sharp::part(all.width(), (which, of));
        let (mut sum, mut n, mut min, mut max) = ([0f32; 3], 0f32, pos2(1.0, 1.0), pos2(0.0, 0.0));
        for y in 0..all.height() {
            for x in 0..wide {
                let c = all.get_pixel(left + x, y);
                if c[3] > 200 {
                    let q = pos2(x as f32 / wide as f32, y as f32 / all.height() as f32);
                    (min, max) = (min.min(q), max.max(q));
                    for i in 0..3 {
                        sum[i] += c[i] as f32;
                    }
                    n += 1.0;
                }
            }
        }
        assert!(n > 100.0);
        (sum.map(|v| v / n), Rect::from_min_max(min, max))
    }

    fn all_of_them() -> impl Iterator<Item = (Card, bool)> {
        [false, true].into_iter().flat_map(|four| (0..4u8).flat_map(move |s| (0..13u8).map(move |r| (Card::new(r, s), four))))
    }

    /// Every card has all its pieces, whichever deck of colours: a ground of a card's shape, and in the corner a rank and a suit with something in
    /// them, clear of the ones beside.
    #[test]
    fn every_card_has_its_pieces() {
        let mut seen = std::collections::BTreeSet::new();
        for (card, four) in all_of_them() {
            let it = pieces(card, four);
            seen.insert((it.ground, it.ranks, it.suit, card.rank()));
        }
        // (52 of them, and clubs and diamonds again in their own colours.)
        assert_eq!(seen.len(), 52 + 26);
        for (name, _) in PICS {
            let im = picture(name);
            let of = match *name {
                "sharp-ranks-edge" => 3,
                "sharp-suits" => 6,
                "sharp-suits-edge" => 4,
                n if n.starts_with("sharp-ranks") => 13,
                _ => {
                    assert!((im.width() as f32 / im.height() as f32 - 5.0 / 7.0).abs() < 0.004, "{name}");
                    continue;
                }
            };
            for which in 0..of {
                ink_of(&im, which, of);
                let (left, wide) = sharp::part(im.width(), (which, of));
                for y in 0..im.height() {
                    for x in [0, wide - 1] {
                        assert!(im.get_pixel(left + x, y)[3] < 90, "{name} {which} runs into its neighbour");
                    }
                }
            }
        }
    }

    /// What's suited looks it: whatever's on a card of a suit is that suit's one colour, a royal's as a seven's, and no two colours in a deck are near
    /// each other. (The Four Houses' jack of clubs is mint and its six nearly black: that's why there's this deck.)
    #[test]
    fn a_suit_is_one_colour_on_every_card() {
        let suits = picture("sharp-suits");
        let far = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f32>().sqrt();
        for four in [false, true] {
            let mut colours: Vec<[f32; 3]> = Vec::new();
            for s in 0..4u8 {
                let it = pieces(Card::new(5, s), four);
                let own = ink_of(&suits, it.suit, 6).0;
                for r in 0..13u8 {
                    let this = pieces(Card::new(r, s), four);
                    assert_eq!((this.ranks, this.suit), (it.ranks, it.suit), "{r} {s}");
                    assert!(far(ink_of(&picture(this.ranks), r as u32, 13).0, own) < 14.0, "{r} of {s}, four: {four}");
                }
                // (The same ink, light at the top and dark at the foot of shapes that aren't alike: a little off, taken all together.)
                if colours.iter().all(|c| far(*c, own) > 14.0) {
                    colours.push(own);
                }
            }
            assert_eq!(colours.len(), if four { 4 } else { 2 });
            for (i, a) in colours.iter().enumerate() {
                for b in &colours[i + 1..] {
                    assert!(far(*a, *b) > 95.0, "{a:?} {b:?}");
                }
            }
            // (And each of them stands out on the white: 4.5 to 1, what small print is held to.)
            let light = |c: [f32; 3]| c.iter().zip([0.2126, 0.7152, 0.0722]).map(|(v, k)| k * (v / 255.0f32).powf(2.2)).sum::<f32>();
            for c in colours {
                assert!((light([253.0, 252.0, 248.0]) + 0.05) / (light(c) + 0.05) > 4.5, "{c:?}");
            }
        }
    }

    /// The corner's as big as it is and nothing touches it: a number's pips are clear of its rank and its suit, and of each other and the gold.
    #[test]
    fn a_numbers_pips_are_clear_of_its_corner() {
        let on = Rect::from_min_size(Pos2::ZERO, vec2(1.0, 1.4));
        let (ranks, suits) = (picture("sharp-ranks-red"), picture("sharp-suits"));
        let solid = |cell: Rect, ink: Rect| Rect::from_min_max(cell.min + ink.min.to_vec2() * cell.size(), cell.min + ink.max.to_vec2() * cell.size());
        for rank in 0..9u8 {
            let r = solid(at(on, RANK, 1.0), ink_of(&ranks, rank as u32, 13).1);
            // (It's a fifth of a card high at the least: an eighth's what a printed one has.)
            assert!(r.height() > 0.2 * 1.4, "{rank}: {r:?}");
            for suit in 0..4u32 {
                let ink = ink_of(&suits, suit, 6).1;
                let s = solid(at(on, SUIT, 1.0), ink);
                assert!(!r.intersects(s), "{rank} {suit}: {r:?} {s:?}");
                let (spots, size) = pips(rank);
                assert_eq!(spots.len(), rank as usize + 2);
                let all: Vec<Rect> = spots.iter().map(|&q| solid(pip(on, q, size), ink)).collect();
                for (i, a) in all.iter().enumerate() {
                    assert!(!a.expand(0.02).intersects(r) && !a.expand(0.02).intersects(s), "{rank} {suit}: {a:?}");
                    assert!(on.shrink(GOLD_IN + GOLD_WIDE + 0.012).contains_rect(*a), "{rank} {suit}: {a:?}");
                    assert!(all[i + 1..].iter().all(|b| !a.intersects(*b)), "{rank} {suit}");
                }
            }
        }
    }

    /// A small card's suit at its foot is clear of its corner, however big that's grown, and of the gold; and big enough to be worth having.
    #[test]
    fn a_small_cards_suit_is_clear_of_its_corner() {
        let on = Rect::from_min_size(Pos2::ZERO, vec2(1.0, 1.4));
        let (ranks, suits) = (picture("sharp-ranks-red"), picture("sharp-suits"));
        let solid = |cell: Rect, ink: Rect| Rect::from_min_max(cell.min + ink.min.to_vec2() * cell.size(), cell.min + ink.max.to_vec2() * cell.size());
        for px in 30..=91 {
            let grown = corner(px as f32, 1.0);
            assert!(grown > ALONE, "{px}");
            for suit in 0..4 {
                let ink = ink_of(&suits, suit, 6).1;
                let (foot, s) = (solid(beside(on, grown, 1.0).unwrap(), ink), solid(at(on, SUIT, grown), ink));
                assert!(!foot.expand(0.01).intersects(s) && on.shrink(GOLD_IN + GOLD_WIDE + 0.012).contains_rect(foot), "{px} {suit}: {foot:?} {s:?}");
                assert!(foot.height() > 0.30, "{px} {suit}: {foot:?}");
                // (Under the next card of its hand by so much: it's in what there is to see, or it isn't there.)
                for seen in [0.42, 0.55, 0.72, 0.8] {
                    let there = beside(on, corner(px as f32, seen), seen).map(|r| solid(r, ink));
                    assert!(there.is_none_or(|f| f.right() < seen - 0.02 && f.height() > 0.15 && !f.expand(0.01).intersects(solid(at(on, SUIT, corner(px as f32, seen)), ink))), "{px} {suit} {seen}: {there:?}");
                }
                for rank in (0..9).chain([12]) {
                    assert!(!foot.expand(0.01).intersects(solid(at(on, RANK, grown), ink_of(&ranks, rank, 13).1)), "{px} {suit} {rank}");
                }
            }
        }
        // (Two cards somebody shows at a table as big as his screen has it: there on both. Four: on the last alone.)
        assert!(beside(on, corner(72.0, 0.78), 0.78).is_some() && beside(on, corner(60.0, 0.55), 0.55).is_none());
    }

    /// A royal's letter and its suit are in the middle of their own white, over whoever's under them. (The sheets' cells aren't a whole number of points wide,
    /// and cut as if they were, the K's white was all to its left.)
    #[test]
    fn a_royals_corner_is_on_its_own_white() {
        for (inks, edges, of, pairs) in [("sharp-ranks-black", "sharp-ranks-edge", (13, 3), &[(9, 0), (10, 1), (11, 2)][..]), ("sharp-suits", "sharp-suits-edge", (6, 4), &[(0, 0), (1, 1), (2, 2), (3, 3), (4, 1), (5, 3)])] {
            let (inks, edges) = (picture(inks), picture(edges));
            for &(i, e) in pairs {
                let (ink, white) = (ink_of(&inks, i, of.0).1, ink_of(&edges, e, of.1).1);
                let (left, right) = (ink.left() - white.left(), white.right() - ink.right());
                assert!(left > 0.012 && right > 0.012, "{i}: {left} of white to its left, {right} to its right");
                assert!((left - right).abs() < 0.012, "{i}: {left} of white to its left, {right} to its right");
            }
        }
    }

    /// Omaha's four lie on each other: however small they are, all of what a card's corner says is on what there is to see of it.
    #[test]
    fn a_corner_is_never_under_the_next_card() {
        let on = Rect::from_min_size(Pos2::ZERO, vec2(1.0, 1.4));
        let ranks = picture("sharp-ranks-black");
        // (What's clear at a poker table; at blackjack, the dealer's cards and a hand of two to five, and by myself; and in a player's window. It was only the
        // poker table's that knew: at blackjack a hand of five had a third of every rank under the next card. 0.16.32.)
        use crate::casino::bjtable::{APART, dealers, fan};
        for code in [include_str!("../casino/bjtable.rs"), include_str!("../casino/blackjack.rs")] {
            for whole in [concat!("cards::", "face("), concat!("cards::", "soon(")] {
                assert!(!code.contains(whole), "{whole} for a card with another over the end of it");
            }
        }
        for seen in [0.42f32, 0.55, 0.72, 1.0, APART, dealers(6), dealers(8), fan(2), fan(4), fan(5), 0.62, 0.34, 26.0 / 31.0] {
            for px in 24..200 {
                let cell = at(on, RANK, corner(px as f32, seen));
                for rank in 0..13 {
                    let right = cell.left() + ink_of(&ranks, rank, 13).1.right() * cell.width();
                    assert!(right < seen, "{px} {seen} {rank}: {right}");
                }
            }
        }
        // (And no smaller than it has to be.)
        let widest = (0..13).map(|r| at(on, RANK, 1.0).left() + ink_of(&ranks, r, 13).1.right() * at(on, RANK, 1.0).width()).fold(0.0, f32::max);
        assert!((WIDEST - 0.006..=WIDEST).contains(&widest), "{widest}");
        assert_eq!(corner(60.0, 0.72), corner(60.0, 1.0));
    }

    /// Nothing of a card is drawn off it, big or small, whole or turning over; and a small one's corner is bigger, and still on it.
    #[test]
    fn a_card_stays_on_itself() {
        for (px, turn) in [(170.0f32, 1.0f32), (105.0, 1.0), (48.0, 1.0), (30.0, 1.0), (105.0, 0.5), (105.0, 0.05)] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let card = Rect::from_center_size(pos2(300.0, 300.0), vec2(px * turn, px * 1.4));
            for c in [Card::new(11, 2), Card::new(8, 0), Card::new(12, 3), Card::new(0, 1), Card::new(10, 1)] {
                let started = std::time::Instant::now();
                loop {
                    let mut ready = false;
                    let out = ctx.run(Default::default(), |ctx| {
                        let p = ctx.layer_painter(egui::LayerId::background());
                        let (on, _) = whole(card);
                        let it = pieces(c, true);
                        let grown = corner(on.width(), 1.0);
                        ready = turn < 0.1
                            || [("sharp-suits", it.suit, 6, at(on, SUIT, grown)), (it.ranks, c.rank() as u32, 13, at(on, RANK, grown)), (if grown > ALONE && !it.royal { "sharp-blank" } else { it.ground }, 0, 1, on)]
                                .iter()
                                .all(|(n, w, of, r)| sharp::tex(&p, n, (*w, *of), *r, (0.5, 0.5)).is_some());
                        face(&p, card, c, true, false);
                    });
                    for s in &out.shapes {
                        let b = s.shape.visual_bounding_rect();
                        assert!(b.is_negative() || card.expand2(vec2(2.5, px * 0.05)).contains_rect(b), "{px} {turn}: {b:?} of {card:?}");
                    }
                    if ready {
                        break;
                    }
                    assert!(started.elapsed().as_secs() < 60, "its pictures never came");
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
        }
        assert_eq!(corner(145.0, 1.0), 1.0);
        assert!(corner(71.0, 1.0) > 1.25);
        let small = Rect::from_min_size(Pos2::ZERO, vec2(1.0, 1.4));
        assert!(small.contains_rect(at(small, RANK, 1.5)) && small.contains_rect(at(small, SUIT, 1.5)));
    }
}
