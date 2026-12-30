//! The Poker Room: the first thing in the casino's lobby, and the biggest (0.16.29). Blue, Dec 24, 2026: "I want an Emphasis on Poker in the
//! Pyr Casino. Poker will be the meta."
//!
//! A room, a table in it, and people behind that: whoever I play as in the middle and some of the others beside them, another few each day.
//! It's three layers and the people between them, each moving a little with the mouse, the nearer the more. Over it, what there is to do (sit
//! down: where there's company and a seat, else at a table of my own, bots in the other seats), and what there is to climb: my rank.

use std::time::Duration;

use eframe::egui::{self, Align2, Color32, CornerRadius, Painter, Pos2, Rect, Sense, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_poker::avatars::{self, Avatar};
use pyr_poker::roster::Roster;
use pyr_poker::net::TableSummary;
use pyr_poker::rating::Tier;

use super::look::{self, ROUND};
use super::{chips_text, col, lobby, sharp};
use crate::app::PyrApp;
use crate::poker::cast::{self, One};
use crate::theme;

/// The room's picture, as high as this for its width; and the foot of its lamp, down it.
const ROOM: f32 = 771.0 / 1800.0;
const LAMP: f32 = 0.262;
/// The table's.
const TABLE: f32 = 431.0 / 1800.0;
/// Where they stand: from the middle (in the card's heights), how much of them's over the table's edge (in the same), and how far they
/// move with the mouse, each as one piece: less than the table in front of them, more than the wall behind. The first's the middle one; the nearer to it, the
/// further in front.
const PLACES: [(f32, f32, f32); 7] = [(0.0, 0.485, 12.0), (-0.40, 0.43, 9.5), (0.40, 0.435, 9.5), (0.76, 0.40, 7.5), (-0.76, 0.395, 7.5), (1.10, 0.37, 6.0), (-1.10, 0.365, 6.0)];
/// And those two.
const TABLE_MOVES: f32 = 14.0;
const WALL_MOVES: f32 = 4.0;

/// A number made of another, nothing like its neighbours'.
fn mixed(n: u64) -> u64 {
    let x = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Who's round the table today: `front` in the middle (whoever I play as, or whoever has the front seat here); then others, no two of one company and never one
/// of them twice, another few each day. (`here`: who there is.)
fn round_the_table(here: &Roster, day: u64, front: &'static Avatar, n: usize) -> Vec<&'static Avatar> {
    let mut out: Vec<&'static Avatar> = vec![front];
    let sets = avatars::SETS.len() as u64;
    for k in 0..sets {
        // (A stride of three goes through all eight companies.)
        let set = (day + k * 3) % sets;
        if out.len() >= n {
            break;
        }
        if out.iter().any(|a| a.set == Some(set as u8)) {
            continue;
        }
        let them = here.of_company(set as u8);
        if !them.is_empty() {
            out.push(them[(mixed(day * 8 + set) % them.len() as u64) as usize]);
        }
    }
    out.truncate(n);
    out
}

/// That line in fewer and fewer words, for a narrow page: a list without its last, or who's there without saying what they're doing.
pub(super) fn fewer(line: &str) -> Vec<String> {
    let mut ways = vec![line.to_string()];
    for doing in [" ARE PLAYING NOW", " IS PLAYING NOW"] {
        if let Some(who) = line.strip_suffix(doing) {
            ways.extend([who.to_string(), "PLAYING NOW".to_string()]);
        }
    }
    let mut left = line;
    while let Some((all_but, _)) = left.rsplit_once(" · ") {
        ways.push(all_but.to_string());
        left = all_but;
    }
    ways
}

/// Where I'd sit down: a table I can buy in at with a seat for me, the one with the most company first. (`bots`: theirs are, too, 0.16.31.)
fn seat_for_me(tables: &[TableSummary], chips: u64, bots: bool) -> Option<&TableSummary> {
    tables.iter().filter(|t| (t.players + t.bots < t.seats || bots && t.bots > 0) && t.buy_in.min_bb.saturating_mul(t.rules.big_blind) <= chips).max_by_key(|t| (t.players, std::cmp::Reverse(t.id)))
}

/// The seat to offer me at a table I've come to sit down at: the first that's free, unless I'm at it already; or, with none free, a bot's, if they get up
/// for people here (`bots`): one that's out of the hand sooner than one that's in it, and never one somebody's down for.
pub(crate) fn free_seat(v: &pyr_poker::net::TableView, me: &str, bots: bool) -> Option<usize> {
    let mine = |s: &pyr_poker::net::SeatView| s.player == me || s.coming.as_ref().is_some_and(|c| c.0 == me);
    if v.tourney.is_some() || v.seats.iter().flatten().any(mine) {
        return None;
    }
    let warm = || {
        let theirs = |i: &usize| v.seats[*i].as_ref().filter(|s| bots && s.bot.is_some() && s.coming.is_none());
        (0..v.seats.len()).filter(|i| theirs(i).is_some()).min_by_key(|i| theirs(i).is_some_and(|s| s.in_hand && !s.folded))
    };
    v.seats.iter().position(|s| s.is_none()).or_else(warm)
}

/// What's going on in there, in a line; and whether that's now. (People, by name, and never a bot as if it were one; nor me, as if I were
/// somebody else.)
pub(super) fn going_on(tables: &[TableSummary], me: &str, name: impl Fn(&str) -> String) -> (bool, String) {
    let all: Vec<(&TableSummary, lobby::Company)> = tables.iter().map(|t| (t, lobby::Company::at(t, me, &name))).collect();
    let mut names: Vec<String> = Vec::new();
    for n in all.iter().flat_map(|(_, w)| w.others.iter()) {
        if !names.contains(n) {
            names.push(n.clone());
        }
    }
    let mine = all.iter().find(|(_, w)| w.me).map(|(t, _)| t.name.clone());
    let seats = all.iter().filter(|(_, w)| w.me).count();
    // (whoever an older server only counts)
    let more = all.iter().filter(|(_, w)| w.others.is_empty() && !w.me).map(|(_, w)| w.people).sum::<usize>();
    match (names.len(), more, mine, tables.len()) {
        (0, 0, Some(_), _) if seats > 1 => (true, format!("YOU'VE A SEAT AT {seats} TABLES")),
        (0, 0, Some(t), _) => (true, format!("YOU'VE A SEAT AT {}", t.to_uppercase())),
        (0, 0, None, 0) => (false, "HOLD'EM · OMAHA · BOUNTY · TOURNAMENTS".into()),
        (0, 0, None, 1) => (false, "ONE TABLE OPEN".into()),
        (0, 0, None, n) => (false, format!("{n} TABLES OPEN")),
        (0, n, ..) => (true, format!("{n} AT THE TABLES NOW")),
        (n, ..) => (true, format!("{} {} PLAYING NOW", lobby::names(&names), if n == 1 { "IS" } else { "ARE" }).to_uppercase()),
    }
}

/// The table I've a seat at still, if there's one.
fn my_seat(tables: &[TableSummary], me: &str) -> Option<u64> {
    tables.iter().find(|t| t.people.iter().any(|u| u == me)).map(|t| t.id)
}

/// `whole` of a picture that goes at `at`, only as much of it as is in `r`, `r`'s corners rounded by `round`.
fn part_of(p: &Painter, tex: egui::TextureId, at: Rect, r: Rect, round: CornerRadius, tint: Color32) {
    let uv = |q: Pos2| pos2((q.x - at.left()) / at.width(), (q.y - at.top()) / at.height());
    p.add(egui::epaint::RectShape::filled(r, round, tint).with_texture(tex, Rect::from_min_max(uv(r.min), uv(r.max))));
}

impl PyrApp {
    /// The tables there are that aren't on one of the pages beside this one: those are for whoever's at that page.
    fn tables_not_beside(&self, s: &ServerView) -> Vec<TableSummary> {
        s.poker.lobby.iter().flatten().filter(|t| !self.elsewhere(|p| p.table == Some(t.id))).cloned().collect()
    }

    /// Straight to a seat.
    pub(super) fn sit_down(&mut self, s: &ServerView) {
        // (Pressed twice: a table of my own's on its way already, and one will do.)
        if self.poker.awaiting_new.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(5)) {
            return;
        }
        let chips = s.poker.me.as_ref().map_or(0, |m| m.chips);
        // (back to the seat I have, before another)
        let me = s.me.as_ref().map_or("", |m| m.user_id.as_str());
        let tables = self.tables_not_beside(s);
        if let Some(id) = my_seat(&tables, me) {
            self.open_table(&s.key, id);
            return;
        }
        self.poker.sit_soon = true;
        let bots = s.has(pyr_proto::control::POKER_BOT_SEATS_FEATURE);
        match seat_for_me(&tables, chips, bots).map(|t| t.id) {
            Some(id) => self.open_table(&s.key, id),
            None => self.table_of_my_own(s),
        }
    }

    /// The Poker Room, in `r`.
    pub(super) fn poker_hero(&mut self, ui: &mut egui::Ui, s: &ServerView, r: Rect) {
        let ctx = ui.ctx().clone();
        let t = ui.input(|i| i.time);
        let (w, h) = (r.width(), r.height());
        let id = ui.id().with("poker-room");
        let resp = ui.interact(r, id, Sense::click());
        let lit = ctx.animate_bool_with_time(id.with("lit"), resp.hovered(), 0.15);
        // (On the way to who I am tonight, maybe.)
        if ui.rect_contains_pointer(r) {
            cast::everybody_ready(&ctx);
        }
        let p = ui.painter().clone();
        let inside = p.with_clip_rect(r.intersect(p.clip_rect()));
        let dark = Color32::from_rgb(10, 7, 8);
        look::shadow(&p, r, ROUND, 1.0);
        look::fill(&p, r, ROUND, 1, |_, _| dark);

        // How far the light (and the mouse) is to one side of it: everything in there moves the other way.
        let side = ((look::light() - r.center().x) / (w * 0.5)).clamp(-1.0, 1.0);
        let words = (w * 0.40).clamp(210.0, 400.0);
        let cx = r.left() + (words + (w - words) * 0.46).max(w * 0.60);
        let edge = r.top() + h * 0.60;

        // The room, its lamp over their heads.
        let bw = (2.0 * (cx - r.left()).max(r.right() - cx) + 24.0).max(h * 1.22 / ROOM);
        let bh = bw * ROOM;
        let back = Rect::from_min_size(pos2(cx - bw / 2.0, r.top() + h * 0.135 - bh * LAMP), vec2(bw, bh));
        if let Some((tex, at)) = sharp::tex(&p, "room-back", (0, 1), back, (0.5, 0.5)) {
            part_of(&p, tex.id(), Rect::from_min_size(back.min - vec2(side * WALL_MOVES, 0.0), at.size()), r, CornerRadius::same(ROUND as u8), Color32::from_gray(226));
        }
        let flicker = 0.85 + 0.10 * (t as f32 * 5.1).sin() * (t as f32 * 2.3).cos();
        super::radial(&inside, pos2(cx - side * WALL_MOVES, r.top() + h * 0.14), h * 0.62, Color32::from_rgba_premultiplied((52.0 * flicker) as u8, (34.0 * flicker) as u8, 14, 0), Color32::TRANSPARENT);

        // The people, the furthest first.
        let day = pyr_proto::now_ms().max(0) as u64 / 86_400_000;
        let plays = self.plays_as(s);
        let mine = plays.flatten();
        let there: Vec<(usize, (f32, f32, f32))> = PLACES.iter().copied().enumerate().filter(|(i, (dx, ..))| *i == 0 || (cx + dx * h > r.left() + words + 0.10 * h && cx + dx * h < r.right() + 0.04 * h)).collect();
        let who = round_the_table(&s.poker.cast, day, mine.unwrap_or_else(|| s.poker.cast.front_seat(&s.poker.face)), there.len());
        let (tw, k) = (w * 1.32, 0.17 * h);
        let mut look_at = None;
        for (n, (i, (dx, high, far))) in there.iter().enumerate().rev() {
            let Some(who) = who.get(n) else { continue };
            // (The table's far edge falls away to its ends.)
            let along = (dx * h / tw).abs();
            let foot = pos2(cx + dx * h - side * far, edge + tw * TABLE * 2.6 * (along - 0.24).max(0.0).powi(2));
            let body = Rect::from_min_max(pos2(foot.x - k, foot.y - high * h), pos2(foot.x + k, foot.y));
            let over = ui.interact(body.intersect(r), id.with(("one", *i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let near = ctx.animate_bool_with_time(over.id.with("near"), over.hovered(), 0.14);
            cast::standing(&inside, who, foot, high * h * (1.0 + 0.035 * near), 0.0, 40 + *i as u32);
            let about = if *i == 0 && mine.is_some() { format!("You're {} tonight. Click to look closer.", who.name) } else { format!("{}\n{}", who.name, who.line) };
            if over.on_hover_text(about).clicked() {
                look_at = Some(*who);
            }
        }

        // The table in front of them.
        let table = Rect::from_min_size(pos2(cx - tw / 2.0, edge - tw * TABLE * 0.014), vec2(tw, tw * TABLE));
        if let Some((tex, at)) = sharp::tex(&p, "room-table", (0, 1), table, (0.5, 0.5)) {
            let at = Rect::from_min_size(table.min - vec2(side * TABLE_MOVES, 0.0), at.size());
            let foot = Rect::from_min_max(pos2(r.left(), at.top()), pos2(r.right(), r.bottom().min(at.bottom())));
            let round = if at.bottom() >= r.bottom() { CornerRadius { nw: 0, ne: 0, sw: ROUND as u8, se: ROUND as u8 } } else { CornerRadius::ZERO };
            part_of(&p, tex.id(), at, foot, round, Color32::WHITE);
        }

        // Dark where the words go, melting into it.
        let span = (words + 0.20 * w) / w;
        look::fill(&p, r, ROUND, 32, |x, y| {
            let k = 1.0 - ((x - 0.42 * span) / (0.62 * span)).clamp(0.0, 1.0);
            let foot = ((y - 0.72) / 0.28).clamp(0.0, 1.0) * 0.55 * (1.0 - 0.7 * x);
            dark.gamma_multiply((0.96 * k * k * (3.0 - 2.0 * k)).max(foot))
        });
        look::gold_rim(&p, r, ROUND, 2.0, 0.30 + 0.70 * lit);

        // What's going on, its name, what it's about.
        let x = r.left() + 30.0;
        let tables = s.poker.lobby.clone().unwrap_or_default();
        let my_id = s.me.as_ref().map_or("", |m| m.user_id.as_str());
        let (live, line) = going_on(&tables, my_id, |u| s.member_name(u));
        let green = Color32::from_rgb(0x3a, 0xe0, 0x7a);
        let y = r.top() + 36.0;
        let lx = if live {
            let beat = 0.5 + 0.5 * (t as f32 * 3.0).sin();
            p.circle_filled(pos2(x + 5.0, y), 4.0 + 5.0 * beat, green.gamma_multiply(0.3 * (1.0 - beat)));
            p.circle_filled(pos2(x + 5.0, y), 4.0, green);
            17.0
        } else {
            0.0
        };
        let g = lobby::whole(&p, &fewer(&line), theme::display_font("bebas", 18.0), if live { green } else { super::mix(super::games_menu::Chapter::Poker.color(), Color32::WHITE, 0.30) }, words - lx, 1);
        p.galley(pos2(x + lx, y - g.size().y / 2.0), g, green);
        let mut size = (h * 0.128).clamp(34.0, 56.0);
        let wide = p.layout_no_wrap("THE POKER ROOM".into(), theme::display_font("anton", size), col::GOLD).size().x;
        if wide > words {
            size *= words / wide;
        }
        let name = look::metal(&p, pos2(x, y + 20.0 + size * 0.60), Align2::LEFT_CENTER, "THE POKER ROOM", theme::display_font("anton", size), &look::GOLD, 1.0, look::gleam(t, 8.0, 1.0));
        let about = p.layout("Every hand moves your rank. Climb from Bronze to Grandmaster.".into(), theme::font(16.5), col::TEXT, words.min(320.0));
        let under = name.bottom() + 14.0;
        let foot = under + about.size().y;
        p.galley(pos2(x, under), about, col::TEXT);

        // What there is to do.
        let b = Rect::from_min_size(pos2(x, r.bottom() - 28.0 - 54.0), vec2(168.0, 54.0));
        let chips = s.poker.me.as_ref().map_or(0, |m| m.chips);
        let tables = self.tables_not_beside(s);
        let seated = my_seat(&tables, my_id).and_then(|id| tables.iter().find(|t| t.id == id));
        let tip = match (seated, seat_for_me(&tables, chips, s.has(pyr_proto::control::POKER_BOT_SEATS_FEATURE))) {
            (Some(t), _) => format!("Your seat at {}", t.name),
            (_, Some(t)) if t.players > 0 => format!("At {}, with {}", t.name, lobby::Company::at(t, my_id, |u| s.member_name(u)).said()),
            (_, Some(t)) => format!("At {}", t.name),
            _ => "At a table of your own, with three bots and two seats for your friends".to_string(),
        };
        // (Pressed, and the server's taking its time over the table: it's been heard.)
        let coming = self.poker.awaiting_new.is_some_and(|t| (0.25..5.0).contains(&t.elapsed().as_secs_f32()));
        let sit = if coming {
            look::quiet_button(&p, b, "One moment…", 19.0);
            false
        } else {
            look::gold_button(ui, b, "sit-down", if seated.is_some() { "Back to it" } else { "Sit down" }, 20.0).on_hover_text(tip).clicked()
        };
        let c = Rect::from_min_size(pos2(b.right() + 12.0, b.top()), vec2(128.0, 54.0));
        let all = look::dark_button(ui, c, "all-tables", "All tables", 16.5).on_hover_text("Every table, Sit & Go and tournament").clicked();

        // My rank, and how far the next one is.
        if let Some(me) = s.poker.me.as_ref().filter(|_| s.has(pyr_proto::control::CASINO_012_FEATURE))
            && b.top() - foot > 74.0
        {
            let tier = Tier::of(me.mmr as f64);
            let colour = crate::poker::rank::color(tier);
            let mid = (foot + b.top()) / 2.0 - 1.0;
            let c = pos2(x + 25.0, mid);
            super::radial(&p, c, 44.0, colour.gamma_multiply(0.30), Color32::TRANSPARENT);
            crate::poker::rank::emblem(&p, c, 25.0, tier);
            let tx = c.x + 40.0;
            let g = p.text(pos2(tx, mid - 15.0), Align2::LEFT_CENTER, tier.name(), theme::bold_font(20.0), super::mix(colour, Color32::WHITE, 0.25));
            p.text(pos2(g.right() + 9.0, mid - 14.0), Align2::LEFT_CENTER, chips_text(me.mmr as u64), theme::font(16.0), col::MUTED);
            let bar = Rect::from_min_size(pos2(tx, mid + 5.0), vec2((words - (tx - x)).clamp(110.0, 210.0), 14.0));
            let next = Tier::ALL.iter().copied().find(|t| *t > tier);
            let (from, to) = (tier.floor(), next.map_or(tier.floor() + 1.0, Tier::floor));
            lobby::level_bar(&p, bar, ((me.mmr as f64 - from) / (to - from)) as f32, colour, t as f32);
            if let Some(next) = next {
                let more = format!("{} to {}", chips_text((to - me.mmr as f64).max(0.0) as u64), next.name());
                let room = words - (g.right() - x) - 66.0;
                if room > 90.0 {
                    let g = lobby::fitted(&p, &more, theme::bold_font(15.0), super::mix(crate::poker::rank::color(next), Color32::WHITE, 0.2), room, 1);
                    p.galley(pos2(bar.right() - g.size().x, mid - 14.0 - g.size().y / 2.0), g, col::TEXT);
                }
            }
            let about = "Your rank at poker, by your rating (MMR): up when you beat good players, down when you don't. Everybody who plays is on the ladder, bots too.";
            ui.interact(Rect::from_min_max(pos2(x, mid - 28.0), pos2(bar.right(), mid + 24.0)), id.with("rank"), Sense::hover()).on_hover_text(about);
        }

        // Who I'll be there.
        if plays.is_some() && w > 560.0 {
            let words = match mine {
                Some(me) => format!("You're {}  ›", me.name),
                None => "Pick your character  ›".to_string(),
            };
            let g = p.layout_no_wrap(words.clone(), theme::bold_font(15.5), col::TEXT);
            let c = Rect::from_min_max(pos2(r.right() - 22.0 - g.size().x - 34.0, b.center().y - 19.0), pos2(r.right() - 22.0, b.center().y + 19.0));
            if look::dark_button(ui, c, "who-i-am", &words, 15.5).on_hover_text(format!("{} people to play as, each with a story", s.poker.cast.everybody().len())).clicked() {
                self.poker.cast.all = true;
            }
        }

        if let Some(who) = look_at {
            self.poker.cast.one = Some(One::new(who, None));
        } else if sit {
            self.sit_down(s);
        } else if all || resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.poker.casino.jump = Some(super::games_menu::Jump::Chapter(super::games_menu::Chapter::Poker));
        }
        // (They breathe, and the lamp flickers.)
        super::pace::ask(&ctx, if self.ui.anim_on { super::pace::PACE } else { Duration::from_millis(250) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn table(id: u64, players: usize, bots: usize, big_blind: u64) -> TableSummary {
        TableSummary {
            id,
            name: format!("Table {id}"),
            rules: pyr_poker::game::Rules { variant: pyr_poker::game::Variant::Holdem, limit: pyr_poker::game::Limit::NoLimit, small_blind: big_blind / 2, big_blind, ante: 0, seats: 6 },
            buy_in: Default::default(),
            players,
            bots,
            seats: 6,
            average_pot: 0,
            hands_per_hour: 0,
            names: (0..players).map(|i| format!("Player {i}")).collect(),
            people: Vec::new(),
            owner: String::new(),
        }
    }

    /// (Dec 25, the casino at 150% in Pyr's window as it first opens: "HOLD'EM · OMAHA · BOUNTY · …" and "80 XP t…".) What there's no room for is said in fewer
    /// words, all of them whole.
    #[test]
    fn said_in_fewer_words() {
        assert_eq!(fewer("HOLD'EM · OMAHA · BOUNTY · TOURNAMENTS")[1..], ["HOLD'EM · OMAHA · BOUNTY", "HOLD'EM · OMAHA", "HOLD'EM"]);
        assert_eq!(fewer("MAANIX AND GONZ ARE PLAYING NOW")[1..], ["MAANIX AND GONZ", "PLAYING NOW"]);
        assert_eq!(fewer("ONE TABLE OPEN"), ["ONE TABLE OPEN"]);
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let said = |w: f32| lobby::whole(&p, &["80 XP to level 2", "80 XP to go", "80 XP"], theme::bold_font(15.5), Color32::WHITE, w, 1);
            assert_eq!([200.0, 100.0, 60.0].map(|w| said(w).text().to_string()), ["80 XP to level 2", "80 XP to go", "80 XP"]);
            assert!(said(30.0).size().x <= 30.0);
            assert_eq!(lobby::clauses("Cash tables, sit & go and tournaments, with friends and bots")[1..], ["Cash tables, sit & go and tournaments", "Cash tables"]);
            // (It said "with friends and bots ·…" where there wasn't room for how many are open.)
            assert_eq!(lobby::clauses("Hold'em and Omaha, with bots · 3 open")[1..], ["Hold'em and Omaha, with bots", "Hold'em and Omaha"]);
            // (0.16.31: "Seize the cursed amulets. 243 way…".)
            assert_eq!(lobby::clauses("Seize the amulets. 243 ways, and the Curse. By Chimbita.")[1..], ["Seize the amulets. 243 ways, and the Curse.", "Seize the amulets. 243 ways.", "Seize the amulets."]);
            // (What's over a table where there isn't room for all of it: "Blackjack pays 3 to 2; double.", and "play in pairs or on …".)
            let over = |g: pyr_poker::casino::Game| lobby::clauses(g.pitch())[1..].iter().map(|w| w.to_string()).collect::<Vec<_>>();
            assert_eq!(over(pyr_poker::casino::Game::Blackjack), ["Beat the dealer to 21. Blackjack pays 3 to 2.", "Beat the dealer to 21."]);
            assert_eq!(over(pyr_poker::casino::Game::Domino), ["Double-nine Cuban dominoes for chips."]);
            assert_eq!(over(pyr_poker::casino::Game::Craps), ["The loudest table in the house."]);
            assert_eq!(over(pyr_poker::casino::Game::Baccarat), ["Player, Banker or Tie."]);
            // (A number after a colon stays with what it's a number of.)
            assert_eq!(lobby::clauses("The price on your head: 1,200 · bounties won: 3")[1..], ["The price on your head: 1,200"]);
        });
    }

    /// The nearer something is, the further it goes as the mouse moves: the table, whoever's in front, whoever's behind them, the wall.
    #[test]
    fn whats_near_moves_furthest() {
        let mut by_depth: Vec<(f32, f32)> = PLACES.iter().map(|(dx, _, far)| (dx.abs(), *far)).collect();
        by_depth.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(by_depth.windows(2).all(|w| w[0].1 >= w[1].1), "{by_depth:?}");
        assert!(TABLE_MOVES > by_depth[0].1 && by_depth[6].1 > WALL_MOVES);
    }

    /// Whoever I am is in the middle, nobody's there twice, no two are of one company, and it's somebody else tomorrow.
    #[test]
    fn another_few_each_day() {
        let all = Roster::default();
        let (house, me) = (all.front_seat(""), all.front_seat("whale"));
        // (Whoever's in the front seat here, or nobody anybody knows: the casino's own.)
        assert_eq!((house.key, me.key, all.front_seat("nobody").key), (avatars::FACE, "whale", avatars::FACE));
        let mut seen = HashSet::new();
        for day in 20_000..20_060u64 {
            for front in [house, me] {
                let them = round_the_table(&all, day, front, 7);
                assert_eq!(them.len(), 7);
                assert_eq!(them[0].key, front.key);
                assert_eq!(them.iter().map(|a| a.set).collect::<HashSet<_>>().len(), 7, "two of one company on day {day}");
                seen.extend(them.iter().map(|a| a.key));
            }
            assert_ne!(round_the_table(&all, day, house, 4)[1].key, round_the_table(&all, day + 1, house, 4)[1].key);
        }
        assert!(seen.len() > 50, "only {} of them ever turn up", seen.len());
        assert_eq!(round_the_table(&all, 3, house, 1).len(), 1);
        // Whoever's been taken out of the cast never turns up; and with a company or two gone, there are fewer.
        let out = |keys: Vec<&str>| Roster::of(&pyr_poker::roster::Cast { out: keys.into_iter().map(String::from).collect() });
        let some = out(vec!["fox", "shark", avatars::FACE]);
        assert!((20_000..20_400u64).all(|day| round_the_table(&some, day, some.front_seat(""), 7).iter().all(|a| !some.is_out(a.key))));
        let few = out(all.everybody().iter().filter(|a| a.set > Some(2)).map(|a| a.key).collect());
        assert_eq!(round_the_table(&few, 3, few.front_seat(""), 7).len(), 3);
    }

    /// Sit down goes where there's company and a seat I can pay for; one with no seat left isn't it, whoever has them.
    #[test]
    fn a_seat_with_company_first() {
        let all = [table(1, 0, 5, 100), table(2, 2, 3, 100), table(3, 6, 0, 100), table(4, 5, 0, 1_000_000), table(5, 3, 3, 100)];
        let on = |t: &[TableSummary], chips: u64, bots: bool| seat_for_me(t, chips, bots).map(|t| t.id);
        assert_eq!(on(&all, 100_000, false), Some(2));
        assert_eq!(on(&all[..1], 100_000, false), Some(1));
        assert_eq!(on(&all[4..], 100_000, false), None, "bots have the rest of it");
        assert_eq!(on(&all, 10, false), None, "a table I can't buy in at");
        assert_eq!(on(&[], 100_000, false), None);
        // (0.16.31: and a bot's, where they get up for people; people's never.)
        assert_eq!((on(&all, 100_000, true), on(&all[2..4], 100_000, true)), (Some(5), None));
    }

    /// The seat I'm offered: an empty one; with none, a bot's, one that's out of the hand first, and none that somebody's down for already.
    #[test]
    fn a_seat_for_me_at_a_table() {
        use pyr_poker::bots::Level;
        use pyr_poker::net::SeatView;
        let seat = |who: &str, bot: bool, hand: Option<bool>, coming: Option<&str>| {
            let s: SeatView = serde_json::from_value(serde_json::json!({
                "player": who, "name": who, "stack": 1000, "bot": bot.then_some(Level::Regular), "sitting_out": false, "level": 1, "card_back": "", "frame": "",
                "bet": 0, "in_hand": hand.is_some(), "folded": hand == Some(false), "all_in": false, "cards": [], "coming": coming.map(|c| (c, c)),
            }))
            .unwrap();
            Some(s)
        };
        let room = pyr_poker::room::Room::new(1, "Test", "ann", pyr_poker::game::Rules::holdem(5, 10, 6), Default::default()).unwrap();
        let table = |seats: Vec<Option<SeatView>>| pyr_poker::net::TableView { seats, ..room.view(None) };
        let full = vec![seat("ann", false, Some(true), None), seat("bot:1", true, Some(true), None), seat("bot:2", true, Some(false), Some("cat")), seat("bot:3", true, Some(false), None)];
        assert_eq!((free_seat(&table(full.clone()), "me", true), free_seat(&table(full.clone()), "me", false)), (Some(3), None));
        assert_eq!((free_seat(&table(full.clone()), "ann", true), free_seat(&table(full.clone()), "cat", true)), (None, None), "sitting here, or down for a seat");
        assert_eq!(free_seat(&table(full[..2].to_vec()), "me", true), Some(1), "in the hand, but the only one");
        assert_eq!(free_seat(&table([full, vec![None]].concat()), "me", true), Some(4), "an empty one first");
    }

    #[test]
    fn whats_going_on() {
        let name = |u: &str| format!("Player {}", u.trim_start_matches('u'));
        let on = |t: &[TableSummary]| going_on(t, "me", name);
        let with = |who: &[&str], t: TableSummary| TableSummary { people: who.iter().map(|u| u.to_string()).collect(), ..t };
        assert_eq!(on(&[]), (false, "HOLD'EM · OMAHA · BOUNTY · TOURNAMENTS".to_string()));
        assert_eq!(on(&[table(1, 0, 5, 100)]), (false, "ONE TABLE OPEN".to_string()));
        assert_eq!(on(&[with(&["u0"], table(1, 1, 5, 100))]), (true, "PLAYER 0 IS PLAYING NOW".to_string()));
        assert_eq!(on(&[with(&["u0", "u1"], table(1, 2, 0, 100)), with(&["u0"], table(2, 1, 0, 100))]).1, "PLAYER 0 AND PLAYER 1 ARE PLAYING NOW", "each once");
        // (Me by myself with bots: my seat, not somebody playing.)
        assert_eq!(on(&[with(&["me"], table(1, 1, 3, 100))]), (true, "YOU'VE A SEAT AT TABLE 1".to_string()));
        assert_eq!(on(&[with(&["me"], table(1, 1, 3, 100)), with(&["me"], table(2, 1, 3, 100))]).1, "YOU'VE A SEAT AT 2 TABLES");
        assert_eq!(on(&[with(&["me", "u4"], table(1, 2, 3, 100))]).1, "PLAYER 4 IS PLAYING NOW");
        assert_eq!((my_seat(&[table(1, 1, 3, 100), with(&["u4", "me"], table(2, 2, 3, 100))], "me"), my_seat(&[table(1, 1, 3, 100)], "me")), (Some(2), None));
        // (An older server doesn't say who's a bot: how many people there are, then, and their names where there are no bots.)
        assert_eq!(on(&[table(1, 2, 3, 100)]), (true, "2 AT THE TABLES NOW".to_string()));
        assert_eq!(on(&[table(1, 1, 0, 100)]).1, "PLAYER 0 IS PLAYING NOW");
    }
}
