//! Keno at the app: eighty numbers to pick from (up to ten), twenty balls coming out one by
//! one, the catches lit, and the paytable for however many you picked.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::casino::keno::{self as kn, DRAWN, MAX_PICKS, PAYS};
use pyr_poker::casino::{Bet, Outcome};
use pyr_poker::net::RoundView;

use super::split::Soon;
use super::{art, col, glow_text, look, vgrad};
use crate::app::PyrApp;
use crate::poker::cards::{chips_short, chips_text};
use crate::theme;

pub struct KenoUi {
    pub picks: Vec<u8>,
    pub chips: u64,
    show: Option<(RoundView, Instant, bool)>,
    /// How far apart its balls come, in the round that's shown.
    apart: f32,
    pub turbo: bool,
    /// Playing by itself: how many rounds, or until stopped (see `auto`).
    pub auto: super::auto::Auto,
    next_at: Option<Instant>,
    seed: u64,
}

impl Default for KenoUi {
    fn default() -> Self {
        KenoUi { picks: Vec::new(), chips: 10, show: None, apart: 0.14, turbo: false, auto: Default::default(), next_at: None, seed: 0x9e37_79b9 }
    }
}

/// A win's count up to its total (0.13.7).
const WIN_COUNT_S: f32 = 1.05;
/// The controls, from the page's foot up.
const CONTROLS: f32 = 84.0;
/// Light on the board. (Gold's own colour, at part of its strength on what's dark brown, is an olive.)
const LIGHT: Color32 = Color32::from_rgb(255, 168, 56);
/// Brass, from the top of something round to its foot.
const BRASS: [(f32, Color32); 6] = [
    (0.0, Color32::from_rgb(0xff, 0xe6, 0xa8)),
    (0.28, Color32::from_rgb(0xe8, 0xb0, 0x50)),
    (0.55, Color32::from_rgb(0xb0, 0x70, 0x1c)),
    (0.60, Color32::from_rgb(0x8a, 0x50, 0x10)),
    (0.85, Color32::from_rgb(0xd0, 0x92, 0x38)),
    (1.0, Color32::from_rgb(0xf2, 0xc8, 0x78)),
];
/// How far into its roll a ball's as good as in its place: its number lights then.
const THERE: f32 = 0.75;

/// How long a ball rolls, where they get to their places `gap` apart.
fn roll(gap: f32) -> f32 {
    (3.6 * gap).min(0.5)
}

/// When ball `i` is let go. (So the last of them is there when it always was: a round's as long as it has been.)
fn lets(i: usize, gap: f32) -> f32 {
    let last = (DRAWN - 1) as f32;
    i as f32 / last * (last * gap - THERE * roll(gap))
}

/// And when it's there.
fn there(i: usize, gap: f32) -> f32 {
    lets(i, gap) + THERE * roll(gap)
}

/// The buttons along its foot, from the right (Play, Auto, Turbo, Quick pick, Clear, twice the bet, a chip more, a chip less, half of it), as wide as each is where
/// there's room, with this much between them.
const BUTTONS: [f32; 9] = [130.0, 96.0, 96.0, 110.0, 80.0, 56.0, 86.0, 86.0, 52.0];
const BETWEEN: f32 = 10.0;

/// The tray of controls along a page's foot, how much of their own width its buttons have, and where the first of them begins: the chips go before it.
fn controls(area: Rect) -> (Rect, f32, f32) {
    let bar = Rect::from_min_max(pos2(area.left() + 20.0, area.bottom() - CONTROLS), pos2(area.right() - 20.0, area.bottom() - 14.0));
    // (Narrower where there isn't the room for all nine. The first two were off the page.)
    let squeeze = ((bar.width() - 32.0 - BETWEEN * BUTTONS.len() as f32) / BUTTONS.iter().sum::<f32>()).min(1.0);
    (bar, squeeze, bar.right() - 16.0 - BUTTONS.iter().map(|w| (w * squeeze).floor() + BETWEEN).sum::<f32>())
}

/// How many chips there are in a row where they've a panel of their own.
const ACROSS: usize = 4;

/// Where a page's things are: the board's numbers, each `cell` big; under it a tray its balls roll into, a place for one every `step`; and under that, what's come
/// of them. Beside the board there's room for what catches pay (`side`), and under that, on a page too narrow for them along its foot, for my chips.
struct Fit {
    board: Rect,
    cell: f32,
    under: Rect,
    tray: Rect,
    step: f32,
    said: Rect,
    side: Rect,
    chips: Option<Rect>,
}

impl Fit {
    /// (The balls were on the bare picture under the board, 16 across the half, with their numbers 12 high; and what came of them was over the board's numbers,
    /// just when I'd look which were caught.) `chips`: how many have to have a place beside the board. (They were on a tray over the controls, and that was over what
    /// a round had come to.)
    fn new(area: Rect, chips: Option<usize>) -> Fit {
        // (As big as leaves the tray, and two lines of words, their room under it.)
        let wide = (0.62 * area.width()).min(1.183 * (area.height() - 212.0));
        let board = Rect::from_min_size(area.left_top() + vec2(30.0, 24.0), vec2(wide, 0.8 * wide));
        let frame = board.expand(12.0);
        let step = (frame.width() - 36.0) / DRAWN as f32;
        let tray = Rect::from_min_size(frame.left_bottom() + vec2(10.0, 22.0), vec2(frame.width() - 28.0, 0.9 * step + 8.0));
        let foot = (area.bottom() - CONTROLS - 12.0).min(tray.bottom() + 112.0);
        let under = Rect::from_min_max(pos2(frame.left(), frame.bottom() + 12.0), pos2(frame.right(), foot));
        let said = Rect::from_min_max(pos2(under.left() + 14.0, tray.bottom() + 4.0), under.right_bottom() - vec2(14.0, 7.0));
        let beside = Rect::from_min_max(pos2(board.right() + 34.0, board.top() - 12.0), pos2(area.right() - 24.0, area.bottom() - CONTROLS - 12.0));
        let chips = chips.map(|n| Rect::from_min_max(pos2(beside.left(), beside.bottom() - 54.0 - super::CELL * n.div_ceil(ACROSS) as f32), beside.max));
        let side = Rect::from_min_max(beside.min, pos2(beside.right(), chips.map_or(beside.bottom(), |c| c.top() - 12.0)));
        Fit { board, cell: wide / 10.0, under, tray, step, said, side, chips }
    }

    /// Where the first of my chips goes on their panel, under what I bet, all of them in its middle.
    fn chips_from(&self, n: usize) -> Option<Pos2> {
        let row = n.min(ACROSS) as f32 * super::CELL - 8.0;
        self.chips.map(|c| pos2(c.center().x - row / 2.0, c.top() + 44.0))
    }

    /// The cap at the tray's right end, which its balls come out from under.
    fn cap(&self) -> Rect {
        Rect::from_min_max(pos2(self.tray.right() - 4.0, self.tray.top() - 2.0), pos2(self.tray.right() + 9.0, self.tray.bottom() + 2.0))
    }

    /// How big a ball is, across the half.
    fn ball(&self) -> f32 {
        0.45 * self.step
    }

    /// Ball `i`'s place.
    fn place(&self, i: usize) -> Pos2 {
        pos2(self.tray.left() + 4.0 + (i as f32 + 0.5) * self.step, self.tray.center().y)
    }

    /// Where ball `i` is, `k` into a round whose balls get there `gap` apart, and how far it still has to roll: from under the tray's right end to its place.
    fn rolls(&self, i: usize, k: f32, gap: f32) -> Option<(Pos2, f32)> {
        let since = k - lets(i, gap);
        (since >= 0.0).then(|| {
            let own = self.place(i);
            let left = (self.tray.right() + self.ball() - own.x) * (1.0 - super::ease_out(since / roll(gap)));
            (own + vec2(left, 0.0), left)
        })
    }

    /// How big the two lines under the tray are; the second's as big as the first where it's a win's.
    fn lines(&self, a_win: bool) -> (f32, f32) {
        let high = self.said.height();
        ((0.40 * high).clamp(17.0, 34.0), if a_win { (0.38 * high).clamp(17.0, 32.0) } else { (0.27 * high).clamp(14.5, 19.0) })
    }
}

/// What catching `caught` of `picks` pays, in tenths of the bet.
fn pays(picks: usize, caught: usize) -> u64 {
    if caught <= picks { PAYS[picks - 1][caught] } else { 0 }
}

/// The fewest that win something.
fn least(picks: usize) -> usize {
    (1..=picks).find(|c| pays(picks, *c) > 10).unwrap_or(picks)
}

/// How it's won.
fn how(picks: usize) -> String {
    match picks {
        1 => "Catch it to win".to_string(),
        2 => "Catch both to win".to_string(),
        n if least(n) == n => format!("Catch all {n} to win"),
        n => format!("Catch {} or more to win", least(n)),
    }
}

/// And what all of them pay.
fn all_pay(picks: usize) -> String {
    let much = times(pays(picks, picks));
    match picks {
        1 => format!("It pays {much}"),
        2 => format!("The two of them pay {much}"),
        n => format!("All {n} of them pay {much}"),
    }
}

/// How it stands with `caught` of them, and `left` balls still to come: how far off a win is; then what that many pay, and one more.
fn stands(picks: usize, caught: usize, left: usize) -> String {
    let more = Some(pays(picks, caught + 1)).filter(|m| left > 0 && *m > pays(picks, caught));
    let and_more = |s: String| more.map_or(s.clone(), |m| format!("{s}  ·  one more pays {}", times(m)));
    match (pays(picks, caught), least(picks).saturating_sub(caught)) {
        (10, _) => and_more("That brings your bet back".to_string()),
        (m, _) if m > 10 => and_more(format!("That pays {}", times(m))),
        (_, off) if left == DRAWN || off > left || caught == 0 => how(picks),
        (_, 1) => "One more to win".to_string(),
        (_, off) => format!("{off} more to win"),
    }
}

impl KenoUi {
    fn gap(&self) -> f32 {
        if self.turbo { 0.05 } else { 0.14 }
    }
}

/// A prize as its multiple of the bet: "100,000×", "0.5×".
fn times(tenths: u64) -> String {
    if tenths % 10 == 0 { format!("{}×", chips_text(tenths / 10)) } else { format!("{}.{}×", tenths / 10, tenths % 10) }
}

/// And in chips; `short`, "2.5B".
fn prize(chips: u64, picks: usize, caught: usize, short: bool) -> String {
    let much = kn::payout(chips, picks, caught);
    if short { chips_short(much) } else { chips_text(much) }
}

/// The machine's globe in the page's picture: its middle, and how far across it is, in the picture's widths.
const GLOBE: (f32, f32) = (0.773, 0.216);

/// Which part of the picture is in the page's middle for the globe's to be `middle` of the way across the page (as near as its edges let it be).
fn beside(area: Rect, middle: f32) -> f32 {
    let shown = (area.width() / area.height().max(1.0) / (16.0 / 9.0)).min(1.0);
    GLOBE.0 + (0.5 - middle) * shown
}

/// How the table of prizes goes in `wide`: how big its words are, whether what they come to is in short, and how far from the right the multiples end.
/// (With 25,000 down, ten caught are 2,500,000,000: that was written over the "100,000×" before it, and that over "Catch 10".)
fn prizes(wide: f32, chips: u64, picks: usize, width: impl Fn(&str, f32) -> f32) -> (f32, bool, f32) {
    let paid: Vec<usize> = (0..=picks).filter(|c| PAYS[picks - 1][*c] > 0).collect();
    let most = |size: f32, of: &dyn Fn(usize) -> String| paid.iter().map(|c| width(&of(*c), size)).fold(0.0, f32::max);
    let mut at = (12.0, true, 0.0);
    for (size, short) in [(15.0, false), (15.0, true), (13.5, true), (12.0, true)] {
        let over = most(size, &|c| prize(chips, picks, c, short)) + 16.0;
        at = (size, short, over);
        if most(size, &|c| format!("Catch {c}")) + 12.0 + most(size, &|c| times(PAYS[picks - 1][c])) + over <= wide {
            break;
        }
    }
    at
}

impl PyrApp {
    pub(super) fn keno_round(&mut self, r: &RoundView) {
        let Outcome::Keno(o) = &r.outcome else { return };
        let gap = self.poker.casino.keno.gap();
        self.poker.casino.keno.show = Some((r.clone(), Instant::now(), false));
        self.poker.casino.keno.apart = gap;
        for (i, n) in o.drawn.iter().enumerate() {
            let hit = o.picks.contains(n);
            self.poker.casino.sound_in(there(i, gap), if hit { Cue::Coin } else { Cue::KenoBall }, 0.0, if hit { 0.8 } else { 0.4 });
        }
    }

    pub(super) fn keno_play(&mut self, s: &ServerView) {
        let ui = &self.poker.casino.keno;
        if ui.picks.is_empty() || ui.chips == 0 || ui.chips > super::chips_now(s) || self.poker.casino.busy() {
            self.poker.casino.keno.auto.stop();
            return;
        }
        let Some(commit) = self.next_round(s) else { return self.play_soon(Soon::Keno) };
        let bet = Bet::Keno { chips: ui.chips, picks: ui.picks.clone() };
        self.played_on(s, commit);
        self.poker.casino.pending = Some(Instant::now());
        self.poker.casino.end_celebration();
        self.engine.casino_play(&s.key, commit, bet);
    }

    pub(super) fn keno_page(&mut self, ui: &mut egui::Ui, s: &ServerView, area: Rect) {
        let now = Instant::now();
        let p = ui.painter().clone();
        vgrad(&p, area, Color32::from_rgb(0x18, 0x0a, 0x0c), Color32::from_rgb(0x08, 0x05, 0x06));
        // (The most a draw takes: 100,000 where the house does, 0.13.2, the 25K chip the biggest on the rack, 0.13.6.)
        let big = s.has(pyr_proto::control::CASINO_100K_FEATURE);
        let (most, rack) = if big { (100_000, (1, 25_000)) } else { (1_000, (1, 500)) };
        let (cb, squeeze, chips_to) = controls(area);
        let apart = super::rack_is_apart(&p, cb, chips_to, rack, &format!("Bet {}", chips_text(most)));
        // The board: 8 rows of 10.
        let fit = Fit::new(area, apart.then(|| super::chips_in(rack)));
        let (board, cell) = (fit.board, fit.cell);
        // (The machine the balls come from is in the middle of what's beside the board. It was half behind it.)
        let middle = ((board.right() + 12.0 + area.right()) / 2.0 - area.left()) / area.width();
        super::sharp::draw(&p, "back-keno", (0, 1), area, (beside(area, middle), 0.45), 0.0, Color32::WHITE);
        let gap = self.poker.casino.keno.apart;
        let show = self.poker.casino.keno.show.clone();
        let k = show.as_ref().map(|(_, at, _)| (now - *at).as_secs_f32()).unwrap_or(99.0);
        let (out, hits_all): (Vec<u8>, Vec<u8>) = match &show {
            Some((r, _, _)) => match &r.outcome {
                Outcome::Keno(o) => (o.drawn.clone(), o.hits.clone()),
                _ => (vec![], vec![]),
            },
            None => (vec![], vec![]),
        };
        // (Those that are in their places.)
        let drawn = &out[..(0..out.len()).filter(|i| k >= there(*i, gap)).count()];
        let done = show.as_ref().is_none_or(|(r, _, _)| matches!(&r.outcome, Outcome::Keno(o) if k >= o.drawn.len() as f32 * gap + 0.2));
        look::shadow(&p, board.expand(12.0), 18.0, 0.7);
        look::fill(&p, board.expand(12.0), 18.0, 1, |_, y| super::mix(look::TOP, look::FOOT, y).gamma_multiply(0.93));
        look::gold_rim(&p, board.expand(12.0), 18.0, 1.5, 0.1);
        let picks = self.poker.casino.keno.picks.clone();
        let busy = self.poker.casino.busy() || !done;
        let place = |n: u8| {
            let i = (n - 1) as usize;
            Rect::from_min_size(pos2(board.left() + (i % 10) as f32 * cell, board.top() + (i / 10) as f32 * cell), vec2(cell, cell)).shrink(3.0)
        };
        // (Mine glow like coals; one that's caught is gold; the rest are the board's own.)
        let number = |n: u8, picked: bool, is_drawn: bool, lit: bool| {
            let (r, hit) = (place(n), picked && is_drawn);
            let (top, foot, edge) = if hit {
                (Color32::from_rgb(255, 232, 170), Color32::from_rgb(214, 144, 40), col::GOLD2)
            } else if picked {
                (Color32::from_rgb(226, 112, 42), Color32::from_rgb(150, 52, 14), Color32::from_rgb(255, 190, 110))
            } else if lit {
                (Color32::from_rgb(92, 66, 46), Color32::from_rgb(62, 42, 32), col::GOLD)
            } else {
                (Color32::from_rgb(52, 36, 31), Color32::from_rgb(34, 23, 21), col::GOLD_DARK.gamma_multiply(0.55))
            };
            look::fill(&p, r, 9.0, 1, |_, y| super::mix(top, foot, y));
            p.rect_stroke(r, theme::r(9), Stroke::new(1.0f32, edge), StrokeKind::Inside);
            if is_drawn && !hit {
                art::ball(&p, r.center(), r.width() * 0.42, n, false, 0.0);
            } else {
                p.text(r.center(), Align2::CENTER_CENTER, n.to_string(), theme::bold_font(cell * 0.36), if hit { look::INK } else { Color32::WHITE });
            }
            if hit {
                p.rect_stroke(r, theme::r(10), Stroke::new(2.0 + (k * 6.0).sin().abs() * 2.0, col::GOLD2), StrokeKind::Outside);
            }
        };
        for n in 1..=80u8 {
            let resp = ui.interact(place(n), ui.id().with(("keno", n)), Sense::click());
            let picked = picks.contains(&n);
            number(n, picked, drawn.contains(&n), resp.hovered() && !busy);
            if !busy && resp.clicked() {
                let ui_s = &mut self.poker.casino.keno;
                if picked {
                    ui_s.picks.retain(|x| *x != n);
                } else if ui_s.picks.len() < MAX_PICKS {
                    ui_s.picks.push(n);
                }
                ui_s.show = None;
            }
        }
        // (One that's just been caught: gold light round it for a moment, over the numbers beside it.)
        for (i, n) in drawn.iter().enumerate().filter(|(_, n)| picks.contains(n)) {
            let fresh = 1.0 - (k - there(i, gap)) / 0.8;
            if fresh > 0.0 {
                let half = place(*n).size() / 2.0;
                super::shed(&p, place(*n).center(), half, half * 2.1, LIGHT.gamma_multiply(0.85 * fresh));
                number(*n, true, true, false);
            }
        }
        // What came of the round that's shown, and how long ago that was plain.
        let round = show.as_ref().and_then(|(r, _, settled)| if let Outcome::Keno(o) = &r.outcome { Some((o, *settled)) } else { None });
        let over = k - (out.len() as f32 * gap + 0.2);
        let won = done && round.is_some_and(|(o, _)| o.paid > o.chips);
        let np = picks.len();
        let caught = drawn.iter().filter(|d| picks.contains(d)).count();
        // Under the board, the tray its balls roll into: they come out from under its right end, each to its own place.
        let (under, tray, said) = (fit.under, fit.tray, fit.said);
        let lit = if won { (1.0 - over / 2.0).clamp(0.45, 1.0) } else { 0.0 };
        look::shadow(&p, under, 16.0, 0.7);
        look::fill(&p, under, 16.0, 1, |_, y| super::mix(super::mix(look::TOP, look::FOOT, y), col::GOLD_DARK, 0.5 * lit).gamma_multiply(0.95));
        look::gold_rim(&p, under, 16.0, 1.5 + 0.75 * lit, 0.1 + 0.9 * lit);
        look::fill(&p, tray, tray.height() / 2.0, 1, |_, y| super::mix(Color32::from_rgb(6, 4, 5), Color32::from_rgb(44, 30, 25), y));
        look::gold_rim(&p, tray, tray.height() / 2.0, 1.25, 0.1);
        let ball = fit.ball();
        for i in 0..DRAWN {
            p.circle(fit.place(i), 0.9 * ball, Color32::from_black_alpha(90), Stroke::new(1.0f32, col::GOLD_DARK.gamma_multiply(0.5)));
        }
        let inside = p.with_clip_rect(tray.intersect(p.clip_rect()));
        for (i, n) in out.iter().enumerate() {
            if let Some((at, left)) = fit.rolls(i, k, gap) {
                art::ball(&inside, at, ball, *n, picks.contains(n), left / ball);
            }
        }
        // (Of brass, round as the tray is. It was a dark block with a rim of its own, up in the panel's corner.)
        let cap = fit.cap();
        look::shadow(&p, cap, 4.0, 0.6);
        look::fill(&p, cap, 4.0, 1, |_, y| look::along(&BRASS, y));
        // And under that, how many are caught, live, with what that comes to. (It was called out over the board, on the numbers I'd look at.)
        let gold = |yes: bool| if yes { col::GOLD2 } else { Color32::WHITE };
        let (first, colour, second) = match round {
            None if np == 0 => ("TWENTY BALLS ROLL IN HERE".to_string(), gold(false), "The more of your numbers they are, the more you win".to_string()),
            None => (how(np).to_uppercase(), gold(true), all_pay(np)),
            Some(_) => (format!("CAUGHT {caught} OF {np}"), gold(pays(np.max(1), caught) > 10), stands(np.max(1), caught, out.len() - drawn.len())),
        };
        let (big, small) = fit.lines(won);
        let (y1, y2) = (said.top() + 0.27 * said.height(), said.top() + 0.75 * said.height());
        glow_text(&p, pos2(said.center().x, y1), Align2::CENTER_CENTER, &first, theme::bold_font(big), colour, Color32::from_black_alpha(140));
        if let Some((o, _)) = round.filter(|_| won) {
            // (It counts up to its total, 0.13.7: about a second, slowing to it, as 0.13.28's; from where its total begins, so it doesn't shake.)
            let words = |much: u64| format!("YOU WON {}", chips_text(much));
            let counted = (o.paid as f64 * super::ease_out((over / WIN_COUNT_S).clamp(0.0, 1.0)) as f64).round() as u64;
            let wide = p.layout_no_wrap(words(o.paid), super::said_font(&words(o.paid), theme::bold_font(small)), col::WIN).size().x;
            glow_text(&p, pos2(said.center().x - wide / 2.0, y2), Align2::LEFT_CENTER, &words(counted), theme::bold_font(small), col::WIN, Color32::from_black_alpha(140));
        } else {
            p.text(pos2(said.center().x, y2), Align2::CENTER_CENTER, second, theme::bold_font(small), col::TEXT);
        }
        // The paytable for this many picks.
        // (As high as what's in it, down to the controls: the machine the balls come from is over it. It grew by a hand's breadth for each round, over the
        // machine's balls.)
        let paid = if np == 0 { 0 } else { PAYS[np - 1].iter().take(np + 1).filter(|m| **m > 0).count() };
        let (from, to, foot) = (fit.side.left(), fit.side.right(), fit.side.bottom());
        // (How to play, as tall as it comes to: on a narrow page its last line was under the panel.)
        let how = (np == 0).then(|| {
            let words = "Click numbers on the board, or Quick pick. Twenty balls come out; the more of yours they catch, the more you win.\n\nPick 1 and catch it: 3.8 times your bet.\nPick 5 and catch all five: 800 times.\nPick 10 and catch all ten: 100,000 times.";
            let lay = |size: f32| p.layout(words.to_string(), theme::font(size), col::TEXT, to - from - 36.0);
            let g = lay(16.0);
            if g.size().y + 66.0 > fit.side.height() { lay(14.5) } else { g }
        });
        let high = how.as_ref().map_or(48.0 + 34.0 * paid as f32, |g| g.size().y + 66.0);
        let side = Rect::from_min_max(pos2(from, (foot - high).max(fit.side.top())), pos2(to, foot));
        look::shadow(&p, side, 16.0, 0.7);
        look::fill(&p, side, 16.0, 1, |_, y| super::mix(look::TOP, look::FOOT, y).gamma_multiply(0.95));
        look::gold_rim(&p, side, 16.0, 1.5, 0.1);
        p.text(side.left_top() + vec2(18.0, 20.0), Align2::LEFT_CENTER, if np == 0 { "PICK 1 TO 10 NUMBERS".to_string() } else { format!("{np} PICKED · WHAT CATCHES PAY") }, theme::display_font("bebas", 21.0), col::GOLD2);
        if let Some(how) = how {
            p.galley(side.left_top() + vec2(18.0, 44.0), how, col::TEXT);
        }
        if np > 0 {
            let chips = self.poker.casino.keno.chips;
            let (size, short, over) = prizes(side.width() - 48.0, chips, np, |words, size| p.layout_no_wrap(words.to_string(), theme::bold_font(size), Color32::WHITE).size().x);
            let mut y = side.top() + 52.0;
            for these in (0..=np).rev() {
                let m = PAYS[np - 1][these];
                if m == 0 {
                    continue;
                }
                let on = done && these == hits_all.len() && show.is_some();
                let r = Rect::from_min_size(pos2(side.left() + 12.0, y - 14.0), vec2(side.width() - 24.0, 30.0));
                if on || these == caught && !done {
                    p.rect_filled(r, theme::r(8), col::GOLD.gamma_multiply(if on { 0.5 } else { 0.18 }));
                }
                p.text(pos2(side.left() + 24.0, y), Align2::LEFT_CENTER, format!("Catch {these}"), theme::bold_font(size), Color32::WHITE);
                p.text(pos2(side.right() - 24.0 - over, y), Align2::RIGHT_CENTER, times(m), theme::bold_font(size), col::GOLD2);
                p.text(pos2(side.right() - 24.0, y), Align2::RIGHT_CENTER, prize(chips, np, these, short), theme::bold_font(size), col::GOLD2);
                y += 34.0;
            }
        }
        // It's settled once it's plain.
        if done
            && let Some((o, false)) = round
        {
            let ui_s = &mut self.poker.casino.keno;
            if let Some(sh) = ui_s.show.as_mut() {
                sh.2 = true;
            }
            // (A big win, 50 times the bet and more, stops it when that's set. Playing by itself, a win stays up a moment before the next draw, 0.13.7:
            // 0.13.28's waits, filmed, turbo or not, from the result.)
            if ui_s.auto.spun(o.paid >= o.chips * 50) {
                let wait = if o.paid > 0 { 2650 } else if ui_s.turbo { 400 } else { 750 };
                ui_s.next_at = Some(now + Duration::from_millis(wait));
            }
            self.poker.casino.paid_sound(o.paid, o.chips, 0.0);
            self.poker.casino.settle_balance();
            self.poker.casino.celebrate(o.paid, o.chips, false, 0.0);
        }
        if self.poker.casino.keno.auto.on() && self.poker.casino.keno.next_at.is_some_and(|t| now >= t) {
            self.poker.casino.keno.next_at = None;
            self.keno_play(s);
        }
        // The controls.
        look::tray(&p, cb);
        let bet = self.poker.casino.keno.chips;
        let picked = self.poker.casino.chip;
        let auto = self.poker.casino.keno.auto;
        let mut x = cb.right() - 16.0;
        let mut widths = BUTTONS.into_iter();
        let mut button_resp = |ui: &mut egui::Ui, text: &str, primary: bool, enabled: bool| -> egui::Response {
            let w = (widths.next().unwrap_or(BUTTONS[8]) * squeeze).floor();
            let r = Rect::from_min_size(pos2(x - w, cb.center().y - 22.0), vec2(w, 44.0));
            x -= w + BETWEEN;
            let resp = ui.interact(r, ui.id().with(("kn", text)), Sense::click());
            look::face_of(ui.painter(), &resp, r, text, primary, enabled);
            resp
        };
        let space = super::keys::pressed(ui.ctx(), super::keys::Move::KenoPlay);
        let ok = !picks.is_empty() && bet > 0 && bet <= super::chips_now(s) && !busy;
        macro_rules! button {
            ($ui:expr, $t:expr, $p:expr, $e:expr) => {{
                let en = $e;
                button_resp($ui, $t, $p, en).clicked() && en
            }};
        }
        if auto.on() {
            if button!(ui, &format!("Stop ({})", auto.left_text()), true, true) {
                self.poker.casino.keno.auto.stop();
            }
        } else if button!(ui, &super::keys::with_key("Play", super::keys::Move::KenoPlay), true, ok) || (space && ok) {
            self.keno_play(s);
        }
        // Playing by itself: 10 to 1,000 rounds, or until it's stopped (its menu).
        let resp = button_resp(ui, "Auto ⌄", false, !auto.on() && ok);
        if !auto.on() && ok && let Some(n) = super::auto::menu(&resp, &mut self.poker.casino.keno.auto) {
            self.poker.casino.keno.auto.left = n;
            self.poker.casino.keno.next_at = Some(now);
        }
        let turbo = self.poker.casino.keno.turbo;
        if button!(ui, if turbo { "Turbo on" } else { "Turbo" }, false, true) {
            self.poker.casino.keno.turbo = !turbo;
        }
        if button!(ui, "Quick pick", false, !busy) {
            // Ten numbers (or as many as are picked now) at random.
            let ui_s = &mut self.poker.casino.keno;
            let want = if ui_s.picks.is_empty() { 10 } else { ui_s.picks.len() };
            ui_s.picks.clear();
            let mut x = ui_s.seed ^ (now.elapsed().as_nanos() as u64) ^ (std::process::id() as u64) ^ (ui.ctx().input(|i| i.time) * 1e6) as u64;
            while ui_s.picks.len() < want {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let n = (x % 80) as u8 + 1;
                if !ui_s.picks.contains(&n) {
                    ui_s.picks.push(n);
                }
            }
            ui_s.seed = x;
            ui_s.show = None;
        }
        if button!(ui, "Clear", false, !busy && !picks.is_empty()) {
            self.poker.casino.keno.picks.clear();
            self.poker.casino.keno.show = None;
        }
        // Twice the bet, a chip more, a chip less, half (0.13.4), to the most a draw takes.
        if button!(ui, "2×", false, !busy) {
            self.poker.casino.keno.chips = (bet * 2).clamp(1, most);
        }
        if button!(ui, &format!("+{}", chips_text(picked.min(most))), false, !busy) {
            self.poker.casino.keno.chips = (bet + picked).min(most);
        }
        if button!(ui, &format!("−{}", chips_text(picked.min(most))), false, !busy) {
            self.poker.casino.keno.chips = bet.saturating_sub(picked).max(1);
        }
        if button!(ui, "½", false, !busy) {
            self.poker.casino.keno.chips = (bet / 2).max(1);
        }
        // The bet (right-click it for the least).
        let color = if bet > super::chips_now(s) { col::LOSE } else { col::GOLD2 };
        let words = format!("Bet {}", chips_text(bet));
        let br = match (fit.chips, fit.chips_from(super::chips_in(rack))) {
            // (On their own panel beside the board, under what catches pay.)
            (Some(on), Some(from)) => {
                look::shadow(&p, on, 16.0, 0.7);
                look::fill(&p, on, 16.0, 1, |_, y| super::mix(look::TOP, look::FOOT, y).gamma_multiply(0.95));
                look::gold_rim(&p, on, 16.0, 1.5, 0.1);
                self.chip_rows(ui, from, rack, super::CELL, ACROSS);
                p.text(on.left_top() + vec2(18.0, 21.0), Align2::LEFT_CENTER, words.to_uppercase(), theme::display_font("bebas", 21.0), color)
            }
            _ => self.rack_and_bet_from(ui, cb, x, rack, words, color),
        };
        let bresp = ui.interact(br.expand2(vec2(6.0, 4.0)), ui.id().with("kn-bet"), Sense::click());
        if bresp.on_hover_text("Right-click: back to 1").secondary_clicked() && !busy {
            self.poker.casino.keno.chips = 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pages Keno's given, from the smallest there is.
    fn pages() -> Vec<Rect> {
        let least = super::super::size::least_page(pyr_poker::casino::Game::Keno);
        [least, vec2(860.0, 670.0), vec2(1032.0, 736.0), vec2(1290.0, 920.0), vec2(1000.0, 1000.0), vec2(1500.0, 700.0), vec2(2300.0, 1300.0)].map(|size| Rect::from_min_size(pos2(310.0, 80.0), size)).to_vec()
    }

    /// (Dec 29) The balls get to their places one after the other, evenly, none of them through another, and the last when it always did: a round's no longer.
    #[test]
    fn the_balls_roll_in_one_after_the_other() {
        for gap in [0.14f32, 0.05] {
            assert_eq!(lets(0, gap), 0.0);
            assert!((there(DRAWN - 1, gap) - 19.0 * gap).abs() < 1e-4 && there(DRAWN - 1, gap) + 0.25 * roll(gap) < 20.0 * gap + 0.2);
            for page in pages() {
                let fit = Fit::new(page, None);
                for n in 0..700 {
                    let k = n as f32 * 0.005;
                    let them: Vec<Option<(Pos2, f32)>> = (0..DRAWN).map(|i| fit.rolls(i, k, gap)).collect();
                    for (i, two) in them.windows(2).enumerate() {
                        assert!(two[0].is_some() || two[1].is_none(), "{} was let go before {i}", i + 1);
                        if let [Some((a, _)), Some((b, _))] = two {
                            assert!(b.x - a.x >= 2.0 * fit.ball() - 0.01, "at {k}, {gap} apart: {i} at {a:?}, the next at {b:?}");
                        }
                    }
                    // (It's as good as there when its number lights.)
                    for (i, at) in them.iter().enumerate() {
                        let Some((_, left)) = at else { continue };
                        assert!(k < there(i, gap) || *left < 0.35 * fit.step + 0.01 * fit.tray.width(), "{i} still has {left} to go when it's lit");
                    }
                }
                // (And it's let go out of sight, under the tray's end.)
                assert!((0..DRAWN).all(|i| fit.rolls(i, lets(i, gap) + 1e-6, gap).is_some_and(|x| x.0.x - fit.ball() > fit.tray.right() - 0.1)));
                assert!((0..DRAWN).all(|i| fit.rolls(i, 20.0 * gap + 0.2, gap) == Some((fit.place(i), 0.0))), "they lie in their places");
            }
        }
    }

    /// (Dec 29) The board, the tray and what's said under it each have their own room on every page, down to the controls; the balls are as big as the tray lets
    /// them be, and the words fit.
    #[test]
    fn everything_has_its_own_room() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for (page, rack) in pages().into_iter().flat_map(|page| [(page, (1, 25_000)), (page, (1, 500))]) {
                // (My chips, on the page's foot or on their own panel: all eight of them, or the five there are at an older house.)
                let (bar, squeeze, to) = controls(page);
                let n = super::super::chips_in(rack);
                let apart = super::super::rack_is_apart(&p, bar, to, rack, "Bet 100,000");
                let fit = Fit::new(page, apart.then_some(n));
                let what = format!("a page of {:?}: board {:?}, under it {:?}", page.size(), fit.board, fit.under);
                assert!(squeeze > 0.8, "{what}: {squeeze}");
                assert_eq!(fit.chips.is_some(), page.width() < if n == 8 { 1140.0 } else { 1060.0 }, "{what}: {n} chips");
                if let (Some(on), Some(from)) = (fit.chips, fit.chips_from(n)) {
                    let across = n.min(ACROSS) as f32 * super::super::CELL - 8.0;
                    let all = Rect::from_min_size(from, vec2(across, n.div_ceil(ACROSS) as f32 * super::super::CELL - 8.0));
                    assert!(on.shrink2(vec2(10.0, 9.0)).contains_rect(all) && on.bottom() <= bar.top() - 11.9 && all.top() >= on.top() + 40.0, "{what}: {n} chips at {all:?} on {on:?}");
                    assert!(on.left() >= fit.under.right() + 20.0 && on.right() <= page.right() - 23.9 && fit.side.bottom() <= on.top() - 11.9, "{what}: {on:?}");
                }
                // (And what catches pay has its room over them, whatever's picked: six lines at the most.)
                assert!(fit.side.top() >= page.top() + 11.0 && fit.side.height() >= 48.0 + 34.0 * 6.0 && (0..MAX_PICKS).all(|i| PAYS[i].iter().filter(|m| **m > 0).count() <= 6), "{what}: {:?}", fit.side);
                assert!(fit.board.expand(12.0).bottom() + 11.9 <= fit.under.top() && fit.under.bottom() <= page.bottom() - CONTROLS - 11.9, "{what}");
                assert!(fit.under.contains_rect(fit.tray) && fit.under.contains_rect(fit.said) && fit.tray.bottom() < fit.said.top(), "{what}");
                assert!(fit.under.shrink(7.0).contains_rect(fit.cap()) && fit.cap().bottom() < fit.said.top(), "{what}: the cap's at {:?}", fit.cap());
                assert!(fit.board.width() >= 520.0 && (fit.cell - fit.board.height() / 8.0).abs() < 0.01 && page.right() - fit.board.right() > 270.0, "{what}");
                // (A ball's number is 0.84 of its half: 12 across it on the smallest page there is.)
                assert!(fit.ball() >= 11.4 && (page.width() < 1290.0 || page.height() < 900.0 || 0.84 * fit.ball() >= 14.5), "{what}: balls of {}", fit.ball());
                for (i, side) in [(0, -1.0), (DRAWN - 1, 1.0)] {
                    let edge = fit.place(i).x + side * fit.ball();
                    assert!(edge > fit.tray.left() + 3.0 && edge < fit.tray.right() - 3.0, "{what}");
                }
                for picks in 1..=MAX_PICKS {
                    let mut all = vec![(how(picks).to_uppercase(), 0), (all_pay(picks), 1)];
                    for left in [0, 1, 7, DRAWN] {
                        all.extend((0..=picks).map(|c| (stands(picks, c, left), 1)));
                    }
                    let (big, small) = fit.lines(false);
                    for (words, line) in all {
                        let size = if line == 0 { big } else { small };
                        let g = p.layout_no_wrap(words.clone(), super::super::said_font(&words, theme::bold_font(size)), Color32::WHITE).size();
                        assert!(g.x <= fit.said.width(), "{words} is {} wide, {what}", g.x);
                    }
                }
                let (big, win) = fit.lines(true);
                assert!(1.2 * (big + win) <= fit.said.height() + 6.0, "{what}: {big} and {win} in {}", fit.said.height());
            }
        });
    }

    /// (Dec 29) What's said under the balls is so: how many it takes, how far off that is, what it pays now and with one more. One more never pays less.
    #[test]
    fn what_it_takes_is_said() {
        assert_eq!([1, 2, 3, 4, 5, 8, 10].map(how), ["Catch it to win", "Catch both to win", "Catch 2 or more to win", "Catch 3 or more to win", "Catch 3 or more to win", "Catch 4 or more to win", "Catch 5 or more to win"]);
        assert_eq!([1, 2, 10].map(all_pay), ["It pays 3.8×", "The two of them pay 16×", "All 10 of them pay 100,000×"]);
        assert_eq!(stands(10, 0, DRAWN), "Catch 5 or more to win");
        assert_eq!(stands(10, 2, 12), "3 more to win");
        assert_eq!(stands(10, 4, 1), "One more to win");
        // (Out of reach, and at the end: how it's won.)
        assert_eq!((stands(10, 2, 2), stands(10, 4, 0)), ("Catch 5 or more to win".to_string(), "Catch 5 or more to win".to_string()));
        assert_eq!(stands(10, 5, 3), "That pays 5×  ·  one more pays 22×");
        assert_eq!((stands(10, 5, 0), stands(10, 10, 4)), ("That pays 5×".to_string(), "That pays 100,000×".to_string()));
        assert_eq!((stands(4, 2, 0), stands(4, 2, 5)), ("That brings your bet back".to_string(), "That brings your bet back  ·  one more pays 9×".to_string()));
        for picks in 1..=MAX_PICKS {
            assert!((0..picks).all(|c| pays(picks, c + 1) >= pays(picks, c)), "{picks} picked");
            assert!(pays(picks, least(picks)) > 10 && (0..least(picks)).all(|c| pays(picks, c) <= 10));
        }
        // It's said in the one place, never over the board.
        let page = include_str!("keno.rs").split("#[cfg(test)]").next().unwrap();
        assert!(!page.contains(".announce(") && !page.contains("No win"));
    }

    /// (Dec 25, a picture of a big bet at Keno: "Catch 10100,000×   2,500,100,000".) Whatever's down, and however narrow the panel comes to be, each line
    /// has room between its three parts; and where there's plenty the prizes are in full.
    #[test]
    fn the_prizes_never_run_together() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let width = |words: &str, size: f32| p.layout_no_wrap(words.to_string(), theme::bold_font(size), Color32::WHITE).size().x;
            // (The panel at the narrowest page Keno's given (`size::room_for`), and up.)
            let least = super::super::size::least_page(pyr_poker::casino::Game::Keno).x * 0.38 - 88.0 - 48.0;
            for wide in [least, 220.0, 260.0, 320.0, 420.0] {
                for chips in [1u64, 25, 100, 5_000, 25_001, 100_000] {
                    for picks in 1..=MAX_PICKS {
                        let (size, short, over) = prizes(wide, chips, picks, width);
                        for caught in (0..=picks).filter(|c| PAYS[picks - 1][*c] > 0) {
                            let left = wide - width(&format!("Catch {caught}"), size) - width(&times(PAYS[picks - 1][caught]), size) - over;
                            assert!(left >= 11.9 && width(&prize(chips, picks, caught, short), size) + 15.9 <= over, "{chips} on {picks}, {caught} caught, {wide} wide: {left} between");
                        }
                        assert!(wide < 320.0 || chips > 5_000 || (size == 15.0 && !short), "{chips} on {picks} in {wide}: {size}, {short}");
                    }
                }
            }
        });
        assert_eq!([2_500_100_000, 10_000_000_000, 999_990_000, 1_000_000].map(chips_short), ["2.5B", "10B", "999.99M", "1M"]);
    }
}
