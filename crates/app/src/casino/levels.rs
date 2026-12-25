//! Levels and the Pyr VIP Club on screen (0.13.5), drawn as 0.13.28 drew them: the tier's crest
//! on the player card with its title and what the next level pays, today's three missions and
//! Ember Back under it, the VIP Club page (every tier, its crest and perks, where you are and
//! what's next), and the moment a level's reached (`rise` draws it).
//!
//! (On a server from before levels, `RecordView::ember_bp` is 0: the old card stays.)

use std::time::Instant;

use eframe::egui::{self, Color32, Rect, Sense};
use pyr_engine::poker_sfx::Cue;
use pyr_poker::levels;
use pyr_poker::net::RecordView;

use super::rise;
use crate::app::PyrApp;
use crate::poker::cards::chips_text;

/// Whether a server knows levels (it sends a tier's share of the house's edge).
pub fn has_levels(me: &RecordView) -> bool {
    me.ember_bp > 0
}

/// A tier's crest (0, Spark, to 9, Eternal Flame) in `r`.
pub fn crest(p: &egui::Painter, tier: usize, r: Rect) -> bool {
    crate::casino::sharp::draw(p, "tier-medals", (tier.min(9) as u32, 10), r, (0.5, 0.5), 0.0, Color32::WHITE)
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
        // (Not "★ 0", for the first ten thousand.)
        let (title, next) = if me.stars > 0 { (format!("{title} · ★ {}", me.stars), "the next star") } else { (title, "your first star") };
        return (title, format!("{} XP to {next} (pays {})", chips_text(to_go), chips_text(me.next_reward)));
    }
    // ("almost there" in the last 15% of a level, as 0.13.28 said it.)
    let near = to_go * 100 <= (me.level_to - me.level_from).max(1) * 15;
    let lead = if near { "almost there: " } else { "" };
    (title, format!("{lead}{} XP to level {} (pays {})", chips_text(to_go), me.level + 1, chips_text(me.next_reward)))
}

/// A level reached, shown big for a few seconds: its medal coming down with the chips it paid (a whole new tier, bigger still). See `rise`.
pub struct Burst {
    pub level: u32,
    pub tier_up: bool,
    pub chips: u64,
    pub since: Instant,
    /// Whether its sound's begun.
    pub heard: bool,
}

impl PyrApp {
    /// The moment of a level reached, over the casino's page.
    pub(crate) fn level_burst(&mut self, ctx: &egui::Context, area: Rect, my_turn: bool) {
        let Some(b) = &mut self.poker.burst else { return };
        let whole = if b.tier_up { rise::TIER } else { rise::LEVEL };
        let Some(t) = rise::at(&mut b.since, whole, my_turn) else {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return;
        };
        if t > whole {
            self.poker.burst = None;
            return;
        }
        if !std::mem::replace(&mut b.heard, true) && !self.poker.casino.mute {
            self.engine.play_poker(if b.tier_up { Cue::TierUp } else { Cue::LevelUp }, 0.0, 0.8);
        }
        let b = self.poker.burst.as_ref().expect("just looked at");
        // In an area of its own over the page (as 0.13.28's, filmed): it takes the page's clicks while it shows (a click on Roll rolls
        // nothing; the keys still go through), a click from 0.7 s in sends it away, and it's over what was showing when it came (the
        // toasts already up are under its shade; a toast coming after it is over it).
        let mut gone = false;
        egui::Area::new(egui::Id::new("level-burst")).order(egui::Order::Foreground).fixed_pos(area.min).show(ctx, |ui| {
            if ui.allocate_rect(area, Sense::click()).clicked() && t > 0.7 {
                gone = true;
            }
            let p = ui.painter_at(area);
            let clock = ctx.input(|i| i.time) as f32;
            if b.tier_up { rise::tier_up(&p, area, b, t, clock) } else { rise::level_up(&p, area, b, t, clock) }
        });
        if gone {
            self.poker.burst = None;
        }
        ctx.request_repaint();
    }
}

