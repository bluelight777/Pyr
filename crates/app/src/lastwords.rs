//! Last words (Linux): however Pyr ends, the log says how.
//!
//! A panic is already written to the log (`install_crash_report`). These are the endings that
//! weren't, and that left a log which just stopped (Prog's laptop, November 2026):
//!
//! - a crash below Rust (SIGSEGV, SIGBUS, SIGILL, SIGFPE, SIGABRT: a driver, a C library, an
//!   abort): the signal, the address and the thread, then on to whatever handled it before
//!   (the core dump is still made);
//! - being told to end (SIGTERM, SIGINT, SIGHUP): the signal and who sent it, then Pyr ends
//!   by that signal as it would have;
//! - exiting (`exit`, from Pyr or from a library that gives up, as on a lost connection to
//!   the desktop): the exit code;
//! - and what Pyr and its libraries write to the standard error, which a desktop launcher
//!   sends nowhere: into the log, when it was going nowhere.
//!
//! SIGKILL (out of memory, a "Terminate" button) can't be caught: then the log stops after a
//! line of the watchdog's, which writes one a minute.
//!
//! Everything a signal handler does here is allowed in one: system calls and arithmetic, a
//! buffer on the stack, no lock, no allocation.

use std::os::fd::IntoRawFd;
use std::sync::atomic::{AtomicI32, Ordering};

use libc::{c_int, c_void};

/// The log file, for writing straight to (a copy of its descriptor: the same open file, so
/// these lines land after the last one written).
static LOG: AtomicI32 = AtomicI32::new(-1);

/// Start keeping last words in `log`. True if the standard error goes into the log from now
/// on (it was going nowhere), so the log's own lines needn't be written to it as well.
pub fn install(log: &std::fs::File) -> bool {
    let Ok(copy) = log.try_clone() else { return false };
    let fd = copy.into_raw_fd();
    LOG.store(fd, Ordering::SeqCst);
    let to_log = stderr_goes_nowhere() && unsafe { libc::dup2(fd, 2) } == 2;
    unsafe {
        for sig in [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE, libc::SIGABRT] {
            watch(sig, crashed, false);
        }
        for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            watch(sig, told_to_end, true);
        }
        ending();
    }
    to_log
}

/// Whether what's written to the standard error is lost: it's /dev/null (started from the
/// desktop's menu), or closed.
fn stderr_goes_nowhere() -> bool {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    let (Ok(err), Ok(null)) = (std::fs::metadata("/proc/self/fd/2"), std::fs::metadata("/dev/null")) else {
        // (No such descriptor: closed. No /proc: leave it alone.)
        return unsafe { libc::fcntl(2, libc::F_GETFD) } == -1;
    };
    err.file_type().is_char_device() && err.rdev() == null.rdev()
}

/// What handled each signal before us (by the signal's number), to hand it on to.
static mut BEFORE: [std::mem::MaybeUninit<libc::sigaction>; 32] = [std::mem::MaybeUninit::uninit(); 32];

fn before(sig: c_int) -> *mut libc::sigaction {
    unsafe { (&raw mut BEFORE).cast::<libc::sigaction>().add(sig as usize % 32) }
}

type Handler = extern "C" fn(c_int, *mut libc::siginfo_t, *mut c_void);

/// Have `handler` told of `sig` first. `unless_ignored`: not if the signal is being ignored
/// (started with nohup, say): it stays ignored.
unsafe fn watch(sig: c_int, handler: Handler, unless_ignored: bool) {
    unsafe {
        let old = before(sig);
        if libc::sigaction(sig, std::ptr::null(), old) != 0 || (unless_ignored && (*old).sa_sigaction == libc::SIG_IGN) {
            return;
        }
        let mut new: libc::sigaction = std::mem::zeroed();
        new.sa_sigaction = handler as usize;
        // (SA_ONSTACK: on the thread's spare stack where it has one, as Rust's threads do, so a
        // crash for want of stack can still be written down.)
        new.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
        libc::sigemptyset(&mut new.sa_mask);
        libc::sigaction(sig, &new, std::ptr::null_mut());
    }
}

/// Give `sig` back to what handled it before us, and have it happen again if it won't by
/// itself (a crash happens again when the handler returns; a signal that was sent doesn't).
unsafe fn hand_on(sig: c_int, info: *mut libc::siginfo_t) {
    unsafe {
        libc::sigaction(sig, before(sig), std::ptr::null_mut());
        // (Sent by a process or by this one, as abort does: code 0 or below.)
        if info.is_null() || (*info).si_code <= 0 {
            libc::raise(sig);
        }
    }
}

fn signal_name(sig: c_int) -> &'static [u8] {
    match sig {
        libc::SIGSEGV => b"SIGSEGV, memory that isn't Pyr's",
        libc::SIGBUS => b"SIGBUS, memory that isn't there",
        libc::SIGILL => b"SIGILL, an instruction this processor doesn't have",
        libc::SIGFPE => b"SIGFPE, arithmetic",
        libc::SIGABRT => b"SIGABRT, an abort",
        libc::SIGTERM => b"SIGTERM",
        libc::SIGINT => b"SIGINT",
        libc::SIGHUP => b"SIGHUP",
        _ => b"?",
    }
}

extern "C" fn crashed(sig: c_int, info: *mut libc::siginfo_t, _: *mut c_void) {
    let mut line = Line::new(b"ERROR");
    line.text(b"Pyr crashed below Rust: signal ");
    line.number(sig as u64, 1);
    line.text(b" (");
    line.text(signal_name(sig));
    line.text(b")");
    unsafe {
        if !info.is_null() && (*info).si_code > 0 && matches!(sig, libc::SIGSEGV | libc::SIGBUS) {
            line.text(b" at address 0x");
            line.hex((*info).si_addr() as usize);
        }
        // (The thread's name: at most 15 letters and a zero.)
        let mut name = [0u8; 16];
        if libc::prctl(libc::PR_GET_NAME, name.as_mut_ptr()) == 0 {
            line.text(b", in thread ");
            line.text(until_zero(&name));
        }
    }
    line.text(b". Where: coredumpctl info pyr");
    line.send();
    unsafe {
        if info.is_null() || (*info).si_code <= 0 {
            // Sent (by a process, or by this one as abort does), not a fault that happens
            // again by itself: ended by it now, as a program with no handler would be. (Rust's
            // own handler for SIGSEGV lets the first one sent pass, and Pyr would carry on,
            // having said it crashed.)
            libc::signal(sig, libc::SIG_DFL);
            libc::raise(sig);
        } else {
            hand_on(sig, info);
        }
    }
}

extern "C" fn told_to_end(sig: c_int, info: *mut libc::siginfo_t, _: *mut c_void) {
    let mut line = Line::new(b" WARN");
    line.text(b"Pyr was told to end: signal ");
    line.number(sig as u64, 1);
    line.text(b" (");
    line.text(signal_name(sig));
    line.text(b")");
    unsafe {
        if !info.is_null() && (*info).si_code <= 0 {
            let pid = (*info).si_pid();
            if pid > 0 {
                line.text(b", sent by process ");
                line.number(pid as u64, 1);
                let mut name = [0u8; 32];
                let n = process_name(pid, &mut name);
                if n > 0 {
                    line.text(b" (");
                    line.text(&name[..n]);
                    line.text(b")");
                }
            } else {
                line.text(b", sent from outside what Pyr can see");
            }
        } else {
            line.text(b", sent by the system");
        }
    }
    line.send();
    unsafe { hand_on(sig, info) };
}

/// A process's short name (/proc/<pid>/comm) into `out`: how many bytes.
unsafe fn process_name(pid: libc::pid_t, out: &mut [u8]) -> usize {
    let mut path = Bytes::<40>::new();
    path.text(b"/proc/");
    path.number(pid as u64, 1);
    path.text(b"/comm\0");
    unsafe {
        let fd = libc::open(path.buf.as_ptr().cast(), libc::O_RDONLY | libc::O_CLOEXEC);
        if fd < 0 {
            return 0;
        }
        let n = libc::read(fd, out.as_mut_ptr().cast(), out.len());
        libc::close(fd);
        let n = if n > 0 { n as usize } else { 0 };
        // (Its one line, without the line's end.)
        out[..n].iter().position(|b| *b == b'\n').unwrap_or(n)
    }
}

fn until_zero(bytes: &[u8]) -> &[u8] {
    &bytes[..bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len())]
}

/// Have the exit written down too, with its code where the C library says it (glibc).
unsafe fn ending() {
    #[cfg(target_env = "gnu")]
    unsafe {
        unsafe extern "C" {
            fn on_exit(f: extern "C" fn(c_int, *mut c_void), arg: *mut c_void) -> c_int;
        }
        extern "C" fn exiting(code: c_int, _: *mut c_void) {
            exited(Some(code));
        }
        on_exit(exiting, std::ptr::null_mut());
    }
    #[cfg(not(target_env = "gnu"))]
    unsafe {
        extern "C" fn exiting() {
            exited(None);
        }
        libc::atexit(exiting);
    }
}

fn exited(code: Option<c_int>) {
    let mut line = Line::new(if matches!(code, Some(0) | None) { b" INFO" } else { b" WARN" });
    line.text(b"Pyr ended by exiting");
    match code {
        Some(0) => line.text(b" (code 0: closed, or handed over to a copy of itself)"),
        Some(101) => line.text(b" (code 101: after a crash in Rust, written above)"),
        Some(c) => {
            line.text(b" with code ");
            line.number(c as u32 as u64, 1);
            line.text(b" (it, or a library it uses, gave up: the lines above say why)");
        }
        None => {}
    }
    line.send();
}

/// Bytes put together on the stack (what doesn't fit is left out).
struct Bytes<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> Bytes<N> {
    fn new() -> Self {
        Bytes { buf: [0; N], len: 0 }
    }

    fn text(&mut self, text: &[u8]) {
        let n = text.len().min(N - self.len);
        self.buf[self.len..self.len + n].copy_from_slice(&text[..n]);
        self.len += n;
    }

    /// A number, with zeros in front up to `width` digits.
    fn number(&mut self, mut n: u64, width: usize) {
        let mut digits = [b'0'; 20];
        let mut at = 20;
        while n > 0 || 20 - at < width.clamp(1, 20) {
            at -= 1;
            digits[at] = b'0' + (n % 10) as u8;
            n /= 10;
        }
        self.text(&digits[at..]);
    }

    fn hex(&mut self, mut n: usize) {
        let mut digits = [b'0'; 16];
        let mut at = 16;
        while n > 0 || at == 16 {
            at -= 1;
            digits[at] = b"0123456789abcdef"[n & 15];
            n >>= 4;
        }
        self.text(&digits[at..]);
    }

    #[cfg(test)]
    fn bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }
}

/// A day since 1970 as (year, month, day).
fn date(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + u64::from(month <= 2), month, day)
}

/// One line of the log, as the log's other lines are written: the time (UTC), how serious,
/// where from, what.
struct Line(Bytes<400>);

impl Line {
    fn new(level: &[u8; 5]) -> Line {
        let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
        unsafe { libc::clock_gettime(libc::CLOCK_REALTIME, &mut ts) };
        let mut line = Line(Bytes::new());
        line.stamp(ts.tv_sec.max(0) as u64, ts.tv_nsec.max(0) as u64 / 1000);
        line.text(b" ");
        line.text(level);
        line.text(b" pyr::lastwords: ");
        line
    }

    /// The time as the log writes it: the date, T, the time to the microsecond, Z.
    fn stamp(&mut self, secs: u64, micros: u64) {
        let (y, m, d) = date(secs / 86_400);
        let b = &mut self.0;
        b.number(y, 4);
        b.text(b"-");
        b.number(m, 2);
        b.text(b"-");
        b.number(d, 2);
        b.text(b"T");
        b.number(secs % 86_400 / 3600, 2);
        b.text(b":");
        b.number(secs % 3600 / 60, 2);
        b.text(b":");
        b.number(secs % 60, 2);
        b.text(b".");
        b.number(micros, 6);
        b.text(b"Z");
    }

    fn text(&mut self, text: &[u8]) {
        // (Room kept for the line's end.)
        if self.0.len + text.len() < 399 {
            self.0.text(text);
        }
    }

    fn number(&mut self, n: u64, width: usize) {
        self.0.number(n, width);
    }

    fn hex(&mut self, n: usize) {
        self.0.hex(n);
    }

    /// Write it, in one go.
    fn send(mut self) {
        self.0.text(b"\n");
        let fd = LOG.load(Ordering::SeqCst);
        if fd >= 0 {
            unsafe { libc::write(fd, self.0.buf.as_ptr().cast(), self.0.len) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_since_1970_are_dates() {
        assert_eq!(date(0), (1970, 1, 1));
        assert_eq!(date(59), (1970, 3, 1));
        // 2000 was a leap year; 2100 won't be.
        assert_eq!(date(11_016), (2000, 2, 29));
        assert_eq!(date(11_017), (2000, 3, 1));
        assert_eq!(date(20_782), (2026, 11, 25));
        assert_eq!(date(47_540), (2100, 2, 28));
        assert_eq!(date(47_541), (2100, 3, 1));
    }

    #[test]
    fn a_lines_time_reads_as_the_logs_own() {
        let mut line = Line(Bytes::new());
        // (Day 11016 is February 29, 2000.)
        line.stamp(11_016 * 86_400 + 9 * 3600 + 52 * 60 + 10, 681_294);
        assert_eq!(line.0.bytes(), [&b"2000-02-29"[..], &b"T09:52:10.681294Z"[..]].concat());
        let mut early = Line(Bytes::new());
        early.stamp(5, 7);
        assert_eq!(early.0.bytes(), [&b"1970-01-01"[..], &b"T00:00:05.000007Z"[..]].concat());
    }

    #[test]
    fn numbers_are_written_without_allocating() {
        let mut b = Bytes::<64>::new();
        b.number(0, 1);
        b.text(b" ");
        b.number(15, 1);
        b.text(b" ");
        b.number(7, 3);
        b.text(b" ");
        b.number(u64::MAX, 1);
        b.text(b" ");
        b.hex(0);
        b.text(b" ");
        b.hex(0x84);
        b.text(b" ");
        b.hex(usize::MAX);
        assert_eq!(b.bytes(), format!("0 15 007 {} 0 84 {:x}", u64::MAX, usize::MAX).as_bytes());
    }

    #[test]
    fn what_doesnt_fit_is_left_out() {
        let mut b = Bytes::<8>::new();
        b.text(b"12345");
        b.text(b"67890");
        assert_eq!(b.bytes(), b"12345678");
        b.number(42, 1);
        assert_eq!(b.bytes(), b"12345678");
    }

    /// Not a test by itself: the Pyr that ends, in the tests below (they start this test
    /// program again with `PYR_LASTWORDS_CHILD=<how>:<log>`, its standard error going nowhere).
    #[test]
    fn the_one_that_ends() {
        let Ok(told) = std::env::var("PYR_LASTWORDS_CHILD") else { return };
        let (how, log) = told.split_once(':').unwrap();
        // No core dump from a crash made on purpose (nor a desktop's "crashed" notice).
        unsafe { libc::setrlimit(libc::RLIMIT_CORE, &libc::rlimit { rlim_cur: 1, rlim_max: 1 }) };
        let mut file = std::fs::File::create(log).unwrap();
        std::io::Write::write_all(&mut file, b"the log's own line\n").unwrap();
        let to_log = install(&file);
        eprintln!("said to the standard error (into the log: {to_log})");
        std::fs::write(format!("{log}.ready"), b"").unwrap();
        match how {
            "told" => std::thread::sleep(std::time::Duration::from_secs(30)),
            "exit" => std::process::exit(7),
            "abort" => std::process::abort(),
            "crash" => unsafe { std::ptr::write_volatile(0x84 as *mut u8, 1) },
            other => panic!("{other}?"),
        }
        std::process::exit(0);
    }

    /// Start the one that ends, `how`; with `signal`, send it that once it's ready. How it
    /// ended, and its log.
    fn end(how: &str, signal: Option<c_int>) -> (std::process::ExitStatus, String) {
        use std::process::Stdio;
        // (A log of its own each time: these tests run side by side.)
        static NTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let nth = NTH.fetch_add(1, Ordering::SeqCst);
        let log = std::env::temp_dir().join(format!("pyr-lastwords-{}-{nth}-{how}.log", std::process::id()));
        let ready = std::path::PathBuf::from(format!("{}.ready", log.display()));
        let _ = std::fs::remove_file(&ready);
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "lastwords::tests::the_one_that_ends", "--nocapture", "--test-threads=1"])
            .env("PYR_LASTWORDS_CHILD", format!("{how}:{}", log.display()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        if let Some(signal) = signal {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while !ready.exists() && std::time::Instant::now() < until {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(ready.exists(), "the one that ends never got ready");
            // (The process this test started, by the number it was given for it.)
            unsafe { libc::kill(child.id() as libc::pid_t, signal) };
        }
        let status = child.wait().unwrap();
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let _ = std::fs::remove_file(&log);
        let _ = std::fs::remove_file(&ready);
        (status, text)
    }

    /// The last line of a log, which must be one of ours (as the log writes its lines), saying `what`.
    fn last_line(log: &str, level: &str, what: &str) {
        let line = log.lines().last().unwrap_or_default();
        let (stamp, rest) = line.split_at(line.len().min(27));
        assert!(stamp.len() == 27 && stamp.ends_with('Z') && stamp.as_bytes()[10] == b'T' && stamp.starts_with("20"), "a time first: {line:?} in\n{log}");
        assert!(rest.starts_with(&format!(" {level} pyr::lastwords: ")), "{line:?} in\n{log}");
        assert!(rest.contains(what), "no {what:?} in {line:?} of\n{log}");
    }

    #[test]
    fn told_to_end_it_says_by_what_and_by_whom_and_ends_by_that_signal() {
        use std::os::unix::process::ExitStatusExt;
        let (status, log) = end("told", Some(libc::SIGTERM));
        assert_eq!(status.signal(), Some(libc::SIGTERM), "{status:?}\n{log}");
        last_line(&log, " WARN", &format!("Pyr was told to end: signal 15 (SIGTERM), sent by process {} (", std::process::id()));
        // What was written to the standard error, which went nowhere, is in the log.
        assert!(log.starts_with("the log's own line\nsaid to the standard error (into the log: true)\n"), "{log}");
        let (status, log) = end("told", Some(libc::SIGHUP));
        assert_eq!(status.signal(), Some(libc::SIGHUP), "{status:?}\n{log}");
        last_line(&log, " WARN", "Pyr was told to end: signal 1 (SIGHUP), sent by process ");
    }

    #[test]
    fn a_crash_below_rust_is_written_down_and_still_ends_it_as_a_crash() {
        use std::os::unix::process::ExitStatusExt;
        // Memory that isn't Pyr's: where, and in which thread.
        let (status, log) = end("crash", None);
        assert_eq!(status.signal(), Some(libc::SIGSEGV), "{status:?}\n{log}");
        last_line(&log, "ERROR", "Pyr crashed below Rust: signal 11 (SIGSEGV, memory that isn't Pyr's) at address 0x84, in thread ");
        // An abort (a C library's, or Rust's own after a crash it can't unwind from).
        let (status, log) = end("abort", None);
        assert_eq!(status.signal(), Some(libc::SIGABRT), "{status:?}\n{log}");
        last_line(&log, "ERROR", "Pyr crashed below Rust: signal 6 (SIGABRT, an abort), in thread ");
        // A crash signal sent from outside ends it the same way (and is no address's fault).
        let (status, log) = end("told", Some(libc::SIGSEGV));
        assert_eq!(status.signal(), Some(libc::SIGSEGV), "{status:?}\n{log}");
        last_line(&log, "ERROR", "Pyr crashed below Rust: signal 11 (SIGSEGV, memory that isn't Pyr's), in thread ");
    }

    #[test]
    fn exiting_is_written_down_with_its_code() {
        let (status, log) = end("exit", None);
        assert_eq!(status.code(), Some(7), "{status:?}\n{log}");
        #[cfg(target_env = "gnu")]
        last_line(&log, " WARN", "Pyr ended by exiting with code 7 (");
        #[cfg(not(target_env = "gnu"))]
        last_line(&log, " INFO", "Pyr ended by exiting");
    }

    #[test]
    fn a_process_is_named_from_proc() {
        let mut name = [0u8; 32];
        let n = unsafe { process_name(std::process::id() as libc::pid_t, &mut name) };
        assert!(n > 0, "this test's own name is read");
        assert!(!name[..n].contains(&b'\n'));
        // (No such process.)
        assert_eq!(unsafe { process_name(0x3fff_fff0, &mut name) }, 0);
    }
}
