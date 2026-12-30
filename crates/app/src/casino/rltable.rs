//! Roulette at a table of five (0.13.0 servers): people and bots round one wheel, a spin every
//! few seconds. The wheel turns on the left, the ball going round, dropping and rattling into its
//! pocket as at the single-player wheel; beside it the number called, the last numbers and how
//! they've fallen; the seats down the right; and the layout along the bottom with everyone's
//! chips on it, each seat's ringed in its own colour (mine bigger). Every spin is spun again by
//! this Pyr from its seeds (see `pyr_engine::poker::SharedLive`).

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::poker::{Coming, SeedAt};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::poker_sfx::roulette as rt;
use pyr_engine::state::ServerView;
use pyr_poker::casino::roulette::{self as rl, Chip, Spot};
use pyr_poker::net::{RlReveal, RlSeatView, RlStage, RlView, TableGame, ToServer};
use pyr_poker::rlroom::{self, BET_MS, SEATS, SHOW_MS};

use super::roulette::{Board, ball, ball_at, draw_wheel, hops_by, number_color, wheel_turn};
use super::{chips_now, col, ease_out, glow_text, news, radial, vgrad};
use crate::app::PyrApp;
use crate::poker::cards::chips_text;
use crate::theme;

const BAR_H: f32 = 96.0;
use super::picker::STRIP_H;
/// Each seat's colour: its ring round its chips on the layout, its mark in the list.
const SEAT_COLORS: [Color32; SEATS] = [
    Color32::from_rgb(0xff, 0x8a, 0x3d),
    Color32::from_rgb(0x4d, 0xb8, 0xff),
    Color32::from_rgb(0xb4, 0x7c, 0xff),
    Color32::from_rgb(0x4d, 0xe0, 0x9a),
    Color32::from_rgb(0xff, 0x6b, 0x9a),
];
/// How long the chips take to go once the number's called (losers swept, winners paid), before
/// the next spin's chips show.
const SETTLE_S: f32 = 1.4;

#[derive(Default)]
pub struct RlTableUi {
    /// The table I'm at (watching, or sitting): its server and id.
    pub at: Option<(String, u64)>,
    asked: Option<Instant>,
    watch_asked: Option<Instant>,
    /// My chips as I put them down, for spin `.0` (shown till the table has them).
    desired: Option<(u64, Vec<Chip>)>,
    /// The spin on the table, when the ball went, and where the wheel was then.
    spun: Option<(u64, Instant, f32)>,
    /// The wheel's last push (when, and where it was then): it keeps turning between spins.
    wheel_push: Option<(Instant, f32)>,
    /// My chips while they're in (the balance waits for the number), and the last spin whose
    /// result was called for me.
    playing_chips: Option<u64>,
    told: Option<u64>,
    /// My last spin's chips (for Rebet).
    rebet: Vec<Chip>,
}

/// A button on the controls; true when it's clicked.
fn button(ui: &mut egui::Ui, r: Rect, id: &str, text: &str, sub: Option<String>, fill: Color32, enabled: bool) -> bool {
    super::look::action(ui, r, ("rlt", id), text, sub.as_deref(), fill, enabled)
}

/// Where a page's things are, under the strip of tables: the controls, the cloth, what's laid on it, the layout along its foot, and over that the wheel (its middle,
/// and how wide it is), what's said beside it, and the seats.
struct Out {
    bar: Rect,
    cloth: Rect,
    lay: Rect,
    wheel: (Pos2, f32),
    side: Rect,
    seats: Rect,
}

fn set_out(area: Rect) -> Out {
    let bar = Rect::from_min_max(pos2(area.left() + 16.0, area.bottom() - BAR_H + 6.0), pos2(area.right() - 16.0, area.bottom() - 10.0));
    let cloth = Rect::from_min_max(pos2(area.left() + 50.0, area.top() + STRIP_H + 46.0), pos2(area.right() - 50.0, bar.top() - 2.0));
    let room = Rect::from_min_max(cloth.min + vec2(16.0, 12.0), pos2(cloth.right() - 16.0, bar.top() - 30.0));
    // (Never more than half of the page's height, the wheel's having the rest. It stopped growing at 86: in a window over the whole of a 4K screen it was a small
    // thing at the foot of a great empty cloth.)
    let cw = ((room.width() - 12.0) / 14.0).min(room.height() * 0.5 / 3.68).min(124.0);
    let lay = Rect::from_min_size(pos2(room.center().x - cw * 7.0, room.bottom() - cw * 3.68), vec2(cw * 14.0, cw * 3.68));
    let above = Rect::from_min_max(room.min, pos2(room.right(), Board::new(lay).felt.top() - 30.0));
    let seats_w = (above.width() * 0.3).clamp(240.0, 340.0);
    let seats = Rect::from_min_max(pos2(above.right() - seats_w, above.top()), above.max);
    let wide = above.height().min((above.width() - seats_w) * 0.5);
    let middle = pos2(above.left() + wide / 2.0 + 6.0, above.center().y);
    let side = Rect::from_min_max(pos2(middle.x + wide / 2.0 + 34.0, above.top() + 4.0), pos2(seats.left() - 20.0, above.bottom()));
    Out { bar, cloth, lay, wheel: (middle, wide), side, seats }
}

/// What a number is besides itself, in fewer and fewer words.
fn traits(n: u8) -> Vec<String> {
    if n == 0 {
        return ["Only straight up, splits and the like win", "Only bets on zero itself win"].map(str::to_string).to_vec();
    }
    let (even, half, dozen) = (if n % 2 == 0 { "Even" } else { "Odd" }, if n <= 18 { "1 to 18" } else { "19 to 36" }, ["1st", "2nd", "3rd"][((n - 1) / 12) as usize]);
    vec![format!("{even}  ·  {half}  ·  {dozen} dozen"), format!("{even} · {half} · {dozen} dozen"), format!("{even} · {half} · {dozen} 12"), format!("{even} · {half}")]
}

/// Beside the wheel: the number called (or what's going on), the last numbers, hot and cold,
/// and how red and black have fallen. (Its small print was a third as big as what it's under however small that was: under nine points in a small window. It's never
/// under fourteen now, and says less where there isn't the room.)
fn beside_the_wheel(p: &egui::Painter, side: Rect, called: Option<u8>, going_on: &str, takes: &[String], hist: &[u8]) {
    let big = (side.width() / 9.0).clamp(26.0, 46.0);
    let small = theme::font((big * 0.34).max(14.0));
    let line = |ways: &[String], at: Pos2, colour: Color32| {
        let g = super::lobby::whole(p, ways, small.clone(), colour, side.right() - at.x, 1);
        p.galley(at - vec2(0.0, g.size().y / 2.0), g, colour);
    };
    let mut y = side.top() + 4.0;
    match called {
        Some(n) => {
            let r_c = (big * 0.95).round();
            let cc = pos2(side.left() + r_c, y + r_c);
            p.circle_filled(cc + vec2(2.0, 4.0), r_c, Color32::from_black_alpha(120));
            p.circle_filled(cc, r_c, number_color(n));
            p.circle_stroke(cc, r_c, Stroke::new(3.0f32, col::GOLD));
            glow_text(p, cc, Align2::CENTER_CENTER, &n.to_string(), theme::bold_font(big * 0.95), Color32::WHITE, Color32::from_black_alpha(120));
            let x = cc.x + r_c + 16.0;
            let name = if n == 0 { "ZERO".to_string() } else { format!("{n} {}", rl::color_name(n).to_uppercase()) };
            let ways = traits(n);
            // (What else it is goes under its name; under them both where it's too long for that, and there's a line to spare.)
            let beside = p.layout_no_wrap(ways[0].clone(), small.clone(), col::MUTED).size().x <= side.right() - x || side.height() < 210.0;
            glow_text(p, pos2(x, cc.y - if beside { big * 0.3 } else { 0.0 }), Align2::LEFT_CENTER, &name, theme::bold_font(big * 0.8), Color32::WHITE, number_color(n).gamma_multiply(0.8));
            y = cc.y + r_c + 16.0;
            if beside {
                line(&ways, pos2(x, cc.y + big * 0.32), col::MUTED);
            } else {
                line(&ways, pos2(side.left(), y), col::MUTED);
                y += 29.0;
            }
        }
        None => {
            glow_text(p, pos2(side.left(), y + big * 0.6), Align2::LEFT_CENTER, going_on, theme::bold_font(big * 0.8), col::GOLD2, Color32::from_black_alpha(140));
            // (Its letters' tails were on this in a small window.)
            line(takes, pos2(side.left(), y + (big * 1.35).max(big * 1.12 + 11.0)), col::MUTED);
            y += big * 1.95 + 14.0;
        }
    }
    p.text(pos2(side.left(), y), Align2::LEFT_CENTER, "LAST NUMBERS", theme::display_font("bebas", 19.0), col::GOLD2);
    y += 12.0;
    let ball = (side.width() / 16.0).clamp(14.0, 22.0);
    let step = ball * 2.0 + 6.0;
    let per_row = (((side.width() + 6.0) / step).floor() as usize).max(4);
    // (Two rows of them, if there's room for the second above the layout.)
    let rows = if y + 2.0 * step + 2.0 < side.bottom() { 2 } else { 1 };
    for (i, n) in hist.iter().take(per_row * rows).enumerate() {
        let c = pos2(side.left() + ball + (i % per_row) as f32 * step, y + ball + 2.0 + (i / per_row) as f32 * step);
        p.circle_filled(c, if i == 0 { ball + 1.0 } else { ball }, number_color(*n));
        if i == 0 {
            p.circle_stroke(c, ball + 1.0, Stroke::new(2.5f32, col::GOLD));
        }
        p.text(c, Align2::CENTER_CENTER, n.to_string(), theme::bold_font(ball * 0.82), Color32::WHITE);
    }
    if hist.is_empty() {
        p.text(pos2(side.left(), y + 16.0), Align2::LEFT_CENTER, "The first spin's coming up", theme::font(15.5), col::MUTED);
        y += 40.0;
    } else {
        y += if hist.len() > per_row { step * rows as f32 } else { step } + 8.0;
    }
    if hist.len() >= 5 && y + 30.0 < side.bottom() {
        let reds = hist.iter().filter(|n| **n != 0 && rl::is_red(**n)).count() as f32;
        let zeros = hist.iter().filter(|n| **n == 0).count() as f32;
        let total = hist.len() as f32;
        let blacks = total - reds - zeros;
        let bar = Rect::from_min_size(pos2(side.left(), y), vec2((side.width() - 10.0).min(360.0), 12.0));
        let mut x = bar.left();
        for (k, c) in [(reds, col::RED), (zeros, col::GREEN), (blacks, Color32::from_rgb(0x30, 0x30, 0x38))] {
            let w = bar.width() * k / total;
            if w > 0.0 {
                p.rect_filled(Rect::from_min_size(pos2(x, bar.top()), vec2(w, bar.height())), 0, c);
            }
            x += w;
        }
        let of = |k: f32| format!("{:.0}%", k / total * 100.0);
        let all = format!("Red {}  ·  Zero {}  ·  Black {}", of(reds), of(zeros), of(blacks));
        let ways = [format!("{all}   (last {})", hist.len()), all.clone(), format!("Red {} · Black {}", of(reds), of(blacks))];
        let g = super::lobby::whole(p, &ways, theme::font(14.5), col::TEXT, side.width(), 1);
        p.galley(pos2(bar.left(), bar.bottom() + 13.0 - g.size().y / 2.0), g, col::TEXT);
    }
}

/// What a table takes, in fewer and fewer words.
fn takes(name: &str, min: u64, max: u64) -> Vec<String> {
    let bets = format!("{} to {}", chips_text(min), chips_text(max));
    vec![format!("{name}  ·  {bets} a place  ·  single zero"), format!("{bets} a place  ·  single zero"), format!("{bets} a place"), bets]
}

impl PyrApp {
    /// Leaves the roulette table I'm at (standing up first: my chips come back).
    pub fn rl_table_leave(&mut self) {
        if let Some((key, id)) = self.poker.casino.rlt.at.take() {
            self.engine.poker(&key, ToServer::RlLeave { table: id });
            self.engine.poker(&key, ToServer::RlUnwatch { table: id });
            self.engine.table_left(&key, SeedAt::Roulette, id);
        }
        let t = &mut self.poker.casino.rlt;
        t.desired = None;
        t.spun = None;
        t.playing_chips = None;
    }

    /// The roulette tables' page: the tables along the top, the wheel, the seats, the layout,
    /// the controls.
    pub(super) fn rl_table_page(&mut self, ui: &mut egui::Ui, s: &ServerView, area: Rect) {
        let now = Instant::now();
        let key = s.key.clone();
        if self.poker.casino.rlt.asked.is_none_or(|t| t.elapsed() > Duration::from_secs(8)) {
            self.poker.casino.rlt.asked = Some(now);
            self.engine.poker(&key, ToServer::RlTables);
        }
        let tables = s.poker.rl_tables.clone().unwrap_or_default();
        let mine = self.poker.casino.rlt.at.clone().filter(|(k, _)| *k == key).map(|(_, id)| id);
        let at = match mine {
            Some(id) if tables.is_empty() || tables.iter().any(|t| t.id == id) => Some(id),
            _ => tables.first().map(|t| t.id),
        };
        let live = s.poker.rl.clone().filter(|b| Some(b.view.id) == at);
        if let Some(id) = at {
            let moved = self.poker.casino.rlt.at != Some((key.clone(), id));
            if moved || (live.is_none() && self.poker.casino.rlt.watch_asked.is_none_or(|t| t.elapsed() > Duration::from_secs(3))) {
                self.poker.casino.rlt.at = Some((key.clone(), id));
                self.poker.casino.rlt.watch_asked = Some(now);
                self.engine.poker(&key, ToServer::RlWatch { table: id });
            }
        }
        let p = ui.painter().clone();
        vgrad(&p, area, Color32::from_rgb(0x0c, 0x24, 0x18), Color32::from_rgb(0x04, 0x10, 0x0a));
        radial(&p, area.center(), area.width() * 0.6, Color32::from_rgba_unmultiplied(0x30, 0x90, 0x60, 40), Color32::TRANSPARENT);
        let strip = Rect::from_min_size(area.min, vec2(area.width(), STRIP_H));
        // The table (0.16.29: a real one's picture, its rail round the cloth however wide the window is, its near side under the controls).
        // The layout along the bottom; above it the wheel on the left, the seats on the right,
        // and the number and the last ones between.
        let Out { bar, cloth, lay, wheel: (wc, wheel_d), side, seats: seats_r, .. } = set_out(area);
        const RAIL: f32 = 0.5;
        let outer = Rect::from_min_max(cloth.min - vec2(167.0, 133.5) * RAIL, pos2(cloth.right() + 167.0 * RAIL, (cloth.bottom() + 135.0 * RAIL).max(area.bottom())));
        let set = super::pics::nine(&p.with_clip_rect(area.intersect(p.clip_rect())), "table-roulette", outer, [253.0, 217.0, 253.0, 217.0], RAIL);
        self.rl_tables_strip(ui, s, strip, &tables, at);
        let board = Board::new(lay);
        // The wheel turns all the time (slowly between spins).
        let push = *self.poker.casino.rlt.wheel_push.get_or_insert((now, 0.0));
        let wheel_a = push.1 + wheel_turn((now - push.0).as_secs_f32());
        draw_wheel(&p, wc, wheel_d / 2.0, wheel_a);
        let Some(live) = live else {
            board.draw(&p, None, set);
            p.text(side.center(), Align2::CENTER_CENTER, if s.poker.rl_tables.is_none() { "Setting out the tables…" } else { "Sitting you at the table…" }, theme::bold_font(16.0), col::MUTED);
            super::pace::ask(ui.ctx(), super::pace::SIXTY);
            return;
        };
        let v = &live.view;
        // The spin on the table (once the ball's gone, until the next), on its own clock.
        let shown = matches!(v.stage, RlStage::Shown).then(|| v.last.clone()).flatten();
        if let Some(r) = &shown
            && self.poker.casino.rlt.spun.is_none_or(|(n, _, _)| n != r.spin)
        {
            // (Joined late: part way through already.)
            let ms_left = v.ms_left.saturating_sub(live.at.elapsed().as_millis() as u64);
            let since = Duration::from_millis(SHOW_MS.saturating_sub(ms_left));
            let went = now.checked_sub(since).unwrap_or(now);
            // The croupier pushes the wheel and launches the ball.
            let a = wheel_a % std::f32::consts::TAU;
            let a0 = a - wheel_turn(since.as_secs_f32());
            let t = &mut self.poker.casino.rlt;
            t.wheel_push = Some((went, a0));
            t.spun = Some((r.spin, went, a0));
            if since.as_secs_f32() < 0.5 {
                self.poker.casino.sound_in(0.0, Cue::BallRoll, 0.0, 0.7);
            }
            if since.as_secs_f32() < rt::DIAMOND_S {
                self.poker.casino.sound_in(rt::DIAMOND_S - since.as_secs_f32(), Cue::BallDrop, 0.0, 0.8);
            }
            self.rl_result_for_me(v, r, went, now);
        }
        let spin = self.poker.casino.rlt.spun.filter(|(n, _, _)| shown.as_ref().is_some_and(|r| r.spin == *n)).map(|(_, went, a0)| ((now - went).as_secs_f32(), a0));
        let since = spin.map(|(t, _)| t);
        let called = since.is_some_and(|t| t >= rt::RESULT_S);
        if spin.is_some_and(|(t, _)| t < rt::RESULT_S + 0.5) {
            ui.ctx().request_repaint();
        } else {
            super::pace::ask(ui.ctx(), super::pace::SIXTY);
        }
        // The ball.
        if let (Some(r), Some((t, a0))) = (&shown, spin) {
            let (a, out) = ball(a0, r.pocket as usize, hops_by(r.commit[1]), t);
            let rad = wheel_d / 2.0;
            let q = wc + vec2(a.cos(), a.sin()) * rad * ball_at(out);
            let b = rad * 0.034;
            p.circle_filled(q + vec2(1.0, 1.6) * (0.03 * rad * (0.5 + out)).max(1.0), b * 1.05, Color32::from_black_alpha(130));
            p.circle_filled(q, b, Color32::from_rgb(0xd2, 0xcc, 0xc2));
            radial(&p, q - vec2(b, b) * 0.28, b * 0.95, Color32::WHITE, Color32::from_rgba_unmultiplied(0xd2, 0xcc, 0xc2, 0));
            if called {
                p.circle_filled(wc, 48.0, number_color(r.number));
                p.circle_stroke(wc, 48.0, Stroke::new(3.0f32, col::GOLD));
                glow_text(&p, wc, Align2::CENTER_CENTER, &r.number.to_string(), theme::bold_font(40.0), Color32::WHITE, Color32::from_black_alpha(120));
            }
        }
        // My chips while they're in.
        let mine_in = v.my_seat.and_then(|m| v.seats.get(m as usize).cloned().flatten()).is_some_and(|x| rlroom::total(&x.chips) > 0);
        if mine_in && v.stage == RlStage::Betting {
            self.poker.casino.rlt.playing_chips = Some(chips_now(s));
        }
        // The history shows the number once it's called (not while the ball's still going).
        let mut hist: Vec<u8> = v.history.iter().rev().copied().collect();
        if shown.is_some() && !called && !hist.is_empty() {
            hist.remove(0);
        }
        let going_on = if spin.is_some() && !called { "No more bets…" } else if v.stage == RlStage::Waiting { "Sit down to play" } else { "Place your bets" };
        beside_the_wheel(&p, side, shown.as_ref().filter(|_| called).map(|r| r.number), going_on, &takes(&v.name, v.min_bet, v.max_bet), &hist);
        // The seats, down the right.
        let row_h = (seats_r.height() / SEATS as f32).min(58.0);
        for i in 0..SEATS {
            let r = Rect::from_min_size(pos2(seats_r.left(), seats_r.top() + i as f32 * row_h), vec2(seats_r.width(), row_h - 6.0));
            let seat = v.seats.get(i).cloned().flatten();
            self.rl_seat(ui, s, v, i as u8, seat.as_ref(), shown.as_ref(), since, r);
        }
        // The layout and everyone's chips on it.
        let settling = since.is_some_and(|t| t < rt::RESULT_S + SETTLE_S);
        let hit = shown.as_ref().filter(|_| called).map(|r| r.number);
        board.draw(&p, hit, set);
        self.rl_chips(ui, s, v, &board, shown.as_ref(), since, settling);
        self.rl_controls(ui, s, &live, bar, settling, since.is_some_and(|t| t < rt::RESULT_S));
        // Emotes, big over the seat of whoever sent them.
        let size = 96.0;
        super::emotes::pops(&p, ui.ctx(), &s.poker.game_emotes, TableGame::Roulette, v.id, size, |seat| pos2(seats_r.left() - 40.0, seats_r.top() + (seat as f32 + 0.5) * row_h));
    }

    /// Everyone's chips on the layout: the spin's (riding, then swept or paid once the number's
    /// called), or the next spin's (mine as I put them down, till the table has them). My own
    /// go down with a click (right-click takes a place off).
    #[allow(clippy::too_many_arguments)]
    fn rl_chips(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &RlView, board: &Board, shown: Option<&RlReveal>, since: Option<f32>, settling: bool) {
        let p = ui.painter().clone();
        let me = v.my_seat;
        let desired = self.poker.casino.rlt.desired.clone().filter(|(n, _)| *n == v.spin_no).map(|(_, c)| c);
        // Each seat's chips to show, and whether they're the spin's (riding) or the next's.
        let riding = shown.is_some() && settling;
        let mut by_seat: Vec<(u8, Vec<Chip>, bool)> = Vec::new();
        for (i, seat) in v.seats.iter().enumerate() {
            let Some(x) = seat else { continue };
            let i = i as u8;
            let chips = if riding {
                x.last_chips.clone()
            } else if me == Some(i) {
                desired.clone().unwrap_or_else(|| x.chips.clone())
            } else {
                x.chips.clone()
            };
            let unsent = !riding && me == Some(i) && desired.as_ref().is_some_and(|d| *d != x.chips);
            by_seat.push((i, chips, unsent));
        }
        // Where the pointer is: which bet, its numbers lit.
        let mine_seat = me.and_then(|m| v.seats.get(m as usize).cloned().flatten());
        let hovered = ui.ctx().pointer_hover_pos().and_then(|q| board.spot_at(q));
        let next = desired.clone().or_else(|| mine_seat.as_ref().map(|x| x.chips.clone())).unwrap_or_default();
        if let Some(spot) = &hovered {
            board.light(&p, spot);
        }
        // On each spot, mine in the middle and the others round it.
        let called = shown.zip(since).filter(|(_, t)| *t >= rt::RESULT_S);
        let mut spots: Vec<Spot> = Vec::new();
        for (_, chips, _) in &by_seat {
            for c in chips {
                if !spots.contains(&c.spot) {
                    spots.push(c.spot);
                }
            }
        }
        for spot in spots {
            let at = board.chips_at(&spot);
            let here: Vec<(u8, u64, bool)> = by_seat.iter().filter_map(|(i, chips, unsent)| chips.iter().find(|c| c.spot == spot).map(|c| (*i, c.chips, *unsent))).collect();
            let alone = here.len() == 1;
            let mut here: Vec<(bool, egui::Pos2, u8, u64, bool)> = here
                .into_iter()
                .map(|(i, amount, unsent)| {
                    let mine = Some(i) == me;
                    (mine, if mine { at } else { board.theirs_at(&spot, super::chips_place(i as usize, me.map(usize::from)), alone) }, i, amount, unsent)
                })
                .collect();
            // (From the back: a stack goes up over the foot of the one behind it. Mine last, over the others' edges.)
            here.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.y.total_cmp(&b.1.y)));
            for (mine, q, i, amount, unsent) in &here {
                let (mine, mut q, rr) = (*mine, *q, board.chip_r(*mine));
                let mut painter = p.clone();
                if *unsent {
                    painter.set_opacity(0.6);
                }
                if let Some((rv, t)) = called {
                    let u = ((t - rt::RESULT_S) / 0.7).clamp(0.0, 1.0);
                    if spot.covers(rv.number) {
                        radial(&p, q, rr * 2.6, col::GOLD.gamma_multiply(0.55 * (1.0 - u * 0.3)), Color32::TRANSPARENT);
                    } else {
                        // Swept off to the croupier.
                        let to = pos2(board.felt.center().x, board.felt.top() - 40.0);
                        q = q + (to - q) * ease_out(u);
                        painter.set_opacity(1.0 - u);
                    }
                }
                super::chip_ring(&painter, q, rr, SEAT_COLORS[*i as usize % SEATS], mine);
                if mine {
                    board.my_chips(&painter, &spot, q, *amount);
                } else {
                    super::their_chips(&painter, q, rr, *amount);
                }
            }
        }
        // What's pointed at, and whose chips are on it. (After them: a tag of mine in the top row reaches up there.)
        if let Some(spot) = &hovered {
            let mut on: Vec<(bool, String, u64)> = by_seat
                .iter()
                .filter_map(|(i, chips, _)| {
                    let here = chips.iter().find(|c| c.spot == *spot)?;
                    let mine = Some(*i) == me;
                    let name = v.seats.get(*i as usize)?.as_ref()?.name.clone();
                    Some((mine, if mine { "you".to_string() } else { name }, here.chips))
                })
                .collect();
            on.sort_by_key(|x| !x.0);
            board.tip(&p, spot, &on.into_iter().map(|(_, who, chips)| (who, chips)).collect::<Vec<_>>());
        }
        // My clicks: the chip picked goes down (right-click takes the place off).
        let Some(mine) = mine_seat else { return };
        let open = !settling && !mine.ready;
        let resp = ui.interact(board.felt, ui.id().with("rlt-layout"), Sense::click());
        if open && let Some(spot) = hovered {
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let top = pyr_poker::rlroom::spot_most(v.max_bet, &spot);
            let mut want = next.clone();
            if resp.clicked() {
                let have = want.iter().find(|c| c.spot == spot).map(|c| c.chips).unwrap_or(0);
                let add = self.poker.casino.chip.max(if have == 0 { v.min_bet } else { 0 }).min(top.saturating_sub(have));
                if add > 0 && want.len() < rlroom::MAX_SPOTS {
                    want.push(Chip { spot, chips: add });
                    want = rlroom::merged(&want);
                }
            }
            if resp.secondary_clicked() {
                want.retain(|c| c.spot != spot);
            }
            if want != next {
                self.rl_send(s, v, want, false);
            }
        }
    }

    /// The result of a spin for me, called out big as the ball settles, and the balance
    /// counting up.
    fn rl_result_for_me(&mut self, v: &RlView, r: &RlReveal, went: Instant, now: Instant) {
        if self.poker.casino.rlt.told == Some(r.spin) {
            return;
        }
        self.poker.casino.rlt.told = Some(r.spin);
        let Some(me) = v.my_seat.and_then(|m| v.seats.get(m as usize).cloned().flatten()) else { return };
        let chips = me.last_chips.clone();
        let wagered = rlroom::total(&chips);
        if wagered == 0 {
            return;
        }
        self.poker.casino.rlt.rebet = chips;
        let at = went + Duration::from_secs_f32(rt::RESULT_S);
        let back = at.saturating_duration_since(now).as_secs_f32();
        if let Some(c) = self.poker.casino.rlt.playing_chips.take() {
            self.poker.casino.hold = Some((c, at));
        }
        let paid = me.paid;
        let n = r.number;
        let (title, color) = if paid > wagered {
            ("YOU WIN".to_string(), col::WIN)
        } else if paid > 0 {
            ("SOME BACK".to_string(), Color32::from_rgb(0xd8, 0xd8, 0xe0))
        } else {
            (if n == 0 { "ZERO".to_string() } else { format!("{n} {}", rl::color_name(n).to_uppercase()) }, number_color(n).gamma_multiply(1.4))
        };
        let sub = if paid > wagered { format!("+{}", chips_text(paid - wagered)) } else { String::new() };
        self.poker.casino.announce(title, sub, color, (0.5, 0.42), back + 0.2);
        self.poker.casino.paid_sound(paid, wagered, back + 0.15);
        self.poker.casino.celebrate(paid, wagered, false, back + 0.2);
    }

    /// The tables, along the top: a card each (as 0.13.28's, see `picker`); click one to go to it
    /// (standing up from this one).
    fn rl_tables_strip(&mut self, ui: &mut egui::Ui, s: &ServerView, strip: Rect, tables: &[pyr_poker::net::RlSummary], at: Option<u64>) {
        let p = ui.painter().clone();
        vgrad(&p, strip, Color32::from_rgb(0x0a, 0x1c, 0x12), Color32::from_rgb(0x04, 0x0c, 0x08));
        let picks: Vec<super::picker::Pick> = tables.iter().map(|t| super::picker::Pick { id: t.id, name: t.name.clone(), min: t.min_bet, max: t.max_bet, seated: t.people + t.bots, note: None }).collect();
        if let Some(id) = super::picker::cards(ui, strip, &picks, SEATS, at, "rl-table", 12.0) {
            self.rl_table_leave();
            self.poker.casino.rlt.at = Some((s.key.clone(), id));
            self.engine.poker(&s.key, ToServer::RlWatch { table: id });
            self.poker.casino.rlt.watch_asked = Some(Instant::now());
        }
    }

    /// One seat in the list: its colour, who's in it, what they have down (or how the last spin
    /// went for them); or an open seat to sit in or put a bot in.
    #[allow(clippy::too_many_arguments)]
    fn rl_seat(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &RlView, i: u8, seat: Option<&RlSeatView>, shown: Option<&RlReveal>, since: Option<f32>, r: Rect) {
        let p = ui.painter().clone();
        let me = v.my_seat == Some(i);
        let color = SEAT_COLORS[i as usize % SEATS];
        p.rect_filled(r, theme::r(12), Color32::from_black_alpha(if me { 200 } else { 150 }));
        p.rect_stroke(r, theme::r(12), Stroke::new(1.0f32, if me { col::GOLD } else { Color32::from_white_alpha(26) }), StrokeKind::Inside);
        let mark = Rect::from_min_size(r.left_top() + vec2(8.0, 8.0), vec2(5.0, r.height() - 16.0));
        p.rect_filled(mark, theme::r(3), color);
        // (Too low for two lines, on a small page: it's all on one, 0.16.31. The name lay over the row's edge and what's down under it.)
        let low = r.height() < 28.0;
        let f = if low { (r.height() * 0.66).clamp(10.0, 13.0) } else { (r.height() * 0.32).clamp(13.0, 16.5) };
        match seat {
            Some(x) => {
                let face_c = pos2(mark.right() + 8.0 + r.height() * 0.32, r.center().y);
                let fr = r.height() * 0.32;
                if x.bot {
                    crate::poker::cast::bot_face(&p, face_c, fr, &x.name, pyr_poker::bots::Level::Regular);
                } else {
                    let face = self.face(ui.ctx(), s, &x.player);
                    crate::app::avatar(&p, face_c, fr, &x.player, &x.name, false, Color32::BLACK, face);
                }
                let name = if x.name.chars().count() > 14 { format!("{}…", x.name.chars().take(13).collect::<String>()) } else { x.name.clone() };
                let nx = face_c.x + fr + 9.0;
                let named = p.text(pos2(nx, r.center().y - if low { 0.0 } else { f * 0.55 }), Align2::LEFT_CENTER, &name, theme::bold_font(f), if me { col::GOLD2 } else { col::TEXT });
                // What they have down, or how the spin went for them.
                let called = shown.zip(since).is_some_and(|(_, t)| t >= rt::RESULT_S);
                let (line, lc) = if called && rlroom::total(&x.last_chips) > 0 {
                    let w = rlroom::total(&x.last_chips);
                    if x.paid > w { (format!("won {}", chips_text(x.paid - w)), col::GOLD2) } else if x.paid > 0 { (format!("{} back", chips_text(x.paid)), col::MUTED) } else { (format!("lost {}", chips_text(w)), Color32::from_white_alpha(120)) }
                } else if shown.is_some() && !called && rlroom::total(&x.last_chips) > 0 {
                    (format!("{} riding", chips_text(rlroom::total(&x.last_chips))), col::MUTED)
                } else if rlroom::total(&x.chips) > 0 {
                    (format!("{} on {} place{}", chips_text(rlroom::total(&x.chips)), x.chips.len(), if x.chips.len() == 1 { "" } else { "s" }), col::MUTED)
                } else if x.bot {
                    ("thinking…".to_string(), Color32::from_white_alpha(110))
                } else {
                    ("no chips down".to_string(), Color32::from_white_alpha(110))
                };
                if !low {
                    p.text(pos2(nx, r.center().y + f * 0.62), Align2::LEFT_CENTER, &line, theme::font(f * 0.88), lc);
                }
                let mut right = r.right() - 10.0;
                if x.ready && v.stage == RlStage::Betting {
                    let g = if low { p.layout_no_wrap("✓".into(), theme::bold_font(f), col::WIN) } else { p.layout_no_wrap("READY".into(), theme::bold_font(f * 0.72), col::WIN) };
                    right -= g.size().x;
                    p.galley(pos2(right, r.center().y - g.size().y / 2.0), g, col::WIN);
                    right -= 8.0;
                }
                if x.bot {
                    let tag = Rect::from_min_size(pos2(right - f * 2.3, r.center().y - f * 0.6), vec2(f * 2.3, f * 1.2));
                    p.rect_filled(tag, theme::r(5), Color32::from_rgb(0x3d, 0x5f, 0xc4));
                    p.text(tag.center(), Align2::CENTER_CENTER, "BOT", theme::bold_font(f * 0.68), Color32::WHITE);
                    right = tag.left() - 6.0;
                    let resp = ui.interact(r, ui.id().with(("rl-bot", i)), Sense::click()).on_hover_text(format!("{}: a bot that bets {}. It plays with the house's chips.", x.name, x.style));
                    super::menus::right_click(&resp, |ui| {
                        if super::menus::row(ui, crate::icons::leave, &format!("Ask {} to leave", x.name)).clicked() {
                            self.engine.poker(&s.key, ToServer::RlBot { table: v.id, seat: i, add: false });
                            ui.close();
                        }
                    });
                }
                if low {
                    // (What there's room for of it: all of it, or the chips alone. Whole, or not at all.)
                    let short = line.split(" on ").next().unwrap_or_default().to_string();
                    let ways = [line, short].map(|l| p.layout_no_wrap(l, theme::font(f * 0.92), lc));
                    if let Some(g) = ways.into_iter().find(|g| named.right() + 7.0 + g.size().x <= right) {
                        p.galley(pos2(named.right() + 7.0, r.center().y - g.size().y / 2.0), g, lc);
                    }
                }
            }
            None => {
                let sitting = v.my_seat.is_some();
                let h = (r.height() - 6.0).min(30.0);
                // (Where there's room for it beside what's to be pressed.)
                let open = p.layout_no_wrap("Open seat".into(), theme::font(f * 0.95), Color32::from_white_alpha(150));
                if mark.right() + 14.0 + open.size().x + 8.0 < r.right() - 86.0 - if sitting { 0.0 } else { 72.0 } {
                    p.galley(pos2(mark.right() + 14.0, r.center().y - open.size().y / 2.0), open, Color32::WHITE);
                }
                let br = Rect::from_min_size(pos2(r.right() - 10.0 - 76.0, r.center().y - h / 2.0), vec2(76.0, h));
                let bresp = super::look::seat_button(ui, br, ("rl-addbot", i), true);
                if bresp.on_hover_text("Seat a bot here: each bets its own way, with the house's chips").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.engine.poker(&s.key, ToServer::RlBot { table: v.id, seat: i, add: true });
                }
                if !sitting {
                    let sr = Rect::from_min_size(pos2(br.left() - 8.0 - 64.0, br.top()), vec2(64.0, h));
                    let resp = super::look::seat_button(ui, sr, ("rl-sit", i), false);
                    if resp.on_hover_text("Sit here").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.poker.casino.rlt.desired = None;
                        self.engine.poker(&s.key, ToServer::RlSit { table: v.id, seat: i });
                    }
                }
            }
        }
    }

    /// My chips to the table (shown at once, the table's own once it has them).
    fn rl_send(&mut self, s: &ServerView, v: &RlView, mut chips: Vec<Chip>, ready: bool) {
        // Each place brought into what this table takes first.
        if rlroom::fit(&mut chips, v.min_bet, v.max_bet) {
            self.casino_says(news::of_fitted(v.min_bet, v.max_bet, " a place"));
        }
        self.poker.casino.rlt.desired = Some((v.spin_no, chips.clone()));
        self.poker.casino.sound_in(0.0, Cue::Chips, 0.0, 0.45);
        self.engine.rl_bets(&s.key, v.id, Coming { no: v.spin_no, print: v.commit }, chips, ready);
    }

    /// The controls along the bottom: the rack, Rebet or Clear, Double, Spin (I'm ready), and
    /// the clock; or, watching, a seat to sit in.
    ///
    /// `settling` till the last spin's chips are off the layout, `going` while its ball still goes round.
    fn rl_controls(&mut self, ui: &mut egui::Ui, s: &ServerView, live: &pyr_engine::poker::SharedLive<RlView>, bar: Rect, settling: bool, going: bool) {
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
                    Some(_) => format!("{}: {} to {} a place. Sit in an open seat to play.", v.name, chips_text(v.min_bet), chips_text(v.max_bet)),
                    None => format!("{} is full: watch, or try another table.", v.name),
                },
                col::MUTED,
            );
            if let Some(seat) = free {
                let r = Rect::from_min_size(pos2(bar.right() - 176.0, bar.center().y - 24.0), vec2(160.0, 48.0));
                if button(ui, r, "sit", "Sit down", None, col::GOLD, true) {
                    self.poker.casino.rlt.desired = None;
                    self.engine.poker(&s.key, ToServer::RlSit { table: v.id, seat: seat as u8 });
                }
            }
            return;
        };
        let mine = v.seats.get(me as usize).cloned().flatten();
        let on = self.poker.casino.rlt.desired.clone().filter(|(c, _)| *c == v.spin_no).map(|(_, b)| b).or_else(|| mine.as_ref().map(|x| x.chips.clone())).unwrap_or_default();
        let total = rlroom::total(&on);
        let ready = mine.as_ref().is_some_and(|x| x.ready);
        // Stand up, at the far right always.
        let up = Rect::from_min_size(pos2(bar.right() - 126.0, bar.center().y - 22.0), vec2(112.0, 44.0));
        if button(ui, up, "stand", "Stand up", None, Color32::from_white_alpha(30), true) {
            self.engine.poker(&s.key, ToServer::RlLeave { table: v.id });
            self.poker.casino.rlt.desired = None;
            return;
        }
        let mut x = up.left() - 12.0;
        let mut place = |w: f32| {
            let r = Rect::from_min_size(pos2(x - w, bar.center().y - 24.0), vec2(w, 48.0));
            x -= w + 10.0;
            r
        };
        let em = place(56.0);
        if let Some(e) = super::emotes::button(ui, em, "rl-emotes", &mut self.poker.casino.emote_last) {
            self.engine.poker(&s.key, ToServer::GameEmote { game: TableGame::Roulette, table: v.id, emote: e });
        }
        let chips = chips_now(s);
        let open = !settling && !ready;
        use super::keys::Move;
        let key = |mv| super::keys::pressed(ui.ctx(), mv);
        let (enter, double_key, rebet_key, clear_key) = (key(Move::RlSpin), key(Move::RlDouble), key(Move::RlRebet), key(Move::RlClear));
        // (" · Space": the spin's key, as it is now.)
        let spin_key = super::keys::first_key(Move::RlSpin).map(|k| format!(" · {k}")).unwrap_or_default();
        let (label, sub) = match v.stage {
            RlStage::Betting if ready => ("Ready".to_string(), Some(format!("ball in {secs}s"))),
            RlStage::Betting => (format!("Spin  ({})", chips_text(total)), Some(format!("{secs}s to bet{spin_key}"))),
            RlStage::Shown => ("Spin".to_string(), Some(if going { "the ball's going".to_string() } else { "next spin".to_string() })),
            RlStage::Waiting => ("Spin".to_string(), Some("starts the spin".to_string())),
        };
        let r = place(180.0);
        let can_spin = total > 0 && !ready && v.stage != RlStage::Shown;
        if button(ui, r, "spin", &label, sub, col::GOLD, can_spin) || (can_spin && enter) {
            self.rl_send(s, v, on.clone(), true);
        }
        let r = place(96.0);
        let doubled: Vec<Chip> = on.iter().map(|c| Chip { spot: c.spot, chips: (c.chips * 2).min(pyr_poker::rlroom::spot_most(v.max_bet, &c.spot)) }).collect();
        let more = rlroom::total(&doubled).saturating_sub(total);
        let can_double = open && total > 0 && more > 0 && more <= chips;
        if button(ui, r, "double", "Double", None, Color32::from_white_alpha(30), can_double) || (double_key && can_double) {
            self.rl_send(s, v, doubled, false);
        }
        let r = place(112.0);
        let rebet = self.poker.casino.rlt.rebet.clone();
        let can_rebet = total == 0 && rlroom::total(&rebet) > 0 && rlroom::total(&rebet) <= chips && open;
        if total > 0 {
            if button(ui, r, "clear", "Clear", None, Color32::from_white_alpha(30), open) || (clear_key && open) {
                self.rl_send(s, v, Vec::new(), false);
            }
        } else if button(ui, r, "rebet", "Rebet", Some(chips_text(rlroom::total(&rebet))), Color32::from_white_alpha(30), can_rebet) || (rebet_key && can_rebet) {
            self.rl_send(s, v, rebet, false);
        }
        let color = if total > chips + mine.as_ref().map(|x| rlroom::total(&x.chips)).unwrap_or(0) { col::LOSE } else { col::GOLD2 };
        let chips_from_to = super::table_chips(v.min_bet, v.max_bet);
        // (What's riding on the ball, while it goes: it said "Bets 0", with 150 on the layout.)
        let bets = if going { mine.as_ref().map_or(0, |x| rlroom::total(&x.last_chips)) } else { total };
        self.rack_and_bet_from(ui, bar, x, chips_from_to, format!("Bets {}", chips_text(bets)), color);
        let hint = if settling {
            if going { "The ball's going round".to_string() } else { String::new() }
        } else if total == 0 {
            format!("Pick a chip, then click the layout: a number, a line between two, a corner, a row's end, or the outside bets ({} to {} a place)", chips_text(v.min_bet), chips_text(v.max_bet))
        } else {
            String::new()
        };
        if !hint.is_empty() {
            super::look::hint(&p, bar, &hint);
        }
        // How long's left to bet: a line along the top of the controls.
        if v.stage == RlStage::Betting {
            let frac = (left as f32 / BET_MS as f32).clamp(0.0, 1.0);
            let line = Rect::from_min_size(bar.left_top() + vec2(18.0, 0.0), vec2((bar.width() - 36.0) * frac, 3.0));
            p.rect_filled(line, theme::r(2), if frac > 0.3 { col::GOLD } else { col::LOSE });
        }
        // My chips are on the table now (or it said no, or the spin's gone by): the table's own
        // show from here.
        if let Some((spin, d)) = &self.poker.casino.rlt.desired
            && (*spin != v.spin_no || mine.as_ref().is_some_and(|x| x.chips == *d) || s.poker.error.is_some())
        {
            self.poker.casino.rlt.desired = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (Dec 29, a small window: "Monte Carlo  ·  10 to 1,000 a place  ·  single zero" was under nine points high.) On every page roulette is given, what's said beside
    /// the wheel can be read, is whole, and is clear of the seats and of each other, whatever's called and however many have been.
    #[test]
    fn whats_beside_the_wheel_can_be_read() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let least = super::super::size::least_page(pyr_poker::casino::Game::Roulette);
        for size in [least, vec2(least.x, 726.0), vec2(968.0, 708.0), vec2(1000.0, 900.0), vec2(1140.0, 880.0), vec2(1290.0, 920.0), vec2(1616.0, 1022.0), vec2(2240.0, 1330.0)] {
            let page = Rect::from_min_size(pos2(310.0, 92.0), size);
            let it = set_out(page);
            assert!(it.wheel.1 > 160.0 && it.side.width() > 190.0 && it.side.right() < it.seats.left() && it.side.bottom() <= Board::new(it.lay).felt.top() - 29.0, "{size:?}: {:?}", it.side);
            assert!(it.cloth.contains_rect(it.seats) && it.bar.top() > it.cloth.bottom() && it.side.left() > it.wheel.0.x + it.wheel.1 / 2.0, "{size:?}");
            for called in [None, Some(0u8), Some(8), Some(17), Some(20), Some(36)] {
                for many in [0usize, 4, 7, 24] {
                    let hist: Vec<u8> = (0..many).map(|i| ((i * 17 + 20) % 37) as u8).collect();
                    for (name, min, max, going_on) in [("Monte Carlo", 10, 1_000, "Place your bets"), ("High Rollers", 10_000, 10_000_000, "No more bets…"), ("Blue's table", 500, 100_000, "Sit down to play")] {
                        let out = ctx.run(Default::default(), |ctx| beside_the_wheel(&ctx.debug_painter(), it.side, called, going_on, &takes(name, min, max), &hist));
                        let what = format!("{size:?}, {called:?}, {many}, {name}");
                        let words: Vec<(String, Rect, f32)> = out
                            .shapes
                            .iter()
                            .filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect(), t.galley.job.sections[0].format.font_id.size)) } else { None })
                            .filter(|w| !w.0.is_empty())
                            .collect();
                        assert!(words.len() >= 2, "{what}: {words:?}");
                        for (i, (text, at, high)) in words.iter().enumerate() {
                            assert!(it.side.expand2(vec2(2.0, 0.0)).contains_rect(*at), "{what}: {text:?} at {at:?} isn't in {:?}", it.side);
                            assert!(*high >= if text.parse::<u8>().is_ok() { 11.4 } else { 14.0 } && !text.contains('…') | (text == going_on), "{what}: {text:?} is {high} high");
                            for (other, there, _) in &words[i + 1..] {
                                // (What glows is there more than once, in the same place.)
                                assert!(other == text || !at.shrink(0.5).intersects(*there), "{what}: {text:?} {at:?} and {other:?} {there:?}");
                            }
                        }
                    }
                }
            }
        }
    }
}
