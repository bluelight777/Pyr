//! (Pyr, 0.17.1) Whether the window has the keyboard, as the system last said it.
//!
//! An app hears of that with its next frame, and there may be none: a window that's just gone to another workspace is drawn no more (on Wayland its last picture is never
//! taken, and the next waits for that). Pyr took itself to be in front then, and what came in for read.

use std::sync::atomic::{AtomicU8, Ordering};

/// 0: not said yet; 1: it hasn't; 2: it has.
static FOCUSED: AtomicU8 = AtomicU8::new(0);

/// As the system last said of the app's own window (none: it hasn't yet). From any thread.
pub fn is() -> Option<bool> {
    match FOCUSED.load(Ordering::Relaxed) {
        0 => None,
        n => Some(n == 2),
    }
}

pub(crate) fn said(focused: bool) {
    FOCUSED.store(1 + u8::from(focused), Ordering::Relaxed);
}
