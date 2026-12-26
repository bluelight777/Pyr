//! A browser the PC has, in Pyr's window: a page's pictures, its sounds, and the mouse for it (see the module above).
//!
//! No part of a browser comes with Linux as one does with Windows, but many PCs have a browser that's made of
//! Chromium (Chromium itself, Chrome, Brave, Edge, Vivaldi). One of those is opened on the page by itself, with a
//! folder of its own, so it has nothing to do with the one that's in use. It's an ordinary browser, and nothing
//! steers it: its window's on a screen of its own (`screen`), whose pictures come here and whose mouse is Pyr's,
//! and the page itself says how it goes, through a door that's only for it (`door`). (Steered by its developers'
//! tools instead, with no window, it was simpler; but YouTube takes a browser like that for a robot, and stops the
//! video after three quarters of a minute.)

use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, mpsc};
use std::time::{Duration, Instant};

use eframe::egui::CursorIcon;
use wayland_protocols::wp::cursor_shape::v1::server::wp_cursor_shape_device_v1::Shape;

use super::door::{Came, Door};
use super::screen::{Cursor, Hand, Screen, Seen};
use super::{Do, Going, Key, Mouse, Page, Said, Shared, Size, folder, keys};

pub use super::door::{ROWS, TELL};

/// The browsers that can, by their programs' names.
const BROWSERS: &[&str] = &[
    "chromium",
    "chromium-browser",
    "google-chrome-stable",
    "google-chrome",
    "brave",
    "brave-browser",
    "brave-browser-stable",
    "microsoft-edge-stable",
    "microsoft-edge",
    "vivaldi-stable",
    "vivaldi",
];
/// What it's started with. (A browser's own settings file can add to these, before them: the last one counts.)
const WORDS: &[&str] = &[
    "--ozone-platform=wayland",
    // (Its window's memory is all this screen can take: the processor draws it.)
    "--disable-gpu",
    // (Nothing of its own around the page, nor over it.)
    "--kiosk",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-extensions",
    "--disable-sync",
    "--disable-background-networking",
    "--disable-component-update",
    "--disable-breakpad",
    "--password-store=basic",
    // (Play was pressed in Pyr: the page needn't ask for a click of its own.)
    "--autoplay-policy=no-user-gesture-required",
    // (Its own menus and boxes, which aren't seen here: GTK or Qt would look for a desktop to show them on, and where
    // there's none by the usual name, on Hyprland or on X, Qt ends the browser.)
    "--ui-toolkit=fallback",
];
/// What says which desktop it's on: asked for its colors, that'd bring Qt in after all.
const DESKTOP: &[&str] = &["XDG_CURRENT_DESKTOP", "DESKTOP_SESSION", "KDE_FULL_SESSION", "GNOME_DESKTOP_SESSION_ID", "XDG_SESSION_DESKTOP"];
/// What Brave asks about on its first run, answered: nothing's told of how it's used.
const ANSWERED: &str = r#"{"brave":{"p3a":{"enabled":false,"notice_acknowledged":true},"stats":{"reporting_enabled":false}}}"#;
/// Once this many pictures in a row haven't been painted, Pyr's window is out of sight: on Wayland nothing else says
/// so. Then it needn't draw any, till the last one is painted, which is looked at this often.
const UNSEEN: u32 = 60;
const LOOK: Duration = Duration::from_millis(250);
/// The longest it may take to open the page.
const LONGEST: Duration = Duration::from_secs(20);

/// The first of them that's here. (Not a snap: one is kept from everything it needs here.)
fn browser() -> Option<&'static Path> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    let find = || {
        let dirs: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH")?).collect();
        BROWSERS.iter().flat_map(|b| dirs.iter().map(move |d| d.join(b))).find(|p| p.is_file() && !is_a_snap(p))
    };
    FOUND.get_or_init(find).as_deref()
}

fn is_a_snap(p: &Path) -> bool {
    if p.canonicalize().is_ok_and(|c| c.starts_with("/snap") || c.ends_with("snap")) {
        return true;
    }
    // (Ubuntu's chromium-browser is a script that starts one.)
    let mut head = Vec::new();
    std::fs::File::open(p).is_ok_and(|f| f.take(4096).read_to_end(&mut head).is_ok()) && head.starts_with(b"#!") && head.windows(6).any(|w| w == b"/snap/")
}

/// Whether there's one here.
pub fn can() -> bool {
    let there = browser();
    tracing::info!("web view: {}", there.map_or("no browser here that can".into(), |b| format!("by {}", b.display())));
    there.is_some()
}

enum Msg {
    Do(Do),
    Close,
}

/// A page that's open, from the window's side.
pub struct Own {
    to: mpsc::Sender<Msg>,
    /// Written to whenever there's something for it: it waits for that and for the browser at once.
    wake: Option<std::io::PipeWriter>,
}

impl Own {
    pub fn open(page: Page, size: Size, shared: Arc<Shared>) -> Self {
        let (to, from) = mpsc::channel();
        let told = shared.clone();
        let made = std::io::pipe().and_then(|(woken, wake)| {
            // (The window's never held up by it: a full pipe wakes it as well as one byte more would.)
            // SAFETY: a flag of a pipe of ours.
            if unsafe { libc::fcntl(wake.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) } < 0 {
                return Err(std::io::Error::last_os_error());
            }
            let going = Going::new();
            std::thread::Builder::new().name("pyr-web".into()).spawn(move || {
                let _going = going;
                let went = folder().and_then(|f| {
                    // (Whatever happens in there, the folder goes, and it's said that it's over.)
                    let run = std::panic::AssertUnwindSafe(|| run(page, size, &f, &from, woken, &shared));
                    let went = std::panic::catch_unwind(run).unwrap_or_else(|_| Err(std::io::Error::other("something went wrong in it")));
                    tidy(&f);
                    went
                });
                if let Err(e) = went {
                    tracing::warn!("web view: {e}");
                    shared.say(Said::Over(e.to_string()));
                }
            })?;
            Ok(wake)
        });
        let wake = made
            .inspect_err(|e| {
                tracing::warn!("web view: no thread for it: {e}");
                told.say(Said::Over("there's no room for it".into()));
            })
            .ok();
        Self { to, wake }
    }

    pub fn does(&self, what: Do) {
        self.send(Msg::Do(what));
    }

    fn send(&self, m: Msg) {
        if self.to.send(m).is_ok() {
            let _ = self.wake.as_ref().map(|mut w| w.write(&[1]));
        }
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        self.send(Msg::Close);
    }
}

/// Whether a program's still running.
pub fn running(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Takes its folder away. (The last of the browser's processes may still be writing to it for a moment.)
fn tidy(folder: &Path) {
    for _ in 0..20 {
        if std::fs::remove_dir_all(folder).is_ok() || !folder.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    tracing::debug!("web view: its folder is still in use; it goes next time");
}

/// The browser: stopped, all of it, when this goes.
struct Browser(Child);

impl Browser {
    /// Opens it at `at`, on the screen that `its` is the other end of.
    fn start(at: &str, size: Size, folder: &Path, its: &impl AsRawFd, more: &[String]) -> std::io::Result<Self> {
        let program = browser().ok_or_else(|| std::io::Error::other("there's no browser here for it"))?;
        std::fs::create_dir(folder.join("tmp"))?;
        std::fs::write(folder.join("Local State"), ANSWERED)?;
        let mut own = OsString::from("--user-data-dir=");
        own.push(folder);
        let mut c = Command::new(program);
        c.args(WORDS).args(more).arg(own).arg(format!("--window-size={},{}", size.w, size.h)).arg(format!("--app={at}"));
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
        DESKTOP.iter().for_each(|v| _ = c.env_remove(v));
        // (It finds the one screen; and what it leaves among the temporary files is in its folder.)
        c.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY").env("WAYLAND_SOCKET", "3").env("TMPDIR", folder.join("tmp"));
        let screen = its.as_raw_fd();
        // SAFETY: run between the fork and the browser: only calls that may be made there.
        unsafe {
            c.pre_exec(move || {
                // (A copy first, high up: `dup2` onto itself would leave it to be closed.)
                let copy = libc::fcntl(screen, libc::F_DUPFD, 10);
                if copy < 0 || libc::dup2(copy, 3) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                libc::close(copy);
                // (It goes when this thread does, should Pyr be stopped.)
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        c.spawn().map(Self)
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        // (At once, and its sound with it: it keeps nothing that would have to be put away first.)
        // SAFETY: a group of its own, which it began (`process_group`), and it hasn't been waited for yet.
        unsafe { libc::kill(-(self.0.id() as i32), libc::SIGKILL) };
        let _ = self.0.wait();
    }
}

fn run(page: Page, size: Size, folder: &Path, from: &mpsc::Receiver<Msg>, mut woken: std::io::PipeReader, shared: &Arc<Shared>) -> std::io::Result<()> {
    let (began, asked) = (Instant::now(), Arc::new(AtomicBool::new(false)));
    let (s, a) = (shared.clone(), asked.clone());
    let came = move |came| match came {
        Came::Asked => {
            tracing::info!("web view: open in {} ms", began.elapsed().as_millis());
            a.store(true, Ordering::Release);
        }
        Came::Said(word) => s.say(Said::Words(word)),
        Came::Full(on) => s.say(Said::Full(on)),
    };
    let app = matches!(page, Page::App(_));
    let (door, more) = match page {
        Page::Own(page) => (Door::open(&scaled(&page, size.scale), came)?, Vec::new()),
        Page::App(a) => {
            let mut more = a.lock().flags();
            // (What's drawn with a graphics card's own language is worked out by the processor here.)
            more.push("--enable-unsafe-swiftshader".into());
            more.push(format!("--force-device-scale-factor={}", size.scale));
            let door = Door::app(a, came)?;
            // (The door's the one place on this PC it may knock at.)
            if let Some(past) = more.iter_mut().find(|f| f.starts_with("--proxy-bypass-list=")) {
                past.push_str(&format!(";127.0.0.1:{}", door.port()));
            }
            (door, more)
        }
    };
    let (mut screen, its) = Screen::new(size.w, size.h, app)?;
    let _browser = Browser::start(&door.at(), size, folder, &its, &more)?;
    drop(its);
    let mut size = size;
    // (When it was last pressed: a window that opens by itself isn't a link.)
    let mut pressed: Option<Instant> = None;
    let mut bin = [0u8; 256];
    let (mut unseen, mut watched) = (0, true);
    let (mut came_in, mut silent): (bool, Option<Instant>) = (false, None);
    // (And when it was last asked to begin again: one that's at something as it begins isn't there yet, and hasn't gone anywhere.)
    let mut again: Option<Instant> = None;
    loop {
        let (seen, woke) = screen.step(woken.as_raw_fd(), if unseen > UNSEEN { LOOK } else { Duration::from_secs(2) })?;
        if unseen > UNSEEN && !shared.texture.waits() {
            unseen = 0;
            screen.watched(watched);
        }
        if woke {
            let _ = woken.read(&mut bin)?;
        }
        for what in seen {
            match what {
                Seen::Picture(w, h, pixels) => {
                    unseen = if shared.texture.waits() { unseen + 1 } else { 0 };
                    shared.picture(w, h, pixels);
                    if unseen > UNSEEN {
                        screen.watched(false);
                    }
                }
                Seen::Cursor(c) => shared.cursor(cursor(c)),
                // A link opened a window of its own. That's closed here, and it opens in the browser that has windows.
                Seen::Another => {
                    screen.close_others();
                    if pressed.take_if(|t| t.elapsed() < Duration::from_secs(3)).is_some() {
                        shared.say(Said::Link(String::new()));
                    }
                }
                Seen::Gone => return Err(std::io::Error::other("its browser ended")),
            }
        }
        if !asked.load(Ordering::Acquire) && began.elapsed() > LONGEST {
            return Err(std::io::Error::other("its browser didn't open the page"));
        }
        // (Its page went somewhere else by itself, and there's nothing there: what it's told from here on is told to nobody. It's opened anew by whoever asks for that.)
        if app {
            let hears = door.hears();
            came_in |= hears;
            silent = if hears || !came_in { None } else { silent.or_else(|| Some(Instant::now())) };
            if silent.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) && again.is_none_or(|t| t.elapsed() > LONGEST) {
                return Err(std::io::Error::other("its page left for another, and an app has only its own"));
            }
        }
        while let Ok(m) = from.try_recv() {
            match m {
                Msg::Close => return Ok(()),
                Msg::Do(Do::Size(s)) if s != size => {
                    size = s;
                    screen.size(s.w, s.h);
                    if !app {
                        door.tell(&format!("document.documentElement.style.zoom = '{}'", s.scale));
                    }
                }
                Msg::Do(Do::Size(_)) => {}
                Msg::Do(Do::Mouse(what, x, y, _)) => {
                    if matches!(what, Mouse::Down | Mouse::Twice) {
                        pressed = Some(Instant::now());
                    }
                    // (Which presses are two of a kind is the browser's to say.)
                    let hand = match what {
                        Mouse::Move => Hand::Move,
                        Mouse::Down | Mouse::Twice => Hand::Down,
                        Mouse::Up => Hand::Up,
                        Mouse::Leave => Hand::Leave,
                    };
                    screen.hand(hand, f64::from(x), f64::from(y));
                }
                Msg::Do(Do::Right(down, x, y)) => screen.hand(Hand::Right(down), f64::from(x), f64::from(y)),
                // (Down is more here, and less to whoever turned it.)
                Msg::Do(Do::Wheel(across, down, x, y)) => screen.wheel(-f64::from(across), -f64::from(down), f64::from(x), f64::from(y)),
                Msg::Do(Do::Key(k)) if taken(&k) => door.tell(&format!(
                    "(document.activeElement || document.body).dispatchEvent(new KeyboardEvent({}, {}))",
                    serde_json::Value::from(if k.down { "keydown" } else { "keyup" }),
                    serde_json::json!({ "key": k.key, "code": k.code, "altKey": k.with & 1 != 0, "ctrlKey": k.with & 2 != 0, "shiftKey": k.with & 8 != 0, "repeat": k.again, "bubbles": true, "cancelable": true })
                )),
                Msg::Do(Do::Key(k)) => {
                    // (One that's held goes on by itself in there.)
                    if let Some(at) = keys::place(k.code).filter(|_| !k.again) {
                        screen.key(at, k.writes.chars().next().filter(|_| k.writes.chars().count() == 1 && !at.plain.eq(&'\0')), k.down, k.with);
                    }
                }
                Msg::Do(Do::Type(text)) => door.tell(&format!("document.execCommand('insertText', false, {})", serde_json::Value::from(text))),
                Msg::Do(Do::Again) if app => {
                    door.begin();
                    (again, silent) = (Some(Instant::now()), None);
                }
                Msg::Do(Do::Again) => door.tell("location.reload()"),
                Msg::Do(Do::Run(line)) => door.tell(&line),
                // (It is here.)
                Msg::Do(Do::White) => {}
                Msg::Do(Do::Watched(on)) => {
                    watched = on;
                    // (Somebody wants to see it: as many pictures as ever, whether the window paints them or not. An AI that looked while the window was away had
                    // the app from before each time.)
                    if on {
                        unseen = 0;
                    }
                    screen.watched(on);
                }
                #[cfg(test)]
                Msg::Do(Do::Stuck(so_long)) => std::thread::sleep(so_long),
            }
        }
    }
}

/// Whether it's a key the browser would take for itself (a new window, its history, printing, the end of it): the page is
/// told of that one, and the browser never hears it.
fn taken(k: &Key) -> bool {
    let (alt, held) = (k.with & 1 != 0, k.with & 3 != 0);
    match k.code {
        "ControlLeft" | "ShiftLeft" => false,
        "AltLeft" => true,
        c if c.starts_with('F') && c[1..].parse::<u8>().is_ok() => true,
        "KeyA" | "KeyZ" | "KeyY" | "Backspace" | "Delete" | "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Home" | "End" | "Enter" => alt,
        _ => held,
    }
}

/// The page with everything in it `scale` times as big. (The browser's told nothing of how fine the real screen is;
/// a page sees this as just that, YouTube's too, and it picks how sharp a video to send by it.)
fn scaled(page: &str, scale: f32) -> String {
    page.replacen("<!doctype html>", &format!("<!doctype html><style>html{{zoom:{scale}}}</style>"), 1)
}

/// Its cursor as egui has it.
fn cursor(c: Cursor) -> CursorIcon {
    let Cursor::Named(shape) = c else { return CursorIcon::None };
    match shape {
        Shape::Pointer => CursorIcon::PointingHand,
        Shape::Text => CursorIcon::Text,
        Shape::EwResize | Shape::ColResize | Shape::EResize | Shape::WResize => CursorIcon::ResizeHorizontal,
        Shape::NsResize | Shape::RowResize | Shape::NResize | Shape::SResize => CursorIcon::ResizeVertical,
        Shape::Grab => CursorIcon::Grab,
        Shape::Grabbing => CursorIcon::Grabbing,
        Shape::NotAllowed | Shape::NoDrop => CursorIcon::NotAllowed,
        Shape::Wait | Shape::Progress => CursorIcon::Wait,
        _ => CursorIcon::Default,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Do, Mouse, Said, Size, Web};
    use std::time::{Duration, Instant};

    #[test]
    fn a_snap_isnt_taken_for_a_browser() {
        let d = std::env::temp_dir().join(format!("pyr-snap-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let file = |name: &str, what: &str| {
            std::fs::write(d.join(name), what).unwrap();
            d.join(name)
        };
        assert!(super::is_a_snap(&file("a", "#!/bin/sh\nexec /snap/bin/chromium \"$@\"\n")));
        assert!(!super::is_a_snap(&file("b", "#!/bin/sh\nexec /usr/lib/chromium/chromium \"$@\"\n")));
        std::os::unix::fs::symlink(file("snap", "what runs them"), d.join("c")).unwrap();
        assert!(super::is_a_snap(&d.join("c")));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn whats_in_the_page_is_made_bigger() {
        assert_eq!(super::scaled("<!doctype html><html><p>hello", 1.5), "<!doctype html><style>html{zoom:1.5}</style><html><p>hello");
    }

    fn wait(what: &str, mut got: impl FnMut() -> bool) {
        let t = Instant::now();
        while !got() {
            assert!(t.elapsed() < Duration::from_secs(30), "not in 30 s: {what}");
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    /// How many of its folders there are, and of its browser's processes.
    fn left() -> (usize, usize) {
        let mine = format!("{}{}-", super::super::FOLDER, std::process::id());
        let folders = std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with(&mine)).count();
        let browsers = std::fs::read_dir("/proc").into_iter().flatten().flatten().filter(|p| std::fs::read(p.path().join("cmdline")).is_ok_and(|c| String::from_utf8_lossy(&c).contains(&mine))).count();
        (folders, browsers)
    }

    use super::super::ONE;

    /// Closed while it's still opening, it leaves nothing behind either.
    #[test]
    fn a_page_closed_at_once_is_gone() {
        if !super::can() {
            return;
        }
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        for after in [0u64, 30, 120, 300, 900] {
            let web = Web::open(&eframe::egui::Context::default(), "<!doctype html><p>hello".into(), Size { w: 64, h: 64, scale: 1.0 });
            std::thread::sleep(Duration::from_millis(after));
            drop(web);
        }
        // (Each has a thread of its own, which is over once its browser is, and its folder with it.)
        std::thread::sleep(Duration::from_millis(500));
        wait("them to go", || left() == (0, 0));
    }

    /// A page of our own, with nothing asked of the internet: its colors come out of it, it's heard, it's
    /// clicked, it's made bigger, it fills the screen, its links go elsewhere, nobody steers it, and closed it leaves
    /// nothing behind. (Where there's a browser for it: `PYR_WEB_TEST=must` where there has to be.)
    #[test]
    fn a_page_is_seen_heard_and_clicked() {
        if !super::can() {
            assert!(std::env::var_os("PYR_WEB_TEST").is_none(), "there's no web view here, and there should be");
            eprintln!("no web view here: not tried");
            return;
        }
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let page = "<!doctype html><body style='margin:0;background:rgb(200,30,40)'><p id=p style='position:absolute;left:10px;top:100px;width:50px;height:20px;margin:0;cursor:pointer'></p>\
            <a href='about:blank' target=_blank style='position:absolute;left:200px;top:140px;width:60px;height:30px'></a>\
            <script>const tell = {tell}; tell('hello'); tell('steered ' + navigator.webdriver); addEventListener('click', (e) => { if (e.target.href) return; \
            document.body.style.background = 'rgb(10,200,60)'; tell('clicked ' + e.clientX + ',' + e.clientY); \
            tell('p ' + document.getElementById('p').getBoundingClientRect().width); if (e.detail === 2) document.documentElement.requestFullscreen(); });</script>";
        let web = Web::open(&eframe::egui::Context::default(), page.into(), Size { w: 320, h: 180, scale: 1.0 });
        let middle = || {
            let n = web.shared.now.lock();
            n.picture.as_ref().map(|p| {
                let [w, h] = p.size;
                let i = ((h / 2 * w + w / 2) * 4) as usize;
                ([w, h], [p.pixels[i], p.pixels[i + 1], p.pixels[i + 2]])
            })
        };
        let mut heard = Vec::new();
        wait("its color", || middle() == Some(([320, 180], [200, 30, 40])));
        wait("its words, in their order", || {
            heard.extend(web.said());
            heard == [Said::Words("hello".into()), Said::Words("steered false".into())]
        });
        let click = |x, y, down| [Mouse::Move, down, Mouse::Up].map(|what| web.does(Do::Mouse(what, x, y, what == down)));
        click(100, 50, Mouse::Down);
        wait("the click, where it was", || {
            heard.extend(web.said());
            heard.contains(&Said::Words("clicked 100,50".into())) && heard.contains(&Said::Words("p 50".into()))
        });
        wait("what the click did", || middle() == Some(([320, 180], [10, 200, 60])));
        // The hand over what can be pressed, and not beside it.
        web.does(Do::Mouse(Mouse::Move, 20, 110, false));
        wait("the hand", || web.cursor() == eframe::egui::CursorIcon::PointingHand);
        web.does(Do::Mouse(Mouse::Move, 100, 110, false));
        wait("the arrow", || web.cursor() == eframe::egui::CursorIcon::Default);
        // Twice as big, and everything in it.
        web.does(Do::Size(Size { w: 640, h: 360, scale: 2.0 }));
        wait("its new size", || middle() == Some(([640, 360], [10, 200, 60])));
        wait("the hand, where that is now", || {
            web.does(Do::Mouse(Mouse::Move, 110, 230, false));
            web.does(Do::Mouse(Mouse::Move, 111, 231, false));
            web.cursor() == eframe::egui::CursorIcon::PointingHand
        });
        // A link's told of, and the page stays.
        click(460, 310, Mouse::Down);
        wait("the link", || {
            heard.extend(web.said());
            heard.contains(&Said::Link(String::new()))
        });
        // Dragged a little way, as a click can be: the page stays there too. (Till 0.16.27 went out, the browser fell
        // over: it had nothing to drag with on this screen.)
        for (what, x) in [(Mouse::Move, 440), (Mouse::Down, 440), (Mouse::Move, 446), (Mouse::Move, 460), (Mouse::Move, 480), (Mouse::Up, 480)] {
            web.does(Do::Mouse(what, x, 304, what == Mouse::Down));
            std::thread::sleep(Duration::from_millis(60));
        }
        std::thread::sleep(Duration::from_millis(600));
        web.does(Do::Run("tell('still here')".into()));
        wait("the page, after a link was dragged", || {
            heard.extend(web.said());
            assert!(!heard.iter().any(|s| matches!(s, Said::Over(_))), "{heard:?}");
            heard.contains(&Said::Words("still here".into()))
        });
        // Its own full screen, and out of it.
        std::thread::sleep(Duration::from_millis(600));
        click(300, 50, Mouse::Down);
        click(300, 50, Mouse::Twice);
        wait("its full screen", || {
            heard.extend(web.said());
            heard.contains(&Said::Full(true))
        });
        web.does(Do::Run("document.body.style.background = 'rgb(20,40,220)'".into()));
        wait("a picture of that", || middle() == Some(([640, 360], [20, 40, 220])));
        web.does(Do::Run("document.exitFullscreen()".into()));
        wait("out of it", || {
            heard.extend(web.said());
            heard.contains(&Said::Full(false))
        });
        // Nobody can see it: no pictures. Then they can.
        web.does(Do::Watched(false));
        std::thread::sleep(Duration::from_millis(400));
        let seen = web.shared.now.lock().pictures;
        web.does(Do::Run("document.body.style.background = 'rgb(90,90,90)'".into()));
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(web.shared.now.lock().pictures, seen);
        web.does(Do::Watched(true));
        wait("a picture again", || middle() == Some(([640, 360], [90, 90, 90])));
        assert!(!heard.iter().any(|s| matches!(s, Said::Over(_))), "{heard:?}");
        assert!(left().0 >= 1 && left().1 >= 1);
        drop(web);
        wait("it to go", || left() == (0, 0));
    }
}
