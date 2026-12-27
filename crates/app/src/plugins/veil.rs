//! (0.17.1) A program's window while it opens inside Pyr: out of sight till it's in its place and has something to show, and then it comes up out of the picture Pyr has there.
//! Blue, Dec 26, of Pyr Prop Bets, Hearthbound and Torch & Conquer: "it pops out of pyr then snaps in, the whole transition is terrible and not seamless, fix it."
//!
//! What a program does with its window as it starts is its own: it makes it where Windows would have it, shows it once it's drawn something, puts its frame round it as it does, fills the
//! screen maybe. Pyr was told of each of those after it had been seen, and put it right one after another. And whatever's asked of a window waits till its program takes it, which one that's
//! loading doesn't: all of Pyr stood still for as long, 0.8 s for Pyr Prop Bets and 1.4 s for Torch & Conquer.
//!
//! So now a thread of its own sees to it from the moment the program's started. Each of its windows is cut down to nothing as soon as there is one (a window's region, with nothing in it:
//! whatever it does then, nothing of it shows), and stays so while it's taken in and put in its place. When it's drawn and at rest, a picture of what Pyr has on the screen there goes over it,
//! it's made whole under that, and the picture fades. From then on it's `programs`' to keep in its place.
//!
//! (A window's cut down by its own program, as all that's asked of a window is, and one that's loading gets to that only once it's shown itself: Hearthbound's was there for 52 ms, in the middle
//! of the screen with its frame round it. So Pyr stays in front of it till then.)
#![cfg_attr(not(windows), allow(dead_code))]

use std::time::{Duration, Instant};

/// What it's done so far.
#[derive(Clone, Copy, Debug)]
pub struct Opens {
    /// Since when there's been a window.
    found: Option<Instant>,
    /// Since when it's showing (with nothing of it seen); and whether it was Pyr that showed it.
    shown: Option<Instant>,
    by_pyr: bool,
    /// It put its frame back once it was showing: what's made as ours are does that as it shows itself, and that's as soon as it's drawn. (Also where Pyr had shown it by then.)
    drew: bool,
    /// It's said itself that it's there (`@pyr {"op":"ready"}`).
    said: bool,
    /// Since when it answers at once: its program's at its window, and not at its files.
    answers: Option<Instant>,
    /// Where it is and how it looks, and since when.
    as_it_is: Option<((i32, i32, i32, i32), u32)>,
    still: Instant,
}

/// Its window, looked at once.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub shows: bool,
    /// Its frame was round it, and had to be taken off.
    pub framed: bool,
    pub answers: bool,
    /// Where it is (left, top, right, bottom), and its style.
    pub as_it_is: ((i32, i32, i32, i32), u32),
}

/// This long at rest, with something drawn, and it's as it'll stay.
const AT_REST: Duration = Duration::from_millis(120);
/// One that's hidden and has nothing to do but answer waits for Pyr to show it (Pyropoly does).
const WAITS: Duration = Duration::from_millis(100);
/// Shown by Pyr, and at its window for this long: it's drawn.
const DRAWN: Duration = Duration::from_millis(250);
/// However it stands, it's seen by then: nothing's kept from anybody for good.
const AT_LAST: Duration = Duration::from_secs(15);
/// One that began with a hidden window may show its game in another for so long (Torch & Conquer does).
pub const STARTING: Duration = Duration::from_secs(15);

impl Opens {
    pub fn new(now: Instant) -> Opens {
        Opens { found: None, shown: None, by_pyr: false, drew: false, said: false, answers: None, as_it_is: None, still: now }
    }

    /// It's looked at once more. True: it's for Pyr to show.
    pub fn looked(&mut self, now: Instant, l: Look) -> bool {
        self.found.get_or_insert(now);
        if self.as_it_is != Some(l.as_it_is) {
            (self.as_it_is, self.still) = (Some(l.as_it_is), now);
        }
        self.answers = if l.answers { Some(self.answers.unwrap_or(now)) } else { None };
        if l.shows && self.shown.is_none() {
            self.shown = Some(now);
        }
        self.drew |= l.framed && self.shown.is_some();
        let waits = !l.shows && self.shown.is_none() && self.answers.is_some_and(|t| now.duration_since(t) >= WAITS);
        if waits {
            (self.by_pyr, self.shown) = (true, Some(now));
        }
        waits
    }

    /// It has another window now: that's looked at from the beginning.
    pub fn another(&mut self, now: Instant) {
        *self = Opens { found: self.found, said: self.said, ..Opens::new(now) };
    }

    pub fn says_so(&mut self) {
        self.said = true;
    }

    /// Whether it can be seen now: it has something to show, and it's in its place.
    pub fn ready(&self, now: Instant) -> bool {
        let since = |t: Option<Instant>| t.map(|t| now.duration_since(t));
        if since(self.found).is_some_and(|t| t >= AT_LAST) {
            return true;
        }
        let (Some(shown), Some(answers)) = (since(self.shown), since(self.answers)) else { return false };
        let long = if self.by_pyr { DRAWN } else { AT_REST };
        (self.said || self.drew || shown >= long && answers >= long) && now.duration_since(self.still) >= AT_REST
    }
}

/// A picture for over it: the pixels as Windows has them (blue, green, red, and one that's full).
pub struct Picture {
    pub size: (i32, i32),
    pub pixels: Vec<u8>,
}

impl Picture {
    /// The part of a picture of the whole window that's `at` (its left, top, width and height, in pixels).
    pub fn of(whole: &eframe::egui::ColorImage, at: (i32, i32, i32, i32)) -> Option<Picture> {
        let (x, y, w, h) = at;
        let [ww, wh] = whole.size.map(|n| n as i32);
        if w <= 0 || h <= 0 || x < 0 || y < 0 || x + w > ww || y + h > wh {
            return None;
        }
        let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
        for row in y..y + h {
            let from = (row * ww + x) as usize;
            for c in &whole.pixels[from..from + w as usize] {
                pixels.extend_from_slice(&[c.b(), c.g(), c.r(), 255]);
            }
        }
        Some(Picture { size: (w, h), pixels })
    }
}

/// How much of the picture's left, so far into its going (0 to 1): it goes softly at both ends.
fn left(k: f32) -> u8 {
    let k = k.clamp(0.0, 1.0);
    (255.0 * (1.0 - k * k * (3.0 - 2.0 * k))).round() as u8
}

#[cfg(windows)]
pub use win::{Coming, Opening, Taken, answers};

#[cfg(windows)]
mod win {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows::Win32::Graphics::Dwm::DwmFlush;
    use windows::Win32::Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, CreateRectRgn, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
        SelectObject, SetWindowRgn,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GW_HWNDNEXT, GWL_EXSTYLE, GWL_STYLE, GetForegroundWindow, GetTopWindow, GW_OWNER, GetWindow, GetWindowLongPtrW, GetWindowRect,
        GetWindowThreadProcessId, HWND_NOTOPMOST, HWND_TOPMOST, IsWindow, IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SMTO_ABORTIFHUNG, SMTO_BLOCK, SW_HIDE, SW_SHOWNA,
        SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SendMessageTimeoutW, SetWindowPos, ShowWindow, ShowWindowAsync, ULW_ALPHA, UpdateLayeredWindow, WM_NULL,
        WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };
    use windows::core::{BOOL, w};

    use super::super::programs::Insets;
    use super::super::programs::win::{class_name, describe, find_window, framed, give_back, helper, insets, own_again, strip, take, window_rect};
    use super::{AT_LAST, Look, Opens, Picture, STARTING, left};

    /// Where something is: its left and top on the screen, and how wide and high.
    pub type At = (i32, i32, i32, i32);

    fn hwnd(h: isize) -> HWND {
        HWND(h as *mut core::ffi::c_void)
    }

    /// A program's window, taken in and in its place.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Taken {
        pub window: isize,
        /// Its styles before Pyr took it in (put back by Pop out).
        pub styles: (isize, isize),
        pub placed: Option<At>,
        pub inset: Insets,
        /// It was hidden then, and when that was: another it shows by itself in its first moments is its real one, whether or not Pyr showed this one meanwhile.
        pub hidden: bool,
        pub at: Instant,
    }

    struct Shared {
        pid: u32,
        main: isize,
        repaint: Arc<dyn Fn() + Send + Sync>,
        s: Mutex<State>,
        /// It's not to be seen to any longer: open, popped out, or gone.
        over: AtomicBool,
        /// Nothing's seen of its window (or it has something to say in a box of its own): Pyr needn't stay in front of it.
        out_of_sight: AtomicBool,
        /// Its window's as it was to be made here ([`Coming`]).
        made: AtomicBool,
    }

    struct State {
        opens: Opens,
        ready: bool,
        /// Where it goes now (none: its page isn't on the screen).
        place: Option<At>,
        taken: Option<Taken>,
        /// It's to come up now, out of this picture if there is one.
        up: Option<Option<Picture>>,
        /// It's to be a window of its own (popped out).
        free: bool,
    }

    /// A program that's opening, out of sight.
    pub struct Opening(Arc<Shared>);

    /// (0.17.2) One that's been told to come up: what its window's cut down to is for its opening to say till there's a picture over it and it's been made whole under that. With a card over
    /// the page as it opened (a little player, an invite) it was cut at once: it was there for a frame before its picture was, and then it was made whole, card and all.
    pub struct Coming(Arc<Shared>);

    impl Coming {
        /// From now on it's `programs`' to say.
        pub fn over(&self) -> bool {
            self.0.made.load(Ordering::Acquire)
        }
    }

    impl Drop for Opening {
        fn drop(&mut self) {
            // (Told to come up, it does that first, and then it's over by itself.)
            if self.0.now().up.is_none() {
                self.0.over.store(true, Ordering::Release);
            }
        }
    }

    impl Shared {
        fn now(&self) -> MutexGuard<'_, State> {
            self.s.lock().unwrap_or_else(|e| e.into_inner())
        }
    }

    impl Opening {
        /// From now on nothing's seen of any window this program makes, till it's told to come up. `main`: Pyr's own.
        pub fn begins(pid: u32, main: isize, repaint: Arc<dyn Fn() + Send + Sync>) -> Opening {
            let state = State { opens: Opens::new(Instant::now()), ready: false, place: None, taken: None, up: None, free: false };
            let o = Arc::new(Shared { pid, main, repaint, s: Mutex::new(state), over: AtomicBool::new(false), out_of_sight: AtomicBool::new(false), made: AtomicBool::new(false) });
            let its = o.clone();
            if let Err(e) = std::thread::Builder::new().name("pyr-in-front".into()).spawn(move || stays_in_front(&its)) {
                tracing::warn!("Pyr doesn't stay in front of a program's window: {e}");
            }
            let its = o.clone();
            if let Err(e) = std::thread::Builder::new().name("pyr-veil".into()).spawn(move || Veil { o: its, veiled: Vec::new(), nudged: 0, from: Instant::now() }.sees_to_it()) {
                tracing::warn!("a program's window opens as it does by itself: {e}");
                o.over.store(true, Ordering::Release);
                o.made.store(true, Ordering::Release);
            }
            Opening(o)
        }

        /// Where it goes on the screen.
        pub fn goes(&self, place: Option<At>) {
            self.0.now().place = place;
        }

        pub fn says_so(&self) {
            self.0.now().opens.says_so();
        }

        /// It has something to show, and it's in its place.
        pub fn ready(&self) -> bool {
            self.0.now().ready
        }

        pub fn taken(&self) -> Option<Taken> {
            self.0.now().taken
        }

        /// It comes up. What it has is `programs`' from now on.
        pub fn up(self, picture: Option<Picture>) -> Option<(Taken, Coming)> {
            let mut s = self.0.now();
            s.up = Some(picture);
            s.taken.map(|t| (t, Coming(self.0.clone())))
        }

        /// It's to be a window of its own, whatever it's at (popped out). Its thread sees to that, last of all it does: the program may be at its files yet and take nothing, and what had been
        /// asked of its window by then came after it had been given back.
        pub fn let_be(self) {
            self.0.now().free = true;
        }
    }

    struct Veil {
        o: Arc<Shared>,
        /// Its windows that nothing's seen of.
        veiled: Vec<isize>,
        /// How often its size was changed and changed back (see `Embedded::step`).
        nudged: u32,
        from: Instant,
    }

    impl Veil {
        fn sees_to_it(mut self) {
            // (For as long as it isn't open: they may have gone to a chat as it loaded, and be back in an hour. It ended after three minutes, and the game never came up.)
            while !self.o.over.load(Ordering::Acquire) {
                self.covers_new_ones();
                // (That may have waited for it for a long while: it's been popped out since, or closed.)
                if self.o.over.load(Ordering::Acquire) {
                    break;
                }
                self.takes_it_in();
                let up = self.o.now().up.take();
                if let Some(picture) = up {
                    self.o.over.store(true, Ordering::Release);
                    let (t, elsewhere) = {
                        let s = self.o.now();
                        (s.taken, s.place.is_none())
                    };
                    if let Some(t) = t {
                        self.veiled.retain(|h| *h != t.window);
                        // (They've gone elsewhere meanwhile: it's put away before it's whole. It was there over the chat they'd gone to for a frame.)
                        if elsewhere {
                            let _ = unsafe { ShowWindow(hwnd(t.window), SW_HIDE) };
                        }
                        comes_up(&self.o, t, picture);
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(match self.from.elapsed().as_secs() {
                    0..20 => 3,
                    20..60 => 20,
                    _ => 60,
                }));
            }
            self.o.made.store(true, Ordering::Release);
            // Whatever else it has is seen as it is.
            for h in std::mem::take(&mut self.veiled) {
                uncover(h, None);
            }
            let free = {
                let s = self.o.now();
                s.taken.filter(|_| s.free)
            };
            if let Some(t) = free {
                unsafe { give_back(hwnd(t.window), Some(t.styles)) };
            }
        }

        fn covers_new_ones(&mut self) {
            struct Search {
                pid: u32,
                found: Vec<isize>,
            }
            unsafe extern "system" fn each(w: HWND, lp: LPARAM) -> BOOL {
                let s = unsafe { &mut *(lp.0 as *mut Search) };
                let mut pid = 0u32;
                unsafe { GetWindowThreadProcessId(w, Some(&mut pid)) };
                if pid == s.pid {
                    s.found.push(w.0 as isize);
                }
                BOOL(1)
            }
            let mut s = Search { pid: self.o.pid, found: Vec::new() };
            unsafe {
                let _ = EnumWindows(Some(each), LPARAM(&mut s as *mut Search as isize));
            }
            for h in s.found {
                if self.veiled.contains(&h) {
                    continue;
                }
                if !of_its_own(h) {
                    if class_name(hwnd(h)) == A_BOX && unsafe { IsWindowVisible(hwnd(h)).as_bool() } {
                        self.o.out_of_sight.store(true, Ordering::Release);
                    }
                    continue;
                }
                self.veiled.push(h);
                unsafe {
                    // (Windows keeps the region, and frees it with the window.)
                    let _ = SetWindowRgn(hwnd(h), Some(CreateRectRgn(0, 0, 0, 0)), false);
                }
            }
        }

        /// Its window, once there is one: Pyr's, with no frame, in its place. All of it waits for the program, so none of it's done with what others wait for held.
        fn takes_it_in(&mut self) {
            let (had, place) = {
                let s = self.o.now();
                (s.taken, s.place)
            };
            let had = had.filter(|t| unsafe { IsWindow(Some(hwnd(t.window))).as_bool() });
            // (A message box isn't its window, unless there's nothing else of it for a good while.)
            let found = find_window(self.o.pid).filter(|(h, _)| of_its_own(*h) || had.is_none() && self.from.elapsed() > AT_LAST);
            let shows = |h: isize| unsafe { IsWindowVisible(hwnd(h)).as_bool() };
            let new = match (had, found) {
                (None, Some((h, _))) => Some(h),
                // (It shows another than the one it began with. That one may be showing too: Pyr shows one that's hidden and does nothing but answer.)
                (Some(t), Some((h, true))) if h != t.window && (t.hidden && t.at.elapsed() < STARTING || !shows(t.window)) => Some(h),
                _ => None,
            };
            if let Some(h) = new {
                tracing::info!(pid = self.o.pid, window = %describe(hwnd(h)), "taking a program's window in, out of sight");
                // (The one before is nobody's again, and still nothing's seen of it. It was Pyr's for good, and where the program went back to it, it was never found.)
                if let Some(t) = had {
                    unsafe {
                        let _ = ShowWindowAsync(hwnd(t.window), SW_HIDE);
                        own_again(hwnd(t.window), t.styles);
                    }
                }
                let hidden = !shows(h);
                let styles = take(hwnd(h), hwnd(self.o.main));
                self.nudged = 0;
                let mut s = self.o.now();
                s.opens.another(Instant::now());
                (s.taken, s.ready) = (Some(Taken { window: h, styles, placed: None, inset: Insets::default(), hidden, at: Instant::now() }), false);
                self.o.out_of_sight.store(true, Ordering::Release);
            }
            let Some(mut t) = (if new.is_some() { self.o.now().taken } else { had }) else { return };
            let w = hwnd(t.window);
            let was_framed = framed(w);
            if was_framed {
                strip(w);
            }
            if let Some(p) = place {
                let now = window_rect(w);
                if t.placed.is_none() || t.placed.map(|p| (p.0, p.1, p.0 + p.2, p.1 + p.3)) == now {
                    t.inset = insets(w);
                }
                let at = t.inset.around(p);
                // (Its frame taken off, the part it draws in is bigger, and it may only hear of that as its size changes: that's changed, and changed back.)
                let nudge = t.placed.is_none() || was_framed && self.nudged < 5;
                if nudge || t.placed != Some(at) || now != Some((at.0, at.1, at.0 + at.2, at.1 + at.3)) {
                    let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER;
                    unsafe {
                        if nudge {
                            self.nudged += 1;
                            let _ = SetWindowPos(w, None, at.0, at.1, at.2, (at.3 - 1).max(1), flags);
                        }
                        let _ = SetWindowPos(w, None, at.0, at.1, at.2, at.3, flags);
                    }
                    t.placed = Some(at);
                }
            }
            let shows = unsafe { IsWindowVisible(w).as_bool() };
            let look = Look { shows, framed: was_framed, answers: answers(w), as_it_is: (window_rect(w).unwrap_or_default(), unsafe { GetWindowLongPtrW(w, GWL_STYLE) } as u32) };
            let (show, ready) = {
                let mut s = self.o.now();
                let now = Instant::now();
                let show = s.opens.looked(now, look);
                let ready = s.opens.ready(now) && t.placed.is_some();
                let new = ready && !s.ready;
                (s.taken, s.ready) = (Some(t), ready);
                (show, new)
            };
            unsafe {
                if place.is_none() && shows {
                    // (They've gone elsewhere meanwhile: what's typed there isn't to go to this.)
                    let _ = ShowWindowAsync(w, SW_HIDE);
                } else if place.is_some() && (show || !shows && ready) {
                    let _ = ShowWindowAsync(w, SW_SHOWNA);
                }
            }
            if ready {
                (self.o.repaint)();
            }
        }
    }

    /// Whether it's kept on top of everything.
    fn on_top(w: HWND) -> bool {
        unsafe { GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
    }

    /// The programs Pyr's staying in front of just now, by their numbers.
    static BEHIND: Mutex<Vec<u32>> = Mutex::new(Vec::new());

    /// Pyr stays in front of whatever the program shows, till nothing's seen of that. Only where Pyr's what they're at, and no longer than that; and it goes under what's kept on top of
    /// everything (the taskbar, a film in a corner).
    fn stays_in_front(o: &Shared) {
        const FOR: Duration = Duration::from_secs(60);
        let (main, only) = (hwnd(o.main), SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        let goes = |after: HWND| unsafe { SetWindowPos(main, Some(after), 0, 0, 0, 0, only).is_ok() };
        let behind = || BEHIND.lock().unwrap_or_else(|e| e.into_inner());
        // (Windows may name none, for a moment: while one gives way to another. And a program's window that's in Pyr is Pyr.)
        let pyrs = |w: HWND| w.is_invalid() || w == main || unsafe { GetWindow(w, GW_OWNER) }.is_ok_and(|by| by == main);
        let mut all = behind();
        // (Two opened one right after the other: it's in front already, and stays so till neither needs it.)
        let alone = all.is_empty();
        if alone && (!pyrs(unsafe { GetForegroundWindow() }) || on_top(main)) {
            return;
        }
        all.push(o.pid);
        drop(all);
        if alone {
            to_the_front(main, goes);
        }
        let from = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(if from.elapsed() < Duration::from_secs(20) { 3 } else { 12 }));
            let front = unsafe { GetForegroundWindow() };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(front, Some(&mut pid)) };
            // (They've gone to something else: that's in front, and Pyr's right after it.)
            let elsewhere = !pyrs(front) && pid != std::process::id() && !behind().contains(&pid);
            if elsewhere || o.out_of_sight.load(Ordering::Acquire) || o.over.load(Ordering::Acquire) || from.elapsed() > FOR {
                let mut all = behind();
                all.retain(|p| *p != o.pid);
                if (elsewhere || all.is_empty()) && on_top(main) && !(elsewhere && !on_top(front) && goes(front) && !on_top(main)) {
                    goes(HWND_NOTOPMOST);
                }
                return;
            }
        }
    }

    fn to_the_front(main: HWND, goes: impl Fn(HWND) -> bool) {
        let mut last = None;
        let mut w = unsafe { GetTopWindow(None) };
        while let Ok(h) = w
            && on_top(h)
        {
            if unsafe { IsWindowVisible(h).as_bool() } {
                last = Some(h);
            }
            w = unsafe { GetWindow(h, GW_HWNDNEXT) };
        }
        // (After the last of those that's seen, it's on top too if there's one more after that, and mostly there is: things others have out of sight.)
        if !last.is_some_and(|h| goes(h) && on_top(main)) {
            goes(HWND_TOPMOST);
        }
    }

    /// Whether its program's at its window: one that's loading takes nothing that's sent to it.
    pub fn answers(w: HWND) -> bool {
        unsafe { SendMessageTimeoutW(w, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG | SMTO_BLOCK, 12, None).0 != 0 }
    }

    /// What Windows calls a message box.
    const A_BOX: &str = "#32770";

    /// Whether it may be the program's window. A message box isn't: one that can't start says why in it. Nor what libraries make for themselves.
    fn of_its_own(h: isize) -> bool {
        let class = class_name(hwnd(h));
        let tool = unsafe { GetWindowLongPtrW(hwnd(h), GWL_EXSTYLE) } as u32 & WS_EX_NOACTIVATE.0 != 0;
        class != A_BOX && !tool && !helper(&class)
    }

    /// Whole again, or cut down to this part of it (left, top, right, bottom).
    fn uncover(h: isize, part: Option<(i32, i32, i32, i32)>) {
        unsafe {
            if IsWindow(Some(hwnd(h))).as_bool() {
                let part = part.map(|(l, t, r, b)| CreateRectRgn(l, t, r, b));
                let _ = SetWindowRgn(hwnd(h), part, true);
            }
        }
    }

    /// How long the picture takes to go.
    const FADES: f32 = 0.26;

    /// It comes up: the picture over it first, then it's whole under that, and the picture goes.
    fn comes_up(o: &Shared, t: Taken, picture: Option<Picture>) {
        let (h, i) = (t.window, t.inset);
        let part = t.placed.filter(|_| !i.is_none()).map(|p| (i.left, i.top, p.2 - i.right, p.3 - i.bottom));
        let curtain = picture.and_then(|p| Curtain::over(h, (i.left, i.top), p));
        if curtain.is_some() {
            frames(2);
        }
        uncover(h, part);
        // (Whatever's over the page is seen through it from here on, and it's in the picture too: it stays where it is as that goes.)
        o.made.store(true, Ordering::Release);
        (o.repaint)();
        let Some(c) = curtain else { return };
        // (What it has to show is there, under the picture, before any of that goes.)
        frames(4);
        let from = Instant::now();
        loop {
            let k = from.elapsed().as_secs_f32() / FADES;
            if k >= 1.0 || unsafe { !IsWindow(Some(hwnd(h))).as_bool() } {
                break;
            }
            c.shows(left(k));
            hears();
            frames(1);
        }
    }

    /// Waits till so many more pictures have been on the screen.
    fn frames(n: u32) {
        for _ in 0..n {
            let t = Instant::now();
            if unsafe { DwmFlush() }.is_err() || t.elapsed() < Duration::from_millis(1) {
                std::thread::sleep(Duration::from_millis(8));
            }
        }
    }

    /// Whatever Windows has to tell this thread's window: with nobody to hear it, others wait.
    fn hears() {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
    }

    unsafe extern "system" fn curtains(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(w, m, wp, lp) }
    }

    /// A picture in a window of its own, right over the program's, that the mouse goes through.
    struct Curtain {
        window: HWND,
        over: isize,
        inset: (i32, i32),
        dc: HDC,
        bitmap: HBITMAP,
        size: SIZE,
    }

    impl Curtain {
        fn over(h: isize, inset: (i32, i32), p: Picture) -> Option<Curtain> {
            unsafe {
                let module = GetModuleHandleW(None).ok()?;
                let class = WNDCLASSW { lpfnWndProc: Some(curtains), hInstance: module.into(), lpszClassName: w!("PyrCurtain"), ..Default::default() };
                // (There already, the second time.)
                RegisterClassW(&class);
                let dc = CreateCompatibleDC(None);
                let size = SIZE { cx: p.size.0, cy: p.size.1 };
                let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size.cx, biHeight: -size.cy, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
                let mut bits = std::ptr::null_mut();
                let Ok(bitmap) = CreateDIBSection(Some(dc), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut bits, None, 0) else {
                    let _ = DeleteDC(dc);
                    return None;
                };
                // SAFETY: it's four bytes for each of its pixels, and the picture's no more than that.
                if bits.is_null() || p.pixels.len() != size.cx as usize * size.cy as usize * 4 {
                    let _ = (DeleteObject(bitmap.into()), DeleteDC(dc));
                    return None;
                }
                std::ptr::copy_nonoverlapping(p.pixels.as_ptr(), bits as *mut u8, p.pixels.len());
                SelectObject(dc, bitmap.into());
                // (Owned by the program's window: that's what keeps it right over that, whichever of them's used.)
                let how = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
                let window = CreateWindowExW(how, w!("PyrCurtain"), w!(""), WS_POPUP, 0, 0, size.cx, size.cy, Some(hwnd(h)), None, Some(module.into()), None);
                let Ok(window) = window else {
                    let _ = (DeleteObject(bitmap.into()), DeleteDC(dc));
                    return None;
                };
                let c = Curtain { window, over: h, inset, dc, bitmap, size };
                let whole = c.shows(255);
                let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
                whole.then_some(c)
            }
        }

        /// This much of it (of 255), where the program's window is now.
        fn shows(&self, much: u8) -> bool {
            unsafe {
                let mut r = RECT::default();
                if GetWindowRect(hwnd(self.over), &mut r).is_err() {
                    return false;
                }
                let at = POINT { x: r.left + self.inset.0, y: r.top + self.inset.1 };
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: much, AlphaFormat: AC_SRC_ALPHA as u8 };
                // (The picture's handed over once: after that it's only how much of it. On a big screen it's thirty megabytes.)
                if much < 255 && UpdateLayeredWindow(self.window, None, Some(&at), None, None, None, COLORREF(0), Some(&blend), ULW_ALPHA).is_ok() {
                    return true;
                }
                UpdateLayeredWindow(self.window, None, Some(&at), Some(&self.size), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA).is_ok()
            }
        }
    }

    impl Drop for Curtain {
        fn drop(&mut self) {
            unsafe {
                let _ = (DestroyWindow(self.window), DeleteDC(self.dc), DeleteObject(self.bitmap.into()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: ((i32, i32, i32, i32), u32) = ((0, 0, 800, 600), 1);
    const HIDDEN: Look = Look { shows: false, framed: false, answers: false, as_it_is: HERE };

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// A game as ours are: its window's there and hidden while it loads (and answers nobody), and it shows itself with its frame round it once it's drawn. It isn't seen till that's off
    /// again and it's at rest.
    #[test]
    fn a_game_that_shows_itself_once_its_drawn() {
        let t = Instant::now();
        let mut o = Opens::new(t);
        for n in (0..900).step_by(16) {
            assert!(!o.looked(t + ms(n), HIDDEN) && !o.ready(t + ms(n)), "{n}");
        }
        // (It answers a moment before it shows itself: that's no reason for Pyr to.)
        assert!(!o.looked(t + ms(890), Look { answers: true, ..HIDDEN }));
        let shown = Look { shows: true, answers: true, ..HIDDEN };
        assert!(!o.looked(t + ms(900), Look { framed: true, as_it_is: ((90, 90, 900, 700), 2), ..shown }));
        assert!(!o.ready(t + ms(900)));
        o.looked(t + ms(916), Look { as_it_is: ((0, 0, 800, 599), 1), ..shown });
        o.looked(t + ms(932), shown);
        assert!(!o.ready(t + ms(1040)), "it was put in its place a moment ago");
        assert!(o.ready(t + ms(1052)));
        // It moves once more before anybody's seen it: not yet, then.
        o.looked(t + ms(1053), Look { as_it_is: ((5, 0, 805, 600), 1), ..shown });
        assert!(!o.ready(t + ms(1060)));
    }

    /// One that waits for Pyr to show it, as Pyropoly does: it's shown once it does nothing but answer, and seen once it's been at its window for a while. If it goes on loading then, that's
    /// waited for.
    #[test]
    fn one_that_pyr_shows() {
        let t = Instant::now();
        let mut o = Opens::new(t);
        o.looked(t, HIDDEN);
        o.looked(t + ms(200), Look { answers: true, ..HIDDEN });
        assert!(!o.looked(t + ms(299), Look { answers: true, ..HIDDEN }) && o.looked(t + ms(300), Look { answers: true, ..HIDDEN }));
        let shown = Look { shows: true, answers: true, ..HIDDEN };
        assert!(!o.looked(t + ms(316), shown), "once is enough");
        assert!(!o.ready(t + ms(400)));
        o.looked(t + ms(450), Look { answers: false, ..shown });
        assert!(!o.ready(t + ms(900)), "it's at its files again");
        o.looked(t + ms(1_000), shown);
        assert!(!o.ready(t + ms(1_249)) && o.ready(t + ms(1_250)));
    }

    /// One that shows itself as it's made, one that says itself when it's there, one that has another window, and one that never comes to rest: all are seen in the end.
    #[test]
    fn however_it_goes_its_seen() {
        let t = Instant::now();
        let shown = Look { shows: true, answers: true, ..HIDDEN };
        let mut o = Opens::new(t);
        o.looked(t, shown);
        assert!(!o.ready(t + ms(119)) && o.ready(t + ms(120)));
        let mut o = Opens::new(t);
        o.looked(t, HIDDEN);
        o.says_so();
        assert!(!o.ready(t + ms(500)), "there's nothing of it yet");
        o.looked(t + ms(500), Look { as_it_is: ((1, 0, 801, 600), 1), ..shown });
        assert!(o.ready(t + ms(620)));
        o.another(t + ms(620));
        assert!(!o.ready(t + ms(1_700)));
        let mut o = Opens::new(t);
        for n in (0..15_000).step_by(50) {
            o.looked(t + ms(n), Look { framed: n % 100 == 0, as_it_is: ((n as i32, 0, 800, 600), 1), ..shown });
            assert!(!o.ready(t + ms(n)));
        }
        assert!(o.ready(t + ms(15_000)));
        assert!(!Opens::new(t).ready(t + Duration::from_secs(60)), "with no window there's nothing to see");
    }

    #[test]
    fn the_picture_over_it_is_what_was_there() {
        use eframe::egui::{Color32, ColorImage};
        let whole = ColorImage::new([4, 3], (0..12).map(|n| Color32::from_rgb(n, 100 + n, 200)).collect());
        let p = Picture::of(&whole, (1, 1, 2, 2)).unwrap();
        assert_eq!((p.size, p.pixels), ((2, 2), vec![200, 105, 5, 255, 200, 106, 6, 255, 200, 109, 9, 255, 200, 110, 10, 255]));
        assert!(Picture::of(&whole, (3, 0, 2, 2)).is_none() && Picture::of(&whole, (-1, 0, 2, 2)).is_none() && Picture::of(&whole, (0, 0, 0, 2)).is_none());
        assert_eq!((left(0.0), left(0.5), left(1.0), left(3.0)), (255, 128, 0, 0));
        assert!((1..100).all(|n| left(n as f32 / 100.0) <= left((n - 1) as f32 / 100.0)));
    }
}
