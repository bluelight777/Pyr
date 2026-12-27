//! (Pyr, 0.17.3) The app's other windows: those it shows with [`egui::Context::show_viewport_deferred`].
//!
//! On Windows one's made in the middle of the screen, as big as that screen would have it, with nothing on it. So it's kept off the screen
//! as it's made (cloaked: it's there and it's painted, and nobody sees it) till the app has it where it goes, with something on it, and says
//! so ([`seen`]). And there's its [`handle`], for what egui has no word for.

use egui::{ViewportBuilder, ViewportId};
#[cfg(windows)]
use parking_lot::Mutex;

/// Those there are, and what Windows calls them.
#[cfg(windows)]
static THERE: Mutex<Vec<(ViewportId, isize)>> = Mutex::new(Vec::new());

/// What Windows calls that window of the app's (its HWND). `None`: there's no such window (yet, or any more).
#[cfg(windows)]
pub fn handle(id: ViewportId) -> Option<isize> {
    THERE.lock().iter().find(|w| w.0 == id).map(|w| w.1)
}

/// It's where it goes, and it's been painted: from now on it's seen.
pub fn seen(id: ViewportId) {
    #[cfg(windows)]
    if let Some(window) = handle(id) {
        crate::place::cloak(window as _, false);
    }
    #[cfg(not(windows))]
    let _ = id;
}

/// What one's made with: not shown yet, on Windows.
pub(crate) fn unseen(builder: &ViewportBuilder) -> ViewportBuilder {
    let mut builder = builder.clone();
    if cfg!(windows) {
        builder.visible = Some(false);
    }
    builder
}

/// It's been made: shown now, for all the system knows, and cloaked.
#[cfg_attr(not(windows), expect(unused_variables))]
pub(crate) fn made(id: ViewportId, window: &winit::window::Window, builder: &ViewportBuilder) {
    #[cfg(windows)]
    {
        use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
        if let Ok(RawWindowHandle::Win32(h)) = window.window_handle().map(|h| h.as_raw()) {
            let h = h.hwnd.get();
            crate::place::cloak(h as _, true);
            let mut there = THERE.lock();
            there.retain(|w| w.0 != id);
            there.push((id, h));
        }
        if builder.visible != Some(false) {
            window.set_visible(true);
        }
    }
}

/// Only those `there` says are left.
#[cfg_attr(not(windows), expect(unused_variables))]
pub(crate) fn left(there: impl Fn(ViewportId) -> bool) {
    #[cfg(windows)]
    THERE.lock().retain(|w| there(w.0));
}
