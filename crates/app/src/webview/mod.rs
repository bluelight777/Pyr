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

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use eframe::egui;
use parking_lot::Mutex;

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

/// What it's told.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Size(Size),
    /// Where in its picture, in pixels, and whether the button's held.
    Mouse(Mouse, i32, i32, bool),
    /// A line of the page's own language, run in it.
    Run(String),
    /// Whether anyone can see it (it plays on, but no pictures are taken).
    Watched(bool),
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

/// What the two sides share.
struct Shared {
    texture: eframe::video::Texture,
    ctx: egui::Context,
    now: Mutex<Now>,
}

#[derive(Default)]
struct Now {
    said: Vec<Said>,
    cursor: egui::CursorIcon,
    /// Its last picture, and how many there have been.
    picture: Option<Arc<Taken>>,
    pictures: u64,
}

impl Shared {
    fn say(&self, s: Said) {
        self.now.lock().said.push(s);
        self.ctx.request_repaint();
    }

    fn cursor(&self, c: egui::CursorIcon) {
        let mut n = self.now.lock();
        if std::mem::replace(&mut n.cursor, c) != c {
            drop(n);
            self.ctx.request_repaint();
        }
    }

    /// Its next picture: on the window at the next paint, without laying anything out again.
    fn picture(&self, w: u32, h: u32, pixels: impl Into<Arc<Vec<u8>>>) {
        let taken = Arc::new(Taken { size: [w, h], pixels: pixels.into() });
        self.texture.put(taken.clone());
        let mut n = self.now.lock();
        n.pictures += 1;
        // (The first, or one of another size: what's around it may change too.)
        if n.picture.replace(taken).is_some_and(|was| was.size == [w, h]) {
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
}

/// Whether this PC can (asked once; it takes a millisecond).
pub fn can() -> bool {
    static CAN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CAN.get_or_init(own::can)
}

impl Web {
    /// Opens `page` (HTML; `tell("...")` in it is heard here as `Said::Words`, and `{origin}` in it is where it's
    /// from, as a link writes it).
    pub fn open(ctx: &egui::Context, page: String, size: Size) -> Self {
        let shared = Arc::new(Shared { texture: Default::default(), ctx: ctx.clone(), now: Mutex::default() });
        let page = page.replace("{tell}", own::TELL);
        // (On Linux it's known once the door's open.)
        #[cfg(windows)]
        let page = page.replace("{origin}", "https%3A%2F%2Fpyr.gg");
        let own = own::Own::open(page, size, shared.clone());
        Self { shared, own }
    }

    pub fn does(&self, what: Do) {
        self.own.does(what);
    }

    /// What it's said since this was last asked.
    pub fn said(&self) -> Vec<Said> {
        std::mem::take(&mut self.shared.now.lock().said)
    }

    /// Its picture and that one's size, once there's one.
    pub fn picture(&self) -> Option<(egui::TextureId, [u32; 2])> {
        self.shared.now.lock().picture.as_ref().map(|p| (self.shared.texture.id(), p.size))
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
