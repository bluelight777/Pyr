//! Levels and the Pyr VIP Club on screen (0.13.5), drawn as 0.13.28 drew them: the tier's crest
//! on the player card with its title and what the next level pays, today's three missions and
//! Ember Back under it, the VIP Club page (every tier, its crest and perks, where you are and
//! what's next), and the crest bursting onto the screen with the chips a level paid.
//!
//! (On a server from before levels, `RecordView::ember_bp` is 0: the old card stays.)

use std::time::Instant;

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, pos2, vec2};
use pyr_poker::levels;
use pyr_poker::net::RecordView;

use crate::app::PyrApp;
use crate::poker::cards::chips_text;
use crate::theme;

/// Whether a server knows levels (it sends a tier's share of the house's edge).
pub fn has_levels(me: &RecordView) -> bool {
    me.ember_bp > 0
}

/// A tier's crest (0, Spark, to 9, Eternal Flame) in `r`.
pub fn crest(p: &egui::Painter, ctx: &egui::Context, tier: usize, r: Rect) -> bool {
    crest_tinted(p, ctx, tier, r, Color32::WHITE)
}

/// A tier's crest drawn through `tint` (white at an alpha: faded).
fn crest_tinted(p: &egui::Painter, ctx: &egui::Context, tier: usize, r: Rect, tint: Color32) -> bool {
    let _ = ctx;
    crate::casino::sharp::draw(p, "tier-medals", (tier.min(9) as u32, 10), r, (0.5, 0.5), 0.0, tint)
}

/// A tier's color (its title, its ring).
pub fn tier_color(t: usize) -> Color32 {
    // (0.13.28's, read off its tier frames.)
    match t {
        0 => Color32::from_rgb(0xd0, 0x8a, 0x5a),
        1 => Color32::from_rgb(0xc8, 0x82, 0x4a),
        2 => Color32::from_rgb(0xc8, 0xd0, 0xdc),
        3 => Color32::from_rgb(0xff, 0xc8, 0x40),
        4 => Color32::from_rgb(0xff, 0x9a, 0x3a),
        5 => Color32::from_rgb(0x4a, 0xe0, 0x7a),
        6 => Color32::from_rgb(0xff, 0x4a, 0x3a),
        7 => Color32::from_rgb(0xff, 0xd8, 0x5a),
        8 => Color32::from_rgb(0x6a, 0xa8, 0xff),
        _ => Color32::from_rgb(0xc0, 0x7a, 0xff),
    }
}


/// A percent from hundredths of one ("7.5%", "5%").
pub fn percent(bp: u64) -> String {
    if bp % 100 == 0 { format!("{}%", bp / 100) } else { format!("{}%", (bp as f64 / 100.0)) }
}

/// What the line under my name says: my title, and the way to the next level (or star).
pub fn next_line(me: &RecordView) -> (String, String) {
    let title = levels::title(me.level);
    let to_go = me.level_to.saturating_sub(me.xp);
    if me.level >= levels::MAX_LEVEL {
        return (format!("{title} · ★ {}", me.stars), format!("{} XP to the next star (pays {})", chips_text(to_go), chips_text(me.next_reward)));
    }
    // ("almost there" in the last 15% of a level, as 0.13.28 said it.)
    let near = to_go * 100 <= (me.level_to - me.level_from).max(1) * 15;
    let lead = if near { "almost there: " } else { "" };
    (title, format!("{lead}{} XP to level {} (pays {})", chips_text(to_go), me.level + 1, chips_text(me.next_reward)))
}

/// A level reached, shown big for a few seconds: the crest bursting onto the screen with the
/// chips it paid (a whole new tier, bigger still).
pub struct Burst {
    pub level: u32,
    pub tier_up: bool,
    pub chips: u64,
    pub since: Instant,
}

const BURST_SECS: f32 = 3.6;

impl PyrApp {
    /// The level-up burst, over the casino (as 0.13.28's: the crest with "LEVEL 13" and the
    /// level's title, the chips it paid counting up; a new tier bigger, "EMBER!").
    pub(crate) fn level_burst(&mut self, ctx: &egui::Context, area: Rect) {
        let Some(b) = &self.poker.burst else { return };
        let t = b.since.elapsed().as_secs_f32();
        let life = if b.tier_up { TIER_UP_SECS } else { BURST_SECS };
        if t > life {
            self.poker.burst = None;
            return;
        }
        let tier = levels::tier(b.level);
        let col = tier_color(tier);
        // Over the page in an area of its own, as 0.13.28's (filmed): it takes the page's clicks
        // while it shows (a click on Roll rolls nothing; the keys still go through), a click from
        // 0.7 s in sends it away, and it's over what was showing when it came (the toasts already
        // up are under its shade; a toast coming after it is over it).
        let mut gone = false;
        egui::Area::new(egui::Id::new("level-burst")).order(egui::Order::Foreground).fixed_pos(area.min).show(ctx, |ui| {
            if ui.allocate_rect(area, Sense::click()).clicked() && t > 0.7 {
                gone = true;
            }
            let p = ui.painter_at(area);
            if b.tier_up {
                tier_up_burst(&p, ctx, area, b, t, tier, col);
            } else {
                level_up_burst(&p, ctx, area, b, t, tier, col);
            }
        });
        if gone {
            self.poker.burst = None;
        }
        ctx.request_repaint();
    }
}

/// A new tier's burst lasts longer.
const TIER_UP_SECS: f32 = 6.5;

/// A new tier reached, as 0.13.28 shows it: measured off its screen, filmed at 1280 by 800 (four
/// times) and at 1600 by 1000 (`rebuild/measured/levels.md`). A level's burst a quarter bigger,
/// darker, longer, with more rays and sparkles flying off the crest: the old tier's crest shown
/// first, the new one bursting out in front of it as the old one fades.
fn tier_up_burst(p: &egui::Painter, ctx: &egui::Context, area: Rect, b: &Burst, t: f32, tier: usize, col: Color32) {
    let p = &p.with_clip_rect(area);
    let k = (area.height() / 800.0).min(242.0 / 211.2);
    let c = pos2(area.center().x, area.top() + area.height() * 0.44);
    let full = 264.0 * k;
    // In over 0.25 s, out over the last 0.6 s.
    let fade = (t / 0.25).min(1.0).min(((TIER_UP_SECS - t) / 0.6).clamp(0.0, 1.0));
    // The page darkens (black at 200).
    p.rect_filled(area, 0.0, Color32::from_black_alpha((200.0 * fade).round() as u8));
    // Twenty-eight rays of the tier's color, turning slowly behind (with the app's clock, as
    // 0.13.28's: where they are when it comes is where they'd got to).
    let now = ctx.input(|i| i.time);
    burst_rays(p, c, area, 28, 0.5, k, ((now * 0.2508) % std::f64::consts::TAU) as f32, col.gamma_multiply(0.05 * fade));
    // A ring goes out from it, thinning and fading (whole from the start): a level's path, a
    // quarter farther, its stroke a little thinner (7.9 at first).
    let u = t / 0.93;
    if u < 1.0 {
        let w = 7.9 * (1.0 - u) * k;
        let mid = 1.25 * (75.0 + 275.0 * (1.0 - (1.0 - u).powi(3))) * k;
        p.circle_stroke(c, mid - w / 2.0, Stroke::new(w, col.gamma_multiply(0.95 * (1.0 - u))));
    }
    // Six faint discs of the tier's color, the new crest's whole size from the start.
    glow_discs(p, c, full, col.gamma_multiply(0.05 * fade));
    // Fourteen sparkles fly off it, each its own way round (2.399 rad apart), one after another
    // (with the app's clock too): born on the old crest's rim (120 out), gone at 192, shrinking
    // and fading as they go.
    for i in 0..14 {
        let life = ((now * 0.7 + 0.37 * i as f64).fract()) as f32;
        let a = i as f32 * 2.399;
        let at = c + vec2(a.cos(), a.sin()) * (120.0 + 72.0 * life) * k;
        p.circle_filled(at, 3.1 * (1.0 - life) * k, col.gamma_multiply((1.0 - life) * fade));
    }
    // The old tier's crest, smaller, fading as the new one comes.
    let old = (0.5 + 6.0 * t).min((1.0 - t / 0.65).max(0.0).powf(1.3)).clamp(0.0, 1.0);
    if old > 0.0 && tier > 0 {
        let s = 240.0 * k;
        crest_tinted(p, ctx, tier - 1, Rect::from_center_size(c, vec2(s, s)), Color32::WHITE.gamma_multiply(old));
    }
    // The new one pops in, past its size and back (as a level's).
    let size = full * ease_out_back((t - 0.09) / 0.57, 1.2);
    if size > 0.0 {
        crest_tinted(p, ctx, tier, Rect::from_center_size(c, vec2(size, size)), Color32::WHITE.gamma_multiply(fade));
    }
    // "FLAME!" pops in after it, white edged in the tier's color.
    let pop = ease_out_back((t - 0.45) / 0.43, 1.2);
    if pop > 0.0 {
        let big = format!("{}!", levels::TIERS[tier].0.to_uppercase());
        outlined(p, pos2(c.x, c.y + 162.0 * k), &big, theme::bold_font(74.375 * k * pop), Color32::WHITE.gamma_multiply(fade), col.gamma_multiply(fade));
    }
    // What the tier gives (its size doesn't grow with the page, its place does).
    let felt = matches!(tier, 3 | 5 | 8);
    let sub = format!("Level {} · a new tier: its frame{} yours", b.level, if felt { " and felt are" } else { " is" });
    p.text(pos2(c.x, c.y + 228.0 * k), Align2::CENTER_CENTER, sub, theme::bold_font(16.0), col.gamma_multiply(fade));
    // The chips it paid, counting up from 0.8 s, over a second.
    if b.chips > 0 && t >= 0.8 {
        let x = (t - 0.8).min(1.0);
        let shown = (b.chips as f64 * (1.0 - (1.0 - x as f64).powi(3))).round() as u64;
        outlined(p, pos2(c.x, c.y + 288.0 * k), &format!("+{} chips", chips_text(shown)), theme::bold_font(45.6 * k), crate::casino::col::GOLD2.gamma_multiply(fade), Color32::from_black_alpha((200.0 * fade) as u8));
    }
}

/// A burst's rays round `c`: `n` of them from `turn` (radians), each `share` of its part of the
/// turn wide (as an angle, at 800 high: narrower in angle on a bigger page, as 0.13.28's) and 6 px
/// wider than that (3 either side, a page's height over 800 times).
fn burst_rays(p: &egui::Painter, c: Pos2, area: Rect, n: usize, share: f32, k: f32, turn: f32, color: Color32) {
    use std::f32::consts::TAU;
    let reach = area.width().hypot(area.height());
    // Each side widens by this much for every pixel out.
    let spread = (TAU / n as f32 * share / 2.0).tan() / k;
    let base = 3.0 * k;
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU + turn;
        let dir = vec2(a.cos(), a.sin());
        let side = vec2(-dir.y, dir.x);
        let far = c + dir * reach;
        let w = base + spread * reach;
        let pts = vec![c - side * base, far - side * w, far + side * w, c + side * base];
        p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    }
}

/// A burst's glow: six faint discs round its crest (`size` its whole size), a step apart.
fn glow_discs(p: &egui::Painter, c: Pos2, size: f32, color: Color32) {
    for i in (0..6).rev() {
        p.circle_filled(c, size * (0.3211 + 0.0812 * i as f32), color);
    }
}

/// Back-out easing: 0 at 0, past 1 a little (by about 5% at c1 1.2), 1 at 1.
fn ease_out_back(x: f32, c1: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let c3 = c1 + 1.0;
    1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
}

/// A level reached (not a new tier), as 0.13.28 shows it: measured off its screen, filmed at 30 a
/// second at 1280 by 800 and at 700, 900 and 1000 high (`rebuild/measured/levels.md`). Everything
/// sized by the page's height (to 1000 high: the crest 0.264 of it, 242 at most), the crest's
/// middle 0.44 of the way down.
fn level_up_burst(p: &egui::Painter, ctx: &egui::Context, area: Rect, b: &Burst, t: f32, tier: usize, col: Color32) {
    // (Over the casino's page only: 0.13.28 draws nothing on the sidebar, rays neither.)
    let p = &p.with_clip_rect(area);
    let k = (area.height() / 800.0).min(242.0 / 211.2);
    let c = pos2(area.center().x, area.top() + area.height() * 0.44);
    // In over 0.23 s, out over the last 0.6 s.
    let fade = (t / 0.23).min(1.0).min(((BURST_SECS - t) / 0.6).clamp(0.0, 1.0));
    // The page darkens; eighteen rays of the tier's color turn slowly behind (with the app's
    // clock, as 0.13.28's).
    p.rect_filled(area, 0.0, Color32::from_black_alpha((139.0 * fade).round() as u8));
    let now = ctx.input(|i| i.time);
    burst_rays(p, c, area, 18, 0.25, k, ((now * 0.254) % std::f64::consts::TAU) as f32, col.gamma_multiply(0.05 * fade));
    // A ring goes out from it, thinning and fading (whole from the start: it doesn't fade in).
    let u = t / 0.93;
    if u < 1.0 {
        let w = 8.5 * (1.0 - u) * k;
        let mid = (75.0 + 275.0 * (1.0 - (1.0 - u).powi(3))) * k;
        // (egui strokes a circle outside its radius.)
        p.circle_stroke(c, mid - w / 2.0, Stroke::new(w, col.gamma_multiply(0.95 * (1.0 - u))));
    }
    // Six faint discs of the tier's color, the crest's whole size from the start; the crest pops
    // in over them, past its size and back.
    glow_discs(p, c, 211.2 * k, col.gamma_multiply(0.05 * fade));
    let size = 211.2 * k * ease_out_back((t - 0.09) / 0.57, 1.2);
    if size > 0.0 {
        crest_tinted(p, ctx, tier, Rect::from_center_size(c, vec2(size, size)), Color32::WHITE.gamma_multiply(fade));
    }
    // "LEVEL 11" pops in after it, white edged in the tier's color.
    let pop = ease_out_back((t - 0.42) / 0.43, 1.2);
    if pop > 0.0 {
        outlined(p, pos2(c.x, c.y + 129.6 * k), &format!("LEVEL {}", b.level), theme::bold_font(59.5 * k * pop), Color32::WHITE.gamma_multiply(fade), col.gamma_multiply(fade));
    }
    // The level's title (its size doesn't grow with the page, its place does).
    p.text(pos2(c.x, c.y + 182.5 * k), Align2::CENTER_CENTER, levels::title(b.level), theme::bold_font(16.0), col.gamma_multiply(fade));
    // The chips it paid, counting up from 0.78 s, over a second.
    if b.chips > 0 && t >= 0.78 {
        let x = (t - 0.78).min(1.0);
        let shown = (b.chips as f64 * (1.0 - (1.0 - x as f64).powi(3))).round() as u64;
        outlined(p, pos2(c.x, c.y + 230.4 * k), &format!("+{} chips", chips_text(shown)), theme::bold_font(36.5 * k), crate::casino::col::GOLD2.gamma_multiply(fade), Color32::from_black_alpha((200.0 * fade) as u8));
    }
}

/// Text with a dark edge round it (big words over a busy game).
fn outlined(p: &egui::Painter, at: Pos2, text: &str, font: egui::FontId, color: Color32, edge: Color32) {
    for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0), (-1.5, -1.5), (1.5, 1.5), (-1.5, 1.5), (1.5, -1.5)] {
        p.text(at + vec2(dx, dy), Align2::CENTER_CENTER, text, font.clone(), edge);
    }
    p.text(at, Align2::CENTER_CENTER, text, font, color);
}

