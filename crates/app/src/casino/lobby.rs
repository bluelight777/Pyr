//! What's on the casino's lobby (0.16.29, made of `look`): me and my chips, today's missions, the Bonfire and the Phoenix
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
use super::pace::PACE;
use crate::poker::cards::{chips_short, chips_text};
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

/// The first of these ways to say something that there's room for whole in so many lines, the longest first; the last of them cut short where there's room
/// for none. ("80 XP t…" told nobody anything.)
pub(crate) fn whole<S: AsRef<str>>(p: &Painter, ways: &[S], font: egui::FontId, colour: Color32, w: f32, most: usize) -> std::sync::Arc<egui::Galley> {
    let last = ways.last().map_or("", |s| s.as_ref());
    ways.iter().map(|s| p.layout(s.as_ref().to_string(), font.clone(), colour, w)).find(|g| g.rows.len() <= most && g.size().x <= w).unwrap_or_else(|| fitted(p, last, font, colour, w, most))
}

/// What's to be read in so much `room`: the first of the `ways` to write it that needn't be smaller there than the second of the `sizes`, as big as it fits, and no bigger than the first; or the last of them, as
/// small as it has to be. What's written, and how big.
pub(crate) fn as_it_fits(p: &Painter, ways: &[String], font: impl Fn(f32) -> egui::FontId, sizes: (f32, f32), room: f32) -> (String, f32) {
    let size = |words: &String| sizes.0 * ((room - 0.5) / p.layout_no_wrap(words.clone(), font(sizes.0), Color32::WHITE).size().x.max(1.0)).clamp(0.3, 1.0);
    ways.iter().find(|w| size(w) >= sizes.1).or(ways.last()).map_or_else(Default::default, |w| (w.clone(), size(w)))
}

/// So many chips there: all of their figures, or short where those would be too small to read ("2.1B").
pub(crate) fn chips_there(p: &Painter, n: u64, font: impl Fn(f32) -> egui::FontId, sizes: (f32, f32), room: f32) -> (String, f32) {
    as_it_fits(p, &[chips_text(n), chips_short(n)], font, sizes, room)
}

/// A line about something in fewer and fewer words: without what comes after its last comma or dot, or without its last sentence, and so on. What ends with a
/// full stop does so wherever it's cut. (Under some slots' names there was one, and under others there wasn't.)
pub(crate) fn clauses(line: &str) -> Vec<std::borrow::Cow<'_, str>> {
    let mut ways = vec![line];
    while let Some(cut) = ways.last().and_then(|l| shorter_at(l)) {
        ways.push(&line[..cut]);
    }
    let stops = line.ends_with('.');
    ways.into_iter().map(|w| if stops && !w.ends_with(['.', '!', '?']) { format!("{w}.").into() } else { w.into() }).collect()
}

/// Where a line's cut for the next of its `clauses`. What follows a colon or a semicolon goes as a whole, not a comma at a time ("Blackjack pays 3 to 2; double."
/// was over the table, of "double, split and insurance"), and a comma isn't cut at where there'd be one word left.
fn shorter_at(l: &str) -> Option<usize> {
    let sentence = l.rfind(". ").map_or(0, |i| i + 1);
    let list = [": ", "; "].iter().filter_map(|m| l[sentence..].find(m).map(|i| sentence + i)).filter(|i| l[i + 2..].starts_with(char::is_alphabetic)).min();
    let comma = l.rfind(", ").filter(|i| list.is_none_or(|from| *i < from) && (*i < sentence || l[sentence..*i].trim().contains(' ')));
    comma.max(l.rfind(" · ")).max(list).max(Some(sentence).filter(|i| *i > 0))
}

/// How far the next level is, in fewer and fewer words: "almost there: 80 XP to level 2", "80 XP to level 2", "80 XP to go", "80 XP".
fn shorter(to_go: &str) -> Vec<String> {
    let much = to_go.trim_start_matches("almost there: ");
    let xp = much.split(" to ").next().unwrap_or(much);
    vec![to_go.to_string(), much.to_string(), format!("{xp} to go"), xp.to_string()]
}

/// The colour of a day's mission, by its corner of the casino; its piece.
fn corner(i: usize) -> (Color32, Piece, &'static str) {
    match i {
        0 => (Chapter::Poker.color(), Piece::Cards, "TODAY AT POKER"),
        1 => (Chapter::Tables.color(), Piece::Dice, "TODAY AT THE TABLES"),
        _ => (Chapter::Slots.color(), Piece::Seven, "SLOTS & ORIGINALS"),
    }
}

/// How much bigger each tier's medal is drawn, so they weigh the same (some have wings, some a ring of rays).
pub(crate) const WEIGHT: [f32; 10] = [1.0, 1.0, 1.16, 1.0, 1.12, 1.12, 1.28, 1.16, 1.08, 1.24];

/// How far out each medal's round rim is, of how big its picture is.
const DISC: [f32; 10] = [0.462, 0.462, 0.355, 0.462, 0.335, 0.375, 0.265, 0.255, 0.40, 0.255];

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
    // Its shine: the medal itself again, only its light, brightest under the light and in a gleam that goes over it now and then.
    let gleam = look::gleam(t, 7.0, 2.0);
    let mut m = egui::Mesh::with_texture(tex.id());
    const N: usize = 26;
    for j in 0..=N {
        for i in 0..=N {
            let (x, y) = (i as f32 / N as f32, j as f32 / N as f32);
            let swept = gleam.map_or(0.0, |k| (1.0 - ((x + (1.0 - y) * 0.45) - (k * 1.9 - 0.2)).abs() / 0.15).max(0.0));
            let l = (255.0 * (0.62 * look::sheen(at, x, y) + 0.75 * swept).min(1.0)) as u8;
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
    // And on its rim, the light itself, sliding round as that moves; a fainter one where it's thrown back from below.
    let ring = side * DISC[tier];
    let to = ((look::light() - c.x) / 260.0).clamp(-1.6, 1.6);
    let up = -std::f32::consts::FRAC_PI_2 + to * 0.62;
    let mut m = egui::Mesh::default();
    const ROUND_IT: usize = 96;
    for i in 0..=ROUND_IT {
        let a = i as f32 / ROUND_IT as f32 * std::f32::consts::TAU;
        let l = (a - up).cos().max(0.0).powi(26) + 0.45 * (a - up - std::f32::consts::PI + 0.25).cos().max(0.0).powi(40);
        let v = (250.0 * l.min(1.0)) as u8;
        let lit = Color32::from_rgba_premultiplied(v, (v as f32 * 0.96) as u8, (v as f32 * 0.84) as u8, 0);
        let d = vec2(a.cos(), a.sin());
        for (far, col) in [(ring * 0.915, Color32::TRANSPARENT), (ring * 0.965, lit), (ring * 1.015, Color32::TRANSPARENT)] {
            m.colored_vertex(c + d * far, col);
        }
        if i > 0 {
            let (a, b) = (3 * (i as u32 - 1), 3 * i as u32);
            for k in 0..2 {
                m.add_triangle(a + k, b + k, a + k + 1);
                m.add_triangle(b + k, b + k + 1, a + k + 1);
            }
        }
    }
    p.add(Shape::mesh(m));
    look::glint(p, c + vec2(up.cos(), up.sin()) * ring * 0.965, big * 0.17, 0.8 + 0.2 * (t * 4.1).sin() as f32);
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
    // (Polished: pale where it faces the light above, a dark band where it turns to the room, light again from below.)
    let w = |k: f32| mix(metal, Color32::WHITE, k);
    let d = |k: f32| mix(metal, Color32::BLACK, k);
    let face = [(0.0, w(0.72)), (0.10, w(0.34)), (0.44, w(0.06)), (0.52, d(0.26)), (0.62, d(0.12)), (0.88, w(0.20)), (1.0, d(0.30))];
    look::fill(p, r, 6.0, 44, |x, y| mix(look::along(&face, y), Color32::from_rgb(255, 254, 248), 0.94 * look::sheen(r, x, y)));
    look::rim(p, r, 6.0, 1.25, |at, out, _| mix(mix(d(0.62), w(0.85), 0.5 - 0.5 * out.y), Color32::WHITE, 0.8 * look::sheen(r, (at.x - r.left()) / r.width(), 0.5)));
    // Where the light meets its top edge.
    let at = r.center().x + (look::light() - r.center().x) * r.width() / (r.width() * 0.5 + 190.0);
    if r.x_range().contains(at) {
        let k = 1.0 - ((at - r.center().x).abs() / (r.width() * 0.5)).powi(4);
        look::glint(p, pos2(at + 3.0, r.top() + 1.0), 13.0, 0.95 * k);
    }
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

/// One of the slots that were made anew (0.18), by its statistics key.
pub(crate) fn machine_of(key: &str) -> Option<&'static pyr_poker::casino::show::Machine> {
    pyr_poker::casino::show::machine(key.strip_prefix(Game::Reels.id())?.strip_prefix(':')?.parse().ok()?)
}

/// What somebody may not know yet, in another order each day: one of the slots there are here (`slots`, by their keys), then something else, and so on. (Dec 28: it still offered the old Ember Dragon where
/// the new one is. A game that's been made anew isn't one to begin with.)
fn new_ones(slots: &[String], day: u64) -> Vec<String> {
    const REST: [&str; 10] = ["blackjack", "slots", "plinko", "roulette", "craps", "ember_dragon", "baccarat", "domino", "dice", "keno"];
    let rest: Vec<String> = REST.iter().filter(|k| anew(slots, k).is_none()).map(|k| k.to_string()).collect();
    let turned = |all: &[String]| -> Vec<String> { (0..all.len()).map(|i| all[(i + day as usize) % all.len()].clone()).collect() };
    let (mut a, mut b) = (turned(slots).into_iter(), turned(&rest).into_iter());
    std::iter::from_fn(|| match (a.next(), b.next()) {
        (None, None) => None,
        both => Some([both.0, both.1]),
    })
    .flatten()
    .flatten()
    .collect()
}

/// An older slot, by its statistics key: what its pictures are called, which is what the one that was made from it says it `was`.
pub(super) fn older(key: &str) -> Option<&'static str> {
    match key {
        "ember_dragon" => Some("dragon"),
        "slots" => Some("sevens"),
        _ => THEMES.get(key.strip_prefix(Game::Reels.id())?.strip_prefix(':')?.parse::<usize>().ok()?).map(|t| t.id),
    }
}

/// The one of those slots that an older game has been made into, if it has.
fn anew<'a>(slots: &'a [String], old: &str) -> Option<&'a String> {
    let was = older(old)?;
    slots.iter().find(|k| machine_of(k).is_some_and(|m| m.was == Some(was)))
}

/// What the lobby offers me first, as this server's casino is (`lately`: what I was at, the last first): nothing of a slot that's closed here, nor of the older one it was made from.
fn offered(s: &ServerView, lately: &[String], me: &str, day: u64, n: usize) -> Vec<Quick> {
    let recent: Vec<String> = lately.iter().filter(|k| super::show::has(&s.features, k) && !super::show::closed(s, k)).cloned().collect();
    let busy: std::collections::BTreeMap<String, Vec<String>> = s.poker.casino.here.iter().filter(|(k, _)| !super::show::closed(s, k)).map(|(k, who)| (k.clone(), who.clone())).collect();
    let slots: Vec<String> = super::show::here(s).map(|(m, _)| pyr_poker::casino::reels_key(m)).collect();
    // (What's closed isn't new to me either: with Pyr Sevens closed the first one of that name was offered in its place. Dec 30.)
    quick(&recent, &busy, s.poker.lobby.as_deref().unwrap_or_default(), |k| s.poker.casino.stats.contains_key(k) || super::show::closed(s, k), me, |u| s.member_name(u), day, n, &slots)
}

/// A game by its statistics key: its name, its poster, its kind's colour, and where it is.
fn place(key: &str) -> Option<(String, &'static str, Color32, Opens)> {
    if let Some(m) = key.strip_prefix(Game::Reels.id()).and_then(|k| k.strip_prefix(':')) {
        let m: u8 = m.parse().ok()?;
        if let Some(th) = pyr_poker::casino::show::machine(m) {
            return Some((th.name.to_string(), super::floor::poster(&super::floor::tile(th.id)), Chapter::Slots.color(), Opens::Machine(m)));
        }
        let th = THEMES.get(m as usize)?;
        return Some((th.name.to_string(), super::floor::poster(&format!("reels-{}-tile", th.id)), Chapter::Slots.color(), Opens::Machine(m)));
    }
    let g = Game::from_id(key)?;
    let kind = match g {
        Game::Slots | Game::Dragon | Game::Reels => Chapter::Slots,
        Game::Plinko | Game::Dice | Game::Keno => Chapter::Originals,
        _ => Chapter::Tables,
    };
    (g != Game::Reels).then(|| (g.name().to_string(), super::floor::poster(&format!("tile-{}", match g { Game::Slots => "sevens", Game::Dragon => "dragon", _ => g.id() })), kind.color(), Opens::Game(g)))
}

/// "Mara", "Mara and Theo", "Mara, Theo and 2 more".
pub(super) fn names(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b} and {c}"),
        [a, b, more @ ..] => format!("{a}, {b} and {} more", more.len()),
    }
}

/// Who's at a table of poker: the people there but me by name, me, and so many bots. (An older server gives the names of all of them and
/// doesn't say which are bots': with any there, only how many people there are.)
#[derive(Debug, PartialEq)]
pub(crate) struct Company {
    pub others: Vec<String>,
    pub me: bool,
    pub bots: usize,
    /// People there, me too.
    pub people: usize,
}

impl Company {
    pub fn at(t: &pyr_poker::net::TableSummary, me: &str, name: impl Fn(&str) -> String) -> Company {
        let others = match (t.people.is_empty(), t.bots) {
            (false, _) => t.people.iter().filter(|u| *u != me).map(|u| name(u)).collect(),
            (true, 0) => t.names.clone(),
            _ => Vec::new(),
        };
        Company { others, me: t.people.iter().any(|u| u == me), bots: t.bots, people: t.players }
    }

    /// "Mara, Theo and 2 bots", "You and 3 bots", "3 bots".
    pub fn said(&self) -> String {
        let mut all: Vec<String> = self.me.then(|| "You".to_string()).into_iter().chain(self.others.iter().cloned()).collect();
        if all.is_empty() && self.people > 0 {
            all.push(if self.people == 1 { "1 person".to_string() } else { format!("{} people", self.people) });
        }
        match self.bots {
            0 => {}
            1 => all.push("1 bot".to_string()),
            n => all.push(format!("{n} bots")),
        }
        match all.split_last() {
            None => String::new(),
            Some((last, [])) => last.clone(),
            Some((last, before)) => format!("{} and {last}", before.join(", ")),
        }
    }
}

/// What a game's like in a few words, for somebody who's never been at it (short enough to be read whole on its card).
pub(super) fn in_a_few_words(key: &str) -> &'static str {
    if let Some(m) = machine_of(key) {
        return match m.id {
            "zeus" => "Win, and he gets angry",
            "candy" => "The ground heats up",
            "mole" => "Dig down to the chests",
            "fish" => "Gary eats the money",
            "ronin" => "Two blades, one reel",
            "lives" => "A cat with nine lives",
            "frost" => "What freezes stays",
            "light" => "Losing lights a candle",
            "double" => "Full jars double it",
            "moon" => "Land it, or fly on",
            "high" => "Each win's a note up",
            "grind" => "Small cups grow up",
            "sticky" => "What he grabs sticks",
            "asgard" => "Three jackpots to win",
            "garden" => "Old stones walk home",
            "ember" => "He's learning to count",
            "bluff" => "Sevens bring guests",
            _ => "A game of its own",
        };
    }
    match key {
        "blackjack" => "Beat the dealer to 21",
        "slots" => "A spin can win it all",
        "plinko" => "Drop a ball, and hope",
        "roulette" => "Red, black or a number",
        "craps" => "Two dice, loud table",
        "baccarat" => "Player, or banker?",
        "domino" => "Two against two",
        "dice" => "Pick your odds, roll",
        "keno" => "Pick ten, catch twenty",
        "ember_dragon" => "Feed it till it grows",
        _ => "With its own mini game",
    }
}

/// What I'd most likely want next (`n` of them): the last two games I was at, always in those two places; then where the
/// others are, tables of poker first; and with room left, something I've never tried (`slots`: the keys of those there are here). (Never "nobody's here".)
pub(super) fn quick(recent: &[String], here: &std::collections::BTreeMap<String, Vec<String>>, tables: &[pyr_poker::net::TableSummary], tried: impl Fn(&str) -> bool, me: &str, name: impl Fn(&str) -> String, day: u64, n: usize, slots: &[String]) -> Vec<Quick> {
    let others = |key: &str| -> Vec<String> { here.get(key).map(|w| w.iter().filter(|u| *u != me).cloned().collect()).unwrap_or_default() };
    let mut out: Vec<Quick> = Vec::new();
    let mut had: Vec<String> = Vec::new();
    // (0.16.29) A table I've a seat at still, before anything: it's dealing me out till I'm back.
    let sat: Vec<(&pyr_poker::net::TableSummary, Company)> = tables.iter().map(|t| (t, Company::at(t, me, &name))).collect();
    for (t, who) in sat.iter().filter(|(_, w)| w.me).take(1) {
        let line = if who.others.is_empty() { "Your seat's still yours".to_string() } else { format!("With {}", names(&who.others)) };
        out.push(Quick { label: "BACK TO YOUR SEAT", colour: Chapter::Poker.color(), name: t.name.clone(), line, art: "hero-tables", who: Vec::new(), opens: Opens::Table(t.id) });
    }
    let line = |who: &[String], or: &str| if who.is_empty() { or.to_string() } else { format!("With {}", names(&who.iter().map(|u| name(u)).collect::<Vec<_>>())) };
    for key in recent.iter().filter(|k| place(k).is_some()).take(2) {
        let Some((called, art, colour, opens)) = place(key) else { continue };
        let who = others(key);
        out.push(Quick { label: "CARRY ON", colour, name: called, line: line(&who, "Where you left off"), art, who, opens });
        had.push(key.clone());
    }
    // Tables with people at them and a seat to spare.
    let mut open: Vec<&(&pyr_poker::net::TableSummary, Company)> = sat.iter().filter(|(t, w)| !w.me && t.players > 0 && t.players + t.bots < t.seats).collect();
    open.sort_by_key(|(t, _)| std::cmp::Reverse(t.players));
    for (t, who) in open.into_iter().take(1) {
        let free = t.seats - t.players - t.bots;
        let seats = if free == 1 { "one seat open".to_string() } else { format!("{free} seats open") };
        out.push(Quick {
            label: "PLAYING NOW",
            colour: Chapter::Poker.color(),
            name: t.name.clone(),
            // (An older server doesn't say who they are: the seats, then.)
            line: if who.others.is_empty() { seats.replacen("one", "One", 1) } else { format!("{} · {seats}", names(&who.others)) },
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
    let fresh: Vec<String> = if recent.is_empty() { FIRST.iter().map(|k| anew(slots, k).cloned().unwrap_or(k.to_string())).collect() } else { new_ones(slots, day) };
    for key in fresh.iter().filter(|k| !tried(k) && !had.contains(k)) {
        if out.len() >= n {
            break;
        }
        let Some((called, art, colour, opens)) = place(key) else { continue };
        out.push(Quick { label: if recent.is_empty() { "GOOD TO START WITH" } else { "NEW TO YOU" }, colour, name: called, line: in_a_few_words(key).to_string(), art, who: Vec::new(), opens });
    }
    if out.len() < n && tables.iter().all(|t| t.players == 0) {
        out.push(Quick { label: "RIGHT AWAY", colour: Chapter::Poker.color(), name: "Poker with bots".into(), line: "Friends can join later".into(), art: "hero-tables", who: Vec::new(), opens: Opens::NewTable });
    }
    out.truncate(n);
    out
}

/// Where the lobby's three big cards go in `w`, from their top left: the Poker Room, the Bonfire (nowhere, on a server that has none)
/// and the Phoenix (nowhere, while the slot it's won on is closed). Poker's the biggest, the others one over the other beside it, or one of them by itself in the place of both; in a narrower
/// window under it, side by side while there's room for that. With neither of them it has it all.
fn heroes_at(w: f32, fire: bool, bird: bool) -> [Rect; 3] {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
    let two = |first: Rect, second: Rect, alone: Rect| match (fire, bird) {
        (true, true) => (first, second),
        (true, false) => (alone, Rect::NOTHING),
        (false, true) => (Rect::NOTHING, alone),
        (false, false) => (Rect::NOTHING, Rect::NOTHING),
    };
    if w >= 980.0 {
        let h = (w * 0.335).clamp(392.0, 500.0).round();
        let a = if fire || bird { ((w - GAP) * 0.62).round() } else { w };
        let (x, b) = (a + GAP, w - a - GAP);
        let half = ((h - GAP) / 2.0).round();
        let (f, p) = two(at(x, 0.0, b, half), at(x, half + GAP, b, h - half - GAP), at(x, 0.0, b, h));
        return [at(0.0, 0.0, a, h), f, p];
    }
    let h = (w * 0.52).clamp(350.0, 420.0).round();
    let y = h + GAP;
    let (f, p) = if w >= 680.0 {
        let half = ((w - GAP) / 2.0).round();
        two(at(0.0, y, half, 206.0), at(half + GAP, y, w - half - GAP, 206.0), at(0.0, y, w, 206.0))
    } else {
        two(at(0.0, y, w, 206.0), at(0.0, y + 206.0 + GAP, w, 206.0), at(0.0, y, w, 206.0))
    };
    [at(0.0, 0.0, w, h), f, p]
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
            let about = format!("Free chips every day, more for each day in a row (up to a week). {}", super::store::only_play(self.poker.casino.store.here));
            if me.daily_ready {
                if look::gold_button(ui, b, "daily", &label, 17.0).on_hover_text(about.as_str()).clicked() {
                    self.engine.poker(&s.key, ToServer::Daily);
                }
            } else {
                look::quiet_button(&p, b, &label, if narrow { 12.0 } else { 14.0 });
                ui.interact(b, ui.id().with("daily-taken"), Sense::hover()).on_hover_text(about);
            }
            // (0.16.32) What I have of the store's money, under them: the way to the store.
            if Self::in_the_store(s) {
                self.store_kept(s);
                let lux = s.poker.store.clone().map_or(0, |v| self.lux_shown(&ctx, &v));
                let at = Rect::from_center_size(pos2(b.center().x, r.bottom() - 22.0), vec2(bw, 28.0));
                let resp = ui.interact(at, ui.id().with("my lux"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let hot = ctx.animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
                super::store::amount(&p, at.center(), Align2::CENTER_CENTER, lux, 16.5, mix(super::store::ICE, Color32::WHITE, hot));
                if resp.on_hover_text("Your Lux. The store's where it goes.").clicked() {
                    self.poker.tab = crate::poker::Tab::Store;
                }
            }
            let size = if narrow { 27.0 } else { 38.0 };
            let chips = look::metal(&p, pos2(b.left() - 26.0, r.center().y - 8.0), Align2::RIGHT_CENTER, &chips_text(self.chips_in_the_lobby(s, me.chips)), theme::display_font("anton", size), &look::GOLD, 0.6, look::gleam(t, 9.0, 0.0));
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
                let g = whole(&p, &shorter(&to_go), theme::bold_font(15.5), if near { col::GOLD2 } else { col::TEXT }, x + room - on.right() - 14.0, 1);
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
            if self.ui.anim_on {
                super::pace::ask(&ctx, PACE);
            }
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
        piece(&p, Piece::Ember, Rect::from_center_size(pos2(c.left() + 53.0, c.center().y), vec2(86.0, 86.0)), Color32::from_gray(if ready { 255 } else { 190 }));
        let x = c.left() + 106.0;
        let tier = levels::TIERS[(me.tier as usize).min(9)].0;
        p.text(pos2(x, c.top() + 24.0), Align2::LEFT_CENTER, format!("EMBER BACK · {} AT {}", super::levels::percent(me.ember_bp), tier.to_uppercase()), theme::display_font("bebas", 16.0), col::EMBER);
        let b = Rect::from_min_size(pos2(c.right() - 98.0, c.center().y - 15.0), vec2(84.0, 38.0));
        // (From a few hundred thousand up it ran under the button.)
        let (much, size) = chips_there(&p, me.ember_back, |s| theme::display_font("anton", s), (28.0, 19.0), b.left() - 10.0 - x);
        let have = look::metal(&p, pos2(x, c.center().y + 1.0), Align2::LEFT_CENTER, &much, theme::display_font("anton", size), &look::GOLD, if ready { 0.8 } else { 0.0 }, None);
        if have.right() + 44.0 < b.left() {
            p.text(pos2(have.right() + 8.0, c.center().y + 3.0), Align2::LEFT_CENTER, "chips", theme::font(14.5), col::MUTED);
        }
        let under = fitted(&p, "back from every bet", theme::font(14.5), col::MUTED, c.right() - 14.0 - x, 1);
        p.galley(pos2(x, c.bottom() - 23.0 - under.size().y / 2.0), under, col::MUTED);
        let about = "A share of the house's edge on everything you play, win or lose: the higher your tier, the bigger your share. Claim it any time.";
        if ready {
            let about = if much == chips_text(me.ember_back) { about.to_string() } else { format!("{} chips. {about}", chips_text(me.ember_back)) };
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
        ui.horizontal(|ui| {
            ui.add_space(SIDE);
            // (Nobody can win the phoenix while the slot it's on is closed: then there's nothing said of it.)
            let [room, fire, bird] = heroes_at(w, s.poker.bonfire.is_some(), !s.poker.cast.closed("bluff"));
            let all = room.union(fire).union(bird).size();
            let (r, _) = ui.allocate_exact_size(all, Sense::hover());
            let by = r.min.to_vec2();
            self.poker_hero(ui, s, room.translate(by));
            if fire.is_positive() {
                self.bonfire_hero(ui, s, fire.translate(by));
            }
            if bird.is_positive() {
                self.jackpot_hero(ui, s, bird.translate(by));
            }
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
        let art = art_at(r, shape);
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
        self.backdrop(p, art, r, focus, if art == "tile-bombpot" { 2.5 } else { WIDE }, mix(colour, Color32::from_rgb(9, 6, 7), 0.94));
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
        // (Beside the Poker Room there's no room to say what it is: its name, its pool and the way to it.)
        let small = r.height() < 262.0;
        self.backdrop(&p, "hero-phoenix", r, (if r.width() < r.height() * 1.7 { 0.62 } else { 0.56 }, 0.4), if small { 1.9 } else { 2.3 }, Color32::from_rgb(9, 6, 7));
        look::gold_rim(&p, r, ROUND, 1.5, 0.25 + 0.75 * lit);
        let t = ui.input(|i| i.time);
        let x = r.left() + 26.0;
        let top = if small { 31.0 } else { 38.0 };
        look::metal(&p, pos2(x, r.top() + top), Align2::LEFT_CENTER, "PHOENIX JACKPOT", theme::display_font("anton", if small { 23.0 } else { 25.0 }), &look::GOLD, 0.5, None);
        let shown = self.poker.casino.slots.shown_jackpot(s.poker.casino.jackpot);
        // (As big as fits beside the phoenix.)
        let (words, most) = (chips_text(shown), r.width() * if small { 0.50 } else { 0.46 });
        let mut size = (r.height() * if small { 0.25 } else { 0.19 }).clamp(40.0, 66.0);
        let wide = p.layout_no_wrap(words.clone(), theme::display_font("anton", size), col::GOLD).size().x;
        if wide > most {
            size *= most / wide;
        }
        // (Which Pyr Sevens there is here: where it was made anew it's three phoenixes, and what they win goes by the bet.)
        let anew = super::show::here(s).find(|(_, m)| m.was == Some("sevens")).map(|(n, _)| n);
        let about = if anew.is_some() { "Three phoenixes on Pyr Sevens win it: all of it at 100,000 a spin, your share below that. Every spin feeds it." } else { "Five wild flames on one line of Pyr Sevens take it all. Every spin makes it bigger." };
        let high = if small { 42.0 } else { 46.0 };
        let b = Rect::from_min_size(pos2(x, r.bottom() - if small { 20.0 } else { 22.0 } - high), vec2(if small { 150.0 } else { 168.0 }, high));
        // (In the middle of what's between its name and the way to it, or under its name with what it is after it.)
        let at = if small { (r.top() + top + 14.0 + b.top()) / 2.0 } else { r.top() + 58.0 + size * 0.72 };
        let n = look::metal(&p, pos2(x, at), Align2::LEFT_CENTER, &words, theme::display_font("anton", size), &look::EMBER, 1.0, look::gleam(t, 7.0, 3.5));
        if !small {
            let g = p.layout(about.into(), theme::font(15.5), col::TEXT, (r.width() * 0.44).max(170.0));
            p.galley(pos2(x, n.bottom() + 14.0), g, col::TEXT);
        }
        let resp = if small { resp.on_hover_text(about) } else { resp };
        let spin = look::gold_button(ui, b, "spin-for-it", "Spin for it  ›", if small { 16.0 } else { 17.0 });
        if spin.clicked() || resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            match anew {
                Some(n) => self.show_open(n),
                None => self.poker.casino.game = Some(Game::Slots),
            }
        }
    }

    /// The row under them: what I'd most likely want next (see [`quick`]).
    pub(super) fn quick_row(&mut self, ui: &mut egui::Ui, s: &ServerView, w: f32) {
        let me = s.me.as_ref().map(|m| m.user_id.clone()).unwrap_or_default();
        let cols = across(w);
        let day = pyr_proto::now_ms().max(0) as u64 / 86_400_000;
        let cards = offered(s, &self.casino_recent, &me, day, if cols == 1 { 2 } else { 4 });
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
        if look::off(&p, c, 40.0) {
            return;
        }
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
        let live = matches!(q.label, "PLAYING NOW" | "BACK TO YOUR SEAT");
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
            let n = p.layout_no_wrap(counts[i].to_string(), theme::bold_font(14.0), colour);
            let (name, size) = as_it_fits(p, &[c.name().to_string()], theme::bold_font, (17.0, 13.0), r.width() - 16.0 - 28.0 - 7.0 - n.size().x);
            let name = p.layout_no_wrap(name, theme::bold_font(size), Color32::WHITE);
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
        self.floor_anchor(ui, Jump::Chapter(c));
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
        let sub = whole(p, &clauses(sub), theme::font(15.5), col::MUTED, r.right() - g.right() - 18.0, 1);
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

/// Where so many of them go, along `row`: closer to each other, and narrower, where there isn't room. (0.16.31: on a narrow page the dearest hung out of the card.)
pub(crate) fn buy_ins(row: Rect, n: usize) -> impl Iterator<Item = Rect> {
    const APART: f32 = 10.0;
    let step = ((row.width() + APART) / n.max(1) as f32).min(112.0 + APART);
    (0..n).map(move |k| Rect::from_min_size(pos2(row.left() + step * k as f32, row.top()), vec2(step - APART, 50.0)))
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
        let sub = whole(&p, &clauses(sub), theme::font(15.0), col::MUTED, right - end, 1);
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
    piece(p, which, Rect::from_center_size(pos2(c.left() + 53.0, c.center().y), vec2(86.0, 86.0)), Color32::WHITE);
    let (x, right) = (c.left() + 106.0, c.right() - 16.0);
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

/// How many times as wide as the card's high a wide card's picture is.
pub(super) const WIDE: f32 = 2.9;

/// Where a wide card's picture is: at its right end, `shape` times as wide as it's high.
pub(super) fn art_at(r: Rect, shape: f32) -> Rect {
    Rect::from_min_max(pos2((r.right() - r.height() * shape).max(r.left()), r.top()), r.max)
}

/// How far down its picture the face is, on the posters that have somebody on them.
fn face(art: &str) -> Option<f32> {
    Some(match art {
        "poster-ronin" | "poster-frostbeard" => 0.14,
        "poster-lives" | "poster-fish" => 0.17,
        "poster-mole" => 0.24,
        "poster-asgard" => 0.23,
        "poster-sticky" => 0.28,
        "poster-moon" | "poster-garden" => 0.29,
        "poster-high" | "poster-grinder" => 0.31,
        "poster-bluff" | "poster-bluff-own" => 0.34,
        "poster-light" | "poster-double" => 0.36,
        "poster-ember" => 0.47,
        "poster-candy" => 0.50,
        "poster-zeus" => 0.58,
        _ => return None,
    })
}

/// How far down a wide tile a face is: its name's on the last third of it.
const LOOKS: f32 = 0.36;

/// How a poster `r` big is cut from its picture. (A wide one is cut to the face of whoever's on it, above its name; and if that's nobody, higher than the middle: what a poster's of stands in its upper part.)
fn cut(r: Rect, art: &str) -> (f32, f32) {
    // So much of the height of its picture there's room for.
    let part = 0.75 * r.height() / r.width().max(1.0);
    let y = if part > 0.98 { 0.5 } else { face(art).map_or(0.37, |f| ((f - LOOKS * part) / (1.0 - part)).clamp(0.0, 1.0)) };
    (0.5, y)
}

/// Has its picture made, the size it'll be shown.
pub fn poster_ready(p: &Painter, r: Rect, art: &str) {
    sharp::ready(p, art, (0, 1), r, cut(r, art));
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
    // (Closer as it's pointed at.)
    let tint = Color32::from_gray((226.0 + 29.0 * lift) as u8);
    match sharp::tex(p, art, (0, 1), r, cut(r, art)) {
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

    /// Whoever's on a slot's poster looks out of its tile, however wide that is: their face is well on it, and above the name. (In split view's list of games Zeus was two hands, and the shark a bow tie.)
    #[test]
    fn a_wide_tile_shows_their_face() {
        for m in pyr_poker::casino::show::MACHINES {
            let art = super::super::floor::poster(&format!("tile-{}", m.id));
            let face = face(art).unwrap_or_else(|| panic!("{art}: where's the face?"));
            for (w, h) in [(277.0f32, 156.0f32), (410.0, 156.0), (178.0, 104.0), (240.0, 260.0)] {
                let (part, y) = ((0.75 * h / w).min(1.0), cut(Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h)), art).1);
                let at = (face - y * (1.0 - part)) / part;
                assert!((0.14..=0.60).contains(&at), "{art} at {w}x{h}: the face is {at:.2} down the tile");
            }
        }
    }

    /// However narrow the card, what it costs to play is all on it, each with room for what it says.
    #[test]
    fn what_it_costs_is_on_the_card() {
        for w in [520.0f32, 533.0, 610.0, 900.0] {
            let row = Rect::from_min_size(pos2(26.0, 300.0), vec2(w, 44.0));
            for n in [4usize, 5] {
                let all: Vec<Rect> = buy_ins(row, n).collect();
                assert_eq!(all.len(), n);
                assert!(all.iter().all(|r| r.width() >= 90.0 && r.width() <= 112.1 && r.right() <= row.right() + 0.1), "{w}: {all:?}");
                assert!(all.windows(2).all(|r| r[1].left() - r[0].right() > 9.9), "{w}: {all:?}");
            }
        }
    }

    /// A kind's posters fill its rows: none's left by itself at the end of a page with room beside it.
    /// Poker's the biggest of the three, they don't overlap, they fill the width, and nothing's too small for what's on it.
    #[test]
    fn poker_comes_first() {
        for w in (320..2_600).step_by(7).map(|w| w as f32) {
            for (has, jackpot) in [(true, true), (false, true), (true, false), (false, false)] {
                let [room, fire, bird] = heroes_at(w, has, jackpot);
                assert_eq!((room.min, fire.is_positive(), bird.is_positive()), (pos2(0.0, 0.0), has, jackpot), "{w}");
                let all = room.union(fire).union(bird);
                assert!((all.width() - w).abs() < 0.6 && all.min == pos2(0.0, 0.0), "{w}: {all:?}");
                let them: Vec<Rect> = [room, fire, bird].into_iter().filter(|r| r.is_positive()).collect();
                for (i, a) in them.iter().enumerate() {
                    assert!(i == 0 || room.area() > 1.5 * a.area(), "{w}: something's as big as poker");
                    assert!(a.height() >= 180.0 && a.width() >= 300.0, "{w}: {a:?}");
                    assert!(them[..i].iter().all(|b| !a.shrink(1.0).intersects(*b)), "{w}: one over another");
                }
            }
        }
    }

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
        let here: std::collections::BTreeMap<String, Vec<String>> = [("ember_dragon".to_string(), vec!["me".into(), "u1".into()]), (pyr_poker::casino::reels_key(3), vec!["u2".into(), "u1".into()]), ("keno".to_string(), vec!["me".into()])].into();
        let name = |u: &str| match u { "u1" => "Mara", "u2" => "Theo", _ => "Blue" }.to_string();
        let recent = ["ember_dragon".to_string(), "blackjack".to_string(), "craps".to_string()];
        let got = quick(&recent, &here, &[], |_| true, "me", name, 5, 4, &[]);
        assert_eq!((got[0].label, got[0].name.as_str(), got[0].opens), ("CARRY ON", "Ember Dragon", Opens::Game(Game::Dragon)));
        assert_eq!((got[0].line.as_str(), got[0].who.len()), ("With Mara", 1), "not me");
        assert_eq!((got[1].name.as_str(), got[1].line.as_str()), ("Blackjack", "Where you left off"));
        assert_eq!((got[2].label, got[2].opens, got[2].line.as_str()), ("PLAYING NOW", Opens::Machine(3), "With Theo and Mara"));
        assert!(!got.iter().any(|q| q.name == "Keno"), "there's only me at it");
        // Somebody new, with nobody about: where to begin, and poker with bots.
        let first = quick(&[], &Default::default(), &[], |_| false, "me", name, 5, 4, &[]);
        assert_eq!(first.iter().map(|q| q.name.as_str()).collect::<Vec<_>>(), ["Blackjack", "Pyr Sevens", "Plinko", "Roulette"]);
        assert!(first.iter().all(|q| q.label == "GOOD TO START WITH"));
        // A table with somebody at it and a seat to spare comes before the machines; a full one, or one with only bots, doesn't.
        let t = |players, bots| TableSummary { id: 9, name: "Mara's table".into(), rules: pyr_poker::game::Rules::holdem(5, 10, 6), buy_in: Default::default(), players, bots, seats: 6, average_pot: 0, hands_per_hour: 0, names: vec!["Mara".into(), "Ivy".into(), "Pike".into(), "Jinx".into()], people: vec!["u1".into()], owner: String::new() };
        let got = quick(&recent[..1], &here, &[t(1, 3)], |_| true, "me", name, 5, 4, &[]);
        assert_eq!((got[1].opens, got[1].line.as_str()), (Opens::Table(9), "Mara · 2 seats open"), "the bots aren't anybody");
        // One I'm at myself is my seat to go back to, first of all, with whoever else is there; it isn't somebody playing.
        let mine = TableSummary { people: vec!["me".into()], ..t(1, 3) };
        let got = quick(&recent[..1], &here, std::slice::from_ref(&mine), |_| true, "me", name, 5, 4, &[]);
        assert_eq!((got[0].label, got[0].opens, got[0].line.as_str(), got[1].label), ("BACK TO YOUR SEAT", Opens::Table(9), "Your seat's still yours", "CARRY ON"));
        assert!(got.iter().skip(1).all(|q| !matches!(q.opens, Opens::Table(_))));
        let both = TableSummary { people: vec!["u2".into(), "me".into()], ..t(2, 2) };
        assert_eq!(quick(&[], &here, &[both.clone()], |_| true, "me", name, 5, 4, &[])[0].line, "With Theo");
        // And how it's said in the tables' list; an older server's, which doesn't say who the bots are.
        let said = |t: &TableSummary| Company::at(t, "me", name).said();
        assert_eq!([said(&t(1, 3)), said(&mine), said(&both), said(&TableSummary { people: vec![], names: vec![], ..t(0, 3) }), said(&TableSummary { people: vec![], ..t(1, 3) }), said(&TableSummary { people: vec![], names: vec!["Mara".into(), "Theo".into()], ..t(2, 0) })], ["Mara and 3 bots", "You and 3 bots", "You, Theo and 2 bots", "3 bots", "1 person and 3 bots", "Mara and Theo"].map(String::from));
        assert!(!quick(&recent, &here, &[t(2, 4), t(0, 3)], |_| true, "me", name, 5, 4, &[]).iter().any(|q| matches!(q.opens, Opens::Table(_))));
        for q in &got {
            assert!(!q.line.is_empty() && !q.line.contains("0 ") && !q.line.contains("nobody"), "{q:?}");
        }
        // (Dec 28) Where the slots made anew are, they're what's new, by turns with everything else, and the old game that one of them was isn't offered beside it.
        let slots: Vec<String> = (0..pyr_poker::casino::show::MACHINES.len()).map(|i| pyr_poker::casino::reels_key(pyr_poker::casino::show::FIRST + i as u8)).collect();
        for day in 0..40 {
            assert!(!new_ones(&slots, day).contains(&"ember_dragon".to_string()) && new_ones(&[], day).contains(&"ember_dragon".to_string()));
            let got = quick(&recent[1..2], &Default::default(), &[], |_| false, "me", name, day, 4, &slots);
            assert_eq!((got.len(), got.iter().filter(|q| q.label == "NEW TO YOU").count()), (4, 3));
            // (In that order, but for where I've just been; and there's always something among them that isn't a slot.)
            let want: Vec<String> = new_ones(&slots, day).iter().filter(|k| *k != "blackjack").take(3).map(|k| place(k).unwrap().0).collect();
            assert_eq!(got[1..].iter().map(|q| q.name.clone()).collect::<Vec<_>>(), want);
            assert!(machine_of(&slots[day as usize % slots.len()]).is_some_and(|m| m.name == got[1].name) && got[1..].iter().any(|q| !matches!(q.opens, Opens::Machine(_))), "{got:?}");
        }
    }

    /// (Dec 30) A slot that's closed, its host out of the cast, is offered in no way on any day, nor is the older one it was made from: not as what I was at, nor as new, nor by who's at it. Blue: "when a character
    /// is removed, I want no evidence of them in Pyr Casino other than in the CMS."
    #[test]
    fn a_closed_slot_is_never_offered() {
        use pyr_poker::casino::show::{FIRST, MACHINES};
        use pyr_poker::roster::{Cast, HOSTS, Roster};
        let mut s = ServerView::new("k".into(), "S".into(), String::new());
        s.features = vec![format!("{}{}", pyr_proto::control::SHOW_FEATURE, MACHINES.len())];
        for (id, who) in HOSTS {
            let i = MACHINES.iter().position(|m| m.id == id).unwrap();
            let (m, key) = (&MACHINES[i], pyr_poker::casino::reels_key(FIRST + i as u8));
            let old = m.was.map(|was| ["slots".to_string(), "ember_dragon".into()].into_iter().chain((0..THEMES.len()).map(|i| pyr_poker::casino::reels_key(i as u8))).find(|k| older(k) == Some(was)).unwrap());
            let mut ways = vec![Vec::new(), vec![key.clone()], vec!["keno".to_string()]];
            ways.extend(old.iter().map(|k| vec![k.clone(), key.clone()]));
            for out in [false, true] {
                s.poker.cast = std::sync::Arc::new(Roster::of(&Cast::without(out.then_some(who))));
                s.poker.casino.here = ways.iter().flatten().map(|k| (k.clone(), vec!["u1".to_string()])).collect();
                let names: Vec<String> = [Some(key.clone()), old.clone()].into_iter().flatten().map(|k| place(&k).unwrap().0).collect();
                let mut seen = 0;
                for (day, lately) in (0..60).flat_map(|d| ways.iter().map(move |w| (d, w))) {
                    let got = offered(&s, lately, "me", day, 4);
                    assert_eq!(got.len(), 4, "{who}, day {day}, after {lately:?}");
                    seen += got.iter().filter(|q| names.contains(&q.name)).count();
                }
                assert_eq!(seen == 0, out, "{who} is {}, and {names:?} came up {seen} times", if out { "out" } else { "there" });
            }
        }
    }

    /// Every game there is has a place, a poster of its own, and a few words.
    #[test]
    fn every_game_has_its_place() {
        // (What fits under a name on the narrowest of the four cards, 1,120 across.)
        for k in ["blackjack", "slots", "plinko", "roulette", "craps", "baccarat", "domino", "dice", "keno", "ember_dragon", &pyr_poker::casino::reels_key(3)] {
            assert!(in_a_few_words(k).chars().count() <= 22, "{k}: {}", in_a_few_words(k));
        }
        // (The slots made anew each have some of their own.)
        let mut said = std::collections::BTreeSet::new();
        for (i, m) in pyr_poker::casino::show::MACHINES.iter().enumerate() {
            let words = in_a_few_words(&pyr_poker::casino::reels_key(pyr_poker::casino::show::FIRST + i as u8));
            assert!(words.chars().count() <= 22 && words != "A game of its own" && said.insert(words), "{}: {words}", m.name);
        }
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
        assert!(place(&pyr_poker::casino::reels_key(99)).is_none() && place("nothing").is_none());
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
