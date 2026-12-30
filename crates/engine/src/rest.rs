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
//!
//! On Linux what a program's let go of is its C library's to give back, and that keeps more than it
//! should of what's as big as a slot's pictures: `big_ones_alone` sees to those. (But for those that come and go sixty times a second:
//! `Pictures`.)

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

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
    /// Something big was let go of when this was last looked at.
    asked: bool,
}

impl Rest {
    fn new(now: Instant) -> Rest {
        Rest { opened: now, settled: 0, next: now + OPENED[1] + EVERY, in_call: false, asked: false }
    }

    /// Whether it's time. (`soon`: something big's just been let go of. It has really gone the next time this is looked at.)
    fn due(&mut self, in_call: bool, soon: bool, now: Instant) -> bool {
        let asked = std::mem::replace(&mut self.asked, soon);
        if in_call {
            self.in_call = true;
            return false;
        }
        if std::mem::take(&mut self.in_call) {
            self.next = now + AFTER_A_CALL;
            // (Whatever the opening left is part of that, and whatever was let go of in it.)
            self.settled = OPENED.len();
            return false;
        }
        if asked {
            self.next = now + EVERY;
            return true;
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
static SOON: AtomicBool = AtomicBool::new(false);

/// Does it from now on. (`in_call`: whether we're in one, or joining one.)
pub fn start(in_call: impl Fn() -> bool + Send + 'static) {
    ON.store(true, Ordering::Relaxed);
    let _ = std::thread::Builder::new().name("pyr-rest".into()).spawn(move || {
        let mut rest = Rest::new(Instant::now());
        loop {
            std::thread::sleep(Duration::from_secs(4));
            if rest.due(in_call(), SOON.swap(false, Ordering::Relaxed), Instant::now()) {
                hand_back();
            }
        }
    });
}

/// Something big's been let go of (a slot with its pictures: 85 MB more of the PC's memory was Pyr's for up to five minutes after one was left): it's handed back in a moment, or once the call's over.
pub fn soon() {
    SOON.store(true, Ordering::Relaxed);
}

/// On Linux: whatever's 4 MB and more has memory of its own, which is the system's again the moment it's let go of. To be called before anything else is done, once.
///
/// (Dec 29) The C library begins that way (from 128 KB up), and then learns: once a block that big has been let go of, others up to its size, 32 MB at the most, come
/// out of the stores its threads have. `malloc_trim` gives back what's empty in the middle of those, and never the end of any but the first thread's. So of six slots'
/// pictures, 1 to 42 MB each, Pyr still had 1,076 MB a minute and a half after the last was left, where it had 286 before them; and with this 266, of 209 (in a window
/// drawn by the processor, whose pictures are Pyr's own memory). Told anything about it, the C library stops learning. From smaller blocks up it was no less
/// to speak of (264 from 1 MB, 220 from 128 KB), at three and four times as many pages asked of the system.
pub fn big_ones_alone() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // (Whoever's set it up themselves has it their way.)
        let theirs = ["MALLOC_MMAP_THRESHOLD_", "MALLOC_TRIM_THRESHOLD_"].iter().any(|v| std::env::var_os(v).is_some()) || std::env::var("GLIBC_TUNABLES").is_ok_and(|t| t.contains("glibc.malloc."));
        if !theirs {
            MINE.store(true, Ordering::Relaxed);
            stores(ALONE);
        }
    }
}

/// From how big up a block has memory of its own, and how much may lie empty at a store's end: with those alone, and while pictures go out (as big as the C library
/// lets the first be).
#[cfg_attr(not(all(target_os = "linux", target_env = "gnu")), allow(dead_code))]
const ALONE: [i32; 2] = [4 << 20, 2 << 20];
#[cfg_attr(not(all(target_os = "linux", target_env = "gnu")), allow(dead_code))]
const GOING_OUT: [i32; 2] = [32 << 20, 128 << 20];
/// Whether that's for Pyr to say (`big_ones_alone`).
static MINE: AtomicBool = AtomicBool::new(false);

fn stores([_alone, _end]: [i32; 2]) {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    if MINE.load(Ordering::Relaxed) {
        unsafe {
            libc::mallopt(libc::M_MMAP_THRESHOLD, _alone);
            libc::mallopt(libc::M_TRIM_THRESHOLD, _end);
        }
    }
}

/// Held for as long as a screen or camera of mine is captured.
///
/// On Linux each of its pictures is as big as what has memory of its own (8 MB at 1080p): asked of the system and handed back sixty times a second, page by page. That
/// was 2.6 to 3.1 ms of the processor a picture, where it's .75 to .9 with the last one's there to be used again: 12% of a core, beside a call. So they come out of the
/// stores till it's over, as they did before 0.18.1, and what's left in those goes back then.
pub struct Pictures(());

/// How many of those there are.
static HELD: Mutex<u32> = Mutex::new(0);

impl Pictures {
    pub fn go_out() -> Pictures {
        let mut n = HELD.lock();
        *n += 1;
        if *n == 1 {
            stores(GOING_OUT);
        }
        Pictures(())
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        let mut n = HELD.lock();
        *n -= 1;
        if *n == 0 {
            stores(ALONE);
            soon();
        }
    }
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
        times_and(secs, calls, &[])
    }

    /// And with something big let go of at these.
    fn times_and(secs: u64, calls: &[(u64, u64)], gone: &[u64]) -> Vec<u64> {
        let t0 = Instant::now();
        let mut r = Rest::new(t0);
        (0..=secs / 4).map(|k| k * 4).filter(|s| r.due(calls.iter().any(|(a, b)| (*a..*b).contains(s)), gone.contains(s), t0 + Duration::from_secs(*s))).collect()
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

    /// (Dec 29) A slot that's been left, with its pictures, is off Pyr's hands a moment later and not in five minutes. In a call it waits for its end, as everything does.
    #[test]
    fn something_big_thats_gone_is_handed_back_in_a_moment() {
        assert_eq!(times_and(1000, &[], &[400]), [8, 32, 332, 404, 704]);
        assert_eq!(times_and(1000, &[], &[20, 600, 604]), [8, 24, 32, 324, 604, 608, 908]);
        assert_eq!(times_and(1300, &[(396, 900)], &[500, 896]), [8, 32, 332, 908, 1208]);
    }

    /// (Dec 29, on Linux) What's as big as a slot's picture has memory of its own, however many as big have been let go of before it, on whatever thread; and so it's
    /// gone with it. (Such a block begins 16 bytes into a page; one out of a thread's store nearly never does, and never all of these.)
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    #[test]
    fn whats_big_has_memory_of_its_own() {
        big_ones_alone();
        let sizes = [5usize, 9, 17, 30, 31].map(|mb| mb << 20);
        let alone = move || {
            sizes.iter().chain(&sizes).all(|n| {
                let block = vec![1u8; *n];
                block.as_ptr() as usize % 4096 == 16
            })
        };
        assert!(alone());
        assert!(std::thread::spawn(alone).join().unwrap());

        // While a share's pictures go out they're made in the last one's memory, whichever thread takes them: next to nothing's asked of the system for them. Then it's
        // as it was. (In the one test: it's for the whole program.)
        let pages = |held: bool| {
            let faults = || unsafe {
                let mut u: libc::rusage = std::mem::zeroed();
                assert_eq!(libc::getrusage(libc::RUSAGE_THREAD, &mut u), 0);
                u.ru_minflt
            };
            std::thread::spawn(move || {
                let _held = held.then(Pictures::go_out);
                let picture = |i: u8| std::hint::black_box(vec![i.max(1); 1920 * 1080 * 4])[7];
                (0..5).for_each(|i| drop(picture(i)));
                let before = faults();
                (0..50).for_each(|i| drop(picture(i)));
                (faults() - before) as f64 / 50.0
            })
            .join()
            .unwrap()
        };
        let (new, kept) = (pages(false), pages(true));
        assert!(new > 100.0 && kept < 20.0, "{new} pages a picture as they were, {kept} while they go out");
        assert!(pages(false) > 100.0 && alone(), "it isn't as it was");
    }

    #[test]
    fn handing_it_back_loses_nothing() {
        let kept: Vec<u64> = (0..2_000_000).collect();
        hand_back();
        assert!(kept.iter().enumerate().all(|(i, v)| i as u64 == *v));
    }
}
