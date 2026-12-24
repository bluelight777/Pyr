//! The ear that listens for noise around you (0.16.27; what it makes of what it hears: `room`).
//!
//! It's on the call's microphone, beside the call, whose own sound is left as it is: it opens the microphone a
//! second time for itself, as another program would, and only reads. That's for the first three minutes of a call
//! you're not muted in (muted, it's closed), without voice isolation on. What it hears goes nowhere.
//!
//! When there's noise that voice isolation takes out, `AppState::noise` says so, for the app's card, and `Lanes`
//! has the last few seconds of the microphone, as they are and as voice isolation would send them.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use crate::Shared;
use crate::audio::device::InputDevice;
use crate::audio::{AudioInput, AudioStatus};
use crate::config::{NoiseSuppression, Settings};
use crate::room::{FRAME, Kind, Past, Room, Trial, Tried};

/// How long it listens in a call, all in all (10 ms at a time).
const LISTENS: usize = 180 * 100;
/// Voice isolation has this many goes at what it hears, and after one that came to nothing it's left this long
/// (each time as much longer).
const GOES: usize = 3;
const AGAIN: usize = 20 * 100;
/// Someone in the call is heard in the microphone (out of speakers) a little longer than they talk.
const RINGS_ON: usize = 40;
/// How much there is of each lane (10 ms at a time).
pub const LANE: usize = 520;
/// The card stays this long without an answer, and this long once voice isolation is on; and it waits this long to
/// be seen (Pyr's window minimized, or full of a game).
pub const STAYS: Duration = Duration::from_secs(60);
pub const STAYS_ON: Duration = Duration::from_millis(6500);
const WAITS: Duration = Duration::from_secs(600);

/// There's noise around you: what the call's card shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    /// The call it's in: when that began.
    pub call: Instant,
    pub kind: Kind,
    /// Since when the card's been there to see, once it has been.
    pub seen: Option<Instant>,
    /// Since when voice isolation is on.
    pub on: Option<Instant>,
}

/// The microphone's last few seconds, as they are and as voice isolation would send them.
#[derive(Clone, Debug, Default)]
pub struct Lanes {
    /// How many moments (10 ms) there have been; the last of `last` is the latest.
    pub n: u64,
    pub last: VecDeque<Tried>,
    /// How loud you talk (dBFS), if it's known.
    pub you: Option<f32>,
    /// When the latest came.
    pub at: Option<Instant>,
}

impl Lanes {
    fn push(&mut self, t: Tried) {
        self.n += 1;
        self.last.push_back(t);
        if self.last.len() > LANE {
            self.last.pop_front();
        }
        self.at = Some(Instant::now());
    }
}

/// What was answered to the card, kept in the settings file: it's asked once in a while, and not forever.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Told {
    /// Not before then (ms since 1970).
    pub next: i64,
    /// How often it was Not now, and how often there was no answer.
    pub no: u8,
    pub silent: u8,
}

const HOUR_MS: i64 = 3_600_000;

impl Told {
    fn may(&self, now: i64) -> bool {
        self.no < 2 && now >= self.next
    }

    /// It's been shown: not again today.
    fn shown(&mut self, now: i64) {
        self.next = self.next.max(now + 20 * HOUR_MS);
    }

    /// Not now: not for a week, and the second time never again.
    fn not_now(&mut self, now: i64) {
        *self = Told { next: now + 7 * 24 * HOUR_MS, no: self.no.saturating_add(1), silent: 0 };
    }

    /// No answer: the third time in a row, that is one.
    fn no_answer(&mut self, now: i64) {
        self.shown(now);
        self.silent += 1;
        if self.silent >= 3 {
            self.not_now(now);
        }
    }

    /// Voice isolation turned off by hand: they know of it.
    pub fn knows(&mut self) {
        self.no = 2;
    }
}

/// An ear in a call. It's gone when this is.
pub struct Ear {
    inside: Arc<Inside>,
    /// The call it's in: when that began.
    call: Instant,
    noise: Option<Noise>,
    /// When there was something to tell.
    found: Instant,
    /// It's been told (seen for a moment); and answered, or not in time.
    told: bool,
    over: bool,
}

#[derive(Default)]
struct Inside {
    stop: AtomicBool,
    /// The card's being looked at.
    seen: AtomicBool,
    found: Mutex<Option<Kind>>,
    lanes: Mutex<Lanes>,
}

impl Drop for Ear {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Ear {
    fn stop(&self) {
        self.inside.stop.store(true, Ordering::Release);
    }

    fn open(shared: &Arc<Shared>, call: Instant) -> Ear {
        let inside = Arc::new(Inside::default());
        let (i, s) = (inside.clone(), Arc::downgrade(shared));
        if let Err(e) = std::thread::Builder::new().name("pyr-ear".into()).spawn(move || {
            if let Some(why) = listen(&s, &i) {
                debug!("the ear in the call: {why}");
            }
        }) {
            debug!("no thread for the ear in the call: {e}");
        }
        Ear { inside, call, noise: None, found: call, told: false, over: false }
    }

    /// None, for that call.
    fn none(call: Instant) -> Ear {
        Ear { inside: Arc::default(), call, noise: None, found: call, told: false, over: true }
    }

    /// How it stands: what there is for the card; and, where it's to be written down, that it's been told (and that
    /// the time was up without an answer).
    fn look(&mut self, isolated: bool, wanted: bool) -> (Option<Noise>, Option<bool>) {
        let now = Instant::now();
        if self.over {
            return (None, None);
        }
        if self.noise.is_none() {
            let kind = *self.inside.found.lock();
            if !wanted {
                self.close();
            } else if let Some(kind) = kind {
                info!("there's noise around the microphone ({kind:?}): voice isolation recommended");
                (self.noise, self.found) = (Some(Noise { call: self.call, kind, seen: None, on: None }), now);
            }
        }
        let Some(noise) = self.noise.as_mut() else { return (None, None) };
        // (Turned on from the card, or in the settings meanwhile.)
        if isolated && noise.on.is_none() {
            noise.on = Some(now);
        }
        let over = match (noise.on, noise.seen) {
            (Some(on), _) => now - on >= STAYS_ON,
            (None, Some(seen)) => now - seen >= STAYS || !wanted,
            (None, None) => now - self.found >= WAITS || !wanted,
        };
        // (Seen for a moment, it's been told: moving to another channel doesn't bring it back.)
        let told = noise.on.is_none() && noise.seen.is_some_and(|s| over || !self.told && now - s > Duration::from_secs(5));
        self.told |= told;
        if over {
            self.close();
        }
        (self.noise.filter(|_| !over), told.then_some(over))
    }

    fn close(&mut self) {
        self.over = true;
        self.stop();
    }
}

/// What the ear asks of the call, ten times a second.
struct Call {
    muted: bool,
    status: Arc<Mutex<AudioStatus>>,
    /// The speakers can't be heard in the microphone.
    headphones: bool,
}

impl Shared {
    /// The ear's part of a call's status, eight times a second: listens where it should, and says what there is for
    /// the card.
    pub(crate) fn mind_the_ear(self: &Arc<Self>) -> Option<Noise> {
        let (call, isolated, wanted) = {
            let st = self.state.read_recursive();
            let isolated = st.settings.noise_suppression == NoiseSuppression::Isolation;
            (st.call.as_ref()?.joined_at, isolated, st.settings.noise_tips && !isolated && !self.bot)
        };
        let new = self.ear.lock().as_ref().is_none_or(|e| e.call != call);
        let may = new && wanted && self.config.lock().noise_told.may(pyr_proto::now_ms());
        let (noise, told) = {
            let mut ear = self.ear.lock();
            if new {
                // (Another call: what was in the last one is over with it.)
                *ear = Some(if may { Ear::open(self, call) } else { Ear::none(call) });
            }
            ear.as_mut()?.look(isolated, wanted)
        };
        // (Written down with the ear let go of: the window asks it for its picture at each paint.)
        if let Some(over) = told {
            let mut cfg = self.config.lock();
            let now = pyr_proto::now_ms();
            if over { cfg.noise_told.no_answer(now) } else { cfg.noise_told.shown(now) }
            self.save_config_locked(&cfg);
        }
        noise
    }

    /// The card's on the window: its time begins.
    pub(crate) fn noise_seen(&self) {
        let noise = {
            let mut ear = self.ear.lock();
            let Some(e) = ear.as_mut() else { return };
            e.inside.seen.store(true, Ordering::Release);
            if let Some(n) = e.noise.as_mut() {
                n.seen.get_or_insert_with(Instant::now);
            }
            e.noise
        };
        self.state.write().noise = noise;
    }

    /// Voice isolation on, from the card: the noise is heard going, if Pyr makes sounds.
    pub(crate) fn noise_goes(&self) {
        let Some(sfx) = &self.sfx else { return };
        let (on, device, volume) = {
            let st = self.state.read_recursive();
            (st.settings.sounds, st.settings.output_device.clone(), st.settings.sound_volume)
        };
        if on {
            sfx.play_stereo(Arc::new(crate::sfx::calm()), device, volume);
        }
    }

    /// Not now.
    pub(crate) fn noise_not_now(&self) {
        if let Some(e) = self.ear.lock().as_mut() {
            e.close();
        }
        let mut cfg = self.config.lock();
        cfg.noise_told.not_now(pyr_proto::now_ms());
        self.save_config_locked(&cfg);
        drop(cfg);
        self.state.write().noise = None;
        (self.repaint)();
    }

    pub(crate) fn noise_lanes(&self) -> Option<Lanes> {
        self.ear.lock().as_ref().filter(|e| e.noise.is_some() && !e.over).map(|e| e.inside.lanes.lock().clone())
    }

    fn call_for_the_ear(&self) -> Option<Call> {
        let call = self.call.lock();
        let a = call.as_ref()?.audio.as_ref()?;
        let headphones = a.controls.echo.lock().as_ref().is_some_and(|w| w.starts_with(HEADPHONES));
        Some(Call { muted: a.controls.muted.load(Ordering::Relaxed), status: a.status.clone(), headphones })
    }
}

/// How the call says that its speakers aren't heard in its microphone (`Controls::echo`).
const HEADPHONES: &str = "Your speakers can't be heard in your microphone";

/// The microphone, for the ear.
enum Mic {
    Device(InputDevice),
    /// A test's or a bot's: made as time goes by.
    Made(Box<dyn FnMut(&mut [f32]) + Send>, Instant, u64),
}

impl Mic {
    fn next(&mut self, frame: &mut [f32; FRAME]) -> bool {
        match self {
            Mic::Device(d) => d.read_frame(frame),
            Mic::Made(make, since, n) => {
                let due = (since.elapsed().as_millis() / 10) as u64 > *n;
                if due {
                    make(frame);
                    *n += 1;
                }
                due
            }
        }
    }
}

/// Opens the call's microphone a second time, once the call has it.
fn open(shared: &Shared, call: &Call) -> Result<Option<Mic>, String> {
    let its = {
        let st = call.status.lock();
        (st.input_name.clone(), st.input_error.is_some())
    };
    Ok(Some(match shared.audio_io().0 {
        AudioInput::Device(id) => {
            let (Some(name), false) = its else { return Ok(None) };
            let d = InputDevice::open_with(id.as_deref(), true).map_err(|e| format!("the microphone's only for the call: {e:#}"))?;
            if d.name != name {
                return Err("the call has another microphone".into());
            }
            Mic::Device(d)
        }
        AudioInput::Synthetic(f) => Mic::Made(f, Instant::now(), 0),
        _ => return Err("there's no microphone".into()),
    }))
}

/// Listens till there's something to tell, the time's up, or it's told to stop. Says why it stopped.
fn listen(shared: &Weak<Shared>, inside: &Arc<Inside>) -> Option<String> {
    // (At the ordinary priority: it looks at the call's own things now and then, and set aside in the middle of that, on a
    // busy PC, the call would wait for it.)
    let mut room = Room::new();
    let mut mic: Option<Mic> = None;
    let mut call: Option<Call> = None;
    let mut asked = None::<Instant>;
    let (mut n, mut talked_at) = (0usize, None::<usize>);
    let (mut goes, mut next) = (0, 0);
    // Voice isolation's go at it, and what it hears from here on.
    let mut trial: Option<mpsc::Sender<([f32; FRAME], bool)>> = None;
    let mut frame = [0.0f32; FRAME];
    loop {
        if inside.stop.load(Ordering::Acquire) {
            return None;
        }
        if asked.is_none_or(|t| t.elapsed() >= Duration::from_millis(100)) {
            asked = Some(Instant::now());
            let shared = shared.upgrade()?;
            // (No call any more: over. Its sound starting anew: in a moment.)
            if shared.call.lock().is_none() {
                return None;
            }
            call = shared.call_for_the_ear();
            // (The call has gone over to another microphone: the ear starts again on that.)
            if let (Some(Mic::Device(d)), Some(c)) = (&mic, &call)
                && c.status.lock().input_name.as_ref().is_some_and(|n| *n != d.name)
            {
                (mic, trial, room) = (None, None, Room::new());
            }
            match &call {
                Some(c) if !c.muted => {
                    if mic.is_none() {
                        match open(&shared, c) {
                            Ok(m) => mic = m,
                            Err(e) => return Some(e),
                        }
                    }
                }
                // (Muted, it hears nothing, as the others do.)
                _ => mic = None,
            }
        }
        let (Some(m), Some(c)) = (mic.as_mut(), call.as_ref()) else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        if let Mic::Device(d) = m
            && let Some(e) = d.trouble(Duration::from_secs(2))
        {
            return Some(e);
        }
        // (Never waited for: it's the call's.)
        if c.status.try_lock().is_some_and(|s| s.levels.iter().any(|(_, _, db)| *db > -60.0)) {
            talked_at = Some(n);
        }
        while m.next(&mut frame) {
            n += 1;
            let others = !c.headphones && talked_at.is_some_and(|t| n - t < RINGS_ON);
            if let Some(t) = &trial
                && t.send((frame, others)).is_err()
            {
                // (It came to nothing.)
                trial = None;
                next = n + AGAIN * goes;
            }
            if inside.found.lock().is_some() {
                continue;
            }
            let Some(heard) = room.hear(&frame, others) else { continue };
            if trial.is_some() || n < next {
                continue;
            }
            if goes == GOES || n >= LISTENS {
                return Some("it's quiet here".into());
            }
            if let Some(what) = heard.suspect() {
                goes += 1;
                debug!("something to hear ({what:?}): {heard:?}");
                let (to, from) = mpsc::channel();
                let (past, settings, inside, shared) = (room.past(&heard, what), shared.upgrade()?.state.read_recursive().settings.clone(), inside.clone(), shared.clone());
                let go = move || try_it(&settings, &past, |o| o.told(&heard, what), heard.you, &from, &inside, &shared);
                std::thread::Builder::new().name("pyr-ear-try".into()).spawn(go).ok()?;
                trial = Some(to);
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Voice isolation's go at what was heard lately. If it's worth telling, it goes on with what's heard from there on,
/// for the card to show.
fn try_it(settings: &Settings, past: &Past, told: impl Fn(&crate::room::Opinion) -> Option<Kind>, you: Option<f32>, from: &mpsc::Receiver<([f32; FRAME], bool)>, inside: &Inside, shared: &Weak<Shared>) {
    gently();
    let Some(mut trial) = Trial::new(settings) else { return };
    let mut lanes = Lanes { you, ..Default::default() };
    let opinion = trial.go_over(past, |t| lanes.push(t));
    let kind = told(&opinion);
    debug!("voice isolation's word on it: {opinion:?}, {kind:?}");
    let Some(kind) = kind else { return };
    // (What was said while it had its look, first: the card opens on what's going on now. And while nobody can see
    // it, it's only kept.)
    let (mut late, mut kept) = (true, VecDeque::new());
    loop {
        let (frame, others) = match if late { from.try_recv().map_err(|_| RecvTimeoutError::Timeout) } else { from.recv_timeout(Duration::from_millis(500)) } {
            Ok(f) => f,
            Err(RecvTimeoutError::Timeout) if late => {
                late = false;
                *inside.lanes.lock() = std::mem::take(&mut lanes);
                *inside.found.lock() = Some(kind);
                continue;
            }
            Err(RecvTimeoutError::Timeout) if !inside.stop.load(Ordering::Acquire) && shared.strong_count() > 0 => continue,
            Err(_) => return,
        };
        kept.push_back((frame, others));
        if !late && !inside.seen.load(Ordering::Acquire) {
            if kept.len() > LANE {
                kept.pop_front();
            }
            continue;
        }
        for (frame, others) in kept.drain(..) {
            let mut t = trial.feed(&frame);
            // (The others' voices out of the speakers the call takes out first, which it isn't told of here.)
            if others && you.is_some_and(|y| t.after < y - 12.0) {
                t.after = -100.0;
            }
            if late {
                lanes.push(t);
            } else {
                inside.lanes.lock().push(t);
            }
        }
    }
}

/// This thread gives way to everything else.
pub(crate) fn gently() {
    #[cfg(windows)]
    // SAFETY: this thread's own priority.
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
    #[cfg(target_os = "linux")]
    // SAFETY: this thread's own priority (on Linux, that's what 0 means here).
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It's asked once in a while, and not forever: not again the same day once it's been seen, not for a week after a
    /// Not now, and never after the second; no answer three times is one; and who has had voice isolation on and
    /// turned it off knows of it.
    #[test]
    fn its_not_asked_again_and_again() {
        let (t, mut told) = (1_000 * HOUR_MS, Told::default());
        assert!(told.may(t));
        told.shown(t);
        assert!(!told.may(t + 19 * HOUR_MS) && told.may(t + 21 * HOUR_MS));
        told.not_now(t);
        assert!(!told.may(t + 6 * 24 * HOUR_MS) && told.may(t + 8 * 24 * HOUR_MS));
        told.not_now(t);
        assert!(!told.may(i64::MAX));

        let mut told = Told::default();
        for day in 1..=3 {
            assert!(told.may(t + day * 24 * HOUR_MS));
            told.no_answer(t + day * 24 * HOUR_MS);
        }
        assert_eq!((told.no, told.silent), (1, 0));
        assert!(!told.may(t + 5 * 24 * HOUR_MS) && told.may(t + 11 * 24 * HOUR_MS));

        let mut told = Told::default();
        told.knows();
        assert!(!told.may(i64::MAX));
    }

    /// The call says so in these words (`Controls::echo`): they're the voice call's own, which isn't changed.
    #[test]
    fn the_call_says_when_theres_no_echo() {
        assert!(include_str!("audio/capture.rs").contains(&format!("\"{HEADPHONES}")));
    }
}
