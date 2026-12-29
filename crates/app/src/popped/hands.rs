//! The hand that moves Pyr's windows about (0.17.3): a share that's out in a window of its own, and Pyr's own in compact mode.
//!
//! Windows drags a window by itself, and at the screen's edges has it be half the screen, or all of it. Here the magnet says where it goes
//! (magnet.rs), so a thread of this program's does it, at the pace the screen's drawn at: where the mouse is now, where that has the window,
//! and there it is. A leap (an edge has caught it, or has let it go) is glided, in a tenth of a second.
//!
//! All the windows are the main thread's. Each time one's put somewhere that thread hears of it, and paints it if it's another size, and
//! this one waits for that: so nothing's locked meanwhile that the main thread might want.
//!
//! Elsewhere than on Windows a program can't put its windows where it likes, or can't tell where the mouse is: there it's the desktop's own
//! dragging (popped.rs asks for it), and nothing in here is of use but what's drawn.

#[cfg(windows)]
use std::time::Duration;

use eframe::egui::{Pos2, Rect, Vec2};
use parking_lot::Mutex;

use super::magnet::{Around, Glide, Grip, Placed, Side, Thing, Together};

/// Whose window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Who {
    /// Pyr's own (in compact mode).
    Pyr,
    /// A share that's out, by its number.
    Share(u64),
}

/// What's done with one that's taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum What {
    /// It's dragged about.
    Move,
    /// It's made bigger or smaller, by that, and keeps that shape (its width over its height).
    Size(Grip, f32),
    /// Nobody has it: it goes there.
    Go(Rect),
}

/// How slow a leap is glided (see `Glide::step`): as an edge catches it or lets it go, and when it's sent somewhere.
const LEAPS: f32 = 0.030;
const GOES: f32 = 0.055;

// ---- The light along the edges ----

/// The light along one side of a window: something pulls at it there, or has it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Light {
    /// How bright it is, 0 to 1, and how bright it's getting to be.
    pub how: f32,
    pub(super) to: f32,
    /// What's left of the flare as it was caught (1: just now).
    pub flare: f32,
    /// From where to where along the side it touches (0 to 1).
    pub along: (f32, f32),
}

impl Light {
    /// `secs` later. Whether it's any different.
    fn step(&mut self, secs: f32) -> bool {
        let was = (self.how, self.flare);
        // (Up at once, down slowly.)
        let slow = if self.to > self.how { 0.045 } else { 0.16 };
        self.how += (self.to - self.how) * (1.0 - (-secs / slow).exp());
        if (self.how - self.to).abs() < 0.004 {
            self.how = self.to;
        }
        self.flare *= (-secs / 0.17).exp();
        if self.flare < 0.01 {
            self.flare = 0.0;
        }
        was != (self.how, self.flare)
    }

    pub fn out(&self) -> bool {
        self.how <= 0.0 && self.flare <= 0.0 && self.to <= 0.0
    }
}

/// How bright a side is that something holds, and one that something's about to.
const HELD: f32 = 0.72;
const PULLED: f32 = 0.5;
/// And all of them, for one that's asked for.
const FLASH: f32 = 0.9;

/// The windows' lights: whose, its four sides' (as `Side::ALL` has them), and how often they've changed.
static LIGHTS: Mutex<Vec<(Who, [Light; 4], u64)>> = Mutex::new(Vec::new());

/// How `who`'s sides are lit now, and how often that's changed so far.
pub(crate) fn lights(who: Who) -> ([Light; 4], u64) {
    LIGHTS.lock().iter().find(|l| l.0 == who).map(|l| (l.1, l.2)).unwrap_or_default()
}

fn side(s: Side) -> usize {
    Side::ALL.iter().position(|x| *x == s).unwrap_or(0)
}

/// What's touched along a side of `r` by what's beside it, `other`: from where to where (0 to 1).
fn touched(r: Rect, s: Side, other: Rect) -> (f32, f32) {
    let ((a, b), (c, d)) = if s.upright() { ((r.min.y, r.max.y), (other.min.y, other.max.y)) } else { ((r.min.x, r.max.x), (other.min.x, other.max.x)) };
    let at = |v: f32| ((v - a) / (b - a).max(1.0)).clamp(0.0, 1.0);
    (at(c.max(a)), at(d.min(b)))
}

/// A side that's lit: whose, which, how bright, and from where to where.
type Lit = (Who, Side, f32, (f32, f32));

/// The sides of `who`'s windows (the first is the one that's in the hand) that are held or pulled at, and those of what does.
fn lit(whose: &[(Who, Rect)], around: &Around, names: &[Who], t: &Together) -> Vec<Lit> {
    let mut out: Vec<Lit> = Vec::new();
    let mut both = |n: usize, s: Side, to: Thing, how: f32| {
        let (who, r) = whose[n];
        let other = match to {
            Thing::Screen => None,
            Thing::Pyr => around.pyr.map(|p| (Who::Pyr, p)),
            Thing::Share(i) => names.get(i).copied().zip(around.shares.get(i).copied()),
        };
        match other {
            Some((its, o)) => {
                out.push((who, s, how, touched(r, s, o)));
                out.push((its, s.across(), how, touched(o, s.across(), r)));
            }
            None => out.push((who, s, how, (0.0, 1.0))),
        }
    };
    for i in 0..2 {
        // (In line with another isn't up against anything: that shows by itself.)
        if let Some((n, c)) = t.held[i].filter(|(_, c)| !c.lined) {
            both(n, c.side, c.to, HELD);
        }
        if let Some((n, p)) = t.pulls[i] {
            both(n, p.side, p.to, PULLED * p.how * p.how);
        }
    }
    out
}

/// What's to be lit now; `caught`: those that have only just been caught flare. Everything else goes out.
fn light(now: &[Lit], caught: &[(Who, Side)]) {
    let mut all = LIGHTS.lock();
    for (_, sides, _) in all.iter_mut() {
        for l in sides.iter_mut() {
            l.to = 0.0;
        }
    }
    for (who, s, how, along) in now {
        let i = match all.iter().position(|l| l.0 == *who) {
            Some(i) => i,
            None => {
                all.push((*who, Default::default(), 0));
                all.len() - 1
            }
        };
        let l = &mut all[i].1[side(*s)];
        (l.to, l.along) = (*how, *along);
        if caught.contains(&(*who, *s)) {
            l.flare = 1.0;
        }
    }
}

/// All four of `who`'s sides flare up at once, and go out again.
#[cfg_attr(not(windows), allow(dead_code))]
fn flash(who: Who) {
    let mut all = LIGHTS.lock();
    let i = all.iter().position(|l| l.0 == who).unwrap_or_else(|| {
        all.push((who, Default::default(), 0));
        all.len() - 1
    });
    for l in &mut all[i].1 {
        (l.how, l.flare) = (l.how.max(FLASH), 1.0);
        if l.to <= 0.0 {
            l.along = (0.0, 1.0);
        }
    }
}

/// `secs` later. Whether any of them is lit still.
fn glow(secs: f32) -> bool {
    let mut all = LIGHTS.lock();
    for (_, sides, changed) in all.iter_mut() {
        if sides.iter_mut().fold(false, |any, l| l.step(secs) | any) {
            *changed += 1;
        }
    }
    all.iter().any(|(_, sides, _)| sides.iter().any(|l| !l.out()))
}

// ---- One that's being moved ----

/// A window that's in the hand, or on its way somewhere.
pub(super) struct Job {
    pub who: Who,
    pub what: What,
    /// Where it was as it was taken; and those that are stuck to it, and go with it.
    pub from: Rect,
    pub with: Vec<(Who, Rect)>,
    pub around: Around,
    /// Whose the other windows round it are (`around.shares`).
    pub names: Vec<Who>,
    /// Where it goes, and what has it there.
    pub at: Rect,
    together: Together,
    placed: Placed,
    glide: Glide,
    pub let_go: bool,
}

impl Job {
    pub fn new(who: Who, what: What, from: Rect, with: Vec<(Who, Rect)>, around: Around, names: Vec<Who>) -> Job {
        let mut job = Job { who, what, from, with, around, names, at: from, together: Together::default(), placed: Placed::free(from), glide: Glide::default(), let_go: false };
        if let What::Go(to) = what {
            job.glide.leapt(from, to);
            (job.at, job.let_go) = (to, true);
        }
        job
    }

    /// What holds it, whichever way it's being moved.
    fn held(&self) -> Together {
        match self.what {
            What::Size(..) => Together { by: Vec2::ZERO, held: self.placed.held.map(|c| c.map(|c| (0, c))), pulls: self.placed.pulls.map(|p| p.map(|p| (0, p))) },
            _ => self.together,
        }
    }

    /// The hand's `by` from where it took it, `secs` after the last time, and has it still if it's `down`. Where the window's to be now.
    pub fn step(&mut self, by: Vec2, down: bool, secs: f32) -> Rect {
        self.let_go |= !down;
        if !self.let_go {
            let had = self.held().held;
            let was = self.at;
            match self.what {
                What::Move => {
                    let free: Vec<Rect> = std::iter::once(self.from).chain(self.with.iter().map(|w| w.1)).map(|r| r.translate(by)).collect();
                    self.together = self.around.moved_all(&free, &self.together);
                    self.at = self.from.translate((by + self.together.by).round());
                }
                What::Size(grip, shape) => {
                    self.placed = self.around.resized(grip, self.from, by, shape, &self.placed);
                    self.at = self.placed.at;
                }
                What::Go(_) => {}
            }
            // (Caught, or come off: that's a leap. In between it's right where the hand has it.)
            let has = self.held().held;
            if has != had {
                self.glide.leapt(was, self.at);
            }
            self.light(had);
        } else if !self.dark() {
            light(&[], &[]);
        }
        self.glide.step(secs, if matches!(self.what, What::Go(_)) { GOES } else { LEAPS });
        self.glide.shown(self.at)
    }

    /// Whether its window's to be another size now than it was taken with: the hand only moves it, and it's come to a screen where everything's
    /// drawn bigger, or smaller.
    pub fn other(&self, now: Vec2) -> bool {
        self.what == What::Move && !self.let_go && now != self.from.size()
    }

    /// It goes on from there: `now` is where its window is, held by the same spot of it (`grab`: where the hand took it), and `with` where those
    /// stuck to it are.
    pub fn goes_on(&mut self, grab: Pos2, now: Rect, with: Vec<(Who, Rect)>) {
        let times = now.size() / self.from.size().max(Vec2::splat(1.0));
        let corner = grab - (grab - self.from.min) * times;
        self.from = Rect::from_min_size(corner.round(), now.size());
        let gone = now.min - self.from.min;
        self.with = with.into_iter().map(|(w, r)| (w, r.translate(-gone))).collect();
        self.around.k *= times.y;
        self.at = now;
        self.glide = Glide::default();
    }

    /// Where its windows are, itself first.
    fn windows(&self) -> Vec<(Who, Rect)> {
        let by = self.at.min - self.from.min;
        std::iter::once((self.who, self.at)).chain(self.with.iter().map(|(w, r)| (*w, r.translate(by)))).collect()
    }

    fn light(&self, had: [Option<(usize, super::magnet::Catch)>; 2]) {
        let t = self.held();
        let now = lit(&self.windows(), &self.around, &self.names, &t);
        let new = Together { held: [0, 1].map(|i| t.held[i].filter(|_| t.held[i] != had[i])), pulls: [None; 2], ..t };
        let caught: Vec<(Who, Side)> = lit(&self.windows(), &self.around, &self.names, &new).into_iter().map(|l| (l.0, l.1)).collect();
        light(&now, &caught);
    }

    /// It never had anything lit.
    fn dark(&self) -> bool {
        matches!(self.what, What::Go(_))
    }

    /// It's let go, and it's there.
    pub fn done(&self) -> bool {
        self.let_go && self.glide.done()
    }

    /// Its window's gone, in the hand or on its way: nothing has it any more, nor is anything lit for it.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn lost(&mut self) {
        self.let_go = true;
        light(&[], &[]);
    }
}

/// `new` is done from now on, in place of whatever was being done with that window. (What that had lit goes out: the new one may never have
/// anything lit, and something that's lit for good is something to be drawn for good.)
#[cfg_attr(not(windows), allow(dead_code))]
fn takes_over(jobs: &mut Vec<Job>, new: Job) {
    let before = jobs.len();
    jobs.retain(|j| j.who != new.who);
    if jobs.len() < before {
        light(&[], &[]);
    }
    jobs.push(new);
}

// ---- Where the mouse is ----

/// What a share's window hears of the mouse's left button.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Heard {
    /// It was pressed there, and whether Windows says the same when it's asked.
    Pressed { told: bool },
    LetGo,
    /// The mouse went over it, with the button down or not.
    Over { down: bool },
}

/// Whether the button's down by what a window of mine has heard (`held`: so far). Windows can be asked, and is: but while a program that's run
/// as administrator is in front it says nothing's pressed, whatever is. (A share's clicked and dragged with a game in front, and there are games
/// that are.) So that's what the windows hear is for: then, and only then.
#[cfg_attr(not(windows), allow(dead_code))]
fn holds(held: bool, heard: Heard) -> bool {
    match heard {
        Heard::Pressed { told } => !told,
        Heard::LetGo => false,
        // (Let go of where none of my windows is, nobody tells me; the next time it's over one, that says so.)
        Heard::Over { down } => held && down,
    }
}

/// A path the hand goes, in development builds: `PYR_DEV_CURSOR=<file>`, a line for each place it's at: seconds since it took the window, and
/// how far it's gone from there (pixels, across and down). For a trial on a desktop nobody's at, where there's no mouse to ask.
#[cfg_attr(not(all(windows, debug_assertions)), allow(dead_code))]
fn path(text: &str) -> Vec<(f32, Vec2)> {
    let line = |l: &str| {
        let mut n = l.split_whitespace().map(|v| v.parse::<f32>().ok());
        Some((n.next()??, Vec2::new(n.next()??, n.next()??)))
    };
    text.lines().filter_map(line).collect()
}

/// Where along `path` it is, `secs` after it began, and whether it still has it.
#[cfg_attr(not(all(windows, debug_assertions)), allow(dead_code))]
fn along(path: &[(f32, Vec2)], secs: f32) -> (Vec2, bool) {
    let Some((last, end)) = path.last().copied() else { return (Vec2::ZERO, false) };
    let i = path.iter().position(|p| p.0 > secs);
    let at = match i {
        None => end,
        Some(0) => path[0].1,
        Some(i) => {
            let ((a, from), (b, to)) = (path[i - 1], path[i]);
            from + (to - from) * ((secs - a) / (b - a).max(0.0001))
        }
    };
    (at, secs < last)
}

// ---- On Windows ----

#[cfg(windows)]
pub(crate) use there::*;

#[cfg(windows)]
mod there {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::time::Instant;

    use eframe::egui::{self, ViewportId, pos2};
    use parking_lot::Condvar;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DwmExtendFrameIntoClientArea, DwmFlush, DwmSetWindowAttribute,
    };
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
    use windows::Win32::UI::Controls::MARGINS;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowRect, HWND_TOP, IsIconic, IsWindow, IsWindowVisible, IsZoomed, MA_NOACTIVATE,
        SM_SWAPBUTTON, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos,
        ShowWindow, WM_CAPTURECHANGED, WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCDESTROY, WM_SIZING,
        WM_WINDOWPOSCHANGED,
    };
    use windows::core::BOOL;

    use super::super::magnet::Stuck;
    use super::*;

    /// A share that's out.
    #[derive(Clone, Copy)]
    struct One {
        id: u64,
        window: isize,
        /// Where on Pyr's own it's stuck: it goes where that goes.
        stuck: Option<Stuck>,
        /// It fills a screen: nothing catches it, and it catches nothing.
        full: bool,
        /// A click on it leaves whatever's in front there.
        quiet: bool,
    }

    /// It's this program that moves its windows here.
    pub(crate) const MOVES: bool = true;

    /// Whose windows there are, and what's to be done with them.
    struct Board {
        ctx: Option<egui::Context>,
        /// Pyr's own window, while it's slim.
        pyr: isize,
        out: Vec<One>,
        jobs: Vec<Job>,
        /// Those that are being moved.
        busy: Vec<Who>,
        /// Who was in front before one was put in front to fill a screen.
        before: isize,
        begun: bool,
    }

    static BOARD: Mutex<Board> = Mutex::new(Board { ctx: None, pyr: 0, out: Vec::new(), jobs: Vec::new(), busy: Vec::new(), before: 0, begun: false });
    static NEWS: Condvar = Condvar::new();
    /// How often one's come to rest somewhere else.
    static RESTED: AtomicU64 = AtomicU64::new(0);
    /// The mouse's left button's down on one of the shares' windows, as they've heard (see `holds`).
    static DOWN: AtomicBool = AtomicBool::new(false);
    /// Which of a window's own procedures these are (any number will do).
    const MINE: usize = 0x5079;

    fn handle(window: isize) -> HWND {
        HWND(window as *mut c_void)
    }

    fn of(r: RECT) -> Rect {
        Rect::from_min_max(pos2(r.left as f32, r.top as f32), pos2(r.right as f32, r.bottom as f32))
    }

    /// Where a window is. (Pyr's have no frame: it's all of what's seen of it.)
    fn rect_of(window: isize) -> Option<Rect> {
        let mut r = RECT::default();
        // SAFETY: a plain question, of a window that may be gone (it says so).
        unsafe { GetWindowRect(handle(window), &mut r) }.ok()?;
        Some(of(r))
    }

    /// Whether it's on the screen as itself: not hidden, minimized or maximized.
    fn there(window: isize) -> bool {
        // SAFETY: plain questions.
        window != 0 && unsafe { IsWindowVisible(handle(window)).as_bool() && !IsIconic(handle(window)).as_bool() && !IsZoomed(handle(window)).as_bool() }
    }

    /// Puts it there. (Whoever holds a lock the main thread may want is waited for by it here, and waits for it: nobody may.)
    fn place(window: isize, to: Rect) {
        let same = rect_of(window).is_some_and(|r| r.size() == to.size());
        let mut how = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        if same {
            how |= SWP_NOSIZE;
        }
        // SAFETY: it's this program's own window, or it's gone, and nothing happens.
        let _ = unsafe { SetWindowPos(handle(window), None, to.min.x as i32, to.min.y as i32, to.width() as i32, to.height() as i32, how) };
    }

    /// The screens there are: all of each, and what's left beside the taskbar.
    fn screens() -> Vec<(Rect, Rect)> {
        unsafe extern "system" fn one(screen: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> BOOL {
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            // SAFETY: `all` is the list below, which outlives the call this is made in; `info` says how big it is.
            unsafe {
                if GetMonitorInfoW(screen, &mut info).as_bool() {
                    (*(all.0 as *mut Vec<(Rect, Rect)>)).push((of(info.rcMonitor), of(info.rcWork)));
                }
            }
            true.into()
        }
        let mut all: Vec<(Rect, Rect)> = Vec::new();
        // SAFETY: it's called right here for each screen, and not after.
        let _ = unsafe { EnumDisplayMonitors(None, None, Some(one), LPARAM(&raw mut all as isize)) };
        all
    }

    /// What's round `who`: whose the other windows are, and those that are stuck to it (Pyr's own).
    fn round(who: Who, k: f32) -> (Around, Vec<Who>, Vec<(Who, Rect)>) {
        let (pyr, out) = {
            let b = BOARD.lock();
            (b.pyr, b.out.clone())
        };
        let mut around = Around { screens: screens(), pyr: None, shares: Vec::new(), k };
        let (mut names, mut with) = (Vec::new(), Vec::new());
        for o in out.iter().filter(|o| Who::Share(o.id) != who && !o.full && there(o.window)) {
            let Some(r) = rect_of(o.window) else { continue };
            if who == Who::Pyr && o.stuck.is_some() {
                with.push((Who::Share(o.id), r));
            } else {
                around.shares.push(r);
                names.push(Who::Share(o.id));
            }
        }
        if who != Who::Pyr && there(pyr) {
            around.pyr = rect_of(pyr);
        }
        (around, names, with)
    }

    fn window_of(who: Who) -> Option<isize> {
        let b = BOARD.lock();
        match who {
            Who::Pyr => Some(b.pyr).filter(|w| *w != 0),
            Who::Share(id) => b.out.iter().find(|o| o.id == id).map(|o| o.window),
        }
    }

    /// Where its window is (pixels).
    pub(crate) fn rect(who: Who) -> Option<Rect> {
        window_of(who).filter(|w| there(*w)).and_then(rect_of)
    }

    /// What Windows calls that window of the app's, once it's been made.
    pub(crate) fn window(view: ViewportId) -> Option<isize> {
        eframe::others::handle(view)
    }

    /// What there is round a window of `who`'s, for where one opens (see `Around::beside`).
    pub(crate) fn room(who: Who, k: f32) -> Around {
        round(who, k).0
    }

    /// Pyr's own window is slim now, or it isn't. Every frame.
    pub(crate) fn slim(ctx: &egui::Context, on: bool) {
        let window = crate::tray::main_window().filter(|_| on).map_or(0, |w| w.0 as isize);
        let new = {
            let mut b = BOARD.lock();
            if b.ctx.is_none() {
                b.ctx = Some(ctx.clone());
            }
            std::mem::replace(&mut b.pyr, window) != window && window != 0
        };
        if new {
            // SAFETY: the window's this thread's own; the procedure's there as long as the program, and takes itself off as the window goes.
            let _ = unsafe { SetWindowSubclass(handle(window), Some(pyrs), MINE, 0) };
        }
    }

    /// A share's window has been made: rounded, with a shadow and an edge in Pyr's colour. (This thread's own window.)
    pub(crate) fn dress(id: u64, window: isize, quiet: bool, edge: egui::Color32) {
        {
            let mut b = BOARD.lock();
            b.out.retain(|o| o.id != id);
            b.out.push(One { id, window, stuck: None, full: false, quiet });
        }
        let [r, g, b, _] = edge.to_array();
        let (edge, round) = (COLORREF(u32::from_le_bytes([r, g, b, 0])), DWMWCP_ROUND);
        // SAFETY: it's this thread's own window; Windows reads what it's told of, as long as it's told.
        unsafe {
            let h = handle(window);
            let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: 1 });
            let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), 4);
            let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, (&raw const edge).cast(), 4);
            let _ = SetWindowSubclass(h, Some(shares), MINE, id as usize);
        }
    }

    pub(crate) fn gone(id: u64) {
        let mut b = BOARD.lock();
        b.out.retain(|o| o.id != id);
        b.jobs.retain(|j| j.who != Who::Share(id));
        b.busy.retain(|w| *w != Who::Share(id));
        // (It may have been in somebody's hand, and nobody hears now that its button's let go of. Another window that's being moved is held still.)
        if b.jobs.is_empty() {
            DOWN.store(false, Ordering::Relaxed);
        }
        drop(b);
        LIGHTS.lock().retain(|l| l.0 != Who::Share(id));
    }

    fn each(id: u64, change: impl FnOnce(&mut One)) {
        if let Some(o) = BOARD.lock().out.iter_mut().find(|o| o.id == id) {
            change(o);
        }
    }

    /// It's kept over the other windows, so a click on it leaves the game (or whatever's in front) in front.
    pub(crate) fn hold(id: u64, over: bool) {
        each(id, |o| o.quiet = over);
    }

    /// It fills a screen now, or it's in a window again: square, and in front for the keyboard (Escape), and then whatever was in front is.
    pub(crate) fn full(id: u64, on: bool) {
        let Some(window) = window_of(Who::Share(id)) else { return };
        each(id, |o| {
            o.full = on;
            o.stuck = o.stuck.filter(|_| !on);
        });
        let round = if on { DWMWCP_DONOTROUND } else { DWMWCP_ROUND };
        // SAFETY: as in `dress`.
        unsafe {
            let _ = DwmSetWindowAttribute(handle(window), DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), 4);
        }
        if on {
            // SAFETY: plain calls.
            let front = unsafe { GetForegroundWindow() };
            if front.0 as isize != window {
                BOARD.lock().before = front.0 as isize;
            }
            let _ = unsafe { SetForegroundWindow(handle(window)) };
        } else {
            back_in_front(id);
        }
    }

    /// Whether it has the keyboard.
    fn active(id: u64) -> bool {
        // SAFETY: a plain question.
        window_of(Who::Share(id)).is_some_and(|w| unsafe { GetForegroundWindow() }.0 as isize == w)
    }

    /// Over the other windows of its kind, and lit for a moment: it was asked for. (The keyboard stays where it is.)
    pub(crate) fn front(id: u64) {
        if let Some(window) = window_of(Who::Share(id)) {
            // SAFETY: it's this program's own window, or it's gone, and nothing happens.
            unsafe {
                // (Win+M minimizes it with all the rest, and it has no button on the taskbar to have it back by.)
                if IsIconic(handle(window)).as_bool() {
                    let _ = ShowWindow(handle(window), SW_SHOWNOACTIVATE);
                }
                let _ = SetWindowPos(handle(window), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            }
            flare(Who::Share(id));
        }
    }

    /// If it's in front, whatever was before it is again.
    fn back_in_front(id: u64) {
        let before = std::mem::take(&mut BOARD.lock().before);
        // SAFETY: plain calls, with a window that may be gone (nothing happens then).
        if before != 0 && active(id) && unsafe { IsWindow(Some(handle(before))) }.as_bool() {
            let _ = unsafe { SetForegroundWindow(handle(before)) };
        }
    }

    /// Where on Pyr's own window it's stuck.
    pub(crate) fn stuck(id: u64) -> Option<Stuck> {
        BOARD.lock().out.iter().find(|o| o.id == id).and_then(|o| o.stuck)
    }

    /// It's up against Pyr's own window if that's where it is, and goes with it from now on.
    fn stick(id: u64) {
        let (one, pyr) = {
            let b = BOARD.lock();
            (b.out.iter().find(|o| o.id == id).copied(), b.pyr)
        };
        let Some(o) = one else { return };
        let to = (!o.full && there(pyr)).then(|| Stuck::of(rect_of(o.window)?, rect_of(pyr)?)).flatten();
        each(id, |o| o.stuck = to);
    }

    /// How often one of them's come to rest since Pyr began: when that's another number, it's worth keeping where they are.
    pub(crate) fn rested() -> u64 {
        RESTED.load(Ordering::Relaxed)
    }

    /// (Development builds, for a film of them: `dev_film`.) Which of these windows are to be seen now, and where; and where the mouse is while
    /// it has hold of one.
    #[cfg(debug_assertions)]
    pub(crate) fn seen_now() -> (Vec<(Who, Rect)>, Option<Pos2>) {
        use windows::Win32::Graphics::Dwm::{DWM_CLOAKED_APP, DWMWA_CLOAKED, DwmGetWindowAttribute};
        let (all, busy) = {
            let b = BOARD.lock();
            let all: Vec<(Who, isize)> = std::iter::once((Who::Pyr, b.pyr)).chain(b.out.iter().map(|o| (Who::Share(o.id), o.window))).collect();
            (all, !b.busy.is_empty())
        };
        let seen = |window: isize| {
            let mut cloaked = 0u32;
            // SAFETY: a plain question, and there's as much room for the answer as is said.
            let _ = unsafe { DwmGetWindowAttribute(handle(window), DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4) };
            there(window) && cloaked & DWM_CLOAKED_APP == 0
        };
        let at = all.into_iter().filter(|w| seen(w.1)).filter_map(|(who, w)| Some((who, rect_of(w)?))).collect();
        let hand = HAND.lock().as_ref().filter(|_| busy).map(|h| (h.grab, h.now()));
        (at, hand.and_then(|(grab, (by, down))| down.then_some(grab + by)))
    }

    /// Whether it's being moved.
    pub(crate) fn busy(who: Who) -> bool {
        BOARD.lock().busy.contains(&who)
    }

    /// Lit all round for a moment: here it is.
    fn flare(who: Who) {
        super::flash(who);
        goes_out();
    }

    /// Something's been lit with nothing in the hand: the thread sees to it that it goes out again.
    fn goes_out() {
        start(&mut BOARD.lock());
        NEWS.notify_one();
    }

    /// The thread, the first time there's anything for it.
    fn start(b: &mut Board) {
        if !std::mem::replace(&mut b.begun, true) {
            let made = std::thread::Builder::new().name("pyr-hands".into()).spawn(work);
            b.begun = made.is_ok();
        }
    }

    /// Puts it there at once. (From the main thread.)
    pub(crate) fn put(who: Who, to: Rect) {
        if let Some(window) = window_of(who) {
            place(window, to);
        }
    }

    /// It goes there, gliding.
    pub(crate) fn send(who: Who, to: Rect, k: f32) {
        let Some(from) = window_of(who).and_then(rect_of) else { return };
        if let Who::Share(id) = who {
            each(id, |o| o.stuck = None);
        }
        let (around, names, _) = round(who, k);
        begin(Job::new(who, What::Go(to), from, Vec::new(), around, names));
    }

    /// It's in the hand: `grab` is where on it that took it (pixels from its corner), `k` how many pixels a point is there. `false`: it
    /// can't be told where it is.
    pub(crate) fn take(who: Who, what: What, grab: Vec2, k: f32) -> bool {
        let Some(from) = window_of(who).and_then(rect_of) else { return false };
        let (around, names, with) = round(who, k);
        if let (Who::Share(id), What::Move) = (who, what) {
            each(id, |o| o.stuck = None);
        }
        HAND.lock().replace(Hand::at(from.min + grab));
        begin(Job::new(who, what, from, with, around, names));
        true
    }

    fn begin(job: Job) {
        let mut b = BOARD.lock();
        b.jobs.retain(|j| j.who != job.who);
        if !b.busy.contains(&job.who) {
            b.busy.push(job.who);
        }
        b.jobs.push(job);
        start(&mut b);
        drop(b);
        NEWS.notify_one();
    }

    /// Where the mouse took the window, and where it's gone from there.
    struct Hand {
        grab: Pos2,
        since: Instant,
        path: Vec<(f32, Vec2)>,
    }

    static HAND: Mutex<Option<Hand>> = Mutex::new(None);

    impl Hand {
        fn at(grab: Pos2) -> Hand {
            #[cfg(debug_assertions)]
            let path = pyr_proto::env_var("DEV_CURSOR").and_then(|f| std::fs::read_to_string(f).ok()).map(|t| super::path(&t)).unwrap_or_default();
            #[cfg(not(debug_assertions))]
            let path = Vec::new();
            Hand { grab, since: Instant::now(), path }
        }

        /// How far it's gone, and whether its button's still down.
        fn now(&self) -> (Vec2, bool) {
            if !self.path.is_empty() {
                return along(&self.path, self.since.elapsed().as_secs_f32());
            }
            let mut p = POINT::default();
            // SAFETY: a plain question.
            match unsafe { GetCursorPos(&mut p) } {
                Ok(()) => (pos2(p.x as f32, p.y as f32) - self.grab, button() || DOWN.load(Ordering::Relaxed)),
                Err(_) => (Vec2::ZERO, false),
            }
        }
    }

    /// Whether the mouse's left button's down, says Windows (see `holds`).
    fn button() -> bool {
        // SAFETY: plain questions. (With the buttons swapped, the left one's the one on the right.)
        unsafe {
            let button = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
            GetAsyncKeyState(i32::from(button.0)) < 0
        }
    }

    fn hear(heard: Heard) {
        DOWN.store(holds(DOWN.load(Ordering::Relaxed), heard), Ordering::Relaxed);
    }

    /// The thread's work: a step for each time the screen's drawn, while there's anything to move or anything's lit.
    fn work() {
        let mut jobs: Vec<Job> = Vec::new();
        let mut lit = false;
        let mut last = Instant::now();
        loop {
            {
                let mut b = BOARD.lock();
                while b.jobs.is_empty() && jobs.is_empty() && !lit && !super::anything_lit() {
                    NEWS.wait(&mut b);
                    last = Instant::now();
                }
                for j in b.jobs.drain(..) {
                    takes_over(&mut jobs, j);
                }
            }
            // SAFETY: it waits for the screen to be drawn. (With nobody at it, it may not wait at all.)
            let _ = unsafe { DwmFlush() };
            if last.elapsed() < Duration::from_millis(2) {
                std::thread::sleep(Duration::from_millis(6));
            }
            let secs = last.elapsed().as_secs_f32().min(0.05);
            last = Instant::now();
            for j in &mut jobs {
                let (by, down, grab) = HAND.lock().as_ref().map_or((Vec2::ZERO, false, Pos2::ZERO), |h| {
                    let (by, down) = h.now();
                    (by, down, h.grab)
                });
                // (Pyr's own stays as big for the eye on a screen of another scale: that's another number of pixels. A share stays the pixels it is.)
                if j.who == Who::Pyr
                    && let Some(now) = window_of(j.who).and_then(rect_of)
                    && j.other(now.size())
                {
                    let with = j.with.iter().filter_map(|(w, _)| Some((*w, window_of(*w).and_then(rect_of)?))).collect();
                    j.goes_on(grab, now, with);
                }
                let to = j.step(by, down, secs);
                if let Some(window) = window_of(j.who) {
                    if rect_of(window) != Some(to) {
                        place(window, to);
                    }
                } else {
                    j.lost();
                }
            }
            // (The last of a light going out is something to see too.)
            let was = std::mem::replace(&mut lit, glow(secs));
            if lit || was || !jobs.is_empty() {
                eframe::again::now();
            }
            let (done, on): (Vec<Job>, Vec<Job>) = jobs.into_iter().partition(Job::done);
            jobs = on;
            for j in done {
                over(j);
            }
        }
    }

    /// It's where it was going: what's up against Pyr's own window is stuck to it from now on.
    fn over(job: Job) {
        BOARD.lock().busy.retain(|w| *w != job.who);
        match job.who {
            Who::Share(id) => stick(id),
            Who::Pyr => {
                let out: Vec<One> = BOARD.lock().out.clone();
                let pyr = window_of(Who::Pyr).and_then(rect_of);
                for o in out.into_iter().filter(|o| !o.full) {
                    stick(o.id);
                    // (Off the screen with it now: on Pyr's other side, if there's room.)
                    let to = stuck(o.id).zip(pyr).zip(rect_of(o.window)).and_then(|((s, p), r)| job.around.turned(r, s, p));
                    if let Some(to) = to {
                        send(Who::Share(o.id), to, job.around.k);
                    }
                }
            }
        }
        RESTED.fetch_add(1, Ordering::Relaxed);
        let ctx = BOARD.lock().ctx.clone();
        if let Some(ctx) = ctx {
            ctx.request_repaint_of(ViewportId::ROOT);
        }
    }

    /// Pyr's own window has gone somewhere: those stuck to it go with it, before it's even drawn there.
    fn follow() {
        let (pyr, all) = {
            let b = BOARD.lock();
            let with = b.out.iter().filter(|o| !b.busy.contains(&Who::Share(o.id)));
            (b.pyr, with.filter_map(|o| Some((o.window, o.stuck?))).collect::<Vec<_>>())
        };
        if all.is_empty() || !there(pyr) {
            return;
        }
        let Some(p) = rect_of(pyr) else { return };
        for (window, s) in all {
            if let Some(r) = rect_of(window) {
                let to = s.place(r.size(), p);
                if to != r {
                    place(window, to);
                }
            }
        }
    }

    /// Pyr's own window's: what's stuck to it follows it, however it's moved, and its sides are caught as it's made bigger or smaller.
    unsafe extern "system" fn pyrs(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
        // SAFETY: what Windows gave this is passed on as it was; a size that's being changed is at `l`, to be read and written till this
        // returns.
        unsafe {
            match msg {
                WM_WINDOWPOSCHANGED => {
                    let out = DefSubclassProc(h, msg, w, l);
                    follow();
                    return out;
                }
                WM_SIZING if BOARD.lock().pyr == h.0 as isize => {
                    let out = DefSubclassProc(h, msg, w, l);
                    let r = &mut *(l.0 as *mut RECT);
                    let to = sized(of(*r), w.0);
                    *r = RECT { left: to.min.x as i32, top: to.min.y as i32, right: to.max.x as i32, bottom: to.max.y as i32 };
                    let _ = out;
                    return LRESULT(1);
                }
                WM_NCDESTROY => {
                    let _ = RemoveWindowSubclass(h, Some(pyrs), MINE);
                }
                _ => {}
            }
            DefSubclassProc(h, msg, w, l)
        }
    }

    /// Pyr's own window's being made `r` by the side or corner Windows calls `by`: with the sides that move on what's near them.
    fn sized(r: Rect, by: usize) -> Rect {
        // (WMSZ_LEFT and so on.)
        let sides: &[Side] = match by {
            1 => &[Side::Left],
            2 => &[Side::Right],
            3 => &[Side::Top],
            4 => &[Side::Top, Side::Left],
            5 => &[Side::Top, Side::Right],
            6 => &[Side::Bottom],
            7 => &[Side::Bottom, Side::Left],
            8 => &[Side::Bottom, Side::Right],
            _ => return r,
        };
        let k = BOARD.lock().ctx.as_ref().map_or(1.0, |c| c.pixels_per_point());
        let (mut around, names, with) = round(Who::Pyr, k);
        // (What's stuck to it goes with that side: it's nothing to be caught by.)
        around.shares.retain(|r| !with.iter().any(|w| w.1 == *r));
        let to = around.pulled(r, |s| sides.contains(&s));
        static HAD: Mutex<Vec<Side>> = Mutex::new(Vec::new());
        let on: Vec<Side> = sides.iter().copied().filter(|s| s.of(to) != s.of(r) || around.screens.iter().any(|(a, b)| s.of(*a) == s.of(to) || s.of(*b) == s.of(to))).collect();
        let had = std::mem::replace(&mut *HAD.lock(), on.clone());
        let new: Vec<(Who, Side)> = on.iter().filter(|s| !had.contains(s)).map(|s| (Who::Pyr, *s)).collect();
        let _ = names;
        if !new.is_empty() {
            let now: Vec<Lit> = new.iter().map(|(w, s)| (*w, *s, HELD, (0.0, 1.0))).collect();
            light(&now, &new);
            light(&[], &[]);
            goes_out();
        }
        to
    }

    /// A share's window's: a click on it doesn't take the keyboard from whatever has it, it hears whether the mouse's button's down, and it stays
    /// as big as it is on a screen where everything's another size.
    unsafe extern "system" fn shares(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, id: usize) -> LRESULT {
        // SAFETY: as above.
        unsafe {
            match msg {
                WM_LBUTTONDOWN => hear(Heard::Pressed { told: button() }),
                WM_LBUTTONUP => hear(Heard::LetGo),
                // (Another window has the mouse now.)
                WM_CAPTURECHANGED if l.0 != h.0 as isize => hear(Heard::LetGo),
                // (MK_LBUTTON.)
                WM_MOUSEMOVE => hear(Heard::Over { down: w.0 & 1 != 0 }),
                WM_MOUSEACTIVATE => {
                    if BOARD.lock().out.iter().any(|o| o.id == id as u64 && o.quiet && !o.full) {
                        return LRESULT(MA_NOACTIVATE as isize);
                    }
                }
                WM_DPICHANGED => {
                    let was = rect_of(h.0 as isize);
                    let out = DefSubclassProc(h, msg, w, l);
                    if let Some(r) = was {
                        place(h.0 as isize, r);
                    }
                    return out;
                }
                WM_NCDESTROY => {
                    let _ = RemoveWindowSubclass(h, Some(shares), MINE);
                }
                _ => {}
            }
            DefSubclassProc(h, msg, w, l)
        }
    }

    /// (Tests.) What's done with a real window of a share's, which is far off every screen.
    #[cfg(test)]
    pub(super) fn with_a_window(with: impl FnOnce(u64, isize)) {
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, SW_SHOWNA, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP};
        use windows::core::w;
        const ID: u64 = u64::MAX;
        // SAFETY: a window of a class that's Windows' own, made and gone on this thread.
        unsafe {
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), w!(""), WS_POPUP, -30000, -30000, 320, 180, None, None, None, None).expect("a window");
            let _ = ShowWindow(h, SW_SHOWNA);
            dress(ID, h.0 as isize, true, egui::Color32::BLACK);
            with(ID, h.0 as isize);
            gone(ID);
            let _ = DestroyWindow(h);
        }
    }

    #[cfg(test)]
    pub(super) fn held() -> bool {
        DOWN.load(Ordering::Relaxed)
    }

    /// (Tests.) The slim window's left side is pulled to a little off the edge of the first screen there is. Whether that has it, and it's lit.
    #[cfg(test)]
    pub(super) fn pulled_to_an_edge() -> bool {
        let Some((_, free)) = screens().first().copied() else { return false };
        let to = sized(Rect::from_min_size(free.min + Vec2::new(6.0, 60.0), Vec2::new(510.0, 700.0)), 1);
        to.min.x == free.min.x && super::anything_lit()
    }
}

/// Elsewhere a program's windows go where the desktop has them, and nobody tells it where that is.
#[cfg(not(windows))]
pub(crate) use elsewhere::*;

#[cfg(not(windows))]
mod elsewhere {
    use eframe::egui::{self, Rect, Vec2, ViewportId};

    use super::super::magnet::{Around, Stuck};
    use super::{What, Who};

    pub(crate) const MOVES: bool = false;

    pub(crate) fn busy(_: Who) -> bool {
        false
    }
    pub(crate) fn dress(_: u64, _: isize, _: bool, _: egui::Color32) {}
    pub(crate) fn front(_: u64) {}
    pub(crate) fn full(_: u64, _: bool) {}
    pub(crate) fn gone(_: u64) {}
    pub(crate) fn hold(_: u64, _: bool) {}
    pub(crate) fn put(_: Who, _: Rect) {}
    pub(crate) fn rect(_: Who) -> Option<Rect> {
        None
    }
    pub(crate) fn rested() -> u64 {
        0
    }
    #[cfg(debug_assertions)]
    pub(crate) fn seen_now() -> (Vec<(Who, Rect)>, Option<eframe::egui::Pos2>) {
        (Vec::new(), None)
    }
    pub(crate) fn room(_: Who, k: f32) -> Around {
        Around { k, ..Default::default() }
    }
    pub(crate) fn send(_: Who, _: Rect, _: f32) {}
    pub(crate) fn slim(_: &egui::Context, _: bool) {}
    pub(crate) fn stuck(_: u64) -> Option<Stuck> {
        None
    }
    pub(crate) fn take(_: Who, _: What, _: Vec2, _: f32) -> bool {
        false
    }
    pub(crate) fn window(_: ViewportId) -> Option<isize> {
        None
    }
}

/// Whether anything's lit, or about to be.
#[cfg_attr(not(windows), allow(dead_code))]
fn anything_lit() -> bool {
    LIGHTS.lock().iter().any(|(_, sides, _)| sides.iter().any(|l| !l.out()))
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2};

    use super::*;
    use crate::popped::magnet::{CATCHES, LETS_GO};

    const FRAME: f32 = 1.0 / 120.0;

    /// One at a time, and dark to begin with: the lights are everybody's (and one that's left in the middle of being pulled at has them on).
    fn alone() -> parking_lot::MutexGuard<'static, ()> {
        static ALONE: Mutex<()> = Mutex::new(());
        let one = ALONE.lock();
        LIGHTS.lock().clear();
        one
    }

    fn screen() -> Around {
        let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(3840.0, 2160.0));
        Around { screens: vec![(whole, Rect::from_min_max(whole.min, pos2(3840.0, 2088.0)))], pyr: None, shares: Vec::new(), k: 1.5 }
    }

    /// Goes `path` with it in the hand, and gives where the window was, each time the screen's drawn.
    fn go(job: &mut Job, path: &[(f32, Vec2)]) -> Vec<Rect> {
        let mut seen = Vec::new();
        for i in 1..3000 {
            let (by, down) = along(path, i as f32 * FRAME);
            seen.push(job.step(by, down, FRAME));
            glow(FRAME);
            if job.done() {
                return seen;
            }
        }
        panic!("it never came to rest");
    }

    /// Dragged to the screen's edge it's on it, it goes there smoothly, and it's lit there while it's held and dark again after.
    #[test]
    fn dragged_to_an_edge() {
        let _one = alone();
        let from = Rect::from_min_size(pos2(600.0, 700.0), vec2(960.0, 540.0));
        let who = Who::Share(1);
        let mut job = Job::new(who, What::Move, from, Vec::new(), screen(), Vec::new());
        // To 12 points from the left, and held there a while.
        let to = vec2(-600.0 + 12.0 * 1.5, 40.0);
        let path = [(0.0, Vec2::ZERO), (0.6, to), (1.0, to)];
        let (mut brightest, mut flared) = (0.0f32, false);
        let mut seen = vec![from];
        for i in 1..240 {
            let (by, down) = along(&path, i as f32 * FRAME);
            seen.push(job.step(by, down, FRAME));
            glow(FRAME);
            let left = lights(who).0[0];
            brightest = brightest.max(left.how);
            flared |= left.flare > 0.5;
        }
        assert!(job.done());
        assert_eq!(seen.last().unwrap().min, pos2(0.0, 740.0));
        assert!(brightest > 0.6 && flared, "{brightest} {flared}");
        assert!(!anything_lit(), "{:?}", lights(who));
        // Never a jump: the hand goes 8 pixels a frame here, and where it's caught it's glided.
        for w in seen.windows(2) {
            assert!(w[0].min.distance(w[1].min) < 14.0, "{:?} to {:?}", w[0].min, w[1].min);
        }
    }

    /// Pulled off it again it's under the hand, where it took it.
    #[test]
    fn pulled_off_again() {
        let _one = alone();
        let from = Rect::from_min_size(pos2(0.0, 700.0), vec2(960.0, 540.0));
        let mut job = Job::new(Who::Share(1), What::Move, from, Vec::new(), screen(), Vec::new());
        let short = vec2((LETS_GO - 4.0) * 1.5, 0.0);
        let mut last = from;
        for i in 1..60 {
            let (by, down) = along(&[(0.0, Vec2::ZERO), (0.3, short), (9.0, short)], i as f32 * FRAME);
            last = job.step(by, down, FRAME);
        }
        // (It's pulled at, and holds.)
        assert_eq!(last.min.x, 0.0);
        let mut job = Job::new(Who::Share(1), What::Move, from, Vec::new(), screen(), Vec::new());
        let far = vec2((LETS_GO + 60.0) * 1.5, 0.0);
        let seen = go(&mut job, &[(0.0, Vec2::ZERO), (0.4, far), (0.8, far)]);
        assert_eq!(seen.last().unwrap().min, pos2(far.x, 700.0));
    }

    /// Pyr's own window dragged with a share stuck to it: it's the share that reaches the edge, and it's the share's side that's lit.
    #[test]
    fn pyr_takes_the_share_along() {
        let _one = alone();
        let strip = Rect::from_min_size(pos2(1600.0, 300.0), vec2(510.0, 990.0));
        let share = Rect::from_min_size(pos2(640.0, 300.0), vec2(960.0, 540.0));
        let mut job = Job::new(Who::Pyr, What::Move, strip, vec![(Who::Share(4), share)], screen(), Vec::new());
        let to = vec2(-640.0 + (CATCHES - 6.0) * 1.5, 100.0);
        let path = [(0.0, Vec2::ZERO), (0.5, to), (0.9, to)];
        let mut lit = (0.0f32, 0.0f32);
        for i in 1..240 {
            let (by, down) = along(&path, i as f32 * FRAME);
            job.step(by, down, FRAME);
            glow(FRAME);
            lit = (lit.0.max(lights(Who::Share(4)).0[0].how), lit.1.max(lights(Who::Pyr).0[0].how));
        }
        assert_eq!(job.at.min, pos2(960.0, 400.0));
        assert!(lit.0 > 0.6 && lit.1 < 0.05, "{lit:?}");
        assert!(!anything_lit(), "{:?} {:?}", lights(Who::Share(4)), lights(Who::Pyr));
    }

    /// Dragged onto a screen where everything's drawn smaller, Pyr's own window's fewer pixels there: it goes on from there under the same spot of
    /// it, and what's stuck to it beside it.
    #[test]
    fn it_goes_on_under_the_hand_on_a_screen_of_another_scale() {
        let _one = alone();
        let around = || {
            let whole = Rect::from_min_size(pos2(3840.0, 0.0), vec2(1920.0, 1080.0));
            let mut a = screen();
            a.screens.push((whole, whole));
            a
        };
        let strip = Rect::from_min_size(pos2(3000.0, 300.0), vec2(510.0, 990.0));
        let share = Rect::from_min_size(pos2(2040.0, 300.0), vec2(960.0, 540.0));
        let mut job = Job::new(Who::Pyr, What::Move, strip, vec![(Who::Share(4), share)], around(), Vec::new());
        // Taken by a spot 300 across and 18 down on it.
        let grab = strip.min + vec2(300.0, 18.0);
        let by = vec2(1500.0, -120.0);
        job.step(by, true, FRAME);
        assert_eq!(job.at, strip.translate(by));
        assert!(!job.other(vec2(510.0, 990.0)) && job.other(vec2(340.0, 660.0)));
        // (Windows has made it two thirds as big, somewhere there; the share's beside it as ever, no other size.)
        let now = Rect::from_min_size(pos2(4600.0, 190.0), vec2(340.0, 660.0));
        let beside = Rect::from_min_size(pos2(4600.0 - 960.0, 190.0), share.size());
        job.goes_on(grab, now, vec![(Who::Share(4), beside)]);
        assert!(!job.other(now.size()) && job.around.k == 1.0, "{}", job.around.k);
        let at = job.step(by, true, FRAME);
        assert_eq!(at.size(), now.size());
        assert!((at.min + vec2(200.0, 12.0) - (grab + by)).length() <= 1.0, "{at:?}");
        assert_eq!(job.windows()[1].1, Rect::from_min_size(at.min - vec2(960.0, 0.0), share.size()));
        // And on from there, wherever the hand goes.
        let to = job.step(by + vec2(-130.0, 77.0), true, FRAME);
        assert_eq!(to, at.translate(vec2(-130.0, 77.0)));
    }

    /// One that's asked for is lit all round, and it goes out by itself.
    #[test]
    fn it_shows_where_it_is() {
        let _one = alone();
        flash(Who::Share(9));
        assert!(lights(Who::Share(9)).0.iter().all(|l| l.how > 0.8 && l.flare == 1.0 && l.along == (0.0, 1.0)));
        let mut frames = 0;
        while glow(FRAME) {
            frames += 1;
        }
        assert!((60..240).contains(&frames), "{frames} frames");
        assert!(!anything_lit());
    }

    /// Up against another window, both sides are lit, as far as they touch.
    #[test]
    fn both_sides_are_lit() {
        let _one = alone();
        let pyr = Rect::from_min_size(pos2(2000.0, 400.0), vec2(510.0, 1080.0));
        let from = Rect::from_min_size(pos2(700.0, 700.0), vec2(960.0, 540.0));
        let around = Around { pyr: Some(pyr), ..screen() };
        let mut job = Job::new(Who::Share(1), What::Move, from, Vec::new(), around, Vec::new());
        let to = vec2(2000.0 - 960.0 - 700.0 - 10.0, 0.0);
        for i in 1..60 {
            let (by, down) = along(&[(0.0, Vec2::ZERO), (0.3, to), (9.0, to)], i as f32 * FRAME);
            job.step(by, down, FRAME);
            glow(FRAME);
        }
        assert_eq!(job.at.max.x, pyr.min.x);
        let (mine, its) = (lights(Who::Share(1)).0[side(Side::Right)], lights(Who::Pyr).0[side(Side::Left)]);
        assert!(mine.how > 0.6 && its.how > 0.6, "{mine:?} {its:?}");
        assert_eq!(mine.along, (0.0, 1.0));
        assert!((its.along.0 - 300.0 / 1080.0).abs() < 0.001 && (its.along.1 - 840.0 / 1080.0).abs() < 0.001, "{its:?}");
        light(&[], &[]);
        while glow(FRAME) {}
    }

    /// What's lit goes out whatever becomes of the window: the share's over with it held at an edge, or it has another shape there and is sent
    /// where that goes. (It stayed lit, and lit's drawn sixty times a second, for good.)
    #[test]
    fn nothing_stays_lit() {
        let _one = alone();
        let from = Rect::from_min_size(pos2(600.0, 700.0), vec2(960.0, 540.0));
        let to = vec2(-600.0 + 12.0 * 1.5, 40.0);
        let held = || {
            let mut job = Job::new(Who::Share(1), What::Move, from, Vec::new(), screen(), Vec::new());
            for i in 1..60 {
                let (by, down) = along(&[(0.0, Vec2::ZERO), (0.3, to), (9.0, to)], i as f32 * FRAME);
                job.step(by, down, FRAME);
                glow(FRAME);
            }
            assert!(lights(Who::Share(1)).0[0].how > 0.6 && !job.done());
            job
        };
        let dark = |jobs: &mut Vec<Job>| {
            for _ in 0..240 {
                for j in jobs.iter_mut() {
                    j.step(to, true, FRAME);
                }
                glow(FRAME);
                jobs.retain(|j| !j.done());
            }
            jobs.is_empty() && !anything_lit()
        };
        let mut lost = held();
        lost.lost();
        assert!(dark(&mut vec![lost]), "its window's gone: {:?}", lights(Who::Share(1)));
        let mut jobs = vec![held()];
        takes_over(&mut jobs, Job::new(Who::Share(1), What::Go(Rect::from_min_size(pos2(0.0, 740.0), vec2(720.0, 720.0))), from, Vec::new(), screen(), Vec::new()));
        assert!(jobs.len() == 1 && dark(&mut jobs), "it's another shape: {:?}", lights(Who::Share(1)));
    }

    /// The button's down as long as Windows says so when it's asked. While that says nothing (a program that's run as administrator is in front)
    /// it's down from the press a share's window hears till it hears otherwise, and never for good.
    #[test]
    fn the_button_as_a_window_hears_it() {
        let after = |all: &[Heard]| all.iter().fold(false, |held, h| holds(held, *h));
        let (press, over) = (Heard::Pressed { told: false }, Heard::Over { down: true });
        assert!(after(&[press]) && after(&[press, over, over]));
        assert!(!after(&[press, over, Heard::LetGo]) && !after(&[press, over, Heard::LetGo, over]));
        // (Let go of where nobody told me.)
        assert!(!after(&[press, over, Heard::Over { down: false }]) && !after(&[press, Heard::Over { down: false }, over]));
        // Asked, it says so: then it's only that.
        assert!(!after(&[Heard::Pressed { told: true }, over]));
        assert!(!after(&[over]), "pressed somewhere else");
    }

    /// Sent somewhere, it glides there and is there, and nothing's lit.
    #[test]
    fn sent_somewhere() {
        let _one = alone();
        let (from, to) = (Rect::from_min_size(pos2(1600.0, 500.0), vec2(450.0, 253.0)), Rect::from_min_size(pos2(640.0, 300.0), vec2(960.0, 540.0)));
        let mut job = Job::new(Who::Share(2), What::Go(to), from, Vec::new(), screen(), Vec::new());
        let seen = go(&mut job, &[(0.0, Vec2::ZERO)]);
        assert_eq!(*seen.last().unwrap(), to);
        let took = seen.len() as f32 * FRAME;
        assert!((0.15..0.6).contains(&took), "{took}");
        for w in seen.windows(2) {
            assert!(w[1].width() >= w[0].width() && w[1].min.x <= w[0].min.x, "it goes one way only: {:?} to {:?}", w[0], w[1]);
        }
        assert!(!anything_lit());
    }

    #[test]
    fn a_path_is_read() {
        let p = path("0 0 0\n0.5 -100 20\nnot a line\n1 -100 40\n");
        assert_eq!(p.len(), 3);
        assert_eq!(along(&p, 0.25), (vec2(-50.0, 10.0), true));
        assert_eq!(along(&p, 0.75), (vec2(-100.0, 30.0), true));
        assert_eq!(along(&p, 2.0), (vec2(-100.0, 40.0), false));
        assert_eq!(along(&[], 0.0), (Vec2::ZERO, false));
    }

    /// (On Windows itself, with a window that's far off every screen.) What the slim window's edge lights as it's pulled goes out by itself, with
    /// no share ever out; a share's window hears the button; and one that's been minimized is there again once it's asked for.
    #[cfg(windows)]
    #[test]
    fn a_real_window() {
        let _one = alone();
        let goes_out = || {
            (0..400).any(|_| {
                std::thread::sleep(Duration::from_millis(10));
                !anything_lit()
            })
        };
        assert!(there::pulled_to_an_edge(), "the screen's edge has it, and it's lit there");
        assert!(goes_out());
        there::with_a_window(|id, window| {
            use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
            use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SW_SHOWMINNOACTIVE, SendMessageW, ShowWindow, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE};
            let h = HWND(window as *mut std::ffi::c_void);
            // SAFETY: this thread's own window.
            let tell = |msg: u32, w: usize| unsafe { SendMessageW(h, msg, Some(WPARAM(w)), Some(LPARAM(0))) };
            // Pressed, moved and let go of; and pressed, and let go of somewhere else. (Whoever's at this PC may be clicking just now, and Windows
            // says so: once more, then.)
            let hears = || {
                [(WM_LBUTTONDOWN, 1), (WM_MOUSEMOVE, 1), (WM_LBUTTONUP, 0), (WM_LBUTTONDOWN, 1), (WM_MOUSEMOVE, 0)].map(|(msg, w)| {
                    tell(msg, w);
                    there::held()
                })
            };
            assert!((0..100).any(|_| hears() == [true, true, false, true, false] || {
                std::thread::sleep(Duration::from_millis(50));
                false
            }));
            // SAFETY: as above.
            let _ = unsafe { ShowWindow(h, SW_SHOWMINNOACTIVE) };
            assert!(unsafe { IsIconic(h) }.as_bool() && rect(Who::Share(id)).is_none());
            front(id);
            assert!(!unsafe { IsIconic(h) }.as_bool() && rect(Who::Share(id)).is_some());
        });
        assert!(goes_out());
    }

    #[test]
    fn how_a_share_touches_another() {
        let a = Rect::from_min_size(pos2(0.0, 100.0), vec2(100.0, 200.0));
        assert_eq!(touched(a, Side::Right, Rect::from_min_size(pos2(100.0, 150.0), vec2(50.0, 50.0))), (0.25, 0.5));
        assert_eq!(touched(a, Side::Top, Rect::from_min_size(pos2(-50.0, 0.0), vec2(100.0, 100.0))), (0.0, 0.5));
    }
}
