//! The casino's new slots, heard (0.18): a machine's music, going round and round, and its sounds over that, on a line to the speakers of its own.
//!
//! Its sounds are files (Opus in Ogg) that Pyr carries, unpacked as they play: a round has a good many at once, and all of them unpacked would be ninety megabytes. The music makes room for
//! what's loud over it and comes back. It's no part of a call: what others hear of me is not touched, and nor is what I hear of them.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use crate::Shared;
use crate::audio::device::OutputDevice;
use crate::clip::{Bytes, Trouble};
use crate::songs::read::Sound as Song;

/// A file that's part of Pyr.
struct Ours(&'static [u8]);

impl Bytes for Ours {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }

    fn read(&self, at: u64, n: usize) -> Result<Vec<u8>, Trouble> {
        let at = at as usize;
        self.0.get(at..(at + n).min(self.0.len())).map(<[u8]>::to_vec).ok_or(Trouble::Broken("past its end".into()))
    }
}

enum Say {
    /// A sound: how loud, how far to the left (−1) or right (1), and how much higher than it is, in hundredths of a halftone.
    Sound(&'static [u8], f32, f32, i32),
    /// The music there's to be from now on (none: none), and how loud that is as it's made.
    Music(Option<(&'static [u8], f32)>),
}

/// The speakers of the machine that's played. (Dropped: it's quiet, a tenth of a second later.)
pub struct StageSound {
    to: Sender<Say>,
    how: Arc<How>,
}

/// How it's to be, as whoever's looking at it last said.
struct How {
    /// All of it, and the music (0 to 1).
    volume: AtomicU32,
    music: AtomicU32,
    /// When that was (ms since `from`): with nobody looking, nothing's heard, and it all waits where it is.
    seen: AtomicU64,
    from: Instant,
    over: AtomicBool,
}

/// Nobody's looked for this long: it's quiet till somebody does.
const AWAY: Duration = Duration::from_millis(1_300);

impl How {
    fn away(&self) -> bool {
        self.from.elapsed().saturating_sub(Duration::from_millis(self.seen.load(Ordering::Relaxed))) > AWAY
    }
}

impl Drop for StageSound {
    fn drop(&mut self) {
        self.how.over.store(true, Ordering::Release);
    }
}

/// As many sounds at once: what comes after that takes the place of the oldest.
const MOST: usize = 24;
/// The music goes from one to another in this long (seconds).
const FADES: f32 = 0.9;
/// Queued ahead at the speakers (ms): a sound's heard this long after it's asked for, so no more than there need be.
const AHEAD_MS: f32 = 40.0;
const RATE: usize = 48_000;
/// Sounds are mixed so many at a time (a hundredth of a second, both sides).
const STEP: usize = RATE / 100 * 2;

impl StageSound {
    pub(crate) fn new(shared: Arc<Shared>) -> StageSound {
        let (to, from) = channel();
        let one = || AtomicU32::new(1f32.to_bits());
        let how = Arc::new(How { volume: one(), music: one(), seen: AtomicU64::new(0), from: Instant::now(), over: AtomicBool::new(false) });
        let its = how.clone();
        if let Err(e) = std::thread::Builder::new().name("pyr-stage-sound".into()).spawn(move || plays(&shared, &from, &its)) {
            tracing::warn!("the slot has no sound: {e}");
        }
        StageSound { to, how }
    }

    /// `file`: one of the machine's, as it is in Pyr. `cents`: how much higher, in hundredths of a halftone.
    pub fn sound(&self, file: &'static [u8], loud: f32, pan: f32, cents: i32) {
        let _ = self.to.send(Say::Sound(file, loud, pan, cents));
    }

    pub fn music(&self, file: Option<(&'static [u8], f32)>) {
        let _ = self.to.send(Say::Music(file));
    }

    /// It's looked at just now, and to be so loud (0 to 1): all of it, and the music of that. Said every frame: a moment after the last, it's quiet.
    pub fn here(&self, volume: f32, music: f32) {
        self.how.volume.store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.how.music.store(music.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.how.seen.store(self.how.from.elapsed().as_millis() as u64, Ordering::Relaxed);
    }
}

/// One file, playing.
struct Voice {
    song: Song,
    file: &'static [u8],
    ready: Vec<f32>,
    at: usize,
    /// How far between that and what's after it, and how much further each time (1: as it is).
    past: f32,
    step: f32,
    left: f32,
    right: f32,
    /// It begins again where it ends.
    round: bool,
    over: bool,
    /// How much of it there is now, and is to be (music that comes and goes).
    level: f32,
    to: f32,
}

impl Voice {
    fn open(file: &'static [u8], loud: f32, pan: f32, round: bool) -> Option<Voice> {
        let song = Song::open(Arc::new(Ours(file)), "opus").map_err(|e| tracing::warn!("a slot's sound can't be played: {e}")).ok()?;
        // (As loud wherever it is: the two sides' squares come to the same.)
        let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        let (left, right) = (loud * a.cos() * std::f32::consts::SQRT_2, loud * a.sin() * std::f32::consts::SQRT_2);
        Some(Voice { song, file, ready: Vec::new(), at: 0, past: 0.0, step: 1.0, left, right, round, over: false, level: 1.0, to: 1.0 })
    }

    /// Adds its next stretch to `out`. How loud that was at its loudest.
    fn adds(&mut self, out: &mut [f32], gain: impl Fn(usize) -> f32) -> f32 {
        let (mut most, mut again) = (0f32, 0);
        let step = STEP as f32 / 2.0 / (FADES * RATE as f32);
        for (i, o) in out.chunks_exact_mut(2).enumerate() {
            // (What's now and what's after it, both sides: four numbers.)
            while self.at + 3 >= self.ready.len() {
                match self.song.next() {
                    Some(more) if !more.is_empty() => {
                        self.ready.drain(..self.at.min(self.ready.len()));
                        self.ready.extend(more);
                        self.at = 0;
                    }
                    Some(_) => {}
                    None if self.round && again < 2 => {
                        again += 1;
                        match Song::open(Arc::new(Ours(self.file)), "opus") {
                            Ok(s) => (self.song, self.at, self.ready) = (s, 0, Vec::new()),
                            Err(_) => self.over = true,
                        }
                    }
                    None => self.over = true,
                }
                if self.over {
                    return most;
                }
            }
            self.level += (self.to - self.level).clamp(-step / (STEP as f32 / 2.0), step / (STEP as f32 / 2.0));
            let g = gain(i) * self.level;
            let between = |a: f32, b: f32| a + (b - a) * self.past;
            let (l, r) = (between(self.ready[self.at], self.ready[self.at + 2]) * self.left * g, between(self.ready[self.at + 1], self.ready[self.at + 3]) * self.right * g);
            self.past += self.step;
            self.at += self.past as usize * 2;
            self.past = self.past.fract();
            most = most.max(l.abs()).max(r.abs());
            o[0] += l;
            o[1] += r;
        }
        most
    }
}

/// All that's playing, a hundredth of a second at a time.
struct Mix {
    sounds: Vec<Voice>,
    music: Vec<Voice>,
    /// How loud what's over the music is, as the music goes by it.
    over: f32,
    /// How loud the music is to be, and is (it goes there softly: somebody's begun to talk).
    wants: f32,
    is: f32,
}

impl Default for Mix {
    fn default() -> Self {
        Mix { sounds: Vec::new(), music: Vec::new(), over: 0.0, wants: 1.0, is: 1.0 }
    }
}

impl Mix {
    fn hears(&mut self, s: Say) {
        match s {
            Say::Sound(file, loud, pan, cents) => {
                if self.sounds.len() >= MOST {
                    self.sounds.remove(0);
                }
                self.sounds.extend(Voice::open(file, loud, pan, false).map(|v| Voice { step: (cents.clamp(-2_400, 2_400) as f32 / 1_200.0).exp2(), ..v }));
            }
            Say::Music(what) => {
                let same = |v: &Voice| what.is_some_and(|(f, _)| std::ptr::eq(f.as_ptr(), v.file.as_ptr()));
                for v in &mut self.music {
                    v.to = f32::from(u8::from(same(v)));
                }
                if let Some((file, loud)) = what
                    && !self.music.iter().any(same)
                    && let Some(mut v) = Voice::open(file, loud, 0.0, true)
                {
                    // (The first there is begins at once, and one that follows another comes as that goes.)
                    v.level = if self.music.is_empty() { 1.0 } else { 0.0 };
                    self.music.push(v);
                }
            }
        }
    }

    fn next(&mut self, volume: f32) -> [f32; STEP] {
        let mut out = [0f32; STEP];
        let loudest = self.sounds.iter_mut().map(|v| v.adds(&mut out, |_| 1.0)).fold(0f32, f32::max);
        self.sounds.retain(|v| !v.over);
        // (The music goes down at once and comes back over half a second: to a little under half, under something as loud as there is.)
        let was = self.over;
        self.over = if loudest > was { was + (loudest - was) * 0.5 } else { was + (loudest - was) * 0.02 };
        let now = self.is;
        self.is += (self.wants - self.is) * 0.06;
        let (a, b) = (now / (1.0 + 1.5 * was), self.is / (1.0 + 1.5 * self.over));
        for v in &mut self.music {
            v.adds(&mut out, |i| a + (b - a) * i as f32 / (STEP / 2) as f32);
        }
        self.music.retain(|v| !v.over && (v.to > 0.0 || v.level > 0.0));
        for v in &mut out {
            // (Never past what speakers take, and with no edge where it'd be.)
            let x = *v * volume;
            *v = if x.abs() <= 0.8 { x } else { x.signum() * (0.8 + 0.2 * ((x.abs() - 0.8) / 0.2).tanh()) };
        }
        out
    }

    fn quiet(&self) -> bool {
        self.sounds.is_empty() && self.music.is_empty()
    }
}

fn plays(shared: &Shared, from: &Receiver<Say>, how: &How) {
    let (mut mix, mut out) = (Mix::default(), None::<(OutputDevice, Option<String>)>);
    // (How much of it's heard: none of it with nobody there, and it goes and comes softly.)
    let mut there = 1f32;
    let (mut asked, mut try_again) = (None::<Instant>, Instant::now());
    let (mut device, mut pyrs) = (None, 1f32);
    let mut going = 1f32;
    let mut late = Instant::now();
    while going > 0.0 {
        while let Ok(s) = from.try_recv() {
            mix.hears(s);
        }
        let done = how.over.load(Ordering::Acquire);
        if done && there <= 0.0 {
            // (Its page has been gone for a while, and so is all that was heard of it: it's over without another word. The speakers were opened again for it, to fade out what nobody heard.)
            return;
        }
        let away = how.away() && !done;
        if away && there <= 0.0 {
            // (Nothing's lost: it goes on where it was. The speakers are let go meanwhile.)
            crate::drop_later(out.take());
            late = Instant::now();
            std::thread::sleep(Duration::from_millis(40));
            continue;
        }
        if asked.is_none_or(|t| t.elapsed() > Duration::from_millis(200)) {
            asked = Some(Instant::now());
            let st = shared.state.read_recursive();
            device = st.settings.output_device.clone();
            pyrs = st.settings.sound_volume;
        }
        if let Some(why) = out.as_mut().and_then(|(d, _)| d.trouble(Duration::from_secs(1))) {
            tracing::warn!("a slot: the speakers stopped ({why}); opening them again");
            crate::drop_later(out.take());
        }
        // (Where Pyr's own sounds are off, a test's say, so are these.)
        if shared.sfx.is_some() && !mix.quiet() && out.as_ref().is_none_or(|(_, d)| *d != device) && Instant::now() >= try_again {
            out = OutputDevice::open(device.as_deref()).ok().map(|d| (d, device.clone()));
            try_again = Instant::now() + Duration::from_secs(2);
            late = Instant::now();
        }
        let v = f32::from_bits(how.volume.load(Ordering::Relaxed)) * pyrs;
        mix.wants = f32::from_bits(how.music.load(Ordering::Relaxed));
        let mut goes = |mix: &mut Mix| {
            there = (there + if away { -0.1 } else { 0.1 }).clamp(0.0, 1.0);
            let next = mix.next(v * going * there);
            if done {
                going = (going - 0.1).max(0.0);
            }
            next
        };
        match &mut out {
            Some((dev, _)) => {
                let mut turns = 0;
                while dev.buffered_ms() < AHEAD_MS && turns < 8 && (going_on(done, turns)) {
                    turns += 1;
                    dev.write(&goes(&mut mix));
                }
                late = Instant::now();
            }
            // With no speakers it goes by the clock all the same: what's over is over once there are some.
            None => {
                while late.elapsed() >= Duration::from_millis(10) {
                    late += Duration::from_millis(10);
                    goes(&mut mix);
                }
                if done && mix.quiet() {
                    return;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(if mix.quiet() && !done { 12 } else { 4 }));
    }
    // (What's queued is heard to its end.)
    std::thread::sleep(Duration::from_millis(60));
}

/// (A quiet end is ten steps long, and they're given to it a few at a time.)
fn going_on(done: bool, turns: i32) -> bool {
    !done || turns < 3
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIT: &[u8] = include_bytes!("../../stage/assets/zeus/sound/thunder.opus");
    const CALM: &[u8] = include_bytes!("../../stage/assets/zeus/sound/music-calm.opus");
    const STORM: &[u8] = include_bytes!("../../stage/assets/zeus/sound/music-storm.opus");

    fn loud(b: &[f32]) -> f32 {
        (b.iter().map(|v| v * v).sum::<f32>() / b.len() as f32).sqrt()
    }

    /// How loud each tenth of a second is, for so many of them.
    fn tenths(m: &mut Mix, n: usize) -> Vec<f32> {
        (0..n).map(|_| (0..10).map(|_| loud(&m.next(1.0))).sum::<f32>() / 10.0).collect()
    }

    /// A sound's heard, once, from the side it's on; and then it's quiet, and nothing's kept of it.
    #[test]
    fn a_sound_plays_and_is_over() {
        let mut m = Mix::default();
        m.hears(Say::Sound(HIT, 1.0, -1.0, 0));
        let first: Vec<f32> = (0..30).flat_map(|_| m.next(1.0)).collect();
        let (l, r): (Vec<f32>, Vec<f32>) = first.chunks_exact(2).map(|p| (p[0], p[1])).unzip();
        assert!(loud(&l) > 0.01 && loud(&r) < loud(&l) / 50.0, "{} {}", loud(&l), loud(&r));
        for _ in 0..1000 {
            m.next(1.0);
        }
        assert!(m.quiet());
        assert!(loud(&m.next(1.0)) == 0.0);
    }

    /// A halftone higher is that much shorter, an octave lower twice as long.
    #[test]
    fn higher_is_shorter() {
        let long = |cents: i32| {
            let mut m = Mix::default();
            m.hears(Say::Sound(HIT, 1.0, 0.0, cents));
            (0..3_000).find(|_| { m.next(1.0); m.quiet() }).unwrap() as f32
        };
        let (as_it_is, higher, lower) = (long(0), long(1_200), long(-1_200));
        assert!((higher / as_it_is - 0.5).abs() < 0.05 && (lower / as_it_is - 2.0).abs() < 0.05, "{as_it_is} {higher} {lower}");
    }

    /// Music has no end and no hole where it begins again; it makes room for what's loud, and comes back.
    #[test]
    fn music_goes_round_and_makes_room() {
        let mut m = Mix::default();
        m.hears(Say::Music(Some((CALM, 1.0))));
        let all = tenths(&mut m, 1500);
        let usual = all.iter().sum::<f32>() / all.len() as f32;
        assert!(usual > 0.005, "{usual}");
        let quietest = all.iter().copied().fold(f32::MAX, f32::min);
        assert!(quietest > usual * 0.08, "a hole of a tenth of a second in it: {quietest} of {usual}");
        // (Two of the same, one with a loud sound in it: the music alone goes down by its share.)
        let (mut a, mut b) = (Mix::default(), Mix::default());
        for x in [&mut a, &mut b] {
            x.hears(Say::Music(Some((CALM, 1.0))));
            tenths(x, 20);
        }
        b.over = 1.0;
        let (under, plain) = (loud(&b.next(1.0)), loud(&a.next(1.0)));
        assert!(under < plain * 0.6 && under > plain * 0.3, "{under} {plain}");
        tenths(&mut a, 30);
        tenths(&mut b, 30);
        let (under, plain) = (loud(&b.next(1.0)), loud(&a.next(1.0)));
        assert!((under - plain).abs() < plain * 0.02, "{under} {plain}");
    }

    /// Another tune comes as the one before goes, and that one's gone then; none at all is quiet.
    #[test]
    fn one_tune_goes_into_another() {
        let mut m = Mix::default();
        m.hears(Say::Music(Some((CALM, 1.0))));
        tenths(&mut m, 10);
        m.hears(Say::Music(Some((STORM, 0.6))));
        assert_eq!(m.music.len(), 2);
        // (Said again while it's on: nothing's begun over.)
        m.hears(Say::Music(Some((STORM, 0.6))));
        assert_eq!(m.music.len(), 2);
        tenths(&mut m, 12);
        assert_eq!(m.music.len(), 1);
        m.hears(Say::Music(None));
        tenths(&mut m, 12);
        assert!(m.quiet());
    }

    /// Somebody talks: the music goes down for as long, and the sounds don't.
    #[test]
    fn music_goes_under_voices() {
        let (mut a, mut b) = (Mix::default(), Mix::default());
        for x in [&mut a, &mut b] {
            x.hears(Say::Music(Some((CALM, 1.0))));
        }
        b.wants = 0.3;
        tenths(&mut a, 20);
        tenths(&mut b, 20);
        let (under, plain) = (loud(&b.next(1.0)), loud(&a.next(1.0)));
        assert!((under / plain - 0.3).abs() < 0.02, "{under} {plain}");
        b.wants = 0.0;
        tenths(&mut b, 20);
        assert!(loud(&b.next(1.0)) < 1e-4);
        b.hears(Say::Sound(HIT, 1.0, 0.0, 0));
        assert!(tenths(&mut b, 3).into_iter().fold(0.0, f32::max) > 0.01);
    }

    /// A film's track (`slots/film.sh`): `EVENTS` is what was heard when ("1.250 win 0.85 0 400", "0.000 music:calm 0.55 0 0"), `SOUNDS` the machine's folder, `OUT` a file of
    /// 32-bit numbers, both sides, 48,000 a second, `SECS` long.
    #[test]
    #[ignore]
    fn a_films_track() {
        let var = |n: &str| std::env::var(n).unwrap_or_else(|_| panic!("{n}?"));
        let dir = var("SOUNDS");
        let mut files: std::collections::HashMap<String, &'static [u8]> = Default::default();
        let mut file = |name: &str| *files.entry(name.to_string()).or_insert_with(|| Box::leak(std::fs::read(format!("{dir}/{name}.opus")).unwrap_or_else(|e| panic!("{name}: {e}")).into_boxed_slice()));
        let all: Vec<(String, i32)> = std::fs::read_dir(&dir).unwrap().flatten().filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".opus")?.to_string())).map(|n| match n.split_once('.') {
            Some((name, c)) => (name.to_string(), c.parse().unwrap()),
            None => (n, 0),
        }).collect();
        let mut events: Vec<(f32, Vec<String>)> = std::fs::read_to_string(var("EVENTS")).unwrap().lines().map(|l| l.split(' ').map(str::to_string).collect::<Vec<_>>()).map(|w| (w[0].parse().unwrap(), w[1..].to_vec())).collect();
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut m, mut out, mut next) = (Mix::default(), Vec::<u8>::new(), events.into_iter().peekable());
        for step in 0..(var("SECS").parse::<f32>().unwrap() * 100.0) as usize {
            while next.peek().is_some_and(|e| e.0 <= step as f32 / 100.0) {
                let (_, w) = next.next().unwrap();
                let (loud, pan, cents): (f32, f32, i32) = (w[1].parse().unwrap(), w[2].parse().unwrap(), w[3].parse().unwrap());
                if let Some(name) = w[0].strip_prefix("music:") {
                    m.hears(Say::Music((name != "none").then(|| (file(&format!("music-{name}")), loud))));
                    continue;
                }
                let near = all.iter().filter(|a| a.0 == w[0]).min_by_key(|a| (a.1 - cents).abs()).unwrap_or_else(|| panic!("{}?", w[0]));
                let many = all.iter().filter(|a| a.0 == w[0]).count();
                let name = if many > 1 { format!("{}.{}", near.0, near.1) } else { near.0.clone() };
                m.hears(Say::Sound(file(&name), loud, pan, cents - near.1));
            }
            out.extend(m.next(1.0).iter().flat_map(|v| v.to_le_bytes()));
        }
        std::fs::write(var("OUT"), out).unwrap();
    }

    /// However much there is at once, it never goes past what speakers take, and it isn't kept behind.
    #[test]
    fn a_great_deal_at_once_stays_whole() {
        let mut m = Mix::default();
        m.hears(Say::Music(Some((STORM, 1.0))));
        for i in 0..80 {
            m.hears(Say::Sound(HIT, 1.5, (i % 3) as f32 - 1.0, (i % 5) * 100 - 200));
        }
        assert!(m.sounds.len() <= MOST);
        let t = Instant::now();
        let mut most = 0f32;
        for _ in 0..100 {
            most = m.next(1.0).iter().fold(most, |a, v| a.max(v.abs()));
        }
        assert!(most <= 1.0 && most > 0.8, "{most}");
        assert!(t.elapsed() < Duration::from_millis(900), "a second of it takes {:?}", t.elapsed());
    }
}
