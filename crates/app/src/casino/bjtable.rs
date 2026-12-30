//! Blackjack at a table of seven (0.12.0 servers): people and bots in the seats against one
//! dealer, a round every few seconds. The table is the Meshy art (`table-blackjack.webp`), each
//! seat on one of its betting circles. Cards slide out of the shoe in dealing order, the
//! dealer's hole card turns over once the seats are done, and every round is checked by this
//! Pyr (the engine plays it again from its seeds: see `pyr_engine::poker::BjLive`).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_engine::poker::{Coming, SeedAt};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::cards::Card;
use pyr_poker::casino::bjtable::{RoundView, SEATS, SeatPlay};
use pyr_poker::casino::blackjack::{self as bj, Action, Phase};
use pyr_poker::net::{BjSeatView, BjStage, BjView, TableGame, ToServer};

use super::{chips_now, col, ease_out, hgrad, vgrad};
use crate::app::PyrApp;
use crate::poker::cards::{self as cards, chips_text};
use crate::theme;

/// The art's size, and the part of it that always shows (the table, rail to rail).
const ART: Vec2 = vec2(1376.0, 774.0);
const SHOW: Rect = Rect { min: pos2(166.0, 64.0), max: pos2(1214.0, 702.0) };
/// Each seat's betting circle as it's painted on the art, first base (seat 0, on the dealer's left) first. (Measured on the picture, to a tenth: they're circles seen
/// from over the middle of the table, so those at its ends are longer than they're wide, and lean. Mine was ringed with a round one, beside the painted.)
const RINGS: [Ring; SEATS] = [
    Ring { at: (1052.9, 339.4), half: (29.5, 26.2), lean: 20.0 },
    Ring { at: (970.3, 452.6), half: (30.4, 27.9), lean: 24.0 },
    Ring { at: (842.6, 529.3), half: (30.9, 29.1), lean: 24.0 },
    Ring { at: (688.5, 556.8), half: (30.9, 29.8), lean: 1.0 },
    Ring { at: (534.6, 529.3), half: (30.8, 29.2), lean: -23.0 },
    Ring { at: (406.9, 452.6), half: (30.3, 27.8), lean: -25.0 },
    Ring { at: (324.4, 339.4), half: (29.5, 26.2), lean: -21.0 },
];
const CIRCLE_R: f32 = 31.0;
/// How wide what's on its bar is while I bet, my chips aside, from the right: Stand up, the emotes, Bet, Clear (or Rebet) and Auto rebet.
pub(super) const ON_ITS_BAR: [f32; 5] = [112.0, 56.0, 190.0, 118.0, 128.0];
/// The dealer's chips, their cards under those, and the shoe the cards come out of.
const TRAY_AT: (f32, f32) = (688.5, 175.6);
const DEALER_AT: (f32, f32) = (688.5, 292.0);
const SHOE_AT: (f32, f32) = (978.0, 204.0);
const SHOE: Rect = Rect { min: pos2(944.0, 133.0), max: pos2(1013.4, 240.6) };
/// The felt's edge beside the last seats: this far from its middle.
const FELT_ENDS: f32 = 455.0;
/// What's printed on the felt, either side of the dealer's cards: each line's middle, in letters `PRINTED` big. (It was one long line across the middle, where
/// everybody's cards lie: with two hands dealt it said "BL  KJACK P  S 3 TO 2".) And the dealer's own rule, under what their cards come to.
const PRINT: [((f32, f32), &str); 4] = [((497.0, 263.0), "BLACKJACK"), ((497.0, 290.0), "PAYS 3 TO 2"), ((880.0, 263.0), "INSURANCE"), ((880.0, 290.0), "PAYS 2 TO 1")];
const PRINTED: f32 = 24.0;
const RULE_AT: (f32, f32) = (688.5, 374.0);
const RULE: &str = "Dealer stands on soft 17";
/// A card.
const CARD: Vec2 = vec2(58.0, 81.2);
/// Two stacks side by side in a circle: how far each is from its middle, of how far round it is.
const BESIDE: f32 = 0.37;
/// Once the results show: when the chips start to move (the lost ones to the dealer's, what's won from there), and how long they take; when what's theirs goes to
/// whoever's it is, and how long that takes.
const PAID_AT: f32 = 0.45;
const PAY: f32 = 0.6;
const HOME_AT: f32 = 2.3;
const HOME: f32 = 0.4;
/// The dealer among the seats (in the cards' keys).
const DEALER: u8 = u8::MAX;
/// Between cards as they're dealt; the dealer's draws come slower; a card's slide.
const DEAL_GAP: f32 = 0.2;
const DRAW_GAP: f32 = 0.55;
const SLIDE: f32 = 0.3;
/// The controls along the bottom, and the tables along the top.
const BAR_H: f32 = 96.0;
use super::picker::STRIP_H;

#[derive(Default)]
pub struct BjTableUi {
    /// The table I'm at (watching, or sitting): its server and id.
    pub at: Option<(String, u64)>,
    /// When the tables were last asked for, and the table to watch.
    asked: Option<Instant>,
    watch_asked: Option<Instant>,
    /// A table I opened: the newest table (above this id) is the one to go to, once it's here. (Asked for when.)
    pub(super) follow_new: Option<(u64, Instant)>,
    /// The one I went to so, and when: the list of them hasn't got it for a moment yet.
    opened: Option<(u64, Instant)>,
    /// My bet for the next round as I put it together, my last one, and whether it's placed
    /// again by itself every round; a bet made while the last round was still on the table.
    pub bet: u64,
    pub last_bet: u64,
    pub auto: bool,
    queued: bool,
    /// The round I've bet in (a bet goes once a round).
    bet_round: Option<u64>,
    /// When each card came out, and the card it was: by seat (`DEALER` for the dealer), hand
    /// and card.
    appear: HashMap<(u8, usize, usize), (Instant, Card)>,
    /// The round on the table (its cards are forgotten when the next one's dealt), whether its
    /// hole card was seen face down here (so its turning over is shown), and the last round
    /// whose betting was watched here (its deal is shown coming out).
    deal: Option<u64>,
    hole_seen: bool,
    betting_seen: Option<u64>,
    /// A round over: when the hole card turns over, and when the results show.
    reveal: Option<(Instant, Instant)>,
    /// My chips while the round played (the balance waits on them until the results show).
    playing_chips: Option<u64>,
    pub hint: bool,
}

/// Where the art is on the screen: `origin` + a point on the art × `k`.
#[derive(Clone, Copy)]
struct Fit {
    k: f32,
    origin: Pos2,
}

impl Fit {
    fn new(room: Rect) -> Fit {
        let k = (room.width() / SHOW.width()).min(room.height() / SHOW.height()).max(0.2);
        Fit { k, origin: room.center() - SHOW.center().to_vec2() * k }
    }

    fn at(&self, (x, y): (f32, f32)) -> Pos2 {
        self.origin + vec2(x, y) * self.k
    }
}

/// A betting circle painted on the felt: its middle, half of its length and of its width, and how far it leans (degrees, clockwise).
#[derive(Clone, Copy)]
struct Ring {
    at: (f32, f32),
    half: (f32, f32),
    lean: f32,
}

impl Ring {
    /// `frac` of the way round it, clockwise from its top, on the screen: its middle at `c`, `k` to the art's unit.
    fn way(self, c: Pos2, k: f32, frac: f32) -> Vec<Pos2> {
        let n = (72.0 * frac).ceil().max(2.0) as usize;
        let lean = self.lean.to_radians();
        let (sin, cos) = lean.sin_cos();
        (0..=n)
            .map(|i| {
                let (y, x) = (std::f32::consts::TAU * frac * i as f32 / n as f32 - std::f32::consts::FRAC_PI_2 - lean).sin_cos();
                let (x, y) = (x * self.half.0 * k, y * self.half.1 * k);
                c + vec2(x * cos - y * sin, x * sin + y * cos)
            })
            .collect()
    }

    /// The whole of it.
    fn round(self, c: Pos2, k: f32) -> Vec<Pos2> {
        let mut all = self.way(c, k, 1.0);
        all.pop();
        all
    }
}

/// Where a seat's cards lie: how big each of them is, how far each hand's middle is from the next one's, and of each hand the middle of its first card, and from each to the next.
struct Dealt {
    size: Vec2,
    spread: f32,
    hands: Vec<(Pos2, Vec2)>,
}

/// Seat `i`'s, over its circle; `hands`: how many cards each has.
/// (Where there are more hands the cards are smaller, and each hand's as far from the next one's as the longest of them takes. Each card steps far enough right that the one under it shows
/// its rank and suit, a "10" too.)
fn dealt(i: usize, fit: Fit, hands: &[usize]) -> Dealt {
    let (k, n) = (fit.k, hands.len().max(1) as f32);
    let size = CARD
        * k
        * match hands.len() {
            0 | 1 => 1.0,
            2 => 0.86,
            _ => 0.72,
        };
    let widest = hands.iter().map(|m| 1.0 + fan(*m) * m.saturating_sub(1) as f32).fold(1.0f32, f32::max);
    let spread = size.x * (widest + 0.22);
    let aside = cards_aside(i, (n * spread - 0.22 * size.x) / k);
    let over = fit.at(RINGS[i].at) + vec2(aside * k, -(CIRCLE_R + 4.0) * k - size.y * 0.55);
    let hands = hands
        .iter()
        .enumerate()
        .map(|(h, m)| {
            let last = m.saturating_sub(1) as f32;
            // (A little higher from each to the next, and in all no higher than two and a half cards go: what's said over them is right under what's printed.)
            let step = vec2(size.x * fan(*m), -size.y * 0.07 * (1.5 / last.max(1.0)).min(1.0));
            (over + vec2((h as f32 - (n - 1.0) / 2.0) * spread, 0.0) - step * (last / 2.0), step)
        })
        .collect();
    Dealt { size, spread, hands }
}

/// How far aside from over its circle the middle of a seat's cards goes, `wide` in all. The last but one at either end keep their outer edge where two cards have it, and grow toward the
/// middle of the table: a third card lay on the chips of whoever sits at the end, and on their name. And those under the shoe keep off it, as far as the felt goes. In the art's units.
fn cards_aside(i: usize, wide: f32) -> f32 {
    let more = (wide / 2.0 - CARD.x * 0.75).max(0.0);
    match i {
        0 => more.min((RINGS[3].at.0 + FELT_ENDS - (RINGS[0].at.0 + wide / 2.0)).max(0.0)),
        1 => -more,
        5 => more,
        _ => 0.0,
    }
}

/// How far aside from under its circle a plate `w` wide goes, to keep off the cards of the one next to it: at the table's two ends (the rest are lower than those), and
/// onto the rail by no more than a little. In the art's units. (In a low window, the table small and its names as big as ever, a plate's end lay on those cards.)
fn plate_aside(i: usize, w: f32) -> f32 {
    let clear = CARD.x * 0.75 + 2.0;
    match i {
        0 => (RINGS[1].at.0 + clear - (RINGS[0].at.0 - w / 2.0)).clamp(0.0, 34.0),
        6 => -(RINGS[6].at.0 + w / 2.0 - (RINGS[5].at.0 - clear)).clamp(0.0, 34.0),
        _ => 0.0,
    }
}

/// Where the chips of a seat's round stand in its circle: how far across from its middle (of how far round it is), what each stack comes to, and which hand's it is.
/// One for each hand, in the hands' own order; and what's doubled beside what was bet. (The bet as it was dealt stood in the circle, and what each hand had come to
/// again by its cards: a bet that was split was to be seen three times.)
fn stacks(sp: &SeatPlay) -> Vec<(f32, u64, usize)> {
    match &sp.hands[..] {
        [one] if one.doubled => vec![(-BESIDE, sp.base, 0), (BESIDE, one.bet.saturating_sub(sp.base), 0)],
        them => {
            let apart = match them.len() {
                0..=2 => 2.0 * BESIDE,
                3 => 0.64,
                _ => 0.56,
            };
            them.iter().enumerate().map(|(h, x)| ((h as f32 - (them.len() as f32 - 1.0) / 2.0) * apart, x.bet, h)).collect()
        }
    }
}

/// Where what hand `h` has won comes to stand: beside its bet, which makes room for it; or in front, where there are two stacks or more.
fn won_at(sp: &SeatPlay, h: usize) -> Vec2 {
    let mine: Vec<f32> = stacks(sp).iter().filter(|x| x.2 == h).map(|x| x.0).collect();
    if sp.hands.len() == 1 && mine.len() == 1 { vec2(BESIDE, 0.0) } else { vec2(mine.iter().sum::<f32>() / mine.len().max(1) as f32, 0.42) }
}

/// How big the chips are in a circle `r` round, with so many hands' in it.
fn chip_size(r: f32, hands: usize) -> f32 {
    let of = match hands {
        0..=2 => 0.5,
        3 => 0.43,
        _ => 0.37,
    };
    (r * of).max(8.0)
}

/// A stack in the middle of `at` (halfway up it).
fn pile(p: &egui::Painter, at: Pos2, size: f32, amount: u64) {
    if amount == 0 {
        return;
    }
    let them = super::stack_of(amount);
    super::chips::stack(p, at + vec2(0.0, (them.len() as f32 - 1.0) * size * super::chips::STEP / 2.0), size, &them, super::chips::STEP, "");
}

/// A bet in a circle `r` round `c`: its stacks (how far across each is, and what it comes to), and what it all comes to on a tag at the circle's foot. (That was over
/// the stack, half under the cards.)
fn bet_in(p: &egui::Painter, c: Pos2, r: f32, hands: usize, them: &[(f32, u64)]) {
    let size = chip_size(r, hands);
    for (x, n) in them {
        pile(p, c + vec2(x * r, 0.0), size, *n);
    }
    let all: u64 = them.iter().map(|x| x.1).sum();
    if all > 0 && (them.len() > 1 || super::stack_of(all) != [all]) {
        super::chips_tag(p, c + vec2(0.0, r - 9.0), all);
    }
}

/// The chips of a seat's round, `t` since the results showed (less than none: they haven't): there till then; then what's lost goes to the dealer's `tray`, and what's won
/// comes from it; and in a while all of theirs goes `home`, to whoever it is.
fn round_chips(p: &egui::Painter, sp: &SeatPlay, t: f32, c: Pos2, r: f32, tray: Pos2, home: Pos2) {
    let them = stacks(sp);
    if t < 0.0 {
        return bet_in(p, c, r, sp.hands.len(), &them.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>());
    }
    let size = chip_size(r, sp.hands.len());
    let paid = ease_out((t - PAID_AT) / PAY);
    let go = ((t - HOME_AT) / HOME).clamp(0.0, 1.0);
    let go = go * go * (3.0 - 2.0 * go);
    let see_through = |much: f32| {
        let mut p = p.clone();
        p.set_opacity(p.opacity() * (1.0 - much));
        p
    };
    let theirs = see_through(go.powi(3));
    let to_them = |at: Pos2| at + (home - at) * go;
    for (x, n, h) in &them {
        let (at, hand) = (c + vec2(x * r, 0.0), &sp.hands[*h]);
        if hand.paid == 0 {
            pile(&see_through(paid), at + (tray - at) * paid, size, *n);
        } else {
            // (It makes room for what it's won.)
            let aside = if hand.paid > hand.bet && them.len() == 1 { BESIDE * r * paid } else { 0.0 };
            pile(&theirs, to_them(at - vec2(aside, 0.0)), size, *n);
        }
    }
    if t > PAID_AT {
        for (h, hand) in sp.hands.iter().enumerate().filter(|(_, x)| x.paid > x.bet) {
            pile(&theirs, to_them(tray + (c + won_at(sp, h) * r - tray) * paid), size, hand.paid - hand.bet);
        }
    }
}

/// What noting a round found: when new cards come out (for their sound), when the hole card
/// turns over, and when the results show (if they're to be shown coming).
#[derive(Default)]
struct Noted {
    dealt: Vec<Instant>,
    hole: Option<Instant>,
    results: Option<Instant>,
}

impl BjTableUi {
    /// Notes the round on the table: each card not seen before gets a time to come out (a fresh
    /// deal in dealing order; a card drawn as it comes); a round over gets its reveal (the hole
    /// card, then the dealer's draws, then the results).
    fn note(&mut self, v: &BjView, rv: &RoundView, now: Instant) -> Noted {
        let mut out = Noted::default();
        let deal = v.round_no;
        if self.deal != Some(deal) {
            self.deal = Some(deal);
            self.appear.clear();
            self.reveal = None;
            self.hole_seen = false;
        }
        // Seen being dealt (from its betting, or while it's played), the cards come out in
        // order; opened in the middle of a round, or after one, they're all there at once.
        let fresh = self.appear.is_empty();
        let animate = !fresh || v.stage == BjStage::Playing || self.betting_seen == Some(deal);
        if fresh && animate {
            // (Dealt face down here: it turns over at the end, even if the round's over at once.)
            self.hole_seen = true;
        }
        let past = now.checked_sub(Duration::from_secs(3)).unwrap_or(now);
        let mut t = now;
        // In dealing order for a fresh deal: a card to each seat from first base, the dealer's
        // up card, a second card to each, the hole card. Then whatever's new, as it came.
        let mut order: Vec<((u8, usize, usize), Option<Card>)> = Vec::new();
        let mut seats: Vec<&SeatPlay> = rv.seats.iter().collect();
        seats.sort_by_key(|s| s.seat);
        if self.appear.is_empty() {
            for k in 0..2 {
                for sp in &seats {
                    if let Some(c) = sp.hands.first().and_then(|h| h.cards.get(k)) {
                        order.push(((sp.seat, 0, k), Some(*c)));
                    }
                }
                order.push(((DEALER, 0, k), rv.dealer.get(k).copied()));
            }
        }
        for sp in &seats {
            for (h, hand) in sp.hands.iter().enumerate() {
                for (i, c) in hand.cards.iter().enumerate() {
                    order.push(((sp.seat, h, i), Some(*c)));
                }
            }
        }
        order.push(((DEALER, 0, 0), rv.dealer.first().copied()));
        if rv.hole_hidden {
            self.hole_seen = true;
            order.push(((DEALER, 0, 1), None));
        }
        for (key, card) in order {
            let card = card.unwrap_or(Card::from_index(0));
            let changed = match self.appear.get(&key) {
                None => true,
                // (A card moved by a split: it comes out again. Not the hole card: it turns over.)
                Some((_, was)) => *was != card && key.0 != DEALER,
            };
            if changed {
                let at = if animate { t } else { past };
                self.appear.insert(key, (at, card));
                if animate {
                    out.dealt.push(at);
                    t += Duration::from_secs_f32(DEAL_GAP);
                }
            }
        }
        // The round's over: the hole card turns over once the last card's landed, then the
        // dealer draws, then the results.
        if !rv.hole_hidden && rv.phase == Phase::Over && self.reveal.is_none() {
            let shown = self.hole_seen;
            let last = self.appear.values().map(|(at, _)| *at).max().unwrap_or(now).max(now);
            let hole_at = if shown { last + Duration::from_secs_f32(SLIDE + 0.25) } else { past };
            let mut d = hole_at + Duration::from_secs_f32(0.55);
            for i in 1..rv.dealer.len() {
                if i == 1 {
                    // (The hole card stays where it lies, and turns over at `hole_at`.)
                    let e = self.appear.entry((DEALER, 0, 1)).or_insert((past, rv.dealer[1]));
                    e.1 = rv.dealer[1];
                    continue;
                }
                let at = if shown { d } else { past };
                self.appear.insert((DEALER, 0, i), (at, rv.dealer[i]));
                if shown {
                    out.dealt.push(at);
                    d += Duration::from_secs_f32(DRAW_GAP);
                }
            }
            let results_at = if shown { d.max(hole_at + Duration::from_secs_f32(0.6)) } else { now };
            self.reveal = Some((hole_at, results_at));
            if shown {
                out.hole = Some(hole_at);
                out.results = Some(results_at);
            }
        }
        out
    }
}

/// How far each of the dealer's cards is from the one before it, of a card's width.
pub(crate) const APART: f32 = 0.72;

/// As far as that while there are `n` of them, five at the most: any more close up, or they're on what's printed either side of them.
pub(crate) fn dealers(n: usize) -> f32 {
    if n > 5 { APART * 4.0 / (n - 1) as f32 } else { APART }
}

/// And each of a hand of `m`: closer from the third on, and the more so the more there are past four.
pub(crate) fn fan(m: usize) -> f32 {
    if m > 2 { (1.6 / (m - 1) as f32).min(0.42) } else { 0.5 }
}

/// A card sliding out of the shoe to `at`, turning over as it lands (or staying face down);
/// `turn`: a face-down card turning over then. `seen`: how much of each in its hand is clear of the next one, across, and how much of this (a small one's corner is
/// kept to that: `cards::face_seen`).
#[allow(clippy::too_many_arguments)]
fn card(p: &egui::Painter, shoe: Pos2, at: Pos2, size: Vec2, face: Option<Card>, turn: Option<Instant>, appear: Instant, now: Instant, seen: (f32, f32)) {
    if now < appear {
        return;
    }
    let k = ((now - appear).as_secs_f32() / SLIDE).min(1.0);
    let c = shoe + (at - shoe) * ease_out(k);
    // Turning over in the last part of its slide; or, the hole card, where it lies.
    let flip = match turn {
        Some(t) => (now.saturating_duration_since(t).as_secs_f32() / 0.3).clamp(0.0, 1.0),
        None => ((k - 0.55) / 0.45).clamp(0.0, 1.0),
    };
    match face {
        Some(f) if flip > 0.5 => {
            let w = size.x * (flip - 0.5) * 2.0;
            cards::face_seen(p, Rect::from_center_size(c, vec2(w.max(2.0), size.y)), f, cards::four(), false, seen);
        }
        _ => {
            let w = if face.is_none() { size.x } else { size.x * (1.0 - flip * 2.0).abs().max(0.04) };
            if let Some(f) = face {
                cards::soon_seen(p, Rect::from_center_size(c, size), f, cards::four(), seen);
            }
            cards::back(p, Rect::from_center_size(c, vec2(w, size.y)), "");
        }
    }
}

/// The dealer's rule, as it's written on the felt.
fn rule_at(p: &egui::Painter, fit: Fit) -> Rect {
    let words = p.layout_no_wrap(RULE.to_string(), theme::bold_font((15.0 * fit.k).max(12.0)), Color32::WHITE);
    // (The letters, not the air over and under them.)
    Rect::from_center_size(fit.at(RULE_AT), words.size() * vec2(1.0, 0.75))
}

/// How big the letters are that are printed on it, and where each line of them is.
fn print_font(k: f32) -> egui::FontId {
    theme::display_font("cinzel", (PRINTED * k).max(13.0))
}

fn printed(p: &egui::Painter, fit: Fit) -> Vec<Rect> {
    let font = print_font(fit.k);
    let high = 0.72 * font.size;
    PRINT.iter().map(|(at, line)| Rect::from_center_size(fit.at(*at), vec2(p.layout_no_wrap(line.to_string(), font.clone(), Color32::WHITE).size().x, high))).collect()
}

/// A plate that would lie on the rule's words, moved clear of them: down where it only just touches them (`little`: any further, and it's on what the card under it is), or aside,
/// to the side it's mostly on.
fn clear_of_the_rule(r: Rect, rule: Rect, little: f32) -> Rect {
    let rule = rule.expand2(vec2(5.0, 1.0));
    if !r.intersects(rule) {
        return r;
    }
    let down = rule.bottom() - r.top();
    if down <= little {
        return r.translate(vec2(0.0, down));
    }
    r.translate(vec2(if r.center().x < rule.center().x { rule.left() - r.right() } else { rule.right() - r.left() }, 0.0))
}

/// The plates over the hands: how big their letters are (to the art's unit, and the least and the most), and in those how wide they are at their ends, for each
/// letter, and how high.
struct Plate {
    letters: (f32, f32, f32),
    ends: f32,
    each: f32,
    high: f32,
}

/// What a hand comes to, and how it ended.
const TOTAL: Plate = Plate { letters: (15.0, 13.0, 20.0), ends: 1.4, each: 0.62, high: 1.75 };
const RESULT: Plate = Plate { letters: (15.5, 13.5, 21.0), ends: 1.6, each: 0.64, high: 1.9 };

impl Plate {
    /// How big its letters are, and where it lies: its middle at `at`, unless the rule's words are there; and in no more than the `room` there is to the next hand's.
    fn laid(&self, at: Pos2, k: f32, letters: usize, room: f32, rule: Rect) -> (f32, Rect) {
        let wide = self.ends + self.each * letters as f32;
        let f = (self.letters.0 * k).clamp(self.letters.1, self.letters.2).min(((room - 3.0) / wide).max(10.0));
        (f, clear_of_the_rule(Rect::from_center_size(at, vec2(f * wide, f * self.high)), rule, 5.0 * k))
    }
}

/// What a hand comes to, in words, and the plate's colour and theirs. (Shorter on one of a `split`'s, which are close together.)
fn comes_to(cards: &[Card], split: bool) -> (String, Color32, Color32) {
    let (v, soft) = bj::value(cards);
    let dark = Color32::from_rgba_unmultiplied(0x16, 0x16, 0x1c, 235);
    // (An ace and a ten on one of a split's hands are twenty-one, and paid as that. It said BLACKJACK, in gold, and then that it had won even money.)
    if !split && bj::is_blackjack(cards) {
        ("BLACKJACK".to_string(), col::GOLD, Color32::BLACK)
    } else if v > 21 {
        (if split { "BUST".to_string() } else { format!("{v} BUST") }, col::RED, Color32::WHITE)
    } else if soft && v < 21 {
        (if split { format!("{}/{v}", v - 10) } else { format!("{} / {v}", v - 10) }, dark, Color32::WHITE)
    } else {
        (v.to_string(), dark, Color32::WHITE)
    }
}

/// How a hand ended, in words, and in what colour. (One of a split's says what it won and no more: another's plate is next to it.)
fn ended(hand: &bj::Hand, split: bool) -> Option<(String, Color32)> {
    let won = hand.paid.saturating_sub(hand.bet);
    Some(match hand.result? {
        bj::Result::Blackjack => (format!("BLACKJACK +{}", chips_text(won)), col::GOLD2),
        bj::Result::Win if split => (format!("+{}", cards::chips_short(won)), col::WIN),
        bj::Result::Win => (format!("WIN +{}", chips_text(won)), col::WIN),
        bj::Result::Push => ("PUSH".to_string(), Color32::from_rgb(0xd0, 0xd0, 0xd8)),
        bj::Result::Lose => ("LOSE".to_string(), col::LOSE),
        bj::Result::Bust => ("BUST".to_string(), col::LOSE),
    })
}

/// What's said over a hand: what it comes to (and its plate's colour and theirs), or how it ended.
enum Say {
    Comes(String, Color32, Color32),
    Ended(String, Color32),
}

impl Say {
    /// On its plate: its letters' size and where it lies (see `Plate::laid`).
    fn on(&self, p: &egui::Painter, (f, r): (f32, Rect)) {
        match self {
            Say::Comes(text, fill, ink) => {
                p.rect_filled(r, theme::r(((f * 0.9) as u8).max(6)), *fill);
                p.text(r.center(), Align2::CENTER_CENTER, text, theme::bold_font(f), *ink);
            }
            Say::Ended(text, color) => {
                p.rect_filled(r, theme::r(((f * 0.95) as u8).max(6)), Color32::from_black_alpha(215));
                p.rect_stroke(r, theme::r(((f * 0.95) as u8).max(6)), Stroke::new(1.5f32, *color), StrokeKind::Inside);
                p.text(r.center(), Align2::CENTER_CENTER, text, theme::bold_font(f), *color);
            }
        }
    }
}

/// One of somebody's hands on the table: whose, where its cards are, and what's said over it, in how much room (another of theirs may be next to it).
struct Lying {
    seat: usize,
    cards: Vec<Rect>,
    say: Option<Say>,
    room: f32,
}

/// Where what's said over each hand goes: over its last card, or as little aside from there as it takes to be clear of the others' cards (their corners before all), of their chips, of what's
/// printed on the felt (`print`; the `rule` of it as well) and of what's said over the next; where there's no such place over the hand, where the least of all that's under it.
/// (Each seat's was drawn with its cards: the next one's lay over it, and it over the next one's chips.)
fn plates_laid(them: &[Lying], fit: Fit, rule: Rect, print: &[Rect]) -> Vec<Option<(f32, Rect)>> {
    let k = fit.k;
    // (What's to be read counts for far more than the rest of a card does.)
    const READ: f32 = 50.0;
    let mut fixed: Vec<(Rect, f32)> = print.iter().map(|r| (*r, READ)).collect();
    fixed.push((rule.expand2(vec2(5.0, 1.0)), READ));
    fixed.push((Rect::from_min_max(fit.at((SHOE.min.x, SHOE.min.y)), fit.at((SHOE.max.x, SHOE.max.y))), 1.0));
    let mut on: Vec<Option<(f32, Rect)>> = them
        .iter()
        .map(|it| {
            let (say, last) = (it.say.as_ref()?, it.cards.last()?);
            let (plate, up, text) = match say {
                Say::Comes(text, ..) => (&TOTAL, 12.0, text),
                Say::Ended(text, _) => (&RESULT, 14.0, text),
            };
            Some(plate.laid(last.center_top() - vec2(0.0, up * k), k, text.chars().count(), it.room, rule))
        })
        .collect();
    let wanted = on.clone();
    // (One that's made way for a card can be in another's way, which makes way in its turn.)
    for _ in 0..4 {
        let before = on.clone();
        for (n, it) in them.iter().enumerate() {
            let (Some((f, r)), Some(last)) = (wanted[n], it.cards.last()) else { continue };
            let mut there = fixed.clone();
            there.extend(RINGS.iter().enumerate().filter(|(i, _)| *i != it.seat).map(|(_, g)| (Rect::from_center_size(fit.at(g.at), vec2(g.half.0, g.half.1) * 1.85 * k), READ)));
            for card in them.iter().enumerate().filter(|(o, _)| *o != n).flat_map(|(_, o)| &o.cards) {
                there.push((*card, 1.0));
                there.push((corner_of(*card), READ));
            }
            there.extend(on.iter().enumerate().filter(|(o, _)| *o != n).filter_map(|(_, o)| o.map(|(_, s)| (s.expand(1.5 * k), READ))));
            let own = it.cards.iter().fold(*last, |a, c| a.union(*c));
            on[n] = Some((f, aside(r, &there, own.x_range(), last.top() + 6.5 * k - r.bottom())));
        }
        if on == before {
            break;
        }
    }
    on
}

/// The part of a card in `r` that says what it is.
fn corner_of(r: Rect) -> Rect {
    Rect::from_min_size(r.min, r.size() * vec2(0.42, 0.52))
}

/// `r`, or the least way to either side from there (its middle not out of `over`) that's clear of all that's `there`; if there's no such place, the same a little lower (as far as `down`); and
/// if there's none there either, where the least is under it (each as much as it counts).
fn aside(r: Rect, there: &[(Rect, f32)], over: egui::Rangef, down: f32) -> Rect {
    let most = (r.center().x - over.min).max(over.max - r.center().x).max(1.0);
    let near: Vec<&(Rect, f32)> = there.iter().filter(|(t, _)| t.intersects(r.expand2(vec2(most, down.max(0.0))))).collect();
    let under = |r: Rect| -> f32 {
        near.iter()
            .map(|(t, counts)| {
                let both = t.intersect(r);
                if both.is_positive() { both.area() * counts } else { 0.0 }
            })
            .sum()
    };
    let mut best = (under(r), r);
    for lower in [0.0, 0.5, 1.0] {
        for n in 0..=40 {
            if best.0 <= 0.01 {
                return best.1;
            }
            for side in [-1.0, 1.0] {
                let to = r.translate(vec2(side * most * n as f32 / 40.0, lower * down.max(0.0)));
                let u = under(to);
                if over.expand(0.1).contains(to.center().x) && u < best.0 - 0.01 {
                    best = (u, to);
                }
            }
        }
    }
    best.1
}

/// A button on the controls; true when it's clicked.
fn button(ui: &mut egui::Ui, r: Rect, id: &str, text: &str, sub: Option<String>, fill: Color32, enabled: bool) -> bool {
    super::look::action(ui, r, ("bjt", id), text, sub.as_deref(), fill, enabled)
}

impl PyrApp {
    /// Leaves the blackjack table I'm at (standing up first: a bet placed comes back; hands in
    /// play stand, and are paid as they come out).
    pub fn bj_table_leave(&mut self) {
        if let Some((key, id)) = self.poker.casino.bjt.at.take() {
            self.engine.poker(&key, ToServer::BjLeave { table: id });
            self.engine.poker(&key, ToServer::BjUnwatch { table: id });
            self.engine.table_left(&key, SeedAt::Blackjack, id);
        }
        let t = &mut self.poker.casino.bjt;
        t.deal = None;
        t.appear.clear();
        t.reveal = None;
        t.queued = false;
        t.playing_chips = None;
    }

    /// The blackjack tables' page: the tables along the top, the table, the controls.
    pub(super) fn bj_table_page(&mut self, ui: &mut egui::Ui, s: &ServerView, area: Rect) {
        let now = Instant::now();
        let key = s.key.clone();
        // The tables (asked for now and then), and the one I'm at: the first, to begin with.
        if self.poker.casino.bjt.asked.is_none_or(|t| t.elapsed() > Duration::from_secs(8)) {
            self.poker.casino.bjt.asked = Some(now);
            self.engine.poker(&key, ToServer::BjTables);
        }
        let tables = s.poker.bj_tables.clone().unwrap_or_default();
        // (A table I opened: go to it once it's here.)
        const COMES: Duration = Duration::from_secs(5);
        self.poker.casino.bjt.follow_new.take_if(|(_, asked)| asked.elapsed() > COMES);
        self.poker.casino.bjt.opened.take_if(|(id, came)| came.elapsed() > 2 * COMES || tables.iter().any(|t| t.id == *id));
        if let Some((above, _)) = self.poker.casino.bjt.follow_new
            && let Some(b) = s.poker.bj.as_ref().filter(|b| b.view.id > above)
        {
            self.poker.casino.bjt.follow_new = None;
            self.poker.casino.bjt.opened = Some((b.view.id, now));
            self.poker.casino.bjt.at = Some((key.clone(), b.view.id));
            self.poker.casino.bjt.asked = None;
        }
        let mine = self.poker.casino.bjt.at.clone().filter(|(k, _)| *k == key).map(|(_, id)| id);
        let at = match mine {
            // (Just opened, it's not in the list yet, and on its way there's no other to sit at meanwhile: until now that was the first of them, which took
            // me off the one I'd opened.)
            Some(id) if tables.is_empty() || tables.iter().any(|t| t.id == id) || self.poker.casino.bjt.opened.is_some_and(|(o, _)| o == id) => Some(id),
            None if self.poker.casino.bjt.follow_new.is_some() => None,
            _ => tables.first().map(|t| t.id),
        };
        let live = s.poker.bj.clone().filter(|b| Some(b.view.id) == at);
        if let Some(id) = at {
            let moved = self.poker.casino.bjt.at != Some((key.clone(), id));
            if moved || (live.is_none() && self.poker.casino.bjt.watch_asked.is_none_or(|t| t.elapsed() > Duration::from_secs(3))) {
                self.poker.casino.bjt.at = Some((key.clone(), id));
                self.poker.casino.bjt.watch_asked = Some(now);
                self.engine.poker(&key, ToServer::BjWatch { table: id });
            }
        }
        let p = ui.painter().clone();
        p.rect_filled(area, 0, Color32::from_rgb(2, 2, 4));
        let strip = Rect::from_min_size(area.min, vec2(area.width(), STRIP_H));
        let bar = Rect::from_min_max(pos2(area.left() + 16.0, area.bottom() - BAR_H + 6.0), pos2(area.right() - 16.0, area.bottom() - 10.0));
        let room = Rect::from_min_max(pos2(area.left(), strip.bottom()), pos2(area.right(), bar.top() - 4.0));
        let fit = Fit::new(room);
        // The table, its dark edges running off into the room's.
        let art = Rect::from_min_size(fit.origin, ART * fit.k);
        let clip = p.with_clip_rect(room.union(strip));
        super::pics::part(&clip, ui.ctx(), "table-blackjack", Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), art, art.width() as u32, Color32::WHITE);
        let dark = Color32::from_rgb(2, 2, 4);
        let clear = Color32::from_rgba_unmultiplied(2, 2, 4, 0);
        let fade = 90.0 * fit.k;
        hgrad(&clip, Rect::from_min_max(art.left_top(), pos2(art.left() + fade, art.bottom())), dark, clear);
        hgrad(&clip, Rect::from_min_max(pos2(art.right() - fade, art.top()), art.right_bottom()), clear, dark);
        vgrad(&clip, Rect::from_min_max(pos2(art.left(), art.bottom() - fade), art.right_bottom()), clear, dark);
        // The table's rules, on the felt.
        let k = fit.k;
        for (at, line) in PRINT {
            p.text(fit.at(at), Align2::CENTER_CENTER, line, print_font(k), col::GOLD.gamma_multiply(0.78));
        }
        let rule = |said: Option<&str>| {
            let (line, size, ink) = said.map_or((RULE, 15.0, Color32::from_white_alpha(180)), |s| (s, 17.0, col::GOLD2));
            p.text(fit.at(RULE_AT), Align2::CENTER_CENTER, line, theme::bold_font((size * k).max(12.0)), ink);
        };
        // Where the dealer's cards go, till they've some. (Its outline and its word lay under them, and showed at their edges.)
        let place = || {
            let r = Rect::from_center_size(fit.at(DEALER_AT), (CARD * vec2(1.0 + APART, 1.0) + vec2(12.0, 12.0)) * k);
            p.rect_stroke(r, theme::r((9.0 * k) as u8), Stroke::new((1.2 * k).max(1.0), col::GOLD.gamma_multiply(0.42)), StrokeKind::Inside);
            p.text(r.center(), Align2::CENTER_CENTER, "DEALER", theme::display_font("cinzel", (15.0 * k).max(11.0)), col::GOLD.gamma_multiply(0.5));
        };
        // The shoe.
        let shoe = fit.at(SHOE_AT);
        super::art::shoe(&p, shoe, 42.0 * k);

        self.bj_tables_strip(ui, s, strip, &tables, at);
        let Some(live) = live else {
            rule(None);
            place();
            p.text(fit.at((688.0, 470.0)), Align2::CENTER_CENTER, if s.poker.bj_tables.is_none() { "Setting out the tables…" } else { "Sitting you at the table…" }, theme::bold_font(16.0), col::MUTED);
            return;
        };
        let v = &live.view;
        // The round being played, or just over (between rounds the table's swept).
        let rv = if matches!(v.stage, BjStage::Playing | BjStage::Settled) { v.round.clone() } else { None };
        if matches!(v.stage, BjStage::Waiting | BjStage::Betting) {
            self.poker.casino.bjt.betting_seen = Some(v.round_no);
        }
        // New cards, the hole card, the results: their times and sounds.
        if let Some(rv) = &rv {
            let n = self.poker.casino.bjt.note(v, rv, now);
            for at in n.dealt {
                self.poker.casino.sound_in(at.saturating_duration_since(now).as_secs_f32(), Cue::Card, 0.0, 0.6);
            }
            if let Some(h) = n.hole {
                self.poker.casino.sound_in(h.saturating_duration_since(now).as_secs_f32(), Cue::Flip, 0.0, 0.7);
            }
            if let Some(res) = n.results {
                // (Over the dealer's chips: it was over their cards, which are what's to be seen just then.)
                let over = (fit.at(TRAY_AT) - area.min) / area.size();
                self.bj_results_for_me(v, rv, now, res, (over.x, over.y));
            }
        }
        // My chips while my bet's in or I'm in a round (the balance waits on them till the
        // results show).
        let in_round = v.my_seat.is_some_and(|m| rv.as_ref().is_some_and(|r| r.seats.iter().any(|sp| sp.seat == m)));
        let bet_in = v.my_seat.and_then(|m| v.seats.get(m as usize).cloned().flatten()).is_some_and(|x| x.decided && x.bet > 0);
        if (v.stage == BjStage::Playing && in_round) || (v.stage == BjStage::Betting && bet_in) {
            self.poker.casino.bjt.playing_chips = Some(chips_now(s));
        }
        let reveal = self.poker.casino.bjt.reveal;
        // How long ago the results showed (less than none: they haven't).
        let over = reveal.map_or(-1.0, |(_, r)| if now >= r { (now - r).as_secs_f32() } else { -1.0 });
        let size = CARD * k;
        let cw = size.x;
        // (The insurance bets settled are said once, in the rule's place.)
        let insured = rv.as_ref().filter(|rv| (0.0..2.0).contains(&over) && rv.seats.iter().any(|sp| sp.insurance > 0));
        rule(insured.map(|rv| if rv.dealer_blackjack { "Insurance pays 2 to 1" } else { "Insurance lost" }));
        // The dealer's cards, and their total as they turn up.
        let first = rv.as_ref().and_then(|_| self.poker.casino.bjt.appear.get(&(DEALER, 0, 0))).map(|x| x.0 + Duration::from_secs_f32(SLIDE));
        if first.is_none_or(|there| now < there) {
            place();
        }
        if let Some(rv) = &rv {
            let n = rv.dealer.len().max(if rv.hole_hidden { 2 } else { 0 });
            let c = fit.at(DEALER_AT);
            let apart = dealers(n);
            let mut seen = Vec::new();
            for i in 0..n {
                let pos = c + vec2((i as f32 - (n as f32 - 1.0) / 2.0) * cw * apart, 0.0);
                let Some((appear, _)) = self.poker.casino.bjt.appear.get(&(DEALER, 0, i)).copied() else { continue };
                let face = rv.dealer.get(i).copied().filter(|_| !(i == 1 && rv.hole_hidden));
                let turn = if i == 1 { reveal.map(|(h, _)| h).or(Some(now + Duration::from_secs(3600))) } else { None };
                card(&p, shoe, pos, size, face, turn, appear, now, (apart, if i + 1 < n { apart } else { 1.0 }));
                let up = match turn {
                    Some(t) => now >= t + Duration::from_millis(200),
                    None => now >= appear + Duration::from_secs_f32(SLIDE),
                };
                if let (Some(f), true) = (face, up) {
                    seen.push(f);
                }
            }
            if !seen.is_empty() {
                let (text, fill, ink) = comes_to(&seen, false);
                let on = TOTAL.laid(c + vec2(0.0, size.y / 2.0 + 16.0 * k), k, text.chars().count(), f32::INFINITY, Rect::NOTHING);
                Say::Comes(text, fill, ink).on(&p, on);
            }
        }
        // The seats: each person or bot, their bet, their cards.
        let to_act = rv.as_ref().filter(|r| v.stage == BjStage::Playing && r.phase != Phase::Over).and_then(|r| r.to_act);
        let clock = live.view.ms_left.saturating_sub(live.at.elapsed().as_millis() as u64);
        // (From the middle out: at the table's sides the cards of whoever is nearer the middle reach the plate of whoever is further out, and lay on their face.)
        let mut order: Vec<usize> = (0..SEATS).collect();
        order.sort_by_key(|i| i.abs_diff(SEATS / 2));
        let mut lying = Vec::new();
        for i in order {
            let seat = v.seats.get(i).cloned().flatten();
            let c = fit.at(RINGS[i].at);
            let r = CIRCLE_R * k;
            let sp = rv.as_ref().and_then(|rv| rv.seats.iter().find(|sp| sp.seat as usize == i)).cloned();
            lying.extend(self.bj_seat(ui, s, v, i as u8, seat.as_ref(), sp.as_ref(), c, r, fit, to_act == Some(i as u8), clock, over));
        }
        // What each hand comes to, and how it ended: over everybody's cards. (It slides aside as the next one's third card comes.)
        for (n, (it, on)) in lying.iter().zip(plates_laid(&lying, fit, rule_at(&p, fit), &printed(&p, fit))).enumerate() {
            let (Some(say), Some((f, r))) = (&it.say, on) else { continue };
            let h = lying[..n].iter().filter(|o| o.seat == it.seat).count();
            let id = ui.id().with(("bj-said", v.id, it.seat, h));
            // (A round's first card has it where it belongs at once: it was somewhere else in the one before.)
            let dealt = it.cards.len() > 1;
            let slid = ui.ctx().animate_value_with_time(id, r.center().x, if dealt { 0.16 } else { 0.0 });
            let x = if dealt { slid } else { r.center().x };
            say.on(&p, (f, Rect::from_center_size(pos2(x, r.center().y), r.size())));
        }
        self.bj_controls(ui, s, &live, bar, now);
        // Emotes, big over the circle of whoever sent them.
        let size = (112.0 * k).clamp(84.0, 132.0);
        super::emotes::pops(&p, ui.ctx(), &s.poker.game_emotes, TableGame::Blackjack, v.id, size, |seat| fit.at(RINGS[(seat as usize).min(SEATS - 1)].at) - vec2(0.0, CIRCLE_R * k * 0.5));
    }

    /// The tables, along the top: a card each (as 0.13.28's, see `picker`); click one to go to it
    /// (standing up from this one).
    fn bj_tables_strip(&mut self, ui: &mut egui::Ui, s: &ServerView, strip: Rect, tables: &[pyr_poker::net::BjSummary], at: Option<u64>) {
        let p = ui.painter().clone();
        vgrad(&p, strip, Color32::from_rgb(0x12, 0x10, 0x18), Color32::from_rgb(0x08, 0x07, 0x0c));
        let picks: Vec<super::picker::Pick> = tables.iter().map(|t| super::picker::Pick { id: t.id, name: t.name.clone(), min: t.min_bet, max: t.max_bet, seated: t.people + t.bots, note: None }).collect();
        if let Some(id) = super::picker::cards(ui, strip, &picks, SEATS, at, "bj-table", super::picker::ANOTHER_W + 24.0) {
            self.bj_table_leave();
            self.poker.casino.bjt.at = Some((s.key.clone(), id));
            self.engine.poker(&s.key, ToServer::BjWatch { table: id });
            self.poker.casino.bjt.watch_asked = Some(Instant::now());
        }
        // Another table: one of my own.
        if super::picker::another(ui, strip, "Open a table of your own (10 to 1,000 a hand)") {
            self.bj_table_leave();
            self.poker.casino.bjt.follow_new = Some((tables.iter().map(|t| t.id).max().unwrap_or(0), Instant::now()));
            self.engine.poker(&s.key, ToServer::BjNew);
        }
    }

    /// The results of a round over for me: called out big, and the balance counting up as they
    /// show.
    fn bj_results_for_me(&mut self, v: &BjView, rv: &RoundView, now: Instant, at: Instant, over: (f32, f32)) {
        let Some(sp) = v.my_seat.and_then(|m| rv.seats.iter().find(|sp| sp.seat == m)) else { return };
        let back = at.saturating_duration_since(now).as_secs_f32();
        let wagered = sp.wagered();
        let insurance = if rv.dealer_blackjack { sp.insurance * 3 } else { 0 };
        let paid = sp.hands.iter().map(|h| h.paid).sum::<u64>() + insurance;
        if let Some(chips) = self.poker.casino.bjt.playing_chips.take() {
            self.poker.casino.hold = Some((chips, at));
        }
        let (title, color) = if sp.hands.iter().any(|h| h.result == Some(bj::Result::Blackjack)) {
            ("BLACKJACK!", col::GOLD2)
        } else if paid > wagered {
            ("YOU WIN", col::WIN)
        } else if paid == wagered && paid > 0 {
            ("PUSH", Color32::from_rgb(0xd8, 0xd8, 0xe0))
        } else if sp.hands.iter().all(|h| h.result == Some(bj::Result::Bust)) {
            ("BUST", col::LOSE)
        } else {
            ("DEALER WINS", col::LOSE)
        };
        let sub = if paid > wagered { format!("+{}", chips_text(paid - wagered)) } else { String::new() };
        self.poker.casino.announce(title, sub, color, over, back);
        if paid > wagered {
            self.poker.casino.sound_in(back, Cue::WinSmall, 0.0, 0.8);
            // (As they come to my circle.)
            self.poker.casino.sound_in(back + PAID_AT + 0.35, Cue::Chips, 0.0, 0.7);
        }
        self.poker.casino.celebrate(paid, wagered, false, back);
    }

    /// One seat: its betting circle (and the bet in it), who's in it, their hands.
    #[allow(clippy::too_many_arguments)]
    fn bj_seat(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &BjView, i: u8, seat: Option<&BjSeatView>, sp: Option<&SeatPlay>, c: Pos2, r: f32, fit: Fit, turn: bool, clock_ms: u64, over: f32) -> Vec<Lying> {
        let p = ui.painter().clone();
        let (k, shoe, ring) = (fit.k, fit.at(SHOE_AT), RINGS[i as usize]);
        let now = Instant::now();
        let me = v.my_seat == Some(i);
        let hit = Rect::from_center_size(c, vec2(r * 2.4, r * 2.4));
        let resp = ui.interact(hit, ui.id().with(("bj-seat", i)), Sense::click());
        let betting = matches!(v.stage, BjStage::Waiting | BjStage::Betting | BjStage::Settled);
        // Whose turn: a glow round the circle, and their time running out; my circle ringed in gold. All of it on the ring that's painted on the felt.
        let wide = (3.6 * k).max(2.5);
        if turn {
            super::shed_round(&p, c, r, 24.0 * k, col::GOLD.gamma_multiply(0.42));
            let total = if seat.is_some_and(|x| x.bot) { 2_000.0 } else { pyr_poker::bjroom::TURN_MS as f32 };
            let frac = (clock_ms as f32 / total).clamp(0.0, 1.0);
            let ink = if frac > 0.5 { col::WIN } else if frac > 0.2 { col::GOLD } else { col::RED };
            p.add(egui::Shape::closed_line(ring.round(c, k), Stroke::new(wide + 0.6, Color32::from_black_alpha(170))));
            if frac > 0.0 {
                p.add(egui::Shape::line(ring.way(c, k, frac), Stroke::new(wide, ink)));
            }
        } else if me {
            p.add(egui::Shape::closed_line(ring.round(c, k), Stroke::new(wide, col::GOLD2)));
        }
        // The chips in the circle: the round's bets till they've gone where they're owed, or the next round's.
        let under = c + vec2(0.0, r + 19.0 * k.max(0.8));
        let round = sp.filter(|_| over < HOME_AT + HOME && (v.stage == BjStage::Playing || (v.stage == BjStage::Settled && !seat.is_some_and(|x| x.decided))));
        match (round, seat) {
            (Some(sp), _) => round_chips(&p, sp, over, c, r, fit.at(TRAY_AT), under),
            (_, Some(x)) if x.decided && x.bet > 0 => bet_in(&p, c, r, 1, &[(0.0, x.bet)]),
            (_, Some(x)) if me && !x.decided && self.poker.casino.bjt.bet > 0 && betting => {
                // (Mine, still being put together: see-through till it's placed.)
                let mut ghost = p.clone();
                ghost.set_opacity(0.6);
                bet_in(&ghost, c, r, 1, &[(0.0, self.poker.casino.bjt.bet)]);
            }
            (_, Some(x)) if x.decided && x.bet == 0 && betting => {
                p.text(c, Align2::CENTER_CENTER, "OUT", theme::bold_font((14.0 * k).max(12.5)), Color32::from_white_alpha(180));
            }
            _ => {}
        }
        // Click my circle to bet the chip picked (right-click to take it back).
        if me && betting && seat.is_some_and(|x| !x.decided) {
            if resp.clicked() {
                let chip = self.poker.casino.chip;
                let t = &mut self.poker.casino.bjt;
                t.bet = (t.bet + chip).min(v.max_bet);
                self.poker.casino.sound_in(0.0, Cue::Chips, 0.0, 0.5);
            }
            if resp.secondary_clicked() {
                self.poker.casino.bjt.bet = 0;
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
        // Who's sitting: their picture and name under the circle (or an open seat).
        let sitting = v.my_seat.is_some();
        match seat {
            Some(x) => {
                let name = if x.name.chars().count() > 12 { format!("{}…", x.name.chars().take(11).collect::<String>()) } else { x.name.clone() };
                let f = (14.0 * k).clamp(13.0, 18.0);
                let w = f * 2.6 + name.chars().count() as f32 * f * 0.6 + if x.bot { f * 2.6 } else { 0.0 };
                let plate = Rect::from_center_size(under + vec2(plate_aside(i as usize, w / k) * k, 0.0), vec2(w, f * 2.0));
                super::look::name_plate(&p, plate, me || turn);
                let face_c = plate.left_center() + vec2(f * 0.95, 0.0);
                let fr = f * 0.72;
                if x.bot {
                    crate::poker::cast::bot_face(&p, face_c, fr, &x.name, pyr_poker::bots::Level::Regular);
                } else {
                    let face = self.face(ui.ctx(), s, &x.player);
                    crate::app::avatar(&p, face_c, fr, &x.player, &x.name, false, Color32::BLACK, face);
                }
                p.text(face_c + vec2(fr + 5.0, 0.0), Align2::LEFT_CENTER, &name, theme::bold_font(f), if me { col::GOLD2 } else { col::TEXT });
                if x.bot {
                    let tag = Rect::from_min_size(pos2(plate.right() - f * 2.6, plate.center().y - f * 0.62), vec2(f * 2.2, f * 1.24));
                    p.rect_filled(tag, theme::r(5), Color32::from_rgb(0x3d, 0x5f, 0xc4));
                    p.text(tag.center(), Align2::CENTER_CENTER, "BOT", theme::bold_font(f * 0.72), Color32::WHITE);
                    // Who it is (hover), and it can be asked to leave between rounds (right-click).
                    let who = pyr_poker::bots::persona::of(&x.name);
                    let bot_resp = ui.interact(plate, ui.id().with(("bj-bot", i)), Sense::click()).on_hover_text(format!("{}: a bot that {}. It plays with the house's chips.", x.name, who.bj_style()));
                    if v.stage != BjStage::Playing {
                        super::menus::right_click(&bot_resp, |ui| {
                            if super::menus::row(ui, crate::icons::leave, &format!("Ask {} to leave", x.name)).clicked() {
                                self.engine.poker(&s.key, ToServer::BjBot { table: v.id, seat: i, add: false });
                                ui.close();
                            }
                        });
                    }
                }
            }
            None => {
                // An open seat: sit in it (if I'm not sitting), or put a bot in it.
                let hover = resp.hovered();
                if hover {
                    p.add(egui::Shape::convex_polygon(ring.round(c, k), Color32::from_white_alpha(24), Stroke::NONE));
                }
                if !sitting {
                    p.text(c, Align2::CENTER_CENTER, "SIT", theme::bold_font((17.0 * k).max(13.0)), if hover { col::GOLD2 } else { col::GOLD.gamma_multiply(0.85) });
                    if resp.on_hover_text("Sit here").clicked() {
                        self.poker.casino.bjt.bet = 0;
                        self.poker.casino.bjt.bet_round = None;
                        self.engine.poker(&s.key, ToServer::BjSit { table: v.id, seat: i });
                    }
                }
                let f = (13.0 * k).clamp(12.5, 17.0);
                let bresp = super::look::seat_button(ui, Rect::from_center_size(under, vec2(f * 5.0, f * 1.9)), ("bj-addbot", i), true);
                if bresp.on_hover_text("Seat a bot here: each plays its own way, with the house's chips").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.engine.poker(&s.key, ToServer::BjBot { table: v.id, seat: i, add: true });
                }
            }
        }
        // Their hands, above the circle (side by side when split), with what's to be said over each: what it comes to, and once the dealer's done how it ended.
        let mut lying = Vec::new();
        let Some(sp) = sp else { return lying };
        let split = sp.hands.len() > 1;
        let on = dealt(i as usize, fit, &sp.hands.iter().map(|h| h.cards.len()).collect::<Vec<_>>());
        let playing_hand = turn && v.stage == BjStage::Playing;
        for (h, (hand, (first, step))) in sp.hands.iter().zip(&on.hands).enumerate() {
            let m = hand.cards.len();
            if playing_hand && h == sp.active {
                super::shed(&p, *first + *step * (m.saturating_sub(1) as f32 / 2.0), on.size * 0.42, on.size * vec2(0.98, 0.86), col::GOLD.gamma_multiply(0.50));
            }
            let mut seen = Vec::new();
            let mut cards = Vec::new();
            for (ci, cd) in hand.cards.iter().enumerate() {
                let Some((appear, _)) = self.poker.casino.bjt.appear.get(&(sp.seat, h, ci)).copied() else { continue };
                let at = *first + *step * ci as f32;
                card(&p, shoe, at, on.size, Some(*cd), None, appear, now, (fan(m), if ci + 1 < m { fan(m) } else { 1.0 }));
                cards.push(Rect::from_center_size(at, on.size));
                if now >= appear + Duration::from_secs_f32(SLIDE) {
                    seen.push(*cd);
                }
            }
            let say = match ended(hand, split).filter(|_| over >= 0.0) {
                Some((text, color)) => Some(Say::Ended(text, color)),
                None if !seen.is_empty() => {
                    let (text, fill, ink) = comes_to(&seen, split);
                    Some(Say::Comes(text, fill, ink))
                }
                None => None,
            };
            lying.push(Lying { seat: i as usize, cards, say, room: if split { on.spread } else { f32::INFINITY } });
        }
        if sp.insurance > 0 {
            let f = (13.0 * k).max(12.5);
            p.text(c + vec2(r + 6.0, -r * 0.6), Align2::LEFT_CENTER, format!("INS {}", chips_text(sp.insurance)), theme::bold_font(f), col::GOLD);
        }
        lying
    }

    /// The controls along the bottom: betting (the rack, my bet, Bet, Rebet), my moves when
    /// it's my turn, or what's happening.
    fn bj_controls(&mut self, ui: &mut egui::Ui, s: &ServerView, live: &pyr_engine::poker::BjLive, bar: Rect, now: Instant) {
        let p = ui.painter().clone();
        let v = &live.view;
        super::look::tray(&p, bar);
        let left = v.ms_left.saturating_sub(live.at.elapsed().as_millis() as u64);
        let secs = left.div_ceil(1000);
        let typing = ui.ctx().wants_keyboard_input();
        use super::keys::{Move, with_key};
        let key = |mv| super::keys::pressed(ui.ctx(), mv);
        let keys = (key(Move::BjHit), key(Move::BjStand), key(Move::BjDouble), key(Move::BjSplit), key(Move::BjDeal), key(Move::BjRebet));
        let say = |text: String, color: Color32| {
            p.text(pos2(bar.left() + 22.0, bar.center().y), Align2::LEFT_CENTER, text, theme::bold_font(17.0), color);
        };
        let Some(me) = v.my_seat else {
            // Watching: sit in an open seat.
            let free = v.seats.iter().position(|x| x.is_none());
            say(
                match free {
                    Some(_) => format!("{}: bets {} to {}. Click an open seat to sit down.", v.name, chips_text(v.min_bet), chips_text(v.max_bet)),
                    None => format!("{} is full: watch, or try another table.", v.name),
                },
                col::MUTED,
            );
            if let Some(seat) = free {
                let r = Rect::from_min_size(pos2(bar.right() - 176.0, bar.center().y - 24.0), vec2(160.0, 48.0));
                if button(ui, r, "sit", "Sit down", None, col::GOLD, true) {
                    self.poker.casino.bjt.bet = 0;
                    self.poker.casino.bjt.bet_round = None;
                    self.engine.poker(&s.key, ToServer::BjSit { table: v.id, seat: seat as u8 });
                }
            }
            return;
        };
        let mine = v.seats.get(me as usize).cloned().flatten();
        let decided = mine.as_ref().is_some_and(|x| x.decided);
        let rv = v.round.as_ref();
        let my_turn = v.stage == BjStage::Playing && rv.is_some_and(|r| r.to_act == Some(me) && r.phase != Phase::Over);
        // Stand up, at the far right. (Not in the middle of my hand on a narrow page: my moves need the room.)
        let crowded = my_turn && bar.width() < 900.0;
        let wide = ON_ITS_BAR.map(|w| w * super::squeezed(bar.width(), &ON_ITS_BAR, super::chips_in(super::table_chips(v.min_bet, v.max_bet))));
        let up = Rect::from_min_size(pos2(bar.right() - 14.0 - wide[0], bar.center().y - 22.0), vec2(wide[0], 44.0));
        if !crowded && button(ui, up, "stand", "Stand up", None, Color32::from_white_alpha(30), true) {
            self.engine.poker(&s.key, ToServer::BjLeave { table: v.id });
            self.poker.casino.bjt.bet = 0;
            self.poker.casino.bjt.queued = false;
            self.poker.casino.bjt.auto = false;
            return;
        }
        // Emotes, beside it.
        let em = Rect::from_min_size(pos2(up.left() - 12.0 - wide[1], bar.center().y - 24.0), vec2(wide[1], 48.0));
        if !crowded && let Some(e) = super::emotes::button(ui, em, "bj-emotes", &mut self.poker.casino.emote_last) {
            self.engine.poker(&s.key, ToServer::GameEmote { game: TableGame::Blackjack, table: v.id, emote: e });
        }
        let right = if crowded { bar.right() - 14.0 } else { em.left() - 12.0 };
        if my_turn && let Some(rv) = rv {
            // My moves (with basic strategy's hint, if wanted), and my time.
            let sp = rv.seats.iter().find(|sp| sp.seat == me);
            let hint = match (sp, self.poker.casino.bjt.hint && rv.phase == Phase::Playing) {
                (Some(sp), true) => sp.hands.get(sp.active).map(|h| bj::basic(&h.cards, rv.dealer[0], rv.allowed.contains(&Action::Double), rv.allowed.contains(&Action::Split))),
                _ => None,
            };
            let moves: Vec<(Action, String, bool, Color32)> = if rv.phase == Phase::Insurance {
                vec![(Action::Insure, "Insurance".into(), false, Color32::from_rgb(0x55, 0x48, 0x60)), (Action::NoInsurance, "No insurance".into(), false, Color32::from_rgb(0x55, 0x48, 0x60))]
            } else {
                vec![
                    (Action::Hit, with_key("Hit", Move::BjHit), keys.0, Color32::from_rgb(0x2a, 0x8a, 0x4a)),
                    (Action::Stand, with_key("Stand", Move::BjStand), keys.1, Color32::from_rgb(0xb8, 0x2a, 0x30)),
                    (Action::Double, with_key("Double", Move::BjDouble), keys.2, Color32::from_rgb(0xc8, 0x8a, 0x1a)),
                    (Action::Split, with_key("Split", Move::BjSplit), keys.3, Color32::from_rgb(0x2a, 0x5a, 0xc0)),
                ]
            };
            // (As wide as there's room for right of my time and the hints: they were over those on Pyr's window as it first opens.)
            let n = moves.len() as f32;
            let w = ((right - bar.left() - 210.0 + 10.0) / n - 10.0).clamp(80.0, 138.0);
            let total = n * (w + 10.0) - 10.0;
            let mut x = (bar.center().x - total / 2.0).max(bar.left() + 210.0).min(right - total);
            for (a, label, key, fill) in moves {
                let r = Rect::from_min_size(pos2(x, bar.center().y - 26.0), vec2(w, 52.0));
                x += w + 10.0;
                let ok = rv.allowed.contains(&a);
                if hint == Some(a) {
                    p.rect_stroke(r.expand(3.0), theme::r(14), Stroke::new(2.5f32, col::GOLD2), StrokeKind::Outside);
                }
                let cost = sp.map(|sp| match a {
                    Action::Double | Action::Split => sp.hands.get(sp.active).map(|h| h.bet).unwrap_or(0),
                    Action::Insure => sp.base / 2,
                    _ => 0,
                });
                let sub = cost.filter(|c| *c > 0).map(|c| format!("+{}", chips_text(c)));
                if button(ui, r, &label, &label, sub, fill, ok) || (ok && key && !typing) {
                    self.engine.poker(&s.key, ToServer::BjAct { table: v.id, action: a });
                    if matches!(a, Action::Double | Action::Split | Action::Insure) {
                        self.poker.casino.sound_in(0.0, Cue::Chips, 0.0, 0.6);
                    }
                }
            }
            p.text(pos2(bar.left() + 22.0, bar.center().y - 10.0), Align2::LEFT_CENTER, "Your turn", theme::bold_font(18.0), col::GOLD2);
            p.text(pos2(bar.left() + 22.0, bar.center().y + 12.0), Align2::LEFT_CENTER, format!("{secs}s left"), theme::font(15.0), if secs <= 5 { col::LOSE } else { col::TEXT });
            let hr = Rect::from_min_size(pos2(bar.left() + 124.0, bar.center().y - 24.0), vec2(74.0, 48.0));
            let on = self.poker.casino.bjt.hint;
            if button(ui, hr, "hint", "Hints", Some(if on { "on".into() } else { "off".into() }), if on { Color32::from_rgb(0x4a, 0x3a, 0x10) } else { Color32::from_white_alpha(24) }, true) {
                self.poker.casino.bjt.hint = !on;
            }
            return;
        }
        if v.stage == BjStage::Playing {
            // Someone else's turn (or the dealer's).
            let who = rv.and_then(|r| r.to_act).and_then(|seat| v.seats.get(seat as usize).cloned().flatten()).map(|x| format!("{}'s turn…", x.name)).unwrap_or_else(|| "The dealer's turn…".into());
            let mine = rv.and_then(|r| r.seats.iter().find(|sp| sp.seat == me)).map(|sp| format!("  ·  your bet {}", chips_text(sp.wagered()))).unwrap_or_else(|| "  ·  you're sitting this one out".into());
            say(format!("{who}{mine}"), col::MUTED);
            return;
        }
        // Betting: the rack, my bet, and Bet / Rebet.
        let t = &mut self.poker.casino.bjt;
        let round = v.round_no;
        let open = matches!(v.stage, BjStage::Waiting | BjStage::Betting);
        if t.bet_round.is_some_and(|r| r != round) {
            t.bet_round = None;
        }
        let chips = chips_now(s);
        // A bet made while the last round was on the table, or the same again by itself.
        if open && !decided && t.bet_round.is_none() {
            let amount = if t.queued { t.bet } else if t.auto { t.last_bet } else { 0 };
            if amount >= v.min_bet && amount <= v.max_bet && amount <= chips {
                t.queued = false;
                t.bet_round = Some(round);
                t.last_bet = amount;
                t.bet = 0;
                self.engine.bj_bet(&s.key, v.id, Coming { no: round, print: v.commit }, amount);
                self.poker.casino.sound_in(0.0, Cue::Chips, 0.0, 0.6);
                return;
            }
        }
        if decided {
            let what = match mine.as_ref().map(|x| x.bet).unwrap_or(0) {
                0 => "You're sitting this round out.".to_string(),
                b => format!("Your bet's in: {}. ", chips_text(b)) + if v.stage == BjStage::Betting { "The deal's coming." } else { "" },
            };
            let clock = if v.stage == BjStage::Betting { format!("  Cards in {secs}s") } else { String::new() };
            say(format!("{what}{clock}"), col::GOLD2);
            let ar = Rect::from_min_size(pos2(right - 128.0, bar.center().y - 24.0), vec2(128.0, 48.0));
            let auto = self.poker.casino.bjt.auto;
            if button(ui, ar, "auto", "Auto rebet", Some(if auto { "on".into() } else { "off".into() }), if auto { Color32::from_rgb(0x4a, 0x3a, 0x10) } else { Color32::from_white_alpha(24) }, true) {
                self.poker.casino.bjt.auto = !auto;
            }
            return;
        }
        let bet = self.poker.casino.bjt.bet;
        let last = self.poker.casino.bjt.last_bet;
        let queued = self.poker.casino.bjt.queued;
        let mut x = right;
        let mut place = |w: f32| {
            let r = Rect::from_min_size(pos2(x - w, bar.center().y - 24.0), vec2(w, 48.0));
            x -= w + 10.0;
            r
        };
        let ok = bet >= v.min_bet && bet <= v.max_bet && bet <= chips;
        let (label, sub) = match v.stage {
            BjStage::Settled if queued => ("Bet placed".to_string(), Some("for the next round".to_string())),
            BjStage::Settled => (format!("Bet {}", chips_text(bet)), Some(format!("next round in {secs}s"))),
            BjStage::Betting => (with_key(&format!("Bet {}", chips_text(bet)), Move::BjDeal), Some(format!("{secs}s to bet"))),
            _ => (with_key(&format!("Bet {}", chips_text(bet)), Move::BjDeal), Some("starts the round".to_string())),
        };
        let r = place(wide[2]);
        if (button(ui, r, "bet", &label, sub, col::GOLD, ok && !queued) || (ok && !queued && keys.4 && !typing)) && bet > 0 {
            let t = &mut self.poker.casino.bjt;
            if open {
                t.bet_round = Some(round);
                t.last_bet = bet;
                t.bet = 0;
                self.engine.bj_bet(&s.key, v.id, Coming { no: round, print: v.commit }, bet);
                self.poker.casino.sound_in(0.0, Cue::Chips, 0.0, 0.6);
            } else {
                t.queued = true;
            }
        }
        let r = place(wide[3]);
        let rebet = bet == 0 && last > 0;
        if button(ui, r, "rebet", if rebet { "Rebet" } else { "Clear" }, rebet.then(|| chips_text(last)), Color32::from_white_alpha(30), rebet || bet > 0) || ((rebet || bet > 0) && keys.5 && !typing) {
            let t = &mut self.poker.casino.bjt;
            t.queued = false;
            t.bet = if rebet { last } else { 0 };
        }
        let r = place(wide[4]);
        let auto = self.poker.casino.bjt.auto;
        if button(ui, r, "auto", "Auto rebet", Some(if auto { "on".into() } else { "off".into() }), if auto { Color32::from_rgb(0x4a, 0x3a, 0x10) } else { Color32::from_white_alpha(24) }, true) {
            self.poker.casino.bjt.auto = !auto;
            if !auto && self.poker.casino.bjt.last_bet == 0 {
                self.poker.casino.bjt.last_bet = bet;
            }
        }
        let color = if bet > chips { col::LOSE } else { col::GOLD2 };
        let chips_from_to = super::table_chips(v.min_bet, v.max_bet);
        self.rack_and_bet_from(ui, bar, x, chips_from_to, format!("Bet {}", chips_text(bet)), color);
        let hint = if bet == 0 {
            format!("Pick a chip, click your circle to bet ({} to {})", chips_text(v.min_bet), chips_text(v.max_bet))
        } else if bet < v.min_bet {
            format!("The least bet here is {}", chips_text(v.min_bet))
        } else if v.stage == BjStage::Settled {
            "Betting opens as soon as this round's cleared".to_string()
        } else {
            String::new()
        };
        if !hint.is_empty() {
            super::look::hint(&p, bar, &hint);
        }
        // How long's left to bet: a line along the top of the controls.
        if v.stage == BjStage::Betting {
            let frac = (left as f32 / pyr_poker::bjroom::BET_MS as f32).clamp(0.0, 1.0);
            let line = Rect::from_min_size(bar.left_top() + vec2(18.0, 0.0), vec2((bar.width() - 36.0) * frac, 3.0));
            p.rect_filled(line, theme::r(2), if frac > 0.3 { col::GOLD } else { col::LOSE });
        }
        let _ = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An ace and a ten on one of a split's hands are twenty-one, as the rules have it and pay it, and never called a blackjack.
    #[test]
    fn twenty_one_on_a_split_hand_is_no_blackjack() {
        for ten in [32u8, 36, 40, 44] {
            let cards = vec![Card::from_index(48), Card::from_index(ten)];
            assert_eq!((bj::value(&cards), bj::is_blackjack(&cards)), ((21, true), true));
            for from_split in [false, true] {
                let hand = bj::Hand { cards: cards.clone(), bet: 50, doubled: false, from_split, split_aces: from_split, done: true, result: None, paid: 0 };
                let (words, plate, _) = comes_to(&cards, from_split);
                assert_eq!((words.as_str(), plate == col::GOLD), if hand.is_blackjack() { ("BLACKJACK", true) } else { ("21", false) });
            }
        }
    }

    fn hand(cards: usize, bet: u64, paid: u64) -> bj::Hand {
        let cards = (0..cards).map(|i| Card::from_index(4 * i as u8)).collect();
        bj::Hand { cards, bet, doubled: false, from_split: false, split_aces: false, done: true, result: None, paid }
    }

    fn seat(base: u64, hands: Vec<bj::Hand>) -> SeatPlay {
        SeatPlay { seat: 3, base, hands, active: 0, insurance: 0, insured: false }
    }

    /// A ring drawn round a circle is on the one that's painted on the felt.
    #[test]
    fn a_ring_is_on_the_painted_one() {
        let (_, data) = super::super::pics::bytes("table-blackjack").unwrap();
        let im = image::load_from_memory_with_format(data, image::ImageFormat::WebP).unwrap().into_rgb8();
        let s = im.width() as f32 / ART.x;
        // (How gold it is there: the felt has next to no red in it.)
        let gold = |at: Pos2| {
            let c = im.get_pixel((at.x * s) as u32, (at.y * s) as u32).0;
            c[0] as f32 - 0.35 * c[1] as f32
        };
        for (i, ring) in RINGS.iter().enumerate() {
            let of = |by: f32| {
                let them = Ring { half: (ring.half.0 + by, ring.half.1 + by), ..*ring }.round(pos2(ring.at.0, ring.at.1), 1.0);
                them.iter().map(|p| gold(*p)).sum::<f32>() / them.len() as f32
            };
            let (on, inside, outside) = (of(0.0), of(-4.0), of(4.0));
            assert!(on > inside + 50.0 && on > outside + 50.0, "{i}: {on} on it, {inside} inside, {outside} outside");
        }
        // (It begins at its top, and goes round to the right.)
        let way = RINGS[0].way(pos2(0.0, 0.0), 1.0, 0.25);
        assert!(way[0].x.abs() < 4.0 && way[0].y < -26.0 && way.last().unwrap().x > 26.0, "{way:?}");
    }

    /// What's printed on the felt is clear of the cards: of everybody's (as many as four), and the dealer's.
    #[test]
    fn whats_printed_is_clear_of_the_cards() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let fit = Fit { k: 1.0, origin: Pos2::ZERO };
            let mut print: Vec<(&str, Rect)> = PRINT.iter().map(|x| x.1).zip(printed(&p, fit)).collect();
            print.push((RULE, rule_at(&p, fit)));
            let mut on: Vec<(String, Rect)> = Vec::new();
            for i in 0..SEATS {
                for m in 2..=6 {
                    for say in ["20", "22 BUST", "WIN +50", "LOSE"] {
                        let them = lying(i, fit, &[m], say);
                        on.push((format!("seat {i}'s {m} cards"), all_of(&them)));
                        on.push((format!("{say} over seat {i}'s {m}"), plates_laid(&them, fit, rule_at(&p, fit), &printed(&p, fit))[0].unwrap().1));
                    }
                }
            }
            for n in 2..=9 {
                let dealer = Rect::from_center_size(pos2(DEALER_AT.0, DEALER_AT.1), vec2(CARD.x * (1.0 + dealers(n) * (n - 1) as f32), CARD.y));
                on.push((format!("the dealer's {n}"), dealer));
            }
            on.push(("what the dealer's come to".into(), Rect::from_center_size(pos2(DEALER_AT.0, DEALER_AT.1 + CARD.y / 2.0 + 16.0), vec2(80.0, 26.0))));
            on.push(("the shoe".into(), Rect::from_center_size(pos2(SHOE_AT.0, SHOE_AT.1), vec2(84.0, 68.0))));
            for (line, r) in &print {
                for (what, at) in &on {
                    assert!(!r.shrink(0.5).intersects(*at), "{line} {r:?} is under {what} {at:?}");
                }
            }
            for (n, a) in print.iter().enumerate() {
                assert!(print[..n].iter().all(|b| !a.1.intersects(b.1)), "{} is on another line", a.0);
            }
        });
    }

    /// What a hand comes to and how it ended are clear of the rule's words, whoever's it is and however many cards are in it; and of what's over the hand next to
    /// it, once it's been split.
    #[test]
    fn a_hands_plate_is_clear_of_the_rule_and_of_the_next_ones() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let mut aside = 0;
            // (The least there is: a page 860 wide and 670 high.)
            for k in [0.8f32, 1.0, 1.23, 1.8] {
                let fit = Fit { k, origin: pos2(0.0, 0.0) };
                let rule = rule_at(&p, fit);
                for i in 0..SEATS {
                    for hands in 1..=4usize {
                        for m in 2..=if hands == 1 { 8 } else { 5usize } {
                            let on = dealt(i, fit, &vec![m; hands]);
                            let room = if hands > 1 { on.spread } else { f32::INFINITY };
                            let over = |h: usize, up: f32| on.hands[h].0 + on.hands[h].1 * (m - 1) as f32 - vec2(0.0, on.size.y / 2.0 + up * k);
                            let said: &[(&Plate, f32, &str)] = &if hands > 1 {
                                [(&TOTAL, 12.0, "BUST"), (&TOTAL, 12.0, "9/19"), (&RESULT, 14.0, "+12.5K"), (&RESULT, 14.0, "+2,500"), (&RESULT, 14.0, "LOSE")]
                            } else {
                                [(&TOTAL, 12.0, "22 BUST"), (&TOTAL, 12.0, "BLACKJACK"), (&RESULT, 14.0, "BLACKJACK +150,000"), (&RESULT, 14.0, "WIN +1,250"), (&RESULT, 14.0, "BUST")]
                            };
                            for (plate, up, text) in said {
                                let them: Vec<(f32, Rect)> = (0..hands).map(|h| plate.laid(over(h, *up), k, text.len(), room, rule)).collect();
                                let what = format!("{text}: seat {i}'s {hands} of {m} at {k}: {them:?}, the rule {rule:?}");
                                assert!(them.iter().all(|x| x.0 >= 10.0 && !x.1.shrink(0.5).intersects(rule)), "{what}");
                                assert!(them.windows(2).all(|x| x[0].1.right() <= x[1].1.left() + 0.5), "{what}");
                                aside += them.iter().enumerate().filter(|(h, x)| (x.1.center().x - over(*h, *up).x).abs() > 1.0).count();
                                // (Its words fit in it.)
                                let wide = p.layout_no_wrap(text.to_string(), theme::bold_font(them[0].0), Color32::WHITE).size().x;
                                assert!(wide < them[0].1.width() - 0.5 * them[0].0, "{what}: {wide} across");
                            }
                        }
                    }
                }
            }
            assert!(aside > 0, "none of them was ever in the rule's way");
        });
    }

    /// Somebody's hands of so many cards each, `say` said over all of them.
    fn lying(i: usize, fit: Fit, hands: &[usize], say: &str) -> Vec<Lying> {
        let on = dealt(i, fit, hands);
        let over = |say: &str| match say.starts_with(|c: char| c.is_ascii_digit()) {
            true => Say::Comes(say.to_string(), Color32::BLACK, Color32::WHITE),
            false => Say::Ended(say.to_string(), Color32::WHITE),
        };
        let room = if hands.len() > 1 { on.spread } else { f32::INFINITY };
        hands
            .iter()
            .zip(&on.hands)
            .map(|(m, (first, step))| Lying { seat: i, cards: (0..*m).map(|c| Rect::from_center_size(*first + *step * c as f32, on.size)).collect(), say: Some(over(say)), room })
            .collect()
    }

    fn all_of(them: &[Lying]) -> Rect {
        them.iter().flat_map(|x| &x.cards).fold(Rect::NOTHING, |a, r| a.union(*r))
    }

    /// Whoever sits next to the table's end has their cards on their own side: off the chips, the name and the cards of whoever sits at the end, however many they take; and at the shoe's end
    /// they're clear of it, and on the felt.
    #[test]
    fn a_third_card_keeps_off_whoever_is_next() {
        for k in [0.8f32, 1.0, 1.23, 1.8] {
            let fit = Fit { k, origin: pos2(0.0, 0.0) };
            for (i, end) in [(1usize, 0usize), (5, 6)] {
                for hands in [&[2usize][..], &[3], &[4], &[5], &[7], &[2, 2], &[3, 2], &[4, 4], &[2, 2, 2]] {
                    let them = all_of(&lying(i, fit, hands, "20"));
                    let g = RINGS[end];
                    let ring = Rect::from_center_size(fit.at(g.at), vec2(g.half.0, g.half.1) * 2.0 * k);
                    assert!(!them.intersects(ring), "seat {i}'s {hands:?} at {k}: {them:?} on {ring:?}");
                    for w in [70.0f32, 92.0, 104.0] {
                        let name = Rect::from_center_size(fit.at((g.at.0 + plate_aside(end, w), g.at.1 + CIRCLE_R + 19.0)), vec2(w, 28.0) * k);
                        assert!(!them.shrink(0.5 * k).intersects(name), "seat {i}'s {hands:?} at {k}: {them:?} on the name at {name:?}");
                    }
                    if hands.len() == 1 {
                        for m in 2..=7 {
                            let theirs = all_of(&lying(end, fit, &[m], "20"));
                            assert!(!them.intersects(theirs), "seat {i}'s {hands:?} and seat {end}'s {m}");
                        }
                    }
                }
            }
            let (shoe, felt) = (fit.at((SHOE.max.x, SHOE.max.y)), fit.at((RINGS[3].at.0 + FELT_ENDS, 0.0)).x);
            for m in 2..=4 {
                let mine = all_of(&lying(0, fit, &[m], "20"));
                assert!(mine.left() > shoe.x - 5.0 * k && mine.right() <= felt + 0.1, "{m} of mine at {k}: {mine:?}, the shoe {shoe:?}, the felt to {felt}");
            }
        }
    }

    /// Whatever's said over the hands can be read with the table full: none of it is over another's words, chips, corners or the rule, and each is over its own hand.
    #[test]
    fn whats_said_over_a_hand_can_be_read() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let mut x = 7u32;
            let mut any = |n: usize| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (x >> 16) as usize % n
            };
            let (mut moved, mut all) = (0, 0);
            for t in 0..600 {
                let k = [0.8f32, 1.0, 1.23, 1.8][t % 4];
                let fit = Fit { k, origin: pos2(0.0, 0.0) };
                let rule = rule_at(&p, fit);
                // (Mostly two or three cards, as it goes; one of the seven has split now and then.)
                let split = any(21);
                let over = t % 2 == 0;
                let mut order: Vec<usize> = (0..SEATS).collect();
                order.sort_by_key(|i| i.abs_diff(SEATS / 2));
                let mut them = Vec::new();
                for i in order {
                    let mut cards = || [2, 2, 2, 3, 3, 3, 4, 5][any(8)];
                    let hands = if split == i { vec![cards().min(3), cards().min(3)] } else { vec![cards()] };
                    let say = match (over, split == i) {
                        (true, true) => ["+50", "+2,500", "LOSE", "PUSH"][any(4)],
                        (true, false) => ["WIN +10", "WIN +250", "WIN +1,250", "LOSE", "BUST", "PUSH", "BLACKJACK +150"][any(7)],
                        (false, true) => ["12", "9/19", "BUST"][any(3)],
                        (false, false) => ["12", "20", "9 / 19", "22 BUST"][any(4)],
                    };
                    // (A blackjack's two cards, and nobody goes bust with those.)
                    let say = match (say, hands[0]) {
                        ("BUST", _) if !over => "26",
                        ("BUST" | "22 BUST", 2) if split != i => "PUSH",
                        ("BLACKJACK +150", 3..) => "WIN +1,250",
                        _ => say,
                    };
                    them.extend(lying(i, fit, &hands, say));
                }
                let on: Vec<(f32, Rect)> = plates_laid(&them, fit, rule, &printed(&p, fit)).into_iter().map(Option::unwrap).collect();
                for (n, (it, (f, r))) in them.iter().zip(&on).enumerate() {
                    let r0 = r.shrink(1.2 * k);
                    let what = format!("table {t} at {k}: seat {}'s {} cards, {r:?}", it.seat, it.cards.len());
                    all += 1;
                    let own = it.cards.iter().fold(Rect::NOTHING, |a, c| a.union(*c));
                    moved += ((r.center().x - it.cards.last().unwrap().center().x).abs() > 1.0) as usize;
                    assert!(*f >= 10.0 && own.x_range().expand(0.5).contains(r.center().x), "{what}: not over its own");
                    assert!(!r0.intersects(rule), "{what}: on the rule");
                    assert!(on[..n].iter().all(|o| !o.1.intersects(r0)), "{what}: on another's");
                    for (i, g) in RINGS.iter().enumerate().filter(|(i, _)| *i != it.seat) {
                        let chips = Rect::from_center_size(fit.at(g.at), Vec2::splat(CIRCLE_R * 1.3 * k));
                        assert!(!r0.intersects(chips), "{what}: on seat {i}'s chips");
                    }
                    for (o, other) in them.iter().enumerate().filter(|(o, _)| *o != n) {
                        for (c, card) in other.cards.iter().enumerate() {
                            // (The rank's all of it there; the suit's under it.)
                            let rank = Rect::from_min_size(card.min, card.size() * vec2(0.36, 0.3));
                            assert!(!r0.intersects(rank), "{what}: on card {c} of hand {o}, seat {}'s", other.seat);
                        }
                    }
                }
            }
            assert!(moved > 0 && moved < all / 2, "{moved} of {all} moved aside");
        });
    }

    /// Every chip that's been bet is in the circle, once; whichever way it was played.
    #[test]
    fn a_bets_chips_are_there_once() {
        let mut doubled = hand(3, 200, 0);
        doubled.doubled = true;
        let split = |n: usize| seat(100, (0..n).map(|h| hand(2, if h == 1 { 200 } else { 100 }, 0)).collect());
        for sp in [seat(75, vec![hand(2, 75, 0)]), seat(100, vec![doubled]), split(2), split(3), split(4)] {
            let them = stacks(&sp);
            assert_eq!(them.iter().map(|x| x.1).sum::<u64>(), sp.wagered(), "{them:?}");
            assert!(them.iter().map(|x| x.0).sum::<f32>().abs() < 0.001, "{them:?}");
            // (In their hands' order, from left to right, and each to be told from the next; and none of them far out of the circle.)
            let size = chip_size(CIRCLE_R, sp.hands.len()) / CIRCLE_R;
            assert!(them.windows(2).all(|x| x[1].2 >= x[0].2 && x[1].0 - x[0].0 > size), "{them:?}");
            assert!(them.iter().all(|x| x.0.abs() + size < 1.3), "{them:?}");
        }
    }

    /// At the table's ends a plate keeps off the cards of whoever's next, and on the felt.
    #[test]
    fn an_end_plate_is_clear_of_the_next_ones_cards() {
        let cards = |i: usize| (RINGS[i].at.0 - 0.75 * CARD.x, RINGS[i].at.0 + 0.75 * CARD.x);
        // (Mine, one of eight letters, a bot's of five and of six at the table's own size; and a bot's of four in a low window, over the whole of a 1080 screen.)
        for w in [70.0f32, 104.0, 115.0, 123.0, 142.0] {
            let (first, last) = (RINGS[0].at.0 + plate_aside(0, w), RINGS[6].at.0 + plate_aside(6, w));
            assert!(first - w / 2.0 >= cards(1).1 && last + w / 2.0 <= cards(5).0, "{w}: {first}, {last}");
        }
        for w in [70.0f32, 140.0, 200.0] {
            assert!(plate_aside(0, w) <= 34.0 && plate_aside(6, w) >= -34.0 && (1..6).all(|i| plate_aside(i, w) == 0.0));
        }
    }
}
