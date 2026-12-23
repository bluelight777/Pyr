//! Memory Pyr has and isn't using, handed back (0.16.24).
//!
//! Opening Pyr takes a good deal that's never looked at again: the graphics driver's own start, shaders
//! compiled, fonts and pictures read. Windows leaves it all in the PC's memory till something else needs
//! the room, and that's most of what Task Manager shows for Pyr: on Blue's PC, 97 MB in a call in a busy
//! server, of which it uses 14; watching a 1080p share at 60 a second, 47. So now and then Pyr tells
//! Windows it can have what isn't in use. Whatever Pyr does still want is back the moment it's touched, a
//! page at a time (a millionth of a second each).
//!
//! Never in a call: the pages a voice goes through would be among them, and the voice call is to be
//! left as it is. It's done as one's being joined, before there's any sound, and once it's over.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How long after Pyr opens: its window's up and has settled.
const OPENED: [Duration; 2] = [Duration::from_secs(8), Duration::from_secs(30)];
/// How long after a call.
const AFTER_A_CALL: Duration = Duration::from_secs(8);
/// And how often, out of a call.
const EVERY: Duration = Duration::from_secs(300);

/// When it's done.
struct Rest {
    opened: Instant,
    /// How many of `OPENED` are done.
    settled: usize,
    /// The next time after those.
    next: Instant,
    in_call: bool,
}

impl Rest {
    fn new(now: Instant) -> Rest {
        Rest { opened: now, settled: 0, next: now + OPENED[1] + EVERY, in_call: false }
    }

    /// Whether it's time.
    fn due(&mut self, in_call: bool, now: Instant) -> bool {
        if in_call {
            self.in_call = true;
            return false;
        }
        if std::mem::take(&mut self.in_call) {
            self.next = now + AFTER_A_CALL;
            // (Whatever the opening left is part of that.)
            self.settled = OPENED.len();
        }
        if let Some(after) = OPENED.get(self.settled) {
            if now.duration_since(self.opened) < *after {
                return false;
            }
            self.settled += 1;
            return true;
        }
        if now < self.next {
            return false;
        }
        self.next = now + EVERY;
        true
    }
}

/// Only once Pyr's up (its tests, and the programs that are an engine alone, keep what they have).
static ON: AtomicBool = AtomicBool::new(false);

/// Does it from now on. (`in_call`: whether we're in one, or joining one.)
pub fn start(in_call: impl Fn() -> bool + Send + 'static) {
    ON.store(true, Ordering::Relaxed);
    let _ = std::thread::Builder::new().name("pyr-rest".into()).spawn(move || {
        let mut rest = Rest::new(Instant::now());
        loop {
            std::thread::sleep(Duration::from_secs(4));
            if rest.due(in_call(), Instant::now()) {
                hand_back();
            }
        }
    });
}

/// A call's about to be joined: now, while there's no sound yet.
pub(crate) fn before_a_call() {
    if ON.load(Ordering::Relaxed) {
        let _ = std::thread::Builder::new().name("pyr-rest".into()).spawn(hand_back);
    }
}

fn hand_back() {
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        // (This, with both at their most, is how Windows is told so.)
        if let Err(e) = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) } {
            tracing::debug!("Windows won't take back what isn't in use: {e}");
        }
    }
    // Linux only has what a program's been using in its memory; what's been let go of since is the C
    // library's to give back.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// When it's done in `secs` seconds, looked at every four, in calls from and to these.
    fn times(secs: u64, calls: &[(u64, u64)]) -> Vec<u64> {
        let t0 = Instant::now();
        let mut r = Rest::new(t0);
        (0..=secs / 4).map(|k| k * 4).filter(|s| r.due(calls.iter().any(|(a, b)| (*a..*b).contains(s)), t0 + Duration::from_secs(*s))).collect()
    }

    #[test]
    fn whats_not_in_use_is_handed_back_and_never_in_a_call() {
        // Opened: once it's up, once it's settled, and every five minutes or so.
        assert_eq!(times(1000, &[]), [8, 32, 332, 632, 932]);
        // In a call from the start, for an hour: only once it's over, and on from there.
        assert_eq!(times(4000, &[(0, 3600)]), [3608, 3908]);
        // In and out of calls: never in one.
        let calls = [(12, 100), (112, 900), (904, 1500)];
        let when = times(2000, &calls);
        assert!(when.iter().all(|s| !calls.iter().any(|(a, b)| (a..b).contains(&s))), "{when:?}");
        assert_eq!(when, [8, 108, 1508, 1808]);
    }

    #[test]
    fn handing_it_back_loses_nothing() {
        let kept: Vec<u64> = (0..2_000_000).collect();
        hand_back();
        assert!(kept.iter().enumerate().all(|(i, v)| i as u64 == *v));
    }
}
