//! A tournament's own page (0.16.29: in the casino's look, where it was still in Pyr's): what it is and how it stands, what the places pay,
//! its blinds, and everybody in it.

use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Sense, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_poker::net::{EntrantView, ToServer, TourneyId, TourneyPhase, TourneyView};
use pyr_poker::tourney::payouts;
use pyr_proto::control::perm;

use super::cards::{chips_short, chips_text, count};
use super::cast;
use super::tourneys::{clock, game_name, ordinal, until};
use crate::app::PyrApp;
use crate::casino::lobby::{GAP, SIDE, fitted, part_head};
use crate::casino::pages::{figure, room, side_by_side, stripe};
use crate::casino::{col, look, mix, pics, vgrad};
use crate::theme;

/// The first three places' metals.
const PLACES: [Color32; 3] = [Color32::from_rgb(0xff, 0xcf, 0x5a), Color32::from_rgb(0xd4, 0xdc, 0xe8), Color32::from_rgb(0xe0, 0x9a, 0x62)];
/// A row's height in what it pays, its blinds, and who's in it.
const LINE: f32 = 38.0;
const SEAT: f32 = 50.0;

/// What a tournament's picture is, and the colour of its light.
fn art(v: &TourneyView) -> (&'static str, (f32, f32), Color32) {
    if v.bomb.is_some() {
        ("tile-bombpot", (0.5, 0.52), Color32::from_rgb(0xff, 0x9a, 0x3a))
    } else if v.rules.bounty.is_some() {
        ("hero-bounty", (0.5, 0.52), Color32::from_rgb(0xff, 0x6a, 0x4a))
    } else {
        ("hero-friday", (0.5, 0.52), Color32::from_rgb(0x6a, 0xa8, 0xff))
    }
}

/// It as it can be told: what a Bomb Pot's wheel stops on (and so what there is to win) isn't said with it still turning, `now` by the house's clock.
fn told(mut v: TourneyView, now: u64) -> TourneyView {
    if let Some(b) = &mut v.bomb
        && b.multiplier.is_some()
        && super::bomb::picked(&v, now).is_none()
    {
        if let Some(b) = &mut v.bomb {
            b.multiplier = None;
        }
        v.prize_pool = 0;
        v.payouts.clear();
    }
    v
}

/// How it stands, in a few numbers: each, and what it is.
fn numbers(v: &TourneyView) -> Vec<(String, String)> {
    let left = v.entrants.iter().filter(|e| e.place.is_none()).count();
    let mut out = match v.phase {
        TourneyPhase::Registering => vec![(until(v.rules.start_ms), "Starts".to_string()), (format!("{} / {}", v.entrants.len(), v.rules.max_players), "Players".into())],
        TourneyPhase::Running => {
            let b = v.rules.levels[v.level.min(v.rules.levels.len() - 1)];
            let ante = if b.ante > 0 { format!(", ante {}", chips_short(b.ante)) } else { String::new() };
            vec![
                (format!("{}/{}", chips_short(b.small), chips_short(b.big)), format!("Blinds, level {}{ante}", v.level + 1)),
                (v.next_level_ms.map(clock).unwrap_or_else(|| "—".into()), "Next level".into()),
                (format!("{left} / {}", v.entrants.len()), "Players left".into()),
            ]
        }
        TourneyPhase::Finished => {
            let winner = v.entrants.iter().find(|e| e.place == Some(1)).map(|e| e.name.clone()).unwrap_or_default();
            vec![(winner, "Winner".into()), (v.entrants.len().to_string(), "Players".into())]
        }
        TourneyPhase::Cancelled => vec![("Called off".into(), "Everyone's buy-in went back".into())],
    };
    if v.phase != TourneyPhase::Cancelled {
        let turning = v.phase == TourneyPhase::Running && v.bomb.is_some_and(|b| b.multiplier.is_none());
        out.push(match (v.prize_pool, v.rules.buy_in) {
            (0, _) if turning => ("?".into(), "The wheel's turning".into()),
            // (Nobody's paid to enter yet: what each will bring to it. It said it was free, over what it costs.)
            (0, fee) if fee > 0 && v.phase == TourneyPhase::Registering => (format!("+{}", chips_text(fee)), "In prizes for each player".into()),
            (0, _) => ("Glory".into(), "Prize pool".into()),
            (pool, _) => (chips_text(pool), "Prize pool".into()),
        });
    }
    out
}

/// Where the prizes come from.
fn where_from(v: &TourneyView) -> String {
    match (v.prize_pool, v.bomb) {
        (0, Some(b)) if v.phase == TourneyPhase::Running && b.multiplier.is_none() => "The wheel's turning: what it stops on is the prize, and the winner takes it all.".into(),
        (0, _) if v.rules.buy_in == 0 => "It's free: there's experience in it, and the glory.".into(),
        (0, _) if v.phase == TourneyPhase::Registering => format!("It's what everybody pays to enter: {} more with each player. (Bots add nothing.)", chips_text(v.rules.buy_in)),
        (0, _) => "Nobody paid to enter: there's experience in it, and the glory.".into(),
        (_, Some(b)) => match b.multiplier {
            Some(m) => format!("The wheel picked {m} times the buy-in, and the winner takes it all."),
            None => "The wheel picks the prize, 2 to 1,000 times the buy-in, when the table's full. The winner takes it all.".into(),
        },
        // (Pyr Friday Night's: the week's rake.)
        _ if v.rules.buy_in == 0 => "The house puts it up: the rake the cash tables and the casino took this week.".into(),
        _ if v.rules.added > 0 => format!("What everybody paid to enter, and {} from the house.", chips_text(v.rules.added)),
        _ => "It's what everybody paid to enter, so it grows as people register.".into(),
    }
}

impl PyrApp {
    pub fn tourney_page(&mut self, ui: &mut egui::Ui, s: &ServerView, id: TourneyId) {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, CornerRadius::ZERO, look::FOOT);
        let back = Rect::from_min_size(full.min, vec2(full.width(), (full.width() * 0.5625).max(full.height() * 0.7)));
        if pics::cover(&p, ui.ctx(), "hall", back, 2048, Color32::from_gray(150)) {
            vgrad(&p, back, Color32::from_black_alpha(110), look::FOOT);
        }
        if self.ui.anim_on {
            crate::casino::pace::ask(ui.ctx(), crate::casino::pace::PACE);
        }
        // The bar: the way back, what it's called, and what I can do.
        let bar = Rect::from_min_size(full.min, vec2(full.width(), 56.0));
        look::top_bar(&p, bar);
        let b = Rect::from_min_size(bar.min + vec2(12.0, 9.0), vec2(104.0, 38.0));
        if look::dark_button(ui, b, "tourney-back", "‹ Lobby", 16.0).clicked() {
            self.engine.poker(&s.key, ToServer::TourneyUnwatch { id });
            self.poker.tourney = None;
            return;
        }
        let Some(v) = s.poker.tourney.get(&id).cloned().map(|v| told(v, s.poker.house_ms(id))) else {
            p.text(full.center(), Align2::CENTER_CENTER, "Opening the tournament…", theme::font(17.0), look::QUIET);
            return;
        };
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        let me = s.me.as_ref().map(|m| m.user_id.clone()).unwrap_or_default();
        let mine = v.entrants.iter().find(|e| e.uid == me).cloned();
        let end = self.tourney_actions(ui, s, &v, mine.as_ref(), bar);
        let g = fitted(&p, &v.rules.name, theme::bold_font(19.0), look::SAID, end - b.right() - 32.0, 1);
        p.galley(pos2(b.right() + 16.0, bar.center().y - g.size().y / 2.0), g, look::SAID);
        let page = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
        let mut pui = ui.new_child(egui::UiBuilder::new().max_rect(page));
        crate::casino::curtain::begin();
        self.ui.glide.scrolls(egui::ScrollArea::vertical().id_salt(("tourney", id)).auto_shrink([false, false])).show(&mut pui, |ui| {
            ui.add_space(22.0);
            let wide = ui.available_width() - 2.0 * SIDE;
            let stats = numbers(&v);
            // (Its numbers under what it is; on a narrow page, two over two.)
            let across = if wide >= 640.0 { stats.len() } else { 2.min(stats.len()) };
            let rows = stats.len().div_ceil(across);
            room(ui, 150.0 + rows as f32 * 86.0, |ui, r| {
                let p = ui.painter().clone();
                let (picture, focus, colour) = art(&v);
                let fee = if v.rules.buy_in == 0 { "Free to enter".to_string() } else { format!("{} chips to enter", chips_text(v.rules.buy_in)) };
                let about = p.layout(format!("{fee}. You start with {}. Set up by {}.", chips_text(v.rules.stack), v.host), theme::font(16.0), col::TEXT, (r.width() * 0.52).max(250.0));
                self.feature(&p, r, picture, focus, &game_name(&v.rules).to_uppercase(), &v.rules.name.to_uppercase(), about, colour, 0.25);
                for (i, (much, what)) in stats.iter().enumerate() {
                    let row = Rect::from_min_size(pos2(r.left() + 18.0, r.bottom() - (rows - i / across) as f32 * 86.0 - 4.0), vec2(r.width() - 36.0, 76.0));
                    let c = side_by_side(row, across, i % across);
                    look::fill(&p, c, 11.0, 1, |_, y| mix(Color32::from_rgb(14, 8, 9), Color32::from_rgb(34, 21, 19), y).gamma_multiply(0.94));
                    look::rim(&p, c, 11.0, 1.0, |_, _, _| col::GOLD_DARK.gamma_multiply(0.7));
                    figure(&p, c, much, what, if what == "Prize pool" { &look::EMBER } else { &look::GOLD }, if much.len() > 9 { 22.0 } else { 29.0 });
                }
            });
            ui.add_space(20.0);
            let again = v.bomb.is_some() && matches!(v.phase, TourneyPhase::Finished | TourneyPhase::Cancelled);
            if again {
                room(ui, 48.0, |ui, r| {
                    let words = format!("Play another Bomb Pot · {}", chips_text(v.rules.buy_in));
                    if look::gold_button(ui, Rect::from_min_size(r.min, vec2(320.0f32.min(r.width()), 46.0)), "again", &words, 17.0).clicked() {
                        self.engine.poker(&s.key, ToServer::TimeBomb { buy_in: v.rules.buy_in });
                        self.engine.poker(&s.key, ToServer::TourneyUnwatch { id });
                        self.poker.tourney = None;
                        self.poker.to_the_games();
                    }
                });
                ui.add_space(16.0);
            }
            // What it pays and its blinds, beside everybody in it; or one over the other.
            if wide >= 760.0 {
                let left = (wide - GAP) * 0.38;
                let top = ui.cursor().min;
                let col = |x: f32, w: f32| egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(top.x + x, top.y), vec2(w, f32::INFINITY)));
                let a = ui.scope_builder(col(0.0, left + 2.0 * SIDE), |ui| self.what_it_pays(ui, &v)).response.rect.bottom();
                let b = ui.scope_builder(col(left + GAP, wide - left - GAP + 2.0 * SIDE), |ui| self.whos_in_it(ui, s, &v, &me)).response.rect.bottom();
                ui.allocate_rect(Rect::from_min_max(top, pos2(top.x + 1.0, a.max(b))), Sense::hover());
            } else {
                self.what_it_pays(ui, &v);
                self.whos_in_it(ui, s, &v, &me);
            }
            ui.add_space(30.0);
            self.ui.glide.here(ui, "tourney");
        });
        crate::casino::curtain::end(ui, page, ("tournament", id));
    }

    /// What I can do about it, at the bar's right end. Where that starts.
    fn tourney_actions(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &TourneyView, mine: Option<&EntrantView>, bar: Rect) -> f32 {
        let mut right = bar.right() - 12.0;
        let mut place = |w: f32| {
            let r = Rect::from_min_size(pos2(right - w, bar.top() + 9.0), vec2(w, 38.0));
            right -= w + 10.0;
            r
        };
        let p = ui.painter().clone();
        let say = |r: Rect, words: &str, ink: Color32| {
            let g = fitted(&p, words, theme::bold_font(15.5), ink, r.width(), 1);
            p.galley(pos2(r.right() - g.size().x, r.center().y - g.size().y / 2.0), g, ink);
        };
        match (v.phase, mine) {
            (TourneyPhase::Registering, None) | (TourneyPhase::Running, None) => {
                let late = v.phase == TourneyPhase::Running;
                let open = (!late || v.level < v.rules.late_levels as usize) && v.entrants.len() < v.rules.max_players;
                if open {
                    let label = if v.rules.buy_in == 0 { "Register, it's free".to_string() } else { format!("Register · {}", chips_short(v.rules.buy_in)) };
                    let about = "The buy-in comes off your chips now; it's yours back if you unregister before the start, or if it's called off.";
                    if look::gold_button(ui, place(178.0), "register", &label, 16.0).on_hover_text(about).clicked() {
                        self.engine.poker(&s.key, ToServer::TourneyRegister { id: v.id });
                    }
                } else {
                    say(place(170.0), if late { "Registration closed" } else { "Full" }, look::QUIET);
                }
            }
            (TourneyPhase::Registering, Some(_)) => {
                if look::dark_button(ui, place(120.0), "unregister", "Unregister", 15.5).clicked() {
                    self.engine.poker(&s.key, ToServer::TourneyUnregister { id: v.id });
                }
                say(place(92.0), "✓ You're in", col::WIN);
            }
            (TourneyPhase::Running, Some(e)) if e.place.is_none() => {
                if let Some(t) = v.my_table
                    && look::gold_button(ui, place(170.0), ("to-my-table", t), "Go to my table", 16.0).clicked()
                {
                    self.open_table(&s.key, t);
                }
            }
            (_, Some(e)) => {
                if let Some(at) = e.place {
                    let words = if e.prize > 0 { format!("You finished {} and won {}", ordinal(at), chips_text(e.prize)) } else { format!("You finished {}", ordinal(at)) };
                    say(place(300.0), &words, if e.prize > 0 { col::GOLD2 } else { look::QUIET });
                }
            }
            _ => {}
        }
        let host = s.me.as_ref().is_some_and(|m| m.name == v.host) || s.can(perm::MANAGE_SERVER);
        if v.phase == TourneyPhase::Registering && host && look::dark_button(ui, place(112.0), "call-off", "Call it off", 15.0).on_hover_text("Everyone's buy-in goes back.").clicked() {
            self.engine.poker(&s.key, ToServer::TourneyCancel { id: v.id });
        }
        right
    }

    /// What each place wins, and how the blinds go up.
    fn what_it_pays(&self, ui: &mut egui::Ui, v: &TourneyView) {
        part_head(ui, "Prizes", "", None);
        let pay = if v.payouts.is_empty() { payouts(v.prize_pool, v.entrants.len()) } else { v.payouts.clone() };
        let note = where_from(v);
        let pay = if v.prize_pool == 0 { Vec::new() } else { pay };
        room(ui, pay.len() as f32 * LINE + 62.0, |ui, r| {
            let p = ui.painter().clone();
            look::panel(&p, r, look::ROUND, col::GOLD, 0.0);
            for (i, much) in pay.iter().enumerate() {
                let row = Rect::from_min_size(r.min + vec2(18.0, 8.0 + i as f32 * LINE), vec2(r.width() - 36.0, LINE));
                let ink = PLACES.get(i).copied().unwrap_or(look::QUIET);
                p.text(row.left_center(), Align2::LEFT_CENTER, ordinal(i + 1), theme::display_font("anton", 20.0), ink);
                look::metal(&p, row.right_center(), Align2::RIGHT_CENTER, &chips_text(*much), theme::display_font("anton", 21.0), &look::GOLD, 0.0, None);
            }
            let g = fitted(&p, &note, theme::font(14.5), look::QUIET, r.width() - 36.0, 2);
            p.galley(pos2(r.left() + 18.0, r.bottom() - 29.0 - g.size().y / 2.0), g, look::QUIET);
        });
        ui.add_space(18.0);
        part_head(ui, "Blinds", &format!("Up every {} min", v.rules.level_ms / 60_000), None);
        let from = v.level.saturating_sub(1);
        let some: Vec<_> = v.rules.levels.iter().enumerate().skip(from).take(8).collect();
        room(ui, some.len() as f32 * LINE + 16.0, |ui, r| {
            let p = ui.painter().clone();
            look::panel(&p, r, look::ROUND, col::GOLD, 0.0);
            for (k, (i, b)) in some.iter().enumerate() {
                let row = Rect::from_min_size(r.min + vec2(8.0, 8.0 + k as f32 * LINE), vec2(r.width() - 16.0, LINE));
                let now = *i == v.level && v.phase == TourneyPhase::Running;
                if now {
                    look::fill(&p, row, 9.0, 1, |x, _| mix(Color32::from_rgb(104, 62, 24), Color32::from_rgb(44, 26, 20), x));
                }
                let ink = if now { col::GOLD2 } else if *i < v.level { look::FAINT } else { look::SAID };
                p.text(row.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, (i + 1).to_string(), theme::bold_font(15.0), look::FAINT);
                p.text(row.left_center() + vec2(48.0, 0.0), Align2::LEFT_CENTER, format!("{} / {}", chips_text(b.small), chips_text(b.big)), theme::bold_font(16.5), ink);
                let right = if now { "Now".to_string() } else if b.ante > 0 { format!("ante {}", chips_text(b.ante)) } else { String::new() };
                p.text(row.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, right, theme::font(14.5), if now { col::GOLD2 } else { look::FAINT });
            }
        });
        ui.add_space(18.0);
    }

    /// Everybody in it: as they registered, then as they stand.
    fn whos_in_it(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &TourneyView, me: &str) {
        let early = v.phase == TourneyPhase::Registering;
        let left = v.entrants.iter().filter(|e| e.place.is_none()).count();
        let sub = match v.phase {
            _ if v.entrants.is_empty() => String::new(),
            TourneyPhase::Registering => count(v.entrants.len() as u64, "player so far", "players so far"),
            TourneyPhase::Running => format!("{} still in it", chips_text(left as u64)),
            _ => count(v.entrants.len() as u64, "player", "players"),
        };
        part_head(ui, if early { "Registered" } else { "Standings" }, &sub, None);
        if v.entrants.is_empty() {
            room(ui, 74.0, |ui, r| {
                let p = ui.painter().clone();
                look::panel(&p, r, look::ROUND, col::GOLD, 0.0);
                let g = fitted(&p, "Nobody yet. Register, and you're the first.", theme::font(16.0), look::QUIET, r.width() - 40.0, 2);
                p.galley(pos2(r.left() + 20.0, r.center().y - g.size().y / 2.0), g, look::QUIET);
            });
            return;
        }
        for (i, e) in v.entrants.iter().enumerate().take(200) {
            room(ui, SEAT, |ui, r| self.entrant(ui, s, v, e, i, e.uid == me, r));
            ui.add_space(2.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn entrant(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &TourneyView, e: &EntrantView, i: usize, mine: bool, r: Rect) {
        let early = v.phase == TourneyPhase::Registering;
        let there = e.table.filter(|_| v.phase == TourneyPhase::Running);
        let resp = ui.interact(r, ui.id().with(("entrant", i)), if there.is_some() { Sense::click() } else { Sense::hover() });
        let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered() && there.is_some(), 0.12);
        let p = ui.painter().clone();
        if mine {
            look::panel(&p, r, 12.0, col::GOLD, 0.6);
        } else {
            look::fill(&p, r, 12.0, 1, |_, _| stripe(i));
            if hot > 0.0 {
                look::rim(&p, r, 12.0, 1.0, |_, _, _| col::GOLD.gamma_multiply(hot));
            }
        }
        let rank = e.place.unwrap_or(i + 1);
        let out = e.place.is_some() && e.place != Some(1);
        let paid = !early && rank <= v.payouts.len();
        let ink = if early { look::FAINT } else if paid { PLACES.get(rank - 1).copied().unwrap_or(col::GOLD2) } else { look::FAINT };
        p.text(r.left_center() + vec2(28.0, 0.0), Align2::CENTER_CENTER, rank.to_string(), theme::display_font("anton", 19.0), ink);
        let at = r.left_center() + vec2(72.0, 1.5);
        self.entrant_face(ui, s, e, at, 18.0);
        if out {
            p.circle_filled(at, 21.0, Color32::from_black_alpha(130));
        }
        // What they have, then where they are, then their name in what's left.
        let mut end = r.right() - 18.0;
        let much = match (e.place, e.prize) {
            (Some(_), won) if won > 0 => format!("won {}", chips_text(won)),
            (Some(_), _) => "out".into(),
            _ if early => String::new(),
            _ => chips_text(e.chips),
        };
        if out && e.prize == 0 {
            p.text(pos2(end, r.center().y), Align2::RIGHT_CENTER, &much, theme::font(15.0), look::FAINT);
            end -= 40.0;
        } else if !much.is_empty() {
            end = look::metal(&p, pos2(end, r.center().y), Align2::RIGHT_CENTER, &much, theme::display_font("anton", 20.0), &look::GOLD, 0.0, None).left() - 14.0;
        }
        let x = r.left() + 104.0;
        if there.is_some() && end - x > 260.0 {
            let n = v.tables.iter().position(|t| Some(*t) == e.table).map_or(0, |k| k + 1);
            let words = if hot > 0.5 { "Watch ›".to_string() } else { format!("Table {n}") };
            p.text(pos2(end - 30.0, r.center().y), Align2::RIGHT_CENTER, words, theme::font(14.5), mix(look::FAINT, Color32::WHITE, hot));
            end -= 112.0;
        }
        let name = fitted(&p, &e.name, theme::bold_font(16.5), if out { look::FAINT } else if mine { col::GOLD2 } else { look::SAID }, (end - x - if e.bot.is_some() { 60.0 } else { 0.0 }).max(60.0), 1);
        let wide = name.size().x;
        p.galley(pos2(x, r.center().y - name.size().y / 2.0), name, look::SAID);
        if e.bot.is_some() && x + wide + 60.0 < end {
            look::tag(&p, pos2(x + wide + 10.0, r.center().y - 11.5), "BOT", Color32::from_rgb(0x3d, 0x5f, 0xc4), Color32::WHITE);
        }
        if let Some(t) = there
            && resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Watch this table").clicked()
        {
            self.open_table(&s.key, t);
        }
    }

    fn entrant_face(&mut self, ui: &egui::Ui, s: &ServerView, e: &EntrantView, at: Pos2, r: f32) {
        let p = ui.painter();
        match e.bot {
            Some(level) => cast::bot_face(p, at, r, &e.name, level),
            None => {
                let ctx = ui.ctx().clone();
                let face = self.face(&ctx, s, &e.uid);
                p.circle_filled(at, r + 2.0, Color32::from_rgb(0x6e, 0x52, 0x3c));
                crate::app::avatar(p, at, r, &e.uid, &e.name, false, look::FOOT, face);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_poker::game::{Limit, Variant};
    use pyr_poker::net::TourneyRules;

    fn one(phase: TourneyPhase) -> TourneyView {
        let levels = pyr_poker::tourney::standard_levels(1_500);
        let rules = TourneyRules {
            name: "Pyr Friday Night".into(),
            variant: Variant::Holdem,
            limit: Limit::NoLimit,
            seats: 6,
            stack: 1_500,
            buy_in: 1_000,
            min_players: 2,
            max_players: 20,
            start_ms: 0,
            level_ms: 300_000,
            levels,
            late_levels: 3,
            added: 0,
            bomb: None,
            bounty: None,
        };
        let who = |n: usize, place: Option<usize>| EntrantView { uid: format!("u{n}"), name: format!("Player {n}"), bot: None, chips: 1_500, place, prize: 0, table: None, bounty: 0, bounties_won: 0 };
        TourneyView { id: 1, rules, phase, host: "Mara".into(), entrants: vec![who(1, Some(1)), who(2, Some(3)), who(3, Some(2))], level: 0, next_level_ms: None, prize_pool: 3_000, payouts: vec![3_000], my_table: None, tables: vec![], bomb: None }
    }

    /// Whatever it's at, it has two to four numbers to show, and says what the prize is (but for one that's called off, whose buy-ins went back).
    #[test]
    fn how_it_stands_in_a_few_numbers() {
        for phase in [TourneyPhase::Registering, TourneyPhase::Running, TourneyPhase::Finished, TourneyPhase::Cancelled] {
            let n = numbers(&one(phase));
            assert!((1..=4).contains(&n.len()), "{n:?}");
            assert_eq!(n.iter().any(|(much, what)| what == "Prize pool" && much == "3,000"), phase != TourneyPhase::Cancelled, "{n:?}");
        }
        assert_eq!(numbers(&one(TourneyPhase::Finished))[0].0, "Player 1");
        // Nobody's paid yet: what each brings to it, not that it's free over what it costs; and what is free is for the glory.
        let mut free = TourneyView { prize_pool: 0, ..one(TourneyPhase::Registering) };
        free.rules.buy_in = 500;
        assert_eq!((numbers(&free).last().unwrap().0.as_str(), where_from(&free).contains("500 more with each player")), ("+500", true));
        free.phase = TourneyPhase::Running;
        assert_eq!((numbers(&free).last().unwrap().0.as_str(), where_from(&free).contains("free")), ("Glory", false));
        (free.phase, free.rules.buy_in) = (TourneyPhase::Registering, 0);
        assert_eq!((numbers(&free).last().unwrap().0.as_str(), where_from(&free).contains("free")), ("Glory", true));
        // (Friday's costs nothing to enter: its prize isn't what people paid.)
        let mut friday = one(TourneyPhase::Registering);
        assert!(where_from(&friday).contains("paid to enter"));
        (friday.rules.buy_in, friday.rules.added) = (0, 3_000);
        assert!(where_from(&friday).contains("The house puts it up"), "{}", where_from(&friday));
    }

    /// Each kind has a picture that's there.
    #[test]
    fn every_kind_has_its_picture() {
        assert!(pics::has(art(&one(TourneyPhase::Running)).0) && pics::has("tile-bombpot") && pics::has("hero-bounty") && pics::has("hall"));
    }
}
