//! A sound file somebody sent, read a little at a time as 48 kHz stereo (0.16.27).
//!
//! It's opened as soon as it's on the window, so nothing it says of itself is believed. The library that decodes it
//! (Symphonia) takes a file's word for how much memory its parts want: a few hundred bytes that claim four thousand
//! million tags have it ask for a hundred gigabytes, and a program that can't have what it asks for is stopped there
//! and then, every time the conversation's opened. So the library gets only what's been looked at here first:
//! - an MP3's sound without its tags, and a FLAC's after a start that's made here;
//! - an M4A is read as a film is (`clip::mp4`), and a WAV, an AAC file and an Ogg (Opus, Vorbis, FLAC) here.
//!
//! What's left to the library is what it's good at, decoding. If that comes to grief, it's caught, and the song's over
//! (`safely`). `tests/song_files.rs` tries it all with files that are broken in every way.
//!
//! A song's read from where it's kept as it's wanted: a long one isn't in memory while it plays.

use std::cell::Cell;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use symphonia::core::audio::{Channels, SampleBuffer};
use symphonia::core::codecs::{self, CodecParameters, CodecType, Decoder, DecoderOptions};
use symphonia::core::errors::Error as SymErr;
use symphonia::core::formats::{FormatOptions, FormatReader, Packet, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::units::{Time, TimeBase};
use symphonia::default::formats::{FlacReader, MpaReader};

use crate::audio::resample::Resampler;
use crate::clip::{Bytes, Trouble, mp4, sound};

const RATE: u32 = 48_000;
const NOT_SOUND: &str = "Pyr can't read that sound file.";
const NO_KIND: &str = "Pyr can't play that kind of sound.";
pub(super) const NO_SOUND: &str = "There's no sound in that file.";

/// Nothing in a real file takes this long to find. (A hundred megabytes are read through in a second or two.)
const PATIENCE: Duration = Duration::from_secs(10);
/// This many damaged pieces one after another, and there's nothing more to come.
const BAD: u32 = 500;
/// This many pieces past the end an MP3 says it has, and it's several put end to end: the first spoke for itself alone.
const PAST: u32 = 5;

/// A sound file, a little at a time as 48 kHz stereo.
pub struct Sound {
    file: Src,
    kind: Box<dyn Kind>,
    /// To 48 kHz from its own rate, each side.
    to_48k: Option<(u32, Resampler, Resampler)>,
    /// Sound before this is passed over (seconds).
    from: Option<f64>,
    /// How long it says it is.
    pub length: Option<f64>,
    /// Reading it came to grief: there's no more of it.
    broken: bool,
}

/// One kind of file, a little at a time.
trait Kind {
    fn next(&mut self) -> Option<Stretch>;
    /// What comes next is from there, or a little before.
    fn seek(&mut self, secs: f64);
}

/// Some of a sound: when it begins (seconds), how many samples a second, and left and right after one another.
struct Stretch {
    at: Option<f64>,
    rate: u32,
    pcm: Vec<f32>,
}

impl Sound {
    /// Opens a sound file (`ext`: how its name ends, for one that doesn't begin as any does). Why not, if it can't be
    /// played.
    pub fn open(src: Arc<dyn Bytes>, ext: &str) -> Result<Sound, String> {
        let file = Arc::new(File { src, until: Mutex::new(Instant::now() + PATIENCE) });
        let src = file.clone();
        let (kind, length) = safely(|| open(src, ext)).unwrap_or(Err(NOT_SOUND.into()))?;
        // (Nobody's song is longer than two days.)
        let length = length.filter(|l| *l > 0.0 && *l < 172_800.0);
        Ok(Sound { file, kind, to_48k: None, from: Some(0.0), length, broken: false })
    }

    pub fn seek(&mut self, secs: f64) {
        let secs = if secs.is_finite() { secs.clamp(0.0, 1e6) } else { 0.0 };
        self.file.patience();
        self.broken |= safely(|| self.kind.seek(secs)).is_none();
        self.to_48k = None;
        self.from = Some(secs);
    }

    /// The next of it (stereo, 48 kHz), or that it's over.
    pub fn next(&mut self) -> Option<Vec<f32>> {
        self.file.patience();
        while !self.broken {
            let Some(more) = safely(|| self.kind.next()) else {
                self.broken = true;
                return None;
            };
            let Stretch { at, rate, mut pcm } = more?;
            if let (Some(from), Some(at)) = (self.from, at) {
                let skip = ((from - at) * f64::from(rate)).round().max(0.0);
                if skip >= (pcm.len() / 2) as f64 {
                    continue;
                }
                pcm.drain(..skip as usize * 2);
            }
            if pcm.is_empty() {
                continue;
            }
            self.from = None;
            // (What isn't a number, or is far too loud, isn't sound.)
            pcm.iter_mut().for_each(|v| *v = if v.is_finite() { v.clamp(-8.0, 8.0) } else { 0.0 });
            if rate == RATE {
                return Some(pcm);
            }
            if self.to_48k.as_ref().is_none_or(|r| r.0 != rate) {
                self.to_48k = Some((rate, Resampler::new(rate, RATE), Resampler::new(rate, RATE)));
            }
            let (_, l, r) = self.to_48k.as_mut()?;
            let (mut a, mut b) = (Vec::new(), Vec::new());
            l.process(&pcm.iter().step_by(2).copied().collect::<Vec<_>>(), &mut a);
            r.process(&pcm.iter().skip(1).step_by(2).copied().collect::<Vec<_>>(), &mut b);
            if !a.is_empty() {
                return Some(a.into_iter().zip(b).flat_map(|(l, r)| [l, r]).collect());
            }
        }
        None
    }
}

thread_local! {
    static READING: Cell<bool> = const { Cell::new(false) };
}

/// Whether this thread is in the middle of somebody's sound file. If it comes to grief there, that's the file, not Pyr:
/// it's caught, and nobody needs telling.
pub fn reading() -> bool {
    READING.get()
}

/// `None`: it came to grief.
fn safely<T>(f: impl FnOnce() -> T) -> Option<T> {
    READING.set(true);
    let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok();
    READING.set(false);
    got
}

/// The file, for as long as it's worth waiting for: one that's made to keep whoever reads it busy is let go of.
struct File {
    src: Arc<dyn Bytes>,
    until: Mutex<Instant>,
}

type Src = Arc<File>;

impl File {
    fn patience(&self) {
        *self.until.lock() = Instant::now() + PATIENCE;
    }
}

impl Bytes for File {
    fn len(&self) -> u64 {
        self.src.len()
    }

    fn read(&self, at: u64, n: usize) -> Result<Vec<u8>, Trouble> {
        if Instant::now() > *self.until.lock() {
            return Err(Trouble::Stopped);
        }
        self.src.read(at, n)
    }
}

fn why(t: Trouble) -> String {
    match t {
        Trouble::Gone(why) => why,
        Trouble::Cant(_) => NO_KIND.into(),
        _ => NOT_SOUND.into(),
    }
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    b.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Whether that's a rate sound comes at.
fn fair(rate: u32) -> bool {
    (2_000..=768_000).contains(&rate)
}

/// A file of one kind, and how long it says it is (seconds).
type Opened = (Box<dyn Kind>, Option<f64>);

fn open(src: Src, ext: &str) -> Result<Opened, String> {
    let from = past_tags(&src);
    let b = src.read(from, src.len().saturating_sub(from).min(16) as usize).map_err(why)?;
    let is = |at: usize, word: &[u8]| b.get(at..at + word.len()) == Some(word);
    let syncs = |mask: u8, to: u8| b.len() > 1 && b[0] == 0xff && b[1] & mask == to;
    // What it is, by how it begins; by its name, for the kinds that can begin with anything.
    let kind = if is(0, b"RIFF") && is(8, b"WAVE") {
        "wav"
    } else if is(0, b"fLaC") {
        "flac"
    } else if is(0, b"OggS") {
        "ogg"
    } else if is(4, b"ftyp") {
        "m4a"
    } else if syncs(0xf6, 0xf0) {
        "aac"
    } else if syncs(0xe0, 0xe0) {
        "mp3"
    } else {
        ext
    };
    match kind {
        "wav" => wav(src, from),
        "flac" => library(FlacReader::try_new(flac(src, from)?, &options())),
        "mp3" => library(MpaReader::try_new(stream(Vec::new(), src, from, u64::MAX), &options())),
        "ogg" | "oga" | "opus" => Ogg::open(src, from),
        "m4a" => {
            let film = mp4::read(src.as_ref()).map_err(why)?;
            Known::open(src, film.sound.ok_or(NO_SOUND)?, film.length)
        }
        "aac" => {
            let (track, length) = aac(&src, from)?;
            Known::open(src, track, length)
        }
        _ => Err(NOT_SOUND.into()),
    }
}

/// Where the file goes on after the tags some have at their start (ID3: the song's name, its cover...).
fn past_tags(src: &Src) -> u64 {
    let mut at = 0;
    for _ in 0..8 {
        let Ok(b) = src.read(at, 10) else { break };
        if &b[..3] != b"ID3" || b[6..10].iter().any(|x| *x > 127) {
            break;
        }
        let size = b[6..10].iter().fold(0, |n, x| n << 7 | u64::from(*x));
        let next = at + 10 + size + if b[5] & 0x10 != 0 { 10 } else { 0 };
        if next >= src.len() {
            break;
        }
        at = next;
    }
    at
}

// ------------------------------------------------------------ what the library reads

/// A file as one of the library's readers sees it: a start that's made here, and what's in the file from there to there.
struct Window {
    head: Vec<u8>,
    src: Src,
    from: u64,
    to: u64,
    at: u64,
}

fn stream(head: Vec<u8>, src: Src, from: u64, to: u64) -> MediaSourceStream {
    let to = to.min(src.len()).max(from);
    MediaSourceStream::new(Box::new(Window { head, src, from, to, at: 0 }), Default::default())
}

impl Window {
    fn len(&self) -> u64 {
        self.head.len() as u64 + (self.to - self.from)
    }
}

impl Read for Window {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = self.len().saturating_sub(self.at).min(out.len() as u64) as usize;
        let head = self.head.len() as u64;
        let n = if self.at < head {
            let left = &self.head[self.at as usize..];
            let n = n.min(left.len());
            out[..n].copy_from_slice(&left[..n]);
            n
        } else {
            let b = self.src.read(self.from + (self.at - head), n).map_err(|t| std::io::Error::other(t.words()))?;
            out[..n].copy_from_slice(&b);
            n
        };
        self.at += n as u64;
        Ok(n)
    }
}

impl Seek for Window {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let at = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.len().checked_add_signed(n),
            SeekFrom::Current(n) => self.at.checked_add_signed(n),
        };
        self.at = at.ok_or(std::io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

impl MediaSource for Window {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.len())
    }
}

/// A FLAC's sound, and of all that's said before it only what every one has to say (34 bytes: its rate, its length...).
fn flac(src: Src, from: u64) -> Result<MediaSourceStream, String> {
    let (mut at, mut info) = (from + 4, None);
    for _ in 0..1000 {
        let b = src.read(at, 4).map_err(why)?;
        let size = u32::from_be_bytes([0, b[1], b[2], b[3]]);
        if b[0] & 0x7f == 0 && size == 34 && info.is_none() {
            info = Some(src.read(at + 4, 34).map_err(why)?);
        }
        at += 4 + u64::from(size);
        if b[0] & 0x80 != 0 {
            let head = [b"fLaC\x80\0\0\x22".to_vec(), info.ok_or(NOT_SOUND)?].concat();
            return Ok(stream(head, src, at, u64::MAX));
        }
    }
    Err(NOT_SOUND.into())
}

fn options() -> FormatOptions {
    FormatOptions { enable_gapless: true, ..Default::default() }
}

/// A file read by one of the library's own readers.
struct Library {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track: u32,
    base: Option<TimeBase>,
    /// Pieces in a row that are past its end, as it says. More than an encoder leaves there, and it isn't its end.
    past: u32,
}

fn library(format: Result<impl FormatReader + 'static, SymErr>) -> Result<Opened, String> {
    let format = format.map_err(|e| if matches!(e, SymErr::Unsupported(_)) { NO_KIND } else { NOT_SOUND })?;
    let t = format.tracks().first().ok_or(NO_SOUND)?;
    let (track, params) = (t.id, t.codec_params.clone());
    if !params.sample_rate.is_some_and(fair) {
        return Err(NOT_SOUND.into());
    }
    let decoder = decoder(&params)?;
    let length = params.time_base.zip(params.n_frames).map(|(b, n)| seconds(b.calc_time(n)));
    // (An MP3 whose encoder left no word of itself: how long it is, is guessed from its first half second.)
    let past = if params.delay.is_none() { PAST } else { 0 };
    Ok((Box::new(Library { format: Box::new(format), decoder, track, base: params.time_base, past }), length))
}

fn decoder(params: &CodecParameters) -> Result<Box<dyn Decoder>, String> {
    symphonia::default::get_codecs().make(params, &DecoderOptions::default()).map_err(|_| NO_KIND.into())
}

fn seconds(t: Time) -> f64 {
    t.seconds as f64 + t.frac
}

/// What comes of a piece, left and right after one another, onto `out`; and its rate. `None`: it's damaged.
fn decode(d: &mut dyn Decoder, p: &Packet, out: &mut Vec<f32>) -> Option<u32> {
    let b = d.decode(p).ok()?;
    let spec = *b.spec();
    if b.frames() > 0 {
        let mut s = SampleBuffer::<f32>::new(b.capacity() as u64, spec);
        s.copy_interleaved_ref(b);
        match spec.channels.count() {
            2 => out.extend_from_slice(s.samples()),
            n => {
                let (mut l, mut r) = (Vec::new(), Vec::new());
                sound::fold(s.samples(), n, &mut l, &mut r);
                out.extend(l.into_iter().zip(r).flat_map(|(l, r)| [l, r]));
            }
        }
    }
    Some(spec.rate)
}

impl Kind for Library {
    fn next(&mut self) -> Option<Stretch> {
        let mut pcm = Vec::new();
        for _ in 0..BAD {
            let mut p = self.format.next_packet().ok()?;
            if self.past >= PAST {
                p.trim_end = 0;
            } else if p.dur == 0 && p.trim_end > 0 {
                self.past += 1;
            } else {
                self.past = 0;
            }
            // (Past a damaged bit, and what isn't its sound.)
            if p.track_id() == self.track
                && let Some(rate) = decode(self.decoder.as_mut(), &p, &mut pcm)
                && !pcm.is_empty()
            {
                return Some(Stretch { at: self.base.map(|b| seconds(b.calc_time(p.ts()))), rate, pcm });
            }
        }
        None
    }

    fn seek(&mut self, secs: f64) {
        let time = Time::new(secs as u64, secs.fract());
        if let Err(e) = self.format.seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(self.track) }) {
            tracing::debug!("a song didn't go to {secs:.1} s: {e}");
        }
        self.decoder.reset();
    }
}

// ------------------------------------------------------------ WAV

/// A WAV's sound: blocks of so many bytes, each of them by itself.
struct Plain {
    src: Src,
    decoder: Box<dyn Decoder>,
    rate: u32,
    /// Where it is in the file: from there to there.
    from: u64,
    to: u64,
    block: Block,
    /// The next block.
    i: u64,
}

/// A block's bytes, and the moments of sound in it; and how many are read at once.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Block {
    size: u64,
    moments: u64,
    many: u64,
}

/// (Of all that's said before the sound, only what kind it is counts.)
fn wav(src: Src, from: u64) -> Result<Opened, String> {
    let (len, mut at, mut kind) = (src.len(), from + 12, None);
    for _ in 0..200 {
        let Ok(b) = src.read(at, 8) else { break };
        let (body, size) = (at + 8, u64::from(u32_at(&b, 4)));
        if &b[..4] == b"fmt " && (16..=64).contains(&size) {
            kind = Some(src.read(body, size as usize).map_err(why)?);
        } else if &b[..4] == b"data" {
            // (None, or more than there is, in one that was never finished: all that's there, then.)
            let to = if size == 0 { len } else { len.min(body + size) };
            let (what, block) = kind_of_wav(&kind.ok_or(NOT_SOUND)?)?;
            let (rate, decoder) = (what.sample_rate.unwrap_or(RATE), decoder(&what)?);
            let length = (to - body) / block.size * block.moments;
            return Ok((Box::new(Plain { src, decoder, rate, from: body, to, block, i: 0 }), Some(length as f64 / f64::from(rate))));
        }
        at = body + size + (size & 1);
    }
    Err(NOT_SOUND.into())
}

/// What kind of sound is in a WAV, by the few bytes that say so.
fn kind_of_wav(b: &[u8]) -> Result<(CodecParameters, Block), String> {
    let (tag, sides, rate, block, bits) = (u16_at(b, 0), u16_at(b, 2), u32_at(b, 4), u16_at(b, 12), u16_at(b, 14));
    let mask = 1u64.checked_shl(sides.into()).unwrap_or(0).wrapping_sub(1);
    let sides_are = Channels::from_bits(mask as u32).filter(|_| (1..=32).contains(&sides)).ok_or(NOT_SOUND)?;
    if !fair(rate) {
        return Err(NOT_SOUND.into());
    }
    let sides = u64::from(sides);
    let each = |bytes: u64| Block { size: bytes * sides, moments: 1, many: 2048 };
    // (How much each differs from the last, ADPCM: a block starts with `head` bytes for each side, and has `first`
    // moments in those.)
    let pressed = |head: u64, first: u64| -> Result<Block, String> {
        let size = u64::from(block);
        let more = size.checked_sub(head * sides).filter(|n| *n > 0 && size <= 8192 && sides <= 2).ok_or(NOT_SOUND)?;
        Ok(Block { size, moments: more * 2 / sides + first, many: 1 })
    };
    let (codec, block) = match (if tag == 0xfffe { u16_at(b, 24) } else { tag }, bits) {
        (1, 8) => (codecs::CODEC_TYPE_PCM_U8, each(1)),
        (1, 16) => (codecs::CODEC_TYPE_PCM_S16LE, each(2)),
        (1, 24) => (codecs::CODEC_TYPE_PCM_S24LE, each(3)),
        (1, 32) => (codecs::CODEC_TYPE_PCM_S32LE, each(4)),
        (3, 32) => (codecs::CODEC_TYPE_PCM_F32LE, each(4)),
        (3, 64) => (codecs::CODEC_TYPE_PCM_F64LE, each(8)),
        // (As a telephone does it.)
        (6, _) => (codecs::CODEC_TYPE_PCM_ALAW, each(1)),
        (7, _) => (codecs::CODEC_TYPE_PCM_MULAW, each(1)),
        (2, 4) => (codecs::CODEC_TYPE_ADPCM_MS, pressed(7, 2)?),
        (0x11, 4) => (codecs::CODEC_TYPE_ADPCM_IMA_WAV, pressed(4, 1)?),
        _ => return Err(NO_KIND.into()),
    };
    let mut p = CodecParameters::new();
    p.for_codec(codec).with_sample_rate(rate).with_channels(sides_are).with_max_frames_per_packet(block.many * block.moments).with_frames_per_block(block.moments);
    if matches!(bits, 8 | 16 | 24 | 32 | 64) && !matches!(codec, codecs::CODEC_TYPE_PCM_ALAW | codecs::CODEC_TYPE_PCM_MULAW) {
        p.with_bits_per_sample(bits.into()).with_bits_per_coded_sample(bits.into());
    }
    Ok((p, block))
}

impl Kind for Plain {
    fn next(&mut self) -> Option<Stretch> {
        let (Block { size, moments, many }, mut pcm) = (self.block, Vec::new());
        for _ in 0..BAD {
            let at = self.from.checked_add(self.i.checked_mul(size)?)?;
            let n = (self.to.saturating_sub(at) / size).min(many);
            if n == 0 {
                return None;
            }
            let b = self.src.read(at, (n * size) as usize).ok()?;
            let when = self.i * moments;
            self.i += n;
            if decode(self.decoder.as_mut(), &Packet::new_from_boxed_slice(0, when, n * moments, b.into()), &mut pcm).is_some() {
                return Some(Stretch { at: Some(when as f64 / f64::from(self.rate)), rate: self.rate, pcm });
            }
        }
        None
    }

    fn seek(&mut self, secs: f64) {
        self.i = (secs * f64::from(self.rate)) as u64 / self.block.moments;
    }
}

// ------------------------------------------------------------ M4A and AAC

/// A sound of which it's known where every piece is, and when it's heard: an M4A's (a film's, with no picture), and an
/// AAC file's.
struct Known {
    src: Src,
    track: mp4::Track,
    sound: sound::Sound,
    /// The next piece.
    i: usize,
}

impl Known {
    /// (`length` in millionths of a second.)
    fn open(src: Src, mut track: mp4::Track, length: i64) -> Result<Opened, String> {
        // (No moment of sound takes a quarter of a megabyte.)
        track.pieces.retain(|p| p.len <= 1 << 18);
        let sound = sound::Sound::new(&track).map_err(|_| NO_KIND)?;
        Ok((Box::new(Known { src, track, sound, i: 0 }), Some(length as f64 / 1e6)))
    }
}

impl Kind for Known {
    fn next(&mut self) -> Option<Stretch> {
        loop {
            let p = *self.track.pieces.get(self.i)?;
            self.i += 1;
            let b = self.src.read(p.at, p.len as usize).ok()?;
            let (when, pcm) = self.sound.push(&b, p.when).ok()?;
            if !pcm.is_empty() {
                return Some(Stretch { at: Some(when as f64 / 1e6), rate: RATE, pcm: pcm.to_vec() });
            }
        }
    }

    fn seek(&mut self, secs: f64) {
        // (A few before it: each piece leans on the last.)
        self.i = self.track.pieces.partition_point(|p| p.when as f64 <= secs * 1e6).saturating_sub(4);
        self.sound.reset();
    }
}

/// An AAC file, as recorders and radios write it: seven bytes before every piece say what it is, and how long (ADTS).
/// Where the pieces are, and how long all of it is (millionths of a second).
fn aac(src: &Src, from: u64) -> Result<(mp4::Track, i64), String> {
    /// Six hours of them.
    const MOST: usize = 1 << 20;
    /// Junk before the first of them, or between two, is passed over if it isn't more than this.
    const JUNK: u32 = 1 << 16;
    let (mut at, mut lost, mut when) = (from, 0, 0i64);
    let mut track: Option<mp4::Track> = None;
    while at + 7 <= src.len() && lost < JUNK {
        let b = src.read(at, 7).map_err(why)?;
        let len = u32::from_be_bytes([0, b[3] & 3, b[4], b[5]]) >> 5;
        let head = if b[1] & 1 == 0 { 9 } else { 7 };
        // Its kind, its rate and its channels, as an M4A says them.
        let (kind, rate, sides) = (b[2] >> 6, b[2] >> 2 & 15, (b[2] & 1) << 2 | b[3] >> 6);
        let setup = [(kind + 1) << 3 | rate >> 1, (rate & 1) << 7 | sides << 3];
        let begins = b[0] == 0xff && b[1] & 0xf6 == 0xf0 && rate < 13 && len > head && at + u64::from(len) <= src.len();
        let Some((_, rate, sides)) = sound::asc(&setup).filter(|_| begins && track.as_ref().is_none_or(|t| t.setup == setup)) else {
            (at, lost) = (at + 1, lost + 1);
            continue;
        };
        let t = track.get_or_insert_with(|| mp4::Track { codec: mp4::Codec::Aac, setup: setup.to_vec(), pieces: Vec::new(), size: (0, 0), shown: (0, 0), turn: 0, matrix: None, full_range: false, rate, channels: u16::from(sides) });
        if t.pieces.len() == MOST {
            break;
        }
        t.pieces.push(mp4::Piece { at: at + u64::from(head), len: len - head, when, key: true });
        when = t.pieces.len() as i64 * 1024 * 1_000_000 / i64::from(rate);
        (at, lost) = (at + u64::from(len), 0);
    }
    track.map(|t| (t, when)).ok_or(NOT_SOUND.into())
}

// ------------------------------------------------------------ Ogg

/// An Ogg file with Opus, Vorbis or FLAC in it: pages, with pieces of the sound in them.
struct Ogg {
    src: Src,
    pages: Vec<Page>,
    /// The page that's open: which, how its pieces are cut up, and what's in it. The next cut, and where that is.
    page: usize,
    cuts: Vec<u8>,
    body: Vec<u8>,
    cut: usize,
    off: usize,
    /// Where its sound begins: the page, the cut, and where that is.
    first: (usize, usize, usize),
    how: How,
    rate: u32,
    /// Where the sound begins, by the pages' count (samples), and what's heard first.
    base: i64,
    early: i64,
    /// How far the sound's got, and whether a page said so.
    at: i64,
    told: bool,
    /// Damaged pieces since the last good one.
    bad: u32,
}

enum How {
    Opus(opus::Decoder, Vec<f32>),
    Library(Box<dyn Decoder>),
}

/// A page: where it is in the file, and how far the sound's got by its end (samples; below 0: no piece ends on it).
struct Page {
    at: u64,
    ends: i64,
    /// It begins with the rest of a piece the one before it left open.
    goes_on: bool,
}

/// No more pages than this: a hundred megabytes have some 25,000.
const MOST_PAGES: usize = 300_000;
/// The longest piece of an Ogg, tables and all (a real one's a tenth of that).
const LONGEST: usize = 1 << 20;
/// Vorbis's biggest step: a page that says it ends further back than that isn't believed.
const STEP: i64 = 8192;

impl Ogg {
    fn open(src: Src, from: u64) -> Result<Opened, String> {
        let pages = pages(&src, from).map_err(why)?;
        let ends = pages.iter().rev().map(|p| p.ends).find(|e| *e >= 0).unwrap_or(0);
        let mut o = Ogg { src, pages, page: 0, cuts: Vec::new(), body: Vec::new(), cut: 0, off: 0, first: (0, 0, 0), how: How::opus(0)?, rate: RATE, base: 0, early: 0, at: 0, told: false, bad: 0 };
        if !o.load(0) {
            return Err(NOT_SOUND.into());
        }
        let head = o.piece(true).ok_or(NOT_SOUND)?.0;
        if head.starts_with(b"OpusHead") {
            // (More channels than two are more than one Opus in a piece.)
            if head.len() < 19 || head[9] > 2 || (head[18] != 0 && head.get(19) != Some(&1)) {
                return Err(NO_KIND.into());
            }
            // Its tags: as long as they like, they aren't read.
            o.piece(false).ok_or(NOT_SOUND)?;
            o.early = i64::from(u16_at(&head, 10));
            // (How much louder it's to be played, or quieter.)
            o.how = How::opus(u16_at(&head, 16) as i16)?;
        } else if head.starts_with(b"\x01vorbis") {
            o.piece(false).ok_or(NOT_SOUND)?;
            let tables = o.piece(true).ok_or(NOT_SOUND)?.0;
            if !tables.starts_with(b"\x05vorbis") || !fair_tables(&tables[7..]) {
                return Err(NOT_SOUND.into());
            }
            // (The decoder reads these thirty and then the tables, one after the other: with more here, or less, it'd
            // take for tables what wasn't measured.)
            let head = head.get(..30).ok_or(NOT_SOUND)?.to_vec();
            o.rate = u32_at(&head, 12);
            o.how = How::library(codecs::CODEC_TYPE_VORBIS, [head, tables].concat())?;
        } else {
            let info = head.get(17..51).filter(|_| &head[9..13] == b"fLaC").ok_or(NOT_SOUND)?.to_vec();
            o.rate = u32::from_be_bytes([0, info[10], info[11], info[12]]) >> 4;
            o.how = How::library(codecs::CODEC_TYPE_FLAC, info)?;
            // (How many pieces of tags there are isn't always said. The sound's first is the one that begins as sound does.)
            loop {
                o.first = (o.page, o.cut, o.off);
                if o.piece(true).ok_or(NOT_SOUND)?.0.first() == Some(&0xff) {
                    break;
                }
            }
            if !o.back() {
                return Err(NOT_SOUND.into());
            }
        }
        if !fair(o.rate) {
            return Err(NOT_SOUND.into());
        }
        o.first = (o.page, o.cut, o.off);
        // One cut out of something longer (a radio's, say) doesn't count from nothing: the first page to say how far the
        // sound's got tells.
        for _ in 0..200 {
            let counted = o.at;
            let Some((at, _)) = o.some() else { break };
            if o.told {
                o.base = (at - counted).max(0);
                break;
            }
        }
        o.early += o.base;
        if !o.back() {
            return Err(NOT_SOUND.into());
        }
        let length = (ends > o.early).then(|| (ends - o.early) as f64 / f64::from(o.rate));
        Ok((Box::new(o), length))
    }

    /// Back to where its sound begins.
    fn back(&mut self) -> bool {
        let (page, cut, off) = self.first;
        let there = self.load(page);
        (self.cut, self.off, self.at) = (cut, off, self.base);
        self.how.reset();
        there
    }

    /// Opens a page. False: there's none, or it can't be had.
    fn load(&mut self, page: usize) -> bool {
        let Some(at) = self.pages.get(page).map(|p| p.at) else { return false };
        let read = || {
            let n = self.src.read(at + 26, 1)?[0];
            let cuts = self.src.read(at + 27, usize::from(n))?;
            let body = self.src.read(at + 27 + u64::from(n), cuts.iter().map(|b| usize::from(*b)).sum())?;
            Ok::<_, Trouble>((cuts, body))
        };
        let Ok((cuts, body)) = read() else { return false };
        (self.page, self.cuts, self.body, self.cut, self.off) = (page, cuts, body, 0, 0);
        true
    }

    /// The next piece (what's in it, if `keep`), and how far the sound's got by its end, where its page says so.
    fn piece(&mut self, keep: bool) -> Option<(Vec<u8>, Option<i64>)> {
        let (mut out, mut open) = (Vec::new(), false);
        loop {
            let Some(n) = self.cuts.get(self.cut).map(|n| usize::from(*n)) else {
                if !self.load(self.page + 1) {
                    return None;
                }
                match (self.pages[self.page].goes_on, open) {
                    // (Its end was lost.)
                    (false, true) => (open, out) = (false, Vec::new()),
                    // (The end of one whose beginning isn't here.)
                    (true, false) => self.past_this(),
                    _ => {}
                }
                continue;
            };
            if keep {
                out.extend_from_slice(self.body.get(self.off..self.off + n)?);
            }
            (self.cut, self.off, open) = (self.cut + 1, self.off + n, true);
            if n < 255 {
                let ends = self.pages[self.page].ends;
                let last = self.cuts[self.cut..].iter().all(|n| *n == 255);
                return Some((out, (last && ends >= 0).then_some(ends)));
            }
            if out.len() > LONGEST {
                return None;
            }
        }
    }

    /// Past what's left of a piece that began on the page before.
    fn past_this(&mut self) {
        while let Some(n) = self.cuts.get(self.cut) {
            (self.cut, self.off) = (self.cut + 1, self.off + usize::from(*n));
            if *n < 255 {
                break;
            }
        }
    }

    /// A page's sound, or a couple of seconds of it: where it begins (samples), and what it is. (All of a page: what a
    /// page says is how far the sound's got by its end.)
    fn some(&mut self) -> Option<(i64, Vec<f32>)> {
        let mut pcm = Vec::new();
        let ends = loop {
            let Some((piece, ends)) = self.piece(true) else {
                if pcm.is_empty() {
                    return None;
                }
                break None;
            };
            self.bad = if self.how.decode(&piece, &mut pcm) { 0 } else { self.bad + 1 };
            if self.bad > BAD {
                return None;
            }
            if ends.is_some() || pcm.len() > 4 * self.rate as usize {
                break ends;
            }
        };
        let n = (pcm.len() / 2) as i64;
        let (mut at, mut next) = (self.at, self.at + n);
        self.told = ends.is_some();
        if let Some(ends) = ends {
            if self.page + 1 == self.pages.len() {
                // (The last piece is longer than the sound.)
                pcm.truncate((ends - at).clamp(0, n) as usize * 2);
            } else if ends >= next - STEP || (at == self.base && ends > self.base) {
                // (Less than there is of it, on its first page: it begins that far into what's there.)
                (at, next) = (ends - n, ends);
            }
        }
        self.at = next;
        Some((at, pcm))
    }
}

impl Kind for Ogg {
    fn next(&mut self) -> Option<Stretch> {
        let (at, pcm) = self.some()?;
        Some(Stretch { at: Some((at - self.early) as f64 / f64::from(self.rate)), rate: self.rate, pcm })
    }

    fn seek(&mut self, secs: f64) {
        self.bad = 0;
        // (A tenth of a second before it: a decoder has to find its feet.)
        let to = ((secs - 0.1) * f64::from(self.rate)) as i64 + self.early;
        // The last page that ends before that says how far the sound's got after it.
        let before = (self.first.0..self.pages.len() - 1).rev().find(|i| (0..=to).contains(&self.pages[*i].ends));
        match before {
            Some(i) if i > self.first.0 && self.load(i + 1) => {
                self.at = self.pages[i].ends;
                self.how.reset();
                if self.pages[i + 1].goes_on {
                    self.past_this();
                }
            }
            _ => drop(self.back()),
        }
    }
}

impl How {
    /// (`gain` in 256ths of a decibel.)
    fn opus(gain: i16) -> Result<How, String> {
        let mut d = opus::Decoder::new(RATE, opus::Channels::Stereo).map_err(|_| NO_KIND)?;
        d.set_gain(i32::from(gain)).map_err(|_| NO_KIND)?;
        Ok(How::Opus(d, vec![0.0; 2 * 5760]))
    }

    fn library(codec: CodecType, setup: Vec<u8>) -> Result<How, String> {
        let mut p = CodecParameters::new();
        p.for_codec(codec).with_extra_data(setup.into_boxed_slice());
        decoder(&p).map(How::Library)
    }

    /// What comes of a piece, onto `out`. False: it's damaged.
    fn decode(&mut self, piece: &[u8], out: &mut Vec<f32>) -> bool {
        match self {
            // (No bytes at all: the decoder would make something up for it.)
            How::Opus(d, room) => !piece.is_empty() && d.decode_float(piece, room, false).map(|n| out.extend_from_slice(&room[..2 * n])).is_ok(),
            How::Library(d) => decode(d.as_mut(), &Packet::new_from_slice(0, 0, 0, piece), out).is_some(),
        }
    }

    fn reset(&mut self) {
        match self {
            How::Opus(d, _) => drop(d.reset_state()),
            How::Library(d) => d.reset(),
        }
    }
}

/// The pages of the first sound in an Ogg file.
fn pages(src: &Src, from: u64) -> Result<Vec<Page>, Trouble> {
    let (mut at, mut which, mut out) = (from, None, Vec::new());
    while out.len() < MOST_PAGES && at + 27 <= src.len() {
        let b = src.read(at, (src.len() - at).min(27 + 255 + 8) as usize)?;
        let n = 27 + usize::from(b[26]);
        let Some(size) = b.get(27..n).map(|cuts| cuts.iter().map(|b| u64::from(*b)).sum::<u64>()) else { break };
        let next = at + n as u64 + size;
        // (Something else follows it, or it's cut short.)
        if &b[..4] != b"OggS" || b[4] != 0 || next > src.len() {
            break;
        }
        let (begins, id) = (b[5] & 2 != 0, u32_at(&b, 14));
        if which == Some(id) && begins {
            break;
        }
        if which.is_none() && begins && [b"OpusHead".as_slice(), b"\x01vorbis", b"\x7fFLAC"].iter().any(|w| b[n..].starts_with(w)) {
            which = Some(id);
        }
        if which == Some(id) {
            let ends = i64::from_le_bytes([b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13]]);
            // (More than any sound has: it isn't true.)
            out.push(Page { at, ends: if ends < 1 << 40 { ends } else { -1 }, goes_on: b[5] & 1 != 0 });
        }
        at = next;
    }
    if out.is_empty() { Err(Trouble::Cant("Ogg".into())) } else { Ok(out) }
}

/// The tables a Vorbis file brings its decoder, by which that sets memory aside: whether they're no bigger than any real
/// file's. (The Vorbis I specification, 3.2.1, read just as the library reads them: what's let through here is what it
/// sees.)
fn fair_tables(b: &[u8]) -> bool {
    /// In one table, and in all of them together: its entries, and the numbers they stand for.
    const ENTRIES: (u64, u64) = (1 << 15, 1 << 17);
    const NUMBERS: (u64, u64) = (1 << 19, 1 << 21);
    struct Bits<'a>(&'a [u8], u64);
    impl Bits<'_> {
        fn get(&mut self, n: u32) -> Option<u32> {
            let mut v = 0;
            for i in 0..n {
                let at = self.1 + u64::from(i);
                v |= u32::from(self.0.get((at / 8) as usize)? >> (at % 8) & 1) << i;
            }
            self.1 += u64::from(n);
            Some(v)
        }
        fn skip(&mut self, n: u64) -> Option<()> {
            self.1 += n;
            (self.1 <= self.0.len() as u64 * 8).then_some(())
        }
    }
    let (mut b, mut entries, mut numbers) = (Bits(b, 0), 0, 0);
    let mut fair = || -> Option<bool> {
        // (How many there are, less one.)
        for _ in 0..=b.get(8)? {
            if b.get(24)? != 0x56_4342 {
                return Some(false);
            }
            let (wide, n) = (b.get(16)?, b.get(24)?);
            let size = u64::from(wide) * u64::from(n);
            entries += u64::from(n);
            numbers += size;
            if size == 0 || u64::from(n) > ENTRIES.0 || size > NUMBERS.0 || entries > ENTRIES.1 || numbers > NUMBERS.1 {
                return Some(false);
            }
            if b.get(1)? == 1 {
                // How many there are of each length, from one length on up.
                let (mut length, mut had) = (b.get(5)? + 1, 0);
                while had < n {
                    had += b.get(32 - (n - had).leading_zeros())?;
                    length += 1;
                }
                if had > n || length > 33 {
                    return Some(false);
                }
            } else if b.get(1)? == 1 {
                for _ in 0..n {
                    if b.get(1)? == 1 {
                        b.skip(5)?;
                    }
                }
            } else {
                b.skip(u64::from(n) * 5)?;
            }
            let values = match b.get(4)? {
                0 => continue,
                // The biggest number that, `wide` times over, isn't more than `n`. (As the library works it out: where
                // that isn't it, it comes to grief.)
                1 => {
                    let v = (n as f32).powf(1.0 / wide as f32).floor() as u32;
                    let fits = |v: u32| v.checked_pow(wide).is_some_and(|a| a <= n);
                    if !fits(v) || fits(v + 1) {
                        return Some(false);
                    }
                    u64::from(v)
                }
                2 => size,
                _ => return Some(false),
            };
            b.skip(64)?;
            let each = u64::from(b.get(4)?) + 1;
            b.skip(1 + values * each)?;
        }
        Some(true)
    };
    fair() == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mem(Vec<u8>);
    impl Bytes for Mem {
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
        fn read(&self, at: u64, n: usize) -> Result<Vec<u8>, Trouble> {
            self.0.get(at as usize..at as usize + n).map(<[u8]>::to_vec).ok_or(Trouble::Broken("past its end".into()))
        }
    }

    /// An Ogg Opus file of a tone, 20 ms to a piece and `many` pieces to a page, counted from `base` on.
    fn tone(pieces: usize, many: usize, base: i64, tags: &[u8]) -> Vec<u8> {
        let mut enc = opus::Encoder::new(48_000, opus::Channels::Mono, opus::Application::Audio).unwrap();
        let mut out = Vec::new();
        let mut page = |flags: u8, ends: i64, pieces: &[Vec<u8>]| {
            let mut cuts = Vec::new();
            for p in pieces {
                cuts.extend(std::iter::repeat_n(255u8, p.len() / 255));
                cuts.push((p.len() % 255) as u8);
            }
            out.extend_from_slice(b"OggS\0");
            out.push(flags);
            out.extend_from_slice(&ends.to_le_bytes());
            out.extend_from_slice(&[7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, cuts.len() as u8]);
            out.extend_from_slice(&cuts);
            pieces.iter().for_each(|p| out.extend_from_slice(p));
        };
        page(2, 0, &[[b"OpusHead\x01\x01".as_slice(), &312u16.to_le_bytes(), &48_000u32.to_le_bytes(), &[0, 0, 0]].concat()]);
        page(0, 0, &[[b"OpusTags".as_slice(), tags].concat()]);
        let all: Vec<Vec<u8>> = (0..pieces)
            .map(|i| {
                let pcm: Vec<f32> = (0..960).map(|s| ((i * 960 + s) as f32 * std::f32::consts::TAU * 1000.0 / 48_000.0).sin() * 0.5).collect();
                enc.encode_vec_float(&pcm, 4000).unwrap()
            })
            .collect();
        for (i, p) in all.chunks(many).enumerate() {
            let done = (i * many + p.len()) as i64 * 960;
            // (Its last piece is cut short: 100 samples less.)
            let over = done as usize == pieces * 960;
            page(if over { 4 } else { 0 }, base + done - if over { 100 } else { 0 }, p);
        }
        out
    }

    fn all(s: &mut Sound) -> usize {
        std::iter::from_fn(|| s.next()).map(|p| p.len() / 2).sum()
    }

    /// The pages say where the sound is: what's before its beginning and past its end isn't played, one cut out of
    /// something longer counts from its own start (or begins a little into what's there), and a jump lands on the
    /// sample.
    #[test]
    fn an_oggs_pages_say_where_its_sound_is() {
        for (many, base) in [(50, 0), (7, 0), (1, 0), (50, 123_456_789), (120, 123_456_789), (200, 0), (50, -14_000), (20, -5000)] {
            let mut s = Sound::open(Arc::new(Mem(tone(150, many, base, &[0; 8]))), "opus").unwrap();
            let whole = 150 * 960 - 312 - 100 + base.min(0) as i32;
            assert!((s.length.unwrap() - f64::from(whole) / 48_000.0).abs() < 1e-9, "{many} {base}: {:?}", s.length);
            assert_eq!(all(&mut s), whole as usize, "{many} {base}");
            for to in [2.5, 0.0, 1.013, 2.6] {
                s.seek(to);
                assert_eq!(all(&mut s), whole as usize - (to * 48_000.0).round() as usize, "{many} {base}: from {to}");
            }
            s.seek(9.0);
            assert_eq!(all(&mut s), 0);
        }
    }

    /// Tags that say there are four thousand million of them, a page that isn't all there, one that's lost, and a
    /// second song in the same file.
    #[test]
    fn a_damaged_ogg_plays_as_far_as_it_goes() {
        let good = tone(100, 10, 0, &[0; 8]);
        let whole = all(&mut Sound::open(Arc::new(Mem(good.clone())), "opus").unwrap());
        assert_eq!(whole, 100 * 960 - 312 - 100);
        let lying = tone(100, 10, 0, &[0xff; 200]);
        assert_eq!(all(&mut Sound::open(Arc::new(Mem(lying)), "opus").unwrap()), whole);
        let cut = good[..good.len() - 10].to_vec();
        assert_eq!(all(&mut Sound::open(Arc::new(Mem(cut)), "opus").unwrap()), 90 * 960 - 312);
        let twice = [good.clone(), good.clone()].concat();
        assert_eq!(all(&mut Sound::open(Arc::new(Mem(twice)), "opus").unwrap()), whole);
        let at: Vec<usize> = (0..good.len() - 4).filter(|i| &good[*i..i + 4] == b"OggS").collect();
        let lost = [&good[..at[5]], &good[at[6]..]].concat();
        let mut s = Sound::open(Arc::new(Mem(lost)), "opus").unwrap();
        assert_eq!(all(&mut s), whole - 9600);
        assert!((s.length.unwrap() - whole as f64 / 48_000.0).abs() < 1e-9, "what's after it is where it was");
    }

    /// A Vorbis table that says it has sixteen million entries, or ones as wide as they come, isn't given to the decoder.
    #[test]
    fn tables_no_real_file_has_arent_believed() {
        struct W(Vec<u8>, usize);
        impl W {
            fn put(&mut self, v: u32, n: usize) {
                for i in 0..n {
                    if self.1 % 8 == 0 {
                        self.0.push(0);
                    }
                    *self.0.last_mut().unwrap() |= ((v >> i & 1) as u8) << (self.1 % 8);
                    self.1 += 1;
                }
            }
        }
        // One table, its entries all as long as each other; and what they stand for.
        let table = |wide: u32, n: u32, kind: u32| {
            let mut w = W(Vec::new(), 0);
            w.put(0, 8);
            w.put(0x56_4342, 24);
            w.put(wide, 16);
            w.put(n, 24);
            w.put(1, 1);
            w.put(n.ilog2().min(31), 5);
            w.put(n, 32 - n.leading_zeros() as usize);
            w.put(kind, 4);
            if kind > 0 {
                w.put(0, 32);
                w.put(0, 32);
                w.put(0, 5);
                (0..64).for_each(|_| w.put(0, 32));
            }
            w.0
        };
        assert!(fair_tables(&table(1, 256, 0)) && fair_tables(&table(4, 625, 1)) && fair_tables(&table(2, 256, 2)));
        assert!(!fair_tables(&table(1, 0xff_ffff, 0)), "sixteen million entries");
        assert!(!fair_tables(&table(65_535, 32_768, 1)), "two thousand million numbers");
        assert!(!fair_tables(&table(0, 256, 1)) && !fair_tables(&table(4, 4096, 2)[..200]) && !fair_tables(&table(1, 256, 3)));
        assert!(!fair_tables(b"") && !fair_tables(&[0xff; 4000]) && !fair_tables(&[0; 4000]));
    }

    /// It's let go of when it takes too long, and what comes to grief in it stays in it.
    #[test]
    fn whatever_is_wrong_with_a_file_stays_in_it() {
        assert_eq!(safely(|| 5), Some(5));
        let mut in_it = false;
        assert!(safely(|| { in_it = reading(); if in_it { panic!("(a test's own)") } }).is_none());
        assert!(in_it && !reading());
        let f = File { src: Arc::new(Mem(vec![1, 2, 3])), until: Mutex::new(Instant::now() - Duration::from_secs(1)) };
        assert_eq!(f.read(0, 2), Err(Trouble::Stopped));
        f.patience();
        assert_eq!(f.read(0, 2), Ok(vec![1, 2]));
    }

    /// A WAV's few words on what it is: the size it says a block has is only believed where it's needed.
    #[test]
    fn a_wavs_blocks_are_as_big_as_they_can_be() {
        let say = |tag: u16, sides: u16, rate: u32, block: u16, bits: u16, more: &[u8]| {
            kind_of_wav(&[&tag.to_le_bytes()[..], &sides.to_le_bytes(), &rate.to_le_bytes(), &[0; 4], &block.to_le_bytes(), &bits.to_le_bytes(), more].concat()).map(|k| (k.1.size, k.1.moments))
        };
        assert_eq!(say(1, 2, 44_100, 65_535, 16, &[9; 20]), Ok((4, 1)));
        assert_eq!(say(6, 1, 8000, 0, 8, &[]), Ok((1, 1)));
        // (With more said of it: 24 bits of 32.)
        assert_eq!(say(0xfffe, 6, 48_000, 24, 32, &[22, 0, 24, 0, 63, 0, 0, 0, 1, 0]), Ok((24, 1)));
        assert_eq!(say(2, 2, 44_100, 2048, 4, &[]), Ok((2048, 2036)));
        assert_eq!(say(0x11, 1, 8000, 256, 4, &[]), Ok((256, 505)));
        for (tag, sides, rate, block, bits) in [(1, 0, 44_100, 4, 16), (1, 33, 44_100, 4, 16), (1, 2, 0, 4, 16), (1, 2, u32::MAX, 4, 16), (1, 2, 44_100, 4, 15), (0x55, 2, 44_100, 4, 16), (2, 2, 44_100, 65_535, 4), (2, 2, 44_100, 14, 4), (0x11, 3, 44_100, 256, 4), (0xfffe, 2, 44_100, 4, 16)] {
            assert!(say(tag, sides, rate, block, bits, &[]).is_err(), "{tag} {sides} {rate} {block} {bits}");
        }
    }
}
