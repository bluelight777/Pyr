//! Cards of people (0.16.32): one of each of the 63 there are to play as, out of the store's packs and chests, in a plain finish, foil or gold; and the album
//! they're kept in, a company to a row. Four of a kind make one of the next finish. (It's a poker room.) Clicked, whoever it is is there whole, with their story
//! (`poker::cast`).

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Painter, Rect, Sense, pos2, vec2};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::avatars::{Avatar, SETS};
use pyr_poker::net::ToServer;
use pyr_poker::store::{Finish, OF_A_KIND, Purse, StoreView};

use super::lobby::fitted;
use super::look;
use super::store::{CRYSTAL, VIOLET};
use super::{col, mix};
use crate::app::PyrApp;
use crate::poker::{cast, looks};
use crate::theme;

/// How high a card is for its width.
pub const SHAPE: f32 = 1.46;

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Where somebody's from, as the light behind them: near the middle, and at the edges.
fn light_of(set: Option<u8>) -> (Color32, Color32) {
    match set {
        // Tallow Lane's lamps; the cold of the Gilt Coast; the Dust Road.
        Some(0) => (rgb(214, 138, 70), rgb(52, 24, 16)),
        Some(1) => (rgb(86, 168, 190), rgb(12, 30, 48)),
        Some(2) => (rgb(222, 108, 52), rgb(60, 18, 14)),
        // The Tallwood; the Candle Quarter; the Hearth.
        Some(3) => (rgb(122, 168, 82), rgb(16, 36, 22)),
        Some(4) => (rgb(140, 100, 214), rgb(22, 12, 48)),
        Some(5) => (rgb(255, 104, 40), rgb(66, 10, 8)),
        // The top of the hill, a hundred years from now; the old stories.
        Some(6) => (rgb(70, 206, 226), rgb(16, 18, 70)),
        _ => (rgb(226, 186, 96), rgb(48, 32, 16)),
    }
}

/// Somebody's card. `t`: the time, for what moves on it; `hot`: pointed at (0 to 1).
pub fn card(p: &Painter, r: Rect, who: &'static Avatar, finish: Finish, t: f32, hot: f32) {
    if look::off(p, r, 24.0) {
        return;
    }
    // (Everything on it's as big as it is.)
    let k = r.width() / 150.0;
    let (round, rim) = (11.0 * k, 7.0 * k);
    let (near, far) = light_of(who.set);
    look::shadow(p, r, round, 0.85);
    // Its body: what it's printed on.
    match finish {
        Finish::Plain => look::fill(p, r, round, 1, |_, y| mix(rgb(74, 58, 50), rgb(30, 22, 22), y)),
        Finish::Foil => look::fill(p, r, round, 18, |x, y| {
            let base = mix(rgb(198, 206, 226), rgb(110, 116, 150), y);
            mix(mix(base, looks::rainbow(x * 0.8 + y * 0.9 + t * 0.03), 0.42), Color32::WHITE, 0.75 * look::sheen(r, x, y))
        }),
        Finish::Gold => {
            const FACE: [(f32, Color32); 6] = [(0.0, rgb(255, 242, 196)), (0.16, rgb(255, 218, 132)), (0.46, rgb(232, 172, 62)), (0.54, rgb(196, 128, 34)), (0.86, rgb(244, 190, 84)), (1.0, rgb(255, 226, 148))];
            look::fill(p, r, round, 18, |x, y| mix(look::along(&FACE, y), Color32::WHITE, 0.8 * look::sheen(r, x, y)));
        }
    }
    let ink = match finish {
        Finish::Plain => look::SAID,
        _ => look::INK,
    };
    // Them, in their own light.
    let win = Rect::from_min_max(r.min + vec2(rim, rim), pos2(r.right() - rim, r.top() + r.height() * 0.785));
    look::fill(p, win, 6.0 * k, 10, |x, y| {
        let d = ((x - 0.5).powi(2) * 1.5 + (y - 0.42).powi(2) * 1.1).sqrt() * 1.55;
        mix(mix(near, Color32::WHITE, 0.10), far, d.clamp(0.0, 1.0))
    });
    let q = p.with_clip_rect(win.shrink(0.5).intersect(p.clip_rect()));
    cast::standing_in(&q, who, pos2(win.center().x, win.bottom() + 1.0), win.height() * (0.965 + 0.03 * hot), 0.0, seed(who), Color32::from_gray(254));
    // (The dark they stand in, and the line round them.)
    look::fill(p, win, 6.0 * k, 1, |_, y| Color32::from_black_alpha((150.0 * ((y - 0.74) / 0.26).clamp(0.0, 1.0)) as u8));
    look::rim(p, win, 6.0 * k, 1.0 * k.max(0.7), |_, out, _| if finish == Finish::Plain { mix(rgb(24, 16, 16), rgb(150, 116, 88), 0.5 + 0.5 * out.y) } else { mix(rgb(70, 46, 16), Color32::WHITE, 0.30 + 0.30 * out.y) });
    // Who they are, and where from.
    let mid = r.center().x;
    // (All of their name, a little smaller if it's long: "The Bounty …" was on his card.)
    let full = p.layout_no_wrap(who.name.into(), theme::bold_font(15.0 * k), ink).size().x;
    let size = 15.0 * k * ((r.width() - 2.0 * rim) / full.max(1.0)).min(1.0);
    let name = p.layout_no_wrap(who.name.into(), theme::bold_font(size), ink);
    p.galley(pos2(mid - name.size().x / 2.0, win.bottom() + 13.5 * k - name.size().y / 2.0), name, ink);
    let from = who.set.map_or("The house", |s| SETS[s as usize].name);
    let from = fitted(p, from, theme::font(11.5 * k), ink, r.width() - 2.0 * rim, 1);
    p.galley(pos2(mid - from.size().x / 2.0, win.bottom() + 30.0 * k - from.size().y / 2.0), from, ink.gamma_multiply(0.78));
    // What it's finished in, over all of it.
    match finish {
        Finish::Plain => look::gold_rim(p, r, round, 1.25, 0.10 + 0.6 * hot),
        Finish::Foil => {
            // (Every colour there is where the light is, and a breath of them elsewhere.)
            look::fill(p, win, 6.0 * k, 16, |x, y| {
                let s = look::sheen(win, x, y);
                looks::added(looks::rainbow(x * 1.1 + y * 0.8 + 0.05 * t), 0.10 + 0.05 * (x * 9.0 + y * 13.0 + t * 0.6).sin() + 0.40 * s)
            });
            look::rim(p, r, round, 1.25, |at, _, _| mix(looks::rainbow((at.x + at.y) / 180.0 + 0.05 * t), Color32::WHITE, 0.5));
        }
        Finish::Gold => {
            look::fill(p, win, 6.0 * k, 16, |x, y| looks::added(rgb(255, 208, 120), 0.10 + 0.42 * look::sheen(win, x, y)));
            look::rim(p, r, round, 1.5, |_, out, _| mix(rgb(120, 72, 14), rgb(255, 250, 226), 0.5 - 0.5 * out.y));
            for (i, (x, y)) in [(0.05f32, 0.035f32), (0.95, 0.30), (0.10, 0.80), (0.90, 0.965)].into_iter().enumerate() {
                let beat = (t * 0.55 + i as f32 * 0.27 + seed(who) as f32 * 0.13).fract();
                look::glint(p, r.min + vec2(x * r.width(), y * r.height()), 13.0 * k, ((beat / 0.35).min(1.0) * std::f32::consts::PI).sin() * 0.95);
            }
        }
    }
}

/// A card's back: the house's own.
pub fn back(p: &Painter, r: Rect, glow: Color32, lit: f32, t: f32) {
    let k = r.width() / 150.0;
    let round = 11.0 * k;
    if lit > 0.01 {
        p.add(egui::epaint::RectShape::filled(r.expand(3.0 + 7.0 * lit), egui::CornerRadius::same((round + 6.0) as u8), glow.gamma_multiply(0.55 * lit)).with_blur_width(30.0 * k.max(0.6)));
    }
    look::shadow(p, r, round, 0.85);
    look::fill(p, r, round, 12, |x, y| {
        let d = ((x - 0.5).powi(2) + ((y - 0.5) / SHAPE * 1.5).powi(2)).sqrt() * 1.7;
        mix(mix(rgb(58, 34, 92), glow, 0.35 * lit), rgb(14, 8, 26), d.min(1.0))
    });
    let inner = r.shrink(8.0 * k);
    look::gold_rim(p, r, round, 2.0 * k.max(0.7), 0.35 + 0.65 * lit);
    look::gold_rim(p, inner, 7.0 * k, 1.0, 0.2);
    // Lux's star in the middle of it, and its four small ones.
    super::radial(p, r.center(), r.width() * 0.48, looks::added(mix(VIOLET, glow, lit), 0.30 + 0.35 * lit), Color32::TRANSPARENT);
    super::store::star(p, r.center(), 30.0 * k * (1.0 + 0.03 * (t * 2.0).sin()));
    for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        super::store::star(p, r.center() + vec2(x * (inner.width() / 2.0 - 15.0 * k), y * (inner.height() / 2.0 - 15.0 * k)), 6.5 * k);
    }
    if lit > 0.3 {
        look::glint(p, r.center(), 60.0 * k, lit * (0.6 + 0.4 * (t * 7.0).sin()));
    }
}

/// Where somebody is among them all: what tells one's small ways from another's.
fn seed(who: &Avatar) -> u32 {
    cast::here().everybody().iter().position(|a| a.key == who.key).unwrap_or(0) as u32
}

/// Somebody I haven't: their shape in the dark, and no name.
fn nobody_yet(p: &Painter, r: Rect, who: &'static Avatar) {
    let k = r.width() / 150.0;
    look::fill(p, r, 11.0 * k, 1, |_, y| mix(rgb(24, 17, 20), rgb(14, 10, 12), y));
    let win = Rect::from_min_max(r.min + vec2(7.0, 7.0) * k, pos2(r.right() - 7.0 * k, r.top() + r.height() * 0.785));
    look::fill(p, win, 6.0 * k, 1, |_, y| mix(rgb(34, 25, 30), rgb(18, 12, 15), y));
    let q = p.with_clip_rect(win.intersect(p.clip_rect()));
    cast::standing_in(&q, who, pos2(win.center().x, win.bottom() + 1.0), win.height() * 0.965, 0.0, seed(who), rgb(9, 6, 9));
    look::rim(p, r, 11.0 * k, 1.0, |_, _, _| Color32::from_white_alpha(16));
    p.text(pos2(r.center().x, win.bottom() + 21.0 * k), Align2::CENTER_CENTER, "?", theme::display_font("anton", 19.0 * k), look::FAINT);
}

/// The album, open: since when, and who was new as it was opened (they stay marked while it is).
pub struct Open {
    since: Instant,
    fresh: Vec<String>,
    /// When it was last said that the new ones have been looked at.
    told: Option<Instant>,
    /// Four of a kind asked to be made into this: whose, into what, how many of those I had, and when.
    making: Option<(String, Finish, u32, Instant)>,
    /// Four of a kind just made into this, and when.
    made: Option<(String, Finish, Instant)>,
}

impl Open {
    pub fn new(purse: &Purse) -> Open {
        Open { since: Instant::now(), fresh: purse.fresh_here(&cast::here()), told: None, making: None, made: None }
    }
}

/// How a company's laid out in an album `w` wide: how much of it its name has beside its people (0: it's over them), how many of those to a row, and how wide
/// each card is. (Eight in a row were too small to be read, in the window Pyr opens with.)
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leaf {
    beside: f32,
    per: usize,
    cw: f32,
}

fn leaf(w: f32, n: usize) -> Leaf {
    let beside = if w >= 830.0 { 250.0 } else { 0.0 };
    // (One more than two rows of four is five and four.)
    let per = if w - beside < if n > 8 { 520.0 } else { 430.0 } { 3 } else if n > 8 { 5 } else { 4 };
    // (With room for them all, a card's as big in one company as in the next: as big as five of them can be.)
    let most = if w >= 1_100.0 { 5 } else { per };
    Leaf { beside, per, cw: ((w - beside - (most - 1) as f32 * 12.0) / most as f32).min(196.0) }
}

/// The finest I've of somebody.
fn finest(has: [u32; 3]) -> Option<Finish> {
    Finish::ALL.into_iter().rev().find(|f| has[*f as usize] > 0)
}

/// The finish there are four of a kind of, the finest first: they'd make one of the next.
fn four_of(has: [u32; 3]) -> Option<Finish> {
    [Finish::Foil, Finish::Plain].into_iter().find(|f| has[*f as usize] >= OF_A_KIND)
}

impl PyrApp {
    /// The album over the page: a company to a row, those I haven't in the dark.
    pub(super) fn album_window(&mut self, ctx: &egui::Context, s: &ServerView, v: &StoreView, whole: Rect) {
        let Some(mut open) = self.poker.casino.store.album.take() else { return };
        // (What's new as it's opened, and what I make while it's open: a card made in here stayed new for good.)
        let all = cast::here();
        if !v.purse.fresh_here(&all).is_empty() && open.told.unwrap_or(open.since).elapsed() > Duration::from_millis(1_500) {
            open.told = Some(Instant::now());
            self.engine.poker(&s.key, ToServer::StoreSeen);
        }
        // One that's been made has come: its light, now that it's there.
        if let Some((who, finish, had, at)) = &open.making {
            let has = v.purse.cards_of(who)[*finish as usize];
            if has > *had {
                open.made = Some((who.clone(), *finish, Instant::now()));
                self.poker.casino.sound_in(0.0, Cue::Earned, 0.0, 0.8);
            }
            if has > *had || at.elapsed() > Duration::from_secs(8) {
                open.making = None;
            }
        }
        let mut shut = false;
        let (have, of, gold) = v.purse.album(&all);
        egui::Area::new(look::own(ctx, "store-album")).order(egui::Order::Foreground).fixed_pos(whole.min).constrain(false).show(ctx, |ui| {
            ui.set_clip_rect(whole);
            let _ = ui.allocate_rect(whole, Sense::click());
            let come = look::coming(ctx, ui.id().with("in"), 0.20);
            let p = ui.painter().clone();
            p.rect_filled(whole, 0, Color32::from_black_alpha((255.0 * come) as u8));
            super::sharp::draw(&p, "store-hall", (0, 1), whole, (0.5, 0.4), 0.0, Color32::from_gray((60.0 * come) as u8));
            look::fill(&p, whole, 0.0, 1, |_, y| Color32::from_rgba_unmultiplied(10, 6, 12, (90.0 + 130.0 * y) as u8));
            ui.set_opacity(come);
            let w = (whole.width() - 56.0).min(1_278.0);
            let left = whole.center().x - w / 2.0;
            let t = ui.input(|i| i.time);
            let p = ui.painter().clone();
            let top = whole.top() + 26.0;
            let head = look::metal(&p, pos2(left, top + 18.0), Align2::LEFT_CENTER, "MY ALBUM", theme::display_font("anton", 36.0), &CRYSTAL, 0.8, look::gleam(t, 7.0, 0.0));
            let x = Rect::from_center_size(pos2(left + w - 18.0, top + 18.0), vec2(36.0, 36.0));
            shut = look::cross(ui, x).clicked() || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            let words = if gold > 0 { format!("{have} of {of}, {gold} in gold") } else { format!("{have} of {of}") };
            let n = p.text(pos2(head.right() + 18.0, top + 22.0), Align2::LEFT_CENTER, words, theme::bold_font(18.0), look::SAID);
            let bar = Rect::from_min_max(pos2(n.right() + 20.0, top + 13.0), pos2((n.right() + 260.0).min(x.left() - 20.0), top + 27.0));
            if bar.width() > 70.0 {
                look::progress(&p, bar, have as f32 / of as f32, VIOLET);
            }
            let about = ["Everyone who ever came to Emberwick. Four of a kind make one that's finer: Plain, Foil, Gold.", "Four of a kind make one that's finer: Plain, Foil, Gold.", "Four of a kind make a finer one."];
            let g = super::lobby::whole(&p, &about, theme::font(15.0), look::QUIET, w, 1);
            p.galley(pos2(left, top + 54.0 - g.size().y / 2.0), g, look::QUIET);
            let list = Rect::from_min_max(pos2(left, top + 74.0), pos2(left + w + 14.0, whole.bottom()));
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(list));
            self.ui.glide.scrolls(egui::ScrollArea::vertical().id_salt("store-album-list").auto_shrink([false, false])).show(&mut inner, |ui| {
                for (i, (set, them)) in all.companies().into_iter().enumerate() {
                    ui.add_space(if i == 0 { 6.0 } else { 26.0 });
                    let Leaf { beside, per, cw } = leaf(w, them.len());
                    let here = them.iter().filter(|a| finest(v.purse.cards_of(a.key)).is_some()).count();
                    // The company: beside its people, or over them.
                    let from = ui.cursor().min;
                    let p = ui.painter().clone();
                    let wide = if beside > 0.0 { beside - 26.0 } else { w };
                    let ink = if here == them.len() { col::WIN } else { col::GOLD2 };
                    let name = fitted(&p, &set.name.to_uppercase(), theme::display_font("bebas", 32.0), ink, wide, 2);
                    let mut y = from.y + 4.0;
                    p.galley(pos2(from.x, y), name.clone(), ink);
                    y += name.size().y + 4.0;
                    let count = p.text(pos2(from.x, y + 11.0), Align2::LEFT_CENTER, format!("{here} of {}", them.len()), theme::bold_font(17.0), look::SAID);
                    if here == them.len() {
                        crate::icons::tick(&p, Rect::from_center_size(pos2(count.right() + 16.0, y + 11.0), vec2(16.0, 16.0)), col::WIN);
                    }
                    let bar = Rect::from_min_size(pos2(from.x, y + 28.0), vec2(wide.min(190.0), 10.0));
                    look::progress(&p, bar, here as f32 / them.len() as f32, light_of(them[0].set).0);
                    let about = p.layout(format!("{}. {}", set.place, set.line), theme::font(15.0), look::QUIET, wide);
                    p.galley(pos2(from.x, y + 50.0), about.clone(), look::QUIET);
                    if beside == 0.0 {
                        ui.add_space(y + 62.0 + about.size().y - from.y);
                    }
                    for row in them.chunks(per) {
                        let high = cw * SHAPE + 38.0;
                        let (r, _) = ui.allocate_exact_size(vec2(w, high), Sense::hover());
                        for (k, who) in row.iter().enumerate() {
                            let r = Rect::from_min_size(r.min + vec2(beside + k as f32 * (cw + 12.0), 0.0), vec2(cw, high));
                            if ui.is_rect_visible(r) {
                                self.in_the_album(ui, s, v, &mut open, who, r, t as f32);
                            }
                        }
                        ui.add_space(8.0);
                    }
                }
                ui.add_space(30.0);
                self.ui.glide.here(ui, "album");
            });
            if self.ui.anim_on {
                super::pace::ask(ctx, super::pace::PACE);
            }
        });
        if !shut {
            self.poker.casino.store.album = Some(open);
        }
    }

    /// Somebody's place in it: their finest card, how many there are of each finish, and four of a kind to be made into a finer one.
    #[allow(clippy::too_many_arguments)]
    fn in_the_album(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &StoreView, open: &mut Open, who: &'static Avatar, r: Rect, t: f32) {
        let has = v.purse.cards_of(who.key);
        let at = Rect::from_min_size(r.min, vec2(r.width(), r.width() * SHAPE));
        let resp = ui.interact(at, ui.id().with(("album", who.key)), Sense::click());
        let Some(best) = finest(has) else {
            nobody_yet(ui.painter(), at, who);
            resp.on_hover_text("Not met yet. Whoever it is may be in any pack, and any chest.");
            return;
        };
        let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.14);
        let p = ui.painter().clone();
        let up = at.translate(vec2(0.0, -4.0 * hot));
        card(&p, up, who, best, t, hot);
        // (New since I last looked.)
        if open.fresh.iter().any(|f| f == who.key) {
            look::tag(&p, up.left_top() + vec2(8.0, 8.0), "NEW", Color32::from_rgb(206, 48, 40), Color32::WHITE);
        }
        // Just made: a light over it.
        if let Some((key, _, since)) = &open.made
            && key == who.key
            && let k = since.elapsed().as_secs_f32() / 0.9
            && k < 1.0
        {
            look::fill(&p, up, 11.0, 1, |_, _| looks::added(Color32::WHITE, 0.8 * (1.0 - k).powi(2)));
            look::glint(&p, up.center(), r.width() * (0.5 + 0.8 * k), 1.0 - k);
            ui.ctx().request_repaint();
        }
        let foot = Rect::from_min_max(pos2(r.left(), at.bottom() + 6.0), pos2(r.right(), at.bottom() + 36.0));
        if let Some(f) = four_of(has) {
            let next = f.next().unwrap_or(Finish::Gold);
            let b = look::gold_button(ui, foot, ("four", who.key), &format!("Make it {}", next.name()), 14.5);
            // (One at a time: it's asked for, and it's when it's come that it's shown.)
            if b.on_hover_text(format!("Four {} cards of {} become one in {}", f.name(), who.name, next.name())).clicked() && open.making.is_none() {
                self.engine.poker(&s.key, ToServer::StoreFour { who: who.key.into(), finish: f });
                open.making = Some((who.key.into(), next, has[next as usize], Instant::now()));
            }
        } else {
            // How many of each: only what there is.
            let words: Vec<String> = Finish::ALL.into_iter().rev().filter(|f| has[*f as usize] > 0).map(|f| format!("{} {}", has[f as usize], f.name())).collect();
            let g = fitted(&p, &words.join(" · "), theme::font(13.5), look::QUIET, r.width(), 1);
            p.galley(pos2(foot.center().x - g.size().x / 2.0, foot.top() + 9.0 - g.size().y / 2.0), g, look::QUIET);
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, who.name));
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(who.line).clicked() {
            self.poker.cast.one = Some(cast::One::new(who, None));
        }
    }
}

/// Somebody by their key, if there's anybody of that name here (a newer server may have more of them, and somebody may have been taken out of the cast since).
pub fn whose(key: &str) -> Option<&'static Avatar> {
    cast::here().playable(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The finest's what's shown; four of a kind are offered while there are four, the finer of two kinds first, and never gold's.
    #[test]
    fn the_finest_is_shown_and_four_are_offered() {
        assert_eq!((finest([0, 0, 0]), finest([3, 0, 0]), finest([9, 1, 0]), finest([0, 0, 1])), (None, Some(Finish::Plain), Some(Finish::Foil), Some(Finish::Gold)));
        assert_eq!((four_of([3, 3, 9]), four_of([4, 0, 0]), four_of([8, 4, 0])), (None, Some(Finish::Plain), Some(Finish::Foil)));
    }

    /// However wide the album is, a company's people are all in it, side by side with nothing over the edge, and big enough to see who they are.
    #[test]
    fn a_company_fits_its_leaf() {
        for w in (300..1_400).step_by(10).map(|w| w as f32) {
            // (As few as one, too, with the others of it taken out of the cast.)
            for n in 1..=cast::here().companies().iter().map(|(_, them)| them.len()).max().unwrap() {
                let l = leaf(w, n);
                assert!(l.beside + l.per as f32 * l.cw + (l.per - 1) as f32 * 12.0 <= w + 0.01, "{w}, {n}: {l:?}");
                assert!(l.cw >= 84.0 && (w < 640.0 || l.cw >= 104.0), "{w}, {n}: {l:?}");
                assert!(n.div_ceil(l.per) <= if w < 520.0 { 3 } else { 2 }, "{w}, {n}: {l:?}");
            }
        }
    }

    /// Everybody has a light of their company's own behind them.
    #[test]
    fn each_company_has_its_own_light() {
        let all: Vec<_> = (0..pyr_poker::avatars::SETS.len() as u8).map(|i| light_of(Some(i))).collect();
        assert!(all.iter().enumerate().all(|(i, c)| !all[..i].contains(c)));
        assert!(cast::here().everybody().iter().all(|a| whose(a.key) == Some(*a)));
    }
}
