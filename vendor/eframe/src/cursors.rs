//! (Pyr, 0.16.27) The window's mouse pointer from pictures of the app's own, by the system (so it
//! moves as the system's does, not a frame behind). The app says which of egui's pointers have one
//! ([`set`]); the rest stay the system's. egui-winit goes on setting the system's, and right after
//! it, this puts the app's in its place.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use egui::CursorIcon;
use egui_winit::winit;
use winit::window::{CustomCursor, Window, WindowId};

use crate::native::event_loop_context::with_current_event_loop;

/// A pointer: its picture (RGBA, not premultiplied) and the pixel of it that clicks.
#[derive(Clone)]
pub struct Pointer {
    /// Which of egui's it stands in for.
    pub icons: &'static [CursorIcon],
    /// Red, green, blue and how solid, row by row.
    pub rgba: Vec<u8>,
    /// Its width and height, in the screen's pixels.
    pub size: [u16; 2],
    /// The pixel that clicks, from its top left.
    pub at: [u16; 2],
}

static WANTED: Mutex<Vec<Pointer>> = Mutex::new(Vec::new());
/// Goes up each time they change (0: never set, and nothing here does anything).
static CHANGE: AtomicU64 = AtomicU64::new(0);

/// The app's pointers from now on (none: the system's).
pub fn set(pointers: Vec<Pointer>) {
    if pointers.is_empty() && CHANGE.load(Ordering::Acquire) == 0 {
        return;
    }
    *WANTED.lock().unwrap_or_else(|e| e.into_inner()) = pointers;
    CHANGE.fetch_add(1, Ordering::Release);
}

#[derive(Default)]
struct Made {
    change: u64,
    pointers: Vec<(&'static [CursorIcon], CustomCursor)>,
    /// What each window shows, while the pointer's over it.
    shown: HashMap<WindowId, (CursorIcon, u64)>,
}

thread_local! {
    static MADE: RefCell<Made> = RefCell::default();
}

/// After egui-winit's had its turn at `icon`. `over`: whether the pointer's over the window.
pub(crate) fn show(window: &Window, icon: CursorIcon, over: bool) {
    let change = CHANGE.load(Ordering::Acquire);
    if change == 0 {
        return;
    }
    MADE.with_borrow_mut(|made| {
        if !over {
            made.shown.remove(&window.id());
            return;
        }
        let before = made.shown.get(&window.id()).copied();
        if before == Some((icon, change)) {
            return;
        }
        if made.change != change {
            let wanted = WANTED.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let Some(pointers) = with_current_event_loop(|events| {
                wanted
                    .into_iter()
                    .filter_map(|p| {
                        let [w, h] = p.size;
                        match CustomCursor::from_rgba(p.rgba, w, h, p.at[0], p.at[1]) {
                            Ok(source) => Some((p.icons, events.create_custom_cursor(source))),
                            Err(e) => {
                                log::warn!("a pointer's picture can't be used: {e}");
                                None
                            }
                        }
                    })
                    .collect()
            }) else {
                return;
            };
            made.pointers = pointers;
            made.change = change;
        }
        if let Some((_, c)) = made.pointers.iter().find(|(icons, _)| icons.contains(&icon)) {
            window.set_cursor(c.clone());
        } else if before.is_none_or(|(was, _)| was == icon) {
            // The app's was here and is gone, or may have been (the pointer's been away since): egui-winit thinks the
            // system's is still up.
            if let Some(plain) = plain(icon) {
                window.set_cursor(plain);
            }
        }
        made.shown.insert(window.id(), (icon, change));
    });
}

/// The system's own for those the app can have pictures for (0.16.29: any of them).
fn plain(icon: CursorIcon) -> Option<winit::window::CursorIcon> {
    use winit::window::CursorIcon as W;
    Some(match icon {
        CursorIcon::Default => W::Default,
        CursorIcon::PointingHand => W::Pointer,
        CursorIcon::Text => W::Text,
        CursorIcon::VerticalText => W::VerticalText,
        CursorIcon::Grab => W::Grab,
        CursorIcon::Grabbing => W::Grabbing,
        CursorIcon::Move => W::Move,
        CursorIcon::AllScroll => W::AllScroll,
        CursorIcon::ContextMenu => W::ContextMenu,
        CursorIcon::Help => W::Help,
        CursorIcon::Progress => W::Progress,
        CursorIcon::Wait => W::Wait,
        CursorIcon::Cell => W::Cell,
        CursorIcon::Crosshair => W::Crosshair,
        CursorIcon::Alias => W::Alias,
        CursorIcon::Copy => W::Copy,
        CursorIcon::NoDrop => W::NoDrop,
        CursorIcon::NotAllowed => W::NotAllowed,
        CursorIcon::ResizeHorizontal => W::EwResize,
        CursorIcon::ResizeNeSw => W::NeswResize,
        CursorIcon::ResizeNwSe => W::NwseResize,
        CursorIcon::ResizeVertical => W::NsResize,
        CursorIcon::ResizeEast => W::EResize,
        CursorIcon::ResizeSouthEast => W::SeResize,
        CursorIcon::ResizeSouth => W::SResize,
        CursorIcon::ResizeSouthWest => W::SwResize,
        CursorIcon::ResizeWest => W::WResize,
        CursorIcon::ResizeNorthWest => W::NwResize,
        CursorIcon::ResizeNorth => W::NResize,
        CursorIcon::ResizeNorthEast => W::NeResize,
        CursorIcon::ResizeColumn => W::ColResize,
        CursorIcon::ResizeRow => W::RowResize,
        CursorIcon::ZoomIn => W::ZoomIn,
        CursorIcon::ZoomOut => W::ZoomOut,
        CursorIcon::None => return None,
    })
}
