//! The Four Houses (0.16.29): a house to a suit, of the night, of fire, of gold and of the forest. Blue, Dec 25, with a picture of a table and
//! the faces there had been since 0.13.22: "design much cooler looking awesome card faces". And that evening, having played with them: "These
//! look really really good and I want them as a deck I can earn/buy." It's won with a flush of every suit since 0.16.31 (`cards::HOUSES`); what
//! everybody plays with is the deck that's made for reading (`sharp_deck`).
//!
//! A royal or an ace is a picture up to the gold round it. A number is its suit, cut as a gem, set in a fine engraving of its ace. The
//! corner's drawn over them, bigger the smaller the card is (a seat's, one in a hand's story): what a card is has to be read at a glance,
//! wherever it is. And the light that goes over everything in the casino goes over their gold.
//!
//! How the pictures were made is in `rebuild/tools/cards`.

use eframe::egui::{self, Align2, Color32, CornerRadius, Painter, Pos2, Rect, Vec2, pos2, vec2};
use pyr_poker::cards::Card;

use super::cards;
use crate::casino::{look, sharp};

macro_rules! deck {
    ($($name:literal),* $(,)?) => {
        &[$((concat!("deck-", $name), include_bytes!(concat!("../../assets/cards/deck/", $name, ".webp")))),*]
    };
}

/// Its pictures: the royals and the aces and the numbers' grounds, all but their corners; the ranks and the suits that go there, side by side.
pub(crate) const PICS: &[(&str, &[u8])] = deck![
    "face-jc", "face-jd", "face-jh", "face-js", "face-qc", "face-qd", "face-qh", "face-qs", "face-kc", "face-kd", "face-kh", "face-ks", "face-ac", "face-ad", "face-ah", "face-as",
    "num-c", "num-d", "num-h", "num-s", "num-c4", "num-d4",
    "ranks-c", "ranks-d", "ranks-h", "ranks-s", "ranks-c4", "ranks-d4", "ranks-dark-c", "ranks-dark-d", "ranks-dark-h", "ranks-dark-s", "ranks-dark-d4",
    "suits", "suits-dark",
];

/// A card's as wide as 5 is to its 7.
const SHAPE: f32 = 5.0 / 7.0;
/// Its corners are this round, and its gold this far in and this wide: shares of its width, as everything here is.
const ROUND: f32 = 0.09;
const GOLD_IN: f32 = 0.022;
const GOLD_WIDE: f32 = 0.026;
/// Where the corner's rank goes and its suit (their pictures' places on the card), and the point they grow from on a small one.
const RANK: Rect = Rect { min: pos2(0.035, 0.0692), max: pos2(0.305, 0.3792) };
const SUIT: Rect = Rect { min: pos2(0.055, 0.3622), max: pos2(0.285, 0.5922) };
const FROM: Pos2 = pos2(0.055, 0.080);

/// What a card's made of.
struct Pieces {
    ground: &'static str,
    /// Which of how many, side by side in it.
    rank: (&'static str, u32, u32),
    suit: (&'static str, u32, u32),
    dark: bool,
}

/// (Suits are clubs, diamonds, hearts, spades; ranks from the 2. `four`: clubs are green and diamonds blue.)
fn pieces(card: Card, four: bool) -> Pieces {
    const FACES: [[&str; 4]; 4] = [
        ["deck-face-jc", "deck-face-jd", "deck-face-jh", "deck-face-js"],
        ["deck-face-qc", "deck-face-qd", "deck-face-qh", "deck-face-qs"],
        ["deck-face-kc", "deck-face-kd", "deck-face-kh", "deck-face-ks"],
        ["deck-face-ac", "deck-face-ad", "deck-face-ah", "deck-face-as"],
    ];
    let (r, s) = (card.rank() as usize, (card.suit() as usize).min(3));
    let other = four && s < 2;
    if r >= 9 {
        let ranks = if other && s == 1 { "deck-ranks-dark-d4" } else { ["deck-ranks-dark-c", "deck-ranks-dark-d", "deck-ranks-dark-h", "deck-ranks-dark-s"][s] };
        let suit = if other && s == 1 { 4 } else { [3, 1, 0, 2][s] };
        Pieces { ground: FACES[(r - 9).min(3)][s], rank: (ranks, (r as u32 - 9).min(3), 4), suit: ("deck-suits-dark", suit, 5), dark: true }
    } else {
        let which = if other { 4 + s } else { s };
        Pieces {
            ground: ["deck-num-c", "deck-num-d", "deck-num-h", "deck-num-s", "deck-num-c4", "deck-num-d4"][which],
            rank: (["deck-ranks-c", "deck-ranks-d", "deck-ranks-h", "deck-ranks-s", "deck-ranks-c4", "deck-ranks-d4"][which], r as u32, 9),
            suit: ("deck-suits", [3, 1, 0, 2, 5, 4][which], 6),
            dark: false,
        }
    }
}

/// How much bigger than its share a card's corner is, `px` of the screen's points across: a card in a seat is half as wide as one on the
/// board, and has to be read from as far away.
fn corner(px: f32) -> f32 {
    egui::remap_clamp(px, 56.0..=118.0, 1.72..=1.0)
}

/// The whole of a card that's in `r`: turning over, it's squeezed. And whether it is.
pub(super) fn whole(r: Rect) -> (Rect, bool) {
    let across = r.height() * SHAPE;
    if r.width() < across * 0.93 { (Rect::from_center_size(r.center(), vec2(across, r.height())), true) } else { (r, false) }
}

/// A place on a card (in shares of its width) that's `grown` times its size, on one that's in `on`.
fn at(on: Rect, q: Rect, grown: f32) -> Rect {
    let to = |c: Pos2| on.min + (FROM + (c - FROM) * grown).to_vec2() * on.width();
    Rect::from_min_max(to(q.min), to(q.max))
}

/// Has a card's pictures made that'll be shown in `r` soon (it's still turning over, or on its way): there at once when it's seen.
pub fn soon(p: &Painter, r: Rect, card: Card, four: bool) {
    let (on, _) = whole(r);
    let it = pieces(card, four);
    let grown = corner(on.width() * p.ctx().pixels_per_point());
    let _ = sharp::tex(p, it.ground, (0, 1), on, (0.5, 0.5));
    let _ = sharp::tex(p, it.rank.0, (it.rank.1, it.rank.2), at(on, RANK, grown), (0.5, 0.5));
    if it.dark || grown < 1.2 {
        let _ = sharp::tex(p, it.suit.0, (it.suit.1, it.suit.2), at(on, SUIT, grown), (0.5, 0.5));
    }
}

/// A card face up in `r`. `dim`: not part of the winning hand, or folded.
pub fn face(p: &Painter, r: Rect, card: Card, four: bool, dim: bool) {
    let (on, turning) = whole(r);
    let w = on.width();
    let round = CornerRadius::same((r.width().min(w) * ROUND).round() as u8);
    let it = pieces(card, four);
    p.rect_filled(r.translate(vec2(0.0, r.height() * 0.03)), round, Color32::from_black_alpha(80));
    // (Edge on: nothing to read.)
    if r.width() < 6.0 {
        p.rect_filled(r, round, if it.dark { NIGHT } else { IVORY });
        return;
    }
    // (Squeezed as it turns, all of it about its middle.)
    let k = r.width() / w;
    let onto = |q: Rect| if turning { Rect::from_min_max(pos2(r.left() + (q.left() - on.left()) * k, q.top()), pos2(r.left() + (q.right() - on.left()) * k, q.bottom())) } else { q };
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    let ink = cards::suit_color(card.suit(), four);
    match sharp::tex(p, it.ground, (0, 1), on, (0.5, 0.5)) {
        Some((t, there)) => {
            p.image(t.id(), onto(if turning { on } else { there }), uv, Color32::WHITE);
        }
        // (Its picture's still being made: a plain card meanwhile.)
        None => {
            p.rect_filled(r, round, if it.dark { NIGHT } else { IVORY });
            p.rect_stroke(r.shrink(GOLD_IN * w), round, egui::Stroke::new(GOLD_WIDE * w * k.max(0.4), GOLD), egui::StrokeKind::Inside);
            if !turning && !it.dark {
                cards::suit(p, Rect::from_center_size(on.min + vec2(0.555, 0.875) * w, Vec2::splat(0.5 * w)), card.suit(), ink);
            }
        }
    }
    let grown = corner(w * p.ctx().pixels_per_point());
    let there = at(on, RANK, grown);
    match sharp::tex(p, it.rank.0, (it.rank.1, it.rank.2), there, (0.5, 0.5)) {
        Some((t, there)) => {
            p.image(t.id(), onto(there), uv, Color32::WHITE);
        }
        None if !turning => {
            p.text(there.center(), Align2::CENTER_CENTER, cards::rank_text(card.rank()), crate::theme::display_font("anton", 0.26 * w * grown), if it.dark { Color32::WHITE } else { ink });
        }
        None => {}
    }
    // (A small number's suit is the big one it has.)
    if it.dark || grown < 1.2 {
        let there = at(on, SUIT, grown);
        match sharp::tex(p, it.suit.0, (it.suit.1, it.suit.2), there, (0.5, 0.5)) {
            Some((t, there)) => {
                p.image(t.id(), onto(there), uv, Color32::WHITE);
            }
            None if !turning => cards::suit(p, there.shrink(0.02 * w), card.suit(), if it.dark { Color32::WHITE } else { ink }),
            None => {}
        }
    }
    if dim {
        p.rect_filled(r, round, Color32::from_black_alpha(125));
    } else if !turning && w >= 58.0 {
        shine(p, on, it.dark && card.rank() < 12);
    }
}

/// How long the light of its house stands round a royal or an ace as it comes up on the board.
const LANDS: f32 = 0.75;

/// A royal or an ace turned up in `r`, `t` seconds ago: its house's light behind it, up at once and slowly out. (Behind the card: drawn
/// before it.)
pub fn lands(p: &Painter, r: Rect, card: Card, t: f32) {
    if card.rank() < 9 || !(0.0..LANDS).contains(&t) {
        return;
    }
    let k = (t / 0.10).min(1.0) * (1.0 - (t - 0.10).max(0.0) / (LANDS - 0.10)).powi(2);
    let [red, green, blue] = [[80.0, 215.0, 105.0], [255.0, 186.0, 70.0], [255.0, 84.0, 36.0], [84.0, 146.0, 255.0]][(card.suit() as usize).min(3)].map(|v: f32| (v * 0.80 * k) as u8);
    crate::casino::radial(p, r.center(), r.height() * (0.86 + 0.10 * (t / LANDS)), Color32::from_rgba_premultiplied(red, green, blue, 0), Color32::TRANSPARENT);
    p.ctx().request_repaint();
}

/// The light over the casino on a card's gold, and in its gem as it goes by. `royal`: there's no gem on it.
fn shine(p: &Painter, r: Rect, royal: bool) {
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
    if !royal {
        let gem = r.min + vec2(0.455, 0.735) * w;
        look::glint(p, gem, 0.15 * w, 0.9 * near(gem.x, 0.10 * w));
    }
}

const IVORY: Color32 = Color32::from_rgb(0xfb, 0xf6, 0xec);
const NIGHT: Color32 = Color32::from_rgb(0x17, 0x11, 0x15);
const GOLD: Color32 = Color32::from_rgb(0xd9, 0xa8, 0x3c);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::casino::pics;

    fn picture(name: &str) -> image::RgbaImage {
        image::load_from_memory(pics::bytes(name).unwrap_or_else(|| panic!("no {name}")).1).unwrap().into_rgba8()
    }

    /// Every card has all its pieces, whichever deck of colours: a ground of a card's shape, and in the corner a rank and a suit with something
    /// in them, clear of the cells beside.
    #[test]
    fn every_card_has_its_pieces() {
        let mut seen = std::collections::BTreeSet::new();
        for four in [false, true] {
            for suit in 0..4 {
                for rank in 0..13 {
                    let it = pieces(Card::new(rank, suit), four);
                    assert_eq!(it.dark, rank >= 9);
                    let ground = picture(it.ground);
                    assert!((ground.width() as f32 / ground.height() as f32 - SHAPE).abs() < 0.004, "{}", it.ground);
                    for (name, which, of) in [it.rank, it.suit] {
                        let all = picture(name);
                        let (left, wide) = sharp::part(all.width(), (which, of));
                        assert!(which < of);
                        let mut solid = 0;
                        for y in 0..all.height() {
                            for x in 0..wide {
                                let a = all.get_pixel(left + x, y)[3];
                                solid += (a > 200) as u32;
                                assert!(a < 60 || (1..wide - 1).contains(&x), "{name} {which} runs into its neighbour");
                            }
                        }
                        assert!(solid > wide * all.height() / 9, "{name} {which}: {solid}");
                    }
                    seen.insert((it.ground, it.rank, it.suit));
                }
            }
        }
        // (52 cards, and 26 of them again in other colours: but a club's a club to the royals.)
        assert_eq!(seen.len(), 52 + 26 - 4);
    }

    /// A number's rank can be read off its card: against what's under it, every bit of it, well over the 3 to 1 that letters this big need.
    #[test]
    fn a_rank_stands_out() {
        let light = |c: [f32; 3]| c.iter().zip([0.2126, 0.7152, 0.0722]).map(|(v, k)| k * if *v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }).sum::<f32>();
        for four in [false, true] {
            for suit in 0..4 {
                let it = pieces(Card::new(6, suit), four);
                let (ground, ranks) = (picture(it.ground), picture(it.rank.0));
                let wide = ranks.width() / it.rank.2;
                let to = ground.width() as f32;
                let mut worst = f32::MAX;
                for y in 0..ranks.height() {
                    for x in 0..wide {
                        let c = ranks.get_pixel(it.rank.1 * wide + x, y);
                        if c[3] > 250 {
                            let q = (RANK.min + vec2(x as f32, y as f32) / to).to_vec2() * to;
                            let g = ground.get_pixel(q.x as u32, q.y as u32);
                            let of = |p: &image::Rgba<u8>| light([p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0]);
                            let (a, b) = (of(c), of(g));
                            worst = worst.min((a.max(b) + 0.05) / (a.min(b) + 0.05));
                        }
                    }
                }
                assert!(worst >= 3.9, "{} on {}: {worst}", it.rank.0, it.ground);
            }
        }
    }

    /// The light behind a royal or an ace comes up with it and is gone again; a number has none; nor has a card that isn't up yet.
    #[test]
    fn only_a_royal_lands_in_a_light() {
        let ctx = egui::Context::default();
        let lit = |card: Card, t: f32| {
            let out = ctx.run(Default::default(), |ctx| lands(&ctx.layer_painter(egui::LayerId::background()), Rect::from_min_size(pos2(50.0, 50.0), vec2(105.0, 147.0)), card, t));
            out.shapes.iter().filter_map(|s| if let egui::Shape::Mesh(m) = &s.shape { m.vertices.iter().map(|v| v.color.r().max(v.color.g()).max(v.color.b())).max() } else { None }).max().unwrap_or(0)
        };
        let king = Card::new(11, 2);
        assert!(lit(king, 0.10) > 150 && lit(king, 0.10) > lit(king, 0.35) && lit(king, 0.35) > lit(king, 0.6));
        assert_eq!([lit(king, -0.05), lit(king, LANDS + 0.01), lit(Card::new(7, 2), 0.10)], [0, 0, 0]);
    }

    /// Nothing of a card is drawn off it, big or small, whole or turning over; and a small one's corner is bigger, and still on it.
    #[test]
    fn a_card_stays_on_itself() {
        for (px, turn) in [(170.0f32, 1.0f32), (105.0, 1.0), (48.0, 1.0), (30.0, 1.0), (105.0, 0.5), (105.0, 0.05)] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let card = Rect::from_center_size(pos2(300.0, 300.0), vec2(px * turn, px * 1.4));
            for c in [Card::new(11, 2), Card::new(8, 0), Card::new(12, 3), Card::new(0, 1)] {
                let started = std::time::Instant::now();
                loop {
                    let mut ready = false;
                    let out = ctx.run(Default::default(), |ctx| {
                        let p = ctx.layer_painter(egui::LayerId::background());
                        let (on, _) = whole(card);
                        let it = pieces(c, true);
                        ready = turn < 0.1 || [(it.ground, 0, 1, on), (it.rank.0, it.rank.1, it.rank.2, at(on, RANK, corner(on.width())))].iter().all(|(n, w, of, r)| sharp::tex(&p, n, (*w, *of), *r, (0.5, 0.5)).is_some());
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
        assert_eq!(corner(157.0), 1.0);
        assert!(corner(72.0) > 1.4);
        let small = Rect::from_min_size(Pos2::ZERO, vec2(1.0, 1.4));
        assert!(small.contains_rect(at(small, RANK, 1.72)) && small.contains_rect(at(small, SUIT, 1.72)));
    }
}
