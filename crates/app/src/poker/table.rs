//! The table: the felt, the seats round it, the cards and chips moving, the clock, and the
//! buttons for my turn.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_engine::poker::{TableLive, checks_summary};
use pyr_engine::state::{AppState, ServerView};
use pyr_poker::bots::{self, Level};
use pyr_poker::cards::Card;
use pyr_poker::eval;
use pyr_poker::game::{Action, Event, Variant};
use pyr_poker::net::{SeatView, TableView, ToServer};

use super::cards::{self, chips_short, chips_text};
use super::{PreAction, arc};
use crate::app::PyrApp;
use crate::casino::{col, look, menus};
use crate::theme;

const TAU: f32 = std::f32::consts::TAU;

/// The felt's two colors (center, edge) for each look.
pub fn frame_color(id: &str) -> Option<Color32> {
    match id {
        "frame_bronze" => Some(Color32::from_rgb(0xc0, 0x7a, 0x3e)),
        "frame_silver" => Some(Color32::from_rgb(0xd6, 0xdc, 0xe4)),
        "frame_gold" => Some(Color32::from_rgb(0xff, 0xcf, 0x4a)),
        "frame_shark" => Some(Color32::from_rgb(0x4f, 0xc8, 0xff)),
        // (0.16.29) The two that only come out of a prize box: they'd had no colour, so whoever won one had nothing to show for it.
        "frame_ember" => Some(Color32::from_rgb(0xff, 0x7a, 0x2a)),
        "frame_diamond" => Some(Color32::from_rgb(0xb6, 0xe6, 0xff)),
        // The store's (0.16.32), where they're still: `looks::ring` has them move.
        "frame_comet" => Some(Color32::from_rgb(0x8f, 0xb8, 0xff)),
        "frame_prism" => Some(Color32::from_rgb(0xd6, 0xc6, 0xff)),
        "frame_phoenix" => Some(Color32::from_rgb(0xff, 0xa8, 0x3c)),
        // Each tier's (0.13.5): a ring in its color.
        "tier_ember" => Some(crate::casino::levels::tier_color(1)),
        "tier_flame" => Some(crate::casino::levels::tier_color(2)),
        "tier_blaze" => Some(crate::casino::levels::tier_color(3)),
        "tier_bonfire" => Some(crate::casino::levels::tier_color(4)),
        "tier_wildfire" => Some(crate::casino::levels::tier_color(5)),
        "tier_inferno" => Some(crate::casino::levels::tier_color(6)),
        "tier_sunfire" => Some(crate::casino::levels::tier_color(7)),
        "tier_starfire" => Some(crate::casino::levels::tier_color(8)),
        "tier_eternal" => Some(crate::casino::levels::tier_color(9)),
        _ => None,
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Where the felt, seats and pot sit.
struct Layout {
    c: Pos2,
    a: f32,
    b: f32,
    n: usize,
    /// The seat drawn at the bottom (mine, when I'm sitting).
    bottom: usize,
    /// How big everything at the table is drawn (1 in a window of 1600 by 800; see `scale`).
    k: f32,
    /// And what's to be read or pressed: as big as that, or more (see `grown`).
    w: f32,
    /// How far round the table each place is, from the one at the bottom (see `round`).
    round: Vec<f32>,
    /// The page it's on, but for the bar over it and what I play with under it.
    page: Rect,
    /// How many cards everybody's dealt.
    held: usize,
}

/// How far round a table each of its `n` places is, clockwise from the bottom (0 to 1): the same angle apart; and at a full one, the two beside the bottom
/// a good way off it, and the rest the same way apart along the edge between those. (Its corners are where the same angles come nearest to each other: two
/// of nine had a fifth of their face under the name beside them. And my cards, and how good they are, were over the name and the chips on my right.)
fn round(a: f32, b: f32, n: usize) -> Vec<f32> {
    const STEPS: usize = 360;
    const BESIDE: usize = 56;
    if n < 7 {
        return (0..n).map(|i| i as f32 / n as f32).collect();
    }
    let at = |i: usize| super::felt::on_oval(Pos2::ZERO, a, b, std::f32::consts::FRAC_PI_2 + i as f32 / STEPS as f32 * TAU);
    let mut far = vec![0.0f32];
    for i in 0..STEPS {
        far.push(far[i] + (at(i + 1) - at(i)).length());
    }
    let (from, all) = (far[BESIDE], far[STEPS]);
    let mut places = vec![0.0];
    places.extend((0..n - 1).map(|i| {
        let want = from + (all - 2.0 * from) * i as f32 / (n - 2) as f32;
        let j = far.iter().rposition(|f| *f <= want).unwrap_or(0).min(STEPS - 1);
        (j as f32 + (want - far[j]) / (far[j + 1] - far[j]).max(0.001)) / STEPS as f32
    }));
    places
}

/// How big the table's pictures, plates, cards and buttons are drawn for a table `w` wide (the
/// hand log aside) in a page `h` high: the whole table grows with the window (0.13.2) and shrinks
/// with it, the buttons too (0.13.6), from 0.72 to 1.6 times. 0.13.28's, measured at 55 window
/// sizes (`measured/scaling.md`).
fn scale(w: f32, h: f32) -> f32 {
    (w / 1150.0).min((h - 180.0) / 620.0).clamp(0.72, 1.6)
}

impl Layout {
    fn seat(&self, seat: usize) -> Pos2 {
        let rel = (seat + self.n - self.bottom) % self.n;
        let t = std::f32::consts::FRAC_PI_2 + self.round[rel] * TAU;
        super::felt::on_oval(self.c, self.a + 16.0, self.b + 14.0, t)
    }

    /// A point `k` of the way from a seat to the middle.
    fn toward(&self, seat: usize, k: f32) -> Pos2 {
        let s = self.seat(seat);
        s + (self.c - s) * k
    }

    /// Where cards are dealt from: whoever deals has them before them.
    fn deck(&self) -> Pos2 {
        self.stand() - vec2(0.0, 26.0 * self.k)
    }

    /// Where whoever deals stands (0.16.29), on the table's far edge: in the middle of it, or, where somebody sits there, between them and
    /// the one to their right as I look at it.
    fn stand(&self) -> Pos2 {
        // (Half way between the two as they sit: at a table of eight, where they aren't the same angle apart, that was on somebody's face.)
        let half = self.n / 2;
        let round = if self.n % 2 == 1 { 0.5 } else { self.round[half] - ((self.round[half] - self.round[half - 1]) / 2.0).min(0.125) };
        super::felt::on_oval(self.c, self.a + 4.0, self.b + 4.0, std::f32::consts::FRAC_PI_2 + round * TAU)
    }

    /// Where they come out from behind it: the rail's far edge over there, and how much of them there's room for over that, under the page's bar. (Only their head
    /// was over the rail of three of the five: see `cast::dealing`.)
    fn behind(&self) -> (Pos2, f32) {
        let (x, rail) = (self.stand().x, super::felt::rail(self.a));
        let at = pos2(x, super::felt::top_at(self.c, self.a + rail, self.b + rail, x));
        (at, (98.0 * self.k).min(at.y - self.page.top() - 6.0).max(24.0))
    }

    /// Where the pot is: in the middle, over the board. At a full table with somebody opposite me, so is what they bet; and where there isn't the height for one
    /// over the other, the pot's far enough to one side for the two to be beside each other. (Theirs went past the pot, before the one next to them.)
    fn pot(&self) -> Pos2 {
        let at = self.c + vec2(0.0, -self.b * 0.38);
        if self.n > 6 && self.n % 2 == 0 {
            let theirs = plate_at(self, self.seat(self.bottom + self.n / 2) - vec2(0.0, 5.0 * self.k), 49.0 * self.k);
            if at.y - 19.0 * self.w - theirs.bottom() < 32.0 * self.w {
                return at + vec2(62.0 * self.w, 0.0);
            }
        }
        at
    }
}

/// A clock's colour with so much of it left (1 to 0).
fn clock_color(left: f32) -> Color32 {
    if left > 0.5 { Color32::from_rgb(0x5f, 0xd8, 0x7d) } else if left > 0.2 { Color32::from_rgb(0xf5, 0xc4, 0x51) } else { Color32::from_rgb(0xef, 0x4b, 0x4b) }
}

/// How wide the hand log is, open beside the table.
pub(super) const LOG_W: f32 = 300.0;

/// Where the table is in a page (`full`, its bar's foot at `top`, the log `log_w` wide): as big as fits, leaving room for the seats round it; what's left for
/// it between the bars, and how tall the one at the foot is.
/// (`grown`: how much bigger than the rest of it its words and buttons are, see there.)
fn arranged(full: Rect, top: f32, log_w: f32, seats: usize, bottom: usize, grown: f32) -> (Layout, Rect, f32) {
    let k = scale(full.width() - log_w, full.height());
    // (Never bigger than is any use: on a page with a lot of room it's all big already.)
    let w = (k * grown).min(k.max(if seats <= 6 { 1.55 } else { 1.25 }));
    // (Nor than what I play with and my clock have room for on the bar: with the hand log open the clock, and the way to more time, were off the page's edge.)
    let w = w.min(((full.width() - log_w - 2.0 * EDGE) / (MOVES + CLOCK)).max(k));
    let bar_h = 136.0 * w;
    let area = Rect::from_min_max(pos2(full.left(), top), pos2(full.right() - log_w, full.bottom() - bar_h));
    let b = ((area.height() / 2.0 - 78.0 * k - 30.0 * (w - k)) / 1.2).max(90.0);
    // (On a wide page it's a longer table, so there's room between my cards and whoever is on my right. It was b / 0.47.)
    let a = (area.width() * 0.37).min(b / 0.42).max(180.0);
    let b = b.min(a * 0.5);
    (Layout { c: area.center() + vec2(0.0, -4.0), a, b, n: seats, bottom, k, w, round: round(a + 16.0, b + 14.0, seats), page: area, held: 2 }, area, bar_h)
}

/// How far down the page is clear where the casino's news comes, at its `right`: to the face of whoever sits there.
fn clear_to(lay: &Layout, right: f32, there: impl Fn(usize) -> bool) -> f32 {
    let from = right - crate::casino::news::SIDE - crate::casino::news::WIDE;
    let faces = (0..lay.n).filter(|i| there(*i)).map(|i| Rect::from_center_size(lay.seat(i) - vec2(0.0, 5.0 * lay.k), vec2(80.0, 80.0) * lay.k));
    faces.filter(|f| f.right() > from).map(|f| f.top()).fold(f32::INFINITY, f32::min)
}

/// What's looked for a place at the table: what sort of thing, whose, whether they're there (or it's me), and who else is, a bit for each.
type Wanted = (u8, usize, bool, u16);

thread_local! {
    /// Where things go at the tables there are now (four at the most, `casino::split`), as it was worked out, the last looked at first: some hundreds of
    /// places are tried for each of them, and there were a dozen to try them for in every frame.
    static PLACED: RefCell<Vec<(Which, HashMap<Wanted, Pos2>)>> = const { RefCell::new(Vec::new()) };
}

/// What tells one table, as big as it is here, from another.
type Which = [u32; 9];

fn this_table(lay: &Layout) -> Which {
    let [x, y, a, b, k, w, wide] = [lay.c.x, lay.c.y, lay.a, lay.b, lay.k, lay.w, lay.page.width()].map(f32::to_bits);
    [x, y, a, b, k, w, wide, lay.n as u32 | (lay.held as u32) << 8, lay.bottom as u32]
}

/// Words being said at a table: which one (`this_table`), whose, when they began, their middle, and where their tail points.
type Said = (Which, usize, Instant, Pos2, Pos2);

/// Where words that began to be said at `at` are: where there was room for them then, whatever's been dealt or folded since.
fn said_at(lay: &Layout, seat: usize, at: Instant, work: impl FnOnce() -> (Rect, Pos2)) -> (Pos2, Pos2) {
    thread_local!(static SAID: RefCell<Vec<Said>> = const { RefCell::new(Vec::new()) });
    let table = this_table(lay);
    if let Some(had) = SAID.with_borrow(|all| all.iter().find(|s| s.0 == table && s.1 == seat && s.2 == at).map(|s| (s.3, s.4))) {
        return had;
    }
    let (r, tail) = work();
    SAID.with_borrow_mut(|all| {
        all.retain(|s| s.2.elapsed().as_secs() < 20);
        all.push((table, seat, at, r.center(), tail));
    });
    (r.center(), tail)
}

/// Where that is, out of what's been worked out for this very table.
fn placed(lay: &Layout, what: Wanted, work: impl FnOnce() -> Pos2) -> Pos2 {
    let table = this_table(lay);
    let had = PLACED.with_borrow_mut(|all| {
        match all.iter().position(|p| p.0 == table) {
            Some(0) => {}
            Some(i) => all[..=i].rotate_right(1),
            None => {
                all.insert(0, (table, HashMap::new()));
                all.truncate(crate::casino::split::MOST);
            }
        }
        all[0].1.get(&what).copied()
    });
    had.unwrap_or_else(|| {
        let at = work();
        // (What it was worked out from may have been looked for at this table in the meantime, never at another.)
        PLACED.with_borrow_mut(|all| {
            if let Some(p) = all.iter_mut().find(|p| p.0 == table) {
                p.1.insert(what, at);
            }
        });
        at
    })
}

/// How much bigger than the rest of a table its words, names, chips and buttons are, with the casino at so many hundredths of its size. (Everything on a page is
/// drawn that much bigger on one that's as much smaller, and a table's as big as its page: it came out the size it was, and so did every word on it.)
fn grown(percent: u16, seats: usize) -> f32 {
    (1.0 + 0.6 * (percent.max(100) - 100) as f32 / 100.0).min(if seats <= 6 { 1.32 } else { 1.14 })
}

/// Where the plate with somebody's name and chips is: under their picture, which is `r0` across the half and has its middle `at`.
fn plate_at(lay: &Layout, at: Pos2, r0: f32) -> Rect {
    let size = vec2(170.0, 54.0) * lay.w;
    Rect::from_min_size(at + vec2(-size.x / 2.0, r0 - 10.0 * lay.k), size)
}

/// All `n` of my cards, beside my picture and leaning on the rail, big enough to read at a glance. (0.13.28's: a little bigger than 0.13.0's.) However many
/// there are, their feet are in the same place, and so is what's said under them.
fn my_cards(lay: &Layout, me: usize, n: usize) -> Rect {
    let (wide, apart) = my_card(n);
    let size = vec2(wide * (1.0 + apart * (n as f32 - 1.0)), 1.4 * wide) * lay.k;
    Rect::from_min_size(lay.seat(me) + vec2(54.0, 28.8) * lay.k - vec2(0.0, size.y), size)
}

/// Where "Rabbit hunt" goes (0.13.28's, measured at two sizes: 150 by 38, round ended, 8 under the board, its word 15; all k times): in the middle, or as far to
/// the left of that as it takes to be clear of my own cards, where they come up to it (`mine`: it was over the end of them).
fn rabbit_at(lay: &Layout, mine: Option<Rect>) -> Rect {
    let k = lay.k;
    let ch = board_card(lay) * 1.4;
    let r = Rect::from_min_size(pos2(lay.c.x - 75.0 * k, lay.c.y - ch * 0.42 + ch + 8.3 * k), vec2(150.0, 38.0) * k);
    match mine {
        Some(cards) if cards.expand(8.0 * k).intersects(r) => r.translate(vec2(cards.left() - 10.0 * k - r.right(), 0.0)),
        _ => r,
    }
}

/// How wide each of `n` cards of mine is, and how much of it there is to see before the next one. (0.16.29: Omaha's four were far enough apart to be over the
/// chips, the cards and a quarter of the face of whoever is on my right.)
fn my_card(n: usize) -> (f32, f32) {
    if n > 2 { (82.0, 0.42) } else { (104.0, 0.72) }
}

/// How good my `n` cards are, in words and as a chance: under them, clear of the board, of my name plate, of the bar under the table (which begins at `bar`),
/// and of the hand log, where that's open (what there is of a page ends at `right`).
fn how_good(lay: &Layout, me: usize, n: usize, bar: f32, right: f32) -> Rect {
    let (z, w, cards) = (lay.k, lay.w, my_cards(lay, me, n));
    let left = cards.left().max(lay.seat(me).x + 85.0 * w + 5.0 * z);
    let (wide, high) = if w > z * 1.01 { (320.0, 50.0) } else { (280.0, 72.0) };
    // (0.13.28 lifts it to sit 7 over the bar.)
    let top = (cards.bottom() + 10.0 * z).min(bar - 7.0 - high * w);
    Rect::from_min_size(pos2(left, top), vec2((wide * w).min(right - left), high * w))
}

/// How far what's on the bar under the table stays from the window's edges; how wide what I play with is on it; and what's said of the clock beside that.
/// (All but the first at the table's own size, and times that at another.)
const EDGE: f32 = 16.0;
const MOVES: f32 = 2.0 * 192.0 + 150.0 + 2.0 * 12.0;
const CLOCK: f32 = 24.0 + 176.0;

/// How much of the bar under the table, `w` wide, is left for the emotes: what I play with is `z` times its size. (0.16.29: made bigger, "13s · time bank
/// 30s" was written over the last of them.) `broke`: there's the way to buy in again instead.
fn for_emotes(w: f32, z: f32, broke: bool) -> f32 {
    w - 2.0 * EDGE - 14.0 - if broke { 544.0 } else { (MOVES + CLOCK) * z }
}

/// How wide a bot's words may go before a new line: narrower at the table's sides, where there's the page's edge and whoever deals to either side.
fn words_wide(lay: &Layout, seat: usize) -> f32 {
    if (lay.c.x - lay.seat(seat).x).abs() < 40.0 { 250.0 } else { 206.0 }
}

/// Which side of whoever's in a seat their cards are on (1 the right, -1 the left): towards the middle of the table, but where there'd be somebody else's or the
/// dealer. (At a full table the two at either side of the dealer had theirs on each other's: shown, one of the four couldn't be read.)
fn cards_side(lay: &Layout, i: usize) -> f32 {
    // (A seat there isn't: a server could say somebody's there.)
    if i >= lay.n {
        return 1.0;
    }
    placed(lay, (2, i, false, 0), || {
        let all = sides_found(lay);
        for (j, side) in all.iter().enumerate().filter(|(j, _)| *j != i) {
            placed(lay, (2, j, false, 0), || pos2(*side, 0.0));
        }
        pos2(all[i], 0.0)
    })
    .x
}

/// How wide each of the cards somebody shows is, and how far from one to the next: two, or Omaha's four, which are closer together (what a card is, is at its
/// corner; as far apart as two are, they were on the faces and the cards of whoever sat beside them). At a table its own size.
fn shown_card(held: usize) -> (f32, f32) {
    if held > 2 { (40.0, 22.0) } else { (48.0, 48.0 * 0.78) }
}

/// The room the cards somebody shows take beside them, on this side of them, if there's room there.
fn beside(lay: &Layout, i: usize, side: f32) -> Rect {
    let (wide, apart) = shown_card(lay.held);
    let all = wide + apart * (lay.held as f32 - 1.0);
    Rect::from_center_size(lay.seat(i) + vec2(side * (44.0 + all / 2.0), -13.0) * lay.k, vec2(all, 1.4 * wide) * lay.k)
}

/// And where they are: all of them on the page, a little over the picture of whoever shows them if that's what it takes. (At the two ends of a full table some
/// went off its edge, or under the hand log.)
fn shown_at(lay: &Layout, i: usize, side: f32) -> Rect {
    let r = beside(lay, i, side);
    r.translate(vec2((lay.page.left() + 4.0 - r.left()).max(0.0) - (r.right() + 4.0 - lay.page.right()).max(0.0), 0.0))
}

fn sides_found(lay: &Layout) -> Vec<f32> {
    let k = lay.k;
    let inward = |i: usize| { let off = lay.c.x - lay.seat(i).x; if off.abs() < 40.0 { 1.0 } else { off.signum() } };
    let mut side: Vec<f32> = (0..lay.n).map(inward).collect();
    // (From the middle of the table outwards, and twice more now that there's everybody else's.)
    let mut order: Vec<usize> = (0..lay.n).filter(|i| *i != lay.bottom).collect();
    order.sort_by(|a, b| (lay.seat(*a).x - lay.c.x).abs().total_cmp(&(lay.seat(*b).x - lay.c.x).abs()));
    for _ in 0..3 {
        for i in &order {
            let cost = |way: f32| {
                // (Whoever deals isn't minded where there's room about them: it's a corner of their sleeve.)
                let mut minds = vec![(Rect::from_center_size(lay.stand() - vec2(0.0, 50.0 * k), vec2(90.0, 120.0) * k), if lay.n > 6 { 0.5 } else { 0.0 })];
                for j in (0..lay.n).filter(|j| j != i) {
                    let at = lay.seat(j) - vec2(0.0, 5.0 * k);
                    minds.push((if j == lay.bottom { my_cards(lay, j, lay.held) } else { shown_at(lay, j, side[j]) }, 1.0));
                    minds.push((Rect::from_center_size(at, vec2(80.0, 80.0) * k), 2.0));
                    minds.push((plate_at(lay, at, 49.0 * k), 3.0));
                }
                // (What's off the page can't be read at all.)
                let (all, on) = (beside(lay, *i, way), beside(lay, *i, way).intersect(lay.page));
                let off = all.area() - if on.is_positive() { on.area() } else { 0.0 };
                hidden(&minds, shown_at(lay, *i, way), k) + 3.0 * off / (k * k) + if way == inward(*i) { 0.0 } else { 400.0 }
            };
            side[*i] = if cost(-inward(*i)) < cost(inward(*i)) { -inward(*i) } else { inward(*i) };
        }
    }
    side
}

/// What bets and the dealer's button aren't to be on at a table where these seats are taken, and how much each matters: everybody's name and chips the most
/// (with `air` round them), then their faces, whoever deals, my cards, the ones they show and the board.
fn in_the_way(lay: &Layout, seated: &[usize], air: f32) -> Vec<(Rect, f32)> {
    let k = lay.k;
    let mut all = vec![(Rect::from_center_size(lay.stand() - vec2(0.0, 50.0 * k), vec2(104.0, 130.0) * k), 2.0)];
    for i in seated {
        let at = lay.seat(*i) - vec2(0.0, 5.0 * k);
        all.push((plate_at(lay, at, 49.0 * k).expand(air * lay.w), 4.0));
        all.push((Rect::from_min_max(at - vec2(49.0, 70.0) * k, at + vec2(49.0, 39.0) * k), 3.0));
        let cards = if *i == lay.bottom { my_cards(lay, *i, lay.held).expand(5.0 * k) } else { shown_at(lay, *i, cards_side(lay, *i)) };
        all.push((cards, 1.0));
    }
    let (cw, foot) = (board_card(lay), board_foot(lay));
    all.push((Rect::from_min_max(pos2(lay.c.x - 2.8 * cw, foot - 1.4 * cw), pos2(lay.c.x + 2.8 * cw, foot)), 1.0));
    all
}

/// What somebody is in a hand, to words that would go over them: out of it (or not dealt in), in it, or in it with their cards face up.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Out,
    In,
    Shown,
}

/// What there is to be talked over as somebody speaks: whoever's at the table, how many cards are on it, and where it says what's just been won.
struct There {
    seats: Vec<(usize, Part)>,
    board: usize,
    won: Vec<Rect>,
}

impl There {
    fn now(p: &egui::Painter, lay: &Layout, t: &TableLive) -> There {
        let v = &t.view;
        let part = |s: &SeatView| if !s.in_hand || s.folded { Part::Out } else if s.cards.is_empty() { Part::In } else { Part::Shown };
        let won = just_won(t).into_iter().map(|(s, (_, much))| won_all(lay, s, stands(t, s), rabbit_there(t), won_words(p, lay, much).size())).collect();
        There { seats: v.seats.iter().enumerate().filter_map(|(i, s)| s.as_ref().map(|s| (i, part(s)))).collect(), board: v.board.len(), won }
    }

    /// What isn't to be talked over, and how much each matters: the names, chips and faces of whoever's in the hand, cards that can be read (the board's by
    /// their corner), and mine; whoever's out of it a good deal less, and least of all a place on the board with no card yet. (A winner's words lay on the
    /// very cards they'd won with, and there were five at the table who'd folded.)
    fn minds(&self, lay: &Layout) -> Vec<(Rect, f32)> {
        let k = lay.k;
        let mut all = vec![(Rect::from_center_size(lay.stand() - vec2(0.0, 50.0 * k), vec2(104.0, 130.0) * k), if lay.n > 6 { 1.2 } else { 2.0 })];
        for &(i, part) in &self.seats {
            let at = lay.seat(i) - vec2(0.0, 5.0 * k);
            let mine = i == lay.bottom;
            let (name, face) = if part == Part::Out && !mine { (1.2, 0.9) } else { (6.0, 4.0) };
            all.push((plate_at(lay, at, 49.0 * k).expand(5.0 * lay.w), name));
            all.push((Rect::from_min_max(at - vec2(49.0, 70.0) * k, at + vec2(49.0, 39.0) * k), face));
            match part {
                Part::Out => {}
                _ if mine => all.push((my_cards(lay, i, lay.held).expand(5.0 * k), 3.0)),
                Part::In => all.push((shown_at(lay, i, cards_side(lay, i)), 0.6)),
                Part::Shown => all.push((shown_at(lay, i, cards_side(lay, i)), 3.5)),
            }
        }
        // (What's just been won: "That'll do nicely" was over how much it came to, for as long as it was there.)
        all.extend(self.won.iter().map(|r| (*r, 40.0)));
        for i in 0..5 {
            let r = board_place(lay, i);
            all.push((r, if i < self.board { 0.6 } else { 0.4 }));
            all.push((Rect::from_min_size(r.min, r.size() * vec2(0.42, 0.55)), if i < self.board { 7.0 } else { 0.6 }));
        }
        all
    }
}

/// How long what somebody's won is on the table.
const WON_FOR: f32 = 6.6;

/// What's just been won at a table, seat by seat: how long ago, and how much it comes to. (With side pots somebody may win more than one of them, all in the same
/// moment: it's one sum. "+300" lay on "+800", and neither could be read.)
fn just_won(t: &TableLive) -> BTreeMap<usize, (f32, u64)> {
    let mut all = BTreeMap::new();
    for (at, e) in t.events.iter().filter(|(at, _)| ago(*at) < WON_FOR) {
        let Event::Won { seats, amounts, .. } = e else { continue };
        for (s, much) in seats.iter().zip(amounts).filter(|(s, _)| t.theirs(**s)) {
            all.entry(*s).or_insert((ago(*at), 0)).1 += much;
        }
    }
    all
}

/// What somebody's won, as it's written over them. (As big as the table's other words are. It was 18, however big the table: the best moment there is at it, and
/// the smallest thing on it.)
fn won_words(p: &egui::Painter, lay: &Layout, much: u64) -> std::sync::Arc<egui::Galley> {
    let text = format!("+{}", chips_text(much));
    let font = crate::casino::said_font(&text, theme::bold_font(won_size(lay)));
    p.layout_no_wrap(text, font, Color32::WHITE)
}

fn won_size(lay: &Layout) -> f32 {
    27.0 * lay.w.max(0.9)
}

/// Whether one of Emberwick's people is in this seat (they stand up out of their ring).
fn stands(t: &TableLive, seat: usize) -> bool {
    t.view.seats.get(seat).and_then(|x| x.as_ref()).and_then(super::cast::seated).is_some()
}

/// Whether the board isn't whole, so "Rabbit hunt" can be over whoever's at the bottom.
fn rabbit_there(t: &TableLive) -> bool {
    t.events.iter().map(|(_, e)| if let Event::Street { cards, .. } = e { cards.len() } else { 0 }).sum::<usize>() < 5
}

/// Where what somebody's won is written, `up` of its way there (0 to 1): over them, no higher than the page goes (over whoever sits at the top of a low one it was
/// on the bar's buttons). And beside whoever's at the bottom where "Rabbit hunt" is over them, which hid it: its end clear of their picture, their level and
/// their rank, however much it is.
fn won_at(lay: &Layout, seat: usize, stands: bool, rabbit: bool, up: f32) -> (Pos2, Align2) {
    let (z, to, high) = (lay.k, lay.seat(seat), won_size(lay));
    let rise = 25.0 * z * up;
    if seat == lay.bottom && rabbit {
        return (to - vec2(70.0 * z, 6.0 * z + rise), Align2::RIGHT_CENTER);
    }
    // (Its foot where it's always been, now it's bigger.)
    let over = if stands { 91.0 } else { 69.0 } * z + rise + (high - 18.0) / 2.0;
    (pos2(to.x, (to.y - over).max(lay.page.top() + high * 0.8)), Align2::CENTER_CENTER)
}

/// All of the way its letters go, for words that big (there's a fifth of air over a line of them, and another under it).
fn won_all(lay: &Layout, seat: usize, stands: bool, rabbit: bool, size: Vec2) -> Rect {
    let at = |up: f32| {
        let (at, align) = won_at(lay, seat, stands, rabbit, up);
        align.anchor_size(at, size).shrink2(vec2(0.0, 0.2 * size.y))
    };
    at(0.0).union(at(1.0)).expand(3.0 * lay.k)
}

/// Where each of the board's five cards goes.
fn board_place(lay: &Layout, i: usize) -> Rect {
    let cw = board_card(lay);
    Rect::from_min_size(pos2(lay.c.x + (i as f32 * 1.14 - 2.78) * cw, lay.c.y - 0.42 * 1.4 * cw), vec2(cw, 1.4 * cw))
}

/// Where a bot's words go, `size` big, on this `page`: over their head (and what they've just done, or won, over it); beside it, past what's on their shoulder or
/// their cards; or under their name. And where its tail points. Of all those, a little to one side or the other, the one that hides the least of what matters
/// at the table (`There::minds`). (0.16.29. They were on the name and the chips of whoever said them; and then on somebody else's.)
fn words_at(lay: &Layout, seat: usize, size: Vec2, page: Rect, there: &There) -> (Rect, Pos2) {
    let (k, s) = (lay.k, lay.seat(seat));
    let (at, r0) = (s - vec2(0.0, 5.0 * k), 49.0 * k);
    let side = cards_side(lay, seat);
    let page = page.shrink(6.0);
    let clamp = |x: f32| x.min(page.right() - size.x / 2.0).max(page.left() + size.x / 2.0);
    let minds = there.minds(lay);
    let mut best: Option<(f32, Rect, Pos2)> = None;
    let mut look_at = |middle: Pos2, tail: Pos2, last: f32| {
        let r = Rect::from_center_size(middle, size);
        if !page.expand(0.5).contains_rect(r) {
            return;
        }
        let hides = hidden(&minds, r, k);
        if best.is_none_or(|b| hides + last < b.0) {
            best = Some((hides + last, r, tail));
        }
    };
    // Over their head.
    let up = at.y - 1.42 * r0 - 32.0 * k;
    for (n, off) in [0.0, 0.25, -0.25, 0.42, -0.42, 0.6, -0.6].into_iter().enumerate() {
        let x = clamp(at.x + side * off * size.x);
        let tail = pos2(theme::within(at.x, x - size.x / 2.0 + 20.0, x + size.x / 2.0 - 20.0), up);
        look_at(pos2(x, up - 11.0 * k - size.y / 2.0), tail, 10.0 * n as f32);
    }
    // Beside it. (Past their name too, where that's bigger than they are.)
    for (n, (way, past)) in [(-side, 34.0), (side, 112.0)].into_iter().enumerate() {
        let x = at.x + way * (r0 + past * k).max(if lay.w > k * 1.01 { 85.0 * lay.w + 5.0 * k } else { 0.0 });
        for (m, off) in [0.0, -0.4, 0.4, -0.8, 0.8].into_iter().enumerate() {
            let y = (at.y - 0.45 * r0 + off * size.y).max(page.top() + size.y / 2.0);
            let tail = pos2(x, theme::within(at.y - 0.45 * r0, y - size.y / 2.0 + 12.0 * k, y + size.y / 2.0 - 12.0 * k));
            look_at(pos2(x + way * (11.0 * k + size.x / 2.0), y), tail, 100.0 + 60.0 * n as f32 + 10.0 * m as f32);
        }
    }
    // Under their name, and the hand they showed.
    let down = plate_at(lay, at, r0).bottom() + 28.0 * lay.w;
    for (n, off) in [0.0, 0.3, -0.3, 0.45, -0.45].into_iter().enumerate() {
        let x = clamp(at.x + side * off * size.x);
        look_at(pos2(x, down + 11.0 * k + size.y / 2.0), pos2(theme::within(at.x, x - size.x / 2.0 + 20.0, x + size.x / 2.0 - 20.0), down), 260.0 + 10.0 * n as f32);
    }
    // (On a page too small for any of them: under their name whatever it's over.)
    best.map_or((Rect::from_center_size(pos2(clamp(at.x), down + 11.0 * k + size.y / 2.0), size), pos2(at.x, down)), |b| (b.1, b.2))
}

/// How much of what isn't to be hidden (`minds`) something in `r` is over.
fn hidden(minds: &[(Rect, f32)], r: Rect, k: f32) -> f32 {
    minds.iter().map(|(m, much)| (m.right().min(r.right()) - m.left().max(r.left())).max(0.0) * (m.bottom().min(r.bottom()) - m.top().max(r.top())).max(0.0) / (k * k) * much).sum()
}

/// How big the dealer's button is on the cloth, for a table its own size.
const BUTTON: Vec2 = vec2(36.0, 32.0);

/// Where the dealer's button lies before whoever has it (`i`; `mine`: that's me, whose cards are big and on the other side): as near as it can be to where a
/// dealer puts it, on nobody's cards, name, chips or bet; or, at a full table, on as little of them as it can be. (0.16.29: it lay on the cards of whoever
/// sat at the table's sides as they were turned over.)
fn button_at(lay: &Layout, i: usize, mine: bool, seated: &[usize]) -> Pos2 {
    let there = seated.iter().fold(0, |all, s| all | 1 << (s % 16));
    placed(lay, (1, i, mine, there), || button_found(lay, i, mine, seated))
}

/// What the button isn't to lie on, for whoever has it (`i`): all there is in the way of words, everybody's bets and the pot. But a corner of their own plate,
/// where nothing's written, is as good a place as any where there's none better (at a full table).
fn button_minds(lay: &Layout, i: usize, seated: &[usize]) -> Vec<(Rect, f32)> {
    let mut minds = in_the_way(lay, seated, 1.0);
    let own = plate_at(lay, lay.seat(i) - vec2(0.0, 5.0 * lay.k), 49.0 * lay.k).center();
    for m in minds.iter_mut().filter(|m| m.1 == 4.0 && (m.0.center() - own).length() < 1.0) {
        m.1 = 0.5;
    }
    minds.push((Rect::from_center_size(own, vec2(122.0, 46.0) * lay.w), 4.0));
    minds.extend(seated.iter().map(|o| (Rect::from_center_size(bet_at(lay, *o, true), BET * lay.w), 1.5)));
    minds.push((pot_at(lay), 1.0));
    minds
}

fn button_found(lay: &Layout, i: usize, mine: bool, seated: &[usize]) -> Pos2 {
    let (k, s) = (lay.k, lay.seat(i));
    let dir = (lay.c - s).normalized();
    let side = vec2(-dir.y, dir.x) * if mine { -1.0 } else { 1.0 };
    let usual = s + dir * (lay.b * 0.42) + side * if mine { 57.5 } else { 46.0 } * k;
    let minds = button_minds(lay, i, seated);
    // (Before them, a little further or nearer, to one side or the other; or beside their name.)
    let before = [0.42, 0.48, 0.36, 0.54, 0.30, 0.60, 0.66].into_iter().flat_map(|along| {
        [46.0, 57.5, 34.0, 70.0, 22.0, 84.0, 10.0, 98.0, -10.0, -22.0, -34.0, -46.0, -60.0, -74.0, -90.0].map(|off| s + dir * (lay.b * along) + side * off * k)
    });
    let name = plate_at(lay, s - vec2(0.0, 5.0 * k), 49.0 * k);
    let beside = [name.left() - 28.0 * k, name.right() + 28.0 * k].into_iter().flat_map(|x| (0..10).map(move |i| pos2(x, name.top() + 8.0 * i as f32 * k)));
    // (Or anywhere about there: between two of a full table's bets.)
    let about = (-12..=12).flat_map(|y| (-16..=16).map(move |x| usual + vec2(x as f32 * 9.0, y as f32 * 7.0) * k));
    let mut best = (f32::MAX, usual);
    for at in before.chain(beside).chain(about) {
        if !on_cloth(lay, at, vec2(26.0, 24.0) * k) {
            continue;
        }
        // (Plainly theirs: not as near to somebody else.)
        let other = (0..lay.n).filter(|o| *o != i).map(|o| (lay.seat(o) - at).length()).fold(f32::MAX, f32::min) / (s - at).length();
        let whose = if other < 1.02 { 4_000.0 } else if other < 1.12 { 120.0 } else { 0.0 };
        let cost = hidden(&minds, Rect::from_center_size(at, BUTTON * k), k) + 0.4 * (at - usual).length() / k + whose;
        if cost < best.0 {
            best = (cost, at);
        }
    }
    best.1
}

/// How wide each of the board's cards is. (By how high the table is, where that's a long one: they'd be over the bets. And no wider than there's room for
/// between the names at its sides: with the hand log open in a small window, two of those lay on the first card and the last.)
fn board_card(lay: &Layout) -> f32 {
    let usual = (lay.a.min(lay.b / 0.47) * 0.22).clamp(60.0, 150.0);
    let (top, foot) = (lay.c.y - 0.42 * 1.4 * usual, lay.c.y + 0.58 * 1.4 * usual);
    let mut room = f32::MAX;
    for i in 0..lay.n {
        let name = plate_at(lay, lay.seat(i) - vec2(0.0, 5.0 * lay.k), 49.0 * lay.k);
        let off = (name.center().x - lay.c.x).abs() - name.width() / 2.0;
        if off > 0.0 && name.top() < foot && name.bottom() > top {
            room = room.min(off - 5.0 * lay.w);
        }
    }
    usual.min((room / 2.78).max(34.0))
}

/// Where the board's cards end.
fn board_foot(lay: &Layout) -> f32 {
    lay.c.y + 0.58 * 1.4 * board_card(lay)
}

/// Where the room's name is printed on the cloth: how far down its middle is, and how high it may be. Between the board and my cards, if there's room there.
fn print_at(lay: &Layout) -> Option<(f32, f32)> {
    let (top, foot) = (board_foot(lay) + 4.0 * lay.k, lay.seat(lay.bottom).y - 117.0 * lay.k);
    (foot - top >= 20.0).then_some(((top + foot) / 2.0, foot - top))
}

/// How long the hand that won is said in the middle of the cloth.
const SAID_FOR: f32 = 6.0;

/// The hand that won: how long ago, what it's called, and its five cards. With side pots it's the main pot's, the best of them all: each pot's was said, one on
/// top of the other. (What everybody had is on their plate, and mine's under my cards.)
fn winning_hand(t: &TableLive) -> Option<(f32, &str, &[Card])> {
    t.events.iter().find_map(|(at, e)| match e {
        Event::Won { hand: Some(hand), best, .. } => Some((ago(*at), hand.as_str(), best.as_slice())),
        _ => None,
    })
}

/// Where what somebody's bet goes (its middle): on the way from them to the pot. In the middle of the far side, with somebody there (`who`), it's past their
/// name. In the middle of the near one there's the board over their head, and what they've just done between: it's before them, on the side their cards aren't.
fn bet_at(lay: &Layout, i: usize, who: bool) -> Pos2 {
    placed(lay, (0, i, who, 0), || {
        if !who {
            return least(&bet_places(lay, i, false), |_| 0.0).1;
        }
        // (All of them at once: where one goes is up to where the others do.)
        let all = bets_found(lay);
        for (j, at) in all.iter().enumerate().filter(|(j, _)| *j != i) {
            placed(lay, (0, j, true, 0), || *at);
        }
        all[i]
    })
}

/// Where everybody's go, with somebody in every seat: off each other as well. (0.16.29: at a full table two people's were on each other, and no telling whose
/// was how much.)
fn bets_found(lay: &Layout) -> Vec<Pos2> {
    let places: Vec<Vec<(f32, Pos2)>> = (0..lay.n).map(|i| bet_places(lay, i, true)).collect();
    let size = BET * lay.w;
    let both = |a: Pos2, b: Pos2| (size.x - (a.x - b.x).abs()).max(0.0) * (size.y - (a.y - b.y).abs()).max(0.0) / (lay.k * lay.k) * 6.0;
    let round = |i: usize| (i + lay.n - lay.bottom) % lay.n;
    let from_mine = |i: usize| round(i).min(lay.n - round(i));
    let mut best: Option<(f32, Vec<(f32, Pos2)>)> = None;
    // (One after another, each off all of those there are by then; and again, till nobody's moves. Where that ends is up to who's first: at a full table it's
    // tried from me round both ways, from the far side, and round either way, and it's the one with the least of them on anything.)
    for way in 0..if lay.n > 6 { 4 } else { 1 } {
        let mut order: Vec<usize> = (0..lay.n).collect();
        order.sort_by_key(|i| match way {
            0 => from_mine(*i),
            1 => lay.n - from_mine(*i),
            2 => round(*i),
            _ => lay.n - round(*i),
        });
        let mut at: Vec<Option<(f32, Pos2)>> = vec![None; lay.n];
        for _ in 0..8 {
            let mut moved = false;
            for &i in &order {
                let others: Vec<Pos2> = at.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, o)| o.map(|o| o.1)).collect();
                let to = least(&places[i], |q| others.iter().map(|o| both(q, *o)).sum());
                moved |= at[i].is_none_or(|had| had.1 != to.1);
                at[i] = Some(to);
            }
            if !moved {
                break;
            }
        }
        let at: Vec<(f32, Pos2)> = at.into_iter().flatten().collect();
        let on = at.iter().map(|a| a.0).sum::<f32>() + (0..at.len()).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| both(at[i].1, at[j].1)).sum::<f32>();
        if best.as_ref().is_none_or(|b| on < b.0) {
            best = Some((on, at));
        }
    }
    best.map_or(Vec::new(), |b| b.1.into_iter().map(|a| a.1).collect())
}

/// The one of these places with the least on it, with what else there is (`more`).
fn least(places: &[(f32, Pos2)], more: impl Fn(Pos2) -> f32) -> (f32, Pos2) {
    let mut best = (f32::MAX, places[0]);
    for &(on, at) in places {
        let all = on + more(at);
        if all < best.0 {
            best = (all, (on, at));
        }
    }
    best.1
}

/// The places there are for the bet of whoever's in this seat, and for each how much it's on that it isn't to be (names, faces, cards, the board; and the pot,
/// at a full table) and how far it is from where a bet goes with nothing in its way.
fn bet_places(lay: &Layout, i: usize, who: bool) -> Vec<(f32, Pos2)> {
    let (s, k, w) = (lay.seat(i), lay.k, lay.w);
    let across = (lay.c.x - s.x).abs() < lay.a * 0.2;
    let usual = if !across || (!who && s.y < lay.c.y) {
        lay.toward(i, 0.36)
    } else if s.y < lay.c.y {
        lay.toward(i, 0.48)
    } else {
        // (With no character as well: over a plain picture's head it lay on the room's name, and neither could be read.)
        s - vec2(68.0 * k + 58.0 * w, 64.0 * k)
    };
    let mut minds = in_the_way(lay, &(0..lay.n).collect::<Vec<_>>(), 5.0);
    minds.push((did_at(lay, i), 4.0));
    let full = lay.n > 6;
    if full {
        minds.push((pot_at(lay), 8.0));
    }
    let names: Vec<Pos2> = (0..lay.n).map(|j| plate_at(lay, lay.seat(j) - vec2(0.0, 5.0 * k), 49.0 * k).center()).collect();
    let far = if full { 14 } else { 9 };
    let mut all = Vec::new();
    for y in -9..=9 {
        for x in -far..=far {
            let at = usual + vec2(x as f32 * 12.0, y as f32 * 8.0) * k;
            if !on_cloth(lay, at, vec2(40.0 * w, 16.0 * w)) {
                continue;
            }
            let mut on = hidden(&minds, Rect::from_center_size(at, BET * w), k) + 0.6 * (at - usual).length() / k;
            if full {
                // (Nor is it nearer to somebody else's name than to theirs: whose would it be?)
                let to = |j: usize| (names[j] - at).length() / k;
                let near = (0..lay.n).filter(|j| *j != i).map(to).fold(f32::MAX, f32::min);
                on += 12.0 * (to(i) + 8.0 - near).max(0.0);
            }
            all.push((on, at));
        }
    }
    if all.is_empty() {
        all.push((0.0, usual));
    }
    all
}

/// Where the pot is, with how much it comes to.
fn pot_at(lay: &Layout) -> Rect {
    Rect::from_center_size(lay.pot(), vec2(220.0, 38.0) * lay.w)
}

/// How big what somebody's bet and how much it is are together, for a table its own size.
const BET: Vec2 = vec2(116.0, 28.0);

/// Whether something about `at`, half as big as `half` twice over, is on the cloth.
fn on_cloth(lay: &Layout, at: Pos2, half: Vec2) -> bool {
    let out = vec2((at.x - lay.c.x).abs() / (lay.a - half.x), (at.y - lay.c.y).abs() / (lay.b - half.y));
    out.x.powf(3.2) + out.y.powf(3.2) <= 1.0
}

/// Where it says what somebody's just done: over the head of whoever's playing there.
fn did_at(lay: &Layout, i: usize) -> Rect {
    let (k, w) = (lay.k, lay.w);
    under_the_bar(lay, Rect::from_center_size(lay.seat(i) - vec2(0.0, (5.0 + 49.0 * 1.42 + 10.0) * k + 12.0 * w), vec2(116.0, 24.0) * w))
}

/// What's said over somebody's head, no higher than the page goes: over whoever sits at the top it was half on the bar (0.16.31).
fn under_the_bar(lay: &Layout, r: Rect) -> Rect {
    r.translate(vec2(0.0, (lay.page.top() + 2.0 - r.top()).max(0.0)))
}

/// Where the tail of what's said in `r` leaves it for `tail`, drawn `z` times its size: from the side of it that's nearest to them, clear of its corners.
fn tail_foot(r: Rect, tail: Pos2, z: f32) -> [Pos2; 2] {
    let w = 9.0 * z;
    let (x, y) = (theme::within(tail.x, r.left() + 18.0 * z, r.right() - 18.0 * z), theme::within(tail.y, r.top() + 16.0 * z, r.bottom() - 16.0 * z));
    if tail.y > r.bottom() {
        [pos2(x - w, r.bottom() - 1.0), pos2(x + w, r.bottom() - 1.0)]
    } else if tail.y < r.top() {
        [pos2(x + w, r.top() + 1.0), pos2(x - w, r.top() + 1.0)]
    } else if tail.x > r.right() {
        [pos2(r.right() - 1.0, y + w), pos2(r.right() - 1.0, y - w)]
    } else {
        [pos2(r.left() + 1.0, y - w), pos2(r.left() + 1.0, y + w)]
    }
}

/// How long ago, in seconds.
fn ago(t: Instant) -> f32 {
    t.elapsed().as_secs_f32()
}

impl PyrApp {
    pub fn poker_table(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, t: &TableLive) {
        let _ = st;
        let v = &t.view;
        // (No server of ours has a table with nowhere to sit.)
        if v.seats.is_empty() {
            return;
        }
        let me = s.poker.me.clone();
        // (Chips on their way, cards being dealt and a win ask for their own frames; somebody all in has a fire going.)
        let burning = v.seats.iter().flatten().any(|s| s.all_in && !s.folded);
        let quick = Duration::from_millis(33);
        crate::casino::pace::ask(ui.ctx(), self.ui.stirred.next(Instant::now(), quick, if burning { quick } else { crate::casino::pace::PACE }));
        let full = ui.max_rect();
        let p = ui.painter().clone();
        // The bar along the top: the table, what it plays, the checks, and leaving.
        let top = Rect::from_min_size(full.min, vec2(full.width(), 56.0));
        let log_w = if self.poker.log_open { LOG_W } else { 0.0 };
        let (mut lay, area, bar_h) = arranged(full, top.bottom(), log_w, v.seats.len(), v.my_seat.unwrap_or(0), grown(self.casino_size, v.seats.len()));
        lay.held = v.rules.hole_cards();
        let k = lay.k;
        self.poker.foot = bar_h;
        self.poker.right = Some(clear_to(&lay, area.right(), |i| v.seats[i].is_some()) - full.top());
        let felt_id = me.as_ref().map(|m| m.felt.clone()).unwrap_or_default();
        let (lamp, _) = super::felt::cloth(&felt_id);
        super::felt::room(&p, full, lay.c, mix(Color32::from_rgb(0x0b, 0x0a, 0x0c), lamp, 0.22));
        // (0.16.29: the poker room's carpet under it, in the lamp's light about the table and dark out to the walls.)
        if crate::casino::sharp::draw(&p, "poker-floor", (0, 1), full, (0.5, 0.5), 0.0, Color32::from_gray(150)) {
            super::felt::dusk(&p, full, lay.c);
        }
        self.table_top_bar(ui, s, t, top);
        self.poker.shares_now = self.shares(t, ui.ctx()).unwrap_or_default();
        if self.poker.cloth.as_ref().is_none_or(|c| c.id != felt_id) {
            self.poker.cloth = Some(super::felt::Cloth::new(ui.ctx(), &felt_id));
        }
        self.dealer(ui, &lay, t);
        if let Some(cloth) = &mut self.poker.cloth {
            cloth.come();
            super::felt::table(&p, lay.c, lay.a, lay.b, &cloth.tex);
            if let Some((y, high)) = print_at(&lay) {
                // (It makes way for what goes right there, "Rabbit hunt" or the hand that won: its words stood out on both sides of them.)
                let clear = self.rabbit_to_hunt(s, t).is_none() && winning_hand(t).is_none_or(|(k, ..)| k > SAID_FOR);
                let mut p = p.clone();
                p.set_opacity(ui.ctx().animate_bool_with_time(ui.id().with(("print", v.id)), clear, 0.2));
                super::felt::print(&p, pos2(lay.c.x, y), high, "PYR CASINO", &format!("{} · {}", s.name, v.rules.name()));
            }
            if v.tourney.and_then(|id| s.poker.tourney.get(&id)?.bomb).is_some_and(|b| b.exploded) {
                super::bomb::scorch(&p, lay.c, lay.a, lay.b);
            }
        }
        self.board_and_pot(&p, &lay, t);
        self.rabbit(ui, s, t, &lay);
        // The seats.
        for i in 0..v.seats.len() {
            self.seat(ui, s, t, &lay, i);
        }
        // The dealer button.
        if let Some(bt) = v.button
            && v.seats.get(bt).is_some_and(|x| x.is_some())
        {
            let seated: Vec<usize> = (0..v.seats.len()).filter(|i| v.seats[*i].is_some()).collect();
            crate::casino::chips::button(&p, button_at(&lay, bt, v.my_seat == Some(bt), &seated), 16.0 * k);
        }
        shown_hands(&p, &lay, t);
        self.winners(&p, &lay, t);
        // My cards, big, and how my hand stands.
        self.my_hand(ui, &p, &lay, t, full.bottom() - bar_h);
        // The bottom: my turn's buttons, or what to do when it comes.
        let bar = Rect::from_min_max(pos2(full.left(), full.bottom() - bar_h), pos2(full.right() - log_w, full.bottom()));
        self.action_bar(ui, s, t, bar, lay.w);
        if self.poker.log_open {
            self.hand_log(ui, t, Rect::from_min_max(pos2(full.right() - log_w, top.bottom()), full.max));
        }
        self.emotes(&p, ui.ctx(), &lay, t);
        self.says(&p, &lay, t, area);
        // A Bomb Pot: its wheel, fuse and bang over the felt.
        if let Some(tid) = v.tourney
            && s.poker.tourney.get(&tid).is_some_and(|tv| tv.bomb.is_some())
        {
            self.bomb_overlay(ui, s, tid, lay.c, lay.a, lay.b);
        }
        // Bounty Poker: my knockouts, over the top seat (0.13.28's a little above its middle:
        // measured beside the rebuild's at 1280x800, the crosshair's centre 16.5 higher, to a
        // tenth of a pixel).
        if let Some(tid) = v.tourney
            && s.poker.tourney.get(&tid).is_some_and(|tv| tv.rules.bounty.is_some())
        {
            let top = super::felt::on_oval(lay.c, lay.a + 16.0, lay.b + 14.0, 1.5 * std::f32::consts::PI) - vec2(0.0, 16.5 * k);
            self.bounty_overlay(ui, s, tid, top, k);
        }
        self.table_sounds(&lay, t);
        self.sit_dialogs(ui.ctx(), ui.max_rect(), s, t);
        self.history_window(ui.ctx(), s, t);
        self.player_window(ui.ctx(), s, t);
        self.prize_dialog(ui.ctx(), s, t.view.id, t.view.prize.is_some());
        // A tournament's word to me: on a gold-edged plate, as wide as it is.
        if let Some((text, at)) = self.poker.banner.clone() {
            use crate::casino::look;
            let s = ago(at);
            if s < 3.4 {
                let mut p = p.clone();
                p.set_opacity(ease(s / 0.2) * (1.0 - ((s - 2.9) / 0.5).clamp(0.0, 1.0)));
                let font = theme::display_font("anton", (30.0 * k).round());
                let wide = p.layout_no_wrap(text.clone(), font.clone(), Color32::WHITE).size().x + 72.0 * k;
                let r = Rect::from_center_size(lay.c + vec2(0.0, -lay.b * 0.9 - 10.0 * k * ease(s * 2.0)), vec2(wide.max(240.0 * k), 58.0 * k));
                look::panel(&p, r, r.height() / 2.0, Color32::from_rgb(255, 170, 70), 1.0);
                look::metal(&p, r.center(), Align2::CENTER_CENTER, &text, font, &look::GOLD, 0.6, (0.3..1.2).contains(&s).then_some((s - 0.3) / 0.9));
            } else {
                self.poker.banner = None;
            }
        }
    }

    /// Sounds for what just happened at the table.
    fn table_sounds(&mut self, lay: &Layout, t: &TableLive) {
        use pyr_engine::poker_sfx::Cue;
        let v = &t.view;
        let n = t.events.len();
        let from = match self.poker.heard {
            Some((id, h, k)) if id == v.id && h == v.hand => k.min(n),
            // Just opened (or a new hand): only what comes from now on... unless it's a new hand.
            Some((id, _, _)) if id == v.id => 0,
            _ => n,
        };
        self.poker.heard = Some((v.id, v.hand, n));
        let me = v.my_seat;
        // Toward the seat, as far as 0.13.28 places its table's sounds (heard at a six-seat table,
        // its side seats 0.954 of the way out: checks and chips 0.533 out under a constant-power
        // law, the far side 0.553 of the near where its soft clipping leaves them be, `poker_sfx`;
        // folds as far, all of them 0.033 to the left: R/L -5.44 dB from the left seats, 4.66 from
        // the right, -0.28 from the top, three times the same).
        let pan = |seat: usize| ((lay.seat(seat).x - lay.c.x) / lay.a * 0.5586).clamp(-0.8, 0.8);
        let pan_fold = |seat: usize| (pan(seat) - 0.033).clamp(-0.8, 0.8);
        // (Cue, where, how loud, how long after now: 0.13.28 sounds an action 40 ms after the board's
        // card it brings, but with the hands shown at a showdown; the pot pushed to whoever was
        // folded to 38 ms after the fold, at a showdown with the cards shown; the blinds' chips
        // 0.1 s after the deal.)
        let mut cues: Vec<(Cue, f32, f32, f32)> = Vec::new();
        let batch = &t.events[from..];
        let board = batch.iter().any(|(_, e)| matches!(e, Event::Street { .. }));
        let shown = batch.iter().any(|(_, e)| matches!(e, Event::Shown { .. }));
        let dealt = batch.iter().any(|(_, e)| matches!(e, Event::DealtFaceDown { .. }));
        let after = if board { 0.04 } else { 0.0 };
        for (_, e) in batch {
            match e {
                Event::DealtFaceDown { .. } => cues.push((Cue::Deal, 0.0, 0.8, 0.0)),
                Event::Street { .. } => cues.push((Cue::Flip, 0.0, 0.9, 0.0)),
                Event::Posted { seat, .. } => cues.push((Cue::Chips, pan(*seat), 0.45, if dealt { 0.1 } else { 0.0 })),
                Event::Acted { seat, action, stack, .. } => cues.push(match action {
                    Action::Fold => (Cue::Fold, pan_fold(*seat), 0.7, after),
                    Action::Check => (Cue::Check, pan(*seat), 0.8, after),
                    _ if *stack == 0 => (Cue::AllIn, pan(*seat), 0.9, after),
                    _ => (Cue::Chips, pan(*seat), 0.8, after),
                }),
                Event::Shown { seat, .. } => cues.push((Cue::Flip, pan(*seat), 0.6, 0.0)),
                Event::Turn { seat, .. } if Some(*seat) == me => cues.push((Cue::Turn, 0.0, 0.8, 0.0)),
                Event::Won { seats, .. } => {
                    if me.is_some_and(|m| seats.contains(&m)) {
                        cues.push((Cue::Win, 0.0, 0.9, 0.0));
                    } else {
                        cues.push((Cue::Pot, seats.first().map(|s| pan(*s)).unwrap_or(0.0), 0.7, if shown { 0.0 } else { 0.038 }));
                    }
                }
                _ => {}
            }
        }
        // My clock running low: once a turn.
        if let (Some(m), Some(h), Some((cs, deadline, _, _))) = (me, v.hand, t.clock)
            && cs == m
            && v.to_act == Some(m)
            && deadline.saturating_duration_since(Instant::now()) < Duration::from_secs(5)
            && self.poker.hurried != Some((h, t.events.len()))
        {
            self.poker.hurried = Some((h, t.events.len()));
            cues.push((Cue::Hurry, 0.0, 0.8, 0.0));
        }
        // Anyone's clock: a tick for each of their last five seconds, a call when their time
        // bank starts, and a knock when they're out of time altogether.
        if let (Some(h), Some((cs, deadline, _, bank))) = (v.hand, t.clock)
            && v.to_act == Some(cs)
        {
            let n = t.events.len();
            let mine = me == Some(cs);
            let vol = if mine { 0.8 } else { 0.4 };
            let left = deadline.saturating_duration_since(Instant::now()).as_secs_f32();
            let last = self.poker.clock_heard.filter(|c| c.0 == h && c.1 == n);
            if t.in_bank && !last.is_some_and(|c| c.3) {
                cues.push((Cue::TimeBank, pan(cs), vol, 0.0));
                self.poker.clock_heard = Some((h, n, 99, true));
            } else if left <= 0.0 {
                // (A bank still to come: the bank's call says so instead.)
                let out = t.in_bank || bank == 0;
                if out && !last.is_some_and(|c| c.2 == 0) && Instant::now().saturating_duration_since(deadline) < Duration::from_secs(2) {
                    cues.push((Cue::TimeOut, pan(cs), vol.max(0.6), 0.0));
                    self.poker.clock_heard = Some((h, n, 0, t.in_bank));
                }
            } else if left < 5.0 {
                let sec = left.ceil() as u64;
                if !last.is_some_and(|c| c.2 <= sec) {
                    if !(mine && sec == 5) {
                        // 0.13.28 ticks a turn's last seconds at one of two pitches, three
                        // semitones apart, and its time bank's at the other; which one a turn
                        // starts on followed nothing watched (high in 8 of 11 turns,
                        // `measured/tablesounds.md`), so here it's a toss, one per turn.
                        let toss = (h ^ (t.clock_events as u64).wrapping_mul(0x9E37_79B9) ^ (cs as u64) << 7).wrapping_mul(0x2545_F491_4F6C_DD1D) >> 63 == 1;
                        cues.push((if toss != t.in_bank { Cue::TickUp } else { Cue::Tick }, pan(cs), vol, 0.0));
                    }
                    self.poker.clock_heard = Some((h, n, sec, t.in_bank));
                }
            }
        }
        if self.poker.casino.mute {
            return;
        }
        // A burst (catching up) plays only its last few, together (in one clip: each keeps its
        // place, the action landing with the board's card's click).
        cues.dedup_by_key(|c| c.0);
        let last: Vec<_> = cues.into_iter().rev().take(3).collect();
        self.engine.play_poker_set(&last);
    }

    fn table_top_bar(&mut self, ui: &mut egui::Ui, s: &ServerView, t: &TableLive, r: Rect) {
        let v = &t.view;
        let p = ui.painter().clone();
        look::top_bar(&p, r);
        let (back_label, back_w) = if v.tourney.is_some() { ("‹ Tournament", 136.0) } else { ("‹ Lobby", 100.0) };
        let back = Rect::from_min_size(r.left_top() + vec2(12.0, 9.0), vec2(back_w, 38.0));
        if look::dark_button(ui, back, "table-back", back_label, 16.0).clicked() {
            // (At my own tournament table I stay seated: it's only out of sight.)
            if v.my_seat.is_none() {
                self.engine.poker(&s.key, ToServer::Unwatch { table: v.id });
            }
            self.poker.table = None;
            self.poker.lobby_asked = None;
            if let Some(tid) = v.tourney {
                self.open_tourney(&s.key, tid);
            }
        }
        // Invite someone here (0.13.6), beside the way back, as 0.13.28 has it: not at a
        // tournament's table (a Bomb Pot's has none on its screen: its seats are the entrants').
        let mut left_end = back.right();
        if s.has(pyr_proto::control::VOICE_INVITE_FEATURE) && v.tourney.is_none() {
            let at = Rect::from_min_size(pos2(back.right() + 8.0, back.top()), vec2(98.0, 38.0));
            let resp = look::dark_button(ui, at, "poker-invite", "+ Invite", 15.0).on_hover_text("Invite someone here to this table");
            self.invite_list(&resp, s, pyr_poker::net::TableRef::Poker(v.id));
            left_end = at.right();
        }
        let hand = v.hand.map(|h| format!(" · hand #{h}")).unwrap_or_default();
        let sub = match v.tourney.and_then(|tid| s.poker.tourney.get(&tid)) {
            Some(tv) => {
                let b = tv.rules.levels[tv.level.min(tv.rules.levels.len() - 1)];
                let next = tv.next_level_ms.map(|ms| format!(" · next {}", super::tourneys::until(ms))).unwrap_or_default();
                let left = tv.entrants.iter().filter(|e| e.place.is_none()).count();
                format!("Level {} · {}/{}{} · {left} left{next}", tv.level + 1, chips_short(b.small), chips_short(b.big), if b.ante > 0 { format!(" ante {}", chips_short(b.ante)) } else { String::new() })
            }
            None => format!("{}{hand}", v.rules.name()),
        };
        // On the right, as 0.13.22 has it: Sit out and + Add chips while I'm sitting, then icons for
        // the hand log and the last hand, the sound and fullscreen, and a menu with the rest
        // (measured off 0.13.28: 32 high, the icons 38 wide and 6 apart, the words' buttons 8
        // apart). They stay; the table's name gives way.
        let fs = self.poker.casino.fullscreen;
        let streamer = self.streamer_mode();
        let tourney = v.tourney.is_some();
        let mine = v.my_seat.and_then(|seat| v.seats[seat].as_ref());
        let out = mine.is_some_and(|x| x.sitting_out);
        // (Whoever made the table, or manages the server: they can close it.)
        let owner = s.me.as_ref().is_some_and(|m| m.user_id == v.owner) || s.can(pyr_proto::control::perm::MANAGE_SERVER);
        let mut x = r.right() - 12.0;
        let icon = |ui: &mut egui::Ui, x: &mut f32, id: &str, tip: &str| -> (egui::Response, Rect) {
            let at = Rect::from_min_size(pos2(*x - 40.0, r.top() + 9.0), vec2(40.0, 38.0));
            *x -= 40.0 + 6.0;
            let (resp, _) = look::icon_button(ui, at, ("table-bar", id), false, "");
            let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
            let resp = if tip.is_empty() || open { resp } else { resp.on_hover_text(tip) };
            (resp, Rect::from_center_size(at.center(), vec2(19.0, 19.0)))
        };
        let ink = |resp: &egui::Response| if resp.hovered() { Color32::WHITE } else { col::TEXT };
        // The menu: what's mine to set here, then the rest.
        let (menu, ir) = icon(ui, &mut x, "menu", "");
        for dy in [-6.0, 0.0, 6.0] {
            p.line_segment([ir.center() + vec2(-8.0, dy), ir.center() + vec2(8.0, dy)], Stroke::new(2.0f32, ink(&menu)));
        }
        let (full, ir) = icon(ui, &mut x, "full", if fs { "Leave fullscreen (Esc)" } else { "Just the table, the whole screen (F11)" });
        crate::icons::fullscreen(&p, ir, ink(&full), fs);
        if full.clicked() || ui.ctx().input(|i| i.key_pressed(egui::Key::F11)) {
            self.poker.casino.fullscreen = !fs;
        }
        // (Two or four games at once: on the bar where there's room for it, and always in the menu.)
        let mut hangs = menu.rect;
        if r.width() > 760.0 && self.can_split() {
            let (split, ir) = icon(ui, &mut x, "split", "Two or four games at once");
            crate::casino::split::panes(&p, ir.shrink2(vec2(0.0, 2.0)), 4, false, if self.split.is_on() { col::GOLD2 } else { ink(&split) });
            hangs = split.rect;
            if split.clicked() {
                self.poker.casino.split_menu = !self.poker.casino.split_menu;
            }
        }
        // (The games' volume, under it: 0.13.4's Volume at poker tables.)
        let (sound, ir) = icon(ui, &mut x, "sound", "The table's sounds: cards, chips, your turn");
        if self.poker.casino.mute {
            crate::icons::speaker_off(&p, ir, ink(&sound));
        } else {
            crate::icons::speaker(&p, ir, ink(&sound));
        }
        self.games_volume_menu(&sound);
        // The hand log and the last hand.
        let (log, ir) = icon(ui, &mut x, "log", "Hand log and the last hand");
        crate::icons::clock(&p, ir, ink(&log));
        let mut log_toggled = false;
        let mut last = false;
        menus::under(&log, egui::RectAlign::BOTTOM_END, |ui| {
            if menus::switch(ui, menus::written, self.poker.log_open, "Hand log").on_hover_text("What's happened at the table, beside it").clicked() {
                log_toggled = true;
            }
            if menus::row_if(ui, !v.recent.is_empty(), crate::icons::play, "Last hand").on_hover_text("The whole hand just played, as it went").clicked() {
                last = true;
                ui.close();
            }
        });
        if log_toggled {
            self.poker.log_open = !self.poker.log_open;
        }
        if last && let Some(&h) = v.recent.last() {
            self.engine.poker(&s.key, ToServer::History { table: v.id, hand: h });
        }
        // Sitting: + Add chips (not at a tournament's table), and Sit out.
        x += 6.0;
        // (`gold`: + Add chips when I'm out of chips, as 0.13.28 has it.)
        let mut text_button = |ui: &mut egui::Ui, w: f32, label: &str, tip: &str, gold: bool| -> egui::Response {
            let at = Rect::from_min_size(pos2(x - 6.0 - w, r.top() + 9.0), vec2(w, 38.0));
            x -= w + 8.0;
            let resp = if gold { look::gold_button(ui, at, ("bar", label), label, 15.0) } else { look::dark_button(ui, at, ("bar", label), label, 15.0) };
            if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
        };
        // (In a hand only where the server keeps chips added then: `poker_top_up_anytime`.)
        let anytime = s.has(pyr_proto::control::POKER_TOP_UP_ANYTIME_FEATURE);
        let in_hand = v.hand.is_some() && mine.is_some_and(|x| x.in_hand);
        if mine.is_some() {
            // (Gold when I'm out of chips, as 0.13.28's.)
            let broke = mine.is_some_and(|x| x.stack == 0 && x.pending == 0 && !x.in_hand);
            if !tourney && (anytime || !in_hand) && text_button(ui, 118.0, "+ Add chips", "Top up your stack from your chips", broke).clicked() {
                self.poker.top_up = Some((v.id, 0));
            }
            // (The words on it are the sitting out's, on I'm back too: 0.13.28's, pointed at.)
            let tip = if tourney { "Folded for (and blinded) until you're back" } else { "Not dealt in until you're back" };
            let label = match (tourney, out) {
                (_, true) => "I'm back",
                (true, false) => "Away",
                (false, false) => "Sit out",
            };
            if text_button(ui, 90.0, label, tip, out).clicked() {
                self.engine.poker(&s.key, ToServer::SitOut { table: v.id, out: !out });
            }
        }
        x -= 6.0;
        // What's in the menu (0.13.28's, in its order).
        let v13 = s.has(pyr_proto::control::CASINO_013_FEATURE);
        let staff = s.poker.me.as_ref().is_some_and(|m| m.role.is_some()) || super::staff::prize_limit(s).is_some();
        let mut clicked: Option<&str> = None;
        let straddling = self.poker.straddle.contains(&(s.key.clone(), v.id));
        let auto_top_up = self.engine.auto_top_up();
        let can_straddle = s.has(pyr_proto::control::POKER_STRADDLE_FEATURE);
        let hide_title_here = s.has(pyr_proto::control::HIDE_TITLE_FEATURE);
        let title_hidden = s.poker.me.as_ref().is_some_and(|m| m.hide_title);
        menus::under(&menu, egui::RectAlign::BOTTOM_END, |ui| {
            // (Those that are on or off stay up as they're pressed: there may be another to see to.)
            let mut any = false;
            // Auto top-up and Straddle (0.13.22, 0.13.4), where the server has them.
            if mine.is_some() && !tourney && anytime {
                if menus::switch(ui, menus::again, auto_top_up, "Auto top-up")
                    .on_hover_text("Keep your stack at the table's most: chips go on from yours whenever it's lower (after the hand, if you're in one), and you're bought back in if it's gone.")
                    .clicked()
                {
                    clicked = Some("auto top-up");
                }
                any = true;
            }
            if mine.is_some() && !tourney && can_straddle {
                if menus::switch(ui, menus::twice, straddling, "Straddle")
                    .on_hover_text("When you're under the gun (three or more at the table), put in twice the big blind before the cards and act last before the flop.")
                    .clicked()
                {
                    clicked = Some("straddle");
                }
                any = true;
            }
            if mine.is_some() && v13 {
                let auto = self.engine.auto_muck();
                if menus::switch(ui, menus::card_down, auto, "Auto-muck")
                    .on_hover_text("A hand of yours that can't win goes in face down at a showdown (you can still show it after).")
                    .clicked()
                {
                    clicked = Some("muck");
                }
                any = true;
            }
            // (0.13.6: staff may keep their title off their seat.)
            if staff && hide_title_here {
                if menus::switch(ui, crate::icons::crown, !title_hidden, "Show my title")
                    .on_hover_text("Your title (Game Master, Ambassador) on your seat for everyone to see; off, you look like anyone else at the tables.")
                    .clicked()
                {
                    clicked = Some("title");
                }
                any = true;
            }
            if any {
                menus::line(ui);
            }
            if staff && !tourney && v.prize.is_none() && menus::row(ui, crate::icons::gift, "Drop a prize box").on_hover_text("Whoever wins the next hand opens it").clicked() {
                clicked = Some("prize");
                ui.close();
            }
            let (stream_label, stream_tip) = if streamer {
                ("Streamer mode (on)…", "Your cards stay face down until you peek. Click for the table's layout on a stream.")
            } else {
                ("Streamer mode…", "For when you're live: set it up")
            };
            if menus::row(ui, menus::on_camera, stream_label).on_hover_text(stream_tip).clicked() {
                clicked = Some("stream");
                ui.close();
            }
            if self.can_split() && menus::row(ui, menus::four, "Split…").on_hover_text("Two or four games at once, side by side").clicked() {
                clicked = Some("split");
                ui.close();
            }
            if menus::row(ui, menus::letters, "Size…").on_hover_text("Bigger or smaller: the table, the cards and everything else in the casino").clicked() {
                clicked = Some("size");
                ui.close();
            }
            if menus::row(ui, crate::icons::keyboard, "Keys…").on_hover_text("Fold, call, raise and the rest on keys of your own").clicked() {
                clicked = Some("keys");
                ui.close();
            }
            let leave = mine.is_some() && !tourney;
            if leave || (owner && !tourney) {
                menus::line(ui);
            }
            if leave && menus::red(ui, crate::icons::leave, "Leave seat").on_hover_text("Stand up: your chips go back to you (after the hand, if you're in one)").clicked() {
                clicked = Some("leave");
                ui.close();
            }
            // (0.13.24: for everyone at once, a hand being played called off.)
            if owner && !tourney && menus::red(ui, crate::icons::trash, "Close this table…").on_hover_text("Close it for everyone: the chips at it go back to whoever had them").clicked() {
                clicked = Some("close");
                ui.close();
            }
        });
        self.size_menu(ui.ctx(), menu.rect);
        self.split_menu(ui.ctx(), hangs);
        match clicked {
            Some("muck") => self.engine.set_auto_muck(!self.engine.auto_muck()),
            Some("prize") => {
                self.poker.prize_for = Some(v.id);
                self.engine.poker(&s.key, ToServer::Staff);
            }
            Some("stream") => self.poker.casino.stream_menu = if self.poker.casino.stream_menu.is_some() { None } else { Some(menu.rect) },
            Some("size") => self.poker.casino.size_menu = true,
            Some("split") => self.poker.casino.split_menu = true,
            Some("keys") => self.ui.dialog = Some(crate::app::Dialog::CasinoKeys(crate::casino::keys::KeysWindow::new(Some(crate::casino::keys::Section::Poker)))),
            Some("leave") => self.engine.poker(&s.key, ToServer::Stand { table: v.id }),
            Some("auto top-up") => {
                self.engine.set_auto_top_up(!auto_top_up);
                self.poker.auto_topped = None;
                self.casino_says(crate::casino::news::of_top_up(!auto_top_up));
            }
            Some("straddle") => {
                let key = (s.key.clone(), v.id);
                if straddling {
                    self.poker.straddle.remove(&key);
                } else {
                    self.poker.straddle.insert(key);
                }
                self.engine.poker(&s.key, ToServer::Straddle { table: v.id, on: !straddling });
            }
            Some("close") => self.poker.close_ask = Some(v.id),
            Some("title") => {
                self.engine.poker(&s.key, ToServer::HideTitle { hide: !title_hidden });
                self.casino_says(crate::casino::news::News::new(crate::casino::news::Kind::Note, "Your title", if title_hidden { "It shows at the tables again" } else { "It's hidden at the tables" }));
            }
            _ => {}
        }
        // The table's name and what it is, in the words there's room for before the buttons. (They were cut off there: "No Limit Hold'em 10/20 · hand".)
        let (name_g, sub_g) = titled(&p, &v.name, &sub, x - 4.0 - (left_end + 16.0));
        let words = p.with_clip_rect(Rect::from_min_max(pos2(left_end + 8.0, r.top()), pos2(x - 4.0, r.bottom())).intersect(p.clip_rect()));
        let name_at = pos2(left_end + 16.0, r.center().y - 10.0 - name_g.size().y / 2.0);
        let sub_at = pos2(left_end + 16.0, r.center().y + 11.5 - sub_g.size().y / 2.0);
        let words_end = (left_end + 16.0 + name_g.size().x.max(sub_g.size().x)).min(x - 4.0) + 16.0;
        words.galley(name_at, name_g, theme::TEXT());
        words.galley(sub_at, sub_g, theme::MUTED());
        // The shuffle checks.
        let (fair, problems) = checks_summary(t);
        let (label, col, tip) = if let Some((h, why)) = problems.last() {
            ("⚠ Shuffle check failed".to_string(), theme::LIVE(), format!("Hand #{h}: {why}. Your Pyr checks every shuffle it's dealt into; this one didn't add up."))
        } else if fair > 0 {
            (
                format!("✓ {fair} shuffle{} checked", if fair == 1 { "" } else { "s" }),
                theme::ONLINE(),
                "Your Pyr added its own random seed to every hand you were dealt, and after each hand checked the dealer's seed against the fingerprint it showed before dealing. Every card matched: nobody could pick the cards, the server included.".to_string(),
            )
        } else {
            ("Shuffles are checked".to_string(), theme::MUTED(), "Sit down: your Pyr adds to each shuffle and checks it when the hand is over.".to_string())
        };
        // Between the table's name and the buttons: in full if it fits, else just the count.
        let full_w = label.chars().count() as f32 * 8.4;
        let label = if x - 14.0 - full_w > words_end {
            label
        } else if fair > 0 && problems.is_empty() {
            format!("✓ {fair}")
        } else if !problems.is_empty() {
            "⚠".to_string()
        } else {
            String::new()
        };
        if !label.is_empty() && x - 14.0 - label.chars().count() as f32 * 8.4 > words_end {
            let at = pos2((r.center().x).min(x - 14.0 - label.chars().count() as f32 * 4.2).max(words_end + label.chars().count() as f32 * 4.2), r.center().y);
            let tr = p.text(at, Align2::CENTER_CENTER, label, theme::bold_font(14.5), col);
            ui.interact(tr.expand(4.0), ui.id().with("checks"), Sense::hover()).on_hover_text(tip);
        }
    }

    fn board_and_pot(&self, p: &egui::Painter, lay: &Layout, t: &TableLive) {
        let v = &t.view;
        let four = self.poker.four_color;
        // Big enough to read from across a room, or with tired eyes (0.13.28's: a bigger share of
        // the table, and up to 150 across).
        let cw = board_card(lay);
        let ch = cw * 1.4;
        let gap = cw * 0.14;
        let total = 5.0 * cw + 4.0 * gap;
        let left = lay.c.x - total / 2.0;
        let y = lay.c.y - ch * 0.42;
        // Empty places for the five.
        for i in 0..5 {
            let r = Rect::from_min_size(pos2(left + i as f32 * (cw + gap), y), vec2(cw, ch));
            p.rect_stroke(r, theme::r(6), Stroke::new(1.0f32, Color32::from_white_alpha(22)), StrokeKind::Inside);
        }
        // When each board card came (for the flip).
        let mut came: Vec<Instant> = Vec::new();
        for (at, e) in &t.events {
            if let Event::Street { cards, .. } = e {
                for k in 0..cards.len() {
                    came.push(*at + CARD_APART * k as u32);
                }
            }
        }
        // The winning five, to light up at the end.
        let best = winning_hand(t).map_or(&[][..], |x| x.2);
        for (i, c) in v.board.iter().enumerate() {
            let r = Rect::from_min_size(pos2(left + i as f32 * (cw + gap), y), vec2(cw, ch));
            let since = came.get(i).map(|at| Instant::now().saturating_duration_since(*at).as_secs_f32());
            let k = since.map_or(1.0, |s| s / CARD_TURNS);
            // (Its face shows from half way over. One that was there when I came isn't news.)
            if let Some(s) = since {
                cards::lands(p, r, *c, s - CARD_TURNS / 2.0);
            }
            flip(p, r, *c, k, four, !best.is_empty() && !best.contains(c), "", (1.0, 1.0));
        }
        // A prize box, for this hand's winner.
        if let Some(prize) = &v.prize {
            super::staff::paint_prize(p, lay.pot() + vec2(-220.0, -14.0) * lay.k, prize, p.ctx().input(|i| i.time) as f32);
        }
        // The pot: chips and how much (with side pots once there's more than one).
        let in_front: u64 = v.seats.iter().flatten().map(|s| s.bet).sum();
        let middle = v.pot.saturating_sub(in_front);
        if middle > 0 && t.ended_at.is_none() {
            let (at, k) = (lay.pot(), lay.w);
            // (The chips, and what they come to beside them, the two of them in the middle.)
            let r = 12.5 * k;
            let words = p.layout_no_wrap(format!("Pot {}", chips_text(v.pot)), theme::bold_font(19.0 * k), Color32::from_rgb(0xff, 0xe2, 0x9a));
            let (heap, tag) = (cards::pile_width(middle, r, 4), words.size().x + 30.0 * k);
            let left = at.x - (heap + 9.0 * k + tag) / 2.0;
            cards::pile(p, pos2(left + heap / 2.0, at.y + 13.0 * k), middle, r, 4, "");
            let label = Rect::from_min_size(pos2(left + heap + 9.0 * k, at.y - 18.0 * k), vec2(tag, 36.0 * k));
            p.rect_filled(label, theme::r((18.0 * k) as u8), Color32::from_black_alpha(150));
            p.galley(label.center() - words.size() / 2.0, words, Color32::WHITE);
        }
    }

    /// The hand that's just over, where it ended before the river and nobody's asked for its rabbit yet: the button's on the cloth.
    fn rabbit_to_hunt(&self, s: &ServerView, t: &TableLive) -> Option<u64> {
        let hand = t.events.iter().find_map(|(_, e)| if let Event::HandStarted { number, .. } = e { Some(*number) } else { None })?;
        let over = t.events.iter().any(|(_, e)| matches!(e, Event::HandEnded { .. }));
        let dealt: usize = t.events.iter().map(|(_, e)| if let Event::Street { cards, .. } = e { cards.len() } else { 0 }).sum();
        let hunted = t.rabbit.as_ref().is_some_and(|rb| rb.hand == hand || rb.at.elapsed().as_secs_f32() < RABBIT_GONE) || self.poker.rabbit_asked == Some((t.view.id, hand));
        (over && dealt < 5 && !hunted && s.has(pyr_proto::control::POKER_RABBIT_FEATURE)).then_some(hand)
    }

    /// The rabbit (0.13.4), as 0.13.28 has it: after a hand over before the river, "Rabbit" in
    /// the middle for everyone at the table; once someone asks, the board the hand would have
    /// had turns over card by card (light blue: never dealt), "Rabbit hunted by {who}" over it,
    /// and when the next hand starts it waits small in a panel, gone 13 s after it came.
    fn rabbit(&mut self, ui: &mut egui::Ui, s: &ServerView, t: &TableLive, lay: &Layout) {
        let v = &t.view;
        let p = ui.painter().clone();
        let k = lay.k;
        let four = self.poker.four_color;
        // (The board's places, as `board_and_pot` has them.)
        let cw = board_card(lay);
        let ch = cw * 1.4;
        let gap = cw * 0.14;
        let left = lay.c.x - (5.0 * cw + 4.0 * gap) / 2.0;
        let y = lay.c.y - ch * 0.42;
        let slot = |i: usize| Rect::from_min_size(pos2(left + i as f32 * (cw + gap), y), vec2(cw, ch));
        let blue = Color32::from_rgb(0x8f, 0xcd, 0xff);
        if let Some(rb) = &t.rabbit {
            let age = rb.at.elapsed().as_secs_f32();
            if age < RABBIT_GONE {
                ui.ctx().request_repaint();
                let next = t.events.iter().any(|(_, e)| matches!(e, Event::HandStarted { number, .. } if *number > rb.hand));
                if !next {
                    // Over the board: each card turned over in its turn (0.45 s apart, 0.36 s each).
                    p.text(pos2(lay.c.x, y - 19.0 * k), Align2::CENTER_CENTER, format!("Rabbit hunted by {}", rb.by), theme::bold_font(15.0 * k), blue);
                    for (i, c) in rb.board.iter().enumerate().take(5) {
                        if i < rb.had {
                            cards::face(&p, slot(i), *c, four, false);
                        } else {
                            let m = (i - rb.had) as f32;
                            rabbit_card(&p, slot(i), *c, (age - 0.18 - 0.45 * m) / 0.36, four);
                        }
                    }
                } else {
                    // Small, in a panel in the middle, a moment into the next hand; fading out
                    // over its last second (0.13.28's, measured at 1280×800 and 1600×1000: the
                    // board's cards 0.7 the size, plain, 6 apart, 12 in, 26 for the words over
                    // them, 14 under, those not scaled; the words 12.5 at any size).
                    let a = (RABBIT_GONE - age).clamp(0.0, 1.0);
                    let p = {
                        let mut p = p.clone();
                        p.set_opacity(a);
                        p
                    };
                    let (sw, sg, pad) = (cw * 0.7, 6.0, 12.0);
                    let (head, foot) = (26.0, 14.0);
                    let size = vec2(5.0 * sw + 4.0 * sg + 2.0 * pad, head + sw * 1.4 + foot);
                    let panel = Rect::from_center_size(pos2(lay.c.x, y + ch / 2.0), size);
                    look::shadow(&p, panel, 12.0, 0.7);
                    look::panel(&p, panel, 12.0, blue, 0.35);
                    p.text(pos2(lay.c.x, panel.top() + 12.0), Align2::CENTER_CENTER, format!("Rabbit hunted by {}", rb.by), theme::bold_font(12.5), blue);
                    for (i, c) in rb.board.iter().enumerate().take(5) {
                        let r = Rect::from_min_size(pos2(panel.left() + pad + i as f32 * (sw + sg), panel.top() + head), vec2(sw, sw * 1.4));
                        cards::face(&p, r, *c, four, false);
                    }
                }
                return;
            }
        }
        // "Rabbit": the hand just over ended before the river (and nobody's asked yet).
        let Some(hand) = self.rabbit_to_hunt(s, t) else { return };
        let r = rabbit_at(lay, v.my_seat.and_then(|me| v.seats[me].as_ref().filter(|x| x.in_hand && !x.cards.is_empty()).map(|x| my_cards(lay, me, x.cards.len()))));
        let resp = ui.interact(r, ui.id().with(("rabbit", hand)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        look::enamel(&p, &resp, r, 19.0 * k, Color32::from_rgb(0x2b, 0x5e, 0xa8));
        look::on_enamel(&p, r.center() + vec2(0.0, 0.5 * k), "Rabbit hunt", 15.0 * k, Color32::WHITE);
        if resp.on_hover_text("See the cards that would have come").clicked() {
            self.poker.rabbit_asked = Some((v.id, hand));
            self.engine.poker(&s.key, ToServer::Rabbit { table: v.id, hand });
        }
    }

    fn seat(&mut self, ui: &mut egui::Ui, s: &ServerView, t: &TableLive, lay: &Layout, i: usize) {
        let v = &t.view;
        let p = ui.painter().clone();
        let at = lay.seat(i);
        // (Everything here at the table's size, but for what's to be read.)
        let (k, w) = (lay.k, lay.w);
        let Some(seat) = &v.seats[i] else {
            // An empty seat: sit here, or (whoever made the table) a bot.
            let r = Rect::from_center_size(at, vec2(64.0, 64.0) * k);
            let resp = ui.interact(r, ui.id().with(("empty", i)), Sense::click());
            let col = if resp.hovered() && v.tourney.is_none() { theme::TEXT() } else { theme::DIM() };
            p.circle_filled(at, 30.0 * k, Color32::from_black_alpha(80));
            dashed_circle(&p, at, 30.0 * k, Stroke::new(1.5f32, col));
            if v.tourney.is_some() {
                // A tournament seats people itself.
                return;
            }
            if v.my_seat.is_none() {
                p.text(at, Align2::CENTER_CENTER, "Sit", theme::bold_font(14.0 * k), col);
                if resp.on_hover_text("Sit here").clicked() {
                    let chips = (v.rules.big_blind * 100).clamp(v.rules.big_blind.saturating_mul(v.buy_in.min_bb), v.rules.big_blind.saturating_mul(v.buy_in.max_bb));
                    self.poker.buy_in = Some((v.id, i, chips));
                }
            } else {
                crate::icons::plus(&p, Rect::from_center_size(at, vec2(16.0, 16.0) * k), col, 1.6);
                let mine = s.me.as_ref().is_some_and(|m| m.user_id == v.owner);
                let resp = resp.on_hover_text(if mine { "Add a bot here" } else { "An empty seat" });
                // Which bot (0.13.4): the Which bot? window, as at a new table.
                if mine && resp.clicked() {
                    self.poker.seat_picker = Some((v.id, super::newtable::Picker { seat: i, level: Level::Regular }));
                }
            }
            return;
        };
        let out = seat.folded || seat.sitting_out || (!seat.in_hand && v.hand.is_some());
        let fade: f32 = if out { 0.45 } else { 1.0 };
        // (0.16.29) Whoever they're playing as, rising out of the ring; their own picture, or a bot's, while there's nobody else.
        let who = super::cast::seated(seat);
        // (Big enough to see who's who across the table; somebody rising out of it a little bigger, its foot where it was.)
        let (at, r0) = if who.is_some() { (at - vec2(0.0, 5.0 * k), 49.0 * k) } else { (at, 44.0 * k) };
        // Which way the middle is (cards and bets go that way).
        let side = cards_side(lay, i);
        // The clock round whoever's turn it is, and a glow.
        let turn = v.to_act == Some(i);
        if turn {
            crate::casino::shed_round(&p, at, r0 + 5.0 * k, 26.0 * k, theme::GLOW().gamma_multiply(0.42));
        }
        // The picture: theirs (friends' real faces), or a bot's.
        p.circle_filled(at + vec2(0.0, 3.0 * k), r0 + 4.0 * k, Color32::from_black_alpha(120));
        let ring = frame_color(&seat.frame).unwrap_or(Color32::from_rgb(0x2a, 0x26, 0x2c));
        let mood = self.mood(ui.ctx(), t, i, out, turn);
        let ring = match seat.bot {
            Some(Level::Genius) if who.is_some() => super::cast::SHARK,
            _ if who.is_some() && frame_color(&seat.frame).is_none() => Color32::from_rgb(0x6a, 0x54, 0x46),
            _ => ring,
        };
        p.circle_filled(at, r0 + 1.0 * k, Color32::from_rgb(0x12, 0x0d, 0x0e));
        let now = ui.input(|i| i.time) as f32 + i as f32 * 1.9;
        // (0.16.32) As themselves, with a fire or a light they've picked: it's theirs all the same.
        if who.is_none() && !out {
            if mood.all_in > 0.0 && !seat.fire.is_empty() {
                super::looks::flames(&p, at, r0, now, i as u32, mood.all_in, mood.fire);
            }
            let light = mood.won.map_or(0.0, |t| super::cast::winning(t).0);
            if light > 0.0 && !seat.light.is_empty() {
                super::looks::shone(&p, at, r0, now, light, mood.light);
            }
        }
        super::looks::ring(&p, at, r0 + 4.5 * k, 5.0 * k, if seat.bot.is_some() { "" } else { &seat.frame }, ring.gamma_multiply(fade.max(0.6)), now);
        // (Their clock, behind them as everything of their seat's is.)
        let left = t.clock.filter(|c| c.0 == i && turn).map(|(_, deadline, total, _)| deadline.saturating_duration_since(Instant::now()).as_secs_f32() / total.as_secs_f32().max(0.01));
        let mood = super::cast::Mood { clock: left.map(|l| (l.clamp(0.0, 1.0), clock_color(l))), ..mood };
        let who = who.filter(|a| super::cast::person(&p, a, at, r0, &mood, i as u32));
        let mut lettered = false;
        if who.is_none() {
            match seat.bot {
                Some(level) => bot_face(&p, at, r0, &seat.name, level),
                None => {
                    let face = self.face(ui.ctx(), s, &seat.player);
                    lettered = face.is_none();
                    crate::app::avatar(&p, at, r0, &seat.player, &seat.name, false, theme::SIDE(), face);
                }
            }
            if out {
                p.circle_filled(at, r0, Color32::from_black_alpha(140));
            }
            // (What they've won lights the ring round their picture: under the badges and the name. It was drawn with the winnings, last of all, and went through the
            // top of both. Somebody who's playing as one of the characters has theirs lit behind them: cast.rs.)
            let lit = won_gold(t, i);
            if lit > 0.0 {
                p.circle_stroke(at, r0 + 2.0, Stroke::new(3.0f32, WON.gamma_multiply(lit)));
            }
        }
        // How far over the ring their head is: what's said over the picture goes over that.
        let over = if who.is_some() { 0.42 * r0 } else { 0.0 };
        // A staff title's emblem over the picture (0.13.4/0.13.6).
        if let Some(b) = seat.badge.filter(|_| who.is_none()) {
            super::emblem::paint(&p, at, k, b);
        }
        if let Some((cs, deadline, total, _)) = t.clock
            && cs == i
            && turn
        {
            let left = deadline.saturating_duration_since(Instant::now()).as_secs_f32();
            let frac = (left / total.as_secs_f32()).clamp(0.0, 1.0);
            let col = clock_color(frac);
            if who.is_none() {
                p.circle_stroke(at, r0 + 3.0 * k, Stroke::new(5.0 * k, Color32::from_black_alpha(160)));
                arc(&p, at, r0 + 3.0 * k, frac, Stroke::new(5.0 * k, col));
            }
            // The last ten seconds, counted down big on their picture (somebody's face is left alone: beside it, by their head);
            // and the time bank, named above it.
            if left < 10.0 || t.in_bank {
                let pulse = 0.85 + 0.15 * (left.fract() * std::f32::consts::TAU).cos();
                let (c, r, size) = if who.is_some() { (at + vec2(-side * r0 * 0.98, -r0 * 0.74), 17.0 * w, 21.0 * w) } else { (at, r0 - 4.0 * k, 34.0 * k) };
                // (Nor over a letter, where that's all their picture is: a red 1 on a B was neither.)
                p.circle_filled(c, r, Color32::from_black_alpha(if who.is_some() || lettered { 238 } else { 170 }));
                if who.is_some() {
                    p.circle_stroke(c, r, Stroke::new(2.0 * k, col));
                }
                crate::casino::scaled(&p, c, pulse.max(0.9), |p| p.text(c, Align2::CENTER_CENTER, format!("{}", left.ceil() as u64), theme::bold_font(size), col));
            }
            if t.in_bank {
                let r = under_the_bar(lay, Rect::from_center_size(at + vec2(0.0, -r0 - over - 4.0 * k - 12.0 * w), vec2(104.0, 24.0) * w));
                p.rect_filled(r, theme::r(12), Color32::from_rgb(0x2a, 0x5a, 0xc8));
                p.text(r.center(), Align2::CENTER_CENTER, "TIME BANK", theme::bold_font(12.5 * w), Color32::WHITE);
            }
        } else if turn && who.is_none() {
            p.circle_stroke(at, r0 + 3.0 * k, Stroke::new(2.5 * k, theme::GLOW()));
        }
        // Their cards: face down beside the picture, or shown over it at the showdown (over the
        // badges on the picture too, as 0.13.28's: those come after them).
        let theirs = seat.in_hand && !seat.folded && Some(i) != v.my_seat;
        let shown = !seat.cards.is_empty();
        let their_cards = |p: &egui::Painter| {
            let n = v.rules.hole_cards();
            let dealt = deal_progress(t, i);
            let (cw, spread) = if shown { shown_card(n) } else { (32.0, 32.0 * 0.42) };
            let (cw, spread) = (cw * k, spread * k);
            let ch = cw * 1.4;
            // (Somebody's face isn't for covering: what they show is beside them.)
            let base = match (shown, who.is_some()) {
                (true, true) => shown_at(lay, i, side).center(),
                (true, false) => at + vec2(0.0, -14.0 * k),
                // (Omaha's four begin where two do, over no more of a face.)
                (false, had) => at + vec2(side * (r0 + if had { 9.0 } else { 6.0 } * k + (n as f32 - 2.0) * spread / 2.0), if had { -4.0 } else { -10.0 } * k),
            };
            for c in 0..n {
                let off = (c as f32 - (n as f32 - 1.0) / 2.0) * spread;
                let target = Rect::from_center_size(base + vec2(off, if shown { 0.0 } else { (c as f32 - (n as f32 - 1.0) / 2.0).abs() * 2.0 * k }), vec2(cw, ch));
                let prog = dealt.get(c).copied().unwrap_or(1.0);
                if prog <= 0.0 {
                    continue;
                }
                let r = target.translate((lay.deck() - target.center()) * (1.0 - ease(prog)));
                match seat.cards.get(c) {
                    Some(card) => flip(p, r, *card, shown_progress(t, i), self.poker.four_color, false, &seat.card_back, (spread / cw, if c + 1 < n { spread / cw } else { 1.0 })),
                    None => cards::back(p, r, &seat.card_back),
                }
            }
        };
        if theirs && !shown {
            their_cards(&p);
        }
        // Name and chips on a plate under the picture.
        let plate = plate_at(lay, at, r0);
        let round = 14.0 * w;
        look::shadow(&p, plate, round, 0.55);
        look::fill(&p, plate, round, 1, |_, y| mix(look::TOP, look::FOOT, y).gamma_multiply(0.97));
        look::gold_rim(&p, plate, round, if turn { 2.0 } else { 1.25 }, if turn { 1.0 } else { 0.0 });
        let name: String = seat.name.chars().take(15).collect();
        // (All of it, on the plate.)
        let name = crate::casino::lobby::fitted(&p, &name, theme::bold_font(16.5 * w), Color32::from_rgb(0xf6, 0xf0, 0xe6).gamma_multiply(fade.max(0.7)), plate.width() - 16.0 * w, 1);
        p.galley(plate.center() + vec2(0.0, -10.0 * w) - name.size() / 2.0, name, Color32::WHITE);
        // (What they've just won joins it once its chips have flown there: the number had gone up before the pot had moved.)
        let won: Vec<(f32, u64)> = if t.theirs(i) {
            t.events.iter().filter_map(|(at, e)| if let Event::Won { seats, amounts, .. } = e { Some((ago(*at), seats.iter().zip(amounts).filter(|x| *x.0 == i).map(|x| *x.1).sum())) } else { None }).collect()
        } else {
            Vec::new()
        };
        let has = stack_shown(seat.stack, &won);
        let (stack, stack_col) = if seat.sitting_out {
            ("Sitting out".to_string(), theme::MUTED())
        } else if seat.all_in && has == 0 {
            ("ALL IN".to_string(), Color32::from_rgb(0xff, 0x7a, 0x4a))
        } else {
            (chips_text(has), Color32::from_rgb(0xff, 0xd2, 0x5e))
        };
        let line = plate.center() + vec2(0.0, 12.0 * w);
        if let Some((_, share)) = self.poker.shares_now.iter().find(|x| x.0 == i) {
            // (All in, the cards up: how often they'd win it from here, going to what the next card makes of it.)
            let share = share_shown(ui, v, i, *share);
            let a = p.layout_no_wrap(stack, theme::bold_font(17.0 * w), stack_col);
            let b = p.layout_no_wrap(in_a_hundred(share), theme::bold_font(17.0 * w), heat(share, 1.0 / self.poker.shares_now.len() as f32));
            let left = line.x - (a.size().x + 9.0 * w + b.size().x) / 2.0;
            let at = left + a.size().x + 9.0 * w;
            p.galley(pos2(left, line.y - a.size().y / 2.0), a, Color32::WHITE);
            p.galley(pos2(at, line.y - b.size().y / 2.0), b, Color32::WHITE);
        } else {
            p.text(line, Align2::CENTER_CENTER, stack, theme::bold_font(17.0 * w), stack_col.gamma_multiply(fade.max(0.7)));
        }
        // Chips added in this hand, waiting (0.13.22): small and green at the plate's right; what
        // they are when pointed at (0.13.28's words).
        // (Not beside how often they'd win it: the two were over each other.)
        if seat.pending > 0 && !self.poker.shares_now.iter().any(|x| x.0 == i) {
            let r = p.text(pos2(plate.right() - 7.0 * w, plate.center().y + 12.0 * w), Align2::RIGHT_CENTER, format!("+{}", chips_text(seat.pending)), theme::bold_font(12.5 * w), Color32::from_rgb(0x5f, 0xd3, 0x7e));
            ui.interact(r, ui.id().with(("pending", i)), Sense::hover()).on_hover_text("Chips on their way: they join the stack when this hand is over.");
        }
        // Level, on the picture's edge; and for bots, how good they are. (Not while their cards
        // are shown over the picture, as 0.13.28.)
        // (Somebody's are by their shoulder, on the side their cards aren't, clear of their hat.)
        let lv = if who.is_some() { at + vec2(-side * r0 * 0.96, r0 * 0.36) } else { at + vec2(-r0 * 0.8, -r0 * 0.6) };
        let badges = who.is_some() || !(theirs && shown);
        if badges {
            p.circle_filled(lv, 13.0 * k, Color32::from_rgb(0x16, 0x10, 0x12));
            // (Its ring in the colour of their tier, as 0.13.28's: bronze for Ember, silver for
            // Flame, gold for Blaze...)
            let ring = crate::casino::levels::tier_color(pyr_poker::levels::tier(seat.level));
            look::ring(&p, lv, 14.5 * k, 2.25 * k, ring.gamma_multiply(fade.max(0.6)));
            p.text(lv, Align2::CENTER_CENTER, seat.level.to_string(), theme::bold_font(if seat.level > 99 { 11.0 } else { 13.0 } * k), Color32::WHITE.gamma_multiply(fade.max(0.6)));
        }
        if let Some(mmr) = seat.mmr.filter(|_| badges) {
            let tier = pyr_poker::rating::Tier::of(mmr as f64);
            let at_r = if who.is_some() { at + vec2(-side * r0 * 1.10, -r0 * 0.14) } else { at + vec2(r0 * 0.8, -r0 * 0.6) };
            super::rank::emblem(&p, at_r, 11.0 * k, tier);
            let tip = ui.interact(Rect::from_center_size(at_r, vec2(24.0, 24.0) * k), ui.id().with(("mmr", i)), Sense::hover());
            tip.on_hover_text(format!("{} · {} MMR", tier.name(), chips_text(mmr as u64)));
        }
        if theirs && shown {
            their_cards(&p);
        }
        // (What they showed is said in the same place: `shown_hands`.)
        let said = said_of(t, i, Instant::now()).is_some();
        if let Some(b) = seat.badge.filter(|_| !said) {
            super::emblem::label(&p, plate.center_top() + vec2(0.0, -1.0 * w), w, b);
        }
        if let Some(level) = seat.bot.filter(|_| !said) {
            let (label, col) = level_tag(level);
            let words = p.layout_no_wrap(label.to_string(), theme::bold_font(11.0 * w), Color32::WHITE.gamma_multiply(fade.max(0.6)));
            let tag = Rect::from_center_size(plate.center_top() + vec2(0.0, -2.0 * w), words.size() + vec2(16.0, 4.0) * w);
            let col = col.gamma_multiply(fade.max(0.6));
            look::fill(&p, tag, tag.height() / 2.0, 1, |_, y| mix(mix(col, Color32::WHITE, 0.16), mix(col, Color32::BLACK, 0.18), y));
            p.galley(tag.center() - words.size() / 2.0, words, Color32::WHITE);
        }
        // Bounty Poker: the price on their head, on a pill at the plate's foot (0.13.6).
        if let Some(tv) = v.tourney.and_then(|tid| s.poker.tourney.get(&tid)).filter(|tv| tv.rules.bounty.is_some())
            && let Some(e) = tv.entrants.iter().find(|e| e.uid == seat.player && e.place.is_none())
        {
            super::bounty::bounty_pill(&p, plate.center_bottom(), e.bounty, w, 1.0);
        }
        // Their bet in front of them.
        if seat.bet > 0 {
            let b = bet_at(lay, i, who.is_some());
            // (The chips, and how much beside them: never one over the other, however many stacks there are.)
            let r = 11.0 * w;
            let words = p.layout_no_wrap(chips_short(seat.bet), theme::bold_font(16.0 * w), Color32::from_rgb(0xff, 0xe9, 0xb0));
            // (Two stacks of them at a full table, where there's no room for more between one person's bet and the next.)
            let most = if lay.n > 6 { 2 } else { 4 };
            let (heap, tag) = (cards::pile_width(seat.bet, r, most), words.size().x + 18.0 * w);
            let left = b.x - (heap + 6.0 * w + tag) / 2.0;
            cards::pile(&p, pos2(left + heap / 2.0, b.y + 11.0 * w), seat.bet, r, most, "");
            let lr = Rect::from_min_size(pos2(left + heap + 6.0 * w, b.y - 13.0 * w), vec2(tag, 26.0 * w));
            p.rect_filled(lr, theme::r((13.0 * w) as u8), Color32::from_black_alpha(140));
            p.galley(lr.center() - words.size() / 2.0, words, Color32::WHITE);
        }
        // What they just did.
        if let Some((text, col, age)) = last_action(t, i)
            && age < 2.2
        {
            let alpha = done_still(age, won_since(t, i, age));
            let pop = 0.85 + 0.15 * ease(age * 6.0);
            let r = under_the_bar(lay, Rect::from_center_size(at + vec2(0.0, -r0 - over - (4.0 + 6.0 * ease(age * 4.0)) * k - 12.0 * w), vec2(16.0 + 7.8 * text.len() as f32, 24.0) * pop * w));
            p.rect_filled(r.translate(vec2(0.0, 2.0)), theme::r(12), Color32::from_black_alpha((100.0 * alpha) as u8));
            p.rect_filled(r, theme::r(12), col.gamma_multiply(alpha));
            p.text(r.center(), Align2::CENTER_CENTER, text, theme::bold_font(12.5 * w), Color32::WHITE.gamma_multiply(alpha));
        }
        // Somebody's down for a bot's seat (0.16.31): who, over it, till they're in it.
        if let Some((_, name)) = &seat.coming {
            let g = p.layout_no_wrap(format!("{} sits here next", name.chars().take(15).collect::<String>()), theme::bold_font(12.5 * w), look::INK);
            let r = Rect::from_center_size(at + vec2(0.0, -r0 * 0.15), g.size() + vec2(18.0, 8.0) * w);
            p.rect_filled(r, theme::r(12), col::GOLD2);
            p.galley(r.center() - g.size() / 2.0, g, look::INK);
        }
        // Click a person: their profile card (as anywhere in Pyr).
        let hit = ui.interact(Rect::from_min_max(at - vec2(r0, r0 + over), at + vec2(r0, r0)), ui.id().with(("seat", i)), Sense::click());
        let playing = who.map(|a| format!("Playing as {}. {}\nClick to look at them\n", a.name, a.line)).unwrap_or_default();
        let hit = if seat.bot.is_some() {
            let up = if v.my_seat.is_none() && v.tourney.is_none() && seat.coming.is_none() && s.has(pyr_proto::control::POKER_BOT_SEATS_FEATURE) { "\nIt gets up for you: right-click to take its seat" } else { "" };
            hit.on_hover_text(format!("{playing}{} bot · plays fair: it sees only its own cards\nRight-click: its hands and history{up}", seat.bot.map(|l| l.name()).unwrap_or("")))
        } else {
            hit.on_hover_text(format!("{playing}Right-click: their hands and history"))
        };
        if let Some(a) = who.filter(|_| hit.clicked()) {
            self.poker.cast.one = Some(super::cast::One::new(a, Some(seat.name.clone())));
        }
        // Right-click anyone (a bot too): hands played, won, and their last hands.
        if hit.secondary_clicked() {
            self.engine.poker(&s.key, ToServer::Player { table: v.id, seat: i });
            // (It says what they've won, and how: with everybody all in it comes once the board's down, and opened by itself then, out of nowhere.)
            if s.poker.held.get(&v.id).is_some_and(|q| !q.is_empty()) {
                let news = crate::casino::news::News::new(crate::casino::news::Kind::Said, "Everyone's all in", "Their hands and history come once the board is down");
                self.poker.news.tell(news, Duration::ZERO);
            }
        }
    }

    /// How whoever's in a seat is doing, each of it coming and going softly (0.16.29).
    fn mood(&self, ctx: &egui::Context, t: &TableLive, i: usize, out: bool, turn: bool) -> super::cast::Mood {
        let v = &t.view;
        let seat = v.seats[i].as_ref();
        let id = egui::Id::new(("mood", v.id, i, seat.map(|s| s.player.as_str())));
        let won = t.events.iter().rev().find_map(|(at, e)| if let Event::Won { seats, .. } = e { seats.contains(&i).then(|| ago(*at)) } else { None }).filter(|k| *k < 6.6 && t.theirs(i));
        super::cast::Mood {
            out: ctx.animate_bool_with_time(id.with("out"), out && won.is_none(), 0.25),
            turn: ctx.animate_bool_with_time(id.with("turn"), turn, 0.18),
            all_in: ctx.animate_bool_with_time(id.with("all in"), seat.is_some_and(|s| s.all_in && !s.folded) && won.is_none(), 0.35),
            won,
            clock: None,
            fire: super::looks::Fire::of(seat.map_or("", |s| s.fire.as_str())),
            light: super::looks::Light::of(seat.map_or("", |s| s.light.as_str())),
            // (From when this seat was first seen with them in it.)
            came: {
                let first = id.with("came");
                let now = ctx.input(|i| i.time);
                let since = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(first, || now));
                (((now - since) / 0.55) as f32).clamp(0.0, 1.0)
            },
        }
    }

    /// Who deals here (0.16.29): any of the five, the same one for everybody at the table, standing behind it.
    fn dealer(&mut self, ui: &mut egui::Ui, lay: &Layout, t: &TableLive) {
        let v = &t.view;
        let who = pyr_poker::avatars::dealing(&v.dealer, v.id);
        let (rail, high) = lay.behind();
        // (They lean to whoever's being dealt to.)
        let to = (0..v.seats.len()).filter(|i| v.seats[*i].is_some()).find(|i| deal_progress(t, *i).iter().any(|k| (0.02..0.98).contains(k)));
        let lean = to.map_or(0.0, |i| ((lay.seat(i).x - rail.x) / lay.a).clamp(-1.0, 1.0));
        let lean = ui.ctx().animate_value_with_time(egui::Id::new(("dealer-lean", v.id)), lean, 0.16);
        let Some(r) = super::cast::dealing(ui.painter(), who, rail, high, lay.k, lean, 90) else { return };
        let hit = ui.interact(Rect::from_center_size(r.center(), vec2(r.width().min(96.0 * lay.k), r.height())), ui.id().with("dealer"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if hit.on_hover_text(format!("{} is dealing. {}\nClick to look at them", who.name, who.line)).clicked() {
            self.poker.cast.one = Some(super::cast::One::new(who, None));
        }
    }

    /// Chips flying to the winners, their glow and what they won.
    /// The win, as 0.13.28 shows it (0.13.4's slower wins, filmed off it with nothing else
    /// drawing): the board's cards not in the winning five go grey at once and the hand's name
    /// comes up under the board (in 0.2 s); the pot's chips stay in its middle 0.65 s, then slide
    /// to the winner's picture in 1.2 s, wherever they sit; from 1.45 s a gold ring round the
    /// picture and "+N" (18) over it come in, the "+N" rising 25 k over two seconds; the name
    /// fades out from 5 s, the ring and the "+N" from 5.55 s, each over a second; the next
    /// hand's at 7 s.
    fn winners(&self, p: &egui::Painter, lay: &Layout, t: &TableLive) {
        let z = lay.k;
        let all = just_won(t);
        // (The pot's chips gather in its middle, where its words were.)
        let from = lay.pot();
        let mut won = Vec::new();
        for (&s, &(k, much)) in &all {
            let to = lay.seat(s);
            if k < WIN_HOLD + WIN_FLY + 0.1 {
                let f = ease((k - WIN_HOLD) / WIN_FLY);
                cards::pile(p, from + (to - from) * f + vec2(0.0, 13.0 * z), much, 12.5 * z, 4, "");
            }
            // (The ring, which is the seat's own, and "+N" come in as the chips near the picture,
            // and the "+N" rises slowly for a couple of seconds.)
            let shown = gilded(k);
            if shown > 0.0 {
                let (at, align) = won_at(lay, s, stands(t, s), rabbit_there(t), ease((k - 1.6) / 1.9));
                won.push((at, align, format!("+{}", chips_text(much)), WON.gamma_multiply(shown)));
            }
        }
        for (at, align, text, colour) in won {
            crate::casino::glow_text(p, at, align, &text, theme::bold_font(won_size(lay)), colour, Color32::from_rgb(0xff, 0x9a, 0x2e));
        }
        let said = winning_hand(t).filter(|x| x.0 < SAID_FOR);
        if let Some((k, hand, _)) = said {
            let alpha = ((k - 0.03) / 0.2).clamp(0.0, 1.0) * (1.0 - (k - 5.0) / 1.0).clamp(0.0, 1.0);
            // (0.13.28's never shrinks with a small table, measured: its pill and its words.)
            let z = lay.w.max(1.0);
            let r = Rect::from_center_size(lay.c + vec2(0.0, lay.b * 0.42), vec2(30.0 + 10.0 * hand.len() as f32, 36.0) * z);
            p.rect_filled(r, theme::r(21), Color32::from_rgba_unmultiplied(0x1a, 0x12, 0x0c, (220.0 * alpha) as u8));
            p.rect_stroke(r, theme::r(21), Stroke::new(1.5 * z, Color32::from_rgb(0xff, 0xd2, 0x4a).gamma_multiply(alpha)), StrokeKind::Inside);
            p.text(r.center(), Align2::CENTER_CENTER, hand, theme::bold_font(17.0 * z), Color32::from_rgb(0xff, 0xe2, 0x9a).gamma_multiply(alpha));
        }
        if !all.is_empty() || said.is_some() {
            p.ctx().request_repaint();
        }
    }

    fn my_hand(&mut self, ui: &mut egui::Ui, p: &egui::Painter, lay: &Layout, t: &TableLive, bar_top: f32) {
        let v = &t.view;
        let Some(me) = v.my_seat else { return };
        let Some(seat) = &v.seats[me] else { return };
        if seat.cards.is_empty() || !seat.in_hand {
            return;
        }
        let k = seat.cards.len();
        let (z, w) = (lay.k, lay.w);
        let all = my_cards(lay, me, k);
        let ((wide, apart), ch, base) = (my_card(k), all.height(), all.center());
        let cw = wide * z;
        let dealt = deal_progress(t, me);
        // Streamer mode: face down until I peek (Space held, or the pointer on them), so a stream
        // never shows my cards.
        let span = all.expand(6.0 * z);
        let streamer = self.streamer_mode();
        // (Once they've been turned over for the whole table there's nothing left to hide: what I had was on my plate, and how often I'd win it, under two
        // backs. 0.16.32.)
        let public = t.events.iter().any(|(_, e)| matches!(e, Event::Shown { seat, .. } if *seat == me));
        let peek = !streamer || public || crate::casino::keys::held(ui.ctx(), crate::casino::keys::Move::PokerPeek) || ui.rect_contains_pointer(span);
        for (c, card) in seat.cards.iter().enumerate() {
            let off = (c as f32 - (k as f32 - 1.0) / 2.0) * cw * apart;
            let tilt = (c as f32 - (k as f32 - 1.0) / 2.0) * 4.0 * z;
            let target = Rect::from_center_size(base + vec2(off, tilt.abs()), vec2(cw, ch));
            let prog = dealt.get(c).copied().unwrap_or(1.0);
            if prog <= 0.0 {
                continue;
            }
            let r = target.translate((lay.deck() - target.center()) * (1.0 - ease(prog)));
            // Turned over as it lands. (In the back I picked, now: the seat's own could be the
            // one I sat down with.)
            if peek {
                flip(p, r, *card, ((prog - 0.6) / 0.4).clamp(0.0, 1.0), self.poker.four_color, seat.folded, "", (apart, if c + 1 < k { apart } else { 1.0 }));
            } else {
                cards::back(p, r, "");
            }
        }
        if !peek {
            // (Under my cards, clear of my name plate, like the hand's words.)
            let left = all.left().max(lay.seat(me).x + 85.0 * w + 5.0 * z);
            let r = Rect::from_min_size(pos2(left, all.bottom() + 10.0 * z), vec2(250.0, 28.0) * w);
            p.rect_filled(r, theme::r(14), Color32::from_rgba_unmultiplied(0x14, 0x10, 0x0a, 225));
            let how = match crate::casino::keys::first_key(crate::casino::keys::Move::PokerPeek) {
                Some(k) => format!("Streamer mode · hold {k} to peek"),
                None => "Streamer mode · point at your cards to peek".to_string(),
            };
            p.text(r.center(), Align2::CENTER_CENTER, how, theme::bold_font(12.5 * w), Color32::from_rgb(0xff, 0xe2, 0x9a));
            return;
        }
        // What I have now, and (if asked for) my chance of winning.
        if !under_my_cards(seat) {
            return;
        }
        let board = board_seen(t, Instant::now());
        let what = describe_mine(v.rules.variant, &seat.cards, board);
        // Who I'm up against: everyone still in the hand.
        let live = v.seats.iter().flatten().filter(|s| s.in_hand && !s.folded).count().saturating_sub(1);
        // (All in with their cards up, it's what it is against those. And once it's over there's no chance of anything: having lost it, "73% to win" was still
        // said till the next was dealt. 0.16.32.)
        let share = self.poker.shares_now.iter().find(|x| x.0 == me).map(|x| share_shown(ui, v, me, x.1) as f64);
        let over = t.events.iter().any(|(_, e)| matches!(e, Event::HandEnded { .. }));
        let eq = if self.poker.hide_odds || over { None } else { share.or_else(|| self.chance(v.rules.variant, &seat.cards, board, live, ui.ctx())) };
        // (Nor under the hand log, where that's open: the table's all there is left of it.)
        let good = how_good(lay, me, k, bar_top, 2.0 * lay.c.x - ui.max_rect().left() - 10.0);
        let Some(eq) = eq else {
            // Just my hand in words.
            let r = Rect::from_min_size(good.min, vec2(22.0 + 8.6 * what.chars().count() as f32, 30.0) * w);
            p.rect_filled(r, theme::r(15), Color32::from_rgba_unmultiplied(0x14, 0x10, 0x0a, 225));
            p.rect_stroke(r, theme::r(15), Stroke::new(1.0f32, Color32::from_rgb(0x8a, 0x6a, 0x2a)), StrokeKind::Inside);
            p.text(r.center(), Align2::CENTER_CENTER, what, theme::bold_font(15.5 * w), Color32::from_rgb(0xff, 0xe2, 0x9a));
            return;
        };
        meter(p, good, &what, eq, live, w);
    }

    /// What everybody wins of an all-in with their cards face up, by seat: worked out off the drawing's thread, from every board there can still be, as a match
    /// on television has it. The last street's till the next one's is there. `None` at any other time.
    fn shares(&mut self, t: &TableLive, ctx: &egui::Context) -> Option<Vec<(usize, f64)>> {
        let (seats, hands) = face_up(t, Instant::now())?;
        let v = &t.view;
        let board = board_seen(t, Instant::now());
        let of = format!("{hands:?}");
        let key = format!("{of}{board:?}");
        if let Some((_, all)) = self.poker.shares_job.as_ref().filter(|(k, _)| *k == key).and_then(|(k, rx)| Some((k.clone(), rx.try_recv().ok()?))) {
            self.poker.shares = Some((key.clone(), all));
            self.poker.shares_job = None;
        }
        let known = self.poker.shares.as_ref().is_some_and(|(k, _)| *k == key);
        if !known && self.poker.shares_job.as_ref().is_none_or(|(k, _)| *k != key) {
            let (tx, rx) = std::sync::mpsc::channel();
            let (variant, board, ctx) = (v.rules.variant, board.to_vec(), ctx.clone());
            std::thread::spawn(move || {
                let mut rng = pyr_poker::fair::Stream::new(pyr_poker::fair::seed_from(hands.iter().flatten().fold(7, |a: u64, c| a.wrapping_mul(53).wrapping_add(c.index() as u64))));
                let _ = tx.send(bots::shares(variant, &hands, &board, if variant == Variant::Omaha { 6_000 } else { 20_000 }, &mut rng));
                ctx.request_repaint();
            });
            self.poker.shares_job = Some((key, rx));
        }
        let (k, all) = self.poker.shares.as_ref()?;
        (k.starts_with(&of) && all.len() == seats.len()).then(|| seats.into_iter().zip(all.iter().copied()).collect())
    }

    /// My chance of winning this hand against everyone still in it (dealt out thousands of
    /// times, off the screen's thread so the table never stutters); `None` until it's known.
    fn chance(&mut self, variant: Variant, hole: &[Card], board: &[Card], live: usize, ctx: &egui::Context) -> Option<f64> {
        let key = format!("{hole:?}{board:?}{live}");
        if let Some((k, eq)) = &self.poker.odds
            && *k == key
        {
            return Some(*eq);
        }
        if let Some((k, rx)) = &self.poker.odds_job {
            if *k == key {
                if let Ok(eq) = rx.try_recv() {
                    self.poker.odds = Some((key, eq));
                    self.poker.odds_job = None;
                    return Some(eq);
                }
                // (Still working: the last hand's chance would mislead; the new street's
                // comes in a moment.)
                return self.poker.odds.as_ref().filter(|(k, _)| k.starts_with(&format!("{hole:?}"))).map(|(_, e)| *e);
            }
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let (h, b, c) = (hole.to_vec(), board.to_vec(), ctx.clone());
        let sims = if variant == Variant::Omaha { 3000 } else { 6000 };
        std::thread::spawn(move || {
            let seed: u64 = h.iter().chain(&b).fold(live as u64, |a, c| a.wrapping_mul(53).wrapping_add(c.index() as u64));
            let mut rng = pyr_poker::fair::Stream::new(pyr_poker::fair::seed_from(seed));
            let _ = tx.send(bots::equity(variant, &h, &b, live.max(1), sims, &mut rng));
            c.request_repaint();
        });
        self.poker.odds_job = Some((key, rx));
        self.poker.odds.as_ref().filter(|(k, _)| k.starts_with(&format!("{hole:?}"))).map(|(_, e)| *e)
    }

    /// What there is under the table for whoever isn't sitting at it: the way to a seat, a bot's too where they get up for people (0.16.31); or, once I've
    /// asked for one that's in a hand still, that I'm down for it.
    fn not_sitting(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &pyr_poker::net::TableView, bar: Rect, z: f32) {
        let p = ui.painter().clone();
        let me = s.me.as_ref().map_or("", |m| m.user_id.as_str());
        let bots = s.has(pyr_proto::control::POKER_BOT_SEATS_FEATURE);
        let said = |words: String, at: Pos2, how: Align2| p.text(at, how, words, theme::font(17.0), col::TEXT);
        if let Some(bot) = v.seats.iter().flatten().find(|x| x.coming.as_ref().is_some_and(|c| c.0 == me)) {
            let b = Rect::from_center_size(bar.center() + vec2(0.0, 22.0 * z), vec2(150.0, 40.0) * z);
            said(format!("{} is getting up for you: you sit down when this hand's over", bot.name), b.center_top() - vec2(0.0, 14.0 * z), Align2::CENTER_BOTTOM);
            if look::dark_button(ui, b, "not-coming", "Never mind", 15.0 * z).on_hover_text("Your chips come back to you").clicked() {
                self.engine.poker(&s.key, ToServer::Stand { table: v.id });
            }
            return;
        }
        let seat = crate::casino::pokerroom::free_seat(v, me, bots);
        let Some(seat) = seat.filter(|_| v.tourney.is_none()) else {
            said(if v.tourney.is_some() { "Watching this tournament table.".into() } else { "Watching. Every seat's taken.".into() }, bar.center(), Align2::CENTER_CENTER);
            return;
        };
        let b = Rect::from_center_size(bar.center() + vec2(0.0, 22.0 * z), vec2(178.0, 46.0) * z);
        let words = match v.seats[seat].as_ref() {
            Some(bot) => format!("Watching. {} will get up for you.", bot.name),
            None => "Watching. Click an empty seat, or:".to_string(),
        };
        said(words, b.center_top() - vec2(0.0, 12.0 * z), Align2::CENTER_BOTTOM);
        if look::gold_button(ui, b, "sit-here", "Sit down", 18.0 * z).clicked() {
            self.poker.buy_in = Some((v.id, seat, v.rules.big_blind * 100));
        }
    }

    /// The bar under the table, `z` times its size (0.13.28's: bigger buttons than 0.13.0's, and
    /// the table's size, 0.13.6, but always 16 from the window's edges).
    fn action_bar(&mut self, ui: &mut egui::Ui, s: &ServerView, t: &TableLive, bar: Rect, z: f32) {
        let v = &t.view;
        let p = ui.painter().clone();
        let mut m = egui::Mesh::default();
        m.colored_vertex(bar.left_top(), Color32::from_black_alpha(0));
        m.colored_vertex(bar.right_top(), Color32::from_black_alpha(0));
        m.colored_vertex(bar.right_bottom(), Color32::from_black_alpha(200));
        m.colored_vertex(bar.left_bottom(), Color32::from_black_alpha(200));
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        p.add(Shape::mesh(m));
        // The table hears my auto-muck once I sit, and whenever it changes.
        let v13 = s.has(pyr_proto::control::CASINO_013_FEATURE);
        if v.my_seat.is_none() {
            self.poker.muck_sent.remove(&v.id);
        } else if v13 {
            let want = self.engine.auto_muck();
            if self.poker.muck_sent.get(&v.id) != Some(&want) {
                self.poker.muck_sent.insert(v.id, want);
                self.engine.poker(&s.key, ToServer::Muck { table: v.id, on: want });
            }
        }
        let Some(me) = v.my_seat else {
            self.not_sitting(ui, s, v, bar, z);
            return;
        };
        let hand = v.hand.unwrap_or(0);
        if self.poker.pre_hand != Some(hand) {
            self.poker.pre = PreAction::None;
            self.poker.pre_hand = Some(hand);
        }
        let seat = v.seats[me].as_ref();
        let broke = v.tourney.is_none() && seat.is_some_and(|x| x.stack == 0 && x.pending == 0 && !x.in_hand);
        // Emotes, bottom left: as many of the quick ones as there's room for, and all of them behind +.
        if let Some(quick) = crate::casino::emotes::fit(for_emotes(bar.width(), z, broke), 46.0)
            && let Some(e) = crate::casino::emotes::bar(ui, pos2(bar.left() + EDGE, bar.bottom() - 62.0), 46.0, quick, "poker-emotes", &mut self.poker.emote_last)
        {
            self.engine.poker(&s.key, ToServer::Emote { table: v.id, emote: e });
        }
        // Out of chips at a cash table (0.13.22): Rebuy to the table's most in one click, or
        // leave (0.13.28's panel, measured at 1280×800 and 1600×1000: not scaled, 544 wide, in
        // the bar's corner).
        if broke {
            let bank = s.poker.me.as_ref().map(|m| m.chips).unwrap_or(0);
            let most = v.rules.big_blind.saturating_mul(v.buy_in.max_bb);
            let rebuy = most.min(bank);
            let r = Rect::from_min_max(pos2(bar.right() - 16.0 - 544.0, bar.top() + 14.0), pos2(bar.right() - 16.0, bar.bottom() - 14.0));
            // (Corners 14, the buttons' 10: measured.)
            look::panel(&p, r, 14.0, col::EMBER, 0.3);
            let mid = r.center().y;
            p.text(pos2(r.left() + 20.0, mid - 26.0), Align2::LEFT_TOP, "Out of chips", theme::bold_font(20.0), Color32::from_rgb(255, 226, 154));
            // (None left: where to get more, as 0.13.28 says it.)
            let have = if bank == 0 { "You have none left: take the daily chips in the lobby.".to_string() } else { format!("You have {} chips.", chips_text(bank)) };
            let leave = Rect::from_min_size(pos2(r.right() - 14.0 - 124.0, mid - 27.0), vec2(124.0, 54.0));
            let room = if rebuy > 0 { leave.left() - 200.0 } else { leave.left() } - 12.0 - r.left() - 20.0;
            let have = crate::casino::lobby::fitted(&p, &have, theme::font(14.5), col::MUTED, room, 2);
            p.galley(pos2(r.left() + 20.0, mid + 4.0), have, col::MUTED);
            if look::dark_button(ui, leave, "leave-seat", "Leave seat", 16.0).clicked() {
                self.engine.poker(&s.key, ToServer::Stand { table: v.id });
            }
            if rebuy > 0 {
                let at = Rect::from_min_size(pos2(leave.left() - 10.0 - 190.0, mid - 27.0), vec2(190.0, 54.0));
                // (0.13.28's words on it: short of the table's usual buy-in it still plays.)
                let usual = v.rules.big_blind.saturating_mul(v.buy_in.min_bb);
                let tip = if rebuy < usual {
                    format!("Less than this table's usual {} to sit down, but it plays", chips_text(usual))
                } else {
                    "Turn on Auto top-up (in the table's menu) to be bought back in by itself".to_string()
                };
                if look::gold_button(ui, at, "rebuy", &format!("Rebuy {}", chips_text(rebuy)), 17.0).on_hover_text(tip).clicked() {
                    self.engine.poker(&s.key, ToServer::TopUp { table: v.id, chips: rebuy });
                }
            }
            return;
        }
        if v.bomb {
            // (A Bomb Pot gone off: nothing to choose.)
            p.text(pos2(bar.right() - 16.0, bar.center().y), Align2::RIGHT_CENTER, "The Bomb Pot's gone off: everyone's all in, every hand", theme::bold_font(17.0), Color32::from_rgb(0xff, 0x8a, 0x6a));
            return;
        }
        let legal = v.legal;
        // Pre-actions do their thing when the turn comes.
        if let Some(l) = legal
            && self.poker.pre != PreAction::None
        {
            let a = match self.poker.pre {
                PreAction::CheckFold => Some(if l.can_check { Action::Check } else { Action::Fold }),
                PreAction::Check => l.can_check.then_some(Action::Check),
                PreAction::Call(n) => (!l.can_check && l.call == n).then_some(Action::Call),
                PreAction::CallAny => Some(Action::Call),
                PreAction::None => None,
            };
            self.poker.pre = PreAction::None;
            if let Some(a) = a {
                self.engine.poker(&s.key, ToServer::Act { table: v.id, hand, action: a });
                return;
            }
        }
        let right = bar.right() - 16.0;
        let Some(l) = legal else {
            // Not my turn: tick what to do when it comes.
            let in_hand = seat.is_some_and(|s| s.in_hand && !s.folded) && v.to_act.is_some();
            if in_hand && seat.is_some_and(|s| s.all_in) {
                // (0.16.29: there's nothing left to choose. It went on asking what to do when my turn came.)
                self.poker.pre = PreAction::None;
                p.text(pos2(right, bar.center().y), Align2::RIGHT_CENTER, "You're all in", theme::bold_font(18.0), col::GOLD2);
            } else if in_hand {
                // 0.13.4's, as 0.13.28 has them (measured at 1280×800 and 1600×1000): they say what
                // they'll do: Check / Fold, Check and Call any before anyone bets; Fold, Call N and
                // Call any once someone has (a bet or raise takes the tick off Check and Call N).
                let top = v.seats.iter().flatten().map(|x| x.bet).max().unwrap_or(0);
                let to_call = seat.map(|x| top.saturating_sub(x.bet).min(x.stack)).unwrap_or(0);
                match self.poker.pre {
                    PreAction::Check if to_call > 0 => self.poker.pre = PreAction::None,
                    PreAction::Call(n) if n != to_call => self.poker.pre = PreAction::None,
                    _ => {}
                }
                // (Each with 0.13.28's words on it.)
                let opts: [(PreAction, String, &str); 3] = if to_call == 0 {
                    [
                        (PreAction::CheckFold, "Check / Fold".into(), "Check if nobody bets; fold if they do"),
                        (PreAction::Check, "Check".into(), "Check if nobody bets (if they do, you choose)"),
                        (PreAction::CallAny, "Call any".into(), "Check, or call whatever's bet"),
                    ]
                } else {
                    [
                        (PreAction::CheckFold, "Fold".into(), "Fold when it's your turn"),
                        (PreAction::Call(to_call), format!("Call {}", chips_text(to_call)), "Call this much; if someone raises, you choose again"),
                        (PreAction::CallAny, "Call any".into(), "Call whatever it costs when it's your turn"),
                    ]
                };
                // 176 by 54.5 (k), 10 apart, the bar's 16 from the right; 41 under its top; the
                // words over them 12 (MUTED), right-aligned.
                let (bw, bh, gap) = (176.0 * z, 58.0 * z, 10.0 * z);
                let top_y = bar.bottom() - bh - 16.0;
                p.text(pos2(right, top_y - 19.0 * z), Align2::RIGHT_CENTER, "Before your turn: tick one and it plays itself", theme::font(14.5 * z), col::TEXT);
                let mut x = right - 3.0 * bw - 2.0 * gap;
                for (pa, label, tip) in opts {
                    let r = Rect::from_min_size(pos2(x, top_y), vec2(bw, bh));
                    x += bw + gap;
                    let on = self.poker.pre == pa;
                    let resp = ui.interact(r, ui.id().with(("pre", label.as_str())), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip);
                    if on {
                        look::enamel(&p, &resp, r, 12.0 * z, Color32::from_rgb(42, 138, 74));
                    } else {
                        look::dark_face(&p, &resp, r, 12.0 * z);
                    }
                    // (Half a pixel over the middle, as 0.13.28's falls.)
                    let box_r = Rect::from_center_size(pos2(r.left() + 23.9 * z, r.center().y - 0.5), Vec2::splat(19.6 * z));
                    if on {
                        p.rect_filled(box_r, theme::r(5), Color32::WHITE);
                        let at = |fx: f32, fy: f32| box_r.left_top() + box_r.size() * vec2(fx, fy);
                        p.add(Shape::line(vec![at(0.32, 0.525), at(0.44, 0.66), at(0.71, 0.345)], Stroke::new(box_r.width() * 0.105, Color32::from_rgb(42, 138, 74))));
                    } else {
                        p.rect_stroke(box_r, theme::r(5), Stroke::new(2.0f32, col::MUTED), StrokeKind::Inside);
                    }
                    let ink = if on { Color32::WHITE } else { Color32::from_rgb(235, 234, 233) };
                    p.text(pos2(r.left() + 44.2 * z, r.center().y - 0.5), Align2::LEFT_CENTER, &label, theme::bold_font(17.0 * z), ink);
                    if resp.clicked() {
                        self.poker.pre = if on { PreAction::None } else { pa };
                    }
                }
            } else if seat.is_some_and(|s| s.sitting_out) {
                p.text(pos2(right, bar.center().y), Align2::RIGHT_CENTER, "You're sitting out. Click I'm back to be dealt in.", theme::font(17.0), col::TEXT);
            } else {
                // The hand's over: my cards, mucked, folded or won without a showdown, can be
                // turned over for everyone until the next one's dealt.
                let over = t.events.iter().any(|(_, e)| matches!(e, Event::HandEnded { .. }));
                let shown = t.events.iter().any(|(_, e)| matches!(e, Event::Shown { seat, .. } if *seat == me));
                let mine_known = seat.is_some_and(|x| x.in_hand && !x.cards.is_empty());
                if v13 && over && !shown && mine_known && v.hand.is_some() {
                    let r = Rect::from_min_size(pos2(right - 168.0 * z, bar.center().y - 25.0 * z), vec2(168.0, 50.0) * z);
                    if look::gold_button(ui, r, "show-cards", "Show cards", 17.0 * z).on_hover_text("Turn your cards over for everyone (until the next hand's dealt)").clicked() {
                        self.engine.poker(&s.key, ToServer::ShowCards { table: v.id, hand });
                    }
                    p.text(pos2(r.left() - 14.0, bar.center().y), Align2::RIGHT_CENTER, "Nobody saw your cards. Show them?", theme::font(16.0), col::TEXT);
                } else {
                    p.text(pos2(right, bar.center().y), Align2::RIGHT_CENTER, "Waiting for the next hand…", theme::font(17.0), col::MUTED);
                }
            }
            return;
        };
        // My turn: Fold, Check or Call, and Bet or Raise with its amount.
        let key = (hand, me, l.min_to);
        // Fold while a check is free asks first (see below), for this turn only.
        let fold_key = (hand, v.board.len());
        if self.poker.fold_armed.is_some_and(|k| k != fold_key || !l.can_check) {
            self.poker.fold_armed = None;
        }
        let armed = self.poker.fold_armed == Some(fold_key);
        if self.poker.raise_for != Some(key) {
            self.poker.raise_for = Some(key);
            self.poker.raise = l.min_to;
            self.poker.raise_text = l.min_to.to_string();
        }
        let mut act: Option<Action> = None;
        let h = 62.0 * z;
        let y = bar.bottom() - h - 16.0;
        let btn = |ui: &mut egui::Ui, r: Rect, top: &str, bottom: &str, fill: Color32, id: &str, key: &str| -> bool {
            let resp = ui.interact(r, ui.id().with(("act", id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            look::enamel(&p, &resp, r, 13.0 * z, fill);
            let r = r.translate(vec2(0.0, if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 }));
            // (0.13.28's words: bigger than 0.13.0's; 0.16.29's bigger again.)
            if bottom.is_empty() {
                look::on_enamel(&p, r.center(), top, 22.0 * z, Color32::WHITE);
            } else {
                look::on_enamel(&p, r.center() + vec2(0.0, -12.5 * z), top, 18.5 * z, Color32::WHITE);
                look::on_enamel(&p, r.center() + vec2(0.0, 12.5 * z), bottom, 19.0 * z, Color32::from_rgb(0xff, 0xe9, 0xb0));
            }
            p.text(r.right_top() + vec2(-10.0, 7.0) * z, Align2::RIGHT_TOP, key, theme::bold_font(12.0 * z), Color32::from_white_alpha(150));
            let said = if bottom.is_empty() { top.to_string() } else { format!("{top} {bottom}") };
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &said));
            resp.clicked()
        };
        // (Each button's key in its corner, as set in the Keys window.)
        use crate::casino::keys::Move;
        let key_of = |mv| crate::casino::keys::first_key(mv).unwrap_or_default();
        let (w, fold_w, gap) = (192.0 * z, 150.0 * z, 12.0 * z);
        let span = MOVES * z;
        let left = right - span;
        // Fold, Check or Call, Bet or Raise: left to right.
        let r = Rect::from_min_size(pos2(left, y), vec2(fold_w, h));
        if btn(ui, r, if armed { "Fold anyway" } else { "Fold" }, "", Color32::from_rgb(0xa0, 0x24, 0x30), "fold", &key_of(Move::PokerFold)) {
            act = Some(Action::Fold);
        }
        // Checking's free: Fold said so once (a click on it again folds).
        if armed {
            let above = if l.can_raise && l.max_to > l.min_to { y - 62.0 * z } else { y - 8.0 * z };
            let text = "Checking is free. Click Fold again to fold anyway.";
            let g = p.layout_no_wrap(text.to_string(), theme::bold_font(15.0 * z), Color32::from_rgb(0xff, 0xe2, 0x9a));
            let br = Rect::from_min_size(pos2(left - 8.0, above - 8.0 * z - g.size().y - 16.0 * z), vec2(g.size().x + 28.0 * z, g.size().y + 16.0 * z));
            p.rect_filled(br, theme::r(12), Color32::from_rgba_unmultiplied(0x2a, 0x12, 0x0c, 240));
            p.rect_stroke(br, theme::r(12), Stroke::new(1.5 * z, Color32::from_rgb(0xff, 0xb0, 0x5a)), StrokeKind::Inside);
            // (Pointing down at Fold.)
            let tip = pos2(left + fold_w / 2.0, br.bottom() + 7.0 * z);
            p.add(Shape::convex_polygon(vec![pos2(tip.x - 8.0 * z, br.bottom() - 1.0), pos2(tip.x + 8.0 * z, br.bottom() - 1.0), tip], Color32::from_rgba_unmultiplied(0x2a, 0x12, 0x0c, 240), Stroke::NONE));
            p.galley(br.min + vec2(14.0, 8.0) * z, g, Color32::WHITE);
        }
        let r = Rect::from_min_size(pos2(left + fold_w + gap, y), vec2(w, h));
        if l.can_check {
            if btn(ui, r, "Check", "", Color32::from_rgb(0x23, 0x8a, 0x58), "check", &key_of(Move::PokerCall)) {
                act = Some(Action::Check);
            }
        } else if btn(ui, r, "Call", &chips_text(l.call), Color32::from_rgb(0x2a, 0x6a, 0xc0), "call", &key_of(Move::PokerCall)) {
            act = Some(Action::Call);
        }
        if l.can_raise {
            let r = Rect::from_min_size(pos2(right - w, y), vec2(w, h));
            let all_in = self.poker.raise >= l.max_to;
            let top = if all_in { "All in" } else if l.is_bet { "Bet" } else { "Raise to" };
            if btn(ui, r, top, &chips_text(self.poker.raise), if all_in { Color32::from_rgb(0xc8, 0x2c, 0x22) } else { Color32::from_rgb(0xdc, 0x6c, 0x1a) }, "raise", &key_of(Move::PokerRaise)) {
                act = Some(if all_in { Action::AllIn } else { Action::Raise { to: self.poker.raise } });
            }
        }
        // The amount, over the buttons: presets, a slider and a box.
        if l.can_raise && l.max_to > l.min_to {
            let pot = v.pot;
            let presets: [(&str, u64); 5] = [("Min", l.min_to), ("½ Pot", l.call + pot / 2), ("¾ Pot", l.call + pot * 3 / 4), ("Pot", l.call + pot), ("All in", l.max_to)];
            let in_front = v.seats[me].as_ref().map(|s| s.bet).unwrap_or(0);
            // (0.13.28's: taller than 0.13.0's, everything in it 28 high.)
            // (0.16.29: 36.)
            let row_h = 36.0 * z;
            let row_y = y - 50.0 * z;
            let panel = Rect::from_min_max(pos2(left - 9.0 * z, row_y - 8.0 * z), pos2(right + 9.0 * z, y - 7.0 * z));
            look::fill(&p, panel, 12.0 * z, 1, |_, y| mix(look::TOP, look::FOOT, y).gamma_multiply(0.92));
            look::gold_rim(&p, panel, 12.0 * z, 1.0, 0.0);
            let mut px = left;
            let mut lit = false;
            // (1 to 5 set them too.)
            let keyed = [Move::PokerMin, Move::PokerHalf, Move::PokerThree, Move::PokerPot, Move::PokerAllin].iter().position(|m| crate::casino::keys::pressed(ui.ctx(), *m));
            for (n, (label, amt)) in presets.into_iter().enumerate() {
                let to = if label == "Min" || label == "All in" { amt } else { (in_front + amt).clamp(l.min_to, l.max_to) };
                let r = Rect::from_min_size(pos2(px, row_y), vec2(62.0 * z, row_h));
                px += 66.0 * z;
                let on = !lit && self.poker.raise == to;
                lit |= on;
                let resp = if on { look::gold_button(ui, r, ("preset", label), label, 14.0 * z) } else { look::dark_button(ui, r, ("preset", label), label, 14.0 * z) };
                if resp.clicked() || keyed == Some(n) {
                    self.poker.raise = to;
                    self.poker.raise_text = to.to_string();
                }
            }
            let box_w = 96.0 * z;
            let sr = Rect::from_min_max(pos2(px + 14.0 * z, row_y), pos2(right - box_w - 18.0 * z, row_y + row_h));
            // (By how many times over where there's a long way to go, so the small amounts can be told apart.)
            let (lo, hi) = (l.min_to.max(1) as f64, l.max_to.max(2) as f64);
            let bent = l.max_to > 20 * l.min_to.max(1);
            let is = self.poker.raise.clamp(l.min_to, l.max_to).max(1) as f64;
            let mut along = (if bent { (is / lo).ln() / (hi / lo).ln() } else { (is - lo) / (hi - lo).max(1.0) }).clamp(0.0, 1.0) as f32;
            if look::slider(ui, sr, "raise", &mut along) {
                let val = if bent { lo * (hi / lo).powf(along as f64) } else { lo + (hi - lo) * along as f64 };
                // Rounded to the small blind, so amounts read nicely.
                let step = v.rules.small_blind.max(1);
                let rounded = ((val as u64).div_ceil(step) * step).clamp(l.min_to, l.max_to);
                self.poker.raise = if along >= 0.999 { l.max_to } else { rounded };
                self.poker.raise_text = self.poker.raise.to_string();
            }
            let tr = Rect::from_min_size(pos2(right - box_w, row_y), vec2(box_w, row_h));
            look::fill(&p, tr, 9.0 * z, 1, |_, y| mix(Color32::from_rgb(10, 6, 7), Color32::from_rgb(32, 21, 19), y));
            look::gold_rim(&p, tr, 9.0 * z, 1.25, 0.2);
            let te = ui.put(tr.shrink2(vec2(6.0, 4.0) * z), egui::TextEdit::singleline(&mut self.poker.raise_text).frame(false).font(theme::bold_font(17.0 * z)).text_color(col::GOLD2).horizontal_align(egui::Align::Center).vertical_align(egui::Align::Center).desired_width(box_w));
            if te.changed()
                && let Ok(n) = self.poker.raise_text.trim().replace(',', "").parse::<u64>()
            {
                self.poker.raise = n.clamp(l.min_to, l.max_to);
            }
        }
        // Keys: fold, check or call, bet or raise (F, C and R unless changed; never while typing).
        let key = |mv| crate::casino::keys::pressed(ui.ctx(), mv);
        if key(Move::PokerFold) {
            act = Some(Action::Fold);
        } else if key(Move::PokerCall) {
            act = Some(if l.can_check { Action::Check } else { Action::Call });
        } else if key(Move::PokerRaise) && l.can_raise {
            act = Some(if self.poker.raise >= l.max_to { Action::AllIn } else { Action::Raise { to: self.poker.raise } });
        }
        if let Some((cs, deadline, _, bank)) = t.clock
            && cs == me
        {
            // (As it's counted beside my head: that was a second ahead of this.)
            let left = deadline.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u64;
            let txt = if bank > 0 { format!("{left}s · time bank {}s", bank / 1000) } else { format!("{left}s") };
            let lx = right - span - 24.0;
            p.text(pos2(lx, y + h / 2.0), Align2::RIGHT_CENTER, txt, theme::bold_font(16.0 * z), if left <= 6 { Color32::from_rgb(0xff, 0x8a, 0x6a) } else { col::TEXT });
            if bank > 0 && left <= 6 {
                let r = Rect::from_min_size(pos2(lx - 146.0 * z, y + h / 2.0 - 54.0 * z), vec2(146.0, 38.0) * z);
                if look::gold_button(ui, r, "time-bank", "Use time bank", 15.0 * z).clicked() {
                    self.engine.poker(&s.key, ToServer::TimeBank { table: v.id });
                }
            }
        }
        if let Some(a) = act {
            // Fold while a check is free: the first click says checking's free, the second folds.
            // (Before 0.11 it quietly checked instead, and Fold looked as if it didn't work.)
            if a == Action::Fold && l.can_check && !armed {
                self.poker.fold_armed = Some(fold_key);
            } else {
                self.poker.fold_armed = None;
                self.engine.poker(&s.key, ToServer::Act { table: v.id, hand, action: a });
            }
        }
    }

    fn hand_log(&self, ui: &mut egui::Ui, t: &TableLive, r: Rect) {
        let streamer = self.streamer_mode();
        let p = ui.painter();
        p.rect_filled(r, 0, Color32::from_rgb(0x14, 0x11, 0x10));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(12.0)));
        child.label(RichText::new("THIS HAND").font(theme::display_font("bebas", 24.0)).color(col::GOLD2));
        child.add_space(6.0);
        egui::ScrollArea::vertical().stick_to_bottom(true).show(&mut child, |ui| {
            for (_, e) in &t.events {
                // (By the names of those it was dealt to.)
                if let Some(line) = describe_event(e, &t.dealt, streamer) {
                    ui.label(RichText::new(line).size(14.5).color(col::TEXT));
                }
            }
        });
    }

    /// Bots' table talk: a speech bubble for a few seconds, over the head of whoever says it or beside it (`words_at`), its tail to them, and
    /// never over a name or anybody's chips. Off when bots' chatter is turned off.
    fn says(&self, p: &egui::Painter, lay: &Layout, t: &TableLive, page: Rect) {
        if self.poker.bots_quiet {
            return;
        }
        // (Never for a seat there isn't.)
        for (seat, text, at) in t.says.iter().filter(|w| w.0 < lay.n) {
            let k = ago(*at);
            let life = 4.5 + text.chars().count() as f32 * 0.035;
            if k > life {
                continue;
            }
            let a = (k / 0.18).min(1.0) * ((life - k) / 0.5).clamp(0.0, 1.0);
            let pop = 0.85 + 0.15 * ease((k / 0.22).min(1.0));
            let ink = Color32::from_rgb(0x22, 0x1c, 0x28);
            // (Never smaller than at a full-size table, as 0.13.28's, measured.)
            let z = lay.w.max(1.0);
            let g = p.layout(text.clone(), theme::font(15.0 * z), ink, words_wide(lay, *seat) * z);
            let size = g.size() + vec2(26.0, 16.0) * z;
            let (middle, tail) = said_at(lay, *seat, *at, || words_at(lay, *seat, size, page, &There::now(p, lay, t)));
            let r = Rect::from_center_size(middle, size * pop);
            let fill = Color32::from_rgba_unmultiplied(0xfb, 0xf6, 0xec, (242.0 * a) as u8);
            p.rect_filled(r.translate(vec2(0.0, 4.0)), theme::r(14), Color32::from_black_alpha((90.0 * a) as u8));
            p.rect_filled(r, theme::r(14), fill);
            let foot = tail_foot(r, tail, z);
            p.add(egui::Shape::convex_polygon(vec![foot[0], foot[1], tail], fill, Stroke::NONE));
            p.galley(r.center() - g.size() / 2.0, g, ink.gamma_multiply(a));
        }
    }

    /// Emotes, big over the face of whoever sent them (a sticker, or an older Pyr's emoji).
    fn emotes(&self, p: &egui::Painter, ctx: &egui::Context, lay: &Layout, t: &TableLive) {
        for (seat, e, at) in crate::casino::emotes::newest(&t.emotes, |w| w.0).filter(|w| w.0 < lay.n) {
            let came = crate::casino::emotes::came(*seat, *at);
            crate::casino::emotes::pop(p, ctx, e, came, lay.seat(*seat) + vec2(0.0, -34.0 * lay.k), ago(*at), 120.0 * lay.k);
        }
    }

    fn sit_dialogs(&mut self, ctx: &egui::Context, page: Rect, s: &ServerView, t: &TableLive) {
        let v = &t.view;
        // Which bot, for an empty seat (whoever's sitting already can't be picked twice).
        if let Some((table, mut pk)) = self.poker.seat_picker.clone() {
            if table != v.id || v.seats.get(pk.seat).is_none_or(|x| x.is_some()) {
                self.poker.seat_picker = None;
            } else {
                let taken: Vec<String> = v.seats.iter().flatten().filter(|x| x.bot.is_some()).map(|x| x.name.clone()).collect();
                match super::newtable::which_bot(ctx, &mut pk, &taken, s) {
                    Some(Some(pick)) => {
                        self.engine.poker(&s.key, ToServer::AddBot { table, seat: pk.seat, level: pick.level, who: pick.who });
                        self.poker.seat_picker = None;
                    }
                    Some(None) => self.poker.seat_picker = None,
                    None => self.poker.seat_picker = Some((table, pk)),
                }
            }
        }
        self.sit_window(ctx, page, s, t);
        self.top_up_window(ctx, page, s, t);
        // Auto top-up (0.13.22): kept at the table's most, topped up as soon as I'm not in a hand
        // (0.13.28 sends it then: after the hand, or on coming to the table).
        if self.engine.auto_top_up()
            && s.has(pyr_proto::control::POKER_TOP_UP_ANYTIME_FEATURE)
            && v.tourney.is_none()
            && let Some(mine) = v.my_seat.and_then(|m| v.seats[m].as_ref())
            && !(v.hand.is_some() && mine.in_hand)
        {
            let have = mine.stack + mine.pending;
            let (hi, bank) = (v.rules.big_blind.saturating_mul(v.buy_in.max_bb), s.poker.me.as_ref().map_or(0, |m| m.chips));
            let want = hi.saturating_sub(have).min(bank);
            let state = (v.id, v.hand, have);
            if want > 0 && self.poker.auto_topped != Some(state) {
                self.poker.auto_topped = Some(state);
                self.engine.poker(&s.key, ToServer::TopUp { table: v.id, chips: want });
            }
        }
        // "Close {table}?" (0.13.24), over everything.
        if self.poker.close_ask == Some(v.id) {
            match close_table_modal(ctx, &v.name, v.seats.iter().flatten().filter(|x| x.bot.is_none()).count()) {
                Some(true) => {
                    self.engine.poker(&s.key, ToServer::Close { table: v.id });
                    self.poker.close_ask = None;
                }
                Some(false) => self.poker.close_ask = None,
                None => {}
            }
        } else if self.poker.close_ask.is_some() {
            self.poker.close_ask = None;
        }
    }

    /// Someone at the table, right-clicked: how they've played here (and everywhere, for
    /// people), and their last hands, each one opening the whole hand.
    fn player_window(&mut self, ctx: &egui::Context, s: &ServerView, t: &TableLive) {
        let Some((table, pv)) = &s.poker.player else { return };
        if *table != t.view.id {
            return;
        }
        let mut open = true;
        let four = self.poker.four_color;
        let owner = s.me.as_ref().is_some_and(|m| m.user_id == t.view.owner);
        let title = match pv.bot {
            Some(l) => format!("{} · {} bot", pv.name, l.name()),
            None => pv.name.clone(),
        };
        let pct = |a: u64, b: u64| if b == 0 { "–".to_string() } else { format!("{:.0}%", a as f64 * 100.0 / b as f64) };
        let mut open_hand = None;
        let (mut remove, mut take) = (false, false);
        let seat = t.view.seats.get(pv.seat).cloned().flatten();
        let them = seat.as_ref().map(|x| x.player.clone()).unwrap_or_default();
        let me_uid = s.me.as_ref().map(|m| m.user_id.clone());
        // (A Game Master's allowance, or the owner's no limit, as the server last said.)
        if s.poker.staff.is_none() && s.me.as_ref().is_some_and(|m| m.role == pyr_proto::control::Role::Owner || s.poker.me.as_ref().is_some_and(|r| r.role == Some(pyr_poker::net::Role::GameMaster))) {
            self.engine.poker(&s.key, ToServer::Staff);
        }
        let limit = super::staff::gift_limit(s);
        let gm = limit.is_some();
        let left = limit.unwrap_or(0);
        let mut gift = self.poker.giving.clone();
        let mut give = false;
        crate::casino::look::win(ctx, "poker-player", &title, 500.0, &mut open, |w| w.default_pos(crate::casino::look::page(ctx).min + vec2(24.0, 76.0)), |ui| {
            let tally = |ui: &mut egui::Ui, heading: &str, t: &pyr_poker::net::Tally, net: bool| {
                ui.label(RichText::new(heading).strong().size(15.0));
                egui::Grid::new(heading).num_columns(4).spacing([18.0, 4.0]).show(ui, |ui| {
                    let cell = |ui: &mut egui::Ui, k: &str, v: String| {
                        ui.label(RichText::new(k).color(crate::casino::look::QUIET).size(13.5));
                        ui.label(RichText::new(v).strong().size(15.0));
                    };
                    cell(ui, "Hands played", chips_text(t.hands));
                    cell(ui, "Hands won", format!("{} ({})", chips_text(t.won), pct(t.won, t.hands)));
                    ui.end_row();
                    cell(ui, "Showdowns", chips_text(t.showdowns));
                    cell(ui, "Won at showdown", pct(t.showdowns_won, t.showdowns));
                    ui.end_row();
                    cell(ui, "Plays the hand (VPIP)", pct(t.vpip, t.hands));
                    cell(ui, "Raises first (PFR)", pct(t.pfr, t.hands));
                    ui.end_row();
                    cell(ui, "Biggest pot won", chips_text(t.biggest_pot));
                    if net {
                        let sign = if t.net >= 0 { "+" } else { "−" };
                        cell(ui, "Chips up or down", format!("{sign}{}", chips_text(t.net.unsigned_abs())));
                    } else {
                        cell(ui, "Best hand", if t.best_hand.is_empty() { "–".into() } else { t.best_hand.clone() });
                    }
                    ui.end_row();
                });
            };
            // (Who they play as, beside it all.)
            if let Some(who) = seat.as_ref().and_then(super::cast::seated) {
                let at = pos2(ui.max_rect().right() - 48.0, ui.cursor().top() + 54.0);
                super::cast::framed(ui.painter(), who, at, 40.0, col::GOLD, 5.0, 0.0);
            }
            if let Some(mmr) = pv.mmr {
                let tier = pyr_poker::rating::Tier::of(mmr as f64);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                    super::rank::emblem(ui.painter(), r.center(), 11.0, tier);
                    ui.label(RichText::new(format!("{} · {} MMR", tier.name(), chips_text(mmr as u64))).strong().size(15.0).color(super::rank::color(tier)));
                });
                ui.add_space(6.0);
            }
            // A bot is someone: how it plays.
            if pv.bot.is_some() {
                let who = pyr_poker::bots::persona::of(&pv.name);
                ui.label(RichText::new(who.style).italics().size(14.5).color(crate::casino::look::SAID));
                ui.add_space(6.0);
            }
            tally(ui, "At this table", &pv.here, true);
            if let Some(o) = &pv.overall {
                ui.add_space(8.0);
                tally(ui, "On this server, all time", o, false);
            }
            ui.add_space(10.0);
            ui.label(RichText::new(format!("Last hands here ({})", pv.hands.len())).strong().size(15.0));
            if pv.hands.is_empty() {
                ui.label(RichText::new("No hands finished here yet.").color(crate::casino::look::QUIET));
            }
            // (As high as they are, whatever the window's offered: egui gives a list in one of those next to nothing, and there was one hand to be seen of twenty.)
            egui::ScrollArea::vertical().min_scrolled_height(340.0).max_height(340.0).show(ui, |ui| {
                for h in &pv.hands {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
                    let p = ui.painter();
                    if resp.hovered() && h.kept {
                        p.rect_filled(r, theme::r(8), Color32::from_white_alpha(14));
                    }
                    // Their two (or four) cards, or backs when nobody saw them.
                    let mut x = r.left() + 6.0;
                    let n = if h.cards.is_empty() { if t.view.rules.hole_cards() > 2 { 4 } else { 2 } } else { h.cards.len() };
                    for k in 0..n {
                        let cr = Rect::from_min_size(pos2(x, r.top() + 4.0), vec2(31.0, 44.0));
                        match h.cards.get(k) {
                            // (The next one's over the end of it: 26 of its 31 are clear.)
                            Some(c) => cards::face_seen(p, cr, *c, four, false, (26.0 / 31.0, if k + 1 < n { 26.0 / 31.0 } else { 1.0 })),
                            None => cards::back(p, cr, ""),
                        }
                        x += 26.0;
                    }
                    x += 16.0;
                    let col = if h.net > 0 { Color32::from_rgb(0x6a, 0xd8, 0x7a) } else if h.net < 0 { Color32::from_rgb(0xf0, 0x7a, 0x6a) } else { crate::casino::look::QUIET };
                    p.text(pos2(x, r.top() + 8.0), Align2::LEFT_TOP, format!("#{} · {}", h.number, h.how), theme::bold_font(13.5), crate::casino::look::SAID);
                    let board: String = h.board.iter().map(|c| format!("{}{} ", Card::rank_label(c.rank()), c.suit_symbol())).collect();
                    let board = if board.is_empty() { "No flop".to_string() } else { format!("Board {board}") };
                    p.text(pos2(x, r.top() + 29.0), Align2::LEFT_TOP, board, theme::font(12.5), crate::casino::look::QUIET);
                    let sign = if h.net > 0 { "+" } else if h.net < 0 { "−" } else { "" };
                    p.text(pos2(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, format!("{sign}{}", chips_text(h.net.unsigned_abs())), theme::bold_font(15.0), col);
                    let resp = if h.kept { resp.on_hover_text("Open the whole hand") } else { resp };
                    if resp.clicked() && h.kept {
                        open_hand = Some(h.number);
                    }
                }
            });
            // (0.16.31: a bot gets up for whoever wants its seat; whoever made the table can send it off.)
            let mine_to_take = seat.as_ref().is_some_and(|x| x.bot.is_some() && x.coming.is_none()) && t.view.my_seat.is_none() && t.view.tourney.is_none() && s.has(pyr_proto::control::POKER_BOT_SEATS_FEATURE);
            if mine_to_take || pv.bot.is_some() && owner {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    take = mine_to_take && crate::casino::look::main_button(ui, "Take its seat", true);
                    if pv.bot.is_some() && owner && ui.button("Take this bot away").clicked() {
                        remove = true;
                    }
                });
            }
            // A Game Master (or the owner): a gift, right here.
            if gm && pv.bot.is_none() && Some(&them) != me_uid.as_ref() {
                ui.add_space(10.0);
                ui.label(RichText::new(format!("Gift {} ({})", pv.name, super::staff::limit_words(left))).strong().size(14.0));
                ui.horizontal(|ui| {
                    super::staff::chips_box(ui, &mut gift.chips, left);
                    give = crate::casino::look::main_button(ui, "Give", gift.chips > 0);
                });
            }
        });
        if let Some(n) = open_hand {
            self.engine.poker(&s.key, ToServer::History { table: t.view.id, hand: n });
        }
        if take {
            self.poker.buy_in = Some((t.view.id, pv.seat, t.view.rules.big_blind * 100));
            open = false;
        }
        if give && !them.is_empty() {
            self.engine.poker(&s.key, ToServer::Gift { uid: them.clone(), chips: gift.chips, item: None, note: String::new() });
            gift = Default::default();
        }
        self.poker.giving = gift;
        if remove {
            self.engine.poker(&s.key, ToServer::RemoveBot { table: t.view.id, seat: pv.seat });
            open = false;
        }
        if !open {
            self.engine.clear_poker_player(&s.key);
        }
    }

    fn history_window(&mut self, ctx: &egui::Context, s: &ServerView, t: &TableLive) {
        // (At its own table, where I'm at more than one.)
        let Some((_, h)) = s.poker.history.as_ref().filter(|(table, _)| *table == t.view.id) else { return };
        let streamer = self.streamer_mode();
        let mut open = true;
        let seats: Vec<Option<SeatView>> = h
            .seats
            .iter()
            .map(|x| {
                x.as_ref().map(|(uid, chips)| SeatView {
                    player: uid.clone(),
                    // (A bot's name is on the table it sits at.)
                    name: s.members.get(uid).map(|m| m.name.clone()).or_else(|| s.poker.tables.values().flat_map(|t| t.view.seats.iter().flatten()).find(|x| x.player == *uid).map(|x| x.name.clone())).unwrap_or_else(|| if uid.starts_with("bot:") { "Bot".into() } else { "Someone".into() }),
                    stack: *chips,
                    bot: None,
                    sitting_out: false,
                    level: 0,
                    card_back: String::new(),
                    frame: String::new(),
                    avatar: String::new(),
                    fire: String::new(),
                    light: String::new(),
                    bet: 0,
                    in_hand: true,
                    folded: false,
                    all_in: false,
                    cards: vec![],
                    mmr: None,
                    pending: 0,
                    badge: None,
                    coming: None,
                })
            })
            .collect();
        crate::casino::look::win(ctx, "poker-hand", &format!("Hand #{}", h.number), 480.0, &mut open, |w| w.default_pos(crate::casino::look::page(ctx).min + vec2(24.0, 76.0)), |ui| {
            ui.label(RichText::new(format!("{} · dealt with a shuffle anyone can check", h.rules.name())).color(crate::casino::look::QUIET));
            ui.add_space(6.0);
            egui::ScrollArea::vertical().min_scrolled_height(420.0).max_height(420.0).show(ui, |ui| {
                for e in &h.events {
                    if let Some(line) = describe_event(e, &seats, streamer) {
                        ui.label(RichText::new(line).size(14.5));
                    }
                }
            });
            ui.add_space(6.0);
            let hex = |b: &[u8; 32]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
            ui.collapsing("Check the shuffle yourself", |ui| {
                ui.label(RichText::new(format!("The dealer's promise (before the hand): {}", hex(&h.commit))).monospace().size(11.0));
                ui.label(RichText::new(format!("The dealer's seed (after): {}", hex(&h.dealer))).monospace().size(11.0));
                for sd in &h.seeds {
                    ui.label(RichText::new(format!("A player's seed: {}", hex(sd))).monospace().size(11.0));
                }
                ui.label(RichText::new("SHA-256 of \"pyr-poker commit v1\" and the dealer's seed gives the promise; the deck is shuffled (Fisher–Yates, SHA-256 in counter mode) from SHA-256 of \"pyr-poker deck v1\", the dealer's seed, the players' seeds in order and the hand's number.").size(11.5).color(crate::casino::look::FAINT));
            });
        });
        if !open {
            self.engine.clear_poker_history(&s.key);
        }
    }
}

/// A bot's picture: a disc in its own colors with a suit on it (never a person's face).
pub(crate) fn bot_face(p: &egui::Painter, at: Pos2, r: f32, name: &str, level: Level) {
    let h = name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    let palette = [
        (0x3b, 0x2a, 0x6e, 0x8b, 0x6c, 0xf0),
        (0x0f, 0x4c, 0x5c, 0x3c, 0xc8, 0xd8),
        (0x5c, 0x1f, 0x2b, 0xf0, 0x6a, 0x6a),
        (0x2a, 0x4a, 0x1e, 0x9a, 0xd8, 0x5a),
        (0x5a, 0x3a, 0x0c, 0xf5, 0xb5, 0x42),
        (0x1c, 0x2c, 0x5a, 0x6a, 0x9c, 0xff),
    ];
    let (a0, a1, a2, b0, b1, b2) = palette[(h as usize) % palette.len()];
    let (dark, light) = (Color32::from_rgb(a0, a1, a2), Color32::from_rgb(b0, b1, b2));
    crate::casino::ball(p, at, r, dark, light);
    let suit = (h / 7 % 4) as u8;
    // (As 0.13.28's: the suit one solid shape in near-white, its shadow 1.5 down and dark.)
    let mark = Rect::from_center_size(at + vec2(0.0, 1.0), vec2(r * 0.95, r * 0.95));
    super::cards::suit(p, mark.translate(vec2(0.0, 1.5)), suit, Color32::from_black_alpha(170));
    super::cards::suit(p, mark, suit, Color32::from_rgb(0xf4, 0xf2, 0xf8));
    if level == Level::Genius {
        // A Shark (0.13.7; Genius before), as 0.13.28's (measured by drawing it again with egui's
        // own tessellator against its picture, to the pixel): 0.13.0's fin (the Expert's, once
        // the Shark: an Expert has none since), a violet ring, and over the top a star in a soft
        // violet glow, with a small one on the ring either side.
        let violet = Color32::from_rgb(0xa8, 0x7a, 0xff);
        let fin = vec![at + vec2(-r * 0.32, -r * 0.78), at + vec2(r * 0.15, -r * 1.02), at + vec2(r * 0.34, -r * 0.8)];
        p.add(Shape::convex_polygon(fin, Color32::from_rgb(0x9c, 0xb8, 0xc8), Stroke::NONE));
        p.circle_stroke(at, r * 1.02, Stroke::new((r * 0.09).max(1.5), violet));
        let star = at + vec2(0.0, -r * 1.12);
        glow(p, star, r * 0.75, violet.gamma_multiply(0.55));
        sparkle(p, star, r * 0.42, r * 0.104, Color32::from_rgb(0xe8, 0xdc, 0xff));
        for side in [-1.0, 1.0] {
            sparkle(p, at + vec2(side * r * 0.5, -r * 0.94), r * 0.159, r * 0.04, violet);
        }
    }
}

/// A soft glow: `color` in the middle fading evenly to nothing `radius` out.
fn glow(p: &egui::Painter, c: Pos2, radius: f32, color: Color32) {
    const N: u32 = 64;
    let mut m = egui::Mesh::default();
    m.colored_vertex(c, color);
    for k in 0..=N {
        let a = k as f32 / N as f32 * std::f32::consts::TAU;
        m.colored_vertex(c + vec2(a.cos(), a.sin()) * radius, Color32::TRANSPARENT);
    }
    for k in 0..N {
        m.add_triangle(0, k + 1, k + 2);
    }
    p.add(Shape::mesh(m));
}

/// A four-pointed star: two crossed diamonds, `len` from the middle to each point and `w` either
/// side of it there, in `color`, and a white disc in the middle, 0.22 of `len` in radius.
fn sparkle(p: &egui::Painter, c: Pos2, len: f32, w: f32, color: Color32) {
    p.add(Shape::convex_polygon(vec![c + vec2(0.0, -len), c + vec2(w, 0.0), c + vec2(0.0, len), c + vec2(-w, 0.0)], color, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![c + vec2(-len, 0.0), c + vec2(0.0, -w), c + vec2(len, 0.0), c + vec2(0.0, w)], color, Stroke::NONE));
    p.circle_filled(c, len * 0.22, Color32::WHITE);
}

fn level_tag(level: Level) -> (&'static str, Color32) {
    match level {
        Level::Rookie => ("EASY BOT", Color32::from_rgb(0x2f, 0x8a, 0x52)),
        Level::Regular => ("MEDIUM BOT", Color32::from_rgb(0x3d, 0x5f, 0xc4)),
        Level::Hard => ("HARD BOT", Color32::from_rgb(0xc8, 0x6a, 0x1a)),
        Level::Shark => ("EXPERT BOT", Color32::from_rgb(0xc4, 0x34, 0x3e)),
        Level::Genius => ("SHARK BOT", Color32::from_rgb(0x7a, 0x4a, 0xe0)),
    }
}

/// A rabbit (0.13.4) is gone this long after it came (its last second fading out).
const RABBIT_GONE: f32 = 14.0;

/// A win (0.13.4): how long the pot's chips stay in the middle before they slide over, and how
/// long the slide takes, to a near seat or a far one alike (0.13.28's, filmed).
const WIN_HOLD: f32 = 0.65;
const WIN_FLY: f32 = 1.2;
/// And how long it takes to count them into the stack.
const WIN_COUNT: f32 = 0.6;
/// When how much it was ("+1,179") comes in over whoever's won it.
const WIN_TOLD: f32 = 1.45;

/// The gold of a win: the ring round a winner's picture, and what it was over them. How much of it there is `k` seconds after it's won: it comes in as the chips
/// near the picture, and fades out over a second.
const WON: Color32 = Color32::from_rgb(0xff, 0xd3, 0x4a);
fn gilded(k: f32) -> f32 {
    ((k - WIN_TOLD) / 0.5).clamp(0.0, 1.0) * (1.0 - (k - 5.55) / 1.0).clamp(0.0, 1.0)
}

/// How much of it there is round whoever's in `seat`.
fn won_gold(t: &TableLive, seat: usize) -> f32 {
    if !t.theirs(seat) {
        return 0.0;
    }
    t.events.iter().map(|(at, e)| if matches!(e, Event::Won { seats, .. } if seats.contains(&seat)) { gilded(ago(*at)) } else { 0.0 }).fold(0.0, f32::max)
}

/// What a stack's shown as while what it has won is on its way: without those chips till they've got there, then counted up to all of it. `won`: how long ago
/// each win of the hand's was, and what came of it.
fn stack_shown(stack: u64, won: &[(f32, u64)]) -> u64 {
    let to_come: f64 = won.iter().map(|(ago, chips)| *chips as f64 * (1.0 - crate::casino::ease_out((ago - WIN_HOLD - WIN_FLY) / WIN_COUNT)) as f64).sum();
    stack.saturating_sub(to_come.round() as u64)
}

/// A card of a hunted rabbit's board, never dealt: turning over (`k` 0 to 1, as `flip`), then
/// light blue with a blue rim (0.13.28's, measured).
fn rabbit_card(p: &egui::Painter, r: Rect, card: Card, k: f32, four: bool) {
    let k = k.clamp(0.0, 1.0);
    let w = (1.0 - 2.0 * k).abs();
    let rr = Rect::from_center_size(r.center(), vec2(r.width() * w.max(0.04), r.height()));
    if k < 0.5 {
        cards::soon(p, r, card, four);
        cards::back(p, rr, "");
        return;
    }
    cards::face(p, rr, card, four, false);
    let round = egui::CornerRadius::same((r.width() * 0.09).round() as u8);
    p.rect_filled(rr, round, Color32::from_rgba_unmultiplied(111, 155, 251, 51));
    p.rect_stroke(rr, round, Stroke::new(2.0f32, Color32::from_rgb(0x8c, 0xcc, 0xff)), StrokeKind::Inside);
}

/// A card turning over, `k` of the way. `seen`: how much there is to see of each of its hand's before the next, and of this one (`cards::face_seen`).
#[allow(clippy::too_many_arguments)]
fn flip(p: &egui::Painter, r: Rect, card: Card, k: f32, four: bool, dim: bool, back: &str, seen: (f32, f32)) {
    let k = k.clamp(0.0, 1.0);
    if k >= 1.0 {
        cards::face_seen(p, r, card, four, dim, seen);
        return;
    }
    // Squeezed to nothing at the halfway point.
    let w = (1.0 - 2.0 * k).abs();
    let rr = Rect::from_center_size(r.center(), vec2(r.width() * w.max(0.04), r.height()));
    if k < 0.5 {
        cards::soon_seen(p, r, card, four, seen);
        cards::back(p, rr, back);
    } else {
        cards::face_seen(p, rr, card, four, dim, seen);
    }
}

/// How far each of a seat's cards has come from the dealer (0 to 1).
fn deal_progress(t: &TableLive, seat: usize) -> Vec<f32> {
    for (at, e) in &t.events {
        if let Event::DealtFaceDown { seats, count } = e {
            let n = seats.len();
            let Some(i) = seats.iter().position(|s| *s == seat) else { return vec![1.0; *count] };
            return (0..*count)
                .map(|round| {
                    let start = at.elapsed().as_secs_f32() - (round * n + i) as f32 * 0.07;
                    (start / 0.3).clamp(0.0, 1.0)
                })
                .collect();
        }
    }
    vec![1.0; 4]
}

/// How far a seat's shown cards have turned over.
fn shown_progress(t: &TableLive, seat: usize) -> f32 {
    shown_by(t, seat, Instant::now())
}

/// The same, by `now`.
fn shown_by(t: &TableLive, seat: usize, now: Instant) -> f32 {
    let shown = t.events.iter().find_map(|(at, e)| if let Event::Shown { seat: s, .. } = e { (*s == seat).then_some(*at) } else { None });
    shown.map_or(1.0, |at| now.saturating_duration_since(at).as_secs_f32() / 0.3)
}

/// What everybody showed, as it stands with the board so far (an all-in's board comes a street at a time: "Pair of Aces", then "Two Pair", then "Flush, Ace
/// high"): each on the top edge of their name plate, over all the seats.
fn shown_hands(p: &egui::Painter, lay: &Layout, t: &TableLive) {
    let now = Instant::now();
    for (i, name) in (0..t.view.seats.len()).filter_map(|i| Some((i, said_of(t, i, now)?))) {
        let words = said_words(p, lay, &name);
        let r = said_place(lay, i, words.size().x);
        let round = (r.height() / 2.0).round() as u8;
        p.rect_filled(r, theme::r(round), Color32::from_rgb(0x2a, 0x1e, 0x08));
        p.rect_stroke(r, theme::r(round), Stroke::new(1.0f32, Color32::from_rgb(0xc8, 0x9a, 0x3a)), StrokeKind::Inside);
        p.galley(r.center() - words.size() / 2.0, words, Color32::WHITE);
    }
}

/// The words of it: as big as they can be with their pill no wider than the plate ("Full House, Queens over Sevens" is the longest there is).
fn said_words(p: &egui::Painter, lay: &Layout, name: &str) -> std::sync::Arc<egui::Galley> {
    let (size, room) = (12.5 * lay.w, (170.0 - SAID_AIR) * lay.w);
    let at = |size: f32| p.layout_no_wrap(name.to_string(), theme::bold_font(size), Color32::from_rgb(0xff, 0xe2, 0x9a));
    let whole = at(size);
    if whole.size().x <= room { whole } else { at(size * room / whole.size().x * 0.985) }
}

/// The room at both ends of those words.
const SAID_AIR: f32 = 14.0;

/// Where it's said, `words` across: on the top edge of their plate, where a bot's level is otherwise. (It was under the plate, on the price on their head at every
/// Bounty table; and with bigger letters on the pot for whoever's across, on a neighbour, or behind the bar.)
fn said_place(lay: &Layout, seat: usize, words: f32) -> Rect {
    let plate = plate_at(lay, lay.seat(seat) - vec2(0.0, 5.0 * lay.k), 49.0 * lay.k);
    let r = Rect::from_center_size(plate.center_top() - vec2(0.0, 2.0 * lay.w), vec2((words + SAID_AIR * lay.w).min(plate.width()), 18.0 * lay.w));
    // (Under the cards it speaks of: with bigger letters in a small window it came up to their feet.)
    let feet = shown_at(lay, seat, 1.0).bottom();
    r.translate(vec2(0.0, (feet + 1.0 - r.top()).max(0.0)))
}

/// The hand seat `i` showed, in words, for their name plate. Not mine where it's under my own cards already, bigger: "Two Pair, Queens and Sixes" was
/// said twice at a showdown.
fn said_of(t: &TableLive, i: usize, now: Instant) -> Option<String> {
    let v = &t.view;
    let seat = v.seats[i].as_ref().filter(|_| t.theirs(i))?;
    if v.my_seat == Some(i) && under_my_cards(seat) {
        return None;
    }
    let said = t.events.iter().rev().find_map(|(_, e)| if let Event::Shown { seat: s, hand, .. } = e { (*s == i).then_some(hand) } else { None })?;
    if shown_by(t, i, now) < 1.0 {
        return None;
    }
    let name = if seat.cards.len() >= 2 { describe_mine(v.rules.variant, &seat.cards, board_seen(t, now)) } else { said.clone() };
    (!name.is_empty()).then_some(name)
}

/// Whether what I have is said under my cards, once they're face up (`my_hand`).
fn under_my_cards(mine: &SeatView) -> bool {
    !mine.cards.is_empty() && mine.in_hand && !mine.folded
}

/// A table's name over its page and what it is under that, in `room` across.
fn titled(p: &egui::Painter, name: &str, sub: &str, room: f32) -> (std::sync::Arc<egui::Galley>, std::sync::Arc<egui::Galley>) {
    use crate::casino::lobby;
    (lobby::fitted(p, name, theme::bold_font(17.5), col::GOLD2, room, 1), lobby::whole(p, &lobby::clauses(sub), theme::font(14.0), col::MUTED, room, 1))
}

/// How much there is to see of what somebody did `age` seconds ago: it's gone by the time what they've `won` since comes in, which is told at the same place
/// ("Check" was still there under a "+1,179", Dec 29).
fn done_still(age: f32, won: Option<f32>) -> f32 {
    let going = |from: f32, takes: f32, at: f32| (1.0 - (at - from) / takes).clamp(0.0, 1.0);
    going(1.6, 0.6, age) * won.map_or(1.0, |k| going(WIN_TOLD - 0.45, 0.4, k))
}

/// How long ago they won the first pot they've won since what they did `age` seconds ago.
fn won_since(t: &TableLive, seat: usize, age: f32) -> Option<f32> {
    if !t.theirs(seat) {
        return None;
    }
    t.events.iter().filter_map(|(at, e)| match e { Event::Won { seats, .. } if seats.contains(&seat) => Some(ago(*at)), _ => None }).filter(|k| *k <= age).reduce(f32::max)
}

/// What a seat did last this round: text, color, seconds ago.
fn last_action(t: &TableLive, seat: usize) -> Option<(String, Color32, f32)> {
    if !t.theirs(seat) {
        return None;
    }
    // A raise with nothing to raise yet this round is a bet.
    let opened_before = |i: usize| {
        t.events[..i]
            .iter()
            .rev()
            .take_while(|(_, e)| !matches!(e, Event::Street { .. }))
            .any(|(_, e)| matches!(e, Event::Posted { .. } | Event::Acted { action: Action::Raise { .. } | Action::AllIn, .. }))
    };
    t.events.iter().enumerate().rev().find_map(|(i, (at, e))| match e {
        Event::Acted { seat: s, action, amount, stack } if *s == seat => {
            let (text, col) = match action {
                Action::Fold => ("Fold".to_string(), Color32::from_rgb(0x8a, 0x2a, 0x30)),
                Action::Check => ("Check".to_string(), Color32::from_rgb(0x2b, 0x7a, 0x52)),
                Action::Call if *stack == 0 => ("All in".to_string(), Color32::from_rgb(0xc0, 0x3a, 0x1c)),
                Action::Call => (format!("Call {}", chips_short(*amount)), Color32::from_rgb(0x2b, 0x60, 0xa8)),
                Action::Raise { to } if *stack == 0 => (format!("All in {}", chips_short(*to)), Color32::from_rgb(0xc0, 0x3a, 0x1c)),
                Action::Raise { to } => (format!("{} {}", if opened_before(i) { "Raise" } else { "Bet" }, chips_short(*to)), Color32::from_rgb(0xc8, 0x5a, 0x16)),
                Action::AllIn => ("All in".to_string(), Color32::from_rgb(0xc0, 0x3a, 0x1c)),
            };
            Some((text, col, ago(*at)))
        }
        Event::Posted { seat: s, what, amount } if *s == seat => {
            let name = match what {
                pyr_poker::game::Posting::SmallBlind => "Small blind",
                pyr_poker::game::Posting::BigBlind => "Big blind",
                pyr_poker::game::Posting::Ante => "Ante",
                pyr_poker::game::Posting::Straddle => "Straddle",
            };
            Some((format!("{name} {}", chips_short(*amount)), Color32::from_rgb(0x55, 0x48, 0x40), ago(*at)))
        }
        _ => None,
    })
}

/// How long after the one before it each card of a street turns over, and how long one takes to, in seconds.
const CARD_APART: Duration = Duration::from_millis(130);
const CARD_TURNS: f32 = 0.28;

/// As much of the board as there is to see by now: a street's cards count once the last of them has turned over. (What somebody had was said by the next card while
/// that was still face down: "Three of a Kind, Jacks", and then the jack. 0.16.32.)
fn board_seen(t: &TableLive, now: Instant) -> &[Card] {
    let turning = |(at, e): &(Instant, Event)| match e {
        Event::Street { cards, .. } if now < *at + CARD_APART * cards.len().saturating_sub(1) as u32 + Duration::from_secs_f32(CARD_TURNS) => cards.len(),
        _ => 0,
    };
    let board = &t.view.board;
    &board[..board.len().saturating_sub(t.events.iter().map(turning).sum())]
}

/// How often seat `i` wins from here as it's shown: going to what the last card makes of it. (By the hand: at the same seat's next one it began where the last had
/// ended, at "100%".)
fn share_shown(ui: &egui::Ui, v: &TableView, i: usize, share: f64) -> f32 {
    ui.ctx().animate_value_with_time(ui.id().with(("share", v.id, v.hand, i)), share as f32, 0.45)
}

/// Whose cards are face up in an all-in with nothing left to bet, and what they are: everybody's that's still in it, once the last of them has turned over. (Not
/// once it's over.)
fn face_up(t: &TableLive, now: Instant) -> Option<(Vec<usize>, Vec<Vec<Card>>)> {
    let v = &t.view;
    let live: Vec<(usize, &SeatView)> = v.seats.iter().enumerate().filter_map(|(i, s)| Some((i, s.as_ref().filter(|s| s.in_hand && !s.folded)?))).collect();
    let betting = live.iter().filter(|(_, s)| !s.all_in).count() > 1;
    let hidden = live.iter().any(|(_, s)| s.cards.len() != v.rules.hole_cards());
    let turning = live.iter().any(|(i, _)| shown_by(t, *i, now) < 1.0);
    if live.len() < 2 || betting || hidden || turning || t.events.iter().any(|(_, e)| matches!(e, Event::HandEnded { .. })) {
        return None;
    }
    Some(live.into_iter().map(|(i, s)| (i, s.cards.clone())).unzip())
}

/// A share as it's said: nothing's called sure, or hopeless, that isn't.
fn in_a_hundred(share: f32) -> String {
    match share {
        s if s < 0.000_5 => "0%".into(),
        s if s > 0.999_5 => "100%".into(),
        s => format!("{:.0}%", (s * 100.0).clamp(1.0, 99.0)),
    }
}

/// How good a chance of a pot is, as a colour: red, through gold where it's a `fair` share of it, to green.
fn heat(eq: f32, fair: f32) -> Color32 {
    let t = if eq < fair { 0.5 * eq / fair } else { 0.5 + 0.5 * (eq - fair) / (1.0 - fair).max(0.01) };
    let mix = |a: [u8; 3], b: [u8; 3], f: f32| {
        let one = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * f) as u8;
        Color32::from_rgb(one(0), one(1), one(2))
    };
    if t < 0.5 { mix([0xe0, 0x4a, 0x2e], [0xf2, 0xb8, 0x2e], t * 2.0) } else { mix([0xf2, 0xb8, 0x2e], [0x4c, 0xd0, 0x6a], (t - 0.5) * 2.0) }
}

/// The hand strength meter over my cards: what I have, my chance of winning in big figures, and
/// a bar that fills and colours with it (red when it's weak, gold in between, green when strong).
/// (0.16.29: the hand's kind, and what it's of under it, beside the figures. "Two Pair, Kings and Sevens" ran on under "40%".)
fn meter(p: &egui::Painter, r: Rect, what: &str, eq: f64, live: usize, z: f32) {
    let eq = eq.clamp(0.0, 1.0) as f32;
    look::fill(p, r, 13.0 * z, 1, |_, y| self::mix(look::TOP, look::FOOT, y).gamma_multiply(0.95));
    look::gold_rim(p, r, 13.0 * z, 1.25, 0.1);
    // Red, through gold, to green; an even share of the pot sits in the gold.
    let fair = 1.0 / (live.max(1) + 1) as f32;
    let col = heat(eq, fair);
    let inner = r.shrink2(vec2(12.0, 8.0) * z);
    // (0.16.29: where the words are made bigger there's less room under my cards: it's all on one line.)
    let low = r.height() < 60.0 * z;
    if low {
        let gold = Color32::from_rgb(0xff, 0xe2, 0x9a);
        let dim = Color32::from_rgb(0xd8, 0xc8, 0xa8);
        let y = inner.top() + 10.0 * z;
        let figures = p.text(pos2(inner.right(), y), Align2::RIGHT_CENTER, in_a_hundred(eq), theme::bold_font(23.0 * z), col);
        let (kind, of) = what.split_once(", ").unwrap_or((what, ""));
        let kind = crate::casino::lobby::fitted(p, kind, theme::bold_font(17.0 * z), gold, figures.left() - 12.0 * z - inner.left(), 1);
        let after = inner.left() + kind.size().x + 9.0 * z;
        p.galley(pos2(inner.left(), y - kind.size().y / 2.0), kind, gold);
        let of = if of.is_empty() { format!("vs {}", live.max(1)) } else { of.to_string() };
        if figures.left() - 10.0 * z - after > 24.0 * z {
            let of = crate::casino::lobby::fitted(p, &of, theme::font(14.0 * z), dim, figures.left() - 10.0 * z - after, 1);
            p.galley(pos2(after, y + 1.0 * z - of.size().y / 2.0), of, dim);
        }
        strength(p, Rect::from_min_max(pos2(inner.left(), r.bottom() - 17.0 * z), pos2(inner.right(), r.bottom() - 7.0 * z)), eq, fair, col, z);
        return;
    }
    let figures = p.text(inner.right_top() + vec2(0.0, -4.0 * z), Align2::RIGHT_TOP, in_a_hundred(eq), theme::bold_font(26.0 * z), col);
    let dim = Color32::from_rgb(0xd8, 0xc8, 0xa8);
    let vs = p.text(pos2(inner.right(), inner.top() + 24.5 * z), Align2::RIGHT_TOP, format!("to win vs {}", live.max(1)), theme::font(13.0 * z), dim);
    let room = figures.left().min(vs.left()) - 12.0 * z - inner.left();
    let (kind, of) = what.split_once(", ").unwrap_or((what, ""));
    let kind = crate::casino::lobby::fitted(p, kind, theme::bold_font(17.0 * z), Color32::from_rgb(0xff, 0xe2, 0x9a), room, 1);
    // (With nothing more to say of it, between the two lines.)
    p.galley(inner.left_top() + vec2(0.0, if of.is_empty() { 9.0 * z } else { -1.0 * z }), kind, dim);
    p.galley(inner.left_top() + vec2(0.0, 21.0 * z), crate::casino::lobby::fitted(p, of, theme::font(14.5 * z), dim, room, 1), dim);
    strength(p, Rect::from_min_max(pos2(inner.left(), inner.bottom() - 14.0 * z), pos2(inner.right(), inner.bottom())), eq, fair, col, z);
}

/// How good my chances are, along `bar`, with a tick at an even share.
fn strength(p: &egui::Painter, bar: Rect, eq: f32, fair: f32, col: Color32, z: f32) {
    p.rect_filled(bar, theme::r(7), Color32::from_white_alpha(22));
    if eq > 0.005 {
        let fill = Rect::from_min_max(bar.min, pos2(bar.left() + (bar.width() * eq).max(bar.height()), bar.bottom()));
        p.rect_filled(fill, theme::r(7), col);
    }
    let x = bar.left() + bar.width() * fair;
    p.line_segment([pos2(x, bar.top() - 3.0 * z), pos2(x, bar.bottom() + 3.0 * z)], Stroke::new(2.0 * z, Color32::from_white_alpha(150)));
}

/// My hand in words: "Pair of Kings", or before the flop "Ace-King suited".
fn describe_mine(variant: Variant, hole: &[Card], board: &[Card]) -> String {
    if board.len() >= 3 {
        let v = match variant {
            Variant::Holdem => eval::best_five(&[hole, board].concat()).0,
            Variant::Omaha => eval::best_omaha(hole, board).0,
        };
        return v.describe();
    }
    if variant == Variant::Holdem && hole.len() == 2 {
        let (a, b) = (hole[0], hole[1]);
        let (hi, lo) = if a.rank() >= b.rank() { (a, b) } else { (b, a) };
        if hi.rank() == lo.rank() {
            return format!("Pair of {}", Card::rank_plural(hi.rank()));
        }
        let suited = if hi.suit() == lo.suit() { "suited" } else { "offsuit" };
        return format!("{}-{} {suited}", Card::rank_name(hi.rank()), Card::rank_name(lo.rank()));
    }
    // Omaha before the flop: the best pair in hand, and how the suits pair up.
    let mut suits = [0u8; 4];
    for c in hole {
        suits[c.suit() as usize] += 1;
    }
    let pairs = suits.iter().filter(|n| **n >= 2).count();
    let suited = match pairs {
        2 => " double-suited",
        1 => " suited",
        _ => "",
    };
    let mut ranks: Vec<u8> = hole.iter().map(|c| c.rank()).collect();
    ranks.sort_unstable_by(|a, b| b.cmp(a));
    let pair = ranks.windows(2).find(|w| w[0] == w[1]).map(|w| w[0]);
    match (pair, ranks.first()) {
        (Some(r), _) => format!("Pair of {}{suited}", Card::rank_plural(r)),
        (None, Some(r)) => format!("{} high{suited}", Card::rank_name(*r)),
        _ => String::new(),
    }
}

/// A line for the log.
/// (`streamer`: my own cards stay out of it, as they stay face down at the table.)
fn describe_event(e: &Event, seats: &[Option<SeatView>], streamer: bool) -> Option<String> {
    let name = |s: &usize| seats.get(*s).and_then(|x| x.as_ref()).map(|x| x.name.clone()).unwrap_or_else(|| format!("Seat {}", s + 1));
    let cards = |cs: &[Card]| cs.iter().map(|c| format!("{}{}", Card::rank_label(c.rank()), c.suit_symbol())).collect::<Vec<_>>().join(" ");
    Some(match e {
        Event::HandStarted { number, .. } => format!("Hand #{number}"),
        Event::Posted { seat, what, amount } => format!("{} posts the {} ({})", name(seat), match what {
            pyr_poker::game::Posting::SmallBlind => "small blind",
            pyr_poker::game::Posting::BigBlind => "big blind",
            pyr_poker::game::Posting::Ante => "ante",
            pyr_poker::game::Posting::Straddle => "straddle",
        }, chips_text(*amount)),
        Event::Dealt { cards: cs, .. } if streamer => format!("You're dealt {} cards (hidden: streamer mode)", cs.len()),
        Event::Dealt { cards: cs, .. } => format!("You're dealt {}", cards(cs)),
        Event::DealtFaceDown { .. } => return None,
        Event::Acted { seat, action, amount, .. } => match action {
            Action::Fold => format!("{} folds", name(seat)),
            Action::Check => format!("{} checks", name(seat)),
            Action::Call => format!("{} calls {}", name(seat), chips_text(*amount)),
            Action::Raise { to } => format!("{} raises to {}", name(seat), chips_text(*to)),
            Action::AllIn => format!("{} is all in", name(seat)),
        },
        Event::Returned { seat, amount } => format!("{} gets {} back (not called)", name(seat), chips_text(*amount)),
        Event::Street { street, board, .. } => format!("{}: {}", street.name(), cards(board)),
        Event::Turn { .. } => return None,
        Event::Shown { seat, cards: cs, hand } => format!("{} shows {} {}", name(seat), cards(cs), if hand.is_empty() { String::new() } else { format!("({hand})") }),
        Event::Mucked { seat } => format!("{} doesn't show", name(seat)),
        Event::Won { seats: ws, amounts, hand, .. } => {
            let who: Vec<String> = ws.iter().zip(amounts).map(|(s, a)| format!("{} wins {}", name(s), chips_text(*a))).collect();
            format!("{}{}", who.join(", "), hand.as_ref().map(|h| format!(" with {h}")).unwrap_or_default())
        }
        Event::HandEnded { rake, .. } if *rake > 0 => format!("Rake {} (5% of the pot, at most 3 big blinds), into the Pyr Friday Night prize pool", chips_text(*rake)),
        Event::HandEnded { .. } => return None,
    })
}

pub(crate) fn dashed_circle(p: &egui::Painter, c: Pos2, r: f32, stroke: Stroke) {
    let n = 24;
    for i in 0..n {
        if i % 2 == 1 {
            continue;
        }
        let a0 = i as f32 / n as f32 * TAU;
        let a1 = (i + 1) as f32 / n as f32 * TAU;
        p.line_segment([c + Vec2::angled(a0) * r, c + Vec2::angled(a1) * r], stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_poker::cards::parse_cards;

    /// What a bot says is on the page whole, at every size of window and with any number of seats, and never on the name or the chips of whoever
    /// says it, nor on their face. (Dec 25: "And so our hero takes the pot" was over who the hero was, and what they had.)
    #[test]
    fn a_bots_words_are_never_on_its_name() {
        for (w, h) in [(700.0, 520.0), (900.0, 600.0), (1100.0, 700.0), (1290.0, 900.0), (1600.0, 1000.0), (2200.0, 1100.0), (1000.0, 1400.0)] {
            for log in [0.0, LOG_W] {
                if w - log < 600.0 {
                    continue;
                }
                let full = Rect::from_min_size(pos2(90.0, 30.0), vec2(w, h));
                for (n, percent) in (2..=9).flat_map(|n| [100, 130, 200].map(|p| (n, p))) {
                    // (Made bigger, a page has the room a table needs: `casino::size::room_for`.)
                    if percent > 100 && (w < 860.0 || h < 640.0) {
                        continue;
                    }
                    let (lay, area, _) = arranged(full, full.top() + 56.0, log, n, 0, grown(percent, n));
                    let z = lay.w.max(1.0);
                    let all = There { seats: (0..n).map(|i| (i, Part::In)).collect(), board: 5, won: Vec::new() };
                    for lines in 1..=3 {
                        for seat in 1..n {
                            let size = vec2(words_wide(&lay, seat) + 26.0, lines as f32 * 18.5 + 16.0) * z;
                            let (r, tail) = words_at(&lay, seat, size, area, &all);
                            let (k, at) = (lay.k, lay.seat(seat) - vec2(0.0, 5.0 * lay.k));
                            let plate = plate_at(&lay, at, 49.0 * k);
                            let face = Rect::from_center_size(at, vec2(80.0, 80.0) * k);
                            let said = format!("{w} by {h} at {percent}%, log {log}, seat {seat} of {n}, {lines} lines: {r:?}");
                            // (Nor on the face of whoever deals, in a window with room to be anywhere else.)
                            if k >= 1.0 && log == 0.0 && n <= 6 && percent == 100 {
                                let deals = Rect::from_center_size(lay.stand() - vec2(0.0, 80.0 * k), vec2(76.0, 76.0) * k);
                                assert!(!r.intersects(deals), "{said} is over the dealer at {deals:?}");
                            }
                            assert!(area.expand(1.0).contains_rect(r), "{said} isn't all on the page {area:?}");
                            assert!(!r.intersects(plate) && !r.intersects(face), "{said} is over them, at {at:?}");
                            // (Nor on anybody else's name and chips, nor most of a face: "And so our hero takes the pot" was over Onyx's next.)
                            if k >= 1.0 && log == 0.0 && n <= 6 && percent == 100 {
                                for other in (0..n).filter(|o| *o != seat) {
                                    let there = lay.seat(other) - vec2(0.0, 5.0 * k);
                                    let name = plate_at(&lay, there, 49.0 * k);
                                    let their = Rect::from_center_size(there, vec2(60.0, 60.0) * k);
                                    assert!(!r.intersects(their) && !r.intersects(Rect::from_center_size(name.center(), vec2(114.0, 46.0) * k)), "{said} is over what's written at {name:?}, {other}'s, or their face");
                                    // (A corner of the plate it's on, at the most.)
                                    let on = name.intersect(r);
                                    assert!(!on.is_positive() || on.area() < 0.1 * name.area(), "{said} is over {:.0}% of {other}'s name", 100.0 * on.area() / name.area());
                                }
                            }
                            assert!(!r.contains(tail) && r.distance_to_pos(tail) < 40.0 * z, "{said}: its tail's at {tail:?}");
                        }
                    }
                    // Down to a word, and as small as it is while it's popping up: its tail comes out of its side, whatever there is of that. (It stopped
                    // all of Pyr: one line, at that size, is lower than the margins its tail keeps to.)
                    for wide in [6.0, 14.0, 40.0, 130.0, 206.0] {
                        for lines in 1..=3 {
                            for seat in 1..n {
                                let size = vec2(wide + 26.0, lines as f32 * 18.5 + 16.0) * z;
                                let (r, tail) = words_at(&lay, seat, size, area, &all);
                                for pop in [0.85, 0.93, 1.0] {
                                    let r = Rect::from_center_size(r.center(), size * pop);
                                    let foot = tail_foot(r, tail, z);
                                    assert!(foot.iter().all(|q| r.expand(9.0 * z).contains(*q)) && r.contains(foot[0] + (foot[1] - foot[0]) / 2.0), "{r:?}: {foot:?}, for {tail:?}");
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// What I've bet isn't under what I've just done ("All in 3,955" was over the chips and how many they were), nor on the board, my face or anybody's name,
    /// and it's on the cloth: in every window, with any number of seats.
    #[test]
    fn my_bet_is_clear_of_what_i_did() {
        for (w, h) in [(860.0, 640.0), (1100.0, 700.0), (1290.0, 900.0), (1600.0, 1000.0), (2200.0, 1100.0), (1000.0, 1400.0), (2250.0, 1390.0)] {
            for (n, percent) in (2..=9).flat_map(|n| [100, 130, 200].map(|p| (n, p))) {
                if percent > 100 && (w < 860.0 || h < 640.0) {
                    continue;
                }
                let full = Rect::from_min_size(pos2(90.0, 30.0), vec2(w, h));
                let (lay, ..) = arranged(full, full.top() + 56.0, 0.0, n, 0, grown(percent, n));
                let (k, me) = (lay.k, lay.seat(0) - vec2(0.0, 5.0 * lay.k));
                // (With a character of mine or without.)
                for who in [true, false] {
                    let bet = Rect::from_center_size(bet_at(&lay, 0, who), BET * lay.w);
                    let said = format!("{w} by {h} at {percent}%, {n} seats, a character {who}: {bet:?}");
                    assert!(bet.top() >= board_foot(&lay), "{said} is on the board, which ends at {}", board_foot(&lay));
                    let did = did_at(&lay, 0);
                    assert!(!bet.intersects(did), "{said} is under {did:?}");
                    assert!(!bet.intersects(Rect::from_center_size(me, vec2(98.0, 98.0) * k)), "{said} is on my face");
                    assert!(bet.bottom() < super::super::felt::on_oval(lay.c, lay.a, lay.b, std::f32::consts::FRAC_PI_2).y, "{said} is off the cloth");
                    for other in 1..n {
                        let name = plate_at(&lay, lay.seat(other) - vec2(0.0, 5.0 * k), 49.0 * k);
                        assert!(!bet.intersects(name), "{said} is on {other}'s name at {name:?}");
                    }
                    // Nor on the room's name, printed over my head.
                    if let Some((y, high)) = print_at(&lay) {
                        let name = Rect::from_center_size(pos2(lay.c.x, y), vec2(320.0, 32.0) * (high / 34.0).clamp(0.6, 1.25));
                        assert!(!bet.intersects(name), "{said} is on the room's name at {name:?}");
                    }
                }
                // Everybody else's, with what's read made bigger: on nobody's name or face, nor the board.
                if percent > 100 && n <= 6 {
                    let minds: Vec<_> = in_the_way(&lay, &(0..n).collect::<Vec<_>>(), 5.0).into_iter().filter(|m| m.1 >= 3.0).map(|m| m.0.shrink(5.0 * lay.w)).collect();
                    for other in 1..n {
                        let bet = Rect::from_center_size(bet_at(&lay, other, true), BET * lay.w);
                        assert!(minds.iter().all(|m| !m.intersects(bet)), "{w} by {h} at {percent}%, {n} seats: {other}'s bet at {bet:?} is on {:?}", minds.iter().find(|m| m.intersects(bet)));
                    }
                    let plates: Vec<_> = (0..n).map(|i| plate_at(&lay, lay.seat(i) - vec2(0.0, 5.0 * k), 49.0 * k)).collect();
                    for i in 0..n {
                        assert!((0..i).all(|j| !plates[i].intersects(plates[j])), "{w} by {h} at {percent}%, {n} seats: {i}'s name is on another");
                    }
                }
            }
        }
    }

    /// The casino's news comes at the page's top right with room for it over whoever sits there: more than one card at once is never on anybody.
    #[test]
    fn news_leaves_everybody_to_be_seen() {
        for (w, h) in [(860.0, 640.0), (860.0, 764.0), (968.0, 664.0), (1100.0, 700.0), (1290.0, 976.0), (1500.0, 720.0), (1900.0, 1060.0), (2392.0, 1350.0)] {
            for n in 2..=9 {
                let full = Rect::from_min_size(pos2(90.0, 30.0), vec2(w, h));
                let (lay, area, _) = arranged(full, full.top() + 56.0, 0.0, n, 0, grown(100, n));
                let clear = clear_to(&lay, area.right(), |_| true) - full.top();
                let many = crate::casino::news::at_once(clear);
                assert!((1..=3).contains(&many) && (many == 1 || 70.0 + many as f32 * 108.0 - 10.0 <= clear), "{w} by {h}, {n} seats: {many} over {clear}");
                // (An empty seat has nobody to be seen.)
                assert!(clear_to(&lay, area.right(), |i| i == 0) >= clear + full.top());
            }
        }
    }

    /// Nobody's name is on anybody else's, nor on their face, in every window and with any number of seats, the hand log open or shut. (At a full table two of
    /// them had a fifth of their face under the name beside them, and a third made bigger.) And the clock, with the way to more time, is on the page.
    #[test]
    fn everybody_has_room_of_their_own() {
        // (All of what's wrong at once, not the first of it.)
        let mut wrong: Vec<String> = Vec::new();
        macro_rules! check {
            ($ok:expr, $($what:tt)*) => {
                if !$ok {
                    wrong.push(format!($($what)*));
                }
            };
        }
        for (w, h) in [(860.0, 640.0), (968.0, 776.0), (1100.0, 700.0), (1290.0, 900.0), (1300.0, 800.0), (1600.0, 1000.0), (1900.0, 1060.0), (2250.0, 1390.0), (1000.0, 1400.0)] {
            for (((n, percent), log), held) in (2..=9).flat_map(|n| [100, 130, 200].map(|p| (n, p))).flat_map(|t| [(t, 0.0), (t, LOG_W)]).flat_map(|t| [(t, 2), (t, 4)]) {
                let full = Rect::from_min_size(pos2(90.0, 30.0), vec2(w, h));
                let (mut lay, area, _) = arranged(full, full.top() + 56.0, log, n, 0, grown(percent, n));
                lay.held = held;
                let (k, said) = (lay.k, format!("{w} by {h} at {percent}%, {n} seats, log {log}, {held} cards each"));
                // (As far as "Use time bank" goes to the left of what I play with; the words are narrower.)
                let bank = area.right() - EDGE - (MOVES + 24.0 + 146.0) * lay.w;
                check!(bank >= area.left() + if log > 0.0 && w < 1_100.0 { 0.0 } else { EDGE }, "{said}: the way to more time begins at {bank}, the page at {}", area.left());
                // (The board's cards are under nobody's name; and no smaller for it but beside the log, in a small window.)
                for (i, c) in (0..n).flat_map(|i| (0..5).map(move |c| (i, c))) {
                    let name = plate_at(&lay, lay.seat(i) - vec2(0.0, 5.0 * k), 49.0 * k);
                    check!(!name.intersects(board_place(&lay, c)), "{said}: {i}'s name is on the board's card {c}");
                }
                let usual = (lay.a.min(lay.b / 0.47) * 0.22).clamp(60.0, 150.0);
                check!(board_card(&lay) == usual || log > 0.0 && w - log < 700.0 && board_card(&lay) > 48.0, "{said}: the board's cards are {} wide, not {usual}", board_card(&lay));
                // (What anybody shows is all on the page; at the ends of a full table some of it went off it, or under the log.)
                for i in 1..n {
                    let shows = shown_at(&lay, i, cards_side(&lay, i));
                    check!(area.contains_rect(shows), "{said}: what {i} shows is at {shows:?}, the page {area:?}");
                    let face = Rect::from_center_size(lay.seat(i) - vec2(0.0, 5.0 * k), vec2(80.0, 80.0) * k);
                    let over = shows.intersect(face);
                    check!(!over.is_positive() || over.area() < 0.30 * face.area(), "{said}: what {i} shows is on {:.0}% of their own face", 100.0 * over.area() / face.area());
                }
                // (Beside the log in a small window there's less of a table than its least: they come nearer to each other there.)
                if log > 0.0 && w - log <= 700.0 {
                    continue;
                }
                let at: Vec<Pos2> = (0..n).map(|i| lay.seat(i) - vec2(0.0, 5.0 * k)).collect();
                let names: Vec<Rect> = at.iter().map(|q| plate_at(&lay, *q, 49.0 * k)).collect();
                // (Nor is whoever deals before anybody.)
                let deals = Rect::from_center_size(lay.stand() - vec2(0.0, 50.0 * k), vec2(90.0, 120.0) * k);
                for (i, q) in at.iter().enumerate() {
                    let over = deals.intersect(Rect::from_center_size(*q, vec2(80.0, 80.0) * k));
                    check!(!over.is_positive() || over.area() < 0.06 * 6_400.0 * k * k, "{said}: whoever deals is on {:.0}% of {i}'s face", 100.0 * over.area() / (6_400.0 * k * k));
                }
                for (i, j) in (0..n).flat_map(|i| (0..n).map(move |j| (i, j))).filter(|(i, j)| i != j) {
                    let face = Rect::from_center_size(at[j], vec2(80.0, 80.0) * k);
                    let on = names[i].intersect(face);
                    check!(!on.is_positive() || on.area() < 0.02 * face.area(), "{said}: {i}'s name covers {:.0}% of {j}'s face", 100.0 * on.area() / face.area());
                    let over = names[i].intersect(names[j]);
                    check!(!over.is_positive() || over.area() < 0.03 * names[i].area(), "{said}: {i}'s name is on {j}'s");
                }
                // (What each of them shows is off everybody else's, and off their face and what's written on their name; up to six at a table it's towards the middle.)
                for (i, j) in (1..n).flat_map(|i| (1..n).map(move |j| (i, j))).filter(|(i, j)| i != j) {
                    let shows = shown_at(&lay, i, cards_side(&lay, i)).shrink(3.0 * k);
                    check!(n > 6 || held > 2 || log > 0.0 || (lay.c.x - at[i].x).abs() < 40.0 || cards_side(&lay, i) == (lay.c.x - at[i].x).signum(), "{said}: {i}'s cards are on the outside");
                    let written = Rect::from_center_size(names[j].center(), vec2(120.0, 46.0) * lay.w);
                    for (whose, off) in [("cards", shown_at(&lay, j, cards_side(&lay, j)).shrink(3.0 * k)), ("face", Rect::from_center_size(at[j], vec2(74.0, 74.0) * k)), ("name", written)] {
                        let over = shows.intersect(off);
                        check!(!over.is_positive() || over.area() < 0.02 * off.area(), "{said}: what {i} shows is on {:.0}% of {j}'s {whose}", 100.0 * over.area() / off.area());
                    }
                }
                // (My cards beside me, two or Omaha's four, and under them how good they are: off what's written on the name beside them, off the face over it and
                // off the cards they have. Two were over half of those at a big table, and four over a quarter of the face.)
                for (j, name) in names.iter().enumerate().skip(1) {
                    let face = Rect::from_center_size(at[j], vec2(80.0, 80.0) * k);
                    let written = Rect::from_center_size(name.center(), vec2(120.0, 46.0) * lay.w);
                    let theirs = shown_at(&lay, j, cards_side(&lay, j)).shrink(6.0 * k);
                    let (cards, good) = (my_cards(&lay, 0, held), how_good(&lay, 0, held, area.bottom(), area.right() - 10.0));
                    for (what, mine, whose, off) in [("cards", cards, "name", written), ("cards", cards, "face", face), ("cards", cards, "cards", theirs), ("chances", good, "name", written), ("chances", good, "face", face)] {
                        let over = mine.intersect(off);
                        check!(!over.is_positive() || over.area() < 0.06 * off.area(), "{said}, {held} in hand: my {what} cover {:.0}% of {j}'s {whose}", 100.0 * over.area() / off.area());
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} things:\n{}", wrong.len(), wrong.join("\n"));
        // (One after another, the same on both sides, and the first of them at the bottom.)
        let nine = round(600.0, 280.0, 9);
        assert!(nine[0] == 0.0 && nine.windows(2).all(|w| w[1] > w[0]) && (1..9).all(|i| (nine[i] + nine[9 - i] - 1.0).abs() < 0.01), "{nine:?}");
        assert_eq!(round(600.0, 280.0, 4), [0.0, 0.25, 0.5, 0.75]);
    }

    /// What's been worked out for one table isn't taken for another's.
    #[test]
    fn a_place_is_that_tables_own() {
        let lay = |w: f32| arranged(Rect::from_min_size(Pos2::ZERO, vec2(w, 900.0)), 56.0, 0.0, 6, 0, 1.0).0;
        let (one, other, all) = (lay(1_300.0), lay(1_600.0), [0, 1, 2, 3, 4, 5]);
        for (l, i) in [(&one, 2), (&other, 2), (&one, 4), (&one, 2), (&other, 4)] {
            assert_eq!(bet_at(l, i, true), bets_found(l)[i]);
            assert_eq!(bet_at(l, i, false), least(&bet_places(l, i, false), |_| 0.0).1);
            for seated in [&all[..], &all[..3]] {
                assert_eq!((button_at(l, i, false, seated), button_at(l, i, true, seated)), (button_found(l, i, false, seated), button_found(l, i, true, seated)));
            }
        }
    }

    /// Whoever deals is seen down to their collar at every table there can be: Mr. Wrinkles was a cat's head lying on the rail (Dec 29). They're under the page's
    /// bar, and where their picture ends is behind the table.
    #[test]
    fn whoever_deals_is_more_than_a_head() {
        let mut wrong = Vec::new();
        macro_rules! check { ($ok:expr, $($said:tt)*) => { if !$ok { wrong.push(format!($($said)*)); } } }
        for (w, h) in [(860.0, 640.0), (1000.0, 640.0), (1152.0, 720.0), (1290.0, 920.0), (1600.0, 1000.0), (2100.0, 1200.0), (2560.0, 1000.0)] {
            for (n, percent) in (2..=9).flat_map(|n| [100, 130, 160].map(|p| (n, p))) {
                let full = Rect::from_min_size(pos2(40.0, 30.0), vec2(w, h));
                let (lay, ..) = arranged(full, full.top() + 56.0, 0.0, n, 0, grown(percent, n));
                let (rail, high) = lay.behind();
                let said = format!("{w} x {h}, {n} seats at {percent}%");
                check!(rail.y - high >= full.top() + 56.0 + 5.0, "{said}: their hat's on the page's bar");
                check!(high >= 54.0 * lay.k, "{said}: {:.0} of them over the rail at a table {:.2} its own size", high, lay.k);
                let r = super::super::felt::rail(lay.a);
                for who in &pyr_poker::avatars::DEALERS {
                    let (all, collar) = super::super::cast::dealt_by(who.key, high, lay.k);
                    check!(collar * all < high - 0.02 * all, "{said}: {}'s collar is under the rail", who.name);
                    // (As wide as the widest of them is, their arms out.)
                    for x in [-0.28f32, 0.0, 0.28] {
                        let edge = super::super::felt::top_at(lay.c, lay.a + r, lay.b + r, rail.x + x * all);
                        check!(rail.y - high + super::super::cast::HIP * all > edge + 3.0, "{said}: {}'s picture ends over the table's edge", who.name);
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} things:\n{}", wrong.len(), wrong[..wrong.len().min(40)].join("\n"));
    }

    /// What somebody showed is on nothing, however long it is, how many there are and how big the letters: under the plate it lay on the price on their head at
    /// every Bounty table, and with bigger letters on the pot (whoever's across from me, always, with two), a neighbour's picture or plate, or behind the bar.
    #[test]
    fn what_they_showed_is_on_nothing() {
        let mut wrong = Vec::new();
        for (w, h) in [(860.0, 640.0), (1100.0, 700.0), (1290.0, 900.0), (1600.0, 1000.0), (2200.0, 1100.0), (1000.0, 1400.0), (2250.0, 1390.0), (1520.0, 928.0), (770.0, 800.0)] {
            for (n, percent) in (2..=9).flat_map(|n| [100, 115, 130, 150, 175, 200].map(|p| (n, p))) {
                if percent > 100 && (w < 860.0 || h < 640.0) {
                    continue;
                }
                let full = Rect::from_min_size(pos2(90.0, 30.0), vec2(w, h));
                let (lay, ..) = arranged(full, full.top() + 56.0, 0.0, n, 0, grown(percent, n));
                let (k, z) = (lay.k, lay.w);
                let said: Vec<Rect> = (0..n).map(|i| said_place(&lay, i, 1e4)).collect();
                let plate = |i: usize| plate_at(&lay, lay.seat(i) - vec2(0.0, 5.0 * k), 49.0 * k);
                let face = |i: usize| Rect::from_center_size(lay.seat(i) - vec2(0.0, 5.0 * k), Vec2::splat(98.0 * k));
                for i in 0..n {
                    let r = said[i];
                    let mut others: Vec<(String, Rect, f32)> = vec![("the pot".into(), pot_at(&lay), 0.0)];
                    others.extend((0..5).map(|c| (format!("the board's card {c}"), board_place(&lay, c), 0.0)));
                    // (Their own: the price on their head, which is at the plate's foot, and what they showed: beside them, or over their own picture.)
                    others.push(("the price on their head".into(), Rect::from_center_size(plate(i).center_bottom() + vec2(0.0, 2.0 * z), vec2(170.0, 16.0) * z), 0.0));
                    if i != lay.bottom {
                        others.push(("their own cards".into(), shown_at(&lay, i, cards_side(&lay, i)), 0.0));
                    }
                    for hole in [2, 4] {
                        let (wide, apart) = shown_card(hole);
                        let size = vec2(wide + apart * (hole as f32 - 1.0), 1.4 * wide) * k;
                        others.push((format!("their own {hole} cards, over their picture"), Rect::from_center_size(lay.seat(i) - vec2(0.0, 14.0 * k), size), 0.0));
                    }
                    for j in (0..n).filter(|j| *j != i) {
                        others.push((format!("{j}'s plate"), plate(j), 0.0));
                        others.push((format!("{j}'s picture"), face(j), 0.0));
                        others.push((format!("what {j} showed"), said[j], 0.0));
                        // (At a full table the next one's cards begin there: it's over a corner of them, never over what they are.)
                        if j != lay.bottom {
                            others.push((format!("{j}'s cards"), shown_at(&lay, j, cards_side(&lay, j)), if n == 9 { 27.0 * z } else { 0.0 }));
                        }
                    }
                    for (what, there, may) in &others {
                        let on = r.intersect(*there);
                        if on.is_positive() && on.width() > may + 0.5 && on.height() > 0.5 {
                            wrong.push(format!("{w} by {h} at {percent}%, {n} seats: what {i} showed is on {what}, {:.0} by {:.0}", on.width() / z, on.height() / z));
                        }
                    }
                    if !lay.page.contains_rect(r) {
                        wrong.push(format!("{w} by {h} at {percent}%, {n} seats: what {i} showed goes off the page"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} things:\n{}", wrong.len(), wrong[..wrong.len().min(40)].join("\n"));
    }

    /// And all of it is there, whatever they have: no word cut, none too small beside the rest of the plate.
    #[test]
    fn whatever_they_showed_fits_its_place() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let names = |i: usize| ["Twos", "Threes", "Fours", "Fives", "Sixes", "Sevens", "Eights", "Nines", "Tens", "Jacks", "Queens", "Kings", "Aces"][i];
        let mut said: Vec<String> = (0..13).flat_map(|a| (0..13).filter(move |b| *b != a).flat_map(move |b| [format!("Full House, {} over {}", names(a), names(b)), format!("Two Pair, {} and {}", names(a), names(b))])).collect();
        said.extend(["Straight Flush, Queen high", "Three of a Kind, Queens", "Four of a Kind, Queens", "Royal Flush", "Pair of Tens", "Ace High", "Ace-Queen offsuit"].map(String::from));
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for (w, h, n) in [(860.0, 640.0, 9), (1290.0, 900.0, 6), (2250.0, 1390.0, 2)] {
                let full = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h));
                let (lay, ..) = arranged(full, 56.0, 0.0, n, 0, 1.0);
                for name in &said {
                    let words = said_words(&p, &lay, name);
                    let r = said_place(&lay, 1, words.size().x);
                    assert_eq!(words.text(), name);
                    assert!(words.size().x + 0.9 * SAID_AIR * lay.w <= r.width() && words.size().y <= r.height(), "{name:?} is {:?} in {:?}", words.size(), r.size());
                    assert!(r.width() <= 170.0 * lay.w + 0.01, "{name:?}");
                    let size = words.job.sections[0].format.font_id.size / lay.w;
                    assert!(size >= if name.starts_with("Full") { 9.5 } else { 10.4 }, "{name:?} is written at {size:.1}");
                }
            }
        });
    }

    /// The dealer's button is on nobody's cards, name, chips or bet, nor on the board, wherever it is: at the sides it lay on cards that were being shown. And
    /// nobody's bet is on anybody else's (at a full table two were in the same place, and the button on a third).
    #[test]
    fn the_button_is_on_nothing() {
        for (w, h) in [(860.0, 640.0), (1100.0, 700.0), (1287.0, 952.0), (1290.0, 900.0), (1600.0, 1000.0), (1900.0, 1060.0), (2200.0, 1100.0), (1000.0, 1400.0), (2250.0, 1390.0)] {
            for (n, percent) in (2..=9).flat_map(|n| [100, 200].map(|p| (n, p))) {
                if percent > 100 && (w < 860.0 || h < 640.0) {
                    continue;
                }
                let full = Rect::from_min_size(pos2(90.0, 30.0), vec2(w, h));
                let (lay, ..) = arranged(full, full.top() + 56.0, 0.0, n, 0, grown(percent, n));
                let k = lay.k;
                let seated: Vec<usize> = (0..n).collect();
                // (Nobody's bet is on anybody else's, nor, at a full table, on the pot.)
                let bets: Vec<Rect> = seated.iter().map(|o| Rect::from_center_size(bet_at(&lay, *o, true), BET * lay.w)).collect();
                for (i, j) in (0..n).flat_map(|i| (0..i).map(move |j| (i, j))) {
                    let on = bets[i].intersect(bets[j]);
                    assert!(!on.is_positive() || on.area() < 0.08 * bets[i].area(), "{w} by {h} at {percent}%, {n} seats: {i}'s bet is on {j}'s: {:.0}% of it", 100.0 * on.area() / bets[i].area());
                }
                for i in (0..n).filter(|_| n > 6) {
                    let on = bets[i].intersect(pot_at(&lay));
                    assert!(!on.is_positive() || on.area() < 0.08 * bets[i].area(), "{w} by {h} at {percent}%, {n} seats: {i}'s bet is on the pot: {:.0}% of it", 100.0 * on.area() / bets[i].area());
                    // (Nor is there any doubt whose it is.)
                    let name = |j: usize| plate_at(&lay, lay.seat(j) - vec2(0.0, 5.0 * k), 49.0 * k).center();
                    let to = |j: usize| (name(j) - bets[i].center()).length() / k;
                    let near = (0..n).filter(|j| *j != i).map(to).fold(f32::MAX, f32::min);
                    assert!(to(i) < near + 30.0, "{w} by {h} at {percent}%, {n} seats: {i}'s bet is {:.0} from their name, and {near:.0} from another", to(i));
                }
                for i in 0..n {
                    let at = button_at(&lay, i, i == 0, &seated);
                    let r = Rect::from_center_size(at, BUTTON * k);
                    // (All of it on somebody's name would be 4,600.)
                    let minds = button_minds(&lay, i, &seated);
                    let on = hidden(&minds, r, k);
                    assert!(on < 560.0, "{w} by {h} at {percent}%, {n} seats: {i}'s is on {:?}: {on}", minds.iter().filter(|m| m.0.intersects(r)).collect::<Vec<_>>());
                    let near = (0..n).min_by(|a, b| (lay.seat(*a) - at).length().total_cmp(&(lay.seat(*b) - at).length()));
                    assert_eq!(near, Some(i), "{w} by {h} at {percent}%, {n} seats: whose is it?");
                }
            }
        }
    }

    /// What a winner says is never over what they've won, all the way up it goes, whoever won and whoever else showed their hand; nor is that over their face or
    /// off the page. ("That'll do nicely." was right on the "+888".)
    #[test]
    fn what_a_winners_won_is_clear_of_their_words() {
        for (w, h) in [(860.0, 640.0), (1100.0, 700.0), (1290.0, 900.0), (1600.0, 1000.0), (2200.0, 1100.0), (2250.0, 1390.0), (1000.0, 1400.0)] {
            for (n, percent) in [2, 4, 6, 9].into_iter().flat_map(|n| [100, 200].map(|p| (n, p))) {
                let full = Rect::from_min_size(pos2(90.0, 30.0), vec2(w, h));
                let (lay, area, _) = arranged(full, full.top() + 56.0, 0.0, n, 0, grown(percent, n));
                let z = lay.w.max(1.0);
                // ("+88", "+1,240", "+1,240,500", in letters half as wide as they're high.)
                for (seat, letters) in (0..n).flat_map(|i| [3.0, 6.0, 10.0].map(|l| (i, l))) {
                    let much = vec2(0.47 * letters, 1.5) * won_size(&lay);
                    for (stands, rabbit) in [(true, false), (false, false), (true, true)] {
                        let won = won_all(&lay, seat, stands, rabbit, much);
                        let said = format!("{w} by {h} at {percent}%, seat {seat} of {n}, {letters} letters, rabbit {rabbit}: {won:?}");
                        assert!(area.expand(4.0).contains_rect(won), "{said}: isn't on the page {area:?}");
                        // (What stands up out of its ring is 1.42 of it high; whoever's at the top of a low page has it across their hat.)
                        let face = Rect::from_center_size(lay.seat(seat) - vec2(0.0, 5.0 * lay.k), Vec2::splat(74.0 * lay.k));
                        assert!(!won.shrink(3.0 * lay.k).intersects(face), "{said}: over their face {face:?}");
                        if seat == 0 {
                            continue;
                        }
                        for lines in 1..=3 {
                            let size = vec2(words_wide(&lay, seat) + 26.0, lines as f32 * 18.5 + 16.0) * z;
                            let there = There { seats: (0..n).map(|i| (i, if i == seat || i == (seat + 1) % n { Part::Shown } else { Part::Out })).collect(), board: 5, won: vec![won] };
                            let (r, _) = words_at(&lay, seat, size, area, &there);
                            let on = r.intersect(won);
                            let much = if on.is_positive() { on.area() / won.area() } else { 0.0 };
                            assert!(much < 0.06, "{said}: {lines} lines of words over {:.0}% of it, at {r:?}", much * 100.0);
                        }
                    }
                }
            }
        }
    }

    /// What's been won is in a stack once its chips have flown there, counted in: it only ever goes up for it, and comes to all of it. (It was there whole while the pot
    /// was still in the middle of the table.)
    #[test]
    fn a_win_counts_when_its_chips_get_there() {
        // (Two pots, the second won a moment after the first.)
        let at = |t: f32| stack_shown(1_750, &[(t, 1_250), (t - 0.2, 500)]);
        assert!(at(0.0) == 0 && at(WIN_HOLD + WIN_FLY - 0.01) == 0 && at(WIN_HOLD + WIN_FLY + 0.1) > 0);
        let all: Vec<u64> = (0..400).map(|n| at(n as f32 / 100.0)).collect();
        assert!(all.windows(2).all(|x| x[1] >= x[0]), "{all:?}");
        assert_eq!(at(WIN_HOLD + WIN_FLY + WIN_COUNT + 0.2), 1_750);
        assert!(stack_shown(900, &[]) == 900 && stack_shown(900, &[(1.0, 1_000)]) == 0);
    }

    /// The gold round a winner's picture is under their badges and their name: drawn with the winnings, last of all, it went through "GAME MASTER" and the top of
    /// "Blue" for the five seconds it's there.
    #[test]
    fn a_winners_ring_is_under_their_name() {
        let part = |from: &str, to: &str| include_str!("table.rs").split(from).nth(1).and_then(|s| s.split(to).next()).unwrap().to_string();
        let seat = part("    fn seat(&mut self, ui", "\n    }\n");
        let ring = seat.find("won_gold(").expect("the seat draws it");
        for later in ["emblem::paint(", "seat.level.to_string()", "rank::emblem(", "emblem::label(", "level_tag("] {
            assert!(seat.find(later).is_some_and(|at| at > ring), "{later} is over it");
        }
        assert!(!part("    fn winners(&self", "\n    }\n").contains("circle_stroke("), "nothing's drawn round them once their name's there");
        // (And it comes and goes with what's told over them.)
        assert!([0.0, WIN_TOLD, 6.55, 9.0].iter().all(|k| gilded(*k) == 0.0) && gilded(WIN_TOLD + 0.5) == 1.0 && gilded(5.5) == 1.0);
    }

    /// A table's name and what it is have all their words or fewer of them, never half of one.
    #[test]
    fn a_tables_title_is_in_whole_words() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(egui::RawInput { max_texture_side: Some(8192), ..Default::default() }, |ctx| {
            let p = ctx.debug_painter();
            let sub = |room: f32| titled(&p, "Blue's table", "No Limit Hold'em 10/20 · hand #128", room).1.text().to_string();
            assert_eq!((sub(400.0).as_str(), sub(200.0).as_str()), ("No Limit Hold'em 10/20 · hand #128", "No Limit Hold'em 10/20"));
            let tourney = |room: f32| titled(&p, "Friday Night", "Level 3 · 50/100 ante 10 · 5 left · next 2:13", room).1.text().to_string();
            assert_eq!((tourney(400.0).as_str(), tourney(180.0).as_str()), ("Level 3 · 50/100 ante 10 · 5 left · next 2:13", "Level 3 · 50/100 ante 10"));
            for room in (60..400).step_by(10) {
                let (name, sub) = titled(&p, "Somebody's very own table", "No Limit Hold'em 10/20 · hand #128", room as f32);
                assert!(name.size().x <= room as f32 + 0.5 && sub.size().x <= room as f32 + 0.5);
            }
        });
    }

    /// What somebody did is gone by the time what they've won is told at the same place; till then, and with nothing won since, it's there as long as ever.
    #[test]
    fn what_somebody_did_lets_go_before_what_they_won() {
        for tenth in 0..30 {
            let k = tenth as f32 / 10.0;
            // (Won at once, half a second after, and after a second and a half.)
            for after in [0.0, 0.5, 1.5] {
                let shown = done_still(k + after, Some(k));
                assert!(k < WIN_TOLD || shown == 0.0, "{shown} of it {k} s after the win");
                assert!(shown <= done_still(k + after, None));
            }
        }
        assert!(done_still(0.5, None) == 1.0 && done_still(1.5, None) == 1.0 && done_still(2.2, None) < 0.001);
        assert!(done_still(0.9, Some(0.8)) == 1.0 && (0.3..0.7).contains(&done_still(1.3, Some(1.2))));
    }

    /// A hand's over and two of them show what they had, everybody else out of it: what the winner says is on none of what it was won with, the board's corners
    /// or the two hands, where anybody who's out of it could be talked over instead. And it stays where it began, whatever's dealt meanwhile.
    #[test]
    fn a_winners_words_leave_the_cards_to_be_read() {
        for (w, h) in [(1290.0, 900.0), (1600.0, 1000.0), (2200.0, 1100.0), (2250.0, 1390.0)] {
            for (n, percent) in [6, 9].into_iter().flat_map(|n| [100, 200].map(|p| (n, p))) {
                let full = Rect::from_min_size(pos2(90.0, 30.0), vec2(w, h));
                let (lay, area, _) = arranged(full, full.top() + 56.0, 0.0, n, 0, grown(percent, n));
                let (k, z) = (lay.k, lay.w.max(1.0));
                for (seat, other) in (1..n).flat_map(|i| (1..n).map(move |j| (i, j))).filter(|(i, j)| i != j) {
                    let there = There { seats: (0..n).map(|i| (i, if i == seat || i == other { Part::Shown } else { Part::Out })).collect(), board: 5, won: Vec::new() };
                    let size = vec2(words_wide(&lay, seat) + 26.0, 3.0 * 18.5 + 16.0) * z;
                    let (r, _) = words_at(&lay, seat, size, area, &there);
                    let said = format!("{w} by {h} at {percent}%, seat {seat} of {n}, {other}'s shown too");
                    let on = |q: Rect| { let o = r.intersect(q); if o.is_positive() { o.area() / q.area() } else { 0.0 } };
                    for i in 0..5 {
                        let card = board_place(&lay, i);
                        let corner = on(Rect::from_min_size(card.min, card.size() * vec2(0.42, 0.55)));
                        // (Its number's in the first third of that.)
                        assert!(corner < 0.45, "{said}: over {:.0}% of the corner of the board's card {i}", corner * 100.0);
                    }
                    for j in [seat, other] {
                        let hand = on(shown_at(&lay, j, cards_side(&lay, j)).shrink(3.0 * k));
                        assert!(hand < 0.1, "{said}: over {:.0}% of what {j} shows", hand * 100.0);
                    }
                }
                let at = Instant::now();
                let first = said_at(&lay, 1, at, || (Rect::from_min_size(pos2(5.0, 6.0), vec2(10.0, 10.0)), pos2(1.0, 2.0)));
                assert_eq!(said_at(&lay, 1, at, || unreachable!()), first);
                assert_ne!(said_at(&lay, 1, at + Duration::from_millis(1), || (Rect::from_min_size(pos2(7.0, 8.0), vec2(10.0, 10.0)), pos2(1.0, 2.0))), first);
            }
        }
    }

    /// What's under the table and what's printed on it have room of their own, in every window: the emotes end before the clock's words begin, and the room's
    /// name is between the board and my cards.
    #[test]
    fn nothing_runs_into_the_next_thing() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for ((w, h), percent) in [(700.0, 520.0), (820.0, 640.0), (1287.0, 952.0), (990.0, 700.0), (1100.0, 700.0), (1290.0, 900.0), (1600.0, 1000.0), (2200.0, 1100.0), (1000.0, 1400.0), (2250.0, 1390.0)].into_iter().flat_map(|s| [100, 130, 200].map(|p| (s, p))) {
                if percent > 100 && (w < 860.0 || h < 640.0) {
                    continue;
                }
                let full = Rect::from_min_size(pos2(90.0, 30.0), vec2(w, h));
                let (lay, ..) = arranged(full, full.top() + 56.0, 0.0, 6, 0, grown(percent, 6));
                let z = lay.w;
                let said = p.layout_no_wrap("30s · time bank 120s".into(), theme::bold_font(16.0 * z), Color32::WHITE).size().x;
                let clock = w - EDGE - (MOVES + 24.0) * z - said;
                match crate::casino::emotes::fit(for_emotes(w, z, false), 46.0) {
                    Some(quick) => {
                        assert!(EDGE + (quick + 1) as f32 * 52.0 < clock, "{w} by {h} at {percent}%: {quick} emotes, and the clock's words from {clock}");
                        assert!(w < 1_250.0 || percent > 100 || quick == 6, "{w} by {h}: only {quick}");
                    }
                    None => assert!(w < 900.0 && percent > 100, "no emotes at {w} by {h}, {percent}%"),
                }
                assert!(percent > 100 || !matches!(w as u32, 1_287 | 2_250) || print_at(&lay).is_some(), "{w} by {h}: no room for the room's name");
                if let Some((y, high)) = print_at(&lay) {
                    let r = super::super::felt::print(&p, pos2(lay.c.x, y), high, "PYR CASINO", "The Tavern · No Limit Hold'em 25/50");
                    assert!(r.top() >= board_foot(&lay) && r.bottom() <= lay.seat(0).y - 115.0 * lay.k, "{w} by {h} at {percent}%: {r:?}, the board ends at {}", board_foot(&lay));
                }
            }
            assert_eq!([700.0, 660.0, 600.0].map(|w| crate::casino::emotes::fit(for_emotes(w, 0.7, true), 46.0)), [Some(1), Some(0), None], "out of chips, beside the way to buy in again");
        });
    }

    /// "Rabbit hunt" is under the board and over nothing of mine: my cards (two of them, or Omaha's four) lie up against it once I've folded, and it was over the
    /// end of them. It's on the cloth still, and in the middle where nothing's in its way.
    #[test]
    fn rabbit_hunt_is_clear_of_my_cards() {
        let mut moved = 0;
        for (w, h) in [(1_287.0, 919.0), (1_287.0, 744.0), (2_250.0, 1_410.0), (1_700.0, 1_000.0), (640.0, 900.0), (640.0, 460.0), (900.0, 640.0)] {
            for (n, held) in (2..=9).flat_map(|n| [(n, 2), (n, 4)]) {
                let full = Rect::from_min_size(pos2(312.0, 32.0), vec2(w, h));
                let (lay, area, _) = arranged(full, full.top() + 56.0, 0.0, n, 0, grown(100, n));
                let cards = my_cards(&lay, 0, held);
                let (alone, mine) = (rabbit_at(&lay, None), rabbit_at(&lay, Some(cards)));
                assert!((alone.center().x - lay.c.x).abs() < 0.01 && alone.top() >= board_foot(&lay));
                assert!(!mine.intersects(cards), "{w} by {h}, {n} seats, {held} cards: {mine:?} over {cards:?}");
                assert!(area.contains_rect(mine) && mine.left() > lay.c.x - lay.a * 0.8, "{w} by {h}, {n} seats: {mine:?}");
                moved += usize::from(mine != alone);
            }
        }
        assert!(moved > 0, "nowhere it was in the way");
    }

    /// An all-in has its odds from when the cards are turned over till the pot's pushed, for both of them, and at no other time: nobody's told anything their eyes
    /// don't (before that there's a hand face down in it), and it isn't said of a hand that's over. Whoever has more: with chips nobody called going back between
    /// the river and the pot, the pot was pushed as the river came.
    #[test]
    fn the_odds_are_there_while_an_all_in_runs() {
        for stacks in [[1000, 1000], [1000, 640], [640, 1000]] {
            an_all_in(stacks);
        }
        // (What's all but sure isn't sure.)
        assert_eq!([0.0, 0.002, 0.2727, 0.5, 0.998, 1.0].map(in_a_hundred), ["0%", "1%", "27%", "50%", "99%", "100%"]);
    }

    fn an_all_in(stacks: [u64; 2]) {
        use pyr_engine::poker::PokerState;
        use pyr_poker::game::Rules;
        use pyr_poker::room::{RUNOUT_FIRST_MS, RUNOUT_SHOW_MS, RUNOUT_STREET_MS, RUNOUT_WIN_MS, Rcpt, Room};
        let mut room = Room::new(1, "T", "alice", Rules::holdem(5, 10, 3), Default::default()).unwrap();
        let mut rng = pyr_poker::fair::Stream::new(pyr_poker::fair::seed_from(3));
        let (mut ps, t0) = (PokerState::default(), Instant::now());
        ps.apply(room.watch("alice"), t0);
        let feed = |out: pyr_poker::room::Output, ps: &mut PokerState| {
            for (_, m) in out.msgs.into_iter().filter(|(to, _)| *to == Rcpt::All || *to == Rcpt::User("alice".into())) {
                ps.apply(m, t0);
            }
        };
        for (seat, who) in ["alice", "bob"].into_iter().enumerate() {
            feed(room.sit(who, who, seat, stacks[seat], Default::default(), 0).unwrap(), &mut ps);
        }
        let mut now = 0;
        while room.table.hand.as_ref().and_then(|h| h.to_act).is_none() {
            feed(room.tick(now, &mut rng), &mut ps);
            now += 100;
        }
        let odds = |ps: &PokerState, now: Instant| face_up(ps.table(1).unwrap(), now).map(|(seats, hands)| (seats, hands.iter().map(|h| h.len()).collect::<Vec<_>>()));
        let board = |ps: &PokerState| -> usize { let v: &TableView = &ps.table(1).unwrap().view; v.board.len() };
        assert_eq!(odds(&ps, t0), None, "a hand like any other");
        for a in [Action::AllIn, Action::Call] {
            let h = room.table.hand.as_ref().unwrap();
            let (hand, who) = (h.number, ["alice", "bob"][h.to_act.unwrap()]);
            feed(room.act(who, hand, a, now).unwrap(), &mut ps);
            assert_eq!(odds(&ps, t0), None, "bob's are face down");
        }
        let mut at = |ms: u64| {
            let now = t0 + Duration::from_millis(ms);
            ps.pump(now);
            (board(&ps), odds(&ps, now))
        };
        let both = Some((vec![0, 1], vec![2, 2]));
        assert_eq!(at(RUNOUT_SHOW_MS), (0, None), "they're turning over still");
        assert_eq!(at(RUNOUT_SHOW_MS + 310), (0, both.clone()));
        assert_eq!(at(RUNOUT_FIRST_MS), (3, both.clone()));
        assert_eq!(at(RUNOUT_FIRST_MS + RUNOUT_STREET_MS), (4, both.clone()));
        assert_eq!(at(RUNOUT_FIRST_MS + 2 * RUNOUT_STREET_MS), (5, both.clone()), "{stacks:?}");
        assert_eq!(at(RUNOUT_FIRST_MS + 2 * RUNOUT_STREET_MS + RUNOUT_WIN_MS - 1), (5, both), "the river's seen before the pot's pushed: {stacks:?}");
        assert_eq!(at(RUNOUT_FIRST_MS + 2 * RUNOUT_STREET_MS + RUNOUT_WIN_MS), (5, None), "it's over");
        // (What everybody showed is said once: bob's on his plate, mine under my cards, unless I'd folded and showed what I'd folded.)
        let mut t = ps.table(1).unwrap().clone();
        let late = t0 + Duration::from_secs(60);
        assert_eq!(t.view.my_seat, Some(0));
        assert_eq!(said_of(&t, 0, late), None, "mine's under my cards");
        let theirs = said_of(&t, 1, late).expect("bob's");
        assert_eq!(theirs, describe_mine(Variant::Holdem, &t.view.seats[1].as_ref().unwrap().cards, &t.view.board));
        t.view.seats[0].as_mut().unwrap().folded = true;
        assert!(said_of(&t, 0, late).is_some(), "it's nowhere else then");
        // (And what they have is said by the cards that have turned over, not by those still turning. Each street's noted as it's shown.)
        let t = ps.table(1).unwrap();
        let streets: Vec<Instant> = t.events.iter().filter(|(_, e)| matches!(e, Event::Street { .. })).map(|x| x.0).collect();
        assert_eq!(streets.len(), 3);
        let (three, one) = (CARD_APART * 2 + Duration::from_secs_f32(CARD_TURNS), Duration::from_secs_f32(CARD_TURNS));
        let bit = Duration::from_millis(5);
        for (when, seen) in [(streets[0], 0), (streets[0] + three - bit, 0), (streets[0] + three + bit, 3), (streets[1] + one - bit, 3), (streets[1] + one + bit, 4), (streets[2], 4), (streets[2] + one + bit, 5)] {
            assert_eq!(board_seen(t, when).len(), seen);
        }
    }

    #[test]
    fn my_hand_in_words() {
        let h = |s: &str| parse_cards(s).unwrap();
        assert_eq!(describe_mine(Variant::Holdem, &h("AhKh"), &[]), "Ace-King suited");
        assert_eq!(describe_mine(Variant::Holdem, &h("7c7d"), &[]), "Pair of Sevens");
        assert_eq!(describe_mine(Variant::Holdem, &h("AhKd"), &h("AsKc2d")), "Two Pair, Aces and Kings");
        assert_eq!(describe_mine(Variant::Omaha, &h("JhJs4h4s"), &[]), "Pair of Jacks double-suited");
        assert_eq!(describe_mine(Variant::Omaha, &h("2d4dJcJh"), &[]), "Pair of Jacks suited");
        assert_eq!(describe_mine(Variant::Omaha, &h("Ac9d5h2s"), &[]), "Ace high");
    }
}

/// "Close {name}?" (0.13.24; in the casino's own look, 0.16.29): who's sitting, what closing does, and the two buttons, over the window
/// darkened. `Some(true)`: close it; `Some(false)`: keep it open.
pub(crate) fn close_table_modal(ctx: &egui::Context, name: &str, people: usize) -> Option<bool> {
    let who = match people {
        0 => "Nobody's sitting at it but bots.".to_string(),
        1 => "One person is sitting at it.".to_string(),
        n => format!("{n} people are sitting at it."),
    };
    let mut answer = None;
    let open = crate::casino::look::window(ctx, ctx.content_rect(), "poker-close-table", vec2(520.0, 292.0), &format!("Close {name}?"), &who, |ui, r| {
        use crate::casino::look;
        let words = ui.painter().layout("It closes for everyone at once: the chips at it go back to whoever had them, and a hand being played is called off, each player getting back what they started it with.".to_string(), theme::font(15.5), look::SAID, r.width());
        ui.painter().galley(r.left_top(), words, look::SAID);
        let keep = Rect::from_min_max(pos2(r.center().x + 7.0, r.bottom() - 48.0), r.max);
        if look::gold_button(ui, keep, "keep", "Keep it open", 16.5).clicked() {
            answer = Some(false);
        }
        let close = Rect::from_min_max(pos2(r.left(), r.bottom() - 48.0), pos2(r.center().x - 7.0, r.bottom()));
        if look::action(ui, close, "close", "Close the table", None, Color32::from_rgb(0xb0, 0x2a, 0x26), true) {
            answer = Some(true);
        }
    });
    if !open && answer.is_none() {
        answer = Some(false);
    }
    answer
}
