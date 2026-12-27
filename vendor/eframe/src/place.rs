//! (Pyr, 0.16.29) Where the window opens, in the screens' own pixels, and maximized or not, before it's first shown.
//!
//! `ViewportBuilder` has a place and a size too, in points: how many pixels that is is up to the screen the window's on as it's made,
//! which is the main one, whichever it's going to. And a window that's to be maximized on another screen has to be there first.

use parking_lot::Mutex;
use winit::dpi::{PhysicalPosition, PhysicalSize};

/// Where a window goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opens {
    /// Its corner (none: wherever the system has it).
    pub at: Option<[i32; 2]>,
    /// How big what's in it is.
    pub size: [u32; 2],
    /// Over its whole screen: the corner and the size are what it goes back to.
    pub maximized: bool,
}

static OPENS: Mutex<Option<Opens>> = Mutex::new(None);

/// The next window that's made opens like this (and the ones after it, till it's told otherwise).
pub fn open(how: Option<Opens>) {
    *OPENS.lock() = how;
}

/// A window that's just been made, and hasn't been shown yet, put there: if there's a screen there, and no bigger than that is.
pub(crate) fn put(window: &winit::window::Window) {
    let Some(how) = *OPENS.lock() else { return };
    let screens: Vec<[i32; 4]> = window.available_monitors().map(|m| (m.position(), m.size())).map(|(p, s)| [p.x, p.y, p.x + s.width as i32, p.y + s.height as i32]).collect();
    let (at, size) = fitted(how, &screens);
    if let Some([x, y]) = at {
        window.set_outer_position(PhysicalPosition::new(x, y));
    }
    let _ = window.request_inner_size(PhysicalSize::new(size[0], size[1]));
    if how.maximized {
        // (Windows shows a window as it's maximized, whether it's to be seen yet or not, and winit hides it again after: an empty window over
        // the whole screen for a quarter of a second, before the real one.)
        #[cfg(windows)]
        let _unseen = Unseen::new(window);
        window.set_maximized(true);
    }
}

/// A window that isn't on the screen whatever Windows says of it, for as long as this is here.
#[cfg(windows)]
struct Unseen(windows_sys::Win32::Foundation::HWND);

#[cfg(windows)]
impl Unseen {
    fn new(window: &winit::window::Window) -> Option<Unseen> {
        use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
        let RawWindowHandle::Win32(h) = window.window_handle().ok()?.as_raw() else { return None };
        let unseen = Unseen(h.hwnd.get() as _);
        cloak(unseen.0, true);
        Some(unseen)
    }
}

#[cfg(windows)]
impl Drop for Unseen {
    fn drop(&mut self) {
        cloak(self.0, false);
    }
}

/// A window of this program's is there and painted, and nobody sees it, or they do again.
#[cfg(windows)]
#[expect(unsafe_code)]
pub(crate) fn cloak(window: windows_sys::Win32::Foundation::HWND, on: bool) {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
    let on = i32::from(on);
    // SAFETY: Windows reads the four bytes it's told of, and does nothing about a window that's gone.
    unsafe {
        DwmSetWindowAttribute(window, DWMWA_CLOAK as u32, (&raw const on).cast(), 4);
    }
}

/// Its corner if the middle of its top is on one of the `screens` (left, top, right, bottom), and its size, no more than that screen's.
/// (Its test's in the app: `place.rs`.)
pub fn fitted(how: Opens, screens: &[[i32; 4]]) -> (Option<[i32; 2]>, [u32; 2]) {
    let on = how.at.and_then(|[x, y]| {
        let (mx, my) = (x + how.size[0] as i32 / 2, y + 16);
        screens.iter().find(|s| (s[0]..s[2]).contains(&mx) && (s[1]..s[3]).contains(&my))
    });
    // (None: the main screen, whose corner everything's counted from.)
    let room = on.or(screens.iter().min_by_key(|s| s[0].abs() + s[1].abs()));
    let size = room.map_or(how.size, |s| [how.size[0].min((s[2] - s[0]).max(1) as u32), how.size[1].min((s[3] - s[1]).max(1) as u32)]);
    (how.at.filter(|_| on.is_some()), size)
}
