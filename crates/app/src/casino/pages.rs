//! The casino's other pages in the lobby's look (0.16.29): the VIP Club, the leaderboard and my own page. Each has its picture and its name at
//! the top, what matters most on it big, and nothing on it smaller than can be read from a chair.

use std::time::Duration;

use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Sense, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_poker::bots::Level;
use pyr_poker::levels;
use pyr_poker::net::{RecordView, ToServer};
use pyr_poker::progress::{ACHIEVEMENTS, Achievement, COSMETICS, Cosmetic, Kind, Unlock};
use pyr_poker::rating::Tier;

use super::levels::{percent, tier_color};
use super::lobby::{self, GAP, SIDE, fitted, part_head};
use super::look::{self, ROUND};
use super::{chips, chips_text, col, mix, sharp};
use crate::app::PyrApp;
use crate::poker::cards::{Faces, count};
use crate::poker::{cards, cast, felt, rank, table};
use crate::theme;

/// Room on a page: `h` high, all across but its edges.
pub(crate) fn room(ui: &mut egui::Ui, h: f32, what: impl FnOnce(&mut egui::Ui, Rect)) {
    ui.horizontal(|ui| {
        ui.add_space(SIDE);
        let w = (ui.available_width() - SIDE).max(320.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        what(ui, r);
    });
}

/// The `i`th of `n` things side by side in `r`, `GAP` between them.
pub(crate) fn side_by_side(r: Rect, n: usize, i: usize) -> Rect {
    let w = (r.width() - (n - 1) as f32 * GAP) / n as f32;
    Rect::from_min_size(pos2(r.left() + i as f32 * (w + GAP), r.top()), vec2(w, r.height()))
}

/// A number and what it is under it, in the middle of `r`.
pub(crate) fn figure(p: &egui::Painter, r: Rect, much: &str, what: &str, metal: &look::Metal, size: f32) {
    let mut size = size;
    let wide = p.layout_no_wrap(much.to_string(), theme::display_font("anton", size), Color32::WHITE).size().x;
    if wide > r.width() - 16.0 {
        size *= (r.width() - 16.0) / wide;
    }
    look::metal(p, pos2(r.center().x, r.center().y - 12.0), Align2::CENTER_CENTER, much, theme::display_font("anton", size), metal, 0.35, None);
    let g = fitted(p, what, theme::font(14.5), col::MUTED, r.width() - 14.0, 1);
    p.galley(pos2(r.center().x - g.size().x / 2.0, r.bottom() - 20.0 - g.size().y / 2.0), g, col::MUTED);
}

// ---- The VIP Club ----

/// What a tier gives: how much of the house's edge comes back, how many times the daily chips, and what else there is with it.
struct Perks {
    back: String,
    daily: String,
    weekly: Option<&'static str>,
    with_it: String,
}

fn perks(i: usize) -> Perks {
    let name = levels::TIERS[i].0;
    let felt = matches!(i, 3 | 5 | 8);
    Perks {
        back: percent(levels::ember_bp(i)),
        daily: format!("×{:.2}", levels::daily_x100(i) as f64 / 100.0),
        weekly: (i > 0).then_some("+20%"),
        with_it: if i == 0 { "Where everybody starts.".into() } else { format!("A chest of 100,000 chips when you get there, and the {name} frame{} for your seat.", if felt { " and felt" } else { "" }) },
    }
}

/// How far through my tier I am (0 to 1), by experience.
fn through_tier(xp: u64, t: usize) -> f32 {
    let from = levels::xp_for(levels::tier_levels(t).0);
    let Some(next) = levels::TIERS.get(t + 1) else { return 1.0 };
    let to = levels::xp_for(next.1);
    (xp.saturating_sub(from) as f32 / to.saturating_sub(from).max(1) as f32).clamp(0.0, 1.0)
}

/// How high a tier's panel is.
const PANEL: f32 = 216.0;
/// The two pages' heads: their pictures, and what of them is kept in sight.
const VIP: (&str, (f32, f32)) = ("head-vip", (0.80, 0.5));
const LEADERS: (&str, (f32, f32)) = ("head-leaders", (0.74, 0.5));
const LEADERS_HIGH: f32 = 220.0;
/// The medals are ten side by side in one picture.
const MEDALS: u32 = levels::TIERS.len() as u32;

/// How high the VIP Club's head is on a page `w` wide, and whether what there is to take is side by side on it.
fn vip_high(w: f32) -> (f32, bool) {
    let beside = w >= 48.0 + 2.0 * 320.0 + 12.0;
    (if beside { 240.0 } else { 318.0 }, beside)
}

/// Where the `k`th of the two is on it.
fn to_take(r: Rect, beside: bool, k: usize) -> Rect {
    let wide = if beside { ((r.width() - 60.0) / 2.0).min(410.0) } else { (r.width() - 48.0).min(440.0) };
    let first = pos2(r.left() + 24.0, r.bottom() - 20.0 - 70.0);
    Rect::from_min_size(if beside { first + vec2(k as f32 * (wide + 12.0), 0.0) } else { first - vec2(0.0, (1 - k) as f32 * 80.0) }, vec2(wide, 70.0))
}

/// What's said of it there, on a head `w` wide: on the three lines there's room for over what there is to take. (In a small window its last word was under that.)
fn vip_words(p: &egui::Painter, w: f32, beside: bool) -> std::sync::Arc<egui::Galley> {
    let ways = lobby::clauses("Play anything here and you level up. Every ten levels there's a new tier, and each one gives you more back.");
    lobby::whole(p, &ways, theme::font(16.5), col::TEXT, (w * if beside { 0.46 } else { 0.5 }).clamp(250.0, 460.0), 3)
}

/// How many of the ten medals are in a row of the road, `w` wide.
fn on_the_road(w: f32) -> usize {
    if w >= 920.0 { levels::TIERS.len() } else { 5 }
}

/// How big the `i`th of them is there, each with `room` of its own.
fn medal(room: f32, i: usize, here: bool) -> f32 {
    (room * 0.80).min(if here { 104.0 } else { 84.0 }) * lobby::WEIGHT[i]
}

/// Has these two pages' pictures made while the lobby's looked at (`w` is how wide all three are), to be there when they're come to.
pub(super) fn soon(p: &egui::Painter, w: f32, mine: usize) {
    let sized = |w: f32, h: f32| Rect::from_min_size(Pos2::ZERO, vec2(w, h));
    for ((name, focus), high) in [(VIP, vip_high(w).0), (LEADERS, LEADERS_HIGH)] {
        sharp::ready(p, name, (0, 1), lobby::art_at(sized(w, high), lobby::WIDE), focus);
    }
    for i in 0..levels::TIERS.len() {
        let big = medal(w / on_the_road(w) as f32, i, i == mine);
        sharp::ready(p, "tier-medals", (i as u32, MEDALS), sized(big, big), (0.5, 0.5));
    }
}

impl PyrApp {
    /// The Pyr VIP Club: the way through its ten tiers and where on it I am, what mine gives and what the next does, and all of them.
    pub(crate) fn vip_page(&mut self, ui: &mut egui::Ui, s: &ServerView, me: &RecordView) {
        // (Kept fresh: the lobby, and my record with it, is asked for every few seconds.)
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let mine = (me.tier as usize).min(9);
        let colour = tier_color(mine);
        // (What there is to take: a share of every bet, and the week's. Side by side where there's room.)
        let (high, beside) = vip_high(ui.available_width() - 2.0 * SIDE);
        room(ui, high, |ui, r| {
            let p = ui.painter().clone();
            self.feature(&p, r, VIP.0, VIP.1, "EARNED BY PLAYING", "PYR VIP CLUB", vip_words(&p, r.width(), beside), colour, 0.2);
            let at = |k: usize| to_take(r, beside, k);
            let head = format!("EMBER BACK · {}", percent(me.ember_bp));
            let about = "A share of the house's edge on everything you play, win or lose: the higher your tier, the bigger your share. Claim it any time.";
            if claim(ui, at(0), "ember", &head, Some(me.ember_back), &["chips back from every bet", "chips back"].map(String::from), about, col::EMBER) {
                self.engine.poker(&s.key, ToServer::ClaimEmber);
            }
            let (much, under) = if mine == 0 { (None, vec![format!("Yours from level {}, with {}", levels::TIERS[1].1, levels::TIERS[1].0)]) } else { (Some(me.weekly_ready), so_far(&chips_text(me.weekly_building))) };
            let about = "A fifth more on top of the week's Ember Back, yours once the week's over, from Ember up.";
            if claim(ui, at(1), "weekly", "WEEKLY BONUS", much, &under, about, colour) {
                self.engine.poker(&s.key, ToServer::ClaimWeekly);
            }
        });
        ui.add_space(20.0);
        self.tier_road(ui, me, mine);
        ui.add_space(10.0);
        // What I have, and what the next one brings (or one that's been picked on the road).
        let last = levels::TIERS.len() - 1;
        let other = self.poker.casino.vip_pick.filter(|i| *i != mine && *i <= last).or((mine < last).then_some(mine + 1));
        let w = ui.available_width() - 2.0 * SIDE;
        let two = other.is_some() && w >= 760.0;
        room(ui, if two || other.is_none() { PANEL } else { 2.0 * PANEL + GAP }, |ui, r| {
            let p = ui.painter().clone();
            let row = Rect::from_min_size(r.min, vec2(r.width(), PANEL));
            tier_panel(&p, if two { side_by_side(row, 2, 0) } else { row }, mine, "YOU HAVE", None);
            if let Some(i) = other {
                let from = levels::TIERS[i].1;
                let to_go = u64::from(from.saturating_sub(me.level));
                let head = if i < mine {
                    "YOU HAD".to_string()
                } else if i == mine + 1 {
                    format!("NEXT · {} TO GO", count(to_go, "LEVEL", "LEVELS"))
                } else {
                    format!("FROM LEVEL {from}")
                };
                tier_panel(&p, if two { side_by_side(row, 2, 1) } else { row.translate(vec2(0.0, PANEL + GAP)) }, i, &head, Some(mine));
            }
        });
        ui.add_space(26.0);
        part_head(ui, "Every tier", "What each one gives", None);
        for i in 0..levels::TIERS.len() {
            room(ui, 52.0, |ui, r| tier_row(ui.painter(), r, i, mine));
            ui.add_space(4.0);
        }
    }

    /// The ten medals on their road, lit as far as I've come.
    fn tier_road(&mut self, ui: &mut egui::Ui, me: &RecordView, mine: usize) {
        let n = levels::TIERS.len();
        let w = ui.available_width() - 2.0 * SIDE;
        let per = on_the_road(w);
        let down = n.div_ceil(per);
        let (high, k) = (168.0, through_tier(me.xp, mine));
        room(ui, high * down as f32, |ui, r| {
            let t = ui.input(|i| i.time) as f32;
            let p = ui.painter().clone();
            let cw = r.width() / per as f32;
            let at = |i: usize| pos2(r.left() + ((i % per) as f32 + 0.5) * cw, r.top() + (i / per) as f32 * high + 62.0);
            // The road under them.
            for i in 0..n - 1 {
                if (i + 1) % per == 0 {
                    continue;
                }
                let (a, b) = (at(i), at(i + 1));
                let line = Rect::from_min_max(pos2(a.x, a.y - 5.0), pos2(b.x, b.y + 5.0));
                look::fill(&p, line, 5.0, 1, |_, y| mix(Color32::from_rgb(10, 6, 7), Color32::from_rgb(46, 31, 26), y));
                look::rim(&p, line, 5.0, 1.0, |_, out, _| col::GOLD_DARK.gamma_multiply(0.55 + 0.25 * out.y));
                let done = if i < mine { 1.0 } else if i == mine { k } else { 0.0 };
                if done > 0.0 {
                    let full = Rect::from_min_max(line.min, pos2(line.left() + line.width() * done, line.bottom())).shrink2(vec2(0.0, 2.0));
                    let (c0, c1) = (tier_color(i), tier_color(i + 1));
                    look::fill(&p, full, 2.5, 12, |x, y| mix(mix(c0, c1, x * done), Color32::WHITE, 0.35 * (1.0 - y)));
                    if i == mine {
                        super::radial(&p, pos2(full.right(), full.center().y), 16.0, mix(c1, Color32::WHITE, 0.4).gamma_multiply(0.8), Color32::TRANSPARENT);
                    }
                }
            }
            for i in 0..n {
                let c = at(i);
                let cell = Rect::from_center_size(c + vec2(0.0, 22.0), vec2(cw - 6.0, high - 10.0));
                let resp = ui.interact(cell, ui.id().with(("tier", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
                let (here, next, reached) = (i == mine, i == mine + 1, i <= mine);
                let tc = tier_color(i);
                let big = medal(cw, i, here) * (1.0 + 0.05 * hot);
                if here || next {
                    let beat = if next { 0.6 + 0.4 * (t * 2.6).sin() } else { 1.0 };
                    super::radial(&p, c, big * 0.85, tc.gamma_multiply(0.38 * beat), Color32::TRANSPARENT);
                }
                let tint = if reached { Color32::WHITE } else if next { Color32::from_gray(225) } else { Color32::from_gray((158.0 + 80.0 * hot) as u8) };
                sharp::draw(&p, "tier-medals", (i as u32, MEDALS), Rect::from_center_size(c, vec2(big, big)), (0.5, 0.5), 0.0, tint);
                let y = c.y + 66.0;
                let name = fitted(&p, levels::TIERS[i].0, theme::bold_font(if here { 17.5 } else { 16.0 }), if reached || next { mix(tc, Color32::WHITE, 0.25) } else { col::MUTED }, cw - 6.0, 1);
                p.galley(pos2(c.x - name.size().x / 2.0, y - name.size().y / 2.0), name, tc);
                let under = if here { "You're here".to_string() } else { format!("Level {}", levels::TIERS[i].1) };
                p.text(pos2(c.x, y + 21.0), Align2::CENTER_CENTER, under, theme::font(14.0), if here { col::TEXT } else { col::MUTED });
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, levels::TIERS[i].0));
                if resp.clicked() {
                    self.poker.casino.vip_pick = Some(i);
                }
            }
        });
    }
}

/// What's come together for next week, beside this week's chips.
fn so_far(much: &str) -> Vec<String> {
    vec![format!("chips · {much} so far for next week"), format!("chips · {much} so far"), "chips".into()]
}

/// Something that builds up to be claimed: what it is, how much there is, and the way to take it. Whether it was taken.
#[allow(clippy::too_many_arguments)]
fn claim(ui: &mut egui::Ui, b: Rect, id: &str, head: &str, much: Option<u64>, under: &[String], about: &str, colour: Color32) -> bool {
    let p = ui.painter().clone();
    let ready = much.is_some_and(|n| n > 0);
    ui.interact(b, ui.id().with(("claim", id)), Sense::hover()).on_hover_text(about);
    look::fill(&p, b, 12.0, 1, |_, y| mix(look::TOP, look::FOOT, y).gamma_multiply(0.94));
    look::rim(&p, b, 12.0, 1.25, |_, _, _| mix(colour, col::GOLD_DARK, if ready { 0.1 } else { 0.5 }).gamma_multiply(if ready { 1.0 } else { 0.75 }));
    p.text(b.left_top() + vec2(16.0, 20.0), Align2::LEFT_CENTER, head, theme::display_font("bebas", 18.0), mix(colour, Color32::WHITE, 0.25));
    let btn = Rect::from_min_size(pos2(b.right() - 106.0, b.center().y - 22.0), vec2(92.0, 44.0));
    let mut x = b.left() + 16.0;
    if let Some(n) = much {
        let (words, size) = lobby::chips_there(&p, n, |s| theme::display_font("anton", s), (25.0, 18.0), btn.left() - 12.0 - x);
        x = look::metal(&p, pos2(x, b.top() + 48.0), Align2::LEFT_CENTER, &words, theme::display_font("anton", size), &look::GOLD, if ready { 0.7 } else { 0.0 }, None).right() + 10.0;
    }
    // (As much of what they are as there's room for beside them; a long number says it by itself.)
    let ways: Vec<&str> = under.iter().map(String::as_str).chain(much.map(|_| "")).collect();
    let g = lobby::whole(&p, &ways, theme::font(15.0), col::MUTED, if much.is_some() { btn.left() } else { b.right() } - 12.0 - x, 1);
    p.galley(pos2(x, b.top() + 49.0 - g.size().y / 2.0), g, col::MUTED);
    if ready {
        return look::gold_button(ui, btn, ("claim", id), "Claim", 16.5).clicked();
    }
    if much.is_some() {
        look::quiet_button(&p, btn, "Claim", 16.5);
    }
    false
}

/// What a tier gives, big; what's different from `than`'s in the fire's colours.
fn tier_panel(p: &egui::Painter, r: Rect, i: usize, head: &str, than: Option<usize>) {
    let tc = tier_color(i);
    look::panel(p, r, ROUND, tc, if than.is_none() { 0.35 } else { 0.0 });
    let m = Rect::from_center_size(r.left_top() + vec2(54.0, 48.0), vec2(70.0, 70.0) * lobby::WEIGHT[i]);
    super::radial(p, m.center(), 54.0, tc.gamma_multiply(0.30), Color32::TRANSPARENT);
    sharp::draw(p, "tier-medals", (i as u32, 10), m, (0.5, 0.5), 0.0, Color32::WHITE);
    let x = r.left() + 100.0;
    p.text(pos2(x, r.top() + 29.0), Align2::LEFT_CENTER, head, theme::display_font("bebas", 17.0), mix(tc, Color32::WHITE, 0.25));
    look::metal(p, pos2(x, r.top() + 58.0), Align2::LEFT_CENTER, &levels::TIERS[i].0.to_uppercase(), theme::display_font("anton", 27.0), &look::GOLD, 0.4, None);
    let (it, was) = (perks(i), than.map(perks));
    let new = |a: &str, b: Option<&str>| b.is_some_and(|b| a != b);
    let weekly = |p: &Perks| p.weekly.unwrap_or("none yet").to_string();
    let cells = [
        (it.back.clone(), "Ember Back", new(&it.back, was.as_ref().map(|w| w.back.as_str()))),
        (it.daily.clone(), "Daily chips", new(&it.daily, was.as_ref().map(|w| w.daily.as_str()))),
        (weekly(&it), "Weekly bonus", was.as_ref().is_some_and(|w| w.weekly != it.weekly)),
    ];
    let row = Rect::from_min_max(pos2(r.left() + 16.0, r.top() + 88.0), pos2(r.right() - 16.0, r.top() + 160.0));
    for (k, (much, what, is_new)) in cells.into_iter().enumerate() {
        let c = side_by_side(row, 3, k);
        look::fill(p, c, 10.0, 1, |_, y| mix(Color32::from_rgb(12, 7, 8), Color32::from_rgb(32, 20, 18), y));
        figure(p, c, &much, what, if is_new { &look::EMBER } else { &look::GOLD }, if much.len() > 6 { 19.0 } else { 26.0 });
    }
    let g = fitted(p, &it.with_it, theme::font(15.0), col::TEXT, r.width() - 36.0, 2);
    p.galley(pos2(r.left() + 18.0, r.bottom() - 28.0 - g.size().y / 2.0), g, col::TEXT);
}

/// A tier in the list of all of them.
fn tier_row(p: &egui::Painter, r: Rect, i: usize, mine: usize) {
    let (tc, here) = (tier_color(i), i == mine);
    if here {
        look::panel(p, r, 12.0, tc, 0.5);
    } else {
        look::fill(p, r, 12.0, 1, |_, _| stripe(i));
    }
    let m = Rect::from_center_size(r.left_center() + vec2(34.0, 0.0), vec2(42.0, 42.0) * lobby::WEIGHT[i].min(1.12));
    sharp::draw(p, "tier-medals", (i as u32, 10), m, (0.5, 0.5), 0.0, Color32::from_gray(if i <= mine { 255 } else { 150 }));
    let (first, last) = levels::tier_levels(i);
    let it = perks(i);
    let near = i <= mine + 1;
    p.text(pos2(r.left() + 66.0, r.center().y), Align2::LEFT_CENTER, levels::TIERS[i].0, theme::bold_font(17.0), if near { mix(tc, Color32::WHITE, 0.25) } else { col::MUTED });
    // (As many of the rest as there's room for.)
    let rest: [String; 5] = [
        if first == last { format!("Level {first}") } else { format!("Levels {first} to {last}") },
        format!("{} Ember Back", it.back),
        format!("Daily chips {}", it.daily),
        it.weekly.map_or(String::new(), |w| format!("Weekly {w}")),
        if i > 0 { "100,000 chest".into() } else { String::new() },
    ];
    let from = r.left() + 190.0;
    let shown = (((r.right() - from) / 172.0).floor().clamp(1.0, 5.0)) as usize;
    let step = (r.right() - from) / shown as f32;
    for (k, words) in rest.into_iter().take(shown).enumerate() {
        p.text(pos2(from + k as f32 * step, r.center().y), Align2::LEFT_CENTER, words, theme::font(15.5), if near { col::TEXT } else { col::MUTED });
    }
}

/// Rows in a list, one and the next.
pub(crate) fn stripe(i: usize) -> Color32 {
    Color32::from_rgb(28, 17, 16).gamma_multiply(if i.is_multiple_of(2) { 0.90 } else { 0.60 })
}

// ---- The leaderboard ----

/// Somebody on it: who, what they've got, and what's said of them.
struct Ranked {
    id: String,
    name: String,
    bot: Option<Level>,
    much: String,
    under: String,
    tier: Option<Tier>,
    mine: bool,
}

/// What a kind of bot's called, and its colour.
fn bot_tag(l: Level) -> (&'static str, Color32) {
    match l {
        Level::Genius => ("SHARK BOT", Color32::from_rgb(0x7a, 0x4a, 0xe0)),
        Level::Shark => ("EXPERT BOT", Color32::from_rgb(0xc4, 0x34, 0x3e)),
        Level::Hard => ("HARD BOT", Color32::from_rgb(0xc8, 0x6a, 0x1a)),
        Level::Regular => ("MEDIUM BOT", Color32::from_rgb(0x3d, 0x5f, 0xc4)),
        Level::Rookie => ("EASY BOT", Color32::from_rgb(0x2f, 0x8a, 0x52)),
    }
}

/// The first three's metals.
const PLACES: [Color32; 3] = [Color32::from_rgb(0xff, 0xc8, 0x3e), Color32::from_rgb(0xcf, 0xd8, 0xe4), Color32::from_rgb(0xd6, 0x8c, 0x50)];

impl PyrApp {
    /// Who's best at poker (by rating, bots too), or who has the most chips.
    pub(crate) fn leaderboard(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        let chips = self.poker.board_chips;
        room(ui, LEADERS_HIGH, |ui, r| {
            let p = ui.painter().clone();
            let about = if chips { "Whoever has the most chips on this server." } else { "Beat good players and your rating (MMR) climbs. The bots are on it too." };
            let g = p.layout(about.into(), theme::font(16.5), col::TEXT, (r.width() * 0.42).clamp(250.0, 440.0));
            self.feature(&p, r, LEADERS.0, LEADERS.1, if chips { "THE RICHEST" } else { "THE BEST AT POKER" }, "LEADERBOARD", g, col::GOLD, 0.2);
            for (i, (what, name)) in [(false, "Poker rating"), (true, "Most chips")].into_iter().enumerate() {
                let b = Rect::from_min_size(pos2(r.left() + 26.0 + i as f32 * 154.0, r.bottom() - 20.0 - 44.0), vec2(144.0, 44.0));
                let hit = if chips == what { look::gold_button(ui, b, ("board", i), name, 16.0) } else { look::dark_button(ui, b, ("board", i), name, 16.0) };
                if hit.clicked() && chips != what {
                    self.poker.board_chips = what;
                    if what {
                        self.engine.poker(&s.key, ToServer::Leaderboard);
                    }
                }
            }
        });
        ui.add_space(18.0);
        let say = |ui: &mut egui::Ui, words: &str| {
            room(ui, 90.0, |ui, r| {
                ui.painter().text(r.center(), Align2::CENTER_CENTER, words, theme::font(16.5), col::MUTED);
            })
        };
        let me = s.me.as_ref().map(|m| m.user_id.clone()).unwrap_or_default();
        let all: Vec<Ranked> = if chips {
            let Some(rows) = s.poker.leaderboard.clone() else { return say(ui, "Counting everybody's chips…") };
            let best = |b: &str| if b.is_empty() { String::new() } else { format!(" · best hand {b}") };
            rows.into_iter()
                .map(|r| Ranked { mine: r.uid == me, much: chips_text(r.chips), under: format!("Level {} · {}{}", r.level, count(r.hands, "hand", "hands"), best(&r.best_hand)), id: r.uid, name: r.name, bot: None, tier: None })
                .collect()
        } else {
            if !s.has(pyr_proto::control::CASINO_012_FEATURE) {
                return say(ui, "Ratings come when this server's Pyr is updated to 0.12.");
            }
            // (Asked for every ten seconds while it shows.)
            if self.poker.ratings_asked.is_none_or(|t| t.elapsed().as_secs() >= 10) {
                self.poker.ratings_asked = Some(std::time::Instant::now());
                self.engine.poker(&s.key, ToServer::Ratings);
            }
            let Some(rows) = s.poker.ratings.clone() else { return say(ui, "Finding everybody's rating…") };
            rows.into_iter()
                .map(|r| {
                    let tier = Tier::of(r.mmr as f64);
                    // (A bot: how it plays, too.)
                    let kind = r.bot.map(|_| format!(" · {}", rank::kind_name(pyr_poker::bots::persona::of(&r.name).kind))).unwrap_or_default();
                    let played = format!("{} · {}", count(r.tourneys as u64, "tournament", "tournaments"), count(r.hands as u64, "hand", "hands"));
                    Ranked { mine: r.id == me, much: chips_text(r.mmr as u64), under: format!("{}{}{kind} · {played}", tier.name(), if r.placing { " (placing)" } else { "" }), id: r.id, name: r.name, bot: r.bot, tier: Some(tier) }
                })
                .collect()
        };
        if all.is_empty() {
            return say(ui, "Play a hand and you're the first on it.");
        }
        // The first three stand on the steps; the rest are under them, in order.
        let w = ui.available_width() - 2.0 * SIDE;
        let steps = all.len() >= 3 && w >= 700.0;
        if steps {
            room(ui, 252.0, |ui, r| {
                for (place, slot, h) in [(0usize, 1usize, 252.0), (1, 0, 230.0), (2, 2, 216.0)] {
                    let c = side_by_side(r, 3, slot);
                    self.on_a_step(ui, s, &all[place], place, Rect::from_min_max(pos2(c.left(), c.bottom() - h), c.max));
                }
            });
            ui.add_space(16.0);
        }
        // (And where I am, when that's further down than anybody'd look.)
        if let Some(i) = all.iter().position(|w| w.mine).filter(|i| *i >= 10) {
            room(ui, 62.0, |ui, r| self.ranked_row(ui, s, &all[i], i, r));
            ui.add_space(14.0);
        }
        for (i, who) in all.iter().enumerate().skip(if steps { 3 } else { 0 }) {
            room(ui, 62.0, |ui, r| self.ranked_row(ui, s, who, i, r));
            ui.add_space(5.0);
        }
    }

    /// Somebody's face: a bot's its character's, a person's their picture.
    fn ranked_face(&mut self, ui: &egui::Ui, s: &ServerView, who: &Ranked, at: Pos2, r: f32) {
        let p = ui.painter();
        match who.bot {
            Some(level) => cast::bot_face(p, at, r, &who.name, level),
            None => {
                let ctx = ui.ctx().clone();
                let face = self.face(&ctx, s, &who.id);
                p.circle_filled(at + vec2(0.0, 2.0), r + 3.5, Color32::from_black_alpha(110));
                p.circle_filled(at, r + 2.5, Color32::from_rgb(0x6e, 0x52, 0x3c));
                crate::app::avatar(p, at, r, &who.id, &who.name, false, look::FOOT, face);
            }
        }
    }

    fn on_a_step(&mut self, ui: &mut egui::Ui, s: &ServerView, who: &Ranked, place: usize, c: Rect) {
        let p = ui.painter().clone();
        let t = ui.input(|i| i.time);
        let metal = PLACES[place];
        look::panel(&p, c, ROUND, metal, if who.mine { 0.9 } else if place == 0 { 0.6 } else { 0.25 });
        let r = if place == 0 { 48.0 } else { 38.0 };
        let at = pos2(c.center().x, c.top() + 32.0 + r);
        super::radial(&p, at, r * 2.1, metal.gamma_multiply(if place == 0 { 0.40 } else { 0.24 }), Color32::TRANSPARENT);
        p.circle_filled(at, r + 5.0, mix(metal, Color32::BLACK, 0.15));
        self.ranked_face(ui, s, who, at, r);
        // The place, on a disc of its metal at their shoulder.
        let d = at + vec2(r * 0.90, r * 0.66);
        let disc = Rect::from_center_size(d, vec2(34.0, 34.0));
        p.circle_filled(d + vec2(0.0, 2.0), 18.0, Color32::from_black_alpha(150));
        look::fill(&p, disc, 17.0, 10, |x, y| mix(mix(mix(metal, Color32::WHITE, 0.45), mix(metal, Color32::BLACK, 0.30), y), Color32::WHITE, 0.8 * look::sheen(disc, x, y)));
        look::rim(&p, disc, 17.0, 1.25, |_, out, _| mix(mix(metal, Color32::BLACK, 0.6), Color32::WHITE, 0.4 - 0.4 * out.y));
        p.text(d + vec2(0.0, 0.5), Align2::CENTER_CENTER, (place + 1).to_string(), theme::bold_font(18.0), look::INK);
        let y = at.y + r + 26.0;
        let name = fitted(&p, &who.name, theme::bold_font(if place == 0 { 20.0 } else { 18.0 }), if who.mine { col::GOLD2 } else { col::TEXT }, c.width() - 24.0, 1);
        p.galley(pos2(c.center().x - name.size().x / 2.0, y - name.size().y / 2.0), name, col::TEXT);
        let mut middle = c.center().x;
        if let Some(tier) = who.tier {
            middle += 14.0;
            let wide = p.layout_no_wrap(who.much.clone(), theme::display_font("anton", 26.0), Color32::WHITE).size().x;
            rank::emblem(&p, pos2(middle - wide / 2.0 - 20.0, y + 30.0), 12.0, tier);
        }
        look::metal(&p, pos2(middle, y + 30.0), Align2::CENTER_CENTER, &who.much, theme::display_font("anton", 26.0), &look::GOLD, 0.5, if place == 0 { look::gleam(t, 6.0, 2.0) } else { None });
        // (As much of it as there's room for in whole parts: a trapper's number of hands was cut off in the middle.)
        let under = lobby::whole(&p, &lobby::clauses(&who.under), theme::font(13.5), col::MUTED, c.width() - 20.0, 1);
        p.galley(pos2(c.center().x - under.size().x / 2.0, y + 57.0 - under.size().y / 2.0), under, col::MUTED);
    }

    fn ranked_row(&mut self, ui: &mut egui::Ui, s: &ServerView, who: &Ranked, i: usize, r: Rect) {
        let p = ui.painter().clone();
        if who.mine {
            look::panel(&p, r, 12.0, col::GOLD, 0.6);
        } else {
            look::fill(&p, r, 12.0, 1, |_, _| stripe(i));
        }
        p.text(r.left_center() + vec2(30.0, 0.0), Align2::CENTER_CENTER, (i + 1).to_string(), theme::display_font("anton", 21.0), PLACES.get(i).copied().unwrap_or(col::MUTED));
        self.ranked_face(ui, s, who, r.left_center() + vec2(78.0, 3.0), 20.0);
        let x = r.left() + 112.0;
        let much = look::metal(&p, pos2(r.right() - 20.0, r.center().y), Align2::RIGHT_CENTER, &who.much, theme::display_font("anton", 24.0), &look::GOLD, 0.0, None);
        let mut end = much.left() - 14.0;
        if let Some(tier) = who.tier {
            rank::emblem(&p, pos2(much.left() - 20.0, r.center().y), 12.0, tier);
            end -= 34.0;
        }
        let room = (end - x).max(60.0);
        let name = fitted(&p, &who.name, theme::bold_font(17.5), if who.mine { col::GOLD2 } else { col::TEXT }, room, 1);
        let nw = name.size().x;
        p.galley(pos2(x, r.center().y - 11.0 - name.size().y / 2.0), name, col::TEXT);
        if let Some((words, colour)) = who.bot.map(bot_tag)
            && nw + 110.0 < room
        {
            look::tag(&p, pos2(x + nw + 10.0, r.center().y - 22.5), words, colour, Color32::WHITE);
        }
        let under = lobby::whole(&p, &lobby::clauses(&who.under), theme::font(14.5), col::MUTED, room, 1);
        p.galley(pos2(x, r.center().y + 13.0 - under.size().y / 2.0), under, col::MUTED);
    }
}

// ---- My own page ----

impl PyrApp {
    pub(crate) fn profile(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        let Some(me) = s.poker.me.clone() else { return };
        if s.has(pyr_proto::control::CASINO_012_FEATURE) {
            room(ui, 214.0, |ui, r| rank_climb(ui.painter(), r, &me, ui.input(|i| i.time)));
            ui.add_space(24.0);
        }
        // What I've done.
        let share = |a: u64, b: u64| a.checked_mul(100).and_then(|n| n.checked_div(b)).map_or("—".into(), |n| format!("{n}%"));
        let numbers: [(String, &str, &str); 7] = [
            (chips_text(me.hands), "Hands played", ""),
            (share(me.hands_won, me.hands), "Hands won", "Of the hands you were dealt"),
            (share(me.showdowns_won, me.showdowns), "Showdowns won", "When the cards were turned over"),
            (share(me.vpip, me.hands), "Hands you play", "How often you put chips in before the flop (VPIP)"),
            (share(me.pfr, me.hands), "Hands you raise", "How often you raise before the flop (PFR)"),
            (chips_text(me.biggest_pot), "Biggest pot", ""),
            (if me.best_hand.is_empty() { "—".into() } else { me.best_hand.clone() }, "Best hand", ""),
        ];
        part_head(ui, "Your numbers", "At the poker tables", None);
        let w = ui.available_width() - 2.0 * SIDE;
        let per = ((w + GAP) / 176.0).floor().clamp(2.0, 7.0) as usize;
        let mut done = 0;
        for n in lobby::rows(numbers.len(), per) {
            room(ui, 92.0, |ui, r| {
                for k in 0..n {
                    let (much, what, about) = &numbers[done + k];
                    let c = side_by_side(r, n, k);
                    let p = ui.painter().clone();
                    look::panel(&p, c, 14.0, col::GOLD, 0.0);
                    figure(&p, c.shrink2(vec2(4.0, 0.0)), much, what, &look::GOLD, if much.len() > 9 { 20.0 } else { 29.0 });
                    if !about.is_empty() {
                        ui.interact(c, ui.id().with(("number", done + k)), Sense::hover()).on_hover_text(*about);
                    }
                }
            });
            done += n;
            ui.add_space(GAP);
        }
        ui.add_space(12.0);
        if self.plays_as(s).is_some() {
            part_head(ui, "Who you play as", "Everyone at the table sees them", None);
            ui.add_space(6.0);
            room(ui, 92.0, |ui, r| {
                ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| self.who_i_am(ui, s, r.width().min(760.0)));
            });
            ui.add_space(26.0);
        }
        let got = |id: &str| me.achievements.iter().any(|x| x == id);
        let all = to_be_had(s, &me.achievements);
        part_head(ui, "Achievements", &format!("{} of {}", all.iter().filter(|a| got(a.id)).count(), all.len()), None);
        let per = ((w + GAP) / ACHIEVEMENT).floor().clamp(1.0, 5.0) as usize;
        for row in all.chunks(per) {
            room(ui, 78.0, |ui, r| {
                for (k, a) in row.iter().enumerate() {
                    achievement(ui.painter(), side_by_side(r, per, k), a, got(a.id));
                }
            });
            ui.add_space(10.0);
        }
        ui.add_space(16.0);
        part_head(ui, "Looks", if self.poker.casino.store.here { "Unlocked by playing. The store has some of its own" } else { "Unlocked by playing" }, None);
        room(ui, 30.0, |ui, r| {
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "Card faces", theme::bold_font(16.5), col::TEXT);
        });
        // (Three across where each has the room for what it says; two and one under them where there isn't.)
        let across = if w >= 3.0 * 300.0 + 2.0 * GAP { 3 } else { 2 };
        for row in Faces::ALL.chunks(across) {
            room(ui, 180.0, |ui, r| {
                let size = vec2(((r.width() - (across - 1) as f32 * GAP) / across as f32).min(480.0), r.height());
                for (k, faces) in row.iter().enumerate() {
                    self.card_faces(ui, &me, *faces, Rect::from_min_size(r.min + vec2(k as f32 * (size.x + GAP), 0.0), size));
                }
            });
            ui.add_space(GAP);
        }
        ui.add_space(8.0);
        for (kind, title) in [(Kind::Felt, "Table felt"), (Kind::CardBack, "Card back"), (Kind::Chips, "Chips"), (Kind::Frame, "Picture frame"), (Kind::Fire, "Your fire, all in"), (Kind::Light, "Your light, when you win")] {
            // (What's only in the store is here where there's a store, or once it's mine; and a kind there's only one of to pick isn't one to pick.)
            let store = Self::in_the_store(s);
            let these: Vec<&Cosmetic> = COSMETICS.iter().filter(|c| c.kind == kind && (store || !matches!(c.unlock, Unlock::Store) || me.unlocked.iter().any(|u| u == c.id))).collect();
            if these.len() < 2 {
                continue;
            }
            room(ui, 30.0, |ui, r| {
                ui.painter().text(r.left_center(), Align2::LEFT_CENTER, title, theme::bold_font(16.5), col::TEXT);
            });
            let per = ((w + GAP) / (LOOK.x + GAP)).floor().max(2.0) as usize;
            let mut from = 0;
            for n in lobby::rows(these.len(), per) {
                room(ui, LOOK.y, |ui, r| {
                    for (k, c) in these[from..from + n].iter().enumerate() {
                        self.a_look(ui, s, &me, c, Rect::from_min_size(r.min + vec2(k as f32 * (LOOK.x + GAP), 0.0), LOOK));
                    }
                });
                from += n;
                ui.add_space(GAP);
            }
            ui.add_space(8.0);
        }
        part_head(ui, "At the table", "How it works for you", None);
        let (mut four, mut odds, mut talk) = (self.poker.four_color, !self.poker.hide_odds, !self.poker.bots_quiet);
        let v13 = s.has(pyr_proto::control::CASINO_013_FEATURE);
        let was = self.engine.auto_muck();
        let mut muck = was;
        let two = w >= 760.0;
        let mut all: Vec<(&mut bool, &str, &str)> = vec![
            (&mut four, "Four-color deck", "Clubs green, diamonds blue"),
            (&mut odds, "Hand strength meter", "Your chance of winning, as you play"),
            (&mut talk, "Bots' table talk", "Trash talk, mostly friendly. Only about what everyone saw."),
        ];
        if v13 {
            all.push((&mut muck, "Auto-muck", "A hand that can't win goes in face down. You can still show it after."));
        }
        for (n, row) in all.chunks_mut(if two { 2 } else { 1 }).enumerate() {
            room(ui, 66.0, |ui, r| {
                for (k, (on, name, about)) in row.iter_mut().enumerate() {
                    look::switch(ui, if two { side_by_side(r, 2, k) } else { r }, ("mine", n, k), on, name, about);
                }
            });
            ui.add_space(10.0);
        }
        if four != self.poker.four_color {
            self.poker.casino.deck_set = Some((four, self.poker.faces));
        }
        (self.poker.four_color, self.poker.hide_odds, self.poker.bots_quiet) = (four, !odds, !talk);
        if muck != was {
            self.engine.set_auto_muck(muck);
        }
    }

    /// One of the decks there are to see cards in, a few of its cards fanned out: on, mine to pick, or what it takes. (It's what I see; the rest see
    /// their own.)
    fn card_faces(&mut self, ui: &mut egui::Ui, me: &RecordView, faces: Faces, r: Rect) {
        let (mine, on) = (faces.mine(Some(me)), self.poker.faces.here(Some(me)) == faces);
        let resp = ui.interact(r, ui.id().with(("card-faces", faces.kept())), Sense::click());
        let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered() && mine, 0.12);
        let p = &ui.painter().clone();
        look::panel(p, r, 14.0, col::GOLD, if on { 1.0 } else { 0.5 * hot });
        super::radial(p, pos2(r.center().x, r.top() + 74.0), 150.0, col::GOLD.gamma_multiply(if on { 0.16 } else { 0.07 + 0.08 * hot }), Color32::TRANSPARENT);
        // (A king, a queen, an ace, a jack and a number: hearts, spades, diamonds, clubs.)
        let card = vec2(76.0, 106.4);
        let step = ((r.width() - 32.0 - card.x) / 4.0).min(card.x + 6.0);
        let from = r.center().x - (card.x + 4.0 * step) / 2.0;
        for (i, (rank, suit)) in [(11, 2), (10, 3), (12, 1), (9, 0), (7, 2)].into_iter().enumerate() {
            let c = Rect::from_min_size(pos2(from + i as f32 * step, r.top() + 18.0), card);
            cards::of(faces, p, c, pyr_poker::cards::Card::new(rank, suit), self.poker.four_color, false);
        }
        // (And in fewer words, where there's no room for those.)
        let (name, about) = match faces {
            Faces::Sharp => ("Sharp", ["Big and clear, made to be read", "Big and clear"]),
            Faces::Classic => ("Classic", ["Like a printed deck", "As printed"]),
            Faces::Houses if mine => ("The Four Houses", ["Night, fire, gold and forest", "A house to a suit"]),
            // (Where they aren't counted yet, there's no winning it.)
            Faces::Houses if me.flushes.is_none() => ("The Four Houses", ["When this server's updated", "Once it's updated"]),
            Faces::Houses => ("The Four Houses", ["Win a flush in every suit", "A flush in each suit"]),
        };
        if !mine {
            // (Still to be seen: it's what there is to play for.)
            look::fill(p, r.shrink(1.5), 12.5, 1, |_, y| Color32::from_black_alpha((96.0 - 40.0 * y) as u8));
            let l = Rect::from_center_size(r.right_top() + vec2(-20.0, 20.0), vec2(26.0, 26.0));
            p.circle_filled(l.center(), 13.0, Color32::from_black_alpha(190));
            crate::icons::lock(p, l.shrink(6.0), col::GOLD2);
        }
        let right = if let (false, Some(got)) = (mine, me.flushes) {
            four_suits(p, pos2(r.right() - 18.0, r.bottom() - 25.0), got)
        } else {
            let words = if on { "On" } else if mine { "Use these" } else { "" };
            p.text(pos2(r.right() - 18.0, r.bottom() - 25.0), Align2::RIGHT_CENTER, words, theme::bold_font(14.5), if on { col::WIN } else { super::mix(col::MUTED, Color32::WHITE, hot) }).left()
        };
        let room = right - 14.0 - (r.left() + 18.0);
        for (y, words, font, ink) in [(34.0, [name; 2], theme::bold_font(16.5), if on { col::GOLD2 } else { col::TEXT }), (15.0, about, theme::font(14.0), col::MUTED)] {
            let g = lobby::whole(p, &words, font, ink, room, 1);
            p.galley(pos2(r.left() + 18.0, r.bottom() - y - g.size().y / 2.0), g, ink);
        }
        let resp = if mine {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp.on_hover_text(match me.flushes {
                None => "Won with a flush in every suit, once this server's Pyr is a newer one".to_string(),
                Some(got) => format!("Win a pot with a flush in every one of the four suits, and these are yours. {}", still_to_win(got)),
            })
        };
        if resp.clicked() && mine && !on {
            self.poker.faces = faces;
            self.poker.casino.deck_set = Some((self.poker.four_color, faces));
        }
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, mine, on, name));
    }

    /// A felt, a back, chips or a frame: on, mine to put on, or what it takes.
    fn a_look(&mut self, ui: &mut egui::Ui, s: &ServerView, me: &RecordView, c: &Cosmetic, r: Rect) {
        let have = me.unlocked.iter().any(|u| u == c.id);
        let on = wearing(me, c.kind) == c.id;
        let resp = ui.interact(r, ui.id().with(("look", c.id)), Sense::click());
        let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered() && have, 0.12);
        let p = &ui.painter().clone();
        look::panel(p, r, 14.0, col::GOLD, if on { 1.0 } else { 0.5 * hot });
        // It, as it is on a table.
        let mid = pos2(r.center().x, r.top() + 58.0);
        super::radial(p, mid, 62.0, col::GOLD.gamma_multiply(if on { 0.16 } else { 0.07 + 0.08 * hot }), Color32::TRANSPARENT);
        match c.kind {
            Kind::Felt => felt::little(p, mid, 58.0, 34.0, c.id),
            Kind::CardBack => {
                let card = Rect::from_center_size(mid, vec2(54.0, 76.0));
                p.add(egui::epaint::RectShape::filled(card.translate(vec2(0.0, 4.0)), CornerRadius::same(6), Color32::from_black_alpha(170)).with_blur_width(10.0));
                cards::back(p, card, c.id);
            }
            Kind::Chips => {
                for (x, chips) in [(-31.0, &[1_000u64, 1_000, 1_000][..]), (31.0, &[25, 25][..]), (0.0, &[500, 500, 500, 500][..])] {
                    chips::stack(p, mid + vec2(x, if x == 0.0 { 15.0 } else { 4.0 }), 21.0, chips, chips::STEP, c.id);
                }
            }
            Kind::Frame => {
                let ring = table::frame_color(c.id).unwrap_or(Color32::from_rgb(0x6a, 0x54, 0x46));
                self.me_in_a_ring(ui, s, mid + vec2(0.0, 6.0), 32.0, ring, hot);
                // (One that isn't still, over the same.)
                if matches!(c.unlock, Unlock::Store) {
                    crate::poker::looks::ring(p, mid + vec2(0.0, 6.0), 39.0, 7.0, c.id, ring, ui.input(|i| i.time) as f32);
                }
            }
            Kind::Fire | Kind::Light => {
                let who = self.worn_by(s);
                let at = Rect::from_center_size(mid, vec2(r.width() - 12.0, 104.0));
                super::store::look_shown(&p.with_clip_rect(r.shrink(2.0).intersect(p.clip_rect())), at, c.id, who, hot, ui.input(|i| i.time) as f32);
            }
            // (Those are above, with a few of their cards: `card_faces`.)
            Kind::Deck => {}
        }
        if !have {
            // (Still to be seen: it's what there is to play for.)
            look::fill(p, r.shrink(1.5), 12.5, 1, |_, y| Color32::from_black_alpha((118.0 - 60.0 * y) as u8));
            let l = Rect::from_center_size(r.right_top() + vec2(-20.0, 20.0), vec2(26.0, 26.0));
            p.circle_filled(l.center(), 13.0, Color32::from_black_alpha(190));
            crate::icons::lock(p, l.shrink(6.0), col::GOLD2);
        }
        let ink = if on { col::GOLD2 } else if have { col::TEXT } else { col::MUTED };
        let name = fitted(p, c.name, theme::bold_font(15.5), ink, r.width() - 12.0, 1);
        p.galley(pos2(r.center().x - name.size().x / 2.0, r.bottom() - 36.0 - name.size().y / 2.0), name, ink);
        let under = if on { "You're using it".to_string() } else if have { "Click to use it".to_string() } else { takes(&c.unlock) };
        let under = fitted(p, &under, theme::font(14.0), if on { col::GOLD } else { col::MUTED }, r.width() - 12.0, 1);
        p.galley(pos2(r.center().x - under.size().x / 2.0, r.bottom() - 16.0 - under.size().y / 2.0), under, col::MUTED);
        let tip = if on { format!("{}: you're using it", c.name) } else if have { format!("{}: click to use it", c.name) } else { format!("{}: {}", c.name, c.unlock.describe()) };
        let resp = if have && !on { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
        if resp.on_hover_text(tip).clicked() && have {
            self.engine.poker(&s.key, ToServer::Equip { id: c.id.into() });
        }
    }

    /// Me, as I am at a table: whoever I'm playing as, or my own picture, in a ring of `ring`'s metal.
    pub(crate) fn me_in_a_ring(&mut self, ui: &egui::Ui, s: &ServerView, at: Pos2, r: f32, ring: Color32, hot: f32) {
        let p = ui.painter();
        if let Some(who) = self.plays_as(s).flatten() {
            cast::framed(p, who, at, r, ring, 7.0, hot);
            return;
        }
        let Some(me) = s.me.as_ref() else { return };
        let ctx = ui.ctx().clone();
        let face = self.face(&ctx, s, &me.user_id);
        p.circle_filled(at + vec2(0.0, 2.0), r + 3.5, Color32::from_black_alpha(110));
        crate::app::avatar(p, at, r, &me.user_id, &me.name, false, look::FOOT, face);
        look::ring(p, at, r + 5.0, 7.0, ring);
    }
}

/// How big a look's card is.
const LOOK: egui::Vec2 = vec2(146.0, 158.0);

/// The look of a kind I'm wearing: the one I picked, or everybody's first.
pub(super) fn wearing(me: &RecordView, kind: Kind) -> &str {
    let (mine, first) = match kind {
        Kind::Felt => (&me.felt, "felt_classic"),
        Kind::CardBack => (&me.card_back, "back_ember"),
        Kind::Chips => (&me.chip_set, "chips_classic"),
        Kind::Frame => (&me.frame, "frame_none"),
        Kind::Fire => (&me.fire, "fire_ember"),
        Kind::Light => (&me.light, "light_gold"),
        // (My own Pyr's to know: `Faces::here`.)
        Kind::Deck => return "",
    };
    if mine.is_empty() { first } else { mine }
}

/// The four suits by their number, and what each is lit in where one's been won with a flush.
pub(super) const SUITS: [&str; 4] = ["clubs", "diamonds", "hearts", "spades"];
pub(super) const LIT: [Color32; 4] = [Color32::from_rgb(0x4c, 0xd0, 0x7d), Color32::from_rgb(0xff, 0xb5, 0x4a), Color32::from_rgb(0xff, 0x5a, 0x5f), Color32::from_rgb(0xe8, 0xec, 0xf6)];

/// How wide the four of them are side by side.
pub(super) const FOUR_SUITS: f32 = 100.0;

/// The four suits side by side, their right edge's middle at `to`: the ones I've won with a flush in lit, the rest still to win. Where they begin.
pub(super) fn four_suits(p: &egui::Painter, to: Pos2, got: u8) -> f32 {
    const EACH: f32 = FOUR_SUITS / 4.0;
    for (i, suit) in [0u8, 1, 2, 3].into_iter().enumerate() {
        let c = pos2(to.x - EACH / 2.0 - i as f32 * EACH, to.y);
        let at = Rect::from_center_size(c, vec2(18.0, 18.0));
        if got & 1 << suit != 0 {
            let ink = LIT[suit as usize];
            super::radial(p, c, 17.0, ink.gamma_multiply(0.42), Color32::TRANSPARENT);
            cards::suit(p, at, suit, ink);
        } else {
            cards::suit(p, at, suit, Color32::from_white_alpha(84));
        }
    }
    to.x - FOUR_SUITS
}

/// Which suits I've still to win with a flush in.
pub(super) fn still_to_win(got: u8) -> String {
    let left: Vec<&str> = (0..4usize).rev().filter(|s| got & 1 << s == 0).map(|s| SUITS[s]).collect();
    match left.as_slice() {
        [] => "You've won all four.".into(),
        [one] => format!("Only {one} to go."),
        [all @ .., last] if left.len() < 4 => format!("Still to win: {} and {last}.", all.join(", ")),
        _ => "None of them yet.".into(),
    }
}

/// What a look takes, in a few words.
fn takes(u: &Unlock) -> String {
    match u {
        Unlock::Always => "Everybody's".into(),
        Unlock::Level(l) => format!("Level {l}"),
        Unlock::Achievement(a) => format!("Earn {}", pyr_poker::progress::achievement(a).map_or(*a, |a| a.name)),
        Unlock::Prize => "From a prize box".into(),
        Unlock::Store => "In the store".into(),
    }
}

/// My rank at poker: what it is, and the seven of them with how far along I am.
fn rank_climb(p: &egui::Painter, r: Rect, me: &RecordView, t: f64) {
    let tier = Tier::of(me.mmr as f64);
    let colour = rank::color(tier);
    look::panel(p, r, ROUND, colour, 0.35);
    let c = r.left_top() + vec2(84.0, 74.0);
    super::radial(p, c, 110.0, colour.gamma_multiply(0.36), Color32::TRANSPARENT);
    rank::emblem(p, c, 46.0, tier);
    let x = r.left() + 158.0;
    p.text(pos2(x, r.top() + 30.0), Align2::LEFT_CENTER, "YOUR RANK AT POKER", theme::display_font("bebas", 17.0), mix(colour, Color32::WHITE, 0.3));
    let name = look::metal(p, pos2(x, r.top() + 66.0), Align2::LEFT_CENTER, &tier.name().to_uppercase(), theme::display_font("anton", 40.0), rank_metal(tier), 0.6, look::gleam(t, 7.0, 0.0));
    let n = p.text(pos2(name.right() + 18.0, r.top() + 72.0), Align2::LEFT_CENTER, format!("{} MMR", chips_text(me.mmr as u64)), theme::bold_font(21.0), col::TEXT);
    let about = if me.mmr_placing { "Your first games move it faster, while it finds your level.".to_string() } else { format!("Best yet {}", chips_text(me.mmr_peak as u64)) };
    p.text(pos2(x, r.top() + 104.0), Align2::LEFT_CENTER, about, theme::font(15.5), col::MUTED);
    if let Some(next) = Tier::ALL.iter().copied().find(|n| *n > tier) {
        let to_go = format!("{} to {}", chips_text((next.floor() - me.mmr as f64).max(0.0) as u64), next.name());
        if n.right() + 160.0 < r.right() {
            p.text(pos2(r.right() - 26.0, r.top() + 72.0), Align2::RIGHT_CENTER, to_go, theme::bold_font(17.0), mix(rank::color(next), Color32::WHITE, 0.2));
        }
    }
    // The seven, each a step along the bar.
    let bar = Rect::from_min_max(pos2(r.left() + 66.0, r.bottom() - 62.0), pos2(r.right() - 66.0, r.bottom() - 52.0));
    let steps = Tier::ALL.len() - 1;
    let k = up_the_ranks(me.mmr as f64);
    look::fill(p, bar, 5.0, 1, |_, y| mix(Color32::from_rgb(8, 5, 6), Color32::from_rgb(38, 25, 22), y));
    let along = |k: f32| pos2(bar.left() + bar.width() * k, bar.center().y);
    if k > 0.0 {
        let full = Rect::from_min_max(bar.min, pos2(along(k).x, bar.bottom())).shrink2(vec2(0.0, 1.5));
        look::fill(p, full, 3.5, 28, |x, y| {
            let at = x * k * steps as f32;
            let of = |i: usize| rank::color(Tier::ALL[i.min(steps)]);
            mix(mix(of(at as usize), of(at as usize + 1), at.fract()), Color32::WHITE, 0.30 * (1.0 - y))
        });
    }
    let q = along(k);
    super::radial(p, q, 20.0, mix(colour, Color32::WHITE, 0.5).gamma_multiply(0.7), Color32::TRANSPARENT);
    for (j, a) in Tier::ALL.into_iter().enumerate() {
        let q = along(j as f32 / steps as f32);
        let here = a == tier;
        p.circle_filled(q, if here { 19.0 } else { 15.0 }, look::FOOT);
        if a > tier {
            // (Not there yet.)
            p.circle_filled(q, 11.0, mix(rank::color(a), Color32::BLACK, 0.62));
        } else {
            rank::emblem(p, q, if here { 16.0 } else { 12.5 }, a);
        }
        p.text(q + vec2(0.0, 33.0), Align2::CENTER_CENTER, a.name(), theme::bold_font(if bar.width() > 640.0 { 15.0 } else { 12.0 }), if here { col::TEXT } else { col::MUTED });
    }
    look::glint(p, q, 15.0, 0.9);
}

/// How far up the seven ranks a rating is (0 at the foot of Bronze, 1 at Grandmaster's), each as long as the next.
fn up_the_ranks(mmr: f64) -> f32 {
    let tier = Tier::of(mmr);
    let i = Tier::ALL.iter().position(|a| *a == tier).unwrap_or(0);
    let part = Tier::ALL.get(i + 1).map_or(0.0, |n| ((mmr - tier.floor()) / (n.floor() - tier.floor())).clamp(0.0, 1.0));
    ((i as f64 + part) / (Tier::ALL.len() - 1) as f64).min(1.0) as f32
}

/// What a rank's name is cast in.
fn rank_metal(t: Tier) -> &'static look::Metal {
    match t {
        Tier::Bronze => &look::BRONZE,
        Tier::Silver => &look::SILVER,
        Tier::Gold => &look::GOLD,
        Tier::Platinum => &look::PLATINUM,
        Tier::Diamond => &look::DIAMOND,
        Tier::Master | Tier::Grandmaster => &look::EMBER,
    }
}

/// The least room an achievement takes, with the gap beside it.
const ACHIEVEMENT: f32 = 300.0;

/// The achievements there are to be had on a server, and the ones I have already: each new slot's own where that slot is, and what only the older slots gave
/// while it still has one of those.
fn to_be_had(s: &ServerView, mine: &[String]) -> Vec<&'static Achievement> {
    use pyr_poker::casino::show::feats;
    let own: Vec<&str> = super::show::here(s).filter_map(|(m, _)| feats::of(m)).collect();
    // (A slot that's closed is told of nowhere: what I've earned on it is mine still, and comes back with it.)
    let shut = |a: &Achievement| super::news::slot_of(a).is_some_and(|slot| s.poker.cast.closed(slot));
    let dragon = !super::show::made_anew(s, "dragon");
    let reels = super::reel_themes::THEMES.iter().any(|t| !super::show::made_anew(s, t.id));
    ACHIEVEMENTS
        .iter()
        .filter(|a| {
            !shut(a)
                && (mine.iter().any(|m| m == a.id)
                    || match a.id {
                        id if feats::FEATS.contains(&id) => own.contains(&id),
                        id if DRAGONS.contains(&id) => dragon,
                        id if REEL_ROWS.contains(&id) => reels,
                        _ => true,
                    })
        })
        .collect()
}

/// What only the first Ember Dragon gave.
const DRAGONS: [&str; 3] = ["elder", "full_board", "dragon_jackpot"];
/// What only Reel Row's machines gave.
const REEL_ROWS: [&str; 6] = ["clean_sweep", "upgrade", "chain_reaction", "kaboom", "grand", "wild_ride"];

/// One of them on its card: its star and what it's worth under that, its name, and what it takes.
fn achievement(p: &egui::Painter, r: Rect, a: &Achievement, got: bool) {
    look::panel(p, r, 12.0, col::GOLD, if got { 0.45 } else { 0.0 });
    let c = pos2(r.left() + 0.5 * BESIDE_STAR, r.top() + 31.0);
    let disc = Rect::from_center_size(c, vec2(40.0, 40.0));
    if got {
        super::radial(p, c, 34.0, col::GOLD.gamma_multiply(0.30), Color32::TRANSPARENT);
        look::fill(p, disc, 20.0, 10, |x, y| mix(mix(Color32::from_rgb(255, 232, 160), Color32::from_rgb(190, 116, 28), y), Color32::WHITE, 0.8 * look::sheen(disc, x, y)));
        look::rim(p, disc, 20.0, 1.5, |_, out, _| mix(Color32::from_rgb(110, 58, 10), Color32::from_rgb(255, 248, 220), 0.5 - 0.5 * out.y));
        crate::icons::star(p, Rect::from_center_size(c, vec2(22.0, 22.0)), look::INK, true);
    } else {
        look::fill(p, disc, 20.0, 1, |_, y| mix(Color32::from_rgb(12, 7, 8), Color32::from_rgb(40, 27, 24), y));
        crate::icons::star(p, Rect::from_center_size(c, vec2(20.0, 20.0)), Color32::from_rgb(96, 76, 66), false);
    }
    let xp = worth(p, a, if got { col::GOLD2 } else { col::MUTED });
    p.galley(pos2(c.x - xp.size().x / 2.0, r.top() + 63.0 - xp.size().y / 2.0), xp, col::MUTED);
    let [name, about] = its_words(p, a, if got { col::TEXT } else { col::MUTED }, r.width());
    let x = r.left() + BESIDE_STAR;
    p.galley(pos2(x, r.top() + 24.0 - name.size().y / 2.0), name, col::TEXT);
    p.galley(pos2(x, r.top() + 37.0), about, col::MUTED);
}

/// How far in an achievement's words begin, beside its star.
const BESIDE_STAR: f32 = 78.0;

fn worth(p: &egui::Painter, a: &Achievement, colour: Color32) -> std::sync::Arc<egui::Galley> {
    p.layout_no_wrap(format!("+{} XP", chips_text(a.xp)), theme::bold_font(13.5), colour)
}

/// Its name on one line and what it takes on two, on a card so wide.
fn its_words(p: &egui::Painter, a: &Achievement, colour: Color32, wide: f32) -> [std::sync::Arc<egui::Galley>; 2] {
    let room = wide - 14.0 - BESIDE_STAR;
    [fitted(p, a.name, theme::bold_font(16.0), colour, room, 1), fitted(p, a.about, theme::font(13.5), col::MUTED, room, 2)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What's said on the VIP Club's head is over what there is to take on it, on the narrowest page there is and on every other. (Its last word was under that.)
    #[test]
    fn the_clubs_words_are_over_what_there_is_to_take() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let _ = ctx.run(egui::RawInput { max_texture_side: Some(8192), ..Default::default() }, |ctx| {
            let p = ctx.debug_painter();
            for w in (54..=200).map(|w| w as f32 * 10.0) {
                let (high, beside) = vip_high(w);
                let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, high));
                let words = vip_words(&p, w, beside);
                // (They begin 86 under its top: `feature`.)
                assert!(86.0 + words.size().y <= to_take(r, beside, 0).top() + 1.0, "{w}: {} lines, {} high", words.rows.len(), words.size().y);
                assert!(!words.text().contains('…') && words.text().ends_with('.'), "{w}: {}", words.text());
                assert!((0..2).all(|k| r.contains_rect(to_take(r, beside, k))), "{w}");
            }
        });
    }

    /// Every tier gives at least what the one before it does, and something more.
    #[test]
    fn every_tier_is_worth_getting_to() {
        let n = |s: &str| s.trim_matches(|c: char| !c.is_ascii_digit()).parse::<f64>().unwrap();
        for i in 1..levels::TIERS.len() {
            let (a, b) = (perks(i - 1), perks(i));
            assert!(n(&b.back) >= n(&a.back) && n(&b.daily) >= n(&a.daily), "{}", levels::TIERS[i].0);
            assert!(n(&b.back) > n(&a.back) || n(&b.daily) > n(&a.daily), "nothing new at {}", levels::TIERS[i].0);
            assert!(b.weekly.is_some() && b.with_it.contains(levels::TIERS[i].0));
        }
        assert!(perks(0).weekly.is_none());
    }

    #[test]
    fn how_far_through_a_tier() {
        assert_eq!(through_tier(0, 0), 0.0);
        let ember = levels::xp_for(levels::TIERS[1].1);
        assert_eq!(through_tier(ember, 1), 0.0);
        assert!((through_tier(ember / 2, 0) - 0.5).abs() < 0.01);
        assert_eq!(through_tier(u64::MAX / 2, 9), 1.0);
        assert!((0..10).all(|t| (0.0..=1.0).contains(&through_tier(123_456, t))));
    }

    /// Only what can be had on a server is listed there, and whatever's mine already: a new slot's own where that slot is, the older slots' while one of
    /// them's still there. (A list of 60 with nine that nobody could ever get again wouldn't be a list to go through.)
    #[test]
    fn what_there_is_to_be_had() {
        use pyr_poker::casino::show::{MACHINES, feats};
        let on = |n: usize| {
            let mut s = ServerView::new("k".into(), "S".into(), String::new());
            s.features = vec![format!("{}{n}", pyr_proto::control::SHOW_FEATURE)];
            s
        };
        let ids = |s: &ServerView, mine: &[String]| to_be_had(s, mine).iter().map(|a| a.id).collect::<Vec<_>>();
        for id in DRAGONS.iter().chain(&REEL_ROWS).chain(&feats::FEATS) {
            assert!(pyr_poker::progress::achievement(id).is_some(), "there's no {id}");
        }
        let (old, new) = (ids(&on(0), &[]), ids(&on(MACHINES.len()), &[]));
        assert_eq!(old.len(), ACHIEVEMENTS.len() - MACHINES.len());
        assert_eq!(new.len(), ACHIEVEMENTS.len() - DRAGONS.len() - REEL_ROWS.len());
        assert!(feats::FEATS.iter().all(|f| !old.contains(f) && new.contains(f)));
        assert!(DRAGONS.iter().chain(&REEL_ROWS).all(|f| old.contains(f) && !new.contains(f)));
        // (With some of the new ones: theirs, and the older ones' that are still played.)
        let some = ids(&on(3), &[]);
        assert!(some.contains(&"show_mole") && !some.contains(&"show_fish") && some.contains(&"grand") && some.contains(&"elder"));
        // (What I have stays mine, and is counted where it was.)
        let mine = ids(&on(MACHINES.len()), &["grand".into(), "elder".into(), "from_a_newer_pyr".into()]);
        assert_eq!(mine.len(), new.len() + 2);
        assert!(mine.contains(&"grand") && mine.contains(&"elder"));
        // (A slot whose host was taken out is closed: what there is to earn on it isn't listed, whether I have it or not, and it's back with them.)
        for (machine, who) in pyr_poker::roster::HOSTS {
            let mut s = on(MACHINES.len());
            let i = MACHINES.iter().position(|m| m.id == machine).unwrap();
            let of = feats::of(pyr_poker::casino::show::FIRST + i as u8).unwrap();
            assert!(ids(&s, &[]).contains(&of));
            s.poker.cast = std::sync::Arc::new(pyr_poker::roster::Roster::of(&pyr_poker::roster::Cast::without([who])));
            assert!(!ids(&s, &[]).contains(&of) && !ids(&s, &[of.into()]).contains(&of), "{of}, with {who} out");
            // (Pyr Sevens has two more, which the first one gave too; and there's no word of the slot in any that's left, had I them all.)
            assert_eq!(ids(&s, &[]).len(), new.len() - if machine == "bluff" { 3 } else { 1 }, "{who}");
            let all: Vec<String> = ACHIEVEMENTS.iter().map(|a| a.id.to_string()).collect();
            let left = to_be_had(&s, &all);
            assert!(!left.iter().any(|a| a.about.contains(MACHINES[i].name)), "{who}");
            // (What the first Ember Dragon gave goes with Ember Dragon, all three of them, and with no other.)
            assert_eq!(left.iter().filter(|a| DRAGONS.contains(&a.id)).count(), if machine == "ember" { 0 } else { DRAGONS.len() }, "{who}");
        }
    }

    /// Its name and what it takes can be read whole on its card, as narrow as they get, and what it's worth stands clear of both.
    #[test]
    fn every_achievement_can_be_read() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for a in ACHIEVEMENTS {
                let words = its_words(&p, a, col::TEXT, ACHIEVEMENT - GAP);
                assert!(words.iter().all(|w| !w.elided), "{}: {}", a.name, a.about);
                let under = worth(&p, a, col::MUTED).size().x;
                assert!(under <= BESIDE_STAR - 6.0, "{} is worth {under} points of room", a.name);
            }
        });
    }

    /// Each rank's as long as the next on the bar, whatever its rating spans, and a better rating's never further back.
    #[test]
    fn up_through_the_ranks() {
        assert_eq!((up_the_ranks(0.0), up_the_ranks(1_900.0), up_the_ranks(3_000.0)), (0.0, 1.0, 1.0));
        for (i, t) in Tier::ALL.into_iter().enumerate() {
            assert!((up_the_ranks(t.floor()) - i as f32 / 6.0).abs() < 1e-4, "{}", t.name());
        }
        assert!((up_the_ranks(1_000.0) - 1.5 / 6.0).abs() < 1e-4);
        assert!((0..2_500).all(|m| up_the_ranks(m as f64) <= up_the_ranks(m as f64 + 1.0)));
    }

    /// The Four Houses are to be won, a flush in every suit: till then whoever had them on (as everybody had for two versions) sees Sharp, the lock says how
    /// far they've got, and once they're won they're there to pick, on the servers they're won on.
    #[test]
    fn the_four_houses_are_won() {
        let me: RecordView = serde_json::from_str(
            r#"{"uid":"a","name":"A","chips":0,"at_tables":0,"xp":0,"level":1,"level_from":0,"level_to":100,"hands":0,"hands_won":0,"showdowns":0,"showdowns_won":0,"vpip":0,"pfr":0,
               "biggest_pot":0,"best_hand":"","achievements":[],"daily_ready":true,"daily_streak":0,"card_back":"","felt":"","chip_set":"","frame":"","unlocked":[]}"#,
        )
        .unwrap();
        assert_eq!((me.flushes, Faces::from_kept("")), (None, Faces::Sharp));
        let has = RecordView { unlocked: vec![cards::HOUSES.into()], ..me.clone() };
        assert!(COSMETICS.iter().any(|c| c.id == cards::HOUSES && c.kind == Kind::Deck));
        for f in Faces::ALL {
            assert_eq!(Faces::from_kept(f.kept()), f);
            assert_eq!(f.here(Some(&has)), f);
            assert_eq!(f.mine(Some(&me)), f != Faces::Houses);
        }
        assert_eq!((Faces::Houses.here(Some(&me)), Faces::Houses.here(None), Faces::Classic.here(None)), (Faces::Sharp, Faces::Sharp, Faces::Classic));
        assert_eq!([0u8, 0b0001, 0b1010, 0b1101, 0b1111].map(still_to_win), ["None of them yet.", "Still to win: spades, hearts and diamonds.", "Still to win: hearts and clubs.", "Only diamonds to go.", "You've won all four."]);
    }

    /// Everybody has one of each kind on from the start, and what's locked says what it takes in a few words.
    #[test]
    fn somebody_new_has_something_on() {
        let me: RecordView = serde_json::from_str(
            r#"{"uid":"a","name":"A","chips":0,"at_tables":0,"xp":0,"level":1,"level_from":0,"level_to":100,"hands":0,"hands_won":0,"showdowns":0,"showdowns_won":0,"vpip":0,"pfr":0,
               "biggest_pot":0,"best_hand":"","achievements":[],"daily_ready":true,"daily_streak":0,"card_back":"","felt":"","chip_set":"","frame":"","unlocked":[]}"#,
        )
        .unwrap();
        for kind in [Kind::Felt, Kind::CardBack, Kind::Chips, Kind::Frame, Kind::Fire, Kind::Light] {
            let on = COSMETICS.iter().find(|c| c.id == wearing(&me, kind)).expect("there's one");
            assert!(on.kind == kind && matches!(on.unlock, Unlock::Always));
        }
        assert_eq!(wearing(&RecordView { felt: "felt_royal".into(), ..me }, Kind::Felt), "felt_royal");
        for c in COSMETICS {
            assert!(!takes(&c.unlock).is_empty() && takes(&c.unlock).chars().count() <= 22, "{}: {}", c.name, takes(&c.unlock));
        }
    }

    #[test]
    fn side_by_side_fills_the_row() {
        let r = Rect::from_min_size(pos2(10.0, 20.0), vec2(1_000.0, 50.0));
        for n in 1..8 {
            assert_eq!(side_by_side(r, n, 0).left(), 10.0);
            assert!((side_by_side(r, n, n - 1).right() - 1_010.0).abs() < 0.01);
            assert!((1..n).all(|i| (side_by_side(r, n, i).left() - side_by_side(r, n, i - 1).right() - GAP).abs() < 0.01));
        }
    }
}
