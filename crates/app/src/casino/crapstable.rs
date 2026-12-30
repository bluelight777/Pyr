//! Craps at a table of five (0.12.0 servers): people and bots round one layout, the dice going
//! from shooter to shooter. The layout's the single-player table's (pass line and odds, don't
//! pass and its lay odds, the field, the place numbers, the hardways and the one-roll props) with
//! everyone's chips on it, each player's in their own place on each bet and ringed in their
//! seat's color; the seats along the rail; the dice thrown from the shooter's seat, the
//! stickman's call, and what the roll did for each. Every roll is rolled again by this Pyr from
//! its seeds (see `pyr_engine::poker::SharedLive`).
//!
//! As 0.13.28 has it, measured off its screen: a LAY strip over each number's box and a BUY
//! strip under it (0.13.23), LAY ODDS beside don't pass once there's a point (0.13.6), the OFF
//! puck at the field's far end (it covered the word FIELD), my chips piled as I put them down
//! with what they come to on a tag (0.13.24), what a buy or a lay pays worked out in its words
//! (0.13.26), and the rack offering only the chips I have left to put down.

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_engine::poker::{Coming, SeedAt};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::casino::craps::{self as cr, Bets, Decided, HARD_NUMBERS, PLACE_NUMBERS, Table};
use pyr_poker::crapsroom::{BET_MS, SEATS, SHOW_MS};
use pyr_poker::net::{CrapsReveal, CrapsSeatView, CrapsStage, CrapsView, TableGame, ToServer};

use super::{art, chip_pile, chip_ring, chip_stack, chips_for, chips_now, chips_place, col, cube, ease_out, glow_text, news, radial, their_chips, vgrad};
use crate::app::PyrApp;
use super::lobby::fitted;
use crate::poker::cards::{chips_short, chips_text};
use crate::theme;

/// The dice in the air.
const ROLL_SECS: f32 = 1.15;
const BAR_H: f32 = 96.0;
use super::picker::STRIP_H;
/// The seats along the rail, and their colors (each player's chips are ringed in theirs).
const PLATES_H: f32 = 84.0;
/// How long what a roll did with the bets is seen: what's lost swept up, what's won paid on its place and pushed across.
const SEEN_TO: f32 = 2.1;
const SEAT_COLORS: [Color32; SEATS] = [
    Color32::from_rgb(0xf5, 0xc4, 0x51),
    Color32::from_rgb(0x5a, 0xb8, 0xff),
    Color32::from_rgb(0xff, 0x6a, 0x9a),
    Color32::from_rgb(0x5a, 0xe0, 0xa0),
    Color32::from_rgb(0xb0, 0x8a, 0xff),
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    Pass,
    Odds,
    DontPass,
    DontOdds,
    Field,
    Place(usize),
    Buy(usize),
    Lay(usize),
    Hard(usize),
    AnySeven,
    AnyCraps,
}

fn slot(b: &mut Bets, s: Spot) -> &mut u64 {
    match s {
        Spot::Pass => &mut b.pass,
        Spot::Odds => &mut b.pass_odds,
        Spot::DontPass => &mut b.dont_pass,
        Spot::DontOdds => &mut b.dont_odds,
        Spot::Field => &mut b.field,
        Spot::Place(i) => &mut b.place[i],
        Spot::Buy(i) => &mut b.buy[i],
        Spot::Lay(i) => &mut b.lay[i],
        Spot::Hard(i) => &mut b.hard[i],
        Spot::AnySeven => &mut b.any_seven,
        Spot::AnyCraps => &mut b.any_craps,
    }
}

fn amount(b: &Bets, s: Spot) -> u64 {
    match s {
        Spot::Pass => b.pass,
        Spot::Odds => b.pass_odds,
        Spot::DontPass => b.dont_pass,
        Spot::DontOdds => b.dont_odds,
        Spot::Field => b.field,
        Spot::Place(i) => b.place[i],
        Spot::Buy(i) => b.buy[i],
        Spot::Lay(i) => b.lay[i],
        Spot::Hard(i) => b.hard[i],
        Spot::AnySeven => b.any_seven,
        Spot::AnyCraps => b.any_craps,
    }
}

/// How big the chips on the layout are: as big as its tightest places (a number's box, the don't pass bar) have room for. (They were 12 across the half in the
/// lines and 9 on a strip, a third of the rack's: whose they were could be seen, and what they came to couldn't.)
fn chip_size(main: Vec2, strips: bool) -> f32 {
    let dont = main.y * (1.0 - number_high(strips)) / 3.0 * 0.8;
    (main.x / 6.0 * 0.155).min(dont * 0.235).clamp(9.0, 34.0)
}

/// How much of the layout's height the numbers' boxes are.
fn number_high(strips: bool) -> f32 {
    if strips { 0.42 } else { 0.34 }
}

/// How big the others' chips are, of mine: a row of everybody's has room beside what's written on a line, and mine are found at a glance.
const THEIRS: f32 = 0.62;
/// How far out from its middle a stack goes with the ring round it, of a chip's own half.
const RING: f32 = 1.255;

/// Where the chips on a place go, clear of what's written on it: mine there (0), and the others' round them, or where a place is wide and not high, in a row with
/// them. (They were as big as mine, nearly, each with what it came to on a tag: over the numbers, the words, and each other.)
fn chips_on(r: Rect, s: Spot, place: usize, size: f32) -> Pos2 {
    let (x, y) = match s {
        Spot::Buy(_) | Spot::Lay(_) => (0.70, 0.46),
        Spot::Field => (0.80, 0.46),
        Spot::Pass | Spot::DontPass => (0.82, 0.46),
        Spot::Odds | Spot::DontOdds => (0.77, 0.50),
        Spot::Place(_) => (0.5, 0.70),
        Spot::Hard(_) => (0.5, 0.67),
        Spot::AnySeven | Spot::AnyCraps => (0.5, 0.62),
    };
    let round = |x: f32, up: f32, down: f32| [(0.0, 0.0), (-x, -up), (x, -up), (-x, down), (x, down)];
    let by = match s {
        Spot::Buy(_) | Spot::Lay(_) => round(1.27, 0.38, 0.45),
        Spot::Odds | Spot::DontOdds => round(1.10, 1.05, 1.05),
        Spot::Place(_) | Spot::Hard(_) => round(2.20, 0.68, 0.80),
        _ => [(0.0, 0.0), (-2.05, 0.2), (2.05, 0.2), (-3.6, 0.2), (3.6, 0.2)],
    };
    let (a, b) = by[place.min(4)];
    r.min + r.size() * vec2(x, y) + vec2(a, b) * size
}

/// Where what my chips on a place (`r`, they're at `c`) come to is said: at their foot, in that place's own box. (It was over them: on what a number pays, or on
/// the place above a strip's.)
fn tag_on(r: Rect, c: Pos2, size: f32) -> Pos2 {
    pos2(c.x, (c.y + 1.17 * size + 10.0).min(r.bottom() - 10.0))
}

/// Which place a bet the rules have decided was on, by its name.
fn place_of(bet: &str) -> Option<Spot> {
    let number = |word: &str| bet.strip_prefix(word).and_then(|n| n.trim().parse::<u8>().ok());
    let nth = |of: &[u8], n: u8| of.iter().position(|x| *x == n);
    match bet {
        "Pass line" => return Some(Spot::Pass),
        "Odds" => return Some(Spot::Odds),
        "Don't pass" => return Some(Spot::DontPass),
        "Lay odds" => return Some(Spot::DontOdds),
        "Field" => return Some(Spot::Field),
        "Any seven" => return Some(Spot::AnySeven),
        "Any craps" => return Some(Spot::AnyCraps),
        _ => {}
    }
    number("Place").and_then(|n| nth(&PLACE_NUMBERS, n)).map(Spot::Place).or_else(|| number("Buy").and_then(|n| nth(&PLACE_NUMBERS, n)).map(Spot::Buy)).or_else(|| number("Lay").and_then(|n| nth(&PLACE_NUMBERS, n)).map(Spot::Lay)).or_else(|| number("Hard").and_then(|n| nth(&HARD_NUMBERS, n)).map(Spot::Hard))
}

/// The server feature that says its craps tables take lay odds behind don't pass (0.13.6).
const LAY_ODDS_FEATURE: &str = pyr_proto::control::HIGH_TABLES_FEATURE;

/// What a place bet pays, a buy's true odds, and a lay's, by number (4, 5, 6, 8, 9, 10).
const PLACE_PAYS: [&str; 6] = ["9 to 5", "7 to 5", "7 to 6", "7 to 6", "7 to 5", "9 to 5"];
const BUY_ODDS: [&str; 6] = ["2 to 1", "3 to 2", "6 to 5", "6 to 5", "3 to 2", "2 to 1"];
const LAY_ODDS: [&str; 6] = ["1 to 2", "2 to 3", "5 to 6", "5 to 6", "2 to 3", "1 to 2"];

/// A buy's words (0.13.26's), worked out for `a` on it: what it pays less the vig, and what
/// placing the same would win instead.
fn buy_words(i: usize, a: u64) -> String {
    let n = PLACE_NUMBERS[i];
    let (win, vig, comes) = (cr::odds_win(n, a), cr::vig(a), cr::buy_pays(n, a));
    let placed = cr::place_win(n, a);
    let beside = match comes.cmp(&placed) {
        std::cmp::Ordering::Greater => format!("buying pays {} more", chips_text(comes - placed)),
        std::cmp::Ordering::Less => format!("placing pays {} more", chips_text(placed - comes)),
        std::cmp::Ordering::Equal => "the same".into(),
    };
    format!(
        "Buy {n}: the {n} before a 7 pays true odds ({}), less a vig of 5% of the bet (rounded down, 1 at least), taken only when it wins. {a} on it: the {n} pays {} less {} vig, so {} comes to you and the bet stays up; a 7 takes the bet. Off on the come-out unless your buys are working. Placed ({}), {a} on the {n} would win {}: {beside}.",
        BUY_ODDS[i],
        chips_text(win),
        chips_text(vig),
        chips_text(comes),
        PLACE_PAYS[i],
        chips_text(placed),
        a = chips_text(a),
    )
}

/// A lay's words, worked out for `a` on it.
fn lay_words(i: usize, a: u64) -> String {
    let n = PLACE_NUMBERS[i];
    let win = cr::lay_win(n, a);
    format!(
        "Lay {n}: a 7 before the {n} pays true odds ({}), less a 5% vig on the win (rounded down, 1 at least), taken only when it wins. {} on it: a 7 pays {} less {} vig, so {} comes to you and the bet stays up; the {n} takes the bet. Working on every roll, the come-out too.",
        LAY_ODDS[i],
        chips_text(a),
        chips_text(win),
        chips_text(cr::vig(win)),
        chips_text(cr::lay_pays(n, a)),
    )
}

/// Whose chips are on a place and what they come to, mine (`have`) first: "you 25  ·  Flint 10".
fn whose(v: &CrapsView, spot: Spot, have: &Bets) -> String {
    let mut on: Vec<(bool, String)> = v
        .seats
        .iter()
        .enumerate()
        .filter_map(|(i, x)| {
            let (x, mine) = (x.as_ref()?, v.my_seat.map(usize::from) == Some(i));
            let a = amount(if mine { have } else { &x.bets }, spot);
            (a > 0).then(|| (!mine, format!("{} {}", if mine { "you" } else { x.name.as_str() }, chips_text(a))))
        })
        .collect();
    on.sort_by_key(|x| x.0);
    on.into_iter().map(|x| x.1).collect::<Vec<_>>().join("  ·  ")
}

/// A spot's words for a hover: a buy's and a lay's for what's on it (`on`), or the chip picked.
fn words(spot: Spot, point: Option<u8>, on: u64, chip: u64) -> String {
    let a = if on > 0 { on } else { chip };
    match spot {
        Spot::Pass => "Pass line: wins on 7 or 11 at the come-out, then on the point before a 7".into(),
        Spot::Odds => format!("Odds behind the pass line: up to {}× it, paid at true odds (no edge)", point.map(cr::max_odds).unwrap_or(3)),
        Spot::DontPass => "Don't pass: wins on 2 or 3 at the come-out, then on a 7 before the point".into(),
        Spot::DontOdds => format!("Lay odds behind don't pass: up to {}× it, paid at true odds on a 7 (no edge)", cr::LAY_ODDS),
        Spot::Field => "Field: one roll; 2, 3, 4, 9, 10, 11 or 12 wins".into(),
        Spot::Place(i) => format!("Place {}: pays {}", PLACE_NUMBERS[i], PLACE_PAYS[i]),
        Spot::Buy(i) => buy_words(i, a),
        Spot::Lay(i) => lay_words(i, a),
        Spot::Hard(i) => {
            let n = HARD_NUMBERS[i];
            format!("Hard {n}: {h} and {h} before a 7 or an easy {n}", h = n / 2)
        }
        Spot::AnySeven => "Any seven: one roll, pays 4 to 1".into(),
        Spot::AnyCraps => "Any craps (2, 3 or 12): one roll, pays 7 to 1".into(),
    }
}

/// The stickman's call for a roll, on the point there was and with the one there is now. (It may go on to another line where there's a `|`.)
fn call(dice: (u8, u8), before: Option<u8>, after: Option<u8>) -> String {
    let sum = dice.0 + dice.1;
    let hard = dice.0 == dice.1;
    match (before, after) {
        (None, Some(p)) => format!("THE POINT|IS {p}"),
        (None, None) => match sum {
            7 => "WINNER|SEVEN!".into(),
            11 => "YO-LEVEN!|WINNER".into(),
            2 => "CRAPS,|ACES".into(),
            3 => "CRAPS,|ACE-DEUCE".into(),
            _ => "CRAPS,|TWELVE".into(),
        },
        (Some(p), None) if sum == p => {
            if hard {
                format!("{p} THE|HARD WAY!|WINNER")
            } else {
                format!("{p},|WINNER!|MARK IT")
            }
        }
        (Some(_), None) => "SEVEN|OUT".into(),
        (Some(_), Some(_)) => {
            if hard && HARD_NUMBERS.contains(&sum) {
                format!("{sum} THE|HARD WAY")
            } else if matches!(sum, 2 | 3 | 4 | 9 | 10 | 11 | 12) {
                format!("{sum},|FIELD|WINS")
            } else {
                format!("{sum},|ROLL|AGAIN")
            }
        }
    }
}

/// How far apart a call's lines are, of how big its letters are.
const LEADING: f32 = 1.16;

/// How much room there is round a call on its plate, in a `room` this big: less where that's small, so its letters can be read.
fn round_it(room: Vec2) -> Vec2 {
    vec2((0.17 * room.x).clamp(14.0, 28.0), (0.13 * room.y).clamp(8.0, 12.0))
}

/// A call's lines, how big their letters are (`most`, or as big as the `room` lets them be) and how wide the widest is: broken wherever that makes them biggest.
fn called(p: &egui::Painter, call: &str, room: Vec2, most: f32) -> (Vec<String>, f32, f32) {
    // (Measured at one size: the letters' sheet keeps each size that's ever asked for.)
    const AT: f32 = 30.0;
    let wide = |line: &String| p.layout_no_wrap(line.clone(), super::said_font(line, theme::bold_font(AT)), Color32::WHITE).size().x / AT;
    let parts: Vec<&str> = call.split('|').collect();
    let within = room - round_it(room);
    let mut best: (Vec<String>, f32, f32) = (Vec::new(), 0.0, f32::INFINITY);
    for breaks in 0..1u32 << (parts.len() - 1) {
        let mut lines = vec![parts[0].to_string()];
        for (n, part) in parts.iter().enumerate().skip(1) {
            if breaks >> (n - 1) & 1 == 1 {
                lines.push(part.to_string());
            } else {
                let last = lines.last_mut().unwrap();
                last.push(' ');
                last.push_str(part);
            }
        }
        let across = lines.iter().map(wide).fold(0.0f32, f32::max);
        let f = most.min(within.x / across).min(within.y / (LEADING * lines.len() as f32)).floor().max(17.0);
        // (As big one way as the other: on fewer lines, or on shorter ones.)
        if f > best.1 || (f == best.1 && (lines.len(), across) < (best.0.len(), best.2)) {
            best = (lines, f, across);
        }
    }
    let (lines, f, across) = best;
    (lines, f, across * f)
}

/// Whether a bet stays up when it wins (what comes back is its win alone): place bets,
/// hardways, buys and lays. (Lay odds come down with don't pass: 0.13.25, "a win with lay odds
/// was called out with its stake counted in".)
fn stays_up(bet: &str) -> bool {
    bet.starts_with("Place") || bet.starts_with("Hard") || bet.starts_with("Buy") || (bet.starts_with("Lay") && bet != "Lay odds")
}

/// What a roll's decided bets came to: chips won (a winner that stays up wins only its win; one
/// that comes down, its win past its stake) less stakes lost.
fn net(d: &[Decided]) -> i64 {
    d.iter()
        .map(|d| {
            if d.won {
                if stays_up(&d.bet) { d.returned as i64 } else { d.returned as i64 - d.stake as i64 }
            } else {
                -(d.stake as i64)
            }
        })
        .sum()
}

/// The table as the dice left the shooter's hand: what everybody had down, and what's still working there of mine from when I stood up; whose dice they were; and how many points
/// they'd made in a row. (The point they were thrown on comes with the roll.)
#[derive(Clone)]
struct Thrown {
    roll: u64,
    bets: Vec<Option<Bets>>,
    left: Bets,
    shooter: Option<u8>,
    streak: u32,
}

impl Thrown {
    fn of(v: &CrapsView) -> Thrown {
        Thrown { roll: v.roll_no, bets: v.seats.iter().map(|x| x.as_ref().map(|x| x.bets.clone())).collect(), left: v.left.clone(), shooter: v.shooter, streak: v.streak }
    }
}

/// The table as it's seen while the dice are in the air: as it was when they were thrown. The server has settled it by then, and what went by that gave the roll away a second before the
/// dice came down: the shooter's points, what's on a bet as the pointer tells it, the buttons. (`was`: not for somebody who's only just come to the table. They're told whose dice they are, and
/// on what point.)
fn in_the_air(v: &CrapsView, r: &CrapsReveal, was: Option<&Thrown>) -> CrapsView {
    let mut v = v.clone();
    (v.point, v.shooter, v.streak) = (r.point_before, r.shooter, 0);
    if let Some(was) = was {
        (v.shooter, v.streak, v.left) = (was.shooter, was.streak, was.left.clone());
        for (x, had) in v.seats.iter_mut().zip(&was.bets) {
            if let (Some(x), Some(had)) = (x, had) {
                x.bets = had.clone();
            }
        }
    }
    v
}

#[derive(Default)]
pub struct CrapsTableUi {
    /// The table I'm at (watching, or sitting): its server and id.
    pub at: Option<(String, u64)>,
    asked: Option<Instant>,
    watch_asked: Option<Instant>,
    /// My bets as I put them down, for roll `.0` (shown till the table has them).
    desired: Option<(u64, Bets)>,
    /// The table and the roll I've last sent a seed of mine for.
    seeded: Option<(u64, u64)>,
    /// The roll on the table and when the dice flew; and the table as they did.
    rolled: Option<(u64, Instant)>,
    thrown: Option<Thrown>,
    /// My chips while my bets are riding (the balance waits for the dice), and the last roll
    /// whose result was called for me.
    playing_chips: Option<u64>,
    told: Option<u64>,
    /// My chips on each bet as I put them down, chip by chip (drawn so while they still come to
    /// what's on it).
    piles: Vec<(Spot, Vec<u64>)>,
}

impl CrapsTableUi {
    /// My pile on a bet, if its chips come to what's on it.
    fn pile(&self, spot: Spot, amount: u64) -> Option<&Vec<u64>> {
        self.piles.iter().find(|(s, _)| *s == spot).map(|(_, c)| c).filter(|c| amount > 0 && c.iter().sum::<u64>() == amount)
    }

    /// A chip onto my pile on a bet that had `before` on it (the chips that come to, when the
    /// pile isn't as I put it down any more: set to fit the table, say).
    fn pile_add(&mut self, spot: Spot, before: u64, chip: u64) {
        let mut chips = self.pile(spot, before).cloned().unwrap_or_else(|| chips_for(before));
        chips.push(chip);
        self.piles.retain(|(s, _)| *s != spot);
        self.piles.push((spot, chips));
    }
}

/// Red on green, light enough to read.
const RED_PRINT: Color32 = Color32::from_rgb(0xff, 0x82, 0x70);

/// A button on the controls; true when it's clicked.
fn button(ui: &mut egui::Ui, r: Rect, id: &str, text: &str, sub: Option<String>, fill: Color32, enabled: bool) -> bool {
    super::look::action(ui, r, ("crt", id), text, sub.as_deref(), fill, enabled)
}

/// Where a page's things are, under the strip of tables: the felt, the plates of whoever's playing, and the controls.
fn set_out(area: Rect) -> [Rect; 3] {
    let bar = Rect::from_min_max(pos2(area.left() + 16.0, area.bottom() - BAR_H + 6.0), pos2(area.right() - 16.0, area.bottom() - 10.0));
    // (On the cloth, inside the rail: the first and the last of them were over it.)
    let foot = bar.top() - 10.0;
    let plates = Rect::from_min_max(pos2(area.left() + 68.0, foot - PLATES_H), pos2(area.right() - 68.0, foot));
    [Rect::from_min_max(pos2(plates.left(), area.top() + STRIP_H + 58.0), pos2(plates.right(), plates.top() - 8.0)), plates, bar]
}

/// The left two thirds of the felt: the numbers, the field and the lines.
fn numbers_of(felt: Rect) -> Rect {
    Rect::from_min_max(felt.min + vec2(18.0, 16.0), pos2(felt.left() + felt.width() * 0.68, felt.bottom() - 16.0))
}

/// How far across a line its odds begin.
const ODDS_FROM: f32 = 0.74;

/// Under the numbers: the field, the don't pass bar and the pass line.
fn lines_of(main: Rect, strips: bool) -> (Rect, Rect, Rect) {
    let rest = Rect::from_min_max(pos2(main.left(), main.top() + main.height() * number_high(strips)), main.max);
    let band = rest.height() / 3.0;
    let down = |from: f32, to: f32| Rect::from_min_max(pos2(rest.left(), rest.top() + band * from), pos2(rest.right(), rest.top() + band * to));
    (down(0.0, 1.0), down(1.0, 1.8), down(1.8, 3.0))
}

/// How much bigger than its own size what's written on a felt this big is: as it was up to a window of the usual size, and with it from there.
fn print(main: Vec2) -> f32 {
    (main.y / 560.0).min(main.x / 860.0).clamp(1.0, 1.75)
}

/// A number in its box of `high`, over the chips there (`chip` across the half): how big it is, at most `size`, and how far down its middle is and that of what it
/// pays (`pays` big), about `at` of the way. One under the other, and clear of each other. (Dec 29, a window over the whole of a 1080 screen: in its low, wide boxes
/// what a number pays was printed across its foot.)
fn number_in(high: f32, at: (f32, f32), size: f32, pays: f32, chip: f32) -> (f32, f32, f32) {
    // (The ink of either is so much of its size: Anton's, and the bold's digits'. The chips' middle is .70 of the way down, `chips_on`.)
    let (tall, odds, apart) = (0.91, 0.80 * pays, (0.035 * high).max(3.0));
    let foot = 0.70 * high - 1.33 * chip - 1.0;
    let size = size.min((foot - odds - 2.0 * apart) / tall);
    let under = (at.1 * high).min(foot - odds / 2.0);
    (size, (at.0 * high).min(under - (odds + tall * size) / 2.0 - apart), under)
}

/// Where the odds go, whether they can be put down now or not.
fn odds_at(felt: Rect, strips: bool, s: Spot) -> Option<Rect> {
    let (_, dont, pass) = lines_of(numbers_of(felt), strips);
    match s {
        Spot::Odds => Some(Rect::from_min_max(pos2(pass.left() + ODDS_FROM * pass.width(), pass.top()), pass.max)),
        Spot::DontOdds => Some(Rect::from_min_max(pos2(dont.left() + ODDS_FROM * dont.width(), dont.top()), dont.max)),
        _ => None,
    }
}

/// What's written on the two lines, and how big: don't pass's and the pass line's.
const LINES: [(&str, f32); 2] = [("DON'T PASS BAR", 22.0), ("PASS LINE", 32.0)];

/// The two lines, up to the odds beside them.
fn bars(felt: Rect, strips: bool, lay_odds: bool) -> [Rect; 2] {
    let (_, dont, pass) = lines_of(numbers_of(felt), strips);
    let to = |all: Rect, odds: Option<Rect>| Rect::from_min_max(all.min, pos2(odds.map_or(all.right(), |r| r.left()), all.bottom()));
    [to(dont, odds_at(felt, strips, Spot::DontOdds).filter(|_| lay_odds)), to(pass, odds_at(felt, strips, Spot::Odds))]
}

/// Where the words of the two lines are along them, from and to: in the middle; and where the others' chips would touch them there, as far to the left as it takes
/// for them not to. (In a small window the first of those on the pass line lay against its E.)
fn words_at(p: &egui::Painter, felt: Rect, strips: bool, lay_odds: bool) -> [(f32, f32); 2] {
    let main = numbers_of(felt);
    let (g, size) = (print(main.size()), chip_size(main.size(), strips));
    let bars = bars(felt, strips, lay_odds);
    std::array::from_fn(|n| {
        let half = p.layout_no_wrap(LINES[n].0.to_string(), theme::display_font("anton", LINES[n].1 * g), Color32::WHITE).size().x / 2.0;
        let first = (0..SEATS).map(|seat| chips_on(bars[n], [Spot::DontPass, Spot::Pass][n], seat, size).x).fold(f32::INFINITY, f32::min) - RING * THEIRS * size;
        let c = bars[n].center().x.min(first - 8.0 * g - half);
        (c - half, c + half)
    })
}

/// The free end of each, before its words: the dice come to lie in don't pass's, and what they make is called in the pass line's. (They lay in the middle of it all, on the
/// field's numbers, with the call over them on the buys: on whatever chips were there.)
fn ends(p: &egui::Painter, felt: Rect, strips: bool, lay_odds: bool) -> [Rect; 2] {
    let g = print(numbers_of(felt).size());
    let (bars, words) = (bars(felt, strips, lay_odds), words_at(p, felt, strips, lay_odds));
    std::array::from_fn(|n| Rect::from_min_max(bars[n].min, pos2(words[n].0, bars[n].bottom())).shrink2(vec2(10.0 * g, 4.0)))
}

/// How big the dice are that come to lie in `room`, and where the first of them does (the other's one and a half of it further): somewhere along it, by `odd` (-0.5 to 0.5).
fn dice_in(room: Rect, g: f32, odd: f32) -> (f32, Pos2) {
    let side = (44.0 * g).min(room.width() / 2.95).min(room.height() / 1.75);
    (side, room.center() + vec2((room.width() - 2.95 * side) * odd - 0.75 * side, 0.0))
}

/// What's on a player's plate beside their picture, and where: their name, what they have down, that they're a bot, and by the shooter the dice.
struct Says {
    name: Rect,
    named: Arc<egui::Galley>,
    down: Rect,
    has: Arc<egui::Galley>,
    bot: Rect,
    dice: Option<Pos2>,
}

/// (In a small window what they had down ran off the plate onto the next one's picture, and lay under the shooter's dice: it's said shorter there, a bot's tag is at
/// their picture's foot, and where there's no room for the dice beside it, the shooter's own tag over the plate says who throws.)
fn on_a_plate(p: &egui::Painter, plate: Rect, name: &str, down: u64, bot: bool, shooter: bool) -> Says {
    let from = plate.left_center() + vec2(50.0, 0.0);
    let lay = |words: &str, size: f32| p.layout_no_wrap(words.to_string(), if size > 14.0 { theme::bold_font(size) } else { theme::font(size) }, Color32::PLACEHOLDER);
    let beside = plate.right() - 40.0 - 6.0 - from.x;
    // (The same for every bot at a table, by the longest of their names: Blaze's alone was at his foot, the others' in their corners.)
    let little = bot && lay(name, 15.5).size().x.max(lay("Cinder", 15.5).size().x) > beside;
    let tag = if little { Rect::from_center_size(pos2(plate.left() + 26.0, plate.bottom() - 8.5), vec2(32.0, 15.0)) } else { Rect::from_min_size(pos2(plate.right() - 40.0, plate.top() + 6.0), vec2(32.0, 15.0)) };
    let room = plate.right() - 5.0 - from.x;
    let named = fitted(p, name, theme::bold_font(15.5), Color32::PLACEHOLDER, if bot && !little { beside } else { room }, 1);
    let ways = if down > 0 { vec![format!("{} on the layout", chips_text(down)), format!("{} down", chips_text(down)), format!("{} down", chips_short(down))] } else { vec!["no bets".to_string()] };
    let fits = |room: f32| ways.iter().map(|w| lay(w, 13.5)).find(|g| g.size().x <= room);
    let beside_dice = shooter.then(|| fits(plate.right() - 54.0 - from.x)).flatten();
    let dice = beside_dice.is_some().then(|| plate.right_bottom() - vec2(26.0, 13.0));
    let has = beside_dice.or_else(|| fits(room)).unwrap_or_else(|| fitted(p, ways.last().unwrap(), theme::font(13.5), Color32::PLACEHOLDER, room, 1));
    let at = |g: &egui::Galley, y: f32| Rect::from_min_size(from + vec2(0.0, y - g.size().y / 2.0), g.size());
    Says { name: at(&named, -9.0), named, down: at(&has, 10.0), has, bot: tag, dice }
}

/// An open seat's two buttons on its plate: to sit down (not when I'm sitting), and to seat a bot.
fn open_at(plate: Rect, sitting: bool) -> [Rect; 2] {
    // (Bot's the wider: its word has half as much again to say, and on a small table that filled it to its edge.)
    let w = plate.width();
    let (sit, bot) = ((0.35 * w).min(82.0), (0.45 * w).min(96.0));
    let gap = (0.06 * w).min(12.0);
    let from = if sitting { plate.center().x - bot / 2.0 } else { plate.center().x - (sit + gap + bot) / 2.0 + sit + gap };
    let at = |x: f32, wide: f32| Rect::from_min_size(pos2(x, plate.center().y - 15.0), vec2(wide, 30.0));
    [at(plate.center().x - (sit + gap + bot) / 2.0, sit), at(from, bot)]
}

/// How wide a seat's plate is.
fn plate_wide(plates: Rect) -> f32 {
    (plates.width() / SEATS as f32 - 14.0).min(230.0)
}

/// Where the tip about a place goes: under it, by the pointer (`x`); over it, where there's no room under it. And all of it on the screen.
fn tip_at(of: Rect, x: f32, size: Vec2, screen: Rect) -> Pos2 {
    let y = if of.bottom() + 6.0 + size.y <= screen.bottom() { of.bottom() + 6.0 } else { of.top() - 6.0 - size.y };
    pos2((x + 10.0).min(screen.right() - size.x).max(screen.left()), y.min(screen.bottom() - size.y).max(screen.top()))
}

/// The puck on a number's box that's `wide`, with the widest of the numbers' words (NINE) `word` wide in the middle of it: half of how big it is, `most` at the most, and how far in from the
/// box's corner its middle is. As a real one it may lie on the line there. (Dec 30: it stood on the E of NINE, in a window as Pyr first opens too.)
fn puck_in(wide: f32, word: f32, most: f32) -> (f32, f32) {
    let room = (wide - word) / 2.0 - 2.5;
    let r = most.min((room + 2.0) / 2.0);
    (r, (room - r).min(19.0 / 15.0 * most).max(r - 2.0))
}

/// How wide a roll is on the plate of the last ones, and how many of them there are at the most.
const ROLL_W: f32 = 31.0;
const ROLLS: usize = 12;

/// The plate of the last `n` rolls, on the table's far wall over the felt, at its right; and where the shooter's points end, to the left of it.
fn rolls_plate(p: &egui::Painter, felt: Rect, n: usize) -> (Option<Rect>, f32) {
    let right = felt.right() - 14.0;
    if n == 0 {
        return (None, right - 6.0);
    }
    let words = p.layout_no_wrap("LAST ROLLS".into(), theme::bold_font(13.0), col::GOLD2).size().x;
    let plate = Rect::from_min_max(pos2(right - ROLL_W * n as f32 - words - 22.0, felt.top() - 34.0), pos2(right + 6.0, felt.top() - 6.0));
    (Some(plate), plate.left() - 10.0)
}

/// The plate of how many points the shooter's made in a row, beside that one, its right end at `to`. (They were bare words on the wood, "Shooter's points: 2", with a bright groove of it
/// right through the middle of them, as if they were struck out.)
fn points_plate(p: &egui::Painter, felt: Rect, to: f32, streak: u32) -> Rect {
    let wide = |words: String, size: f32| p.layout_no_wrap(words, theme::bold_font(size), col::GOLD2).size().x;
    let w = 12.0 + wide(POINTS.into(), 13.0) + 9.0 + wide(streak.to_string(), 15.0) + 12.0;
    Rect::from_min_max(pos2(to - w, felt.top() - 34.0), pos2(to, felt.top() - 6.0))
}

const POINTS: &str = "POINTS MADE";

/// A plate on the wall.
fn on_the_wall(p: &egui::Painter, plate: Rect) {
    super::look::shadow(p, plate, 9.0, 0.5);
    super::look::fill(p, plate, 9.0, 1, |_, y| theme::mix(Color32::from_rgb(38, 20, 17), Color32::from_rgb(18, 9, 9), y));
    super::look::gold_rim(p, plate, 9.0, 1.0, 0.0);
}

/// How many of the last rolls are up there: a dozen, or as many as there's room for beside the shooter's points and a win of mine being called.
fn rolls_up(p: &egui::Painter, page: Rect, felt: Rect) -> usize {
    let taken = points_plate(p, felt, 0.0, 8).width() + 10.0 + super::called_size(p, page, "YOU WIN 125,000", "").1.x;
    let room = rolls_plate(p, felt, 1).1 + ROLL_W - taken - (felt.left() - 8.0);
    ((room / ROLL_W).max(0.0) as usize).clamp(5, ROLLS)
}

/// What's called when I've won `won`, and where on the page (`n` rolls and the shooter's points being up there): on the far wall over the numbers, or as far to the left of that as those leave it;
/// and no lower than where the numbers begin, as what a lay has just won lies there. Shorter, where there isn't room for all of it. (It lay over the last roll and the points for as long as it
/// was up, just when they'd changed.)
fn win_called(p: &egui::Painter, page: Rect, felt: Rect, n: usize, streak: u32, won: u64) -> (String, (f32, f32)) {
    let to = rolls_plate(p, felt, n).1 - if streak > 0 { points_plate(p, felt, 0.0, streak).width() } else { 0.0 } - 10.0;
    let from = felt.left() - 8.0;
    let size = |words: &str| super::called_size(p, page, words, "").1;
    let whole = format!("YOU WIN {}", chips_text(won));
    let words = if size(&whole).x <= to - from { whole } else { format!("YOU WIN {}", chips_short(won)) };
    let (size, main) = (size(&words), numbers_of(felt));
    let x = main.center().x.min(to - size.x / 2.0).max(from + size.x / 2.0);
    let at = (pos2(x, main.top() - 2.0 - size.y / 2.0) - page.min) / page.size();
    (words, (at.x, at.y))
}

/// The layout, with the puck on the `point`: each bet's spot. `strips`: with LAY and BUY
/// along each number's box; `lay_odds`: with LAY ODDS beside don't pass, open on a point.
fn layout(p: &egui::Painter, felt: Rect, table: u64, point: Option<u8>, strips: bool, lay_odds: bool) -> Vec<(Spot, Rect)> {
    let line = Stroke::new(2.0f32, Color32::from_white_alpha(200));
    let thin = Stroke::new(1.0f32, Color32::from_white_alpha(110));
    let mut spots: Vec<(Spot, Rect)> = Vec::new();
    let main = numbers_of(felt);
    let bw = main.width() / 6.0;
    // (What's written on the felt grows with it: in a big window it was small words in big empty boxes.)
    let g = print(main.size());
    let place_h = main.height() * number_high(strips);
    let chip = chip_size(main.size(), strips);
    let mut puck = None;
    for (i, n) in PLACE_NUMBERS.iter().enumerate() {
        // A number's box: LAY along its top, the number (its place bet), BUY along its bottom.
        let r = Rect::from_min_size(pos2(main.left() + i as f32 * bw, main.top()), vec2(bw, place_h));
        p.rect_stroke(r, 0, line, StrokeKind::Inside);
        let label = if *n == 6 { "SIX".to_string() } else if *n == 9 { "NINE".to_string() } else { n.to_string() };
        let size = (place_h * 0.24).min(bw * 0.22);
        let ink = if *n == 6 || *n == 8 { RED_PRINT } else { col::GOLD2 };
        let pays = ["9:5", "7:5", "7:6", "7:6", "7:5", "9:5"][i];
        let pays_size = (bw * 0.13).clamp(12.5, 17.0 * g);
        let pays_font = theme::bold_font(pays_size);
        let (num, size) = if strips {
            let lay = Rect::from_min_max(r.min, pos2(r.right(), r.top() + place_h * 0.2));
            let buy = Rect::from_min_max(pos2(r.left(), r.top() + place_h * 0.78), r.max);
            let num = Rect::from_min_max(lay.left_bottom(), buy.right_top());
            // (The strips before the number: 0.13.28 puts a seat's place chips down over
            // its buy's tag.)
            spots.push((Spot::Lay(i), lay));
            spots.push((Spot::Buy(i), buy));
            p.hline(r.x_range(), lay.bottom(), thin);
            p.hline(r.x_range(), buy.top(), thin);
            // (Nearer its edge in a small box, clear of what my chips beside it come to.)
            let from = vec2((6.0 * g).min(0.045 * bw), 0.0);
            p.text(lay.left_center() + from, Align2::LEFT_CENTER, "LAY", theme::bold_font(13.0 * g), Color32::from_white_alpha(180));
            p.text(buy.left_center() + from, Align2::LEFT_CENTER, "BUY", theme::bold_font(13.0 * g), col::GOLD2);
            let (size, at, pays_at) = number_in(num.height(), (0.24, 0.44), size * 1.2, pays_size, chip);
            p.text(num.center_top() + vec2(0.0, at), Align2::CENTER_CENTER, label, theme::display_font("anton", size), ink);
            p.text(num.center_top() + vec2(0.0, pays_at), Align2::CENTER_CENTER, pays, pays_font, Color32::from_white_alpha(190));
            (num, size)
        } else {
            // (A table without buys and lays: the box is all the number's, as 0.13.0's.)
            let (size, at, pays_at) = number_in(place_h, (0.2, 0.38), size * 1.2, pays_size, chip);
            p.text(r.center_top() + vec2(0.0, at), Align2::CENTER_CENTER, label, theme::display_font("anton", size), ink);
            p.text(r.center_top() + vec2(0.0, pays_at), Align2::CENTER_CENTER, pays, pays_font, Color32::from_white_alpha(190));
            (r, size)
        };
        spots.push((Spot::Place(i), num));
        if point == Some(*n) {
            let (r, inside) = puck_in(bw, p.layout_no_wrap("NINE".into(), theme::display_font("anton", size), ink).size().x, 15.0 * g);
            puck = Some((num.right_top() + vec2(-inside, inside), r));
        }
    }
    let (field, dont, pass) = lines_of(main, strips);
    let band = field.height();
    p.rect_stroke(field, 0, line, StrokeKind::Inside);
    p.text(field.left_top() + vec2(16.0 * g, band * 0.34), Align2::LEFT_CENTER, "FIELD", theme::display_font("anton", 28.0 * g), col::GOLD2);
    let more = p.text(field.left_top() + vec2(16.0 * g, band * 0.70), Align2::LEFT_CENTER, "2 double · 12 triple", theme::font(14.5 * g), Color32::from_white_alpha(215));
    let numbers = p.layout_no_wrap("2 · 3 · 4 · 9 · 10 · 11 · 12".to_string(), theme::display_font("anton", 23.0 * g), Color32::from_white_alpha(235));
    // (In its middle; and where what pays more would run into them there, on a small table, on its name's line.)
    let from = field.left() + 0.47 * field.width() - numbers.size().x / 2.0;
    let line_at = if from > more.right() + 10.0 * g { 0.5 } else { 0.34 };
    p.galley(pos2(from, field.top() + line_at * band - numbers.size().y / 2.0), numbers, Color32::WHITE);
    spots.push((Spot::Field, field));
    // The two lines, each with its odds beside it: open on a point, and there before it too, so neither its word nor anybody's chips move when one's made.
    // (Where they'd be was an empty end of the pass line, its word off to the left of it.)
    let shut = Color32::from_white_alpha(120);
    for ((((all, spot, behind, odds, pays), (words, big)), bar), (from, _)) in [(dont, Spot::DontPass, Spot::DontOdds, "LAY ODDS", &LAY_ODDS), (pass, Spot::Pass, Spot::Odds, "ODDS", &BUY_ODDS)]
        .into_iter()
        .zip(LINES)
        .zip(bars(felt, strips, lay_odds))
        .zip(words_at(p, felt, strips, lay_odds))
    {
        p.rect_stroke(all, 0, line, StrokeKind::Inside);
        let beside = odds_at(felt, strips, behind).filter(|_| spot == Spot::Pass || lay_odds);
        p.text(pos2(from, bar.center().y), Align2::LEFT_CENTER, words, theme::display_font("anton", big * g), Color32::WHITE);
        spots.push((spot, bar));
        let Some(r) = beside else { continue };
        let at = point.and_then(|n| PLACE_NUMBERS.iter().position(|x| *x == n));
        p.vline(r.left(), all.y_range().shrink(1.0), thin);
        p.rect_stroke(r.shrink(6.0), theme::r(10), Stroke::new(1.5f32, if at.is_some() { col::GOLD } else { col::GOLD.gamma_multiply(0.35) }), StrokeKind::Inside);
        // (A little smaller and nearer its edge where it's narrow: the others' chips were over the end of LAY ODDS.)
        let k = (r.width() / (160.0 * g)).min(1.0);
        let from = r.left_center() + vec2(if k < 1.0 { 11.0 } else { 18.0 * g }, 0.0);
        p.text(from - vec2(0.0, 9.5 * g), Align2::LEFT_CENTER, odds, theme::bold_font((15.0 * g * k).max(12.5)), if at.is_some() { col::GOLD2 } else { shut });
        p.text(from + vec2(0.0, 9.5 * g), Align2::LEFT_CENTER, at.map_or("on a point", |i| pays[i]), theme::font((14.0 * g * k).max(12.5)), if at.is_some() { Color32::from_white_alpha(215) } else { shut });
        if at.is_some() {
            spots.push((behind, r));
        }
    }
    // The puck: ON the point, or OFF at the field's far end; it slides from the one to the other.
    {
        let on = puck.is_some();
        let (to, r) = puck.unwrap_or((field.right_top() + vec2(-24.0, 24.0) * g, (15.0 * g).min(0.16 * bw)));
        let slide = |k: &str, to: f32| p.ctx().animate_value_with_time(egui::Id::new(("crt-puck", table, k)), to, 0.35);
        let c = pos2(slide("x", to.x), slide("y", to.y));
        super::chips::shade(p, c + vec2(0.1, 0.25) * r, 1.3 * r, 1.2 * r, 120);
        let (face, ink) = if on { (Color32::WHITE, Color32::BLACK) } else { (Color32::from_rgb(0x18, 0x18, 0x1c), Color32::WHITE) };
        p.circle_filled(c, r, face);
        p.circle_stroke(c, r, Stroke::new(2.0f32, ink));
        p.text(c, Align2::CENTER_CENTER, if on { "ON" } else { "OFF" }, theme::bold_font(if on { (0.87 * r).max(10.5) } else { 0.77 * r }), ink);
    }
    let props = Rect::from_min_max(pos2(main.right() + 18.0, main.top()), pos2(felt.right() - 18.0, felt.bottom() - 16.0));
    p.rect_stroke(props, theme::r(10), line, StrokeKind::Inside);
    let ph = props.height() / 4.0;
    let seven = Rect::from_min_size(props.min, vec2(props.width(), ph * 0.9));
    p.text(seven.center_top() + vec2(0.0, ph * 0.21), Align2::CENTER_CENTER, "ANY SEVEN  ·  4 TO 1", theme::display_font("anton", 19.0 * g), RED_PRINT);
    spots.push((Spot::AnySeven, seven));
    for (i, n) in HARD_NUMBERS.iter().enumerate() {
        let (cx, cy) = (i % 2, i / 2);
        let r = Rect::from_min_size(pos2(props.left() + cx as f32 * props.width() / 2.0, props.top() + ph * 0.9 + cy as f32 * ph * 1.05), vec2(props.width() / 2.0, ph * 1.05));
        p.rect_stroke(r, 0, Stroke::new(1.0f32, Color32::from_white_alpha(120)), StrokeKind::Inside);
        let half = n / 2;
        let d = (r.height() * 0.24).min(r.width() * 0.2);
        art::die(p, r.center_top() + vec2(-d * 0.62, d * 0.9), d, half, 0.0, Color32::from_rgb(0xf4, 0xf0, 0xe8));
        art::die(p, r.center_top() + vec2(d * 0.62, d * 0.9), d, half, 0.0, Color32::from_rgb(0xf4, 0xf0, 0xe8));
        p.text(r.center_top() + vec2(0.0, d * 1.9), Align2::CENTER_CENTER, format!("{} to 1", if *n == 4 || *n == 10 { 7 } else { 9 }), theme::bold_font(14.0 * g), col::GOLD2);
        spots.push((Spot::Hard(i), r));
    }
    let crapsr = Rect::from_min_max(pos2(props.left(), props.top() + ph * 3.0), props.max);
    p.text(crapsr.center_top() + vec2(0.0, ph * 0.21), Align2::CENTER_CENTER, "ANY CRAPS  ·  7 TO 1", theme::display_font("anton", 19.0 * g), RED_PRINT);
    spots.push((Spot::AnyCraps, crapsr));
    spots
}

impl PyrApp {
    /// Leaves the craps table I'm at (standing up: what may come off comes back; a pass line with
    /// a point on keeps working, and is paid when it's decided).
    pub fn craps_table_leave(&mut self) {
        if let Some((key, id)) = self.poker.casino.crt.at.take() {
            self.engine.poker(&key, ToServer::CrapsLeave { table: id });
            self.engine.poker(&key, ToServer::CrapsUnwatch { table: id });
            self.engine.table_left(&key, SeedAt::Craps, id);
        }
        let t = &mut self.poker.casino.crt;
        t.desired = None;
        t.rolled = None;
        t.playing_chips = None;
        t.piles.clear();
    }

    /// The craps tables' page: the tables along the top, the table, the seats, the controls.
    pub(super) fn craps_table_page(&mut self, ui: &mut egui::Ui, s: &ServerView, area: Rect) {
        let now = Instant::now();
        let key = s.key.clone();
        if self.poker.casino.crt.asked.is_none_or(|t| t.elapsed() > Duration::from_secs(8)) {
            self.poker.casino.crt.asked = Some(now);
            self.engine.poker(&key, ToServer::CrapsTables);
        }
        let tables = s.poker.craps_tables.clone().unwrap_or_default();
        let mine = self.poker.casino.crt.at.clone().filter(|(k, _)| *k == key).map(|(_, id)| id);
        let at = match mine {
            Some(id) if tables.is_empty() || tables.iter().any(|t| t.id == id) => Some(id),
            _ => tables.first().map(|t| t.id),
        };
        let live = s.poker.craps.clone().filter(|c| Some(c.view.id) == at);
        if let Some(id) = at {
            let moved = self.poker.casino.crt.at != Some((key.clone(), id));
            if moved || (live.is_none() && self.poker.casino.crt.watch_asked.is_none_or(|t| t.elapsed() > Duration::from_secs(3))) {
                self.poker.casino.crt.at = Some((key.clone(), id));
                self.poker.casino.crt.watch_asked = Some(now);
                self.engine.poker(&key, ToServer::CrapsWatch { table: id });
            }
        }
        let p = ui.painter().clone();
        let time = ui.ctx().input(|i| i.time) as f32;
        vgrad(&p, area, Color32::from_rgb(0x07, 0x14, 0x0e), Color32::from_rgb(0x02, 0x06, 0x04));
        let strip = Rect::from_min_size(area.min, vec2(area.width(), STRIP_H));
        // The table: a wooden rail round the felt, the seats along the near side.
        let [felt, plates, bar] = set_out(area);
        // (0.16.29: a real one's picture, its walls round the felt however wide the window is; whoever's playing stands along its near rail.)
        const WALL: f32 = 0.36;
        let outer = Rect::from_min_max(felt.min - vec2(266.6, 217.0) * WALL, pos2(felt.right() + 263.0 * WALL, (felt.bottom() + 210.0 * WALL).max(area.bottom())));
        if !super::pics::nine(&p.with_clip_rect(area.intersect(p.clip_rect())), "table-craps", outer, [341.0, 292.0, 338.0, 285.0], WALL) {
            vgrad(&p, felt, Color32::from_rgb(0x0f, 0x60, 0x3e), Color32::from_rgb(0x08, 0x42, 0x2a));
        }
        let Some(live) = live else {
            self.crt_tables_strip(ui, s, strip, &tables, at, None);
            p.text(felt.center(), Align2::CENTER_CENTER, if s.poker.craps_tables.is_none() { "Setting out the tables…" } else { "Sitting you at the table…" }, theme::bold_font(16.0), col::MUTED);
            return;
        };
        let v = live.view.clone();
        // (My chips stay on the layout from roll to roll, and my seed goes with each: without one of mine the dice are the house's alone, with it knowing what
        // rides. So as a roll's betting opens, the same bets go to it again with a new one.)
        if v.stage == CrapsStage::Betting
            && self.poker.casino.crt.seeded != Some((v.id, v.roll_no))
            && let Some(mine) = v.my_seat.and_then(|i| v.seats.get(i as usize)?.as_ref()).filter(|x| x.bets.total() > 0)
        {
            self.poker.casino.crt.seeded = Some((v.id, v.roll_no));
            self.engine.craps_bets(&key, v.id, Coming { no: v.roll_no, print: v.commit }, mine.bets.clone(), mine.ready);
        }
        // (What this server's tables take: buys and lays since 0.13.23, lay odds since 0.13.6.
        // An older server's table keeps the layout it knows, as 0.13.28 shows it there.)
        let strips = s.has(pyr_proto::control::CRAPS_BUY_LAY_FEATURE);
        let lay_odds = s.has(LAY_ODDS_FEATURE);
        // The roll on the table, on its own clock (joined late: part way through already).
        let shown = (v.stage == CrapsStage::Shown).then(|| v.last.clone()).flatten();
        if let Some(r) = &shown
            && self.poker.casino.crt.rolled.is_none_or(|(n, _)| n != r.roll)
        {
            let ms_left = v.ms_left.saturating_sub(live.at.elapsed().as_millis() as u64);
            let since = Duration::from_millis(SHOW_MS.saturating_sub(ms_left));
            let rolled = now.checked_sub(since).unwrap_or(now);
            self.poker.casino.crt.rolled = Some((r.roll, rolled));
            let k = since.as_secs_f32();
            if k < 0.3 {
                self.poker.casino.sound_in(0.0, Cue::DiceRoll, 0.3, 0.8);
            }
            // (Over the far wall: it was called out across the numbers, on what had just won.)
            let up = live.rolls.len().min(rolls_up(&p, area, felt));
            self.crt_result_for_me(&v, r, rolled, now, |won| win_called(&p, area, felt, up, v.streak, won));
        }
        let since = self.poker.casino.crt.rolled.filter(|(n, _)| shown.as_ref().is_some_and(|r| r.roll == *n)).map(|(_, d)| now.duration_since(d).as_secs_f32());
        let landed = since.is_some_and(|k| k >= ROLL_SECS);
        if v.stage == CrapsStage::Betting {
            self.poker.casino.crt.thrown = Some(Thrown::of(&v));
        }
        let thrown = self.poker.casino.crt.thrown.clone().filter(|t| shown.as_ref().is_some_and(|r| r.roll == t.roll));
        // (While the dice are in the air all of the page goes by the table as it was when they were thrown.)
        let flying = shown.is_some() && !landed;
        let seen = match &shown {
            Some(r) if flying => in_the_air(&v, r, thrown.as_ref()),
            _ => v.clone(),
        };
        // (The tables, over this one's far side, which goes up under them.)
        self.crt_tables_strip(ui, s, strip, &tables, at, Some(seen.point));
        let spots = layout(&p, felt, v.id, seen.point, strips, lay_odds);
        // My chips while my bets ride.
        let mine_in = v.my_seat.and_then(|m| v.seats.get(m as usize).cloned().flatten()).is_some_and(|x| x.bets.total() > 0);
        if mine_in && v.stage == CrapsStage::Betting {
            self.poker.casino.crt.playing_chips = Some(chips_now(s));
        }
        // Everyone's chips on the layout (mine as I put them down, till the table has them), the others' first.
        let desired = self.poker.casino.crt.desired.clone().filter(|(n, _)| *n == v.roll_no && !flying).map(|(_, b)| b);
        let size = chip_size(numbers_of(felt).size(), strips);
        let mine_at = v.my_seat.map(usize::from);
        let where_at = |spot: Spot, r: Rect, i: usize| {
            (chips_on(r, spot, chips_place(i, mine_at), size), if mine_at == Some(i) { size } else { THEIRS * size })
        };
        let mut order: Vec<usize> = (0..v.seats.len()).collect();
        order.sort_by_key(|i| Some(*i) == mine_at);
        for i in order {
            let Some(x) = &seen.seats[i] else { continue };
            let me = mine_at == Some(i);
            let bets = if me { desired.clone().unwrap_or_else(|| x.bets.clone()) } else { x.bets.clone() };
            let ghost = me && desired.as_ref().is_some_and(|d| *d != x.bets);
            for (spot, r) in &spots {
                let a = amount(&bets, *spot);
                if a == 0 {
                    continue;
                }
                let (c, cr_) = where_at(*spot, *r, i);
                let mut g = p.clone();
                if ghost {
                    g.set_opacity(0.6);
                }
                chip_ring(&g, c, cr_, SEAT_COLORS[i], me);
                // (Mine as I piled them, while they still come to what's on the bet.)
                match self.poker.casino.crt.pile(*spot, a) {
                    _ if !me => their_chips(&g, c, cr_, a),
                    Some(chips) => chip_pile(&g, c, cr_, chips, a, tag_on(*r, c, cr_)),
                    None => chip_pile(&g, c, cr_, &super::stack_of(a), a, tag_on(*r, c, cr_)),
                }
            }
        }
        // What the roll did with each bet: swept up to the stickman, or paid where it lies and pushed across to whose it is.
        if let (Some(was), Some(t)) = (&thrown, since.map(|k| k - ROLL_SECS).filter(|t| (0.0..SEEN_TO).contains(t))) {
            let sweep = ease_out(((t - 0.35) / 0.6).clamp(0.0, 1.0));
            let push = ease_out(((t - 1.35) / 0.6).clamp(0.0, 1.0));
            for (i, x) in v.seats.iter().enumerate().filter_map(|(i, x)| Some((i, x.as_ref()?))) {
                for d in &x.decided {
                    let Some((spot, r)) = place_of(&d.bet).and_then(|at| spots.iter().find(|(s, _)| *s == at).copied().or_else(|| Some((at, odds_at(felt, strips, at)?)))) else { continue };
                    let (c, cr_) = where_at(spot, r, i);
                    let mut g = p.clone();
                    // (Mine as I piled them, what they come to at their foot as while they lay there: it jumped up over them as they went. What the others' come to isn't on them.)
                    let foot = tag_on(r, c, cr_) - c;
                    let mine = (mine_at == Some(i)).then(|| self.poker.casino.crt.pile(spot, d.stake).cloned());
                    let stacked = |g: &egui::Painter, at: Pos2, a: u64| match &mine {
                        None => their_chips(g, at, cr_, a),
                        Some(piled) => chip_pile(g, at, cr_, &piled.clone().filter(|_| a == d.stake).unwrap_or_else(|| super::stack_of(a)), a, at + foot),
                    };
                    if !d.won {
                        let stake = was.bets.get(i).and_then(|b| b.as_ref()).map_or(d.stake, |b| amount(b, spot));
                        let to = pos2(felt.center().x, felt.top() - 30.0);
                        g.set_opacity(1.0 - sweep);
                        stacked(&g, c + (to - c) * sweep, stake);
                        continue;
                    }
                    // (What stays up is there already, and what it's won is beside it.)
                    let up = stays_up(&d.bet);
                    let at = if up { c + vec2(1.15 * cr_, -0.55 * cr_) } else { c };
                    let come = ease_out((t / 0.25).min(1.0));
                    let light = come * (1.0 - push);
                    radial(&p, c, cr_ * 3.0, col::GOLD.gamma_multiply(0.55 * light), Color32::TRANSPARENT);
                    let to = self.crt_plate_at(plates, i);
                    g.set_opacity(come * (1.0 - push * push));
                    if !up {
                        chip_ring(&g, at, cr_, SEAT_COLORS[i], mine_at == Some(i));
                    }
                    // (Beside what stays up it's a stack of its own, with what it comes to over it.)
                    if up && mine.is_some() {
                        chip_stack(&g, at + (to - at) * push, cr_, d.returned);
                    } else {
                        stacked(&g, at + (to - at) * push, d.returned);
                    }
                }
            }
        }
        // Clicks on the layout: my bets.
        self.crt_clicks(ui, s, &seen, &spots, desired.clone(), !flying);
        // The dice, thrown from the shooter's seat; the call; each seat's result.
        if let (Some(r), Some(k)) = (&shown, since) {
            let g = print(numbers_of(felt).size());
            let [lie, say] = ends(&p, felt, strips, lay_odds);
            let from = self.crt_plate_at(plates, r.shooter.unwrap_or(2) as usize) - vec2(0.0, 40.0);
            // (A little differently each time: where they lie, how they're turned, and where along the far wall they come back from.)
            let odd = |n: u64| ((r.roll ^ v.id.rotate_left(17)).wrapping_add(n).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40) as f32 / (1u64 << 24) as f32 - 0.5;
            let (side, land) = dice_in(lie, g, odd(1));
            let u = (k / ROLL_SECS).min(1.0);
            let mut dice: Vec<cube::Die> = [r.dice.0, r.dice.1]
                .into_iter()
                .zip([0.0f32, 1.0])
                .map(|(face, i)| {
                    let to = land + vec2(i * 1.5 * side, (i - 0.5) * (0.36 + 0.3 * odd(2)) * side);
                    let wall = pos2(theme::within(land.x + (land.x - from.x) * 0.45 + (i - 0.5) * 1.8 * side + 60.0 * odd(3), felt.left() + side, felt.right() - side), felt.top() + 0.3 * side);
                    let by = [-0.30, 0.42][i as usize] + 0.3 * odd(4 + i as u64);
                    cube::thrown(from + vec2((i - 0.5) * 1.3 * side, 0.0), Some(wall), to, face, by, u)
                })
                .collect();
            dice.sort_by(|a, b| a.at.y.total_cmp(&b.at.y));
            for d in &dice {
                cube::draw(&p, d, side, cube::RUBY);
            }
            if landed {
                let a = ((k - ROLL_SECS) / 0.25).min(1.0);
                let (lines, f, wide) = called(&p, &call(r.dice, r.point_before, r.point_after), say.size(), 36.0 * g);
                let plate = Rect::from_center_size(say.center(), vec2(wide, LEADING * f * lines.len() as f32) + round_it(say.size()));
                p.rect_filled(plate, theme::r(14), Color32::from_black_alpha((205.0 * a) as u8));
                p.rect_stroke(plate, theme::r(14), Stroke::new(1.0f32, col::GOLD.gamma_multiply(0.6 * a)), StrokeKind::Inside);
                for (n, line) in lines.iter().enumerate() {
                    let at = plate.center() + vec2(0.0, (n as f32 - (lines.len() as f32 - 1.0) / 2.0) * LEADING * f);
                    glow_text(&p, at, Align2::CENTER_CENTER, line, theme::bold_font(f), col::GOLD2.gamma_multiply(a), Color32::from_black_alpha((120.0 * a) as u8));
                }
            }
        }
        // The seats (the shooter's the one who threw, till the dice land; and what everybody has on the layout is what they'd put there: "no bets", it said, with the dice in the air and
        // forty riding on them).
        for i in 0..SEATS {
            let seat = seen.seats.get(i).cloned().flatten();
            let result = if landed { seat.as_ref().filter(|x| !x.decided.is_empty()).map(|x| net(&x.decided)) } else { None };
            self.crt_seat(ui, s, &seen, i as u8, seat.as_ref(), plates, result, time);
        }
        // The rolls lately, the last of them at the right, on a plate of their own on the rail. (They were bare numbers on the wood, with no saying of what.)
        let rolls: Vec<u8> = live.rolls.iter().skip(usize::from(flying)).take(rolls_up(&p, area, felt)).map(|(a, b)| a + b).collect();
        let (plate, to) = rolls_plate(&p, felt, rolls.len());
        if let Some(plate) = plate {
            on_the_wall(&p, plate);
            p.text(plate.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, "LAST ROLLS", theme::bold_font(13.0), col::GOLD2);
            for (i, n) in rolls.iter().enumerate() {
                let r = Rect::from_center_size(pos2(plate.right() - 20.0 - ROLL_W * i as f32, plate.center().y), vec2(27.0, 21.0));
                if *n == 7 {
                    p.rect_filled(r, theme::r(6), col::RED);
                }
                p.text(r.center(), Align2::CENTER_CENTER, n.to_string(), theme::bold_font(15.0), if *n == 7 { Color32::WHITE } else { col::TEXT.gamma_multiply(1.0 - 0.045 * i as f32) });
            }
        }
        if seen.streak > 0 {
            let plate = points_plate(&p, felt, to, seen.streak);
            on_the_wall(&p, plate);
            p.text(plate.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, POINTS, theme::bold_font(13.0), col::GOLD2);
            p.text(plate.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, seen.streak.to_string(), theme::bold_font(15.0), col::TEXT);
        }
        self.crt_controls(ui, s, &seen, live.at, bar, flying);
        // Emotes, big over the plate of whoever sent them.
        super::emotes::pops(&p, ui.ctx(), &s.poker.game_emotes, TableGame::Craps, v.id, 112.0, |seat| self.crt_plate_at(plates, (seat as usize).min(SEATS - 1)) - vec2(0.0, 58.0));
    }

    /// Clicks on the layout: the chip picked onto a bet (right-click takes it down), where the
    /// game allows it now; a bet's words by the pointer.
    fn crt_clicks(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &CrapsView, spots: &[(Spot, Rect)], desired: Option<Bets>, open: bool) {
        // (Whoever only watches is told what's what as well, and can't put anything down.)
        let seat = v.my_seat.and_then(|me| v.seats.get(me as usize).cloned().flatten());
        let open = open && seat.is_some();
        let mine = seat.map(|x| x.bets).unwrap_or_default();
        let p = ui.painter().clone();
        let have = desired.unwrap_or_else(|| mine.clone());
        let table = Table { point: v.point, bets: mine.clone(), streak: v.streak };
        let chip = self.poker.casino.chip;
        // The chips I have left to put down (what's on the table is taken already).
        let left = (chips_now(s) + mine.total()).saturating_sub(have.total());
        let mut tip = None;
        for (spot, r) in spots {
            let resp = ui.interact(*r, ui.id().with(("crt-spot", format!("{spot:?}"))), Sense::click());
            if resp.hovered() {
                p.rect_filled(*r, 0, Color32::from_white_alpha(16));
                tip = Some((*r, words(*spot, v.point, amount(&have, *spot), chip), whose(v, *spot, &have)));
                if open {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
            if !open {
                continue;
            }
            if resp.clicked() {
                let before = amount(&have, *spot);
                let mut want = have.clone();
                *slot(&mut want, *spot) += chip;
                if *spot == Spot::Odds
                    && let Some(pt) = v.point
                {
                    want.pass_odds = want.pass_odds.min(want.pass * cr::max_odds(pt));
                }
                // Each bet brought into what this table takes first.
                let fitted = pyr_poker::crapsroom::fit(&mut want, v.min_bet, v.max_bet);
                let more = want.total().saturating_sub(have.total());
                if want == have {
                    // (At the table's most already.)
                    if fitted {
                        self.casino_says(news::of_fitted(v.min_bet, v.max_bet, ""));
                    }
                    continue;
                }
                if let Err(e) = cr::check_change(&table, &want) {
                    self.casino_says(news::of_no(&e));
                } else if more > left {
                    // (0.13.24: a bet that's more than I have says so and stays off the table.
                    // Better than 0.13.28: it said to pick a smaller chip when the rack had none.)
                    let smaller = super::table_chips(v.min_bet, v.max_bet).0 < chip;
                    self.casino_says(news::of_no(&format!("You have {} chips left to put down{}", chips_text(left), if chip > left && smaller { ": pick a smaller chip" } else { "" })));
                } else {
                    if fitted {
                        self.casino_says(news::of_fitted(v.min_bet, v.max_bet, ""));
                    }
                    self.poker.casino.crt.pile_add(*spot, before, chip);
                    self.crt_send(s, v, want, false);
                }
            } else if resp.secondary_clicked() && amount(&have, *spot) > 0 {
                let mut want = have.clone();
                *slot(&mut want, *spot) = 0;
                match cr::check_change(&table, &want) {
                    Ok(()) => self.crt_send(s, v, want, false),
                    Err(e) => self.casino_says(news::of_no(&e)),
                }
            }
        }
        if let Some((of, t, whose)) = tip {
            // Under the place it's about, wrapped, and kept on the screen (0.13.23). (By the pointer, it was over the chips on it.)
            let t = if whose.is_empty() { t } else { format!("{t}\nOn it: {whose}") };
            let g = p.layout(t, theme::bold_font(15.0), col::GOLD2, 460.0);
            let size = g.size() + vec2(16.0, 10.0);
            let screen = ui.ctx().content_rect().shrink(6.0);
            let r = Rect::from_min_size(tip_at(of, ui.ctx().pointer_hover_pos().unwrap_or(of.center()).x, size, screen), size);
            // (Over the chat button and whatever else is on the page.)
            let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, ui.id().with("crt-tip")));
            // (Nothing's to be read through it: the names on the seats' plates were.)
            p.rect_filled(r, theme::r(8), Color32::from_rgb(16, 10, 11));
            p.rect_stroke(r, theme::r(8), Stroke::new(1.0f32, col::GOLD.gamma_multiply(0.45)), StrokeKind::Inside);
            p.galley(r.min + vec2(8.0, 5.0), g, col::GOLD2);
        }
    }

    /// My bets to the table (shown at once; the table's own once it has them).
    fn crt_send(&mut self, s: &ServerView, v: &CrapsView, bets: Bets, ready: bool) {
        self.poker.casino.crt.desired = Some((v.roll_no, bets.clone()));
        self.poker.casino.crt.seeded = Some((v.id, v.roll_no));
        self.poker.casino.sound_in(0.0, Cue::Chips, 0.0, 0.45);
        self.engine.craps_bets(&s.key, v.id, Coming { no: v.roll_no, print: v.commit }, bets, ready);
    }

    /// Where seat `i`'s plate is along the rail.
    fn crt_plate_at(&self, plates: Rect, i: usize) -> Pos2 {
        // (Seat 0 on the right, as at the other tables: the dealer's left.)
        // (Clear of what's said over the controls, under them.)
        let w = plates.width() / SEATS as f32;
        pos2(plates.right() - w * (i as f32 + 0.5), plates.bottom() - 52.0)
    }

    /// One seat along the rail: who's in it (the shooter with the dice), or an open seat; what
    /// the roll did for them.
    #[allow(clippy::too_many_arguments)]
    fn crt_seat(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &CrapsView, i: u8, seat: Option<&CrapsSeatView>, plates: Rect, result: Option<i64>, time: f32) {
        let p = ui.painter().clone();
        let c = self.crt_plate_at(plates, i as usize);
        let me = v.my_seat == Some(i);
        let color = SEAT_COLORS[i as usize];
        let w = plate_wide(plates);
        let plate = Rect::from_center_size(c, vec2(w, 52.0));
        match seat {
            Some(x) => {
                let shooter = v.shooter == Some(i);
                if me {
                    radial(&p, c, w * 0.7, col::GOLD.gamma_multiply(0.12 + 0.04 * (time * 2.0).sin()), Color32::TRANSPARENT);
                }
                p.rect_filled(plate.translate(vec2(0.0, 3.0)), theme::r(16), Color32::from_black_alpha(120));
                super::look::fill(&p, plate, 16.0, 1, |_, y| super::mix(super::look::TOP, super::look::FOOT, y));
                p.rect_stroke(plate, theme::r(16), Stroke::new(if me { 2.5f32 } else { 1.5 }, color.gamma_multiply(if me { 1.0 } else { 0.8 })), StrokeKind::Inside);
                let face_c = plate.left_center() + vec2(26.0, 0.0);
                if x.bot {
                    crate::poker::cast::bot_face(&p, face_c, 17.0, &x.name, pyr_poker::bots::Level::Regular);
                } else {
                    let face = self.face(ui.ctx(), s, &x.player);
                    crate::app::avatar(&p, face_c, 17.0, &x.player, &x.name, false, Color32::BLACK, face);
                }
                let says = on_a_plate(&p, plate, &x.name, x.bets.total(), x.bot, shooter);
                p.galley(says.name.min, says.named, if me { col::GOLD2 } else { col::TEXT });
                p.galley(says.down.min, says.has, col::MUTED);
                if x.bot {
                    let tag = says.bot;
                    p.rect_filled(tag, theme::r(5), Color32::from_rgb(0x3d, 0x5f, 0xc4));
                    p.text(tag.center(), Align2::CENTER_CENTER, "BOT", theme::bold_font(11.0), Color32::WHITE);
                    let resp = ui.interact(plate, ui.id().with(("crt-bot", i)), Sense::click()).on_hover_text(format!("{}: a bot that bets {}. It plays with the house's chips.", x.name, x.style));
                    super::menus::right_click(&resp, |ui| {
                        if super::menus::row(ui, crate::icons::leave, &format!("Ask {} to leave", x.name)).clicked() {
                            self.engine.poker(&s.key, ToServer::CrapsBot { table: v.id, seat: i, add: false });
                            ui.close();
                        }
                    });
                }
                if shooter {
                    // The dice, by the shooter.
                    if let Some(d) = says.dice {
                        cube::draw(&p, &cube::lying(d - vec2(10.0, 2.0), 5, -0.2), 16.0, cube::RUBY);
                        cube::draw(&p, &cube::lying(d + vec2(9.0, 1.0), 2, 0.3), 16.0, cube::RUBY);
                    }
                    let tag = Rect::from_center_size(plate.center_top() - vec2(0.0, 2.0), vec2(86.0, 21.0));
                    p.rect_filled(tag, theme::r(9), col::RED);
                    p.text(tag.center(), Align2::CENTER_CENTER, "SHOOTER", theme::bold_font(12.5), Color32::WHITE);
                } else if x.ready && v.stage == CrapsStage::Betting {
                    let tag = Rect::from_center_size(plate.center_top() - vec2(0.0, 2.0), vec2(64.0, 19.0));
                    p.rect_filled(tag, theme::r(8), Color32::from_rgb(0x1e, 0x5a, 0x34));
                    p.text(tag.center(), Align2::CENTER_CENTER, "READY", theme::bold_font(12.0), col::WIN);
                }
                if let Some(n) = result.filter(|n| *n != 0) {
                    let (text, fill) = if n > 0 { (format!("+{}", chips_text(n as u64)), col::WIN) } else { (format!("−{}", chips_text(n.unsigned_abs())), col::LOSE) };
                    let r = Rect::from_center_size(plate.center_top() - vec2(0.0, 24.0), vec2(16.0 + text.len() as f32 * 9.0, 24.0));
                    p.rect_filled(r, theme::r(12), Color32::from_black_alpha(215));
                    p.rect_stroke(r, theme::r(12), Stroke::new(1.5f32, fill), StrokeKind::Inside);
                    p.text(r.center(), Align2::CENTER_CENTER, text, theme::bold_font(14.0), fill);
                }
            }
            None => {
                p.rect_filled(plate, theme::r(16), Color32::from_black_alpha(150));
                p.rect_stroke(plate, theme::r(16), Stroke::new(1.25f32, color.gamma_multiply(0.45)), StrokeKind::Inside);
                let sitting = v.my_seat.is_some();
                let [sit, bot] = open_at(plate, sitting);
                if !sitting {
                    let sr = sit;
                    let resp = super::look::seat_button(ui, sr, ("crt-sit", i), false);
                    if resp.on_hover_text("Sit here").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.poker.casino.crt.desired = None;
                        self.engine.poker(&s.key, ToServer::CrapsSit { table: v.id, seat: i });
                    }
                }
                let bresp = super::look::seat_button(ui, bot, ("crt-addbot", i), true);
                if bresp.on_hover_text("Seat a bot here: each bets its own way, with the house's chips").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.engine.poker(&s.key, ToServer::CrapsBot { table: v.id, seat: i, add: true });
                }
            }
        }
    }

    /// A roll's result for me, called out big once the dice land, the balance with it.
    fn crt_result_for_me(&mut self, v: &CrapsView, r: &CrapsReveal, rolled: Instant, now: Instant, called: impl Fn(u64) -> (String, (f32, f32))) {
        if self.poker.casino.crt.told == Some(r.roll) {
            return;
        }
        self.poker.casino.crt.told = Some(r.roll);
        let Some(me) = v.my_seat.and_then(|m| v.seats.get(m as usize).cloned().flatten()) else { return };
        let at = rolled + Duration::from_secs_f32(ROLL_SECS + 0.2);
        let back = at.saturating_duration_since(now).as_secs_f32();
        if let Some(chips) = self.poker.casino.crt.playing_chips.take() {
            self.poker.casino.hold = Some((chips, at));
        }
        if me.decided.is_empty() {
            return;
        }
        let n = net(&me.decided);
        let wagered: u64 = me.decided.iter().map(|d| d.stake).sum();
        if n > 0 {
            let (words, at) = called(n as u64);
            self.poker.casino.announce(words, "", col::WIN, at, back);
            self.poker.casino.sound_in(back, Cue::WinSmall, 0.0, 0.8);
            self.poker.casino.sound_in(back + 0.2, Cue::Chips, 0.0, 0.7);
        }
        self.poker.casino.celebrate(me.paid, wagered.max(1), false, back);
    }

    /// The tables, along the top: a card each (as 0.13.28's, see `picker`); click one to go to it
    /// (standing up from this one). `here`: the point at the one I'm at, as it's seen there.
    fn crt_tables_strip(&mut self, ui: &mut egui::Ui, s: &ServerView, strip: Rect, tables: &[pyr_poker::net::CrapsSummary], at: Option<u64>, here: Option<Option<u8>>) {
        let p = ui.painter().clone();
        vgrad(&p, strip, Color32::from_rgb(0x0c, 0x14, 0x10), Color32::from_rgb(0x05, 0x08, 0x06));
        let picks: Vec<super::picker::Pick> = tables.iter().map(|t| super::picker::Pick { id: t.id, name: t.name.clone(), min: t.min_bet, max: t.max_bet, seated: t.people + t.bots, note: here.filter(|_| at == Some(t.id)).unwrap_or(t.point).map(|n| format!("point {n}")) }).collect();
        if let Some(id) = super::picker::cards(ui, strip, &picks, SEATS, at, "crt-table", 12.0) {
            self.craps_table_leave();
            self.poker.casino.crt.at = Some((s.key.clone(), id));
            self.engine.poker(&s.key, ToServer::CrapsWatch { table: id });
            self.poker.casino.crt.watch_asked = Some(Instant::now());
        }
    }

    /// The controls along the bottom: the rack, Clear, Ready, and the shooter's Throw; or,
    /// watching, a seat to sit in.
    ///
    /// While the dice are out (`flying`), `v` is the table as it was when they were thrown: how much is left of what I've riding on them isn't told before they've come down.
    fn crt_controls(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &CrapsView, came: Instant, bar: Rect, flying: bool) {
        let p = ui.painter().clone();
        super::look::tray(&p, bar);
        let left = v.ms_left.saturating_sub(came.elapsed().as_millis() as u64);
        let secs = left.div_ceil(1000);
        let say = |text: String, color: Color32| {
            p.text(pos2(bar.left() + 22.0, bar.center().y), Align2::LEFT_CENTER, text, theme::bold_font(17.0), color);
        };
        let Some(me) = v.my_seat else {
            let free = v.seats.iter().position(|x| x.is_none());
            let mut words = match free {
                Some(_) => format!("{}: bets {} to {}. Sit in an open seat to play.", v.name, chips_text(v.min_bet), chips_text(v.max_bet)),
                None => format!("{} is full: watch, or try another table.", v.name),
            };
            if v.left.total() > 0 {
                words = format!("Your pass line's still working: {}. {words}", chips_text(v.left.total()));
            }
            say(words, col::MUTED);
            if let Some(seat) = free {
                let r = Rect::from_min_size(pos2(bar.right() - 176.0, bar.center().y - 24.0), vec2(160.0, 48.0));
                if button(ui, r, "sit", "Sit down", None, col::GOLD, true) {
                    self.poker.casino.crt.desired = None;
                    self.engine.poker(&s.key, ToServer::CrapsSit { table: v.id, seat: seat as u8 });
                }
            }
            return;
        };
        let mine = v.seats.get(me as usize).cloned().flatten();
        let on = self.poker.casino.crt.desired.clone().filter(|(n, _)| *n == v.roll_no).map(|(_, b)| b).or_else(|| mine.as_ref().map(|x| x.bets.clone())).unwrap_or_default();
        let ready = mine.as_ref().is_some_and(|x| x.ready);
        let shooter = v.shooter == Some(me);
        let up = Rect::from_min_size(pos2(bar.right() - 126.0, bar.center().y - 22.0), vec2(112.0, 44.0));
        if button(ui, up, "stand", "Stand up", None, Color32::from_white_alpha(30), true) {
            self.engine.poker(&s.key, ToServer::CrapsLeave { table: v.id });
            self.poker.casino.crt.desired = None;
            return;
        }
        let mut x = up.left() - 12.0;
        let mut place = |w: f32| {
            let r = Rect::from_min_size(pos2(x - w, bar.center().y - 24.0), vec2(w, 48.0));
            x -= w + 10.0;
            r
        };
        // Emotes, beside it.
        let em = place(56.0);
        if let Some(e) = super::emotes::button(ui, em, "craps-emotes", &mut self.poker.casino.emote_last) {
            self.engine.poker(&s.key, ToServer::GameEmote { game: TableGame::Craps, table: v.id, emote: e });
        }
        let betting = v.stage == CrapsStage::Betting;
        let space = super::keys::pressed(ui.ctx(), super::keys::Move::CrapsRoll);
        let clear_key = super::keys::pressed(ui.ctx(), super::keys::Move::CrapsClear);
        // (" · Space": the roll's key, as it is now.)
        let roll_key = super::keys::first_key(super::keys::Move::CrapsRoll).map(|k| format!(" · {k}")).unwrap_or_default();
        if shooter {
            // The shooter throws (once the bets are in), or the dice go by themselves at the end.
            let r = place(190.0);
            let sub = if betting { Some(format!("or they go in {secs}s{roll_key}")) } else { Some("the dice are coming back".into()) };
            if button(ui, r, "throw", "Throw the dice", sub, col::RED, betting) || (betting && space) {
                if let Some((_, d)) = self.poker.casino.crt.desired.clone() {
                    self.crt_send(s, v, d, true);
                }
                self.engine.poker(&s.key, ToServer::CrapsThrow { table: v.id });
            }
        } else {
            let r = place(170.0);
            let (label, sub) = if ready { ("Ready".to_string(), format!("dice in {secs}s")) } else { ("I'm ready".to_string(), if betting { format!("{secs}s to bet{roll_key}") } else { "next roll".into() }) };
            if (button(ui, r, "ready", &label, Some(sub), col::GOLD, betting && !ready) || (betting && !ready && space)) && betting {
                self.crt_send(s, v, on.clone(), true);
            }
        }
        // Buys are off on the come-out roll unless they're set working (0.13.23): the button
        // for it, while there's no point and I've a buy up.
        if v.point.is_none() && on.buy.iter().any(|b| *b > 0) {
            let r = place(150.0);
            let (label, sub) = if on.buys_working { ("Buys working", "on the come-out too") } else { ("Buys off", "on the come-out") };
            if button(ui, r, "buys-working", label, Some(sub.into()), Color32::from_white_alpha(30), betting) {
                let mut want = on.clone();
                want.buys_working = !want.buys_working;
                self.crt_send(s, v, want, false);
            }
        }
        let r = place(104.0);
        // (Not while the dice are out: what's left on the layout then isn't known yet.)
        let can = on.total() > 0 && !flying;
        if button(ui, r, "clear", "Clear", None, Color32::from_white_alpha(30), can) || (clear_key && can) {
            // Down comes what may (the pass line stays once there's a point).
            let mut want = Bets::default();
            if v.point.is_some() {
                want.pass = mine.as_ref().map(|x| x.bets.pass).unwrap_or(0);
            }
            self.crt_send(s, v, want, false);
        }
        // (What I had before a win that isn't told yet: a bigger chip on the rack told it.)
        let chips = self.poker.casino.hold.filter(|_| flying).map_or(chips_now(s), |(had, _)| had);
        let color = if on.total() > chips + mine.as_ref().map(|x| x.bets.total()).unwrap_or(0) { col::LOSE } else { col::GOLD2 };
        // The rack: the table's chips I can put down (0.13.24: a chip bigger than the chips I
        // had left could be picked, and every bet with it was refused), its smallest always.
        let (lo, hi) = super::table_chips(v.min_bet, v.max_bet);
        let chips_left = (chips + mine.as_ref().map(|x| x.bets.total()).unwrap_or(0)).saturating_sub(on.total());
        let hi = super::CHIPS.iter().copied().filter(|c| *c >= lo && *c <= chips_left).last().unwrap_or(lo).min(hi);
        self.rack_and_bet_from(ui, bar, x, (lo, hi), format!("On the layout {}", chips_text(on.total())), color);
        let shooter_name = v.shooter.and_then(|i| v.seats.get(i as usize).cloned().flatten()).map(|x| x.name);
        let hint = if !betting {
            if flying { "The dice are out!".to_string() } else { String::new() }
        } else if on.total() == 0 {
            format!("Pick a chip, then click a bet on the layout ({} to {} each)", chips_text(v.min_bet), chips_text(v.max_bet))
        } else if !shooter && let Some(n) = shooter_name {
            format!("{n} has the dice")
        } else {
            String::new()
        };
        if !hint.is_empty() {
            super::look::hint(&p, bar, &hint);
        }
        if betting {
            let frac = (left as f32 / BET_MS as f32).clamp(0.0, 1.0);
            let line = Rect::from_min_size(bar.left_top() + vec2(18.0, 0.0), vec2((bar.width() - 36.0) * frac, 3.0));
            p.rect_filled(line, theme::r(2), if frac > 0.3 { col::GOLD } else { col::LOSE });
        }
        // My bets are on the table now (or it said no, or the roll's gone by).
        if let Some((n, d)) = &self.poker.casino.crt.desired
            && (*n != v.roll_no || mine.as_ref().is_some_and(|x| x.bets == *d) || s.poker.error.is_some())
        {
            self.poker.casino.crt.desired = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pages craps is given, from the smallest there is; and the low, wide ones: the third's a window over the whole of a 1080 screen at 150%, where what a
    /// number pays was printed across its foot (Dec 29).
    fn pages() -> Vec<Rect> {
        let least = super::super::size::least_page(pyr_poker::casino::Game::Craps);
        [least, vec2(least.x, 726.0), vec2(1131.0, least.y), vec2(1500.0, least.y), vec2(1131.0, 800.0), vec2(2100.0, 790.0), vec2(968.0, 708.0), vec2(1000.0, 900.0), vec2(1140.0, 880.0), vec2(1290.0, 920.0), vec2(1616.0, 1022.0), vec2(2240.0, 1330.0)].map(|size| Rect::from_min_size(pos2(310.0, 92.0), size)).to_vec()
    }

    /// The felt on each of them.
    fn felts() -> Vec<Rect> {
        pages().into_iter().map(|page| set_out(page)[0]).collect()
    }

    /// Every bet the rules decide is found on the layout by its name, whatever's rolled, on a point or without one.
    #[test]
    fn every_decided_bet_has_its_place() {
        let mut all = Bets { pass: 10, pass_odds: 10, dont_pass: 10, dont_odds: 10, field: 10, any_seven: 10, any_craps: 10, place: [10; 6], hard: [10; 4], ..Default::default() };
        (all.buy, all.lay, all.buys_working) = ([20; 6], [40; 6], true);
        let mut seen = std::collections::HashSet::new();
        for point in [None].into_iter().chain(PLACE_NUMBERS.map(Some)) {
            for (a, b) in (1..=6).flat_map(|a| (1..=6).map(move |b| (a, b))) {
                let (_, o) = cr::settle(&Table { point, bets: all.clone(), streak: 0 }, (a, b));
                for d in o.decided {
                    let at = place_of(&d.bet).unwrap_or_else(|| panic!("{} is nowhere", d.bet));
                    assert!(amount(&all, at) > 0, "{}", d.bet);
                    seen.insert(format!("{at:?}"));
                }
            }
        }
        // (All of them: seven of one kind each, six numbers three ways and four hardways.)
        assert_eq!(seen.len(), 7 + 18 + 4, "{seen:?}");
    }

    /// How far a stack at `c` reaches, `k` round: mine with one chip, the others' with the three there may be (and the ring round it on the cloth).
    fn reach(c: Pos2, k: f32, mine: bool) -> Rect {
        let up = 0.788 + if mine { 0.0 } else { 2.0 * super::super::chips::STEP };
        Rect::from_min_max(c - vec2(RING * k, up * k), c + vec2(RING * k, 1.17 * k))
    }

    /// While the dice are in the air the page has the table as it was when they were thrown, whatever they come to: the point, whose dice they are and their points in a row, what everybody has on
    /// every bet, what's said about it, and what's still working of mine. (Dec 30: the shooter's points were gone from the wall as the dice left the hand, on a seven-out.)
    #[test]
    fn nothing_tells_a_roll_before_its_down() {
        let mut all = Bets { pass: 10, pass_odds: 10, dont_pass: 10, dont_odds: 10, field: 10, any_seven: 10, any_craps: 10, place: [10; 6], hard: [10; 4], ..Default::default() };
        (all.buy, all.lay, all.buys_working) = ([20; 6], [40; 6], true);
        let seat = |name: &str| CrapsSeatView {
            player: name.into(),
            name: name.into(),
            bot: false,
            level: 1,
            frame: String::new(),
            bets: all.clone(),
            ready: true,
            decided: Vec::new(),
            paid: 0,
            style: String::new(),
        };
        let every: Vec<Spot> = [Spot::Pass, Spot::Odds, Spot::DontPass, Spot::DontOdds, Spot::Field, Spot::AnySeven, Spot::AnyCraps]
            .into_iter()
            .chain((0..6).flat_map(|i| [Spot::Place(i), Spot::Buy(i), Spot::Lay(i)]))
            .chain((0..4).map(Spot::Hard))
            .collect();
        let mut told = 0;
        for point in [None].into_iter().chain(PLACE_NUMBERS.map(Some)) {
            let before = CrapsView {
                id: 1,
                name: "Lucky Sevens".into(),
                min_bet: 10,
                max_bet: 1_000,
                seats: vec![Some(seat("Mara")), None, Some(seat("Theo"))],
                stage: CrapsStage::Betting,
                ms_left: 900,
                roll_no: 7,
                commit: [1; 32],
                point,
                streak: 2,
                shooter: Some(2),
                last: None,
                my_seat: Some(0),
                left: Bets { pass: 50, ..Default::default() },
            };
            let says = |v: &CrapsView| every.iter().map(|s| (whose(v, *s, &v.seats[0].as_ref().unwrap().bets), words(*s, v.point, 10, 25))).collect::<Vec<_>>();
            for dice in (1..=6).flat_map(|a| (1..=6).map(move |b| (a, b))) {
                // (As the server has it the moment they're thrown.)
                let settled = |bets: &Bets| cr::settle(&Table { point, bets: bets.clone(), streak: 2 }, dice);
                let on = settled(&Bets::default()).0;
                let r = CrapsReveal { roll: 7, commit: [1; 32], house: [2; 32], seeds: Vec::new(), dice, point_before: point, point_after: on.point, shooter: Some(2) };
                let mut after = before.clone();
                (after.point, after.streak, after.stage, after.roll_no, after.left, after.last) = (on.point, on.streak, CrapsStage::Shown, 8, settled(&before.left).0.bets, Some(r.clone()));
                if point.is_some() && dice.0 + dice.1 == 7 {
                    after.shooter = Some(0);
                }
                for x in after.seats.iter_mut().flatten() {
                    let (t, o) = settled(&x.bets);
                    (x.bets, x.decided, x.paid, x.ready) = (t.bets, o.decided, o.paid, false);
                }
                let seen = in_the_air(&after, &r, Some(&Thrown::of(&before)));
                assert_eq!((seen.point, seen.streak, seen.shooter, &seen.left), (point, 2, Some(2), &before.left), "{point:?}, {dice:?}");
                assert_eq!(says(&seen), says(&before), "{point:?}, {dice:?}");
                assert_eq!((seen.roll_no, seen.stage), (8, CrapsStage::Shown));
                told += usize::from(says(&after) != says(&before) && (after.point, after.streak) != (point, 2));
                // Come to the table with them in the air: whose they are, and the point they're thrown on.
                let late = in_the_air(&after, &r, None);
                assert_eq!((late.point, late.shooter, late.streak), (point, Some(2), 0));
            }
        }
        // (There was something to tell on most of them: every come-out that sets a point, and every point made or lost.)
        assert!(told > 60, "{told}");
        // And what's on the page goes by that.
        let page = include_str!("crapstable.rs").split("pub(super) fn craps_table_page(").nth(1).and_then(|s| s.split("\n    }\n").next()).unwrap();
        let shown = page.split("self.crt_tables_strip(ui, s, strip, &tables, at, Some(seen.point));").nth(1).expect("the tables' cards go by it");
        for own in ["v.point", "v.streak", "v.shooter", "v.left", "&v,", "live.view"] {
            assert!(!shown.contains(own), "the page goes by {own}");
        }
    }

    /// However many rolls are up on the far wall, and however many points the shooter's made, a win of mine is called clear of both, in all of its words or in fewer; on the page, and off the
    /// numbers. In a window of the usual size a dozen rolls are there, and a win of a hundred thousand is said in full.
    #[test]
    fn a_wins_called_clear_of_whats_on_the_wall() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.debug_painter();
            for page in pages() {
                let felt = set_out(page)[0];
                let up = rolls_up(&p, page, felt);
                let usual = page.width() >= 1290.0;
                assert!(up >= 5 && (!usual || up == ROLLS), "{page:?}: {up} rolls");
                for (n, streak) in [0, 1, up].into_iter().flat_map(|n| [0, 1, 12].map(|s| (n, s))) {
                    let (plate, to) = rolls_plate(&p, felt, n);
                    let points = (streak > 0).then(|| points_plate(&p, felt, to, streak));
                    assert!(points.is_none_or(|r| plate.is_none_or(|l| r.right() + 6.0 < l.left() && r.y_range() == l.y_range())), "{page:?}, {n} rolls, {streak} points: {points:?} by {plate:?}");
                    for won in [29, 1_250, 125_000, 2_500_000, 100_000_000] {
                        let (words, (x, y)) = win_called(&p, page, felt, n, streak, won);
                        let call = Rect::from_center_size(page.min + page.size() * vec2(x, y), super::super::called_size(&p, page, &words, "").1);
                        let what = format!("{page:?}, {n} rolls, {streak} points: {words:?} at {call:?}");
                        assert!(plate.into_iter().chain(points).all(|r| !call.expand(3.0).intersects(r) && r.left() > felt.left()), "{what}, by {plate:?} and {points:?}");
                        assert!(page.contains_rect(call) && call.bottom() < numbers_of(felt).top(), "{what}");
                        assert!(words.starts_with("YOU WIN ") && (won > if usual { 125_000 } else { 1_250 } || words.ends_with(&chips_text(won))), "{what}");
                    }
                }
            }
        });
    }

    /// (Dec 29, a small window: "2 double · 12 triple" ran into the field's 2.) No two things that are written on the layout touch, on any felt there is, and none
    /// of them is outside it. And the puck lies on none of it.
    #[test]
    fn whats_printed_keeps_apart() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        for felt in felts() {
            for (strips, lay_odds) in [(true, true), (true, false), (false, false)] {
                let (_, words, _) = laid(&ctx, felt, strips, lay_odds);
                assert!(words.len() > 20);
                for (i, (a, at)) in words.iter().enumerate() {
                    assert!(felt.contains_rect(*at), "{felt:?}: {a:?} is at {at:?}");
                    for (b, there) in &words[i + 1..] {
                        assert!(!at.expand2(vec2(2.0, 0.5)).intersects(*there), "{felt:?}, {strips}, {lay_odds}: {a:?} {at:?} and {b:?} {there:?}");
                    }
                }
                // And the puck's off all of them, all round, whichever number it's on, and big enough to find.
                for point in [None].into_iter().chain(PLACE_NUMBERS.map(Some)) {
                    let (spots, words, _, (c, r)) = laid_on(&ctx, felt, strips, lay_odds, point);
                    let mut own = 0;
                    for (a, at) in &words {
                        if a == "ON" || a == "OFF" {
                            own += 1;
                            assert!(at.center().distance(c) < 2.0 && at.size().length() / 2.0 < r - 0.5, "{felt:?}: {a:?} {at:?} on a puck of {r}");
                            continue;
                        }
                        let off = c.distance(pos2(c.x.clamp(at.left(), at.right()), c.y.clamp(at.top(), at.bottom())));
                        assert!(off > r + 1.0, "{felt:?}, {strips}, {point:?}: the puck, {r} big at {c:?}, is {off} from {a:?} {at:?}");
                    }
                    assert_eq!(own, 1);
                    assert!(r > 11.0 && (felt.width() < 990.0 || r >= 14.5), "{felt:?}: a puck of {r}");
                    if let Some(i) = point.and_then(|n| PLACE_NUMBERS.iter().position(|x| *x == n)) {
                        let at = spots.iter().find(|(s, _)| *s == Spot::Place(i)).unwrap().1;
                        assert!(at.expand(2.5).contains_rect(Rect::from_center_size(c, Vec2::splat(2.0 * r))), "{felt:?}, {point:?}: at {c:?}, in {at:?}");
                    }
                }
            }
        }
    }

    /// (Dec 29, a small window: "200 on the layout" ran off the plate onto the next one's picture, and the dice lay on it.) Whoever's at the table, their name and
    /// what they have down are on their own plate, clear of a bot's tag, of the shooter's dice, and of their picture; the dice are there in a window of the
    /// usual size; and an open seat's buttons have room round their words.
    #[test]
    fn whats_on_a_plate_stays_on_it() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.debug_painter();
            for page in pages() {
                let [_, plates, _] = set_out(page);
                let plate = Rect::from_center_size(plates.center(), vec2(plate_wide(plates), 52.0));
                for (name, bot) in [("Ace", true), ("Cinder", true), ("Blaze", true), ("Windowlicker", false), ("gorpnostic", false), ("Bongo", false), ("Somebody with a long name", false)] {
                    for down in [0u64, 10, 200, 1_500, 24_000, 2_500_000, 100_000_000] {
                        for shooter in [false, true] {
                            let it = on_a_plate(&p, plate, name, down, bot, shooter);
                            let what = format!("{name} with {down} on a plate of {}: {:?} and {:?}", plate.width(), it.name, it.down);
                            let face = Rect::from_center_size(plate.left_center() + vec2(26.0, 0.0), Vec2::splat(34.0));
                            assert!(plate.shrink(4.0).contains_rect(it.name) && plate.shrink(4.0).contains_rect(it.down), "{what}");
                            assert!(!it.name.intersects(face) && !it.down.intersects(face) && it.name.bottom() <= it.down.top() + 5.0, "{what}");
                            assert!(!bot || (!it.named.elided && !it.bot.intersects(it.name) && !it.bot.intersects(it.down) && plate.contains_rect(it.bot)), "{what}: BOT at {:?}", it.bot);
                            assert!(!it.has.elided && (down == 0 || it.has.text().ends_with("down") || it.has.text().ends_with("on the layout")), "{what}: {:?}", it.has.text());
                            if let Some(d) = it.dice {
                                let two = Rect::from_min_max(d - vec2(22.0, 13.0), d + vec2(21.0, 13.0));
                                assert!(shooter && !two.intersects(it.down) && !two.intersects(it.bot), "{what}: the dice at {two:?}");
                            }
                            assert!(page.width() < 1290.0 || down > if shooter { 900 } else { 24_000 } || (it.dice.is_some() == shooter && it.has.text() == if down == 0 { "no bets".into() } else { format!("{} on the layout", chips_text(down)) }), "{what}: {:?}", it.has.text());
                        }
                    }
                }
                // Every bot at a table has its tag in the same place.
                let tags = ["Ace", "Blaze", "Cinder", "Dusk", "Ember", "Flint", "Gale", "Ivy", "Lux", "Moss", "Nova", "Sage", "Tarn", "Wren"].map(|n| on_a_plate(&p, plate, n, 10, true, false).bot);
                assert!(tags.iter().all(|t| *t == tags[0]), "a plate of {}: {tags:?}", plate.width());
                for sitting in [false, true] {
                    let [sit, bot] = open_at(plate, sitting);
                    for (r, word) in [(sit, "Sit"), (bot, "+ Bot")] {
                        let g = p.layout_no_wrap(word.to_string(), theme::bold_font((r.height() * 0.56).clamp(12.5, 17.0)), Color32::WHITE).size();
                        assert!(plate.contains_rect(r) && r.width() >= g.x + 10.0, "{word} is {} wide, in {} on a plate of {}", g.x, r.width(), plate.width());
                    }
                    assert!(sitting || sit.right() + 4.0 < bot.left());
                }
            }
        });
    }

    /// Every place there is on a layout, its box and how it's written on.
    fn laid(ctx: &egui::Context, felt: Rect, strips: bool, lay_odds: bool) -> (Vec<(Spot, Rect)>, Vec<(String, Rect)>, [Rect; 2]) {
        let (spots, words, free, _) = laid_on(ctx, felt, strips, lay_odds, Some(6));
        (spots, words, free)
    }

    /// The same with the puck on another point or on none; and where it is, and half of how big.
    #[allow(clippy::type_complexity)]
    fn laid_on(ctx: &egui::Context, felt: Rect, strips: bool, lay_odds: bool, point: Option<u8>) -> (Vec<(Spot, Rect)>, Vec<(String, Rect)>, [Rect; 2], (Pos2, f32)) {
        let (mut spots, mut free) = (Vec::new(), [Rect::NOTHING; 2]);
        let out = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            // (Each at a table of its own: the puck slides from where a table last had it.)
            let table = (felt.width() as u64 * 4_096 + felt.height() as u64) * 64 + u64::from(point.unwrap_or(0)) * 4 + u64::from(strips) * 2 + u64::from(lay_odds);
            spots = layout(&p, felt, table, point, strips, lay_odds);
            free = ends(&p, felt, strips, lay_odds);
        });
        let words = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect())) } else { None }).collect();
        let face = if point.is_some() { Color32::WHITE } else { Color32::from_rgb(0x18, 0x18, 0x1c) };
        let puck = out.shapes.iter().find_map(|s| if let egui::Shape::Circle(c) = &s.shape { (c.fill == face).then_some((c.center, c.radius)) } else { None });
        (spots, words, free, puck.expect("the puck's there"))
    }

    /// Everybody's chips are on their own places, off everything that's written there, and to be told from each other: no other's stack is more than half under
    /// mine or anybody's. And mine are big enough to read from a window of the usual size up, with what they come to at their foot, in the same box.
    #[test]
    fn the_chips_are_on_their_places() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        for felt in felts() {
            for strips in [true, false] {
                let size = chip_size(numbers_of(felt).size(), strips);
                assert!(felt.width().min(1.9 * felt.height()) < 1100.0 || size > 17.0, "{felt:?}: {size}");
                let (spots, words, _) = laid(&ctx, felt, strips, true);
                assert_eq!(spots.len(), 6 * if strips { 3 } else { 1 } + 11, "{spots:?}");
                for (spot, r) in &spots {
                    let on = |place: usize| reach(chips_on(*r, *spot, place, size), if place == 0 { size } else { THEIRS * size }, place == 0);
                    for a in 0..SEATS {
                        let (at, what) = (on(a), format!("{felt:?}, {strips}, {spot:?}: {a}'s {:?}", on(a)));
                        assert!(r.expand(2.5).contains_rect(at), "{what} isn't in {r:?}");
                        for (word, there) in words.iter().filter(|x| x.0 != "ON") {
                            assert!(!at.shrink(1.0).intersects(*there), "{what} is on {word:?} {there:?}");
                        }
                        // (From the back: mine are over the others', and one of the others' that's further down over one that's further up.)
                        let over: Vec<Rect> = (0..SEATS).filter(|b| *b == 0 || (a != 0 && on(*b).top() > at.top() + 0.5)).filter(|b| *b != a && a != 0).map(on).collect();
                        let seen = (0..400).filter(|i| {
                            let q = at.min + at.size() * vec2((i % 20) as f32 + 0.5, (i / 20) as f32 + 0.5) / 20.0;
                            !over.iter().any(|o| {
                                let d = (q - o.center()) / (o.size() / 2.0);
                                d.length() < 1.0
                            })
                        });
                        assert!(seen.count() >= 170, "{what} is under the others");
                    }
                    let c = chips_on(*r, *spot, 0, size);
                    let tag = Rect::from_center_size(tag_on(*r, c, size), vec2(48.0, 19.0));
                    assert!(r.contains_rect(tag) && (felt.width().min(1.9 * felt.height()) < 1100.0 || tag.top() > c.y + 0.3 * size), "{felt:?}, {spot:?}: the tag's at {tag:?}, in {r:?}");
                    for (word, there) in &words {
                        assert!(!tag.shrink(1.5).intersects(*there), "{felt:?}, {spot:?}: the tag is on {word:?}");
                    }
                }
            }
        }
    }

    /// The dice come to lie in the free end of the don't pass bar, and what they make is called in the pass line's, in letters that can be read across the room: clear
    /// of all that's written, of everybody's chips, and of each other. (They lay on the field's numbers, under a call that was over the buys.)
    #[test]
    fn the_dice_and_the_call_are_clear_of_it_all() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut calls: Vec<String> = Vec::new();
        for (a, b) in (1..=6u8).flat_map(|a| (1..=6u8).map(move |b| (a, b))) {
            for before in [None].into_iter().chain(PLACE_NUMBERS.map(Some)) {
                let after = match before {
                    None => PLACE_NUMBERS.contains(&(a + b)).then_some(a + b),
                    Some(p) => (a + b != 7 && a + b != p).then_some(p),
                };
                calls.push(call((a, b), before, after));
            }
        }
        calls.sort();
        calls.dedup();
        assert!(calls.len() > 30, "{calls:?}");
        for felt in felts() {
            for (strips, lay_odds) in [(true, true), (true, false), (false, false)] {
                let (spots, words, [lie, say]) = laid(&ctx, felt, strips, lay_odds);
                let size = chip_size(numbers_of(felt).size(), strips);
                let g = print(numbers_of(felt).size());
                let chips: Vec<Rect> = spots.iter().flat_map(|(s, r)| (0..SEATS).map(|a| reach(chips_on(*r, *s, a, size), if a == 0 { size } else { THEIRS * size }, a == 0)).collect::<Vec<_>>()).collect();
                let mut there = Vec::new();
                for odd in [-0.5f32, 0.0, 0.5] {
                    let (side, land) = dice_in(lie, g, odd);
                    assert!(side >= 28.0 || (felt.height() < 420.0 && side >= 20.0), "{felt:?}: dice of {side}");
                    let two = Rect::from_center_size(land, Vec2::splat(1.4 * side)).union(Rect::from_center_size(land + vec2(1.5 * side, 0.0), Vec2::splat(1.4 * side)));
                    assert!(lie.expand2(vec2(1.0, 8.0)).contains_rect(two), "{felt:?}: the dice at {two:?} aren't in {lie:?}");
                    there.push(two);
                }
                let _ = ctx.run(Default::default(), |ctx| {
                    let p = ctx.layer_painter(egui::LayerId::background());
                    for text in &calls {
                        let (lines, f, wide) = called(&p, text, say.size(), 36.0 * g);
                        assert_eq!(lines.join(" "), text.replace('|', " "));
                        let plate = Rect::from_center_size(say.center(), vec2(wide, LEADING * f * lines.len() as f32) + round_it(say.size()));
                        assert!(f >= 18.0 && (felt.width() < 1100.0 || f >= 27.0) && say.expand(1.0).contains_rect(plate), "{felt:?}: {lines:?} at {f}, {plate:?} in {say:?}");
                        there.push(plate);
                    }
                });
                for r in &there {
                    assert!(words.iter().all(|(_, w)| !r.intersects(*w)) && chips.iter().all(|c| !r.intersects(*c)), "{felt:?}: something's under {r:?}");
                }
            }
        }
    }

    /// The tip about a place is under it, or over it where there's no room, and all on the screen.
    #[test]
    fn a_tip_leaves_its_place_to_be_seen() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 1000.0));
        let size = vec2(420.0, 50.0);
        for of in [Rect::from_min_size(pos2(100.0, 200.0), vec2(130.0, 50.0)), Rect::from_min_size(pos2(1450.0, 930.0), vec2(140.0, 60.0)), Rect::from_min_size(pos2(4.0, 600.0), vec2(800.0, 90.0))] {
            for x in [of.left(), of.center().x, of.right()] {
                let r = Rect::from_min_size(tip_at(of, x, size, screen), size);
                assert!(screen.contains_rect(r) && !r.intersects(of), "{r:?} for {of:?}");
            }
        }
    }

    /// PASS LINE and DON'T PASS BAR are in the middle of their bars (a little to the left of it in a small window, clear of the chips), and they, the odds and
    /// everybody's chips are where they were when a point's made: all it does is open the odds.
    #[test]
    fn a_point_moves_nothing_but_the_puck() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        for felt in felts() {
            let mut laid = Vec::new();
            for point in [None, Some(6)] {
                let out = ctx.run(Default::default(), |ctx| {
                    let p = ctx.layer_painter(egui::LayerId::background());
                    laid.push(layout(&p, felt, 1, point, true, true));
                });
                let said = |words: &str| {
                    out.shapes.iter().find_map(|s| if let egui::Shape::Text(t) = &s.shape { (t.galley.text() == words).then(|| t.visual_bounding_rect()) } else { None }).unwrap_or_else(|| panic!("{words} isn't on it"))
                };
                let spots = laid.last().unwrap();
                for (words, spot) in [("PASS LINE", Spot::Pass), ("DON'T PASS BAR", Spot::DontPass)] {
                    let r = spots.iter().find(|(s, _)| *s == spot).unwrap().1;
                    let off = said(words).center() - r.center();
                    assert!((off.x.abs() < 1.5 || (felt.width() < 900.0 && (-14.0..0.0).contains(&off.x))) && off.y.abs() < 0.08 * r.height(), "{felt:?}: {words} is off by {off:?}");
                }
            }
            let (before, after) = (&laid[0], &laid[1]);
            assert!(before.iter().all(|x| after.contains(x)));
            assert_eq!(after.len(), before.len() + 2);
        }
    }
}
