//! Films in a conversation (0.16.25), tried on files on the disk: nothing's shown, and nothing's heard.
//!
//!   film_trial info FILE...            what's in each
//!   film_trial decode FILE [OUT]       every picture decoded as fast as it goes (OUT: its pictures' bytes)
//!   film_trial peek FILE OUT.ppm       its card's picture
//!   film_trial play FILE [SECS] [FROM] played at its own pace into speakers that only listen: how well the
//!                                      flash and the beep of the test films line up, and what came late

use std::io::Write as _;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pyr_engine::clip::trial::{Decoder, Listening, colors};
use pyr_engine::clip::{Bytes, Disk, Player, State, mp4, peek};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let open = |p: &str| Disk::open(std::path::Path::new(p)).expect("the file opens");
    match a.first().map(String::as_str) {
        Some("info") => {
            for f in &a[1..] {
                let t = Instant::now();
                let name = std::path::Path::new(f).file_name().unwrap_or_default().to_string_lossy().into_owned();
                match mp4::read(&open(f)) {
                    Ok(film) => {
                        println!("{name}: {:.2} s, read in {:.1} ms", film.length as f64 / 1e6, t.elapsed().as_secs_f64() * 1000.0);
                        if let Some(p) = &film.picture {
                            println!("  {} {}x{} shown {:?}, {} pictures ({} whole), {:?}, first at {} us", p.codec.name(), p.size.0, p.size.1, film.shape(), p.pieces.len(), p.pieces.iter().filter(|x| x.key).count(), colors(p), p.pieces.iter().map(|x| x.when).min().unwrap_or(0));
                        }
                        if let Some(s) = &film.sound {
                            println!("  {} {} Hz {} ch, {} pieces, first at {} us, setup {:02x?}", s.codec.name(), s.rate, s.channels, s.pieces.len(), s.pieces.first().map_or(0, |x| x.when), s.setup);
                        }
                    }
                    Err(e) => println!("{name}: {e:?}: {}", e.words()),
                }
            }
        }
        Some("decode") => {
            let src = open(&a[1]);
            let film = mp4::read(&src).expect("a film");
            let track = film.picture.expect("a picture");
            let mut out = a.get(2).map(|p| std::io::BufWriter::new(std::fs::File::create(p).unwrap()));
            let t = Instant::now();
            let mut d = Decoder::new(&track, std::env::var_os("ONE").is_some()).unwrap_or_else(|e| panic!("{e:?}"));
            println!("{} (started in {:.0} ms)", d.name(), t.elapsed().as_secs_f64() * 1000.0);
            let (mut n, mut last, mut order, mut worst) = (0u32, i64::MIN, 0u32, Duration::ZERO);
            let t = Instant::now();
            let mut take = |d: &mut Decoder| {
                while let Some(p) = d.take() {
                    n += 1;
                    order += u32::from(p.when <= last);
                    last = p.when;
                    if let Some(o) = &mut out {
                        o.write_all(&p.i420).unwrap();
                    }
                    d.reuse(p.i420);
                }
            };
            for p in &track.pieces {
                let b = src.read(p.at, p.len as usize).unwrap();
                let one = Instant::now();
                d.push(&b, p.when, p.key, i64::MIN).unwrap_or_else(|e| panic!("{e}"));
                take(&mut d);
                worst = worst.max(one.elapsed());
            }
            d.finish(i64::MIN);
            take(&mut d);
            let s = t.elapsed().as_secs_f64();
            println!("{n} pictures of {} in {s:.2} s: {:.0} a second, the slowest {:.1} ms; {order} out of order", track.pieces.len(), f64::from(n) / s, worst.as_secs_f64() * 1000.0);
        }
        Some("peek") => {
            let t = Instant::now();
            let p = peek(&open(&a[1]), 800).unwrap_or_else(|e| panic!("{e:?}: {}", e.words()));
            println!("{}x{} in {:.0} ms", p.first.width, p.first.height, t.elapsed().as_secs_f64() * 1000.0);
            if let Some(out) = a.get(2) {
                let mut f = std::io::BufWriter::new(std::fs::File::create(out).unwrap());
                write!(f, "P6\n{} {}\n255\n", p.first.width, p.first.height).unwrap();
                for c in p.first.rgba().chunks_exact(4) {
                    f.write_all(&c[..3]).unwrap();
                }
            }
        }
        Some("play") => play(open(&a[1]), a.get(2).and_then(|s| s.parse().ok()).unwrap_or(10.0), a.get(3).and_then(|s| s.parse().ok()).unwrap_or(0.0)),
        _ => eprintln!("film_trial info|decode|peek|play FILE"),
    }
}

/// Played into speakers that only listen: the test films flash white in the top left corner and beep at the
/// start of every second.
fn play(src: Disk, secs: f64, from: f64) {
    let film = Arc::new(mp4::read(&src).expect("a film"));
    println!("{:.2} s, {:?}", film.length as f64 / 1e6, film.shape());
    let flashes: Arc<Mutex<Vec<(Instant, i64)>>> = Default::default();
    let times: Arc<Mutex<Vec<(Instant, i64)>>> = Default::default();
    let beeps: Arc<Mutex<Vec<Instant>>> = Default::default();
    let (f, t, b) = (flashes.clone(), times.clone(), beeps.clone());
    let mut lit = false;
    let speakers = move || {
        let b = b.clone();
        let mut quiet = 0u32;
        Some(Listening::new(move |x: &[f32], at| {
            // (A beep's 0.7 loud: the hum under it's 0.04.)
            match x.iter().position(|v| v.abs() > 0.2) {
                Some(i) => {
                    if quiet > 10 {
                        b.lock().unwrap().push(at + Duration::from_micros(i as u64 / 2 * 1000 / 48));
                    }
                    quiet = 0;
                }
                None => quiet += 1,
            }
        }))
    };
    let start = Instant::now();
    let p = Player::start(
        film.clone(),
        Arc::new(src),
        (from * 1e6) as i64,
        1.0,
        move |p, _| {
            let now = Instant::now();
            // (The middle of the white corner.)
            let white = p.i420[(p.height as usize / 8) * p.width as usize + p.width as usize / 8] > 220;
            if white && !lit {
                f.lock().unwrap().push((now, p.when));
            }
            lit = white;
            t.lock().unwrap().push((now, p.when));
            Some(p.i420)
        },
        || {},
        speakers,
    );
    let mut said = State::Starting;
    let mut up = None;
    while start.elapsed().as_secs_f64() < secs {
        let s = p.seen();
        if s.state != said {
            println!("{:6.0} ms: {:?} at {:.3} s ({})", start.elapsed().as_secs_f64() * 1000.0, s.state, s.at as f64 / 1e6, s.decoder);
            if up.is_none() {
                up = Some(start.elapsed());
            }
            said = s.state.clone();
        }
        if matches!(s.state, State::Over | State::Failed(_)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let s = p.seen();
    drop(p);
    let times = times.lock().unwrap();
    let mut gaps: Vec<f64> = times.windows(2).map(|w| (w[1].0 - w[0].0).as_secs_f64() * 1000.0).collect();
    gaps.sort_by(f64::total_cmp);
    let at = |q: f64| gaps.get(((gaps.len() as f64 - 1.0) * q) as usize).copied().unwrap_or(0.0);
    println!("{} pictures shown, {} late; between two: {:.1} ms usually, 1 in 100 over {:.1}, at most {:.1}; no sound: {:?}", times.len(), s.late, at(0.5), at(0.99), at(1.0), s.silent);
    let (flashes, beeps) = (flashes.lock().unwrap(), beeps.lock().unwrap());
    let off: Vec<f64> = flashes
        .iter()
        .filter_map(|(t, _)| beeps.iter().map(|b| if b > t { (*b - *t).as_secs_f64() } else { -(*t - *b).as_secs_f64() } * 1000.0).min_by(|a, b| a.abs().total_cmp(&b.abs())))
        .collect();
    println!("{} flashes, {} beeps; the beep comes after the flash by {} ms", flashes.len(), beeps.len(), off.iter().map(|o| format!("{o:.0}")).collect::<Vec<_>>().join(" "));
}
