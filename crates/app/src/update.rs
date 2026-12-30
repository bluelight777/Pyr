//! Updates, like Discord: Pyr checks pyr.gg for a newer version, shows a green Update button when
//! there is one (see `update_chip`), and on a click downloads it, installs it silently, reopens and
//! rejoins the voice channel you were in.
//!
//! (0.16.25, Blue: "I want you to ping people's Pyr with the update once it lands") It looks at once
//! when a server says it runs a Pyr newer than this one (`heard_of`): pyr.gg's own server starts again
//! with every release, so everyone there hears of it in the same moment. Everyone else's Pyr looks by
//! itself every ten minutes. Found, it's said once: a ping, and a notice from the system if Pyr isn't in
//! front. What a server says only has Pyr look; what it finds is still believed for its signature alone.
//!
//! The release file (`latest2.json`) must be signed with the Firelit release key and the
//! download must match its SHA-256 (see `pyr_proto::release`), so a hacked website can't
//! push anything else. It must also be within its dates and no older than one this app has
//! already seen (`update-seen.json`), so a hacked website can't hide a newer release by
//! serving an old one either.
//!
//! (0.16.26) An update brings only what changed where it can (`quick`), and the whole download where it
//! can't.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pyr_proto::control::ChannelId;
use pyr_proto::release::{self, Asset, Manifest};
use parking_lot::{Condvar, Mutex};
use serde::{Deserialize, Serialize};

use crate::held::{self, Held};
use crate::quick::{self, Undo};

/// Public half of the Firelit release key. The secret half signs `latest2.json`. (A new one
/// since the rebuild: the one before, which 0.13.28 and older Pyrs have and `latest.json` is
/// signed with, was lost, so they can't update to this Pyr by themselves.)
pub const RELEASE_KEY: &str = "O_eZ7ZYewM395zMS-dFgHOFypniuEnfr02SCJAqtwJY";
const DEFAULT_URL: &str = "https://pyr.gg/latest2.json";
/// How often it looks by itself (every three hours before 0.16.25).
const CHECK_EVERY: Duration = Duration::from_secs(10 * 60);
/// A release heard of that isn't on the website yet (a server brought up to date first): looked for
/// again after each of these, then as often as ever.
const AGAIN: [Duration; 3] = [Duration::from_secs(20), Duration::from_secs(60), Duration::from_secs(4 * 60)];
/// Something's off with the release file: said once, and not again for this long while it stays so.
const STALE_SAID_EVERY: Duration = Duration::from_secs(3 * 60 * 60);
const RESUME_FILE: &str = "resume.json";
/// When the newest release file this app has seen was signed (see `check`).
const SEEN_FILE: &str = "update-seen.json";

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn manifest_url() -> String {
    pyr_proto::env_var("UPDATE_URL").unwrap_or_else(|| DEFAULT_URL.to_string())
}

#[derive(Clone, Debug)]
pub enum Status {
    /// Up to date, or not checked yet.
    Idle,
    Available(Manifest),
    /// Downloading the new version: bytes done, total.
    Downloading(u64, u64),
    /// Downloaded and checked; the app should now have it put in, and make way for the new Pyr.
    Ready(Fetched),
    Failed(String),
    /// (0.16.29) This PC's Windows won't open it yet (its version): something to tell the person, once.
    Held(String),
    /// The release file couldn't be trusted to be the current one (past its date, or older
    /// than one seen before): something to tell the person, once.
    Stale(String),
}

/// An update that's here, ready to go in.
#[derive(Clone, Debug)]
pub enum Fetched {
    /// The whole of it: the setup (on Linux the package, or the home folder's archive), and its SHA-256, which
    /// is checked once more right before it's installed.
    Whole(PathBuf, String),
    /// (0.16.26) What changed, already made into the new files.
    Files(quick::Made),
}

/// What a check someone asked for found (Check for updates, in the window or the tray icon's
/// menu), to tell them.
#[derive(Clone, Debug, PartialEq)]
pub enum Checked {
    /// This is the newest version.
    UpToDate,
    /// A newer version (the Update button, and the tray icon's Update item, have it now).
    Found(String),
    /// (0.16.29) A newer version that Windows won't open on this PC yet.
    Held(String),
    /// (0.16.29) A newer version that Windows is being asked about.
    Trying(String),
    Failed(String),
}

/// What a look at the release file comes to.
#[derive(Debug, PartialEq)]
enum Look {
    Nothing,
    /// Newer, and on offer (its version).
    Offered(String),
    Held(String),
    Trying(String),
}

/// A quiet trial that couldn't get the release isn't gone through again for this long.
const UNTRIED: Duration = Duration::from_secs(60 * 60);

/// Who asked for a check: the window (told with a toast) or the tray icon's menu (told with a
/// Windows notice, since the window may well be hidden).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    Window,
    #[cfg_attr(not(windows), allow(dead_code))]
    Tray,
}

#[derive(Clone)]
pub struct Updater {
    status: Arc<Mutex<Status>>,
    repaint: Arc<dyn Fn() + Send + Sync>,
    /// Where what's been seen is kept (Pyr's settings folder).
    dir: PathBuf,
    /// One check at a time (the regular one, or one someone asked for).
    check_lock: Arc<Mutex<()>>,
    /// A check is running (the updater's arrow turns while it does).
    checking: Arc<AtomicBool>,
    /// What checks people asked for found, waiting to be told.
    answers: Arc<Mutex<Vec<(Asker, Checked)>>>,
    /// Rung to have it look now.
    bell: Arc<Bell>,
    /// Told of a release nobody asked about, the first time it's found on this PC.
    landed: Arc<dyn Fn(&str) + Send + Sync>,
    /// When something being off with the release file was last said.
    stale_said: Arc<Mutex<Option<Instant>>>,
    /// (0.16.29) The last release tried here, once Windows has turned one away (see `held`); whether one's being tried; when one last
    /// couldn't be got to try it; and one that was tried and let in, which is what goes in then.
    held: Arc<Mutex<Option<Held>>>,
    trying: Arc<AtomicBool>,
    untried: Arc<Mutex<Option<Instant>>>,
    tried: Arc<Mutex<Option<(String, Fetched)>>>,
    /// Whether Windows would open a program, and which download is this PC's (`held::will_open` and `platform_asset`; tests have their own).
    opens: Arc<dyn Fn(&Path) -> bool + Send + Sync>,
    asset: fn(&Manifest) -> Option<&Asset>,
}

/// What the updater's own thread waits on between its looks: a release heard of.
#[derive(Default)]
struct Bell {
    heard: Mutex<Option<String>>,
    ring: Condvar,
}

impl Bell {
    fn ring(&self, version: &str) {
        *self.heard.lock() = Some(version.to_string());
        self.ring.notify_one();
    }

    /// Waits, `up_to` at the most, for a release to be heard of.
    fn wait(&self, up_to: Duration) -> Option<String> {
        let until = Instant::now() + up_to;
        let mut heard = self.heard.lock();
        while heard.is_none() {
            if self.ring.wait_until(&mut heard, until).timed_out() {
                break;
            }
        }
        heard.take()
    }
}

/// The updater's looks by itself: how long till the next, and what it's looking for.
#[derive(Default, Debug)]
struct Looks {
    /// A release heard of and not found yet, and how many times it's been looked for.
    wanted: Option<(String, usize)>,
}

impl Looks {
    fn heard(&mut self, version: String) {
        if self.wanted.as_ref().is_none_or(|w| w.0 != version) {
            self.wanted = Some((version, 0));
        }
    }

    /// After a look that found `offered` (none: nothing newer): how long till the next.
    fn next(&mut self, offered: Option<&str>) -> Duration {
        let Some((version, looked)) = &mut self.wanted else { return CHECK_EVERY };
        if offered.is_some_and(|o| !release::newer(version, o)) || *looked >= AGAIN.len() {
            self.wanted = None;
            return CHECK_EVERY;
        }
        *looked += 1;
        AGAIN[*looked - 1]
    }
}

impl Updater {
    /// Checks shortly after start, every so often after that, and whenever a newer release is heard of
    /// (`heard_of`). `dir` is where what's been seen is kept (Pyr's settings folder). `landed` is told of a
    /// release nobody asked about, once on this PC (from the updater's own thread).
    pub fn start(repaint: Arc<dyn Fn() + Send + Sync>, dir: PathBuf, landed: impl Fn(&str) + Send + Sync + 'static) -> Updater {
        let u = Self::made(repaint, dir, landed);
        let me = u.clone();
        let _ = std::thread::Builder::new().name("pyr-update".into()).spawn(move || {
            std::thread::sleep(Duration::from_secs(8));
            clean_old_downloads(&download_base(), Duration::from_secs(60 * 60));
            quick::tidy(Duration::from_secs(60 * 60));
            let mut looks = Looks::default();
            loop {
                let _ = me.check_and_apply(false);
                let offered = me.offered();
                if let Some(version) = me.bell.wait(looks.next(offered.as_deref())) {
                    looks.heard(version);
                    // (Everyone hears as their server comes back: not all of them in one moment.)
                    std::thread::sleep(Duration::from_millis(now_ms() % 2500));
                }
            }
        });
        u
    }

    /// One that never looks for a release by itself.
    #[cfg(all(test, target_os = "linux"))]
    pub fn at_rest(dir: PathBuf) -> Updater {
        Self::made(Arc::new(|| {}), dir, |_| {})
    }

    fn made(repaint: Arc<dyn Fn() + Send + Sync>, dir: PathBuf, landed: impl Fn(&str) + Send + Sync + 'static) -> Updater {
        // (One that's this Pyr or older by now was let in after all. It's still a PC to ask first.)
        let held = Held::read(&dir).map(|h| {
            if h.let_in || release::newer(&h.version, current_version()) {
                return h;
            }
            let h = Held { let_in: true, ..h };
            h.keep(&dir);
            h
        });
        Updater {
            held: Arc::new(Mutex::new(held)),
            trying: Arc::default(),
            untried: Arc::default(),
            tried: Arc::default(),
            opens: Arc::new(held::will_open),
            asset: platform_asset,
            status: Arc::new(Mutex::new(Status::Idle)),
            repaint,
            dir,
            check_lock: Arc::new(Mutex::new(())),
            checking: Arc::new(AtomicBool::new(false)),
            answers: Arc::new(Mutex::new(Vec::new())),
            bell: Arc::default(),
            landed: Arc::new(landed),
            stale_said: Arc::default(),
        }
    }

    /// A server says it runs this Pyr, newer than mine: a release is out. Look for it now (unless it's on
    /// offer already).
    pub fn heard_of(&self, version: &str) {
        if !release::newer(version, current_version()) || self.offered().is_some_and(|o| !release::newer(version, &o)) {
            return;
        }
        // (One on its way in: the Pyr it brings looks for itself.)
        if matches!(*self.status.lock(), Status::Downloading(..) | Status::Ready(..)) {
            return;
        }
        self.bell.ring(version);
    }

    /// The version on offer, if one is.
    fn offered(&self) -> Option<String> {
        match &*self.status.lock() {
            Status::Available(m) => Some(m.version.clone()),
            _ => None,
        }
    }

    pub fn status(&self) -> Status {
        self.status.lock().clone()
    }

    /// A check is running.
    pub fn checking(&self) -> bool {
        self.checking.load(Ordering::Relaxed)
    }

    /// Check right away (Check for updates), in the background. What it finds goes to the
    /// Update button as usual, and to [`Updater::take_answers`] for `asker`; then `done` is
    /// called (from the checking thread).
    pub fn check_now(&self, asker: Asker, done: impl FnOnce() + Send + 'static) {
        // Nothing to look for while an update is on its way in.
        if matches!(self.status(), Status::Downloading(..) | Status::Ready(..)) {
            return;
        }
        let me = self.clone();
        let _ = std::thread::Builder::new().name("pyr-update-check".into()).spawn(move || {
            let answer = match me.check_and_apply(true) {
                Ok(Look::Offered(version)) => Checked::Found(version),
                Ok(Look::Held(version)) => Checked::Held(version),
                Ok(Look::Trying(version)) => Checked::Trying(version),
                Ok(Look::Nothing) => Checked::UpToDate,
                Err(e) => Checked::Failed(e),
            };
            tracing::info!("update check (asked for): {answer:?}");
            me.answers.lock().push((asker, answer));
            (me.repaint)();
            done();
        });
    }

    /// What the checks `asker` asked for found, oldest first (each told once).
    pub fn take_answers(&self, asker: Asker) -> Vec<Checked> {
        let mut all = self.answers.lock();
        let (mine, rest): (Vec<_>, Vec<_>) = all.drain(..).partition(|(a, _)| *a == asker);
        *all = rest;
        mine.into_iter().map(|(_, c)| c).collect()
    }

    /// One check. A newer version goes to the Update button; what it came to, or why the check
    /// failed, is returned. (A stale release file is also shown as an
    /// error by the regular checks; one someone asked for just answers with it.)
    fn check_and_apply(&self, asked: bool) -> Result<Look, String> {
        let one = self.check_lock.lock();
        self.checking.store(true, Ordering::Relaxed);
        (self.repaint)();
        let found = check(&self.dir);
        self.checking.store(false, Ordering::Relaxed);
        // (Another needn't wait while what's been found is tried, which can take a whole download.)
        drop(one);
        let answer = self.apply(found, asked);
        (self.repaint)();
        answer
    }

    fn apply(&self, found: Result<Option<Manifest>, Check>, asked: bool) -> Result<Look, String> {
        match found {
            Ok(Some(m)) => {
                let version = m.version.clone();
                // (0.16.29) On a PC whose Windows has turned a release away, one's only offered once that would open it.
                let held = self.held.lock().clone();
                match held::found(held.as_ref(), &version, now_secs(), asked) {
                    held::Found::Offer => {}
                    held::Found::Wait => return Ok(Look::Held(version)),
                    held::Found::TryFirst => {
                        let lately = !asked && self.untried.lock().is_some_and(|t| t.elapsed() < UNTRIED);
                        if lately || self.trying.swap(true, Ordering::AcqRel) {
                            return Ok(Look::Trying(version));
                        }
                        let opens = self.try_first(&m);
                        self.trying.store(false, Ordering::Release);
                        *self.untried.lock() = opens.is_err().then(Instant::now);
                        match opens {
                            Ok(true) => {}
                            Ok(false) => return Ok(Look::Held(version)),
                            Err(e) => {
                                tracing::info!("Pyr {version} couldn't be tried: {e}");
                                return Err(format!("Pyr {version} is out, but {e}"));
                            }
                        }
                    }
                }
                let mut st = self.status.lock();
                // Don't interrupt a download, or undo a failure the person hasn't seen.
                if matches!(*st, Status::Idle | Status::Available(_)) {
                    if !matches!(&*st, Status::Available(was) if was.version == m.version) {
                        tracing::info!("update available: {}", m.version);
                    }
                    *st = Status::Available(m);
                }
                drop(st);
                // The first this PC hears of it, and nobody asked: said, wherever they are.
                if first_told(&self.dir, &version) && !asked {
                    (self.landed)(&version);
                }
                Ok(Look::Offered(version))
            }
            Ok(None) => {
                tracing::debug!("up to date");
                Ok(Look::Nothing)
            }
            Err(Check::Stale(e)) => {
                tracing::warn!("update check: {e}");
                let mut st = self.status.lock();
                let mut said = self.stale_said.lock();
                if !asked && matches!(*st, Status::Idle) && said.is_none_or(|t| t.elapsed() >= STALE_SAID_EVERY) {
                    *said = Some(Instant::now());
                    *st = Status::Stale(e.clone());
                }
                Err(e)
            }
            Err(Check::Failed(e)) => {
                tracing::info!("update check failed: {e}");
                Err(e)
            }
        }
    }

    /// (0.16.29) Whether Windows would open that release here: it's brought (what changed, or all of it) and tried, quietly. An error: it
    /// couldn't be brought, so there's no saying.
    fn try_first(&self, m: &Manifest) -> Result<bool, String> {
        let asset = (self.asset)(m).ok_or("it isn't for this PC")?.clone();
        let (program, fetched) = match m.parts.is_some().then(|| quick::get(m, asset.size, |_, _| {})) {
            Some(Ok(made)) => (made.program(), Fetched::Files(made)),
            _ => {
                let path = fetch(&asset, &m.version, |_| {})?;
                (path.clone(), Fetched::Whole(path, asset.sha256.to_lowercase()))
            }
        };
        let opens = (self.opens)(&program);
        tracing::info!("Pyr {} {} on this PC", m.version, if opens { "opens" } else { "still isn't let in by Windows" });
        self.hold(&m.version, opens);
        // (It's here now: what goes in, if it's asked for.)
        *self.tried.lock() = opens.then(|| (m.version.clone(), fetched));
        Ok(opens)
    }

    /// (0.16.29) That one was tried here, and Windows did or didn't let it in.
    fn hold(&self, version: &str, let_in: bool) {
        let held = Held::now(version, now_secs(), let_in);
        held.keep(&self.dir);
        *self.held.lock() = Some(held);
    }

    /// Back to "available" after the person has seen an error.
    pub fn dismiss_error(&self, m: Option<Manifest>) {
        *self.status.lock() = m.map(Status::Available).unwrap_or(Status::Idle);
    }

    /// Download and check the new version in the background: what changed, where that will do (0.16.26), or
    /// the whole of it.
    pub fn download(&self, manifest: Manifest) {
        self.bring(manifest, true);
    }

    /// The whole of it: what changed was here, and couldn't be put in place.
    pub fn download_whole(&self, manifest: Manifest) {
        self.bring(manifest, false);
    }

    fn bring(&self, manifest: Manifest, only_what_changed: bool) {
        let Some(asset) = (self.asset)(&manifest).cloned() else { return };
        *self.status.lock() = Status::Downloading(0, asset.size);
        let (s, r) = (self.status.clone(), self.repaint.clone());
        // (Development builds: a pretend update's pretend download; see dev_pretend_check.)
        #[cfg(debug_assertions)]
        if asset.url == "pretend" {
            let _ = std::thread::Builder::new().name("pyr-update-pretend".into()).spawn(move || {
                for i in 0..=60u64 {
                    *s.lock() = Status::Downloading(asset.size * i / 60, asset.size);
                    r();
                    std::thread::sleep(Duration::from_millis(250));
                }
                *s.lock() = Status::Failed("that was a pretend update (PYR_DEV_FAKE_UPDATE): nothing was downloaded".into());
                r();
            });
            return;
        }
        let me = self.clone();
        let _ = std::thread::Builder::new().name("pyr-update-dl".into()).spawn(move || {
            // (0.16.29: Windows is asked whether it'd open it, before anything's replaced.)
            let ready = |program: &Path, fetched: Fetched| {
                let opens = (me.opens)(program);
                if !opens {
                    me.hold(&manifest.version, false);
                }
                *s.lock() = if opens { Status::Ready(fetched) } else { Status::Held(manifest.version.clone()) };
                r();
            };
            let at = |done, total| {
                *s.lock() = Status::Downloading(done, total);
                r();
            };
            // (Got already, to try it.)
            let tried = me.tried.lock().take().filter(|(v, _)| *v == manifest.version);
            match tried.map(|t| t.1) {
                Some(Fetched::Files(made)) if only_what_changed && made.is_here() => {
                    ready(&made.program(), Fetched::Files(made));
                    return;
                }
                Some(Fetched::Whole(path, sha256)) if path.is_file() => {
                    ready(&path.clone(), Fetched::Whole(path, sha256));
                    return;
                }
                _ => {}
            }
            if only_what_changed && manifest.parts.is_some() {
                match quick::get(&manifest, asset.size, at) {
                    Ok(made) => {
                        ready(&made.program(), Fetched::Files(made));
                        return;
                    }
                    Err(why) => tracing::info!("the whole of Pyr {} then: {why}", manifest.version),
                }
                at(0, asset.size);
            }
            match fetch(&asset, &manifest.version, |done| at(done, asset.size)) {
                Ok(path) => ready(&path.clone(), Fetched::Whole(path, asset.sha256.to_lowercase())),
                Err(e) => {
                    tracing::warn!("update download failed: {e}");
                    *s.lock() = Status::Failed(e);
                    r();
                }
            }
        });
    }
}

/// For the release file: small, so a minute is plenty.
fn agent() -> ureq::Agent {
    agent_with_body_time(Duration::from_secs(60))
}

/// ureq's body timeout is the time for the whole body, not a pause between reads. Given a
/// minute, a 55 MB installer needed a 7 Mbit/s connection, and on anything slower the update
/// "broke off". Allow 50 kB/s instead (about 20 minutes for 55 MB), and a minute more.
fn download_time(size: u64) -> Duration {
    Duration::from_secs(60 + size / 50_000)
}

fn agent_with_body_time(body: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(None)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_body(Some(body))
        .build()
        .into()
}

/// Why a check came to nothing.
enum Check {
    /// Couldn't reach the website, or read what it said.
    Failed(String),
    /// What it said is signed, but can't be trusted to be the current release.
    Stale(String),
}

#[derive(Serialize, Deserialize, Default)]
struct Seen {
    /// When the newest release file seen was signed (Unix seconds).
    issued: i64,
    /// (0.16.25) The newest release this PC's been told of.
    #[serde(default)]
    told: String,
}

impl Seen {
    fn read(dir: &Path) -> Seen {
        std::fs::read(dir.join(SEEN_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn keep(&self, dir: &Path) {
        let _ = std::fs::write(dir.join(SEEN_FILE), serde_json::to_vec(self).unwrap_or_default());
    }
}

/// Whether this is the first this PC hears of `version` (kept, so it isn't said again each time Pyr
/// starts: the Update button is there all the same).
fn first_told(dir: &Path, version: &str) -> bool {
    let mut seen = Seen::read(dir);
    if !seen.told.is_empty() && !release::newer(version, &seen.told) {
        return false;
    }
    seen.told = version.to_string();
    seen.keep(dir);
    true
}

fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// The newer release, if there is one for this platform.
fn check(dir: &Path) -> Result<Option<Manifest>, Check> {
    #[cfg(debug_assertions)]
    if let Some(pretend) = dev_pretend_check() {
        return pretend;
    }
    let text = agent()
        .get(&manifest_url())
        // The newest one, not a copy a cache kept (someone checking right after a release).
        .header("Cache-Control", "no-cache")
        .call()
        .map_err(|e| Check::Failed(e.to_string()))?
        .body_mut()
        .read_to_string()
        .map_err(|e| Check::Failed(e.to_string()))?;
    let m = release::open(&text, &release_key()).map_err(Check::Failed)?;
    believe(&m, dir, now_secs()).map_err(Check::Stale)?;
    Ok((release::newer(&m.version, current_version()) && platform_asset(&m).is_some()).then_some(m))
}

/// The key a release has to be signed with. (Development builds: `PYR_DEV_RELEASE_KEY` stands in for it, to
/// try updates from a website of one's own, `PYR_UPDATE_URL`. Never in release builds.)
pub(crate) fn release_key() -> String {
    #[cfg(debug_assertions)]
    if let Some(k) = pyr_proto::env_var("DEV_RELEASE_KEY").filter(|k| !k.is_empty()) {
        return k;
    }
    RELEASE_KEY.to_string()
}

/// Development builds only: `PYR_DEV_FAKE_UPDATE` stands in for the website, to see how the
/// updater looks in each state: `none` (up to date), `fail` (can't check), or a version that's
/// "out" (whose download only pretends, and then fails); `@<file>`: whichever of those the file says
/// then (none while there's no file), for one to land while Pyr runs. Never in release builds.
#[cfg(debug_assertions)]
fn dev_pretend_check() -> Option<Result<Option<Manifest>, Check>> {
    let v = pyr_proto::env_var("DEV_FAKE_UPDATE").filter(|v| !v.is_empty())?;
    let v = match v.strip_prefix('@') {
        Some(file) => std::fs::read_to_string(file).map(|t| t.trim().to_string()).ok().filter(|t| !t.is_empty()).unwrap_or_else(|| "none".into()),
        None => v,
    };
    std::thread::sleep(Duration::from_millis(1200));
    Some(match v.as_str() {
        "none" => Ok(None),
        "fail" => Err(Check::Failed("pretend: couldn't reach firelitgames.com".into())),
        v => {
            let asset = Some(Asset { url: "pretend".into(), sha256: String::new(), size: 55_000_000 });
            let released = vec![current_version().to_string(), v.to_string()];
            Ok(Some(Manifest { version: v.into(), windows: asset.clone(), linux_deb: asset.clone(), linux: asset, released, ..Default::default() }))
        }
    })
}

/// A signed release file is only believed if it's within its dates and no older than the
/// newest one seen before; then it's the newest one seen.
fn believe(m: &Manifest, dir: &Path, now: i64) -> Result<(), String> {
    let seen = Seen::read(dir);
    m.fresh(now, seen.issued)?;
    if m.issued > seen.issued {
        Seen { issued: m.issued, ..seen }.keep(dir);
    }
    Ok(())
}

/// How this Pyr updates itself, by how it was installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// Windows: the setup, silently (no question asked).
    Windows,
    /// Linux, the Debian package: apt installs it, with the system's password prompt.
    Deb,
    /// (0.16.7) Linux, Pyr in your home folder (`home_install`): its folder put in place, no
    /// password. A Pyr installed some other way, on a PC without the Debian package (Arch and
    /// Omarchy, Fedora; a package converted from the .deb, or the .deb unpacked by hand), comes
    /// to the home folder this way the next time it updates: before, it couldn't update at all
    /// (there's no apt there).
    Home,
    /// Anywhere else: no updates.
    None,
}

pub fn how() -> How {
    if cfg!(windows) {
        return How::Windows;
    }
    #[cfg(target_os = "linux")]
    {
        if crate::home_install::running().is_some() {
            return How::Home;
        }
        if crate::home_install::by_dpkg() {
            return How::Deb;
        }
        return How::Home;
    }
    #[allow(unreachable_code)]
    How::None
}

/// The update asks for your password (the Debian package's way).
pub fn asks_for_password() -> bool {
    how() == How::Deb
}

pub fn platform_asset(m: &Manifest) -> Option<&Asset> {
    match how() {
        How::Windows => m.windows.as_ref(),
        How::Deb => m.linux_deb.as_ref(),
        How::Home => m.linux.as_ref(),
        How::None => None,
    }
}

/// Where update downloads go: this user's own folders (on Linux, not the shared /tmp).
fn download_base() -> PathBuf {
    #[cfg(unix)]
    {
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
            .unwrap_or_else(std::env::temp_dir)
    }
    #[cfg(not(unix))]
    {
        std::env::temp_dir()
    }
}

/// Removes download folders left by earlier updates (an installer can't remove itself while
/// it runs). Only our own folders, and only ones older than `min_age`, so never the one an
/// installer may still be running from.
fn clean_old_downloads(base: &Path, min_age: Duration) {
    let Ok(entries) = std::fs::read_dir(base) else { return };
    for e in entries.flatten() {
        if !e.file_name().to_str().is_some_and(|n| n.starts_with("pyr-update")) {
            continue;
        }
        // A real folder (not a link to somewhere else).
        let Ok(meta) = std::fs::symlink_metadata(e.path()) else { continue };
        let old = meta.modified().ok().and_then(|m| m.elapsed().ok()).is_some_and(|age| age >= min_age);
        if meta.is_dir() && old {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// A new folder only this user can get into, for the download. (Not a fixed name in the
/// shared temp folder: on Linux another account could put its own file there, and the
/// package is installed as root.)
fn private_dir() -> Result<PathBuf, String> {
    let base = download_base();
    let _ = std::fs::create_dir_all(&base);
    let name: String = pyr_proto::crypto::random_bytes::<12>().iter().map(|b| format!("{b:02x}")).collect();
    let dir = base.join(format!("pyr-update-{name}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        // Fails if anything (a file, a link someone planted) already has that name.
        std::fs::DirBuilder::new().mode(0o700).create(&dir).map_err(|e| format!("couldn't make a download folder: {e}"))?;
    }
    #[cfg(not(unix))]
    std::fs::create_dir(&dir).map_err(|e| format!("couldn't make a download folder: {e}"))?;
    Ok(dir)
}

/// The SHA-256 of a file, read fresh from disk.
fn file_sha256(path: &Path) -> Option<String> {
    std::fs::read(path).ok().map(|b| release::sha256_hex(&b))
}

fn fetch(asset: &Asset, version: &str, mut progress: impl FnMut(u64)) -> Result<PathBuf, String> {
    let ext = match how() {
        How::Windows => "exe",
        How::Home => "tar.gz",
        _ => "deb",
    };
    let version: String = version.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')).take(32).collect();
    let mut resp = agent_with_body_time(download_time(asset.size))
        .get(&asset.url)
        .call()
        .map_err(|e| format!("couldn't download the update: {e}"))?;
    let mut reader = resp.body_mut().with_config().limit(asset.size + 1).reader();
    let mut bytes = Vec::with_capacity(asset.size as usize);
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("the download broke off: {e}"))?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
        progress(bytes.len() as u64);
    }
    if bytes.len() as u64 != asset.size || release::sha256_hex(&bytes) != asset.sha256.to_lowercase() {
        return Err("the download doesn't match the release (damaged or tampered with), so it wasn't installed".into());
    }
    let dir = private_dir()?;
    let path = dir.join(format!("pyr-{version}.{ext}"));
    {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| e.to_string())?;
        f.write_all(&bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    Ok(path)
}

/// Where you were, so the updated Pyr can put you back.
#[derive(Serialize, Deserialize)]
pub struct Resume {
    pub server_key: String,
    pub channel_id: Option<ChannelId>,
    pub saved_at: u64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn save_resume(config_dir: &Path, server_key: &str, channel_id: Option<ChannelId>) {
    let r = Resume { server_key: server_key.to_string(), channel_id, saved_at: now() };
    if let Ok(text) = serde_json::to_string(&r) {
        let _ = std::fs::write(config_dir.join(RESUME_FILE), text);
    }
}

/// Read once at start: only fresh (within 10 minutes), and removed so it's used once.
pub fn take_resume(config_dir: &Path) -> Option<Resume> {
    let path = config_dir.join(RESUME_FILE);
    let text = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let r: Resume = serde_json::from_str(&text).ok()?;
    (now().saturating_sub(r.saved_at) < 600).then_some(r)
}

/// Left in Pyr's settings folder while an update installs, by the Pyr that's updating (its window
/// shows "Updating Pyr" meanwhile, see `updating`). The new Pyr takes it away once its window is
/// up (`shown`), and the old one then closes.
const UPDATING_FILE: &str = "updating";

/// What the file says (for the log, and to tell a stale one).
#[derive(Serialize, Deserialize)]
struct Marker {
    pid: u32,
    version: String,
    at: u64,
}

pub fn mark_updating(config_dir: &Path, version: &str) {
    let m = Marker { pid: std::process::id(), version: version.to_string(), at: now() };
    if let Ok(text) = serde_json::to_string(&m) {
        let _ = std::fs::write(config_dir.join(UPDATING_FILE), text);
    }
}

/// The new Pyr hasn't shown its window yet.
pub fn still_updating(config_dir: &Path) -> bool {
    config_dir.join(UPDATING_FILE).exists()
}

/// The update was called off before anything was let go of (Linux: the password prompt was
/// cancelled).
pub fn not_updating(config_dir: &Path) {
    let _ = std::fs::remove_file(config_dir.join(UPDATING_FILE));
}

/// This Pyr's window is up: the one that updated it can close. (On Windows, the old program
/// files that were put aside go too, once the old Pyr has closed.)
pub fn shown(config_dir: &Path) {
    if let Ok(text) = std::fs::read_to_string(config_dir.join(UPDATING_FILE)) {
        let m: Option<Marker> = serde_json::from_str(&text).ok();
        tracing::info!("opened after an update ({}): the Pyr that updated can close", m.map(|m| format!("to {}, from process {}", m.version, m.pid)).unwrap_or_default());
        not_updating(config_dir);
    }
    #[cfg(windows)]
    quick::after_an_update();
}

/// An update being installed (see `install`).
#[derive(Debug)]
pub struct Installing(Going);

#[derive(Debug)]
enum Going {
    /// Windows' setup, a program of its own: it opens the new Pyr when it's done.
    #[cfg(windows)]
    Setup(std::process::Child),
    /// This Pyr puts it in itself, on a thread (with what puts it back, once it's in), and opens the new one.
    Here(std::sync::mpsc::Receiver<Result<Option<Undo>, String>>),
}

impl Installing {
    /// Puts it in on a thread of this Pyr's.
    fn here(go: impl FnOnce() -> Result<Option<Undo>, String> + Send + 'static) -> Result<Installing, String> {
        let (tx, done) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("pyr-update-install".into())
            .spawn(move || {
                let _ = tx.send(go());
            })
            .map_err(|e| format!("couldn't start installing: {e}"))?;
        Ok(Installing(Going::Here(done)))
    }

    /// This Pyr does it and opens the new one, so it lets go of nothing (your call goes on) till it's in; and
    /// carries on as it was if it doesn't go in.
    pub fn is_ours(&self) -> bool {
        matches!(self.0, Going::Here(_))
    }

    /// Development (`PYR_DEV_UPDATING=handoff`): nothing installed, "done" after `after`.
    #[cfg(not(windows))]
    pub fn pretend(after: Duration) -> Result<Installing, String> {
        Installing::here(move || {
            std::thread::sleep(after);
            Ok(None)
        })
    }

    /// Whether it's done: Ok once it's installed (with what puts it back, if this Pyr can), or why it wasn't.
    pub fn poll(&mut self) -> Option<Result<Option<Undo>, String>> {
        match &mut self.0 {
            #[cfg(windows)]
            Going::Setup(child) => match child.try_wait() {
                Ok(Some(status)) if status.success() => Some(Ok(None)),
                // (The setup's own codes: 1 cancelled, 2 stopped by an error.)
                Ok(Some(status)) => Some(Err(format!("the installer stopped (code {})", status.code().unwrap_or(-1)))),
                Ok(None) => None,
                Err(e) => Some(Err(format!("lost track of the installer: {e}"))),
            },
            Going::Here(done) => match done.try_recv() {
                Ok(r) => Some(r),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err("the update stopped".into())),
            },
        }
    }
}

/// Starts installing the downloaded update; Pyr's window shows "Updating Pyr" meanwhile and
/// stays until the new Pyr's is up. On Windows the setup runs silently (/S), puts this Pyr's
/// program file aside instead of waiting for it to close (/STAYOPEN: renamed, which Windows
/// allows while it runs, and the new one put in its place) and opens the new Pyr when it's done
/// (/RELAUNCH). On Linux the package is installed with the system's password prompt (pkexec),
/// or (0.16.7) Pyr in your home folder puts the new version's folder in place, no password; Pyr
/// then opens the new one itself (`reopen`). (0.16.26) And so it does everywhere when only what changed
/// came (`quick`).
pub fn install(fetched: &Fetched, version: &str) -> Result<Installing, String> {
    // (So the new Pyr's window can come to the front when it's opened: Windows only lets a program bring
    // itself there when the one in front allows it.)
    #[cfg(windows)]
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
    }
    match fetched {
        Fetched::Files(made) => {
            let made = made.clone();
            Installing::here(move || made.put_in_place())
        }
        Fetched::Whole(path, sha256) => install_whole(path, sha256, version),
    }
}

fn install_whole(path: &Path, sha256: &str, version: &str) -> Result<Installing, String> {
    // The very file about to run must still be the one that was checked.
    if file_sha256(path).as_deref() != Some(sha256) {
        return Err("the downloaded update changed on disk, so it wasn't installed".into());
    }
    #[cfg(windows)]
    {
        let _ = version;
        let child = std::process::Command::new(path)
            .args(["/S", "/RELAUNCH", "/STAYOPEN"])
            .spawn()
            .map_err(|e| format!("couldn't start the installer: {e}"))?;
        Ok(Installing(Going::Setup(child)))
    }
    #[cfg(not(windows))]
    {
        let (path, sha256, version) = (path.to_path_buf(), sha256.to_string(), version.to_string());
        let home = how() == How::Home;
        Installing::here(move || if home { install_home(&path, &sha256, &version) } else { install_linux(&path, &sha256).map(|()| None) })
    }
}

/// (0.16.7) Pyr in your home folder: the new version's folder in place and `current` pointing at
/// it, the apps menu's entry and the rest put right (`home_install`). Moving here from a Pyr
/// installed for the whole PC on a PC without the Debian package, that one stays where it is
/// (taking it away needs the password); the apps menu opens this one from now on.
#[cfg(not(windows))]
fn install_home(path: &Path, sha256: &str, version: &str) -> Result<Option<Undo>, String> {
    #[cfg(target_os = "linux")]
    {
        let root = crate::home_install::root().ok_or("there's no home folder to put Pyr in")?;
        let moving = crate::home_install::running().is_none();
        let (dir, before) = crate::home_install::install(path, sha256, version, &root)?;
        for note in crate::home_install::integrate(&root) {
            tracing::warn!("Pyr in the home folder: {note}");
        }
        match std::env::current_exe() {
            Ok(old) if moving => tracing::info!("Pyr {version} is in {} now; the apps menu opens it from there (the one in {} stays as it was)", dir.display(), old.display()),
            _ => tracing::info!("Pyr {version} is in {}", dir.display()),
        }
        Ok(before.filter(|_| !moving).map(|before| Undo::Folder { root, before }))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (path, sha256, version);
        Err("there's no update for this system".into())
    }
}

#[cfg(not(windows))]
fn install_linux(path: &Path, sha256: &str) -> Result<(), String> {
    // As root: copy the package somewhere only root can write, check it there, and install
    // that copy. (Checking it here and then having apt read it from a folder we own would
    // leave a moment for something running as us to swap it.) The package's own copy of the
    // script has a password prompt that says what it's for.
    let mut cmd = std::process::Command::new("pkexec");
    if Path::new(LINUX_HELPER).is_file() {
        cmd.arg(LINUX_HELPER);
    } else {
        cmd.args(["/bin/sh", "-c", LINUX_INSTALL, "pyr-update"]);
    }
    let status = cmd
        .arg(path)
        .arg(sha256)
        .status()
        .map_err(|e| format!("couldn't ask for permission to install (pkexec): {e}"))?;
    if status.code() == Some(3) {
        return Err("the downloaded update changed on disk, so it wasn't installed".into());
    }
    if !status.success() {
        return Err("the update wasn't installed (cancelled, or the package manager is busy)".into());
    }
    Ok(())
}

/// Opens Pyr: the new one, once an update's installed (or, when it didn't install, this one as
/// it was). This Pyr has let go of the one-copy lock by then (`instance::release`), so the one
/// opened starts as the only copy.
pub fn reopen() -> Result<std::process::Child, String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| format!("couldn't find Pyr's program: {e}"))?;
        let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        let new = dir.join("pyr.exe");
        // (Put aside and nothing put in its place: the old one goes back.)
        if !new.exists() {
            let old = dir.join("pyr.exe.old");
            if old.exists() {
                let _ = std::fs::copy(&old, &new);
            }
        }
        let run = if new.exists() { new } else { exe };
        std::process::Command::new(&run).env_remove("PYR_DEV_UPDATING").spawn().map_err(|e| {
            // (0.16.29: asked for before it went in, so this is one that's changed its mind.)
            if held::refuses(&e) { held::REFUSED.to_string() } else { format!("couldn't open Pyr again: {e}") }
        })
    }
    #[cfg(not(windows))]
    {
        // (0.16.7) Pyr in your home folder: the version `current` points at (the new one, once
        // it's in; this one, if it isn't).
        #[cfg(target_os = "linux")]
        if how() == How::Home
            && let Some(new) = crate::home_install::root().map(|r| crate::home_install::program(&r)).filter(|p| p.is_file())
        {
            return std::process::Command::new(&new).env_remove("PYR_DEV_UPDATING").spawn().map_err(|e| format!("couldn't open Pyr again: {e}"));
        }
        // The package replaced our program file, so /proc/self/exe now reads "... (deleted)".
        let exe = std::env::current_exe()
            .ok()
            .map(|p| PathBuf::from(p.to_string_lossy().trim_end_matches(" (deleted)").to_string()))
            .filter(|p| p.exists())
            .unwrap_or_else(|| PathBuf::from("/usr/bin/pyr"));
        std::process::Command::new(&exe).env_remove("PYR_DEV_UPDATING").spawn().map_err(|e| format!("couldn't open Pyr again: {e}"))
    }
}

/// Run as root by `install` on Linux, with the package and its SHA-256: copied into a new
/// root-only folder, checked there, installed from there. The package installs it as
/// [`LINUX_HELPER`] (with its own password prompt, `com.firelitgames.pyr.install-update`).
#[cfg_attr(windows, allow(dead_code))]
const LINUX_INSTALL: &str = include_str!("../../../installer/linux/install-update");
#[cfg_attr(windows, allow(dead_code))]
const LINUX_HELPER: &str = "/usr/lib/pyr/install-update";

#[cfg(test)]
mod tests {
    use super::*;

    /// The one release key, wherever it's written down (servers check the props feed with
    /// `pyr_proto::release::RELEASE_KEY`).
    #[test]
    fn the_release_key_is_the_same_everywhere() {
        assert_eq!(RELEASE_KEY, pyr_proto::release::RELEASE_KEY);
    }

    /// (0.16.25) Heard of, a release is looked for at once, and again a few times if it isn't up yet;
    /// found, or given up on, it's back to every ten minutes.
    #[test]
    fn a_release_heard_of_is_looked_for_until_its_found() {
        let mut l = Looks::default();
        assert_eq!(l.next(None), CHECK_EVERY);
        // The website had it already: nothing more to look for.
        l.heard("9.1.0".into());
        assert_eq!(l.next(Some("9.1.0")), CHECK_EVERY);
        assert!(l.wanted.is_none());
        // Not up yet (or the last one still is): again soon, a few times, then as ever.
        l.heard("9.2.0".into());
        assert_eq!(l.next(Some("9.1.0")), AGAIN[0]);
        l.heard("9.2.0".into());
        assert_eq!([l.next(Some("9.1.0")), l.next(None), l.next(None)], [AGAIN[1], AGAIN[2], CHECK_EVERY]);
        // Another while one's looked for: afresh. One newer than was heard of will do.
        l.heard("9.3.0".into());
        assert_eq!(l.next(None), AGAIN[0]);
        l.heard("9.4.0".into());
        assert_eq!([l.next(None), l.next(Some("9.5.0"))], [AGAIN[0], CHECK_EVERY]);
        // (Never faster than one look in twenty seconds, whatever's said, and ten minutes at the most.)
        assert!(AGAIN.iter().all(|d| *d >= Duration::from_secs(20)) && CHECK_EVERY <= Duration::from_secs(600));
    }

    /// The updater's thread wakes as soon as the bell's rung, and not before its time otherwise.
    #[test]
    fn the_bell_wakes_the_updater() {
        let bell = Arc::new(Bell::default());
        let t = Instant::now();
        assert_eq!(bell.wait(Duration::from_millis(60)), None);
        assert!(t.elapsed() >= Duration::from_millis(55));
        let b = bell.clone();
        let ringer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            b.ring("9.9.9");
        });
        let t = Instant::now();
        assert_eq!(bell.wait(Duration::from_secs(30)).as_deref(), Some("9.9.9"));
        assert!(t.elapsed() < Duration::from_secs(5));
        ringer.join().unwrap();
        // Rung while nobody waited: heard at the next wait; and once.
        bell.ring("9.9.10");
        assert_eq!(bell.wait(Duration::from_secs(30)).as_deref(), Some("9.9.10"));
        assert_eq!(bell.wait(Duration::from_millis(5)), None);
    }

    fn updater(dir: &Path) -> Updater {
        Updater {
            status: Arc::new(Mutex::new(Status::Idle)),
            repaint: Arc::new(|| {}),
            dir: dir.to_path_buf(),
            check_lock: Arc::default(),
            checking: Arc::default(),
            answers: Arc::default(),
            bell: Arc::default(),
            landed: Arc::new(|_| {}),
            stale_said: Arc::default(),
            held: Arc::default(),
            trying: Arc::default(),
            untried: Arc::default(),
            tried: Arc::default(),
            opens: Arc::new(|_| true),
            asset: |m| m.windows.as_ref(),
        }
    }

    /// A website with one file on it, and how many times it's been asked for.
    fn website(file: Vec<u8>) -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        use std::io::{BufRead, Write};
        let web = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/pyr-setup.exe", web.local_addr().unwrap());
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n = asked.clone();
        std::thread::spawn(move || {
            for mut s in web.incoming().flatten() {
                let mut r = std::io::BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                while r.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                n.fetch_add(1, Ordering::SeqCst);
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", file.len()).and_then(|_| s.write_all(&file));
            }
        });
        (url, asked)
    }

    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let from = Instant::now();
        while !done() {
            assert!(from.elapsed() < Duration::from_secs(20), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// (0.16.29) Windows is asked about the very file that came, before it's ready to go in; turned away, it doesn't go in and it's kept in mind.
    /// From then on a release is tried there before it's offered: quietly, once a day, and the copy that was tried is the one that goes in. Let in or
    /// not, the release after it is tried first too.
    #[test]
    fn windows_is_asked_before_an_update_goes_in() {
        let dir = std::env::temp_dir().join(format!("pyr-asked-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file: Vec<u8> = (0..4_000u32).map(|i| (i * 7) as u8).collect();
        let (url, asked) = website(file.clone());
        let release = |v: &str, url: &str| Manifest { version: v.into(), windows: Some(Asset { url: url.into(), sha256: release::sha256_hex(&file), size: file.len() as u64 }), ..Default::default() };
        let lets_in = Arc::new(AtomicBool::new(false));
        let mut u = updater(&dir);
        let (yes, all) = (lets_in.clone(), file.clone());
        u.opens = Arc::new(move |p: &Path| {
            assert_eq!(std::fs::read(p).unwrap(), all, "it's asked about what came");
            yes.load(Ordering::SeqCst)
        });
        let got = || asked.load(Ordering::SeqCst);
        // An ordinary PC, as far as anybody knows: offered; pressed; got; and turned away.
        let one = release("99.1.0", &url);
        assert_eq!(u.apply(Ok(Some(one.clone())), false), Ok(Look::Offered("99.1.0".into())));
        assert_eq!(got(), 0, "nothing's tried where nothing's been turned away");
        u.download(one.clone());
        until("it's turned away", || !matches!(u.status(), Status::Downloading(..)));
        assert!(matches!(u.status(), Status::Held(v) if v == "99.1.0"), "{:?}", u.status());
        assert!(Held::read(&dir).is_some_and(|h| h.version == "99.1.0" && !h.let_in));
        *u.status.lock() = Status::Idle;
        assert_eq!(u.apply(Ok(Some(one.clone())), false), Ok(Look::Held("99.1.0".into())));
        assert_eq!(got(), 1, "not tried again for a while");
        assert!(matches!(u.status(), Status::Idle), "and there's no Update button for it");
        // They ask: it's tried again there and then. Not yet; then it's let in, and that copy goes in.
        assert_eq!(u.apply(Ok(Some(one.clone())), true), Ok(Look::Held("99.1.0".into())));
        lets_in.store(true, Ordering::SeqCst);
        assert_eq!(u.apply(Ok(Some(one.clone())), true), Ok(Look::Offered("99.1.0".into())));
        assert_eq!(got(), 3);
        assert!(matches!(u.status(), Status::Available(_)));
        u.download(one.clone());
        until("it's ready", || matches!(u.status(), Status::Ready(_)));
        assert_eq!(got(), 3, "the copy that was tried goes in");
        // The next release, on the same PC: tried before it's offered, though the last one was let in in the end.
        *u.status.lock() = Status::Idle;
        lets_in.store(false, Ordering::SeqCst);
        let two = release("99.2.0", &url);
        assert_eq!(u.apply(Ok(Some(two.clone())), false), Ok(Look::Held("99.2.0".into())));
        assert_eq!(got(), 4);
        assert!(matches!(u.status(), Status::Idle));
        // One that can't be got isn't Windows' doing, and isn't said to be; and by itself it's left alone for a while.
        let nowhere = release("99.3.0", "http://127.0.0.1:9/nothing");
        assert!(u.apply(Ok(Some(nowhere)), true).is_err_and(|e| e.contains("99.3.0") && !e.contains("Windows")));
        let three = release("99.3.0", &url);
        assert_eq!(u.apply(Ok(Some(three.clone())), false), Ok(Look::Trying("99.3.0".into())));
        assert_eq!(got(), 4);
        // While one's being tried, asking doesn't wait for it, and says so.
        let (hold, held_up) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
        let (h, up) = (hold.clone(), held_up.clone());
        u.opens = Arc::new(move |_| {
            up.store(true, Ordering::SeqCst);
            while h.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(2));
            }
            true
        });
        let (me, m) = (u.clone(), three.clone());
        let slow = std::thread::spawn(move || me.apply(Ok(Some(m)), true));
        until("it's being tried", || held_up.load(Ordering::SeqCst));
        assert_eq!(u.apply(Ok(Some(three)), true), Ok(Look::Trying("99.3.0".into())));
        hold.store(false, Ordering::SeqCst);
        assert_eq!(slow.join().unwrap(), Ok(Look::Offered("99.3.0".into())));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Only a Pyr newer than this one, and than what's on offer, has it look; none while an update's on its
    /// way in.
    #[test]
    fn what_a_server_says_only_has_it_look() {
        let u = updater(Path::new("nowhere"));
        let rung = |u: &Updater| u.bell.heard.lock().take();
        for old in ["", "0.0.1", current_version(), "not a version"] {
            u.heard_of(old);
            assert_eq!(rung(&u), None, "{old:?}");
        }
        u.heard_of("99.1.0");
        assert_eq!(rung(&u).as_deref(), Some("99.1.0"));
        let asset = Some(Asset { url: String::new(), sha256: String::new(), size: 1 });
        let m = Manifest { version: "99.1.0".into(), windows: asset.clone(), linux_deb: asset.clone(), linux: asset, ..Default::default() };
        *u.status.lock() = Status::Available(m);
        u.heard_of("99.1.0");
        assert_eq!(rung(&u), None, "it's on offer already");
        u.heard_of("99.2.0");
        assert_eq!(rung(&u).as_deref(), Some("99.2.0"));
        *u.status.lock() = Status::Downloading(1, 2);
        u.heard_of("99.3.0");
        assert_eq!(rung(&u), None, "one's on its way in");
    }

    /// Each release is told of once on a PC, however often Pyr starts; and what was kept before 0.16.25
    /// (when the newest file was signed) stays as it was.
    #[test]
    fn a_release_is_told_of_once() {
        let dir = std::env::temp_dir().join(format!("pyr-told-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(SEEN_FILE), r#"{"issued":1798012444}"#).unwrap();
        assert!(first_told(&dir, "99.1.0"));
        assert!(!first_told(&dir, "99.1.0") && !first_told(&dir, "99.0.9"));
        assert_eq!(Seen::read(&dir).issued, 1798012444);
        assert!(first_told(&dir, "99.1.1"));
        // (An older Pyr reads it all the same: what it doesn't know is passed over.)
        #[derive(Deserialize)]
        struct Before {
            issued: i64,
        }
        let b: Before = serde_json::from_slice(&std::fs::read(dir.join(SEEN_FILE)).unwrap()).unwrap();
        assert_eq!(b.issued, 1798012444);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn linux_install_checks_the_copy_it_installs() {
        // The script, with apt-get standing in: a matching package gets to "apt-get" (here a
        // stand-in that records its argument); a changed one stops with code 3 before it.
        let dir = std::env::temp_dir().join(format!("pyr-inst-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        let fake = dir.join("bin").join("apt-get");
        std::fs::write(&fake, format!("#!/bin/sh\ncp \"$3\" {}/installed.deb\n", dir.display())).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let pkg = dir.join("pyr.deb");
        std::fs::write(&pkg, b"the real package").unwrap();
        let path = format!("{}:{}", dir.join("bin").display(), std::env::var("PATH").unwrap_or_default());
        // Both ways it runs: the package's own copy, and the same script given to sh.
        let helper = concat!(env!("CARGO_MANIFEST_DIR"), "/../../installer/linux/install-update");
        for packaged in [true, false] {
            let run = |sha: &str| {
                let mut cmd = if packaged {
                    std::process::Command::new(helper)
                } else {
                    let mut c = std::process::Command::new("/bin/sh");
                    c.args(["-c", LINUX_INSTALL, "pyr-update"]);
                    c
                };
                cmd.env("PATH", &path).arg(&pkg).arg(sha).status().unwrap()
            };
            let _ = std::fs::remove_file(dir.join("installed.deb"));
            assert_eq!(run(&release::sha256_hex(b"something else")).code(), Some(3), "packaged: {packaged}");
            assert!(!dir.join("installed.deb").exists());
            assert!(run(&release::sha256_hex(b"the real package")).success(), "packaged: {packaged}");
            assert_eq!(std::fs::read(dir.join("installed.deb")).unwrap(), b"the real package");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_slow_connection_has_time_to_download_an_update() {
        // 55 MB at 50 kB/s is 1,100 seconds.
        assert!(download_time(55_000_000) >= Duration::from_secs(1_100));
        assert!(download_time(0) >= Duration::from_secs(60));
    }

    #[test]
    fn answers_go_to_whoever_asked() {
        let u = updater(&std::env::temp_dir());
        *u.answers.lock() = vec![(Asker::Tray, Checked::UpToDate), (Asker::Window, Checked::Found("9.9.9".into())), (Asker::Tray, Checked::Failed("offline".into()))];
        assert_eq!(u.take_answers(Asker::Tray), vec![Checked::UpToDate, Checked::Failed("offline".into())]);
        assert_eq!(u.take_answers(Asker::Tray), vec![]);
        assert_eq!(u.take_answers(Asker::Window), vec![Checked::Found("9.9.9".into())]);
    }

    #[test]
    fn an_old_or_stale_release_file_is_not_believed() {
        let dir = std::env::temp_dir().join(format!("pyr-seen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let m = |issued, expires| Manifest { version: "0.8.0".into(), issued, expires, ..Default::default() };
        // The current one is believed, and remembered.
        assert!(believe(&m(1_000, 9_000), &dir, 2_000).is_ok());
        // An older one served later (the website replaying it) isn't, nor is one past its date.
        assert!(believe(&m(500, 9_000), &dir, 2_000).is_err());
        assert!(believe(&m(0, 0), &dir, 2_000).is_err(), "nor an undated one, once a dated one was seen");
        assert!(believe(&m(1_000, 9_000), &dir, 9_500).is_err());
        // A newer one is, and then the old one is out for good.
        assert!(believe(&m(3_000, 9_000), &dir, 4_000).is_ok());
        assert!(believe(&m(1_000, 9_000), &dir, 4_000).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn downloads_go_to_a_new_private_folder() {
        let a = private_dir().unwrap();
        let b = private_dir().unwrap();
        assert_ne!(a, b);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&a).unwrap().permissions().mode() & 0o777, 0o700);
        }
        // A file swapped after the check is never installed.
        let f = a.join("pyr-9.9.9.deb");
        std::fs::write(&f, b"real").unwrap();
        let good = release::sha256_hex(b"real");
        std::fs::write(&f, b"evil").unwrap();
        assert!(install(&Fetched::Whole(f, good), "9.9.9").unwrap_err().contains("changed"));
        let _ = std::fs::remove_dir_all(a);
        let _ = std::fs::remove_dir_all(b);
    }

    #[test]
    fn old_downloads_are_cleaned_up_but_nothing_else() {
        let base = std::env::temp_dir().join(format!("pyr-clean-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("pyr-update-0123abcd")).unwrap();
        std::fs::write(base.join("pyr-update-0123abcd").join("pyr-9.9.9.exe"), b"x").unwrap();
        std::fs::create_dir_all(base.join("pyr-update")).unwrap();
        std::fs::create_dir_all(base.join("someone-else")).unwrap();
        std::fs::write(base.join("pyr-update-file"), b"not a folder").unwrap();
        // Too new to touch yet.
        clean_old_downloads(&base, Duration::from_secs(3600));
        assert!(base.join("pyr-update-0123abcd").exists());
        // Old enough: our folders go, everything else stays.
        clean_old_downloads(&base, Duration::ZERO);
        assert!(!base.join("pyr-update-0123abcd").exists());
        assert!(!base.join("pyr-update").exists());
        assert!(base.join("someone-else").exists());
        assert!(base.join("pyr-update-file").exists());
        #[cfg(unix)]
        {
            // A link named like ours is left alone, and so is what it points at.
            std::os::unix::fs::symlink(base.join("someone-else"), base.join("pyr-update-link")).unwrap();
            clean_old_downloads(&base, Duration::ZERO);
            assert!(base.join("someone-else").exists());
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
