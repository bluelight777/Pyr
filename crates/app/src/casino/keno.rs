//! Keno at the app: eighty numbers to pick from (up to ten), twenty balls coming out one by
//! one, the catches lit, and the paytable for however many you picked.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::casino::keno::{self as kn, MAX_PICKS, PAYS};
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
    pub turbo: bool,
    /// Playing by itself: how many rounds, or until stopped (see `auto`).
    pub auto: super::auto::Auto,
    next_at: Option<Instant>,
    seed: u64,
}

impl Default for KenoUi {
    fn default() -> Self {
        KenoUi { picks: Vec::new(), chips: 10, show: None, turbo: false, auto: Default::default(), next_at: None, seed: 0x9e37_79b9 }
    }
}

/// A win's count up to its total (0.13.7).
const WIN_COUNT_S: f32 = 1.05;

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
        for (i, n) in o.drawn.iter().enumerate() {
            let hit = o.picks.contains(n);
            self.poker.casino.sound_in(i as f32 * gap, if hit { Cue::Coin } else { Cue::KenoBall }, 0.0, if hit { 0.8 } else { 0.4 });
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
        // The board: 8 rows of 10.
        let board_w = (area.width() * 0.62).min((area.height() - 190.0) * 1.25);
        let cell = board_w / 10.0;
        let board = Rect::from_min_size(pos2(area.left() + 30.0, area.top() + 24.0), vec2(board_w, cell * 8.0));
        // (The machine the balls come from is in the middle of what's beside the board. It was half behind it.)
        let middle = ((board.right() + 12.0 + area.right()) / 2.0 - area.left()) / area.width();
        super::sharp::draw(&p, "back-keno", (0, 1), area, (beside(area, middle), 0.45), 0.0, Color32::WHITE);
        let gap = self.poker.casino.keno.gap();
        let show = self.poker.casino.keno.show.clone();
        let k = show.as_ref().map(|(_, at, _)| (now - *at).as_secs_f32()).unwrap_or(99.0);
        let (drawn, hits_all): (Vec<u8>, Vec<u8>) = match &show {
            Some((r, _, _)) => match &r.outcome {
                Outcome::Keno(o) => {
                    let n = ((k / gap) as usize + 1).min(o.drawn.len());
                    (o.drawn[..n].to_vec(), o.hits.clone())
                }
                _ => (vec![], vec![]),
            },
            None => (vec![], vec![]),
        };
        let done = show.as_ref().is_none_or(|(r, _, _)| matches!(&r.outcome, Outcome::Keno(o) if k >= o.drawn.len() as f32 * gap + 0.2));
        look::shadow(&p, board.expand(12.0), 18.0, 0.7);
        look::fill(&p, board.expand(12.0), 18.0, 1, |_, y| super::mix(look::TOP, look::FOOT, y).gamma_multiply(0.93));
        look::gold_rim(&p, board.expand(12.0), 18.0, 1.5, 0.1);
        let picks = self.poker.casino.keno.picks.clone();
        let busy = self.poker.casino.busy() || !done;
        for n in 1..=80u8 {
            let i = (n - 1) as usize;
            let r = Rect::from_min_size(pos2(board.left() + (i % 10) as f32 * cell, board.top() + (i / 10) as f32 * cell), vec2(cell, cell)).shrink(3.0);
            let resp = ui.interact(r, ui.id().with(("keno", n)), Sense::click());
            let picked = picks.contains(&n);
            let is_drawn = drawn.contains(&n);
            let hit = picked && is_drawn;
            // (Mine glow like coals; one that's caught is gold; the rest are the board's own.)
            let (top, foot, edge) = if hit {
                (Color32::from_rgb(255, 232, 170), Color32::from_rgb(214, 144, 40), col::GOLD2)
            } else if picked {
                (Color32::from_rgb(226, 112, 42), Color32::from_rgb(150, 52, 14), Color32::from_rgb(255, 190, 110))
            } else if resp.hovered() && !busy {
                (Color32::from_rgb(92, 66, 46), Color32::from_rgb(62, 42, 32), col::GOLD)
            } else {
                (Color32::from_rgb(52, 36, 31), Color32::from_rgb(34, 23, 21), col::GOLD_DARK.gamma_multiply(0.55))
            };
            look::fill(&p, r, 9.0, 1, |_, y| super::mix(top, foot, y));
            p.rect_stroke(r, theme::r(9), Stroke::new(1.0f32, edge), StrokeKind::Inside);
            if is_drawn && !hit {
                art::ball(&p, r.center(), r.width() * 0.40, n, false);
            } else {
                p.text(r.center(), Align2::CENTER_CENTER, n.to_string(), theme::bold_font(cell * 0.36), if hit { look::INK } else { Color32::WHITE });
            }
            if hit {
                p.rect_stroke(r, theme::r(10), Stroke::new(2.0 + (k * 6.0).sin().abs() * 2.0, col::GOLD2), StrokeKind::Outside);
            }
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
        // The balls out so far, in a row under the board.
        let step = ((board.width() - 8.0) / 20.0).min(36.0);
        for (i, n) in drawn.iter().enumerate() {
            let hit = picks.contains(n);
            let at = pos2(board.left() + step / 2.0 + i as f32 * step, board.bottom() + 36.0);
            art::ball(&p, at, step * 0.44, *n, hit);
        }
        // The paytable for this many picks.
        // (As high as what's in it, along the board's foot: the machine the balls come from is over it.)
        let np = picks.len();
        let pays = if np == 0 { 0 } else { PAYS[np - 1].iter().take(np + 1).filter(|m| **m > 0).count() };
        let (from, to) = (board.right() + 34.0, area.right() - 24.0);
        // (How to play, as tall as it comes to: on a narrow page its last line was under the panel.)
        let how = (np == 0).then(|| {
            let words = "Click numbers on the board, or Quick pick. Twenty balls come out; the more of yours they catch, the more you win.\n\nPick 1 and catch it: 3.8 times your bet.\nPick 5 and catch all five: 800 times.\nPick 10 and catch all ten: 100,000 times.";
            let lay = |size: f32| p.layout(words.to_string(), theme::font(size), col::TEXT, to - from - 36.0);
            let g = lay(16.0);
            if g.size().y + 66.0 > board.height() + 24.0 { lay(14.5) } else { g }
        });
        let high = how.as_ref().map_or(60.0 + 34.0 * pays as f32 + if show.is_some() { 104.0 } else { 8.0 }, |g| g.size().y + 66.0);
        // (Down to the controls, so the machine's globe is over it.)
        let foot = (area.bottom() - 84.0 - 16.0).max(board.bottom() + 12.0);
        let side = Rect::from_min_max(pos2(from, (foot - high).max(board.top() - 12.0)), pos2(to, foot));
        look::shadow(&p, side, 16.0, 0.7);
        look::fill(&p, side, 16.0, 1, |_, y| super::mix(look::TOP, look::FOOT, y).gamma_multiply(0.95));
        look::gold_rim(&p, side, 16.0, 1.5, 0.1);
        p.text(side.left_top() + vec2(18.0, 20.0), Align2::LEFT_CENTER, if np == 0 { "PICK 1 TO 10 NUMBERS".to_string() } else { format!("{np} PICKED · WHAT CATCHES PAY") }, theme::display_font("bebas", 21.0), col::GOLD2);
        if let Some(how) = how {
            p.galley(side.left_top() + vec2(18.0, 44.0), how, col::TEXT);
        }
        if np > 0 {
            let caught_now = drawn.iter().filter(|d| picks.contains(d)).count();
            let chips = self.poker.casino.keno.chips;
            let (size, short, over) = prizes(side.width() - 48.0, chips, np, |words, size| p.layout_no_wrap(words.to_string(), theme::bold_font(size), Color32::WHITE).size().x);
            let mut y = side.top() + 52.0;
            for caught in (0..=np).rev() {
                let m = PAYS[np - 1][caught];
                if m == 0 {
                    continue;
                }
                let on = done && caught == hits_all.len() && show.is_some();
                let r = Rect::from_min_size(pos2(side.left() + 12.0, y - 14.0), vec2(side.width() - 24.0, 30.0));
                if on || caught == caught_now && !done {
                    p.rect_filled(r, theme::r(8), col::GOLD.gamma_multiply(if on { 0.5 } else { 0.18 }));
                }
                p.text(pos2(side.left() + 24.0, y), Align2::LEFT_CENTER, format!("Catch {caught}"), theme::bold_font(size), Color32::WHITE);
                p.text(pos2(side.right() - 24.0 - over, y), Align2::RIGHT_CENTER, times(m), theme::bold_font(size), col::GOLD2);
                p.text(pos2(side.right() - 24.0, y), Align2::RIGHT_CENTER, prize(chips, np, caught, short), theme::bold_font(size), col::GOLD2);
                y += 34.0;
            }
        }
        // The result.
        if done
            && let Some((r, _, settled)) = &show
            && let Outcome::Keno(o) = &r.outcome
        {
            let line = format!("Caught {} of {}", o.hits.len(), o.picks.len());
            glow_text(&p, pos2(side.center().x, side.bottom() - 62.0), Align2::CENTER_CENTER, &line, theme::bold_font(30.0), Color32::WHITE, Color32::from_black_alpha(140));
            // (A win counts up to its total, 0.13.7: about a second, slowing to it, as 0.13.28's.)
            let since = k - (o.drawn.len() as f32 * gap + 0.2);
            let counted = (o.paid as f64 * super::ease_out((since / WIN_COUNT_S).clamp(0.0, 1.0)) as f64).round() as u64;
            // (A win's words bigger than a loss's, as 0.13.28's: 26 to 21.)
            // (As big as all of it has room for: what it counts up to, not what it's got to.)
            let all = p.layout_no_wrap(format!("You won {}", chips_text(o.paid)), theme::bold_font(26.0), col::WIN).size().x;
            let size = if o.paid > 0 { 26.0 * ((side.width() - 24.0) / all).min(1.0) } else { 21.0 };
            p.text(pos2(side.center().x, side.bottom() - 26.0), Align2::CENTER_CENTER, if o.paid > 0 { format!("You won {}", chips_text(counted)) } else { "No win this time".into() }, theme::bold_font(size), if o.paid > 0 { col::WIN } else { col::MUTED });
            if !*settled {
                // Called out over the board too, the size a stream's viewers can read (the amount
                // counts up beside it, so: a win, as 0.13.28 says it).
                let (title, color) = if o.paid > 0 { (format!("{} OF {} · A WIN", o.hits.len(), o.picks.len()), col::GOLD2) } else { (format!("{} OF {}", o.hits.len(), o.picks.len()), col::TEXT) };
                self.poker.casino.announce(title, if o.paid > 0 { String::new() } else { "No win this time".to_string() }, color, (0.32, 0.42), 0.1);
                let ui_s = &mut self.poker.casino.keno;
                if let Some(sh) = ui_s.show.as_mut() {
                    sh.2 = true;
                }
                // (A big win, 50 times the bet and more, stops it when that's set. Playing by
                // itself, a win stays up a moment before the next draw, 0.13.7: 0.13.28's waits,
                // filmed, turbo or not, from the result.)
                if ui_s.auto.spun(o.paid >= o.chips * 50) {
                    let wait = if o.paid > 0 { 2650 } else if ui_s.turbo { 400 } else { 750 };
                    ui_s.next_at = Some(now + Duration::from_millis(wait));
                }
                self.poker.casino.paid_sound(o.paid, o.chips, 0.0);
                self.poker.casino.settle_balance();
                self.poker.casino.celebrate(o.paid, o.chips, false, 0.0);
            }
        }
        if self.poker.casino.keno.auto.on() && self.poker.casino.keno.next_at.is_some_and(|t| now >= t) {
            self.poker.casino.keno.next_at = None;
            self.keno_play(s);
        }
        // The controls.
        let cb = Rect::from_min_max(pos2(area.left() + 20.0, area.bottom() - 84.0), pos2(area.right() - 20.0, area.bottom() - 14.0));
        look::tray(&p, cb);
        let bet = self.poker.casino.keno.chips;
        let picked = self.poker.casino.chip;
        let auto = self.poker.casino.keno.auto;
        let mut x = cb.right() - 16.0;
        // (Nine buttons, 882 wide with what's between them: narrower where there isn't that. The first two were off the page.)
        let squeeze = ((cb.width() - 32.0 - 90.0) / 792.0).min(1.0);
        let mut button_resp = |ui: &mut egui::Ui, text: &str, w: f32, primary: bool, enabled: bool| -> egui::Response {
            let w = (w * squeeze).floor();
            let r = Rect::from_min_size(pos2(x - w, cb.center().y - 22.0), vec2(w, 44.0));
            x -= w + 10.0;
            let resp = ui.interact(r, ui.id().with(("kn", text)), Sense::click());
            look::face_of(ui.painter(), &resp, r, text, primary, enabled);
            resp
        };
        let space = super::keys::pressed(ui.ctx(), super::keys::Move::KenoPlay);
        let ok = !picks.is_empty() && bet > 0 && bet <= super::chips_now(s) && !busy;
        macro_rules! button {
            ($ui:expr, $t:expr, $w:expr, $p:expr, $e:expr) => {{
                let en = $e;
                button_resp($ui, $t, $w, $p, en).clicked() && en
            }};
        }
        if auto.on() {
            if button!(ui, &format!("Stop ({})", auto.left_text()), 130.0, true, true) {
                self.poker.casino.keno.auto.stop();
            }
        } else if button!(ui, &super::keys::with_key("Play", super::keys::Move::KenoPlay), 130.0, true, ok) || (space && ok) {
            self.keno_play(s);
        }
        // Playing by itself: 10 to 1,000 rounds, or until it's stopped (its menu).
        let resp = button_resp(ui, "Auto ⌄", 96.0, false, !auto.on() && ok);
        if !auto.on() && ok && let Some(n) = super::auto::menu(&resp, &mut self.poker.casino.keno.auto) {
            self.poker.casino.keno.auto.left = n;
            self.poker.casino.keno.next_at = Some(now);
        }
        let turbo = self.poker.casino.keno.turbo;
        if button!(ui, if turbo { "Turbo on" } else { "Turbo" }, 96.0, false, true) {
            self.poker.casino.keno.turbo = !turbo;
        }
        if button!(ui, "Quick pick", 110.0, false, !busy) {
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
        if button!(ui, "Clear", 80.0, false, !busy && !picks.is_empty()) {
            self.poker.casino.keno.picks.clear();
            self.poker.casino.keno.show = None;
        }
        // Twice the bet, a chip more, a chip less, half (0.13.4), to the most a draw takes: 100,000
        // where the house takes it (0.13.2), the 25K chip the biggest on the rack (0.13.6).
        let big = s.has(pyr_proto::control::CASINO_100K_FEATURE);
        let (most, top_chip) = if big { (100_000, 25_000) } else { (1_000, 500) };
        if button!(ui, "2×", 56.0, false, !busy) {
            self.poker.casino.keno.chips = (bet * 2).clamp(1, most);
        }
        if button!(ui, &format!("+{}", chips_text(picked.min(most))), 86.0, false, !busy) {
            self.poker.casino.keno.chips = (bet + picked).min(most);
        }
        if button!(ui, &format!("−{}", chips_text(picked.min(most))), 86.0, false, !busy) {
            self.poker.casino.keno.chips = bet.saturating_sub(picked).max(1);
        }
        if button!(ui, "½", 52.0, false, !busy) {
            self.poker.casino.keno.chips = (bet / 2).max(1);
        }
        // The bet (right-click it for the least).
        let color = if bet > super::chips_now(s) { col::LOSE } else { col::GOLD2 };
        let br = self.rack_and_bet(ui, cb, x, top_chip, format!("Bet {}", chips_text(bet)), color);
        let bresp = ui.interact(br.expand2(vec2(6.0, 4.0)), ui.id().with("kn-bet"), Sense::click());
        if bresp.on_hover_text("Right-click: back to 1").secondary_clicked() && !busy {
            self.poker.casino.keno.chips = 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            let least = super::super::size::room_for(Some(pyr_poker::casino::Game::Keno)).x * 0.38 - 88.0 - 48.0;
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
