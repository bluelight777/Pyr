//! Sound files somebody sent (0.16.27). Every kind is as long as it is, loud where it's loud, and goes where it's told to.
//! And no file takes Pyr with it: ones that say they hold four thousand million things, and thousands with any of their
//! bytes changed, are opened, played and jumped about in while what they take is counted. (Before `songs::read`, a few
//! hundred bytes could have the decoders ask for more memory than any PC has, which ends a program there and then.)
//!
//! `tests/media/song.*`: a second of nothing, a second of 440 Hz, a second of 880 Hz, made with ffmpeg, with a title, a
//! cover and a long comment in those that can have them. (`song-vbr.mp3`: a second of hiss and five of 440 Hz.)
//!
//! More of them: `PYR_SONG_ROUNDS=200000 PYR_SONG_SEED=7 cargo test --release -p pyr-engine --test song_files -- --nocapture`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pyr_engine::clip::{Bytes, Trouble};
use pyr_engine::songs::measure;
use pyr_engine::songs::read::Sound;

/// The memory that's in use, and the most of it there's been.
static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

struct Counted;

fn more(n: usize) {
    MOST.fetch_max(NOW.fetch_add(n, Ordering::Relaxed) + n, Ordering::Relaxed);
}

// SAFETY: it's the system's, only counted.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        more(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        more(l.size());
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        NOW.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        more(n);
        NOW.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static MEMORY: Counted = Counted;

/// One at a time: what's counted is all of the program's.
static ONE: Mutex<()> = Mutex::new(());

struct Mem(Vec<u8>);

impl Bytes for Mem {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }
    fn read(&self, at: u64, n: usize) -> Result<Vec<u8>, Trouble> {
        self.0.get(at as usize..(at as usize).saturating_add(n)).map(<[u8]>::to_vec).ok_or(Trouble::Broken("past its end".into()))
    }
}

/// Each file there is, and how its name ends.
fn songs() -> Vec<(&'static str, &'static str, Vec<u8>)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/media/");
    ["song.mp3", "song.m4a", "song.aac", "song.flac", "song.oga", "song.ogg", "song.opus", "song-ms.wav", "song-ima.wav"]
        .into_iter()
        .map(|n| (n, n.rsplit('.').next().unwrap(), std::fs::read(format!("{dir}{n}")).unwrap()))
        .chain([(8, 1), (16, 1), (24, 1), (32, 1), (32, 3), (64, 3), (8, 6), (8, 7)].map(|(bits, tag)| ("a WAV", "wav", wav(bits, tag, &[]))))
        .collect()
}

/// The same sound as a WAV of `bits` to a number, written as `tag` says; `extra` between what it is and the sound.
fn wav(bits: u16, tag: u16, extra: &[u8]) -> Vec<u8> {
    let tone = |i: u32| {
        let t = f64::from(i) / 11_025.0;
        let hz = [0.0, 440.0, 880.0][t as usize];
        (t * hz * std::f64::consts::TAU).sin() * 0.25
    };
    let sound: Vec<u8> = (0..33_075)
        .flat_map(|i| {
            let v = tone(i);
            match (tag, bits) {
                (3, 64) => v.to_le_bytes().to_vec(),
                (3, _) => (v as f32).to_le_bytes().to_vec(),
                (6 | 7, _) => vec![law(v, tag == 6)],
                (_, 8) => vec![(v * 127.0 + 128.0) as u8],
                _ => ((v * 2_147_483_647.0) as i32).to_le_bytes()[4 - bits as usize / 8..].to_vec(),
            }
        })
        .collect();
    let mut b = [b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0".as_slice(), &tag.to_le_bytes(), &1u16.to_le_bytes(), &11_025u32.to_le_bytes(), &(11_025 * u32::from(bits) / 8).to_le_bytes(), &(bits / 8).to_le_bytes(), &bits.to_le_bytes(), extra, b"data", &(sound.len() as u32).to_le_bytes(), &sound].concat();
    let n = b.len() as u32 - 8;
    b[4..8].copy_from_slice(&n.to_le_bytes());
    b
}

/// A number as a telephone's written (A-law, or mu-law).
fn law(v: f64, a: bool) -> u8 {
    let x = v.abs();
    let y = if a {
        let k = 1.0 + 87.6f64.ln();
        if x < 1.0 / 87.6 { 87.6 * x / k } else { (1.0 + (87.6 * x).ln()) / k }
    } else {
        (1.0 + 255.0 * x).ln() / 256f64.ln()
    };
    let n = (y * 127.0) as u8;
    match (a, v >= 0.0) {
        (true, up) => (n | if up { 0x80 } else { 0 }) ^ 0x55,
        (false, up) => !(n | if up { 0 } else { 0x80 }),
    }
}

fn open(b: &[u8], ext: &str) -> Result<Sound, String> {
    Sound::open(Arc::new(Mem(b.to_vec())), ext)
}

/// What's left of it, left only.
fn rest(s: &mut Sound) -> Vec<f32> {
    std::iter::from_fn(|| s.next()).flat_map(|p| p.into_iter().step_by(2)).collect()
}

/// How many times a second it goes up and down.
fn hz(pcm: &[f32]) -> f64 {
    pcm.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f64 * 48_000.0 / pcm.len() as f64
}

#[test]
fn every_kind_plays_and_goes_where_its_told_to() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    for (name, ext, b) in songs() {
        let mut s = open(&b, ext).unwrap_or_else(|e| panic!("{name}: {e}"));
        let says = s.length;
        let (length, bars) = measure(&mut s).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!((length - 3.0).abs() < 0.08, "{name}: {length} s");
        assert!(says.is_some_and(|l| (l - 3.0).abs() < 0.1), "{name}: it says {says:?}");
        let n = bars.len();
        // (Some kinds are made up to a whole piece with nothing, at their end.)
        assert!(bars[..n * 3 / 10].iter().all(|b| *b < 0.2) && bars[n * 4 / 10..n - 2].iter().all(|b| *b > 0.7), "{name}: {bars:?}");
        for to in [1.5, 0.0, 2.2, 1.25] {
            s.seek(to);
            let pcm = rest(&mut s);
            let left = pcm.len() as f64 / 48_000.0;
            assert!((left - (3.0 - to)).abs() < 0.08, "{name} from {to}: {left} s");
            let at = |t: f64| ((t - to) * 48_000.0) as usize;
            if to < 1.7 {
                let f = hz(&pcm[at(to.max(1.1) + 0.05)..at(1.85)]);
                assert!((f - 440.0).abs() < 25.0, "{name} from {to}: {f} Hz where it's 440");
            }
            let f = hz(&pcm[at(to.max(2.1) + 0.05)..at(2.85)]);
            assert!((f - 880.0).abs() < 25.0, "{name} from {to}: {f} Hz where it's 880");
        }
        // Past its end: over. And back again.
        s.seek(60.0);
        assert!(rest(&mut s).len() < 4800, "{name}");
        s.seek(0.0);
        assert!(rest(&mut s).len() > 48_000, "{name}");
        // Whatever it's called: a file's known by how it begins.
        assert!(ext == "aac" || open(&b, "").is_ok(), "{name}");
    }
}

/// An MP3 is as long as it is, whatever it says: with no word of how long (it's guessed from its first half second then),
/// and two put end to end (the first says how long it is by itself).
#[test]
fn an_mp3_plays_to_its_end() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mp3 = songs().into_iter().find(|s| s.0 == "song.mp3").unwrap().2;
    let tags = 10 + mp3[6..10].iter().fold(0, |n, b| n << 7 | *b as usize);
    // (Its first frame says how long it is, and has no sound.)
    let frame = 144 * 64_000 / 44_100 + usize::from(mp3[tags + 2] >> 1 & 1);
    assert!(mp3[tags] == 0xff && mp3[tags + frame] == 0xff);
    let secs = |b: &[u8]| measure(&mut open(b, "mp3").unwrap()).unwrap().0;
    let bare = secs(&mp3[tags + frame..]);
    assert!((bare - 3.05).abs() < 0.08, "with no word of how long: {bare} s");
    // (The guess is what its first half second would come to. Of this one, six seconds long, that's a loud hiss and the
    // rest a quiet tone, in far fewer bytes.)
    let vbr = secs(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/media/song-vbr.mp3")).unwrap());
    assert!((vbr - 6.05).abs() < 0.1, "a variable one: {vbr} s");
    // (The second's own first frame and its tags go by; the first's last few hundredths of a second aren't its sound.)
    let two = secs(&[&mp3[..], &mp3[tags..]].concat());
    assert!((two - 6.0).abs() < 0.2, "two end to end: {two} s");
}

/// What a file says it has isn't believed: these say they've four thousand million of something. Those that have a sound
/// all the same still play it.
#[test]
fn a_file_that_lies_takes_no_more_than_another() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let all: Vec<_> = songs();
    let of = |n: &str| all.iter().find(|s| s.0 == n).unwrap().2.clone();
    let big = u32::MAX.to_le_bytes();
    // Tags in a WAV: a list of them, one of which says it's 4 GB long.
    let list = [b"LIST\x10\0\0\0INFOINAM".as_slice(), &0x7fff_ffffu32.to_le_bytes(), b"abcd"].concat();
    // In a FLAC: a comment with four thousand million tags; a cover of 4 GB; and an ID3 before all of it.
    let block = |kind: u8, b: &[u8]| [&[kind, 0, 0, b.len() as u8][..], b].concat();
    let flac = of("song.flac");
    let lying = [&flac[..42], &block(4, &[&[4, 0, 0, 0][..], b"test", &big].concat()), &block(6, &[0xff; 40]), &block(3, &[0xff; 7]), &block(5, &[0xff; 9]), &flac[42..]].concat();
    let id3 = [b"ID3\x04\0\0\0\0\0\x12TXXX".as_slice(), &[0x7f; 4], &[0, 0, 3], b"abcdefg"].concat();
    let m4a = of("song.m4a");
    let at = |word: &[u8]| m4a.windows(4).position(|w| w == word).unwrap();
    let with = |at: usize| {
        let mut b = m4a.clone();
        b[at..at + 4].copy_from_slice(&[0xff; 4]);
        b
    };
    // An Ogg whose first piece goes on past what it says of itself, into a table of eight million entries (a gigabyte):
    // the decoder reads the one straight after the other. (Found by an outside reader of 0.16.27.) And one that ends short.
    let ogg = of("song.ogg");
    assert!(ogg[27] == 30 && ogg[28..].starts_with(b"\x01vorbis"));
    let table = b"\x05vorbis\x00\x42\x43\x56\x1f\x00\x00\x00\x80\x2d\x00\x00\x60\0\0\0\0\0\0\0\0\0";
    let long = [&ogg[..27], &[30 + table.len() as u8], &ogg[28..58], table, &ogg[58..]].concat();
    let short = [&ogg[..27], &[20], &ogg[28..48], &ogg[58..]].concat();
    // An M4A that says its sound comes once a second, and nothing else of it: a gigabyte at 48,000.
    let mut slow = m4a.clone();
    let a = at(b"mp4a");
    slow[a + 28..a + 32].copy_from_slice(&[0, 1, 0, 0]);
    let e = a + slow[a..].windows(4).position(|w| w == b"esds").unwrap();
    let five = e + slow[e..].windows(2).position(|w| w[0] == 5 && (w[1] == 0x80 || w[1] < 8)).unwrap();
    slow[five] = 0x0f;
    let plays = [("wav", wav(16, 1, &list)), ("flac", lying.clone()), ("flac", [&id3[..], &lying].concat()), ("mp3", [&id3[..], &of("song.mp3")].concat()), ("aac", [&id3[..], &of("song.aac")].concat()), ("ogg", long)];
    // An M4A's own tables; and one whose rate is nothing.
    let mut none = wav(16, 1, &[]);
    none[24..28].fill(0);
    let not = [("ogg", short), ("m4a", slow), ("m4a", with(at(b"stsz") + 12)), ("m4a", with(at(b"stsc") + 8)), ("wav", none), ("wav", b"RIFF\xff\xff\xff\xffWAVEdata\xff\xff\xff\xff".to_vec()), ("flac", [b"fLaC\x84\xff\xff\xff".as_slice(), &[0; 100]].concat()), ("ogg", b"OggS\0\x02".to_vec()), ("aac", vec![0xff, 0xf1, 0x50])];
    for (want, (ext, b)) in plays.iter().map(|p| (true, p)).chain(not.iter().map(|p| (false, p))) {
        let (before, began) = (start_counting(), Instant::now());
        let got = open(b, ext).and_then(|mut s| measure(&mut s));
        let took = MOST.load(Ordering::Relaxed) - before;
        assert_eq!(got.is_ok(), want, "{ext}: {got:?}");
        assert!(took < FAIR && began.elapsed() < Duration::from_secs(5), "{ext}: {took} bytes, {:?}", began.elapsed());
    }
}

/// More than any small file needs, and less than anybody's PC would miss.
const FAIR: usize = 48 << 20;

fn start_counting() -> usize {
    let now = NOW.load(Ordering::Relaxed);
    MOST.store(now, Ordering::Relaxed);
    now
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) as usize % n.max(1)
    }
}

/// A good file with some of it changed: mostly where it says what it is.
fn broken(d: &mut Dice, good: &[u8]) -> Vec<u8> {
    let mut b = good.to_vec();
    for _ in 0..1 + d.roll(6) {
        if b.is_empty() {
            break;
        }
        let near = [100, 700, 5000, usize::MAX][d.roll(4)];
        let at = d.roll(b.len().min(near));
        let to = (at + 1 + d.roll(300)).min(b.len());
        match d.roll(8) {
            0 => b[at] = d.roll(256) as u8,
            1 | 2 => b[at] ^= 1 << d.roll(8),
            3 => {
                let v = [u32::MAX, 0x7fff_ffff, 0x00ff_ffff, 0x8000_0000, 0xffff, 1 << 24, 0, 1][d.roll(8)];
                let v = if d.roll(2) == 0 { v.to_le_bytes() } else { v.to_be_bytes() };
                let n = (b.len() - at).min(4);
                b[at..at + n].copy_from_slice(&v[..n]);
            }
            4 => b.truncate(at),
            5 => drop(b.splice(at..at, (0..1 + d.roll(40)).map(|_| d.roll(256) as u8).collect::<Vec<_>>())),
            6 => drop(b.drain(at..to)),
            _ => {
                let some = b[at..to].to_vec();
                let into = d.roll(b.len());
                b.splice(into..into, some);
            }
        }
    }
    b
}

#[test]
fn no_file_however_broken_takes_pyr_with_it() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    // (What comes to grief in the decoders is caught, and says nothing here. In Pyr's own code nothing should.)
    static OURS: AtomicUsize = AtomicUsize::new(0);
    std::panic::set_hook(Box::new(|p| {
        let ours = p.location().is_some_and(|l| l.file().replace('\\', "/").contains("engine/src/"));
        OURS.fetch_add(usize::from(ours), Ordering::Relaxed);
        if ours || !pyr_engine::songs::read::reading() {
            eprintln!("{p}");
        }
    }));
    let env = |k: &str, or: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let rounds = env("PYR_SONG_ROUNDS", 1500);
    let mut d = Dice(env("PYR_SONG_SEED", 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let good = songs();
    let (mut played, mut most, mut longest) = (0, (0, String::new()), (Duration::ZERO, String::new()));
    for round in 0..rounds {
        let (name, ext, b) = &good[d.roll(good.len())];
        let b = broken(&mut d, b);
        let (before, began) = (start_counting(), Instant::now());
        if let Ok(mut s) = open(&b, ext) {
            let measured = measure(&mut s);
            played += usize::from(measured.is_ok());
            if let Ok((length, bars)) = &measured {
                assert!(length.is_finite() && bars.iter().all(|b| (0.0..=1.0).contains(b)), "{name}, round {round}: {length} {bars:?}");
            }
            for _ in 0..3 {
                s.seek(d.roll(400) as f64 / 100.0);
                for _ in 0..4 {
                    let Some(pcm) = s.next() else { break };
                    assert!(!pcm.is_empty() && pcm.len() % 2 == 0 && pcm.iter().all(|v| v.is_finite()), "{name}, round {round}");
                }
            }
        }
        let (took, time) = (MOST.load(Ordering::Relaxed) - before, began.elapsed());
        if took > FAIR || time > Duration::from_secs(8) || OURS.load(Ordering::Relaxed) > 0 {
            let kept = std::env::temp_dir().join(format!("pyr-song-{round}.{ext}"));
            std::fs::write(&kept, &b).unwrap();
            panic!("{name}, round {round}: {} MB and {time:?} ({})", took >> 20, kept.display());
        }
        if took > most.0 {
            most = (took, format!("{name}, round {round}"));
        }
        if time > longest.0 {
            longest = (time, format!("{name}, round {round}"));
        }
    }
    println!("{rounds} files, {played} of them played; the most one took: {} KB ({}), and {:?} ({})", most.0 >> 10, most.1, longest.0, longest.1);
    assert!(played > rounds as usize / 4, "only {played} of {rounds} played: they're broken too much to try anything");
}
