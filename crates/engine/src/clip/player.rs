//! Plays a film: its pictures and its sound, in step, from anywhere in it.
//!
//! Two threads. One decodes pictures, a few ahead of what's shown. The other is the clock: it keeps the
//! speakers fed, and puts each picture up when the sound has got to it, so the two stay together however
//! long it plays (a PC's clock and its sound card's run apart). With no sound, the PC's clock is it.
//!
//! What isn't here yet is waited for, both together, and pictures that come too late to be shown are only
//! decoded, for the ones after them; so far behind that that's no use, it goes on from the next picture
//! that's whole.
//!
//! The sound plays on a stream of its own on the speakers picked in Settings, as notification sounds do.
//! It never goes into a call, nor through what a call's sound goes through.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};

use super::mp4::{Film, Track};
use super::sound::Sound;
use super::video::{Decoder, Picture, SPARE, colors};
use super::{Bytes, Trouble};
use crate::audio::device::OutputDevice;
use crate::state::Colors;

/// Pictures decoded ahead: this many, or as many as this much holds of them (three at the least).
const AHEAD: usize = 4;
const AHEAD_HOLDS: usize = 16 << 20;
/// Left paused this long, or at its end this long, what decodes it is let go of, and what's open of it (a
/// hundred megabytes, and the graphics card's decoder). It starts again when it's played on, from where it
/// was.
const PAUSED: Duration = if cfg!(test) { Duration::from_millis(400) } else { Duration::from_secs(20) };
const ENDED: Duration = if cfg!(test) { Duration::from_millis(400) } else { Duration::from_secs(2) };
/// And the speakers, after this long with nothing to say: a PC doesn't go to sleep while they're open.
const QUIET: Duration = Duration::from_secs(3);
/// Sound handed to the speakers ahead, in milliseconds: enough for a busy moment, little enough that
/// Pause is at once.
const FED: f32 = 60.0;
/// The film's asked for this far ahead of where it is (two of its parts).
const SOON: usize = 16 << 20;
/// Ten milliseconds, in millionths of a second: how the speakers are fed.
const BLOCK: i64 = 10_000;

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Its first picture isn't up yet.
    Starting,
    Playing,
    Paused,
    /// It plays on as soon as more of it has come.
    Waiting,
    /// It's been to the end.
    Over,
    Failed(Trouble),
}

/// How it's going.
#[derive(Clone, Debug)]
pub struct Seen {
    pub state: State,
    /// Where it is, in millionths of a second.
    pub at: i64,
    /// Why there's no sound, though it has some.
    pub silent: Option<String>,
    /// Pictures that came too late to be shown.
    pub late: u32,
    /// What decodes it.
    pub decoder: String,
    /// Left alone, it has let go of that till it's played on.
    pub at_rest: bool,
}

struct Wish {
    playing: bool,
    go: Option<i64>,
    volume: f32,
    over: bool,
}

/// A film that's playing (or paused). Dropped, it stops.
pub struct Player {
    wish: Arc<(Mutex<Wish>, Condvar)>,
    seen: Arc<Mutex<Seen>>,
    length: i64,
}

/// What the sound comes out of.
pub trait Speaker: Send {
    /// How much of what it was given hasn't come out yet, in milliseconds.
    fn buffered_ms(&self) -> f32;
    /// Ten milliseconds more: 480 pairs, left and right.
    fn write(&mut self, block: &[f32]);
    /// Why it should be opened again, if it should.
    fn trouble(&mut self, stall: Duration) -> Option<String>;
}

impl Speaker for OutputDevice {
    fn buffered_ms(&self) -> f32 {
        OutputDevice::buffered_ms(self)
    }
    fn write(&mut self, block: &[f32]) {
        OutputDevice::write(self, block);
    }
    fn trouble(&mut self, stall: Duration) -> Option<String> {
        OutputDevice::trouble(self, stall)
    }
}

/// Speakers nobody hears, for the tests and the trials: each block's told, with when it'd come out.
#[doc(hidden)]
pub struct Listening {
    upto: Instant,
    hear: Box<dyn FnMut(&[f32], Instant) + Send>,
}

impl Listening {
    pub fn new(hear: impl FnMut(&[f32], Instant) + Send + 'static) -> Box<dyn Speaker> {
        Box::new(Listening { upto: Instant::now(), hear: Box::new(hear) })
    }
}

impl Speaker for Listening {
    fn buffered_ms(&self) -> f32 {
        self.upto.saturating_duration_since(Instant::now()).as_secs_f32() * 1000.0
    }
    fn write(&mut self, block: &[f32]) {
        let at = self.upto.max(Instant::now());
        (self.hear)(block, at);
        self.upto = at + Duration::from_millis(10);
    }
    fn trouble(&mut self, _: Duration) -> Option<String> {
        None
    }
}

/// Speakers that take everything at once (what a PC with no sound card can have in its place).
#[cfg(test)]
pub(super) struct Nowhere;

#[cfg(test)]
impl Speaker for Nowhere {
    fn buffered_ms(&self) -> f32 {
        0.0
    }
    fn write(&mut self, _: &[f32]) {}
    fn trouble(&mut self, _: Duration) -> Option<String> {
        None
    }
}

/// Where a picture goes: back comes room for another, if there's some.
type Show = Box<dyn FnMut(Picture, Colors) -> Option<Vec<u8>> + Send>;
/// Opens the speakers.
type Speakers = Box<dyn FnMut() -> Option<Box<dyn Speaker>> + Send>;

impl Player {
    /// Plays `film` out of `src`, from `from` on. `show` puts a picture up, `tell` hears that how it's
    /// going has changed, and `speakers` opens them.
    pub fn start(
        film: Arc<Film>,
        src: Arc<dyn Bytes>,
        from: i64,
        volume: f32,
        show: impl FnMut(Picture, Colors) -> Option<Vec<u8>> + Send + 'static,
        tell: impl Fn() + Send + Sync + 'static,
        speakers: impl FnMut() -> Option<Box<dyn Speaker>> + Send + 'static,
    ) -> Player {
        let from = from.clamp(0, film.length.max(0));
        let wish = Arc::new((Mutex::new(Wish { playing: true, go: None, volume, over: false }), Condvar::new()));
        let seen = Arc::new(Mutex::new(Seen { state: State::Starting, at: from, silent: None, late: 0, decoder: String::new(), at_rest: false }));
        let length = film.length;
        let q = Arc::new(Queue { st: Mutex::new(Ahead { from, ..Default::default() }), changed: Condvar::new(), now: AtomicI64::new(from) });
        let (f, s, d) = (film.clone(), src.clone(), q.clone());
        let decoding = std::thread::Builder::new().name("pyr-film-pictures".into()).spawn(move || decode(&f, s.as_ref(), &d));
        let (w, n) = (wish.clone(), seen.clone());
        let (mut show, mut speakers): (Show, Speakers) = (Box::new(show), Box::new(speakers));
        let playing = std::thread::Builder::new().name("pyr-film".into()).spawn(move || {
            Clocked { film: &film, src: src.as_ref(), q: &q, wish: &w, seen: &n, tell: &tell, volume, late: 0 }.run(from, &mut show, &mut speakers);
            q.st.lock().over = true;
            q.changed.notify_all();
        });
        if let Err(e) = decoding.and(playing) {
            seen.lock().state = State::Failed(Trouble::Gone(format!("It couldn't be started: {e}")));
        }
        Player { wish, seen, length }
    }

    pub fn seen(&self) -> Seen {
        self.seen.lock().clone()
    }

    /// How long it is, in millionths of a second.
    pub fn length(&self) -> i64 {
        self.length
    }

    /// Whether it's meant to be playing (it may be waiting for more of the film).
    pub fn playing(&self) -> bool {
        self.wish.0.lock().playing
    }

    /// Plays on, or pauses. Played on from the end, it starts over.
    pub fn play(&self, on: bool) {
        let over = self.seen.lock().state == State::Over;
        let mut w = self.wish.0.lock();
        w.playing = on;
        if on && over && w.go.is_none() {
            w.go = Some(0);
        }
        self.wish.1.notify_all();
    }

    /// Goes on from `at` (paused, it shows that picture).
    pub fn go_to(&self, at: i64) {
        self.wish.0.lock().go = Some(at.clamp(0, self.length.max(0)));
        self.wish.1.notify_all();
    }

    /// How loud it is, from now on (0 to 1).
    pub fn volume(&self, v: f32) {
        self.wish.0.lock().volume = v;
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.wish.0.lock().over = true;
        self.wish.1.notify_all();
    }
}

// ------------------------------------------------------------------ the pictures

struct Queue {
    st: Mutex<Ahead>,
    changed: Condvar,
    /// Where the film is (what's before it is late).
    now: AtomicI64,
}

#[derive(Default)]
struct Ahead {
    /// Counts the times it was sent elsewhere in the film, and where to.
    epoch: u64,
    from: i64,
    pictures: VecDeque<Picture>,
    /// There are no more after these.
    done: bool,
    /// It waits for more of the film to come.
    reading: bool,
    failed: Option<Trouble>,
    spare: Vec<Vec<u8>>,
    decoder: String,
    /// What decodes them has been let go of (see `PAUSED`).
    at_rest: bool,
    /// It's starting again after that, and has none to show yet: it's waited for.
    waking: bool,
    over: bool,
}

impl Ahead {
    /// Room of a picture that's been shown, for one to come.
    fn give(&mut self, room: Vec<u8>) {
        if self.spare.len() < SPARE {
            self.spare.push(room);
        }
    }
}

/// The first piece to read to show what's at `from`: the last whole picture shown before it.
fn whole_before(track: &Track, from: i64) -> usize {
    let mut best = track.pieces.iter().position(|p| p.key).unwrap_or(0);
    for (i, p) in track.pieces.iter().enumerate() {
        if p.key && p.when <= from {
            best = i;
        }
    }
    best
}

/// The thread that decodes.
fn decode(film: &Film, src: &dyn Bytes, q: &Queue) {
    let fail = |t: Trouble| {
        let mut st = q.st.lock();
        st.failed = Some(t);
        q.changed.notify_all();
    };
    let Some(track) = &film.picture else { return fail(Trouble::Broken("there's no picture in it".into())) };
    let most = (AHEAD_HOLDS / (track.size.0 as usize * track.size.1 as usize * 3 / 2).max(1)).clamp(3, AHEAD);
    // (None: it's at rest, or hasn't started.)
    let mut decoding: Option<Decoder> = None;
    let (mut epoch, mut from) = (0u64, q.st.lock().from);
    let (mut i, mut ended) = (whole_before(track, from), false);
    // (Pictures decoded since it was last sent somewhere: none yet, a mistake there's the decoder's.)
    let mut fresh = true;
    // When the last picture that's gone ahead is shown.
    let mut last: Option<i64> = None;
    loop {
        // Something to do: sent elsewhere, or there's room for another.
        let sent = {
            let mut st = q.st.lock();
            loop {
                if st.over {
                    return;
                }
                if st.epoch != epoch {
                    (epoch, from) = (st.epoch, st.from);
                    break true;
                }
                if st.done || st.failed.is_some() || st.pictures.len() >= most {
                    let alone = if st.done && st.pictures.is_empty() { ENDED } else { PAUSED };
                    if decoding.is_none() {
                        q.changed.wait(&mut st);
                    } else if q.changed.wait_for(&mut st, alone).timed_out() {
                        st.spare = Vec::new();
                        st.at_rest = true;
                        parking_lot::MutexGuard::unlocked(&mut st, || {
                            decoding = None;
                            src.rest();
                        });
                    }
                    continue;
                }
                if let Some(d) = &mut decoding {
                    while let Some(room) = st.spare.pop() {
                        d.reuse(room);
                    }
                }
                break false;
            }
        };
        if sent {
            (i, ended, fresh, last) = (whole_before(track, from), false, true, None);
            if let Some(Err(e)) = decoding.as_mut().map(Decoder::reset) {
                fail(Trouble::Broken(e));
            }
        }
        let decoder = match &mut decoding {
            Some(d) => d,
            None => {
                q.st.lock().waking = last.is_some();
                let d = match Decoder::new(track, false) {
                    Ok(d) => d,
                    Err(e) => {
                        fail(e);
                        // (Nothing to do till it's sent somewhere, and tried again then.)
                        continue;
                    }
                };
                // Woken up in the middle: on from the picture after the last there was, from the whole one
                // before it.
                if let Some(t) = last {
                    (i, from, ended, fresh) = (whole_before(track, t), t + 1, false, true);
                }
                let mut st = q.st.lock();
                st.decoder = d.name();
                st.at_rest = false;
                drop(st);
                decoding.insert(d)
            }
        };
        if sent {
            continue;
        }
        if let Some(p) = decoder.take() {
            let mut st = q.st.lock();
            if st.epoch == epoch {
                last = Some(p.when);
                st.waking = false;
                st.pictures.push_back(p);
                fresh = false;
                q.changed.notify_all();
            }
            continue;
        }
        let Some(p) = track.pieces.get(i).copied() else {
            if ended {
                let mut st = q.st.lock();
                if st.epoch == epoch {
                    (st.done, st.waking) = (true, false);
                    q.changed.notify_all();
                }
            } else {
                decoder.finish(from);
                ended = true;
            }
            continue;
        };
        // Far behind the sound: on from the last whole picture there's been since.
        let now = q.now.load(Ordering::Relaxed);
        if p.when < now - 500_000 {
            let next = whole_before(track, now);
            if next > i {
                tracing::debug!("a film's pictures are {} ms behind: on from a later one", (now - p.when) / 1000);
                i = next;
                if decoder.reset().is_ok() {
                    continue;
                }
            }
        }
        let go = || {
            let st = q.st.lock();
            !st.over && st.epoch == epoch
        };
        let here = src.here(p.at, p.len as usize);
        if !here {
            q.st.lock().reading = true;
        }
        let read = src.read_while(p.at, p.len as usize, &go);
        if !here {
            q.st.lock().reading = false;
        }
        let bytes = match read {
            Ok(b) => b,
            Err(Trouble::Stopped) => continue,
            Err(e) => {
                fail(e);
                continue;
            }
        };
        match decoder.push(&bytes, p.when, p.key, from.max(now - 50_000)) {
            Ok(()) => i += 1,
            // (Windows' decoder can refuse what OpenH264 reads: once, from the last whole picture.)
            Err(e) if decoder.other_way(track) => {
                tracing::info!("a film's pictures go another way: {e}");
                q.st.lock().decoder = decoder.name();
                i = whole_before(track, from.max(now));
            }
            // (One that's damaged part way is passed over: the next whole one's a new start.)
            Err(e) => match track.pieces[i + 1..].iter().position(|p| p.key).filter(|_| !fresh) {
                Some(n) if decoder.reset().is_ok() => {
                    tracing::info!("a picture in a film can't be read: {e}");
                    i += 1 + n;
                    fresh = true;
                }
                _ => fail(Trouble::Broken(e)),
            },
        }
    }
}

// ------------------------------------------------------------------ the sound

/// Its sound from anywhere in it, a block at a time. Times here are counted in the speakers' own samples
/// (48,000 a second).
struct Heard<'a> {
    track: &'a Track,
    sound: Sound,
    /// The next piece to decode.
    next: usize,
    /// Decoded, left and right after one another, from `at` on.
    pcm: VecDeque<f32>,
    at: i64,
}

fn samples(us: i64) -> i64 {
    us * 48 / 1000
}

impl<'a> Heard<'a> {
    fn new(track: &'a Track) -> Result<Heard<'a>, String> {
        Ok(Heard { sound: Sound::new(track)?, track, next: 0, pcm: VecDeque::new(), at: 0 })
    }

    fn go_to(&mut self, t: i64) {
        // (From two pieces before: each runs into the next.)
        self.next = self.track.pieces.partition_point(|p| p.when <= t).saturating_sub(3);
        self.sound.reset();
        self.pcm.clear();
        self.at = self.track.pieces.get(self.next).map_or(0, |p| samples(p.when));
    }

    /// Whether everything up to `t` can be had without waiting (and if not, what's to come).
    fn waits_for(&self, src: &dyn Bytes, t: i64) -> Option<(u64, usize)> {
        self.track.pieces[self.next.min(self.track.pieces.len())..].iter().take_while(|p| p.when < t).map(|p| (p.at, p.len as usize)).find(|(at, n)| !src.here(*at, *n))
    }

    /// The block from `t` on (silence where it has nothing).
    fn block(&mut self, src: &dyn Bytes, t: i64, out: &mut [f32]) -> Result<(), Trouble> {
        out.fill(0.0);
        let (from, n) = (samples(t), out.len() as i64 / 2);
        while self.at + self.pcm.len() as i64 / 2 < from + n {
            let Some(p) = self.track.pieces.get(self.next).copied() else { break };
            let b = src.read(p.at, p.len as usize)?;
            self.next += 1;
            let (when, got) = self.sound.push(&b, p.when).map_err(Trouble::Broken)?;
            if got.is_empty() {
                continue;
            }
            // They follow on. (Where one doesn't, by more than a moment, there's a hole, or some twice.)
            let (due, is) = (self.at + self.pcm.len() as i64 / 2, samples(when));
            if self.pcm.is_empty() {
                self.at = is;
            } else if is - due > 2400 {
                let hole = (is - due).min(48_000 * 30);
                self.pcm.extend(std::iter::repeat_n(0.0, 2 * hole as usize));
            } else if due - is > 2400 {
                let keep = (self.pcm.len() as i64 - 2 * (due - is)).max(0) as usize;
                self.pcm.truncate(keep);
            }
            self.pcm.extend(got);
        }
        // What's before it has been heard.
        let past = (from - self.at).clamp(0, self.pcm.len() as i64 / 2);
        self.pcm.drain(..2 * past as usize);
        self.at += past;
        let quiet = (self.at - from).clamp(0, n);
        let take = (self.pcm.len() / 2).min((n - quiet) as usize);
        for (o, v) in out[2 * quiet as usize..].iter_mut().zip(self.pcm.drain(..2 * take)) {
            *o = v;
        }
        self.at += take as i64;
        Ok(())
    }
}

// ------------------------------------------------------------------ the clock

/// Where the film is: the PC's clock, kept in step with the speakers'.
struct Clock {
    at: f64,
    since: Option<Instant>,
}

impl Clock {
    fn now(&self) -> i64 {
        (self.at + self.since.map_or(0.0, |t| t.elapsed().as_secs_f64() * 1e6)) as i64
    }

    fn run(&mut self, on: bool) {
        if on != self.since.is_some() {
            self.at = self.now() as f64;
            self.since = on.then(Instant::now);
        }
    }

    fn set(&mut self, at: i64) {
        self.at = at as f64;
        self.since = self.since.map(|_| Instant::now());
    }

    /// The speakers have got to `heard`. (They say so in steps, so it's followed, not jumped to. Far behind,
    /// they stopped for a moment: it's back to where they are.) False: they're far ahead, and sound can't
    /// come out faster than time goes. They only throw it away, and it's no clock.
    fn steer(&mut self, heard: i64) -> bool {
        let off = heard - self.now();
        if off > 100_000 {
            return false;
        }
        if off < -80_000 {
            self.set(heard);
        } else {
            self.at += (off as f64 * 0.02).clamp(-60.0, 60.0);
        }
        true
    }
}

struct Clocked<'a> {
    film: &'a Film,
    src: &'a dyn Bytes,
    q: &'a Queue,
    wish: &'a (Mutex<Wish>, Condvar),
    seen: &'a Mutex<Seen>,
    tell: &'a dyn Fn(),
    volume: f32,
    late: u32,
}

impl Clocked<'_> {
    fn say(&self, state: State, at: i64) {
        let at_rest = self.q.st.lock().at_rest;
        let mut s = self.seen.lock();
        (s.at, s.late, s.at_rest) = (at, self.late, at_rest);
        if s.state != state {
            s.state = state;
            s.decoder = self.q.st.lock().decoder.clone();
            drop(s);
            (self.tell)();
        }
    }

    fn silent(&self, why: Option<String>) {
        self.seen.lock().silent = why;
    }

    /// Sends the pictures elsewhere in the film.
    fn send(&self, to: i64) {
        let mut st = self.q.st.lock();
        st.epoch += 1;
        st.from = to;
        let old: Vec<_> = st.pictures.drain(..).map(|p| p.i420).collect();
        old.into_iter().for_each(|room| st.give(room));
        st.done = false;
        if !matches!(st.failed, Some(Trouble::Cant(_))) {
            st.failed = None;
        }
        self.q.now.store(to, Ordering::Relaxed);
        self.q.changed.notify_all();
    }

    fn run(mut self, from: i64, show: &mut Show, speakers: &mut Speakers) {
        let colors = self.film.picture.as_ref().map(colors).unwrap_or_default();
        let length = self.film.length;
        let mut heard = self.film.sound.as_ref().and_then(|t| Heard::new(t).inspect_err(|e| self.silent(Some(e.clone()))).ok());
        if let Some(h) = &mut heard {
            h.go_to(from);
        }
        let mut out: Option<Box<dyn Speaker>> = None;
        // They take sound faster than it plays (a stand-in for a sound card there isn't): no clock.
        let mut free = false;
        let mut opened: Option<Instant> = None;
        // Since when they've had nothing to say.
        let mut quiet: Option<Instant> = None;
        // Up to where the speakers have been fed.
        let mut fed = from;
        let mut clock = Clock { at: from as f64, since: None };
        // The next picture goes up whatever the time: it's the first, or it was sent somewhere.
        let mut first = true;
        let mut waiting = false;
        // How loud the last block ended: it's eased from there.
        let mut gain = 0.0f32;
        let mut block = vec![0.0f32; 960];
        let mut asked = Instant::now() - Duration::from_secs(1);
        loop {
            let (playing, go) = {
                let mut w = self.wish.0.lock();
                if w.over {
                    return;
                }
                self.volume = w.volume.clamp(0.0, 1.0);
                (w.playing, w.go.take())
            };
            if let Some(to) = go {
                self.send(to);
                clock.run(false);
                clock.set(to);
                fed = to;
                if let Some(h) = &mut heard {
                    h.go_to(to);
                }
                (first, waiting, gain) = (true, false, 0.0);
            }
            let (ahead, done, reading, failed) = {
                let st = self.q.st.lock();
                (st.pictures.len(), st.done, st.reading || st.waking, st.failed.clone())
            };
            if let Some(t) = failed {
                clock.run(false);
                self.say(State::Failed(t), clock.now());
                self.rest(Duration::from_millis(200));
                continue;
            }
            if out.is_some() && quiet.is_some_and(|t| t.elapsed() > QUIET) {
                crate::drop_later(out.take());
                opened = None;
            }
            let now = clock.now();
            // More of it's asked for before it's needed.
            if playing && asked.elapsed() > Duration::from_millis(250) {
                asked = Instant::now();
                self.want_soon(now);
            }
            // Over?
            if now >= length && !first {
                clock.run(false);
                clock.set(length);
                self.say(State::Over, length);
                quiet = quiet.or_else(|| Some(Instant::now()));
                self.rest(Duration::from_millis(500));
                continue;
            }
            // Whether there's enough here to play on.
            let sound_waits = heard.as_ref().and_then(|h| h.waits_for(self.src, fed + if waiting { 500_000 } else { 100_000 }));
            if let Some((at, n)) = sound_waits {
                self.src.soon(at, n);
            }
            let hungry = if waiting { ahead < 3 && !done } else { ahead == 0 && !done && reading };
            waiting = !first && (hungry || sound_waits.is_some());
            let running = playing && !first && !waiting;
            quiet = if running { None } else { quiet.or_else(|| Some(Instant::now())) };

            // The speakers.
            if running && heard.is_some() {
                if let Some(why) = out.as_mut().and_then(|d| d.trouble(Duration::from_secs(1))) {
                    tracing::warn!("a film's sound: the speakers stopped ({why}); opening them again");
                    crate::drop_later(out.take());
                    opened = None;
                }
                if out.is_none() && opened.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                    opened = Some(Instant::now());
                    out = speakers();
                    free = false;
                    self.silent(out.is_none().then(|| "the speakers can't be opened".into()));
                    // (Opening them can take a moment: the film waits for it.)
                    clock.set(now);
                    fed = now.max(fed);
                }
            }
            if let (Some(d), Some(h)) = (&mut out, &mut heard) {
                // (Paused, it fades away in one more block rather than stopping dead.)
                while (running && d.buffered_ms() < FED && fed < clock.now() + 150_000) || (!running && gain > 0.0) {
                    if let Err(t) = h.block(self.src, fed, &mut block) {
                        tracing::info!("a film's sound stops: {t:?}");
                        self.silent(Some(t.words()));
                        heard = None;
                        break;
                    }
                    let to = if running { self.volume } else { 0.0 };
                    for (i, f) in block.chunks_exact_mut(2).enumerate() {
                        let g = gain + (to - gain) * (i + 1) as f32 / 480.0;
                        f[0] = (f[0] * g).clamp(-1.0, 1.0);
                        f[1] = (f[1] * g).clamp(-1.0, 1.0);
                    }
                    gain = to;
                    d.write(&block);
                    fed += BLOCK;
                }
            }
            clock.run(running);
            if running && heard.is_some() {
                if let Some(d) = out.as_ref().filter(|_| !free) {
                    free = !clock.steer(fed - (d.buffered_ms() * 1000.0) as i64);
                    if free {
                        tracing::info!("a film's sound goes nowhere here: the PC's clock keeps its time");
                    }
                }
            } else if !running && out.is_some() {
                // (Where it'll go on from is where the speakers were fed to.)
                clock.set(fed.min(length));
            } else if running {
                fed = clock.now();
            }

            // The picture that's due.
            let now = clock.now();
            self.q.now.store(if running { now } else { i64::MIN / 2 }, Ordering::Relaxed);
            let due = {
                let mut st = self.q.st.lock();
                let mut due = None;
                while st.pictures.front().is_some_and(|p| first && due.is_none() || p.when <= now + 2_000 && !first) {
                    if let Some(p) = std::mem::replace(&mut due, st.pictures.pop_front()) {
                        self.late += 1;
                        st.give(p.i420);
                    }
                }
                if due.is_some() {
                    self.q.changed.notify_all();
                }
                due
            };
            if let Some(p) = due {
                first = false;
                if let Some(room) = show(p, colors) {
                    self.q.st.lock().give(room);
                }
            } else if first && done {
                // (Sent past its last picture: there's nothing more to show.)
                first = false;
            }
            let state = if first {
                State::Starting
            } else if waiting {
                State::Waiting
            } else if playing {
                State::Playing
            } else {
                State::Paused
            };
            let still = state == State::Paused;
            self.say(state, now.clamp(0, length));
            if still {
                self.rest(Duration::from_millis(250));
            } else {
                // (Till about when the next is due. The clock's own waits are too coarse for this on Windows.)
                std::thread::sleep(Duration::from_millis(if running { 2 } else { 5 }));
            }
        }
    }

    /// Waits for something to be wished for.
    fn rest(&self, most: Duration) {
        let mut w = self.wish.0.lock();
        if !w.over && w.go.is_none() {
            self.wish.1.wait_for(&mut w, most);
        }
    }

    /// Asks for what's played next.
    fn want_soon(&self, now: i64) {
        let Some(t) = &self.film.picture else { return };
        let i = t.pieces.partition_point(|p| p.when < now).min(t.pieces.len().saturating_sub(1));
        if let Some(p) = t.pieces.get(i) {
            let n = (self.src.len().saturating_sub(p.at)).min(SOON as u64) as usize;
            self.src.soon(p.at, n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_follows_the_speakers() {
        let mut c = Clock { at: 1_000_000.0, since: None };
        assert_eq!(c.now(), 1_000_000);
        assert!(c.steer(1_010_000));
        assert!((1_000_020..1_000_200).contains(&c.now()), "a little at a time: {}", c.now());
        assert!(c.steer(500_000));
        assert_eq!(c.now(), 500_000, "they stopped for a moment: back to where they are");
        assert!(!c.steer(3_000_000), "nothing plays faster than time goes");
        assert_eq!(c.now(), 500_000);
        c.run(true);
        std::thread::sleep(Duration::from_millis(20));
        c.run(false);
        assert!(c.now() >= 520_000 && c.now() < 700_000);
        let at = c.now();
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(c.now(), at);
    }
}
