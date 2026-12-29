//! Development builds: where the window's time goes (`PYR_DEV_TIMES=1`). Every two seconds the log has how many frames were laid out, how long each took on
//! the average, laid out and in all (to the graphics card), who asked for them, and how long the parts of a page took that ask to be timed ([`part`]).

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::Instant;

#[derive(Default)]
struct Kept {
    since: Option<Instant>,
    frames: u32,
    laid_out: f64,
    in_all: f64,
    parts: BTreeMap<&'static str, (u32, f64)>,
    asked: BTreeMap<String, u32>,
}

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PYR_DEV_TIMES").is_some())
}

fn kept() -> std::sync::MutexGuard<'static, Kept> {
    static KEPT: OnceLock<Mutex<Kept>> = OnceLock::new();
    KEPT.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// A frame that's being laid out, till it's dropped. (`last`: how long the one before took in all, in seconds.)
pub struct Frame(Option<Instant>);

pub fn frame(ctx: &eframe::egui::Context, last: Option<f32>) -> Frame {
    if !on() {
        return Frame(None);
    }
    let mut k = kept();
    let since = *k.since.get_or_insert_with(Instant::now);
    k.in_all += last.unwrap_or(0.0) as f64;
    for c in ctx.repaint_causes() {
        let file = c.file.rsplit(['/', '\\']).next().unwrap_or_default();
        *k.asked.entry(format!("{file}:{} {}", c.line, c.reason)).or_default() += 1;
    }
    let secs = since.elapsed().as_secs_f64();
    if secs >= 2.0 && k.frames > 0 {
        let n = k.frames as f64;
        let parts: Vec<String> = k.parts.iter().map(|(name, (_, t))| format!("{name} {:.2}", t / n * 1000.0)).collect();
        let mut asked: Vec<(&String, &u32)> = k.asked.iter().collect();
        asked.sort_by_key(|a| std::cmp::Reverse(*a.1));
        let asked: Vec<String> = asked.iter().take(12).map(|(who, n)| format!("{who} ×{n}")).collect();
        tracing::info!("times: {:.1} frames a second, {:.2} ms each laid out, {:.2} in all; {}; asked for by {}", n / secs, k.laid_out / n * 1000.0, k.in_all / n * 1000.0, parts.join(", "), asked.join(", "));
        *k = Kept { since: Some(Instant::now()), ..Default::default() };
    }
    Frame(Some(Instant::now()))
}

/// Who asked for a frame on one of the casino's pages, where it's a page in the page (`casino::size`): counted with the window's own.
pub fn page(ctx: &eframe::egui::Context, n: usize) {
    if !on() {
        return;
    }
    for c in ctx.repaint_causes() {
        let file = c.file.rsplit(['/', '\\']).next().unwrap_or_default();
        *kept().asked.entry(format!("[{n}] {file}:{} {}", c.line, c.reason)).or_default() += 1;
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        if let Some(t) = self.0 {
            let mut k = kept();
            k.frames += 1;
            k.laid_out += t.elapsed().as_secs_f64();
        }
    }
}

/// It happened: counted with the causes.
#[allow(dead_code)]
pub fn count(what: &str) {
    if on() {
        *kept().asked.entry(what.to_owned()).or_default() += 1;
    }
}

/// How far after a beat something's done (thousandths of a second, on the average, and how much that varies): said every two seconds.
pub fn beat(what: &'static str) {
    static KEPT: Mutex<BTreeMap<&'static str, (u32, f64, f64)>> = Mutex::new(BTreeMap::new());
    static SINCE: Mutex<Option<Instant>> = Mutex::new(None);
    if !on() {
        return;
    }
    let at = crate::images::clock() * 60.0;
    let ms = (at - at.round()) * 1000.0 / 60.0;
    let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let e = k.entry(what).or_default();
    *e = (e.0 + 1, e.1 + ms, e.2 + ms * ms);
    let mut since = SINCE.lock().unwrap_or_else(|e| e.into_inner());
    if since.get_or_insert_with(Instant::now).elapsed().as_secs_f64() > 2.0 {
        let said: Vec<String> = k.iter().map(|(w, (n, s, q))| format!("{w} ×{n} {:+.2} ± {:.2} ms", s / f64::from(*n), (q / f64::from(*n) - (s / f64::from(*n)).powi(2)).max(0.0).sqrt())).collect();
        tracing::info!("times: from the beat: {}", said.join(", "));
        k.clear();
        *since = None;
    }
}

/// A new picture of `what` is on its way to the screen: how many there were a second, how long from one to the next, and the longest wait, said every two seconds.
pub fn picture(what: &str) {
    /// (Since when, the one before, how many waits there were, all of them, their squares, the longest.)
    type Waits = (Instant, Instant, u32, f64, f64, f64);
    static KEPT: Mutex<BTreeMap<String, Waits>> = Mutex::new(BTreeMap::new());
    if !on() {
        return;
    }
    let now = Instant::now();
    let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let Some(e) = k.get_mut(what) else {
        k.insert(what.to_owned(), (now, now, 0, 0.0, 0.0, 0.0));
        return;
    };
    let ms = now.duration_since(e.1).as_secs_f64() * 1000.0;
    *e = (e.0, now, e.2 + 1, e.3 + ms, e.4 + ms * ms, e.5.max(ms));
    let secs = now.duration_since(e.0).as_secs_f64();
    if secs > 2.0 {
        let n = f64::from(e.2);
        let mean = e.3 / n;
        tracing::info!("times: {what}: {:.1} pictures a second, {mean:.2} ± {:.2} ms from one to the next, the longest {:.1}", n / secs, (e.4 / n - mean * mean).max(0.0).sqrt(), e.5);
        *e = (now, now, 0, 0.0, 0.0, 0.0);
    }
}

/// Something that took a while off the screen's thread, since `t`: a line of its own.
#[allow(dead_code)]
pub fn took(what: impl std::fmt::Display, t: Instant) {
    if on() {
        tracing::info!("times: {what} in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    }
}

/// `what`, timed by this name. (Put round what's being looked into, and taken away again.)
#[allow(dead_code)]
pub fn part<R>(name: &'static str, what: impl FnOnce() -> R) -> R {
    if !on() {
        return what();
    }
    let t = Instant::now();
    let out = what();
    let e = &mut kept().parts;
    let e = e.entry(name).or_default();
    *e = (e.0 + 1, e.1 + t.elapsed().as_secs_f64());
    out
}
