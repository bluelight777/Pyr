//! Baccarat at a table of five (0.12.0 servers): people and bots around one shoe, a coup every
//! few seconds. The table is the Meshy art (`table-baccarat.webp`, burgundy felt in black leather),
//! with the layout drawn on its felt: the Player and Banker boxes under the dealer, the shoe, the
//! scoreboard of the coups so far, and round the rail each seat's own Player, Banker, Tie and pair
//! circles. The cards slide out of the shoe in dealing order and turn over a side at a time, the
//! third cards after; the winner's called and the chips go where they're owed. Every coup is
//! dealt again by this Pyr from its seeds (see `pyr_engine::poker::SharedLive`).

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_engine::poker::{Coming, SeedAt};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::bacroom::{BET_MS, SEATS, SHOW_MS};
use pyr_poker::cards::Card;
use pyr_poker::casino::baccarat::{self as bc, Bets, Side};
use pyr_poker::net::{BacMark, BacReveal, BacSeatView, BacStage, BacView, TableGame, ToServer};

use super::{chip_stack, chips_now, col, ease_back, ease_out, glow_text, hgrad, news, radial, vgrad};
use crate::app::PyrApp;
use crate::poker::cards::{self as cards, chips_text};
use crate::theme;

/// The art's size, and the part of it that always shows (the table, rail to rail).
const ART: Vec2 = vec2(1376.0, 774.0);
/// (All of its rail, and a little floor round it: it was cut off at both ends on most pages.)
const SHOW: Rect = Rect { min: pos2(96.0, 80.0), max: pos2(1280.0, 678.0) };
/// Each seat's betting circles' middle on the felt: seat 0 on the dealer's left (the right as
/// you look), round to seat 4.
const SEAT_AT: [(f32, f32); SEATS] = [(1100.0, 404.0), (944.0, 514.0), (688.0, 533.0), (432.0, 514.0), (276.0, 404.0)];
/// The Player and Banker boxes under the dealer, the shoe, the scoreboard.
const PLAYER_AT: (f32, f32) = (520.0, 252.0);
const BANKER_AT: (f32, f32) = (856.0, 252.0);
const SHOE_AT: (f32, f32) = (1068.0, 282.0);
const BOARD: Rect = Rect { min: pos2(508.0, 356.0), max: pos2(868.0, 470.0) };
const CARD: Vec2 = vec2(66.0, 92.0);
/// Two cards side by side, from one's middle to the other's.
const APART: f32 = 76.0;
/// A card's slide out of the shoe.
const SLIDE: f32 = 0.34;
/// Once a coup's called: how long the lost chips take to go, and the won ones to come; how long those stand there (and then there's betting on the next); and
/// how long they take to whoever's they are.
const PAY: f32 = 0.6;
const STAND: f32 = 1.2;
const HOME: f32 = 0.4;
const BAR_H: f32 = 96.0;
use super::picker::STRIP_H;
const PLAYER_BLUE: Color32 = Color32::from_rgb(0x3d, 0x8b, 0xff);
const BANKER_RED: Color32 = Color32::from_rgb(0xff, 0x4a, 0x4a);
const TIE_GREEN: Color32 = Color32::from_rgb(0x3a, 0xd0, 0x7a);

/// One of those for words on the red cloth, to be read: as they are, a quarter let through, they were hardly three times as light as it.
fn written(c: Color32) -> Color32 {
    super::mix(c, Color32::WHITE, 0.35)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    Player,
    Banker,
    Tie,
    PlayerPair,
    BankerPair,
}

const SPOTS: [Spot; 5] = [Spot::Player, Spot::Banker, Spot::Tie, Spot::PlayerPair, Spot::BankerPair];

impl Spot {
    /// Where it is in a seat's cluster (art units from the cluster's middle), and its size.
    fn place(self) -> ((f32, f32), f32) {
        match self {
            Spot::Player => ((-37.0, 14.0), 28.0),
            Spot::Banker => ((37.0, 14.0), 28.0),
            Spot::Tie => ((0.0, -30.0), 18.0),
            Spot::PlayerPair => ((-46.0, -33.0), 13.5),
            Spot::BankerPair => ((46.0, -33.0), 13.5),
        }
    }

    fn color(self) -> Color32 {
        match self {
            Spot::Player | Spot::PlayerPair => PLAYER_BLUE,
            Spot::Banker | Spot::BankerPair => BANKER_RED,
            Spot::Tie => TIE_GREEN,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Spot::Player => "PLAYER",
            Spot::Banker => "BANKER",
            Spot::Tie => "TIE",
            // (Whose is its colour, and what it says pointed at.)
            Spot::PlayerPair | Spot::BankerPair => "PAIR",
        }
    }

    /// The same in a letter or two, as the board over the table has them.
    fn letters(self) -> &'static str {
        match self {
            Spot::Player => "P",
            Spot::Banker => "B",
            Spot::Tie => "T",
            Spot::PlayerPair => "PP",
            Spot::BankerPair => "BP",
        }
    }

    /// The room there is for words in its circle, `sr` round: inside the thin ring there's in the bigger ones, and a little air.
    fn inside(self, sr: f32) -> f32 {
        if self.ringed() { sr - 0.17 * sr } else { sr - 2.2 }
    }

    /// How big the chips on it are, and how far under its middle (of how far round it is) the lowest one lies.
    fn chips(self, sr: f32) -> f32 {
        (sr * if self.ringed() { 0.62 } else { 0.8 }).max(7.0)
    }

    fn foot(self) -> f32 {
        if self.ringed() { 0.06 } else { 0.2 }
    }

    /// Whether there's a thin gold ring inside its own.
    fn ringed(self) -> bool {
        matches!(self, Spot::Player | Spot::Banker)
    }

    /// What's written in its circle, `sr` round, and in which letters: its word, as big as goes in there; or a letter or two, where it couldn't be read.
    /// (0.16.31: "BANKER" hung over the ring's edges on any page but a big one. In the narrow letters a table has them in they're half as big again as they were.)
    fn said(self, p: &egui::Painter, sr: f32) -> (&'static str, egui::FontId) {
        // (Its letters stand 0.73 of their size high: they're as wide as the circle is there.)
        let fits = |s: &str| {
            let g = p.layout_no_wrap(s.to_string(), theme::display_font("anton", 40.0), Color32::WHITE).size().x / 40.0;
            2.0 * self.inside(sr) / (g * g + 0.73 * 0.73).sqrt()
        };
        let word = fits(self.label());
        let (s, size) = if word >= 11.0 { (self.label(), word) } else { (self.letters(), fits(self.letters())) };
        (s, theme::display_font("anton", size.clamp(9.0, 26.0)))
    }

    fn tip(self) -> &'static str {
        match self {
            Spot::Player => "Player: pays 1 to 1",
            Spot::Banker => "Banker: pays 19 to 20 (a 5% commission)",
            Spot::Tie => "Tie: pays 8 to 1 (Player and Banker bets come back)",
            Spot::PlayerPair => "Player pair: the Player's first two cards a pair, pays 11 to 1",
            Spot::BankerPair => "Banker pair: the Banker's first two cards a pair, pays 11 to 1",
        }
    }

    fn of(self, b: &Bets) -> u64 {
        match self {
            Spot::Player => b.player,
            Spot::Banker => b.banker,
            Spot::Tie => b.tie,
            Spot::PlayerPair => b.player_pair,
            Spot::BankerPair => b.banker_pair,
        }
    }

    fn slot(self, b: &mut Bets) -> &mut u64 {
        match self {
            Spot::Player => &mut b.player,
            Spot::Banker => &mut b.banker,
            Spot::Tie => &mut b.tie,
            Spot::PlayerPair => &mut b.player_pair,
            Spot::BankerPair => &mut b.banker_pair,
        }
    }

    /// What it paid back on a coup (its stake with its win, or the stake back on a push).
    fn paid(self, b: &Bets, r: &BacReveal) -> u64 {
        let stake = self.of(b);
        match self {
            Spot::Player => match r.winner {
                Side::Player => stake * 2,
                Side::Tie => stake,
                Side::Banker => 0,
            },
            Spot::Banker => match r.winner {
                Side::Banker => stake + stake * 95 / 100,
                Side::Tie => stake,
                Side::Player => 0,
            },
            Spot::Tie => if r.winner == Side::Tie { stake * 9 } else { 0 },
            Spot::PlayerPair => if r.player_pair { stake * 12 } else { 0 },
            Spot::BankerPair => if r.banker_pair { stake * 12 } else { 0 },
        }
    }
}

#[derive(Default)]
pub struct BacTableUi {
    /// The table I'm at (watching, or sitting): its server and id.
    pub at: Option<(String, u64)>,
    asked: Option<Instant>,
    watch_asked: Option<Instant>,
    /// My bets as I put them down, for coup `.0` (shown till the table has them).
    desired: Option<(u64, Bets)>,
    /// The coup on the table and when it was dealt (everything about it times from then).
    dealt: Option<(u64, Instant)>,
    /// My chips while my bets are in (the balance waits for the coup's result), and the last coup
    /// whose result was called for me.
    playing_chips: Option<u64>,
    told: Option<u64>,
    /// My last coup's bets (for Rebet).
    rebet: Bets,
}

/// When each card of a coup comes out and turns over (seconds after the deal), and when the
/// result's called: the four cards out in turn, the Player's turned over, then the Banker's,
/// then the third cards one at a time.
struct Times {
    player: Vec<(f32, f32)>,
    banker: Vec<(f32, f32)>,
    result: f32,
}

fn times(r: &BacReveal) -> Times {
    let mut player = vec![(0.25, 2.2), (1.05, 2.2)];
    let mut banker = vec![(0.65, 3.0), (1.45, 3.0)];
    let mut t = 3.0;
    if r.player.len() > 2 {
        player.push((t + 0.8, t + 1.25));
        t += 1.25;
    }
    if r.banker.len() > 2 {
        banker.push((t + 0.8, t + 1.25));
        t += 1.25;
    }
    Times { player, banker, result: t + 0.7 }
}

/// Where a side's card `i` lies across, from the middle of its box, with its third `out` of the way there (0 with two of them): the row's in the middle whether
/// there are two in it or three. (The third was put out at its end, and the three of them lay over to one side.)
fn lies(side: Side, i: usize, out: f32) -> f32 {
    // (The Player's third goes to the left end, the Banker's to the right: away from each other.)
    let (third, room) = if side == Side::Player { (-1.5, 0.5) } else { (1.5, -0.5) };
    let at = match i {
        0 => -0.5,
        1 => 0.5,
        _ => third,
    };
    APART * (at + room * out)
}

/// How much of its word a circle shows: all of it while it's empty, none of it under chips. `coup`: what was on it for the coup that's shown, what that paid, and
/// how long ago it was called; `next`: what's on it for the next one.
fn word_there(coup: Option<(u64, u64, f32)>, next: u64) -> f32 {
    match coup {
        Some((stake, paid, t)) if t < STAND => match (stake, paid) {
            (0, _) => 1.0,
            // (It comes back as they're taken. It was gone till the next coup's betting.)
            (_, 0) => ((t - 0.15) / (PAY - 0.15)).clamp(0.0, 1.0),
            _ => 0.0,
        },
        _ if next > 0 => 0.0,
        Some((_, 1.., t)) => ((t - STAND) / HOME).clamp(0.0, 1.0),
        _ => 1.0,
    }
}

/// Somebody's bet on `spot`, its circle `sr` round `c`: what it comes to is on a tag at the foot of the bigger circles, no lower than `floor`, and over the stack
/// on the small ones. (It was over all of them: on the words, and the chips, of the small circles above.)
fn bet_on(p: &egui::Painter, spot: Spot, c: Pos2, sr: f32, floor: f32, amount: u64) {
    let (at, r) = (c + vec2(0.0, spot.foot() * sr), spot.chips(sr));
    if !spot.ringed() {
        return chip_stack(p, at, r, amount);
    }
    let them = super::stack_of(amount);
    super::chips::stack(p, at, r, &them, super::chips::STEP, "");
    if them.len() > 1 || amount != them[0] {
        super::chips_tag(p, pos2(c.x, tag_at(c.y, sr, floor)), amount);
    }
}

/// How far down that tag's middle is.
fn tag_at(y: f32, sr: f32, floor: f32) -> f32 {
    (y + sr - 9.0).min(floor - 10.0)
}

/// The lines of a call, one under the other, each as big beside the first as it's given (but never too small to read): as big as they go in `room`, the first no
/// more than `most`. The size of each one's letters, and the room it takes.
fn call_lines(p: &egui::Painter, room: Vec2, most: f32, lines: &[(&str, f32)]) -> Vec<(f32, Vec2)> {
    let at = |f: f32| -> Vec<(f32, Vec2)> {
        let one = |&(s, of): &(&str, f32)| {
            let size = (of * f).max(12.5);
            (size, p.layout_no_wrap(s.to_string(), super::said_font(s, theme::bold_font(size)), Color32::WHITE).size())
        };
        lines.iter().map(one).collect()
    };
    let mut f = most;
    let mut them = at(f);
    // (Letters aren't quite as much smaller as they're asked to be.)
    for _ in 0..4 {
        let (w, h) = them.iter().fold((0.0f32, 0.0), |(w, h), (_, s)| (w.max(s.x), h + s.y));
        let over = (room.x / w).min(room.y / h);
        if over >= 1.0 {
            break;
        }
        f *= 0.985 * over;
        them = at(f);
    }
    them
}

/// Where the art is on the screen.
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

/// A card sliding out of the shoe to `at`, face down, turning over at `flip` (seconds since the
/// deal, as `since` is).
fn card(p: &egui::Painter, shoe: Pos2, at: Pos2, size: Vec2, face: Card, appear: f32, flip: f32, since: f32) {
    if since < appear {
        return;
    }
    let k = ((since - appear) / SLIDE).min(1.0);
    let c = shoe + (at - shoe) * ease_out(k);
    p.rect_filled(Rect::from_center_size(c + vec2(2.0, 4.0), size), theme::r(6), Color32::from_black_alpha((80.0 * k) as u8));
    let turn = ((since - flip) / 0.32).clamp(0.0, 1.0);
    if turn > 0.5 {
        let w = size.x * (turn - 0.5) * 2.0;
        cards::face(p, Rect::from_center_size(c, vec2(w.max(2.0), size.y)), face, cards::four(), false);
    } else {
        let w = size.x * (1.0 - turn * 2.0).max(0.04);
        cards::soon(p, Rect::from_center_size(c, size), face, cards::four());
        cards::back(p, Rect::from_center_size(c, vec2(w, size.y)), "");
    }
}

/// A button on the controls; true when it's clicked.
fn button(ui: &mut egui::Ui, r: Rect, id: &str, text: &str, sub: Option<String>, fill: Color32, enabled: bool) -> bool {
    super::look::action(ui, r, ("bac", id), text, sub.as_deref(), fill, enabled)
}

/// The winner, called: "BANKER WINS", "PLAYER WINS", "TIE".
fn call(r: &BacReveal) -> (String, Color32) {
    let (p, b) = (bc::total(&r.player), bc::total(&r.banker));
    match r.winner {
        Side::Player => (format!("PLAYER WINS {p} TO {b}"), PLAYER_BLUE),
        Side::Banker => (format!("BANKER WINS {b} TO {p}"), BANKER_RED),
        Side::Tie => (format!("TIE · {p} ALL"), TIE_GREEN),
    }
}

/// What else there was to it, in smaller letters under that.
fn besides(r: &BacReveal) -> String {
    let natural = r.player.len() == 2 && r.banker.len() == 2 && bc::total(&r.player).max(bc::total(&r.banker)) >= 8;
    let both = r.player_pair && r.banker_pair;
    let them = [(natural, "NATURAL"), (r.player_pair && !both, "PLAYER PAIR"), (r.banker_pair && !both, "BANKER PAIR"), (both, "BOTH PAIRS")];
    them.iter().filter(|x| x.0).map(|x| x.1).collect::<Vec<_>>().join("  ·  ")
}

/// What a coup came to for me, with `paid` back of what I `wagered`: said under who won it. (Where I've lost, who won says so.)
fn for_me(paid: u64, wagered: u64) -> Option<(String, Color32)> {
    if wagered == 0 || paid < wagered {
        None
    } else if paid == wagered {
        Some(("YOUR BETS COME BACK".to_string(), Color32::from_rgb(0xe4, 0xe4, 0xec)))
    } else {
        Some((format!("YOU WIN +{}", chips_text(paid - wagered)), col::WIN))
    }
}

impl PyrApp {
    /// Leaves the baccarat table I'm at (standing up first: my bets come back).
    pub fn bac_table_leave(&mut self) {
        if let Some((key, id)) = self.poker.casino.bact.at.take() {
            self.engine.poker(&key, ToServer::BacLeave { table: id });
            self.engine.poker(&key, ToServer::BacUnwatch { table: id });
            self.engine.table_left(&key, SeedAt::Baccarat, id);
        }
        let t = &mut self.poker.casino.bact;
        t.desired = None;
        t.dealt = None;
        t.playing_chips = None;
    }

    /// The baccarat tables' page: the tables along the top, the table, the controls.
    pub(super) fn bac_table_page(&mut self, ui: &mut egui::Ui, s: &ServerView, area: Rect) {
        let now = Instant::now();
        let key = s.key.clone();
        if self.poker.casino.bact.asked.is_none_or(|t| t.elapsed() > Duration::from_secs(8)) {
            self.poker.casino.bact.asked = Some(now);
            self.engine.poker(&key, ToServer::BacTables);
        }
        let tables = s.poker.bac_tables.clone().unwrap_or_default();
        let mine = self.poker.casino.bact.at.clone().filter(|(k, _)| *k == key).map(|(_, id)| id);
        let at = match mine {
            Some(id) if tables.is_empty() || tables.iter().any(|t| t.id == id) => Some(id),
            _ => tables.first().map(|t| t.id),
        };
        let live = s.poker.bac.clone().filter(|b| Some(b.view.id) == at);
        if let Some(id) = at {
            let moved = self.poker.casino.bact.at != Some((key.clone(), id));
            if moved || (live.is_none() && self.poker.casino.bact.watch_asked.is_none_or(|t| t.elapsed() > Duration::from_secs(3))) {
                self.poker.casino.bact.at = Some((key.clone(), id));
                self.poker.casino.bact.watch_asked = Some(now);
                self.engine.poker(&key, ToServer::BacWatch { table: id });
            }
        }
        let p = ui.painter().clone();
        let time = ui.ctx().input(|i| i.time) as f32;
        p.rect_filled(area, 0, Color32::from_rgb(3, 2, 3));
        let strip = Rect::from_min_size(area.min, vec2(area.width(), STRIP_H));
        let bar = Rect::from_min_max(pos2(area.left() + 16.0, area.bottom() - BAR_H + 6.0), pos2(area.right() - 16.0, area.bottom() - 10.0));
        let room = Rect::from_min_max(pos2(area.left(), strip.bottom()), pos2(area.right(), bar.top() - 4.0));
        let fit = Fit::new(room);
        let k = fit.k;
        // The table, its dark edges running off into the room's, a warm light over the felt.
        let art = Rect::from_min_size(fit.origin, ART * k);
        let clip = p.with_clip_rect(room.union(strip));
        super::pics::part(&clip, ui.ctx(), "table-baccarat", Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), art, art.width() as u32, Color32::WHITE);
        let dark = Color32::from_rgb(3, 2, 3);
        let clear = Color32::from_rgba_unmultiplied(3, 2, 3, 0);
        let fade = 90.0 * k;
        hgrad(&clip, Rect::from_min_max(art.left_top(), pos2(art.left() + fade, art.bottom())), dark, clear);
        hgrad(&clip, Rect::from_min_max(pos2(art.right() - fade, art.top()), art.right_bottom()), clear, dark);
        vgrad(&clip, Rect::from_min_max(pos2(art.left(), art.bottom() - fade), art.right_bottom()), clear, dark);
        radial(&clip, fit.at((688.0, 300.0)), 470.0 * k, Color32::from_rgba_unmultiplied(0xff, 0xc8, 0x8a, 22), Color32::TRANSPARENT);
        self.bac_layout(&p, fit, time);
        self.bac_tables_strip(ui, s, strip, &tables, at);
        let Some(live) = live else {
            p.text(fit.at((688.0, 420.0)), Align2::CENTER_CENTER, if s.poker.bac_tables.is_none() { "Setting out the tables…" } else { "Sitting you at the table…" }, theme::bold_font(16.0), col::MUTED);
            return;
        };
        let v = &live.view;
        // The coup on the table (once dealt, until the next is), on its own clock.
        let shown = matches!(v.stage, BacStage::Shown).then(|| v.last.clone()).flatten();
        if let Some(r) = &shown
            && self.poker.casino.bact.dealt.is_none_or(|(c, _)| c != r.coup)
        {
            // (Joined late: part way through already.)
            let ms_left = v.ms_left.saturating_sub(live.at.elapsed().as_millis() as u64);
            let since = Duration::from_millis(SHOW_MS.saturating_sub(ms_left));
            let dealt = now.checked_sub(since).unwrap_or(now);
            self.poker.casino.bact.dealt = Some((r.coup, dealt));
            self.bac_sounds(r, dealt, now);
            self.bac_result_for_me(v, r, dealt, now);
        }
        let since = self.poker.casino.bact.dealt.filter(|(c, _)| shown.as_ref().is_some_and(|r| r.coup == *c)).map(|(_, d)| now.duration_since(d).as_secs_f32());
        // The board has a coup once it's been called. (It had it as the cards were dealt: who'd won was up there before any of them had been turned over.)
        let told = v.history.len() - usize::from(!v.history.is_empty() && shown.as_ref().zip(since).is_some_and(|(r, t)| t < times(r).result));
        self.bac_board(&p, fit, &v.history[..told]);
        // My chips while my bets are in.
        let mine_in = v.my_seat.and_then(|m| v.seats.get(m as usize).cloned().flatten()).is_some_and(|x| x.bets.total() > 0);
        if mine_in && v.stage == BacStage::Betting {
            self.poker.casino.bact.playing_chips = Some(chips_now(s));
        }
        // The cards.
        let shoe = fit.at(SHOE_AT);
        let size = CARD * k;
        if let (Some(r), Some(since)) = (&shown, since) {
            let t = times(r);
            for (side, cards_, at, ts) in [(Side::Player, &r.player, PLAYER_AT, &t.player), (Side::Banker, &r.banker, BANKER_AT, &t.banker)] {
                let c = fit.at(at);
                let mut seen = Vec::new();
                // (The two make room as a third comes.)
                let third = ts.get(2).map_or(0.0, |(appear, _)| ease_out((since - appear) / SLIDE));
                for (i, cd) in cards_.iter().enumerate() {
                    let (appear, flip) = ts[i];
                    let off = lies(side, i, if i < 2 { third } else { 1.0 });
                    card(&p, shoe, c + vec2(off * k, 0.0), size, *cd, appear, flip, since);
                    if since >= flip + 0.2 {
                        seen.push(*cd);
                    }
                }
                // The total so far, under the cards.
                if !seen.is_empty() {
                    let total = bc::total(&seen);
                    let won = since >= t.result && (r.winner == side || r.winner == Side::Tie);
                    let tc = fit.at((at.0, at.1 + 82.0));
                    let rr = 19.0 * k.max(0.7);
                    let color = if side == Side::Player { PLAYER_BLUE } else { BANKER_RED };
                    if won {
                        radial(&p, tc, rr * 2.4, color.gamma_multiply(0.45 + 0.15 * (time * 4.0).sin()), Color32::TRANSPARENT);
                    }
                    p.circle_filled(tc, rr, Color32::from_rgb(0x14, 0x08, 0x0a));
                    p.circle_stroke(tc, rr, Stroke::new(2.5f32, color));
                    p.text(tc, Align2::CENTER_CENTER, total.to_string(), theme::bold_font(rr * 1.15), Color32::WHITE);
                }
            }
            // The winner, called; the winning box lit. And what that comes to for me, under it. (That was called on a plate of its own, over the cards it had
            // just been won with.)
            // (It has the scoreboard's whole frame while it stands. On a plate of its own it lay across the board's first line.)
            if since >= t.result {
                let up = |after: f32| ((since - t.result - after) / 0.3).clamp(0.0, 1.0);
                let a = up(0.0);
                let (text, color) = call(r);
                let mine = v.my_seat.and_then(|m| v.seats.get(m as usize)?.as_ref()).and_then(|x| for_me(x.paid, x.last_bets.total()));
                // (First who's won, then a moment after it that it's me.)
                let mut lines = vec![(text, 1.0, Color32::WHITE, 0.0)];
                lines.extend(mine.map(|(words, colour)| (words, 0.86, colour, 0.35)));
                lines.extend(Some(besides(r)).filter(|s| !s.is_empty()).map(|s| (s, 0.46, col::GOLD2, 0.15)));
                let plate = Rect::from_min_max(fit.at((BOARD.min.x, BOARD.min.y)), fit.at((BOARD.max.x, BOARD.max.y)));
                super::look::fill(&p, plate, 12.0, 1, |_, y| super::mix(super::mix(Color32::from_rgb(0x1c, 0x0a, 0x0e), color, 0.24), Color32::from_rgb(0x12, 0x06, 0x09), y).gamma_multiply(a));
                super::look::rim(&p, plate, 12.0, 2.0, |_, _, _| color.gamma_multiply(a));
                let sizes = call_lines(&p, plate.size() - vec2(30.0, 10.0) * k, (30.0 * k).clamp(16.0, 40.0), &lines.iter().map(|l| (l.0.as_str(), l.1)).collect::<Vec<_>>());
                let mut top = plate.center().y - sizes.iter().map(|x| x.1.y).sum::<f32>() / 2.0;
                for (n, ((words, _, colour, after), (size, room))) in lines.iter().zip(sizes).enumerate() {
                    call_line(&p, pos2(plate.center().x, top + room.y / 2.0), words, size, up(*after), *colour, (n == 0).then_some(color));
                    top += room.y;
                }
            }
        }
        // The seats.
        for i in 0..SEATS {
            let seat = v.seats.get(i).cloned().flatten();
            self.bac_seat(ui, s, v, i as u8, seat.as_ref(), shown.as_ref(), since, fit, time);
        }
        self.bac_controls(ui, s, &live, bar, now);
        // Emotes, big over the circles of whoever sent them.
        let size = (112.0 * fit.k).clamp(84.0, 132.0);
        super::emotes::pops(&p, ui.ctx(), &s.poker.game_emotes, TableGame::Baccarat, v.id, size, |seat| fit.at(SEAT_AT[(seat as usize).min(SEATS - 1)]) - vec2(0.0, 8.0 * fit.k));
    }

    /// The felt's markings: the Player and Banker boxes, the shoe, the rules, the scoreboard.
    fn bac_layout(&self, p: &egui::Painter, fit: Fit, time: f32) {
        let k = fit.k;
        for (at, name, color, metal) in [(PLAYER_AT, "PLAYER", PLAYER_BLUE, &super::look::DIAMOND), (BANKER_AT, "BANKER", BANKER_RED, &super::look::RUBY)] {
            let c = fit.at(at);
            let r = Rect::from_center_size(c + vec2(0.0, 6.0) * k, vec2(290.0, 132.0) * k);
            p.rect_filled(r, theme::r(18), Color32::from_black_alpha(46));
            p.rect_stroke(r, theme::r(18), Stroke::new(1.5f32, col::GOLD.gamma_multiply(0.55)), StrokeKind::Inside);
            p.rect_stroke(r.shrink(5.0 * k), theme::r(14), Stroke::new(1.0f32, color.gamma_multiply(0.35)), StrokeKind::Inside);
            // (Cast, with an edge to it. It was its own colour on a glow of the same, and couldn't be read.)
            super::look::metal(p, c - vec2(0.0, 84.0 * k), Align2::CENTER_CENTER, name, theme::display_font("anton", (29.0 * k).max(16.0)), metal, 0.7 + 0.2 * (time * 1.3).sin(), None);
        }
        p.text(fit.at((688.0, 168.0)), Align2::CENTER_CENTER, "PUNTO BANCO", theme::display_font("cinzel", (18.0 * k).max(13.0)), col::GOLD.gamma_multiply(0.75));
        // The shoe.
        super::art::shoe(p, fit.at(SHOE_AT), 44.0 * k);
    }

    /// The scoreboard: every coup so far, a bead each (red Banker, blue Player, green Tie, its
    /// winning total on it, a dot for each pair), and the count of each.
    fn bac_board(&self, p: &egui::Painter, fit: Fit, history: &[BacMark]) {
        let k = fit.k;
        let r = Rect::from_min_max(fit.at((BOARD.min.x, BOARD.min.y)), fit.at((BOARD.max.x, BOARD.max.y)));
        p.rect_filled(r, theme::r(12), Color32::from_black_alpha(110));
        p.rect_stroke(r, theme::r(12), Stroke::new(1.0f32, col::GOLD.gamma_multiply(0.45)), StrokeKind::Inside);
        // (Rows of four, as big as they go: with five of them what's on each was too small to read.)
        let (rows, cols) = (4usize, 17usize);
        let head = 30.0 * k;
        let grid = Rect::from_min_max(r.min + vec2(10.0 * k, head), r.max - vec2(10.0 * k, 8.0 * k));
        let cell = (grid.width() / cols as f32).min(grid.height() / rows as f32);
        let count = |s: Side| history.iter().filter(|m| m.winner == s).count();
        let words = [(format!("BANKER {}", count(Side::Banker)), written(BANKER_RED)), (format!("PLAYER {}", count(Side::Player)), written(PLAYER_BLUE)), (format!("TIE {}", count(Side::Tie)), written(TIE_GREEN))];
        let f = (15.0 * k).max(12.0);
        let mut x = r.left() + 14.0 * k;
        for (w, c) in words {
            let g = p.layout_no_wrap(w, theme::bold_font(f), c);
            let wd = g.size().x;
            p.galley(pos2(x, r.top() + head / 2.0 - g.size().y / 2.0), g, c);
            x += wd + 14.0 * k;
        }
        p.text(pos2(r.right() - 14.0 * k, r.top() + head / 2.0), Align2::RIGHT_CENTER, crate::poker::cards::count(history.len() as u64, "round", "rounds"), theme::font(f), Color32::from_white_alpha(160));
        // The last ones that fit, column by column.
        let fits = rows * cols;
        let from = history.len().saturating_sub(fits).div_ceil(rows) * rows;
        let from = from.min(history.len());
        for (n, m) in history[from..].iter().enumerate() {
            let (cx, cy) = (n / rows, n % rows);
            let c = pos2(grid.left() + (cx as f32 + 0.5) * cell, grid.top() + (cy as f32 + 0.5) * cell);
            let color = match m.winner {
                Side::Banker => BANKER_RED,
                Side::Player => PLAYER_BLUE,
                Side::Tie => TIE_GREEN,
            };
            let rr = cell * 0.42;
            p.circle_filled(c, rr, color.gamma_multiply(0.9));
            if m.natural {
                p.circle_stroke(c, rr + 1.5, Stroke::new(1.5f32, col::GOLD2));
            }
            p.text(c, Align2::CENTER_CENTER, m.total.to_string(), theme::bold_font(rr * 1.3), Color32::WHITE);
            if m.banker_pair {
                p.circle_filled(c + vec2(-rr * 0.7, -rr * 0.7), rr * 0.28, BANKER_RED);
                p.circle_stroke(c + vec2(-rr * 0.7, -rr * 0.7), rr * 0.28, Stroke::new(1.0f32, Color32::WHITE));
            }
            if m.player_pair {
                p.circle_filled(c + vec2(rr * 0.7, rr * 0.7), rr * 0.28, PLAYER_BLUE);
                p.circle_stroke(c + vec2(rr * 0.7, rr * 0.7), rr * 0.28, Stroke::new(1.0f32, Color32::WHITE));
            }
        }
        if history.is_empty() {
            p.text(grid.center(), Align2::CENTER_CENTER, "A new shoe: each round goes here", theme::font(f), Color32::from_white_alpha(160));
        }
    }

    /// The sounds of a coup being dealt: each card out, each side turning over, the result.
    fn bac_sounds(&mut self, r: &BacReveal, dealt: Instant, now: Instant) {
        let since = now.duration_since(dealt).as_secs_f32();
        let t = times(r);
        let mut at = |s: f32, cue: Cue, vol: f32| {
            if s >= since {
                self.poker.casino.sound_in(s - since, cue, 0.0, vol);
            }
        };
        for (appear, _) in t.player.iter().chain(t.banker.iter()) {
            at(*appear, Cue::Card, 0.55);
        }
        at(2.2, Cue::Flip, 0.7);
        at(3.0, Cue::Flip, 0.7);
        if let Some((_, f)) = t.player.get(2) {
            at(*f, Cue::Flip, 0.7);
        }
        if let Some((_, f)) = t.banker.get(2) {
            at(*f, Cue::Flip, 0.7);
        }
    }

    /// The result of a coup for me, called out big as it's shown, and the balance counting up.
    fn bac_result_for_me(&mut self, v: &BacView, r: &BacReveal, dealt: Instant, now: Instant) {
        if self.poker.casino.bact.told == Some(r.coup) {
            return;
        }
        self.poker.casino.bact.told = Some(r.coup);
        let Some(me) = v.my_seat.and_then(|m| v.seats.get(m as usize).cloned().flatten()) else { return };
        let bets = me.last_bets.clone();
        if bets.total() == 0 {
            return;
        }
        self.poker.casino.bact.rebet = bets.clone();
        let at = dealt + Duration::from_secs_f32(times(r).result);
        let back = at.saturating_duration_since(now).as_secs_f32();
        if let Some(chips) = self.poker.casino.bact.playing_chips.take() {
            self.poker.casino.hold = Some((chips, at));
        }
        let wagered = bets.total();
        let paid = me.paid;
        if paid > wagered {
            self.poker.casino.sound_in(back + 0.2, Cue::WinSmall, 0.0, 0.8);
            self.poker.casino.sound_in(back + 0.45, Cue::Chips, 0.0, 0.7);
        }
        self.poker.casino.celebrate(paid, wagered, false, back + 0.25);
    }

    /// The tables, along the top: a card each (as 0.13.28's, see `picker`); click one to go to it
    /// (standing up from this one).
    fn bac_tables_strip(&mut self, ui: &mut egui::Ui, s: &ServerView, strip: Rect, tables: &[pyr_poker::net::BacSummary], at: Option<u64>) {
        let p = ui.painter().clone();
        vgrad(&p, strip, Color32::from_rgb(0x16, 0x0c, 0x10), Color32::from_rgb(0x08, 0x05, 0x07));
        let picks: Vec<super::picker::Pick> = tables.iter().map(|t| super::picker::Pick { id: t.id, name: t.name.clone(), min: t.min_bet, max: t.max_bet, seated: t.people + t.bots, note: None }).collect();
        if let Some(id) = super::picker::cards(ui, strip, &picks, SEATS, at, "bac-table", 12.0) {
            self.bac_table_leave();
            self.poker.casino.bact.at = Some((s.key.clone(), id));
            self.engine.poker(&s.key, ToServer::BacWatch { table: id });
            self.poker.casino.bact.watch_asked = Some(Instant::now());
        }
    }

    /// One seat: its circles (and the bets in them), who's in it, what the coup did for them.
    #[allow(clippy::too_many_arguments)]
    fn bac_seat(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &BacView, i: u8, seat: Option<&BacSeatView>, shown: Option<&BacReveal>, since: Option<f32>, fit: Fit, time: f32) {
        let p = ui.painter().clone();
        let k = fit.k;
        let c = fit.at(SEAT_AT[i as usize]);
        let me = v.my_seat == Some(i);
        // How long ago the coup that's on the table was called (less than none: it hasn't been).
        let coup = shown.zip(since).map(|(r, t)| (r, t - times(r).result));
        let betting = matches!(v.stage, BacStage::Waiting | BacStage::Betting) || (v.stage == BacStage::Shown && coup.is_some_and(|(_, t)| t >= STAND));
        if me {
            radial(&p, c, 120.0 * k, col::GOLD.gamma_multiply(0.10 + 0.03 * (time * 2.0).sin()), Color32::TRANSPARENT);
        }
        // What's on each circle: the coup being turned over (its bets, then what came of them),
        // or the bets for the next one (mine as I put them down, till the table has them).
        let desired = self.poker.casino.bact.desired.clone().filter(|(coup, _)| *coup == v.coup_no && me).map(|(_, b)| b);
        let next = desired.clone().or_else(|| seat.map(|x| x.bets.clone())).unwrap_or_default();
        let last = seat.map(|x| x.last_bets.clone()).unwrap_or_default();
        let on = |spot: Spot| coup.map(|(r, t)| (spot.of(&last), spot.paid(&last, r), t));
        let circle = |spot: Spot| {
            let ((dx, dy), rad) = spot.place();
            (c + vec2(dx, dy) * k, rad * k)
        };
        let won = |spot: Spot| on(spot).is_some_and(|(stake, paid, t)| (0.0..STAND).contains(&t) && paid > stake);
        // Light under what's won; then all the circles, and what's written in them; then the chips. (One circle at a time, its chips and what they'd won were under
        // the next one's word.)
        for spot in SPOTS.into_iter().filter(|x| won(*x)) {
            let ((sc, sr), t) = (circle(spot), coup.map_or(0.0, |x| x.1));
            radial(&p, sc, sr * 2.2, col::GOLD.gamma_multiply(0.5 * (1.0 - 0.4 * (t / PAY).min(1.0))), Color32::TRANSPARENT);
        }
        for spot in SPOTS {
            let (sc, sr) = circle(spot);
            let color = spot.color();
            // The circle: a ring in its color, its name inside.
            p.circle_filled(sc, sr, Color32::from_rgba_unmultiplied(0x0c, 0x02, 0x05, 110));
            let edge = if won(spot) { Stroke::new(2.5f32, col::GOLD2) } else { Stroke::new(if spot.ringed() { 2.0f32 } else { 1.4 }, color.gamma_multiply(0.85)) };
            p.circle_stroke(sc, sr, edge);
            if spot.ringed() {
                p.circle_stroke(sc, sr - 0.11 * sr, Stroke::new(0.8f32, col::GOLD.gamma_multiply(0.35)));
            }
            let hit = ui.interact(Rect::from_center_size(sc, vec2(sr, sr) * 2.0), ui.id().with(("bac-spot", i, spot as u8)), Sense::click());
            if me && hit.hovered() {
                p.circle_filled(sc, sr, Color32::from_white_alpha(22));
            }
            let hit = hit.on_hover_text(spot.tip());
            let there = word_there(on(spot), spot.of(&next));
            if there > 0.0 {
                let (word, letters) = spot.said(&p, sr);
                p.text(sc, Align2::CENTER_CENTER, word, letters, written(color).gamma_multiply(there));
            }
            // My circles take the chip picked (right-click clears one).
            if me && betting && seat.is_some() {
                let mut want = next.clone();
                if hit.clicked() {
                    *spot.slot(&mut want) += self.poker.casino.chip;
                }
                if hit.secondary_clicked() {
                    *spot.slot(&mut want) = 0;
                }
                if hit.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if want != next {
                    self.bac_send(s, v, want, false);
                }
            }
        }
        let plate_c = c + vec2(0.0, if i == 2 { 58.0 } else { 62.0 } * k);
        let f = (14.0 * k).clamp(13.0, 18.0);
        let floor = plate_c.y - f;
        for spot in SPOTS {
            let (sc, sr) = circle(spot);
            let (foot, r) = (sc + vec2(0.0, spot.foot() * sr), spot.chips(sr));
            let pile = |p: &egui::Painter, at: Pos2, n: u64| super::chips::stack(p, at, r, &super::stack_of(n), super::chips::STEP, "");
            let dealer = fit.at((688.0, 120.0));
            if let Some((stake, paid, t)) = on(spot).filter(|x| x.0 > 0 && x.2 < STAND + HOME) {
                let u = ease_out(t / PAY);
                if t < 0.0 {
                    bet_on(&p, spot, sc, sr, floor, stake);
                } else if paid == 0 {
                    // Lost: swept to the dealer.
                    let mut faded = p.clone();
                    faded.set_opacity(1.0 - u);
                    pile(&faded, foot + (dealer - foot) * u, stake);
                } else {
                    // Won (or back on a push): what it's won comes to stand beside the stake; and in a while they go to whoever's they are.
                    let go = ((t - STAND) / HOME).clamp(0.0, 1.0);
                    let go = go * go * (3.0 - 2.0 * go);
                    let mut p = p.clone();
                    p.set_opacity(1.0 - go.powi(3));
                    let home = |q: Pos2| q + (plate_c - q) * go;
                    pile(&p, home(foot - vec2(if paid > stake { 0.25 * sr * u } else { 0.0 }, 0.0)), stake);
                    if paid > stake {
                        pile(&p, home(dealer + (foot + vec2(0.45 * sr, 0.0) - dealer) * u), paid - stake);
                    }
                }
            }
            // The next one's, once there's betting on it.
            let amount = spot.of(&next);
            if amount > 0 && coup.is_none_or(|(_, t)| t >= STAND) {
                let mut p = p.clone();
                if me && desired.as_ref().is_some_and(|d| seat.is_none_or(|x| x.bets != *d)) {
                    p.set_opacity(0.65);
                }
                bet_on(&p, spot, sc, sr, floor, amount);
            }
        }
        // Who's sitting: a plate under the circles (or an open seat).
        let sitting = v.my_seat.is_some();
        match seat {
            Some(x) => {
                let name = if x.name.chars().count() > 12 { format!("{}…", x.name.chars().take(11).collect::<String>()) } else { x.name.clone() };
                let name = p.layout_no_wrap(name, theme::bold_font(f), if me { col::GOLD2 } else { col::TEXT });
                // At its right end what they've won on the coup, once it's called; or that they're ready; or that they're a bot. (What was won was over the circles,
                // on the pairs' words; "READY" was under the plate, the middle seat's on the rail.)
                let won = coup.filter(|(_, t)| *t >= 0.35).map_or(0, |_| x.paid.saturating_sub(x.last_bets.total()));
                let said = if won > 0 {
                    Some(format!("+{}", cards::chips_short(won)))
                } else {
                    (x.ready && v.stage == BacStage::Betting).then(|| "READY".to_string())
                };
                let said = said.map(|s| p.layout_no_wrap(s, theme::bold_font(f), col::WIN));
                let mark = said.as_ref().map_or(if x.bot { 2.2 * f } else { 0.0 }, |g| g.size().x);
                let w = 1.67 * f + 5.0 + name.size().x + if mark > 0.0 { 0.55 * f + mark } else { 0.0 } + if said.is_none() && x.bot { 0.4 * f } else { 0.75 * f };
                let w = ui.ctx().animate_value_with_time(ui.id().with(("bac-plate", i)), w, 0.16);
                let plate = Rect::from_center_size(plate_c, vec2(w, f * 2.0));
                super::look::name_plate(&p, plate, me);
                let face_c = plate.left_center() + vec2(f * 0.95, 0.0);
                let fr = f * 0.72;
                if x.bot {
                    crate::poker::cast::bot_face(&p, face_c, fr, &x.name, pyr_poker::bots::Level::Regular);
                } else {
                    let face = self.face(ui.ctx(), s, &x.player);
                    crate::app::avatar(&p, face_c, fr, &x.player, &x.name, false, Color32::BLACK, face);
                }
                p.galley(pos2(face_c.x + fr + 5.0, plate.center().y - name.size().y / 2.0), name, col::TEXT);
                if let Some(g) = &said {
                    p.galley(pos2(plate.right() - 0.75 * f - g.size().x, plate.center().y - g.size().y / 2.0), g.clone(), col::WIN);
                } else if x.bot {
                    let tag = Rect::from_min_size(pos2(plate.right() - f * 2.6, plate.center().y - f * 0.62), vec2(f * 2.2, f * 1.24));
                    p.rect_filled(tag, theme::r(5), Color32::from_rgb(0x3d, 0x5f, 0xc4));
                    p.text(tag.center(), Align2::CENTER_CENTER, "BOT", theme::bold_font(f * 0.72), Color32::WHITE);
                }
                if x.bot {
                    let bot_resp = ui.interact(plate, ui.id().with(("bac-bot", i)), Sense::click()).on_hover_text(format!("{}: a bot that bets {}. It plays with the house's chips.", x.name, x.style));
                    super::menus::right_click(&bot_resp, |ui| {
                        if super::menus::row(ui, crate::icons::leave, &format!("Ask {} to leave", x.name)).clicked() {
                            self.engine.poker(&s.key, ToServer::BacBot { table: v.id, seat: i, add: false });
                            ui.close();
                        }
                    });
                }
            }
            None => {
                let f = (13.0 * k).clamp(12.5, 17.0);
                if !sitting {
                    let resp = super::look::seat_button(ui, Rect::from_center_size(plate_c - vec2(f * 2.8, 0.0), vec2(f * 4.6, f * 1.9)), ("bac-sit", i), false);
                    if resp.on_hover_text("Sit here").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.poker.casino.bact.desired = None;
                        self.engine.poker(&s.key, ToServer::BacSit { table: v.id, seat: i });
                    }
                }
                let bresp = super::look::seat_button(ui, Rect::from_center_size(plate_c + vec2(if sitting { 0.0 } else { f * 2.8 }, 0.0), vec2(f * 5.2, f * 1.9)), ("bac-addbot", i), true);
                if bresp.on_hover_text("Seat a bot here: each bets its own way, with the house's chips").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.engine.poker(&s.key, ToServer::BacBot { table: v.id, seat: i, add: true });
                }
            }
        }
    }

    /// My bets to the table (shown at once, the table's own once it has them).
    fn bac_send(&mut self, s: &ServerView, v: &BacView, mut bets: Bets, ready: bool) {
        // Each bet brought into what this table takes first (a small chip, or a rebet from
        // another table, would otherwise be turned away).
        if pyr_poker::bacroom::fit(&mut bets, v.min_bet, v.max_bet) {
            self.casino_says(news::of_fitted(v.min_bet, v.max_bet, &format!(", Tie and pairs up to {}", chips_text(pyr_poker::bacroom::side_most(v.max_bet)))));
        }
        self.poker.casino.bact.desired = Some((v.coup_no, bets.clone()));
        self.poker.casino.sound_in(0.0, Cue::Chips, 0.0, 0.45);
        self.engine.bac_bets(&s.key, v.id, Coming { no: v.coup_no, print: v.commit }, bets, ready);
    }

    /// The controls along the bottom: the rack, Rebet and Clear, Deal (I'm ready), and the
    /// clock; or, watching, a seat to sit in.
    fn bac_controls(&mut self, ui: &mut egui::Ui, s: &ServerView, live: &pyr_engine::poker::SharedLive<BacView>, bar: Rect, now: Instant) {
        let p = ui.painter().clone();
        let v = &live.view;
        super::look::tray(&p, bar);
        let left = v.ms_left.saturating_sub(live.at.elapsed().as_millis() as u64);
        let secs = left.div_ceil(1000);
        let say = |text: String, color: Color32| {
            p.text(pos2(bar.left() + 22.0, bar.center().y), Align2::LEFT_CENTER, text, theme::bold_font(17.0), color);
        };
        let Some(me) = v.my_seat else {
            let free = v.seats.iter().position(|x| x.is_none());
            say(
                match free {
                    Some(_) => format!("{}: bets {} to {}. Sit in an open seat to play.", v.name, chips_text(v.min_bet), chips_text(v.max_bet)),
                    None => format!("{} is full: watch, or try another table.", v.name),
                },
                col::MUTED,
            );
            if let Some(seat) = free {
                let r = Rect::from_min_size(pos2(bar.right() - 176.0, bar.center().y - 24.0), vec2(160.0, 48.0));
                if button(ui, r, "sit", "Sit down", None, col::GOLD, true) {
                    self.poker.casino.bact.desired = None;
                    self.engine.poker(&s.key, ToServer::BacSit { table: v.id, seat: seat as u8 });
                }
            }
            return;
        };
        let mine = v.seats.get(me as usize).cloned().flatten();
        let on = self.poker.casino.bact.desired.clone().filter(|(c, _)| *c == v.coup_no).map(|(_, b)| b).or_else(|| mine.as_ref().map(|x| x.bets.clone())).unwrap_or_default();
        let ready = mine.as_ref().is_some_and(|x| x.ready);
        // Stand up, at the far right always.
        let up = Rect::from_min_size(pos2(bar.right() - 126.0, bar.center().y - 22.0), vec2(112.0, 44.0));
        if button(ui, up, "stand", "Stand up", None, Color32::from_white_alpha(30), true) {
            self.engine.poker(&s.key, ToServer::BacLeave { table: v.id });
            self.poker.casino.bact.desired = None;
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
        if let Some(e) = super::emotes::button(ui, em, "bac-emotes", &mut self.poker.casino.emote_last) {
            self.engine.poker(&s.key, ToServer::GameEmote { game: TableGame::Baccarat, table: v.id, emote: e });
        }
        let chips = chips_now(s);
        // (How long ago the coup on the table was called; less than none, it hasn't been.)
        let called = v.last.as_ref().zip(self.poker.casino.bact.dealt).filter(|(r, (c, _))| r.coup == *c).map(|(r, (_, d))| now.duration_since(d).as_secs_f32() - times(r).result);
        let open = matches!(v.stage, BacStage::Waiting | BacStage::Betting) || (v.stage == BacStage::Shown && called.is_some_and(|t| t >= STAND));
        let enter = super::keys::pressed(ui.ctx(), super::keys::Move::BacDeal);
        let (rebet_key, clear_key) = (super::keys::pressed(ui.ctx(), super::keys::Move::BacRebet), super::keys::pressed(ui.ctx(), super::keys::Move::BacClear));
        // (" · Enter": the deal's key, as it is now.)
        let deal_key = super::keys::first_key(super::keys::Move::BacDeal).map(|k| format!(" · {k}")).unwrap_or_default();
        let (label, sub) = match v.stage {
            BacStage::Betting if ready => ("Ready".to_string(), Some(format!("cards in {secs}s"))),
            BacStage::Betting => (format!("Deal  ({})", chips_text(on.total())), Some(format!("{secs}s to bet{deal_key}"))),
            BacStage::Shown => ("Deal".to_string(), Some("next round".to_string())),
            BacStage::Waiting => ("Deal".to_string(), Some("starts the round".to_string())),
        };
        let r = place(180.0);
        let can_deal = on.total() > 0 && !ready && v.stage != BacStage::Shown;
        if button(ui, r, "deal", &label, sub, col::GOLD, can_deal) || (can_deal && enter) {
            self.bac_send(s, v, on.clone(), true);
        }
        let r = place(112.0);
        let rebet = self.poker.casino.bact.rebet.clone();
        let can_rebet = on.total() == 0 && rebet.total() > 0 && rebet.total() <= chips && open;
        if on.total() > 0 {
            if button(ui, r, "clear", "Clear", None, Color32::from_white_alpha(30), open && !ready) || (clear_key && open && !ready) {
                self.bac_send(s, v, Bets::default(), false);
            }
        } else if button(ui, r, "rebet", "Rebet", Some(chips_text(rebet.total())), Color32::from_white_alpha(30), can_rebet) || (rebet_key && can_rebet) {
            self.bac_send(s, v, rebet, false);
        }
        let color = if on.total() > chips + mine.as_ref().map(|x| x.bets.total()).unwrap_or(0) { col::LOSE } else { col::GOLD2 };
        let chips_from_to = super::table_chips(v.min_bet, v.max_bet);
        // (While a coup's on the table, what I've on it. It said none, with my chips lying there.)
        let down = if open { on.total() } else { mine.as_ref().map_or(0, |x| x.last_bets.total()) };
        self.rack_and_bet_from(ui, bar, x, chips_from_to, format!("Bets {}", chips_text(down)), color);
        let hint = if v.stage == BacStage::Shown && !open {
            if called.is_none_or(|t| t < 0.0) { "The cards are being turned over".to_string() } else { String::new() }
        } else if on.total() == 0 {
            format!("Pick a chip, then click Player, Banker, Tie or a pair at your seat ({} to {})", chips_text(v.min_bet), chips_text(v.max_bet))
        } else {
            String::new()
        };
        if !hint.is_empty() {
            super::look::hint(&p, bar, &hint);
        }
        // How long's left to bet: a line along the top of the controls.
        if v.stage == BacStage::Betting {
            let frac = (left as f32 / BET_MS as f32).clamp(0.0, 1.0);
            let line = Rect::from_min_size(bar.left_top() + vec2(18.0, 0.0), vec2((bar.width() - 36.0) * frac, 3.0));
            p.rect_filled(line, theme::r(2), if frac > 0.3 { col::GOLD } else { col::LOSE });
        }
        // My bets are on the table now (or it said no, or the coup's gone by): the table's own
        // show from here.
        if let Some((coup, d)) = &self.poker.casino.bact.desired
            && (*coup != v.coup_no || mine.as_ref().is_some_and(|x| x.bets == *d) || s.poker.error.is_some())
        {
            self.poker.casino.bact.desired = None;
        }
    }
}

/// A line of what's called over the scoreboard, `b` of the way there: the first of them, with the `side` that's won behind it in its colour, pops up; the others come in. (Its letters are at one
/// size all the way: see `scaled`.)
fn call_line(p: &egui::Painter, at: Pos2, words: &str, size: f32, b: f32, colour: Color32, side: Option<Color32>) {
    let (by, glow) = match side {
        Some(side) => (0.6 + 0.4 * ease_back(b), side.gamma_multiply(0.7 * b)),
        None => (1.0, Color32::from_black_alpha((160.0 * b) as u8)),
    };
    super::scaled(p, at, by, |p| glow_text(p, at, Align2::CENTER_CENTER, words, theme::bold_font(size), colour.gamma_multiply(b), glow));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Who's won pops up out of one set of letters (it was drawn anew at another size on every picture, and each size there's been is kept).
    #[test]
    fn a_call_pops_up_in_one_set_of_letters() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let page = Rect::from_min_size(Pos2::ZERO, vec2(1290.0, 920.0));
        let (mut wide, mut full) = (Vec::new(), None);
        for n in 0..=30 {
            let input = egui::RawInput { screen_rect: Some(page), max_texture_side: Some(8192), ..Default::default() };
            let out = ctx.run(input, |ctx| call_line(&ctx.layer_painter(egui::LayerId::background()), page.center(), "BANKER WINS 7 TO 4", 34.0, n as f32 / 30.0, Color32::WHITE, Some(BANKER_RED)));
            wide.push(out.shapes.iter().map(|x| x.shape.visual_bounding_rect()).fold(Rect::NOTHING, |all, r| all.union(r)).width());
            // (On the first of them there's none of it to see yet.)
            if n > 0 {
                let now = ctx.fonts(|f| f.font_atlas_fill_ratio());
                assert_eq!(*full.get_or_insert(now), now, "more letters at {n}");
            }
        }
        assert!((wide[1] / wide[30] - 0.65).abs() < 0.08 && wide.iter().any(|w| *w > 1.01 * wide[30]), "{wide:?}");
    }

    /// On a page of any size what's in a circle is all inside it, and as big as there's room for.
    #[test]
    fn whats_in_a_circle_is_in_it() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for k in [0.55f32, 0.62, 0.75, 0.9, 1.1, 1.6, 2.2] {
                for spot in SPOTS {
                    let sr = spot.place().1 * k;
                    let (word, letters) = spot.said(&p, sr);
                    let size = letters.size;
                    let g = p.layout_no_wrap(word.into(), letters, Color32::WHITE).size();
                    // (A word's as wide as the circle is at the height of its letters, with air between them and the ring.)
                    let most = if spot.ringed() { 0.89 * sr - 1.0 } else { sr - 1.4 };
                    assert!((g.x / 2.0).powi(2) + (size * 0.365).powi(2) <= most * most, "{k}: {word} at {size} in {sr}");
                    assert!(size >= if sr > 13.0 { 11.0 } else { 9.0 }, "{k}: {word} at {size} in {sr}");
                    // (On his page, 1600 by 1000, the words themselves, and to be read.)
                    if k >= 1.05 {
                        assert!(word == spot.label() && size >= 12.0, "{k}: {word} at {size}");
                    }
                }
            }
        });
    }

    /// All of the table's on the page, rail and all, whatever its shape; and what's on it is on its cloth.
    #[test]
    fn the_whole_table_is_on_the_page() {
        // (The rail's outside, and its cloth, in the picture.)
        let (rail, cloth) = (Rect::from_min_max(pos2(106.0, 90.0), pos2(1272.0, 667.0)), Rect::from_min_max(pos2(166.0, 113.0), pos2(1212.0, 609.0)));
        for (w, h) in [(620.0, 380.0), (900.0, 500.0), (1290.0, 760.0), (1000.0, 1100.0), (2250.0, 1180.0)] {
            let room = Rect::from_min_size(pos2(290.0, 140.0), vec2(w, h));
            let fit = Fit::new(room);
            let seen = Rect::from_min_max(fit.at((rail.min.x, rail.min.y)), fit.at((rail.max.x, rail.max.y)));
            assert!(room.contains_rect(seen), "{w} by {h}: {seen:?} of {room:?}");
        }
        assert!(cloth.contains_rect(BOARD));
        for (x, y) in SEAT_AT {
            assert!(cloth.contains_rect(Rect::from_center_size(pos2(x, y), vec2(130.0, 96.0))), "{x}, {y}");
        }
    }

    /// Two cards or three, a side's lie in the middle of its box, side by side, and inside it.
    #[test]
    fn a_sides_cards_lie_in_the_middle() {
        for side in [Side::Player, Side::Banker] {
            let (two, three) = ([0, 1].map(|i| lies(side, i, 0.0)), [0, 1, 2].map(|i| lies(side, i, 1.0)));
            assert!(two.iter().sum::<f32>().abs() < 0.01 && three.iter().sum::<f32>().abs() < 0.01, "{two:?}, {three:?}");
            let mut across = three.to_vec();
            across.sort_by(f32::total_cmp);
            assert!(across.windows(2).all(|x| (x[1] - x[0] - APART).abs() < 0.01), "{across:?}");
            // (The box is 290 wide, with a line 5 inside its edge.)
            assert!(across[2] + CARD.x / 2.0 < 140.0 && APART > CARD.x + 6.0);
            // (The third goes in at the outer end, and the two keep side by side as they make room for it.)
            assert_eq!(three[2] < 0.0, side == Side::Player);
            for n in 0..=20 {
                let out = n as f32 / 20.0;
                assert!((lies(side, 1, out) - lies(side, 0, out) - APART).abs() < 0.01);
            }
        }
    }

    /// All of a call's inside the board's frame, on a page of any size, and to be read.
    #[test]
    fn a_call_is_in_its_frame() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for k in [0.55f32, 0.62, 0.75, 0.9, 1.08, 1.6, 2.2] {
                for mine in [None, Some("YOU WIN +95"), Some("YOU WIN +120,000,000"), Some("YOUR BETS COME BACK")] {
                    for small in [None, Some("NATURAL"), Some("NATURAL  ·  BANKER PAIR"), Some("NATURAL  ·  BOTH PAIRS")] {
                        let mut lines = vec![("PLAYER WINS 9 TO 8", 1.0)];
                        lines.extend(mine.map(|s| (s, 0.86)));
                        lines.extend(small.map(|s| (s, 0.46)));
                        let room = BOARD.size() * k - vec2(30.0, 10.0) * k;
                        let them = call_lines(&p, room, (30.0 * k).clamp(16.0, 40.0), &lines);
                        let (w, h) = them.iter().fold((0.0f32, 0.0), |(w, h), (_, s)| (w.max(s.x), h + s.y));
                        assert!(w <= room.x + 0.1 && h <= room.y + 0.1, "{k}, {lines:?}: {w} by {h} in {room:?}");
                        assert!(them.iter().all(|x| x.0 >= 12.5) && (k < 1.0 || them[0].0 >= 22.0), "{k}, {lines:?}: {them:?}");
                    }
                }
            }
        });
    }

    /// A circle's word is there while it's empty: never under chips, never missing, and it comes and goes, it doesn't jump.
    #[test]
    fn a_circles_word_is_there_when_its_empty() {
        assert_eq!((word_there(None, 0), word_there(None, 25)), (1.0, 0.0));
        // (A lost bet's, a won one's, one with nothing on it: with none on it for the next.)
        for (stake, paid) in [(10, 0), (10, 20), (10, 10), (0, 0)] {
            let at = |t: f32| word_there(Some((stake, paid, t)), 0);
            assert_eq!(at(-2.0), if stake == 0 { 1.0 } else { 0.0 });
            assert!(at(STAND + HOME) > 0.9999);
            for n in 0..200 {
                let t = -0.2 + n as f32 / 100.0;
                assert!((at(t + 0.01) - at(t)).abs() < 0.05, "{stake} for {paid} at {t}");
            }
            // (Somebody's bet on the next one's shown as soon as there's betting on it.)
            assert_eq!(word_there(Some((stake, paid, STAND)), 5), 0.0);
        }
    }

    /// What a bet comes to is on its own circle: clear of the small ones over it, and of the name under it.
    #[test]
    fn a_bets_tag_is_on_its_own_circle() {
        for k in [0.62f32, 0.75, 0.9, 1.08, 1.6, 2.2] {
            let f = (14.0 * k).clamp(13.0, 18.0);
            let ((_, y), rad) = Spot::Player.place();
            let at = tag_at(y * k, rad * k, 58.0 * k - f);
            let over = [Spot::Tie, Spot::PlayerPair, Spot::BankerPair].map(|x| (x.place().0.1 + x.place().1) * k).into_iter().fold(f32::MIN, f32::max);
            assert!(at - 9.5 > over && at + 9.5 <= 58.0 * k - f, "{k}: {at}, from {over}");
        }
    }

    /// Who's won is called once, and what that comes to for me with it: not on another plate over the cards.
    #[test]
    fn a_coup_is_called_once() {
        assert_eq!(for_me(0, 0), None);
        assert_eq!(for_me(0, 75), None);
        assert_eq!(for_me(50, 75), None);
        assert_eq!(for_me(75, 75).map(|x| x.0).as_deref(), Some("YOUR BETS COME BACK"));
        assert_eq!(for_me(1_150, 75).map(|x| x.0).as_deref(), Some("YOU WIN +1,075"));
        let page = include_str!("bactable.rs").split("#[cfg(test)]").next().unwrap();
        assert!(!page.contains(".announce("));
        // The board's shown what's been called, never the coup whose cards are still being turned over.
        assert!(page.contains("self.bac_board(&p, fit, &v.history[..told]);") && page.matches("bac_board(").count() == 2);
    }

    /// (Dec 25) What's written on the cloth can be read off it: the places to bet, and the count of who's won.
    #[test]
    fn the_places_to_bet_can_be_read() {
        // (The cloth under a circle's own shade, from a picture of it.)
        for cloth in [Color32::from_rgb(72, 8, 24), Color32::from_rgb(98, 6, 30)] {
            for ink in [PLAYER_BLUE, BANKER_RED, TIE_GREEN] {
                let apart = super::super::look::apart(written(ink), cloth);
                assert!(apart > 5.0, "{ink:?} on {cloth:?}: {apart}");
            }
        }
    }
}
