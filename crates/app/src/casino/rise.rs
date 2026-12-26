//! A level reached, and a new tier (0.16.29). It was measured off 0.13.28 before: a medal popping up in flat rays, in silence. It's the one
//! thing in the casino that's only ever earned, so it comes down like a seal on a letter now: the room goes dark, the medal lands with a
//! thud and a ring of light, embers fly, and it says in gold what it is, what it paid, and what's next. A new tier is bigger: the old medal
//! shakes with light coming through it, bursts, and the new one lands where it was; then what that gives, what I had beside what I have.
//!
//! None of it's in the way: it's over in a few seconds, and a click sends it off.

use std::f32::consts::TAU;

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use pyr_poker::levels;

use super::levels::{Burst, tier_color};
use super::{chips_text, lobby, look, mix, sharp};
use crate::poker::cards::count;
use crate::theme;

/// How long a level's moment is, and a tier's.
pub const LEVEL: f32 = 4.2;
pub const TIER: f32 = 7.6;
/// At a poker table it waits this long after the hand that did it: who won and with what is seen first, and the pot come over to them and what it was
/// (the chips are with them 2.4 s after this is told of, and the next hand's dealt at 7.6: a level's moment is over by then).
pub const AFTER_A_HAND: std::time::Duration = std::time::Duration::from_millis(3_200);
/// And how long after a round in a game. (Dec 25, filmed: it began in the very frame the dice stopped in, over what they'd come to.)
pub const AFTER_A_ROUND: std::time::Duration = std::time::Duration::from_millis(900);
/// When the medal hits; and for a tier, when the old one bursts and the new one hits. (The sounds in `poker_sfx` keep this time.)
const LANDS: f32 = 0.30;
const BREAKS: f32 = 0.85;
const TIER_LANDS: f32 = 1.20;

/// 0 to 1, eased at both ends.
pub(crate) fn sm(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A number that looks picked at random, the same every time: 0 to 1.
fn rnd(i: usize, k: u32) -> f32 {
    let x = (i as u32).wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    let x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    ((x ^ (x >> 12)) & 0xffff) as f32 / 65_535.0
}

/// Light that's added to what's there: `c`, `k` strong.
pub(crate) fn lit(c: Color32, k: f32) -> Color32 {
    let v = |x: u8| (x as f32 * k.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_premultiplied(v(c.r()), v(c.g()), v(c.b()), 0)
}

/// Beams of light standing out from `c`, `n` of them, each `share` of its part of the way round: bright by the middle, soft at their sides,
/// gone `reach` out.
#[allow(clippy::too_many_arguments)]
pub(crate) fn beams(p: &egui::Painter, c: Pos2, reach: f32, n: usize, share: f32, turn: f32, colour: Color32, k: f32) {
    if k <= 0.003 {
        return;
    }
    let mut m = egui::Mesh::default();
    for i in 0..n {
        // (No two alike.)
        let a = turn + (i as f32 + 0.35 * (rnd(i, 3) - 0.5)) / n as f32 * TAU;
        let half = TAU / n as f32 * share * 0.5 * (0.7 + 0.6 * rnd(i, 4));
        let far = reach * (0.72 + 0.28 * rnd(i, 5));
        let first = m.vertices.len() as u32;
        for (r, b) in [(0.04, 0.75), (0.30, 1.0), (0.65, 0.42), (1.0, 0.0)] {
            for (side, s) in [(-1.0f32, 0.0), (0.0, 1.0), (1.0, 0.0)] {
                let (y, x) = (a + side * half).sin_cos();
                m.colored_vertex(c + vec2(x, y) * far * r, lit(colour, k * b * s));
            }
        }
        for row in 0..3u32 {
            for s in 0..2u32 {
                let q = first + row * 3 + s;
                m.add_triangle(q, q + 1, q + 3);
                m.add_triangle(q + 1, q + 4, q + 3);
            }
        }
    }
    p.add(Shape::mesh(m));
}

/// A ring of light going out from `c`, `u` of the way (0 to 1).
pub(crate) fn wave(p: &egui::Painter, c: Pos2, from: f32, to: f32, wide: f32, colour: Color32, u: f32) {
    if !(0.0..1.0).contains(&u) {
        return;
    }
    let out = 1.0 - (1.0 - u).powi(3);
    let (r, w, k) = (from + (to - from) * out, wide * (1.0 - 0.75 * u), (1.0 - u).powf(1.4));
    const N: u32 = 96;
    let mut m = egui::Mesh::default();
    for i in 0..=N {
        let (y, x) = (i as f32 / N as f32 * TAU).sin_cos();
        for (off, b) in [(-1.0, 0.0), (0.0, 1.0), (0.45, 0.0)] {
            m.colored_vertex(c + vec2(x, y) * (r + off * w), lit(colour, k * b));
        }
        if i > 0 {
            let (a, b) = (3 * (i - 1), 3 * i);
            for k in 0..2 {
                m.add_triangle(a + k, b + k, a + k + 1);
                m.add_triangle(b + k, b + k + 1, a + k + 1);
            }
        }
    }
    p.add(Shape::mesh(m));
}

/// Embers thrown out from round `c`, `s` seconds ago: fast, then slower, then falling, each going out by itself.
pub(crate) fn embers(p: &egui::Painter, c: Pos2, from: f32, k: f32, n: usize, seed: u32, colour: Color32, s: f32) {
    if s < 0.0 {
        return;
    }
    for i in 0..n {
        let life = 0.55 + 1.0 * rnd(i, seed + 1);
        if s > life {
            continue;
        }
        let a = (i as f32 + rnd(i, seed + 2)) / n as f32 * TAU;
        let (y, x) = a.sin_cos();
        let fast = (300.0 + 520.0 * rnd(i, seed + 3)) * k;
        // (It's slowed by the air: so far, and going this fast.)
        let drag = 2.6;
        let at = |s: f32| c + vec2(x, y) * (from + fast * (1.0 - (-drag * s).exp()) / drag) + vec2(0.0, 150.0 * k * s * s);
        let (now, was) = (at(s), at((s - 0.045).max(0.0)));
        let left = 1.0 - s / life;
        let hot = mix(colour, Color32::from_rgb(255, 244, 214), left);
        let size = (1.3 + 2.0 * rnd(i, seed + 4)) * k * (0.5 + 0.5 * left);
        p.line_segment([was, now], Stroke::new(size, lit(hot, 0.65 * left)));
        super::radial(p, now, size * 3.2, lit(hot, 0.75 * left), Color32::TRANSPARENT);
    }
}

/// The medal of `tier`, `size` across.
fn medal(p: &egui::Painter, tier: usize, c: Pos2, size: f32, tint: Color32) {
    let tier = tier.min(9);
    let size = size * lobby::WEIGHT[tier];
    // (A shade of itself under it: it's over the page.)
    super::radial(p, c + vec2(0.0, size * 0.06), size * 0.62, Color32::from_black_alpha((150.0 * tint.a() as f32 / 255.0) as u8), Color32::TRANSPARENT);
    sharp::draw(p, "tier-medals", (tier as u32, 10), Rect::from_center_size(c, vec2(size, size)), (0.5, 0.5), 0.0, tint);
}

/// How big the medal is `s` seconds before (less than 0) or after it hits, of its own size; and how solid.
fn stamped(s: f32) -> (f32, f32) {
    if s < 0.0 {
        let u = (1.0 + s / LANDS).clamp(0.0, 1.0);
        (1.0 + 1.35 * (1.0 - u * u * u), (u * 2.2).min(1.0))
    } else {
        (1.0 - 0.075 * (-9.0 * s).exp() * (26.0 * s).cos(), 1.0)
    }
}

/// Everything round a medal that hit `s` seconds ago: the flash, the rings, the embers, the beams that stay.
#[allow(clippy::too_many_arguments)]
fn impact(p: &egui::Painter, c: Pos2, size: f32, k: f32, big: f32, colour: Color32, s: f32, clock: f32) {
    let warm = mix(colour, Color32::from_rgb(255, 214, 140), 0.45);
    let stay = sm((s + 0.05) / 0.35);
    super::radial(p, c, size * 1.55 * big, lit(colour, 0.30 * stay), Color32::TRANSPARENT);
    beams(p, c, 560.0 * k * big, 18, 0.62, clock * 0.13, colour, 0.34 * stay);
    beams(p, c, 420.0 * k * big, 11, 0.40, -clock * 0.09, warm, 0.30 * stay);
    if s >= 0.0 {
        let flash = (1.0 - s / 0.34).max(0.0).powi(2);
        super::radial(p, c, size * (1.1 + 1.5 * (s / 0.34).min(1.0)) * big, lit(Color32::from_rgb(255, 246, 226), 0.95 * flash), Color32::TRANSPARENT);
        wave(p, c, size * 0.44, 470.0 * k * big, 20.0 * k, warm, s / 0.80);
        wave(p, c, size * 0.44, 330.0 * k * big, 11.0 * k, Color32::from_rgb(255, 240, 210), (s - 0.07) / 0.70);
        embers(p, c, size * 0.44, k * big.sqrt(), (34.0 * big) as usize, 10, colour, s);
        embers(p, c, size * 0.40, k * 0.62, (18.0 * big) as usize, 40, Color32::from_rgb(255, 170, 70), s);
    }
}

/// Words in gold that come up into their place: `s` seconds after they start.
#[allow(clippy::too_many_arguments)]
pub(crate) fn words(p: &egui::Painter, at: Pos2, text: &str, size: f32, metal: &look::Metal, s: f32, k: f32, room: f32) {
    if s <= 0.0 {
        return;
    }
    let u = 1.0 - (1.0 - (s / 0.26).min(1.0)).powi(3);
    let mut p = p.clone();
    p.set_opacity(p.opacity() * (s / 0.12).min(1.0));
    // (One size from the start: letters growing would be cut afresh for every one of them.)
    let wide = p.layout_no_wrap(text.to_string(), theme::display_font("anton", size), Color32::WHITE).size().x;
    let size = (size * (room / wide.max(1.0)).min(1.0)).round();
    look::metal(&p, at + vec2(0.0, 22.0 * k * (1.0 - u)), Align2::CENTER_CENTER, text, theme::display_font("anton", size), metal, 1.0, (s > 0.45 && s < 1.35).then_some((s - 0.45) / 0.9));
}

/// A quieter line under them, with a hair of gold to each side of it.
pub(crate) fn under(p: &egui::Painter, at: Pos2, text: &str, size: f32, colour: Color32, s: f32, k: f32) {
    if s <= 0.0 {
        return;
    }
    let a = sm(s / 0.30);
    let mut p = p.clone();
    p.set_opacity(p.opacity() * a);
    let g = p.layout_no_wrap(text.to_string(), theme::display_font("bebas", size), colour);
    let half = g.size().x / 2.0;
    p.galley(pos2(at.x - half, at.y - g.size().y / 2.0), g, colour);
    let long = 90.0 * k * a;
    let y = at.y - 1.0;
    super::hgrad(&p, Rect::from_min_max(pos2(at.x - half - 16.0 - long, y), pos2(at.x - half - 16.0, y + 1.5)), Color32::TRANSPARENT, colour.gamma_multiply(0.7));
    super::hgrad(&p, Rect::from_min_max(pos2(at.x + half + 16.0, y), pos2(at.x + half + 16.0 + long, y + 1.5)), colour.gamma_multiply(0.7), Color32::TRANSPARENT);
}

/// The chips it paid, counting up, on a plate of their own.
pub(crate) fn paid(p: &egui::Painter, at: Pos2, chips: u64, size: f32, s: f32) {
    if chips == 0 || s <= 0.0 {
        return;
    }
    let a = sm(s / 0.18);
    let mut p = p.clone();
    p.set_opacity(p.opacity() * a);
    let u = (s / 1.0).min(1.0);
    let shown = (chips as f64 * (1.0 - (1.0 - u as f64).powi(3))).round() as u64;
    let font = || theme::display_font("anton", size);
    // (As wide as it'll come to, so nothing shifts as it counts.)
    let full = p.layout_no_wrap(format!("+{}", chips_text(chips)), font(), Color32::WHITE).size();
    let word = p.layout_no_wrap("chips".into(), theme::bold_font((size * 0.44).round()), look::SAID);
    let wide = full.x + 12.0 + word.size().x + 44.0;
    let plate = Rect::from_center_size(at, vec2(wide, size * 1.62));
    look::fill(&p, plate, plate.height() / 2.0, 1, |_, y| mix(Color32::from_rgb(20, 10, 10), Color32::from_rgb(44, 24, 18), y));
    look::gold_rim(&p, plate, plate.height() / 2.0, 1.5, 0.4 + 0.6 * (1.0 - (s - 1.0).abs() * 3.0).max(0.0));
    look::metal(&p, pos2(plate.left() + 22.0, at.y), Align2::LEFT_CENTER, &format!("+{}", chips_text(shown)), font(), &look::GOLD, 0.0, (s > 1.0 && s < 1.7).then_some((s - 1.0) / 0.7));
    let y = at.y - word.size().y / 2.0 + size * 0.05;
    p.galley(pos2(plate.right() - 22.0 - word.size().x, y), word, look::SAID);
}

/// What's to come: the next tier, and how far it is.
fn next(level: u32) -> Option<String> {
    let t = levels::tier(level);
    let (name, from) = levels::TIERS.get(t + 1)?;
    let to_go = u64::from(from.saturating_sub(level));
    Some(format!("Next tier: {name}, {} to go", count(to_go, "level", "levels")))
}

/// How big it's drawn on a page so high.
fn scale(area: Rect) -> f32 {
    (area.height() / 800.0).min(area.width() / 760.0).clamp(0.5, 1.2)
}

/// A level reached, `t` seconds in.
pub fn level_up(p: &egui::Painter, area: Rect, b: &Burst, t: f32, clock: f32) {
    let mut p = p.with_clip_rect(area);
    let k = scale(area);
    p.set_opacity(sm(t / 0.16) * sm((LEVEL - t) / 0.55));
    let tier = levels::tier(b.level);
    let colour = tier_color(tier);
    let s = t - LANDS;
    let c = pos2(area.center().x, area.top() + area.height() * 0.40);
    let size = 216.0 * k;
    p.rect_filled(area, 0.0, Color32::from_black_alpha(178));
    impact(&p, c, size, k, 1.0, colour, s, clock);
    let (big, solid) = stamped(s);
    medal(&p, tier, c + knock(s, 5.0 * k), size * big, Color32::WHITE.gamma_multiply(solid));
    glints(&p, c, size, s);
    words(&p, pos2(c.x, c.y + 154.0 * k), &format!("LEVEL {}", b.level), 66.0 * k, &look::GOLD, s - 0.10, k, area.width() - 60.0);
    under(&p, pos2(c.x, c.y + 212.0 * k), &levels::title(b.level), (27.0 * k).round(), mix(colour, Color32::WHITE, 0.40), s - 0.34, k);
    paid(&p, pos2(c.x, c.y + 268.0 * k), b.chips, (33.0 * k).round(), s - 0.52);
    if let Some(words) = next(b.level) {
        let a = sm((s - 1.25) / 0.4);
        p.text(pos2(c.x, c.y + 324.0 * k), Align2::CENTER_CENTER, words, theme::font((16.5 * k).round().max(14.0)), look::QUIET.gamma_multiply(a));
    }
}

/// Where the hit puts it for a moment.
pub(crate) fn knock(s: f32, far: f32) -> Vec2 {
    if !(0.0..0.30).contains(&s) {
        return Vec2::ZERO;
    }
    let k = far * (1.0 - s / 0.30).powi(2);
    vec2((s * 95.0).sin() * k, (s * 71.0 + 1.0).sin() * k)
}

/// Light catching a medal's edge here and there after it's come to rest.
fn glints(p: &egui::Painter, c: Pos2, size: f32, s: f32) {
    for (i, (x, y)) in [(-0.27, -0.24), (0.30, 0.10), (-0.04, 0.33), (0.18, -0.34)].into_iter().enumerate() {
        let u = (s - 0.42 - 0.62 * i as f32) / 0.55;
        if (0.0..1.0).contains(&u) {
            look::glint(p, c + vec2(x, y) * size, size * 0.17, (u * std::f32::consts::PI).sin());
        }
    }
}

/// A new tier, `t` seconds in.
pub fn tier_up(p: &egui::Painter, area: Rect, b: &Burst, t: f32, clock: f32) {
    let mut p = p.with_clip_rect(area);
    let k = scale(area);
    p.set_opacity(sm(t / 0.20) * sm((TIER - t) / 0.60));
    let tier = levels::tier(b.level);
    let (colour, was) = (tier_color(tier), tier_color(tier.saturating_sub(1)));
    let s = t - TIER_LANDS;
    let c = pos2(area.center().x, area.top() + area.height() * 0.335);
    let size = 232.0 * k;
    p.rect_filled(area, 0.0, Color32::from_black_alpha(206));
    if t < BREAKS {
        // The old one: it shakes, and light gets out of it, more and more.
        let u = t / BREAKS;
        let hot = u.powi(2);
        beams(&p, c, 330.0 * k * (0.5 + 0.5 * u), 13, 0.30, 0.4, mix(was, Color32::from_rgb(255, 236, 200), 0.6), 0.75 * hot);
        super::radial(&p, c, size * 0.95, lit(colour, 0.55 * hot), Color32::TRANSPARENT);
        let shake = 6.0 * k * hot;
        let at = c + vec2((t * 83.0).sin(), (t * 97.0 + 0.7).sin()) * shake;
        medal(&p, tier.saturating_sub(1), at, size * 0.86, Color32::WHITE);
        super::radial(&p, at, size * 0.46, lit(Color32::from_rgb(255, 240, 214), 0.85 * hot * hot), Color32::TRANSPARENT);
    } else {
        // It bursts: its light, its embers and pieces of it; then the new one, into the same place.
        let gone = t - BREAKS;
        let flash = (1.0 - gone / 0.30).max(0.0).powi(2);
        embers(&p, c, size * 0.25, k * 1.15, 44, 70, was, gone);
        shards(&p, c, size * 0.32, k, was, gone);
        wave(&p, c, size * 0.3, 520.0 * k, 24.0 * k, was, gone / 0.75);
        super::radial(&p, c, size * (0.9 + 1.4 * (gone / 0.30).min(1.0)), lit(Color32::from_rgb(255, 246, 226), flash), Color32::TRANSPARENT);
        // A pillar of the tier's own light.
        pillar(&p, area, c.x, 150.0 * k, colour, 0.40 * sm((s + 0.12) / 0.4));
        impact(&p, c, size, k, 1.45, colour, s, clock);
        let (big, solid) = stamped(s);
        if s > -LANDS {
            medal(&p, tier, c + knock(s, 9.0 * k), size * big, Color32::WHITE.gamma_multiply(solid));
        }
        glints(&p, c, size, s);
    }
    let gold = if tier == 9 { &look::EMBER } else { &look::GOLD };
    under(&p, pos2(c.x, c.y + 148.0 * k), "A new tier", (25.0 * k).round(), mix(colour, Color32::WHITE, 0.45), s - 0.12, k);
    words(&p, pos2(c.x, c.y + 204.0 * k), &levels::TIERS[tier].0.to_uppercase(), 82.0 * k, gold, s - 0.24, k, area.width() - 60.0);
    // What it gives, each beside what I had.
    let (old, new) = (tier.saturating_sub(1), tier);
    let times = |t: usize| format!("×{:.2}", levels::daily_x100(t) as f64 / 100.0);
    let weekly = |t: usize| if t == 0 { "none".to_string() } else { format!("+{}%", levels::WEEKLY_PERCENT) };
    let all = [
        ("Ember Back", super::levels::percent(levels::ember_bp(old)), super::levels::percent(levels::ember_bp(new))),
        ("Daily chips", times(old), times(new)),
        ("Weekly bonus", weekly(old), weekly(new)),
    ];
    let (w, h, gap) = (190.0 * k.max(0.8), 82.0 * k.max(0.8), 12.0);
    let w = w.min((area.width() - 40.0 - 2.0 * gap) / 3.0);
    let top = c.y + 262.0 * k;
    for (i, (what, had, have)) in all.into_iter().enumerate() {
        let a = s - 0.85 - 0.17 * i as f32;
        if a <= 0.0 {
            continue;
        }
        let u = 1.0 - (1.0 - (a / 0.24).min(1.0)).powi(3);
        let r = Rect::from_min_size(pos2(c.x + (i as f32 - 1.0) * (w + gap) - w / 2.0, top + 16.0 * k * (1.0 - u)), vec2(w, h));
        let mut p = p.clone();
        p.set_opacity(p.opacity() * sm(a / 0.16));
        look::panel(&p, r, 14.0, colour, 0.35 + 0.65 * (1.0 - a / 0.5).max(0.0));
        let better = had != have;
        let size = (30.0 * k.max(0.8)).round();
        let y = r.top() + h * 0.40;
        if better {
            let g = p.layout_no_wrap(had, theme::bold_font((17.0 * k.max(0.8)).round()), look::FAINT);
            let g2 = p.layout_no_wrap(have.clone(), theme::display_font("anton", size), Color32::WHITE);
            let whole = g.size().x + 26.0 + g2.size().x;
            let x = r.center().x - whole / 2.0;
            let gw = g.size().x;
            p.galley(pos2(x, y - g.size().y / 2.0), g, look::FAINT);
            // (An arrow between them.)
            let (ax, ink) = (x + gw + 7.0, mix(colour, Color32::WHITE, 0.3));
            p.line_segment([pos2(ax, y), pos2(ax + 11.0, y)], Stroke::new(2.0f32, ink));
            p.add(Shape::convex_polygon(vec![pos2(ax + 8.0, y - 4.5), pos2(ax + 14.0, y), pos2(ax + 8.0, y + 4.5)], ink, Stroke::NONE));
            look::metal(&p, pos2(x + gw + 26.0, y), Align2::LEFT_CENTER, &have, theme::display_font("anton", size), &look::GOLD, 0.0, None);
        } else {
            look::metal(&p, pos2(r.center().x, y), Align2::CENTER_CENTER, &have, theme::display_font("anton", size), &look::GOLD, 0.0, None);
        }
        p.text(pos2(r.center().x, r.bottom() - h * 0.20), Align2::CENTER_CENTER, what, theme::font((15.0 * k.max(0.8)).round().max(13.0)), look::QUIET);
    }
    paid(&p, pos2(c.x, top + h + 44.0 * k), b.chips, (36.0 * k).round(), s - 1.55);
    let a = sm((s - 2.3) / 0.4);
    let felt = if matches!(tier, 3 | 5 | 8) { " and felt are" } else { " is" };
    let words = format!("The {} frame{felt} yours{}", levels::TIERS[tier].0, next(b.level).map_or(String::new(), |n| format!("  ·  {n}")));
    p.text(pos2(c.x, top + h + 98.0 * k), Align2::CENTER_CENTER, words, theme::font((16.5 * k).round().max(14.0)), look::QUIET.gamma_multiply(a));
}

/// Pieces of the old medal, flying.
fn shards(p: &egui::Painter, c: Pos2, from: f32, k: f32, colour: Color32, s: f32) {
    for i in 0..22 {
        let life = 0.7 + 0.5 * rnd(i, 91);
        if s > life {
            continue;
        }
        let a = (i as f32 + rnd(i, 92)) / 22.0 * TAU;
        let (y, x) = a.sin_cos();
        let q = c + vec2(x, y) * (from * rnd(i, 93) + (420.0 + 420.0 * rnd(i, 94)) * k * (1.0 - (-2.0 * s).exp()) / 2.0) + vec2(0.0, 420.0 * k * s * s);
        let size = (6.0 + 10.0 * rnd(i, 95)) * k;
        let turn = a + s * (6.0 + 9.0 * rnd(i, 96));
        // (It turns in the air: now its face to the light, now its edge.)
        let face = (s * (7.0 + 6.0 * rnd(i, 97)) + a).cos();
        let ink = mix(mix(colour, Color32::BLACK, 0.55), Color32::from_rgb(255, 240, 206), 0.5 + 0.5 * face).gamma_multiply((1.0 - s / life).min(0.35) / 0.35);
        let at = |a: f32, r: f32| { let (y, x) = (turn + a).sin_cos(); q + vec2(x, y * (0.25 + 0.75 * face.abs())) * size * r };
        p.add(Shape::convex_polygon(vec![at(0.0, 1.0), at(2.0, 0.8), at(3.9, 1.1)], ink, Stroke::NONE));
    }
}

/// A pillar of light up the page at `x`, soft at its sides, thinning out toward the top and the foot.
fn pillar(p: &egui::Painter, area: Rect, x: f32, half: f32, colour: Color32, k: f32) {
    if k <= 0.003 {
        return;
    }
    let mut m = egui::Mesh::default();
    let rows = [(0.0, 0.0), (0.25, 0.8), (0.42, 1.0), (0.62, 0.75), (1.0, 0.0)];
    for (y, b) in rows {
        for (off, s) in [(-1.0, 0.0), (-0.42, 0.45), (0.0, 1.0), (0.42, 0.45), (1.0, 0.0)] {
            m.colored_vertex(pos2(x + off * half, area.top() + y * area.height()), lit(colour, k * b * s));
        }
    }
    for row in 0..rows.len() as u32 - 1 {
        for i in 0..4 {
            let a = row * 5 + i;
            m.add_triangle(a, a + 1, a + 5);
            m.add_triangle(a + 1, a + 6, a + 5);
        }
    }
    p.add(Shape::mesh(m));
}

/// Where a moment is, `whole` long, that began at `since` (or hasn't yet): how far into it, or none if it isn't its time. It's put off while
/// it's my turn to play, and if my turn comes while it's showing it goes, once it's been seen to land.
pub fn at(since: &mut std::time::Instant, whole: f32, my_turn: bool) -> Option<f32> {
    use std::time::{Duration, Instant};
    let now = Instant::now();
    if now < *since {
        return None;
    }
    let t = (now - *since).as_secs_f32();
    if my_turn {
        if t < 0.05 {
            *since = now + Duration::from_millis(400);
            return None;
        }
        // (To where it starts to go out.)
        if t > 1.1 && t < whole - 0.60 {
            *since -= Duration::from_secs_f32(whole - 0.60 - t);
            return Some(whole - 0.60);
        }
    }
    Some(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// It never stands between me and a hand: it waits while it's my turn, and is gone soon after my turn comes.
    #[test]
    fn it_keeps_out_of_the_way_of_a_hand() {
        // After a hand: not yet.
        let mut since = Instant::now() + AFTER_A_HAND;
        assert_eq!(at(&mut since, LEVEL, false), None);
        // Its time's come, but it's my turn: put off, and put off again.
        for _ in 0..3 {
            let mut since = Instant::now();
            assert_eq!(at(&mut since, LEVEL, true), None);
            assert!(since > Instant::now() + Duration::from_millis(300));
        }
        // Showing when my turn comes: nearly over at once; and left alone if it's nobody's business.
        let mut since = Instant::now() - Duration::from_millis(1_800);
        assert!((at(&mut since, LEVEL, false).unwrap() - 1.8).abs() < 0.05);
        assert!(at(&mut since, LEVEL, true).unwrap() >= LEVEL - 0.60);
        assert!((at(&mut since, LEVEL, true).unwrap() - (LEVEL - 0.60)).abs() < 0.05, "it goes out from there, it doesn't start again");
    }

    fn drawn(size: Vec2, tier: bool, level: u32, t: f32) -> Vec<egui::epaint::ClippedShape> {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let area = Rect::from_min_size(pos2(260.0, 40.0), size);
        let b = Burst { level, tier_up: tier, chips: 12_400, since: Instant::now(), heard: true };
        let mut out = Vec::new();
        for _ in 0..2 {
            out = ctx.run(Default::default(), |ctx| {
                let p = ctx.layer_painter(egui::LayerId::background());
                if tier { tier_up(&p, area, &b, t, 3.0) } else { level_up(&p, area, &b, t, 3.0) }
            }).shapes;
        }
        out
    }

    /// Every word of it's on the page, on the smallest page the casino has as on a big one, and none lies over another.
    #[test]
    fn all_of_it_is_on_the_page() {
        for size in [vec2(640.0, 500.0), vec2(1000.0, 640.0), vec2(1340.0, 940.0)] {
            for (tier, level, t) in [(false, 13, 2.6), (false, 100, 2.6), (true, 10, 5.0), (true, 40, 5.0), (true, 100, 5.0)] {
                let area = Rect::from_min_size(pos2(260.0, 40.0), size);
                let mut lines: Vec<(String, Rect)> = Vec::new();
                for s in drawn(size, tier, level, t) {
                    if let Shape::Text(text) = &s.shape {
                        lines.push((text.galley.text().to_string(), text.visual_bounding_rect()));
                    }
                }
                assert!(lines.len() >= 2, "{lines:?}");
                for (i, (words, r)) in lines.iter().enumerate() {
                    assert!(area.contains_rect(*r), "{size} {level}: {words:?} at {r:?}");
                    for (other, q) in &lines[i + 1..] {
                        assert!(!r.shrink(1.0).intersects(q.shrink(1.0)), "{size} {level}: {words:?} over {other:?}");
                    }
                }
            }
        }
    }

    /// It begins and ends with nothing on the page (it comes up out of it and goes back), and has something at every moment between.
    #[test]
    fn it_comes_and_goes() {
        let much = |tier: bool, t: f32| {
            drawn(vec2(1000.0, 700.0), tier, 20, t).iter().filter_map(|s| match &s.shape {
                Shape::Rect(r) if r.rect.width() > 900.0 => Some(r.fill.a()),
                _ => None,
            }).max().unwrap_or(0)
        };
        for (tier, whole) in [(false, LEVEL), (true, TIER)] {
            assert_eq!((much(tier, 0.0), much(tier, whole)), (0, 0));
            for i in 1..20 {
                let t = whole * i as f32 / 20.0;
                assert!(much(tier, t) > 25, "{tier} {t}: {}", much(tier, t));
            }
        }
    }

    #[test]
    fn what_is_next_is_said_as_it_is() {
        assert_eq!(next(9).as_deref(), Some("Next tier: Ember, 1 level to go"));
        assert_eq!(next(13).as_deref(), Some("Next tier: Flame, 7 levels to go"));
        assert_eq!(next(100), None);
    }
}
