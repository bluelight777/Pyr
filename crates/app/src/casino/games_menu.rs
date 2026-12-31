//! The Games menu (0.13.6): every game on one panel, hanging from the casino bar's Games button
//! as 0.13.28 draws it (but under the button, wherever it is: 0.16.2). The slots in two columns, then poker, the table games and Pyr's own,
//! each with its picture, a word on it and its badge; a game opens from its line, a column's
//! "See all" goes to its part of the lobby, "The whole lobby" to the lobby. Every size and color
//! is 0.13.28's, measured off its screen: the panel, its glows and shadow, the caret pointing at
//! the button, the columns (narrower when the window is), names cut short with "…" where they
//! don't fit.

use eframe::egui::{self, Align2, Color32, CornerRadius, Rect, Sense, Shape, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_poker::casino::Game;

use super::reel_themes::THEMES;
use super::{col, pics, radial};
use crate::app::PyrApp;
use crate::theme;

/// The lobby's parts, the menu's columns.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chapter {
    Slots,
    Poker,
    Tables,
    Originals,
}

impl Chapter {
    /// Its color (the menu's column, the lobby's heading).
    pub fn color(self) -> Color32 {
        match self {
            Chapter::Slots => Color32::from_rgb(255, 138, 42),
            Chapter::Poker => Color32::from_rgb(46, 184, 106),
            Chapter::Tables => Color32::from_rgb(216, 58, 74),
            Chapter::Originals => Color32::from_rgb(154, 106, 240),
        }
    }

    /// The four, in the lobby's order. (Poker first, since 0.16.29: "Poker will be the meta".)
    pub const ALL: [Chapter; 4] = [Chapter::Poker, Chapter::Slots, Chapter::Tables, Chapter::Originals];

    /// Its name on the lobby (its heading, its button on the bar over the chapters).
    pub fn name(self) -> &'static str {
        match self {
            Chapter::Slots => "Slots",
            Chapter::Poker => "Poker",
            Chapter::Tables => "Table games",
            Chapter::Originals => "Pyr Originals",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Chapter::Slots => "SLOTS",
            Chapter::Poker => "POKER",
            Chapter::Tables => "TABLE GAMES",
            Chapter::Originals => "PYR ORIGINALS",
        }
    }
}

/// Where the lobby's to go when it's next drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Jump {
    Top,
    Chapter(Chapter),
    /// Two parts of poker's chapter, which is longer than a window.
    SitGo,
    Tournaments,
}

/// What a line opens.
#[derive(Clone, Copy)]
enum Opens {
    Game(Game),
    Machine(u8),
    Lobby(Jump),
}

/// A line: its name, picture, the word under it, its badge.
struct Entry {
    name: &'static str,
    art: String,
    /// Where its picture's cut about (a fraction across).
    focus: f32,
    sub: &'static str,
    pill: Option<(&'static str, Color32)>,
    opens: Opens,
}

/// The pictures' corners (0.13.28's: 8).
const THUMB_R: u8 = 8;
/// The part of the lobby's own picture of the cash tables, and of Bounty Poker, that's on their lines (0.16.32: those two were drawn, flat, among pictures).
const TABLES_PART: Rect = Rect { min: pos2(0.370, 0.222), max: pos2(0.990, 0.970) };
const BOUNTY_PART: Rect = Rect { min: pos2(0.300, 0.070), max: pos2(1.000, 0.914) };
const PANEL_W: f32 = 1198.0;
/// How far left of the Games button's left edge the panel starts.
const HANG_IN: f32 = 24.0;
const PAD: f32 = 26.0;
/// A line's height, and from one to the next.
const LINE: f32 = 38.0;
const PITCH: f32 = 52.0;
/// And at the least, where that has the whole menu on the page.
const CLOSER: f32 = 46.0;
/// The panel's dark, down it; the caret's fill.
const TOP: Color32 = Color32::from_rgb(34, 18, 16);
const FOOT: Color32 = Color32::from_rgb(12, 7, 9);
/// A name, and a name pointed at.
const NAME: Color32 = Color32::from_gray(225);
/// The lobby button's dark, and its words when pointed at.
const PILL: Color32 = Color32::from_rgb(45, 31, 29);
const INK: Color32 = Color32::from_rgb(0x2a, 0x10, 0x04);

fn entry(g: Game, art: &str, pill: Option<(&'static str, Color32)>) -> Entry {
    Entry { name: g.name(), art: art.into(), focus: 0.5, sub: "Play now", pill, opens: Opens::Game(g) }
}

/// The games this server has, by column.
fn columns(s: &ServerView) -> [(Chapter, Vec<Entry>); 4] {
    let reel_row = s.has(pyr_proto::control::CASINO_012_FEATURE);
    let new = |(m, th): (u8, &'static pyr_poker::casino::show::Machine)| Entry { name: th.name, art: super::floor::tile(th.id), focus: 0.5, sub: "Play now", pill: Some(("NEW", col::GREEN)), opens: Opens::Machine(m) };
    let mut slots: Vec<Entry> = super::show::here(s).map(new).collect();
    if !super::show::made_anew(s, "sevens") {
        slots.push(entry(Game::Slots, "tile-sevens", Some(("JACKPOT", col::EMBER))));
    }
    if reel_row {
        if !super::show::made_anew(s, "dragon") {
            slots.push(entry(Game::Dragon, "tile-dragon", None));
        }
        for (m, th) in THEMES.iter().enumerate().filter(|(_, th)| !super::show::made_anew(s, th.id)) {
            let focus = if th.id == "goldrush" { 0.3 } else { 0.5 };
            slots.push(Entry { name: th.name, art: format!("reels-{}-tile", th.id), focus, sub: "Play now", pill: None, opens: Opens::Machine(m as u8) });
        }
    }
    // (Each to its own part of the chapter: Tournaments went to the top of it, two windows over them.)
    let line = |name: &'static str, art: &str, pill, at: Jump| Entry { name, art: art.into(), focus: 0.5, sub: "With friends and bots", pill, opens: Opens::Lobby(at) };
    let mut poker = vec![line("Cash tables", "hero-tables", None, Jump::Chapter(Chapter::Poker)), line("Bomb Pot", "tile-bombpot", None, Jump::SitGo)];
    if s.has(pyr_proto::control::BOUNTY_POKER_FEATURE) {
        poker.push(line("Bounty Poker", "hero-bounty", None, Jump::SitGo));
    }
    poker.push(line("Tournaments", "tile-tourney", None, Jump::Tournaments));
    let mut tables = vec![entry(Game::Blackjack, "tile-blackjack", None), entry(Game::Roulette, "tile-roulette", None), entry(Game::Baccarat, "tile-baccarat", None), entry(Game::Craps, "tile-craps", None)];
    // (Dominó Cubano, 0.13.11, first where the server has it.)
    if s.has(pyr_proto::control::DOMINO_FEATURE) {
        tables.insert(0, entry(Game::Domino, "tile-domino", None));
    }
    let mut originals = Vec::new();
    if s.has(pyr_proto::control::PLINKO_FEATURE) {
        originals.push(entry(Game::Plinko, "tile-plinko", None));
    }
    originals.extend([entry(Game::Dice, "tile-dice", None), entry(Game::Keno, "tile-keno", None)]);
    [(Chapter::Slots, slots), (Chapter::Poker, poker), (Chapter::Tables, tables), (Chapter::Originals, originals)]
}

/// Every game of the house's that this server has, poker aside: its kind, its picture, and where it is. (The tables first, then Pyr's own, then the slots.)
pub(super) fn every(s: &ServerView) -> Vec<(Chapter, String, super::floor::Opens)> {
    let cols = columns(s);
    let kinds = [Chapter::Tables, Chapter::Originals, Chapter::Slots];
    let of = |kind: Chapter| cols.iter().filter(move |c| c.0 == kind).flat_map(|c| c.1.iter());
    let to = |o: Opens| match o {
        Opens::Game(g) => Some(super::floor::Opens::Game(g)),
        Opens::Machine(m) => Some(super::floor::Opens::Machine(m)),
        Opens::Lobby(_) => None,
    };
    kinds.into_iter().flat_map(|kind| of(kind).filter_map(move |e| Some((kind, e.art.clone(), to(e.opens)?)))).collect()
}

/// The room over the first headings, under the last lines, and between one row of chapters and the next.
const HEAD: f32 = 62.0;
const UNDER: f32 = 45.0;
const APART: f32 = 12.0;

/// A row of chapters beside each other: which each is (of `columns`), and how many lines wide.
type Row = Vec<(usize, usize)>;

/// How the chapters go in a menu `w` wide: how many lines across, and which are beside each other. All four of them where their names have room; else poker,
/// the tables and Pyr's own over the slots, three across or two. (0.16.29, the casino made bigger: "Emb…", "Sco…", "Dee…", and one heading over another.)
fn laid_out(w: f32) -> (usize, Vec<Row>) {
    if w >= 1_190.0 {
        (5, vec![vec![(0, 2), (1, 1), (2, 1), (3, 1)]])
    } else if w >= 770.0 {
        (3, vec![vec![(1, 1), (2, 1), (3, 1)], vec![(0, 3)]])
    } else {
        (2, vec![vec![(1, 1), (2, 1)], vec![(3, 2)], vec![(0, 2)]])
    }
}

/// How many lines such a row has: its longest chapter's.
fn longest(row: &Row, count: impl Fn(usize) -> usize) -> f32 {
    row.iter().map(|(c, across)| count(*c).div_ceil(*across)).max().unwrap_or(0).max(1) as f32
}

/// How far apart the lines are in a menu that can be `most` high, how high each row then is (its headings, and its lines), and how high all of it under the heading.
/// (Dec 29: in a window as high as a 1080 screen at 150% what's said at its foot was half under its edge: 26 points short, with nine lines of slots.)
fn spread(rows: &[Row], count: impl Fn(usize) -> usize, most: f32) -> (f32, Vec<f32>, f32) {
    let lines: Vec<f32> = rows.iter().map(|r| longest(r, &count)).collect();
    let besides = 45.0 * rows.len() as f32 + APART * (rows.len() - 1) as f32 + UNDER;
    let fits = ((most - HEAD - besides) / lines.iter().sum::<f32>()).min(PITCH);
    let pitch = if fits >= CLOSER { fits } else { PITCH };
    (pitch, lines.iter().map(|n| 45.0 + pitch * n).collect(), besides + pitch * lines.iter().sum::<f32>())
}

impl PyrApp {
    /// Where a chapter of the lobby, or a part of one, starts: if the Games menu asked to go there, the page goes
    /// so it's at the top, 18 under the bar (as 0.13.28's does: its heading's band at 76 in a
    /// window 800 tall; egui keeps what it scrolls to 6 under the page's top, so 12 over it).
    pub fn floor_anchor(&mut self, ui: &mut egui::Ui, at: Jump) {
        if self.poker.casino.jump == Some(at) {
            self.poker.casino.jump = None;
            let at = ui.cursor().min;
            ui.scroll_to_rect(Rect::from_min_size(pos2(at.x, at.y - 12.0), vec2(1.0, 1.0)), Some(egui::Align::TOP));
        }
    }

    /// The menu, open under the Games button (`button`, on the bar `bar`).
    pub fn games_menu(&mut self, ui: &mut egui::Ui, s: &ServerView, bar: Rect, button: Rect) {
        let ctx = ui.ctx().clone();
        let screen = ctx.content_rect();
        let cols = columns(s);
        // 1198 wide (less in a narrower window), its top a pixel up the bar, hanging from the
        // Games button: its left a little left of the button's, unless that would take it past
        // the bar's right (16 in from either side). (0.13.28 put it 16 in from the bar's right:
        // in a wide window that left it far off to the right of the button, its caret outside
        // it. Blue, Nov 20: "this menu needs to come off the games button, right now it's not
        // connected".)
        let (most_left, most_right) = (screen.left() + 16.0, bar.right() - 16.0);
        let w = PANEL_W.min(most_right - most_left).max(400.0);
        let left = (button.left() - HANG_IN).min(most_right - w).max(most_left);
        let (lines, rows) = laid_out(w);
        // (No further down than the page goes: what's more is scrolled to.)
        let most = (screen.bottom() - 14.0 - (bar.bottom() - 1.0)).max(HEAD + 120.0);
        let (pitch, highs, body) = spread(&rows, |c| cols[c].1.len(), most);
        let panel = Rect::from_min_size(pos2(left, bar.bottom() - 1.0), vec2(w, (HEAD + body).min(most)));
        let mut close = false;
        let mut go: Option<Opens> = None;
        let mut lobby = false;
        egui::Area::new(egui::Id::new("casino-games-menu")).order(egui::Order::Foreground).fixed_pos(panel.min).show(&ctx, |ui| {
            let p = ui.painter().clone();
            let (l, t, r, b) = (panel.left(), panel.top(), panel.right(), panel.bottom());
            // Its shadow, down from it.
            p.add(egui::epaint::RectShape::filled(panel.translate(vec2(0.0, 16.0)), CornerRadius::same(16), Color32::from_black_alpha(216)).with_blur_width(54.0));
            super::vgrad_round(&p, panel, 16.0, TOP, FOOT);
            // An ember's glow from its top left (over the bar too), a violet one at its foot.
            radial(&p, pos2(l + 262.0, t + 5.0), 538.0, col::EMBER.gamma_multiply(0.13), Color32::TRANSPARENT);
            radial(&p, pos2(r - 218.0, b - 4.0), 488.0, Chapter::Originals.color().gamma_multiply(0.086), Color32::TRANSPARENT);
            p.rect_stroke(panel, CornerRadius::same(16), Stroke::new(1.5f32, col::GOLD_DARK), StrokeKind::Inside);
            p.line_segment([pos2(l + 40.0, t + 1.0), pos2(r - 40.0, t + 1.0)], Stroke::new(2.0f32, col::GOLD.gamma_multiply(0.42)));
            // The caret, pointing up at the button (kept clear of the panel's corners).
            let cx = theme::within(button.center().x, l + 28.0, r - 28.0);
            let caret = vec![pos2(cx - 9.0, t + 0.5), pos2(cx, t - 8.5), pos2(cx + 9.0, t + 0.5)];
            p.add(Shape::convex_polygon(caret.clone(), TOP, Stroke::NONE));
            p.add(Shape::line(caret, Stroke::new(1.5f32, col::GOLD_DARK)));
            // The panel takes the pointer (what's under it doesn't), and the wheel: it's as big as this to egui too. (The wheel moved the lobby behind it.)
            let _ = ui.allocate_rect(panel, Sense::click());
            // The heading, the count, the way to the lobby.
            let title = p.layout_no_wrap("ALL GAMES".into(), theme::display_font("anton", 24.0), col::GOLD2);
            let tw = title.size().x;
            p.galley(pos2(l + PAD, t + 18.0), title, col::GOLD2);
            let n: usize = cols.iter().map(|c| c.1.len()).sum();
            p.text(pos2(l + PAD + tw + 12.0, t + 33.0), Align2::LEFT_TOP, format!("{n} games · every one checked by your own Pyr"), theme::font(12.5), col::MUTED);
            let words = p.layout_no_wrap("The whole lobby".into(), theme::bold_font(12.5), Color32::PLACEHOLDER);
            let arrow = p.layout_no_wrap("›".into(), theme::bold_font(12.5), Color32::PLACEHOLDER);
            let pw = 10.0 + words.size().x + 7.5 + arrow.size().x + 10.0;
            let pill = Rect::from_min_size(pos2(r - PAD - pw, t + 18.0), vec2(pw, 28.0));
            let resp = ui.interact(pill, ui.id().with("lobby"), Sense::click());
            let hot = resp.hovered();
            p.rect_filled(pill, CornerRadius::same(14), if hot { col::GOLD2 } else { PILL });
            let ink = if hot { INK } else { col::GOLD2 };
            let end = pill.left() + 10.0 + words.size().x;
            p.galley(pos2(pill.left() + 10.0, pill.top() + 7.0), words, ink);
            p.galley(pos2(end + 7.5, pill.top() + 7.0), arrow, ink);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                lobby = true;
            }
            // The chapters: the slots two wide, then poker, the table games, Pyr's own; or under each other (`laid_out`).
            let inside = Rect::from_min_max(pos2(l, t + HEAD), pos2(r, b - 2.0));
            let mut chapters = |app: &mut Self, ui: &mut egui::Ui, top: f32| {
                let p = ui.painter().clone();
                let (gap, within) = (22.0, if lines == 5 { 10.0 } else { 22.0 });
                let u = if lines == 5 { ((w - 2.0 * PAD) - 76.0) / 5.0 } else { ((w - 2.0 * PAD) - gap * (lines - 1) as f32) / lines as f32 };
                let mut y = top;
                for (row, high) in rows.iter().zip(&highs) {
                    let mut x = l + PAD;
                    for (c, across) in row {
                        let (chapter, entries) = &cols[*c];
                        let cw = *across as f32 * (u + within) - within;
                        let colr = Rect::from_min_size(pos2(x, y - HEAD), vec2(cw, HEAD + high));
                        if app.games_column(ui, &p, colr, *chapter, entries, (*across, u, within, pitch), &mut go) {
                            go = Some(Opens::Lobby(Jump::Chapter(*chapter)));
                        }
                        x += cw + gap;
                    }
                    y += high + APART;
                }
                p.text(pos2(l + PAD, y - APART + 4.0), Align2::LEFT_TOP, super::store::only_play(app.poker.casino.store.here), theme::font(12.0), col::MUTED);
            };
            if HEAD + body <= most + 0.1 {
                chapters(self, ui, inside.top());
            } else {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inside));
                egui::ScrollArea::vertical().id_salt("casino-games").auto_shrink([false, false]).show(&mut child, |ui| {
                    let (all, _) = ui.allocate_exact_size(vec2(w - 16.0, body), Sense::hover());
                    chapters(self, ui, all.top());
                });
            }
        });
        // A click anywhere else closes it (and does what it does there).
        if ctx.input(|i| i.pointer.any_click()) && let Some(at) = ctx.input(|i| i.pointer.interact_pos()) {
            if !panel.contains(at) && !button.contains(at) {
                close = true;
            }
        }
        // (And Escape, as it does every other menu.)
        close |= crate::esc::pressed(&ctx);
        if lobby {
            self.poker.casino.jump = Some(Jump::Top);
            go = None;
            close = true;
            self.poker.tab = crate::poker::Tab::Floor;
        }
        if let Some(o) = go {
            close = true;
            match o {
                Opens::Game(g) => self.poker.casino.game = Some(g),
                Opens::Machine(m) => {
                    self.reels_open(m);
                    self.row_open(m);
                }
                Opens::Lobby(at) => {
                    self.poker.tab = crate::poker::Tab::Floor;
                    self.poker.casino.jump = Some(at);
                }
            }
        }
        if close {
            self.poker.casino.games_menu = false;
        }
    }

    /// A column: its heading (icon, name, how many, "See all ›" — true if that's clicked), a
    /// line under it in its color, then its games (the slots' in two columns, or three: how many, how wide each is, how far apart, and how far apart its lines).
    #[allow(clippy::too_many_arguments)]
    fn games_column(&mut self, ui: &mut egui::Ui, p: &egui::Painter, colr: Rect, chapter: Chapter, entries: &[Entry], (across, u, within, pitch): (usize, f32, f32, f32), go: &mut Option<Opens>) -> bool {
        let color = chapter.color();
        let (l, t) = (colr.left(), colr.top());
        let hy = t + 84.5;
        heading_icon(p, chapter, l, hy);
        let title = p.layout_no_wrap(chapter.title().into(), theme::display_font("bebas", 19.0), Color32::WHITE);
        let tw = title.size().x;
        p.galley(pos2(l + 28.0, hy - title.size().y / 2.0 + 1.0), title, Color32::WHITE);
        p.text(pos2(l + 28.0 + tw + 6.0, hy + 2.3), Align2::LEFT_CENTER, entries.len().to_string(), theme::bold_font(11.0), color);
        let all = p.layout_no_wrap("See all ›".into(), theme::bold_font(11.5), Color32::PLACEHOLDER);
        let all_r = Rect::from_min_size(pos2(colr.right() - all.size().x, hy - all.size().y / 2.0), all.size());
        let resp = ui.interact(all_r, ui.id().with(("see-all", chapter as u8)), Sense::click());
        p.galley(all_r.min, all, if resp.hovered() { Color32::WHITE } else { color });
        let see_all = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
        p.line_segment([pos2(l, t + 102.5), pos2(colr.right(), t + 102.5)], Stroke::new(1.0f32, color.gamma_multiply(0.45)));
        let per = entries.len().div_ceil(across);
        for (i, e) in entries.iter().enumerate() {
            let (c, k) = (i / per.max(1), i % per.max(1));
            let item = Rect::from_min_size(pos2(l + c as f32 * (u + within), t + 108.0 + pitch * k as f32), vec2(u, LINE + 8.0));
            if self.games_line(ui, p, item, chapter, e) {
                *go = Some(e.opens);
            }
        }
        see_all
    }

    /// A game's line in the menu (`r`: 4 above and below its picture). True if it's clicked.
    fn games_line(&mut self, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, chapter: Chapter, e: &Entry) -> bool {
        let color = chapter.color();
        let resp = ui.interact(r, ui.id().with(("games-line", e.name)), Sense::click());
        let hot = resp.hovered();
        if hot {
            p.rect_filled(r, CornerRadius::same(8), Color32::from_rgba_unmultiplied(255, 255, 255, 16));
            p.rect_filled(Rect::from_center_size(pos2(r.left() + 1.5, r.center().y), vec2(3.0, 28.6)), CornerRadius::same(1), color);
        }
        let thumb = Rect::from_min_size(pos2(r.left() + 6.0, r.top() + 4.0), vec2(56.0, LINE));
        // (A little dimmed, full bright when pointed at; from a picture made 256 across at most,
        // as 0.13.28's, read off its thumbnails.)
        let tint = Color32::from_gray(if hot { 255 } else { 215 });
        let there = match e.art.as_str() {
            "hero-tables" => pics::part_rounded(p, ui.ctx(), &e.art, TABLES_PART, thumb, THUMB_R as f32, 224, tint),
            "hero-bounty" => pics::part_rounded(p, ui.ctx(), &e.art, BOUNTY_PART, thumb, THUMB_R as f32, 224, tint),
            art => pics::cover_rounded(p, ui.ctx(), art, thumb, THUMB_R as f32, (e.focus, 0.5), 224, tint),
        };
        if !there {
            p.rect_filled(thumb, CornerRadius::same(THUMB_R), Color32::from_rgb(0x1e, 0x1a, 0x28));
        }
        p.rect_stroke(thumb, CornerRadius::same(THUMB_R), Stroke::new(1.0f32, if hot { color } else { Color32::from_white_alpha(30) }), StrokeKind::Inside);
        // Its badge at the right, 6 in; its name up to 4 before that (or 10 from the end), cut
        // short with "…" if it has to be.
        let x = r.left() + 72.0;
        let mut edge = r.right() - 6.0;
        if let Some((word, fill)) = e.pill {
            let g = p.layout_no_wrap(word.to_string(), theme::bold_font(9.0), Color32::WHITE);
            let pw = g.size().x + 12.0;
            // (Beside a long name there's no room for it: under that, then, after what's said there.)
            let long = p.layout_no_wrap(e.name.to_string(), theme::bold_font(13.5), NAME).size().x > edge - pw - 4.0 - x;
            let at = if long { pos2(x + p.layout_no_wrap(e.sub.to_string(), theme::font(11.5), NAME).size().x + 8.0, r.top() + 26.0) } else { pos2(edge - pw, r.top() + 8.0) };
            let pill = Rect::from_min_size(at, vec2(pw, 15.0));
            p.rect_filled(pill, CornerRadius::same(8), fill);
            p.galley(pill.center() - g.size() / 2.0, g, Color32::WHITE);
            if !long {
                edge = pill.left();
            }
        }
        let mut job = egui::text::LayoutJob::simple_singleline(e.name.to_string(), theme::bold_font(13.5), if hot { Color32::WHITE } else { NAME });
        job.wrap = egui::text::TextWrapping { max_width: (edge - 4.0 - x).max(10.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
        let name = ui.fonts_mut(|f| f.layout_job(job));
        p.galley(pos2(x, r.top() + 7.0), name, NAME);
        p.text(pos2(x, r.top() + 26.0), Align2::LEFT_TOP, e.sub, theme::font(11.5), col::MUTED);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }
}

/// A column's icon, its middle about (`l` + 11, `y`): a 7 in a box for the slots, a spade,
/// two dice, Pyr's campfire.
pub(super) fn heading_icon(p: &egui::Painter, chapter: Chapter, l: f32, y: f32) {
    match chapter {
        Chapter::Slots => {
            let c = pos2(l + 11.0, y + 0.5);
            p.rect_stroke(Rect::from_center_size(c, vec2(18.0, 18.0)), CornerRadius::same(5), Stroke::new(2.0f32, chapter.color()), StrokeKind::Inside);
            let at = |x: f32, dy: f32| pos2(c.x + x, c.y + dy);
            p.add(Shape::line(vec![at(-4.2, -3.7), at(2.6, -3.7), at(-2.0, 5.0)], Stroke::new(1.6f32, Color32::WHITE)));
        }
        Chapter::Poker => {
            // Its point, the two lobes, a stem widening to its foot.
            let c = pos2(l + 11.0, y + 1.0);
            let at = |x: f32, dy: f32| pos2(c.x + x, c.y + dy);
            p.add(Shape::convex_polygon(vec![at(0.0, -9.3), at(8.1, -1.0), at(3.75, 0.7), at(0.0, 3.4), at(-3.75, 0.7), at(-8.1, -1.0)], Color32::WHITE, Stroke::NONE));
            p.circle_filled(at(-3.75, 0.7), 4.6, Color32::WHITE);
            p.circle_filled(at(3.75, 0.7), 4.6, Color32::WHITE);
            p.add(Shape::convex_polygon(vec![at(-0.9, 4.6), at(0.9, 4.6), at(2.6, 8.0), at(-2.6, 8.0)], Color32::WHITE, Stroke::NONE));
        }
        Chapter::Tables => {
            // A red die, a white one over it showing two.
            let c = pos2(l + 11.5, y + 1.5);
            let red = Rect::from_center_size(c + vec2(-3.5, -3.0), vec2(10.0, 10.0));
            p.rect_filled(red, CornerRadius::same(3), chapter.color());
            p.circle_filled(red.center() + vec2(-0.4, -0.5), 1.5, Color32::WHITE);
            let white = Rect::from_center_size(c + vec2(3.5, 3.0), vec2(10.0, 10.0));
            p.rect_filled(white, CornerRadius::same(3), Color32::WHITE);
            for d in [vec2(-2.3, -2.4), vec2(2.6, 2.6)] {
                p.circle_filled(white.center() + d, 1.3, Color32::from_rgb(20, 12, 12));
            }
        }
        Chapter::Originals => crate::icons::flame(p, Rect::from_center_size(pos2(l + 11.5, y + 0.8), vec2(18.0, 18.0))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Escape shuts it, as it does every other menu, and it's the lobby again that's under it. (Till 0.18.0 it stayed open.)
    #[cfg(target_os = "linux")]
    #[test]
    fn escape_shuts_it() {
        let size = vec2(1_290.0, 976.0);
        let mut kit = crate::kit::Kit::new("games-menu");
        let end = std::time::Instant::now() + crate::kit::PATIENCE;
        while !kit.casino(size).says("Games") {
            assert!(std::time::Instant::now() < end, "the lobby's never there");
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        kit.app.poker.casino.games_menu = true;
        assert!(kit.casino(size).says("ALL GAMES") || kit.casino(size).says("The whole lobby"), "it's open");
        kit.events.push(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
        kit.casino(size);
        assert!(!kit.app.poker.casino.games_menu, "Escape shuts it");
        let seen = kit.casino(size);
        assert!(!seen.says("The whole lobby") && seen.says("Games") && kit.app.poker.tab == crate::poker::Tab::Floor, "{:?}", seen.words);
    }

    /// Where a machine's been made anew the older one isn't offered beside it, and on a server from before that one's still there. (Dec 28: there'd have been two Ember Dragons, one over the other.)
    #[test]
    fn there_is_one_of_each() {
        use pyr_poker::casino::show::MACHINES;
        for n in 0..=MACHINES.len() {
            let mut s = ServerView::new("k".into(), "S".into(), String::new());
            s.features = vec![pyr_proto::control::CASINO_012_FEATURE.into(), format!("{}{n}", pyr_proto::control::SHOW_FEATURE)];
            let slots = &columns(&s)[0].1;
            let mut names: Vec<&str> = slots.iter().map(|e| e.name).collect();
            let all = names.len();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), all, "{n} of them here: {names:?}");
            for (i, m) in MACHINES.iter().enumerate() {
                let Some(was) = m.was else { continue };
                let art = if ["dragon", "sevens"].contains(&was) { format!("tile-{was}") } else { format!("reels-{was}-tile") };
                assert_eq!(slots.iter().any(|e| e.art == art), i >= n, "{}, where there are {n} of them", m.name);
            }
        }
    }

    /// Where the whole menu nearly has room on the page, its lines go a little closer and it's all there; where it hasn't they stay as they are and it's scrolled; and
    /// where there's room enough they're as far apart as ever. A line's never on the next one's picture.
    #[test]
    fn it_is_whole_where_it_nearly_fits() {
        let many = |c: usize| [17usize, 4, 5, 3][c];
        for w in [600.0, 928.0, 1_198.0] {
            let rows = laid_out(w).1;
            let (_, _, roomy) = spread(&rows, many, 5_000.0);
            for most in (300..1_800).map(|h| h as f32) {
                let (pitch, highs, body) = spread(&rows, many, most);
                assert!((CLOSER..=PITCH).contains(&pitch) && CLOSER >= LINE + 8.0, "{w}, {most}: {pitch}");
                assert!((body - highs.iter().sum::<f32>() - APART * (rows.len() - 1) as f32 - UNDER).abs() < 0.01);
                assert!(pitch == PITCH || HEAD + body <= most + 0.1, "{w}, {most}: closer, and still {} too high", HEAD + body - most);
                assert!(HEAD + roomy > most || pitch == PITCH);
            }
        }
        // (A window of 1920 by 1080 at 150%, its taskbar aside.)
        let (_, _, body) = spread(&laid_out(1_198.0).1, many, 593.0);
        assert!(HEAD + body <= 593.1, "{body}");
    }

    /// Every name in the menu is all there, in a menu of any width there is one of, and no heading's under its "See all"; each chapter is in it once.
    #[test]
    fn every_name_is_all_there() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let wide = |words: &str, font| p.layout_no_wrap(words.into(), font, Color32::WHITE).size().x;
            // (The longest there are, with the word they have at their end, if any.)
            let names = [("Dominó Cubano", 31.0 + 10.0), ("Bounty Poker", 31.0 + 10.0), ("Pyr Sevens", wide("JACKPOT", theme::bold_font(9.0)) + 12.0 + 10.0), ("Deep Sea Treasure", 6.0), ("Frostbite Fortune", 6.0), ("Moonlit Cauldron", 6.0)];
            for w in [600.0, 640.0, 770.0, 826.0, 960.0, 1_100.0, 1_189.0, 1_190.0, 1_198.0] {
                let (lines, rows) = laid_out(w);
                let mut all: Vec<usize> = rows.iter().flatten().map(|c| c.0).collect();
                all.sort();
                assert_eq!(all, [0, 1, 2, 3], "{w}");
                assert!(rows.iter().all(|r| r.iter().map(|c| c.1).sum::<usize>() == lines), "{w}: {rows:?}");
                let u = if lines == 5 { ((w - 2.0 * PAD) - 76.0) / 5.0 } else { ((w - 2.0 * PAD) - 22.0 * (lines - 1) as f32) / lines as f32 };
                for (name, end) in names {
                    // ("Dominó Cubano" has never had room beside its NEW in the widest.)
                    let short = lines == 5 && name.starts_with("Dominó");
                    assert!(short || 72.0 + wide(name, theme::bold_font(13.5)) + end <= u, "{w}: {name} in {u}");
                }
                let head = 28.0 + wide("PYR ORIGINALS", theme::display_font("bebas", 19.0)) + 6.0 + wide("14", theme::bold_font(11.0));
                assert!(head + 8.0 + wide("See all ›", theme::bold_font(11.5)) <= u, "{w}: {head} in {u}");
            }
        });
    }
}
