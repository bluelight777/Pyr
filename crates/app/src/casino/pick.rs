//! Pick a game (0.16.30): what a page beside others begins with. The whole lobby on each of four was four times my card, my daily chips and the Poker
//! Room, with the games a long way down every one of them. What's to have a game on it has the games on it: poker across the top, then each by its picture.

use eframe::egui::{self, Align2, Color32, CornerRadius, Rect, Response, Sense, Vec2, pos2, vec2};
use pyr_engine::state::ServerView;

use super::floor::{self, Opens};
use super::games_menu::{Chapter, Jump, every};
use super::lobby::{GAP, SIDE};
use super::look::{self, ROUND};
use super::{chips_text, col, lobby, mix, pokerroom, sharp};
use crate::app::PyrApp;
use crate::poker::Tab;
use crate::theme;

/// The least a picture is across: its name's read on it.
const LEAST: f32 = 172.0;
/// How high one is, for how wide.
const HIGH: f32 = 0.56;
/// The room over it all, and of the heading with what's under that.
pub(crate) const TOP: f32 = 18.0;
const HEAD: f32 = 50.0;

/// How the pictures go in `w`, `n` of them after poker's: from the top left of poker's, which is as wide as all of it, a row with fewer having wider ones.
fn laid_out(w: f32, n: usize) -> (Rect, Vec<Rect>) {
    let most = (((w + GAP) / (LEAST + GAP)).floor() as usize).clamp(1, 5);
    let high = ((w - GAP * (most - 1) as f32) / most as f32 * HIGH).clamp(92.0, 170.0).round();
    let poker = Rect::from_min_size(egui::Pos2::ZERO, vec2(w, high.max(104.0)));
    let mut all = Vec::new();
    let mut y = poker.bottom() + GAP;
    for row in lobby::rows(n, most) {
        let wide = (w - GAP * (row - 1) as f32) / row as f32;
        all.extend((0..row).map(|k| Rect::from_min_size(pos2(k as f32 * (wide + GAP), y), vec2(wide, high))));
        y += high + GAP;
    }
    (poker, all)
}

/// A game's name in its own lettering, as big as there's room for, at the foot of its picture.
fn lettered(p: &egui::Painter, r: Rect, art: &str) {
    let (lines, family, _) = floor::lettering(art);
    let name = lines.join(" ");
    let size = (r.height() * 0.25).clamp(20.0, 32.0);
    let wide = p.layout_no_wrap(name.clone(), theme::display_font(family, size), Color32::PLACEHOLDER).size().x;
    let size = size * ((r.width() - 24.0) / wide.max(1.0)).min(1.0);
    look::metal(p, pos2(r.center().x, r.bottom() - 10.0 - size * 0.5), Align2::CENTER_CENTER, &name, theme::display_font(family, size), &look::PEARL, 0.0, None);
}

impl PyrApp {
    /// The page, down `ui`, `w` of it for the pictures.
    pub(crate) fn pick_a_game(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        self.casino_open(s);
        let w = (ui.available_width() - 2.0 * SIDE).max(320.0);
        let all = every(s);
        let (poker, places) = laid_out(w, all.len());
        let high = HEAD + places.last().map_or(poker.bottom(), |r| r.bottom());
        ui.horizontal(|ui| {
            ui.add_space(SIDE);
            let (whole, _) = ui.allocate_exact_size(vec2(w, high), Sense::hover());
            let p = ui.painter().clone();
            // What this is, and what I have to play with.
            let y = whole.top() + 17.0;
            let title = look::metal(&p, pos2(whole.left(), y), Align2::LEFT_CENTER, "PICK A GAME", theme::display_font("anton", 30.0), &look::GOLD, 0.6, None);
            if let Some(me) = &s.poker.me {
                let mine = chips_text(self.chips_in_the_lobby(s, me.chips));
                let chips = p.layout_no_wrap(mine.clone(), theme::display_font("anton", 22.0), col::GOLD2);
                let x = whole.right() - chips.size().x;
                if x - 32.0 > title.right() + 16.0 {
                    look::metal(&p, pos2(x, y), Align2::LEFT_CENTER, &mine, theme::display_font("anton", 22.0), &look::GOLD, 0.0, None);
                    super::flat_chip(&p, pos2(x - 18.0, y), 11.0, 1_000, false);
                }
            }
            let at = whole.min.to_vec2() + vec2(0.0, HEAD);
            self.pick_poker(ui, s, poker.translate(at));
            for (i, ((kind, art, opens), r)) in all.iter().zip(places).enumerate() {
                let r = r.translate(at);
                let resp = ui.interact(r, ui.id().with(("pick", i)), Sense::click());
                if look::off(&p, r, 60.0) {
                    lobby::poster_ready(&p, r, floor::poster(art));
                    continue;
                }
                self.pick_one(ui, s, r, &resp, *kind, art, *opens);
            }
        });
    }

    /// A game, by its picture.
    #[allow(clippy::too_many_arguments)]
    fn pick_one(&mut self, ui: &mut egui::Ui, s: &ServerView, r: Rect, resp: &Response, kind: Chapter, art: &str, opens: Opens) {
        let p = ui.painter().clone();
        let (r, lift) = lobby::poster(&p, ui.ctx(), resp, r, floor::poster(art), kind.color());
        let key = match opens {
            Opens::Machine(m) => pyr_poker::casino::reels_key(m),
            Opens::Game(g) => g.id().to_string(),
            _ => String::new(),
        };
        // (On one of the pages beside this one already, where there's one table of it for me: that's where it goes.)
        let mine = matches!(opens, Opens::Game(g) if super::split::one_table(g) && self.elsewhere(|page| page.casino.game == Some(g)));
        let from = r.min + vec2(10.0, 10.0);
        let end = if mine { look::tags(&p, from, r.right() - 8.0, [("ALREADY OPEN", col::GOLD_DARK)]) } else { from };
        let n = s.poker.casino.playing.get(&key).copied().unwrap_or(0);
        if n > 0 {
            floor::playing(&p, r, end, n);
        }
        lettered(&p, r, art);
        lobby::play_mark(&p, r.center() - vec2(0.0, r.height() * 0.12), 0.8 * lift);
        let name = floor::lettering(art).0.join(" ");
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
        if resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.floor_opens(s, opens);
        }
    }

    /// Poker, across all of it: straight to a seat, or to all of the tables.
    fn pick_poker(&mut self, ui: &mut egui::Ui, s: &ServerView, r: Rect) {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(r, ui.id().with("pick poker"), Sense::click());
        let p = ui.painter().clone();
        if look::off(&p, r, 60.0) {
            return;
        }
        let lit = ctx.animate_bool_with_time(resp.id.with("lit"), resp.hovered(), 0.15);
        look::shadow(&p, r, ROUND, 0.9);
        // Its picture at the right, going into the dark the words are on.
        let green = Chapter::Poker.color();
        look::fill(&p, r, ROUND, 1, |_, _| Color32::from_rgb(10, 14, 11));
        let art = lobby::art_at(r, 3.4);
        if let Some((t, at)) = sharp::tex(&p, "hero-tables", (0, 1), art, (0.6, 0.55)) {
            let round = ROUND as u8;
            let corners = if art.left() > r.left() + 1.0 { CornerRadius { nw: 0, sw: 0, ne: round, se: round } } else { CornerRadius::same(round) };
            p.add(egui::epaint::RectShape::filled(at, corners, Color32::from_gray((214.0 + 41.0 * lit) as u8)).with_texture(t.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
        }
        let from = (art.left() - r.left()) / r.width();
        look::fill(&p, r, ROUND, 24, |x, _| {
            let k = 1.0 - ((x - from) / (0.62 * (1.0 - from))).clamp(0.0, 1.0);
            Color32::from_rgb(9, 13, 10).gamma_multiply(k * k * (3.0 - 2.0 * k) * 0.97)
        });
        look::gold_rim(&p, r, ROUND, 1.6, 0.25 + 0.75 * lit);
        // The ways in, at the right; the words in what's left of it.
        let high = 46.0f32.min(r.height() - 32.0);
        let right = r.right() - 16.0;
        let tables = Rect::from_min_max(pos2(right - 108.0, r.center().y - high / 2.0), pos2(right, r.center().y + high / 2.0));
        let sit = Rect::from_min_max(pos2(tables.left() - 10.0 - 122.0, tables.top()), pos2(tables.left() - 10.0, tables.bottom()));
        let x = r.left() + 20.0;
        let room = sit.left() - 14.0 - x;
        let size = (r.height() * 0.40).clamp(34.0, 50.0);
        look::metal(&p, pos2(x, r.center().y - 11.0), Align2::LEFT_CENTER, "POKER", theme::display_font("anton", size), &look::GOLD, 0.8, None);
        let (live, line) = pokerroom::going_on(s.poker.lobby.as_deref().unwrap_or_default(), s.me.as_ref().map_or("", |m| m.user_id.as_str()), |u| s.member_name(u));
        let ink = if live { Color32::from_rgb(0x3a, 0xe0, 0x7a) } else { mix(green, Color32::WHITE, 0.35) };
        let g = lobby::whole(&p, &pokerroom::fewer(&line), theme::display_font("bebas", 16.0), ink, room, 1);
        p.galley(pos2(x, r.center().y + size * 0.5 + 2.0 - g.size().y / 2.0), g, ink);
        let coming = self.poker.awaiting_new.is_some_and(|t| t.elapsed().as_secs_f32() < 5.0);
        let sat = if coming {
            look::quiet_button(&p, sit, "One moment…", 15.0);
            false
        } else {
            look::gold_button(ui, sit, "pick-sit", "Sit down", 17.5).on_hover_text("At a table with a seat for you, or one of your own with bots in the other seats").clicked()
        };
        let all = look::dark_button(ui, tables, "pick-tables", "All tables", 15.0).on_hover_text("Every table, Sit & Go and tournament").clicked();
        if sat {
            self.sit_down(s);
        } else if all || resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.poker.tab = Tab::Floor;
            self.poker.casino.jump = Some(Jump::Chapter(Chapter::Poker));
        }
    }
}

/// How big the page is that these are on, at the least (`split::LEAST`), less the bar over it.
#[cfg(test)]
const SMALLEST: Vec2 = vec2(600.0, 420.0 - super::menubar::BAR_H);

#[cfg(test)]
mod tests {
    use super::*;

    /// Every game's there, none over another, all of them wide enough to read; and on the smallest page there is, poker and the first two rows of them are seen
    /// without going down it.
    #[test]
    fn theyre_all_there() {
        for w in [320.0f32, 544.0, 584.0, 744.0, 1_068.0, 1_400.0] {
            for n in [8usize, 21, 22] {
                let (poker, all) = laid_out(w, n);
                assert_eq!(all.len(), n);
                assert!((poker.width() - w).abs() < 0.1);
                for (i, r) in all.iter().enumerate() {
                    assert!(r.left() >= -0.1 && r.right() <= w + 0.1 && r.width() >= LEAST.min(w) - 0.1, "{w}: {r:?}");
                    assert!(!r.shrink(0.5).intersects(poker) && all[..i].iter().all(|o| !o.shrink(0.5).intersects(*r)), "{w}: {i} is on another");
                }
            }
        }
        let (_, all) = laid_out(SMALLEST.x - 2.0 * SIDE, 22);
        let seen = all.iter().filter(|r| r.top() + HEAD + TOP + 0.6 * r.height() < SMALLEST.y).count();
        assert!(seen >= 6, "only {seen} of them are seen");
    }
}
