//! Where a share that's out in a window of its own goes as it's dragged and made bigger or smaller: the magnet's sums, in the screens' own
//! pixels, with nothing of a window in them (Blue, Dec 27: "a popout mode with magnetic snapping and the ability to resize the screen being
//! shared").
//!
//! The screens' edges pull, and so do Pyr's own window and the other shares that are out. Within [`CATCHES`] of one, it's on it; it has to be
//! pulled [`LETS_GO`] to come off again, so it can't flutter between the two. Whatever's done to it, it keeps the shape of the screen in it:
//! there are never black bars.
//!
//! Pyr's own window goes by the same sums in compact mode ("Pyr compact mode should be magnetic too"), with whatever's stuck to it: they're
//! one body then, and any of them can be what's caught ([`Around::moved_all`]).

use eframe::egui::{self, Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

/// How near an edge has to be to catch it (points).
pub const CATCHES: f32 = 20.0;
/// And how far it has to be pulled to come off it.
pub const LETS_GO: f32 = 30.0;
/// From how far off an edge is seen to pull: its glow begins.
pub const FEELS: f32 = 84.0;
/// The least it can be: this wide and this high at once (points).
pub const LEAST: Vec2 = vec2(232.0, 130.0);
/// How big it is the first time: as much of the screen as 640 by 360 is, whatever its shape.
pub const FIRST: f32 = 480.0;
/// Two edges are the same one if they're no further apart than this (pixels: a window's corner is a whole number, and Windows rounds).
const SAME: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Left, Side::Top, Side::Right, Side::Bottom];

    /// The one across from it.
    pub fn across(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Top => Side::Bottom,
            Side::Right => Side::Left,
            Side::Bottom => Side::Top,
        }
    }

    /// Left or right: its edge stands upright, and where it is is an x.
    pub fn upright(self) -> bool {
        matches!(self, Side::Left | Side::Right)
    }

    /// Where that side of `r` is.
    pub fn of(self, r: Rect) -> f32 {
        match self {
            Side::Left => r.min.x,
            Side::Top => r.min.y,
            Side::Right => r.max.x,
            Side::Bottom => r.max.y,
        }
    }
}

/// What there is to stick to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Screen,
    /// Pyr's own window.
    Pyr,
    /// Another share that's out.
    Share(usize),
}

/// What's around it.
#[derive(Clone, Debug, Default)]
pub struct Around {
    /// Each screen: all of it, and what's left of it beside the taskbar.
    pub screens: Vec<(Rect, Rect)>,
    /// Pyr's own window, when it's there to be seen.
    pub pyr: Option<Rect>,
    /// The other shares that are out.
    pub shares: Vec<Rect>,
    /// How many pixels a point is.
    pub k: f32,
}

/// An edge that has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Catch {
    /// Which of its own sides is held.
    pub side: Side,
    /// Where that is (an x or a y).
    pub at: f32,
    pub to: Thing,
    /// In line with that same side of what it's beside, rather than up against it.
    pub lined: bool,
}

/// An edge that pulls at it, and hasn't got it yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    pub side: Side,
    pub to: Thing,
    /// 0 (it only just feels it) to 1 (it's about to be caught).
    pub how: f32,
}

/// Where it goes, and what has it there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub at: Rect,
    /// By its left or right, and by its top or bottom.
    pub held: [Option<Catch>; 2],
    pub pulls: [Option<Pull>; 2],
}

impl Placed {
    /// Where it lies, held by nothing.
    pub fn free(at: Rect) -> Placed {
        Placed { at, held: [None; 2], pulls: [None; 2] }
    }

    /// The edge that has that side of it.
    pub fn by(&self, side: Side) -> Option<Catch> {
        self.held[usize::from(!side.upright())].filter(|c| c.side == side)
    }
}

/// Where windows that are stuck to one another go, all by the same, and what has which of them there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Together {
    /// How far off the hand's place it has them.
    pub by: Vec2,
    pub held: [Option<(usize, Catch)>; 2],
    pub pulls: [Option<(usize, Pull)>; 2],
}

/// How far two stretches are from one another (0: they meet).
fn gap(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.1).max(b.0 - a.1).max(0.0)
}

/// Whether `a` is on `b` with a good part of it: a fifth of its own, or half of `b`.
fn on(a: (f32, f32), b: (f32, f32)) -> bool {
    let both = a.1.min(b.1) - a.0.max(b.0);
    both > 0.0 && (both >= 0.2 * (a.1 - a.0) || both >= 0.5 * (b.1 - b.0))
}

fn across(r: Rect) -> (f32, f32) {
    (r.min.x, r.max.x)
}

fn down(r: Rect) -> (f32, f32) {
    (r.min.y, r.max.y)
}

impl Around {
    /// Everything that could catch `r` by its left or right (`upright`) or by its top or bottom.
    fn edges(&self, r: Rect, upright: bool) -> Vec<Catch> {
        let sides = if upright { [Side::Left, Side::Right] } else { [Side::Top, Side::Bottom] };
        // (The way along the edge: it only catches what's beside it.)
        let along = |b: Rect| if upright { down(b) } else { across(b) };
        let near = CATCHES * self.k;
        let mut out = Vec::new();
        for (whole, free) in &self.screens {
            // (One it's on: it isn't caught by the foot of the screen beside its own, only for touching that.)
            if !on(along(r), along(*whole)) {
                continue;
            }
            for side in sides {
                for b in [*free, *whole] {
                    let c = Catch { side, at: side.of(b), to: Thing::Screen, lined: false };
                    if !out.contains(&c) {
                        out.push(c);
                    }
                }
            }
        }
        let windows = self.pyr.iter().map(|w| (Thing::Pyr, *w)).chain(self.shares.iter().enumerate().map(|(i, w)| (Thing::Share(i), *w)));
        for (to, w) in windows {
            // Up against it.
            if gap(along(r), along(w)) <= near {
                out.extend(sides.map(|side| Catch { side, at: side.across().of(w), to, lined: false }));
            }
            // Beside it: their tops in line, or their bottoms (above or below it, their lefts and rights).
            let beside = if upright {
                (r.max.y - w.min.y).abs().min((r.min.y - w.max.y).abs()) <= near && gap(across(r), across(w)) <= near
            } else {
                (r.max.x - w.min.x).abs().min((r.min.x - w.max.x).abs()) <= near && gap(down(r), down(w)) <= near
            };
            if beside {
                out.extend(sides.map(|side| Catch { side, at: side.of(w), to, lined: true }));
            }
        }
        out
    }

    /// The edge that gets one of `body`, of those that could: the nearest one that's near enough. The one that has it already holds on to it.
    fn caught(&self, body: &[Rect], upright: bool, had: Option<(usize, Catch)>, of: impl Fn(&Catch) -> bool) -> (Option<(usize, Catch)>, Option<(usize, Pull)>) {
        let mut best: Option<(f32, (usize, Catch))> = None;
        let mut pull: Option<(usize, Pull)> = None;
        for (n, r) in body.iter().enumerate() {
            for c in self.edges(*r, upright).into_iter().filter(&of) {
                let far = (c.side.of(*r) - c.at).abs() / self.k;
                let has = had.is_some_and(|(m, h)| m == n && h.side == c.side && h.to == c.to && (h.at - c.at).abs() <= SAME);
                if far <= if has { LETS_GO } else { CATCHES } {
                    // (Two edges near one another don't toss it to and fro: the one that has it is taken for nearer than it is.)
                    let far = if has { far * 0.55 } else { far };
                    if best.is_none_or(|(f, _)| far < f) {
                        best = Some((far, (n, c)));
                    }
                } else if far <= FEELS && !c.lined {
                    let how = 1.0 - (far - CATCHES).max(0.0) / (FEELS - CATCHES);
                    if pull.is_none_or(|(_, p)| how > p.how) {
                        pull = Some((n, Pull { side: c.side, to: c.to, how }));
                    }
                }
            }
        }
        (best.map(|b| b.1), pull.filter(|_| best.is_none()))
    }

    /// Dragged: where it goes with the hand at `free`, `was` being where it went a moment ago.
    pub fn moved(&self, free: Rect, was: &Placed) -> Placed {
        let was = Together { held: was.held.map(|c| c.map(|c| (0, c))), ..Default::default() };
        let t = self.moved_all(&[free], &was);
        Placed { at: whole(free.translate(t.by)), held: t.held.map(|c| c.map(|c| c.1)), pulls: t.pulls.map(|p| p.map(|p| p.1)) }
    }

    /// The same for windows that are stuck to one another: any of them can be what's caught, and the others go with it.
    pub fn moved_all(&self, free: &[Rect], was: &Together) -> Together {
        let mut out = Together::default();
        let at = |by: Vec2| free.iter().map(|r| r.translate(by)).collect::<Vec<_>>();
        for (i, upright) in [(0, true), (1, false)] {
            let now = at(out.by);
            let (held, pull) = self.caught(&now, upright, was.held[i], |_| true);
            if let Some((n, c)) = held {
                out.by[i] += c.at - c.side.of(now[n]);
            }
            (out.held[i], out.pulls[i]) = (held, pull);
        }
        // (Only now that it's right above or below something can it be in line with its sides.)
        if out.held[0].is_none() && out.held[1].is_some_and(|(_, c)| !c.lined && c.to != Thing::Screen) {
            let now = at(out.by);
            let (held, _) = self.caught(&now, true, was.held[0], |c| c.lined);
            if let Some((n, c)) = held {
                out.by.x += c.at - c.side.of(now[n]);
                (out.held[0], out.pulls[0]) = (held, None);
            }
        }
        out
    }

    /// Pyr's own window made bigger or smaller by some of its sides (it takes any shape): those that are near enough to an edge are on it.
    pub fn pulled(&self, r: Rect, by: impl Fn(Side) -> bool) -> Rect {
        let mut out = r;
        for upright in [true, false] {
            if let (Some((_, c)), _) = self.caught(&[out], upright, None, |c| by(c.side)) {
                match c.side {
                    Side::Left => out.min.x = c.at,
                    Side::Top => out.min.y = c.at,
                    Side::Right => out.max.x = c.at,
                    Side::Bottom => out.max.y = c.at,
                }
            }
        }
        out
    }

    /// The screen that has most of `r`, or else the one that's nearest: all of it, and what's free of it.
    pub fn screen(&self, r: Rect) -> Option<(Rect, Rect)> {
        let on = |s: &Rect| {
            let i = s.intersect(r);
            if i.is_positive() { i.area() } else { -s.distance_sq_to_pos(r.center()) }
        };
        self.screens.iter().copied().max_by(|a, b| on(&a.0).total_cmp(&on(&b.0)))
    }

    /// The least and the most it can be across, for a screen that's `shape` (its width over its height).
    pub fn widths(&self, r: Rect, shape: f32) -> (f32, f32) {
        let room = self.screen(r).map_or(vec2(f32::INFINITY, f32::INFINITY), |s| s.1.size());
        let most = room.x.min(room.y * shape).floor();
        let least = (LEAST.x.max(LEAST.y * shape) * self.k).ceil().min(most);
        (least, most)
    }

    /// Which of its sides stay where they are when it's made another size: those that something holds, or else those nearest the screen's own.
    pub fn stays(&self, r: Rect) -> [Side; 2] {
        let screen = self.screen(r).map_or(r, |s| s.1);
        [true, false].map(|upright| {
            let [a, b] = if upright { [Side::Left, Side::Right] } else { [Side::Top, Side::Bottom] };
            let on = |side: Side| {
                let mut on = self.edges(r, upright).into_iter().filter(|c| c.side == side);
                on.any(|c| (c.side.of(r) - c.at).abs() <= SAME)
            };
            match (on(a), on(b)) {
                (true, false) => a,
                (false, true) => b,
                _ if (b.of(r) - b.of(screen)).abs() < (a.of(r) - a.of(screen)).abs() => b,
                _ => a,
            }
        })
    }

    /// Taken by `grip`, and pulled `by` from where it was (`from`): what it is now, `was` being what it was a moment ago.
    pub fn resized(&self, grip: Grip, from: Rect, by: Vec2, shape: f32, was: &Placed) -> Placed {
        let (least, most) = self.widths(from, shape);
        let pulled = from.size() + vec2(by.x * grip.x as f32, by.y * grip.y as f32);
        let wide = match (grip.x, grip.y) {
            (_, 0) => pulled.x,
            (0, _) => pulled.y * shape,
            // (By a corner: the nearest to the hand that has the right shape.)
            _ => (pulled.x + pulled.y / shape) / (1.0 + 1.0 / (shape * shape)),
        };
        // What isn't pulled stays: the sides across from the grip, and pulled by one side, whichever something holds.
        let mut stays = self.stays(from);
        if grip.x != 0 {
            stays[0] = if grip.x > 0 { Side::Left } else { Side::Right };
        }
        if grip.y != 0 {
            stays[1] = if grip.y > 0 { Side::Top } else { Side::Bottom };
        }
        let made = |wide: f32| sized(from, wide.clamp(least, most), shape, stays);
        let mut out = Placed::free(made(wide));
        // The edges that are being pulled are caught like any other. One of them has the say: the other goes where the shape puts it.
        let mut best: Option<(f32, f32)> = None;
        for (i, upright, pulled) in [(0, true, grip.x != 0), (1, false, grip.y != 0)] {
            if !pulled {
                continue;
            }
            let moves = stays[i].across();
            let (held, pull) = self.caught(&[out.at], upright, was.held[i].map(|c| (0, c)), |c| c.side == moves);
            out.pulls[i] = pull.map(|p| p.1);
            let Some((_, c)) = held else { continue };
            let far = (c.at - stays[i].of(from)).abs();
            let wide = if upright { far } else { far * shape };
            let off = (c.side.of(out.at) - c.at).abs();
            if (least..=most).contains(&wide) && best.is_none_or(|(o, _)| off < o) {
                best = Some((off, wide));
            }
        }
        if let Some((_, wide)) = best {
            out.at = made(wide);
        }
        for (i, upright) in [(0, true), (1, false)] {
            let mut on = self.edges(out.at, upright).into_iter().filter(|c| c.side == stays[i].across());
            out.held[i] = on.find(|c| (c.side.of(out.at) - c.at).abs() <= SAME);
            if out.held[i].is_some() {
                out.pulls[i] = None;
            }
        }
        // Pulled by one side, the ones along it move too: not off the screen it was on.
        if grip.x == 0 || grip.y == 0 {
            if let Some((_, free)) = self.screen(from).filter(|s| s.1.expand(SAME).contains_rect(from)) {
                out.at = out.at.translate(back_on(out.at, free));
            }
        }
        out
    }

    /// What's in it has another shape now: as much of the screen as before, the sides that something holds where they were.
    pub fn reshaped(&self, r: Rect, shape: f32) -> Rect {
        let (least, most) = self.widths(r, shape);
        let made = sized(r, (r.area() * shape).sqrt().clamp(least, most), shape, self.stays(r));
        match self.screen(r).filter(|s| s.1.expand(SAME).contains_rect(r)) {
            Some((_, free)) => made.translate(back_on(made, free)),
            None => made,
        }
    }

    /// Where a share opens the first time: up against Pyr's own window, on the side that has the most room, their tops in line.
    pub fn beside(&self, pyr: Rect, wide: f32, shape: f32) -> Rect {
        let (least, most) = self.widths(pyr, shape);
        let Some((_, free)) = self.screen(pyr) else {
            return Rect::from_min_size(pos2(pyr.max.x, pyr.min.y), size(wide.max(least), shape));
        };
        let (left, right) = (pyr.min.x - free.min.x, free.max.x - pyr.max.x);
        let wide = wide.clamp(least, most).min(left.max(right)).max(least).floor();
        let s = size(wide, shape);
        let x = if left.max(right) < wide {
            // (No room on either side: over it, as far off as the screen goes.)
            if pyr.center().x > free.center().x { free.min.x } else { free.max.x - s.x }
        } else if left >= right {
            pyr.min.x - s.x
        } else {
            pyr.max.x
        };
        let r = Rect::from_min_size(pos2(x, pyr.min.y), s);
        whole(r.translate(back_on(r, free)))
    }

    /// `r`, where there's a share out already: under that one, or over it, or beside it, wherever there's room. (Nowhere: a little off it.)
    pub fn clear(&self, r: Rect) -> Rect {
        let over = |r: Rect| {
            let much = |o: &Rect| if o.intersects(r) { o.intersect(r).area() } else { 0.0 };
            self.shares.iter().copied().filter(|o| much(o) > r.area() * 0.12).max_by(|a, b| much(a).total_cmp(&much(b)))
        };
        let Some(on) = over(r) else { return r };
        let free = self.screen(r).map_or(r, |s| s.1);
        let beside = [Side::Bottom, Side::Top, Side::Left, Side::Right].map(|side| Stuck { side, along: 0.0, from_end: false }.place(r.size(), on));
        let there = beside.into_iter().find(|r| free.expand(SAME).contains_rect(*r) && over(*r).is_none());
        there.unwrap_or_else(|| {
            let off = r.translate(Vec2::splat((28.0 * self.k).round()));
            off.translate(back_on(off, free))
        })
    }

    /// It was left at `r`: there again, in the shape it has now, if there's still a screen there. (`None`: there isn't.)
    pub fn again(&self, r: Rect, shape: f32) -> Option<Rect> {
        let on = |s: &(Rect, Rect)| {
            let i = s.0.intersect(r);
            i.is_positive() && i.width() >= (LEAST.x * self.k * 0.5).min(r.width()) && i.height() >= (LEAST.y * self.k * 0.5).min(r.height())
        };
        self.screens.iter().any(on).then(|| self.reshaped(r, shape))
    }

    /// Pyr's own window has come to rest, and it's stuck to it: if that took it off the screen, it's on Pyr's other side if there's room
    /// there, and else as near as the screen goes. (`None`: it can stay.)
    pub fn turned(&self, r: Rect, stuck: Stuck, pyr: Rect) -> Option<Rect> {
        let (_, free) = self.screen(pyr)?;
        let whole = |r: Rect| free.expand(SAME).contains_rect(r);
        if whole(r) {
            return None;
        }
        let in_line = |r: Rect| {
            let by = back_on(r, free);
            r.translate(if stuck.side.upright() { vec2(0.0, by.y) } else { vec2(by.x, 0.0) })
        };
        let same = in_line(r);
        let other = in_line(Stuck { side: stuck.side.across(), ..stuck }.place(r.size(), pyr));
        [same, other].into_iter().find(|r| whole(*r)).or_else(|| Some(r.translate(back_on(r, free)))).filter(|to| *to != r)
    }
}

/// How far to move `r` for it to be in `room` (its top left corner, if it's too big for it).
fn back_on(r: Rect, room: Rect) -> Vec2 {
    let one = |a: f32, b: f32, from: f32, to: f32| if b > to { (to - b).max(from - a) } else { (from - a).max(0.0) };
    let by = vec2(one(r.min.x, r.max.x, room.min.x, room.max.x), one(r.min.y, r.max.y, room.min.y, room.max.y));
    vec2(if r.min.x + by.x < room.min.x { room.min.x - r.min.x } else { by.x }, if r.min.y + by.y < room.min.y { room.min.y - r.min.y } else { by.y })
}

/// A window's corner is a whole number of pixels.
fn whole(r: Rect) -> Rect {
    Rect::from_min_size(pos2(r.min.x.round(), r.min.y.round()), r.size())
}

/// That wide, in that shape, in whole pixels.
pub fn size(wide: f32, shape: f32) -> Vec2 {
    let wide = wide.round().max(1.0);
    vec2(wide, (wide / shape).round().max(1.0))
}

/// `r` made that wide, in that shape, two of its sides where they were.
fn sized(r: Rect, wide: f32, shape: f32, stays: [Side; 2]) -> Rect {
    let s = size(wide, shape);
    let x = if stays[0] == Side::Left { r.min.x } else { r.max.x - s.x };
    let y = if stays[1] == Side::Top { r.min.y } else { r.max.y - s.y };
    Rect::from_min_size(pos2(x, y), s)
}

/// What it's taken by to make it bigger or smaller: which way each is, -1, 0 or 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grip {
    pub x: i8,
    pub y: i8,
}

impl Grip {
    /// The one at `at` in a window that's `r`, whose edges are `wide` and whose corners go `far` along them. (`None`: it's not at its edge.)
    pub fn at(at: Pos2, r: Rect, wide: f32, far: f32) -> Option<Grip> {
        if !r.contains(at) {
            return None;
        }
        let way = |a: f32, b: f32, p: f32, w: f32| if p - a < w { -1 } else if b - p <= w { 1 } else { 0 };
        let (x, y) = (way(r.min.x, r.max.x, at.x, wide), way(r.min.y, r.max.y, at.y, wide));
        match (x, y) {
            (0, 0) => None,
            // (Near the end of an edge it's the corner.)
            (x, 0) => Some(Grip { x, y: way(r.min.y, r.max.y, at.y, far) }),
            (0, y) => Some(Grip { x: way(r.min.x, r.max.x, at.x, far), y }),
            (x, y) => Some(Grip { x, y }),
        }
    }

    pub fn cursor(self) -> egui::CursorIcon {
        match (self.x, self.y) {
            (_, 0) => egui::CursorIcon::ResizeHorizontal,
            (0, _) => egui::CursorIcon::ResizeVertical,
            (x, y) if x == y => egui::CursorIcon::ResizeNwSe,
            _ => egui::CursorIcon::ResizeNeSw,
        }
    }

    pub fn way(self) -> egui::ResizeDirection {
        use egui::ResizeDirection::*;
        match (self.x, self.y) {
            (-1, -1) => NorthWest,
            (0, -1) => North,
            (1, -1) => NorthEast,
            (1, 0) => East,
            (-1, 0) => West,
            (-1, 1) => SouthWest,
            (0, 1) => South,
            _ => SouthEast,
        }
    }
}

/// It's stuck to Pyr's own window: wherever that goes, it goes too.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stuck {
    /// The side of Pyr's it's up against.
    pub side: Side,
    /// How far along it: its top from Pyr's top, or its left from Pyr's left.
    pub along: f32,
    /// Counted from the other end instead: its bottom from Pyr's bottom, or its right from Pyr's right.
    pub from_end: bool,
}

impl Stuck {
    /// Whether `r` is up against Pyr's window, and where.
    pub fn of(r: Rect, pyr: Rect) -> Option<Stuck> {
        let side = Side::ALL.into_iter().find(|side| {
            let (a, b) = if side.upright() { (down(r), down(pyr)) } else { (across(r), across(pyr)) };
            (side.of(pyr) - side.across().of(r)).abs() <= SAME && a.0 < b.1 && b.0 < a.1
        })?;
        let (start, end) = if side.upright() { (r.min.y - pyr.min.y, r.max.y - pyr.max.y) } else { (r.min.x - pyr.min.x, r.max.x - pyr.max.x) };
        let from_end = end.abs() <= SAME && start.abs() > SAME;
        Some(Stuck { side, along: if from_end { end } else { start }.round(), from_end })
    }

    /// Where it is then, with Pyr's window at `pyr`.
    pub fn place(self, size: Vec2, pyr: Rect) -> Rect {
        let (a, b, long) = if self.side.upright() { (pyr.min.y, pyr.max.y, size.y) } else { (pyr.min.x, pyr.max.x, size.x) };
        let along = if self.from_end { b - long + self.along } else { a + self.along };
        let at = match self.side {
            Side::Left => pos2(pyr.min.x - size.x, along),
            Side::Right => pos2(pyr.max.x, along),
            Side::Top => pos2(along, pyr.min.y - size.y),
            Side::Bottom => pos2(along, pyr.max.y),
        };
        whole(Rect::from_min_size(at, size))
    }
}

/// What's left of a leap: where it goes changes all at once as an edge catches it or lets it go, and it glides there. Between two leaps it's
/// exactly where the hand has it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glide {
    corner: Vec2,
    size: Vec2,
}

impl Glide {
    /// Where it goes was `was`, and it's `now` all of a sudden.
    pub fn leapt(&mut self, was: Rect, now: Rect) {
        self.corner += was.min - now.min;
        self.size += was.size() - now.size();
    }

    /// `secs` later. Nineteen twentieths of the way are done after three times `slow`.
    pub fn step(&mut self, secs: f32, slow: f32) {
        let left = (-secs / slow).exp();
        self.corner *= left;
        self.size *= left;
        if self.corner.length().max(self.size.length()) < 0.5 {
            *self = Glide::default();
        }
    }

    /// It's there.
    pub fn done(&self) -> bool {
        *self == Glide::default()
    }

    /// Where it's seen, on its way to `to`.
    pub fn shown(&self, to: Rect) -> Rect {
        if self.done() {
            return to;
        }
        let s = (to.size() + self.size).max(vec2(1.0, 1.0));
        whole(Rect::from_min_size(to.min + self.corner, vec2(s.x.round(), s.y.round())))
    }
}

/// How far to drag it before it's a drag and not a click (points).
pub const TAKES: f32 = 4.0;

/// Whether a hand that's gone from `a` to `b` is dragging.
pub fn taken(a: Pos2, b: Pos2, k: f32) -> bool {
    a.distance(b) >= TAKES * k
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: f32 = 16.0 / 9.0;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(w, h))
    }

    /// Blue's: a big screen at 150% with its taskbar at the bottom, and a smaller one to its right.
    fn his() -> Around {
        Around {
            screens: vec![(r(0.0, 0.0, 3840.0, 2160.0), r(0.0, 0.0, 3840.0, 2088.0)), (r(3840.0, 500.0, 1920.0, 1080.0), r(3840.0, 500.0, 1920.0, 1008.0))],
            pyr: Some(r(2000.0, 400.0, 510.0, 990.0)),
            shares: Vec::new(),
            k: 1.5,
        }
    }

    fn drag(a: &Around, was: &Placed, to: Rect) -> Placed {
        a.moved(to, was)
    }

    /// Every edge of a screen catches it, the taskbar's too, and it's flush with it; pulled off again it's where the hand is.
    #[test]
    fn a_screens_edges_catch_it() {
        let a = his();
        let s = vec2(960.0, 540.0);
        for (to, side, at) in [
            (r(21.0, 900.0, s.x, s.y), Side::Left, 0.0),
            (r(-25.0, 900.0, s.x, s.y), Side::Left, 0.0),
            (r(600.0, 29.0, s.x, s.y), Side::Top, 0.0),
            (r(600.0, 2088.0 - s.y - 20.0, s.x, s.y), Side::Bottom, 2088.0),
            (r(600.0, 2160.0 - s.y + 12.0, s.x, s.y), Side::Bottom, 2160.0),
            (r(3840.0 - s.x - 28.0, 1500.0, s.x, s.y), Side::Right, 3840.0),
            (r(3840.0 + 28.0, 700.0, s.x, s.y), Side::Left, 3840.0),
            (r(5760.0 - s.x + 10.0, 700.0, s.x, s.y), Side::Right, 5760.0),
        ] {
            let got = drag(&a, &Placed::free(to), to);
            let c = got.by(side).unwrap_or_else(|| panic!("nothing has {side:?} at {to:?}"));
            assert_eq!((c.at, c.to), (at, Thing::Screen), "{to:?}");
            assert_eq!(side.of(got.at), at);
            assert_eq!(got.at.size(), s, "its size is its own");
        }
        // In the middle of nowhere it's left alone.
        let to = r(700.0, 800.0, s.x, s.y);
        assert_eq!(drag(&a, &Placed::free(to), to), Placed::free(to));
    }

    /// A screen's edges are for what's on that screen: at the right of the big one, Pyr's foot isn't caught by the foot of the small one beside
    /// it, though it touches that, or has a few pixels over there. A good part of it over there, and it is.
    #[test]
    fn a_screen_catches_only_whats_on_it() {
        let a = Around { screens: vec![(r(0.0, 0.0, 3840.0, 2160.0), r(0.0, 0.0, 3840.0, 2088.0)), (r(3840.0, 0.0, 1920.0, 1080.0), r(3840.0, 0.0, 1920.0, 1080.0))], pyr: None, shares: Vec::new(), k: 1.5 };
        let foot = |x: f32| {
            let to = r(x, 1080.0 - 990.0 + 12.0, 510.0, 990.0);
            drag(&a, &Placed::free(to), to).by(Side::Bottom)
        };
        assert_eq!(foot(3840.0 - 510.0), None, "it only touches the other screen");
        assert_eq!(foot(3840.0 - 510.0 + 60.0), None, "sixty pixels of it are over there");
        assert_eq!(foot(3840.0 - 200.0).map(|c| c.at), Some(1080.0));
        assert_eq!(foot(3900.0).map(|c| c.at), Some(1080.0));
        // One that's as wide as both of them is on both.
        let wide = r(-300.0, 1080.0 - 700.0 + 9.0, 6400.0, 700.0);
        assert_eq!(drag(&a, &Placed::free(wide), wide).by(Side::Bottom).map(|c| c.at), Some(1080.0));
        assert!(on((0.0, 100.0), (80.0, 500.0)) && !on((0.0, 100.0), (81.0, 500.0)) && !on((0.0, 100.0), (100.0, 500.0)));
    }

    /// A corner is two edges at once.
    #[test]
    fn a_corner_holds_it_by_both() {
        let a = his();
        let to = r(3840.0 - 960.0 - 12.0, 2088.0 - 540.0 + 9.0, 960.0, 540.0);
        let got = drag(&a, &Placed::free(to), to);
        assert_eq!(got.at, r(3840.0 - 960.0, 2088.0 - 540.0, 960.0, 540.0));
        assert!(got.held.iter().all(|h| h.is_some()));
    }

    /// It's caught within so much, and takes more than that to come off: dragged slowly over the border, it changes its mind once each way.
    #[test]
    fn it_doesnt_flutter() {
        let a = his();
        let mut was = Placed::free(r(90.0, 900.0, 960.0, 540.0));
        let mut turns = 0;
        let mut held = false;
        let (mut caught, mut let_go) = (0.0, 0.0);
        let there = (0..=180).map(|i| 90.0 - i as f32 * 0.5);
        let back = (0..=180).map(|i| i as f32 * 0.5);
        for x in there.chain(back) {
            was = a.moved(r(x, 900.0, 960.0, 540.0), &was);
            let on = was.by(Side::Left).is_some();
            if on != held {
                (turns, held) = (turns + 1, on);
                if on { caught = x } else { let_go = x }
            }
            assert_eq!(was.at.min.x, if on { 0.0 } else { x.round() });
        }
        assert_eq!(turns, 2);
        assert_eq!((caught, let_go), (CATCHES * 1.5, LETS_GO * 1.5 + 0.5));
    }

    /// Two edges near one another (the taskbar's and the screen's own, here 24 points apart) don't toss it to and fro.
    #[test]
    fn two_edges_near_each_other_take_turns_once() {
        let mut a = his();
        a.screens[0].1.max.y = 2160.0 - 36.0;
        let mut was = Placed::free(r(600.0, 1500.0, 960.0, 540.0));
        let mut on = Vec::new();
        for i in 0..240 {
            // (A hand that shakes a little on its way down.)
            let y = 1500.0 + i as f32 * 0.8 + if i % 2 == 0 { 3.0 } else { -3.0 };
            was = a.moved(r(600.0, y, 960.0, 540.0), &was);
            let now = was.by(Side::Bottom).map(|c| c.at);
            if on.last() != Some(&now) {
                on.push(now);
            }
        }
        assert_eq!(on, [None, Some(2124.0), Some(2160.0), None]);
    }

    /// Pyr's own window catches it by either side, above and below, and once it's beside it their tops line up, or their bottoms.
    #[test]
    fn pyrs_own_window_catches_it() {
        let a = his();
        let pyr = a.pyr.unwrap();
        let s = vec2(960.0, 540.0);
        let left = r(pyr.min.x - s.x - 20.0, 800.0, s.x, s.y);
        let got = drag(&a, &Placed::free(left), left);
        assert_eq!(got.by(Side::Right).map(|c| c.to), Some(Thing::Pyr));
        assert_eq!(got.at, r(pyr.min.x - s.x, 800.0, s.x, s.y));
        let tops = r(pyr.min.x - s.x - 20.0, pyr.min.y + 14.0, s.x, s.y);
        let got = drag(&a, &Placed::free(tops), tops);
        assert_eq!(got.at, r(pyr.min.x - s.x, pyr.min.y, s.x, s.y));
        assert!(got.by(Side::Top).is_some_and(|c| c.lined));
        let bottoms = r(pyr.max.x + 8.0, pyr.max.y - s.y - 9.0, s.x, s.y);
        assert_eq!(drag(&a, &Placed::free(bottoms), bottoms).at, r(pyr.max.x, pyr.max.y - s.y, s.x, s.y));
        let under = r(pyr.min.x + 11.0, pyr.max.y + 17.0, s.x, s.y);
        let got = drag(&a, &Placed::free(under), under);
        assert_eq!(got.at, r(pyr.min.x, pyr.max.y, s.x, s.y), "right under it, their left sides in line");
        // Far above or below it, its sides are nothing to it.
        let past = r(pyr.min.x - s.x - 10.0, 1700.0 - 100.0, s.x, 300.0);
        assert_eq!(drag(&a, &Placed::free(past), past).by(Side::Right), None);
        // And in the middle of the screen, away from it, its top isn't either.
        let away = r(300.0, pyr.min.y + 10.0, s.x, s.y);
        assert_eq!(drag(&a, &Placed::free(away), away).at, away);
    }

    /// Another share that's out does too.
    #[test]
    fn another_share_catches_it() {
        let mut a = his();
        a.shares = vec![r(200.0, 300.0, 800.0, 450.0)];
        let to = r(200.0 + 800.0 + 13.0, 300.0 - 7.0, 640.0, 360.0);
        let got = drag(&a, &Placed::free(to), to);
        assert_eq!(got.at, r(1000.0, 300.0, 640.0, 360.0));
        assert_eq!(got.by(Side::Left).map(|c| c.to), Some(Thing::Share(0)));
    }

    /// It's felt before it's caught, more and more the nearer it comes.
    /// Pyr's slim window with a share stuck to its left: the two go together, and whichever's nearest an edge is what's caught.
    #[test]
    fn what_is_stuck_together_is_caught_together() {
        let a = Around { pyr: None, ..his() };
        let k = a.k;
        let strip = r(1200.0, 300.0, 510.0, 990.0);
        let share = r(1200.0 - 960.0, 300.0, 960.0, 540.0);
        let to = |by: Vec2, was: &Together| a.moved_all(&[strip.translate(by), share.translate(by)], was);
        // Far from everything: nothing has them.
        let mid = to(vec2(40.0, 60.0), &Together::default());
        assert_eq!((mid.by, mid.held), (Vec2::ZERO, [None, None]));
        // Near the screen's left it's the share's left that's caught, and its top with it.
        let near = vec2(-240.0 + 15.0 * k, -300.0 + 10.0 * k);
        let got = to(near, &mid);
        assert_eq!(share.translate(near + got.by).min, pos2(0.0, 0.0));
        assert_eq!(got.held[0].map(|(n, c)| (n, c.side, c.to)), Some((1, Side::Left, Thing::Screen)));
        // (The strip's still right beside it: they've gone by the same.)
        assert_eq!(strip.translate(near + got.by).min.x, share.translate(near + got.by).max.x);
        // At the screen's right it's the strip's.
        let (_, free) = a.screens[0];
        let near = vec2(free.max.x - strip.max.x - 12.0 * k, 0.0);
        let got = to(near, &mid);
        assert_eq!(strip.translate(near + got.by).max.x, free.max.x);
        assert_eq!(got.held[0].map(|(n, c)| (n, c.side)), Some((0, Side::Right)));
        // Held, it takes more to come off than it took to be caught, for them too.
        let off = |by: f32, was: &Together| to(near + vec2(by * k, 0.0), was).held[0].is_some();
        assert!(off(12.0 - LETS_GO + 1.0, &got) && !off(12.0 - LETS_GO - 1.0, &got) && !off(12.0 - LETS_GO + 1.0, &mid));
    }

    /// Pyr's own window by itself, brought to a share that's out: it's caught by it, whichever of the two was dragged.
    #[test]
    fn pyr_is_caught_by_a_share() {
        let share = r(900.0, 400.0, 960.0, 540.0);
        let a = Around { pyr: None, shares: vec![share], ..his() };
        let strip = r(900.0 + 960.0 + 14.0 * a.k, 400.0 + 9.0 * a.k, 510.0, 990.0);
        let got = a.moved(strip, &Placed::free(strip));
        assert_eq!(got.at.min, pos2(share.max.x, share.min.y), "beside it, their tops in line");
        assert!(got.by(Side::Left).is_some_and(|c| c.to == Thing::Share(0) && !c.lined) && got.by(Side::Top).is_some_and(|c| c.lined));
        assert_eq!(Stuck::of(share, got.at).map(|s| (s.side, s.along)), Some((Side::Left, 0.0)));
    }

    /// Made bigger by a side, Pyr's own window ends on the edge that's near it; the sides that aren't pulled stay.
    #[test]
    fn pyrs_side_is_caught_as_its_pulled() {
        let a = Around { pyr: None, ..his() };
        let (_, free) = a.screens[0];
        let was = r(1000.0, 300.0, 510.0, 990.0);
        let near = Rect::from_min_max(was.min, pos2(was.max.x + 200.0, free.max.y - 15.0 * a.k));
        let got = a.pulled(near, |s| matches!(s, Side::Bottom | Side::Right));
        assert_eq!(got, Rect::from_min_max(was.min, pos2(near.max.x, free.max.y)));
        // (Its top's as near to an edge, and nobody's pulling at that.)
        let high = was.translate(vec2(0.0, 5.0 - was.min.y));
        assert_eq!(a.pulled(high, |s| s == Side::Right), high);
        assert_eq!(a.pulled(high, |s| s == Side::Top).min.y, 0.0);
    }

    /// A second share doesn't open over the first.
    #[test]
    fn a_second_one_isnt_on_the_first() {
        let first = r(400.0, 200.0, 960.0, 540.0);
        let a = Around { shares: vec![first], ..his() };
        let got = a.clear(first);
        assert_eq!(got, first.translate(vec2(0.0, 540.0)), "right under it");
        assert_eq!(a.clear(r(2400.0, 200.0, 960.0, 540.0)), r(2400.0, 200.0, 960.0, 540.0), "it isn't in its way there");
        // As big as the screen: a little off it, and on the screen.
        let (_, free) = a.screens[0];
        let big = Around { shares: vec![free], ..his() };
        let got = big.clear(r(0.0, 0.0, 1920.0, 1080.0));
        assert!(got.min != pos2(0.0, 0.0) && free.contains_rect(got), "{got:?}");
    }

    #[test]
    fn an_edge_pulls_before_it_catches() {
        let a = his();
        let how = |x: f32| {
            let to = r(x, 900.0, 960.0, 540.0);
            drag(&a, &Placed::free(to), to).pulls[0].map_or(0.0, |p| p.how)
        };
        assert_eq!(how(FEELS * 1.5 + 1.0), 0.0);
        let steps: Vec<f32> = (0..6).map(|i| how((FEELS - 1.0 - i as f32 * 12.0) * 1.5)).collect();
        assert!(steps.windows(2).all(|w| w[0] < w[1]) && steps[0] > 0.0 && steps[5] <= 1.0, "{steps:?}");
        assert_eq!(how(10.0), 0.0, "(it has it now)");
    }

    /// Made bigger and smaller by every edge and corner, by a hand that goes anywhere, it keeps the shape of what's in it, and what isn't
    /// pulled stays where it is.
    #[test]
    fn it_keeps_its_shape_whatever_its_taken_by() {
        let mut a = his();
        a.pyr = None;
        for shape in [WIDE, 16.0 / 10.0, 21.0 / 9.0, 9.0 / 16.0, 1.0] {
            let s = size(700.0 * shape.sqrt(), shape);
            let from = Rect::from_min_size(pos2(1100.0, 700.0), s);
            for grip in [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)].map(|(x, y)| Grip { x, y }) {
                let mut was = Placed::free(from);
                for i in 0..240 {
                    let t = i as f32 * 0.11;
                    let by = vec2(t.sin() * 900.0 + t * 7.0, (t * 1.7).cos() * 700.0 - 200.0);
                    was = a.resized(grip, from, by, shape, &was);
                    let (w, h) = (was.at.width(), was.at.height());
                    assert!((w / shape - h).abs() <= 0.51, "{shape} by {grip:?}: {w}x{h}");
                    assert!(w >= LEAST.x * 1.5 && h >= LEAST.y * 1.5 - 1.0, "no less than it can be: {w}x{h}");
                    assert!(w <= 3840.0 && h <= 2088.5, "nor bigger than the screen: {w}x{h}");
                    if grip.x != 0 && grip.y != 0 {
                        let held = |g: i8, a: f32, b: f32, x: f32, y: f32| if g > 0 { (a - x).abs() < 0.01 } else { (b - y).abs() < 0.01 };
                        assert!(held(grip.x, was.at.min.x, was.at.max.x, from.min.x, from.max.x), "{grip:?}");
                        assert!(held(grip.y, was.at.min.y, was.at.max.y, from.min.y, from.max.y), "{grip:?}");
                    } else {
                        assert!(r(0.0, 0.0, 3840.0, 2088.0).expand(0.6).contains_rect(was.at), "it's still on the screen: {:?}", was.at);
                    }
                    assert!(was.at.min.x.fract() == 0.0 && was.at.min.y.fract() == 0.0 && w.fract() == 0.0 && h.fract() == 0.0);
                }
            }
        }
    }

    /// A corner that's pulled follows the hand, and the edge it comes to catches it.
    #[test]
    fn the_edge_thats_pulled_is_caught_too() {
        let mut a = his();
        a.pyr = None;
        let from = r(1000.0, 600.0, 960.0, 540.0);
        let grip = Grip { x: 1, y: 1 };
        let got = a.resized(grip, from, vec2(320.0, 180.0), WIDE, &Placed::free(from));
        assert_eq!(got.at, r(1000.0, 600.0, 1280.0, 720.0));
        // To 14 pixels short of the taskbar.
        let by = vec2((2088.0 - 14.0 - 1140.0) * WIDE, 2088.0 - 14.0 - 1140.0);
        let got = a.resized(grip, from, by, WIDE, &Placed::free(from));
        assert_eq!(got.at.max.y, 2088.0);
        assert_eq!(got.by(Side::Bottom).map(|c| c.to), Some(Thing::Screen));
        assert!((got.at.width() - got.at.height() * WIDE).abs() < 1.0);
        // By its right side, from the bottom edge: it grows upward, and stays on it.
        let low = r(300.0, 2088.0 - 540.0, 960.0, 540.0);
        let got = a.resized(Grip { x: 1, y: 0 }, low, vec2(400.0, 999.0), WIDE, &Placed::free(low));
        assert_eq!((got.at.min.x, got.at.max.y, got.at.width()), (300.0, 2088.0, 1360.0));
    }

    /// The screen that's shared turns another shape: about as big as it was, still in the corner it was in, and back to what it was after.
    #[test]
    fn another_shape_keeps_the_corner() {
        let a = his();
        let was = r(3840.0 - 960.0, 2088.0 - 540.0, 960.0, 540.0);
        let tall = a.reshaped(was, 9.0 / 16.0);
        assert_eq!(tall.max, was.max);
        assert_eq!(tall.size(), vec2(540.0, 960.0));
        assert_eq!(a.reshaped(tall, WIDE), was);
        // Stuck to Pyr by its right, and in line with its top.
        let pyr = a.pyr.unwrap();
        let by = r(pyr.min.x - 960.0, pyr.min.y, 960.0, 540.0);
        let made = a.reshaped(by, 16.0 / 10.0);
        assert_eq!((made.max.x, made.min.y), (pyr.min.x, pyr.min.y));
        assert!((made.area() / by.area() - 1.0).abs() < 0.01);
    }

    /// It opens beside Pyr where there's room, whole on the screen whatever corner Pyr's in.
    #[test]
    fn it_opens_beside_pyr() {
        let mut a = his();
        let free = a.screens[0].1;
        let at = |a: &Around, x: f32, y: f32| {
            let pyr = r(x, y, 510.0, 990.0);
            (pyr, a.beside(pyr, 960.0, WIDE))
        };
        for (x, y) in [(0.0, 0.0), (3330.0, 0.0), (0.0, 1098.0), (3330.0, 1098.0), (1600.0, 500.0), (900.0, 1300.0)] {
            let (pyr, got) = at(&a, x, y);
            assert!(free.contains_rect(got), "{x},{y}: {got:?}");
            assert!(!got.shrink(1.0).intersects(pyr), "not over it: {got:?}");
            assert_eq!(got.size(), vec2(960.0, 540.0));
            assert!(Stuck::of(got, pyr).is_some(), "it's stuck to it: {got:?}");
        }
        // No room for all of it on either side: smaller, and still beside it.
        a.screens = vec![(r(0.0, 0.0, 1920.0, 1080.0), r(0.0, 0.0, 1920.0, 1008.0))];
        let (pyr, got) = at(&a, 700.0, 0.0);
        assert_eq!((got.min.x, got.width()), (pyr.max.x, 710.0));
        // None at all: over it, as far off as it goes, and still whole.
        a.screens = vec![(r(0.0, 0.0, 800.0, 1000.0), r(0.0, 0.0, 800.0, 1000.0))];
        let (_, got) = at(&a, 150.0, 0.0);
        assert!(a.screens[0].1.contains_rect(got));
    }

    /// Left on a screen that's gone since, it isn't put there again.
    #[test]
    fn a_screen_thats_gone() {
        let mut a = his();
        let was = r(4500.0, 800.0, 960.0, 540.0);
        assert_eq!(a.again(was, WIDE), Some(was));
        a.screens.pop();
        assert_eq!(a.again(was, WIDE), None);
        // Half off the edge of one that's still there: it's the edge that's kept to.
        assert!(a.again(r(3400.0, 800.0, 960.0, 540.0), WIDE).is_some());
        assert_eq!(a.again(r(3800.0, 800.0, 960.0, 540.0), WIDE), None);
    }

    /// Stuck to Pyr, it goes where Pyr goes, whichever side it's on, and keeps its place along it as Pyr's made longer.
    #[test]
    fn it_goes_where_pyr_goes() {
        let pyr = r(2000.0, 400.0, 510.0, 990.0);
        let s = vec2(960.0, 540.0);
        for (at, side) in [
            (r(2000.0 - s.x, 500.0, s.x, s.y), Side::Left),
            (r(2510.0, 400.0, s.x, s.y), Side::Right),
            (r(2100.0, 400.0 - s.y, s.x, s.y), Side::Top),
            (r(1900.0, 1390.0, s.x, s.y), Side::Bottom),
        ] {
            let stuck = Stuck::of(at, pyr).unwrap();
            assert_eq!(stuck.side, side);
            assert_eq!(stuck.place(s, pyr), at);
            for by in [vec2(37.0, -12.0), vec2(-900.0, 333.0)] {
                assert_eq!(stuck.place(s, pyr.translate(by)), at.translate(by));
            }
        }
        // Their bottoms in line: so they stay when Pyr's made longer.
        let low = r(2510.0, 1390.0 - s.y, s.x, s.y);
        let stuck = Stuck::of(low, pyr).unwrap();
        let longer = Rect::from_min_max(pyr.min, pyr.max + vec2(0.0, 200.0));
        assert_eq!(stuck.place(s, longer).max.y, longer.max.y);
        // Near isn't stuck, nor is past its corner.
        assert_eq!(Stuck::of(r(2514.0, 500.0, s.x, s.y), pyr), None);
        assert_eq!(Stuck::of(r(2510.0, 1390.0, s.x, s.y), pyr), None);
    }

    /// Pyr's put against the edge it's on: it turns up on Pyr's other side; with no room there either, it's still whole on the screen.
    #[test]
    fn it_turns_to_pyrs_other_side() {
        let a = his();
        let s = vec2(960.0, 540.0);
        let stuck = Stuck { side: Side::Left, along: 0.0, from_end: false };
        let pyr = r(300.0, 400.0, 510.0, 990.0);
        let off = stuck.place(s, pyr);
        assert_eq!(a.turned(off, stuck, pyr), Some(r(810.0, 400.0, s.x, s.y)));
        let pyr = r(1500.0, 400.0, 510.0, 990.0);
        assert_eq!(a.turned(stuck.place(s, pyr), stuck, pyr), None);
        // Pyr low on the screen: it only has to go up a little, on the same side.
        let pyr = r(1500.0, 1700.0, 510.0, 990.0);
        assert_eq!(a.turned(stuck.place(s, pyr), stuck, pyr), Some(r(540.0, 2088.0 - 540.0, s.x, s.y)));
    }

    /// A leap's glided: it starts where it was, comes ever nearer, and is there within a fifth of a second.
    #[test]
    fn a_leap_is_glided() {
        let (was, now) = (r(28.0, 300.0, 960.0, 540.0), r(0.0, 300.0, 960.0, 540.0));
        let mut g = Glide::default();
        g.leapt(was, now);
        assert_eq!(g.shown(now), was);
        let mut last = 28.0;
        let mut frames = 0;
        while !g.done() {
            g.step(1.0 / 120.0, 0.030);
            let x = g.shown(now).min.x;
            assert!(x <= last && x >= 0.0);
            (last, frames) = (x, frames + 1);
        }
        assert_eq!(g.shown(now), now);
        assert!((8..24).contains(&frames), "{frames} frames");
        // On the way from one size to another it's in the same shape all along.
        g.leapt(r(100.0, 100.0, 300.0, 169.0), r(500.0, 200.0, 960.0, 540.0));
        while !g.done() {
            let s = g.shown(r(500.0, 200.0, 960.0, 540.0)).size();
            assert!((s.x / WIDE - s.y).abs() < 1.6, "{s:?}");
            g.step(1.0 / 120.0, 0.060);
        }
    }

    /// What's at the edge of the window takes it by that edge; near the ends of one, by the corner.
    #[test]
    fn what_its_taken_by() {
        let w = r(0.0, 0.0, 400.0, 225.0);
        let at = |x: f32, y: f32| Grip::at(pos2(x, y), w, 6.0, 16.0).map(|g| (g.x, g.y));
        assert_eq!(at(200.0, 100.0), None);
        assert_eq!(at(2.0, 100.0), Some((-1, 0)));
        assert_eq!(at(398.0, 100.0), Some((1, 0)));
        assert_eq!(at(200.0, 1.0), Some((0, -1)));
        assert_eq!(at(200.0, 224.0), Some((0, 1)));
        assert_eq!(at(3.0, 12.0), Some((-1, -1)));
        assert_eq!(at(390.0, 222.0), Some((1, 1)));
        assert_eq!(at(12.0, 223.0), Some((-1, 1)));
        assert_eq!(at(500.0, 100.0), None);
    }
}
