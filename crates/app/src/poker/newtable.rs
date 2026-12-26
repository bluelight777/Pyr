//! A new table (0.13.4): its name, the game, the blinds (and the high rollers', 0.13.22), how
//! many seats, and a picture of it where each seat's bot is picked by who and how good; and the
//! Which bot? window, the same at a table's empty seats. As 0.13.28 has them, measured off it
//! (`measured/newtable.md`).

use std::f32::consts::{FRAC_PI_2, TAU};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Stroke, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_poker::bots::{Level, persona};

use crate::casino::{col, look, mix};
use crate::theme;

/// A seat's bot: how good, and who (none: whichever bot isn't sitting yet).
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub level: Level,
    pub who: Option<String>,
}

impl Pick {
    pub fn any(level: Level) -> Pick {
        Pick { level, who: None }
    }

    /// "Any · Medium", "Ace · Hard": under its seat in the picture.
    fn label(&self) -> String {
        format!("{} · {}", self.who.as_deref().unwrap_or("Any"), self.level.name())
    }
}

/// The Which bot? window, open for a seat: the level it shows (the seat's, or Medium).
#[derive(Clone)]
pub struct Picker {
    pub seat: usize,
    pub level: Level,
}

/// The blinds to pick from: 0.13.0's, then the high rollers' (0.13.22).
pub const STAKES: [(u64, u64); 12] = [
    (5, 10),
    (10, 20),
    (25, 50),
    (50, 100),
    (100, 200),
    (250, 500),
    (500, 1_000),
    (1_000, 2_000),
    (2_500, 5_000),
    (5_000, 10_000),
    (10_000, 20_000),
    (25_000, 50_000),
];

/// Where the high rollers' blinds start in [`STAKES`].
pub const HIGH: usize = 6;

/// "500", "1K", "2.5K": blinds as the New table window writes them.
fn k(n: u64) -> String {
    if n >= 1_000 {
        let k = n as f64 / 1_000.0;
        if k.fract() == 0.0 { format!("{k:.0}K") } else { format!("{k:.1}K") }
    } else {
        n.to_string()
    }
}

/// "10/20", "500/1K", "25K/50K".
pub fn blinds_text(sb: u64, bb: u64) -> String {
    format!("{}/{}", k(sb), k(bb))
}

/// The bots of a new table, seat by seat (seat 0 is whoever makes it): three Medium bots across
/// the far side, as 0.13.28 opens it.
pub fn first_bots(seats: usize) -> Vec<Option<Pick>> {
    let mut v = vec![None; seats];
    if seats == 6 {
        for s in [2, 3, 4] {
            v[s] = Some(Pick::any(Level::Regular));
        }
    }
    v
}

/// What a click on the picture asks for.
pub enum Click {
    /// The Which bot? window for this seat.
    Seat(usize),
    /// This seat's bot taken away.
    Remove(usize),
}

// The picture's measures (0.13.28's, at its size): the cloth's half-width and half-height, and
// the seats' oval round it.
const FELT_A: f32 = 190.0;
const FELT_B: f32 = 75.0;
const SEATS_A: f32 = 212.0;
const SEATS_B: f32 = 101.0;
const SEAT_R: f32 = 22.0;
const BADGE: Color32 = Color32::from_gray(50);

/// Where seat `i` of `n` sits round the picture's middle `c` (seat 0 at the bottom, then on round
/// clockwise, as at the table), the picture `k` of its own width.
fn seat_at(c: Pos2, i: usize, n: usize, k: f32) -> Pos2 {
    let t = FRAC_PI_2 + i as f32 / n as f32 * TAU;
    c + vec2(SEATS_A * k * t.cos(), SEATS_B * t.sin())
}

/// How much narrower than its own width the picture is where there's only `wide` for it (whoever sits at its sides, their names under them, on it still).
fn narrower(wide: f32) -> f32 {
    ((wide - 88.0) / (2.0 * SEATS_A)).clamp(0.4, 1.0)
}

/// The picture of the new table in `area` (the Bots line at its top): the bots in their seats
/// (× takes one away), the empty seats (+ puts one there) and me at the bottom.
pub fn picture(ui: &mut egui::Ui, area: Rect, bots: &[Option<Pick>], title: &str, cloth: &str, me: impl FnOnce(&egui::Ui, Pos2, f32)) -> Option<Click> {
    let p = ui.painter().clone();
    let c = pos2(area.center().x, area.top() + 163.0);
    // The table, on the cloth I play on, and its name.
    let k = narrower(area.width());
    super::felt::little(&p, c, FELT_A * k + 14.0, FELT_B + 14.0, cloth);
    p.text(c, Align2::CENTER_CENTER, title, theme::bold_font(14.0), Color32::from_white_alpha(190));
    let n = bots.len();
    let mut click = None;
    for i in 0..n {
        let at = seat_at(c, i, n, k);
        if i == 0 {
            continue;
        }
        // (Pointed at 4 past the seat's edge, as 0.13.28's: its words come 4 lower and further left.)
        let r = Rect::from_center_size(at, vec2(SEAT_R * 2.0 + 8.0, SEAT_R * 2.0 + 8.0));
        let resp = ui.interact(r, ui.id().with(("new-table-seat", i)), Sense::click());
        match &bots[i] {
            None => {
                // (Pointed at: darker inside, its ring and + light, as 0.13.28's.)
                let hot = resp.hovered();
                p.circle_filled(at, SEAT_R, Color32::from_black_alpha(if hot { 140 } else { 90 }));
                super::table::dashed_circle(&p, at, SEAT_R, Stroke::new(1.5f32, if hot { theme::TEXT() } else { theme::DIM() }));
                crate::icons::plus(&p, Rect::from_center_size(at, vec2(14.0, 14.0)), if hot { theme::TEXT() } else { theme::DIM().gamma_multiply(0.8) }, 2.0);
                // (0.13.28's words on an empty seat, pointed at.)
                if resp.on_hover_text("Put a bot here").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    click = Some(Click::Seat(i));
                }
            }
            Some(b) => {
                super::cast::bot_face(&p, at, SEAT_R, b.who.as_deref().unwrap_or("?"), b.level);
                // Its name and level under it.
                let g = p.layout_no_wrap(b.label(), theme::bold_font(12.0), Color32::WHITE);
                let lc = at + vec2(0.0, 32.0);
                p.rect_filled(Rect::from_center_size(lc, g.size() + vec2(10.0, 4.0)), theme::r(6), Color32::from_black_alpha(190));
                p.galley(lc - g.size() / 2.0, g, Color32::WHITE);
                // × at its shoulder.
                let x = at + vec2(18.0, -18.0);
                let xr = Rect::from_center_size(x, vec2(16.0, 16.0));
                let xresp = ui.interact(xr, ui.id().with(("new-table-remove", i)), Sense::click());
                // (Red when pointed at, with its words; the seat's own words elsewhere on it:
                // 0.13.28's, pointed at.)
                p.circle_filled(x, 8.0, if xresp.hovered() { Color32::from_rgb(208, 48, 58) } else { BADGE });
                crate::icons::close(&p, Rect::from_center_size(x, vec2(8.0, 8.0)), Color32::from_gray(210));
                if xresp.on_hover_text("Empty this seat").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    click = Some(Click::Remove(i));
                } else if resp.on_hover_text("Change this bot").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    click = Some(Click::Seat(i));
                }
            }
        }
    }
    // Me, as I'll sit there.
    let at = seat_at(c, 0, n, k);
    me(ui, at, SEAT_R + 2.0);
    let g = p.layout_no_wrap("You".into(), theme::bold_font(12.5), look::INK);
    let r = Rect::from_center_size(at + vec2(0.0, 33.0), g.size() + vec2(16.0, 4.0));
    p.rect_filled(r, r.height() / 2.0, col::GOLD2);
    p.galley(r.center() - g.size() / 2.0, g, look::INK);
    click
}

/// The Bots line over the picture: how many, what to do, and Fill the seats / Clear (true, true
/// when clicked).
pub fn bots_line(ui: &mut egui::Ui, area: Rect, count: usize) -> (bool, bool) {
    let p = ui.painter();
    let y = area.top() + 22.0;
    let g = p.layout_no_wrap(if count == 1 { "1 bot".into() } else { format!("{count} bots") }, theme::bold_font(15.5), look::SAID);
    let x = area.left() + g.size().x + 10.0;
    p.galley(pos2(area.left(), y - g.size().y / 2.0), g, look::SAID);
    // (As much of what to do as there's room for before the buttons.)
    let to_do = ["Click a seat to put one there, and pick who.", "Click a seat to put one there.", "Click a seat."];
    if let Some(g) = to_do.iter().map(|t| p.layout_no_wrap(t.to_string(), theme::font(14.5), look::QUIET)).find(|g| x + g.size().x + 12.0 < area.right() - 210.0) {
        p.galley(pos2(x, y - g.size().y / 2.0), g, look::QUIET);
    }
    let at = |right: f32, w: f32| Rect::from_min_size(pos2(area.right() - right - w, y - 16.0), vec2(w, 32.0));
    let clear = look::dark_button(ui, at(0.0, 74.0), "clear-bots", "Clear", 14.5).clicked();
    let fill = look::dark_button(ui, at(82.0, 128.0), "fill-bots", "Fill the seats", 14.5).on_hover_text("Bots in every empty seat (who'll be picked for you)").clicked();
    (fill, clear)
}

/// The levels the Which bot? window offers: Hard where the server has it (0.13.7), Shark (once
/// Genius) where it knows it.
fn levels(s: &ServerView) -> Vec<Level> {
    Level::ALL
        .into_iter()
        .filter(|l| match l {
            Level::Hard => s.has(pyr_proto::control::HARD_BOTS_FEATURE),
            Level::Genius => s.has(pyr_proto::control::CASINO_012_FEATURE),
            _ => true,
        })
        .collect()
}

/// The Which bot? window for `picker`'s seat: how good, and who (the bots that aren't `taken`;
/// a server that doesn't pick bots by name gets an "Add a … bot" button instead). The pick, or
/// `Some(None)` once it's closed without one.
pub fn which_bot(ctx: &egui::Context, picker: &mut Picker, taken: &[String], s: &ServerView) -> Option<Option<Pick>> {
    let mut open = true;
    let mut picked = None;
    let by_name = s.has(pyr_proto::control::POKER_PICK_BOT_FEATURE);
    // (In front of whatever opened it: that one keeps its title lit, as in 0.13.28.)
    look::dialog(ctx, "which-bot", "Which bot?", if by_name { 640.0 } else { 420.0 }, &mut open, |ui| {
        ui.label(RichText::new("How good").color(look::QUIET));
        ui.horizontal(|ui| {
            for l in levels(s) {
                look::option(ui, &mut picker.level, l, l.name());
            }
        });
        ui.add_space(8.0);
        if !by_name {
            if look::main_button(ui, &format!("Add a {} bot", picker.level.name()), true) {
                picked = Some(Pick::any(picker.level));
            }
            return;
        }
        ui.label(RichText::new("Who: each plays their own way").color(look::QUIET));
        ui.add_space(4.0);
        let high = (look::room(ctx) - 126.0).clamp(110.0, 460.0);
        egui::ScrollArea::vertical().min_scrolled_height(high).max_height(high).auto_shrink([false, true]).show(ui, |ui| {
            // (10 between the rows, and under the last.)
            ui.spacing_mut().item_spacing.y = 0.0;
            let w = (ui.available_width() - 10.0) / 2.0;
            let mut who: Vec<Option<&persona::Persona>> = vec![None];
            who.extend(persona::ALL.iter().filter(|p| p.name != "Wren").map(Some));
            for row in who.chunks(2) {
                ui.horizontal(|ui| {
                    for p in row {
                        if card(ui, w, *p, taken, picker.level) {
                            picked = Some(Pick { level: picker.level, who: p.map(|p| p.name.to_string()) });
                        }
                    }
                });
                ui.add_space(10.0);
            }
        });
    });
    if picked.is_some() {
        Some(picked)
    } else if !open {
        Some(None)
    } else {
        None
    }
}

/// One bot's card in the Which bot? window (none: Anyone), its face as the level picked shows it
/// (a Shark's ring and star; 0.13.28's); true when it's picked.
fn card(ui: &mut egui::Ui, w: f32, who: Option<&persona::Persona>, taken: &[String], level: Level) -> bool {
    let sitting = who.is_some_and(|p| taken.iter().any(|t| t.split_whitespace().next() == Some(p.name)));
    let (r, resp) = ui.allocate_exact_size(vec2(w, 68.0), if sitting { Sense::hover() } else { Sense::click() });
    let p = ui.painter();
    let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered() && !sitting, 0.12);
    look::fill(p, r, 10.0, 1, |_, y| mix(mix(look::TOP, look::FOOT, y), col::GOLD, 0.16 * hot * (1.0 - y)));
    look::gold_rim(p, r, 10.0, 1.0, 0.45 + 0.55 * hot);
    let at = r.left_top() + vec2(33.0, 34.0);
    let fade = if sitting { 0.35 } else { 1.0 };
    let (name, line) = match who {
        Some(b) => {
            super::cast::bot_face(p, at, 20.0, b.name, level);
            if sitting {
                p.circle_filled(at, 20.0, Color32::from_black_alpha(150));
            }
            let line = if sitting { format!("{}'s at this table already", b.name) } else { b.style.to_string() };
            (b.name, line)
        }
        None => {
            p.circle_filled(at, 20.0, Color32::from_rgb(64, 40, 30));
            p.text(at, Align2::CENTER_CENTER, "?", theme::bold_font(20.0), look::SAID);
            ("Anyone", "Whichever bot isn't sitting yet".to_string())
        }
    };
    p.text(r.left_top() + vec2(64.0, 9.0), Align2::LEFT_TOP, name, theme::bold_font(15.5), look::SAID.gamma_multiply(fade));
    // (Two lines of it, whole: on a narrow page a third was over the card's edge.)
    let g = crate::casino::lobby::whole(p, &crate::casino::lobby::clauses(&line), theme::font(13.0), look::QUIET.gamma_multiply(fade), w - 76.0, 2);
    p.galley(r.left_top() + vec2(64.0, 29.0), g, look::QUIET);
    resp.on_hover_cursor(if sitting { egui::CursorIcon::Default } else { egui::CursorIcon::PointingHand }).clicked()
}
