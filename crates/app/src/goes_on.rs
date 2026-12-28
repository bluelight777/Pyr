//! (0.17.3) Pyr goes on while a menu of Windows' own is open on it. Blue, Dec 27: "when someone right clicks on Pyr in the taskbar they cannot hit push to talk while in that menu."
//!
//! A menu of Windows' own, the one on Pyr's icon by the clock or its window's (Alt + Space, Shift + right-click on the taskbar), runs a loop of its own on the window's thread till it's closed. Push to
//! talk's key is heard all the while and the voice goes out, as neither's done on that thread (tried on a real Windows 11: heard by the others a tenth of a second after the key, as ever). But:
//!
//! - nothing in that loop woke winit when the next picture was due, so Pyr's window stood still for as long as the menu was open: no ring, no bars, nothing to say that the key was down or that anybody
//!   talked. A timer has it look at what's due meanwhile ([`eframe::again::look`]).
//! - the key went to the menu too: Windows' bell at each time it repeats, the menu closed by Alt or F10, and whatever's the only thing in it that begins with that letter, picked. While push to talk's
//!   on, its key is nothing to the menu.
//!
//! (The taskbar button's menu is the taskbar's, another program: Pyr goes on under it by itself.)

use std::cell::RefCell;
use std::sync::Arc;

use pyr_engine::Engine;
use pyr_engine::hotkey::win_keys;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HHOOK, KillTimer, MSG, MSGF_MENU, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, WH_MSGFILTER, WM_ENTERMENULOOP, WM_EXITMENULOOP, WM_NCDESTROY, WM_TIMER,
};

/// The timer's number, on whichever window has the menu.
const TICK: usize = 0x5079;
/// How often it looks (in milliseconds: the least Windows does).
const EVERY: u32 = 10;
/// The listener's number on Pyr's window.
const MINE: usize = 0x5079_6d6e;

thread_local! {
    /// Push to talk's key while a menu's open, if push to talk's on.
    static TALK: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Pyr's window's own menu, while it's open; and the engine, to ask what the key is.
    static OPEN: RefCell<Option<GoesOn>> = const { RefCell::new(None) };
    static ENGINE: RefCell<Option<Arc<Engine>>> = const { RefCell::new(None) };
}

/// Kept for as long as a menu of Windows' own is open on `window`, one of this thread's: Pyr goes on under it.
pub(crate) struct GoesOn {
    window: HWND,
    hook: Option<HHOOK>,
}

impl GoesOn {
    pub(crate) fn under_a_menu(window: HWND, engine: &Engine) -> GoesOn {
        let talk = {
            let st = engine.state();
            (st.settings.input_mode == pyr_engine::config::InputMode::PushToTalk).then(|| st.settings.ptt_key.clone())
        };
        Self::with(window, talk)
    }

    /// (`talk`: push to talk's key, if that's on.)
    fn with(window: HWND, talk: Option<String>) -> GoesOn {
        let on = talk.is_some();
        TALK.with(|t| *t.borrow_mut() = talk);
        // SAFETY: a window of this thread's, and a function that's always there.
        unsafe {
            SetTimer(Some(window), TICK, EVERY, None);
            let hook = if on { SetWindowsHookExW(WH_MSGFILTER, Some(filter), None, GetCurrentThreadId()) } else { return GoesOn { window, hook: None } };
            GoesOn { window, hook: hook.inspect_err(|e| tracing::info!("push to talk's key goes to the menu too: {e}")).ok() }
        }
    }
}

impl Drop for GoesOn {
    fn drop(&mut self) {
        // SAFETY: both are as they were made.
        unsafe {
            let _ = KillTimer(Some(self.window), TICK);
            if let Some(h) = self.hook.take() {
                let _ = UnhookWindowsHookEx(h);
            }
        }
        TALK.with(|t| *t.borrow_mut() = None);
    }
}

/// What a window that has a menu open makes of its timer. (Whether it was that.)
pub(crate) fn ticked(msg: u32, wparam: WPARAM) -> bool {
    let it = msg == WM_TIMER && wparam.0 == TICK;
    if it {
        eframe::again::look();
    }
    it
}

/// What's said to a menu of this thread's comes by here first: push to talk's key goes no further.
unsafe extern "system" fn filter(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == MSGF_MENU as i32 && l.0 != 0 {
        // SAFETY: with that code, Windows gives the message it's about.
        let m = unsafe { &*(l.0 as *const MSG) };
        let its = TALK.with(|t| t.try_borrow().is_ok_and(|t| t.as_deref().is_some_and(|k| win_keys::is_of(k, m.message, m.wParam.0, m.lParam.0))));
        if its {
            return LRESULT(1);
        }
    }
    // SAFETY: as it was given.
    unsafe { CallNextHookEx(None, code, w, l) }
}

/// Listens for Pyr's window's own menu.
pub(crate) fn listen(main: HWND, engine: Arc<Engine>) {
    ENGINE.with(|e| *e.borrow_mut() = Some(engine));
    // SAFETY: Pyr's own window, on the thread that made it.
    unsafe {
        let _ = SetWindowSubclass(main, Some(menus), MINE, 0);
    }
}

unsafe extern "system" fn menus(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    match msg {
        WM_ENTERMENULOOP => {
            let on = ENGINE.with(|e| e.borrow().clone()).map(|e| GoesOn::under_a_menu(h, &e));
            // (Whatever was there is let go of once it's out of here.)
            let _was = OPEN.with(|o| std::mem::replace(&mut *o.borrow_mut(), on));
        }
        WM_EXITMENULOOP => {
            let _was = OPEN.with(|o| o.borrow_mut().take());
        }
        WM_TIMER if ticked(msg, w) => return LRESULT(0),
        // SAFETY: the window's going; what's its is given back.
        WM_NCDESTROY => unsafe {
            let _was = OPEN.with(|o| o.borrow_mut().take());
            let _ = RemoveWindowSubclass(h, Some(menus), MINE);
        },
        _ => {}
    }
    // SAFETY: as it was given.
    unsafe { DefSubclassProc(h, msg, w, l) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{CallMsgFilterW, MSGF_DIALOGBOX, WM_KEYDOWN, WM_KEYUP, WM_MOUSEMOVE, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN};

    /// Whether a menu of this thread's would hear nothing of it, as Windows asks for each message before the menu has it.
    fn kept_from_a_menu(message: u32, wparam: usize, lparam: isize) -> bool {
        let m = MSG { message, wParam: WPARAM(wparam), lParam: LPARAM(lparam), ..Default::default() };
        // SAFETY: a message that's there while it's asked about.
        unsafe { CallMsgFilterW(&m, MSGF_MENU as i32) }.as_bool()
    }

    /// Under a menu push to talk's key is nothing to it, down, held or let go; every other key is what it was, and with push to talk off, or the menu closed, so is that one.
    #[test]
    fn the_talk_key_is_nothing_to_a_menu() {
        let v = |message| kept_from_a_menu(message, 0x56, 0x2f << 16);
        assert!(!v(WM_KEYDOWN));
        {
            let _on = GoesOn::with(HWND::default(), Some("V".into()));
            assert!(v(WM_KEYDOWN) && v(WM_KEYUP) && v(WM_SYSKEYDOWN));
            // (D is Do Not Disturb or Deafen, the arrows and Enter go through the menu, Escape closes it.)
            for (key, place) in [(0x44, 0x20), (0x28, 0x50), (0x0d, 0x1c), (0x1b, 0x01)] {
                assert!(!kept_from_a_menu(WM_KEYDOWN, key, place << 16), "{key:x}");
            }
            assert!(!kept_from_a_menu(WM_MOUSEMOVE, 0, 0));
            let m = MSG { message: WM_KEYDOWN, wParam: WPARAM(0x56), ..Default::default() };
            // SAFETY: as above. (Not a menu's: a box of Windows' own, with somewhere to type maybe.)
            assert!(!unsafe { CallMsgFilterW(&m, MSGF_DIALOGBOX as i32) }.as_bool());
        }
        assert!(!v(WM_KEYDOWN));
        {
            // Left Alt closes a menu, unless it's what I talk with. The other one does as ever.
            let _on = GoesOn::with(HWND::default(), Some("LAlt".into()));
            assert!(kept_from_a_menu(WM_SYSKEYDOWN, 0x12, 0x38 << 16) && kept_from_a_menu(WM_SYSKEYUP, 0x12, 0x38 << 16));
            assert!(!kept_from_a_menu(WM_SYSKEYDOWN, 0x12, 0x0138 << 16));
        }
        {
            let _on = GoesOn::with(HWND::default(), Some("Mouse4".into()));
            assert!(kept_from_a_menu(WM_XBUTTONDOWN, 1 << 16, 0) && !kept_from_a_menu(WM_XBUTTONDOWN, 2 << 16, 0));
        }
        let _on = GoesOn::with(HWND::default(), None);
        assert!(!v(WM_KEYDOWN), "push to talk's off: V is a letter like any other");
    }

    /// Every menu of Windows' own that Pyr opens has this with it: without it Pyr's window stands still till it's closed.
    #[test]
    fn pyr_goes_on_under_each_of_them() {
        let mut n = 0;
        for (name, file) in [("tray.rs", include_str!("tray.rs")), ("compact.rs", include_str!("compact.rs")), ("titlebar.rs", include_str!("titlebar.rs")), ("app.rs", include_str!("app.rs"))] {
            for (i, _) in file.match_indices("TrackPopupMenu(") {
                n += 1;
                let before = &file[file[..i].char_indices().rev().nth(200).map_or(0, |c| c.0)..i];
                assert!(before.contains("goes_on::GoesOn::under_a_menu("), "{name}: a menu Pyr stands still under");
            }
        }
        assert!(n > 0);
    }
}
