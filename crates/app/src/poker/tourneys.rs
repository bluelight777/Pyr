//! Tournaments in the poker room: the list (what's coming, what's on, what's just over), a
//! tournament's own lobby (blinds, prizes, standings, my table), and setting one up.

use std::time::Instant;

use eframe::egui::{self, Align, Color32, Layout, Rect, RichText, Sense, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_poker::bots::Level;
use pyr_poker::game::{Limit, Variant};
use pyr_poker::net::{ToServer, TourneyId, TourneyPhase, TourneyRules, TourneySummary};
use pyr_poker::tourney::{payouts, standard_levels};
use pyr_proto::control::perm;

use super::cards::{chips_short, chips_text};
use crate::app::PyrApp;
use crate::casino::{col, look};
use crate::theme;

/// What a new tournament will be.
#[derive(Clone)]
pub struct NewTourney {
    pub name: String,
    pub variant: Variant,
    pub limit: Limit,
    pub seats: usize,
    pub stack: u64,
    pub buy_in: u64,
    /// Minutes from now.
    pub start_in: u64,
    pub level_min: u64,
    pub max_players: usize,
    pub late_levels: u32,
    pub bots: usize,
    pub bot_level: Level,
}

impl Default for NewTourney {
    fn default() -> Self {
        NewTourney {
            name: String::new(),
            variant: Variant::Holdem,
            limit: Limit::NoLimit,
            seats: 9,
            stack: 3000,
            buy_in: 1000,
            start_in: 15,
            level_min: 6,
            max_players: 90,
            late_levels: 3,
            bots: 0,
            bot_level: Level::Regular,
        }
    }
}

fn wall() -> u64 {
    pyr_proto::now_ms().max(0) as u64
}

/// "in 12 min", "in 1 h 5 min", "now".
pub fn until(ms: u64) -> String {
    let now = wall();
    if ms <= now {
        return "now".into();
    }
    let s = (ms - now) / 1000;
    if s < 60 {
        format!("in {s} s")
    } else if s < 3600 {
        format!("in {} min", s.div_ceil(60))
    } else if s < 86_400 {
        format!("in {} h {} min", s / 3600, (s % 3600) / 60)
    } else {
        format!("in {} days", s / 86_400)
    }
}

/// "3:07" left on a clock.
pub fn clock(ms: u64) -> String {
    let s = ms.saturating_sub(wall()) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

pub fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

fn state_line(t: &TourneySummary) -> (String, Color32) {
    match t.phase {
        TourneyPhase::Registering => (format!("Starts {}", until(t.rules.start_ms)), theme::OWNER()),
        TourneyPhase::Running => (format!("Level {} · {} of {} left", t.level + 1, t.players_left, t.entrants), theme::ONLINE()),
        TourneyPhase::Finished => ("Finished".into(), theme::MUTED()),
        TourneyPhase::Cancelled => ("Called off".into(), theme::DIM()),
    }
}

impl PyrApp {
    pub fn tourneys_list(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        let Some(list) = s.poker.tourneys.clone().map(|l| l.into_iter().filter(|t| t.rules.bomb.is_none()).collect::<Vec<_>>()) else {
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                ui.label(RichText::new("Finding tournaments…").color(theme::MUTED()));
            });
            return;
        };
        if list.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("No tournaments yet").font(theme::bold_font(20.5)).color(theme::TEXT()));
                let tip = if s.can(perm::MANAGE_SERVER) {
                    "Set one up with New tournament: a start time, a buy-in, blinds that climb, and prizes for the top places."
                } else {
                    "When this server sets one up, it shows here: register, and your Pyr takes you to your table when it starts."
                };
                ui.label(RichText::new(tip).color(theme::MUTED()));
            });
            return;
        }
        // Coming up and on first, then the finished.
        let mut list = list;
        list.sort_by_key(|t| (matches!(t.phase, TourneyPhase::Finished | TourneyPhase::Cancelled), t.rules.start_ms));
        for t in list {
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                let w = (ui.available_width() - 28.0).max(300.0);
                let (r, resp) = ui.allocate_exact_size(vec2(w, 82.0), Sense::click());
                let p = ui.painter().clone();
                let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
                let in_it = t.registered && matches!(t.phase, TourneyPhase::Registering | TourneyPhase::Running);
                look::panel(&p, r, 12.0, Color32::from_rgb(0x4a, 0x7a, 0xe8), if in_it { 0.8 } else { 0.5 * hot });
                // What there is to win, in gold.
                let badge = Rect::from_min_size(r.min + vec2(12.0, 12.0), vec2(96.0, 58.0));
                look::fill(&p, badge, 10.0, 1, |_, y| crate::casino::mix(Color32::from_rgb(0x3e, 0x28, 0x0e), Color32::from_rgb(0x1c, 0x10, 0x08), y));
                look::gold_rim(&p, badge, 10.0, 1.0, 0.2);
                let (head, much) = match (t.prize_pool, t.rules.buy_in) {
                    (0, fee) if fee > 0 && t.phase == TourneyPhase::Registering => ("PER PLAYER", format!("+{}", chips_short(fee))),
                    (0, _) => ("FOR THE", "GLORY".to_string()),
                    (pool, _) => ("PRIZES", chips_short(pool)),
                };
                p.text(badge.center() - vec2(0.0, 14.0), egui::Align2::CENTER_CENTER, head, theme::display_font("bebas", 15.0), col::MUTED);
                look::metal(&p, badge.center() + vec2(0.0, 9.0), egui::Align2::CENTER_CENTER, &much, theme::display_font("anton", 22.0), &look::GOLD, 0.0, None);
                let x = badge.right() + 18.0;
                p.text(pos2(x, r.top() + 23.0), egui::Align2::LEFT_CENTER, &t.rules.name, theme::bold_font(18.5), col::TEXT);
                let game = format!("{} · {} chips · {} a table", game_name(&t.rules), chips_text(t.rules.stack), t.rules.seats);
                p.text(pos2(x, r.top() + 44.0), egui::Align2::LEFT_CENTER, game, theme::font(15.0), col::MUTED);
                let (line, ink) = state_line(&t);
                p.text(pos2(x, r.top() + 63.0), egui::Align2::LEFT_CENTER, line, theme::bold_font(14.5), ink);
                let mid = r.left() + w * 0.55;
                let fee = if t.rules.buy_in == 0 { "Free to enter".to_string() } else { format!("Buy-in {}", chips_text(t.rules.buy_in)) };
                p.text(pos2(mid, r.top() + 29.0), egui::Align2::LEFT_CENTER, fee, theme::bold_font(16.0), col::TEXT);
                let who = if t.entrants == 0 { "Nobody's in yet: be the first".to_string() } else { format!("{} in, room for {}", t.entrants, t.rules.max_players) };
                p.text(pos2(mid, r.top() + 52.0), egui::Align2::LEFT_CENTER, who, theme::font(15.0), col::MUTED);
                let b = Rect::from_min_size(pos2(r.right() - 132.0, r.center().y - 19.0), vec2(116.0, 38.0));
                let pressed = match (t.phase, t.registered) {
                    (TourneyPhase::Registering, false) => look::gold_button(ui, b, ("register", t.id), "Register", 16.5),
                    (TourneyPhase::Running, true) => look::gold_button(ui, b, ("play", t.id), "Play", 16.5),
                    _ => look::dark_button(ui, b, ("open", t.id), "Open", 16.5),
                };
                if pressed.clicked() || resp.clicked() {
                    self.open_tourney(&s.key, t.id);
                }
            });
            ui.add_space(8.0);
        }
    }

    pub fn open_tourney(&mut self, key: &str, id: TourneyId) {
        self.poker.tourney = Some(id);
        self.engine.poker(key, ToServer::TourneyWatch { id });
    }

    pub fn new_tourney_dialog(&mut self, ctx: &egui::Context, s: &ServerView) {
        let Some(mut n) = self.poker.new_tourney.clone() else { return };
        let mut open = true;
        let mut create = false;
        look::dialog(ctx, "new-tourney", "New tournament", 640.0, &mut open, |ui| {
            ui.label(RichText::new("Name").color(look::QUIET));
            ui.add(egui::TextEdit::singleline(&mut n.name).margin(egui::Margin::symmetric(12, 8)).font(theme::font(16.0)).char_limit(40).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            egui::Grid::new("new-tourney").num_columns(2).spacing(vec2(14.0, 8.0)).show(ui, |ui| {
                ui.label(RichText::new("Game").color(look::QUIET));
                ui.horizontal(|ui| {
                    look::option(ui, &mut n.variant, Variant::Holdem, "Texas Hold'em");
                    look::option(ui, &mut n.variant, Variant::Omaha, "Omaha");
                });
                ui.end_row();
                ui.label(RichText::new("Betting").color(look::QUIET));
                ui.horizontal(|ui| {
                    look::option(ui, &mut n.limit, Limit::NoLimit, "No Limit");
                    look::option(ui, &mut n.limit, Limit::PotLimit, "Pot Limit");
                    look::option(ui, &mut n.limit, Limit::FixedLimit, "Limit");
                });
                ui.end_row();
                ui.label(RichText::new("Buy-in").color(look::QUIET));
                ui.horizontal(|ui| {
                    for b in [0u64, 100, 500, 1000, 5000, 25_000] {
                        look::option(ui, &mut n.buy_in, b, if b == 0 { "Free".to_string() } else { chips_short(b) });
                    }
                });
                ui.end_row();
                ui.label(RichText::new("Starting chips").color(look::QUIET));
                ui.horizontal(|ui| {
                    for k in [1500u64, 3000, 5000, 10_000] {
                        look::option(ui, &mut n.stack, k, chips_short(k));
                    }
                });
                ui.end_row();
                ui.label(RichText::new("Starts in").color(look::QUIET));
                ui.horizontal(|ui| {
                    for (m, label) in [(1u64, "1 min"), (5, "5 min"), (15, "15 min"), (30, "30 min"), (60, "1 h"), (120, "2 h"), (24 * 60, "1 day")] {
                        look::option(ui, &mut n.start_in, m, label);
                    }
                });
                ui.end_row();
                ui.label(RichText::new("Levels").color(look::QUIET));
                ui.horizontal(|ui| {
                    for m in [3u64, 5, 6, 8, 10, 15] {
                        look::option(ui, &mut n.level_min, m, format!("{m} min"));
                    }
                });
                ui.end_row();
                ui.label(RichText::new("At a table").color(look::QUIET));
                ui.horizontal(|ui| {
                    for k in [6usize, 9] {
                        look::option(ui, &mut n.seats, k, format!("{k} players"));
                    }
                });
                ui.end_row();
                ui.label(RichText::new("Most players").color(look::QUIET));
                ui.add(egui::Slider::new(&mut n.max_players, 6..=pyr_poker::tourney::MAX_ENTRANTS));
                ui.end_row();
                ui.label(RichText::new("Late entry").color(look::QUIET));
                ui.add(egui::Slider::new(&mut n.late_levels, 0..=6).suffix(" levels"));
                ui.end_row();
                ui.label(RichText::new("Bots").color(look::QUIET));
                ui.horizontal(|ui| {
                    ui.add(egui::Slider::new(&mut n.bots, 0..=n.max_players.min(60)));
                    // (0.13.7's names; Hard and Shark where the server has them.)
                    for l in Level::ALL {
                        if (l == Level::Hard && !s.has(pyr_proto::control::HARD_BOTS_FEATURE)) || (l == Level::Genius && !s.has(pyr_proto::control::CASINO_012_FEATURE)) {
                            continue;
                        }
                        look::option(ui, &mut n.bot_level, l, l.name());
                    }
                });
                ui.end_row();
            });
            ui.add_space(6.0);
            let pool = n.buy_in * 10;
            let first = payouts(pool, 10).first().copied().unwrap_or(0);
            ui.label(RichText::new(format!("Buy-ins make the prize pool (bots enter free and add nothing): with 10 players it's {}, {} to the winner. It's called off, buy-ins back, if fewer than 2 are in at the start.", chips_text(pool), chips_text(first))).size(12.5).color(look::FAINT));
            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                create = look::main_button(ui, "Set it up", !n.name.trim().is_empty());
            });
        });
        if create {
            let rules = TourneyRules {
                name: n.name.trim().to_string(),
                variant: n.variant,
                limit: n.limit,
                seats: n.seats,
                stack: n.stack,
                buy_in: n.buy_in,
                min_players: 2,
                max_players: n.max_players,
                start_ms: wall() + n.start_in * 60_000,
                level_ms: n.level_min * 60_000,
                levels: standard_levels(n.stack),
                late_levels: n.late_levels,
                added: 0,
                bomb: None,
                bounty: None,
            };
            let bots = vec![n.bot_level; n.bots];
            self.engine.poker(&s.key, ToServer::TourneyCreate { rules, bots });
            self.poker.new_tourney = None;
            self.poker.tourneys_asked = None;
            return;
        }
        self.poker.new_tourney = if open { Some(n) } else { None };
    }

    /// Follows me round a tournament: when it seats me (it started, or I was moved to
    /// another table), that table opens.
    pub fn follow_tourneys(&mut self, s: &ServerView) {
        // I'm out of one I was playing, or I won it: where I finished, big on the table (it
        // stays up a moment for its last hand).
        let me = s.me.as_ref().map(|m| m.user_id.clone()).unwrap_or_default();
        for (id, v) in &s.poker.tourney {
            let Some(e) = v.entrants.iter().find(|e| e.uid == me) else { continue };
            let was = self.poker.my_place.insert(*id, e.place);
            if was == Some(None)
                && let Some(place) = e.place
            {
                let text = if place == 1 && e.prize > 0 {
                    format!("You won {}!", chips_text(e.prize))
                } else if place == 1 {
                    "You won!".to_string()
                } else {
                    format!("You finished {}", ordinal(place))
                };
                self.poker.banner = Some((text, Instant::now()));
            }
        }
        for (id, v) in &s.poker.tourney {
            let seen = self.poker.my_tables.get(id).copied().flatten();
            if v.my_table != seen {
                self.poker.my_tables.insert(*id, v.my_table);
                if let Some(t) = v.my_table {
                    // Opened if I was at the old one, in this tournament's lobby, or anywhere in
                    // the room (not if I've wandered off to a cash table).
                    let at_cash = self.poker.table.is_some_and(|x| s.poker.table(x).is_some_and(|l| l.view.tourney.is_none()));
                    if !at_cash {
                        self.poker.table = Some(t);
                        self.poker.tourney = None;
                        self.poker.banner = (seen.is_some()).then(|| ("Moved to a new table".to_string(), Instant::now()));
                    }
                }
            }
        }
    }
}

pub fn game_name(r: &TourneyRules) -> String {
    let limit = match r.limit {
        Limit::NoLimit => "No Limit",
        Limit::PotLimit => "Pot Limit",
        Limit::FixedLimit => "Limit",
    };
    let v = match r.variant {
        Variant::Holdem => "Hold'em",
        Variant::Omaha => "Omaha",
    };
    format!("{limit} {v}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_read_well() {
        let got: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 101, 111].iter().map(|n| ordinal(*n)).collect();
        assert_eq!(got, ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "101st", "111th"]);
    }
}
