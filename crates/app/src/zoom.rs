//! Going in on a screen share you're watching (0.16.24, Blue: "allow people to scroll in and out / zoom in
//! and out while watching a screen sharing"). The mouse wheel over it goes in and out where the pointer
//! is (what's under the pointer stays under it; a touchpad's pinch does the same), and dragging moves it
//! about. A magnifier by the pen and the full screen button does it with clicks, and says how far in it
//! is, with a way back to all of it; and a small map in the corner shows which part that is, and goes to
//! where it's clicked. The same in the call and on the whole screen: it stays as it is from one to the
//! other. For me only: nobody else's view of it changes, and what's drawn on it still lands on the spot
//! it's drawn at (see `draw`; with the pen in hand a drag draws, and the wheel's button moves it).

use eframe::egui::{self, Color32, CursorIcon, PointerButton, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextureId, Vec2, pos2, vec2};

use crate::{icons, theme};

/// As far in as it goes.
pub(crate) const MOST: f32 = 8.0;
/// The wheel's notch: this many times as big.
const NOTCH: f32 = 1.25;
/// Where its buttons stop, one after another.
const STOPS: [f32; 6] = [1.0, 2.0, 3.0, 4.0, 6.0, MOST];
/// How long it takes to get where a button sends it, in seconds.
const GLIDE: f64 = 0.18;
/// How long its buttons and its map show after it last changed, and its map after the pointer last moved.
const STAYS: f64 = 1.8;
/// Shorter than this, a tile (one in the row under the big one) shows all of it, however far in it was.
pub(crate) const LEAST: f32 = 180.0;
/// How wide its buttons are: the way in alone, and with how far in it is, the way out and back.
const LABEL: f32 = 46.0;
const RESET: f32 = 54.0;

/// How far in, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    /// How many times as big as with all of it showing.
    times: f32,
    /// Which spot of the picture is in the middle (0 to 1, across and down).
    mid: Pos2,
}

const WHOLE: View = View { times: 1.0, mid: pos2(0.5, 0.5) };

impl Default for View {
    fn default() -> Self {
        WHOLE
    }
}

/// Where the picture is, all of it, seen like this. `whole` is where it is with all of it showing in
/// `area`; gone in, it fills `area` as far as it can, never with black where there's more of it to see.
fn place(area: Rect, whole: Rect, v: View) -> Rect {
    let size = whole.size() * v.times;
    let along = |from: f32, to: f32, len: f32, mid: f32| {
        if len <= to - from { (from + to - len) / 2.0 } else { ((from + to) / 2.0 - mid * len).clamp(to - len, from) }
    };
    Rect::from_min_size(pos2(along(area.left(), area.right(), size.x, v.mid.x), along(area.top(), area.bottom(), size.y, v.mid.y)), size)
}

/// Which part of the picture at `img` a point is at.
fn part(img: Rect, at: Pos2) -> Pos2 {
    pos2((at.x - img.left()) / img.width().max(1.0), (at.y - img.top()) / img.height().max(1.0))
}

/// The view that has the picture at `img`, `times` as big as all of it (or as near to it as there's
/// picture for).
fn seen(area: Rect, whole: Rect, img: Rect, times: f32) -> View {
    let v = View { times, mid: part(img, area.center()) };
    View { mid: part(place(area, whole, v), area.center()), ..v }
}

/// `v` made `times` as big as the whole of it, with the spot at `at` staying there.
fn zoomed(area: Rect, whole: Rect, v: View, times: f32, at: Pos2) -> View {
    let times = times.clamp(1.0, MOST);
    if times == 1.0 {
        return WHOLE;
    }
    let img = place(area, whole, v);
    // (Beside the picture, on the black: its edge there.)
    let at = img.clamp(at);
    let spot = part(img, at).to_vec2();
    let size = whole.size() * times;
    seen(area, whole, Rect::from_min_size(at - spot * size, size), times)
}

fn moved(area: Rect, whole: Rect, v: View, by: Vec2) -> View {
    seen(area, whole, place(area, whole, v).translate(by), v.times)
}

/// The button's next stop in, or out.
fn stop(times: f32, further: bool) -> f32 {
    if further { STOPS.into_iter().find(|s| *s > times * 1.02).unwrap_or(MOST) } else { STOPS.into_iter().rev().find(|s| *s < times / 1.02).unwrap_or(1.0) }
}

/// What shows in `area` of a picture that's at `img`: where, and which part of it.
pub(crate) fn shown(area: Rect, img: Rect) -> (Rect, Rect) {
    let r = img.intersect(area);
    (r, Rect::from_min_max(part(img, r.min), part(img, r.max)))
}

/// Where the zoom's buttons go in `area`: ending at `right` (where the pen's and the full screen button
/// start), as high as those (`size`), `below` them the same. In a narrow one, once they're more than one
/// button, they've a row of their own above those, and above the pen's colours when they're out.
fn buttons_rect(area: Rect, right: f32, size: f32, below: f32, on: bool, pen: bool) -> Rect {
    let w = if on { size * 1.8 + LABEL + RESET } else { size };
    let bottom = area.bottom() - below;
    if on && area.width() < 520.0 {
        let bottom = if pen { crate::draw::bar_rect(area, false).top() } else { bottom - size } - 8.0;
        return Rect::from_min_max(pos2(area.right() - below - w, bottom - size), pos2(area.right() - below, bottom));
    }
    Rect::from_min_max(pos2(right - w, bottom - size), pos2(right, bottom))
}

/// Where the map goes: small, at the top left (`down` from the top), the picture's shape.
fn map_rect(area: Rect, whole: Rect, down: f32) -> Option<Rect> {
    if area.width() < 420.0 || whole.width() < 1.0 || whole.height() < 1.0 {
        return None;
    }
    let k = ((area.width() * 0.17).clamp(110.0, 260.0) / whole.width()).min(area.height() * 0.3 / whole.height());
    Some(Rect::from_min_size(area.min + vec2(12.0, down), whole.size() * k))
}

/// One share's zoom, kept while it's watched.
#[derive(Default)]
pub(crate) struct Zoom {
    view: View,
    /// On its way somewhere a button sent it: from, to, and since when.
    going: Option<(View, View, f64)>,
    /// Held by the wheel's button.
    held: bool,
    /// When it last changed, and when the pointer last moved over it.
    changed: Option<f64>,
    stirred: Option<f64>,
}

/// Where a share shows, for its zoom's buttons and map.
pub(crate) struct Place {
    pub area: Rect,
    /// Where the picture is with all of it showing.
    pub whole: Rect,
    pub picture: TextureId,
    /// The left edge of the buttons at the bottom right, how high those are, and how far up.
    pub right: f32,
    pub size: f32,
    pub below: f32,
    /// How far down the map goes.
    pub down: f32,
    /// The pointer's on it (its buttons show), and the pen's in hand.
    pub over: bool,
    pub pen: bool,
}

impl Zoom {
    /// Gone in: a drag moves it.
    pub(crate) fn on(&self) -> bool {
        self.view.times > 1.0 || self.going.is_some()
    }

    fn go(&mut self, to: View, now: f64) {
        self.going = Some((self.view, to, now));
    }

    /// To the button's next stop in or out, on the same spot; or back to all of it.
    pub(crate) fn step(&mut self, further: bool, now: f64) {
        let from = self.going.map_or(self.view, |(_, to, _)| to);
        let times = stop(from.times, further);
        self.go(if times <= 1.0 { WHOLE } else { View { times, ..from } }, now);
    }

    pub(crate) fn reset(&mut self, now: f64) {
        self.go(WHOLE, now);
    }

    /// What the wheel, a pinch or a drag did to it, and where the picture is now, all of it (past `area`'s
    /// edges, gone in). `tile`: what's under everything on it. `whole`: where the picture is with all of it
    /// showing. `over`: the pointer's on it. `pen`: a drag draws on it.
    pub(crate) fn turn(&mut self, ui: &egui::Ui, tile: &Response, area: Rect, whole: Rect, over: bool, pen: bool) -> Rect {
        let was = self.view;
        let mut v = was;
        let now = ui.input(|i| i.time);
        if let Some((from, to, since)) = self.going {
            let t = ((now - since) / GLIDE).clamp(0.0, 1.0) as f32;
            if t < 1.0 {
                let eased = 1.0 - (1.0 - t).powi(3);
                let img = place(area, whole, from).lerp_towards(&place(area, whole, to), eased);
                v = seen(area, whole, img, img.width() / whole.width().max(1.0));
                ui.ctx().request_repaint();
            } else {
                v = to;
                self.going = None;
            }
        }
        let notch = ui.ctx().options(|o| o.input_options.line_scroll_speed).max(1.0);
        if over {
            // (egui eases a notch in over a few frames, so this glides by itself.)
            let (scroll, pinch, at) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.latest_pos()));
            let by = NOTCH.powf(scroll.y / notch) * pinch;
            if let Some(at) = at.filter(|_| by != 1.0) {
                // (On the way out, the last hair of it goes too.)
                let times = if by < 1.0 && v.times * by < 1.02 { 1.0 } else { v.times * by };
                v = zoomed(area, whole, v, times, at);
                self.going = None;
            }
            // (A wheel that tilts, two fingers sideways, or Shift with the wheel.)
            if scroll.x != 0.0 && v.times > 1.0 {
                v = moved(area, whole, v, vec2(scroll.x, 0.0));
            }
            if scroll != Vec2::ZERO {
                ui.input_mut(|i| (i.smooth_scroll_delta, i.raw_scroll_delta) = (Vec2::ZERO, Vec2::ZERO));
            }
        }
        let on = v.times > 1.0;
        let (delta, pressed, down) = ui.input(|i| (i.pointer.delta(), i.pointer.button_pressed(PointerButton::Middle), i.pointer.button_down(PointerButton::Middle)));
        self.held = down && on && (self.held || (pressed && over));
        let dragged = on && !pen && tile.dragged_by(PointerButton::Primary);
        let by = if self.held {
            delta
        } else if dragged && tile.drag_started() {
            // (What it was taken by comes along: it's a drag only once the pointer's gone a little way.)
            ui.input(|i| i.pointer.press_origin().zip(i.pointer.latest_pos())).map_or(delta, |(from, to)| to - from)
        } else if dragged {
            delta
        } else {
            Vec2::ZERO
        };
        if by != Vec2::ZERO {
            v = moved(area, whole, v, by);
            self.going = None;
        }
        if self.held || dragged {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if on && !pen && tile.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if over && delta != Vec2::ZERO {
            self.stirred = Some(now);
        }
        if v != was {
            self.changed = Some(now);
        }
        self.view = v;
        place(area, whole, v)
    }

    /// Its buttons and its map, over the picture.
    pub(crate) fn controls(&mut self, ui: &mut egui::Ui, id: egui::Id, at: Place) {
        let now = ui.input(|i| i.time);
        let since = |t: Option<f64>| t.map_or(f64::INFINITY, |t| now - t);
        let on = self.on();
        let fresh = since(self.changed) < STAYS;
        // (The map's out of the way of the pen, unless it's just moved.)
        let map = on && (fresh || (at.over && !at.pen && since(self.stirred) < STAYS));
        for left in [STAYS - since(self.changed), STAYS - since(self.stirred)] {
            if on && left > 0.0 {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left + 0.02));
            }
        }
        let a = ui.ctx().animate_bool_with_time(id.with("map-shows"), map, 0.15);
        if let Some(r) = map_rect(at.area, at.whole, at.down).filter(|_| a > 0.0) {
            self.map(ui, id.with("map"), r, a, map && !at.pen, &at, now);
        }
        if at.over || (on && fresh) {
            self.buttons(ui, id, &at, on, now);
        }
    }

    fn buttons(&mut self, ui: &mut egui::Ui, id: egui::Id, at: &Place, on: bool, now: f64) {
        let r = buttons_rect(at.area, at.right, at.size, at.below, on, at.pen);
        let p = ui.painter().clone();
        if !on {
            let b = ui.interact(r, id.with("in"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            p.rect_filled(r, crate::theme::r(6), Color32::from_black_alpha(if b.hovered() { 210 } else { 150 }));
            icons::zoom_in(&p, r.shrink(at.size * 0.22), theme::TEXT());
            if b.on_hover_text("Zoom in\nThe mouse wheel does it too, where you point. Drag to move around.").clicked() {
                self.step(true, now);
            }
            return;
        }
        // (The whole of it takes the pointer: a click between its buttons isn't one on the picture.)
        ui.interact(r, id.with("bar"), Sense::click_and_drag());
        p.rect_filled(r, crate::theme::r(6), Color32::from_black_alpha(170));
        let times = self.going.map_or(self.view.times, |(_, to, _)| to.times);
        let w = at.size * 0.9;
        let out = Rect::from_min_size(r.min, vec2(w, at.size));
        let label = Rect::from_min_size(out.right_top(), vec2(LABEL, at.size));
        let further = Rect::from_min_size(label.right_top(), vec2(w, at.size));
        let reset = Rect::from_min_max(further.right_top(), r.max);
        let click = |ui: &mut egui::Ui, b: Rect, name: &str, able: bool, tip: &str| {
            let resp = ui.interact(b, id.with(name), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            if able && resp.hovered() {
                p.rect_filled(b.shrink(3.0), crate::theme::r(5), Color32::from_white_alpha(30));
            }
            resp.on_hover_text(tip).clicked() && able
        };
        if click(ui, out, "out", true, "Zoom out") {
            self.step(false, now);
        }
        let more = times < MOST;
        if click(ui, further, "further", more, if more { "Zoom in" } else { "This is as far in as it goes" }) {
            self.step(true, now);
        }
        if click(ui, reset, "reset", true, "Show all of their screen again") {
            self.reset(now);
        }
        let stroke = |c: Color32| Stroke::new(2.0f32, c);
        let half = at.size * 0.15;
        p.line_segment([out.center() - vec2(half, 0.0), out.center() + vec2(half, 0.0)], stroke(theme::TEXT()));
        let c = if more { theme::TEXT() } else { theme::DIM() };
        p.line_segment([further.center() - vec2(half, 0.0), further.center() + vec2(half, 0.0)], stroke(c));
        p.line_segment([further.center() - vec2(0.0, half), further.center() + vec2(0.0, half)], stroke(c));
        p.text(label.center(), egui::Align2::CENTER_CENTER, format!("{times:.1}×"), theme::bold_font(13.0), theme::EMBER2());
        p.line_segment([reset.left_top() + vec2(0.0, 8.0), reset.left_bottom() - vec2(0.0, 8.0)], Stroke::new(1.0f32, Color32::from_white_alpha(40)));
        p.text(reset.center(), egui::Align2::CENTER_CENTER, "Reset", theme::font(13.0), theme::TEXT());
    }

    /// All of the picture, small, with what shows of it marked: pressed (`live`), it goes there.
    #[allow(clippy::too_many_arguments)]
    fn map(&mut self, ui: &mut egui::Ui, id: egui::Id, r: Rect, a: f32, live: bool, at: &Place, now: f64) {
        if live {
            let resp = ui.interact(r, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
            if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down())) {
                let v = View { mid: part(r, r.clamp(p)), ..self.view };
                self.view = moved(at.area, at.whole, v, Vec2::ZERO);
                (self.going, self.changed, self.stirred) = (None, Some(now), Some(now));
                ui.ctx().request_repaint();
            }
        }
        let p = ui.painter();
        let black = |n: f32| Color32::from_black_alpha((n * a) as u8);
        p.rect_filled(r.expand(4.0), crate::theme::r(7), black(200.0));
        p.image(at.picture, r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(a));
        let (_, uv) = shown(at.area, place(at.area, at.whole, self.view));
        let on = Rect::from_min_max(r.min + uv.min.to_vec2() * r.size(), r.min + uv.max.to_vec2() * r.size());
        // What isn't showing, darker.
        for dark in [
            Rect::from_min_max(r.min, pos2(r.right(), on.top())),
            Rect::from_min_max(pos2(r.left(), on.bottom()), r.max),
            Rect::from_min_max(pos2(r.left(), on.top()), on.left_bottom()),
            Rect::from_min_max(on.right_top(), pos2(r.right(), on.bottom())),
        ] {
            if dark.is_positive() {
                p.rect_filled(dark, 0, black(150.0));
            }
        }
        p.rect_stroke(on, 2, Stroke::new(2.0f32, theme::EMBER2().gamma_multiply(a)), StrokeKind::Outside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(w, h))
    }

    /// Where a picture shaped `ratio` is with all of it showing in `area`.
    fn fitted(area: Rect, ratio: f32) -> Rect {
        let w = area.width().min(area.height() * ratio);
        Rect::from_center_size(area.center(), vec2(w, w / ratio))
    }

    /// Tiles of every shape, with pictures of every shape on them.
    fn places() -> Vec<(Rect, Rect)> {
        let areas = [at(16.0, 60.0, 960.0, 540.0), at(300.0, 10.0, 700.0, 640.0), at(0.0, 0.0, 2560.0, 1080.0), at(40.0, 40.0, 420.0, 236.0)];
        areas.into_iter().flat_map(|a| [16.0 / 9.0, 21.0 / 9.0, 4.0 / 3.0, 9.0 / 16.0].map(|k| (a, fitted(a, k)))).collect()
    }

    /// The way in keeps what's under the pointer under it, wherever the picture's past the edges both
    /// before and after (short of them it's in the middle), and black never shows where there's picture.
    #[test]
    fn whats_under_the_pointer_stays_under_it() {
        for (area, whole) in places() {
            for (x, y) in [(0.5, 0.5), (0.1, 0.2), (0.93, 0.07), (0.0, 1.0), (0.7, 0.66)] {
                let pointer = area.min + vec2(area.width() * x, area.height() * y);
                let mut v = WHOLE;
                while v.times < MOST {
                    let before = place(area, whole, v);
                    let next = zoomed(area, whole, v, v.times * 1.07, pointer);
                    let after = place(area, whole, next);
                    assert!(next.times > v.times && next.times <= MOST, "{v:?} to {next:?}");
                    let (a, b) = (part(before, before.clamp(pointer)), part(after, before.clamp(pointer)));
                    for (i, (len, room)) in [(before.width(), area.width()), (before.height(), area.height())].into_iter().enumerate() {
                        let (a, b) = (a.to_vec2()[i], b.to_vec2()[i]);
                        assert!(len < room - 0.01 || (a - b).abs() < 2e-3, "{area:?} {pointer:?}: {a} became {b} at {:.2}", next.times);
                    }
                    for (from, to, lo, hi) in [(after.left(), after.right(), area.left(), area.right()), (after.top(), after.bottom(), area.top(), area.bottom())] {
                        let fills = from <= lo + 0.05 && to >= hi - 0.05;
                        let middle = to - from <= hi - lo + 0.05 && ((from + to) - (lo + hi)).abs() < 0.1;
                        assert!(fills || middle, "{from}..{to} in {lo}..{hi} at {:.2}", next.times);
                    }
                    v = next;
                }
                // And out again, by the same pointer or another: all of it, in the middle.
                for out in [pointer, area.center()] {
                    let mut v = v;
                    for _ in 0..40 {
                        v = zoomed(area, whole, v, v.times / 1.07, out);
                    }
                    assert_eq!(v, WHOLE);
                    let r = place(area, whole, v);
                    assert!((r.min - whole.min).length() < 0.01 && (r.max - whole.max).length() < 0.01, "{r:?} for {whole:?}");
                }
            }
        }
    }

    /// Dragged, it goes with the pointer as far as its edge, and comes straight back from there (what's
    /// dragged past the edge isn't owed first).
    #[test]
    fn it_moves_with_the_pointer_and_stops_at_its_edge() {
        let (area, whole) = (at(16.0, 60.0, 960.0, 540.0), at(16.0, 60.0, 960.0, 540.0));
        let v = zoomed(area, whole, WHOLE, 3.0, area.center());
        let was = place(area, whole, v);
        let r = place(area, whole, moved(area, whole, v, vec2(40.0, -25.0)));
        assert!((r.min - was.min - vec2(40.0, -25.0)).length() < 0.01, "{was:?} to {r:?}");
        let edge = moved(area, whole, v, vec2(5000.0, 5000.0));
        let r = place(area, whole, edge);
        assert!((r.min - area.min).length() < 0.01, "its top left corner, no further: {r:?}");
        let back = place(area, whole, moved(area, whole, edge, vec2(-10.0, -10.0)));
        assert!((back.min - (area.min - vec2(10.0, 10.0))).length() < 0.01, "{back:?}");
        // All of it showing, there's nowhere to go.
        assert_eq!(moved(area, whole, WHOLE, vec2(50.0, 50.0)), WHOLE);
    }

    #[test]
    fn its_buttons_stop_at_round_numbers() {
        assert_eq!((stop(1.0, true), stop(2.0, true), stop(2.4, true), stop(MOST, true)), (2.0, 3.0, 3.0, MOST));
        assert_eq!((stop(MOST, false), stop(3.0, false), stop(2.4, false), stop(1.3, false), stop(1.0, false)), (6.0, 2.0, 2.0, 1.0, 1.0));
        assert_eq!((stop(1.99, true), stop(2.01, false)), (3.0, 1.0), "as good as there already");
    }

    /// Its buttons and its map fit on every tile they show on, clear of the name, the pen's colours, the
    /// buttons beside them, and what's written at the top right.
    #[test]
    fn its_buttons_and_map_are_clear_of_the_rest() {
        for (w, h) in [(330.0, 186.0), (420.0, 236.0), (519.0, 292.0), (520.0, 292.0), (640.0, 360.0), (869.0, 489.0), (870.0, 489.0), (936.0, 526.0), (1500.0, 800.0), (900.0, 506.0), (980.0, 551.0), (2560.0, 1440.0)] {
            for full in [false, true] {
                if full && w < 900.0 {
                    continue;
                }
                let area = at(20.0, 20.0, w, h);
                let (size, below, right, down) = if full { (42.0, 16.0, area.right() - 116.0, 62.0) } else { (34.0, 10.0, area.right() - 90.0, 12.0) };
                let others = Rect::from_min_max(pos2(right + 6.0, area.bottom() - below - size), pos2(area.right() - below, area.bottom() - below));
                let name = Rect::from_min_size(area.left_bottom() + vec2(10.0, -34.0), vec2(170.0, 24.0));
                let words = Rect::from_min_size(area.right_top() + vec2(-250.0, 10.0), vec2(240.0, 22.0));
                for (on, pen) in [(false, false), (false, true), (true, false), (true, true)] {
                    let b = buttons_rect(area, right, size, below, on, pen);
                    let what = format!("{w}x{h}, full {full}, on {on}, pen {pen}: {b:?}");
                    assert!(area.contains_rect(b), "{what}");
                    assert!(!b.intersects(others) && !b.intersects(words), "{what}");
                    assert!(full || !b.intersects(name), "{what}: on the name");
                    if pen {
                        let bar = crate::draw::bar_rect(area, full);
                        assert!(!b.intersects(bar), "{what}: on the pen's {bar:?}");
                    }
                    if let Some(m) = map_rect(area, fitted(area, 16.0 / 9.0), down) {
                        assert!(area.contains_rect(m) && !m.intersects(b) && !m.intersects(name) && !m.intersects(words), "{what}: the map's at {m:?}");
                    }
                }
            }
        }
    }

    /// By hand, as in the window: the wheel in and out, a drag, the wheel's button with the pen in hand,
    /// its buttons, and its map.
    #[test]
    fn the_wheel_the_mouse_and_its_buttons_work_it() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let area = at(100.0, 50.0, 960.0, 540.0);
        let mut z = Zoom::default();
        let mut time = 1.0;
        let mut run = |z: &mut Zoom, pen: bool, events: Vec<egui::Event>| {
            // (A wheel's notch comes in over some frames, and a button's click glides.)
            let mut img = Rect::NOTHING;
            for events in std::iter::once(events).chain(std::iter::repeat_with(Vec::new)).take(40) {
                time += 1.0 / 60.0;
                let input = egui::RawInput { screen_rect: Some(at(0.0, 0.0, 1200.0, 700.0)), time: Some(time), events, ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let tile = ui.allocate_rect(area, if z.on() { Sense::click_and_drag() } else { Sense::click() });
                        let over = ui.rect_contains_pointer(area);
                        img = z.turn(ui, &tile, area, area, over, pen);
                        let place = Place { area, whole: area, picture: TextureId::default(), right: area.right() - 90.0, size: 34.0, below: 10.0, down: 12.0, over, pen };
                        z.controls(ui, egui::Id::new("t"), place);
                    });
                });
            }
            img
        };
        let go = |p: Pos2| egui::Event::PointerMoved(p);
        let press = |pos: Pos2, button: PointerButton, pressed: bool| egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
        let wheel = |n: f32| egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, n), modifiers: Default::default() };
        let spot = pos2(400.0, 200.0);
        run(&mut z, false, vec![go(spot)]);
        assert!(!z.on());
        // Four notches in: 1.25 to the fourth, and the spot's still under the pointer.
        let was = part(area, spot);
        let mut img = area;
        for _ in 0..4 {
            img = run(&mut z, false, vec![wheel(1.0)]);
        }
        assert!((z.view.times - NOTCH.powi(4)).abs() < 0.02, "{:?}", z.view);
        assert!((part(img, spot) - was).length() < 2e-3, "{:?} was {was:?}", part(img, spot));
        // The left button drags it, by where it was taken.
        run(&mut z, false, vec![press(spot, PointerButton::Primary, true)]);
        let to = run(&mut z, false, vec![go(spot + vec2(-60.0, -30.0))]);
        assert!((to.min - img.min - vec2(-60.0, -30.0)).length() < 0.5, "{img:?} to {to:?}");
        run(&mut z, false, vec![press(spot + vec2(-60.0, -30.0), PointerButton::Primary, false)]);
        // With the pen in hand that draws, and moves nothing; the wheel's button does.
        let was = run(&mut z, true, vec![go(spot)]);
        run(&mut z, true, vec![press(spot, PointerButton::Primary, true)]);
        assert_eq!(run(&mut z, true, vec![go(spot + vec2(50.0, 20.0))]), was);
        run(&mut z, true, vec![press(spot + vec2(50.0, 20.0), PointerButton::Primary, false)]);
        run(&mut z, true, vec![press(spot + vec2(50.0, 20.0), PointerButton::Middle, true)]);
        let to = run(&mut z, true, vec![go(spot)]);
        assert!((to.min - was.min - vec2(-50.0, -20.0)).length() < 0.5, "{was:?} to {to:?}");
        run(&mut z, true, vec![press(spot, PointerButton::Middle, false)]);
        // Its buttons: in to the next stop, then back to all of it.
        let click = |z: &mut Zoom, run: &mut dyn FnMut(&mut Zoom, bool, Vec<egui::Event>) -> Rect, p: Pos2| {
            run(z, false, vec![go(p)]);
            run(z, false, vec![press(p, PointerButton::Primary, true)]);
            run(z, false, vec![press(p, PointerButton::Primary, false)])
        };
        let bar = buttons_rect(area, area.right() - 90.0, 34.0, 10.0, true, false);
        click(&mut z, &mut run, pos2(bar.left() + 34.0 * 0.9 + LABEL + 15.0, bar.center().y));
        assert_eq!(z.view.times, 3.0, "from 2.4 times to 3");
        click(&mut z, &mut run, pos2(bar.left() + 15.0, bar.center().y));
        assert_eq!(z.view.times, 2.0);
        // The map, clicked near its far corner: that's the corner it shows.
        let map = map_rect(area, area, 12.0).unwrap();
        let r = click(&mut z, &mut run, map.max - vec2(2.0, 2.0));
        assert!((r.max - area.max).length() < 0.5, "{r:?}");
        let r = click(&mut z, &mut run, pos2(bar.right() - 20.0, bar.center().y));
        assert!(!z.on() && r == area, "Reset: {:?}", z.view);
        // The magnifier alone, then the wheel all the way out.
        let one = buttons_rect(area, area.right() - 90.0, 34.0, 10.0, false, false);
        click(&mut z, &mut run, one.center());
        assert_eq!(z.view.times, 2.0);
        run(&mut z, false, vec![go(spot)]);
        for _ in 0..5 {
            run(&mut z, false, vec![wheel(-1.0)]);
        }
        assert!(!z.on(), "{:?}", z.view);
        // The wheel somewhere else does nothing to it.
        run(&mut z, false, vec![go(pos2(50.0, 20.0))]);
        run(&mut z, false, vec![wheel(1.0)]);
        assert!(!z.on());
    }
}
