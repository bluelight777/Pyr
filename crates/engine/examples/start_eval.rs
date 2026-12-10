//! The start of a call (Blue, Nov 29, on 0.16.11, everyone on speakers: "I still hear an echo
//! occasionally, it seems to happen at the beginning, then the echo goes away"): a call joined,
//! a moment's quiet, then the other end talking out of your speakers while you're quiet, through
//! Pyr's microphone processing as a call has it. What of their voice goes back out to them, half
//! a second at a time from their first word: the echo canceller hasn't heard the room yet.
//!
//!   cargo run --release -p pyr-engine --example start_eval -- far.wav [options]
//!
//! `far.wav`: their talking as played (48 kHz mono 16-bit, at -20 dBFS here). Options:
//!   --loss DB       the speakers reach the microphone this much quieter (10 unless told; 60 ms
//!                   later, with reflections, as `onset_eval`)
//!   --room RT60 DRR a room that rings on (as `onset_eval`)
//!   --wait S        seconds of the call before they start (1 unless told)
//!   --len S         seconds of their talking (20 unless told)
//!   --noise DB      a fan's hum at this level (only a faint hiss unless told)
//!   --you FILE DB   you talking too, from the start of the call, at this level (dBFS): then
//!                   what goes out is you and them; read it against the same without them
//!   --ns NAME       noise suppression: isolation (unless told), strong, standard, off
//!   --ptt           push to talk, held all along (the microphone always open)
//!   --again         the call before, on the same speakers and microphone, first: 30 s of them
//!                   talking, then this call (what the start is like when Pyr remembers it)
//! `PYR_AB` and `PYR_FIX` work as in Pyr; `TRACE=1` prints every half second.
//!
//! Prints, every half second from their first word for 6 s: what went out (dBFS), how much of
//! it the microphone was open for, and the echo canceller's own figures; then, over their first
//! 2, 5 and 10 s and the rest: the seconds of it something of theirs went out louder than -45 dBFS
//! (a voice you'd hear) and -60 (one you'd hear in a quiet room), and when it last did.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use pyr_engine::audio::Controls;
use pyr_engine::audio::capture::CapturePipeline;
use pyr_engine::config::{InputMode, NoiseSuppression, Settings};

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

const SEC: usize = 48_000;
const F: usize = 480;
const HALF: usize = SEC / 2;

/// What `far` playing out of the speakers puts in the microphone: the direct sound 60 ms later
/// and `loss` dB quieter, three early reflections, and the room ringing on if told.
fn echo_of(far: &[f32], loss: f32, tail: Option<(f32, f32)>) -> Vec<f32> {
    let n = far.len();
    let mut echo = vec![0.0f32; n];
    let g = 10f32.powf(-loss / 20.0);
    for (extra, amp) in [(0usize, 1.0f32), (7 * 48, 0.45), (19 * 48, 0.25), (41 * 48, 0.12)] {
        let d = 60 * 48 + extra;
        for j in d..n {
            echo[j] += far[j - d] * g * amp;
        }
    }
    if let Some((rt60, drr)) = tail {
        let mut seed = 0x1234_5678u32;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        let mut taps: Vec<(usize, f32)> = (0..800)
            .map(|_| {
                let t = 0.010 + rnd() * rt60 * 1.2;
                ((t * SEC as f32) as usize, (rnd() + rnd() + rnd() - 1.5) * (-6.908 * t / rt60).exp())
            })
            .collect();
        let energy: f32 = taps.iter().map(|t| t.1 * t.1).sum();
        let scale = g * (10f32.powf(-drr / 10.0) / energy).sqrt();
        for t in taps.iter_mut() {
            *t = (60 * 48 + t.0, t.1 * scale);
        }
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
}

/// `mic` through one microphone pipeline while the speakers play `far`: what was sent,
/// decoded; whether it was open, each 10 ms; and the echo canceller's figures each half second.
fn run(cap: &mut CapturePipeline, s: &Settings, mic: &[f32], far: &[f32]) -> (Vec<f32>, Vec<bool>, Vec<String>) {
    let n = mic.len();
    let mut dec = opus::Decoder::new(48_000, opus::Channels::Mono).unwrap();
    let ctl = Controls::default();
    ctl.ptt_down.store(s.input_mode == InputMode::PushToTalk, Ordering::Relaxed);
    let t0 = Instant::now();
    let mut out = vec![0.0f32; n];
    let mut open = Vec::with_capacity(n / F);
    let mut stats = Vec::new();
    let (mut frame, mut stereo, mut pcm) = (vec![0.0f32; F], vec![0.0f32; 2 * F], vec![0.0f32; 960]);
    for k in 0..n / F {
        for j in 0..F {
            stereo[2 * j] = far[k * F + j];
            stereo[2 * j + 1] = far[k * F + j];
        }
        cap.render(&stereo);
        frame.copy_from_slice(&mic[k * F..(k + 1) * F]);
        let mut packets: Vec<Vec<u8>> = Vec::new();
        cap.process(&mut frame, &ctl, t0 + Duration::from_millis(10 * k as u64), &mut |_, _, p| packets.push(p.to_vec()));
        open.push(ctl.transmitting.load(Ordering::Relaxed));
        if (k + 1) % 50 == 0 {
            stats.push(cap.echo_stats());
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
    (out, open, stats)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let theirs = scaled(&read_wav(&args[1]), -20.0);
    let (mut loss, mut tail, mut wait, mut len, mut noise_db) = (10.0f32, None::<(f32, f32)>, 1.0f32, 20.0f32, None::<f32>);
    let (mut you, mut ns, mut ptt, mut again) = (None::<(String, f32)>, "isolation".to_string(), false, false);
    let mut i = 2;
    while i < args.len() {
        let next = |k: usize| args.get(k).cloned().expect("an option needs a value");
        match args[i].as_str() {
            "--loss" => (loss, i) = (next(i + 1).parse().unwrap(), i + 1),
            "--room" => (tail, i) = (Some((next(i + 1).parse().unwrap(), next(i + 2).parse().unwrap())), i + 2),
            "--wait" => (wait, i) = (next(i + 1).parse().unwrap(), i + 1),
            "--len" => (len, i) = (next(i + 1).parse().unwrap(), i + 1),
            "--noise" => (noise_db, i) = (Some(next(i + 1).parse().unwrap()), i + 1),
            "--you" => (you, i) = (Some((next(i + 1), next(i + 2).parse().unwrap())), i + 2),
            "--ns" => (ns, i) = (next(i + 1), i + 1),
            "--ptt" => ptt = true,
            "--again" => again = true,
            other => panic!("what's {other}?"),
        }
        i += 1;
    }
    let settings = Settings {
        noise_suppression: match ns.as_str() {
            "isolation" => NoiseSuppression::Isolation,
            "strong" => NoiseSuppression::Strong,
            "standard" => NoiseSuppression::Standard,
            "off" => NoiseSuppression::Off,
            o => panic!("what noise suppression is {o}?"),
        },
        input_mode: if ptt { InputMode::PushToTalk } else { Settings::default().input_mode },
        ..Settings::default()
    };
    // The call: quiet for `wait` s, then their talking (another stretch of it for the call
    // before, so it isn't the same words).
    let lead = (wait * SEC as f32) as usize / F * F;
    let n = lead + (len * SEC as f32) as usize / F * F;
    let call = |from: usize, n: usize, lead: usize| -> Vec<f32> {
        let mut far = vec![0.0f32; n];
        for (j, v) in far.iter_mut().enumerate().skip(lead) {
            *v = theirs[(j - lead + from) % theirs.len()];
        }
        far
    };
    // The microphone: a faint hiss, a fan if told, you if told.
    let mut seed = 0x2545_f491u32;
    let mut white = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let mut room_noise = |n: usize| -> Vec<f32> {
        let mut room: Vec<f32> = (0..n).map(|_| white() * 1e-4).collect();
        if let Some(d) = noise_db {
            let (mut b0, mut b1, mut b2) = (0.0f32, 0.0f32, 0.0f32);
            let mut fan = vec![0.0f32; n];
            for v in fan.iter_mut() {
                let w = white();
                b0 = 0.99765 * b0 + w * 0.099_046;
                b1 = 0.963 * b1 + w * 0.296_516_4;
                b2 = 0.57 * b2 + w * 1.052_691_3;
                *v = b0 + b1 + b2 + w * 0.1848;
            }
            for (r, f) in room.iter_mut().zip(scaled(&fan, d)) {
                *r += f;
            }
        }
        room
    };
    let mut cap = CapturePipeline::new(&settings).unwrap();
    cap.stream_delay_ms = 60;
    if again {
        // (The call before: 30 s of them talking from half a minute into their file, then it's
        // over and the next one starts, as a new call does: a pipeline of its own.)
        let m = 30 * SEC;
        let far0 = call(30 * SEC, m, SEC);
        let echo0 = echo_of(&far0, loss, tail);
        let room0 = room_noise(m);
        let mic0: Vec<f32> = echo0.iter().zip(&room0).map(|(e, r)| e + r).collect();
        let _ = run(&mut cap, &settings, &mic0, &far0);
        drop(cap);
        cap = CapturePipeline::new(&settings).unwrap();
        cap.stream_delay_ms = 60;
    }
    let far = call(0, n, lead);
    let echo = echo_of(&far, loss, tail);
    let mut mic: Vec<f32> = echo.iter().zip(room_noise(n)).map(|(e, r)| e + r).collect();
    if let Some((f, d)) = &you {
        let v = scaled(&read_wav(f), *d);
        for (j, m) in mic.iter_mut().enumerate() {
            *m += v[j % v.len()];
        }
    }
    let (out, open, stats) = run(&mut cap, &settings, &mic, &far);
    // Half a second at a time from their first word.
    let windows = (n - lead) / HALF;
    let trace = std::env::var("TRACE").is_ok();
    let level = |w: usize| db(&out[lead + w * HALF..lead + (w + 1) * HALF]);
    let opened = |w: usize| open[(lead + w * HALF) / F..(lead + (w + 1) * HALF) / F].iter().filter(|o| **o).count() as f32 / (HALF / F) as f32;
    // (Their talking has pauses: only the half seconds they were heard in count, those their
    // echo at the microphone was over -60 dBFS.)
    let heard = |w: usize| db(&echo[lead + w * HALF..lead + (w + 1) * HALF]) > -60.0;
    for w in 0..windows {
        if trace || w < 12 {
            println!(
                "{:5.1} s  out {:6.1} dBFS  open {:3.0}%  echo at the mic {:6.1}  {}",
                w as f32 * 0.5,
                level(w),
                opened(w) * 100.0,
                db(&echo[lead + w * HALF..lead + (w + 1) * HALF]),
                stats.get((lead + (w + 1) * HALF) / F / 50 - 1).map(String::as_str).unwrap_or("")
            );
        }
    }
    let span = |a: f32, b: f32, over: f32| -> (f32, f32) {
        let (wa, wb) = (((a * 2.0) as usize).min(windows), ((b * 2.0) as usize).min(windows));
        let counted = (wa..wb).filter(|&w| heard(w)).count() as f32 * 0.5;
        let loud = (wa..wb).filter(|&w| heard(w) && level(w) > over).count() as f32 * 0.5;
        (loud, counted)
    };
    let last = |over: f32| (0..windows).rev().find(|&w| level(w) > over).map(|w| (w + 1) as f32 * 0.5);
    for over in [-45.0f32, -60.0] {
        let parts: Vec<String> = [(0.0, 2.0), (0.0, 5.0), (0.0, 10.0), (10.0, len)]
            .iter()
            .map(|&(a, b)| {
                let (l, c) = span(a, b, over);
                format!("{a:.0}-{b:.0} s: {l:.1} of {c:.1}")
            })
            .collect();
        println!("their voice out over {over:.0} dBFS: {}; last at {}", parts.join(", "), last(over).map(|t| format!("{t:.1} s")).unwrap_or("never".into()));
    }
}
