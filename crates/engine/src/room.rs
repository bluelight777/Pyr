//! Is there noise around you? (0.16.27, Blue, Dec 23: "When someone first gets on voice chat in Pyr, It
//! doesn't start with Voice Isolation, if you detect background noise, let the person know that Pyr is
//! detecting background noise, then recommends Voice Isolation".)
//!
//! For the first minutes of a call without voice isolation, Pyr listens for noise with an ear of its own
//! on the same microphone (`Ear`): the call's own sound isn't touched, and nothing heard here is kept or
//! sent anywhere. It goes in two steps:
//!
//! 1. `Room` listens cheaply (levels, and RNNoise's word on what's speech): how loud you talk, and what
//!    there is to hear while you don't.
//! 2. When there's something, voice isolation itself (`Trial`, the very code a call has) goes over those same
//!    seconds. Only noise it takes out is told of: nobody's advised something that wouldn't help them,
//!    and your own voice from further back, which it keeps, isn't taken for someone else's.

use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::audio::Controls;
use crate::audio::capture::CapturePipeline;
use crate::config::{InputMode, NoiseSuppression, Settings};

/// 10 ms at 48 kHz.
pub const FRAME: usize = 480;
/// How many of those a second.
const SECOND: usize = 100;
/// How far back is looked for moments you didn't talk, and the most of them that count (the latest).
const LOOK: usize = 60 * SECOND;
const LATEST: usize = 20 * SECOND;
/// How much sound is kept for voice isolation to go over, and how much of your own voice for it to know you by.
const KEPT: usize = 20 * SECOND;
const VOICE: usize = 6 * SECOND;
/// How often what's been heard is judged.
const EVERY: usize = SECOND / 2;

/// What the noise sounds like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It goes on and on: a fan, a hum, an air conditioner.
    Steady,
    /// People talking who aren't you: a TV, someone in the room.
    Voices,
    /// Short sharp sounds, one after another: typing, clicks.
    Clatter,
    /// Anything else.
    Other,
}

/// 10 ms of the microphone.
#[derive(Clone, Copy)]
struct Moment {
    /// How loud (dBFS, above the rumble).
    db: f32,
    /// How sure RNNoise is that it's speech.
    speech: f32,
    /// Nobody in the call was talking (out of speakers, they'd be in the microphone too).
    counts: bool,
}

/// Speech for sure enough.
const SPEECH: f32 = 0.6;
/// Speech that has nothing this loud against you within so many moments before and after isn't you.
const YOURS_DB: f32 = 13.0;
const NEAR: usize = 40;
/// Around your talking, this much isn't listened to: the breath before it, the room ringing on after.
const BEFORE: usize = 15;
const AFTER: usize = 35;
/// How loud you are is known once you've talked for this long, by its peaks (what this much of it is louder
/// than: moments) and what's no more than this under them.
const TALKED: f32 = 300.0;
const PEAKS: f32 = 30.0;
const RANGE_DB: usize = 18;
/// What stays within this isn't speech, whatever RNNoise says of it: a hum with nothing else to hear.
const LEVEL_DB: f32 = 5.0;

/// How long there has to have been to listen.
const REST: usize = 5 * SECOND;
/// There's something to hear from this far under you: what goes on and on, a sound, and someone talking...
const STEADY_UNDER_DB: f32 = 23.0;
const UNDER_DB: f32 = 22.0;
const TALK_UNDER_DB: f32 = 26.0;
/// ... for this much of the time...
const SHARE: f32 = 0.2;
const TALK_SHARE: f32 = 0.12;
/// ... or this often between your sentences (a TV talks on whenever you stop; you sit back once in a while)...
const TURNS: usize = 3;
/// (as long as this at a time)
const SAID: usize = 25;
/// ... and never what's fainter than this.
const FAINT_DB: f32 = -58.0;
/// Before you've talked: only what's this loud, and goes on and on.
const LOUD_DB: f32 = -44.0;

/// What `Room` makes of the last while.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    /// How loud you talk (dBFS, as all of these), once you've talked for a moment.
    pub you: Option<f32>,
    /// How many moments there were to listen while you didn't.
    pub rest: usize,
    /// How loud those were: their quieter ones, the middle and the louder.
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    /// How much of them had a sound in it that isn't speech, and speech that isn't yours (0 to 1).
    pub sounds: f32,
    pub talk: f32,
    /// How many sharp starts a second.
    pub starts: f32,
    /// How often someone else had been talking when you began to.
    pub turns: usize,
}

/// What there is to hear, for voice isolation to have a go at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suspect {
    Steady,
    Sounds,
    Talk,
}

impl Heard {
    pub fn suspect(&self) -> Option<Suspect> {
        if self.rest < REST {
            return None;
        }
        // (Not known yet how loud you are: what's said may be you, so nothing's said.)
        let Some(you) = self.you else { return (self.low > LOUD_DB && self.high - self.low < LEVEL_DB).then_some(Suspect::Steady) };
        if self.low > (you - STEADY_UNDER_DB).max(FAINT_DB) {
            Some(Suspect::Steady)
        } else if self.sounds >= SHARE {
            Some(Suspect::Sounds)
        } else {
            (self.talk >= TALK_SHARE && self.turns >= TURNS).then_some(Suspect::Talk)
        }
    }

    /// There's one sound under all the rest, as loud all the time.
    fn steady(&self) -> bool {
        self.mid - self.low < 3.0 && self.low > self.you.map_or(LOUD_DB, |y| (y - TALK_UNDER_DB).max(FAINT_DB))
    }

    /// From how loud on there's something to hear, for that suspicion.
    fn from(&self, what: Suspect) -> f32 {
        let under = |db: f32| self.you.map_or(LOUD_DB, |y| (y - db).max(FAINT_DB));
        match what {
            Suspect::Steady => self.low - 3.0,
            Suspect::Sounds => under(UNDER_DB),
            Suspect::Talk => under(TALK_UNDER_DB),
        }
    }
}

pub struct Room {
    rn: Box<nnnoiseless::DenoiseState<'static>>,
    rn_in: [f32; FRAME],
    rn_out: [f32; FRAME],
    pass: HighPass,
    moments: VecDeque<Moment>,
    /// Which of them were you talking (or just before or after), as last judged.
    mine: Vec<bool>,
    /// The sound of the latest, and the latest of your own voice.
    sound: VecDeque<i16>,
    voice: VecDeque<i16>,
    /// How loud the speech there's been was: how many moments at each dB from -100 to 0, the last forty seconds of
    /// it counting most.
    loud: [f32; 101],
    n: usize,
}

impl Default for Room {
    fn default() -> Self {
        Self::new()
    }
}

impl Room {
    pub fn new() -> Room {
        Room {
            rn: nnnoiseless::DenoiseState::new(),
            rn_in: [0.0; FRAME],
            rn_out: [0.0; FRAME],
            pass: HighPass::default(),
            moments: VecDeque::new(),
            mine: Vec::new(),
            sound: VecDeque::new(),
            voice: VecDeque::new(),
            loud: [0.0; 101],
            n: 0,
        }
    }

    /// The next 10 ms of the microphone. `others`: someone in the call is talking (or their stream is
    /// playing), and may be heard in it. Says what it makes of it all, twice a second.
    pub fn hear(&mut self, frame: &[f32; FRAME], others: bool) -> Option<Heard> {
        for (to, v) in self.rn_in.iter_mut().zip(frame) {
            *to = v * 32768.0;
        }
        let speech = self.rn.process_frame(&mut self.rn_out, &self.rn_in);
        let db = self.pass.level(frame);
        if self.moments.len() == LOOK {
            self.moments.pop_front();
        }
        self.moments.push_back(Moment { db, speech, counts: !others });
        push(&mut self.sound, KEPT, frame.iter().map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16));
        self.n += 1;
        (self.n % EVERY == 0).then(|| self.judge())
    }

    /// How loud you talk: the middle of the loudest speech there's been, down to `RANGE_DB` under its peaks.
    /// (Not the middle of all of it: a TV can talk far more than you do.)
    fn you(&self) -> Option<f32> {
        let (mut over, mut peak) = (0.0, None);
        for (i, n) in self.loud.iter().enumerate().rev() {
            over += n;
            if over >= PEAKS {
                peak = Some(i);
                break;
            }
        }
        let from = peak?.saturating_sub(RANGE_DB);
        let all: f32 = self.loud[from..].iter().sum();
        let mut half = 0.0;
        let mid = self.loud.iter().enumerate().skip(from).find(|(_, n)| {
            half += **n;
            half >= all * 0.5
        });
        mid.filter(|_| all >= TALKED).map(|(i, _)| i as f32 - 99.5)
    }

    /// Which moments are you talking (as loud as you do, or in the midst of that), and just before and after. And how
    /// often someone else had been talking when you began.
    fn mine(m: &[Moment], you: Option<f32>) -> (Vec<bool>, usize) {
        let mut mine = vec![false; m.len()];
        let Some(you) = you else { return (mine, 0) };
        // (The loudest speech within `NEAR` of each moment: those still in reach that nothing louder has come after.)
        let mut near: VecDeque<usize> = VecDeque::new();
        let (mut next, mut turns, mut other) = (0, 0, 0);
        for i in 0..m.len() {
            while next < m.len().min(i + NEAR + 1) {
                if m[next].speech >= SPEECH {
                    while near.back().is_some_and(|k| m[*k].db <= m[next].db) {
                        near.pop_back();
                    }
                    near.push_back(next);
                }
                next += 1;
            }
            while near.front().is_some_and(|k| k + NEAR < i) {
                near.pop_front();
            }
            if m[i].speech < SPEECH {
                continue;
            }
            if near.front().is_some_and(|k| m[*k].db > you - YOURS_DB) {
                mine[i.saturating_sub(BEFORE)..(i + 1 + AFTER).min(m.len())].fill(true);
                turns += usize::from(std::mem::take(&mut other) >= SAID);
            } else if m[i].counts && !mine[i] && m[i].db > (you - TALK_UNDER_DB).max(FAINT_DB) {
                other += 1;
            }
        }
        (mine, turns)
    }

    fn judge(&mut self) -> Heard {
        // What's been said since last time, for how loud you are.
        let m = self.moments.make_contiguous();
        let mut last: Vec<f32> = m[m.len().saturating_sub(SECOND)..].iter().map(|x| x.db).collect();
        if percentile(&mut last, 0.9) - percentile(&mut last, 0.1) > LEVEL_DB {
            for x in m[m.len() - EVERY..].iter().filter(|x| x.speech > 0.8 && x.counts) {
                self.loud.iter_mut().for_each(|v| *v *= 1.0 - 1.0 / 4000.0);
                self.loud[(x.db + 100.0).clamp(0.0, 100.0) as usize] += 1.0;
            }
        }
        let you = self.you();
        let m = self.moments.make_contiguous();
        let turns;
        (self.mine, turns) = Self::mine(m, you);
        // (What you said by now: a moment later than it was said, it's known to be you.)
        let end = m.len().saturating_sub(AFTER);
        for i in end.saturating_sub(EVERY)..end {
            let back = (m.len() - i) * FRAME;
            if self.mine[i] && m[i].counts && back <= self.sound.len() {
                let at = self.sound.len() - back;
                push(&mut self.voice, VOICE, self.sound.range(at..at + FRAME).copied());
            }
        }
        let rest: Vec<usize> = (0..m.len()).rev().filter(|i| m[*i].counts && !self.mine[*i]).take(LATEST).collect();
        let mut dbs: Vec<f32> = rest.iter().map(|i| m[*i].db).collect();
        let share = |under: f32, speech: bool| {
            let from = you.map_or(LOUD_DB, |y| (y - under).max(FAINT_DB));
            rest.iter().filter(|i| m[**i].db > from && (m[**i].speech >= SPEECH) == speech).count() as f32 / rest.len().max(1) as f32
        };
        // A sharp start: well over what was there just before it.
        let from = you.map_or(LOUD_DB, |y| (y - UNDER_DB).max(FAINT_DB));
        let starts = rest.iter().filter(|i| **i >= 4 && m[**i].db > from && m[**i - 1].db < m[**i].db - 4.0 && (2..=4).all(|k| m[**i - k].db < m[**i].db - 9.0)).count();
        Heard {
            you,
            rest: rest.len(),
            low: percentile(&mut dbs, 0.2),
            mid: percentile(&mut dbs, 0.5),
            high: percentile(&mut dbs, 0.9),
            sounds: share(UNDER_DB, false),
            talk: share(TALK_UNDER_DB, true),
            starts: starts as f32 / (rest.len() as f32 / SECOND as f32).max(1.0),
            turns,
        }
    }
}

impl Room {
    /// The last while, for a trial to go over: for that suspicion, as last judged.
    pub fn past(&self, heard: &Heard, what: Suspect) -> Past {
        let first = self.moments.len() - self.sound.len() / FRAME;
        Past {
            voice: self.voice.iter().copied().collect(),
            sound: self.sound.iter().copied().collect(),
            rest: self.moments.iter().zip(&self.mine).skip(first).map(|(m, mine)| m.counts && !mine).collect(),
            from: heard.from(what),
        }
    }
}

/// Adds to the end of `to`, which holds no more than `most` times 10 ms: its oldest go.
fn push(to: &mut VecDeque<i16>, most: usize, frame: impl ExactSizeIterator<Item = i16>) {
    if to.len() + frame.len() > most * FRAME {
        to.drain(..frame.len());
    }
    to.extend(frame);
}

fn sound(f: &[i16]) -> [f32; FRAME] {
    std::array::from_fn(|k| f32::from(f[k]) / 32767.0)
}

/// `q` of the way up what's in `v` (0: the least; 1: the most); -100 of nothing.
fn percentile(v: &mut [f32], q: f32) -> f32 {
    if v.is_empty() {
        return -100.0;
    }
    let k = ((v.len() - 1) as f32 * q).round() as usize;
    *v.select_nth_unstable_by(k, |a, b| a.total_cmp(b)).1
}

/// Takes out what's under 200 Hz (12 dB an octave): rumble, a desk knocked, a mains hum's lowest note,
/// none of it as loud to the ear as it measures.
#[derive(Default)]
struct HighPass {
    x: [f32; 2],
    y: [f32; 2],
}

impl HighPass {
    fn next(&mut self, x: f32) -> f32 {
        // (Butterworth, second order, 200 Hz at 48 kHz.)
        const B0: f32 = 0.981_658_6;
        const A1: f32 = -1.962_980_9;
        const A2: f32 = 0.963_653_5;
        let y = B0 * (x - 2.0 * self.x[0] + self.x[1]) - A1 * self.y[0] - A2 * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }

    /// How loud the next 10 ms is without that (dBFS).
    fn level(&mut self, frame: &[f32; FRAME]) -> f32 {
        let e: f32 = frame.iter().map(|v| self.next(*v).powi(2)).sum();
        10.0 * (e / FRAME as f32).max(1e-10).log10()
    }
}

/// Voice isolation tried out on what the microphone hears, beside the call: what it would send.
pub struct Trial {
    cap: CapturePipeline,
    ctl: Controls,
    began: Instant,
    n: u32,
    /// Its sound comes out a few moments late: the levels that went in, waiting for it.
    late: VecDeque<f32>,
    before: HighPass,
    after: HighPass,
}

/// 10 ms through voice isolation: how loud it was, and how loud what it would send is (dBFS).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tried {
    pub before: f32,
    pub after: f32,
}

/// What voice isolation made of the last while.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Opinion {
    /// How much of the time you didn't talk there was something to hear, and how much of that it took out.
    pub there: f32,
    pub gone: f32,
    /// It heard people talking further off.
    pub voices: bool,
}

/// Taken out: this much quieter after than before.
const GONE_DB: f32 = 12.0;
/// How much of it has to go for it to be worth telling: of a sound, and of someone's talking (of your own from
/// further back up to three quarters does; of a TV's hardly anything's left).
const GONE: f32 = 0.7;
const GONE_TALK: f32 = 0.85;

impl Trial {
    /// (Its model takes a moment to get ready: on a thread of its own.)
    pub fn new(settings: &Settings) -> Option<Trial> {
        let s = Settings {
            noise_suppression: NoiseSuppression::Isolation,
            // (What it takes out is told by the levels: as loud after as before.)
            auto_gain: false,
            // (It isn't told what the speakers play: see `Ear`.)
            echo_cancellation: false,
            input_mode: InputMode::VoiceActivity,
            vad_auto: true,
            ..settings.clone()
        };
        let cap = CapturePipeline::new(&s).ok().filter(|c| c.has_dfn())?;
        let ctl = Controls::default();
        ctl.meters_off.store(true, Ordering::Relaxed);
        let late = VecDeque::from(vec![-100.0; crate::audio::dfn::LATENCY_FRAMES]);
        Some(Trial { cap, ctl, began: Instant::now(), n: 0, late, before: HighPass::default(), after: HighPass::default() })
    }

    pub fn feed(&mut self, frame: &[f32; FRAME]) -> Tried {
        self.late.push_back(self.before.level(frame));
        // (Its clock is the sound's: it can go over the last while faster than it happened.)
        let now = self.began + Duration::from_millis(10) * self.n;
        self.n += 1;
        let mut f = *frame;
        self.cap.process(&mut f, &self.ctl, now, &mut |_, _, _| {});
        let after = self.after.level(&f);
        let sent = self.ctl.transmitting.load(Ordering::Relaxed);
        Tried { before: self.late.pop_front().unwrap_or(-100.0), after: if sent { after } else { -100.0 } }
    }

    /// Goes over your own voice, to know you by, and then over what it was like lately, and says what it made of
    /// that. What it made of each moment of it goes to `each`, oldest first.
    pub fn go_over(&mut self, past: &Past, mut each: impl FnMut(Tried)) -> Opinion {
        for f in past.voice.chunks_exact(FRAME) {
            self.feed(&sound(f));
        }
        let (mut rest, mut there, mut gone) = (0u32, 0u32, 0u32);
        for (i, f) in past.sound.chunks_exact(FRAME).enumerate() {
            let t = self.feed(&sound(f));
            each(t);
            // (The first second gets it from there to here.)
            let of = i.checked_sub(crate::audio::dfn::LATENCY_FRAMES).filter(|_| i >= SECOND + crate::audio::dfn::LATENCY_FRAMES);
            if of.is_some_and(|k| past.rest[k]) {
                rest += 1;
                if t.before > past.from {
                    there += 1;
                    gone += u32::from(t.after < t.before - GONE_DB);
                }
            }
        }
        let part = |a: u32, b: u32| a as f32 / b.max(1) as f32;
        Opinion { there: part(there, rest), gone: part(gone, there), voices: self.cap.far_voice_heard(self.began + Duration::from_millis(10) * self.n) }
    }
}

/// What a trial goes over: some of your own voice, and what the microphone heard lately.
pub struct Past {
    voice: Vec<i16>,
    sound: Vec<i16>,
    /// Which 10 ms of that you didn't talk in (nor anyone in the call), and from how loud on there's something
    /// to hear in them.
    rest: Vec<bool>,
    from: f32,
}

impl Opinion {
    /// Whether to tell them, and what of.
    pub fn told(&self, heard: &Heard, what: Suspect) -> Option<Kind> {
        let kind = match what {
            _ if heard.steady() => Kind::Steady,
            Suspect::Steady => Kind::Steady,
            Suspect::Talk => Kind::Voices,
            Suspect::Sounds if self.voices && heard.talk > 0.01 => Kind::Voices,
            Suspect::Sounds if heard.starts > 0.6 => Kind::Clatter,
            Suspect::Sounds => Kind::Other,
        };
        (self.there >= TALK_SHARE && self.gone >= if what == Suspect::Talk { GONE_TALK } else { GONE }).then_some(kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up voice: a buzz at a voice's pitch through the resonances of vowels that change each syllable, in
    /// sentences and pauses. (RNNoise and voice isolation both take it for one.)
    struct Voice {
        pitch: f64,
        /// How long a sentence is, and the pause after it (s).
        says: f64,
        stops: f64,
        n: u64,
        phase: f64,
    }

    impl Voice {
        fn new(pitch: f64, says: f64, stops: f64) -> Self {
            Self { pitch, says, stops, n: 0, phase: 0.0 }
        }

        fn talking(&self) -> bool {
            (self.n as f64 / 48_000.0) % (self.says + self.stops) < self.says
        }

        fn next(&mut self) -> f32 {
            const VOWELS: [(f64, f64); 6] = [(730.0, 1090.0), (530.0, 1840.0), (270.0, 2290.0), (570.0, 840.0), (300.0, 870.0), (520.0, 1190.0)];
            let (t, talking) = (self.n as f64 / 48_000.0, self.talking());
            self.n += 1;
            let pitch = self.pitch * (1.0 + 0.2 * (t * 0.9).sin() + 0.08 * (t * 5.0).sin());
            self.phase += std::f64::consts::TAU * pitch / 48_000.0;
            if !talking {
                return 0.0;
            }
            let (syllable, within) = ((t * 4.2) as usize, (t * 4.2).fract());
            let (a, b) = VOWELS[(syllable * 7 + syllable / 3) % 6];
            let near = |f: f64, c: f64, w: f64| (-((f - c) / w).powi(2)).exp();
            let sum: f64 = (1..=30)
                .map(|k| (k as f64, k as f64 * pitch))
                .take_while(|(_, f)| *f < 6000.0)
                .map(|(k, f)| (near(f, a, 110.0) + 0.7 * near(f, b, 160.0) + 0.35 * near(f, 2600.0, 250.0) + 0.04) / k.sqrt() * (self.phase * k).sin())
                .sum();
            (sum * 0.2 * (within * std::f64::consts::PI).sin().powf(0.7)) as f32
        }
    }

    struct Hiss(u32, [f32; 3]);

    impl Hiss {
        fn new() -> Self {
            Hiss(0x2545_f491, [0.0; 3])
        }

        fn white(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
        }

        /// A fan's (pink: Paul Kellet's filter), at about -17 dBFS.
        fn pink(&mut self) -> f32 {
            let w = self.white();
            let b = &mut self.1;
            b[0] = 0.99765 * b[0] + w * 0.099_046;
            b[1] = 0.963 * b[1] + w * 0.296_516_4;
            b[2] = 0.57 * b[2] + w * 1.052_691_3;
            (b.iter().sum::<f32>() + w * 0.1848) * 0.1
        }
    }

    fn times(db: f32) -> f32 {
        10f32.powf(db / 20.0)
    }

    /// Up to `secs` of a call whose microphone hears `mic` (each sample, and whether others in the call talk): when
    /// it's told of noise, and of what; and how often voice isolation was asked.
    fn call(secs: usize, mut mic: impl FnMut() -> (f32, bool)) -> (Option<(f32, Kind)>, usize) {
        let (mut room, mut asked, mut next) = (Room::new(), 0, 0);
        for n in 0..secs * SECOND {
            let mut others = false;
            let frame = std::array::from_fn(|_| {
                let (v, o) = mic();
                others |= o;
                v
            });
            let Some(heard) = room.hear(&frame, others) else { continue };
            let Some(what) = heard.suspect().filter(|_| n >= next) else { continue };
            asked += 1;
            let opinion = Trial::new(&Settings::default()).expect("voice isolation").go_over(&room.past(&heard, what), |_| {});
            if let Some(kind) = opinion.told(&heard, what) {
                return (Some((n as f32 / SECOND as f32, kind)), asked);
            }
            next = n + 20 * SECOND;
        }
        (None, asked)
    }

    /// (Blue, Dec 23: "if you detect background noise, let the person know".) A fan's told of soon after you've
    /// said something; in a quiet room, nothing ever is, nor even wondered at.
    #[test]
    fn a_fan_is_told_of_and_a_quiet_room_isnt() {
        let (mut you, mut air) = (Voice::new(125.0, 2.6, 2.4), Hiss::new());
        let (told, _) = call(40, || (you.next() + air.pink() * times(-26.0), false));
        assert!(matches!(told, Some((t, Kind::Steady)) if t < 30.0), "{told:?}");
        let (mut you, mut air) = (Voice::new(125.0, 2.6, 2.4), Hiss::new());
        assert_eq!(call(70, || (you.next() + air.pink() * times(-46.0), false)), (None, 0));
    }

    #[test]
    fn typing_is_told_of() {
        let (mut you, mut air, mut key, mut wait) = (Voice::new(125.0, 2.6, 2.4), Hiss::new(), 0.0f32, 0u32);
        let (told, _) = call(60, || {
            // (Keys six times a second or so, each a knock that's gone in a few hundredths.)
            if wait == 0 {
                (key, wait) = (0.16, 5_000 + (air.white().abs() * 7_000.0) as u32);
            }
            wait -= 1;
            key *= 1.0 - 1.0 / 700.0;
            (you.next() + air.pink() * times(-46.0) + air.white() * key, false)
        });
        assert!(matches!(told, Some((_, Kind::Clatter | Kind::Other))), "{told:?}");
    }

    /// Someone else in the room who talks whenever you stop is told of. You, sat back from the microphone for good
    /// and so as quiet as they were, aren't; and nor are your friends, out of your speakers.
    #[test]
    fn someone_else_is_told_of_and_you_further_back_arent() {
        let (mut you, mut them, mut air) = (Voice::new(125.0, 2.6, 3.4), Voice::new(210.0, 2.2, 0.5), Hiss::new());
        let (told, _) = call(90, || (you.next() + them.next() * times(-22.0) + air.pink() * times(-46.0), false));
        assert!(matches!(told, Some((_, Kind::Voices))), "{told:?}");

        let (mut you, mut air, mut n) = (Voice::new(125.0, 2.6, 1.4), Hiss::new(), 0);
        let (told, _) = call(90, || {
            n += 1;
            (you.next() * if n > 40 * 48_000 { times(-15.0) } else { 1.0 } + air.pink() * times(-46.0), false)
        });
        assert_eq!(told, None);

        let (mut you, mut them, mut air) = (Voice::new(125.0, 2.6, 3.4), Voice::new(210.0, 2.2, 0.5), Hiss::new());
        let heard = call(60, || {
            let on = them.talking();
            (you.next() + them.next() * times(-22.0) + air.pink() * times(-46.0), on)
        });
        assert_eq!(heard, (None, 0));
    }

    /// A loud hum is told of before you've said a word.
    #[test]
    fn a_loud_hum_is_told_of_at_once() {
        let mut air = Hiss::new();
        let (told, _) = call(20, || (air.pink() * times(-18.0), false));
        assert!(matches!(told, Some((t, Kind::Steady)) if t < 8.0), "{told:?}");
    }
}
