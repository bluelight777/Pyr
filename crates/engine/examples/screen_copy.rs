//! The two ways to capture a screen side by side (Windows, 0.16.24, see video/dupl.rs), on a real
//! monitor. Numbers only: nothing it sees is shown, kept or sent.
//!
//!   screen_copy [seconds] [rounds]
//!
//! For each monitor: how many pictures each way gives in a second, how long each takes to start, and how
//! alike the two ways' pictures of one moment are, the pointer and all.

#[cfg(not(windows))]
fn main() {
    println!("only on Windows");
}

#[cfg(windows)]
fn main() {
    use pyr_engine::video::capture::{self, Captured, FrameSlot, SourceKind};
    use pyr_engine::video::hw;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    let a: Vec<u64> = std::env::args().skip(1).filter_map(|n| n.parse().ok()).collect();
    let (secs, rounds) = (a.first().copied().unwrap_or(3), a.get(1).copied().unwrap_or(40));
    for s in capture::list_screens().into_iter().filter(|s| s.kind == SourceKind::Monitor && s.id.starts_with("mon:")) {
        println!("a monitor of {} by {}", s.width, s.height);
        let mut both = Vec::new();
        for copy in [false, true] {
            let slot = Arc::new(FrameSlot::default().unframed());
            slot.keep_on_card(true);
            capture::copy_screens(copy);
            let start = Instant::now();
            match capture::start_screen(&s.id, 60, slot.clone()) {
                Ok(c) => {
                    let first = slot.take_captured_wait(Duration::from_secs(2)).is_some();
                    let copied = c.monitor().is_some_and(|m| m.1);
                    println!("  {}: first picture {} after {:.0} ms", if copied { "the screen's copy" } else { "Windows' capture" }, if first { "there" } else { "NOT there" }, start.elapsed().as_secs_f64() * 1000.0);
                    if copied != copy {
                        println!("  (it isn't the way asked for)");
                    }
                    both.push((c, slot));
                }
                Err(e) => println!("  {}: {e:#}", if copy { "the screen's copy" } else { "Windows' capture" }),
            }
        }
        capture::copy_screens(false);
        if both.len() != 2 {
            continue;
        }
        let from: Vec<u64> = both.iter().map(|b| b.1.arrived()).collect();
        std::thread::sleep(Duration::from_secs(secs));
        let each: Vec<f64> = both.iter().zip(&from).map(|(b, f)| (b.1.arrived() - f) as f64 / secs as f64).collect();
        println!("  pictures a second: Windows' capture {:.1}, the screen's copy {:.1}", each[0], each[1]);
        // The newest of each, over and over: on a screen that's moving, some of the pairs are of the very
        // same moment.
        let mut cards = [hw::Card::default(), hw::Card::default()];
        let (mut best, mut tried) = (None::<(f64, u8, u64)>, 0);
        for _ in 0..rounds {
            std::thread::sleep(Duration::from_millis(23));
            let newest = |i: usize| match both[i].1.take_captured_wait(Duration::from_millis(500)) {
                Some(Captured::Card(f)) => Some(f),
                _ => None,
            };
            let (Some(x), Some(y)) = (newest(0), newest(1)) else { continue };
            let (Ok(x), Ok(y)) = (cards[0].read_back(&x), cards[1].read_back(&y)) else { continue };
            tried += 1;
            if (x.width, x.height) != (y.width, y.height) {
                println!("  they aren't the same size: {} by {}, {} by {}", x.width, x.height, y.width, y.height);
                break;
            }
            let (mut off, mut most) = (0u64, 0u8);
            for (p, q) in x.data.chunks_exact(4).zip(y.data.chunks_exact(4)) {
                let d = (0..3).map(|k| p[k].abs_diff(q[k])).max().unwrap();
                off += (d > 2) as u64;
                most = most.max(d);
            }
            let alike = 100.0 - off as f64 * 100.0 / (x.width * x.height) as f64;
            if best.is_none_or(|b| alike > b.0) {
                best = Some((alike, most, off));
            }
        }
        match best {
            Some((alike, most, off)) => println!("  the most alike of {tried} pairs: {alike:.3}% the same ({off} pixels off, by {most} at the most)"),
            None => println!("  no two pictures to compare"),
        }
    }
}
