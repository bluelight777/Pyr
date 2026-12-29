//! Whoever stands beside the reels: one little film whose pieces go over into each other without a seam (0.18).
//!
//! Everyone has a few moods, and each mood a place all its pieces begin and end in, to the picture: how they stand there (round and round), what they do (once), and how they go over into another
//! mood (once, from the one's place to the other's). Between two of those there's nothing to see. What's left is somebody who's in the middle of standing there as they're wanted: from every thirtieth picture
//! of that or so there's a little way home, made for it: from that very picture to the place in a quarter of a second or so, begun softly and ended softly ([`Home`]).
//!
//! What they do is played at the pace somebody does it at, ever: a wind-up that's seen, the hit, and all the time it takes them to come to rest. To be in time they begin sooner, they're never quicker about
//! it: so they've to be told in time ([`Actor::does`], as soon as it's known: the machine tells them of the beats to come). Somebody who's told too late comes late: what they do is waited for a moment, if
//! that's enough; and who can't be there in that lets it be, and it goes on without them. Then they rest.
//!
//! A mood that's one picture is alive too: whoever's in it breathes and sways, that picture bent a little ([`Mood::sways`]), and stands straight again before they go on to anything else.
//!
//! (Blue, Dec 26, of the film of Zeus: "sometimes it looked like Zeus was skipping in the animation and they aren't always smooth": one film had been laid over another wherever the two happened to be. And on
//! Dec 29, of all of them: "it looks like all the character animations are on fast forward", "it's too frantic looking". They were: two to five times as fast as they'd been filmed, to be in time within half a
//! second, and home through how they stand there at eight to twelve pictures a step.)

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

/// Something they do: the piece for it in each mood. (Which of its pictures it's all about, he lets go or it hits, is in their film's list.)
pub struct Act(pub &'static [&'static str]);

/// All that somebody can do.
pub struct Cast {
    /// Their film, by name.
    pub film: &'static str,
    /// Where each piece is in it, as the packer wrote it down: `{"pieces": {"stands1": [0, 300], …}, "homes": {"stands1": [[10, 300, 9], [40, 309, 12], …], …}, "keys": {"does1": 34, …}, "moves": {"stands1":
    /// 2.8, …}}` (the ways home: from which picture, where they are, how many pictures; which of its pictures each thing they do is about; and how far the quickest of them goes from one picture to the next in each).
    pub pieces: &'static str,
    pub moods: &'static [Mood],
    pub acts: &'static [Act],
    /// Which of those they do when a big win's celebrated that they weren't asked to be glad of in any other way (none: that's nothing to them, or they're told by themselves).
    pub joy: Option<usize>,
}

/// How many pictures a second all of it has.
const RATE: f64 = 60.0;

/// A way home: from which picture of how they stand there, where it is in the film, and how many pictures it has. (After the last of them they're in the mood's place.)
#[derive(Clone, Copy, Debug, PartialEq)]
struct Home {
    at: u64,
    first: u64,
    many: u64,
}

/// How they get to their place from the middle of standing there: how many more pictures of that, and then which way home (none: to the end of it, and that's their place).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Way {
    wait: u64,
    home: Option<Home>,
}

impl Way {
    /// How many pictures till they're there.
    fn long(&self) -> u64 {
        self.wait + self.home.map_or(0, |h| h.many)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum On {
    /// They stand there.
    Stands,
    /// The same, but only till so many pictures of it have gone by: from there they go home.
    Leaves { at: u64, home: Option<Home> },
    /// On their way home.
    Goes { home: Home },
    /// In their place, till it's time.
    Waits { till: f64 },
    Does { act: usize },
    /// That's done, and there's something else to be done already: they come to rest till that picture of it, and are off home from there.
    Rests { act: usize, home: Home },
    /// Going over into that mood.
    Turns { into: usize },
}

/// What they're to do next: when that's to come to what it's about; how much later it may, or they let it be; whether it's theirs to do, and waited for as long as that; and in which beat ([`ASIDE`]: in none).
#[derive(Clone, Copy, Debug)]
struct Due {
    act: usize,
    when: f64,
    late: f64,
    sure: bool,
    beat: u64,
}

/// What's in no beat of what's shown, but beside it.
pub(crate) const ASIDE: u64 = 0;
/// And from here on, what isn't told by the beats that are shown but by their own numbers (the young dragon's bites).
pub(crate) const OWN: u64 = 1 << 40;

impl Due {
    /// They'd only be glad of it: nothing's to be hurried for that, and nothing left out.
    fn glad(&self) -> bool {
        !self.sure && self.late >= LATE
    }
}

// (For the tests: whether anybody's waited for at all; when somebody was; what was theirs to do, and whether it's waited for; and what they did of that: in which beat, and how much later than it was wanted, or
// on it where the machine stood still for them till they came.)
#[cfg(test)]
thread_local! {
    pub(crate) static WAITS: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    pub(crate) static HELD: std::cell::RefCell<Vec<(f64, u64)>> = const { std::cell::RefCell::new(Vec::new()) };
    pub(crate) static ASKED: std::cell::RefCell<Vec<Asked>> = const { std::cell::RefCell::new(Vec::new()) };
    pub(crate) static BEATS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Whenever they were told of something: in which beat, how long before it's wanted, how long they'd need, and what they were at.
    pub(crate) static TOLD: std::cell::RefCell<Vec<(u64, f64, f64, String)>> = const { std::cell::RefCell::new(Vec::new()) };
    pub(crate) static TOOK: std::cell::RefCell<Vec<(f32, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
    pub(crate) static HITS: std::cell::RefCell<Vec<(u64, f64, &'static str, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// (For the tests: something that's theirs to do, and whether it's waited for; in which beat, and what that's called.)
#[cfg(test)]
#[derive(Clone, Debug)]
pub(crate) struct Asked {
    pub what: &'static str,
    pub waits: bool,
    pub beat: u64,
    pub of: String,
}

pub struct Actor {
    cast: &'static Cast,
    pieces: HashMap<String, (u64, u64)>,
    homes: HashMap<String, Vec<Home>>,
    keys: HashMap<String, u64>,
    film: Option<Option<Box<dyn Film>>>,
    tex: Option<TextureHandle>,
    pub mood: usize,
    /// The mood they're to be in as soon as there's time for it.
    wants: usize,
    /// How brisk they are about what they do: 1, as it's meant to be seen. (More where every spin's quick, because that was asked for: [`BRISK`].)
    pub brisk: f64,
    /// How much faster than that everything goes just now, because somebody's pressing for it: 1, it doesn't. (Who's winding up goes with it: else the hammer comes down a second after its thunder.)
    pub rush: f64,
    /// They're to be seen: there's room for them beside it, and a film of them. (Nobody's waited for else.)
    pub there: bool,
    /// How often it's been somebody else all at once ([`becomes`](Actor::becomes)): they haven't heard of anything yet.
    pub(crate) cuts: u32,
    on: On,
    /// Since when, and how fast.
    since: f64,
    speed: f64,
    due: Option<Due>,
    /// What they last set out for.
    at: Option<Due>,
    /// What they do has come to what it's about; and when it last did.
    came: bool,
    came_at: f64,
    /// How much they were swaying as they set out for home.
    swayed: f32,
    /// When it was last asked what goes by itself.
    seen: f64,
}

impl Actor {
    pub fn new(cast: &'static Cast) -> Actor {
        let v: serde_json::Value = serde_json::from_str(cast.pieces).expect("the pieces' list");
        let n = |v: &serde_json::Value| v.as_u64().unwrap();
        let pieces = v["pieces"].as_object().expect("the pieces").iter().map(|(k, p)| (k.clone(), (n(&p[0]), n(&p[1])))).collect();
        let ways = |h: &serde_json::Value| h.as_array().unwrap().iter().map(|h| Home { at: n(&h[0]), first: n(&h[1]), many: n(&h[2]) }).collect();
        let homes = v["homes"].as_object().map(|o| o.iter().map(|(k, h)| (k.clone(), ways(h))).collect()).unwrap_or_default();
        let keys = v["keys"].as_object().map(|o| o.iter().map(|(k, at)| (k.clone(), n(at))).collect()).unwrap_or_default();
        Actor { cast, pieces, homes, keys, film: None, tex: None, mood: 0, wants: 0, brisk: 1.0, rush: 1.0, there: true, cuts: 0, on: On::Stands, since: 0.0, speed: 1.0, due: None, at: None, came: false, came_at: f64::NEG_INFINITY, swayed: 0.0, seen: 0.0 }
    }

    /// (For the tests.) Whether they're glad with whoever plays, when a big win's celebrated.
    #[cfg(test)]
    pub(crate) fn joys(&self) -> bool {
        self.cast.joy.is_some()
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
        match self.on {
            On::Stands | On::Leaves { .. } | On::Waits { .. } => self.piece(m.stands),
            On::Goes { home } => (home.first, home.many),
            On::Does { act } | On::Rests { act, .. } => self.piece(self.cast.acts[act].0[self.mood]),
            On::Turns { into } => self.piece(m.into[into].unwrap_or(m.stands)),
        }
    }

    /// How many pictures have gone by since it began.
    fn gone(&self, now: f64) -> u64 {
        // (A hair over: a frame that's a picture's length after another is the next picture, whatever's lost in the sum.)
        ((now - self.since).max(0.0) * RATE * self.speed + 1e-6) as u64
    }

    /// When so many pictures of it have.
    fn after(&self, pictures: u64) -> f64 {
        self.since + pictures as f64 / RATE / self.speed
    }

    /// The ways to their place from the `at`-th picture of how they stand there, as they come.
    fn ways(&self, at: u64) -> Vec<Way> {
        let name = self.cast.moods[self.mood].stands;
        let long = self.piece(name).1;
        // (A picture from there, they're as good as there.)
        if long == 1 || at <= 1 {
            return vec![Way { wait: 0, home: None }];
        }
        let homes = self.homes.get(name).map_or(&[][..], |h| h);
        homes.iter().filter(|h| h.at >= at).map(|h| Way { wait: h.at + 1 - at, home: Some(*h) }).chain([Way { wait: long - at, home: None }]).collect()
    }

    /// The one to take, to be there in so many seconds: the last that is; or, if none is, the first that's there at all.
    fn way(&self, at: u64, secs: f64) -> Way {
        let (ways, most) = (self.ways(at), secs * RATE + 2.0);
        ways.iter().filter(|w| w.long() as f64 <= most).max_by_key(|w| w.long()).or(ways.iter().min_by_key(|w| w.long())).copied().expect("there's always the end of it")
    }

    /// How long at the soonest from its first picture, if they've only just begun to stand there.
    fn round(&self) -> f64 {
        self.ways(2).iter().map(Way::long).min().unwrap_or(0) as f64 / RATE + 2.0 / RATE
    }

    /// How much of their swaying there is just now: it comes by and by, and it's gone by the time they're home.
    fn swaying(&self, now: f64) -> f32 {
        let gone = ((now - self.since).max(0.0) * RATE) as f32;
        match self.on {
            On::Stands | On::Leaves { .. } => (gone / 40.0).min(1.0),
            On::Goes { .. } => self.swayed * (1.0 - gone / STRAIGHT as f32).max(0.0),
            _ => 0.0,
        }
    }

    /// Which picture of the whole film is up.
    pub fn picture(&self, now: f64) -> u64 {
        let (first, long) = self.plays();
        let gone = self.gone(now);
        first + match self.on {
            On::Stands | On::Leaves { .. } => gone % long,
            On::Waits { .. } => 0,
            On::Goes { .. } if long == STRAIGHT && first == self.piece(self.cast.moods[self.mood].stands).0 => 0,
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
        self.cuts += 1;
        self.goes(On::Stands, now, 1.0);
    }

    /// They're to do that in that `beat`, and to come to what it's about at `when`, or as soon after as they can ([`left`](Actor::left)), but by so much `late`r. The sooner they're told, the better: they need a
    /// second or two for most of it. False: they can't be there by then, and let it be.
    pub fn does(&mut self, beat: u64, act: usize, when: f64, late: f64, now: f64) -> bool {
        self.takes_on(Due { act, when, late, sure: true, beat }, now)
    }

    /// The same, but it's nothing that's waited for: who's something to do that is lets it be.
    pub fn would(&mut self, beat: u64, act: usize, when: f64, late: f64, now: f64) -> bool {
        !self.told() && self.takes_on(Due { act, when, late, sure: false, beat }, now)
    }

    /// That's what's due from now on, if they can still be in time for it.
    fn takes_on(&mut self, due: Due, now: f64) -> bool {
        let was = self.due.replace(due);
        let late = self.too_late(&due, now + self.home_in(now));
        #[cfg(test)]
        TOLD.with_borrow_mut(|t| {
            if due.beat != ASIDE && t.last().is_none_or(|t| t.0 != due.beat) {
                let at = match self.on {
                    On::Stands => "standing".into(),
                    On::Does { act } => format!("at {}{}", self.named(act), if self.came { ", done" } else { "" }),
                    On::Turns { .. } => "turning".into(),
                    _ => "on the way home".into(),
                };
                t.push((due.beat, due.when - now, self.home_in(now) + self.soon(&due), at));
            }
        });
        if late {
            self.due = was;
        }
        !late
    }

    /// They're glad of something that comes `when`: they do that, if they stand there with nothing on their mind and haven't only just done something. (Now and then: who's glad of everything all the time is a clown.)
    pub fn glad(&mut self, act: usize, when: f64, now: f64) {
        if self.idle() && self.came_ago(when) > RESTS {
            self.would(ASIDE, act, when, LATE, now);
        }
    }

    /// What's won has been celebrated for so long, and is for so much longer (`left`): who hasn't come round to being glad of it (they were in the middle of something) is glad now, once they're through with that
    /// and have had their rest. True: that's settled, one way or the other; else it's to be asked again.
    pub fn joins(&mut self, act: Option<usize>, on: f64, left: f64, now: f64) -> bool {
        let Some(act) = act.or(self.cast.joy) else { return true };
        if self.busy() {
            return self.due.or(self.at).is_some_and(|d| d.beat == ASIDE || d.act == act);
        }
        // (What they did just before it began was for this. And who's cheered since has.)
        let ago = self.came_ago(now);
        if ago > on && ago - on < RESTS / 2.0 || ago <= on && self.at.is_some_and(|d| d.act == act) {
            return true;
        }
        let when = now.max(self.came_at + RESTS);
        when >= now + left || self.would(ASIDE, act, when, (now + left - when).max(LATE), now)
    }

    /// The same at the end of it all, whatever they've just done: as soon as they've come to rest from that.
    pub fn bows(&mut self, act: usize, when: f64, now: f64) {
        if !self.busy() {
            self.would(ASIDE, act, when, LATE, now);
        }
    }

    /// What they've been told of in that beat comes at another time than that, and it's waited for them so long (0: not at all). (Who's set out for it already comes when they come: but that's how long.)
    pub fn moves(&mut self, beat: u64, when: f64, waited: f64) {
        for d in [&mut self.due, &mut self.at].into_iter().flatten().filter(|d| d.beat == beat) {
            (d.when, d.sure, d.late) = (when, waited > 0.0, if waited > 0.0 { waited } else { d.late });
        }
        #[cfg(test)]
        if self.came {
            HITS.with_borrow_mut(|h| h.last_mut().into_iter().filter(|h| h.0 == beat).for_each(|h| h.1 = self.came_at - when));
        }
    }

    /// What they've been told of under that number is wanted then, as it's reckoned now: it all goes faster just now, or takes its time again. (For somebody who goes by when it comes, and isn't told anew each time.)
    pub(crate) fn wanted(&mut self, beat: u64, when: f64) {
        for d in [&mut self.due, &mut self.at].into_iter().flatten().filter(|d| d.beat == beat) {
            d.when = when;
        }
    }

    /// It all goes at another pace from now on, and what they've set out for and are late for already takes them another while: that's waited for from now on.
    pub(crate) fn repaced(&mut self, now: f64) {
        if let Some(d) = self.at.as_mut().filter(|d| matches!(self.on, On::Does { .. }) && !self.came && d.when < now) {
            d.when = now;
        }
    }

    /// Nobody's looked for so long (the page was shut, or the PC had something else to do): they go on from where they were, as all the rest of it does.
    pub(crate) fn sleeps(&mut self, by: f64) {
        for t in [&mut self.since, &mut self.came_at, &mut self.seen] {
            *t += by;
        }
        for d in [&mut self.due, &mut self.at].into_iter().flatten() {
            d.when += by;
        }
        if let On::Waits { till } = &mut self.on {
            *till += by;
        }
    }

    /// What they've been told of is off, if they haven't set out for it yet.
    pub fn lets_be(&mut self) {
        self.due = None;
    }

    /// What that act is called, in the mood they're in.
    #[cfg(test)]
    pub(crate) fn named(&self, act: usize) -> &'static str {
        self.cast.acts[act].0[self.mood]
    }

    /// (For the tests.) That beat's on, and that's theirs in it.
    #[cfg(test)]
    pub(crate) fn asked(&self, cue: Option<crate::kit::Cue>, beat: u64, of: &dyn std::fmt::Debug) {
        let of: String = format!("{of:?}").chars().take_while(|c| c.is_alphanumeric()).collect();
        BEATS.with_borrow_mut(|b| b.push(of.clone()));
        if let Some(c) = cue {
            ASKED.with_borrow_mut(|a| a.push(Asked { what: self.named(c.act), waits: c.waited > 0.0, beat, of }));
        }
    }

    /// They've something to do yet, or are at it.
    pub fn busy(&self) -> bool {
        self.due.is_some() || matches!(self.on, On::Does { .. }) && !self.came
    }

    /// In which beat what they've still to begin with is.
    pub(crate) fn next(&self) -> Option<u64> {
        self.due.map(|d| d.beat)
    }

    /// They've begun with what's theirs in that beat.
    pub(crate) fn began(&self, beat: u64) -> bool {
        self.at.is_some_and(|d| d.beat == beat) && matches!(self.on, On::Does { .. } | On::Rests { .. })
    }

    /// Something of the `nth` beat, or of one before it, is still to be done, and that comes first: it isn't waited for, but it's their moment. (Where the next thing is waited for, only if they can come to that as
    /// well `by` then.)
    pub(crate) fn first(&self, nth: u64, act: usize, by: Option<f64>) -> bool {
        self.due.filter(|d| (ASIDE + 1..=nth).contains(&d.beat)).is_some_and(|d| {
            by.is_none_or(|by| d.when + self.rest(d.act) + self.till(self.key(act) as f64, HASTE) <= by)
        })
    }

    /// They're about to be glad of something, and there's time for that and for the other thing as well, till `by`.
    pub(crate) fn both(&self, act: usize, by: f64, now: f64) -> bool {
        self.due.filter(|d| !d.sure || d.beat == ASIDE).is_some_and(|d| d.when.max(now + self.home_in(now) + self.soon(&d)) + self.rest(d.act) + self.till(self.key(act) as f64, HASTE) <= by)
    }

    /// How long they need from what an act's about till they're in their place again, where there's something else to be done: by the first way home there is out of it, or to its end.
    fn rest(&self, act: usize) -> f64 {
        let (key, long, fast) = (self.key(act), self.piece(self.cast.acts[act].0[self.mood]).1, RATE * self.brisk.max(SOONER));
        self.outs(act).iter().filter(|h| h.at >= key).map(|h| (h.at + 1 - key) as f64 / fast + h.many as f64 / RATE).fold((long - key) as f64 / fast, f64::min)
    }

    /// They've been told of something that's to be done, and haven't begun with it.
    pub fn told(&self) -> bool {
        self.due.is_some_and(|d| d.sure)
    }

    /// They stand there, with nothing on their mind.
    pub fn idle(&self) -> bool {
        self.due.is_none() && !matches!(self.on, On::Does { .. } | On::Rests { .. } | On::Turns { .. })
    }

    /// How long ago what they did last came to what it was about.
    pub fn came_ago(&self, now: f64) -> f64 {
        now - self.came_at
    }

    /// They aren't in the mood they're to be in yet.
    pub fn turning(&self) -> bool {
        self.wants != self.mood
    }

    /// What's theirs in that beat, if they haven't come to what it's about yet; and when they do, at the soonest from when it's wanted, if they're no quicker than that about the rest of it.
    fn theirs(&self, beat: u64, haste: f64, now: f64) -> Option<(Due, f64)> {
        let at = self.at.filter(|d| matches!(self.on, On::Does { .. }) && !self.came && d.beat == beat);
        let there = |d: Due| if d.sure { d.when.clamp(now + self.till(self.before(d.act, now), haste), now + self.till(self.before(d.act, now), LINGERS)) } else { self.after(self.key(d.act)) };
        at.map(|d| (d, there(d))).or_else(|| self.due.filter(|d| d.beat == beat).map(|d| (d, d.when.max(now + self.home_in(now) + self.soon(&d)))))
    }

    /// How long till what they do in that beat comes to what it's about (0: it has, or they don't do anything, or nobody's to be seen).
    pub fn left(&self, beat: u64, now: f64) -> f32 {
        if !self.there {
            return 0.0;
        }
        self.theirs(beat, self.haste(), now).map_or(0.0, |(_, there)| (there - now).max(0.0) as f32)
    }

    /// What's shown waits for them to come to what's theirs in that beat, but for so much of it (in seconds). Not for longer than they've been told, though: if they won't be there by then it goes on without
    /// them, and not only then but at once; and they let it be. Nor if it's been long `enough`, and they haven't even begun: who has is there in a moment. And nobody waits for somebody who isn't to be seen.
    /// (`own`: what comes then goes at its own pace, whatever's being pressed on just now. So it's for that how near they are to it; and they may be there sooner, if they're hurried.)
    pub fn waited(&mut self, beat: u64, but: f32, enough: bool, own: bool, now: f64) -> bool {
        let Some((d, there)) = self.theirs(beat, self.haste(), now) else { return false };
        if self.theirs(beat, if own { HASTE } else { self.haste() }, now).is_none_or(|(_, there)| there - now <= but as f64) {
            return false;
        }
        let begun = self.due.is_none_or(|d| d.beat != beat);
        let waits = self.there && (begun || !enough) && d.sure && there <= d.when + d.late + 0.02;
        #[cfg(test)]
        let waits = waits && WAITS.get();
        if !waits && self.due.is_some_and(|d| d.beat == beat) {
            self.due = None;
        }
        // (It stands still from when it was wanted: up to there it's no longer than it is.)
        #[cfg(test)]
        if waits && now > d.when - but as f64 {
            HELD.with_borrow_mut(|h| h.push((now, beat)));
        }
        waits
    }

    /// Which picture of it something they do is all about.
    fn key(&self, act: usize) -> u64 {
        self.key_in(act, self.mood)
    }

    /// The same, of how they do it in that mood.
    fn key_in(&self, act: usize, mood: usize) -> u64 {
        let piece = self.cast.acts[act].0[mood];
        *self.keys.get(piece).unwrap_or_else(|| panic!("the film doesn't say what {piece} is about"))
    }

    /// How long from an act's beginning till what it's about.
    fn takes(&self, act: usize) -> f64 {
        self.takes_in(act, self.mood)
    }

    fn takes_in(&self, act: usize, mood: usize) -> f64 {
        self.key_in(act, mood) as f64 / RATE / self.brisk
    }

    /// And how long at the least, for what's theirs to do: with the wind-up as quick as it may be ([`HASTE`]).
    fn soon(&self, d: &Due) -> f64 {
        if d.sure { self.till(self.key(d.act) as f64, HASTE) } else { self.takes(d.act) }
    }

    /// So many pictures before what it's about, how long that is if they're so much quicker about the wind-up. (The blow itself, the last [`BLOW`] of them, keeps its pace.)
    fn till(&self, left: f64, quicker: f64) -> f64 {
        let blow = left.min(BLOW);
        ((left - blow) / quicker + blow) / RATE / self.brisk
    }

    /// How many pictures it is from here to what they're doing is about.
    fn before(&self, act: usize, now: f64) -> f64 {
        (self.key(act) as f64 - (now - self.since).max(0.0) * RATE * self.speed).max(0.0)
    }

    /// How much quicker at the most they are about a wind-up they've begun with.
    fn haste(&self) -> f64 {
        HASTE.max(self.rush)
    }

    /// The pace for the wind-up, so that it comes to what it's about just as that's wanted.
    fn winds_up(&self, d: &Due, now: f64) -> f64 {
        let left = self.before(d.act, now);
        let time = d.when - now - self.till(left.min(BLOW), 1.0);
        if left <= BLOW {
            self.brisk
        } else if time <= 0.0 {
            self.brisk * self.haste()
        } else {
            ((left - BLOW) / RATE / time).clamp(self.brisk * LINGERS, self.brisk * self.haste())
        }
    }

    /// How long at the soonest till they're in their mood's place, with nothing left of what they're at.
    fn home_in(&self, now: f64) -> f64 {
        let (gone, long) = ((now - self.since).max(0.0) * RATE * self.speed, self.plays().1);
        match self.on {
            On::Stands if long == 1 => if self.swaying(now) > 0.05 { STRAIGHT as f64 / RATE } else { 0.0 },
            On::Stands => {
                // (In the middle of something longer they're a little quicker about the rest of that, for what's theirs to do: `steps`.)
                let fast = if self.told() { SOONER } else { 1.0 };
                let secs = |w: &Way| (if w.wait > 12 { w.wait as f64 / fast } else { w.wait as f64 } + (w.long() - w.wait) as f64) / RATE;
                self.ways(self.gone(now) % long).iter().map(secs).reduce(f64::min).unwrap_or(0.0)
            }
            On::Leaves { at, home } => (at as f64 - gone).max(0.0) / RATE / self.speed + home.map_or(0, |h| h.many) as f64 / RATE,
            On::Rests { home, .. } => (home.at as f64 + 1.0 - gone).max(0.0) / RATE / self.speed + home.many as f64 / RATE,
            On::Waits { .. } => 0.0,
            On::Does { act } => {
                // (To what it's about as it goes; and from there on a little quicker, if there's something else to be done, and by the first way home there is out of it: `steps`.)
                let (key, next) = (self.key(act) as f64, self.due.filter(|d| !d.glad()));
                let (till, from) = ((key - gone).max(0.0) / RATE / self.speed, gone.max(key));
                let fast = RATE * if next.is_some() { self.brisk.max(SOONER) } else { self.brisk };
                let out = self.outs(act).iter().filter(|h| next.is_some_and(|d| d.sure) && h.at as f64 >= from).map(|h| (h.at as f64 + 1.0 - from) / fast + h.many as f64 / RATE);
                till + out.fold((long as f64 - from).max(0.0) / fast, f64::min)
            }
            _ => (long as f64 - gone).max(0.0) / RATE / self.speed,
        }
    }

    /// The ways home out of something they do.
    fn outs(&self, act: usize) -> &[Home] {
        self.homes.get(self.cast.acts[act].0[self.mood]).map_or(&[][..], |h| h)
    }

    /// Somebody who's in their place then would be too late with that for it to be worth it.
    fn too_late(&self, d: &Due, there: f64) -> bool {
        there + self.soon(d) > d.when + d.late
    }

    /// What goes by itself, on to `now`.
    pub fn steps(&mut self, now: f64) {
        let dt = (now - self.seen).clamp(0.0, 0.1);
        self.seen = now;
        for _ in 0..8 {
            let (gone, long) = (self.gone(now), self.plays().1);
            match self.on {
                On::Stands | On::Leaves { .. } => {
                    if let On::Leaves { at, home } = self.on {
                        if gone < at {
                            return;
                        }
                        // (Just as that picture came up, whenever this is asked.)
                        let then = self.after(at);
                        match home {
                            Some(home) => self.goes(On::Goes { home }, then, 1.0),
                            None if !self.sets_out(then, now) => return,
                            None => {}
                        }
                        continue;
                    }
                    let soonest = now + self.home_in(now);
                    if self.due.is_some_and(|d| self.too_late(&d, soonest)) {
                        self.due = None;
                    }
                    // When they're to be in their place: as soon as they can, to go over into another mood; and for what's due, in time for it.
                    let by = if self.may_turn(soonest) { now } else if let Some(d) = self.due { d.when - self.takes(d.act) } else { return self.eases(now, 1.0, dt) };
                    if long == 1 {
                        if soonest < by {
                            return;
                        }
                        self.swayed = self.swaying(now);
                        let first = self.plays().0;
                        if self.swayed > 0.05 {
                            self.goes(On::Goes { home: Home { at: 0, first, many: STRAIGHT } }, now, 1.0);
                        } else if !self.sets_out(now, now) {
                            return;
                        }
                        continue;
                    }
                    let way = self.way(gone % long, by - now);
                    // (In the middle of something longer, a sip or a stretch: they're a little quicker about the rest of that, if they'd be late.)
                    let late = now + way.long() as f64 / RATE - by;
                    self.eases(now, if late > 0.15 && way.wait > 12 && self.due.is_some_and(|d| !d.glad()) { (1.0 + late / (way.wait as f64 / RATE)).min(SOONER) } else { 1.0 }, dt);
                    if way.wait > 6 {
                        return;
                    }
                    let gone = self.gone(now);
                    self.on = On::Leaves { at: gone + way.wait, home: way.home };
                }
                On::Goes { .. } => {
                    if gone < long {
                        return;
                    }
                    if !self.sets_out(self.after(long), now) {
                        return;
                    }
                }
                On::Waits { till } => {
                    // (Something else, meanwhile, or sooner.)
                    let by = self.due.map_or(now, |d| d.when - self.takes(d.act));
                    if now < till.min(by) && !self.may_turn(now) {
                        return;
                    }
                    if !self.sets_out(now, now) {
                        return;
                    }
                }
                On::Does { act } => {
                    let key = self.key(act);
                    if !self.came && gone >= key {
                        (self.came, self.came_at) = (true, self.after(key));
                        #[cfg(test)]
                        if let Some(d) = self.at {
                            let stood = d.sure && HELD.with_borrow(|h| h.last().is_some_and(|t| t.1 == d.beat && now - t.0 < 0.05));
                            HITS.with_borrow_mut(|h| h.push((d.beat, if stood { 0.0 } else { self.came_at - d.when }, self.named(d.act), d.sure)));
                        }
                    }
                    // (There's something else to be done already: they're a little quicker about coming to rest.)
                    let next = self.due.is_some_and(|d| !d.glad());
                    if self.came {
                        self.eases(now, if next { self.brisk.max(SOONER) } else { self.brisk }, dt);
                    } else if let Some(d) = self.at.filter(|d| d.sure) {
                        self.eases(now, self.winds_up(&d, now), dt);
                    }
                    let gone = self.gone(now);
                    // (And off as soon as there's a way home from it.)
                    if self.came && self.told() {
                        if let Some(home) = self.outs(act).iter().find(|h| h.at >= gone).copied() {
                            self.on = On::Rests { act, home };
                            continue;
                        }
                    }
                    if gone < long {
                        return;
                    }
                    if !self.sets_out(self.after(long), now) {
                        return;
                    }
                }
                On::Rests { home, .. } => {
                    if gone <= home.at {
                        return;
                    }
                    let then = self.after(home.at + 1);
                    self.goes(On::Goes { home }, then, 1.0);
                }
                On::Turns { into } => {
                    if gone < long {
                        return;
                    }
                    let then = self.after(long);
                    self.mood = into;
                    if !self.sets_out(then, now) {
                        return;
                    }
                }
            }
        }
    }

    /// Another pace, by and by. (Sooner where it's all being pressed on, and as that's over.)
    fn eases(&mut self, now: f64, to: f64, dt: f64) {
        let by = if self.rush > 1.0 || self.speed > self.brisk * SOONER + 0.01 { 12.0 } else { 4.0 } * dt;
        self.paces(now, to.clamp(self.speed - by, self.speed + by));
    }

    /// Whether there's time to go over into the mood they're to be in, before what's due.
    fn may_turn(&self, now: f64) -> bool {
        self.wants != self.mood && self.due.is_none_or(|d| d.glad() || now + self.piece(self.turn().1).1 as f64 / RATE / self.brisk + self.takes_in(d.act, self.wants) <= d.when + 0.35)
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

    /// They've been in the mood's place since `then`: on to what's next from there. False: that's to stand there, or to wait a moment.
    fn sets_out(&mut self, then: f64, now: f64) -> bool {
        // (A frame that took long isn't made up for: they'd skip.)
        let then = if now - then > 0.1 { now } else { then };
        if self.may_turn(then) {
            self.goes(On::Turns { into: self.turn().0 }, then, self.brisk);
            return true;
        }
        if self.due.is_some_and(|d| self.too_late(&d, then)) {
            self.due = None;
        }
        let Some(d) = self.due else {
            self.goes(On::Stands, then, 1.0);
            return false;
        };
        let by = d.when - self.takes(d.act);
        if then >= by - 0.5 / RATE {
            (self.due, self.at, self.came) = (None, Some(d), false);
            self.goes(On::Does { act: d.act }, then, self.brisk);
            return true;
        }
        // (There's time to stand there for a bit; or it's a moment, and they wait for it.)
        self.goes(if then + self.round() <= by + 0.05 { On::Stands } else { On::Waits { till: by } }, then, 1.0);
        false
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
        let one = self.piece(self.cast.moods[self.mood].stands).1 == 1;
        let k = if one { self.swaying(now) * self.cast.moods[self.mood].sways } else { 0.0 };
        if k > 0.001 { bent(p, t, r, now as f32, k, tint) } else { pic(p, t.id(), WHOLE, r.center(), r.size(), 0.0, tint) }
        true
    }
}

/// How brisk they are where every spin's quick.
pub(crate) const BRISK: f64 = 1.5;
/// How much quicker they are at the most about the rest of a sip, a stretch or a settling, if they're wanted meanwhile.
const SOONER: f64 = 1.6;
/// How much quicker they are at the most about winding up for what's theirs to do, if that comes sooner than they'd be there; how slow at the most, if it comes later than it looked; and how many
/// pictures the blow itself is, that keeps its pace.
const HASTE: f64 = 1.2;
const LINGERS: f64 = 0.5;
const BLOW: f64 = 15.0;
/// How much later than it was wanted something may come that's nothing to what's on the reels: they're only glad.
pub(crate) const LATE: f64 = 1.5;
/// How long they rest after something they did before they're glad of the next thing.
pub(crate) const RESTS: f64 = 5.0;
/// How many pictures it takes to stand straight again.
const STRAIGHT: u64 = 8;

/// How far the quickest of anybody may go from one picture to the next on their way home, in dots of their film: that's nobody's hurry.
#[cfg(test)]
pub(crate) const HOMEWARD: f64 = 20.0;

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

    // (In the middle of the first of them they've a sip, and there's no way home from that. And in the second mood there's one out of the middle of coming to rest from what they do.)
    static CAST: Cast = Cast {
        film: "him",
        pieces: r#"{"pieces": {"stands1": [0, 300], "stands2": [352, 240], "stands3": [628, 240], "does1": [900, 172], "does2": [1072, 166], "does3": [1238, 158], "1to2": [1396, 104], "2to3": [1500, 104], "3to1": [1604, 104], "2to1": [1708, 104]},
            "keys": {"does1": 72, "does2": 66, "does3": 60},
            "homes": {"stands1": [[10, 300, 8], [40, 308, 10], [70, 318, 12], [220, 330, 12], [250, 342, 10]], "stands2": [[10, 592, 8], [60, 600, 10], [120, 610, 10], [180, 620, 8]], "stands3": [[30, 868, 10], [90, 878, 12], [150, 890, 10]], "does2": [[90, 1812, 10], [110, 1822, 8]]}}"#,
        moods: &[
            Mood { stands: "stands1", into: &[None, Some("1to2"), None], sways: 0.0 },
            Mood { stands: "stands2", into: &[Some("2to1"), None, Some("2to3")], sways: 0.0 },
            Mood { stands: "stands3", into: &[Some("3to1"), None, None], sways: 0.0 },
        ],
        acts: &[Act(&["does1", "does2", "does3"])],
        joy: None,
    };

    /// Which piece a picture's of, how far in it, and how long that is; on a way home: from which picture that is.
    fn of(a: &Actor, n: u64) -> (String, u64, u64, Option<u64>) {
        for (k, all) in &a.homes {
            if let Some(h) = all.iter().find(|h| (h.first..h.first + h.many).contains(&n)) {
                return (k.clone(), n - h.first, h.many, Some(h.at));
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

    /// (Dec 29) Where there's no room for them beside it, or no film of them, nothing goes by when they'd be there, and nothing waits for that.
    #[test]
    fn who_isnt_to_be_seen_isnt_on_their_way() {
        for there in [true, false] {
            let mut a = Actor::new(&CAST);
            a.there = there;
            a.steps(0.0);
            assert!(a.does(2, 0, 0.5, 2.0, 0.0));
            assert_eq!((a.left(2, 0.1) > 0.5, a.waited(2, 0.0, false, false, 0.1)), (there, there));
        }
    }

    /// Whatever's asked of them and whenever, on any screen: from one picture to the next they never jump. A piece is left at its end, and the next one's begun at its beginning in the same place; and somebody
    /// who's wanted in the middle of standing there goes home by the way there is from the very picture that was up.
    #[test]
    fn they_never_jump() {
        let mut d = Dice(7);
        let (mut acts, mut turns, mut homes) = (0, 0, 0);
        for round in 0..400 {
            let mut a = Actor::new(&CAST);
            let step = [1.0 / 60.0, 1.0 / 120.0, 1.0 / 144.0, 1.0 / 75.0][round % 4];
            a.brisk = if round % 5 == 0 { BRISK } else { 1.0 };
            let mut now = 0.0f64;
            let mut was = a.picture(now);
            let mut next = 0.3 + 3.0 * d.f() as f64;
            while now < 60.0 {
                now += step;
                if now >= next {
                    match d.f() {
                        x if x < 0.4 => _ = a.does(1, 0, now + 0.2 + 3.0 * d.f() as f64, [f64::INFINITY, 0.4][round % 3 / 2], now),
                        x if x < 0.6 => _ = a.would(1, 0, now + 1.5 * d.f() as f64, [LATE, 0.4][round % 2], now),
                        x if x < 0.7 => a.moves(1, now + 2.0 * d.f() as f64, 0.4),
                        _ => a.feels(d.below(3)),
                    }
                    next = now + if d.f() < 0.5 { 0.1 } else { 0.4 } + 4.0 * d.f() as f64;
                }
                a.steps(now);
                let is = a.picture(now);
                if is == was {
                    continue;
                }
                // (A frame's never more than two pictures on, or three where they're quicker about the rest of something.)
                const NEAR: u64 = 3;
                let ((k0, i0, long0, h0), (k1, i1, long1, h1)) = (of(&a, was), of(&a, is));
                let what = format!("{k0} at {i0} of {long0} ({h0:?}) into {k1} at {i1} of {long1} ({h1:?})");
                match (h0, h1) {
                    // Out of how they stand there, from the picture it's made from.
                    (None, Some(at)) => {
                        homes += 1;
                        assert!(k0 == k1 && i0 <= at && at - i0 <= NEAR && i1 <= NEAR, "{what}");
                    }
                    // And home: into whatever begins there.
                    (Some(_), None) => assert!(i0 + NEAR + 1 >= long0 && i1 <= NEAR && places(&k0).1 == places(&k1).0, "{what}"),
                    (Some(a), Some(b)) => assert!(a == b && i1 > i0 && i1 - i0 <= NEAR, "{what}"),
                    (None, None) if k0 == k1 && i1 > i0 => assert!(i1 - i0 <= NEAR, "{what}"),
                    // (Round again; or a picture or two back to where it begins, as good as there.)
                    (None, None) => assert!((i0 + NEAR + 1 >= long0 || k0.starts_with("stands") && i0 <= 1) && i1 <= NEAR && places(&k0).1 == places(&k1).0, "{what}"),
                }
                acts += u32::from(k0 != k1 && k1.starts_with("does"));
                turns += u32::from(k0 != k1 && k1.contains("to"));
                was = is;
            }
        }
        assert!(acts > 2_000 && turns > 1_500 && homes > 2_000, "{acts} {turns} {homes}");
    }

    /// (Dec 29: "it looks like all the character animations are on fast forward", "it's too frantic looking".) Nobody's ever hurried: a wind-up's a fifth quicker than it was made at the most, however late
    /// they've been told, and what they do at the end of it is as quick as it was made; what's left of a sip as they're wanted, and coming to rest with something else to do, is a little quicker, and that's all.
    #[test]
    fn nobodys_on_fast_forward() {
        let mut d = Dice(11);
        let (mut seen, mut now, mut began) = (0, 0.0f64, 0.0);
        let mut a = Actor::new(&CAST);
        while now < 4_000.0 {
            now += 1.0 / 120.0;
            if d.f() < 0.004 {
                if d.f() < 0.6 { _ = a.does(1, 0, now + 2.0 * d.f() as f64, f64::INFINITY, now) } else { a.feels(d.below(3)) }
            }
            let (came, was) = (a.came, a.on);
            a.steps(now);
            assert!(a.speed <= SOONER + 1e-9 && a.speed >= LINGERS - 1e-9, "{:?} at {}", a.on, a.speed);
            match a.on {
                On::Does { act } if !a.came => {
                    if came || !matches!(was, On::Does { .. }) {
                        began = now;
                    }
                    assert!(a.speed <= HASTE + 1e-9 && (a.before(act, now) > 8.0 || (0.75..=1.05).contains(&a.speed)), "{} of them before it, at {}", a.before(act, now), a.speed);
                }
                On::Does { act } if !came => {
                    let (took, long) = (a.came_at - began, a.key(act) as f64 / 60.0);
                    assert!(took >= long / HASTE - 0.01 && took <= long / LINGERS, "{took} for {long}");
                    seen += 1;
                }
                On::Turns { .. } | On::Goes { .. } => assert_eq!(a.speed, 1.0),
                _ => {}
            }
        }
        assert!(seen > 800, "{seen}");
    }

    /// Told two seconds and a half ahead they come to it when it's wanted, to a frame or two, wherever they were; told later, as soon as they can; and what's left till then is so.
    #[test]
    fn they_are_in_time() {
        for start in 0..100 {
            let mut a = Actor::new(&CAST);
            let mut now = 0.0;
            while now < start as f64 * 0.05 {
                now += 1.0 / 120.0;
                a.steps(now);
            }
            // (A sip of theirs is two seconds and a half: who's just begun with it is that much later at the worst.)
            let sips = (72..220).contains(&(a.gone(now) % 300));
            for (ahead, late) in [(2.6, if sips { 1.2 } else { 0.03 }), (1.6, 0.6), (0.0, 2.2)] {
                let when = now + ahead;
                a.does(1, 0, when, f64::INFINITY, now);
                let mut said = f64::MAX;
                while a.left(1, now) > 0.0 {
                    if matches!(a.on, On::Does { .. }) {
                        said = said.min(now + a.left(1, now) as f64);
                    }
                    now += 1.0 / 120.0;
                    a.steps(now);
                    assert!(now < when + 4.0, "it never came");
                }
                assert!((-0.02..=late + 0.01).contains(&(now - when)), "{start}: {ahead} ahead, {:.3} late", now - when);
                assert!((said - now).abs() < 0.02, "it was said to be {said:.3}, and it was {now:.3}");
                // (It's all over before the next, and they've not begun with a sip.)
                (0..310).for_each(|_| (now += 1.0 / 120.0, a.steps(now)).1);
                assert!(!a.busy());
            }
        }
    }

    /// What it's for comes at another time than they were told, and they've begun already: they take their time over the wind-up, or are a little quicker about it, and it still lands on it.
    #[test]
    fn the_blow_lands_on_it() {
        for (after, late) in [(0.0, 0.03), (0.25, 0.04), (0.5, 0.05), (0.7, 0.06), (-0.12, 0.05)] {
            let mut a = Actor::new(&CAST);
            let mut now = 0.0;
            a.does(1, 0, 2.6, f64::INFINITY, now);
            while !matches!(a.on, On::Does { .. }) {
                now += 1.0 / 60.0;
                a.steps(now);
            }
            (0..12).for_each(|_| (now += 1.0 / 60.0, a.steps(now)).1);
            a.moves(1, 2.6 + after, 60.0);
            while a.busy() {
                now += 1.0 / 60.0;
                a.steps(now);
                assert!(a.left(1, now) == 0.0 || (now + a.left(1, now) as f64 - 2.6 - after).abs() < late, "{after}: it was said to be {}", now + a.left(1, now) as f64);
            }
            assert!((a.came_at - 2.6 - after).abs() < late, "{after} later than they were told: {:+.3} off", a.came_at - 2.6 - after);
        }
    }

    /// Two things one after the other: whoever has the next to do already needn't come to rest from the first, if there's a way home out of the middle of that. Who'd only be glad of the next does.
    #[test]
    fn one_thing_after_another() {
        let between = |mood: usize, sure: bool| {
            let mut a = Actor::new(&CAST);
            a.becomes(mood, 0.0);
            let (mut now, mut came) = (0.0, Vec::new());
            for _ in 0..2 {
                if sure || came.is_empty() { a.does(1, 0, now, f64::INFINITY, now) } else { a.would(1, 0, now + 1.5, LATE, now) };
                while a.left(1, now) > 0.0 {
                    now += 1.0 / 60.0;
                    a.steps(now);
                }
                came.push(now);
            }
            came[1] - came[0]
        };
        let (there, none, glad) = (between(1, true), between(0, true), between(1, false));
        assert!((1.4..1.8).contains(&there) && none > 2.1 && glad > 2.6, "{there} {none} {glad}");
    }

    /// Who'd only be glad of it does that if it's soon enough, and lets it be if not; and never instead of what's to be done.
    #[test]
    fn what_comes_too_late_they_let_be() {
        let goes = |from: f64, after: f64, late: f64| {
            let mut a = Actor::new(&CAST);
            let mut now = 0.0;
            while now < from {
                now += 1.0 / 60.0;
                a.steps(now);
            }
            let when = now + after;
            a.would(1, 0, when, late, now);
            while a.busy() && now < 20.0 {
                now += 1.0 / 60.0;
                a.steps(now);
            }
            (a.came).then_some(now - when)
        };
        assert!(goes(0.1, 1.6, LATE).is_some_and(|late| late.abs() < 0.03));
        assert!(goes(0.1, 0.5, LATE).is_some_and(|late| (0.7..1.2).contains(&late)));
        assert_eq!(goes(0.1, 0.5, 0.4), None);
        // (In the middle of their sip.)
        assert_eq!(goes(1.5, 0.5, LATE), None);
        let mut a = Actor::new(&CAST);
        a.steps(0.0);
        a.does(1, 0, 3.0, f64::INFINITY, 0.0);
        a.would(1, 0, 1.4, LATE, 0.0);
        assert_eq!(a.due.unwrap().when, 3.0);
    }

    /// Somebody who's one picture as they stand there: they're swaying, and straight by the time they do something; and that's in time too.
    #[test]
    fn they_stand_straight_first() {
        static ONE: Cast = Cast { film: "him", pieces: r#"{"pieces": {"stands": [0, 1], "strikes": [1, 90]}, "keys": {"strikes": 34}}"#, moods: &[Mood { stands: "stands", into: &[None], sways: 2.0 }], acts: &[Act(&["strikes"])], joy: None };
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
        a.does(1, 0, when, f64::INFINITY, 0.0);
        let mut last = 1.0f32;
        while a.left(1, now) > 0.0 {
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
        for i in 0..2_400 {
            now += 1.0 / 60.0;
            if i % 240 == 0 && i < 1_600 {
                a.does(1, 0, now + 2.0, f64::INFINITY, now);
            }
            a.steps(now);
            if *seen.last().unwrap() != a.mood {
                seen.push(a.mood);
            }
            if i == 1_600 {
                assert_eq!(seen, [0, 1, 2]);
                a.feels(0);
            }
        }
        assert!(seen == [0, 1, 2, 0] && !a.turning());
    }
}
