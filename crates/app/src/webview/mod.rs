//! A web page that plays in Pyr's window (0.16.26): YouTube's own player, for `tube`.
//!
//! The page is run by the browser the PC has already, in processes of its own, with no window: what it draws
//! is taken off it as pictures, which are shown like any video in Pyr. So it scrolls with the chat, Pyr's menus
//! and windows go over it and a skin's corners fit it, which a window laid over Pyr's wouldn't do. The mouse is
//! passed on to it, and it says which cursor it'd have.
//!
//! On Windows that's WebView2, the part of a browser that comes with Windows (`windows`). On Linux it's a browser
//! made of Chromium, if the PC has one (0.16.27, `linux`), with a screen of its own to draw on (`screen`) and a
//! door to talk through (`door`). Where there's neither, a link opens in the browser as it always did.
//!
//! The page is Pyr's own, given to the browser here (nothing's asked of pyr.gg), with YouTube's player in it as any
//! website has it: that's how YouTube wants it done, and how it knows who's showing the video. Nothing's kept of
//! what it does: it's in a folder that goes when it's closed. It can go nowhere else: a link in it opens in the
//! browser.
//!
//! Or it's an app's (0.17.0, `studio`): its files, given to the browser from here too, and sealed. Nothing it does
//! gets out of it: not to the internet, but for the sites it says it uses, nor to anything on this PC or the network
//! it's on. That's held three times over: the browser's told which addresses its page may ask for (`App::policy`), every
//! other one is behind a proxy that isn't there (`App::flags`), and it has no way of its own around that. What it's to
//! know and do goes through `pyr` in its scripts, which is Pyr's to answer (`App::bridge`).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use eframe::egui;
use parking_lot::Mutex;

pub mod keys;
#[cfg(windows)]
#[path = "windows.rs"]
mod own;
#[cfg(target_os = "linux")]
mod door;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod own;
#[cfg(target_os = "linux")]
mod screen;

/// The page's own address (`PAGE_AT` answers with the page it was opened with, and nothing else there does).
#[cfg(windows)]
pub const PAGE_AT: &str = "https://pyr.gg/player";

/// The name the browser's folders start with, among the temporary ones.
const FOLDER: &str = "pyr-web-";

/// A new folder for what the browser keeps while it's open, for nobody else to look into.
fn folder() -> std::io::Result<PathBuf> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    sweep();
    loop {
        let f = std::env::temp_dir().join(format!("{FOLDER}{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        #[cfg_attr(windows, allow(unused_mut))]
        let mut new = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
        match new.create(&f) {
            // (One of that name that isn't ours: the next, then.)
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            made => return made.map(|()| f),
        }
    }
}

/// Takes away the folders a Pyr that was stopped left behind: never one of a Pyr that's still running, this or
/// another.
pub fn sweep() {
    for f in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        if whose(&f.file_name().to_string_lossy()).is_some_and(|pid| !own::running(pid)) {
            let _ = std::fs::remove_dir_all(f.path());
        }
    }
}

/// Which program a folder is of, by its name, if it's one of these.
fn whose(name: &str) -> Option<u32> {
    name.strip_prefix(FOLDER)?.split('-').next()?.parse().ok()
}

/// How many are open, or still closing: each has a thread, which ends once its browser and its folder are gone.
static OPEN: AtomicUsize = AtomicUsize::new(0);

/// One of those.
struct Going;

impl Going {
    fn new() -> Self {
        OPEN.fetch_add(1, Ordering::AcqRel);
        Self
    }
}

impl Drop for Going {
    fn drop(&mut self) {
        OPEN.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Pyr's closing: the ones that were closed get this long to be gone. (What's left goes when Pyr's next opened.)
pub fn settle(most: Duration) {
    let t = Instant::now();
    while OPEN.load(Ordering::Acquire) > 0 && t.elapsed() < most {
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(windows)]
pub use own::close_open;

/// How big its picture is, in pixels, and how many of them go to one of the page's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub w: u32,
    pub h: u32,
    pub scale: f32,
}

/// What the mouse did over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mouse {
    Move,
    Down,
    /// Pressed again, soon after and in the same place.
    Twice,
    Up,
    Leave,
}

/// A key, as a page is told of one: its name and its place on the keyboard ("a", "KeyA"), Windows' number for it, and
/// what it writes, if it's one that writes by itself (Enter does; a letter comes as `Do::Type`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub key: String,
    pub code: &'static str,
    pub number: u32,
    pub writes: String,
    pub down: bool,
    pub again: bool,
    /// Alt 1, Ctrl 2, Shift 8, as a browser counts them.
    pub with: u32,
}

/// What it's told.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Size(Size),
    /// Where in its picture, in pixels, and whether the button's held.
    Mouse(Mouse, i32, i32, bool),
    /// The right button, down or up.
    Right(bool, i32, i32),
    /// The wheel over a place in it: how far across and down, in notches.
    Wheel(f32, f32, i32, i32),
    Key(Key),
    /// Words written where its cursor is.
    Type(String),
    /// Its page from the start, with the files it has now.
    Again,
    /// A line of the page's own language, run in it.
    Run(String),
    /// Whether anyone can see it (it plays on, but no pictures are taken).
    Watched(bool),
    /// Its page is there: where that has nothing of its own behind it, it's white, as in any browser. (Black till then, which is how it's known that there's no page yet.
    /// Left at that, whoever began with a heading and no colors had black on black.)
    White,
    /// (To see what becomes of one whose thread is held up, as it may be in the browser.)
    #[cfg(test)]
    Stuck(std::time::Duration),
}

/// What it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// The page's own words (`tell(...)` in it).
    Words(String),
    /// Its full screen button: on, or off again.
    Full(bool),
    /// A link of its that opens elsewhere. (Empty where the browser doesn't say which: on Linux.)
    Link(String),
    /// It's over, and why.
    Over(String),
}

/// What's shown.
pub enum Page {
    /// Pyr's own page: HTML.
    Own(String),
    /// An app, whose files may be others by the time they're asked for (`Web::anew`).
    App(Arc<Mutex<App>>),
}

/// An app's files, and what it may do.
pub struct App {
    /// By path (`index.html` is where it starts): how the browser's told what it is, and its bytes.
    pub files: std::collections::HashMap<String, (&'static str, Vec<u8>)>,
    /// A script that's run before anything of its own: `pyr`. ([`TELL`] is how it speaks to Pyr.)
    pub bridge: String,
    /// The sites it may reach.
    pub sites: Vec<String>,
    pub sound: bool,
}

pub use own::TELL;

/// What no page of an app's may use of the PC's, nor any that's in it: told with everything it's given. (It hasn't to ask for most of these: at any click it could
/// put something else in what was copied, or have the browser's own box ask which screen to share. An outside reader, Dec 25.)
pub const NOT_THESE: &str = "Permissions-Policy: camera=(), microphone=(), display-capture=(), geolocation=(), clipboard-read=(), clipboard-write=(), payment=(), usb=(), serial=(), hid=(), bluetooth=(), midi=(), idle-detection=(), local-fonts=(), screen-wake-lock=(), publickey-credentials-get=(), window-management=()";

/// Where a proxy would be that isn't: nothing listens there, and nothing may (it's the port for throwing things away).
const NOWHERE: &str = "http://127.0.0.1:9";

impl App {
    /// The sites it may go to: by name, whatever else has been written there. (They're put into what the page's browser is told, and what it's started with: "*"
    /// was all of the internet, and one with a space in it a switch of the browser's.)
    fn out(&self) -> impl Iterator<Item = &String> {
        self.sites.iter().filter(|s| pyr_proto::made::valid_site(s))
    }

    /// Which addresses its page may ask for anything (as a browser's told: a content security policy). `here`: its own.
    pub fn policy(&self, here: &str) -> String {
        let sites: String = self.out().map(|s| format!(" https://{s} wss://{s}")).collect();
        let pictures: String = self.out().map(|s| format!(" https://{s}")).collect();
        format!(
            "default-src 'none'; script-src {here} 'unsafe-inline' 'unsafe-eval' blob:; style-src {here} 'unsafe-inline'; img-src {here} data: blob:{pictures}; \
             media-src {here} data: blob:{pictures}; font-src {here} data:; connect-src {here} data: blob:{sites}; worker-src {here} blob:; frame-src {here} blob: data:; \
             form-action 'none'; base-uri {here}; webrtc 'block'"
        )
    }

    /// What its browser's started with: every address goes to a proxy that isn't there, this PC's own too, but the sites'.
    pub fn flags(&self) -> Vec<String> {
        // (By https alone, and at its own door: by name on any other, a site's name could lead to the router, or to something on this PC.)
        let past: String = self.out().map(|s| format!(";https://{s}:443;wss://{s}:443")).collect();
        let mut v = vec![
            format!("--proxy-server={NOWHERE}"),
            format!("--proxy-bypass-list=<-loopback>{past}"),
            "--force-webrtc-ip-handling-policy=disable_non_proxied_udp".to_string(),
            "--dns-prefetch-disable".to_string(),
        ];
        if !self.sound {
            v.push("--mute-audio".to_string());
        }
        v
    }

    /// A file of it, by what it's asked for as (`/art/a.png?1`): how it's told what it is, and its bytes. A page of it
    /// comes with the bridge as the first thing in it (and `more`, before that). `word`: what goes in [`TELL`] for `{word}`, and nowhere else: a word game of
    /// the person's own may well have a `${word}` in it, or their name or what they've saved.
    pub fn file(&self, asked: &str, more: &str, word: Option<&str>) -> Option<(&'static str, Vec<u8>)> {
        let path = asked.split(['?', '#']).next()?.trim_start_matches('/');
        let path = if path.is_empty() { "index.html" } else { path };
        let (mime, b) = self.files.get(path)?;
        if !mime.starts_with("text/html") {
            return Some((mime, b.clone()));
        }
        let at = after_doctype(b);
        // (The first there is in the bridge is the one in `TELL`: `page.js` has that before anything of anybody's.)
        let bridge = word.map_or_else(|| self.bridge.clone(), |w| self.bridge.replacen("{word}", w, 1));
        Some((mime, [&b[..at], more.as_bytes(), b"<script>", bridge.as_bytes(), b"</script>", &b[at..]].concat()))
    }

    /// How many rows of a page of it as the browser has it are Pyr's, before its own go on.
    fn rows_before(&self) -> u32 {
        (self.bridge.matches('\n').count() + own::ROWS) as u32
    }
}

/// Where a page goes on after what says it's one (`<!doctype html>`): that has to stay the first thing in it.
fn after_doctype(page: &[u8]) -> usize {
    let start = page.iter().position(|b| !b.is_ascii_whitespace() && !matches!(b, 0xef | 0xbb | 0xbf)).unwrap_or(0);
    let is = page[start..].get(..9).is_some_and(|w| w.eq_ignore_ascii_case(b"<!doctype"));
    if is { page[start..].iter().position(|b| *b == b'>').map_or(0, |n| start + n + 1) } else { 0 }
}

/// What the two sides share.
struct Shared {
    texture: eframe::video::Texture,
    ctx: egui::Context,
    now: Mutex<Now>,
}

/// What a page has said that nobody's asked for yet: no more of it than this is kept (messages, and letters in all). A page
/// that says more than Pyr can hear has only itself to blame, and mustn't fill the PC's memory with it.
const UNHEARD: (usize, usize) = (5_000, 24_000_000);
/// The longest thing it can say (what it saves is 1 MB at most, written as it's written here), and how much is heard at once: the window hears it, and has the rest
/// of Pyr to draw.
const LONGEST: usize = 3_000_000;
const AT_ONCE: (usize, usize) = (400, 3_000_000);

#[derive(Default)]
struct Now {
    said: Vec<Said>,
    /// How many letters that is.
    letters: usize,
    cursor: egui::CursorIcon,
    /// Its last picture, and how many there have been.
    picture: Option<Arc<Taken>>,
    pictures: u64,
    /// It begins (again): till then a black picture isn't put up, as there's no page on it yet; and the last of those, in case that's what the page is.
    begins: Option<Instant>,
    black: Option<Arc<Taken>>,
}

/// How long a page has to show something, before it's taken for a black one.
#[cfg(not(test))]
const BLACK: Duration = Duration::from_millis(2500);
#[cfg(test)]
const BLACK: Duration = Duration::from_millis(150);

impl Now {
    /// What it's said, as much of it as is heard at once, the first of it first.
    fn some(&mut self) -> Vec<Said> {
        let (mut many, mut letters) = (0, 0);
        for s in &self.said {
            let long = if let Said::Words(w) | Said::Link(w) = s { w.len() } else { 0 };
            if many > 0 && (many >= AT_ONCE.0 || letters + long > AT_ONCE.1) {
                break;
            }
            (many, letters) = (many + 1, letters + long);
        }
        self.letters = self.letters.saturating_sub(letters);
        self.said.drain(..many).collect()
    }
}

impl Shared {
    fn say(&self, s: Said) {
        let mut n = self.now.lock();
        if let Said::Words(w) | Said::Link(w) = &s {
            if w.len() > LONGEST || n.said.len() >= UNHEARD.0 || n.letters + w.len() > UNHEARD.1 {
                return;
            }
            n.letters += w.len();
        }
        n.said.push(s);
        drop(n);
        self.ctx.request_repaint();
    }

    fn cursor(&self, c: egui::CursorIcon) {
        let mut n = self.now.lock();
        if std::mem::replace(&mut n.cursor, c) != c {
            drop(n);
            self.ctx.request_repaint();
        }
    }

    /// Its page is on its way.
    fn begin(&self) {
        let mut n = self.now.lock();
        (n.begins, n.black) = (Some(Instant::now() + BLACK), None);
    }

    /// Its next picture: on the window at the next paint, without laying anything out again.
    fn picture(&self, w: u32, h: u32, pixels: impl Into<Arc<Vec<u8>>>) {
        let taken = Arc::new(Taken { size: [w, h], pixels: pixels.into() });
        let mut n = self.now.lock();
        if let Some(till) = n.begins {
            let now = Instant::now();
            if till > now && taken.black() {
                n.black = Some(taken);
                drop(n);
                self.ctx.request_repaint_after(till - now);
                return;
            }
            (n.begins, n.black) = (None, None);
        }
        self.put(n, taken);
    }

    /// Its last picture that's been put up. (It's been black for so long that that's what it is.)
    fn shown(&self) -> Option<(egui::TextureId, [u32; 2])> {
        let mut n = self.now.lock();
        if n.begins.is_some_and(|t| t <= Instant::now()) {
            n.begins = None;
            if let Some(black) = n.black.take() {
                self.put(n, black);
                n = self.now.lock();
            }
        }
        n.picture.as_ref().map(|p| (self.texture.id(), p.size))
    }

    fn put(&self, mut n: parking_lot::MutexGuard<'_, Now>, taken: Arc<Taken>) {
        let size = taken.size;
        self.texture.put(taken.clone());
        n.pictures += 1;
        // (The first, or one of another size: what's around it may change too.)
        if n.picture.replace(taken).is_some_and(|was| was.size == size) {
            eframe::again::now();
        } else {
            self.ctx.request_repaint();
        }
    }
}

/// A picture taken off it: red, green, blue and opacity for each pixel.
struct Taken {
    size: [u32; 2],
    pixels: Arc<Vec<u8>>,
}

impl Taken {
    /// Nothing but black. (Known at its first pixel that isn't.)
    fn black(&self) -> bool {
        self.pixels.chunks_exact(4).all(|p| p[..3] == [0, 0, 0])
    }
}

impl eframe::video::Frame for Taken {
    fn picture(&self) -> eframe::video::Picture<'_> {
        eframe::video::Picture::Rgba { size: self.size, pixels: &self.pixels }
    }

    fn rgba(&self) -> Vec<u8> {
        self.pixels.to_vec()
    }
}

/// A page that's open. It's closed when this is dropped.
pub struct Web {
    shared: Arc<Shared>,
    own: own::Own,
    app: Option<Arc<Mutex<App>>>,
    /// See `rows_before`: counted once. (What's put before a page changes as it's begun again, and never how many rows that is.)
    rows: std::sync::OnceLock<u32>,
}

/// The tests that have one open for long, one at a time: some look at what's left behind once they're all gone.
#[cfg(test)]
pub(crate) static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Whether this PC can (asked once; it takes a millisecond).
pub fn can() -> bool {
    static CAN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CAN.get_or_init(own::can)
}

impl Web {
    /// Opens `page` (HTML; `tell("...")` in it is heard here as `Said::Words`, and `{origin}` in it is where it's
    /// from, as a link writes it).
    pub fn open(ctx: &egui::Context, page: String, size: Size) -> Self {
        let page = page.replace("{tell}", own::TELL);
        // (On Linux it's known once the door's open.)
        #[cfg(windows)]
        let page = page.replace("{origin}", "https%3A%2F%2Fpyr.gg");
        Self::show(ctx, Page::Own(page), size)
    }

    /// Opens an app.
    pub fn app(ctx: &egui::Context, app: App, size: Size) -> Self {
        Self::show(ctx, Page::App(Arc::new(Mutex::new(app))), size)
    }

    fn show(ctx: &egui::Context, page: Page, size: Size) -> Self {
        let shared = Arc::new(Shared { texture: Default::default(), ctx: ctx.clone(), now: Mutex::default() });
        let app = if let Page::App(a) = &page { Some(a.clone()) } else { None };
        shared.begin();
        let own = own::Own::open(page, size, shared.clone());
        Self { shared, own, app, rows: Default::default() }
    }

    /// The same app from the start, with other files. False when it has to be opened anew for that: what it may reach
    /// and whether it's heard are its browser's from when that was started.
    pub fn anew(&self, app: App) -> bool {
        let Some(it) = &self.app else { return false };
        let mut now = it.lock();
        if now.sites != app.sites || now.sound != app.sound {
            return false;
        }
        *now = app;
        drop(now);
        self.does(Do::Again);
        true
    }

    /// The same app from the start, with another script before it (`ended`: its browser has, so there's to be a new one).
    pub fn restart(&mut self, ctx: &egui::Context, bridge: String, size: Size, ended: bool) {
        let Some(app) = self.app.clone() else { return };
        app.lock().bridge = bridge;
        if ended {
            *self = Self::show(ctx, Page::App(app), size);
        } else {
            self.does(Do::Again);
        }
    }

    /// The same, whatever it's at now: in a browser of its own.
    pub fn afresh(&mut self, bridge: String, size: Size) {
        let ctx = self.shared.ctx.clone();
        self.restart(&ctx, bridge, size, true);
    }

    pub fn does(&self, what: Do) {
        if what == Do::Again {
            self.shared.begin();
        }
        self.own.does(what);
    }

    /// How many rows of an app's page as the browser counts them are Pyr's own.
    pub fn rows_before(&self) -> u32 {
        *self.rows.get_or_init(|| self.app.as_ref().map_or(0, |a| a.lock().rows_before()))
    }

    /// What it's said since this was last asked.
    pub fn said(&self) -> Vec<Said> {
        let mut n = self.shared.now.lock();
        let now = n.some();
        // (The rest next time, and there is one.)
        if !n.said.is_empty() {
            self.shared.ctx.request_repaint();
        }
        now
    }

    /// Its last picture's pixels (red, green, blue, opacity) and size. (One that's black is held back from the window for a while, as there may be no page yet: whoever asks
    /// here knows there is one, and it's what the page is. An AI was shown the version before as the one it had just made: a dark page with nothing on it.)
    pub fn pixels(&self) -> Option<([u32; 2], Arc<Vec<u8>>)> {
        let n = self.shared.now.lock();
        n.black.as_ref().or(n.picture.as_ref()).map(|p| (p.size, p.pixels.clone()))
    }

    /// How many pictures there have been.
    pub fn pictures(&self) -> u64 {
        self.shared.now.lock().pictures
    }

    /// Its picture and that one's size, once there's one.
    pub fn picture(&self) -> Option<(egui::TextureId, [u32; 2])> {
        self.shared.shown()
    }

    /// Its last picture put on its texture again: the graphics card was opened anew, with nothing on it. (One
    /// that's paused has no next.)
    pub fn again(&self) {
        if let Some(p) = self.shared.now.lock().picture.clone() {
            self.shared.texture.put(p);
        }
    }

    pub fn cursor(&self) -> egui::CursorIcon {
        self.shared.now.lock().cursor
    }
}

/// Blue, green, red (as Windows draws) made red, green, blue, a row of `w` pixels at a time out of rows that
/// are `pitch` bytes apart. Whole: a page has no see-through parts here.
#[cfg(any(windows, test))]
fn turned(from: &[u8], w: usize, h: usize, pitch: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    for (row, to) in from.chunks(pitch).zip(out.chunks_exact_mut(w * 4)) {
        for (p, q) in row[..w * 4].chunks_exact(4).zip(to.chunks_exact_mut(4)) {
            let v = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
            q.copy_from_slice(&((v & 0x0000_ff00) | (v >> 16 & 0xff) | (v & 0xff) << 16 | 0xff00_0000).to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The black there is before a page is on its window isn't put up; an app that begins again keeps its last picture till there's another; and a page that's
    /// really black is, once it's had time to be anything else.
    #[test]
    fn whats_black_before_its_page_is_there_isnt_shown() {
        let it = Shared { texture: Default::default(), ctx: Default::default(), now: Mutex::default() };
        let of = |c: [u8; 4]| c.repeat(6);
        let black = [0, 0, 0, 255];
        it.begin();
        it.picture(3, 2, of(black));
        assert_eq!(it.shown(), None);
        it.picture(3, 2, [of(black), vec![9, 0, 0, 255]].concat()[4..].to_vec());
        assert_eq!((it.shown().map(|p| p.1), it.now.lock().pictures), (Some([3, 2]), 1));
        // (It's been there: whatever's black after that is its own.)
        it.picture(3, 2, of(black));
        assert_eq!(it.now.lock().pictures, 2);
        it.picture(3, 2, of([1, 2, 3, 255]));
        it.begin();
        it.picture(3, 2, of(black));
        assert_eq!(it.now.lock().picture.as_ref().unwrap().pixels[0], 1, "the last one, while it begins again");
        assert!(it.now.lock().black.is_some(), "and the black one's there for whoever asks what it is now");
        std::thread::sleep(BLACK + Duration::from_millis(30));
        assert!(it.shown().is_some());
        let n = it.now.lock();
        assert_eq!((n.picture.as_ref().unwrap().pixels[0], n.pictures), (0, 4), "and black, if that's all it is");
    }

    #[test]
    fn folders_of_a_pyr_thats_running_are_left_alone() {
        assert_eq!((whose("pyr-web-1234-0"), whose("pyr-web-x-0"), whose("something-1234")), (Some(1234), None, None));
        assert!(own::running(std::process::id()));
        // One of a Pyr that has ended, one of this one's, and one that's something else's.
        let mut done = std::process::Command::new(if cfg!(windows) { "whoami" } else { "true" }).stdout(std::process::Stdio::null()).spawn().unwrap();
        let pid = done.id();
        done.wait().unwrap();
        assert!(!own::running(pid));
        let there = [format!("{FOLDER}{pid}-7"), format!("{FOLDER}{}-7000", std::process::id()), format!("pyr-webs-{pid}-7")].map(|n| std::env::temp_dir().join(n));
        there.iter().for_each(|f| std::fs::create_dir_all(f.join("in it")).unwrap());
        let mine = folder().unwrap();
        assert_eq!([&there[0], &there[1], &there[2], &mine].map(|f| f.exists()), [false, true, true, true]);
        let next = folder().unwrap();
        assert_ne!(next, mine);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&mine).unwrap().permissions()) & 0o777, 0o700);
        for f in [there[1].clone(), there[2].clone(), mine, next] {
            let _ = std::fs::remove_dir_all(f);
        }
    }

    /// A page that never stops talking doesn't fill the PC's memory, and that it's over is heard all the same.
    #[test]
    fn a_page_is_heard_so_far_and_no_further() {
        let s = Shared { texture: Default::default(), ctx: egui::Context::default(), now: Mutex::default() };
        for _ in 0..UNHEARD.0 + 50 {
            s.say(Said::Words("hello".into()));
        }
        s.say(Said::Over("it ended".into()));
        // (One hold of it for both: asked for twice in one line, the second waited for the first for good.)
        let said = std::mem::take(&mut s.now.lock().said);
        assert_eq!((said.len(), said.last().cloned()), (UNHEARD.0 + 1, Some(Said::Over("it ended".into()))));
        let s = Shared { texture: Default::default(), ctx: egui::Context::default(), now: Mutex::default() };
        for _ in 0..40 {
            s.say(Said::Words("a".repeat(1_000_000)));
        }
        s.say(Said::Words("a".repeat(LONGEST + 1)));
        assert_eq!(s.now.lock().said.len(), UNHEARD.1 / 1_000_000);
        // Heard a little at a time, all of it in the end, and there's room for more as it is.
        let (mut heard, mut turns) = (0, 0);
        while heard < UNHEARD.1 / 1_000_000 {
            let some = s.now.lock().some();
            assert!((1..=3).contains(&some.len()), "{} at once", some.len());
            (heard, turns) = (heard + some.len(), turns + 1);
        }
        assert!(turns >= 8 && s.now.lock().letters == 0);
        (0..1_000).for_each(|n| s.say(Said::Words(n.to_string())));
        let first = s.now.lock().some();
        assert_eq!((first.len(), first.last().cloned()), (AT_ONCE.0, Some(Said::Words((AT_ONCE.0 - 1).to_string()))));
    }

    /// Only sites it may go to are put into what its browser's told and what that's started with, whatever's been written where they go: nothing that's more than a
    /// name, and by https alone.
    #[test]
    fn a_site_is_a_name_and_no_more() {
        let app = |sites: &[&str]| App { files: Default::default(), bridge: String::new(), sites: sites.iter().map(|s| s.to_string()).collect(), sound: false };
        let a = app(&["api.example.org", "*", "a.org http://*", "b.org --no-sandbox", "--gpu-launcher=calc.exe", "192.168.1.1", "c.org;*"]);
        let (policy, flags) = (a.policy("https://app.pyr.gg"), a.flags().join(" "));
        assert!(policy.contains("https://api.example.org wss://api.example.org"), "{policy}");
        for no in ["*", "http://*", "sandbox", "calc", "192.168", "c.org", "b.org"] {
            assert!(!policy.contains(no) && !flags.contains(no), "{no}: {policy} {flags}");
        }
        assert!(flags.contains("--proxy-bypass-list=<-loopback>;https://api.example.org:443;wss://api.example.org:443 "), "{flags}");
        assert_eq!(app(&["*"]).flags(), app(&[]).flags());
    }

    #[test]
    fn colors_come_out_the_right_way_round() {
        // Two rows of two pixels, with three bytes after each that aren't part of it.
        let mut from = Vec::new();
        for row in [[[1u8, 2, 3, 4], [5, 6, 7, 8]], [[9, 10, 11, 12], [13, 14, 15, 16]]] {
            from.extend(row.concat());
            from.extend([99, 99, 99]);
        }
        assert_eq!(turned(&from, 2, 2, 11), [3, 2, 1, 255, 7, 6, 5, 255, 11, 10, 9, 255, 15, 14, 13, 255]);
    }
}
