//! Does Pyr notice noise around you, and only when there is some? (0.16.27: `pyr_engine::room`.)
//!
//!   cargo run --release -p pyr-engine --example room_eval -- scenes.txt [threads]
//!
//! Each line of `scenes.txt` is one call's start, fields apart by tabs (`-`: none):
//!   NAME  YOU.wav  DB  NOISE_DB  EXTRA.wav  EXTRA_DB  FAR.wav  LOSS_DB
//! You (48 kHz mono 16-bit; `DB` added to it), a fan's hum at `NOISE_DB` (pink), something else in the room
//! at `EXTRA_DB` (over all of its file), and the others talking (-20 dBFS), out of speakers that reach the
//! microphone `LOSS_DB` quieter (`-`: headphones). For each: when it's first suspected, what voice isolation
//! says to that each time it's asked, and when you'd be told, if you are.
//! `TRACE=1`: every judgement on the way.

use pyr_engine::config::Settings;
use pyr_engine::room::{FRAME, Room, Trial};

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
    let s = x.iter().map(|v| (v * v) as f64).sum::<f64>() / x.len().max(1) as f64;
    if s > 1e-12 { 10.0 * s.log10() as f32 } else { -120.0 }
}

fn scaled(x: &[f32], to_db: f32) -> Vec<f32> {
    let g = 10f32.powf((to_db - db(x)) / 20.0);
    x.iter().map(|v| v * g).collect()
}

fn one(line: &str, trace: bool) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    let num = |i: usize| w.get(i).filter(|v| **v != "-").map(|v| v.parse::<f32>().unwrap_or_else(|_| panic!("{line}: {v}?")));
    let file = |i: usize| w.get(i).filter(|v| **v != "-").map(|v| read_wav(v));
    let up = 10f32.powf(num(2).unwrap_or(0.0) / 20.0);
    let mut mic: Vec<f32> = file(1).expect("you").iter().map(|v| v * up).collect();
    // (`SECS`: only so much of it.)
    let most = std::env::var("SECS").ok().and_then(|v| v.parse::<usize>().ok()).map_or(usize::MAX, |s| s * 48_000);
    let n = mic.len().min(most) / FRAME * FRAME;
    mic.truncate(n);
    let mut seed = 0x2545_f491u32;
    let mut white = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    if let Some(d) = num(3) {
        // (Pink noise, Paul Kellet's filter: onset_eval's fan.)
        let (mut b0, mut b1, mut b2) = (0.0f32, 0.0f32, 0.0f32);
        let mut room = vec![0.0f32; n];
        for v in room.iter_mut() {
            let w = white();
            b0 = 0.99765 * b0 + w * 0.099_046;
            b1 = 0.963 * b1 + w * 0.296_516_4;
            b2 = 0.57 * b2 + w * 1.052_691_3;
            *v = b0 + b1 + b2 + w * 0.1848;
        }
        for (m, v) in mic.iter_mut().zip(scaled(&room, d)) {
            *m += v;
        }
    }
    if let Some(x) = file(4) {
        let x = scaled(&x, num(5).expect("how loud?"));
        for (j, m) in mic.iter_mut().enumerate() {
            *m += x[j % x.len()];
        }
    }
    let far = file(6).map(|x| scaled(&x, -20.0));
    if let (Some(far), Some(loss)) = (&far, num(7)) {
        // (60 ms late, with a few reflections: onset_eval's speakers.)
        let g = 10f32.powf(-loss / 20.0);
        for (extra, amp) in [(0usize, 1.0f32), (7 * 48, 0.45), (19 * 48, 0.25), (41 * 48, 0.12)] {
            let d = 60 * 48 + extra;
            for j in d..n {
                mic[j] += far[(j - d) % far.len()] * g * amp;
            }
        }
    }
    for m in mic.iter_mut() {
        // (Every microphone's faint hiss.)
        *m = (*m + 10f32.powf(-70.0 / 20.0) * 3f32.sqrt() * white()).clamp(-1.0, 1.0);
    }
    let settings = Settings::default();
    let start = std::time::Instant::now();
    let mut room = Room::new();
    let (mut suspected, mut told, mut quiet_for) = (None, None, 0u32);
    let (mut asked, mut next) = (Vec::new(), 0.0f32);
    let mut lines = String::new();
    let mut last = Default::default();
    for (k, f) in mic.chunks_exact(FRAME).enumerate() {
        let t = k as f32 / 100.0;
        // The others are heard from the first moment they play to 0.4 s after.
        let playing = far.as_ref().is_some_and(|x| db(&(0..FRAME).map(|i| x[(k * FRAME + i) % x.len()]).collect::<Vec<_>>()) > -55.0);
        quiet_for = if playing { 0 } else { quiet_for + 1 };
        let Some(h) = room.hear(f.try_into().unwrap(), far.is_some() && quiet_for < 40) else { continue };
        last = h;
        if trace {
            lines += &format!("    {t:5.1}  {h:?}\n");
        }
        let Some(what) = h.suspect().filter(|_| t >= next) else { continue };
        suspected.get_or_insert(t);
        let began = std::time::Instant::now();
        let mut trial = Trial::new(&settings).expect("voice isolation");
        let o = trial.go_over(&room.past(&h, what), |_| {});
        asked.push(format!(
            "{t:.1}s {what:?}: rest {} sounds {:.2} talk {:.2} you {:.0} [{:.0} {:.0} {:.0}] starts {:.1} turns {} -> there {:.2} gone {:.2} voices {} in {} ms",
            h.rest,
            h.sounds,
            h.talk,
            h.you.unwrap_or(-99.0),
            h.low,
            h.mid,
            h.high,
            h.starts,
            h.turns,
            o.there,
            o.gone,
            o.voices as u8,
            began.elapsed().as_millis()
        ));
        if let Some(kind) = o.told(&h, what) {
            told = Some((t, kind));
            break;
        }
        // (Not again at once.)
        next = t + 15.0 * asked.len() as f32;
        if asked.len() == 4 {
            break;
        }
    }
    if trace {
        lines += &format!("    all of it in {} ms\n", start.elapsed().as_millis());
    }
    let said = match told {
        Some((t, k)) => format!("TOLD\t{t:.1}\t{k:?}"),
        None => "quiet\t-\t-".to_string(),
    };
    format!("{}\t{said}\t{}\t{}\t{last:?}\n{lines}", w[0], suspected.map_or("-".into(), |t| format!("{t:.1}")), asked.join(" | "))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let all = std::fs::read_to_string(&args[1]).unwrap();
    let scenes: Vec<&str> = all.lines().filter(|l| !l.trim().is_empty()).collect();
    let threads = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(16usize);
    let trace = std::env::var_os("TRACE").is_some();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(l) = scenes.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    print!("{}", one(l, trace));
                }
            });
        }
    });
}
