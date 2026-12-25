//! Scrolling with the middle button (0.16.29), as browsers and Discord have it. Gonz, Dec 24, 2026: "I cannot middle-mouse scroll through my
//! chats."
//!
//! Clicked, what's under the pointer goes after it, faster the further it is from where it was clicked, till the next click (any button's; it does
//! nothing else), the wheel, or a key. Held down and moved, till it's let go.

use eframe::egui::{self, Color32, CursorIcon, Event, Id, Key, LayerId, Order, PointerButton, Pos2, Shape, Stroke, vec2};

use crate::theme;

/// This near where it was clicked, nothing moves (points).
const STILL: f32 = 12.0;

#[derive(Default)]
pub struct Glide {
    on: Option<On>,
    /// The button whose click ended it: its letting go is nobody's either.
    ended_by: Option<PointerButton>,
    /// Where in the window the middle button last went down. (A page at a size of its own, the casino's, has places of its own.)
    down_at: Option<Pos2>,
}

struct On {
    /// Which list.
    list: Id,
    /// Where it was clicked: in the window, and where that is on the page the list's on.
    from: Pos2,
    mark: Pos2,
    /// Where the pointer is now. (Nobody else is told while it glides: what goes by under it isn't being pointed at.)
    at: Pos2,
    hidden: bool,
    /// The button's still down from the click that began it; and the pointer's gone somewhere meanwhile.
    held: bool,
    went: bool,
    /// What's still to be scrolled, less than a point of it.
    over: f32,
    /// The pass it was last drawn in: its list's gone if that's a while back.
    drawn: u64,
}

/// A list that glides. What's scrolled in a pass of it is scrolled by the pass's end: left to itself, egui keeps it for some frames later as where to
/// be then (over whatever's come into the list since), and as far past the list's end as it likes, all of which has to be come back from.
pub fn list() -> egui::ScrollArea {
    egui::ScrollArea::vertical().auto_shrink([false, false]).animated(false)
}

/// How fast it goes (points a second, down is more than nothing) with the pointer `far` under where it was clicked.
fn speed(far: f32) -> f32 {
    let d = far.abs() - STILL;
    if d <= 0.0 { 0.0 } else { far.signum() * (3.4 * d.powf(1.24)).min(12_000.0) }
}

impl Glide {
    /// Before anything else hears what the mouse and the keyboard did.
    pub fn hear(&mut self, pass: u64, raw: &mut egui::RawInput) {
        for e in &raw.events {
            if let Event::PointerButton { pos, button: PointerButton::Middle, pressed: true, .. } = e {
                self.down_at = Some(*pos);
            }
        }
        let was = self.on.as_ref().map(|o| o.at);
        if self.on.as_ref().is_some_and(|o| pass > o.drawn + 3) {
            self.on = None;
        }
        if was.is_none() && self.ended_by.is_none() {
            return;
        }
        let mut last = was;
        raw.events.retain(|e| match e {
            Event::PointerMoved(p) if self.on.is_some() => {
                last = Some(*p);
                if let Some(o) = &mut self.on {
                    o.at = *p;
                }
                false
            }
            // (Down again without having come up: that was heard by nobody, and this one's a press like any other.)
            Event::PointerButton { button, pressed: true, .. } if self.on.is_none() && self.ended_by == Some(*button) => {
                self.ended_by = None;
                true
            }
            Event::PointerButton { button, pressed: true, .. } if self.on.is_some() => {
                self.on = None;
                self.ended_by = Some(*button);
                false
            }
            Event::PointerButton { button, pressed: false, .. } if self.ended_by == Some(*button) => {
                self.ended_by = None;
                false
            }
            Event::PointerButton { button: PointerButton::Middle, pressed: false, .. } => {
                if let Some(o) = &mut self.on {
                    o.held = false;
                    // (egui takes a button's place as the pointer's: that's gone again after it.)
                    o.hidden = false;
                    if o.went {
                        self.on = None;
                    }
                }
                true
            }
            Event::MouseWheel { .. } | Event::WindowFocused(false) => {
                self.on = None;
                true
            }
            Event::Key { key, pressed: true, .. } => self.on.take().is_none() || *key != Key::Escape,
            _ => true,
        });
        match (&mut self.on, last) {
            (Some(o), _) if !o.hidden => {
                o.hidden = true;
                raw.events.push(Event::PointerGone);
            }
            // (Over: it's on something again.)
            (None, Some(at)) if was.is_some() => raw.events.push(Event::PointerMoved(at)),
            _ => {}
        }
    }

    /// A list or a page that can glide, before it's shown (see [`list`]); it's as it was while it doesn't.
    pub fn scrolls(&self, area: egui::ScrollArea) -> egui::ScrollArea {
        if self.on.is_some() { area.animated(false) } else { area }
    }

    /// Where the middle button's just gone down in the list `ui` is in, if it's there and nothing's over it.
    pub fn pressed(ui: &egui::Ui) -> Option<Pos2> {
        let ctx = ui.ctx();
        ctx.input(|i| i.pointer.button_pressed(PointerButton::Middle))
            .then(|| ctx.pointer_latest_pos())?
            .filter(|q| ui.clip_rect().contains(*q) && ctx.layer_id_at(*q).is_none_or(|l| l == ui.layer_id()))
    }

    /// At the end of what's in a list that scrolls (`salt`: which one). It's on whatever's under the pointer, a picture or a channel too: nothing in
    /// Pyr's lists is pressed by that button but a link in a message, which the chat sees to.
    pub fn here(&mut self, ui: &mut egui::Ui, salt: impl std::hash::Hash) {
        // (On this page: of two lobbies side by side, `casino::split`, the one it was clicked in.)
        let (ctx, list) = (ui.ctx().clone(), Id::new(("glide", ui.ctx().viewport_id(), salt)));
        // (The window's own passes, whichever page this is.)
        let pass = ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT);
        // (Where there's nothing further down or up it doesn't begin: it only took the next click.)
        if self.on.is_none()
            && ui.min_rect().height() > ui.clip_rect().height() + 1.0
            && let Some(mark) = Glide::pressed(ui)
        {
            let from = self.down_at.unwrap_or(mark);
            self.on = Some(On { list, from, mark, at: from, hidden: false, held: true, went: false, over: 0.0, drawn: pass });
            // (A list's also dragged about by whatever button's down on it, the other way.)
            ctx.stop_dragging();
        }
        let Some(on) = self.on.as_mut().filter(|o| o.list == list) else { return };
        on.drawn = pass;
        let far = on.at.y - on.from.y;
        on.went |= on.held && far.abs() > STILL;
        // (Once a frame, however many passes it takes.)
        if ctx.current_pass_index() == 0 {
            on.over += speed(far) * ctx.input(|i| i.stable_dt).min(0.05);
        }
        let by = on.over.trunc();
        if by != 0.0 {
            on.over -= by;
            ui.scroll_with_delta_animation(vec2(0.0, -by), egui::style::ScrollAnimation::none());
        }
        ctx.set_cursor_icon(CursorIcon::AllScroll);
        mark(&ctx, on.mark, far);
        ctx.request_repaint();
    }
}

/// Where it was clicked: a disc with an arrow each way, the one it's going brighter.
fn mark(ctx: &egui::Context, c: Pos2, far: f32) {
    let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("glide-mark")));
    p.circle_filled(c + vec2(0.0, 1.5), 15.5, Color32::from_black_alpha(90));
    p.circle(c, 14.5, theme::ELEV(), Stroke::new(1.25f32, theme::LINE()));
    p.circle_filled(c, 2.25, theme::TEXT());
    for (up, going) in [(true, far < -STILL), (false, far > STILL)] {
        let s = if up { -1.0 } else { 1.0 };
        let tip = c + vec2(0.0, s * 10.0);
        let ink = if going { theme::EMBER() } else { theme::MUTED() };
        p.add(Shape::convex_polygon(vec![tip, tip + vec2(-4.0, -s * 4.5), tip + vec2(4.0, -s * 4.5)], ink, Stroke::NONE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Rect, pos2};

    /// A long list with a button on each line; what the mouse does is heard first, as in the app.
    struct Long {
        ctx: egui::Context,
        glide: Glide,
        time: f64,
        offset: f32,
        clicks: u32,
        /// How many of its lines are pointed at.
        pointed: u32,
        shown: bool,
        lines: usize,
    }

    impl Long {
        fn frame(&mut self, events: Vec<Event>) {
            self.time += 1.0 / 60.0;
            let mut raw = egui::RawInput { time: Some(self.time), screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0))), events, ..Default::default() };
            self.glide.hear(self.ctx.cumulative_pass_nr(), &mut raw);
            let ctx = self.ctx.clone();
            self.pointed = 0;
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if !self.shown {
                        return;
                    }
                    let out = list().show(ui, |ui| {
                        for i in 0..self.lines {
                            let line = ui.button(format!("line {i}")).on_hover_cursor(CursorIcon::PointingHand);
                            self.clicks += u32::from(line.clicked());
                            self.pointed += u32::from(line.hovered());
                        }
                        self.glide.here(ui, "long");
                    });
                    self.offset = out.state.offset.y;
                });
            });
        }

        fn at(&mut self, x: f32, y: f32) {
            self.frame(vec![Event::PointerMoved(pos2(x, y))]);
        }

        fn button(&mut self, button: PointerButton, pressed: bool, x: f32, y: f32) {
            self.frame(vec![Event::PointerButton { pos: pos2(x, y), button, pressed, modifiers: Default::default() }]);
        }

        fn wait(&mut self, frames: usize) -> f32 {
            let was = self.offset;
            (0..frames).for_each(|_| self.frame(vec![]));
            self.offset - was
        }
    }

    fn long() -> Long {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut l = Long { ctx, glide: Glide::default(), time: 0.0, offset: 0.0, clicks: 0, pointed: 0, shown: true, lines: 400 };
        l.wait(3);
        l
    }

    #[test]
    fn the_further_the_faster() {
        assert_eq!((speed(0.0), speed(11.0), speed(-12.0)), (0.0, 0.0, 0.0));
        assert!((20..600).all(|d| speed(d as f32) >= speed(d as f32 - 1.0) && speed(-(d as f32)) == -speed(d as f32)));
        assert!((100.0..400.0).contains(&speed(50.0)) && (1_200.0..2_000.0).contains(&speed(160.0)), "{} {}", speed(50.0), speed(160.0));
    }

    /// Clicked, it goes on by itself, down and up, till a click, which is nobody's.
    #[test]
    fn a_click_and_it_glides_till_the_next() {
        let mut l = long();
        l.at(300.0, 200.0);
        l.button(PointerButton::Middle, true, 300.0, 200.0);
        l.button(PointerButton::Middle, false, 300.0, 200.0);
        assert_eq!(l.wait(20), 0.0, "nothing moves till the pointer does");
        l.at(300.0, 300.0);
        let down = l.wait(60);
        assert!(down > 500.0, "{down}");
        l.at(300.0, 330.0);
        assert!(l.wait(60) > down, "further, faster");
        l.at(300.0, 150.0);
        assert!(l.wait(60) < -100.0, "and up");
        let (clicks, at) = (l.clicks, (20.0, 100.0));
        l.at(at.0, at.1);
        l.button(PointerButton::Primary, true, at.0, at.1);
        l.button(PointerButton::Primary, false, at.0, at.1);
        assert_eq!((l.wait(20), l.clicks), (0.0, clicks), "it ended, and the button under the pointer wasn't pressed");
        // (On a line, not between two.)
        for y in [100.0, 106.0, 112.0] {
            l.at(at.0, y);
            l.button(PointerButton::Primary, true, at.0, y);
            l.button(PointerButton::Primary, false, at.0, y);
        }
        assert!(l.clicks > clicks, "the next click's a click");
    }

    /// It begins on anything in the list, one with a hand over it too; and a click whose letting go was never heard doesn't spoil the next.
    #[test]
    fn it_begins_on_whats_under_the_pointer() {
        let mut l = long();
        for y in [100.0, 106.0, 112.0] {
            l.at(20.0, y);
            l.wait(1);
            l.button(PointerButton::Middle, true, 20.0, y);
            l.button(PointerButton::Middle, false, 20.0, y);
            l.at(20.0, y + 80.0);
            assert!(l.wait(10) > 20.0, "at {y}");
            // Ended by a click that's let go of outside the window.
            l.button(PointerButton::Primary, true, 20.0, y);
            assert_eq!(l.wait(5), 0.0);
        }
        let clicks = l.clicks;
        for y in [100.0, 106.0, 112.0] {
            l.at(20.0, y);
            l.button(PointerButton::Primary, true, 20.0, y);
            l.button(PointerButton::Primary, false, 20.0, y);
        }
        assert!(l.clicks > clicks, "the next click's a click");
        assert!(!l.ctx.input(|i| i.pointer.any_down()), "and nothing's held");
    }

    /// What goes by under the pointer isn't pointed at, however long the button was down; what's under it when it stops is.
    #[test]
    fn nothing_is_pointed_at_on_the_way() {
        let mut l = long();
        l.at(20.0, 104.0);
        l.wait(2);
        assert_eq!(l.pointed, 1);
        l.button(PointerButton::Middle, true, 20.0, 104.0);
        // (A click's a tenth of a second.)
        l.wait(6);
        l.button(PointerButton::Middle, false, 20.0, 104.0);
        for y in 0..40 {
            l.at(20.0, 120.0 + y as f32);
            assert_eq!(l.pointed, 0, "after {y}");
        }
        l.button(PointerButton::Primary, true, 20.0, 160.0);
        l.button(PointerButton::Primary, false, 20.0, 160.0);
        // (On a line, not between two.)
        let mut on = 0;
        for y in [160.0, 166.0, 172.0] {
            l.at(20.0, y);
            l.wait(1);
            on = on.max(l.pointed);
        }
        assert_eq!(on, 1);
    }

    /// In a list with no more to it than is seen there's nowhere to go: the next click's a click.
    #[test]
    fn a_short_list_stays_where_it_is() {
        let mut l = long();
        l.lines = 8;
        l.wait(3);
        l.at(20.0, 104.0);
        l.button(PointerButton::Middle, true, 20.0, 104.0);
        l.button(PointerButton::Middle, false, 20.0, 104.0);
        for y in [100.0, 106.0, 112.0] {
            l.at(20.0, y);
            l.button(PointerButton::Primary, true, 20.0, y);
            l.button(PointerButton::Primary, false, 20.0, y);
            if y == 100.0 {
                assert!(l.glide.on.is_none() && l.glide.ended_by.is_none());
            }
        }
        assert!(l.clicks >= 2, "{}", l.clicks);
    }

    /// Held against either end of its list, it turns back at once.
    #[test]
    fn it_turns_back_at_once_from_an_end() {
        let mut l = long();
        l.at(300.0, 200.0);
        l.button(PointerButton::Middle, true, 300.0, 200.0);
        l.button(PointerButton::Middle, false, 300.0, 200.0);
        for (into, back) in [(90.0, 260.0), (395.0, 140.0)] {
            l.at(300.0, into);
            l.wait(400);
            assert_eq!(l.wait(20), 0.0, "it's at the end");
            l.at(300.0, back);
            assert!(l.wait(3).abs() > 1.0, "and goes back at once, from {into} to {back}");
        }
    }

    /// Held down and moved, it's over as it's let go. The wheel, a key and the list going away end it too.
    #[test]
    fn everything_that_ends_it() {
        let begin = |l: &mut Long, held: bool| {
            l.at(300.0, 200.0);
            l.button(PointerButton::Middle, true, 300.0, 200.0);
            if !held {
                l.button(PointerButton::Middle, false, 300.0, 200.0);
            }
            l.at(300.0, 320.0);
            let by = l.wait(10);
            assert!(by > 50.0, "held {held}: {by}");
        };
        let mut l = long();
        begin(&mut l, true);
        l.button(PointerButton::Middle, false, 300.0, 320.0);
        assert_eq!(l.wait(10), 0.0, "let go");
        begin(&mut l, false);
        l.frame(vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
        assert_eq!(l.wait(10), 0.0, "Esc");
        begin(&mut l, false);
        l.frame(vec![Event::WindowFocused(false)]);
        assert_eq!(l.wait(10), 0.0, "somewhere else");
        begin(&mut l, false);
        l.shown = false;
        l.wait(6);
        l.shown = true;
        l.wait(1);
        assert_eq!(l.wait(10), 0.0, "its list went away");
    }
}
