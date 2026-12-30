//! Dice at the app: a slider from 0 to 100 to pick the chance (under or over), the
//! multiplier it pays, and the roll racing to its number.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::casino::dice::{self as dc, MAX_CHANCE, MIN_CHANCE};
use pyr_poker::casino::{Bet, Outcome};
use pyr_poker::net::RoundView;

use super::split::Soon;
use super::{col, look, times, vgrad};
use crate::app::PyrApp;
use crate::poker::cards::chips_text;
use crate::theme;

const ROLL_SECS: f32 = 0.7;
/// The controls, from the page's foot up.
const CONTROLS: f32 = 84.0;
/// How big the roll is.
const ROLL: f32 = 104.0;
/// How high a past roll's tag is, and the four boxes along the panel's foot.
const TAG: f32 = 30.0;
const BOX: f32 = 72.0;

/// Where a page's things are, all of them on the one panel: the roll, what's said under it, the groove it's rolled along, the last rolls, and the four boxes.
struct Fit {
    panel: Rect,
    roll: Pos2,
    words: Pos2,
    bar: Rect,
    /// The middle of the last rolls' row, and the top of the boxes.
    past: f32,
    boxes: f32,
}

impl Fit {
    /// (The last rolls were under the panel, on the big red die of the picture. On a small page the panel's as high as it needs to be for all that's on it, and on
    /// a bigger one as much of the dice in the picture is seen under it as there was.)
    fn new(area: Rect) -> Fit {
        let high = (0.62 * area.height()).min(560.0).max((area.height() - CONTROLS - 36.0).min(430.0));
        let top = area.top() + (0.345 * area.height() - high / 2.0).max(18.0);
        let wide = (area.width() - 80.0).min(1020.0);
        let panel = Rect::from_min_size(pos2(area.center().x - wide / 2.0, top), vec2(wide, high));
        let roll = pos2(panel.center().x, top + 0.21 * high);
        let bar = Rect::from_center_size(pos2(panel.center().x, top + 0.54 * high), vec2(wide - 110.0, 26.0));
        let boxes = panel.bottom() - 24.0 - BOX;
        // (From under the groove's numbers.)
        Fit { panel, roll, words: roll + vec2(0.0, (0.136 * high).clamp(62.0, 76.0)), bar, past: (bar.bottom() + 32.0 + boxes) / 2.0, boxes }
    }
}

pub struct DiceUi {
    pub chips: u64,
    pub chance: u16,
    pub over: bool,
    show: Option<(RoundView, Instant, bool)>,
    pub history: Vec<(u16, bool)>,
    /// Rolling by itself: rolls left (or until stopped), and whether a big win stops it.
    pub auto: super::auto::Auto,
    next_at: Option<Instant>,
}

impl Default for DiceUi {
    fn default() -> Self {
        DiceUi { chips: 10, chance: 5_000, over: false, show: None, history: Vec::new(), auto: Default::default(), next_at: None }
    }
}

impl PyrApp {
    pub(super) fn dice_round(&mut self, r: &RoundView) {
        let Outcome::Dice(_) = &r.outcome else { return };
        self.poker.casino.dice.show = Some((r.clone(), Instant::now(), false));
        self.poker.casino.sound_in(0.0, Cue::DiceRoll, 0.0, 0.5);
    }

    pub(super) fn dice_roll(&mut self, s: &ServerView) {
        let ui = &self.poker.casino.dice;
        if ui.chips == 0 || ui.chips > super::chips_now(s) || self.poker.casino.busy() {
            self.poker.casino.dice.auto.stop();
            return;
        }
        let Some(commit) = self.next_round(s) else { return self.play_soon(Soon::Dice) };
        let bet = Bet::Dice { chips: ui.chips, chance: ui.chance, over: ui.over };
        self.played_on(s, commit);
        self.poker.casino.pending = Some(Instant::now());
        self.poker.casino.end_celebration();
        self.engine.casino_play(&s.key, commit, bet);
    }

    pub(super) fn dice_page(&mut self, ui: &mut egui::Ui, s: &ServerView, area: Rect) {
        let now = Instant::now();
        let p = ui.painter().clone();
        vgrad(&p, area, Color32::from_rgb(0x16, 0x0a, 0x0a), Color32::from_rgb(0x08, 0x05, 0x06));
        super::sharp::draw(&p, "back-dice", (0, 1), area, (0.5, 0.62), 0.0, Color32::WHITE);
        // (Over the marble, so the dice on it can be seen.)
        let fit = Fit::new(area);
        let panel = fit.panel;
        look::shadow(&p, panel, 20.0, 0.7);
        look::fill(&p, panel, 20.0, 1, |_, y| super::mix(look::TOP, look::FOOT, y).gamma_multiply(0.86));
        look::gold_rim(&p, panel, 20.0, 1.5, 0.2);
        let (chance, over) = (self.poker.casino.dice.chance, self.poker.casino.dice.over);
        // The roll, big.
        let show = self.poker.casino.dice.show.clone();
        let k = show.as_ref().map(|(_, at, _)| (now - *at).as_secs_f32()).unwrap_or(99.0);
        let (shown, won) = match &show {
            Some((r, _, _)) => match &r.outcome {
                Outcome::Dice(o) => {
                    if k < ROLL_SECS {
                        let fake = ((k * 7919.0) as u32 % 10_000) as u16;
                        let u = super::ease_out(k / ROLL_SECS);
                        (((fake as f32) * (1.0 - u) + o.roll as f32 * u) as u16, None)
                    } else {
                        (o.roll, Some(o.won))
                    }
                }
                _ => (0, None),
            },
            None => (5_000, None),
        };
        let (color, metal) = match won {
            Some(true) => (col::WIN, &look::GOLD),
            Some(false) => (col::LOSE, &look::ASH),
            None => (col::GOLD2, &look::PEARL),
        };
        look::metal(&p, fit.roll, Align2::CENTER_CENTER, &dc::show(shown), theme::display_font("anton", ROLL), metal, if won == Some(true) { 1.0 } else { 0.0 }, None);
        // What it came to, or what wins. (After a roll that didn't win it said so, and never what would.)
        let to_beat = dc::show(if over { 10_000 - chance } else { chance });
        let (words, size, ink) = match (won, &show) {
            (Some(true), Some((r, _, _))) => (format!("You won {}", chips_text(r.outcome.paid())), 26.0, col::WIN),
            (Some(false), _) => (format!("{} {to_beat} wins", if over { "Over" } else { "Under" }), 19.0, col::TEXT),
            _ => (format!("Roll {} {to_beat} to win", if over { "over" } else { "under" }), 19.0, col::TEXT),
        };
        p.text(fit.words, Align2::CENTER_CENTER, words, theme::bold_font(size), ink);
        // Settle once the roll's shown.
        if k >= ROLL_SECS
            && let Some((r, _, settled)) = &show
            && !*settled
            && let Outcome::Dice(o) = &r.outcome
        {
            let ui_s = &mut self.poker.casino.dice;
            ui_s.history.insert(0, (o.roll, o.won));
            ui_s.history.truncate(24);
            if let Some(sh) = ui_s.show.as_mut() {
                sh.2 = true;
            }
            // (A big win: ten times the bet or more. Rolling by itself, a win stays up a moment
            // to be seen, a big one longer, 0.13.6: 0.13.28's waits, filmed, from the result.)
            let big = o.paid >= o.chips * 10;
            if ui_s.auto.spun(big) {
                let wait = if big { 2600 } else if o.won { 1550 } else { 350 };
                ui_s.next_at = Some(now + Duration::from_millis(wait));
            }
            if o.won {
                self.poker.casino.sound_in(0.0, Cue::WinSmall, 0.0, 0.7);
            }
            self.poker.casino.settle_balance();
            self.poker.casino.celebrate(o.paid, o.chips, false, 0.0);
        }
        if self.poker.casino.dice.auto.on() && self.poker.casino.dice.next_at.is_some_and(|t| now >= t) {
            self.poker.casino.dice.next_at = None;
            self.dice_roll(s);
        }
        // The slider.
        let bar = fit.bar;
        let split = if over { 1.0 - chance as f32 / 10_000.0 } else { chance as f32 / 10_000.0 };
        let sx = bar.left() + bar.width() * split;
        // (Won and lost, enamelled, in one groove.)
        let (good, bad) = (Color32::from_rgb(0x1f, 0x9a, 0x5a), Color32::from_rgb(0xb0, 0x26, 0x30));
        look::fill(&p, bar.expand(5.0), 18.0, 1, |_, y| super::mix(Color32::from_rgb(8, 5, 6), Color32::from_rgb(34, 22, 20), y));
        look::gold_rim(&p, bar.expand(5.0), 18.0, 1.25, 0.1);
        look::fill(&p, bar, 13.0, 160, |x, y| {
            let c = if (x < split) != over { good } else { bad };
            super::mix(super::mix(c, Color32::WHITE, 0.30 * (1.0 - y)), Color32::BLACK, 0.28 * y)
        });
        for k in 0..=4 {
            let x = bar.left() + bar.width() * k as f32 / 4.0;
            p.text(pos2(x, bar.bottom() + 24.0), Align2::CENTER_CENTER, format!("{}", k * 25), theme::bold_font(15.0), col::MUTED);
        }
        let handle = Rect::from_center_size(pos2(sx, bar.center().y), vec2(32.0, 50.0));
        let resp = ui.interact(bar.expand2(vec2(0.0, 16.0)), ui.id().with("dice-slider"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        look::gold_face(&p, &resp, handle, 9.0);
        for dx in [-6.0, 0.0, 6.0] {
            p.line_segment([handle.center() + vec2(dx, -10.0), handle.center() + vec2(dx, 10.0)], Stroke::new(2.0f32, Color32::from_rgb(0x7a, 0x4a, 0x10)));
        }
        if (resp.dragged() || resp.clicked())
            && let Some(q) = resp.interact_pointer_pos()
        {
            let f = ((q.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
            let ch = if over { 1.0 - f } else { f };
            self.poker.casino.dice.chance = ((ch * 10_000.0) as u16).clamp(MIN_CHANCE, MAX_CHANCE) / 10 * 10;
        }
        // Where the last roll landed.
        if let Some((r, _, _)) = &show
            && let Outcome::Dice(_) = &r.outcome
        {
            let x = bar.left() + bar.width() * shown as f32 / 10_000.0;
            let tip = pos2(x, bar.top() - 8.0);
            p.add(Shape::convex_polygon(vec![tip, tip + vec2(-11.0, -18.0), tip + vec2(11.0, -18.0)], color, Stroke::new(1.5f32, Color32::BLACK)));
            let lr = Rect::from_center_size(tip - vec2(0.0, 32.0), vec2(78.0, 29.0));
            p.rect_filled(lr, theme::r(14), color);
            p.text(lr.center(), Align2::CENTER_CENTER, dc::show(shown), theme::bold_font(16.5), Color32::BLACK);
        }
        // Chance, multiplier, win.
        let mult = dc::multiplier_x100(chance);
        let bet = self.poker.casino.dice.chips;
        let fields = [
            ("WIN CHANCE", format!("{}.{:02}%", chance / 100, chance % 100)),
            ("PAYS", times(mult)),
            (if over { "ROLL OVER" } else { "ROLL UNDER" }, dc::show(if over { 10_000 - chance } else { chance })),
            ("WIN", chips_text(dc::payout(bet, chance))),
        ];
        let fw = (panel.width() - 56.0 + 12.0) / 4.0;
        for (i, (label, value)) in fields.iter().enumerate() {
            let r = Rect::from_min_size(pos2(panel.left() + 28.0 + i as f32 * fw, fit.boxes), vec2(fw - 12.0, BOX));
            let resp = ui.interact(r, ui.id().with(("dice-f", i)), Sense::click());
            let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), i == 2 && resp.hovered(), 0.12);
            look::fill(&p, r, 12.0, 1, |_, y| super::mix(super::mix(Color32::from_rgb(12, 7, 8), Color32::from_rgb(40, 26, 22), y), col::GOLD, 0.12 * hot));
            look::gold_rim(&p, r, 12.0, 1.0, 0.8 * hot);
            p.text(r.left_top() + vec2(16.0, 19.0), Align2::LEFT_CENTER, *label, theme::display_font("bebas", 18.0), col::MUTED);
            p.text(r.left_top() + vec2(16.0, 49.0), Align2::LEFT_CENTER, value, theme::bold_font(24.0), if i == 3 { col::GOLD2 } else { Color32::WHITE });
            if i == 2 {
                p.text(r.right_top() + vec2(-14.0, 19.0), Align2::RIGHT_CENTER, "↔ flip", theme::bold_font(14.0), if resp.hovered() { col::GOLD2 } else { col::TEXT });
                if resp.on_hover_text("Roll over instead (or under)").clicked() {
                    self.poker.casino.dice.over = !over;
                }
            }
        }
        // The last rolls, the newest first.
        let past = &self.poker.casino.dice.history;
        if !past.is_empty() {
            let name = p.text(pos2(panel.left() + 28.0, fit.past), Align2::LEFT_CENTER, "LAST ROLLS", theme::display_font("bebas", 18.0), col::MUTED);
            let mut x = name.right() + 14.0;
            for (roll, won) in past.iter().take(14) {
                let words = p.layout_no_wrap(dc::show(*roll), theme::bold_font(16.0), Color32::WHITE);
                let r = Rect::from_min_size(pos2(x, fit.past - TAG / 2.0), vec2(words.size().x + 24.0, TAG));
                if r.right() > panel.right() - 28.0 {
                    break;
                }
                let c = if *won { Color32::from_rgb(0x17, 0x5c, 0x38) } else { Color32::from_rgb(0x66, 0x1c, 0x22) };
                look::fill(&p, r, TAG / 2.0, 1, |_, y| super::mix(super::mix(c, Color32::WHITE, 0.14), super::mix(c, Color32::BLACK, 0.25), y));
                p.galley(r.center() - words.size() / 2.0, words, Color32::WHITE);
                x = r.right() + 8.0;
            }
        }
        // The controls.
        let cb = Rect::from_min_max(pos2(area.left() + 20.0, area.bottom() - 84.0), pos2(area.right() - 20.0, area.bottom() - 14.0));
        look::tray(&p, cb);
        // (A chip on the rack adds to the bet.)
        let picked = self.poker.casino.chip;
        let busy = self.poker.casino.busy() || k < ROLL_SECS;
        let mut x = cb.right() - 16.0;
        let mut button_resp = |ui: &mut egui::Ui, id: &str, text: &str, w: f32, primary: bool, enabled: bool| -> egui::Response {
            let r = Rect::from_min_size(pos2(x - w, cb.center().y - 22.0), vec2(w, 44.0));
            x -= w + 10.0;
            let resp = ui.interact(r, ui.id().with(("dc", id)), if enabled { Sense::click() } else { Sense::hover() });
            look::face_of(ui.painter(), &resp, r, text, primary, enabled);
            resp
        };
        let space = super::keys::pressed(ui.ctx(), super::keys::Move::DiceRoll);
        let auto = self.poker.casino.dice.auto;
        let ok = bet > 0 && bet <= super::chips_now(s) && !busy;
        if auto.on() {
            if button_resp(ui, "roll", &format!("Stop ({})", auto.left_text()), 130.0, true, true).clicked() {
                self.poker.casino.dice.auto.stop();
            }
        } else if button_resp(ui, "roll", &super::keys::with_key("Roll", super::keys::Move::DiceRoll), 130.0, true, ok).clicked() || (space && ok) {
            self.dice_roll(s);
        }
        // Rolling by itself: how many times, or until stopped (its menu).
        let resp = button_resp(ui, "auto", "Auto ⌄", 96.0, false, !auto.on() && ok);
        if let Some(n) = super::auto::menu(&resp, &mut self.poker.casino.dice.auto) {
            self.poker.casino.dice.auto.left = n;
            self.poker.casino.dice.next_at = Some(now);
        }
        let mut button = |ui: &mut egui::Ui, text: &str, w: f32, primary: bool, enabled: bool| -> bool { button_resp(ui, text, text, w, primary, enabled).clicked() };
        if button(ui, "2×", 56.0, false, !busy) {
            self.poker.casino.dice.chips = (bet * 2).clamp(1, 100_000);
        }
        if button(ui, &format!("+{}", chips_text(picked)), 90.0, false, !busy) {
            self.poker.casino.dice.chips = (bet + picked).min(100_000);
        }
        // (A chip less, 0.13.4.)
        if button(ui, &format!("−{}", chips_text(picked)), 90.0, false, !busy) {
            self.poker.casino.dice.chips = bet.saturating_sub(picked).max(1);
        }
        // (Half on the far side of them, as at Keno: it was between twice and a chip more.)
        if button(ui, "½", 56.0, false, !busy) {
            self.poker.casino.dice.chips = (bet / 2).max(1);
        }
        let color = if bet > super::chips_now(s) { col::LOSE } else { col::GOLD2 };
        // (The 100K chip where the house takes 100,000 a round, 0.13.6.)
        let top_chip = if s.has(pyr_proto::control::CASINO_100K_FEATURE) { 100_000 } else { 25_000 };
        self.rack_and_bet(ui, cb, x, top_chip, format!("Bet {}", chips_text(bet)), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (Dec 29) On every page Dice is given, the roll, what's said under it, the tag over the groove, the groove's numbers, the last rolls and the boxes each have their
    /// own room on the panel, and the panel ends over the controls.
    #[test]
    fn everything_has_its_own_room() {
        let least = super::super::size::room_for(Some(pyr_poker::casino::Game::Dice));
        for size in [least, vec2(860.0, 640.0), vec2(1032.0, 736.0), vec2(1290.0, 920.0), vec2(1000.0, 1000.0), vec2(1500.0, 700.0), vec2(2300.0, 1300.0)] {
            let page = Rect::from_min_size(pos2(310.0, 80.0), size);
            let fit = Fit::new(page);
            // (Its figures are 0.87 of its size high; a win's words are 26 high at the most, their letters 20.)
            let rows = [
                ("the roll", fit.roll.y - 0.435 * ROLL, fit.roll.y + 0.435 * ROLL),
                ("its words", fit.words.y - 10.0, fit.words.y + 10.0),
                ("the tag over the groove", fit.bar.top() - 40.0 - 14.5, fit.bar.top() - 8.0),
                ("the groove", fit.bar.top() - 5.0, fit.bar.bottom() + 5.0),
                ("its numbers", fit.bar.bottom() + 17.0, fit.bar.bottom() + 31.0),
                ("the last rolls", fit.past - TAG / 2.0, fit.past + TAG / 2.0),
                ("the boxes", fit.boxes, fit.boxes + BOX),
            ];
            assert!(rows[0].1 > fit.panel.top() + 8.0 && fit.boxes + BOX < fit.panel.bottom() - 16.0, "{size:?}: {:?}", fit.panel);
            for two in rows.windows(2) {
                assert!(two[1].1 > two[0].2 + 1.0, "{size:?}: {:?} and {:?}", two[0], two[1]);
            }
            assert!(fit.panel.top() >= page.top() + 17.9 && fit.panel.bottom() <= page.bottom() - CONTROLS - 17.9, "{size:?}: {:?}", fit.panel);
        }
        let page = include_str!("dice.rs").split("#[cfg(test)]").next().unwrap();
        assert!(!page.contains("Not this time"));
        // (The bet's buttons go as Keno's do.)
        for code in [page, include_str!("keno.rs").split("#[cfg(test)]").next().unwrap()] {
            let at = |words: &str| code.find(words).unwrap_or_else(|| panic!("{words}"));
            assert!(at("ui, \"2×\"") < at("format!(\"+{}\"") && at("format!(\"+{}\"") < at("format!(\"−{}\"") && at("format!(\"−{}\"") < at("ui, \"½\""));
        }
    }
}
