//! Notification sounds: new messages, people joining and leaving voice, screen shares
//! starting and stopping, tuning in to one, and calls ringing. Two sets to choose from (Settings
//! → Notifications → Sound profile, 0.13.2): Classic, the short chimes made here (what everyone
//! starts with), and Ember, Pyr's own (recorded off 0.13.28 as it plays them, sample for sample);
//! a skin's own sounds play in place of either. They play on the chosen speakers on their own
//! little stream, so they work in and out of calls.

use std::collections::HashMap;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use crate::audio::device::OutputDevice;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    Message,
    /// Someone joins my voice channel: it stands out (0.13.23), so nobody comes in unheard.
    Join,
    /// Someone leaves it.
    Leave,
    /// I join a voice channel (the chime everyone's joining had before 0.13.23).
    YouJoin,
    /// I leave one.
    YouLeave,
    StreamStart,
    StreamStop,
    WatchStart,
    WatchStop,
    /// Someone else starts watching a stream in my call (or stops).
    ViewerJoin,
    ViewerLeave,
    /// Someone's calling you (played every couple of seconds while it rings).
    Ring,
    /// You're calling someone and it's ringing at their end.
    Ringback,
    /// I mute myself with the mute shortcut: a step down; unmute: a step up (0.13.20).
    Mute,
    Unmute,
    /// I go AFK with my AFK key: three soft steps down; back: up again (0.16.22).
    Afk,
    Back,
}

/// What to play: one of the chimes, 48 kHz stereo (a soundboard sound heard only here), or a
/// ringtone's sound (48 kHz stereo that plays like a chime).
enum Clip {
    /// A chime: Ember's (true) or Classic's.
    Chime(Sound, bool),
    Stereo(Arc<Vec<f32>>),
    Ring(Arc<Vec<f32>>),
    /// Test output's tune (0.16.18): when it starts coming out is said (`test_play`).
    Test(Arc<Vec<f32>>),
}

/// Test output's tune as it's played on the notification sounds' stream (0.16.18): when it started
/// coming out of the speakers (opening them can take a moment, so the part lit beside the button
/// goes by this, not by the click), or that they couldn't be opened for it. Each with when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestPlay {
    Started(Instant),
    Failed(Instant),
}

static TEST_PLAY: std::sync::Mutex<Option<TestPlay>> = std::sync::Mutex::new(None);

/// What became of the last Test output's tune (see `TestPlay`).
pub fn test_play() -> Option<TestPlay> {
    *TEST_PLAY.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn set_test_play(p: TestPlay) {
    *TEST_PLAY.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
}

enum Msg {
    Play { clip: Clip, device: Option<String>, volume: f32 },
    /// Stop the soundboard sounds playing here.
    Hush,
    /// A skin's sounds (48 kHz stereo) in place of these chimes.
    Overrides(HashMap<Sound, Arc<Vec<f32>>>),
}

impl Sound {
    /// As 0.13.28 lists them (`pyr_proto::skin::SOUNDS`), then the AFK key's two, which aren't a
    /// skin's to change (so nothing on pyr.gg that checks skins has to know them).
    pub const ALL: [Sound; 17] = [
        Sound::Message,
        Sound::Join,
        Sound::Leave,
        Sound::YouJoin,
        Sound::YouLeave,
        Sound::StreamStart,
        Sound::StreamStop,
        Sound::WatchStart,
        Sound::WatchStop,
        Sound::ViewerJoin,
        Sound::ViewerLeave,
        Sound::Ring,
        Sound::Ringback,
        Sound::Mute,
        Sound::Unmute,
        Sound::Afk,
        Sound::Back,
    ];

    /// Its name in a skin (`pyr_proto::skin::SOUNDS`).
    pub fn name(self) -> &'static str {
        match self {
            Sound::Message => "message",
            Sound::Join => "join",
            Sound::Leave => "leave",
            Sound::YouJoin => "you_join",
            Sound::YouLeave => "you_leave",
            Sound::StreamStart => "stream_start",
            Sound::StreamStop => "stream_stop",
            Sound::WatchStart => "watch_start",
            Sound::WatchStop => "watch_stop",
            Sound::ViewerJoin => "viewer_join",
            Sound::ViewerLeave => "viewer_leave",
            Sound::Ring => "ring",
            Sound::Ringback => "ringback",
            Sound::Mute => "mute",
            Sound::Unmute => "unmute",
            Sound::Afk => "afk",
            Sound::Back => "back",
        }
    }

    /// A skin's sound that plays for this one when the skin hasn't it (as 0.13.28's skins have
    /// it: `you_join` is the skin's `join` if it hasn't one of its own, and so on).
    pub fn stands_in(self) -> Option<Sound> {
        match self {
            Sound::YouJoin => Some(Sound::Join),
            Sound::YouLeave => Some(Sound::Leave),
            Sound::ViewerJoin => Some(Sound::WatchStart),
            Sound::ViewerLeave => Some(Sound::WatchStop),
            _ => None,
        }
    }

    pub fn from_name(name: &str) -> Option<Sound> {
        Sound::ALL.into_iter().find(|s| s.name() == name)
    }
}

pub struct Sfx {
    tx: mpsc::Sender<Msg>,
}

const RATE: f32 = 48_000.0;

impl Sfx {
    pub fn start() -> Sfx {
        let (tx, rx) = mpsc::channel::<Msg>();
        let _ = std::thread::Builder::new().name("sfx".into()).spawn(move || run(rx));
        Sfx { tx }
    }

    /// `ember`: the Ember sound (`Settings::ember_sounds`), or Classic's.
    pub fn play(&self, sound: Sound, ember: bool, device: Option<String>, volume: f32) {
        let _ = self.tx.send(Msg::Play { clip: Clip::Chime(sound, ember), device, volume });
    }

    /// 48 kHz stereo (a soundboard sound tried out away from a call).
    pub fn play_stereo(&self, pcm: Arc<Vec<f32>>, device: Option<String>, volume: f32) {
        let _ = self.tx.send(Msg::Play { clip: Clip::Stereo(pcm), device, volume });
    }

    /// A ringtone's sound (48 kHz stereo): it plays out like a chime.
    pub fn play_ring_clip(&self, pcm: Arc<Vec<f32>>, device: Option<String>, volume: f32) {
        let _ = self.tx.send(Msg::Play { clip: Clip::Ring(pcm), device, volume });
    }

    /// Test output's tune (48 kHz stereo): played as `play_stereo`, and when it starts coming
    /// out said (`test_play`).
    pub fn play_test(&self, pcm: Arc<Vec<f32>>, device: Option<String>, volume: f32) {
        let _ = self.tx.send(Msg::Play { clip: Clip::Test(pcm), device, volume });
    }

    /// Stop the soundboard sounds playing (chimes finish).
    pub fn hush(&self) {
        let _ = self.tx.send(Msg::Hush);
    }

    /// A skin's sounds in place of these chimes (an empty list: the chimes again).
    pub fn set_overrides(&self, sounds: Vec<(Sound, Arc<Vec<f32>>)>) {
        let _ = self.tx.send(Msg::Overrides(sounds.into_iter().collect()));
    }
}

/// A clip as 48 kHz stereo, and whether it's a chime (a skin's sound in place of one counts
/// as one).
fn stereo(clip: Clip, skin: &HashMap<Sound, Arc<Vec<f32>>>) -> (Arc<Vec<f32>>, bool) {
    match clip {
        Clip::Chime(s, ember_on) => match skin.get(&s).or_else(|| s.stands_in().and_then(|o| skin.get(&o))) {
            Some(pcm) => (pcm.clone(), true),
            None => match ember_on.then(|| ember(s)).flatten() {
                Some(pcm) => (pcm, true),
                None => (Arc::new(render(s).into_iter().flat_map(|v| [v, v]).collect()), true),
            },
        },
        Clip::Stereo(pcm) | Clip::Test(pcm) => (pcm, false),
        Clip::Ring(pcm) => (pcm, true),
    }
}

/// The Ember sounds (0.13.2): 0.13.28 makes them as it plays them; these are what it played,
/// recorded off its sound card at full volume (48 kHz stereo, 24-bit FLAC, every sample).
macro_rules! ember_file {
    ($name:literal) => {
        ($name, include_bytes!(concat!("../assets/ember/", $name, ".flac")) as &[u8])
    };
}
const EMBER: [(&str, &[u8]); 15] = [
    ember_file!("message"),
    ember_file!("join"),
    ember_file!("leave"),
    ember_file!("you_join"),
    ember_file!("you_leave"),
    ember_file!("stream_start"),
    ember_file!("stream_stop"),
    ember_file!("watch_start"),
    ember_file!("watch_stop"),
    ember_file!("viewer_join"),
    ember_file!("viewer_leave"),
    ember_file!("ring"),
    ember_file!("ringback"),
    ember_file!("mute"),
    ember_file!("unmute"),
];

/// An Ember sound, 48 kHz stereo (read the first time it's wanted).
pub fn ember(s: Sound) -> Option<Arc<Vec<f32>>> {
    static READ: std::sync::OnceLock<parking_lot::Mutex<HashMap<Sound, Arc<Vec<f32>>>>> = std::sync::OnceLock::new();
    let read = READ.get_or_init(Default::default);
    if let Some(p) = read.lock().get(&s) {
        return Some(p.clone());
    }
    let (_, file) = EMBER.iter().find(|(n, _)| *n == s.name())?;
    match crate::soundboard::import(file.to_vec(), Some("flac")) {
        Ok(i) => {
            let pcm = Arc::new(i.pcm);
            read.lock().insert(s, pcm.clone());
            Some(pcm)
        }
        Err(e) => {
            tracing::warn!("couldn't read Ember's {} sound: {e:#}", s.name());
            None
        }
    }
}

/// Notes: (frequency Hz, start ms, length ms, loudness).
fn notes(s: Sound) -> &'static [(f32, f32, f32, f32)] {
    match s {
        // A soft two-note "ding".
        Sound::Message => &[(987.8, 0.0, 180.0, 0.55), (1318.5, 70.0, 260.0, 0.45)],
        // Someone coming in: up the same three notes, one higher, and a chord that rings, louder
        // than the rest (0.13.23; 0.13.28's notes, read out of its program).
        Sound::Join => &[
            (523.3, 0.0, 120.0, 0.6),
            (659.3, 70.0, 120.0, 0.6),
            (784.0, 140.0, 120.0, 0.65),
            (1046.5, 210.0, 560.0, 0.7),
            (659.3, 210.0, 560.0, 0.25),
            (784.0, 210.0, 560.0, 0.25),
        ],
        // Up for my joining, down for leaving.
        Sound::YouJoin => &[(523.3, 0.0, 140.0, 0.5), (659.3, 80.0, 140.0, 0.5), (784.0, 160.0, 260.0, 0.5)],
        Sound::Leave | Sound::YouLeave => &[(784.0, 0.0, 140.0, 0.5), (659.3, 80.0, 140.0, 0.5), (523.3, 160.0, 260.0, 0.5)],
        // A bright rising pair for a stream going live, falling when it ends.
        Sound::StreamStart => &[(587.3, 0.0, 120.0, 0.45), (880.0, 90.0, 120.0, 0.45), (1174.7, 180.0, 340.0, 0.45)],
        Sound::StreamStop => &[(1174.7, 0.0, 120.0, 0.45), (880.0, 90.0, 120.0, 0.45), (587.3, 180.0, 300.0, 0.45)],
        // Short blips for tuning in and out of someone's stream.
        Sound::WatchStart | Sound::ViewerJoin => &[(1046.5, 0.0, 90.0, 0.4), (1568.0, 60.0, 180.0, 0.4)],
        Sound::WatchStop | Sound::ViewerLeave => &[(1568.0, 0.0, 90.0, 0.4), (1046.5, 60.0, 180.0, 0.4)],
        // A bright "ring-ring": two quick rising pairs.
        Sound::Ring => &[
            (784.0, 0.0, 120.0, 0.55),
            (1046.5, 95.0, 140.0, 0.55),
            (784.0, 260.0, 120.0, 0.55),
            (1046.5, 355.0, 240.0, 0.55),
        ],
        // Softer and lower, for waiting on the other end.
        Sound::Ringback => &[(523.3, 0.0, 260.0, 0.32), (659.3, 170.0, 420.0, 0.3)],
        // The mute shortcut: a step down for muted, up for unmuted.
        Sound::Mute => &[(523.3, 0.0, 90.0, 0.45), (392.0, 60.0, 170.0, 0.45)],
        Sound::Unmute => &[(392.0, 0.0, 90.0, 0.45), (523.3, 60.0, 170.0, 0.45)],
        // The AFK key: walking off, three soft steps down; back, up again.
        Sound::Afk => &[(659.3, 0.0, 130.0, 0.36), (493.9, 110.0, 130.0, 0.36), (329.6, 220.0, 360.0, 0.4)],
        Sound::Back => &[(329.6, 0.0, 130.0, 0.36), (493.9, 110.0, 130.0, 0.36), (659.3, 220.0, 320.0, 0.4)],
    }
}

/// The sound as 48 kHz mono samples.
pub fn render(s: Sound) -> Vec<f32> {
    ring(notes(s))
}

/// Notes (frequency Hz, start ms, length ms, loudness) rung as 48 kHz mono samples: the
/// chimes' bell, Test output's tune and the volume's beep.
fn ring(ns: &[(f32, f32, f32, f32)]) -> Vec<f32> {
    let end_ms = ns.iter().map(|n| n.1 + n.2).fold(0.0f32, f32::max);
    let len = (end_ms / 1000.0 * RATE) as usize;
    let mut out = vec![0.0f32; len];
    for &(f, start, dur, amp) in ns {
        let s0 = (start / 1000.0 * RATE) as usize;
        let n = (dur / 1000.0 * RATE) as usize;
        for i in 0..n {
            let t = i as f32 / RATE;
            // Quick attack, smooth decay; a little second harmonic for a bell-ish tone.
            let attack = (i as f32 / (0.004 * RATE)).min(1.0);
            let decay = (-t * 9.0 / (dur / 1000.0).max(0.05)).exp();
            let fade = 1.0 - (i as f32 / n as f32).powi(8);
            let w = (std::f32::consts::TAU * f * t).sin() + 0.25 * (std::f32::consts::TAU * 2.0 * f * t).sin();
            if let Some(o) = out.get_mut(s0 + i) {
                *o += 0.22 * amp * attack * decay * fade * w;
            }
        }
    }
    out
}

/// Settings → Voice & Video's Test output (0.16.18, Blue: "there should be either an input and
/// output test button in pyr audio"): its tune's parts, as (what's lit beside the button while
/// it plays, from, to) in seconds. The same two notes on the left, then on the right (so a side
/// that's quieter, or silent, shows), then a chord on both.
pub const OUTPUT_TEST: [(&str, f32, f32); 3] = [("Left", 0.0, 0.66), ("Right", 0.81, 1.47), ("Both", 1.62, 2.84)];

/// How loud the output's tune and beep are while they sound (dBFS, before my output volume):
/// about as loud as speech comes through in a call (where the sender's automatic gain control
/// brings it), so they say how loud people will be.
pub const TEST_DB: f32 = -20.0;

/// Test output's tune, 48 kHz stereo: each part of `OUTPUT_TEST` at `TEST_DB`.
pub fn output_test() -> Vec<f32> {
    let two: [(f32, f32, f32, f32); 2] = [(523.3, 0.0, 260.0, 0.5), (659.3, 140.0, 520.0, 0.5)];
    let chord: [(f32, f32, f32, f32); 4] =
        [(523.3, 0.0, 1220.0, 0.4), (659.3, 40.0, 1180.0, 0.4), (784.0, 80.0, 1140.0, 0.4), (1046.5, 120.0, 1100.0, 0.3)];
    let frames = (OUTPUT_TEST[2].2 * RATE).round() as usize;
    let mut out = vec![0.0f32; frames * 2];
    for (i, (left, right)) in [(1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
        let start = (OUTPUT_TEST[i].1 * RATE).round() as usize;
        for (k, v) in at_test_level(ring(if i < 2 { &two } else { &chord })).into_iter().enumerate() {
            if let Some(f) = out.get_mut(2 * (start + k)..2 * (start + k) + 2) {
                f[0] += v * left;
                f[1] += v * right;
            }
        }
    }
    out
}

/// The beep when Output volume is let go of (0.16.18, Blue: "like when you drop the output
/// volume bar you hear a slight beep you know where its at"): one short note on both sides at
/// `TEST_DB`, 48 kHz stereo.
pub fn volume_beep() -> Vec<f32> {
    at_test_level(ring(&[(880.0, 0.0, 150.0, 0.5)])).into_iter().flat_map(|v| [v, v]).collect()
}

/// Voice isolation turned on from the card about the noise around you (0.16.27): a breath of noise goes off to the
/// left and down to nothing, as the fire on the card sweeps over it, and two soft notes are what's left. (48 kHz
/// stereo.)
pub fn calm() -> Vec<f32> {
    let bells = ring(&[(523.3, 700.0, 170.0, 0.24), (784.0, 830.0, 520.0, 0.28)]);
    let (mut low, mut lower, mut seed) = ([0.0f32; 2], 0.0f32, 0x2545_f491u32);
    let goes = 0.95 * RATE;
    let mut out = Vec::with_capacity(bells.len() * 2);
    for (i, bell) in bells.iter().enumerate() {
        let t = (i as f32 / goes).min(1.0);
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        // Noise through two low passes, each further down as it goes; and without its rumble.
        let k = 1.0 - (-std::f32::consts::TAU * 4200.0 * (0.05f32).powf(t) / RATE).exp();
        low[0] += (seed as f32 / u32::MAX as f32 * 2.0 - 1.0 - low[0]) * k;
        low[1] += (low[0] - low[1]) * k;
        lower += (low[1] - lower) * 0.012;
        let swell = (t / 0.10).min(1.0) * (1.0 - t).powf(1.6);
        let air = (low[1] - lower) * swell * 0.34;
        let left = 0.5 + 0.38 * t;
        out.push(air * (2.0 * left).sqrt() + bell);
        out.push(air * (2.0 * (1.0 - left)).sqrt() + bell);
    }
    out
}

/// How loud a sound is while it sounds (dBFS): the power of its 10 ms blocks that are no more
/// than 20 dB under its loudest, averaged (what's left of a bell's ring as it fades doesn't
/// count).
pub fn sounding_db(mono: &[f32]) -> f32 {
    let blocks: Vec<f32> = mono.chunks(480).map(|b| b.iter().map(|v| v * v).sum::<f32>() / b.len() as f32).collect();
    let top = blocks.iter().copied().fold(0.0f32, f32::max);
    let loud: Vec<f32> = blocks.into_iter().filter(|p| *p >= top * 0.01).collect();
    10.0 * (loud.iter().sum::<f32>() / loud.len().max(1) as f32).max(1e-12).log10()
}

/// `mono` made as loud as `TEST_DB` while it sounds.
fn at_test_level(mut mono: Vec<f32>) -> Vec<f32> {
    let gain = 10f32.powf((TEST_DB - sounding_db(&mono)) / 20.0);
    for v in mono.iter_mut() {
        *v *= gain;
    }
    mono
}

fn run(rx: mpsc::Receiver<Msg>) {
    let mut out: Option<(OutputDevice, Option<String>)> = None;
    // Sounds still playing: (48 kHz stereo, position, volume, a chime, Test output's tune).
    let mut playing: Vec<(Arc<Vec<f32>>, usize, f32, bool, bool)> = Vec::new();
    let mut idle_since = Instant::now();
    let mut chunk = vec![0.0f32; 960];
    let mut skin: HashMap<Sound, Arc<Vec<f32>>> = HashMap::new();
    loop {
        let wait = if playing.is_empty() { Duration::from_millis(500) } else { Duration::from_millis(0) };
        let mut next = match rx.recv_timeout(wait) {
            Ok(m) => Some(m),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        while let Some(m) = next.take() {
            match m {
                Msg::Play { clip, device, volume } => {
                    let same = out.as_ref().map(|(_, d)| *d == device).unwrap_or(false);
                    if !same {
                        out = OutputDevice::open(device.as_deref()).ok().map(|d| (d, device.clone()));
                    }
                    let test = matches!(clip, Clip::Test(_));
                    if test && out.is_none() {
                        set_test_play(TestPlay::Failed(Instant::now()));
                    }
                    // The same chime twice at once just sounds louder; skip the copy. A game's
                    // sounds overlap by the dozen (a big win's count ticks fifty times a second
                    // under its tier-ups and slams: 0.13.28 played them all).
                    let (pcm, chime) = stereo(clip, &skin);
                    let chimes = playing.iter().filter(|p| p.3).count();
                    if (chime && chimes < 6) || (!chime && playing.len() - chimes < 48) {
                        playing.push((pcm, 0, volume.clamp(0.0, 2.0), chime, test));
                    }
                }
                Msg::Hush => playing.retain(|p| p.3),
                Msg::Overrides(sounds) => skin = sounds,
            }
            next = rx.try_recv().ok();
        }
        if playing.is_empty() {
            // Let go of the speakers when nothing has played for a while.
            if out.is_some() && idle_since.elapsed() > Duration::from_secs(5) {
                out = None;
            }
            continue;
        }
        // Speakers that stopped taking sound (see `device::Health`) would keep every sound
        // after this one silent too: let them go, and open them again for the next sound.
        if let Some(why) = out.as_mut().and_then(|(d, _)| d.trouble(Duration::from_secs(1))) {
            tracing::warn!("sound effects: the speakers stopped ({why}); reopening them for the next sound");
            crate::drop_later(out.take());
            if playing.iter().any(|p| p.4) {
                set_test_play(TestPlay::Failed(Instant::now()));
            }
            playing.clear();
            continue;
        }
        let Some((dev, _)) = out.as_mut() else {
            playing.clear();
            continue;
        };
        // Keep ~40 ms queued.
        while !playing.is_empty() && dev.buffered_ms() < 40.0 {
            for c in chunk.iter_mut() {
                *c = 0.0;
            }
            let test_starts = playing.iter().any(|p| p.4 && p.1 == 0);
            for (samples, pos, vol, _, _) in playing.iter_mut() {
                for (i, c) in chunk.iter_mut().enumerate() {
                    *c += samples.get(*pos + i).copied().unwrap_or(0.0) * *vol;
                }
                *pos += 960;
            }
            for c in chunk.iter_mut() {
                *c = c.clamp(-1.0, 1.0);
            }
            dev.write(&chunk);
            if test_starts {
                // (It comes out once what's queued before it has: this chunk's 10 ms aside.)
                let ahead = (dev.buffered_ms() - 10.0).max(0.0);
                set_test_play(TestPlay::Started(Instant::now() + Duration::from_secs_f32(ahead / 1000.0)));
            }
            playing.retain(|(s, pos, _, _, _)| *pos < s.len());
        }
        idle_since = Instant::now();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_short_and_not_too_loud() {
        for s in Sound::ALL {
            let v = render(s);
            let peak = v.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            assert!(v.len() > 4800 && v.len() < 48_000, "{s:?} {}", v.len());
            assert!(peak > 0.05 && peak < 0.6, "{s:?} peak {peak}");
        }
    }

    #[test]
    fn a_skins_sound_plays_in_place_of_a_chime() {
        for s in Sound::ALL {
            assert_eq!(Sound::from_name(s.name()), Some(s));
            let a_skins = pyr_proto::skin::SOUNDS.iter().any(|(n, _)| *n == s.name());
            assert_eq!(a_skins, !matches!(s, Sound::Afk | Sound::Back), "{s:?}");
        }
        assert_eq!(pyr_proto::skin::SOUNDS.len(), Sound::ALL.len() - 2);
        let mine = Arc::new(vec![0.25f32; 9600]);
        let skin: HashMap<Sound, Arc<Vec<f32>>> = [(Sound::Message, mine.clone())].into();
        for ember_on in [false, true] {
            let (pcm, chime) = stereo(Clip::Chime(Sound::Message, ember_on), &skin);
            assert!(Arc::ptr_eq(&pcm, &mine) && chime, "still a chime: it isn't hushed with the soundboard");
        }
        let (pcm, _) = stereo(Clip::Chime(Sound::Join, false), &skin);
        assert_eq!(pcm.len(), render(Sound::Join).len() * 2, "the others stay Pyr's own");
        let (pcm, _) = stereo(Clip::Chime(Sound::Join, true), &skin);
        assert!(Arc::ptr_eq(&pcm, &ember(Sound::Join).unwrap()), "or Ember's");
        // (A skin with only `join`: it's mine joining too, as before `you_join`.)
        let joining = Arc::new(vec![0.5f32; 4800]);
        let skin: HashMap<Sound, Arc<Vec<f32>>> = [(Sound::Join, joining.clone())].into();
        assert!(Arc::ptr_eq(&stereo(Clip::Chime(Sound::YouJoin, false), &skin).0, &joining));
        assert!(!Arc::ptr_eq(&stereo(Clip::Chime(Sound::YouLeave, false), &skin).0, &joining));
    }

    /// Ember's sounds, as 0.13.28 played them at full volume (recorded off it): every one there,
    /// stereo, as long as it was, and the first samples as they came (a stand-in for "the same
    /// file": they're 24-bit, so within 2^-23 of what was recorded).
    #[test]
    fn embers_sounds_are_0_13_28s() {
        let lengths = [
            (Sound::Message, 36_174),
            (Sound::Join, 40_908),
            (Sound::Leave, 37_724),
            (Sound::YouJoin, 50_893),
            (Sound::YouLeave, 50_189),
            (Sound::StreamStart, 57_656),
            (Sound::StreamStop, 33_529),
            (Sound::WatchStart, 28_016),
            (Sound::WatchStop, 28_255),
            (Sound::ViewerJoin, 29_844),
            (Sound::ViewerLeave, 22_964),
            (Sound::Ring, 87_712),
            (Sound::Ringback, 61_033),
            (Sound::Mute, 19_395),
            (Sound::Unmute, 24_141),
        ];
        for (s, frames) in lengths {
            let pcm = ember(s).unwrap_or_else(|| panic!("{s:?}"));
            assert_eq!(pcm.len(), frames * 2, "{s:?}");
            let peak = pcm.iter().fold(0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.15 && peak < 0.5, "{s:?} {peak}");
            assert!(pcm.chunks(2).any(|f| f[0] != f[1]), "{s:?}: stereo");
        }
        // Message's first samples, left and right, as 0.13.28 played them (the right a moment
        // behind the left).
        let m = ember(Sound::Message).unwrap();
        let want = [0.0, 0.0, 0.002_267_12, 0.0, 0.005_064_72, 0.0, 0.009_228_36, 0.0];
        for (i, w) in want.iter().enumerate() {
            assert!((m[i] - w).abs() < 2e-7, "sample {i}: {} vs {w}", m[i]);
        }
    }

    /// Someone coming in is heard over the rest (0.13.23): longer, louder, and up to a high C;
    /// my own joining is the chime it always was.
    #[test]
    fn someone_joining_stands_out() {
        let peak = |s: Sound| render(s).iter().fold(0.0f32, |a, x| a.max(x.abs()));
        assert!(peak(Sound::Join) > peak(Sound::YouJoin) * 1.2, "{} vs {}", peak(Sound::Join), peak(Sound::YouJoin));
        assert!(render(Sound::Join).len() > render(Sound::YouJoin).len() * 3 / 2);
        assert_eq!(notes(Sound::YouJoin), &[(523.3, 0.0, 140.0, 0.5), (659.3, 80.0, 140.0, 0.5), (784.0, 160.0, 260.0, 0.5)]);
        assert_eq!(notes(Sound::Join).iter().map(|n| n.0).fold(0.0f32, f32::max), 1046.5);
    }

    /// The noise that goes as voice isolation's turned on: no louder than the chimes, off to the left and gone within
    /// a second, and two notes after it.
    #[test]
    fn the_noise_goes_off_to_the_left_and_is_gone() {
        let pcm = calm();
        let secs = pcm.len() as f32 / 2.0 / RATE;
        assert!((1.0..1.6).contains(&secs), "{secs} s");
        assert!(pcm.iter().all(|v| v.abs() < 0.6));
        // How loud each side is from there to there (dBFS).
        let loud = |from: f32, to: f32| {
            let part = &pcm[(from * RATE) as usize * 2..(to * RATE) as usize * 2];
            [0, 1].map(|side| 10.0 * (part.iter().skip(side).step_by(2).map(|v| v * v).sum::<f32>() / (part.len() / 2) as f32).max(1e-12).log10())
        };
        let (first, then, last) = (loud(0.08, 0.2), loud(0.5, 0.68), loud(secs - 0.05, secs));
        assert!((-42.0..-20.0).contains(&first[0]) && (first[0] - first[1]).abs() < 3.0, "{first:?}");
        assert!(then[0] > then[1] + 4.0 && then[0] < first[0] - 8.0, "{then:?}");
        assert!(last[0] < -40.0 && (last[0] - last[1]).abs() < 1.0, "{last:?}");
    }

    /// Test output's tune (0.16.18): its two notes on the left alone, then on the right alone,
    /// then its chord on both, nothing between, each about as loud as a voice comes through,
    /// and far from clipping even at an output volume of 200%. The volume's beep: short, the
    /// same on both sides, as loud.
    #[test]
    fn the_output_tests_say_which_side_and_how_loud() {
        let t = output_test();
        let at = |s: f32| (s * 48_000.0).round() as usize;
        assert_eq!(t.len(), at(OUTPUT_TEST[2].2) * 2);
        let side = |from: f32, to: f32, ch: usize| -> Vec<f32> { t[2 * at(from)..2 * at(to)].chunks(2).map(|f| f[ch]).collect() };
        let silent = |v: Vec<f32>| v.iter().all(|x| *x == 0.0);
        let level = |v: Vec<f32>| sounding_db(&v);
        let [(_, l0, l1), (_, r0, r1), (_, b0, b1)] = OUTPUT_TEST;
        assert!(silent(side(l0, l1, 1)), "the left's part: nothing on the right");
        assert!((level(side(l0, l1, 0)) - TEST_DB).abs() < 0.1, "{}", level(side(l0, l1, 0)));
        assert!(silent(side(r0, r1, 0)), "the right's part: nothing on the left");
        assert!((level(side(r0, r1, 1)) - TEST_DB).abs() < 0.1, "{}", level(side(r0, r1, 1)));
        for ch in 0..2 {
            assert!((level(side(b0, b1, ch)) - TEST_DB).abs() < 0.1, "both, side {ch}: {}", level(side(b0, b1, ch)));
            assert!(silent(side(l1, r0, ch)) && silent(side(r1, b0, ch)), "a moment's quiet between the parts");
        }
        let peak = t.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.1 && peak < 0.45, "peak {peak}: at 200% under 0.9, where the mixer's soft clip starts");
        let b = volume_beep();
        assert!(b.len() < 48_000 / 4 * 2, "{}", b.len());
        assert!(b.chunks(2).all(|f| f[0] == f[1]));
        let mono: Vec<f32> = b.chunks(2).map(|f| f[0]).collect();
        assert!((sounding_db(&mono) - TEST_DB).abs() < 0.1, "{}", sounding_db(&mono));
        let peak = mono.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.1 && peak < 0.45, "{peak}");
    }
}
