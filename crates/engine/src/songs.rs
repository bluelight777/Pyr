//! Sound files sent in direct messages and groups, played right in the chat: MP3, WAV, OGG, Opus, FLAC
//! and M4A.
//!
//! A song's file comes as a film's does (`clip::Sent`: in parts, at its ease in a call till it's played,
//! put by encrypted). All of it is read once, for how long it is and how loud along its length; then it
//! plays from anywhere in it, on a stream of its own as a film's sound does: a call's sound has nothing to
//! do with it. One plays at a time.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use parking_lot::Mutex;
use pyr_proto::control::Attachment;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, CODEC_TYPE_OPUS, Decoder, DecoderOptions};
use symphonia::core::errors::Error as SymErr;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time, TimeBase};

use crate::audio::device::OutputDevice;
use crate::audio::resample::Resampler;
use crate::clip::{Bytes as _, Sent, Trouble};
use crate::{Engine, Shared};

const RATE: usize = 48_000;
/// The biggest file played (it's all in memory while it plays); a bigger one is only saved.
pub const MAX: u64 = 100 << 20;
/// Songs open at once, before the one played longest ago is let go.
const KEEP: usize = 24;
/// How many bars a song's picture has.
pub const BARS: usize = 72;
/// Longer ones than this have no picture (it's made by decoding all of it).
const BARS_MAX_SECS: f64 = 1200.0;
/// Paused this long, a song lets go of its file, its decoder and the speakers.
const REST: Duration = Duration::from_secs(20);

/// Whether a file plays in the chat as a song, by its name and size.
pub fn is_song(name: &str, size: u64) -> bool {
    (1..=MAX).contains(&size) && matches!(extension(name).as_str(), "mp3" | "wav" | "ogg" | "oga" | "opus" | "flac" | "m4a" | "aac")
}

fn extension(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// What the chat shows of a song.
#[derive(Clone, Debug, Default)]
pub struct View {
    /// How much of it has come (0 to 1), while it's coming.
    pub loading: Option<f32>,
    pub ready: bool,
    pub failed: Option<String>,
    pub playing: bool,
    /// Where it is, and how long it is (seconds).
    pub at: f64,
    pub length: f64,
    /// How loud it is along its length (0 to 1).
    pub bars: Arc<Vec<f32>>,
}

struct Song {
    ext: String,
    sent: Arc<Sent>,
    /// When it was last wanted (the ones longest ago are let go).
    used: Instant,
    loading: bool,
    failed: Option<String>,
    length: f64,
    bars: Arc<Vec<f32>>,
    /// Where it was left, while it isn't playing.
    at: f64,
    play_when_here: bool,
}

/// What a song's thread shares while it plays.
struct Playing {
    id: String,
    stop: AtomicBool,
    paused: AtomicBool,
    ended: AtomicBool,
    /// Where it is (microseconds).
    at: AtomicU64,
    /// Where to go to, and how many times that's been asked.
    to: AtomicU64,
    seeks: AtomicU32,
}

impl Playing {
    fn seconds(&self) -> f64 {
        self.at.load(Ordering::Relaxed) as f64 / 1e6
    }
    fn set(&self, secs: f64) {
        self.at.store((secs.max(0.0) * 1e6) as u64, Ordering::Relaxed);
    }
    fn target(&self) -> f64 {
        self.to.load(Ordering::Acquire) as f64 / 1e6
    }
    fn go(&self, secs: f64) {
        self.set(secs);
        self.to.store((secs.max(0.0) * 1e6) as u64, Ordering::Release);
        self.seeks.fetch_add(1, Ordering::AcqRel);
    }
}

#[derive(Default)]
pub(crate) struct Songs {
    map: Mutex<HashMap<String, Song>>,
    now: Mutex<Option<Arc<Playing>>>,
    /// How loud they are (an f32).
    volume: AtomicU32,
}

impl Songs {
    fn view(&self, id: &str) -> Option<View> {
        let mut map = self.map.lock();
        let c = map.get_mut(id)?;
        let now = self.now.lock().clone().filter(|p| p.id == id);
        c.used = Instant::now();
        Some(View {
            loading: c.loading.then(|| c.sent.parts.done()),
            ready: !c.loading && c.failed.is_none(),
            failed: c.failed.clone(),
            playing: now.as_ref().is_some_and(|p| !p.paused.load(Ordering::Relaxed)),
            at: now.map_or(c.at, |p| p.seconds()),
            length: c.length,
            bars: c.bars.clone(),
        })
    }

    /// Stops what's playing; it stays where it was.
    fn stop(&self) {
        let p = self.now.lock().take();
        if let Some(p) = p {
            p.stop.store(true, Ordering::Relaxed);
            self.left(&p);
        }
    }

    /// Where a song that isn't playing any more goes on from (its start, if it ended).
    fn left(&self, p: &Playing) {
        if let Some(c) = self.map.lock().get_mut(&p.id) {
            c.at = if p.ended.load(Ordering::Relaxed) { 0.0 } else { p.seconds() };
            c.sent.parts.rest();
        }
    }

    /// Lets go of the ones wanted longest ago, past `KEEP`.
    fn make_room(&self) {
        let playing = self.now.lock().as_ref().map(|p| p.id.clone());
        let mut map = self.map.lock();
        while map.len() > KEEP {
            let old = map.iter().filter(|(id, c)| !c.loading && Some(*id) != playing.as_ref()).min_by_key(|(_, c)| c.used).map(|(id, _)| id.clone());
            let Some(id) = old else { return };
            map.remove(&id);
        }
    }
}

impl Engine {
    /// A song sent in a conversation, as it is now. (None: it hasn't been asked for.)
    pub fn song(&self, id: &str) -> Option<View> {
        self.shared.songs.view(id)
    }

    /// Whether a song's on its way (one at a time comes by itself).
    pub fn songs_busy(&self) -> bool {
        self.shared.songs.map.lock().values().any(|c| c.loading)
    }

    /// Gets a song's file, to look at; `play`: and plays it once it's here.
    pub fn load_song(&self, server: &str, a: &Attachment, play: bool) {
        let songs = &self.shared.songs;
        if let Some(c) = songs.map.lock().get_mut(&a.id).filter(|c| c.failed.is_none()) {
            if play && c.loading {
                c.play_when_here = true;
                c.sent.hurry();
            }
            return;
        }
        let Ok(sent) = self.open_film(server, &a.id) else { return };
        if play {
            sent.hurry();
        }
        let song = Song { ext: extension(&a.name), sent: sent.clone(), used: Instant::now(), loading: true, failed: None, length: 0.0, bars: Default::default(), at: 0.0, play_when_here: play };
        songs.map.lock().insert(a.id.clone(), song);
        songs.make_room();
        let (shared, id, ext) = (self.shared.clone(), a.id.clone(), extension(&a.name));
        let spawned = std::thread::Builder::new().name("pyr-song-look".into()).spawn(move || {
            let looked = whole(&sent).and_then(|b| Sound::open(b, &ext).and_then(|mut s| measure(&mut s)).map_err(|e| format!("{e:#}")));
            sent.parts.rest();
            let mut play = false;
            if let Some(c) = shared.songs.map.lock().get_mut(&id) {
                c.loading = false;
                play = std::mem::take(&mut c.play_when_here) && looked.is_ok();
                match looked {
                    Ok((length, bars)) => (c.length, c.bars) = (length, Arc::new(bars)),
                    Err(e) => {
                        tracing::info!("a song in a conversation can't be played: {e}");
                        c.failed = Some(e);
                    }
                }
            }
            if play {
                start(&shared, &id, 0.0, false);
            }
            (shared.repaint)();
        });
        if spawned.is_err() {
            songs.map.lock().remove(&a.id);
        }
    }

    /// Plays a song that's here from where it was (what else plays stops), or pauses it.
    pub fn toggle_song(&self, id: &str) {
        let songs = &self.shared.songs;
        let now = songs.now.lock().clone().filter(|p| p.id == id);
        match now {
            Some(p) => drop(p.paused.fetch_xor(true, Ordering::Relaxed)),
            None => {
                let at = songs.map.lock().get(id).map_or(0.0, |c| c.at);
                start(&self.shared, id, at, false);
            }
        }
        (self.shared.repaint)();
    }

    /// Goes to `secs` in a song that's here. (One that isn't playing waits there.)
    pub fn seek_song(&self, id: &str, secs: f64) {
        let songs = &self.shared.songs;
        let now = songs.now.lock().clone().filter(|p| p.id == id);
        match now {
            Some(p) => p.go(secs),
            None => {
                if let Some(c) = songs.map.lock().get_mut(id) {
                    c.at = secs.max(0.0);
                }
            }
        }
        (self.shared.repaint)();
    }

    /// Something else plays, or its conversation's left: the song that's playing stops where it is, and
    /// one that was to play once it's here doesn't any more.
    pub fn quiet_songs(&self) {
        self.shared.songs.map.lock().values_mut().for_each(|c| c.play_when_here = false);
        self.shared.songs.stop();
    }

    /// How loud songs are, 0 to 1.
    pub fn song_volume(&self, v: f32) {
        self.shared.songs.volume.store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }
}

/// All of a song's file, once it's come.
fn whole(sent: &Sent) -> Result<Arc<Vec<u8>>, String> {
    let n = sent.parts.len() as usize;
    sent.parts.read(0, n).map(Arc::new).map_err(|t| match t {
        Trouble::Gone(why) => why,
        t => t.words(),
    })
}

/// How long a sound is, and its bars. (All of it is decoded, unless it says it's a long one.)
fn measure(s: &mut Sound) -> Result<(f64, Vec<f32>)> {
    if s.length.is_some_and(|l| l > BARS_MAX_SECS) {
        return Ok((s.length.unwrap_or(0.0), Vec::new()));
    }
    // (A twentieth of a second at a time.)
    const STEP: usize = RATE / 20 * 2;
    let (mut levels, mut left, mut frames) = (Vec::new(), Vec::new(), 0usize);
    while let Some(pcm) = s.next() {
        frames += pcm.len() / 2;
        left.extend_from_slice(&pcm);
        let whole = left.len() / STEP * STEP;
        levels.extend(left[..whole].chunks(STEP).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / STEP as f32).sqrt()));
        left.drain(..whole);
        if frames as f64 / RATE as f64 > BARS_MAX_SECS {
            // (It didn't say, and it's long: where it ends is only known once it's played.)
            return Ok((s.length.unwrap_or(0.0), Vec::new()));
        }
    }
    if frames == 0 {
        bail!("There's no sound in that file.");
    }
    Ok((frames as f64 / RATE as f64, bars(&levels)))
}

/// `BARS` bars of `levels`, the loudest 1.
fn bars(levels: &[f32]) -> Vec<f32> {
    if levels.is_empty() {
        return Vec::new();
    }
    let n = levels.len();
    let of: Vec<f32> = (0..BARS)
        .map(|i| {
            let (a, b) = (i * n / BARS, ((i + 1) * n / BARS).max(i * n / BARS + 1).min(n));
            levels[a.min(n - 1)..b].iter().sum::<f32>() / (b - a.min(n - 1)) as f32
        })
        .collect();
    let top = of.iter().copied().fold(1e-6f32, f32::max);
    // (Lifted, so a quiet verse beside a loud chorus still shows.)
    of.iter().map(|v| (v / top).powf(0.8)).collect()
}

fn start(shared: &Arc<Shared>, id: &str, from: f64, paused: bool) {
    let songs = &shared.songs;
    songs.stop();
    let Some((ext, sent, length)) = songs.map.lock().get_mut(id).filter(|c| !c.loading && c.failed.is_none()).map(|c| {
        c.used = Instant::now();
        (c.ext.clone(), c.sent.clone(), c.length)
    }) else {
        return;
    };
    let from = if from >= length - 0.2 { 0.0 } else { from };
    let at = (from * 1e6) as u64;
    let p = Arc::new(Playing { id: id.to_string(), stop: false.into(), paused: paused.into(), ended: false.into(), at: at.into(), to: at.into(), seeks: 0.into() });
    *songs.now.lock() = Some(p.clone());
    let shared2 = shared.clone();
    let spawned = std::thread::Builder::new().name("pyr-song".into()).spawn(move || {
        let shared = shared2;
        match whole(&sent).and_then(|b| Sound::open(b, &ext).map_err(|e| format!("{e:#}"))) {
            Ok(sound) => {
                // (What's open of it is in the decoder now.)
                sent.parts.rest();
                play(&shared, &p, sound, length);
            }
            Err(e) => tracing::warn!("a song didn't play: {e}"),
        }
        // (Over by itself, or left paused: it goes on from there when it's played again.)
        let mine = {
            let mut now = shared.songs.now.lock();
            let mine = now.as_ref().is_some_and(|n| Arc::ptr_eq(n, &p));
            if mine {
                *now = None;
            }
            mine
        };
        if mine {
            shared.songs.left(&p);
        }
        (shared.repaint)();
    });
    if spawned.is_err() {
        songs.stop();
    }
}

/// The song's own thread: its sound to the speakers, and where it is by what they've played (by the clock,
/// when there are none).
fn play(shared: &Arc<Shared>, p: &Playing, mut sound: Sound, length: f64) {
    // Queued ahead at the speakers: the rest of the PC can be busy.
    const AHEAD_MS: f32 = 90.0;
    let mut out: Option<(OutputDevice, Option<String>)> = None;
    let mut try_again = Instant::now();
    let mut pcm: std::collections::VecDeque<f32> = Default::default();
    let mut done = false;
    let mut sought = p.seeks.load(Ordering::Acquire);
    // What's been handed to the speakers, up to here (seconds).
    let mut handed = p.target();
    if handed > 0.0 {
        sound.seek(handed);
    }
    let (mut last, mut told) = (Instant::now(), Instant::now());
    let mut paused: Option<Instant> = None;
    let mut chunk = [0f32; 960];
    while !p.stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(if paused.is_some() { 30 } else { 5 }));
        let step = last.elapsed().as_secs_f64();
        last = Instant::now();
        let seeks = p.seeks.load(Ordering::Acquire);
        if seeks != sought {
            sought = seeks;
            handed = p.target();
            pcm.clear();
            done = false;
            sound.seek(handed);
            // (What's queued at the speakers is from before.)
            crate::drop_later(out.take());
            p.set(handed);
            paused = paused.map(|_| Instant::now());
        }
        if p.paused.load(Ordering::Relaxed) {
            if paused.get_or_insert_with(Instant::now).elapsed() > REST {
                return;
            }
            continue;
        }
        paused = None;
        if told.elapsed() > Duration::from_millis(100) {
            told = Instant::now();
            (shared.repaint)();
        }
        let device = shared.state.read_recursive().settings.output_device.clone();
        if let Some(why) = out.as_mut().and_then(|(d, _)| d.trouble(Duration::from_secs(1))) {
            tracing::warn!("a song: the speakers stopped ({why}); opening them again");
            crate::drop_later(out.take());
        }
        // (Where Pyr's own sounds are off, a test's say, a song's are too.)
        if shared.sfx.is_some() && out.as_ref().is_none_or(|(_, d)| *d != device) && Instant::now() >= try_again {
            out = OutputDevice::open(device.as_deref()).ok().map(|d| (d, device));
            try_again = Instant::now() + Duration::from_secs(2);
            // (Opening them took a moment that wasn't played.)
            last = Instant::now();
        }
        let Some((dev, _)) = &mut out else {
            handed += step;
            p.set(handed.min(length));
            if handed >= length {
                p.ended.store(true, Ordering::Relaxed);
                return;
            }
            continue;
        };
        let gain = f32::from_bits(shared.songs.volume.load(Ordering::Relaxed));
        let mut turns = 0;
        while dev.buffered_ms() < AHEAD_MS && turns < 20 {
            turns += 1;
            while pcm.len() < chunk.len() && !done {
                match sound.next() {
                    Some(more) => pcm.extend(more),
                    None => done = true,
                }
            }
            if pcm.is_empty() {
                break;
            }
            for v in chunk.iter_mut() {
                *v = (pcm.pop_front().unwrap_or(0.0) * gain).clamp(-1.0, 1.0);
            }
            dev.write(&chunk);
            handed += 0.01;
        }
        let queued = f64::from(dev.buffered_ms()) / 1000.0;
        if done && pcm.is_empty() && queued <= 0.005 {
            p.ended.store(true, Ordering::Relaxed);
            return;
        }
        p.set((handed - queued).clamp(0.0, length.max(handed)));
    }
}

/// A file's bytes to read from, without a copy.
struct Bytes(Arc<Vec<u8>>);
impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

enum Decoding {
    Symphonia(Box<dyn Decoder>),
    /// (Symphonia reads Ogg Opus but doesn't decode it; calls' own decoder does.)
    Opus(opus::Decoder, usize),
}

/// A sound file, a little at a time as 48 kHz stereo.
struct Sound {
    format: Box<dyn FormatReader>,
    decoding: Decoding,
    track: u32,
    base: Option<TimeBase>,
    rate: usize,
    to_48k: Option<(Resampler, Resampler)>,
    /// Sound before this is passed over (after a jump).
    from: Option<f64>,
    /// How long it says it is.
    length: Option<f64>,
}

impl Sound {
    fn open(bytes: Arc<Vec<u8>>, ext: &str) -> Result<Sound> {
        let mss = MediaSourceStream::new(Box::new(Cursor::new(Bytes(bytes))), Default::default());
        let mut hint = Hint::new();
        hint.with_extension(ext);
        let format = symphonia::default::get_probe()
            .format(&hint, mss, &FormatOptions { enable_gapless: true, ..Default::default() }, &MetadataOptions::default())
            .map_err(|_| anyhow!("Pyr can't read that sound file."))?
            .format;
        // (A video's other tracks have no codec Symphonia knows.)
        let known = |t: &&symphonia::core::formats::Track| {
            let c = t.codec_params.codec;
            c == CODEC_TYPE_OPUS || (c != CODEC_TYPE_NULL && symphonia::default::get_codecs().get_codec(c).is_some())
        };
        let t = format.tracks().iter().find(known).ok_or_else(|| anyhow!("There's no sound in that file Pyr can play."))?;
        let (track, params) = (t.id, t.codec_params.clone());
        let decoding = if params.codec == CODEC_TYPE_OPUS {
            let ch = params.channels.map_or(2, |c| c.count());
            if !(1..=2).contains(&ch) {
                bail!("Pyr can't play Opus sound with more than two channels.");
            }
            Decoding::Opus(opus::Decoder::new(RATE as u32, if ch == 2 { opus::Channels::Stereo } else { opus::Channels::Mono })?, ch)
        } else {
            Decoding::Symphonia(symphonia::default::get_codecs().make(&params, &DecoderOptions::default()).map_err(|_| anyhow!("Pyr can't play that kind of sound."))?)
        };
        let length = params.time_base.zip(params.n_frames).map(|(b, n)| seconds(b.calc_time(n)));
        Ok(Sound { format, decoding, track, base: params.time_base, rate: RATE, to_48k: None, from: None, length })
    }

    fn seek(&mut self, secs: f64) {
        let time = Time::new(secs.max(0.0) as u64, secs.max(0.0).fract());
        if let Err(e) = self.format.seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(self.track) }) {
            tracing::debug!("a clip's sound didn't go to {secs:.1} s: {e}");
        }
        match &mut self.decoding {
            Decoding::Symphonia(d) => d.reset(),
            Decoding::Opus(d, _) => drop(d.reset_state()),
        }
        self.to_48k = None;
        self.from = Some(secs);
    }

    /// The next of it (stereo, 48 kHz), or that it's over.
    fn next(&mut self) -> Option<Vec<f32>> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(_) => return None,
            };
            if packet.track_id() != self.track {
                continue;
            }
            let mut out = Vec::new();
            match &mut self.decoding {
                Decoding::Symphonia(d) => match d.decode(&packet) {
                    Ok(b) if b.frames() > 0 => {
                        let spec = *b.spec();
                        let ch = spec.channels.count().max(1);
                        self.rate = spec.rate as usize;
                        let mut s = SampleBuffer::<f32>::new(b.capacity() as u64, spec);
                        s.copy_interleaved_ref(b);
                        out.extend(s.samples().chunks_exact(ch).flat_map(|f| [f[0], *f.get(1).unwrap_or(&f[0])]));
                    }
                    // (A damaged bit: past it.)
                    Ok(_) | Err(SymErr::DecodeError(_)) => continue,
                    Err(_) => return None,
                },
                Decoding::Opus(d, ch) => {
                    // (Opus packets hold up to 120 ms.)
                    let mut b = vec![0f32; 5760 * *ch];
                    let Ok(n) = d.decode_float(&packet.data, &mut b, false) else { continue };
                    out.extend(b[..n * *ch].chunks_exact(*ch).flat_map(|f| [f[0], *f.get(1).unwrap_or(&f[0])]));
                }
            }
            if let (Some(from), Some(base)) = (self.from, self.base) {
                let skip = ((from - seconds(base.calc_time(packet.ts()))) * self.rate as f64).round();
                if skip >= (out.len() / 2) as f64 {
                    continue;
                }
                out.drain(..skip.max(0.0) as usize * 2);
                self.from = None;
            }
            if self.rate == RATE || !(8_000..=384_000).contains(&self.rate) {
                return Some(out);
            }
            let rate = self.rate as u32;
            let (l, r) = self.to_48k.get_or_insert_with(|| (Resampler::new(rate, RATE as u32), Resampler::new(rate, RATE as u32)));
            let side = |i: usize| out.iter().skip(i).step_by(2).copied().collect::<Vec<f32>>();
            let (mut a, mut b) = (Vec::new(), Vec::new());
            l.process(&side(0), &mut a);
            r.process(&side(1), &mut b);
            return Some(a.into_iter().zip(b).flat_map(|(l, r)| [l, r]).collect());
        }
    }
}

fn seconds(t: Time) -> f64 {
    t.seconds as f64 + t.frac
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second and a half: half a second of nothing, then a tone (a WAV file, 44.1 kHz stereo).
    fn wav() -> Arc<Vec<u8>> {
        let n = 66_150u32;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + n * 4).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        for v in [16u32, 1 | 2 << 16, 44_100, 176_400, 4 | 16 << 16] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(n * 4).to_le_bytes());
        for i in 0..n {
            let v = if i < 22_050 { 0.0 } else { (i as f32 * 0.06).sin() * 12_000.0 } as i16;
            b.extend_from_slice(&v.to_le_bytes());
            b.extend_from_slice(&v.to_le_bytes());
        }
        Arc::new(b)
    }

    #[test]
    fn what_plays_as_a_song() {
        assert!(is_song("Song.MP3", 4_200_000) && is_song("a.b.flac", MAX));
        for (name, size) in [("notes.txt", 10), ("mp3", 10), ("long.mp3", MAX + 1), ("empty.mp3", 0), ("film.mp4", 10)] {
            assert!(!is_song(name, size), "{name}");
        }
    }

    #[test]
    fn a_sound_is_measured_and_its_bars_say_where_it_is_loud() {
        let (length, bars) = measure(&mut Sound::open(wav(), "wav").unwrap()).unwrap();
        assert!((length - 1.5).abs() < 0.02, "{length}");
        assert_eq!(bars.len(), BARS);
        assert!(bars[..BARS / 4].iter().all(|b| *b < 0.05) && bars[BARS / 2..].iter().all(|b| *b > 0.8), "{bars:?}");
    }

    #[test]
    fn a_jump_lands_where_it_was_to() {
        let mut s = Sound::open(wav(), "wav").unwrap();
        s.seek(0.25);
        let mut pcm = Vec::new();
        while let Some(more) = s.next() {
            pcm.extend(more);
        }
        let quiet = pcm.chunks(2).take_while(|f| f[0].abs() < 0.02).count() as f64 / RATE as f64;
        assert!((quiet - 0.25).abs() < 0.01, "{quiet}");
        assert!((pcm.len() as f64 / 2.0 / RATE as f64 - 1.25).abs() < 0.02);
    }

    #[test]
    fn what_isnt_a_sound_says_so() {
        assert!(Sound::open(Arc::new(b"not a sound at all".repeat(100)), "mp3").is_err());
    }
}
