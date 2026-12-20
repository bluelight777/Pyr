//! The hang recorder on Linux. There's no "is this window answering" to ask the desktop, so it
//! goes by frames: when none has been drawn for a while it asks for one, and if none comes
//! while the window's thread is busy or stuck somewhere, that's the window not responding. A
//! window that draws nothing because the desktop isn't asking it to (hidden, on another
//! workspace, the screen locked) has its thread waiting for events, and isn't one.
//!
//! And a line a minute, always: that Pyr is alive, what it's showing and what it's using. Pyr
//! ended on Prog's laptop (Nov 25, 2026) with no crash, no core dump and nothing in the log
//! for its last nine minutes; with this line the log says to the minute when it stopped, and
//! whether memory or a thread was climbing before it did.
//!
//! Everything is read from /proc. Nothing here takes a lock the window might be stuck on.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use pyr_engine::Engine;

/// No frame for this long after one was asked for, with the window's thread not waiting for
/// events, counts as not responding (the same 4 seconds as on Windows).
const ANSWER_WITHIN: Duration = Duration::from_secs(4);

/// Start watching (call once the window is up). `repaint` asks the window for a frame.
pub fn start(engine: Arc<Engine>, repaint: Arc<dyn Fn() + Send + Sync>) {
    // (Once: when the window is opened again, the same watch carries on.)
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    // Asking for a frame takes the window's own lock for a moment: on a thread of its own,
    // so a window stuck holding it stops this thread and not the one that writes the log.
    let _ = std::thread::Builder::new().name("pyr-watchdog-ask".into()).spawn(move || {
        let mut seen = super::FRAMES.load(Ordering::Relaxed);
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let now = super::FRAMES.load(Ordering::Relaxed);
            if now == seen && !super::QUITTING.load(Ordering::SeqCst) {
                repaint();
            }
            seen = now;
        }
    });
    let _ = std::thread::Builder::new().name("pyr-watchdog".into()).spawn(move || {
        // (Asked without waiting: Pyr's locks, for the line about a window that's stuck.)
        let locks = move || {
            let sh = &engine.shared;
            format!(
                "shared state {}, call {}",
                if sh.state.is_locked_exclusive() { "being written" } else if sh.state.is_locked() { "being read" } else { "free" },
                if sh.call.is_locked() { "busy" } else { "free" }
            )
        };
        run(&locks, Pace { look: Duration::from_secs(2), answer_within: ANSWER_WITHIN, alive: Duration::from_secs(60), looks: None })
    });
}

/// How often the watch looks, how long a frame may take, how often it says Pyr is alive, and
/// (tests) after how many looks it stops.
struct Pace {
    look: Duration,
    answer_within: Duration,
    alive: Duration,
    looks: Option<u32>,
}

/// CPU time used so far: by the PC (ticks, busy and all), and by each of Pyr's threads
/// (nanoseconds).
#[derive(Clone)]
struct Sample {
    at: Instant,
    pc_busy: u64,
    pc_total: u64,
    threads: HashMap<u32, u64>,
}

/// The "cpu" line of /proc/stat: (busy, total) ticks. Idle and waiting on the disk aren't busy.
fn pc_cpu(stat: &str) -> (u64, u64) {
    let Some(line) = stat.lines().find(|l| l.starts_with("cpu ")) else { return (0, 0) };
    let n: Vec<u64> = line.split_whitespace().skip(1).take(8).filter_map(|x| x.parse().ok()).collect();
    if n.len() < 5 {
        return (0, 0);
    }
    let total: u64 = n.iter().sum();
    (total.saturating_sub(n[3] + n[4]), total)
}

fn sample() -> Sample {
    let at = Instant::now();
    let (pc_busy, pc_total) = pc_cpu(&std::fs::read_to_string("/proc/stat").unwrap_or_default());
    let mut threads = HashMap::new();
    if let Ok(dir) = std::fs::read_dir("/proc/self/task") {
        for entry in dir.flatten() {
            let Some(id) = entry.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
            // (schedstat: time on a CPU in nanoseconds, time waiting for one, and how many turns.)
            let on_cpu = std::fs::read_to_string(entry.path().join("schedstat"))
                .ok()
                .and_then(|s| s.split_whitespace().next().and_then(|x| x.parse::<u64>().ok()));
            if let Some(ns) = on_cpu {
                threads.insert(id, ns);
            }
        }
    }
    Sample { at, pc_busy, pc_total, threads }
}

fn thread_name(id: u32) -> String {
    let name = std::fs::read_to_string(format!("/proc/self/task/{id}/comm")).unwrap_or_default();
    let name = name.trim();
    if name.is_empty() { format!("thread {id}") } else { name.to_string() }
}

/// A "Name:   123 kB" line of /proc/self/status or /proc/meminfo, in MB.
fn mb(text: &str, name: &str) -> Option<u64> {
    let rest = text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))?;
    rest.split_whitespace().next()?.parse::<u64>().ok().map(|kb| kb >> 10)
}

/// The PC's memory from /proc/meminfo: (percent in use, MB free for programs).
fn pc_memory_of(meminfo: &str) -> Option<(u32, u64)> {
    let (total, free) = (mb(meminfo, "MemTotal")?, mb(meminfo, "MemAvailable")?);
    (total > 0).then(|| ((100 * total.saturating_sub(free) / total) as u32, free))
}

/// The PC's memory: (percent in use, MB free for programs).
pub fn pc_memory() -> Option<(u32, u64)> {
    pc_memory_of(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// What a thread is doing, from its /proc stat and syscall files: its state's letter (R
/// running, S sleeping, D waiting on the disk) and the system call it's in, if any.
fn doing(stat: &str, syscall: &str) -> (char, Option<u64>) {
    // (The state follows the name, which is in brackets and may hold spaces and brackets.)
    let state = stat.rfind(')').and_then(|i| stat[i + 1..].split_whitespace().next()).and_then(|s| s.chars().next()).unwrap_or('?');
    (state, syscall.split_whitespace().next().and_then(|n| n.parse::<u64>().ok()))
}

/// The system calls a window's thread waits for events in (winit: epoll, by one name or
/// another). Any other wait is for something particular: a lock, the graphics driver, a file.
fn waits_for_events(call: Option<u64>) -> bool {
    #[cfg(target_arch = "x86_64")]
    return matches!(call, Some(232 | 281 | 441));
    #[cfg(target_arch = "aarch64")]
    return matches!(call, Some(22 | 441));
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    return call.is_some();
}

fn call_name(call: u64) -> String {
    #[cfg(target_arch = "x86_64")]
    let name = match call {
        0 => "read",
        1 => "write",
        7 => "poll",
        16 => "ioctl (the graphics driver, usually)",
        23 | 270 => "select",
        35 | 230 => "sleep",
        46 => "sendmsg",
        47 => "recvmsg",
        61 | 247 => "waiting for a program it started",
        202 | 449 | 454 | 455 => "futex (waiting for a lock or another thread)",
        232 | 281 | 441 => "epoll (waiting for events)",
        271 => "ppoll",
        _ => "",
    };
    #[cfg(not(target_arch = "x86_64"))]
    let name = if waits_for_events(Some(call)) { "epoll (waiting for events)" } else { "" };
    if name.is_empty() { format!("system call {call}") } else { name.to_string() }
}

/// "sleeping in epoll (waiting for events)": the window's thread now, and whether that's it
/// waiting for events (nothing to draw, nothing asked of it).
fn window_thread() -> (String, bool) {
    // (The window's thread is the one Pyr started on: its number is the process's.)
    let me = std::process::id();
    let stat = std::fs::read_to_string(format!("/proc/self/task/{me}/stat")).unwrap_or_default();
    let syscall = std::fs::read_to_string(format!("/proc/self/task/{me}/syscall")).unwrap_or_default();
    let (state, call) = doing(&stat, &syscall);
    (describe_doing(state, call), state != 'R' && waits_for_events(call))
}

fn describe_doing(state: char, call: Option<u64>) -> String {
    let state = match state {
        'R' => "running",
        'S' => "sleeping",
        'D' => "waiting on the disk",
        'T' | 't' => "stopped",
        _ => "in an unknown state",
    };
    match call {
        Some(c) => format!("{state} in {}", call_name(c)),
        None => state.to_string(),
    }
}

/// One line about CPU and memory between two samples, with Pyr's busiest threads.
fn describe(a: &Sample, b: &Sample) -> String {
    let wall = b.at.duration_since(a.at).as_secs_f64().max(0.001) * 1e9;
    let pc = if b.pc_total > a.pc_total { 100.0 * b.pc_busy.saturating_sub(a.pc_busy) as f64 / (b.pc_total - a.pc_total) as f64 } else { 0.0 };
    let mut busy: Vec<(u32, f64)> = b.threads.iter().map(|(id, t)| (*id, 100.0 * t.saturating_sub(*a.threads.get(id).unwrap_or(t)) as f64 / wall)).collect();
    busy.sort_by(|x, y| y.1.total_cmp(&x.1));
    let pyr: f64 = busy.iter().map(|x| x.1).sum();
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let (rss, own, swapped) = (mb(&status, "VmRSS").unwrap_or(0), mb(&status, "RssAnon").unwrap_or(0), mb(&status, "VmSwap").unwrap_or(0));
    let (load, free) = pc_memory().unwrap_or((0, 0));
    let ui = busy.iter().find(|(id, _)| *id == std::process::id()).map(|x| x.1).unwrap_or(0.0);
    let top: Vec<String> = busy.iter().filter(|(_, p)| *p >= 1.0).take(6).map(|(id, p)| format!("{} {p:.0}%", thread_name(*id))).collect();
    format!(
        "Pyr used {pyr:.0}% of a CPU core (the PC {pc:.0}% of all), {rss} MB of memory ({own} MB its own, {swapped} MB swapped out), {} threads; the PC's memory {load}% in use, {free} MB free; the window's thread {ui:.0}%; busiest: {}",
        b.threads.len(),
        if top.is_empty() { "none".to_string() } else { top.join(", ") }
    )
}

/// "2 h 10 min", "47 s".
fn lasted(d: Duration) -> String {
    let s = d.as_secs();
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min", s / 60),
        _ => format!("{} h {} min", s / 3600, s % 3600 / 60),
    }
}

fn run(locks: &dyn Fn() -> String, pace: Pace) {
    let mut looked = 0u32;
    let started = Instant::now();
    let mut prev = sample();
    let mut beat = prev.clone();
    let mut hung_since: Option<Instant> = None;
    let mut last_report = Instant::now();
    let mut frames = (super::FRAMES.load(Ordering::Relaxed), Instant::now());
    let mut beat_frames = frames;
    // When a frame was last drawn, and for how many looks in a row the window has been stuck.
    let mut last_frame = Instant::now();
    let mut stuck_looks = 0u32;
    loop {
        if pace.looks.is_some_and(|n| looked >= n) {
            return;
        }
        looked += 1;
        std::thread::sleep(pace.look);
        // (Quitting, or the window being opened again: not watched meanwhile.)
        if super::QUITTING.load(Ordering::SeqCst) || super::REOPENING.load(Ordering::SeqCst) {
            (hung_since, stuck_looks, last_frame) = (None, 0, Instant::now());
            continue;
        }
        let now = sample();
        let (drawing, count) = super::showing(frames.0, frames.1);
        if count != frames.0 {
            last_frame = Instant::now();
        }
        let (thread, resting) = window_thread();
        let step = super::STEP.try_lock().map(|g| *g).unwrap_or("");
        // Stuck: no frame though one was asked for (pyr-watchdog-ask, every 2 seconds without
        // one), and the window's thread isn't just waiting for events. (A file dialog is
        // someone choosing a file.) Twice in a row, so a thread caught between two waits
        // isn't taken for a stuck one.
        let stuck = last_frame.elapsed() >= pace.answer_within && !resting && step != "in a file dialog";
        stuck_looks = if stuck { stuck_looks + 1 } else { 0 };
        match (stuck_looks >= 2, hung_since) {
            (true, None) => {
                hung_since = Some(last_frame);
                last_report = Instant::now();
                tracing::warn!(
                    "Pyr's window stopped responding (it was {step}; its thread is {thread}; {}; {drawing}; no frame for {} s). {}",
                    locks(),
                    last_frame.elapsed().as_secs(),
                    describe(&prev, &now)
                );
            }
            (true, Some(_)) if last_report.elapsed() >= Duration::from_secs(20) => {
                last_report = Instant::now();
                tracing::warn!("still not responding (it was {step}; its thread is {thread}): {}", describe(&prev, &now));
            }
            (false, Some(t)) if !stuck => {
                tracing::info!("Pyr's window responds again after {} s", t.elapsed().as_secs());
                hung_since = None;
            }
            _ => {}
        }
        // A line a minute, always: the last one before a log that just stops says when Pyr
        // ended and what it was doing and using then.
        if beat.at.elapsed() >= pace.alive {
            let (drawn, beat_count) = super::showing(beat_frames.0, beat_frames.1);
            tracing::info!("alive for {}: {drawn}; its thread is {thread}; {}", lasted(started.elapsed()), describe(&beat, &now));
            beat = now.clone();
            beat_frames = (beat_count, Instant::now());
        }
        frames = (count, Instant::now());
        prev = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pcs_cpu_counts_idle_and_disk_waits_as_not_busy() {
        // user nice system idle iowait irq softirq steal (then guest times, already in user).
        let stat = "cpu  100 0 50 800 40 5 5 0 0 0\ncpu0 1 2 3 4 5 6 7 8 9 10\nintr 1 2 3\n";
        assert_eq!(pc_cpu(stat), (160, 1000));
        assert_eq!(pc_cpu(""), (0, 0));
        assert_eq!(pc_cpu("cpu  1 2\n"), (0, 0));
    }

    #[test]
    fn memory_lines_are_read_in_megabytes() {
        let status = "Name:\tpyr\nVmRSS:\t  153296 kB\nRssAnon:\t   26928 kB\nVmSwap:\t   24412 kB\nThreads:\t32\n";
        assert_eq!(mb(status, "VmRSS"), Some(149));
        assert_eq!(mb(status, "RssAnon"), Some(26));
        assert_eq!(mb(status, "VmSwap"), Some(23));
        // ("Vm" alone isn't a line's name.)
        assert_eq!(mb(status, "Vm"), None);
        assert_eq!(mb(status, "VmHWM"), None);
        let meminfo = "MemTotal:       32000000 kB\nMemFree:         1000000 kB\nMemAvailable:    8000000 kB\n";
        assert_eq!(pc_memory_of(meminfo), Some((75, 7812)));
        assert_eq!(pc_memory_of("MemTotal: 0 kB\nMemAvailable: 0 kB\n"), None);
        assert_eq!(pc_memory_of(""), None);
    }

    #[test]
    fn a_threads_state_is_read_past_a_name_with_brackets_and_spaces() {
        let stat = "435893 (pyr (main) x) S 1 435893 435893 0 -1 4194304 1 2 3\n";
        assert_eq!(doing(stat, "232 0x5 0x7f 0x400 0xffffffff 0x0 0x0 0x7ffc 0x7f12\n"), ('S', Some(232)));
        // On a CPU: no system call to name.
        assert_eq!(doing("1 (pyr) R 1 1\n", "running\n"), ('R', None));
        // Blocked outside a system call (a page being read in from the disk).
        assert_eq!(doing("1 (pyr) D 1 1\n", "-1 0x7ffc 0x7f12\n"), ('D', None));
        assert_eq!(doing("", ""), ('?', None));
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn only_a_wait_for_events_is_the_window_resting() {
        for call in [232, 281, 441] {
            assert!(waits_for_events(Some(call)), "{call}");
        }
        // A lock, the graphics driver, a poll on one connection: stuck, if no frame comes.
        for call in [202, 16, 7, 271, 0] {
            assert!(!waits_for_events(Some(call)), "{call}");
        }
        assert!(!waits_for_events(None));
        assert_eq!(describe_doing('S', Some(202)), "sleeping in futex (waiting for a lock or another thread)");
        assert_eq!(describe_doing('S', Some(232)), "sleeping in epoll (waiting for events)");
        assert_eq!(describe_doing('S', Some(9999)), "sleeping in system call 9999");
        assert_eq!(describe_doing('R', None), "running");
    }

    #[test]
    fn this_very_process_can_be_sampled() {
        // Burn some CPU on a named thread between two samples: it's the busiest, by name. (A
        // thread is counted from the first sample it's in, so it's started before that one.)
        let t = std::thread::Builder::new()
            .name("pyr-test-burn".into())
            .spawn(|| {
                std::thread::sleep(Duration::from_millis(150));
                let until = Instant::now() + Duration::from_millis(300);
                let mut x = 0u64;
                while Instant::now() < until {
                    x = x.wrapping_mul(31).wrapping_add(7);
                }
                // (Still there while it's sampled.)
                std::thread::sleep(Duration::from_millis(300));
                x
            })
            .unwrap();
        std::thread::sleep(Duration::from_millis(50));
        let a = sample();
        assert!(a.threads.contains_key(&std::process::id()), "the main thread's CPU time is read");
        assert!(a.pc_total > 0);
        std::thread::sleep(Duration::from_millis(500));
        let b = sample();
        let line = describe(&a, &b);
        t.join().unwrap();
        assert!(line.contains("pyr-test-burn"), "{line}");
        assert!(line.contains("MB of memory"), "{line}");
        // Our own threads' system calls can be read (the kernel lets a process look at itself).
        let me = std::process::id();
        let syscall = std::fs::read_to_string(format!("/proc/self/task/{me}/syscall")).unwrap_or_default();
        assert!(!syscall.trim().is_empty(), "the syscall file is readable");
        assert!(pc_memory().is_some());
    }

    /// What the watch writes, kept for a test to read.
    #[derive(Clone, Default)]
    struct Kept(Arc<std::sync::Mutex<Vec<u8>>>);

    impl std::io::Write for Kept {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// The watch itself, at twenty times its pace: no frame comes though the window's thread
    /// isn't waiting for events (in a test it's waiting for the tests, or running this one),
    /// so the window is said to have stopped responding, with what it was doing; then frames
    /// come, and it's said to respond again. And all along, that Pyr is alive.
    #[test]
    fn a_window_that_draws_nothing_while_its_thread_is_elsewhere_is_said_to_be_stuck_and_then_back() {
        let kept = Kept::default();
        let to = kept.clone();
        let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || to.clone()).finish();
        // Frames start again after 0.9 seconds (the watch looks every 0.1, and a frame may
        // take 0.3).
        let done = Arc::new(AtomicBool::new(false));
        let stop = done.clone();
        let drawing = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(900));
            while !stop.load(Ordering::SeqCst) {
                crate::watchdog::frame("a test");
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        crate::watchdog::step("doing what was clicked");
        tracing::subscriber::with_default(subscriber, || {
            let pace = Pace { look: Duration::from_millis(100), answer_within: Duration::from_millis(300), alive: Duration::from_millis(500), looks: Some(16) };
            run(&|| "shared state free, call busy".to_string(), pace);
        });
        done.store(true, Ordering::SeqCst);
        drawing.join().unwrap();
        let log = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
        let at = |what: &str| log.find(what).unwrap_or_else(|| panic!("no {what:?} in:\n{log}"));
        let stuck = at("WARN pyr::watchdog::linux: Pyr's window stopped responding (it was doing what was clicked; its thread is ");
        let back = at("INFO pyr::watchdog::linux: Pyr's window responds again after ");
        assert!(stuck < back, "{log}");
        assert_eq!(log.matches("Pyr's window stopped responding").count(), 1, "said once:\n{log}");
        assert!(log.contains("shared state free, call busy"), "{log}");
        // (The words the next start looks for, to report a freeze Pyr never came out of.)
        assert!(pyr_engine::bugs::last_run_trouble(&log[..back]).is_some_and(|(what, _)| what == "Pyr stopped responding and was closed"), "{log}");
        assert!(pyr_engine::bugs::last_run_trouble(&log).is_none(), "{log}");
        // Alive, with what Pyr uses: three times in 1.6 seconds, the last one with frames.
        assert!(log.matches("INFO pyr::watchdog::linux: alive for ").count() >= 2, "{log}");
        assert!(log.contains("showing a test, "), "{log}");
        assert!(log.contains("MB of memory"), "{log}");
    }

    #[test]
    fn how_long_is_said_plainly() {
        assert_eq!(lasted(Duration::from_secs(47)), "47 s");
        assert_eq!(lasted(Duration::from_secs(600)), "10 min");
        assert_eq!(lasted(Duration::from_secs(7830)), "2 h 10 min");
    }
}
