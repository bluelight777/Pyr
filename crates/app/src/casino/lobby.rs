//! What's on the casino's lobby (0.16.30, made of `look`): me and my chips, today's missions, the Bonfire and the Phoenix
//! side by side, the way to each kind of game, and the games' posters. (`floor` says what goes where.)

use std::time::Duration;

use eframe::egui::{self, Align2, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_poker::casino::Game;
use pyr_poker::levels;
use pyr_poker::net::{MissionView, RecordView, ToServer};

use super::floor::Opens;
use super::games_menu::{Chapter, Jump};
use super::reel_themes::THEMES;
use super::look::{self, ROUND};
use super::{col, hgrad, mix, sharp};
use crate::app::PyrApp;
use crate::poker::cards::chips_text;
use crate::theme;

/// How tall a mission's card is.
const MISSION: f32 = 124.0;
/// Between the lobby's things, and from the page's edges.
pub const GAP: f32 = 14.0;
pub const SIDE: f32 = 28.0;

/// The small solid pieces on the lobby's cards (`icons`, side by side).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Cards,
    Dice,
    Seven,
    Ember,
}

/// One of them in `r`.
pub fn piece(p: &Painter, which: Piece, r: Rect, tint: Color32) {
    sharp::draw(p, "icons", (which as u32, 4), r, (0.5, 0.5), 0.0, tint);
}

/// Words cut to what fits in `w`, on as many lines as `most`.
pub(crate) fn fitted(p: &Painter, text: &str, font: egui::FontId, colour: Color32, w: f32, most: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font, colour, w.max(20.0));
    job.wrap.max_rows = most;
    job.wrap.overflow_character = Some('…');
    p.layout_job(job)
}

/// The colour of a day's mission, by its corner of the casino; its piece.
fn corner(i: usize) -> (Color32, Piece, &'static str) {
    match i {
        0 => (Chapter::Poker.color(), Piece::Cards, "TODAY AT POKER"),
        1 => (Chapter::Tables.color(), Piece::Dice, "TODAY AT THE TABLES"),
        _ => (Chapter::Slots.color(), Piece::Seven, "TODAY ON SLOTS & ORIGINALS"),
    }
}

/// How much bigger each tier's medal is drawn, so they weigh the same (some have wings, some a ring of rays).
const WEIGHT: [f32; 10] = [1.0, 1.0, 1.16, 1.0, 1.12, 1.12, 1.28, 1.16, 1.08, 1.24];

/// A tier's medal, `big` across, about `c`: rays of its colour turning slowly behind it (inside `card`), a gleam across it now
/// and then, and the level on a small plate at its foot.
#[allow(clippy::too_many_arguments)]
pub fn medal(p: &Painter, card: Rect, c: Pos2, big: f32, tier: usize, level: u32, colour: Color32, t: f64) {
    let tier = tier.min(9);
    let inside = p.with_clip_rect(card.shrink(2.0).intersect(p.clip_rect()));
    super::radial(&inside, c, big * 1.05, colour.gamma_multiply(0.34), Color32::TRANSPARENT);
    // Its rays: long and short by turns, gone before the card's edge.
    let mut m = egui::Mesh::default();
    let turn = (t * 0.12) as f32;
    for i in 0..14 {
        let a = turn + i as f32 / 14.0 * std::f32::consts::TAU;
        let far = big * if i % 2 == 0 { 1.12 } else { 0.88 };
        let half = 0.085;
        let at = |a: f32, d: f32| c + vec2(a.cos(), a.sin()) * d;
        let n = m.vertices.len() as u32;
        m.colored_vertex(at(a, big * 0.30), colour.gamma_multiply(0.20));
        m.colored_vertex(at(a - half, far), Color32::TRANSPARENT);
        m.colored_vertex(at(a, far), colour.gamma_multiply(0.02));
        m.colored_vertex(at(a + half, far), Color32::TRANSPARENT);
        m.add_triangle(n, n + 1, n + 2);
        m.add_triangle(n, n + 2, n + 3);
    }
    inside.add(Shape::mesh(m));
    let side = big * WEIGHT[tier];
    let at = Rect::from_center_size(c, vec2(side, side));
    // Its shadow on the card, then the medal.
    p.add(egui::epaint::RectShape::filled(Rect::from_center_size(c + vec2(0.0, 6.0), vec2(big * 0.78, big * 0.78)), CornerRadius::same((big * 0.39).min(255.0) as u8), Color32::from_black_alpha(170)).with_blur_width(16.0));
    let Some((tex, at)) = sharp::tex(p, "tier-medals", (tier as u32, 10), at, (0.5, 0.5)) else { return };
    p.image(tex.id(), at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    // The gleam: the medal itself again, only its light, in a band that goes over it.
    if let Some(k) = look::gleam(t, 6.0, 2.0) {
        let mut m = egui::Mesh::with_texture(tex.id());
        const N: usize = 18;
        for j in 0..=N {
            for i in 0..=N {
                let (x, y) = (i as f32 / N as f32, j as f32 / N as f32);
                let d = ((x + (1.0 - y) * 0.45) - (k * 1.9 - 0.2)).abs() / 0.17;
                let l = (150.0 * (1.0 - d).max(0.0)) as u8;
                m.vertices.push(egui::epaint::Vertex { pos: at.min + vec2(x, y) * side, uv: pos2(x, y), color: Color32::from_rgba_premultiplied(l, l, l, 0) });
            }
        }
        for j in 0..N as u32 {
            for i in 0..N as u32 {
                let a = j * (N as u32 + 1) + i;
                m.indices.extend([a, a + 1, a + N as u32 + 1, a + 1, a + N as u32 + 2, a + N as u32 + 1]);
            }
        }
        p.add(Shape::mesh(m));
    }
    // The level, on its plate.
    let size = (big * 0.155).clamp(12.0, 22.0);
    let g = p.layout_no_wrap(level.to_string(), theme::display_font("anton", size), Color32::WHITE);
    let tag = Rect::from_center_size(c + vec2(0.0, big * 0.44), vec2((g.size().x + size * 1.3).max(size * 2.0), size * 1.45));
    look::shadow(p, tag, size * 0.7, 0.5);
    look::fill(p, tag, size * 0.72, 1, |_, y| mix(mix(look::TOP, colour, 0.22), look::FOOT, y));
    look::rim(p, tag, size * 0.72, 1.5, |_, out, _| mix(mix(colour, Color32::BLACK, 0.25), mix(colour, Color32::WHITE, 0.6), 0.5 - 0.5 * out.y));
    look::metal(p, tag.center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, &level.to_string(), theme::display_font("anton", size), &look::GOLD, 0.0, None);
}

/// Words cut into a plate of `metal`, its left end's middle at `at` (`room` kept at its left for a mark). Where it is.
pub fn plate(p: &Painter, at: Pos2, words: &str, metal: Color32, room: f32) -> Rect {
    let g = p.layout_no_wrap(words.to_string(), theme::display_font("bebas", 19.5), Color32::PLACEHOLDER);
    let r = Rect::from_min_size(at - vec2(0.0, 14.5), vec2(g.size().x + 26.0 + (room - 8.0).max(0.0), 29.0));
    p.add(egui::epaint::RectShape::filled(r.translate(vec2(0.0, 2.0)), CornerRadius::same(6), Color32::from_black_alpha(150)).with_blur_width(5.0));
    let (light, dark) = (mix(metal, Color32::WHITE, 0.5), mix(metal, Color32::BLACK, 0.34));
    look::fill(p, r, 6.0, 12, |x, y| {
        let base = look::along(&[(0.0, light), (0.12, mix(metal, Color32::WHITE, 0.22)), (0.5, metal), (0.55, mix(metal, Color32::BLACK, 0.14)), (1.0, dark)], y);
        // (A sheen across it, where the light falls.)
        mix(base, Color32::WHITE, 0.20 * (1.0 - ((x - 0.28) + (y - 0.5) * 0.1).abs() / 0.2).max(0.0))
    });
    look::rim(p, r, 6.0, 1.0, |_, out, _| mix(mix(metal, Color32::BLACK, 0.6), mix(metal, Color32::WHITE, 0.75), 0.5 - 0.5 * out.y));
    let ink = pos2(r.left() + 13.0 + (room - 8.0).max(0.0), r.center().y - g.size().y / 2.0 + 1.0);
    p.galley(ink + vec2(0.0, 1.0), g.clone(), mix(metal, Color32::WHITE, 0.7).gamma_multiply(0.7));
    p.galley(ink, g, mix(metal, Color32::BLACK, 0.86));
    r
}

/// How far to the next level: a deep groove marked in tenths, what fills it moving like something molten, and a spark at the end
/// of that, which is there from the first.
pub fn level_bar(p: &Painter, r: Rect, k: f32, colour: Color32, t: f32) {
    let k = k.clamp(0.0, 1.0);
    let round = r.height() / 2.0;
    look::fill(p, r, round, 1, |_, y| mix(Color32::from_rgb(5, 3, 4), mix(look::TOP, colour, 0.12), y));
    let full = Rect::from_min_size(r.min, vec2((r.width() * k).max(r.height()), r.height())).shrink(2.0);
    let (light, dark) = (mix(colour, Color32::WHITE, 0.6), mix(colour, Color32::BLACK, 0.4));
    if k > 0.0 {
        look::fill(p, full, round - 2.0, 40, |x, y| {
            let base = mix(mix(dark, colour, 0.35 + 0.65 * x), light, 0.85 * (1.0 - y).powi(2));
            // (Slow waves of heat along it.)
            let wave = (x * full.width() * 0.045 - t * 1.6).sin() * 0.5 + 0.5;
            look::add(base, light, 0.20 * wave * (1.0 - (2.0 * y - 1.0).powi(2)))
        });
    }
    for i in 1..10 {
        let x = r.left() + r.width() * i as f32 / 10.0;
        p.rect_filled(Rect::from_min_max(pos2(x - 0.5, r.top() + 3.0), pos2(x + 0.5, r.bottom() - 3.0)), CornerRadius::ZERO, if x < full.right() && k > 0.0 { Color32::from_black_alpha(70) } else { Color32::from_white_alpha(20) });
    }
    look::rim(p, r, round, 1.5, |_, out, _| mix(col::GOLD_DARK, col::GOLD2, 0.10 + 0.5 * out.y.max(0.0)).gamma_multiply(0.9));
    // The spark.
    let at = pos2(if k > 0.0 { full.right() - 2.0 } else { r.left() + round }, r.center().y);
    let beat = 0.8 + 0.2 * (t * 5.3).sin() * (t * 3.1).cos();
    super::radial(p, at, r.height() * 1.5 * beat, colour.gamma_multiply(0.75), Color32::TRANSPARENT);
    let arm = r.height() * 0.72 * beat;
    for (dx, dy, thin) in [(1.0f32, 0.0f32, 1.5f32), (0.0, 1.0, 1.5)] {
        let (d, n) = (vec2(dx, dy) * arm, vec2(-dy, dx) * thin);
        p.add(Shape::convex_polygon(vec![at - d, at - n, at + d, at + n], Color32::from_rgb(255, 250, 230), Stroke::NONE));
    }
    p.circle_filled(at, 2.6 * beat, Color32::WHITE);
}

/// How many cards go side by side, of four, in `w`.
pub fn across(w: f32) -> usize {
    if w >= 1120.0 {
        4
    } else if w >= 600.0 {
        2
    } else {
        1
    }
}

/// A card of the row under the Bonfire: what's said over it, what it is and what's said of that, its picture, who of my
/// server's there, and where it goes.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Quick {
    label: &'static str,
    colour: Color32,
    name: String,
    line: String,
    art: &'static str,
    who: Vec<String>,
    opens: Opens,
}

/// A game by its statistics key: its name, its poster, its kind's colour, and where it is.
fn place(key: &str) -> Option<(String, &'static str, Color32, Opens)> {
    if let Some(m) = key.strip_prefix("reels:") {
        let m: u8 = m.parse().ok()?;
        let th = THEMES.get(m as usize)?;
        return Some((th.name.to_string(), super::floor::poster(&format!("reels-{}-tile", th.id)), Chapter::Slots.color(), Opens::Machine(m)));
    }
    let g = Game::from_id(key)?;
    let kind = match g {
        Game::Slots | Game::Dragon | Game::Reels => Chapter::Slots,
        Game::Plinko | Game::Dice | Game::Keno => Chapter::Originals,
        _ => Chapter::Tables,
    };
    (g != Game::Reels).then(|| (g.name().to_string(), super::floor::poster(&format!("tile-{}", if g == Game::Slots { "sevens" } else { g.id() })), kind.color(), Opens::Game(g)))
}

/// "Mara", "Mara and Theo", "Mara, Theo and 2 more".
fn names(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b} and {c}"),
        [a, b, more @ ..] => format!("{a}, {b} and {} more", more.len()),
    }
}

/// What a game's like in a few words, for somebody who's never been at it.
fn in_a_few_words(key: &str) -> &'static str {
    match key {
        "blackjack" => "Beat the dealer to 21",
        "slots" => "One spin can win the Phoenix",
        "plinko" => "Drop a ball, see where it lands",
        "roulette" => "Pick a number, or just a colour",
        "craps" => "Two dice and a loud table",
        "baccarat" => "Back the player or the banker",
        "domino" => "Double nines, two against two",
        "dice" => "Pick your odds and roll",
        "keno" => "Pick ten numbers, catch twenty balls",
        "dragon" => "Feed the dragon till it's grown",
        _ => "Twelve machines, each its own game",
    }
}

/// What I'd most likely want next (`n` of them): the last two games I was at, always in those two places; then where the
/// others are, tables of poker first; and with room left, something I've never tried. (Never "nobody's here".)
pub(super) fn quick(recent: &[String], here: &std::collections::BTreeMap<String, Vec<String>>, tables: &[pyr_poker::net::TableSummary], tried: impl Fn(&str) -> bool, me: &str, name: impl Fn(&str) -> String, day: u64, n: usize) -> Vec<Quick> {
    let others = |key: &str| -> Vec<String> { here.get(key).map(|w| w.iter().filter(|u| *u != me).cloned().collect()).unwrap_or_default() };
    let mut out: Vec<Quick> = Vec::new();
    let mut had: Vec<String> = Vec::new();
    let line = |who: &[String], or: &str| if who.is_empty() { or.to_string() } else { format!("{} {} here now", names(&who.iter().map(|u| name(u)).collect::<Vec<_>>()), if who.len() == 1 { "is" } else { "are" }) };
    for key in recent.iter().filter(|k| place(k).is_some()).take(2) {
        let Some((called, art, colour, opens)) = place(key) else { continue };
        let who = others(key);
        out.push(Quick { label: "CARRY ON", colour, name: called, line: line(&who, "Right where you left off"), art, who, opens });
        had.push(key.clone());
    }
    // Tables with people at them and a seat to spare.
    let mut open: Vec<&pyr_poker::net::TableSummary> = tables.iter().filter(|t| t.players > 0 && t.players + t.bots < t.seats).collect();
    open.sort_by_key(|t| std::cmp::Reverse(t.players));
    for t in open.into_iter().take(1) {
        let free = t.seats - t.players - t.bots;
        out.push(Quick {
            label: "PLAYING NOW",
            colour: Chapter::Poker.color(),
            name: t.name.clone(),
            line: format!("{} · {}", names(&t.names), if free == 1 { "one seat open".to_string() } else { format!("{free} seats open") }),
            art: "hero-tables",
            who: Vec::new(),
            opens: Opens::Table(t.id),
        });
    }
    let mut busy: Vec<(&String, Vec<String>)> = here.keys().filter(|k| !had.contains(k)).map(|k| (k, others(k))).filter(|(_, w)| !w.is_empty()).collect();
    busy.sort_by_key(|(_, w)| std::cmp::Reverse(w.len()));
    for (key, who) in busy {
        let Some((called, art, colour, opens)) = place(key) else { continue };
        out.push(Quick { label: "PLAYING NOW", colour, name: called, line: line(&who, ""), art, who, opens });
        had.push(key.clone());
    }
    // Something new to me: another each day; at the very first, what's easiest to begin with.
    const FIRST: [&str; 4] = ["blackjack", "slots", "plinko", "roulette"];
    const REST: [&str; 10] = ["blackjack", "slots", "plinko", "roulette", "craps", "dragon", "baccarat", "domino", "dice", "keno"];
    let fresh: Vec<&str> = if recent.is_empty() { FIRST.to_vec() } else { (0..REST.len()).map(|i| REST[(i + day as usize) % REST.len()]).collect() };
    let untried: Vec<&str> = fresh.iter().copied().filter(|k| !tried(k) && !had.iter().any(|h| h == k)).collect();
    for key in untried {
        if out.len() >= n {
            break;
        }
        let Some((called, art, colour, opens)) = place(key) else { continue };
        out.push(Quick { label: if recent.is_empty() { "GOOD TO START WITH" } else { "NEW TO YOU" }, colour, name: called, line: in_a_few_words(key).to_string(), art, who: Vec::new(), opens });
    }
    if out.len() < n && tables.iter().all(|t| t.players == 0) {
        out.push(Quick { label: "NO WAITING", colour: Chapter::Poker.color(), name: "Poker with bots".into(), line: "Start a table, friends can join any time".into(), art: "hero-tables", who: Vec::new(), opens: Opens::NewTable });
    }
    out.truncate(n);
    out
}

/// `n` posters in rows of at most `most`, shared out evenly, the fuller rows first.
pub fn rows(n: usize, most: usize) -> Vec<usize> {
    let rows = n.div_ceil(most.max(1));
    (0..rows).map(|k| n / rows + usize::from(k < n % rows)).collect()
}

impl PyrApp {
    /// Me at the top of the casino's pages: my tier's medal, my name on it, how far I've got and what's at the end of that; my
    /// chips, and the daily ones. (Blue, Dec 24, of what was on its left: "this looks terrible please make it amazing looking".)
    pub(crate) fn me_card(&mut self, ui: &mut egui::Ui, s: &ServerView, me: RecordView) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.add_space(SIDE);
            let w = (ui.available_width() - SIDE).max(300.0);
            let (r, _) = ui.allocate_exact_size(vec2(w, 140.0), Sense::hover());
            let p = ui.painter().clone();
            let t = ui.input(|i| i.time);
            let levels_on = super::levels::has_levels(&me);
            let tier = me.tier as usize;
            let mine = if levels_on { super::levels::tier_color(tier) } else { col::GOLD };
            look::panel(&p, r, ROUND, mix(mine, col::EMBER, 0.35), 0.15);
            let narrow = w < 720.0;
            // From the right: the daily chips, then what I have.
            let label = if me.daily_ready { "Daily chips".to_string() } else { format!("Back tomorrow · {}🔥", me.daily_streak) };
            let bw = if narrow { 128.0 } else { 164.0 };
            let b = Rect::from_min_size(pos2(r.right() - 22.0 - bw, r.center().y - 25.0), vec2(bw, 50.0));
            let about = "Free chips every day, more for each day in a row (up to a week). Chips are only for play: they can't be bought or cashed out.";
            if me.daily_ready {
                if look::gold_button(ui, b, "daily", &label, 17.0).on_hover_text(about).clicked() {
                    self.engine.poker(&s.key, ToServer::Daily);
                }
            } else {
                look::quiet_button(&p, b, &label, if narrow { 12.0 } else { 14.0 });
                ui.interact(b, ui.id().with("daily-taken"), Sense::hover()).on_hover_text(about);
            }
            let size = if narrow { 27.0 } else { 38.0 };
            let chips = look::metal(&p, pos2(b.left() - 26.0, r.center().y - 8.0), Align2::RIGHT_CENTER, &chips_text(me.chips), theme::display_font("anton", size), &look::GOLD, 0.6, look::gleam(t, 9.0, 0.0));
            let at = if me.at_tables > 0 { format!("chips · {} at tables", chips_text(me.at_tables)) } else { "chips".to_string() };
            let at = p.text(pos2(b.left() - 26.0, chips.bottom() + 15.0), Align2::RIGHT_CENTER, at, theme::font(15.0), col::MUTED);
            let mut end = chips.left().min(at.left()) - 14.0;
            // (And what that looks like on a table, where there's room.)
            if end - r.left() > 640.0 {
                let heap = Rect::from_center_size(pos2(end - 58.0, r.center().y), vec2(108.0, 108.0));
                super::radial(&p, heap.center() + vec2(0.0, 30.0), 56.0, col::EMBER.gamma_multiply(0.14), Color32::TRANSPARENT);
                let k = if me.chips < 25_000 { 0 } else if me.chips < 1_000_000 { 1 } else { 2 };
                sharp::draw(&p, "chip-heaps", (k, 3), heap, (0.5, 0.5), 0.0, Color32::WHITE);
                end = heap.left() - 6.0;
            }
            // On the left, my medal, the light turning slowly behind it.
            let c = pos2(r.left() + if narrow { 60.0 } else { 78.0 }, r.center().y - 7.0);
            let big = if narrow { 96.0 } else { 124.0 };
            medal(&p, r, c, big, tier, me.level, mine, t);
            let x = c.x + big / 2.0 + if narrow { 14.0 } else { 24.0 };
            let room = (end - 16.0 - x).max(90.0);
            // My name, in metal, as big as it fits; my rank at poker on a plate of its own beside it.
            let mut size = if narrow { 21.0 } else { 29.0 };
            let wide = p.layout_no_wrap(me.name.clone(), theme::bold_font(size), col::TEXT).size().x;
            if wide > room {
                size = (size * room / wide).max(12.0);
            }
            let name = look::metal(&p, pos2(x, r.top() + 34.0), Align2::LEFT_CENTER, &me.name, theme::bold_font(size), &look::PEARL, 0.0, None);
            if s.has(pyr_proto::control::CASINO_012_FEATURE) && x + room > name.right() + 160.0 {
                let rank = pyr_poker::rating::Tier::of(me.mmr as f64);
                let metal = crate::poker::rank::color(rank);
                let at = plate(&p, pos2(name.right() + 18.0, r.top() + 34.0), &format!("{}  {}", rank.name().to_uppercase(), chips_text(me.mmr as u64)), metal, 26.0);
                crate::poker::rank::emblem(&p, pos2(at.left() + 13.0, at.center().y), 7.5, rank);
                let how = if me.mmr_placing { "Your rank at poker, and your rating (MMR). It's still finding your level, so it moves fast for now." } else { "Your rank at poker, and your rating (MMR): up when you beat good players, down when they beat you." };
                ui.interact(at, ui.id().with("my-rank"), Sense::hover()).on_hover_text(how);
            }
            // My title on its plate, and how far the next level is.
            let (title, next) = if levels_on { super::levels::next_line(&me) } else { (format!("Level {}", me.level), format!("{} XP to level {}", chips_text(me.level_to.saturating_sub(me.xp)), me.level + 1)) };
            let on = plate(&p, pos2(x, r.top() + 71.0), &title.to_uppercase(), mine, 0.0);
            // (What the level pays is at the end of the bar.)
            let near = next.starts_with("almost there");
            let to_go = next.split(" (pays").next().unwrap_or(&next).to_string();
            if x + room > on.right() + 70.0 {
                let g = fitted(&p, &to_go, theme::bold_font(15.5), if near { col::GOLD2 } else { col::TEXT }, x + room - on.right() - 14.0, 1);
                p.galley(pos2(on.right() + 14.0, on.center().y - g.size().y / 2.0), g, col::TEXT);
            }
            let span = (me.level_to.saturating_sub(me.level_from)).max(1) as f32;
            let prize = if levels_on { me.next_reward } else { 0 };
            let bar = Rect::from_min_size(pos2(x, r.top() + 98.0), vec2((room - if prize > 0 { 112.0 } else { 0.0 }).clamp(80.0, 460.0), 17.0));
            level_bar(&p, bar, me.xp.saturating_sub(me.level_from) as f32 / span, mine, t as f32);
            if prize > 0 && room > 190.0 {
                // The prize waiting at the end of it.
                let c = pos2(bar.right() + 16.0, bar.center().y);
                super::radial(&p, c, 26.0, col::GOLD.gamma_multiply(if near { 0.40 } else { 0.18 }), Color32::TRANSPARENT);
                let coin = Rect::from_center_size(c, vec2(27.0, 27.0));
                look::fill(&p, coin, 13.5, 1, |_, y| mix(look::TOP, look::FOOT, y));
                look::gold_rim(&p, coin, 13.5, 1.5, 0.7);
                super::flat_chip(&p, c, 8.0, 1_000, false);
                look::metal(&p, pos2(c.x + 20.0, c.y), Align2::LEFT_CENTER, &format!("+{}", chips_text(prize)), theme::display_font("anton", 20.0), &look::GOLD, 0.0, None);
                ui.interact(Rect::from_center_size(c + vec2(26.0, 0.0), vec2(90.0, 32.0)), ui.id().with("level-prize"), Sense::hover()).on_hover_text(format!("What level {} pays you, in chips", me.level + 1));
            }
            if me.hands > 0 {
                let won = me.showdowns_won.checked_mul(100).and_then(|n| n.checked_div(me.showdowns)).unwrap_or(0);
                let about = format!("{} · won {} · showdowns won {won}%", crate::poker::cards::count(me.hands, "hand", "hands"), chips_text(me.hands_won));
                ui.interact(Rect::from_center_size(c, vec2(big, big)), ui.id().with("me"), Sense::hover()).on_hover_text(about);
            }
            // (The light behind the medal, and the spark at the end of the bar.)
            ctx.request_repaint_after(Duration::from_millis(50));
        });
    }

    /// Under me: today's three missions and Ember Back, side by side (two and two in a narrower window).
    pub(crate) fn levels_row(&mut self, ui: &mut egui::Ui, s: &ServerView, me: &RecordView) {
        if !super::levels::has_levels(me) {
            return;
        }
        ui.horizontal(|ui| {
            ui.add_space(SIDE);
            let w = (ui.available_width() - SIDE).max(300.0);
            let cols = across(w);
            let (cw, ch, down) = ((w - (cols - 1) as f32 * GAP) / cols as f32, MISSION, 4usize.div_ceil(cols));
            let (r, _) = ui.allocate_exact_size(vec2(w, down as f32 * ch + (down - 1) as f32 * GAP), Sense::hover());
            let p = ui.painter().clone();
            for (k, i) in order(&me.missions).into_iter().chain([3]).enumerate() {
                let c = Rect::from_min_size(r.min + vec2((k % cols) as f32 * (cw + GAP), (k / cols) as f32 * (ch + GAP)), vec2(cw, ch));
                if i == 3 {
                    self.ember_back(ui, s, me, c);
                    continue;
                }
                let resp = ui.interact(c, ui.id().with(("mission", i)), Sense::click());
                let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.14);
                mission_card(&p, c, i, me.missions.get(i), hot);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Take me to those games").clicked() {
                    self.poker.tab = crate::poker::Tab::Floor;
                    self.poker.casino.jump = Some(Jump::Chapter([Chapter::Poker, Chapter::Tables, Chapter::Slots][i]));
                }
            }
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        });
    }

    /// Ember Back: what's come of it so far, and Claim.
    fn ember_back(&mut self, ui: &mut egui::Ui, s: &ServerView, me: &RecordView, c: Rect) {
        let p = ui.painter().clone();
        let ready = me.ember_back > 0;
        look::panel(&p, c, 14.0, col::EMBER, if ready { 0.35 } else { 0.0 });
        piece(&p, Piece::Ember, Rect::from_center_size(pos2(c.left() + 47.0, c.center().y), vec2(74.0, 74.0)), Color32::from_gray(if ready { 255 } else { 190 }));
        let x = c.left() + 94.0;
        let tier = levels::TIERS[(me.tier as usize).min(9)].0;
        p.text(pos2(x, c.top() + 24.0), Align2::LEFT_CENTER, format!("EMBER BACK · {} AT {}", super::levels::percent(me.ember_bp), tier.to_uppercase()), theme::display_font("bebas", 16.0), col::EMBER);
        let b = Rect::from_min_size(pos2(c.right() - 98.0, c.center().y - 15.0), vec2(84.0, 38.0));
        let have = look::metal(&p, pos2(x, c.center().y + 1.0), Align2::LEFT_CENTER, &chips_text(me.ember_back), theme::display_font("anton", 28.0), &look::GOLD, if ready { 0.8 } else { 0.0 }, None);
        if have.right() + 44.0 < b.left() {
            p.text(pos2(have.right() + 8.0, c.center().y + 3.0), Align2::LEFT_CENTER, "chips", theme::font(14.5), col::MUTED);
        }
        let under = fitted(&p, "back from every bet you make", theme::font(14.0), col::MUTED, c.right() - 14.0 - x, 1);
        p.galley(pos2(x, c.bottom() - 23.0 - under.size().y / 2.0), under, col::MUTED);
        let about = "A share of the house's edge on everything you play, win or lose: the higher your tier, the bigger your share. Claim it any time.";
        if ready {
            if look::gold_button(ui, b, "ember-back", "Claim", 15.5).on_hover_text(about).clicked() {
                self.engine.poker(&s.key, ToServer::ClaimEmber);
            }
        } else {
            ui.interact(c, ui.id().with("ember-back"), Sense::hover()).on_hover_text(about);
        }
    }

    /// What the whole house plays for: the Bonfire, and the Phoenix beside it (under it in a narrow window).
    pub(super) fn heroes(&mut self, ui: &mut egui::Ui, s: &ServerView, w: f32) {
        self.bonfire_keep(s);
        let fire = s.poker.bonfire.is_some();
        let beside = fire && w >= 980.0;
        let h = if beside { (w * 0.28).clamp(316.0, 420.0) } else { (w * 0.36).clamp(268.0, 320.0) };
        ui.horizontal(|ui| {
            ui.add_space(SIDE);
            let all = if beside || !fire { h } else { 2.0 * h + GAP };
            let (r, _) = ui.allocate_exact_size(vec2(w, all), Sense::hover());
            let (a, b) = if beside {
                let k = r.left() + ((w - GAP) * 0.52).round();
                (Rect::from_min_max(r.min, pos2(k, r.bottom())), Rect::from_min_max(pos2(k + GAP, r.top()), r.max))
            } else {
                (Rect::from_min_size(r.min, vec2(w, h)), Rect::from_min_size(pos2(r.left(), r.bottom() - h), vec2(w, h)))
            };
            if fire {
                self.bonfire_hero(ui, s, a);
            }
            self.jackpot_hero(ui, s, b);
        });
        if let Some((v, at)) = s.poker.bonfire.clone() {
            self.bonfire_panel(ui.ctx(), s, &v, at);
        }
    }

    /// A wide card's picture, in `r`: on its right, no wider than `shape` for its height, so it isn't cut off too much above
    /// and below; and `dark` from the left, where its words go, melting into it.
    pub(crate) fn backdrop(&mut self, p: &Painter, name: &'static str, r: Rect, focus: (f32, f32), shape: f32, dark: Color32) {
        look::shadow(p, r, ROUND, 1.0);
        look::fill(p, r, ROUND, 1, |_, _| dark);
        let art = Rect::from_min_max(pos2((r.right() - r.height() * shape).max(r.left()), r.top()), r.max);
        self.scene(p, name, art, ROUND, focus);
        let (from, span) = ((art.left() - r.left()) / r.width(), art.width() / r.width());
        look::fill(p, r, ROUND, 32, |x, y| {
            let k = 1.0 - ((x - (from + 0.09 * span)) / (0.44 * span)).clamp(0.0, 1.0);
            // (And up from its foot, for the words along it.)
            let foot = ((y - 0.62) / 0.38).clamp(0.0, 1.0);
            let foot = foot * foot * (3.0 - 2.0 * foot) * (1.0 - 0.75 * ((x - (from + 0.55 * span)) / (0.45 * span)).clamp(0.0, 1.0));
            dark.gamma_multiply((k * k * (3.0 - 2.0 * k)).max(0.92 * foot))
        });
    }

    /// A wide card for something to play: its picture, a line on how it's played, its name, and what it's about. Where what
    /// there is to press goes (`down`: how far down the card that is).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn feature(&mut self, p: &Painter, r: Rect, art: &'static str, focus: (f32, f32), kicker: &str, name: &str, about: std::sync::Arc<egui::Galley>, colour: Color32, lit: f32) {
        self.backdrop(p, art, r, focus, if art == "tile-bombpot" { 2.5 } else { 2.9 }, mix(colour, Color32::from_rgb(9, 6, 7), 0.94));
        super::radial(&p.with_clip_rect(r.shrink(3.0).intersect(p.clip_rect())), r.left_top() + vec2(70.0, 20.0), 230.0, colour.gamma_multiply(0.16), Color32::TRANSPARENT);
        look::rim(p, r, ROUND, 1.5, |_, out, _| mix(col::GOLD_DARK, mix(colour, col::GOLD2, 0.35), 0.35 + 0.4 * (-out.y).max(0.0) + 0.25 * lit));
        let x = r.left() + 26.0;
        p.text(pos2(x, r.top() + 26.0), Align2::LEFT_CENTER, kicker, theme::display_font("bebas", 17.0), mix(colour, Color32::WHITE, 0.25));
        look::metal(p, pos2(x, r.top() + 58.0), Align2::LEFT_CENTER, name, theme::display_font("anton", 35.0), &look::GOLD, 0.7, None);
        p.galley(pos2(x, r.top() + 86.0), about, col::TEXT);
    }

    /// The Phoenix Jackpot: the phoenix over its gold, the pool climbing, and the way to play for it.
    fn jackpot_hero(&mut self, ui: &mut egui::Ui, s: &ServerView, r: Rect) {
        let resp = ui.interact(r, ui.id().with("phoenix"), Sense::click());
        let p = ui.painter().clone();
        let lit = ui.ctx().animate_bool_with_time(resp.id.with("lit"), resp.hovered(), 0.15);
        self.backdrop(&p, "hero-phoenix", r, (if r.width() < r.height() * 1.7 { 0.62 } else { 0.56 }, 0.4), 2.3, Color32::from_rgb(9, 6, 7));
        look::gold_rim(&p, r, ROUND, 1.5, 0.25 + 0.75 * lit);
        let t = ui.input(|i| i.time);
        let x = r.left() + 26.0;
        look::metal(&p, pos2(x, r.top() + 38.0), Align2::LEFT_CENTER, "PHOENIX JACKPOT", theme::display_font("anton", 25.0), &look::GOLD, 0.5, None);
        let shown = self.poker.casino.slots.shown_jackpot(s.poker.casino.jackpot);
        // (As big as fits beside the phoenix.)
        let (words, most) = (chips_text(shown), r.width() * 0.46);
        let mut size = (r.height() * 0.19).clamp(44.0, 66.0);
        let wide = p.layout_no_wrap(words.clone(), theme::display_font("anton", size), col::GOLD).size().x;
        if wide > most {
            size *= most / wide;
        }
        let n = look::metal(&p, pos2(x, r.top() + 58.0 + size * 0.72), Align2::LEFT_CENTER, &words, theme::display_font("anton", size), &look::EMBER, 1.0, look::gleam(t, 7.0, 3.5));
        let g = p.layout("Five wild flames on one line of Pyr Sevens take it all. Every spin makes it bigger.".into(), theme::font(15.5), col::TEXT, (r.width() * 0.44).max(170.0));
        p.galley(pos2(x, n.bottom() + 14.0), g, col::TEXT);
        let b = Rect::from_min_size(pos2(x, r.bottom() - 22.0 - 46.0), vec2(168.0, 46.0));
        let spin = look::gold_button(ui, b, "spin-for-it", "Spin for it  ›", 17.0);
        if spin.clicked() || resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.poker.casino.game = Some(Game::Slots);
        }
    }

    /// The row under them: what I'd most likely want next (see [`quick`]).
    pub(super) fn quick_row(&mut self, ui: &mut egui::Ui, s: &ServerView, w: f32) {
        let me = s.me.as_ref().map(|m| m.user_id.clone()).unwrap_or_default();
        let cols = across(w);
        let day = pyr_proto::now_ms().max(0) as u64 / 86_400_000;
        let tables = s.poker.lobby.clone().unwrap_or_default();
        let stats = &s.poker.casino.stats;
        let cards = quick(&self.casino_recent, &s.poker.casino.here, &tables, |k| stats.contains_key(k), &me, |u| s.member_name(u), day, if cols == 1 { 2 } else { 4 });
        if cards.is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            ui.add_space(SIDE);
            let ch = 100.0;
            let down = cards.len().div_ceil(cols);
            let (r, _) = ui.allocate_exact_size(vec2(w, down as f32 * ch + (down - 1) as f32 * GAP), Sense::hover());
            // (As wide as there are of them: three fill the row as four do.)
            let mut at = 0;
            for (k, n) in rows(cards.len(), cols).into_iter().enumerate() {
                let cw = (w - (n - 1) as f32 * GAP) / n as f32;
                for i in 0..n {
                    let c = Rect::from_min_size(r.min + vec2(i as f32 * (cw + GAP), k as f32 * (ch + GAP)), vec2(cw, ch));
                    self.quick_card(ui, s, &cards[at], c, at);
                    at += 1;
                }
            }
        });
    }

    fn quick_card(&mut self, ui: &mut egui::Ui, s: &ServerView, q: &Quick, c: Rect, i: usize) {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(c, ui.id().with(("quick", i)), Sense::click());
        let hot = ctx.animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.14);
        let p = ui.painter().clone();
        look::panel(&p, c, 14.0, q.colour, 0.75 * hot);
        // Its picture, closer as it's pointed at, and the way in over it.
        let art = Rect::from_min_size(c.min + vec2(10.0, 10.0), vec2(88.0, c.height() - 20.0));
        let (focus, tint) = (if q.art == "hero-tables" { (0.74, 0.55) } else { (0.5, 0.30) }, Color32::from_gray((225.0 + 30.0 * hot) as u8));
        if let Some((t, at)) = sharp::tex(&p, q.art, (0, 1), art, focus) {
            let near = 0.035 * hot;
            let uv = Rect::from_min_max(pos2(near, near), pos2(1.0 - near, 1.0 - near));
            p.add(egui::epaint::RectShape::filled(at, CornerRadius::same(9), tint).with_texture(t.id(), uv));
        }
        look::gold_rim(&p, art, 9.0, 1.0, 0.15 + 0.6 * hot);
        if hot > 0.01 {
            let at = art.center();
            p.circle_filled(at, 15.0, Color32::from_black_alpha((120.0 * hot) as u8));
            let k = 6.0;
            p.add(Shape::convex_polygon(vec![at + vec2(-k * 0.6, -k), at + vec2(k * 1.05, 0.0), at + vec2(-k * 0.6, k)], col::GOLD2.gamma_multiply(hot), Stroke::NONE));
        }
        // Who's there, by their faces.
        let mut right = c.right() - 14.0;
        let shown = q.who.len().min(4);
        for (k, uid) in q.who.iter().take(shown).enumerate().rev() {
            let at = pos2(right - 13.0 - 19.0 * (shown - 1 - k) as f32, c.center().y);
            p.circle_filled(at, 14.5, Color32::from_rgb(0x3a, 0xe0, 0x7a));
            let name = s.member_name(uid);
            let face = self.face(&ctx, s, uid);
            crate::app::avatar(&p, at, 12.5, uid, &name, false, look::FOOT, face);
        }
        if shown > 0 {
            right -= 26.0 + 19.0 * (shown - 1) as f32 + 10.0;
        }
        let x = art.right() + 14.0;
        let room = (right - x).max(40.0);
        let live = q.label == "PLAYING NOW";
        let lx = if live {
            // (A light by it: it's happening.)
            let beat = 0.5 + 0.5 * (ui.input(|i| i.time) as f32 * 3.0).sin();
            let at = pos2(x + 4.0, c.top() + 24.0);
            p.circle_filled(at, 3.0 + 4.0 * beat, q.colour.gamma_multiply(0.3 * (1.0 - beat)));
            p.circle_filled(at, 3.0, Color32::from_rgb(0x3a, 0xe0, 0x7a));
            ctx.request_repaint_after(Duration::from_millis(50));
            14.0
        } else {
            0.0
        };
        let label = fitted(&p, q.label, theme::display_font("bebas", 16.0), if live { Color32::from_rgb(0x3a, 0xe0, 0x7a) } else { q.colour }, room - lx, 1);
        p.galley(pos2(x + lx, c.top() + 24.5 - label.size().y / 2.0), label, q.colour);
        let name = fitted(&p, &q.name, theme::bold_font(19.0), col::TEXT, room, 1);
        p.galley(pos2(x, c.center().y + 1.0 - name.size().y / 2.0), name, col::TEXT);
        let line = fitted(&p, &q.line, theme::font(14.5), col::MUTED, room, 1);
        p.galley(pos2(x, c.bottom() - 24.0 - line.size().y / 2.0), line, col::MUTED);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &q.name));
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.floor_opens(s, q.opens);
        }
    }

    /// The way to each kind of game: made as the Games button is, each lit from below in its own colour.
    pub(super) fn chapter_bar(&mut self, ui: &mut egui::Ui, counts: [usize; 4]) {
        let w = (ui.available_width() - 2.0 * SIDE).max(300.0);
        let cols = if w >= 560.0 { 4 } else { 2 };
        let (tw, th, gap) = ((w - (cols - 1) as f32 * 10.0) / cols as f32, 56.0, 10.0);
        let down = 4usize.div_ceil(cols);
        let (row, _) = ui.allocate_exact_size(vec2(w + 2.0 * SIDE, down as f32 * th + (down - 1) as f32 * gap), Sense::hover());
        for (i, c) in Chapter::ALL.into_iter().enumerate() {
            let r = Rect::from_min_size(row.min + vec2(SIDE + (i % cols) as f32 * (tw + gap), (i / cols) as f32 * (th + gap)), vec2(tw, th));
            let resp = ui.interact(r, ui.id().with(("chapter-bar", i)), Sense::click());
            let p = ui.painter();
            let hot = look::dark_face(p, &resp, r, 10.0);
            let colour = c.color();
            // (Its light, up from its foot.)
            look::fill(p, r.shrink(1.5), 9.0, 10, |x, y| {
                let d = 1.0 - (2.0 * x - 1.0).powi(2);
                colour.gamma_multiply((0.10 + 0.16 * hot) * d * (y - 0.35).max(0.0) / 0.65)
            });
            let line = Rect::from_center_size(pos2(r.center().x, r.bottom() - 2.5), vec2((r.width() - 28.0) * (0.45 + 0.55 * hot), 3.0));
            p.rect_filled(line, CornerRadius::same(1), colour);
            let name = p.layout_no_wrap(c.name().to_string(), theme::bold_font(17.0), Color32::WHITE);
            let n = p.layout_no_wrap(counts[i].to_string(), theme::bold_font(14.0), colour);
            let all = 28.0 + name.size().x + 7.0 + n.size().x;
            let x = r.center().x - all / 2.0;
            super::games_menu::heading_icon(p, c, x - 1.0, r.center().y - 1.0);
            p.galley(pos2(x + 28.0, r.center().y - name.size().y / 2.0), name.clone(), mix(col::TEXT, Color32::WHITE, hot));
            p.galley(pos2(x + 28.0 + name.size().x + 7.0, r.center().y - n.size().y / 2.0 + 1.0), n, colour);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, c.name()));
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.poker.casino.jump = Some(Jump::Chapter(c));
            }
        }
    }

    /// A kind of game's heading: its piece, its name in gold, what's there, and a line in its colour that turns to gold.
    pub(super) fn chapter_head(&mut self, ui: &mut egui::Ui, w: f32, c: Chapter, sub: &str) {
        self.floor_anchor(ui, c);
        let (row, _) = ui.allocate_exact_size(vec2(w + 2.0 * SIDE, 62.0), Sense::hover());
        let r = Rect::from_min_size(pos2(row.left() + SIDE, row.top()), vec2(w, 62.0));
        let p = ui.painter();
        let which = match c {
            Chapter::Slots => Piece::Seven,
            Chapter::Poker => Piece::Cards,
            Chapter::Tables => Piece::Dice,
            Chapter::Originals => Piece::Ember,
        };
        super::radial(p, pos2(r.left() + 24.0, r.center().y - 6.0), 46.0, c.color().gamma_multiply(0.28), Color32::TRANSPARENT);
        piece(p, which, Rect::from_center_size(pos2(r.left() + 24.0, r.center().y - 6.0), vec2(50.0, 50.0)), Color32::WHITE);
        let g = look::metal(p, pos2(r.left() + 60.0, r.center().y - 6.0), Align2::LEFT_CENTER, &c.name().to_uppercase(), theme::display_font("anton", 31.0), &look::GOLD, 0.45, None);
        let sub = fitted(p, sub, theme::font(15.5), col::MUTED, r.right() - g.right() - 18.0, 1);
        p.galley(pos2(g.right() + 18.0, g.bottom() - sub.size().y + 2.0), sub, col::MUTED);
        look::flourish(p, r.left(), r.right(), r.bottom() - 3.0, c.color());
    }
}

/// A buy-in to press: "PLAY", and how much (quiet when I haven't it).
pub(crate) fn buy_in(ui: &mut egui::Ui, r: Rect, id: impl std::hash::Hash, chips: u64, can: bool) -> Response {
    let resp = ui.interact(r, ui.id().with(id), if can { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if !can {
        look::quiet_button(p, r, "", 10.0);
        p.text(r.center() - vec2(0.0, 8.5), Align2::CENTER_CENTER, "PLAY", theme::bold_font(11.5), col::MUTED);
        p.text(r.center() + vec2(0.0, 8.0), Align2::CENTER_CENTER, chips_text(chips), theme::bold_font(18.5), col::MUTED);
        return resp;
    }
    look::gold_face(p, &resp, r, 10.0);
    let at = r.center() + vec2(0.0, if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 });
    p.text(at - vec2(0.0, 8.5), Align2::CENTER_CENTER, "PLAY", theme::bold_font(11.5), Color32::from_rgb(0x6a, 0x38, 0x08));
    p.text(at + vec2(0.0, 8.0), Align2::CENTER_CENTER, chips_text(chips), theme::bold_font(19.0), look::INK);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Play for {}", chips_text(chips))));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A heading inside a chapter: its name, a line about it, and a button at its right (whether that's clicked).
pub fn part_head(ui: &mut egui::Ui, title: &str, sub: &str, button: Option<&str>) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.add_space(SIDE);
        let w = (ui.available_width() - SIDE).max(300.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 44.0), Sense::hover());
        let p = ui.painter().clone();
        let g = p.layout_no_wrap(title.to_uppercase(), theme::display_font("bebas", 29.0), col::GOLD2);
        let end = r.left() + g.size().x + 14.0;
        p.galley(pos2(r.left(), r.center().y - g.size().y / 2.0 + 1.0), g, col::GOLD2);
        let mut right = r.right();
        if let Some(b) = button {
            let bw = p.layout_no_wrap(b.to_string(), theme::bold_font(15.5), col::TEXT).size().x + 34.0;
            let br = Rect::from_min_size(pos2(r.right() - bw, r.center().y - 20.0), vec2(bw, 40.0));
            clicked = look::gold_button(ui, br, ("part", title), b, 15.5).clicked();
            right = br.left() - 14.0;
        }
        let sub = fitted(&p, sub, theme::font(15.0), col::MUTED, right - end, 1);
        p.galley(pos2(end, r.center().y - sub.size().y / 2.0 + 2.0), sub, col::MUTED);
    });
    ui.add_space(8.0);
    clicked
}

/// The order today's missions go in: what's nearest to done first, those that are done last.
fn order(all: &[MissionView]) -> Vec<usize> {
    let mut o: Vec<usize> = (0..3).collect();
    let far = |i: &usize| all.get(*i).map_or((2, 0), |m| if m.done { (1, 0) } else { (0, 1_000 - (m.progress as u64 * 1_000 / m.target.max(1) as u64).min(1_000)) });
    o.sort_by_key(far);
    o
}

/// One of today's missions: its piece, what it asks, how far I've got, and what it pays.
fn mission_card(p: &Painter, c: Rect, i: usize, m: Option<&MissionView>, hot: f32) {
    let (colour, which, label) = corner(i);
    let k = m.map_or(0.0, |m| if m.target > 0 { (m.progress as f32 / m.target as f32).clamp(0.0, 1.0) } else { 0.0 });
    let done = m.is_some_and(|m| m.done);
    // (Nearly there, or there: it's lit.)
    look::panel(p, c, 14.0, colour, (if done { 0.7 } else if k >= 0.6 { 0.35 } else { 0.0f32 }).max(0.6 * hot));
    piece(p, which, Rect::from_center_size(pos2(c.left() + 47.0, c.center().y), vec2(72.0, 72.0)), Color32::WHITE);
    let (x, right) = (c.left() + 94.0, c.right() - 16.0);
    let Some(m) = m else {
        p.text(pos2(x, c.top() + 24.0), Align2::LEFT_CENTER, label, theme::display_font("bebas", 16.0), colour);
        return;
    };
    let at = if done { p.text(pos2(right, c.top() + 24.0), Align2::RIGHT_CENTER, "Done", theme::bold_font(14.0), col::WIN) } else { p.text(pos2(right, c.top() + 24.0), Align2::RIGHT_CENTER, format!("{} / {}", m.progress, m.target), theme::bold_font(14.0), if k > 0.0 { col::TEXT } else { col::MUTED }) };
    if done {
        crate::icons::tick(p, Rect::from_center_size(pos2(at.left() - 11.0, c.top() + 24.0), vec2(13.0, 13.0)), col::WIN);
    }
    let label = fitted(p, label, theme::display_font("bebas", 16.0), colour, at.left() - 20.0 - x, 1);
    p.galley(pos2(x, c.top() + 24.5 - label.size().y / 2.0), label, colour);
    let mut size = 17.0;
    let mut words = fitted(p, &m.text, theme::bold_font(size), col::TEXT, right - x, 2);
    if words.rows.len() > 1 {
        size = 15.0;
        words = fitted(p, &m.text, theme::bold_font(size), col::TEXT, right - x, 2);
    }
    p.galley(pos2(x, c.top() + 56.0 - words.size().y / 2.0), words, col::TEXT);
    look::progress(p, Rect::from_min_max(pos2(x, c.bottom() - 44.0), pos2(right, c.bottom() - 34.0)), k, colour);
    let y = c.bottom() - 18.0;
    super::flat_chip(p, pos2(x + 7.0, y), 7.5, 1_000, false);
    let g = p.text(pos2(x + 20.0, y), Align2::LEFT_CENTER, format!("+{}", chips_text(m.chips)), theme::bold_font(14.5), col::GOLD2);
    p.text(pos2(g.right() + 10.0, y), Align2::LEFT_CENTER, format!("+{} XP", m.xp), theme::bold_font(14.0), col::MUTED);
}

/// A poster's frame: its shadow, lifted a little when it's pointed at, its picture, the dark at its foot, and its gold line.
/// Where it is, and how far it's lifted.
pub fn poster(p: &Painter, ctx: &egui::Context, resp: &Response, r: Rect, art: &str, colour: Color32) -> (Rect, f32) {
    let lift = ctx.animate_bool_with_time(resp.id.with("lift"), resp.hovered(), 0.16);
    let r = r.translate(vec2(0.0, -6.0 * lift));
    const POSTER: f32 = 14.0;
    look::shadow(p, r.expand(1.5 * lift), POSTER, 0.8 + 0.2 * lift);
    if lift > 0.01 {
        p.add(egui::epaint::RectShape::filled(r.expand(1.0), CornerRadius::same(POSTER as u8 + 1), colour.gamma_multiply(0.5 * lift)).with_blur_width(22.0));
    }
    // (Closer as it's pointed at. A wide one's cut higher: what a poster's of stands in its upper part.)
    let wide = (r.width() / r.height().max(1.0) / 0.75).max(1.0);
    let tint = Color32::from_gray((226.0 + 29.0 * lift) as u8);
    match sharp::tex(p, art, (0, 1), r, (0.5, if wide > 1.02 { 0.37 } else { 0.5 })) {
        Some((t, at)) => {
            let near = 0.022 * lift;
            let uv = Rect::from_min_max(pos2(near, near), pos2(1.0 - near, 1.0 - near));
            p.add(egui::epaint::RectShape::filled(at, CornerRadius::same(POSTER as u8), tint).with_texture(t.id(), uv));
        }
        None => look::lacquer(p, r, POSTER, colour, 1.0),
    }
    look::fill(p, r, POSTER, 1, |_, y| Color32::from_black_alpha((232.0 * ((y - 0.44) / 0.5).clamp(0.0, 1.0).powf(1.35)) as u8));
    look::gold_rim(p, r, POSTER, 1.0 + 0.6 * lift, 0.12 + 0.88 * lift);
    // A gleam across it, once, as it's pointed at.
    let swept = ctx.animate_value_with_time(resp.id.with("swept"), if resp.hovered() { 1.0 } else { 0.0 }, 0.75);
    if resp.hovered() && swept < 1.0 {
        look::fill(p, r, POSTER, 22, |x, y| Color32::from_white_alpha((34.0 * (1.0 - ((x + 0.35 * (1.0 - y)) - (swept * 1.7 - 0.2)).abs() / 0.16).max(0.0)) as u8));
    }
    (r, lift)
}

/// The button that comes up on a poster: play.
pub fn play_mark(p: &Painter, at: Pos2, lift: f32) {
    if lift <= 0.01 {
        return;
    }
    let rad = 25.0 * (0.75 + 0.25 * lift);
    p.circle_filled(at + vec2(0.0, 2.0), rad + 5.0, Color32::from_black_alpha((110.0 * lift) as u8));
    let r = Rect::from_center_size(at, vec2(2.0 * rad, 2.0 * rad));
    look::fill(p, r, rad, 1, |_, y| mix(mix(Color32::from_rgb(255, 236, 180), col::GOLD, (y * 1.6).min(1.0)), Color32::from_rgb(206, 140, 40), (y - 0.5).max(0.0)).gamma_multiply(lift));
    look::rim(p, r, rad, 1.0, |_, out, _| mix(Color32::from_rgb(120, 72, 14), Color32::from_rgb(255, 250, 226), 0.5 - 0.5 * out.y).gamma_multiply(lift));
    let k = rad * 0.42;
    p.add(Shape::convex_polygon(vec![at + vec2(-k * 0.62, -k), at + vec2(k * 1.05, 0.0), at + vec2(-k * 0.62, k)], look::INK.gamma_multiply(lift), Stroke::NONE));
}

/// The strip wins run along, and its tag at the left. Where the line goes.
pub fn ticker(p: &Painter, r: Rect, tag: &str, t: f32) -> Rect {
    look::lacquer(p, r, 12.0, col::EMBER, 0.8);
    look::gold_rim(p, r, 12.0, 1.0, 0.0);
    let g = p.layout_no_wrap(tag.to_string(), theme::display_font("bebas", 17.0), col::TEXT);
    let dot = pos2(r.left() + 20.0, r.center().y);
    let beat = 0.5 + 0.5 * (t * 3.0).sin();
    p.circle_filled(dot, 4.0 + 4.0 * beat, col::RED.gamma_multiply(0.30 * (1.0 - beat)));
    p.circle_filled(dot, 4.0, Color32::from_rgb(0xff, 0x4a, 0x3a));
    let end = r.left() + 34.0 + g.size().x;
    p.galley(pos2(r.left() + 34.0, r.center().y - g.size().y / 2.0 + 1.0), g, col::TEXT);
    hgrad(p, Rect::from_min_max(pos2(end + 13.0, r.top() + 9.0), pos2(end + 14.0, r.bottom() - 9.0)), col::GOLD_DARK, col::GOLD_DARK);
    Rect::from_min_max(pos2(end + 26.0, r.top()), pos2(r.right() - 14.0, r.bottom()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A kind's posters fill its rows: none's left by itself at the end of a page with room beside it.
    #[test]
    fn posters_fill_their_rows() {
        assert_eq!(rows(14, 7), [7, 7]);
        assert_eq!(rows(14, 6), [5, 5, 4]);
        assert_eq!(rows(14, 5), [5, 5, 4]);
        assert_eq!(rows(5, 4), [3, 2]);
        assert_eq!(rows(5, 7), [5]);
        assert_eq!(rows(3, 7), [3]);
        assert_eq!(rows(0, 7), Vec::<usize>::new());
        for n in 1..40 {
            for most in 1..9 {
                let r = rows(n, most);
                assert_eq!(r.iter().sum::<usize>(), n);
                assert!(r.iter().all(|k| *k <= most) && r[0] - r[r.len() - 1] <= 1, "{n} by {most}: {r:?}");
            }
        }
    }

    /// What's nearest to done is first, and what's done is last.
    #[test]
    fn the_nearest_mission_is_first() {
        let m = |progress, target, done| MissionView { text: String::new(), progress, target, done, xp: 1, chips: 1 };
        assert_eq!(order(&[m(0, 2, false), m(3, 15, false), m(0, 1, false)]), [1, 0, 2]);
        assert_eq!(order(&[m(2, 2, true), m(3, 15, false), m(0, 1, false)]), [1, 2, 0]);
        assert_eq!(order(&[]), [0, 1, 2]);
    }

    /// The row's first two are always the last two games I was at, whoever's playing; then where people are; and something to
    /// begin with for somebody who's new. It never says nobody's there.
    #[test]
    fn whats_next_is_where_i_was_and_where_they_are() {
        use pyr_poker::net::TableSummary;
        let here: std::collections::BTreeMap<String, Vec<String>> = [("dragon".to_string(), vec!["me".into(), "u1".into()]), ("reels:3".to_string(), vec!["u2".into(), "u1".into()]), ("keno".to_string(), vec!["me".into()])].into();
        let name = |u: &str| match u { "u1" => "Mara", "u2" => "Theo", _ => "Blue" }.to_string();
        let recent = ["dragon".to_string(), "blackjack".to_string(), "craps".to_string()];
        let got = quick(&recent, &here, &[], |_| true, "me", name, 5, 4);
        assert_eq!((got[0].label, got[0].name.as_str(), got[0].opens), ("CARRY ON", "Ember Dragon", Opens::Game(Game::Dragon)));
        assert_eq!((got[0].line.as_str(), got[0].who.len()), ("Mara is here now", 1), "not me");
        assert_eq!((got[1].name.as_str(), got[1].line.as_str()), ("Blackjack", "Right where you left off"));
        assert_eq!((got[2].label, got[2].opens, got[2].line.as_str()), ("PLAYING NOW", Opens::Machine(3), "Theo and Mara are here now"));
        assert!(!got.iter().any(|q| q.name == "Keno"), "there's only me at it");
        // Somebody new, with nobody about: where to begin, and poker with bots.
        let first = quick(&[], &Default::default(), &[], |_| false, "me", name, 5, 4);
        assert_eq!(first.iter().map(|q| q.name.as_str()).collect::<Vec<_>>(), ["Blackjack", "Pyr Sevens", "Plinko", "Roulette"]);
        assert!(first.iter().all(|q| q.label == "GOOD TO START WITH"));
        // A table with somebody at it and a seat to spare comes before the machines; a full one, or one with only bots, doesn't.
        let t = |players, bots| TableSummary { id: 9, name: "Mara's table".into(), rules: pyr_poker::game::Rules::holdem(5, 10, 6), buy_in: Default::default(), players, bots, seats: 6, average_pot: 0, hands_per_hour: 0, names: vec!["Mara".into()], owner: String::new() };
        let got = quick(&recent[..1], &here, &[t(1, 3)], |_| true, "me", name, 5, 4);
        assert_eq!((got[1].opens, got[1].line.as_str()), (Opens::Table(9), "Mara · 2 seats open"));
        assert!(!quick(&recent, &here, &[t(2, 4), t(0, 3)], |_| true, "me", name, 5, 4).iter().any(|q| matches!(q.opens, Opens::Table(_))));
        for q in &got {
            assert!(!q.line.is_empty() && !q.line.contains("0 ") && !q.line.contains("nobody"), "{q:?}");
        }
    }

    /// Every game there is has a place, a poster of its own, and a few words.
    #[test]
    fn every_game_has_its_place() {
        let mut posters = std::collections::BTreeSet::new();
        for g in Game::ALL {
            if g != Game::Reels {
                let (name, art, ..) = place(g.id()).unwrap_or_else(|| panic!("{} has no place", g.name()));
                assert!(crate::casino::pics::has(art) && posters.insert(art), "{name}: {art}");
            }
        }
        for m in 0..THEMES.len() {
            let (name, art, _, opens) = place(&pyr_poker::casino::reels_key(m as u8)).unwrap();
            assert!(crate::casino::pics::has(art) && posters.insert(art), "{name}: {art}");
            assert_eq!(opens, Opens::Machine(m as u8));
        }
        assert!(place("reels:99").is_none() && place("nothing").is_none());
    }

    /// The missions fit side by side, with room for what they say; narrower, two and two, then one under the other.
    #[test]
    fn missions_have_room() {
        for w in 300..2400 {
            let w = w as f32;
            let n = across(w);
            let cw = (w - (n - 1) as f32 * GAP) / n as f32;
            assert!(cw - 110.0 >= 150.0, "{w}: {n} of {cw}");
        }
    }
}
