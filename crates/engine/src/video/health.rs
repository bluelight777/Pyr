//! Whether a screen share that the graphics card makes goes out as it should, and plays (0.16.23).
//!
//! Blue, Dec 22, of Gonz's share on an AMD card: "make the screen sharing on AMD as good as it
//! currently is on Nvidia for Mag and me", "he's getting like 3-5 FPS", and "fix Gonz's screen share
//! yourself, I'm not having him enter any info". So a share looks after itself: each second of it is
//! counted (`Health`), its first pictures are played back here with the very decoder everyone
//! watching has (`Playback`), and when either's wrong the card's asked another way (`hw::Way`), and in
//! the end the processor makes the pictures, which works on any card.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use tracing::debug;

use super::codec::H264Decoder;

/// A second of a share, as its publisher counted it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Second {
    /// New pictures the capture had, whatever became of them.
    pub captured: u32,
    /// Pictures that came out of the encoder.
    pub made: u32,
    /// Pictures held back because the network was behind: not the encoder's doing, unless it makes
    /// them bigger than it's asked to (below).
    pub held: u32,
    /// How big they came out on average, keyframes left out, and how big they were to be, kbit.
    pub size: f32,
    pub asked: f32,
}

impl Second {
    /// Pictures there were to send at `fps`.
    fn wanted(&self, fps: u32) -> u32 {
        self.captured.min(fps).saturating_sub(self.held)
    }
}

/// How long a way of encoding has before it's counted: an encoder takes a moment to start.
const SETTLES: Duration = Duration::from_millis(1200);
/// Fewer pictures than this in a second say nothing: not much moved on the screen.
const ENOUGH: u32 = 15;

/// How a way of encoding is doing, second by second.
pub struct Health {
    since: Instant,
    /// An encoder that's known to do well (NVIDIA's): given up on when it all but stops, not when a
    /// game leaves the card little time for it.
    pub trusted: bool,
    /// Seconds that went badly, one after another (a very bad one counts twice).
    bad: u32,
    /// Seconds its pictures were far bigger than asked for with the road behind, one after another.
    over: u32,
    /// The pictures there were to send and those that came out, once it had settled.
    wanted: u32,
    made: u32,
}

impl Health {
    /// For a way of encoding that starts now.
    pub fn new(now: Instant, trusted: bool) -> Health {
        Health { since: now, trusted, bad: 0, over: 0, wanted: 0, made: 0 }
    }

    /// Another second of it, at `fps` asked for: why it's to be given up on, if it is. Three bad
    /// seconds in a row, or two very bad ones: fewer than seven in ten of the pictures there were
    /// to send came out, or fewer than four in ten (one that's `trusted`: four seconds of fewer than
    /// a quarter). Or five seconds in a row of pictures half as big again as they were to be, with
    /// the road behind: it can't carry them, and they wait on it instead.
    pub fn second(&mut self, s: Second, fps: u32, now: Instant) -> Option<String> {
        if now.saturating_duration_since(self.since) < SETTLES {
            return None;
        }
        let behind = s.held * 5 >= s.captured.min(fps).max(1);
        self.over = if behind && s.asked > 0.0 && s.size > s.asked * 1.5 + 5.0 { self.over + 1 } else { 0 };
        if self.over >= 5 {
            return Some(format!("its pictures come out at {:.0} kbit, asked for {:.0}", s.size, s.asked));
        }
        let wanted = s.wanted(fps);
        if wanted < ENOUGH {
            return None;
        }
        self.wanted += wanted;
        self.made += s.made.min(wanted);
        let (well, badly, most) = if self.trusted { (wanted, 0, 4) } else { (wanted * 7 * 4 / 10, wanted * 4 * 4 / 10, 3) };
        if s.made * 4 >= well {
            self.bad = 0;
            return None;
        }
        self.bad += if s.made * 4 < badly { 2 } else { 1 };
        (self.bad >= most).then(|| format!("{} pictures came out in a second of {wanted}", s.made))
    }

    /// Of the pictures there were to send, the part that came out (once it had settled), and how
    /// many there were.
    pub fn share(&self) -> (f32, u32) {
        (self.made as f32 / self.wanted.max(1) as f32, self.wanted)
    }
}

/// Whether a capture that gives `came` pictures a second misses what the monitor shows, `shown` of them,
/// of the `fps` the share could send (0.16.24).
pub fn starved(came: f32, shown: u32, fps: u32) -> bool {
    let could = shown.min(fps) as f32;
    could >= ENOUGH as f32 && came < could * 0.6
}

/// A screen's capture, looked at once a second (0.16.24): when few pictures come, whether there were
/// any more to be had is counted, and when there were, the screen's captured the other way (`dupl`).
///
/// It's the hole that was left in what a share does about itself: few pictures from the capture were
/// taken for a screen where not much moves, as they nearly always are.
pub struct Eyes {
    at: Instant,
    arrived: u64,
    /// Pictures in the last second.
    came: u32,
    now: Eye,
    /// How long till it's counted again, when there were no more to be had.
    rest: Duration,
    /// What the last count said.
    shown: Option<u32>,
    /// More were to be had, and the other way didn't get them either (or there's none).
    blind: bool,
}

enum Eye {
    /// Seconds in a row with few, and when it may be counted (again).
    Watching { few: u32, from: Instant },
    /// Being counted, since when, and the pictures there had been.
    Counting { since: Instant, arrived: u64 },
    /// The other way's being tried: since when, the pictures there had been, and how many a second came
    /// before.
    Trying { since: Instant, arrived: u64, before: f32 },
    /// Nothing more to be done about it.
    Settled,
}

/// What's to be done about a capture.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Nothing,
    /// Count what the monitor shows.
    Count,
    /// Capture it the other way, and why.
    OtherWay(String),
    /// The other way did no better: back to the first.
    Back(String),
}

/// Seconds of few pictures before they're counted.
const FEW: u32 = 3;
/// How long the other way has to do better.
const TRIED: Duration = Duration::from_secs(4);

impl Eyes {
    pub fn new(now: Instant, arrived: u64) -> Eyes {
        Eyes { at: now, arrived, came: 0, now: Eye::Watching { few: 0, from: now }, rest: Duration::from_secs(20), shown: None, blind: false }
    }

    /// Every so often: `arrived`, the pictures the capture has given so far; `fps`, how many a second the
    /// share could send; `shown`, what the count said, once it has (`Some(None)`: it can't be counted).
    pub fn look(&mut self, arrived: u64, fps: u32, shown: Option<Option<u32>>, now: Instant) -> Do {
        let secs = now.saturating_duration_since(self.at).as_secs_f32();
        if secs < 1.0 {
            return Do::Nothing;
        }
        let each = |from: u64, since: Instant| arrived.saturating_sub(from) as f32 / now.saturating_duration_since(since).as_secs_f32().max(0.001);
        let came = arrived.saturating_sub(self.arrived) as f32 / secs;
        (self.at, self.arrived, self.came) = (now, arrived, came.round() as u32);
        match &mut self.now {
            Eye::Watching { few, from } => {
                let low = came >= 1.5 && came < fps as f32 * 0.6;
                if !low {
                    // (Plenty come: what was counted when few did says nothing any more.)
                    if came >= fps as f32 * 0.6 {
                        self.shown = None;
                    }
                    *few = 0;
                    return Do::Nothing;
                }
                *few += 1;
                if *few < FEW || now < *from {
                    return Do::Nothing;
                }
                self.now = Eye::Counting { since: now, arrived };
                Do::Count
            }
            Eye::Counting { since, arrived: from } => {
                let (since, from) = (*since, *from);
                match shown {
                    Some(Some(n)) => {
                        let came = each(from, since);
                        self.shown = Some(n);
                        if starved(came, n, fps) {
                            self.now = Eye::Trying { since: now, arrived, before: came };
                            return Do::OtherWay(format!("Windows' capture gave {came:.0} of the {n} pictures a second the screen showed"));
                        }
                        self.now = Eye::Watching { few: 0, from: now + self.rest };
                        self.rest = (self.rest * 3).min(Duration::from_secs(600));
                    }
                    Some(None) => self.now = Eye::Settled,
                    None if now.saturating_duration_since(since) > Duration::from_secs(10) => self.now = Eye::Settled,
                    None => {}
                }
                Do::Nothing
            }
            Eye::Trying { since, arrived: from, before } => {
                let (since, from, before) = (*since, *from, *before);
                if now.saturating_duration_since(since) < TRIED {
                    return Do::Nothing;
                }
                let came = each(from, since);
                self.now = Eye::Settled;
                if came < before * 1.2 + 1.0 {
                    self.blind = true;
                    return Do::Back(format!("the screen's copy gave {came:.0} pictures a second, Windows' capture {before:.0}"));
                }
                Do::Nothing
            }
            Eye::Settled => Do::Nothing,
        }
    }

    /// It's waiting for a count of what the monitor shows. (It looks once a second, however often it's
    /// asked to: a count that's come stays there until this says no.)
    pub fn counting(&self) -> bool {
        matches!(self.now, Eye::Counting { .. })
    }

    /// The other way couldn't be had.
    pub fn no_other_way(&mut self) {
        (self.now, self.blind) = (Eye::Settled, true);
    }

    /// Pictures the capture gave in the last second, and what the monitor showed when that was counted.
    pub fn saw(&self) -> (u32, Option<u32>) {
        (self.came, self.shown)
    }

    /// Few come though there are more.
    pub fn blind(&self, fps: u32) -> bool {
        let short = self.shown.is_some_and(|n| starved(self.came as f32, n, fps));
        short && (self.blind || matches!(self.now, Eye::Trying { .. }))
    }
}

/// Pictures of each way of encoding that are played back here.
const PLAYED: u32 = 90;
/// Right, with this many shown and next to nothing wrong.
const RIGHT: u32 = 60;
/// Wrong, with this many that wouldn't play.
const WRONG: u32 = 3;

struct Item {
    way: u32,
    key: bool,
    data: Vec<u8>,
}

/// What's come of playing back the way of encoding being looked at.
#[derive(Default)]
struct Told {
    way: AtomicU32,
    shown: AtomicU32,
    why: Mutex<Option<(u32, String)>>,
}

/// A share's first pictures played back as everyone watching will play them, on a thread of its own.
pub struct Playback {
    tx: Option<crossbeam_channel::Sender<Item>>,
    told: Arc<Told>,
    way: u32,
    given: u32,
    /// One was left out (the thread's behind): nothing after it can play till the next keyframe.
    gap: bool,
}

impl Default for Playback {
    fn default() -> Playback {
        let told = Arc::new(Told::default());
        let (tx, rx) = crossbeam_channel::bounded::<Item>(64);
        let t = told.clone();
        let up = std::thread::Builder::new().name("pyr-share-check".into()).spawn(move || play(&rx, &t)).is_ok();
        Playback { tx: up.then_some(tx), told, way: 0, given: 0, gap: true }
    }
}

impl Playback {
    /// Another way of encoding starts: what's told from now on is of it.
    pub fn next_way(&mut self) {
        self.way += 1;
        (self.given, self.gap) = (0, true);
        self.told.way.store(self.way, Ordering::Relaxed);
        self.told.shown.store(0, Ordering::Relaxed);
    }

    /// The next thing the encoder made (`key`: a keyframe).
    pub fn push(&mut self, key: bool, data: &[u8]) {
        if self.given >= PLAYED || (self.gap && !key) {
            return;
        }
        let Some(tx) = &self.tx else { return };
        self.gap = tx.try_send(Item { way: self.way, key, data: data.to_vec() }).is_err();
        self.given += 1;
    }

    /// Why it doesn't play, if it doesn't.
    pub fn wrong(&self) -> Option<String> {
        self.told.why.lock().as_ref().filter(|w| w.0 == self.way).map(|w| w.1.clone())
    }

    /// Whether it's been seen to play.
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    pub fn right(&self) -> bool {
        self.told.shown.load(Ordering::Relaxed) >= RIGHT
    }
}

fn play(rx: &crossbeam_channel::Receiver<Item>, told: &Told) {
    let (mut way, mut dec, mut wrong) = (u32::MAX, None, 0u32);
    while let Ok(i) = rx.recv() {
        if i.way != way || (i.key && dec.is_none()) {
            (way, wrong) = (i.way, 0);
            dec = H264Decoder::new().ok();
        }
        if told.way.load(Ordering::Relaxed) != way {
            continue;
        }
        let Some(d) = dec.as_mut() else { continue };
        let say = |why: String| {
            debug!("video: the share wouldn't play: {why}");
            *told.why.lock() = Some((way, why));
        };
        // (Pictures that lean on later ones: Pyr's decoder can't play them, and a share that's
        // watched as it's made has no use for them.)
        if has_b_slices(&i.data) {
            say("it has B-frames".into());
            continue;
        }
        match d.decode(&i.data, true) {
            Ok(Some(_)) => {
                told.shown.fetch_add(1, Ordering::Relaxed);
            }
            Ok(None) => {}
            Err(e) => {
                wrong += 1;
                if wrong >= WRONG {
                    say(format!("{wrong} pictures wouldn't play ({e:#})"));
                }
            }
        }
    }
}

/// Whether any slice in `data` (H.264, Annex B) is a B-slice: one predicted from a later picture.
pub fn has_b_slices(data: &[u8]) -> bool {
    let mut i = 0;
    while i + 4 < data.len() {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            let nal = data[i + 3] & 0x1f;
            if matches!(nal, 1 | 5) {
                let mut bits = Bits { data: &data[i + 4..(i + 20).min(data.len())], at: 0 };
                // first_mb_in_slice, then slice_type: 0 to 4 or, for the whole picture, 5 to 9.
                if let (Some(_), Some(t)) = (bits.ue(), bits.ue()) {
                    if t % 5 == 1 {
                        return true;
                    }
                }
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    false
}

/// Bits read as H.264 writes its numbers (Exp-Golomb).
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<u32> {
        let b = *self.data.get(self.at / 8)?;
        let v = (b >> (7 - self.at % 8)) & 1;
        self.at += 1;
        Some(v as u32)
    }

    fn ue(&mut self) -> Option<u32> {
        let mut zeros = 0;
        while self.bit()? == 0 {
            zeros += 1;
            if zeros > 24 {
                return None;
            }
        }
        let mut v = 1u32;
        for _ in 0..zeros {
            v = (v << 1) | self.bit()?;
        }
        Some(v - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::codec::{H264Encoder, to_i420};

    fn s(captured: u32, made: u32, held: u32) -> Second {
        Second { captured, made, held, size: 67.0, asked: 67.0 }
    }

    /// Gonz's share, as Blue told of it: sixty pictures a second captured, three to five going out.
    #[test]
    fn three_to_five_pictures_a_second_is_given_up_on_in_seconds() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut h = Health::new(t0, false);
        assert_eq!(h.second(s(60, 4, 0), 60, at(1000)), None, "it's only starting");
        assert_eq!(h.second(s(61, 5, 0), 60, at(2000)), None, "one second isn't enough");
        let why = h.second(s(60, 3, 0), 60, at(3000)).expect("two very bad seconds are");
        assert_eq!(why, "3 pictures came out in a second of 60");
        // Slow but not as bad: a second more.
        let mut h = Health::new(t0, false);
        assert!((2..=3).all(|k| h.second(s(60, 35, 0), 60, at(k * 1000)).is_none()));
        assert!(h.second(s(60, 35, 0), 60, at(4000)).is_some());
        let (share, of) = h.share();
        assert!((share - 35.0 / 60.0).abs() < 0.001 && of == 180, "{share} of {of}");
    }

    /// NVIDIA's encoder does well (Blue's and Mag's shares): a game that leaves the card little time
    /// doesn't cost them it. One that all but stops is given up on as any other's.
    #[test]
    fn nvidias_is_only_given_up_on_when_it_all_but_stops() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut h = Health::new(t0, true);
        for k in 2..60 {
            assert_eq!(h.second(s(60, 20 + (k % 3) as u32 * 5, 0), 60, at(k * 1000)), None);
        }
        assert!((60..63).all(|k| h.second(s(60, 4, 0), 60, at(k * 1000)).is_none()));
        assert_eq!(h.second(s(60, 4, 0), 60, at(63_000)).as_deref(), Some("4 pictures came out in a second of 60"));
    }

    /// A share's seconds, one after another: `came` pictures from the capture in each, `shows` on the
    /// monitor when that's counted (which takes two seconds). What was done, and in which second.
    fn seen(fps: u32, secs: u32, came: impl Fn(u32, bool) -> u64, shows: impl Fn(u32) -> Option<u32>) -> (Vec<(u32, Do)>, Eyes) {
        let t0 = Instant::now();
        let (mut eyes, mut arrived, mut done) = (Eyes::new(t0, 0), 0, Vec::new());
        let (mut counting, mut other) = (None, false);
        for s in 1..=secs {
            let new = came(s, other);
            // (Asked as the share's loop asks, many times a second; it looks once.)
            for k in 0..10u64 {
                let (at, had) = (t0 + Duration::from_millis((s as u64 - 1) * 1000 + (k + 1) * 100), arrived + new * (k + 1) / 10);
                let told = counting.filter(|from: &u32| s >= from + 2).map(|_| shows(s));
                let what = eyes.look(had, fps, told, at);
                if !eyes.counting() {
                    counting = None;
                }
                match &what {
                    Do::Nothing => continue,
                    Do::Count => counting = Some(s),
                    Do::OtherWay(_) => other = true,
                    Do::Back(_) => other = false,
                }
                done.push((s, what));
            }
            arrived += new;
        }
        (done, eyes)
    }

    /// Gonz's share on 0.16.22: eight pictures a second, whichever encoder made them.
    #[test]
    fn a_capture_that_misses_what_the_screen_shows_is_given_up_on() {
        let (did, eyes) = seen(60, 40, |_, other| if other { 58 } else { 8 }, |_| Some(58));
        assert_eq!(did.len(), 2, "{did:?}");
        assert_eq!(did[0], (3, Do::Count));
        assert_eq!(did[1], (5, Do::OtherWay("Windows' capture gave 8 of the 58 pictures a second the screen showed".into())));
        assert_eq!((eyes.saw(), eyes.blind(60)), ((58, Some(58)), false));
        // At 30 pictures a second (his was set to 720p at 30), from a 144 Hz screen.
        let (did, _) = seen(30, 40, |_, other| if other { 60 } else { 8 }, |_| Some(141));
        assert!(matches!(did[1], (5, Do::OtherWay(_))), "{did:?}");
    }

    /// Where the other way does no better, the first is taken up again, and that's the end of it.
    #[test]
    fn a_way_that_does_no_better_isnt_kept() {
        let (did, eyes) = seen(60, 200, |_, _| 9, |_| Some(60));
        assert_eq!(did.iter().map(|d| d.0).collect::<Vec<_>>(), [3, 5, 9], "{did:?}");
        assert_eq!(did[2].1, Do::Back("the screen's copy gave 9 pictures a second, Windows' capture 9".into()));
        assert!(eyes.blind(60), "whoever's watching is told");
    }

    /// A screen where little moves is left alone, and seldom counted.
    #[test]
    fn a_still_screen_is_left_as_it_is() {
        let (did, eyes) = seen(60, 1200, |s, _| if s % 7 == 0 { 0 } else { 8 }, |_| Some(9));
        assert!(did.iter().all(|d| d.1 == Do::Count), "{did:?}");
        assert!((2..=6).contains(&did.len()), "in twenty minutes: {did:?}");
        assert!(!eyes.blind(60));
        // A film at 24 pictures a second is all there.
        let (did, _) = seen(60, 60, |_, _| 24, |_| Some(25));
        assert!(did.iter().all(|d| d.1 == Do::Count), "{did:?}");
        // A share as it should be, one with nothing on it, and a screen that can't be counted.
        assert!(seen(60, 60, |_, _| 59, |_| panic!("not counted")).0.is_empty());
        assert!(seen(60, 60, |_, _| 0, |_| panic!("not counted")).0.is_empty());
        assert_eq!(seen(60, 200, |_, _| 8, |_| None).0, [(3, Do::Count)]);
    }

    #[test]
    fn what_isnt_the_encoders_doing_isnt_held_against_it() {
        let t0 = Instant::now();
        let mut h = Health::new(t0, false);
        let mut at = t0;
        let mut next = |s: Second, fps: u32, h: &mut Health| {
            at += Duration::from_secs(2);
            h.second(s, fps, at)
        };
        for _ in 0..10 {
            // A still screen, a slow road, a 30 fps share from a 144 Hz screen, a share as it should be.
            assert_eq!(next(s(3, 2, 0), 60, &mut h), None);
            assert_eq!(next(s(60, 20, 38), 60, &mut h), None);
            assert_eq!(next(s(72, 29, 0), 30, &mut h), None);
            assert_eq!(next(s(60, 58, 0), 60, &mut h), None);
        }
        // A bad second now and then (a game loading) isn't three in a row.
        for _ in 0..10 {
            assert_eq!(next(s(60, 30, 0), 60, &mut h), None);
            assert_eq!(next(s(60, 59, 0), 60, &mut h), None);
        }
    }

    /// An encoder that keeps to a bitrate of its own whatever it's asked for fills the road, and the
    /// pictures wait on it.
    #[test]
    fn one_whose_pictures_are_too_big_for_the_road_is_given_up_on() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        // (8 Mbit/s' worth of pictures, the road down to 1.5: one in five gets out.)
        let over = Second { captured: 60, made: 12, held: 48, size: 133.0, asked: 25.0 };
        let mut h = Health::new(t0, false);
        assert!((2..6).all(|k| h.second(over, 60, at(k)).is_none()));
        assert_eq!(h.second(over, 60, at(6)).as_deref(), Some("its pictures come out at 133 kbit, asked for 25"));
        // As big as they like while the road takes them; and as asked for, on a slow road.
        let mut h = Health::new(t0, false);
        for k in 2..40 {
            assert_eq!(h.second(Second { captured: 60, made: 60, held: 0, size: 250.0, asked: 133.0 }, 60, at(k)), None);
        }
        for k in 40..80 {
            assert_eq!(h.second(Second { captured: 60, made: 20, held: 40, size: 30.0, asked: 25.0 }, 60, at(k)), None);
        }
    }

    /// A stream of Pyr's own plays; one whose pictures are cut short doesn't, and it's told so.
    #[test]
    fn a_share_is_played_back_as_its_viewers_play_it() {
        let mut enc = H264Encoder::new(true, 2_000_000, 30).unwrap();
        let made: Vec<(bool, Vec<u8>)> = (0..100u64)
            .filter_map(|n| {
                let f = crate::video::capture::test_pattern(320, 180, n);
                enc.encode(&to_i420(&f).unwrap()).unwrap().map(|e| (e.keyframe, e.data))
            })
            .collect();
        assert!(made.len() > 80 && made[0].0);
        let wait = |f: &dyn Fn() -> bool| {
            let until = Instant::now() + Duration::from_secs(20);
            while !f() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            f()
        };
        let feed = |p: &mut Playback, cut: bool| {
            for (k, (key, data)) in made.iter().enumerate() {
                let data = if cut && !key && k % 2 == 1 { &data[..data.len() / 3] } else { &data[..] };
                p.push(*key, data);
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        let mut p = Playback::default();
        p.next_way();
        feed(&mut p, false);
        assert!(wait(&|| p.right()), "a share that's right isn't seen to be");
        assert_eq!(p.wrong(), None);
        p.next_way();
        assert!(!p.right(), "another way starts from nothing");
        feed(&mut p, true);
        assert!(wait(&|| p.wrong().is_some()), "a share that doesn't play isn't told of");
        // And the way after it isn't blamed for it.
        p.next_way();
        assert_eq!(p.wrong(), None);
        feed(&mut p, false);
        assert!(wait(&|| p.right()));
        assert_eq!(p.wrong(), None);
    }

    #[test]
    fn b_slices_are_told_by_their_type() {
        // first_mb_in_slice 0 ("1"), then slice_type in Exp-Golomb.
        let slice = |nal: u8, ty: u32| {
            let v = ty + 1;
            let n = 31 - v.leading_zeros();
            let code: String = "1".to_string() + &"0".repeat(n as usize) + &format!("{v:b}");
            let bits: Vec<u8> = format!("{code:0<32}").as_bytes().chunks(8).map(|c| c.iter().fold(0, |a, b| a * 2 + (b - b'0'))).collect();
            let mut d = vec![0, 0, 0, 1, nal];
            d.extend(bits);
            d
        };
        for (ty, b) in [(0, false), (1, true), (2, false), (5, false), (6, true), (7, false)] {
            assert_eq!(has_b_slices(&slice(0x41, ty)), b, "slice type {ty}");
        }
        // In a picture with its parameter sets before it; and not in what isn't a slice.
        let mut d = vec![0, 0, 0, 1, 0x67, 1, 2, 3, 0, 0, 0, 1, 0x68, 3, 4];
        d.extend(slice(0x01, 6));
        assert!(has_b_slices(&d));
        assert!(!has_b_slices(&slice(0x06, 6)) && !has_b_slices(&[0, 0, 1]) && !has_b_slices(&[]));
    }
}
