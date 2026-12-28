//! What a share that's out in a window of its own looks like (popped.rs): the picture and nothing else, till the pointer's on it. Then it
//! darkens a little along the top and the bottom, and there's whose it is and how it's going, its sound, and four buttons: kept over the other
//! windows, back into Pyr, all of the screen, and not watched any more. A moment after the pointer's come to rest they're gone again.
//!
//! It's taken by the picture to move it and by its edges to make it bigger or smaller: a corner lights up as the pointer comes to it. And
//! where the magnet pulls at it (magnet.rs), that side glows.

use eframe::egui::{self, Align2, Color32, CursorIcon, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

use super::hands::{self, Light, Who};
use super::magnet::{Grip, Side};
use crate::{icons, theme};

/// Its buttons: how big, how far apart, and how far from its edges.
const BUTTON: f32 = 30.0;
const GAP: f32 = 4.0;
const EDGE: f32 = 8.0;
/// The plates its words and buttons lie on, so they're read on any picture: how dark (of 255), and how far in their ends are from what's on them.
const PLATE: u8 = 150;
const IN: f32 = 7.0;
/// How dark it gets along the top and the bottom itself.
const DARK: f32 = 110.0;
/// How near its edge it's taken by that, and how far along the edges its corners go.
pub(super) const GRIP: f32 = 7.0;
pub(super) const CORNER: f32 = 18.0;
/// How long its buttons stay once the pointer's stopped (seconds), and how fast they come and go.
const STAYS: f32 = 2.4;
const COMES: f32 = 0.12;
const GOES: f32 = 0.22;
/// As loud as someone's sound goes.
const LOUDEST: f32 = 2.0;

/// What there is to say on it.
pub(super) struct Says<'a> {
    pub name: &'a str,
    /// Its size and pictures a second, whether something holds it back, and the rest of it for whoever points at it.
    pub going: Option<(String, bool, String)>,
    pub viewers: &'a [String],
    /// How loud its sound is for me (`None`: it hasn't any).
    pub sound: Option<f32>,
    /// Kept over the other windows (`None`: that can't be asked for here).
    pub on_top: Option<bool>,
    pub full: bool,
    /// Its pen's there.
    pub pens: bool,
    /// It's moved by its name: a drag on the picture does something else just now.
    pub by_name: bool,
}

/// What its name is called where it's taken by that (after the `ui` it's all in).
pub(super) const BY_NAME: &str = "popped-name";

/// What its buttons were clicked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Did {
    OnTop(bool),
    Back,
    Full,
    Stop,
    /// How loud its sound is now, and whether that's what it stays.
    Volume(f32, bool),
}

/// Where everything goes.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Places {
    /// LIVE, in a word or (where there's little room) a dot.
    pub live: Rect,
    pub word: bool,
    /// Whose it is; and how it's going, after that.
    pub name: Rect,
    /// Kept on top, back into Pyr, all of the screen, stop.
    pub buttons: [Rect; 4],
    pub speaker: Rect,
    pub slider: Rect,
    /// Who else is watching.
    pub eye: Option<Rect>,
    pub pen: Rect,
    /// Where the zoom's buttons end.
    pub zoom: f32,
}

pub(super) fn places(area: Rect, sound: bool, pens: bool) -> Places {
    let button = |i: usize| {
        let right = area.right() - EDGE - (BUTTON + GAP) * i as f32;
        Rect::from_min_max(pos2(right - BUTTON, area.top() + EDGE), pos2(right, area.top() + EDGE + BUTTON))
    };
    let buttons = [button(3), button(2), button(1), button(0)];
    let mid = area.top() + EDGE + BUTTON / 2.0;
    let word = area.width() >= 300.0;
    let size = if word { vec2(38.0, 19.0) } else { Vec2::splat(9.0) };
    let live = Rect::from_center_size(pos2(area.left() + EDGE + IN + size.x / 2.0, mid), size);
    let name = Rect::from_min_max(pos2(live.right() + 8.0, area.top() + EDGE), pos2(buttons[0].left() - GAP - IN, area.top() + EDGE + BUTTON));
    let low = area.bottom() - EDGE - BUTTON;
    let speaker = Rect::from_min_size(pos2(area.left() + EDGE, low), Vec2::splat(BUTTON));
    let slider = Rect::from_min_size(pos2(speaker.right() + 7.0, low), vec2((area.width() * 0.2).clamp(52.0, 110.0), BUTTON));
    let pen = Rect::from_min_size(pos2(area.right() - EDGE - BUTTON, low), Vec2::splat(BUTTON));
    let zoom = if pens { pen.left() - GAP } else { pen.right() };
    let left = if sound { slider.right() + 1.0 + GAP } else { area.left() + EDGE };
    let eye = Rect::from_min_size(pos2(left, low), vec2(50.0, BUTTON));
    let eye = (eye.right() <= zoom - BUTTON - GAP).then_some(eye);
    Places { live, word, name, buttons, speaker, slider, eye, pen, zoom }
}

/// What it was doing, from one frame to the next.
#[derive(Default)]
pub(super) struct Look {
    /// The hand has the window: what's let go of after isn't a click.
    pub taken: bool,
    /// Where the picture was pressed: the hand takes it once it's gone a little way from there.
    pub press: Option<Pos2>,
    /// By which edge it's being made bigger or smaller.
    pub pulled: Option<Grip>,
    /// When it was last moved or pulled at.
    pub moved: Option<f64>,
    /// How loud its sound is while the slider's in the hand, and how loud it was before it was turned off.
    turning: Option<f32>,
    before: Option<f32>,
    /// Which way it was last taken hold of, for its light as it goes out.
    grip: Option<Grip>,
}

/// Whether its buttons are to show: the pointer's on it and hasn't rested for long, or has something in hand.
fn stirs(over: bool, rested: f32, holds: bool) -> bool {
    holds || (over && rested < STAYS)
}

impl Look {
    /// How much of its buttons shows now, 0 to 1. `pen`: that's in hand. `busy`: the window's being moved about.
    pub fn shows(&mut self, ctx: &egui::Context, pen: bool, busy: bool) -> f32 {
        let (over, rested) = ctx.input(|i| (i.pointer.has_pointer(), i.pointer.time_since_last_movement()));
        let holds = self.turning.is_some() || (over && pen) || egui::Popup::is_any_open(ctx);
        let on = stirs(over, rested, holds) && !busy;
        if on && !holds {
            ctx.request_repaint_after(std::time::Duration::from_secs_f32((STAYS - rested).max(0.0) + 0.02));
        }
        // (Every window's things go by one set of names in there.)
        ctx.animate_bool_with_time(egui::Id::new(("popped-shows", ctx.viewport_id())), on, if on { COMES } else { GOES })
    }

    /// A little darker along the top and the bottom, for what lies there to stand out from the picture. (Under the drawings on it, and the pen's tools.)
    pub fn shades(&self, ui: &egui::Ui, area: Rect, a: f32) {
        if a > 0.0 {
            // (Each no more than half of it, in a small one.)
            let high = 62.0f32.min(area.height() * 0.5);
            shade(ui.painter(), Rect::from_min_max(area.min, pos2(area.right(), area.top() + high)), DARK * a, 0.0);
            shade(ui.painter(), Rect::from_min_max(pos2(area.left(), area.bottom() - high), area.max), 0.0, DARK * a);
        }
    }

    /// Over the picture: whose it is, how it's going and its buttons, `a` of the way there.
    pub fn over(&mut self, ui: &mut egui::Ui, area: Rect, says: &Says, a: f32) -> Option<Did> {
        let mut did = None;
        if a <= 0.0 && self.turning.is_none() {
            return None;
        }
        let p = ui.painter().clone();
        let at = places(area, says.sound.is_some(), says.pens);
        if says.by_name {
            ui.interact(at.live.union(at.name), ui.id().with(BY_NAME), Sense::drag()).on_hover_cursor(CursorIcon::Grab);
        }
        self.said(ui, &p, &at, says, a);
        let [top, back, full, stop] = at.buttons;
        if let Some(on) = says.on_top.filter(|_| !says.full) {
            let c = if on { theme::EMBER2() } else { Color32::WHITE };
            let tip = if on { "Always on top. Click to turn that off" } else { "Keep on top" };
            if click(ui, top, "on-top", tip, a, On::Itself, |p, r| icons::pin(p, r, c.gamma_multiply(a), on)) {
                did = Some(Did::OnTop(!on));
            }
        }
        if click(ui, back, "back", "Back into Pyr", a, On::Itself, |p, r| icons::pop_in(p, r, Color32::WHITE.gamma_multiply(a))) {
            did = Some(Did::Back);
        }
        let tip = if says.full { "Out of full screen (Esc)" } else { "Full screen (double-click)" };
        if click(ui, full, "full", tip, a, On::Itself, |p, r| icons::fullscreen(p, r, Color32::WHITE.gamma_multiply(a), says.full)) {
            did = Some(Did::Full);
        }
        if click(ui, stop, "stop", "Stop watching", a, On::Red, |p, r| icons::close(p, r, Color32::WHITE.gamma_multiply(a))) {
            did = Some(Did::Stop);
        }
        if let Some(volume) = says.sound {
            did = self.sound(ui, &p, &at, volume, a).or(did);
        }
        if let Some(r) = at.eye.filter(|_| !says.viewers.is_empty()) {
            let c = Color32::WHITE.gamma_multiply(0.9 * a);
            let n = p.layout_no_wrap(says.viewers.len().to_string(), theme::bold_font(12.5), c);
            plate(&p, Rect::from_min_max(r.min, pos2(r.left() + 27.0 + n.size().x + IN, r.bottom())), a);
            icons::eye(&p, Rect::from_center_size(pos2(r.left() + 14.5, r.center().y), vec2(17.0, 15.0)), c);
            p.galley(pos2(r.left() + 27.0, r.center().y - n.size().y / 2.0 + 0.5), n, c);
            ui.interact(r, ui.id().with("viewers"), Sense::hover()).on_hover_text(format!("Watching:\n{}", says.viewers.join("\n")));
        }
        did
    }

    /// Whose it is, and how it's going.
    fn said(&self, ui: &mut egui::Ui, p: &Painter, at: &Places, says: &Says, a: f32) {
        let white = Color32::WHITE.gamma_multiply(a);
        // (Its plate goes under all of it, as long as that comes to be.)
        let under = p.add(Shape::Noop);
        let lies = |to: f32| p.set(under, plated(Rect::from_min_max(pos2(at.live.left() - IN, at.name.top()), pos2(to + IN, at.name.bottom())), a));
        if at.word {
            p.rect_filled(at.live, theme::r(5), theme::LIVE().gamma_multiply(a));
            p.text(at.live.center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, "LIVE", theme::bold_font(11.0), white);
        } else {
            p.circle_filled(at.live.center(), 4.5, theme::LIVE().gamma_multiply(a));
        }
        let mid = at.name.center().y;
        let whole = format!("{}'s screen", says.name);
        let font = theme::bold_font(14.0);
        let fits = p.layout_no_wrap(whole.clone(), font.clone(), white).size().x <= at.name.width();
        let named = crate::emoji::paint_text(p, pos2(at.name.left(), mid), Align2::LEFT_CENTER, if fits { &whole } else { says.name }, font, white, Some(at.name.width()));
        lies(named.right());
        let Some((label, held, more)) = &says.going else { return };
        let c = if *held { theme::EMBER2() } else { Color32::from_white_alpha(190) };
        let g = p.layout_no_wrap(label.clone(), theme::font(12.0), c.gamma_multiply(a));
        let r = Rect::from_min_size(pos2(named.right() + 10.0, mid - g.size().y / 2.0), g.size());
        if fits && r.right() <= at.name.right() {
            lies(r.right());
            p.galley(r.min, g, c);
            // (Its tip's six lines long: there has to be room for them.)
            if ui.max_rect().width() >= 420.0 && ui.max_rect().height() >= 220.0 {
                ui.interact(r.expand(4.0), ui.id().with("going"), Sense::hover()).on_hover_text(more);
            }
        }
    }

    /// Its sound: the speaker turns it off and on, and the slider beside it has it louder or softer.
    fn sound(&mut self, ui: &mut egui::Ui, p: &Painter, at: &Places, volume: f32, a: f32) -> Option<Did> {
        let mut did = None;
        let now = self.turning.unwrap_or(volume);
        let off = now <= 0.001;
        let tip = if off { "Turn its sound on" } else { "Turn its sound off, for you" };
        plate(p, Rect::from_min_max(at.speaker.min, pos2(at.slider.right() + 1.0, at.speaker.bottom())), a);
        let icon = |p: &Painter, r: Rect| if off { icons::speaker_off(p, r, theme::LIVE().gamma_multiply(a)) } else { icons::speaker(p, r, Color32::WHITE.gamma_multiply(a)) };
        if click(ui, at.speaker, "speaker", tip, a, On::Plate, icon) {
            let to = if off { self.before.take().unwrap_or(1.0) } else { 0.0 };
            if !off {
                self.before = Some(now);
            }
            did = Some(Did::Volume(to, true));
        }
        let r = at.slider;
        let line = Rect::from_center_size(r.center(), vec2(r.width() - 12.0, 4.0));
        let resp = ui.interact(r, ui.id().with("loud"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        let held = resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
        if let Some(to) = resp.interact_pointer_pos().filter(|_| held) {
            let to = loud(((to.x - line.left()) / line.width()).clamp(0.0, 1.0) * LOUDEST);
            if self.turning != Some(to) {
                did = Some(Did::Volume(to, false));
            }
            self.turning = Some(to);
        } else if let Some(to) = self.turning.take() {
            did = Some(Did::Volume(to, true));
        }
        let k = (now / LOUDEST).clamp(0.0, 1.0);
        let x = line.left() + line.width() * k;
        p.rect_filled(line, 2.0, Color32::from_white_alpha(70).gamma_multiply(a));
        p.rect_filled(Rect::from_min_max(line.min, pos2(x, line.max.y)), 2.0, theme::EMBER2().gamma_multiply(a));
        // (As it is by itself: a notch in the middle.)
        p.rect_filled(Rect::from_center_size(line.center(), vec2(2.0, 9.0)), 1.0, Color32::from_white_alpha(if k > 0.5 { 210 } else { 110 }).gamma_multiply(a));
        let big = ui.ctx().animate_bool_with_time(resp.id.with("big"), resp.hovered() || held, 0.1);
        p.circle_filled(pos2(x, line.center().y), 5.5 + 1.5 * big, Color32::WHITE.gamma_multiply(a));
        if held {
            let g = p.layout_no_wrap(format!("{:.0}%", now * 100.0), theme::bold_font(12.0), Color32::WHITE);
            let b = Rect::from_center_size(pos2(x.max(r.left() + 14.0), r.top() - 9.0), g.size() + vec2(14.0, 7.0));
            p.rect_filled(b, theme::r(6), Color32::from_black_alpha(215));
            p.galley(b.center() - g.size() / 2.0, g, Color32::WHITE);
        }
        did
    }

    /// The edge it can be pulled by, lit: a corner's round it, a side's in the middle of that.
    pub fn handle(&mut self, ui: &egui::Ui, area: Rect, grip: Option<Grip>) {
        let a = ui.ctx().animate_bool_with_time(ui.id().with("grip"), grip.is_some(), 0.12);
        self.grip = grip.or(self.grip.filter(|_| a > 0.0));
        let Some(g) = self.grip.filter(|_| a > 0.0) else { return };
        let p = ui.painter();
        let line = |w: f32, c: Color32| Stroke::new(w, c.gamma_multiply(a));
        let shapes = handle(area, g);
        for (w, c) in [(SHADE, Color32::from_black_alpha(120)), (SHADE / 2.0, theme::EMBER2())] {
            p.add(Shape::line(shapes.clone(), line(w, c)));
        }
    }
}

/// A volume that's nearly as it is by itself is just that.
fn loud(v: f32) -> f32 {
    if (v - 1.0).abs() < 0.04 { 1.0 } else { (v * 100.0).round() / 100.0 }
}

/// How wide the dark is round the line below.
const SHADE: f32 = 5.0;

/// The line that shows which edge it's pulled by: close along that (its buttons are right behind), and round a corner as Windows rounds that.
fn handle(area: Rect, g: Grip) -> Vec<Pos2> {
    let r = area.shrink(3.0);
    let (round, long) = (5.0, 24.0);
    let x = |by: f32| if g.x < 0 { r.left() + by } else { r.right() - by };
    let y = |by: f32| if g.y < 0 { r.top() + by } else { r.bottom() - by };
    match (g.x, g.y) {
        (0, _) => vec![pos2(r.center().x - 20.0, y(0.0)), pos2(r.center().x + 20.0, y(0.0))],
        (_, 0) => vec![pos2(x(0.0), r.center().y - 20.0), pos2(x(0.0), r.center().y + 20.0)],
        _ => {
            let bend = (0..=6).map(|i| {
                let t = i as f32 / 6.0 * std::f32::consts::FRAC_PI_2;
                pos2(x(round - round * t.sin()), y(round - round * t.cos()))
            });
            std::iter::once(pos2(x(long), y(0.0))).chain(bend).chain(std::iter::once(pos2(x(0.0), y(long)))).collect()
        }
    }
}

/// A dark plate, `a` of the way there.
fn plated(r: Rect, a: f32) -> Shape {
    egui::epaint::RectShape::filled(r, theme::r(6), Color32::from_black_alpha(PLATE).gamma_multiply(a)).into()
}

fn plate(p: &Painter, r: Rect, a: f32) {
    p.add(plated(r, a));
}

/// What a button lies on: a plate of its own, one that's there already, or its own and it ends something (red under the pointer).
#[derive(Clone, Copy, PartialEq)]
enum On {
    Itself,
    Plate,
    Red,
}

/// One of its buttons, as Pyr's others on a picture are.
fn click(ui: &mut egui::Ui, r: Rect, name: &str, tip: &str, a: f32, on: On, icon: impl FnOnce(&Painter, Rect)) -> bool {
    let resp = ui.interact(r, ui.id().with(("popped", name)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let ground = match (resp.hovered(), on) {
        (true, On::Red) => Color32::from_rgb(0xd8, 0x3b, 0x3b),
        (true, _) => Color32::from_black_alpha(225),
        (false, On::Plate) => Color32::TRANSPARENT,
        (false, _) => Color32::from_black_alpha(PLATE),
    };
    let p = ui.painter();
    p.rect_filled(r, theme::r(6), ground.gamma_multiply(a));
    if resp.hovered() && on != On::Red {
        p.rect_stroke(r, theme::r(6), Stroke::new(1.0f32, Color32::from_white_alpha(60).gamma_multiply(a)), StrokeKind::Inside);
    }
    icon(p, Rect::from_center_size(r.center(), Vec2::splat(16.0)));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    resp.on_hover_text(tip).clicked()
}

/// Black from `from` of 255 at the top of `r` to `to` at its bottom, evenly for the eye.
fn shade(p: &Painter, r: Rect, from: f32, to: f32) {
    const STEPS: usize = 8;
    let mut m = Mesh::default();
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        // (Thin where it ends: no line to be seen there.)
        let s = if from > to { 1.0 - (1.0 - t).powi(2) } else { t * t };
        let c = Color32::from_black_alpha((from + (to - from) * s).clamp(0.0, 255.0) as u8);
        let y = r.top() + r.height() * t;
        m.colored_vertex(pos2(r.left(), y), c);
        m.colored_vertex(pos2(r.right(), y), c);
        if i > 0 {
            let n = 2 * i as u32;
            m.add_triangle(n - 2, n - 1, n);
            m.add_triangle(n, n - 1, n + 1);
        }
    }
    p.add(Shape::mesh(m));
}

// ---- The magnet's light ----

/// How far in from the edge it reaches.
const DEEP: f32 = 26.0;

/// The light along the sides of `who`'s window, which is `r`: drawn afresh each time the window's painted (see `eframe::again::live`).
pub(super) fn light(r: Rect, who: Who, c: Color32) -> Shape {
    eframe::again::live(r, move || Shape::mesh(lit(r, &hands::lights(who).0, c)))
}

/// It, with its sides lit like that: `Side::ALL`'s, one after another.
fn lit(r: Rect, lights: &[Light; 4], c: Color32) -> Mesh {
    let mut m = Mesh::default();
    for (side, l) in Side::ALL.into_iter().zip(lights) {
        if l.how <= 0.0 && l.flare <= 0.0 {
            continue;
        }
        let long = if side.upright() { r.height() } else { r.width() };
        let (a, b) = (l.along.0 * long, l.along.1 * long);
        if b - a < 1.0 {
            continue;
        }
        // (Where it ends along the side it's soft, but for the window's own corners.)
        let soft = 30.0f32.min((b - a) / 2.0);
        let (from, to) = (if l.along.0 > 0.001 { 0.0 } else { 1.0 }, if l.along.1 < 0.999 { 0.0 } else { 1.0 });
        let stops = [(a, from), (a + soft, 1.0), (b - soft, 1.0), (b, to)];
        let point = |along: f32, deep: f32| match side {
            Side::Left => pos2(r.left() + deep, r.top() + along),
            Side::Right => pos2(r.right() - deep, r.top() + along),
            Side::Top => pos2(r.left() + along, r.top() + deep),
            Side::Bottom => pos2(r.left() + along, r.bottom() - deep),
        };
        let mut band = |rows: &[(f32, f32)], c: Color32| {
            let first = m.vertices.len() as u32;
            for (deep, much) in rows {
                for (along, k) in stops {
                    m.colored_vertex(point(along, *deep), c.gamma_multiply((much * k).clamp(0.0, 1.0)));
                }
            }
            for row in 0..rows.len() as u32 - 1 {
                for i in 0..stops.len() as u32 - 1 {
                    let n = first + row * stops.len() as u32 + i;
                    let under = n + stops.len() as u32;
                    m.add_triangle(n, n + 1, under);
                    m.add_triangle(under, n + 1, under + 1);
                }
            }
        };
        let deep = DEEP * (1.0 + 0.8 * l.flare);
        let much = 0.62 * l.how + 0.38 * l.flare;
        band(&[(0.0, much), (deep * 0.22, much * 0.52), (deep * 0.55, much * 0.17), (deep, 0.0)], c);
        let line = 1.15 * l.how + 0.5 * l.flare;
        band(&[(0.0, line), (2.0, line), (3.2, 0.0)], theme::mix(c, Color32::WHITE, (0.28 + 0.5 * l.flare).min(1.0)));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::popped::magnet::LEAST;

    fn area(w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(w, h))
    }

    /// In every size it can be, nothing's on anything else, and all of it's in the window, clear of the edges it's pulled by.
    #[test]
    fn everything_fits_the_smallest() {
        for (w, h) in [(LEAST.x, LEAST.y), (232.0, 413.0), (260.0, 146.0), (299.0, 168.0), (300.0, 169.0), (480.0, 270.0), (1280.0, 720.0)] {
            for (sound, pens) in [(true, true), (true, false), (false, true), (false, false)] {
                let at = places(area(w, h), sound, pens);
                let zoom = Rect::from_min_max(pos2(at.zoom - BUTTON, at.pen.top()), pos2(at.zoom, at.pen.bottom()));
                let mut all = vec![at.live, at.name, zoom];
                all.extend(at.buttons);
                all.extend(at.eye);
                if sound {
                    all.extend([at.speaker, at.slider]);
                }
                if pens {
                    all.push(at.pen);
                }
                for (i, a) in all.iter().enumerate() {
                    assert!(area(w, h).shrink(GRIP).contains_rect(*a), "{w}×{h}: {a:?}");
                    for b in &all[..i] {
                        assert!(!a.shrink(0.5).intersects(b.shrink(0.5)), "{w}×{h}: {a:?} on {b:?}");
                    }
                }
                // Room for a name of some letters, and who else watches.
                assert!(at.name.width() >= 40.0, "{w}×{h}: {:?}", at.name);
                assert!(at.eye.is_some(), "{w}×{h}");
            }
        }
    }

    /// They show while the pointer goes about on it, are gone a moment after it stops, and stay while something's in the hand.
    #[test]
    fn its_buttons_come_and_go() {
        assert!(stirs(true, 0.3, false) && !stirs(true, STAYS + 0.1, false) && !stirs(false, 0.0, false));
        assert!(stirs(true, 60.0, true) && stirs(false, 0.0, true));
    }

    #[test]
    fn a_volume_near_its_own_is_its_own() {
        assert_eq!(loud(0.97), 1.0);
        assert_eq!(loud(1.03), 1.0);
        assert_eq!(loud(0.504), 0.5);
        assert_eq!((loud(0.0), loud(2.0)), (0.0, 2.0));
    }

    /// The light's on the side that's caught, strongest at the edge, soft where it ends along it, and nothing's drawn where there's none.
    #[test]
    fn the_light_is_along_the_side_thats_caught() {
        let r = area(960.0, 540.0);
        let dark = [Light::default(); 4];
        assert!(lit(r, &dark, Color32::RED).is_empty());
        let mut one = dark;
        one[2] = Light { how: 0.72, along: (0.25, 1.0), ..Default::default() };
        let m = lit(r, &one, Color32::RED);
        assert!(!m.is_empty() && m.is_valid());
        for v in &m.vertices {
            assert!(v.pos.x >= 960.0 - DEEP - 0.01 && v.pos.x <= 960.0 && v.pos.y >= 134.9 && v.pos.y <= 540.0, "{:?}", v.pos);
        }
        let at = |x: f32, y: f32| m.vertices.iter().filter(|v| (v.pos - pos2(x, y)).length() < 0.6).map(|v| v.color.a()).max().unwrap_or(0);
        assert!(at(960.0, 540.0) > 150, "lit into its corner: {}", at(960.0, 540.0));
        assert_eq!(at(960.0, 135.0), 0, "soft where what has it ends");
        assert_eq!(at(960.0 - DEEP, 540.0), 0);
    }

    /// Its corner's line goes round that corner, inside of the window, and none of the buttons there is under it.
    #[test]
    fn a_corner_shows_its_handle() {
        let r = area(480.0, 270.0);
        let at = places(r, true, true);
        let there: Vec<Rect> = at.buttons.into_iter().chain([at.pen, at.speaker, at.live]).collect();
        for (x, y) in [(-1, -1), (1, -1), (-1, 1), (1, 1), (0, 1), (-1, 0)] {
            let line = handle(r, Grip { x, y });
            // (Half of how wide it is, with the dark round it.)
            assert!(line.iter().all(|p| r.shrink(SHADE / 2.0).contains(*p)), "{line:?}");
            let near = |a: f32, b: f32, way: i8, p: f32| match way {
                -1 => p - a < 28.0,
                1 => b - p < 28.0,
                _ => true,
            };
            assert!(line.iter().all(|p| near(0.0, 480.0, x, p.x) && near(0.0, 270.0, y, p.y)), "{line:?}");
            for two in line.windows(2) {
                let part = Rect::from_two_pos(two[0], two[1]).expand(SHADE / 2.0);
                assert!(there.iter().all(|b| !b.intersects(part)), "{x},{y}: {part:?}");
            }
        }
    }
}
