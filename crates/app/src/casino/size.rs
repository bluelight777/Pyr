//! The casino as big as you like (0.16.29). Blue, Dec 24, 2026: "make it easier to read, everything is so small, I can't read this. Make an
//! option to scale Pyr Casino's UI, I want to make the fonts bigger for anyone with reading problems, but I don't want it looking tacky."
//!
//! Everything in it, its lobby, tables, machines, windows and tips, is laid out again for a page that's smaller by so much and drawn bigger
//! by as much, over the same part of Pyr's window ([`page_at`]): nothing's stretched, letters and pictures are made for the very pixels
//! they're going on, and the channel list beside it stays as it was. That's a pass of egui's inside Pyr's own (`eframe::inner`). At its
//! ordinary size there's no such pass, and nothing's any different.

use eframe::egui::emath::TSTransform;
use eframe::egui::{self, Align2, Color32, Event, Order, Pos2, RawInput, Rect, Sense, Shape, Vec2, ViewportId, pos2, vec2};

use super::{col, look};
use crate::app::PyrApp;
use crate::theme;

/// The sizes there are, in hundredths.
pub const SIZES: [u16; 6] = [100, 115, 130, 150, 175, 200];
/// The least room a page needs, in its own points: the smallest Pyr's window has always given it.
const LEAST: Vec2 = vec2(640.0, 500.0);

/// How many times its size everything's drawn on `area`, with `percent` picked: that, or as much as there's room for.
pub fn drawn_by(area: Vec2, percent: u16) -> f32 {
    let most = (area.x / LEAST.x).min(area.y / LEAST.y).max(1.0);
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
    down: u8,
    /// It's over the page, as far as that knows.
    on: bool,
    at: Option<Pos2>,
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
                let button = |pos: Pos2, pressed: bool| Event::PointerButton { pos, button: *button, pressed, modifiers: *modifiers };
                if *pressed {
                    if m.held == Held::Nobody {
                        m.held = if mine(*pos) { Held::Page } else { Held::Others };
                    }
                    m.down = m.down.saturating_add(1);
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
                    m.down = m.down.saturating_sub(1);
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

/// `page` over all of `ui`, everything on it `by` times its size.
pub fn page_at(ui: &mut egui::Ui, by: f32, mut page: impl FnMut(&mut egui::Ui)) {
    let ctx = ui.ctx().clone();
    if by < 1.005 || !eframe::inner::can(&ctx) {
        page(ui);
        return;
    }
    // Where it goes, on whole pixels of the screen.
    let ppp = ctx.pixels_per_point();
    let whole = ui.max_rect();
    let min = pos2((whole.left() * ppp).round() / ppp, (whole.top() * ppp).round() / ppp);
    let area = Rect::from_min_max(min, whole.max);
    let (layer, clip) = (ui.layer_id(), ui.clip_rect());
    let out = TSTransform::new(min.to_vec2(), by);
    let to = |p: Pos2| ((p - min) / by).to_pos2();

    // What it's told of: the window's news, the mouse where it is on the page.
    let id = egui::Id::new("casino-page-mouse");
    let mut mouse: Mouse = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let typing = ctx.memory(|m| m.focused()).is_some();
    let raw = ctx.input(|i| i.raw.clone());
    let mine = |p: Pos2| area.contains(p) && clip.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l == layer || l.order == Order::Background);
    let events = seen_from(&raw.events, &mut mouse, mine, to, by, !typing);
    // (Something came up over it with the mouse lying still: that's not on it any more.)
    let mut events = events;
    if mouse.on && mouse.held != Held::Page && mouse.at.is_some_and(|p| !mine(p)) {
        mouse.on = false;
        events.push(Event::PointerGone);
    }
    ctx.data_mut(|d| d.insert_temp(id, mouse));
    let mut info = raw.viewport().clone();
    info.parent = Some(ViewportId::ROOT);
    info.native_pixels_per_point = Some(info.native_pixels_per_point.unwrap_or(1.0) * by);
    info.events.clear();
    let input = RawInput {
        viewport_id: eframe::inner::viewport(),
        viewports: [(eframe::inner::viewport(), info)].into_iter().collect(),
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, area.size() / by)),
        max_texture_side: raw.max_texture_side.or(Some(ctx.input(|i| i.max_texture_side))),
        time: Some(ctx.input(|i| i.time)),
        predicted_dt: raw.predicted_dt,
        modifiers: raw.modifiers,
        events,
        focused: raw.focused,
        system_theme: raw.system_theme,
        ..Default::default()
    };
    let Some(done) = eframe::inner::run(&ctx, input, |ctx| {
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| page(ui));
    }) else {
        return;
    };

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
        if let Some(ime) = o.ime {
            w.ime = Some(egui::output::IMEOutput { rect: out * ime.rect, cursor_rect: out * ime.cursor_rect });
        }
    });
    if let Some(v) = done.viewport_output.get(&eframe::inner::viewport())
        && v.repaint_delay < std::time::Duration::from_secs(3600)
    {
        ctx.request_repaint_after(v.repaint_delay);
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
        drawn_by(area, self.casino_size)
    }

    /// The way to change that, under the button at `under`: an A for each size, the one it is lit. (Drawn each frame it's open, by whoever
    /// has the button.)
    pub(crate) fn size_menu(&mut self, ctx: &egui::Context, under: Rect) {
        if !self.poker.casino.size_menu {
            return;
        }
        let screen = ctx.content_rect();
        let (w, h) = (324.0f32.min(screen.width() - 16.0), 132.0);
        let at = pos2((under.center().x - w / 2.0).clamp(screen.left() + 8.0, (screen.right() - w - 8.0).max(screen.left() + 8.0)), under.bottom() + 10.0);
        let r = Rect::from_min_size(at, vec2(w, h));
        let shown = egui::Area::new(egui::Id::new("casino-size")).order(Order::Foreground).fixed_pos(r.min).show(ctx, |ui| {
            ui.interact(r, ui.id().with("back"), Sense::click());
            let p = ui.painter().clone();
            look::panel(&p, r, 14.0, col::GOLD, 0.35);
            p.text(pos2(r.center().x, r.top() + 24.0), Align2::CENTER_CENTER, "How big everything is", theme::bold_font(16.0), col::TEXT);
            let n = SIZES.len() as f32;
            let cw = (w - 28.0 - 6.0 * (n - 1.0)) / n;
            for (i, size) in SIZES.into_iter().enumerate() {
                let c = Rect::from_min_size(pos2(r.left() + 14.0 + i as f32 * (cw + 6.0), r.top() + 44.0), vec2(cw, 72.0));
                let resp = ui.interact(c, ui.id().with(("size", size)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let on = self.casino_size == size;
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
                    self.casino_size = size;
                    self.poker.casino.size_set = Some(size);
                }
            }
        });
        // (Shut by a click anywhere else, but the button's own click is its own.)
        let away = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|q| !r.contains(q) && !under.contains(q)));
        if (away && !shown.response.hovered()) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.poker.casino.size_menu = false;
        }
    }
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
        assert_eq!(drawn_by(vec2(1600.0, 1100.0), 100), 1.0);
        assert_eq!(drawn_by(vec2(1600.0, 1100.0), 150), 1.5);
        assert_eq!(drawn_by(vec2(960.0, 1100.0), 200), 1.5);
        assert_eq!(drawn_by(vec2(628.0, 480.0), 200), 1.0);
        assert_eq!((drawn_by(vec2(9_000.0, 9_000.0), 5_000), drawn_by(vec2(900.0, 900.0), 0)), (2.0, 1.0));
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
    }

    impl Room {
        fn new(by: f32) -> Room {
            let ctx = egui::Context::default();
            ctx.set_embed_viewports(false);
            egui::Context::set_immediate_viewport_renderer(|ctx, mut v| assert!(eframe::inner::render(ctx, v.ids.this, &mut *v.viewport_ui_cb)));
            Room { ctx, by, t: 0.0, clicks: Default::default(), slid: Default::default(), wrote: Default::default(), over: false }
        }

        fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
            self.t += 0.05;
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0))), time: Some(self.t), events, ..Default::default() };
            let (clicks, slid, wrote, by, over) = (self.clicks.clone(), self.slid.clone(), self.wrote.clone(), self.by, self.over);
            let mut out = self.ctx.run(input, |ctx| {
                egui::SidePanel::left("beside").exact_width(400.0).show(ctx, |ui| ui.label("A channel"));
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                    page_at(ui, by, |ui| {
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
            egui::CentralPanel::default().show(ctx, |ui| page_at(ui, 2.0, |ui| *keep.borrow_mut() = Some(ui.ctx().load_texture("a card", egui::ColorImage::filled([2, 2], Color32::RED), Default::default()))));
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
