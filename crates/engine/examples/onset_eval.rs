//! Your words' beginnings (Blue, Nov 19, on 0.16.0: "It seems like it's cutting off the
//! beginning of each of my words and sometimes I don't see the voice visualizer moving when I
//! speak", and "it's also cutting off the beginning of some of Mag's words too"): someone
//! talking as people do in a call, phrases with pauses between them, through Pyr's microphone
//! processing as a call has it (echo cancellation and automatic gain on, the microphone
//! opening by itself). For each phrase: how much of its start the others don't hear, whether
//! it went out at all, and whether the voice meter moved for it (it moves only while the
//! microphone is open).
//!
//!   cargo run --release -p pyr-engine --example onset_eval -- talk.wav talk.txt [options]
//!
//! `talk.wav` and `talk.txt` from `tools/make-talk.py` (48 kHz mono 16-bit, the phrases'
//! starts and ends). Options:
//!   --level DB      your voice at the microphone, dBFS over your speech (-25 unless told)
//!   --noise DB      a fan's hum in the room at this level (only a faint hiss unless told)
//!   --tv FILE DB    a TV across the room (`tools/make-tv-room.py`) at this level
//!   --far FILE      the others talking (as played, -20 dBFS), all along...
//!   --gaps          ...or only in your pauses of 2 s or more
//!   --loss DB       ...out of speakers, reaching the microphone this much quieter (60 ms
//!                   later, with reflections); without it, in headphones (none of it does)
//!   --room RT60 DRR ...in a room that rings on after them, as rooms do: a tail dying away
//!                   60 dB in RT60 seconds, its energy DRR dB under the direct sound's (a desk
//!                   with speakers: 0.4 and 0 to 6). Without it, only the first 41 ms of a room.
//!   --moves S       ...and every S seconds the room is another (the microphone moved, someone
//!                   sat down between: the direct sound 1 ms apart, other reflections, another
//!                   tail), going over in a tenth of a second
//!   --steps S DB    ...and every S seconds the speakers are turned DB dB up, then back down
//!   --drift PPM     ...and the microphone's clock and the speakers' run this far apart (a USB
//!                   microphone: 100)
//!   --coughs        you cough where each phrase starts, instead of talking
//!   --strong        Pyr's own noise suppression (Strong) instead of voice isolation
//!   --plain         no noise suppression, no automatic gain, the microphone held open (push
//!                   to talk): the echo canceller by itself
//!   --from S        count phrases from S seconds on (60 unless told: after the first minute)
//! `PYR_AB` and `PYR_FIX` work as in Pyr; `TRACE=1` prints every phrase.
//!
//! With the others out of speakers (Blue, Nov 28: "the echo is back mainly when Mag/Chimbita
//! speaks or coughs, I can hear myself when speaking"), also how much of their voices goes
//! back out. The scene is run a second time with their voices upside down (every sample's sign
//! changed, out of the speakers and so in the microphone): your own voice goes out the same
//! both times, theirs the other way up, so half of what the two runs sent (before the codec)
//! differ by is their voices, and half of what they add up to is yours. Not in that: what the
//! canceller's filter, shaken by your own talking, puts in of their sound by itself (it
//! follows your voice's sign, not theirs). `OTHER=1` has that too: the second run has other
//! talk of theirs, as loud, so what the two runs differ by is each one's share of them,
//! whatever it follows (and where the two runs didn't treat your own voice alike, some of
//! that: read it against the same with nothing of theirs reaching the microphone, `--loss 200`).
//!
//! A phrase starts at its first moment within 15 dB of its loudest (10 ms at a time; a breath
//! before it doesn't count), and its start is lost up to the first of its loud moments (within
//! 25 dB of its loudest) that goes out within 10 dB of how loud its loud moments go out at most
//! (their 90th percentile): voice isolation turns what isn't you 26 dB down, and a closed
//! microphone sends nothing.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use pyr_engine::audio::Controls;
use pyr_engine::audio::capture::CapturePipeline;
use pyr_engine::config::{NoiseSuppression, Settings};

fn read_wav(p: &str) -> Vec<f32> {
    let b = std::fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"));
    let mut i = 12;
    while i + 8 <= b.len() {
        let n = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        if &b[i..i + 4] == b"data" {
            return b[i + 8..(i + 8 + n).min(b.len())].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
        }
        i += 8 + n + (n & 1);
    }
    panic!("{p}: no data");
}

fn db(x: &[f32]) -> f32 {
    let s = x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32;
    if s > 1e-12 { 10.0 * s.log10() } else { -120.0 }
}

fn scaled(x: &[f32], to_db: f32) -> Vec<f32> {
    let g = 10f32.powf((to_db - db(x)) / 20.0);
    x.iter().map(|v| v * g).collect()
}

fn pct(v: &[f32], q: f32) -> f32 {
    if v.is_empty() {
        return f32::NAN;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    s[((s.len() - 1) as f32 * q).round() as usize]
}

const SEC: usize = 48_000;
const F: usize = 480;

struct Phrase {
    a: usize,
    b: usize,
    level: f32,
    name: String,
}

/// What a microphone's sound came to: what was sent, decoded (`out`); the same before the
/// codec (`sent`: nothing while the microphone was closed); and each 10 ms, whether it was open
/// and voice isolation's view.
struct Ran {
    out: Vec<f32>,
    sent: Vec<f32>,
    open: Vec<bool>,
    views: Vec<(f32, f32, bool)>,
}

/// `mic` through Pyr's microphone processing while the speakers play `far`.
fn run(s: &Settings, mic: &[f32], far: &[f32], dump: Option<std::ffi::OsString>) -> Ran {
    let n = mic.len();
    let mut cap = CapturePipeline::new(s).unwrap();
    cap.stream_delay_ms = 60;
    let mut dec = opus::Decoder::new(48_000, opus::Channels::Mono).unwrap();
    let ctl = Controls::default();
    // (Push to talk: held all along.)
    ctl.ptt_down.store(s.input_mode == pyr_engine::config::InputMode::PushToTalk, Ordering::Relaxed);
    let t0 = Instant::now();
    let mut out = vec![0.0f32; n];
    let mut sent = vec![0.0f32; n];
    let mut frame = vec![0.0f32; F];
    let mut stereo = vec![0.0f32; 2 * F];
    let mut pcm = vec![0.0f32; 960];
    let mut open = Vec::with_capacity(n / F);
    let mut views = Vec::with_capacity(n / F);
    // (As the pipeline packs it: 20 ms at a time, and the 20 ms before when it opens.)
    let (mut pair, mut before, mut was_open) = (Vec::with_capacity(2 * F), vec![0.0f32; 2 * F], false);
    // (DUMP=file: each 10 ms, for looking into: frame, the microphone's level, speech
    // probability, DeepFilterNet's speech-to-noise, your usual level, the dips, taken as yours,
    // the microphone open, isolation's gain, the level after echo cancellation and automatic
    // gain, and after the noise remover, and whether a voice across the room was heard lately.)
    let mut dump = dump.map(|p| std::io::BufWriter::new(std::fs::File::create(p).unwrap()));
    for k in 0..n / F {
        for j in 0..F {
            let v = far[k * F + j];
            stereo[2 * j] = v;
            stereo[2 * j + 1] = v;
        }
        cap.render(&stereo);
        frame.copy_from_slice(&mic[k * F..(k + 1) * F]);
        let mut packets: Vec<Vec<u8>> = Vec::new();
        let now = t0 + Duration::from_millis(10 * k as u64);
        cap.process(&mut frame, &ctl, now, &mut |_, _, p| packets.push(p.to_vec()));
        open.push(ctl.transmitting.load(Ordering::Relaxed));
        views.push(cap.isolation_view(now));
        pair.extend_from_slice(&frame);
        if pair.len() == 2 * F {
            let at = (k + 1) * F - 2 * F;
            let is_open = *open.last().unwrap();
            if is_open {
                if !was_open && at >= 2 * F {
                    sent[at - 2 * F..at].copy_from_slice(&before);
                }
                sent[at..at + 2 * F].copy_from_slice(&pair);
            }
            was_open = is_open;
            before.copy_from_slice(&pair);
            pair.clear();
        }
        if let Some(d) = dump.as_mut() {
            use std::io::Write;
            let v = cap.isolation_view(now);
            let (prob, _, _, gain) = cap.debug_state();
            let st = cap.stage_levels();
            // (Then: the dips asked for, on the microphone's sound and after echo cancellation;
            // the room's noise as heard there, -100 not known; how much echo cancellation and the
            // automatic gain lift speech; the test for a voice across the room: the last 3 s of
            // speech's dips, loudest, and share not taken as yours; whether the room is often
            // quiet between speech.)
            let (nr, na) = cap.near_dips_view();
            let (zr, za, lift, often) = cap.noise_view();
            let (fd, ft, fo) = cap.far_test_view();
            let _ = writeln!(
                d,
                "{k} {:.2} {prob:.3} {:.1} {:.1} {:.1} {} {} {gain:.3} {:.2} {:.2} {} {nr:.1} {na:.1} {:.1} {:.1} {lift:.1} {fd:.1} {ft:.1} {fo:.2} {}",
                st[0],
                cap.debug_lsnr(),
                v.1,
                v.0,
                v.2 as u8,
                *open.last().unwrap() as u8,
                st[1],
                st[2],
                cap.far_voice_heard(now) as u8,
                zr.unwrap_or(-100.0),
                za.unwrap_or(-100.0),
                often as u8
            );
        }
        let end = (k + 1) * F;
        let m = packets.len();
        for (j, p) in packets.iter().enumerate() {
            let at = end as i64 - 960 * (m - j) as i64;
            if let Ok(got) = dec.decode_float(p, &mut pcm, false) {
                for q in 0..got {
                    let t = at + q as i64;
                    if t >= 0 && (t as usize) < out.len() {
                        out[t as usize] = pcm[q];
                    }
                }
            }
        }
    }
    Ran { out, sent, open, views }
}

/// A cough: three bursts of noise through a mouth (most of it from 300 Hz to 3 kHz), each
/// starting at once and dying away; the first's first 60 ms at `db_first` dBFS.
fn cough(seed: &mut u32, db_first: f32) -> Vec<f32> {
    let mut v = Vec::new();
    for (ms, amp, gap) in [(180usize, 1.0f32, 90usize), (140, 0.7, 90), (120, 0.5, 0)] {
        let (mut low, mut was, mut high) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..ms * 48 {
            *seed ^= *seed << 13;
            *seed ^= *seed >> 17;
            *seed ^= *seed << 5;
            let w = *seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            low += (w - low) * 0.3;
            high = 0.96 * (high + low - was);
            was = low;
            let t = i as f32 / SEC as f32;
            v.push(high * (t / 0.004).min(1.0) * (-t / 0.05).exp() * amp);
        }
        v.extend(std::iter::repeat_n(0.0, gap * 48));
    }
    let g = 10f32.powf((db_first - db(&v[..60 * 48])) / 20.0);
    v.iter().map(|x| (x * g).clamp(-1.0, 1.0)).collect()
}

/// A small FFT (radix 2, in place; the length a power of two).
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        len <<= 1;
    }
}

/// The spectra's step, and how many of them make about a tenth of a second.
const HOP: usize = 512;

/// Their voices in what went out, from the two runs' half difference (`theirs`) and half sum
/// (`yours`), and your own voice as it came in, moved to where it goes out (`you`); every `HOP`
/// samples, as mean squares: their voices; your own voice as it went out; and what of the half
/// difference followed your voice instead (a phrase's start let through in one run and not in
/// the other, say), which isn't counted as theirs.
///
/// In spectra 21 ms long, up to 12 kHz: the half difference, less the part of it that follows
/// your own voice (the gains on the half sum and on your voice as it came in that fit best
/// over five spectra and three pitches around each point).
fn their_part(theirs: &[f32], yours: &[f32], you: &[f32]) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    const N: usize = 1024;
    const BINS: usize = 257;
    let n = theirs.len().min(yours.len()).min(you.len());
    if n < N {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let frames = (n - N) / HOP + 1;
    let window: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / N as f32).cos()).collect();
    // (The half difference, the half sum, your voice as it came in: real and imaginary parts.)
    let mut spectra = [vec![(0.0f32, 0.0f32); frames * BINS], vec![(0.0f32, 0.0f32); frames * BINS], vec![(0.0f32, 0.0f32); frames * BINS]];
    let (mut re, mut im) = (vec![0.0f32; N], vec![0.0f32; N]);
    for t in 0..frames {
        for (which, x) in [theirs, yours, you].into_iter().enumerate() {
            for i in 0..N {
                re[i] = x[t * HOP + i] * window[i];
                im[i] = 0.0;
            }
            fft(&mut re, &mut im);
            for f in 0..BINS {
                spectra[which][t * BINS + f] = (re[f], im[f]);
            }
        }
    }
    let [m, a, y] = &spectra;
    let scale = 2.0 / (N as f32 * N as f32 * 0.375);
    let (mut theirs, mut yours, mut followed) = (vec![0.0f32; frames], vec![0.0f32; frames], vec![0.0f32; frames]);
    // (x* y.)
    let cj = |x: (f32, f32), y: (f32, f32)| (x.0 * y.0 + x.1 * y.1, x.0 * y.1 - x.1 * y.0);
    let mul = |x: (f32, f32), y: (f32, f32)| (x.0 * y.0 - x.1 * y.1, x.0 * y.1 + x.1 * y.0);
    for t in 0..frames {
        for f in 1..BINS {
            // The two gains that fit the half difference best around here (least squares).
            let (mut a11, mut a22, mut a12, mut b1, mut b2) = (0.0f32, 0.0f32, (0.0f32, 0.0f32), (0.0f32, 0.0f32), (0.0f32, 0.0f32));
            for tt in t.saturating_sub(2)..(t + 3).min(frames) {
                for ff in f.saturating_sub(1).max(1)..(f + 2).min(BINS) {
                    let i = tt * BINS + ff;
                    a11 += a[i].0 * a[i].0 + a[i].1 * a[i].1;
                    a22 += y[i].0 * y[i].0 + y[i].1 * y[i].1;
                    let (c, p, q) = (cj(a[i], y[i]), cj(a[i], m[i]), cj(y[i], m[i]));
                    a12 = (a12.0 + c.0, a12.1 + c.1);
                    b1 = (b1.0 + p.0, b1.1 + p.1);
                    b2 = (b2.0 + q.0, b2.1 + q.1);
                }
            }
            // (A little added to each, so two voices that are the same don't make it wild.)
            let ridge = 1e-3 * (a11 + a22) + 1e-6;
            let (a11, a22) = (a11 + ridge, a22 + ridge);
            let det = a11 * a22 - (a12.0 * a12.0 + a12.1 * a12.1);
            let g1 = {
                let x = mul(a12, b2);
                ((b1.0 * a22 - x.0) / det, (b1.1 * a22 - x.1) / det)
            };
            let g2 = {
                let x = cj(a12, b1);
                ((b2.0 * a11 - x.0) / det, (b2.1 * a11 - x.1) / det)
            };
            let i = t * BINS + f;
            let (p, q) = (mul(g1, a[i]), mul(g2, y[i]));
            let model = (p.0 + q.0, p.1 + q.1);
            theirs[t] += ((m[i].0 - model.0).powi(2) + (m[i].1 - model.1).powi(2)) * scale;
            yours[t] += (a[i].0 * a[i].0 + a[i].1 * a[i].1) * scale;
            followed[t] += (model.0 * model.0 + model.1 * model.1) * scale;
        }
    }
    (theirs, yours, followed)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let you_clean = read_wav(&args[1]);
    let mut phrases: Vec<Phrase> = std::fs::read_to_string(&args[2])
        .unwrap()
        .lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            Some(Phrase { a: w.first()?.parse().ok()?, b: w.get(1)?.parse().ok()?, level: w.get(2)?.parse().ok()?, name: w.get(3).unwrap_or(&"").to_string() })
        })
        .collect();
    let (mut level, mut noise_db, mut tv, mut far_file, mut gaps, mut loss, mut strong, mut from) = (-25.0f32, None::<f32>, None::<(String, f32)>, None::<String>, false, None::<f32>, false, 60.0f32);
    let (mut tail, mut coughs, mut plain) = (None::<(f32, f32)>, false, false);
    let (mut moves, mut steps, mut drift) = (None::<f32>, None::<(f32, f32)>, None::<f32>);
    let mut i = 3;
    while i < args.len() {
        let next = |k: usize| args.get(k).cloned().expect("an option needs a value");
        match args[i].as_str() {
            "--level" => (level, i) = (next(i + 1).parse().unwrap(), i + 1),
            "--noise" => (noise_db, i) = (Some(next(i + 1).parse().unwrap()), i + 1),
            "--tv" => (tv, i) = (Some((next(i + 1), next(i + 2).parse().unwrap())), i + 2),
            "--far" => (far_file, i) = (Some(next(i + 1)), i + 1),
            "--gaps" => gaps = true,
            "--loss" => (loss, i) = (Some(next(i + 1).parse().unwrap()), i + 1),
            "--room" => (tail, i) = (Some((next(i + 1).parse().unwrap(), next(i + 2).parse().unwrap())), i + 2),
            "--moves" => (moves, i) = (Some(next(i + 1).parse().unwrap()), i + 1),
            "--steps" => (steps, i) = (Some((next(i + 1).parse().unwrap(), next(i + 2).parse().unwrap())), i + 2),
            "--drift" => (drift, i) = (Some(next(i + 1).parse().unwrap()), i + 1),
            "--coughs" => coughs = true,
            "--plain" => plain = true,
            "--strong" => strong = true,
            "--from" => (from, i) = (next(i + 1).parse().unwrap(), i + 1),
            other => panic!("what's {other}?"),
        }
        i += 1;
    }
    let n = you_clean.len() / F * F;
    let g = 10f32.powf((level + 25.0) / 20.0);
    let mut you: Vec<f32> = you_clean[..n].iter().map(|v| v * g).collect();
    if coughs {
        // (A cough where each phrase starts, 10 dB over your talking, and nothing else from you.)
        you.fill(0.0);
        let mut seed = 0x9e37_79b9u32;
        for p in phrases.iter_mut() {
            let c = cough(&mut seed, level + 10.0);
            let end = (p.a + c.len()).min(n);
            you[p.a..end].copy_from_slice(&c[..end - p.a]);
            p.b = end;
        }
    }
    // What the speakers play: the others, all along or in your longer pauses.
    // (`from`: where in their file they start; another place gives other talk as loud.)
    let far_of = |from: usize| -> Vec<f32> {
        let mut far = vec![0.0f32; n];
        let Some(f) = &far_file else { return far };
        let other = scaled(&read_wav(f), -20.0);
        let mut at = from;
        let plays = |t: usize| {
            !gaps || {
                let next = phrases.iter().find(|p| p.b > t);
                let last_end = phrases.iter().filter(|p| p.b <= t).map(|p| p.b).max().unwrap_or(0);
                match next {
                    // (In a pause of 2 s or more, from half a second after you stop to half a second before you start.)
                    Some(p) if p.a <= t => false,
                    Some(p) => p.a.saturating_sub(last_end) >= 2 * SEC && t >= last_end + SEC / 2 && t + SEC / 2 <= p.a,
                    None => t >= last_end + SEC / 2,
                }
            }
        };
        let mut k = 0;
        while k < n {
            let on = plays(k);
            for j in k..(k + F).min(n) {
                if on {
                    far[j] = other[at % other.len()];
                    at += 1;
                }
            }
            k += F;
        }
        far
    };
    let far = far_of(0);
    // The microphone: you, a faint hiss, and the room's hum, a TV, the speakers if told.
    let mut mic = you.clone();
    let mut seed = 0x2545_f491u32;
    let mut white = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let mut room = vec![0.0f32; n];
    if let Some(d) = noise_db {
        // (A fan: pink noise, Paul Kellet's filter.)
        let (mut b0, mut b1, mut b2) = (0.0f32, 0.0f32, 0.0f32);
        for v in room.iter_mut() {
            let w = white();
            b0 = 0.99765 * b0 + w * 0.099_046;
            b1 = 0.963 * b1 + w * 0.296_516_4;
            b2 = 0.57 * b2 + w * 1.052_691_3;
            *v = b0 + b1 + b2 + w * 0.1848;
        }
        room = scaled(&room, d);
    }
    if let Some((f, d)) = &tv {
        let t = scaled(&read_wav(f), *d);
        // (With the others talking too, the TV from 47 s into its file: the lab's TV talks with
        // the same voices as the lab's others, and both from their starts are the same words
        // 5 ms apart, which the echo canceller takes for the speakers' own echo.)
        let from = if far_file.is_some() { 47 * SEC } else { 0 };
        for (j, v) in room.iter_mut().enumerate() {
            *v += t[(j + from) % t.len()];
        }
    }
    // (`other`: the room after a move, `--moves`.)
    let room_of = |far: &[f32], other: bool| -> Vec<f32> {
        let mut echo = vec![0.0f32; n];
        let Some(l) = loss else { return echo };
        let g = 10f32.powf(-l / 20.0);
        let first = if other {
            [(48usize, 1.0f32), (5 * 48, 0.5), (23 * 48, 0.2), (37 * 48, 0.15)]
        } else {
            [(0usize, 1.0f32), (7 * 48, 0.45), (19 * 48, 0.25), (41 * 48, 0.12)]
        };
        for (extra, amp) in first {
            let d = 60 * 48 + extra;
            for j in d..n {
                echo[j] += far[j - d] * g * amp;
            }
        }
        if let Some((rt60, drr)) = tail {
            // The room ringing on: 800 reflections at random moments from 10 ms after the direct
            // sound, dying away 60 dB in `rt60` s, their energy together `drr` dB under its.
            let mut seed = if other { 0x8765_4321u32 } else { 0x1234_5678u32 };
            let mut rnd = move || {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed as f32 / u32::MAX as f32
            };
            let mut taps: Vec<(usize, f32)> = (0..800)
                .map(|_| {
                    let t = 0.010 + rnd() * rt60 * 1.2;
                    // (About Gaussian: three even ones added.)
                    ((t * SEC as f32) as usize, (rnd() + rnd() + rnd() - 1.5) * (-6.908 * t / rt60).exp())
                })
                .collect();
            let energy: f32 = taps.iter().map(|t| t.1 * t.1).sum();
            let scale = g * (10f32.powf(-drr / 10.0) / energy).sqrt();
            for t in taps.iter_mut() {
                *t = (60 * 48 + t.0, t.1 * scale);
            }
            // (A stretch at a time, so it stays in the processor's own memory.)
            let mut start = 0;
            while start < n {
                let end = (start + (1 << 14)).min(n);
                for &(d, a) in &taps {
                    for j in start.max(d)..end {
                        echo[j] += far[j - d] * a;
                    }
                }
                start = end;
            }
        }
        echo
    };
    // What of it reaches the microphone, the room and the speakers changing as told.
    let echo_of = |far: &[f32]| -> Vec<f32> {
        let mut echo = room_of(far, false);
        if loss.is_none() {
            return echo;
        }
        if let Some(every) = moves {
            let (every, over) = ((every * SEC as f32) as usize, SEC / 10);
            let other = room_of(far, true);
            for j in every..n {
                let (m, into) = (j / every, j % every);
                // (How much of the other room: all of it in the odd stretches.)
                let w = if into < over { into as f32 / over as f32 } else { 1.0 };
                let w = if m % 2 == 1 { w } else { 1.0 - w };
                echo[j] = echo[j] * (1.0 - w) + other[j] * w;
            }
        }
        if let Some((every, up)) = steps {
            let (every, over, up) = ((every * SEC as f32) as usize, SEC / 20, 10f32.powf(up / 20.0));
            for j in every..n {
                let (m, into) = (j / every, j % every);
                let w = if into < over { into as f32 / over as f32 } else { 1.0 };
                let w = if m % 2 == 1 { w } else { 1.0 - w };
                echo[j] *= 1.0 + (up - 1.0) * w;
            }
        }
        if let Some(ppm) = drift {
            // (Later and later, between samples: four of them, Catmull and Rom's way.)
            let was = echo.clone();
            for (j, v) in echo.iter_mut().enumerate() {
                let at = j as f64 * (1.0 - ppm as f64 * 1e-6);
                let (k, f) = (at.floor() as usize, at.fract() as f32);
                if k < 1 || k + 2 >= n {
                    *v = 0.0;
                    continue;
                }
                let (a, b, c, d) = (was[k - 1], was[k], was[k + 1], was[k + 2]);
                *v = b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)));
            }
        }
        echo
    };
    let echo = echo_of(&far);
    // (And the same microphone a second time, to tell their voices in what goes out: with them
    // upside down, or `OTHER=1` with other talk of theirs, as loud. See `their_part`.)
    let other_talk = std::env::var("OTHER").is_ok_and(|v| v == "1");
    // (`ALONE=1`: or with nothing played at all. With `--plain` and the canceller told to take
    // nothing out after its filter, what the two runs differ by is exactly what its filter
    // left of their voices and put in of them.)
    let nothing = std::env::var("ALONE").is_ok_and(|v| v == "1");
    let far_second: Vec<f32> = if loss.is_none() {
        Vec::new()
    } else if nothing {
        vec![0.0; n]
    } else if other_talk {
        far_of(97 * SEC)
    } else {
        far.iter().map(|v| -v).collect()
    };
    let echo_second = if loss.is_none() {
        Vec::new()
    } else if nothing {
        vec![0.0; n]
    } else if other_talk {
        echo_of(&far_second)
    } else {
        echo.iter().map(|v| -v).collect()
    };
    let mut second = Vec::with_capacity(if loss.is_some() { n } else { 0 });
    for j in 0..n {
        let rest = mic[j] + room[j] + 10f32.powf(-70.0 / 20.0) * 3f32.sqrt() * white();
        if loss.is_some() {
            second.push((rest + echo_second[j]).clamp(-1.0, 1.0));
        }
        mic[j] = (rest + echo[j]).clamp(-1.0, 1.0);
    }
    let mode = if plain {
        "the echo canceller by itself (no noise suppression, no automatic gain, the microphone held open)"
    } else if strong {
        "Pyr's own noise suppression (Strong)"
    } else {
        "voice isolation"
    };
    println!(
        "{mode}; you at {level:.0} dBFS, {} {} in {:.0} s; the room: {}{}; the others: {} (PYR_AB={:?} PYR_FIX={:?})",
        phrases.len(),
        if coughs { "coughs" } else { "phrases" },
        n as f32 / SEC as f32,
        noise_db.map(|d| format!("a fan at {d:.0} dBFS")).unwrap_or("quiet".into()),
        tv.as_ref().map(|(_, d)| format!(", a TV at {d:.0} dBFS")).unwrap_or_default(),
        match (&far_file, loss) {
            (None, _) => "quiet".to_string(),
            (Some(_), l) => format!(
                "{}{}",
                if gaps { "talking in your longer pauses" } else { "talking all along" },
                l.map(|l| format!(
                    ", out of speakers {l:.0} dB down at the microphone{}",
                    [
                        tail.map(|(rt, drr)| format!(", the room ringing on (60 dB down in {rt} s, {drr:.0} dB under the direct sound)")),
                        moves.map(|s| format!(", another room every {s:.0} s")),
                        steps.map(|(s, d)| format!(", the speakers {d:.0} dB up and back down every {s:.0} s")),
                        drift.map(|p| format!(", the clocks {p:.0} ppm apart")),
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<String>()
                ))
                .unwrap_or(", in headphones".into())
            ),
        },
        std::env::var("PYR_AB").unwrap_or_default(),
        std::env::var("PYR_FIX").unwrap_or_default()
    );

    let s = if plain {
        Settings { noise_suppression: NoiseSuppression::Off, auto_gain: false, input_mode: pyr_engine::config::InputMode::PushToTalk, ..Settings::default() }
    } else {
        Settings { noise_suppression: if strong { NoiseSuppression::Strong } else { NoiseSuppression::Isolation }, ..Settings::default() }
    };
    let Ran { out, sent, open, views } = run(&s, &mic, &far, std::env::var_os("DUMP"));
    // How far behind the microphone what goes out is: the lag (0 to 120 ms) at which the two
    // match best, over your phrases (at 12 kHz).
    let lag = if coughs {
        // (Coughs may not go out at all: the lag talking has.)
        45 * 48
    } else {
        let dec4 = |x: &[f32]| x.chunks_exact(4).map(|c| c.iter().sum::<f32>() / 4.0).collect::<Vec<f32>>();
        let (y, o) = (dec4(&you), dec4(&out));
        let mut best = (0usize, f32::MIN);
        for l in 0..=1440 {
            let mut s = 0.0f64;
            for p in phrases.iter().take(40) {
                for t in p.a / 4..(p.b / 4).min(o.len().saturating_sub(l + 1)) {
                    s += (y[t] * o[t + l]) as f64;
                }
            }
            if s as f32 > best.1 {
                best = (l, s as f32);
            }
        }
        best.0 * 4
    };
    // Each phrase, 10 ms at a time (in the microphone's time): its loud moments, what came in
    // and how much louder or quieter they went out.
    struct Seen {
        pi: usize,
        /// The loud moments' frames, and each one's level going out against coming in (dB).
        loud: Vec<usize>,
        d: Vec<f32>,
        /// How loud the loud moments go out at most (their 90th percentile, against coming in).
        r: f32,
        /// The share of the phrase the microphone was open for (the meter moved).
        meter: f32,
    }
    let mut seen: Vec<Seen> = Vec::new();
    for (pi, p) in phrases.iter().enumerate() {
        if (p.a as f32) < from * SEC as f32 || p.b / F + lag / F + 4 >= n / F {
            continue;
        }
        let frames: Vec<usize> = (p.a / F..p.b / F).collect();
        let c: Vec<f32> = frames.iter().map(|&f| db(&you[f * F..(f + 1) * F])).collect();
        let top = pct(&c, 0.95);
        // (Its start: the first moment within 15 dB of its loudest, not a breath before it.)
        let begin = (0..frames.len()).find(|&j| c[j] > top - 15.0).unwrap_or(0);
        let loud: Vec<usize> = (begin..frames.len()).filter(|&j| c[j] > top - 25.0).collect();
        let d: Vec<f32> = loud.iter().map(|&j| db(&out[frames[j] * F + lag..(frames[j] + 1) * F + lag]) - c[j]).collect();
        // (The microphone decides 30 ms ahead of the sound it lets through: the meter's frames
        // for this phrase are the decisions' frames.)
        let meter = frames.iter().filter(|&&f| open[(f + 3).min(open.len() - 1)]).count() as f32 / frames.len() as f32;
        seen.push(Seen { pi, loud: loud.iter().map(|&j| frames[j]).collect(), r: pct(&d, 0.9), d, meter });
    }
    // A phrase that never went out has even its loudest going out far under the others'.
    let usual = pct(&seen.iter().map(|s| s.r).collect::<Vec<f32>>(), 0.5);
    let mut starts = Vec::new();
    let (mut never, mut over50, mut over100, mut over300, mut meter_still, mut meter_short) = (0, 0, 0, 0, 0, 0);
    let (mut lost_frames, mut all_frames) = (0.0f32, 0usize);
    for s in &seen {
        let p = &phrases[s.pi];
        let ok: Vec<bool> = s.d.iter().map(|&v| v > s.r - 10.0).collect();
        let first = (0..ok.len()).find(|&j| ok[j] && ok.get(j + 1).copied().unwrap_or(true));
        let went = s.r > usual - 15.0 && first.is_some();
        let lost_ms = first.map(|j| (s.loud[j] - s.loud[0]) as f32 * 10.0);
        let lost = if went { ok.iter().filter(|&&o| !o).count() as f32 / ok.len().max(1) as f32 } else { 1.0 };
        if went {
            let ms = lost_ms.unwrap();
            starts.push(ms);
            over50 += (ms > 50.0) as usize;
            over100 += (ms > 100.0) as usize;
            over300 += (ms > 300.0) as usize;
        } else {
            never += 1;
        }
        meter_still += (s.meter < 0.05) as usize;
        meter_short += (s.meter < 0.5) as usize;
        lost_frames += lost * s.loud.len() as f32;
        all_frames += s.loud.len();
        if std::env::var_os("TRACE").is_some() {
            let v = views[(p.a / F).min(views.len() - 1)];
            println!(
                "  {:6.1} s {:+5.1} dB {:4.1} s: {} meter {:3.0}%, lost {:3.0}% (your level then {:.0}, dips {:.0}) {}",
                p.a as f32 / SEC as f32,
                p.level,
                (p.b - p.a) as f32 / SEC as f32,
                if went { format!("start lost {:4.0} ms,", lost_ms.unwrap()) } else { "never went out,     ".into() },
                s.meter * 100.0,
                lost * 100.0,
                v.1,
                v.0,
                p.name
            );
        }
    }
    let k = seen.len();
    println!(
        "  {k} phrases from {from:.0} s (out {:.0} ms behind): never went out {never}; start lost: median {:.0} ms, 90% under {:.0} ms, over 50 ms {over50}, over 100 ms {over100}, over 300 ms {over300}; your loud moments lost {:.1}%; the meter still {meter_still}, moving for less than half {meter_short}",
        lag as f32 / 48.0,
        pct(&starts, 0.5),
        pct(&starts, 0.9),
        100.0 * lost_frames / all_frames.max(1) as f32
    );
    // While you're quiet (from a second after a phrase to a fifth of a second before the next):
    // each second, what went out.
    let (mut quiet, mut heard, mut loud) = (0, 0, 0);
    let mut t = (from as usize) * SEC;
    while t + SEC + lag <= n {
        let w = t..t + SEC;
        t += SEC;
        if phrases.iter().any(|p| w.start < p.b + SEC && w.end + SEC / 5 > p.a) {
            continue;
        }
        let o = db(&out[w.start + lag..w.end + lag]);
        quiet += 1;
        heard += (o > -60.0) as usize;
        loud += (o > -45.0) as usize;
    }
    println!("  while you're quiet: something went out (over -60 dBFS) {heard} of {quiet} s, loud (over -45) {loud} s");
    // Out of speakers: how much of the others' voices went back out (see `their_part`).
    if loss.is_none() || far_file.is_none() {
        return;
    }
    let other_sent = run(&s, &second, &far_second, None).sent;
    // (Half the difference: theirs; half the sum: yours. With other talk of theirs the
    // difference holds both runs' share of them, each its own: over the square root of 2.)
    let part = if nothing {
        1.0
    } else if other_talk {
        std::f32::consts::FRAC_1_SQRT_2
    } else {
        0.5
    };
    let theirs_sent: Vec<f32> = sent.iter().zip(&other_sent).map(|(a, b)| (a - b) * part).collect();
    let yours_sent: Vec<f32> = if nothing { other_sent.clone() } else { sent.iter().zip(&other_sent).map(|(a, b)| (a + b) / 2.0).collect() };
    // (Your voice as it came in, moved to where it goes out before the codec: where the two
    // match best over your phrases, at 12 kHz.)
    let behind = if coughs {
        38 * 48
    } else {
        let dec4 = |x: &[f32]| x.chunks_exact(4).map(|c| c.iter().sum::<f32>() / 4.0).collect::<Vec<f32>>();
        let (y, o) = (dec4(&you), dec4(&yours_sent));
        let mut best = (0usize, f32::MIN);
        for l in 0..=1440 {
            let mut sum = 0.0f64;
            for p in phrases.iter().take(40) {
                for t in p.a / 4..(p.b / 4).min(o.len().saturating_sub(l + 1)) {
                    sum += (y[t] * o[t + l]) as f64;
                }
            }
            if sum as f32 > best.1 {
                best = (l, sum as f32);
            }
        }
        best.0 * 4
    };
    let mut you_out = vec![0.0f32; n];
    you_out[behind..].copy_from_slice(&you[..n - behind]);
    // (`WAVS=dir`: the two halves, your voice, what they played and what of it reached the
    // microphone, for looking into.)
    if let Some(dir) = std::env::var_os("WAVS") {
        let dir = std::path::PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        for (name, x) in [("theirs", &theirs_sent), ("yours", &yours_sent), ("you", &you_out), ("far", &far), ("echo", &echo), ("far2", &far_second), ("echo2", &echo_second)] {
            let mut b = Vec::with_capacity(44 + x.len() * 2);
            let bytes = (x.len() * 2) as u32;
            b.extend_from_slice(b"RIFF");
            b.extend_from_slice(&(36 + bytes).to_le_bytes());
            b.extend_from_slice(b"WAVEfmt ");
            for v in [16u32, 0x0001_0001, 48_000, 96_000, 0x0010_0002] {
                b.extend_from_slice(&v.to_le_bytes());
            }
            b.extend_from_slice(b"data");
            b.extend_from_slice(&bytes.to_le_bytes());
            for v in x.iter() {
                b.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
            }
            let _ = std::fs::write(dir.join(format!("{name}.wav")), b);
        }
    }
    let (theirs, yours, followed) = their_part(&theirs_sent, &yours_sent, &you_out);
    let frames = theirs.len();
    // What you were doing at each spectrum's middle (in the microphone's time): talking, just
    // stopped (the second after a phrase), quiet (as above), or none of them.
    #[derive(PartialEq, Clone, Copy)]
    enum Then {
        Talking,
        After,
        Quiet,
        Other,
    }
    let then = |t: usize| -> Then {
        let at = (t * HOP + 512).saturating_sub(lag);
        if (at as f32) < from * SEC as f32 {
            Then::Other
        } else if phrases.iter().any(|p| at >= p.a && at < p.b) {
            Then::Talking
        } else if phrases.iter().any(|p| at >= p.b && at < p.b + SEC) {
            Then::After
        } else if phrases.iter().any(|p| at + SEC / 5 > p.a && at < p.b + SEC) {
            Then::Other
        } else {
            Then::Quiet
        }
    };
    // Under each phrase: their voices against your own (as it went out without them).
    let mut under = Vec::new();
    let (mut all_theirs, mut all_yours, mut all_followed, mut all_frames) = (0.0f64, 0.0f64, 0.0f64, 0usize);
    for sn in &seen {
        let p = &phrases[sn.pi];
        let (a, b) = ((p.a + lag).saturating_sub(512) / HOP, ((p.b + lag).saturating_sub(512) / HOP).min(frames));
        if b <= a {
            continue;
        }
        let (th, yo, ch) = (a..b).fold((0.0f64, 0.0f64, 0.0f64), |acc, t| (acc.0 + theirs[t] as f64, acc.1 + yours[t] as f64, acc.2 + followed[t] as f64));
        if yo > 1e-9 * (b - a) as f64 {
            under.push((10.0 * (th.max(1e-20) / yo).log10()) as f32);
        }
        (all_theirs, all_yours, all_followed, all_frames) = (all_theirs + th, all_yours + yo, all_followed + ch, all_frames + b - a);
    }
    let ratio = |a: f64, b: f64| if b > 0.0 { format!("{:.0} dB", 10.0 * (a.max(1e-20) / b).log10()) } else { "-".to_string() };
    // A tenth of a second at a time: how long their voices were to be heard in what went out.
    const STEP: usize = 9;
    let mut heard = [[0usize; 3]; 3];
    for c in 0..frames / STEP {
        let zone = match then(c * STEP + STEP / 2) {
            Then::Talking => 0,
            Then::After => 1,
            Then::Quiet => 2,
            Then::Other => continue,
        };
        let level = 10.0 * (theirs[c * STEP..(c + 1) * STEP].iter().sum::<f32>() / STEP as f32).max(1e-12).log10();
        heard[zone][0] += 1;
        heard[zone][1] += (level > -60.0) as usize;
        heard[zone][2] += (level > -45.0) as usize;
    }
    let secs = |k: usize| k as f32 * (STEP * HOP) as f32 / SEC as f32;
    println!(
        "  their voices in what went out: under your {} {} (the middle one; {} in all, {:.0} dBFS), heard (over -60 dBFS) {:.1} of {:.1} s of it (loud, over -45: {:.1} s); in the second after you stop {:.1} of {:.1} s ({:.1} s); while you're quiet {:.1} of {:.1} s ({:.1} s) (left out, following your voice: {})",
        if coughs { "coughs" } else { "talking" },
        if under.is_empty() { "-".to_string() } else { format!("{:.0} dB", pct(&under, 0.5)) },
        ratio(all_theirs, all_yours),
        10.0 * (all_theirs / all_frames.max(1) as f64).max(1e-12).log10(),
        secs(heard[0][1]),
        secs(heard[0][0]),
        secs(heard[0][2]),
        secs(heard[1][1]),
        secs(heard[1][0]),
        secs(heard[1][2]),
        secs(heard[2][1]),
        secs(heard[2][0]),
        secs(heard[2][2]),
        ratio(all_followed, all_yours)
    );
    // After each change of the room or the speakers (the 2 s from it, whatever you were doing).
    let changes: Vec<usize> = [moves, steps.map(|s| s.0)]
        .into_iter()
        .flatten()
        .flat_map(|every| (1..).map(move |k| (k as f32 * every * SEC as f32) as usize).take_while(|&t| t < n))
        .filter(|&t| t as f32 >= from * SEC as f32)
        .collect();
    if !changes.is_empty() {
        let mut after = [0usize; 3];
        for c in 0..frames / STEP {
            let at = ((c * STEP + STEP / 2) * HOP + 512).saturating_sub(lag);
            if !changes.iter().any(|&t| at >= t && at < t + 2 * SEC) {
                continue;
            }
            let level = 10.0 * (theirs[c * STEP..(c + 1) * STEP].iter().sum::<f32>() / STEP as f32).max(1e-12).log10();
            after[0] += 1;
            after[1] += (level > -60.0) as usize;
            after[2] += (level > -45.0) as usize;
        }
        println!(
            "  in the 2 s after each change ({} of them): their voices heard (over -60 dBFS) {:.1} of {:.1} s, loud (over -45) {:.1} s",
            changes.len(),
            secs(after[1]),
            secs(after[0]),
            secs(after[2])
        );
    }
}
