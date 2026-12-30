//! The casino as big as you like (0.16.29). Blue, Dec 24, 2026: "make it easier to read, everything is so small, I can't read this. Make an
//! option to scale Pyr Casino's UI, I want to make the fonts bigger for anyone with reading problems, but I don't want it looking tacky."
//!
//! Everything in it, its lobby, tables, machines, windows and tips, is laid out again for a page that's smaller by so much and drawn bigger
//! by as much, over the same part of Pyr's window ([`page_at`]): nothing's stretched, letters and pictures are made for the very pixels
//! they're going on, and the channel list beside it stays as it was. That's a pass of egui's inside Pyr's own (`eframe::inner`). At its
//! ordinary size there's no such pass, and nothing's any different.

use eframe::egui::emath::TSTransform;
use eframe::egui::{self, Align2, Color32, Event, Order, Pos2, RawInput, Rect, Sense, Shape, Vec2, ViewportId, pos2, vec2};

use pyr_poker::casino::Game;

use super::{col, look};
use crate::app::PyrApp;
use crate::theme;

/// The sizes there are, in hundredths.
pub const SIZES: [u16; 6] = [100, 115, 130, 150, 175, 200];
/// The least room the lobby and its pages need, in their own points: the smallest Pyr's window has always given them.
const LEAST: Vec2 = vec2(640.0, 500.0);
/// How much smaller than its own size a game's drawn, at the most: as small as it takes for the highest of them to have all the room it needs on the smallest page there is beside
/// others (split.rs). (At .65, one of four craps tables in a window of the usual size was laid out on less than that, and in a smaller one keno and roulette were too.)
const SMALLEST: f32 = 0.54;

/// The least room a game needs, for all of it to be there and nothing over anything else: found by looking at each on smaller and smaller pages. (A
/// poker table's too: none.) Made bigger by more than that leaves, or in a small window, buttons ran off the page and over each other; now it's drawn as
/// big as it fits, and in the smallest windows a little smaller than its own size.
pub(super) fn room_for(game: Option<Game>) -> Vec2 {
    match game {
        None => vec2(860.0, 640.0),
        Some(Game::Blackjack | Game::Baccarat | Game::Domino) => vec2(860.0, 670.0),
        Some(Game::Roulette) => vec2(880.0, 700.0),
        // (Dec 29: in a low, wide window craps' felt came to a third of the page's height, its chips on its words, and keno's balls to eight points a number.)
        Some(Game::Craps) => vec2(880.0, 776.0),
        Some(Game::Keno) => vec2(850.0, 716.0),
        Some(Game::Plinko) => vec2(760.0, 560.0),
        Some(Game::Dice) => vec2(760.0, 664.0),
        // (Pyr Sevens has more on its bar than the other machines.)
        Some(Game::Slots) => vec2(940.0, 720.0),
        Some(Game::Reels | Game::Dragon) => vec2(760.0, 600.0),
    }
}

/// The casino's bar along the top of a game's page, and the least there is under it for the game's own things.
pub(super) const BAR: f32 = 56.0;
#[cfg(test)]
pub(super) fn least_page(game: Game) -> Vec2 {
    room_for(Some(game)) - vec2(0.0, BAR)
}

/// How many times its size everything's drawn on `area`, with `percent` picked, on a page that needs so much room: that, or as much as there's room for.
fn drawn_by(area: Vec2, percent: u16, least: Vec2, smallest: f32) -> f32 {
    let most = (area.x / least.x).min(area.y / least.y).max(smallest);
    (percent.clamp(SIZES[0], SIZES[SIZES.len() - 1]) as f32 / 100.0).min(most)
}

/// Whose the mouse is, while a button's down: the page's (a slider pulled past its edge is still being pulled) or everybody else's.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Held {
    #[default]
    Nobody,
    Page,
    Others,
}

/// The mouse as the page knows it, from one frame to the next.
#[derive(Clone, Copy, Default)]
struct Mouse {
    held: Held,
    /// Which of its buttons are down, a bit each. (Not how many: one let go of where it wasn't heard, on another page or while the window was dragged
    /// about by its edge, would be one too many ever after, and nothing on the page could be clicked.)
    down: u8,
    /// It's over the page, as far as that knows.
    on: bool,
    at: Option<Pos2>,
    /// The pass it was last told of in.
    seen: u64,
}

/// Somewhere that's on no page: a press out here shuts what's open on it and takes the keyboard from it, as a press beside it should.
const AWAY: Pos2 = pos2(-20_000.0, -20_000.0);

/// What happened, as the page sees it: `mine` says whether a place on the window is the page's (nothing over it), `to` where that is on it.
/// `keys`: it has the keyboard (nobody else is typing).
fn seen_from(events: &[Event], m: &mut Mouse, mine: impl Fn(Pos2) -> bool, to: impl Fn(Pos2) -> Pos2, by: f32, keys: bool) -> Vec<Event> {
    let mut out = Vec::with_capacity(events.len());
    for e in events {
        match e {
            Event::PointerMoved(p) => {
                m.at = Some(*p);
                if m.held == Held::Page || (m.held == Held::Nobody && mine(*p)) {
                    m.on = true;
                    out.push(Event::PointerMoved(to(*p)));
                } else if m.on {
                    m.on = false;
                    out.push(Event::PointerGone);
                }
            }
            Event::PointerButton { pos, button, pressed, modifiers } => {
                m.at = Some(*pos);
                let bit = 1u8 << (*button as u8);
                if *pressed && m.down & bit != 0 {
                    // (Down again: its letting go was never heard.)
                    m.down &= !bit;
                    if m.down == 0 {
                        m.held = Held::Nobody;
                    }
                }
                let button = |pos: Pos2, pressed: bool| Event::PointerButton { pos, button: *button, pressed, modifiers: *modifiers };
                if *pressed {
                    if m.held == Held::Nobody {
                        m.held = if mine(*pos) { Held::Page } else { Held::Others };
                    }
                    m.down |= bit;
                    if m.held == Held::Page {
                        m.on = true;
                        out.push(button(to(*pos), true));
                    } else {
                        m.on = false;
                        out.extend([button(AWAY, true), button(AWAY, false), Event::PointerGone]);
                    }
                } else {
                    if m.held == Held::Page {
                        out.push(button(to(*pos), false));
                    }
                    m.down &= !bit;
                    if m.down == 0 {
                        m.held = Held::Nobody;
                        if m.on && !mine(*pos) {
                            m.on = false;
                            out.push(Event::PointerGone);
                        }
                    }
                }
            }
            Event::PointerGone => {
                (m.on, m.at) = (false, None);
                out.push(Event::PointerGone);
            }
            Event::MouseMoved(d) => out.push(Event::MouseMoved(*d / by)),
            Event::MouseWheel { unit, delta, modifiers } => {
                if m.at.is_some_and(&mine) {
                    let delta = if *unit == egui::MouseWheelUnit::Point { *delta / by } else { *delta };
                    out.push(Event::MouseWheel { unit: *unit, delta, modifiers: *modifiers });
                }
            }
            Event::Zoom(_) | Event::Rotate(_) => {
                if m.at.is_some_and(&mine) {
                    out.push(e.clone());
                }
            }
            Event::Touch { device_id, id, phase, pos, force } => out.push(Event::Touch { device_id: *device_id, id: *id, phase: *phase, pos: to(*pos), force: *force }),
            // (A key let go of is always told: it mustn't stay down.)
            Event::Key { pressed: false, .. } | Event::WindowFocused(_) => out.push(e.clone()),
            Event::Key { .. } | Event::Text(_) | Event::Copy | Event::Cut | Event::Paste(_) | Event::Ime(_) => {
                if keys {
                    out.push(e.clone());
                }
            }
            _ => {}
        }
    }
    out
}

/// The window's own count of its passes, whichever of the two asks. (Every page has a count of its own, that begins again each time it's opened.)
pub fn pass(ctx: &egui::Context) -> u64 {
    ctx.cumulative_pass_nr_for(ViewportId::ROOT)
}

fn typing_id() -> egui::Id {
    egui::Id::new("casino-page-typing")
}

/// Whether somebody's writing in one of Pyr's boxes, the casino's too when it's a page in the page.
pub fn typing(ctx: &egui::Context) -> bool {
    ctx.wants_keyboard_input() || ctx.data(|d| d.get_temp::<u64>(typing_id())).is_some_and(|p| pass(ctx) <= p + 1)
}

/// From one frame to the next that one of several pages asks for, at the least: about sixty a second, whatever the screen can show (what's asked for a little
/// after a screen's own beat waits for its next).
const BEAT: std::time::Duration = std::time::Duration::from_millis(13);

/// Which of the casino's pages one is: the only one there is, or one of those beside each other (`split`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    /// The `n`th of them.
    pub n: usize,
    /// There are others: it's a page of its own then at any size, and its windows, its lists and what's being written on it are nobody else's. (When the
    /// first of them was begun, this frame.)
    pub beside: Option<std::time::Instant>,
    /// It has the keyboard.
    pub hears: bool,
}

impl Place {
    pub const ALONE: Place = Place { n: 0, beside: None, hears: true };
}

/// `page` over all of `ui`, everything on it `by` times its size. `memory`: what egui keeps for it (where its lists are, what's open on it), where that's
/// its own and not all of Pyr's.
pub fn page_at(ui: &mut egui::Ui, place: Place, mut memory: Option<&mut egui::util::IdTypeMap>, by: f32, mut page: impl FnMut(&mut egui::Ui)) {
    let ctx = ui.ctx().clone();
    if ((by - 1.0).abs() < 0.005 && place.beside.is_none()) || !eframe::inner::can(&ctx) {
        page(ui);
        return;
    }
    let view = eframe::inner::viewport(place.n);
    // Where it goes, on whole pixels of the screen.
    let ppp = ctx.pixels_per_point();
    let whole = ui.max_rect();
    let min = pos2((whole.left() * ppp).round() / ppp, (whole.top() * ppp).round() / ppp);
    let area = Rect::from_min_max(min, whole.max);
    let (layer, clip) = (ui.layer_id(), ui.clip_rect());
    let out = TSTransform::new(min.to_vec2(), by);
    let to = |p: Pos2| ((p - min) / by).to_pos2();

    // What it's told of: the window's news, the mouse where it is on the page.
    let id = egui::Id::new("casino-page-mouse").with(place.n);
    let mut mouse: Mouse = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let now = pass(&ctx);
    if now > mouse.seen + 1 {
        // (It wasn't there the pass before: what was down then may be up by now.)
        mouse = Mouse { at: ctx.pointer_latest_pos(), ..Default::default() };
    }
    mouse.seen = now;
    // A dialog of Pyr's own has the whole window: what's beside it is dimmed, and a click there shuts it. (To egui only the dialog itself is in the way.)
    let dialog = ctx.memory(|m| m.top_modal_layer()).is_some();
    let typing = ctx.memory(|m| m.focused()).is_some() || dialog;
    let raw = ctx.input(|i| i.raw.clone());
    let mine = |p: Pos2| !dialog && area.contains(p) && clip.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l == layer || l.order == Order::Background);
    let events = seen_from(&raw.events, &mut mouse, mine, to, by, !typing && place.hears);
    // (Something came up over it with the mouse lying still, or went: that's not on it any more, or is again.)
    let mut events = events;
    if mouse.held != Held::Page
        && let Some(p) = mouse.at
        && mouse.on != mine(p)
        && (mouse.on || mouse.held == Held::Nobody)
    {
        mouse.on = !mouse.on;
        events.push(if mouse.on { Event::PointerMoved(to(p)) } else { Event::PointerGone });
    }
    ctx.data_mut(|d| d.insert_temp(id, mouse));
    let mut info = raw.viewport().clone();
    info.parent = Some(ViewportId::ROOT);
    info.native_pixels_per_point = Some(info.native_pixels_per_point.unwrap_or(1.0) * by);
    info.events.clear();
    let input = RawInput {
        viewport_id: view,
        viewports: [(view, info)].into_iter().collect(),
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, area.size() / by)),
        max_texture_side: raw.max_texture_side.or(Some(ctx.input(|i| i.max_texture_side))),
        time: Some(ctx.input(|i| i.time)),
        predicted_dt: raw.predicted_dt,
        modifiers: raw.modifiers,
        events,
        focused: raw.focused && place.hears,
        system_theme: raw.system_theme,
        ..Default::default()
    };
    let keys = |all: &[Event]| -> Vec<(egui::Key, egui::Modifiers)> { all.iter().filter_map(|e| if let Event::Key { key, pressed: true, modifiers, .. } = e { Some((*key, *modifiers)) } else { None }).collect() };
    let mut used = keys(&input.events);
    let mut writes = false;
    if let Some(m) = &mut memory {
        ctx.data_mut(|d| std::mem::swap(d, *m));
    }
    let done = eframe::inner::run(&ctx, input, |ctx| {
        #[cfg(debug_assertions)]
        crate::dev_times::page(ctx, place.n);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| page(ui));
        writes = ctx.wants_keyboard_input();
        for left in ctx.input(|i| keys(&i.events)) {
            if let Some(i) = used.iter().position(|k| *k == left) {
                used.swap_remove(i);
            }
        }
    });
    if let Some(m) = &mut memory {
        ctx.data_mut(|d| std::mem::swap(d, *m));
    }
    let Some(done) = done else { return };
    // (A key that did something on the page does nothing more in the window: Esc shuts one thing.)
    for (key, m) in used {
        ctx.input_mut(|i| i.consume_key(m, key));
    }
    if writes && place.hears {
        ctx.data_mut(|d| d.insert_temp(typing_id(), now));
    }

    // What it drew, where it goes; under whatever's over the page.
    let clip = clip.intersect(area);
    let p = ui.painter().clone();
    let shapes: Vec<(Rect, Shape)> = done
        .shapes
        .into_iter()
        .filter(|s| !matches!(s.shape, Shape::Noop))
        .map(|mut s| {
            s.shape.transform(out);
            laid_out_for(&mut s.shape, ppp);
            ((out * s.clip_rect).intersect(clip), s.shape)
        })
        .collect();
    ctx.graphics_mut(|g| {
        let list = g.entry(p.layer_id());
        for (clip, shape) in shapes {
            list.add(clip, shape);
        }
    });
    // And what it wants: the pointer's shape, something copied or opened, where the keyboard writes, another frame.
    let o = done.platform_output;
    ctx.output_mut(|w| {
        if mouse.on {
            w.cursor_icon = o.cursor_icon;
        }
        w.commands.extend(o.commands);
        w.mutable_text_under_cursor |= o.mutable_text_under_cursor;
        if let Some(ime) = o.ime.filter(|_| place.hears) {
            w.ime = Some(egui::output::IMEOutput { rect: out * ime.rect, cursor_rect: out * ime.cursor_rect });
        }
    });
    if let Some(v) = done.viewport_output.get(&view)
        && v.repaint_delay < std::time::Duration::from_secs(3600)
    {
        // (egui takes a frame's time off a wait when it's asked for one, and the page's has had it taken off already: taken off twice, a page that wanted
        // twenty frames a second was drawn sixty times.)
        // (Of several, about sixty times a second at the most: four of them take four times as long to lay out, and a wheel that turns on one is as good at sixty.
        // At a hundred and twenty they had a processor to themselves. What's moved with the mouse is drawn as it moves.)
        let wait = v.repaint_delay.max(place.beside.map_or(std::time::Duration::ZERO, |began| BEAT.saturating_sub(began.elapsed())));
        // (It was asked for a while ago, as the page began: the beat it was for is a little nearer now. See `pace::ask`. What a page by itself wants at once it has at once.)
        let (half, soon) = (std::time::Duration::from_millis(8), std::time::Duration::from_millis(2));
        let wait = if place.beside.is_none() && wait < soon { wait } else { crate::images::beat_in(crate::images::clock() + crate::images::took(), wait.saturating_sub(half), 1) };
        ctx.request_repaint_after(wait + std::time::Duration::try_from_secs_f32(raw.predicted_dt).unwrap_or_default());
    }
}

/// Text that's been made bigger was laid out for exactly these pixels: it says so, or egui complains of each piece of it.
fn laid_out_for(shape: &mut Shape, ppp: f32) {
    match shape {
        Shape::Text(t) => std::sync::Arc::make_mut(&mut t.galley).pixels_per_point = ppp,
        Shape::Vec(all) => all.iter_mut().for_each(|s| laid_out_for(s, ppp)),
        _ => {}
    }
}

impl PyrApp {
    /// How big the casino's drawn, over `area`.
    pub(crate) fn casino_by(&self, area: Vec2) -> f32 {
        let game = self.poker.casino.game;
        if self.poker.table.is_some() || game.is_some() {
            return drawn_by(area, self.casino_size, room_for(game.filter(|_| self.poker.table.is_none())), SMALLEST);
        }
        drawn_by(area, self.casino_size, LEAST, 1.0)
    }

    /// The way to change that, under the button at `under`. (Drawn each frame it's open, by whoever has the button.)
    pub(crate) fn size_menu(&mut self, ctx: &egui::Context, under: Rect) {
        if !self.poker.casino.size_menu {
            return;
        }
        let (picked, shut) = menu(ctx, under, self.casino_size);
        if let Some(size) = picked {
            self.casino_size = size;
            self.poker.casino.size_set = Some(size);
        }
        if shut {
            self.poker.casino.size_menu = false;
        }
    }
}

/// The sizes to choose from, under the button at `under`: an A for each, the one it's `now` lit. The one that's pressed, and whether it's to be shut.
fn menu(ctx: &egui::Context, under: Rect, now: u16) -> (Option<u16>, bool) {
    let screen = ctx.content_rect();
    let (w, h) = (324.0f32.min(screen.width() - 16.0), 132.0);
    let at = pos2((under.center().x - w / 2.0).clamp(screen.left() + 8.0, (screen.right() - w - 8.0).max(screen.left() + 8.0)), under.bottom() + 10.0);
    let r = Rect::from_min_size(at, vec2(w, h));
    let mut picked = None;
    egui::Area::new(egui::Id::new("casino-size")).order(Order::Foreground).fixed_pos(r.min).show(ctx, |ui| {
        // (A click beside it, on the page, shuts it and presses nothing there: it's the only way most would shut it, and it folded a hand or went to
        // another page. The bar's buttons are what they are; and the wheel's the page's still, to see it in this size, since this isn't allocated.)
        ui.interact(Rect::from_min_max(pos2(screen.left(), under.bottom()), screen.max), ui.id().with("beside"), Sense::click());
        ui.allocate_rect(r, Sense::click());
        let p = ui.painter().clone();
        look::panel(&p, r, 14.0, col::GOLD, 0.35);
        p.text(pos2(r.center().x, r.top() + 24.0), Align2::CENTER_CENTER, "How big everything is", theme::bold_font(16.0), col::TEXT);
        let n = SIZES.len() as f32;
        let cw = (w - 28.0 - 6.0 * (n - 1.0)) / n;
        for (i, size) in SIZES.into_iter().enumerate() {
            let c = Rect::from_min_size(pos2(r.left() + 14.0 + i as f32 * (cw + 6.0), r.top() + 44.0), vec2(cw, 72.0));
            let resp = ui.interact(c, ui.id().with(("size", size)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let on = now == size;
            if on {
                look::gold_face(&p, &resp, c, 9.0);
            } else {
                look::dark_face(&p, &resp, c, 9.0);
            }
            let ink = if on { look::INK } else { col::TEXT };
            // (On one line, as they'd be written.)
            p.text(pos2(c.center().x, c.top() + 44.0), Align2::CENTER_BOTTOM, "A", theme::bold_font(14.0 + 3.4 * i as f32), ink);
            p.text(pos2(c.center().x, c.bottom() - 14.0), Align2::CENTER_CENTER, format!("{size}%"), theme::bold_font(12.0), if on { ink } else { col::MUTED });
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, format!("{size} percent")));
            if resp.clicked() {
                picked = Some(size);
            }
        }
    });
    // (Shut by a click anywhere else, but the button's own click is its own.)
    let away = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|q| !r.contains(q) && !under.contains(q)));
    (picked, away || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)))
}

/// The button's face: a small A and a big one, in `r`.
pub fn letters(p: &egui::Painter, r: Rect, ink: Color32) {
    let (small, big) = (p.layout_no_wrap("A".into(), theme::bold_font(12.0), ink), p.layout_no_wrap("A".into(), theme::bold_font(18.0), ink));
    let w = small.size().x + 1.0 + big.size().x;
    let foot = r.center().y + 6.5;
    // (Both stand on one line: a font's letters stand about a fifth of its height over its foot.)
    let x = r.center().x - w / 2.0;
    p.galley(pos2(x, foot - small.size().y * 0.79), small.clone(), ink);
    p.galley(pos2(x + small.size().x + 1.0, foot - big.size().y * 0.79), big, ink);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// As much as there's room for, and never less than its own size.
    #[test]
    fn as_big_as_there_is_room_for() {
        let page = |x: f32, y: f32, percent: u16| drawn_by(vec2(x, y), percent, LEAST, 1.0);
        assert_eq!(page(1600.0, 1100.0, 100), 1.0);
        assert_eq!(page(1600.0, 1100.0, 150), 1.5);
        assert_eq!(page(960.0, 1100.0, 200), 1.5);
        assert_eq!(page(628.0, 480.0, 200), 1.0);
        assert_eq!((page(9_000.0, 9_000.0, 5_000), page(900.0, 900.0, 0)), (2.0, 1.0));
        // A game never has less room than it needs, in any window that isn't tiny, whatever's picked; and it's its own size in Pyr's as it first opens.
        for game in [None, Some(Game::Roulette), Some(Game::Craps), Some(Game::Blackjack), Some(Game::Keno), Some(Game::Dice), Some(Game::Plinko), Some(Game::Slots)] {
            let least = room_for(game);
            for (x, y) in [(628.0, 536.0), (700.0, 560.0), (968.0, 776.0), (1288.0, 976.0), (2200.0, 1300.0)] {
                for percent in SIZES {
                    let by = drawn_by(vec2(x, y), percent, least, SMALLEST);
                    assert!(x / by >= least.x - 0.1 && y / by >= least.y - 0.1, "{game:?} at {percent}% on {x}x{y}: {by}");
                    assert!(by <= percent as f32 / 100.0);
                }
            }
            assert_eq!(drawn_by(vec2(968.0, 776.0), 100, least, SMALLEST), 1.0, "{game:?}");
        }
        // (And on a page beside others: the smallest there is, and one of four in a window of the usual size.)
        for game in [None, Some(Game::Roulette), Some(Game::Craps), Some(Game::Blackjack), Some(Game::Baccarat), Some(Game::Domino), Some(Game::Keno), Some(Game::Dice), Some(Game::Plinko), Some(Game::Slots), Some(Game::Reels)] {
            for at in [super::super::split::LEAST, vec2(641.0, 485.0)] {
                let (least, by) = (room_for(game), drawn_by(at, 100, room_for(game), SMALLEST));
                assert!(at.x / by >= least.x - 0.1 && at.y / by >= least.y - 0.1, "{game:?} on {at:?}: {by}");
            }
        }
        assert!(SIZES.is_sorted() && SIZES[0] == 100);
    }

    /// A window with a page in its right half, drawn at twice its size: frames with these events, and what the page and the window made of
    /// them.
    struct Room {
        ctx: egui::Context,
        by: f32,
        t: f64,
        clicks: Rc<RefCell<Vec<Pos2>>>,
        slid: Rc<RefCell<f32>>,
        wrote: Rc<RefCell<String>>,
        /// Something over the page's top left corner.
        over: bool,
        /// A dialog in the middle of the window, till it's shut by a click beside it.
        dialog: Rc<RefCell<bool>>,
        /// The page is shown (not another one).
        there: bool,
        /// Something's open on the page that Esc shuts.
        open: Rc<RefCell<bool>>,
        /// After the page: whether Esc is still to be heard, somebody's writing, and which pass the page thought it was, and which it was.
        after: Rc<RefCell<(bool, bool, u64, u64)>>,
        /// The words beside it and those on it, as they were laid out.
        words: Rc<RefCell<Vec<std::sync::Arc<egui::Galley>>>>,
        /// When the page wants its next frame.
        wait: Option<std::time::Duration>,
    }

    impl Room {
        fn new(by: f32) -> Room {
            let ctx = egui::Context::default();
            ctx.set_embed_viewports(false);
            egui::Context::set_immediate_viewport_renderer(|ctx, mut v| assert!(eframe::inner::render(ctx, v.ids.this, &mut *v.viewport_ui_cb)));
            Room { ctx, by, t: 0.0, clicks: Default::default(), slid: Default::default(), wrote: Default::default(), over: false, dialog: Default::default(), there: true, open: Default::default(), after: Default::default(), words: Default::default(), wait: None }
        }

        fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
            self.t += 0.05;
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0))), time: Some(self.t), events, ..Default::default() };
            let (clicks, slid, wrote, by, over) = (self.clicks.clone(), self.slid.clone(), self.wrote.clone(), self.by, self.over);
            let (dialog, there, open, after, words, wait) = (self.dialog.clone(), self.there, self.open.clone(), self.after.clone(), self.words.clone(), self.wait);
            words.borrow_mut().clear();
            let mut out = self.ctx.run(input, |ctx| {
                egui::SidePanel::left("beside").exact_width(400.0).show(ctx, |ui| {
                    words.borrow_mut().push(ui.painter().layout_no_wrap("Beside it".into(), egui::FontId::proportional(14.0), Color32::WHITE));
                    ui.label("A channel")
                });
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                    if !there {
                        return;
                    }
                    page_at(ui, Place::ALONE, None, by, |ui| {
                        after.borrow_mut().2 = pass(ui.ctx());
                        if let Some(wait) = wait {
                            ui.ctx().request_repaint_after(wait);
                        }
                        words.borrow_mut().push(ui.painter().layout_no_wrap("On it".into(), egui::FontId::proportional(14.0), Color32::WHITE));
                        if *open.borrow() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                            *open.borrow_mut() = false;
                        }
                        ui.set_clip_rect(ui.max_rect());
                        let r = Rect::from_min_size(pos2(20.0, 20.0) + ui.max_rect().min.to_vec2(), vec2(100.0, 40.0));
                        let resp = ui.interact(r, egui::Id::new("button"), Sense::click());
                        ui.painter().text(r.min, Align2::LEFT_TOP, "Deal", egui::FontId::proportional(20.0), Color32::WHITE);
                        if resp.clicked() {
                            clicks.borrow_mut().push(resp.interact_pointer_pos().unwrap());
                        }
                        let s = Rect::from_min_size(r.min + vec2(0.0, 100.0), vec2(100.0, 20.0));
                        let bar = ui.interact(s, egui::Id::new("slider"), Sense::drag());
                        if let Some(q) = bar.interact_pointer_pos() {
                            *slid.borrow_mut() = q.x - s.left();
                        }
                        ui.put(Rect::from_min_size(r.min + vec2(0.0, 160.0), vec2(150.0, 24.0)), egui::TextEdit::singleline(&mut *wrote.borrow_mut()).id(egui::Id::new("words")));
                    });
                });
                {
                    let mut a = after.borrow_mut();
                    (a.0, a.1, a.3) = (ctx.input(|i| i.key_pressed(egui::Key::Escape)), typing(ctx), pass(ctx));
                }
                if *dialog.borrow() && egui::Modal::new(egui::Id::new("dialog")).show(ctx, |ui| ui.allocate_space(vec2(80.0, 40.0))).should_close() {
                    *dialog.borrow_mut() = false;
                }
                if over {
                    egui::Area::new(egui::Id::new("over")).order(Order::Foreground).fixed_pos(pos2(400.0, 0.0)).show(ctx, |ui| ui.allocate_response(vec2(300.0, 160.0), Sense::click()));
                }
            });
            eframe::inner::settle(&mut out);
            out
        }

        fn click(&mut self, at: Pos2) {
            let b = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            self.frame(vec![Event::PointerMoved(at)]);
            self.frame(vec![b(true)]);
            self.frame(vec![b(false)]);
            self.frame(vec![]);
        }
    }

    /// Two pages beside each other, with the same things on them (`split`): a click's the one's it's on, what's written goes to the one that has the keyboard,
    /// and neither has what the other's kept in egui; each is where it goes, and as big as it's drawn.
    #[test]
    fn two_pages_are_nothing_to_each_other() {
        #[derive(Default)]
        struct Side {
            clicks: u32,
            words: String,
            kept: u32,
            memory: egui::util::IdTypeMap,
            size: Vec2,
        }
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        egui::Context::set_immediate_viewport_renderer(|ctx, mut v| assert!(eframe::inner::render(ctx, v.ids.this, &mut *v.viewport_ui_cb)));
        let mut sides = [Side::default(), Side::default()];
        let mut t = 0.0;
        let mut frame = |sides: &mut [Side; 2], hears: usize, events: Vec<Event>| {
            t += 0.05;
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0))), time: Some(t), events, ..Default::default() };
            let mut out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                    for (n, side) in sides.iter_mut().enumerate() {
                        let r = Rect::from_min_size(pos2(500.0 * n as f32, 0.0), vec2(500.0, 600.0));
                        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(n).max_rect(r));
                        let (clicks, words, kept, size) = (&mut side.clicks, &mut side.words, &mut side.kept, &mut side.size);
                        page_at(&mut child, Place { n, beside: Some(std::time::Instant::now()), hears: n == hears }, Some(&mut side.memory), 1.0 + n as f32, |ui| {
                            *size = ui.max_rect().size();
                            let r = Rect::from_min_size(ui.max_rect().min + vec2(20.0, 20.0), vec2(100.0, 40.0));
                            *clicks += u32::from(ui.interact(r, egui::Id::new("the same"), Sense::click()).clicked());
                            let field = ui.put(Rect::from_min_size(pos2(20.0, 100.0), vec2(150.0, 24.0)), egui::TextEdit::singleline(words).id(egui::Id::new("words")));
                            if *clicks == 1 {
                                field.request_focus();
                            }
                            *kept = ui.data_mut(|d| {
                                let k = d.get_temp_mut_or_insert_with(egui::Id::new("kept"), || 0u32);
                                *k += 1 + n as u32;
                                *k
                            });
                        });
                    }
                });
            });
            eframe::inner::settle(&mut out);
            assert_eq!(out.viewport_output.len(), 1, "nobody makes a window of them");
            out
        };
        let press = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(&mut sides, 0, vec![]);
        // The second's button, at twice its size: 40 to 240 across and 40 to 120 down from the page's corner.
        let there = pos2(500.0 + 200.0, 100.0);
        for (hears, at) in [(1, there), (0, pos2(100.0, 40.0))] {
            frame(&mut sides, hears, vec![Event::PointerMoved(at)]);
            frame(&mut sides, hears, vec![press(at, true)]);
            frame(&mut sides, hears, vec![press(at, false)]);
            frame(&mut sides, hears, vec![]);
            frame(&mut sides, hears, vec![Event::Text(["left", "right"][hears].into())]);
        }
        assert_eq!((sides[0].clicks, sides[1].clicks), (1, 1));
        assert_eq!((sides[0].words.as_str(), sides[1].words.as_str()), ("left", "right"));
        assert_eq!((sides[0].size, sides[1].size), (vec2(500.0, 600.0), vec2(250.0, 300.0)));
        assert_eq!(sides[1].kept, 2 * sides[0].kept);
        assert!(sides[0].kept > 8 && ctx.data(|d| d.get_temp::<u32>(egui::Id::new("kept"))).is_none());
    }

    /// However many pages there are, the words on them, and on the window round them, are laid out once and kept. (With two of them every word on the screen was
    /// laid out afresh in every frame.)
    #[test]
    fn pages_beside_each_other_keep_their_words() {
        for n in [1, 2, 4] {
            let ctx = egui::Context::default();
            ctx.set_embed_viewports(false);
            egui::Context::set_immediate_viewport_renderer(|ctx, mut v| assert!(eframe::inner::render(ctx, v.ids.this, &mut *v.viewport_ui_cb)));
            let mut memory: Vec<egui::util::IdTypeMap> = (0..n).map(|_| Default::default()).collect();
            let mut t = 0.0;
            let mut frame = || {
                t += 0.05;
                let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 600.0))), time: Some(t), ..Default::default() };
                let words = std::cell::RefCell::new(Vec::new());
                let say = |ui: &egui::Ui, what: String| words.borrow_mut().push(ui.painter().layout_no_wrap(what, egui::FontId::proportional(14.0), egui::Color32::WHITE));
                let mut out = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                        say(ui, "beside them".into());
                        for (i, memory) in memory.iter_mut().enumerate() {
                            let r = Rect::from_min_size(pos2(300.0 * i as f32, 0.0), vec2(300.0, 600.0));
                            let mut child = ui.new_child(egui::UiBuilder::new().id_salt(i).max_rect(r));
                            page_at(&mut child, Place { n: i, beside: Some(std::time::Instant::now()), hears: i == 0 }, Some(memory), 1.0 + 0.1 * i as f32, |ui| say(ui, format!("page {i}")));
                        }
                    });
                });
                eframe::inner::settle(&mut out);
                words.into_inner()
            };
            (0..3).for_each(|_| drop(frame()));
            let was = frame();
            assert_eq!(was.len(), n + 1);
            for _ in 0..4 {
                for (a, b) in was.iter().zip(frame()) {
                    assert!(std::sync::Arc::ptr_eq(a, &b), "{n} pages: {:?} was laid out again", a.text());
                }
            }
        }
    }

    /// The middle button scrolls a page at any size (see `glide.rs`): as many of its lines for as far as the pointer's gone, wherever in the window it's
    /// gone to; and the click that ends it is nobody's.
    #[test]
    fn the_middle_button_scrolls_it() {
        let button = |button, pressed, pos| Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
        let mut far = Vec::new();
        for by in [1.0, 1.5, 2.0] {
            let ctx = egui::Context::default();
            ctx.set_embed_viewports(false);
            egui::Context::set_immediate_viewport_renderer(|ctx, mut v| assert!(eframe::inner::render(ctx, v.ids.this, &mut *v.viewport_ui_cb)));
            let (mut glide, mut t, mut offset, mut clicks) = (crate::glide::Glide::default(), 0.0, 0.0, 0);
            let mut frames = |n: usize, mut events: Vec<Event>| {
                for _ in 0..n {
                    t += 1.0 / 60.0;
                    let mut raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0))), time: Some(t), events: std::mem::take(&mut events), ..Default::default() };
                    glide.hear(ctx.cumulative_pass_nr(), &mut raw);
                    let mut out = ctx.run(raw, |ctx| {
                        egui::SidePanel::left("beside").exact_width(400.0).show(ctx, |ui| ui.label("A channel"));
                        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                            page_at(ui, Place::ALONE, None, by, |ui| {
                                let area = egui::ScrollArea::vertical().auto_shrink([false, false]);
                                let out = glide.scrolls(area).show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    for i in 0..400 {
                                        clicks += u32::from(ui.button(format!("line {i}")).clicked());
                                    }
                                    glide.here(ui, "page");
                                });
                                offset = out.state.offset.y;
                            });
                        });
                    });
                    eframe::inner::settle(&mut out);
                }
                (offset, clicks)
            };
            let from = pos2(420.0, 300.0);
            frames(3, vec![Event::PointerMoved(from)]);
            frames(1, vec![button(egui::PointerButton::Middle, true, from)]);
            assert_eq!(frames(20, vec![button(egui::PointerButton::Middle, false, from)]), (0.0, 0), "{by}: nothing moves till the pointer does");
            let one = frames(40, vec![Event::PointerMoved(pos2(420.0, 400.0))]).0;
            // (Over what's beside the page: it's as far down as it was.)
            let two = frames(40, vec![Event::PointerMoved(pos2(100.0, 400.0))]).0;
            assert!(one > 300.0 && (two - 2.0 * one).abs() < 60.0, "{by}: {one}, {two}");
            let up = frames(10, vec![Event::PointerMoved(pos2(420.0, 180.0))]).0;
            assert!(up < two - 50.0, "{by}: {two}, {up}");
            frames(1, vec![button(egui::PointerButton::Primary, true, from)]);
            let over = frames(2, vec![button(egui::PointerButton::Primary, false, from)]);
            assert_eq!(frames(30, vec![]), (over.0, 0), "{by}: it ended, and nothing was clicked");
            frames(2, vec![Event::PointerMoved(from)]);
            frames(1, vec![button(egui::PointerButton::Primary, true, from)]);
            assert_eq!(frames(2, vec![button(egui::PointerButton::Primary, false, from)]).1, 1, "{by}: the next click's a click");
            far.push(one);
        }
        assert!(far.iter().all(|f| (f - far[0]).abs() < 30.0), "{far:?}");
    }

    /// What opens over a page, at its own size and bigger. A window and a dialog hold the page still under the wheel, and a click beside one presses
    /// nothing behind it. A click beside the sizes only shuts them (it pressed what was there: another page, or Fold); the wheel's the page's still.
    #[test]
    fn a_click_beside_presses_nothing_behind() {
        #[derive(Clone, Copy, PartialEq, Debug)]
        enum Over {
            Nothing,
            Window,
            Dialog,
            Sizes,
        }
        let button = |pressed, pos| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        for (over, by) in [Over::Nothing, Over::Window, Over::Dialog, Over::Sizes].into_iter().flat_map(|o| [(o, 1.0), (o, 1.5)]) {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            ctx.set_embed_viewports(false);
            egui::Context::set_immediate_viewport_renderer(|ctx, mut v| assert!(eframe::inner::render(ctx, v.ids.this, &mut *v.viewport_ui_cb)));
            let (mut t, mut offset, mut clicks, mut open) = (0.0, 0.0, 0, over != Over::Nothing);
            let mut frames = |n: usize, mut events: Vec<Event>| {
                for _ in 0..n {
                    t += 1.0 / 60.0;
                    let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0))), time: Some(t), events: std::mem::take(&mut events), ..Default::default() };
                    let mut out = ctx.run(raw, |ctx| {
                        egui::SidePanel::left("beside").exact_width(400.0).show(ctx, |ui| ui.label("A channel"));
                        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                            page_at(ui, Place::ALONE, None, by, |ui| {
                                let (ctx, page) = (ui.ctx().clone(), ui.max_rect());
                                look::set_page(&ctx, page);
                                let out = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                                    for i in 0..200 {
                                        clicks += u32::from(ui.add_sized([ui.available_width(), 60.0], egui::Button::new(format!("line {i}"))).clicked());
                                    }
                                });
                                offset = out.state.offset.y;
                                match over {
                                    Over::Window if open => open = look::window(&ctx, page, "trial", vec2(260.0, 160.0), "A trial", "", |_, _| {}),
                                    Over::Dialog if open => _ = look::dialog(&ctx, "trial", "A trial", 160.0, &mut open, |ui| ui.label("Yes?")),
                                    Over::Sizes if open => open = !menu(&ctx, Rect::from_min_size(page.right_top() - vec2(60.0, 0.0), vec2(40.0, 30.0)), 100).1,
                                    _ => {}
                                }
                            });
                        });
                    });
                    eframe::inner::settle(&mut out);
                }
                (offset, clicks, open)
            };
            frames(3, vec![]);
            // (Where the page is is the page's own: at another size it's in places of its own, and what opens over all of the window has the window.)
            assert_eq!(look::page(&ctx) == ctx.content_rect(), by != 1.0, "{by}: {:?}", look::page(&ctx));
            let at = pos2(424.0, 585.0);
            frames(20, vec![Event::PointerMoved(at)]);
            let wheel = Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -200.0), modifiers: Default::default() };
            let (offset, clicks, open) = frames(40, vec![wheel]);
            assert_eq!((offset > 50.0, clicks, open), (matches!(over, Over::Nothing | Over::Sizes), 0, over != Over::Nothing), "{over:?} at {by}: the wheel moved the page {offset}");
            let mut click = || {
                frames(1, vec![button(true, at)]);
                frames(3, vec![button(false, at)])
            };
            let first = click();
            assert_eq!((first.1, first.2), (u32::from(over == Over::Nothing), over == Over::Dialog), "{over:?} at {by}: a click beside it");
            let second = click();
            assert_eq!(second.1, [2, 1, 0, 1][over as usize], "{over:?} at {by}: and the next");
        }
    }

    fn texts(out: &egui::FullOutput) -> Vec<(String, Rect, f32)> {
        fn walk(s: &Shape, out: &mut Vec<(String, Rect, f32)>) {
            match s {
                Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()), t.galley.pixels_per_point)),
                Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut all = Vec::new();
        out.shapes.iter().for_each(|s| walk(&s.shape, &mut all));
        all
    }

    /// Everything on the page is twice as big where it was asked, the letters made for that; what's beside it is as it was; and nobody's
    /// asked for a window of the system's.
    #[test]
    fn its_words_are_bigger_and_its_neighbours_arent() {
        let mut one = Room::new(1.0);
        let mut two = Room::new(2.0);
        let (mut a, mut b) = (one.frame(vec![]), two.frame(vec![]));
        for _ in 0..2 {
            (a, b) = (one.frame(vec![]), two.frame(vec![]));
        }
        let find = |o: &egui::FullOutput, what: &str| texts(o).into_iter().find(|t| t.0 == what).unwrap_or_else(|| panic!("no {what}: {:?}", texts(o)));
        let (x, y) = (find(&a, "Deal"), find(&b, "Deal"));
        assert!((y.1.height() / x.1.height() - 2.0).abs() < 0.06, "{:?} {:?}", x.1, y.1);
        assert_eq!((x.1.min - pos2(400.0, 0.0), y.1.min - pos2(400.0, 0.0)), (vec2(20.0, 20.0), vec2(40.0, 40.0)));
        assert_eq!(y.2, 1.0, "it'd be complained of in every frame");
        assert_eq!(find(&a, "A channel").1, find(&b, "A channel").1);
        assert!(a.viewport_output.len() == 1 && b.viewport_output.len() == 1);
        // Its letters are drawn from their own size's picture, not stretched: one point of that for each of the screen's.
        let glyph = |o: &egui::FullOutput| {
            fn mesh(s: &Shape) -> Option<(f32, f32)> {
                let Shape::Text(t) = s else { return None };
                (t.galley.text() == "Deal").then(|| { let m = &t.galley.rows[0].visuals.mesh; (m.vertices[3].pos.y - m.vertices[0].pos.y, m.vertices[3].uv.y - m.vertices[0].uv.y) })
            }
            o.shapes.iter().find_map(|s| mesh(&s.shape)).unwrap()
        };
        let (h, uv) = glyph(&b);
        assert!((h - uv).abs() < 0.01 && h > 1.7 * glyph(&a).0, "{h} high from {uv} of the font's picture");
    }

    /// The font's picture changed while the page was drawn: the window's told of it, first.
    #[test]
    fn its_textures_reach_the_window() {
        let mut two = Room::new(2.0);
        let out = two.frame(vec![]);
        assert!(!out.textures_delta.set.is_empty());
        let made: Rc<RefCell<Option<egui::TextureHandle>>> = Default::default();
        let keep = made.clone();
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0))), time: Some(9.0), ..Default::default() };
        let mut out = two.ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| page_at(ui, Place::ALONE, None, 2.0, |ui| *keep.borrow_mut() = Some(ui.ctx().load_texture("a card", egui::ColorImage::filled([2, 2], Color32::RED), Default::default()))));
        });
        eframe::inner::settle(&mut out);
        let id = made.borrow().as_ref().unwrap().id();
        assert!(out.textures_delta.set.iter().any(|(t, _)| *t == id), "the card was never sent to the graphics card");
    }

    /// A click lands on what's under the pointer; one on something over the page doesn't reach it; a slider pulled past the page's edge goes
    /// on being pulled, and one that starts beside it isn't the page's.
    #[test]
    fn the_mouse_is_where_it_looks_to_be() {
        let mut r = Room::new(2.0);
        r.frame(vec![]);
        r.click(pos2(400.0 + 2.0 * 60.0, 2.0 * 30.0));
        assert_eq!(*r.clicks.borrow(), vec![pos2(60.0, 30.0)]);
        // (Where the button would be if nothing had changed: nothing's there now.)
        r.click(pos2(425.0, 25.0));
        assert_eq!(r.clicks.borrow().len(), 1);
        r.over = true;
        r.frame(vec![]);
        r.click(pos2(520.0, 60.0));
        assert_eq!(r.clicks.borrow().len(), 1, "through what's over it");
        r.over = false;
        r.frame(vec![]);
        r.click(pos2(520.0, 60.0));
        assert_eq!(r.clicks.borrow().len(), 2);
        // The slider: (20, 120) on the page, 100 long.
        let b = |at, pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let at = |x: f32| pos2(400.0 + 2.0 * (20.0 + x), 2.0 * 130.0);
        r.frame(vec![Event::PointerMoved(at(10.0))]);
        r.frame(vec![b(at(10.0), true)]);
        r.frame(vec![Event::PointerMoved(at(50.0))]);
        assert_eq!(*r.slid.borrow(), 50.0);
        r.frame(vec![Event::PointerMoved(pos2(100.0, 260.0))]);
        assert_eq!(*r.slid.borrow(), (100.0 - 400.0) / 2.0 - 20.0, "it let go at the page's edge");
        r.frame(vec![b(pos2(100.0, 260.0), false)]);
        *r.slid.borrow_mut() = 7.0;
        r.frame(vec![b(pos2(100.0, 260.0), true)]);
        r.frame(vec![Event::PointerMoved(at(50.0))]);
        r.frame(vec![b(at(50.0), false)]);
        assert_eq!(*r.slid.borrow(), 7.0, "a pull that began beside the page moved something on it");
    }

    /// What was laid out in one frame is there in the next, on the page and beside it (`vendor/epaint/PYR.md`).
    #[test]
    fn words_are_laid_out_once() {
        let mut r = Room::new(1.5);
        (0..3).for_each(|_| drop(r.frame(vec![])));
        let was = r.words.borrow().clone();
        assert_eq!(was.len(), 2);
        for _ in 0..3 {
            r.frame(vec![]);
            for (a, b) in was.iter().zip(r.words.borrow().iter()) {
                assert!(std::sync::Arc::ptr_eq(a, b), "{:?} was laid out again", a.text());
            }
        }
    }

    /// A page that wants a frame in so long gets it then, whatever its size (on the beat that's nearest, if that isn't at once).
    #[test]
    fn its_next_frame_comes_when_it_asked() {
        let ms = std::time::Duration::from_millis;
        for wait in [0, 5, 16, 33, 50, 250, 1000] {
            let [straight, bigger] = [1.0, 1.5].map(|by| {
                let mut r = Room::new(by);
                (0..4).for_each(|_| drop(r.frame(vec![])));
                r.wait = Some(ms(wait));
                r.frame(vec![]).viewport_output[&ViewportId::ROOT].repaint_delay
            });
            let near = if straight < BEAT { ms(1) } else { ms(9) };
            assert!(straight <= ms(wait) && straight.abs_diff(bigger) < near, "asked for {wait} ms: {straight:?} straight on the window, {bigger:?} at another size");
        }
    }

    /// A dialog has the whole window: the click beside it that shuts it does nothing on the page, wherever it is on it, and the next one does.
    #[test]
    fn a_click_that_shuts_a_dialog_does_nothing_else() {
        let mut r = Room::new(1.3);
        r.frame(vec![]);
        let deal = pos2(400.0 + 1.3 * 60.0, 1.3 * 30.0);
        *r.dialog.borrow_mut() = true;
        r.frame(vec![]);
        r.frame(vec![]);
        r.click(deal);
        assert!(!*r.dialog.borrow(), "it's shut");
        assert_eq!(r.clicks.borrow().len(), 0, "and that's all");
        r.click(deal);
        assert_eq!(r.clicks.borrow().len(), 1);
    }

    /// A button let go of where the page didn't hear it (another page was up, or the system was moving the window) doesn't leave it deaf.
    #[test]
    fn a_letting_go_nobody_heard_is_got_over() {
        let mut r = Room::new(1.5);
        r.frame(vec![]);
        let b = |at, pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let (deal, beside) = (pos2(400.0 + 1.5 * 60.0, 1.5 * 30.0), pos2(100.0, 300.0));
        for from in [beside, deal] {
            // Another page by the time it's let go of.
            r.frame(vec![Event::PointerMoved(from)]);
            r.frame(vec![b(from, true)]);
            r.there = false;
            r.frame(vec![b(from, false)]);
            r.frame(vec![]);
            r.there = true;
            r.frame(vec![]);
            r.clicks.borrow_mut().clear();
            r.click(deal);
            assert_eq!(r.clicks.borrow().len(), 1, "after another page, from {from:?}");
            // Never let go of at all, as far as anybody was told.
            r.frame(vec![Event::PointerMoved(from)]);
            r.frame(vec![b(from, true)]);
            r.frame(vec![Event::PointerGone]);
            r.clicks.borrow_mut().clear();
            r.click(deal);
            assert_eq!(r.clicks.borrow().len(), 1, "after a drag, from {from:?}");
        }
    }

    /// A key that did something on the page does nothing in the window; one that did nothing there is still the window's. Writing in the page's box is
    /// writing; and the page counts the window's passes.
    #[test]
    fn what_the_page_did_the_window_knows() {
        let mut r = Room::new(1.5);
        r.frame(vec![]);
        let esc = || Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        *r.open.borrow_mut() = true;
        r.frame(vec![esc()]);
        assert!(!*r.open.borrow() && !r.after.borrow().0, "it shut what was open, and that's all");
        r.frame(vec![esc()]);
        assert!(r.after.borrow().0, "nothing's open: it's the window's");
        assert!(!r.after.borrow().1);
        r.click(pos2(400.0 + 1.5 * 60.0, 1.5 * 192.0));
        assert!(r.after.borrow().1, "somebody's writing");
        r.click(pos2(100.0, 300.0));
        r.frame(vec![]);
        assert!(!r.after.borrow().1);
        for _ in 0..3 {
            r.there = !r.there;
            r.frame(vec![]);
            let (_, _, page, window) = *r.after.borrow();
            assert!(!r.there || page == window, "{page} {window}");
        }
    }

    /// What's typed goes to the page's own box once that's clicked, and stops when something beside it is.
    #[test]
    fn the_keyboard_goes_where_i_clicked() {
        let mut r = Room::new(1.5);
        r.frame(vec![]);
        r.frame(vec![Event::Text("x".into())]);
        assert_eq!(*r.wrote.borrow(), "");
        r.click(pos2(400.0 + 1.5 * 60.0, 1.5 * 192.0));
        r.frame(vec![Event::Text("500".into())]);
        assert_eq!(*r.wrote.borrow(), "500");
        r.click(pos2(100.0, 300.0));
        r.frame(vec![Event::Text("1".into())]);
        assert_eq!(*r.wrote.borrow(), "500", "typed beside it");
    }
}
