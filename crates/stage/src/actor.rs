//! Whoever stands beside the reels: one little film whose pieces go over into each other without a seam (0.18).
//!
//! Everyone has a few moods, and each mood a place all its pieces begin and end in, to the picture: how they stand there (round and round), what they do (once), and how they go over into another
//! mood (once, from the one's place to the other's). Between two of those there's nothing to see. What's left is somebody who's in the middle of standing there as they're wanted: they go home
//! first, back or on, whichever's sooner. That's their own movement, only quicker: two pieces more for each way they stand, of its very pictures, some way apart ([`Homes`]). They stand there till
//! they're at a picture the way home has too, and go on from that. How far apart those are goes by how much they move there: the packer measures how far the quickest of them (a hand, mostly) goes from one
//! picture to the next, and none goes further than [`GOES`] on the way home; the last few less and less. (By every twentieth picture, as it was at first, it was over in a tenth of a second; by every
//! fifth in his fury, as it was next, Zeus's hand went 94 dots in one picture, and by itself it goes 8.)
//!
//! A mood that's one picture is alive too: whoever's in it breathes and sways, that picture bent a little ([`Mood::sways`]), and stands straight again before they go on to anything else.
//!
//! (Blue, Dec 26, of the film of Zeus: "sometimes it looked like Zeus was skipping in the animation and they aren't always smooth". One film had been laid over another wherever the two happened to be, so he
//! was there twice for a tenth of a second; what he did was cut off by the next thing; and as it was played three times as fast to be in time, its pictures weren't made as fast as that.)

use std::collections::HashMap;

use egui::epaint::Vertex;
use egui::{Color32, ColorImage, Context, Mesh, Painter, Rect, Shape, TextureHandle, TextureOptions, pos2, vec2};

use crate::brush::{WHOLE, pic};
use crate::{Film, House};

/// A mood: the piece in which they stand there, and those in which they go over into each of the others (none: by way of another).
pub struct Mood {
    pub stands: &'static str,
    pub into: &'static [Option<&'static str>],
    /// Where that's one picture: how much they breathe and sway in it (1: somebody solid; 2: jelly; 0: not at all).
    pub sways: f32,
}

/// Something they do: the piece for it in each mood, and which of its pictures it's all about (he lets go, it hits).
pub struct Act(pub &'static [(&'static str, u64)]);

/// All that somebody can do.
pub struct Cast {
    /// Their film, by name.
    pub film: &'static str,
    /// Where each piece is in it, as the packer wrote it down: `{"pieces": {"stands1": [0, 300], …}, "homes": {"stands1": [2, [300, [0, 1, 3, …]], [319, [0, 2, 3, …]]], …}, "moves": {"stands1": 2.8, …}}`
    /// ([`Homes`]: how often one can set out, the way back and the way on; and how far the quickest of them goes from one picture to the next in each).
    pub pieces: &'static str,
    pub moods: &'static [Mood],
    pub acts: &'static [Act],
}

/// How many pictures a second all of it has.
const RATE: f64 = 60.0;

/// The ways home from how somebody stands there, back to its first picture or on to its end: where each is in the film, and how far from home each picture of it is, home first (in the film they're the other
/// way round, home last); and one can set out at every so many-th of those.
#[derive(Clone, Debug)]
struct Homes {
    every: usize,
    back: (u64, Vec<u64>),
    on: (u64, Vec<u64>),
}

/// How far the quickest of anybody may go from one picture to the next on their way home, in dots of their film.
#[cfg(test)]
pub(crate) const GOES: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum On {
    /// They stand there.
    Stands,
    /// The same, but only till so many pictures of it have gone by: from there they go home, in so many steps, back or on.
    Leaves { at: u64, from: u64, on: bool },
    /// On their way home from there, so many steps of it.
    Home { from: u64, on: bool },
    Does { act: usize },
    /// Going over into that mood.
    Turns { into: usize },
}

pub struct Actor {
    cast: &'static Cast,
    pieces: HashMap<String, (u64, u64)>,
    homes: HashMap<String, Homes>,
    film: Option<Option<Box<dyn Film>>>,
    tex: Option<TextureHandle>,
    pub mood: usize,
    /// The mood they're to be in as soon as there's time for it.
    wants: usize,
    on: On,
    /// Since when, and how fast.
    since: f64,
    speed: f64,
    /// What they're to do next, and when that's to come to what it's about.
    due: Option<(usize, f64)>,
    /// What they do has come to that; and when it last did.
    came: bool,
    came_at: f64,
    /// How much they were swaying as they set out for home.
    swayed: f32,
}

impl Actor {
    pub fn new(cast: &'static Cast) -> Actor {
        let v: serde_json::Value = serde_json::from_str(cast.pieces).expect("the pieces' list");
        let two = |p: &serde_json::Value| (p[0].as_u64().unwrap(), p[1].as_u64().unwrap());
        let pieces = v["pieces"].as_object().expect("the pieces").iter().map(|(k, p)| (k.clone(), two(p))).collect();
        let way = |h: &serde_json::Value| (h[0].as_u64().unwrap(), h[1].as_array().unwrap().iter().map(|o| o.as_u64().unwrap()).collect());
        let homes = v["homes"].as_object().map(|o| o.iter().map(|(k, h)| (k.clone(), Homes { every: h[0].as_u64().unwrap() as usize, back: way(&h[1]), on: way(&h[2]) })).collect()).unwrap_or_default();
        Actor { cast, pieces, homes, film: None, tex: None, mood: 0, wants: 0, on: On::Stands, since: 0.0, speed: 1.0, due: None, came: false, came_at: f64::NEG_INFINITY, swayed: 0.0 }
    }

    /// There's no film of them to be had: a still is what there is.
    pub fn filmless(&self) -> bool {
        matches!(self.film, Some(None))
    }

    fn piece(&self, name: &str) -> (u64, u64) {
        *self.pieces.get(name).unwrap_or_else(|| panic!("there's no {name}"))
    }

    /// The piece that's on: where it begins, and how many pictures it has.
    fn plays(&self) -> (u64, u64) {
        let m = &self.cast.moods[self.mood];
        self.piece(match self.on {
            On::Stands | On::Leaves { .. } | On::Home { .. } => m.stands,
            On::Does { act } => self.cast.acts[act].0[self.mood].0,
            On::Turns { into } => m.into[into].unwrap_or(m.stands),
        })
    }

    /// How many pictures have gone by since it began.
    fn gone(&self, now: f64) -> u64 {
        // (A hair over: a frame that's a picture's length after another is the next picture, whatever's lost in the sum.)
        ((now - self.since).max(0.0) * RATE * self.speed + 1e-6) as u64
    }

    /// The soonest way home from the `at`-th picture of how they stand there: how many more of it they stand till they set out, how many steps it takes, and whether that's on.
    fn way_home(&self, at: u64) -> (u64, u64, bool) {
        let (name, (_, long)) = (self.cast.moods[self.mood].stands, self.plays());
        if long == 1 {
            return (0, STRAIGHT, false);
        }
        // (With no way of its own, to the end of it.)
        let Some(h) = self.homes.get(name) else { return ((long - at) % long, 0, true) };
        // (A picture from there, they're as good as there.)
        if at <= 1 || long - at <= 1 {
            return (0, 0, at > long / 2);
        }
        let left = long - at;
        let back = h.back.1.iter().enumerate().step_by(h.every).find(|(_, o)| **o >= at).map(|(i, o)| (o - at, i as u64, false));
        let on = h.on.1.iter().enumerate().step_by(h.every).filter(|(_, o)| **o <= left).last().map(|(i, o)| (left - o, i as u64, true));
        back.into_iter().chain(on).min_by_key(|w| w.0 + w.1).unwrap_or((left, 0, true))
    }

    /// How much of their swaying there is just now: it comes by and by, and it's gone by the time they're home.
    fn swaying(&self, now: f64) -> f32 {
        let gone = ((now - self.since).max(0.0) * RATE) as f32;
        match self.on {
            On::Stands | On::Leaves { .. } => (gone / 40.0).min(1.0),
            On::Home { .. } => self.swayed * (1.0 - gone / STRAIGHT as f32).max(0.0),
            _ => 0.0,
        }
    }

    /// Which picture of the whole film is up.
    pub fn picture(&self, now: f64) -> u64 {
        let (first, long) = self.plays();
        let gone = self.gone(now);
        first + match self.on {
            On::Stands | On::Leaves { .. } => gone % long,
            On::Home { .. } if long == 1 => 0,
            On::Home { from, on } => {
                let Some(h) = self.homes.get(self.cast.moods[self.mood].stands) else { return first };
                let (piece, way) = if on { &h.on } else { &h.back };
                return piece + way.len() as u64 - 1 - from.saturating_sub(gone);
            }
            _ => gone.min(long - 1),
        }
    }

    fn goes(&mut self, on: On, now: f64, speed: f64) {
        (self.on, self.since, self.speed) = (on, now, speed);
    }

    /// Goes on as it was, at another pace.
    fn paces(&mut self, now: f64, speed: f64) {
        if (speed - self.speed).abs() > 1e-3 {
            (self.since, self.speed) = (now - (now - self.since) * self.speed / speed, speed);
        }
    }

    /// They're to be in this mood: they go over into it once there's time.
    pub fn feels(&mut self, mood: usize) {
        self.wants = mood.min(self.cast.moods.len() - 1);
    }

    /// It's somebody else who stands there from now on, or they're in another mood at once: a cut, for when it isn't seen (there's a flash over it).
    pub fn becomes(&mut self, mood: usize, now: f64) {
        self.mood = mood.min(self.cast.moods.len() - 1);
        (self.wants, self.due, self.came) = (self.mood, None, false);
        self.goes(On::Stands, now, 1.0);
    }

    /// They're to do that, and to come to what it's about at `when` (or as soon after as they can: [`left`](Actor::left)).
    pub fn does(&mut self, act: usize, when: f64) {
        self.due = Some((act, when));
    }

    /// They've something to do yet, or are at it.
    pub fn busy(&self) -> bool {
        self.due.is_some() || matches!(self.on, On::Does { .. }) && !self.came
    }

    /// How long ago what they did last came to what it was about.
    pub fn came_ago(&self, now: f64) -> f64 {
        now - self.came_at
    }

    /// They aren't in the mood they're to be in yet.
    pub fn turning(&self) -> bool {
        self.wants != self.mood
    }

    /// How long from an act's beginning till what it's about, at its own pace.
    fn takes(&self, act: usize) -> f64 {
        self.cast.acts[act].0[self.mood].1 as f64 / RATE
    }

    /// How long till what they do comes to what it's about (0: it has, or there's nothing).
    pub fn left(&self, now: f64) -> f32 {
        match (self.on, self.due) {
            (On::Does { act }, _) if !self.came => (self.since + self.takes(act) / self.speed - now).max(0.0) as f32,
            (_, Some((act, when))) => {
                let home = if self.on == On::Stands { self.way_home(self.gone(now) % self.plays().1) } else { (0, 0, false) };
                (when - now).max((home.0 + home.1) as f64 / RATE + self.takes(act) / HASTE) as f32
            }
            _ => 0.0,
        }
    }

    /// What goes by itself, on to `now`.
    pub fn steps(&mut self, now: f64) {
        for _ in 0..6 {
            let gone = self.gone(now);
            let long = self.plays().1;
            // (When they'd have to begin with what's due, from the mood's place.)
            let due = self.due.map(|(act, when)| when - self.takes(act));
            match self.on {
                On::Stands => {
                    let (wait, from, on) = if long == 1 && self.swaying(now) <= 0.05 { (0, 0, false) } else { self.way_home(gone % long) };
                    let home = (wait + from) as f64 / RATE;
                    if !due.is_some_and(|d| now + home >= d) && !self.may_turn(now + home, due) {
                        return;
                    }
                    if wait > 0 {
                        self.on = On::Leaves { at: gone + wait, from, on };
                    } else if from > 0 {
                        self.swayed = self.swaying(now);
                        self.goes(On::Home { from, on }, now, 1.0);
                    } else if !self.sets_out(now, due) {
                        return;
                    }
                }
                On::Leaves { at, from, on } => {
                    if gone < at {
                        return;
                    }
                    // (Just as that picture came up, whenever this is asked.)
                    self.goes(On::Home { from, on }, self.since + at as f64 / RATE, 1.0);
                }
                On::Home { from, .. } => {
                    if gone < from {
                        return;
                    }
                    if !self.sets_out(now, due) {
                        self.goes(On::Stands, now, 1.0);
                        return;
                    }
                }
                On::Does { act } => {
                    if !self.came && gone >= self.cast.acts[act].0[self.mood].1 {
                        (self.came, self.came_at) = (true, now);
                        self.paces(now, 1.0);
                    }
                    // (There's something else to be done already: they're quicker about the rest of this.)
                    if self.came {
                        self.paces(now, if self.due.is_some() { HASTE } else { 1.0 });
                    }
                    if self.gone(now) < long {
                        return;
                    }
                    if !self.sets_out(now, due) {
                        self.goes(On::Stands, now, 1.0);
                        return;
                    }
                }
                On::Turns { into } => {
                    if self.due.is_some() {
                        self.paces(now, HASTE);
                    }
                    if self.gone(now) < long {
                        return;
                    }
                    self.mood = into;
                    let due = self.due.map(|(act, when)| when - self.takes(act));
                    if !self.sets_out(now, due) {
                        self.goes(On::Stands, now, 1.0);
                        return;
                    }
                }
            }
        }
    }

    /// Whether there's time to go over into the mood they're to be in, before what's due.
    fn may_turn(&self, now: f64, due: Option<f64>) -> bool {
        self.wants != self.mood && due.is_none_or(|d| now + self.piece(self.turn().1).1 as f64 / RATE / HASTE <= d + 0.35)
    }

    /// The mood that's next on the shortest way to the one they're to be in, and the piece for it.
    fn turn(&self) -> (usize, &'static str) {
        let all = self.cast.moods;
        // (From where they're to be, back to where they are.)
        let (mut far, mut seen) = (vec![self.wants], vec![self.wants]);
        while !far.is_empty() {
            if let Some((into, piece)) = far.iter().find_map(|to| all[self.mood].into[*to].map(|p| (*to, p))) {
                return (into, piece);
            }
            far = (0..all.len()).filter(|m| !seen.contains(m) && far.iter().any(|to| all[*m].into[*to].is_some())).collect();
            seen.extend(&far);
        }
        panic!("there's no way from {} into {}", self.mood, self.wants)
    }

    /// They're in the mood's place: on to what's next from there. False: there's nothing, or not yet.
    fn sets_out(&mut self, now: f64, due: Option<f64>) -> bool {
        if self.may_turn(now, due) {
            self.goes(On::Turns { into: self.turn().0 }, now, 1.0);
            return true;
        }
        let Some((act, when)) = self.due else { return false };
        // (To be there just then they may be a little slower about it, or quicker.)
        let pace = self.takes(act) / (when - now).max(0.01);
        if pace < 0.8 {
            return false;
        }
        (self.due, self.came) = (None, false);
        self.goes(On::Does { act }, now, pace.min(HASTE));
        true
    }

    /// Their picture isn't on the graphics card any more. (Their film goes too: one that stands on a picture would never give that one again.)
    pub fn forgets(&mut self) {
        (self.tex, self.film) = (None, None);
    }

    /// Has the picture of them made that's wanted.
    pub fn films(&mut self, ctx: &Context, now: f64, house: &mut dyn House) {
        // (Nobody's seen them yet: they begin at the beginning. A film that's opened anywhere else has to be read up to there first, a good third of a second in which nobody stood there.)
        if self.film.is_none() && matches!(self.on, On::Stands) {
            self.since = now;
        }
        let n = self.picture(now);
        let Some(f) = self.film.get_or_insert_with(|| house.film(self.cast.film)) else { return };
        f.want(n);
        let (size, tex) = (f.size(), &mut self.tex);
        f.take(&mut |px| {
            let img = ColorImage { size, source_size: vec2(size[0] as f32, size[1] as f32), pixels: px.chunks_exact(4).map(|p| Color32::from_rgba_premultiplied(p[0], p[1], p[2], p[3])).collect() };
            match tex {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => *tex = Some(ctx.load_texture("whoever stands there", img, TextureOptions::LINEAR)),
            }
        });
    }

    /// Draws them in `r`, in this colour. False: there's no film of them here.
    pub fn draws(&self, p: &Painter, r: Rect, now: f64, tint: Color32) -> bool {
        let Some(t) = &self.tex else { return false };
        let k = if self.plays().1 == 1 { self.swaying(now) * self.cast.moods[self.mood].sways } else { 0.0 };
        if k > 0.001 { bent(p, t, r, now as f32, k, tint) } else { pic(p, t.id(), WHOLE, r.center(), r.size(), 0.0, tint) }
        true
    }
}

/// How much quicker they are where there's no time.
const HASTE: f64 = 1.6;
/// How many pictures it takes to stand straight again.
const STRAIGHT: u64 = 8;

/// The picture on a net that breathes and sways: the feet stay where they are, and the higher up the more it goes.
fn bent(p: &Painter, t: &TextureHandle, r: Rect, now: f32, k: f32, tint: Color32) {
    const N: (usize, usize) = (8, 14);
    let turn = |every: f32, from: f32| ((now / every + from) * std::f32::consts::TAU).sin();
    // (In a little quicker than out.)
    let breath = turn(3.4, 0.0) + 0.22 * turn(1.7, 0.1);
    let (lean, nod) = (turn(6.1, 0.3) + 0.4 * turn(2.9, 0.0), turn(3.4, 0.82));
    let mut m = Mesh::with_texture(t.id());
    for j in 0..=N.1 {
        for i in 0..=N.0 {
            let (u, v) = (i as f32 / N.0 as f32, j as f32 / N.1 as f32);
            let up = 1.0 - v;
            let x = (u - 0.5) * (1.0 + 0.010 * k * breath * (up * std::f32::consts::PI).sin()) + 0.5 + k * (0.0085 * lean * up.powf(1.6) + 0.004 * nod * up.powi(3));
            let y = 1.0 - up * (1.0 + 0.0085 * k * breath) - 0.003 * k * nod * up.powi(3) * (u - 0.5);
            m.vertices.push(Vertex { pos: pos2(r.left() + x * r.width(), r.top() + y * r.height()), uv: pos2(u, v), color: tint });
        }
    }
    let w = N.0 as u32 + 1;
    for j in 0..N.1 as u32 {
        for i in 0..N.0 as u32 {
            let a = j * w + i;
            m.indices.extend_from_slice(&[a, a + 1, a + w, a + 1, a + w + 1, a + w]);
        }
    }
    p.add(Shape::mesh(m));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::Dice;

    static CAST: Cast = Cast {
        film: "him",
        pieces: r#"{"pieces": {"stands1": [0, 300], "stands2": [345, 240], "stands3": [627, 240], "does1": [926, 82], "does2": [1008, 86], "does3": [1094, 88], "1to2": [1182, 54], "2to3": [1236, 54], "3to1": [1290, 54], "2to1": [1344, 54]},
            "homes": {"stands1": [2, [300, [0, 1, 3, 6, 10, 15, 21, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 124, 132, 140, 148, 156]], [324, [0, 2, 5, 9, 14, 20, 27, 35, 43, 51, 59, 67, 75, 83, 91, 99, 107, 115, 123, 131, 139]]],
            "stands2": [2, [585, [0, 1, 3, 6, 10, 15, 21, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 124, 132]], [606, [0, 1, 3, 6, 10, 15, 21, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 124, 132]]],
            "stands3": [1, [867, [0, 1, 2, 4, 6, 9, 12, 15, 19, 23, 27, 31, 36, 41, 46, 51, 55, 59, 62, 66, 70, 75, 80, 85, 90, 95, 100, 105, 110, 115, 120, 125]], [899, [0, 2, 4, 7, 10, 14, 18, 22, 27, 32, 37, 42, 47, 52, 57, 62, 67, 72, 77, 82, 87, 92, 97, 102, 107, 112, 117]]]}}"#,
        moods: &[
            Mood { stands: "stands1", into: &[None, Some("1to2"), None], sways: 0.0 },
            Mood { stands: "stands2", into: &[Some("2to1"), None, Some("2to3")], sways: 0.0 },
            Mood { stands: "stands3", into: &[Some("3to1"), None, None], sways: 0.0 },
        ],
        acts: &[Act(&[("does1", 34), ("does2", 36), ("does3", 36)])],
    };

    /// Which piece a picture's of, how far in it, and how long that is: one on a way home is a picture of how they stand there, and which; and how many steps from home it is, and how far apart they are there.
    fn of(a: &Actor, n: u64) -> (String, u64, u64, Option<(u64, u64)>) {
        for (k, h) in &a.homes {
            let long = a.piece(k).1;
            for (way, on) in [(&h.back, false), (&h.on, true)] {
                let many = way.1.len() as u64;
                if (way.0..way.0 + many).contains(&n) {
                    let i = (way.0 + many - 1 - n) as usize;
                    let (left, next) = (way.1[i], way.1[(i + 1).min(way.1.len() - 1)]);
                    return (k.clone(), if on { (long - left) % long } else { left }, long, Some((i as u64, (next - left).max(left - way.1[i.saturating_sub(1)]))));
                }
            }
        }
        let (k, p) = a.pieces.iter().find(|(_, p)| n >= p.0 && n < p.0 + p.1).unwrap();
        (k.clone(), n - p.0, p.1, None)
    }

    /// The place each piece begins in, and ends in.
    fn places(k: &str) -> (char, char) {
        let c: Vec<char> = k.chars().collect();
        if c.len() == 4 { (c[0], c[3]) } else { (*c.last().unwrap(), *c.last().unwrap()) }
    }

    /// Whatever's asked of them and whenever, on any screen: from one picture to the next they never jump. A piece is left at its end, and the next one's begun at its beginning in the same place; and somebody
    /// who's wanted in the middle of standing there goes home by the very pictures of that, a few at a step, from the one that was up.
    #[test]
    fn they_never_jump() {
        let mut d = Dice(7);
        let (mut acts, mut turns, mut homes) = (0, 0, 0);
        for round in 0..400 {
            let mut a = Actor::new(&CAST);
            let step = [1.0 / 60.0, 1.0 / 120.0, 1.0 / 144.0, 1.0 / 75.0][round % 4];
            let mut now = 0.0f64;
            let mut was = a.picture(now);
            let mut next = 0.3 + 3.0 * d.f() as f64;
            while now < 30.0 {
                now += step;
                if now >= next {
                    if d.f() < 0.7 { a.does(0, now + 0.2 + 1.2 * d.f() as f64) } else { a.feels(d.below(3)) }
                    next = now + if d.f() < 0.5 { 0.1 } else { 0.4 } + 2.0 * d.f() as f64;
                }
                a.steps(now);
                let is = a.picture(now);
                if is == was {
                    continue;
                }
                let ((k0, i0, long0, h0), (k1, i1, long1, h1)) = (of(&a, was), of(&a, is));
                if k0 == k1 {
                    let apart = i0.abs_diff(i1).min(long0 - i0.abs_diff(i1));
                    // (On the way home it's a step at a time; as they set out on it, from the picture that was up, and a step or a picture on.)
                    let most = h0.map_or(0, |h| h.1).max(h1.map_or(0, |h| h.1)) + if h0.is_some() && h1.is_some() { 0 } else { 3 };
                    homes += u32::from(h1.is_some() && h0.is_none());
                    assert!(apart <= most, "{k0}: {i0} to {i1} ({h0:?} {h1:?})");
                    if let (Some(a), Some(b)) = (h0, h1) {
                        assert_eq!(a.0, b.0 + 1, "{k0}: a step at a time, {i0} to {i1}");
                    }
                } else {
                    assert_eq!(places(&k0).1, places(&k1).0, "{k0} at {i0} into {k1} at {i1}");
                    let near = 3;
                    assert!((i0 <= near && k0.starts_with("stands") || i0 + near + 1 >= long0) && i1 <= 3 && long1 > 3, "{k0} at {i0} of {long0} into {k1} at {i1}");
                    acts += u32::from(k1.starts_with("does"));
                    turns += u32::from(k1.contains("to"));
                }
                was = is;
            }
        }
        assert!(acts > 2_500 && turns > 700 && homes > 2_500, "{acts} {turns} {homes}");
    }

    /// Asked a second ahead, as the game does, they come to it when it's wanted, to a frame or two; asked for at once, soon after; and what's left till then is so.
    #[test]
    fn they_are_in_time() {
        for start in 0..60 {
            let mut a = Actor::new(&CAST);
            let mut now = start as f64 * 0.09;
            a.steps(now);
            for (ahead, late) in [(1.05, 0.09), (0.75, 0.20), (0.0, 0.95)] {
                let when = now + ahead;
                a.does(0, when);
                let mut said = f64::MAX;
                while a.left(now) > 0.0 {
                    if ahead > 1.0 && matches!(a.on, On::Does { .. }) {
                        said = said.min(now + a.left(now) as f64);
                    }
                    now += 1.0 / 120.0;
                    a.steps(now);
                    assert!(now < when + 2.0, "it never came");
                }
                assert!((-0.02..=late + 0.01).contains(&(now - when)), "{start}: {ahead} ahead, {:.3} late", now - when);
                assert!(ahead < 1.0 || (said - now).abs() < 0.02, "it was said to be {said:.3}, and it was {now:.3}");
                // (It's all over before the next.)
                (0..240).for_each(|_| (now += 1.0 / 120.0, a.steps(now)).1);
                assert!(!a.busy());
            }
        }
    }

    /// Somebody who's one picture as they stand there: they're swaying, and straight by the time they do something; and that's in time too.
    #[test]
    fn they_stand_straight_first() {
        static ONE: Cast = Cast { film: "him", pieces: r#"{"pieces": {"stands": [0, 1], "strikes": [1, 90]}}"#, moods: &[Mood { stands: "stands", into: &[None], sways: 2.0 }], acts: &[Act(&[("strikes", 34)])] };
        let mut a = Actor::new(&ONE);
        let mut now = 5.0;
        a.steps(now);
        a.goes(On::Stands, now, 1.0);
        for _ in 0..200 {
            now += 1.0 / 60.0;
            a.steps(now);
        }
        assert_eq!((a.swaying(now), a.picture(now)), (1.0, 0));
        let when = now + 1.0;
        a.does(0, when);
        let mut last = 1.0f32;
        while a.left(now) > 0.0 {
            now += 1.0 / 60.0;
            let was = a.swaying(now - 1.0 / 60.0);
            a.steps(now);
            let is = a.swaying(now);
            assert!(was - is < 0.2, "from {was} to {is}");
            if a.picture(now) > 0 && last > 0.0 {
                last = 0.0;
                assert!(was < 0.15, "it begins with {was} of it");
            }
        }
        assert!(last == 0.0 && (now - when).abs() < 0.03, "{}", now - when);
    }

    /// Angry sooner or later whatever they've to do meanwhile, and calm again by the short way.
    #[test]
    fn they_get_into_the_mood() {
        let mut a = Actor::new(&CAST);
        let mut now = 0.0;
        let mut seen = vec![0];
        a.feels(2);
        for i in 0..1_200 {
            now += 1.0 / 60.0;
            if i % 99 == 0 && i < 900 {
                a.does(0, now + 1.05);
            }
            a.steps(now);
            if *seen.last().unwrap() != a.mood {
                seen.push(a.mood);
            }
            if i == 900 {
                assert_eq!(seen, [0, 1, 2]);
                a.feels(0);
            }
        }
        assert!(seen == [0, 1, 2, 0] && !a.turning());
    }
}
