//! Pyr's icon by the clock (the Windows notification area, or "system tray").
//!
//! Click the icon to open Pyr; right-click it to see who's in your call and what they're sharing,
//! share your screen, set your status (Online, Idle, Do Not Disturb or Invisible), mute, deafen,
//! leave voice, check for updates (and update, when there's one), or quit. That menu is Pyr's own
//! (0.17.3, [`crate::tray_menu`]); when it can't be made, it's one of Windows'. The
//! window's close button (and Alt+F4) never quits: it hides Pyr to the icon, so calls and
//! messages keep coming in, like Discord. Only the icon's Quit Pyr (or Settings → Quit)
//! ends it.
//!
//! Unread messages show here too: a speech bubble on the icon (red for mentions and direct
//! messages, the color of embers for the rest) with where they are in its tooltip, and the same
//! sign on the taskbar button, with how many in it, while the window is open.
//!
//! While you talk, the icon's campfire burns (0.16.24, see [`crate::tray_fire`]).
//!
//! egui only runs frames while the window is visible, so nothing here waits for one. The icon's
//! clicks go to a small hidden window of our own, whose window procedure runs on the UI thread
//! inside winit's message loop and shows the main window, talks to the engine or quits right
//! there. Later launches of pyr.exe find that hidden window by its name to bring Pyr back
//! ([`show_running`]) or, for the installer, to ask it to quit ([`quit_running`]).

use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::Duration;

use eframe::egui;
use pyr_engine::Engine;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{CloseHandle, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW,
    HBITMAP, HGDIOBJ, ReleaseDC, ScreenToClient,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    ITaskbarList3, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIIF_NOSOUND, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NIN_BALLOONUSERCLICK, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFY_ICON_INFOTIP_FLAGS, Shell_NotifyIconW, TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, CheckMenuRadioItem, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, FLASHW_ALL, FLASHW_TIMERNOFG, FLASHW_TRAY, FLASHWINFO, FindWindowW, FlashWindowEx, GetCursorPos, GetForegroundWindow, GetIconInfo, GetSystemMetrics, GetWindowThreadProcessId, HICON, ICONINFO,
    IMAGE_ICON, IsIconic, IsWindowVisible, LR_DEFAULTCOLOR,
    LoadImageW, MENU_ITEM_FLAGS, MF_BYCOMMAND, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, SM_CXSMICON, SM_CYSMICON, SM_MENUDROPALIGNMENT, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow,
    SetMenuDefaultItem, ShowWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTALIGN,
    TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP, WM_CONTEXTMENU, WM_ENDSESSION, WM_MOUSEMOVE, WM_NULL, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use crate::unread::For;

/// Class of our hidden window. Its title names the config folder (see [`window_name`]).
const CLASS: PCWSTR = w!("PyrTray");
/// The icon's clicks. With NOTIFYICON_VERSION_4 the event is in the low word of lparam and
/// the icon's position in wparam.
const WM_TRAY: u32 = WM_APP + 1;
/// A later launch of pyr.exe wants the window.
const WM_PYR_SHOW: u32 = WM_APP + 2;
/// `pyr.exe --quit` (the installer) wants us to quit.
const WM_PYR_QUIT: u32 = WM_APP + 3;
/// The close button: hide the window once the current frame is done.
const WM_PYR_HIDE: u32 = WM_APP + 4;
/// What's unread changed (see `watch_unread`): show it on the icon and the taskbar button.
const WM_PYR_UNREAD: u32 = WM_APP + 5;
/// A check for updates asked for from the icon's menu finished: say what it found.
const WM_PYR_UPDATE: u32 = WM_APP + 6;
/// Someone's calling (or a call was missed) while Pyr isn't in front: say so (see
/// `watch_unread`).
const WM_PYR_CALL: u32 = WM_APP + 7;
/// Somebody's written while Pyr isn't in front (see `tell_note`).
const WM_PYR_NOTE: u32 = WM_APP + 8;
/// Something was chosen in the icon's menu (`choose`), and that menu's window has somewhere to go.
const WM_PYR_CHOSEN: u32 = WM_APP + 9;
const WM_PYR_MENU: u32 = WM_APP + 10;
/// Enter or Space on the icon (NIN_SELECT | NINF_KEY).
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
const ICON_ID: u32 = 1;

pub const CMD_OPEN: usize = 1;
const CMD_MUTE: usize = 2;
const CMD_DEAFEN: usize = 3;
const CMD_LEAVE: usize = 4;
pub const CMD_QUIT: usize = 5;
pub const CMD_UPDATE: usize = 6;
pub const CMD_CHECK: usize = 7;
/// My status, one of four (in this order: `CheckMenuRadioItem` marks one of a run).
const CMD_ONLINE: usize = 8;
const CMD_IDLE: usize = 9;
const CMD_DND: usize = 10;
const CMD_INVISIBLE: usize = 11;
/// Compact mode, on or off (compact.rs).
pub const CMD_COMPACT: usize = 12;
/// Share my screen (Pyr's window asks which), or stop.
const CMD_SHARE: usize = 13;

struct State {
    tray: HWND,
    main: HWND,
    engine: Arc<Engine>,
    updater: crate::update::Updater,
    ctx: egui::Context,
    icon: HICON,
    tip: String,
    taskbar_created: u32,
    /// What the icon shows now: the plain icon, or one with a dot, and the tooltip.
    shown: (HICON, String),
    /// The icon with the sign that something's waiting on it, by whose that is; and the taskbar's
    /// signs, by that and by what they say (1 to 9, 9+). Made when first needed.
    signed: std::collections::HashMap<For, HICON>,
    taskbar_signs: std::collections::HashMap<(For, String), HICON>,
    /// The taskbar, for its button's dot (`None` if Windows wouldn't give it to us).
    taskbar: Option<Option<ITaskbarList3>>,
}

thread_local! {
    // Only touched on the UI thread: by the app and by our window procedure.
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Our hidden window, for the unread watcher's thread to wake.
static TRAY: AtomicIsize = AtomicIsize::new(0);
/// What's unread, as the watcher last saw it.
static UNREAD: std::sync::Mutex<Option<crate::unread::Unread>> = std::sync::Mutex::new(None);
/// A call to tell about with a Windows notice: (title, text), and whether to flash the taskbar
/// button too (someone's calling).
static CALL_NOTE: std::sync::Mutex<Option<(String, String, bool)>> = std::sync::Mutex::new(None);
/// A new Pyr to tell of with a Windows notice (0.16.25).
static UPDATE_NOTE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Somebody's written: what to say of it with a Windows notice (0.17.1; see the engine's `notes`).
static NOTE: std::sync::Mutex<Option<pyr_engine::notes::Note>> = std::sync::Mutex::new(None);
/// The conversation the notice that's up is about; and once that's been clicked, the one to go to, till the window's there to.
static ABOUT: std::sync::Mutex<Option<(String, pyr_proto::control::ChannelId)>> = std::sync::Mutex::new(None);
static CLICKED: std::sync::Mutex<Option<(String, pyr_proto::control::ChannelId)>> = std::sync::Mutex::new(None);

/// The icon is showing, so hiding the window is safe: there's a way back.
static SHOWN: AtomicBool = AtomicBool::new(false);

/// The main window, for [`window_in_front`] (which the engine's threads call, so it can't use
/// `STATE`).
static MAIN: AtomicIsize = AtomicIsize::new(0);

/// The main window, once it exists (for the hang recorder's thread).
pub fn main_window() -> Option<HWND> {
    let h = MAIN.load(Ordering::Relaxed);
    (h != 0).then(|| HWND(h as *mut core::ffi::c_void))
}

/// Whether Pyr's window is in front of you: the foreground window, not minimized or hidden in
/// the tray. `None` until there's a window. egui runs no frames while the window is hidden or
/// minimized, so the engine asks this rather than trusting what the last frame saw.
pub fn window_in_front() -> Option<bool> {
    let h = MAIN.load(Ordering::Relaxed);
    if h == 0 {
        return None;
    }
    let main = HWND(h as *mut core::ffi::c_void);
    // Plain reads of window state: fine from any thread. A program open inside Pyr that has
    // the keyboard counts as Pyr.
    unsafe {
        let front = GetForegroundWindow();
        let ours = front == main || crate::plugins::programs::is_embedded(front.0 as isize);
        // (Development builds: `PYR_DEV_IN_FRONT`, for a trial on a desktop nobody's at, where nothing's ever in front.)
        #[cfg(debug_assertions)]
        let ours = ours || pyr_proto::env_set("DEV_IN_FRONT");
        Some(ours && IsWindowVisible(main).as_bool() && !IsIconic(main).as_bool())
    }
}

/// Whether Pyr's window is hidden in the tray (not drawn while it is).
pub fn window_hidden() -> bool {
    let h = MAIN.load(Ordering::Relaxed);
    h != 0 && !unsafe { IsWindowVisible(HWND(h as *mut core::ffi::c_void)) }.as_bool()
}

/// Reads the state without holding a borrow across Win32 calls (those can dispatch messages
/// that end up back here, or in an egui frame that asks [`is_active`]).
fn with_state<R>(f: impl FnOnce(&State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow().ok().and_then(|s| s.as_ref().map(f)))
}

/// The icon by the clock. It's removed when this is dropped.
pub struct Tray(());

impl Tray {
    /// Adds the icon for the app's main window. `config_dir` names this copy of Pyr (one per
    /// profile) so later launches can find it; `tip` is the icon's tooltip.
    pub fn create(
        cc: &eframe::CreationContext<'_>,
        engine: Arc<Engine>,
        updater: crate::update::Updater,
        config_dir: &Path,
        tip: &str,
    ) -> Option<Tray> {
        let main = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => HWND(h.hwnd.get() as *mut core::ffi::c_void),
            _ => {
                tracing::warn!("no window handle, so no tray icon");
                return None;
            }
        };
        MAIN.store(main.0 as isize, Ordering::Relaxed);
        let name = wide(&window_name(config_dir));
        let (tray, icon, taskbar_created) = unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None).ok()?.0);
            let class = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: instance, lpszClassName: CLASS, ..Default::default() };
            // Fails harmlessly when it's already registered (a retry with the other renderer).
            RegisterClassW(&class);
            // A hidden top-level window (not a message-only one): those don't get the
            // "TaskbarCreated" broadcast we need when Explorer restarts.
            let tray = match CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                PCWSTR(name.as_ptr()),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance),
                None,
            ) {
                Ok(h) => h,
                Err(e) => {
                    tracing::warn!("couldn't create the tray window: {e}");
                    pyr_engine::errors::report(format!("Couldn't put Pyr by the clock (tray): {e}"));
                    return None;
                }
            };
            // Icon 1 in pyr.rc, at the size the tray uses (it follows the display scale).
            let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
            let icon = LoadImageW(Some(instance), PCWSTR(1usize as *const u16), IMAGE_ICON, cx, cy, LR_DEFAULTCOLOR)
                .map(|h| HICON(h.0))
                .unwrap_or_default();
            (tray, icon, RegisterWindowMessageW(w!("TaskbarCreated")))
        };
        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                tray,
                main,
                engine: engine.clone(),
                updater,
                ctx: cc.egui_ctx.clone(),
                icon,
                tip: tip.to_string(),
                taskbar_created,
                shown: (icon, tip.to_string()),
                signed: std::collections::HashMap::new(),
                taskbar_signs: std::collections::HashMap::new(),
                taskbar: None,
            })
        });
        TRAY.store(tray.0 as isize, Ordering::Relaxed);
        *REST.lock().unwrap_or_else(|e| e.into_inner()) = unsafe { icon_pixels(icon) }.filter(|(_, w, h)| w == h).map(|(px, w, _)| (px, w));
        crate::goes_on::listen(main, engine.clone());
        watch_unread(engine.clone());
        watch_voice(engine);
        if add_icon() {
            tracing::info!("tray icon added");
        } else {
            // Often just Windows still starting (Pyr opened with it): the icon is added when
            // the taskbar announces itself ("TaskbarCreated").
            tracing::warn!("couldn't add the tray icon yet; the close button will quit Pyr until it's there");
        }
        Some(Tray(()))
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        remove_icon();
        TRAY.store(0, Ordering::Relaxed);
        if let Some(s) = STATE.with(|s| s.borrow_mut().take()) {
            unsafe {
                let _ = DestroyWindow(s.tray);
                for icon in std::iter::once(s.icon).chain(s.signed.values().copied()).chain(s.taskbar_signs.values().copied()) {
                    if !icon.is_invalid() {
                        let _ = DestroyIcon(icon);
                    }
                }
            }
        }
    }
}

/// Looks at what's unread every so often (the window runs no frames while it's hidden, so it
/// can't be the one to notice) and has the window procedure show it when it changes, or when
/// the window is back on the taskbar (its button comes without a dot).
fn watch_unread(engine: Arc<Engine>) {
    let _ = std::thread::Builder::new().name("pyr-unread".into()).spawn(move || {
        let mut last: Option<crate::unread::Unread> = None;
        let mut visible = false;
        let mut again = 0u8;
        // Calls ringing that were told about already, and how many were missed by then.
        let mut rang: Vec<(String, i64, std::time::Instant)> = Vec::new();
        // (The people asking to draw on my screen I've been told of.)
        let mut asked: Vec<(String, u32, std::time::Instant)> = Vec::new();
        let mut missed_told = engine.state().missed_calls;
        // (0.17.2) The programs that keep push to talk's key from Pyr while they're in front, that I've been told of.
        let mut kept_told: Vec<String> = Vec::new();
        loop {
            std::thread::sleep(Duration::from_millis(700));
            let tray = TRAY.load(Ordering::Relaxed);
            if tray == 0 {
                continue;
            }
            // Someone calling, or a call missed, while Pyr's window isn't in front (it rings
            // all the same: see the engine's `ring`): a Windows notice, and the taskbar button
            // flashes for a call.
            let note = {
                let st = engine.state();
                let mut note = None;
                for c in &st.incoming_calls {
                    if !rang.iter().any(|r| r.0 == c.server_key && r.1 == c.channel_id && r.2 == c.since) {
                        let who = st.server(&c.server_key).map(|s| s.member_name(&c.from)).unwrap_or_default();
                        let what = if c.video { "A video call. Open Pyr to answer." } else { "Open Pyr to answer." };
                        note = Some((format!("{who} is calling you"), what.to_string(), true));
                    }
                }
                rang = st.incoming_calls.iter().map(|c| (c.server_key.clone(), c.channel_id, c.since)).collect();
                // (0.16.22) Someone asking to draw on my screen: I'm sharing it, so I'm likely in
                // something else, and Pyr's card is behind it.
                let mut now_asked = Vec::new();
                for s in &st.servers {
                    for (from, since) in &s.draw_asks {
                        if !asked.iter().any(|a| *a == (s.key.clone(), *from, *since)) {
                            let who = s.voice.get(from).map(|p| s.member_name(&p.user_id)).unwrap_or_default();
                            note = note.or_else(|| Some((format!("{who} wants to draw on your screen"), "Open Pyr to say yes or no.".to_string(), false)));
                        }
                        now_asked.push((s.key.clone(), *from, *since));
                    }
                }
                asked = now_asked;
                if st.missed_calls > missed_told {
                    missed_told = st.missed_calls;
                    note = note.or_else(|| Some((format!("Missed call from {}", st.last_missed_from), "They called while you were away.".to_string(), false)));
                }
                note
            };
            // Nobody hears me, and I'd not know: once for each program. (I'm in a call, and not muted; it's been in front for a moment, not just on its way by.)
            let kept = crate::app::key_kept(&engine).filter(|k| k.1 > Duration::from_millis(1200) && !kept_told.contains(&k.0)).map(|k| k.0);
            let kept = kept.filter(|_| engine.state().call.as_ref().is_some_and(|c| !c.muted && !c.deafened));
            let note = match kept {
                Some(name) if note.is_none() => {
                    let said = "Windows keeps your keys to it alone, as it runs as administrator. In any other window push to talk works.";
                    engine.shared.state.write().toast(format!("Push to talk can't hear your key while {name} is in front. {said}"), false);
                    let note = (format!("Push to talk can't hear you in {name}"), said.to_string(), false);
                    kept_told.push(name);
                    Some(note)
                }
                _ => note,
            };
            // (Not in Do Not Disturb: the call shows in Pyr, quietly.)
            if note.is_some() && window_in_front() != Some(true) && !engine.state().settings.dnd {
                *CALL_NOTE.lock().unwrap_or_else(|e| e.into_inner()) = note;
                unsafe {
                    let _ = PostMessageW(Some(HWND(tray as *mut core::ffi::c_void)), WM_PYR_CALL, WPARAM(0), LPARAM(0));
                }
            }
            let now = crate::unread::Unread::of(&engine.state());
            let shown = main_window().is_some_and(|h| unsafe { IsWindowVisible(h).as_bool() });
            if shown && !visible {
                // Explorer takes a moment to make the button: put the dot on a few times.
                again = 3;
            }
            visible = shown;
            if last.as_ref() != Some(&now) || again > 0 {
                again = again.saturating_sub(1);
                *UNREAD.lock().unwrap_or_else(|e| e.into_inner()) = Some(now.clone());
                last = Some(now);
                unsafe {
                    let _ = PostMessageW(Some(HWND(tray as *mut core::ffi::c_void)), WM_PYR_UNREAD, WPARAM(0), LPARAM(0));
                }
            }
        }
    });
}

/// The icon as it rests, and how many pixels it is across, for the fire that's drawn over it.
static REST: std::sync::Mutex<Option<(Vec<u8>, usize)>> = std::sync::Mutex::new(None);
/// The icon's fire is lit: what's unread shows on it, and leaves the icon itself alone.
static BURNING: AtomicBool = AtomicBool::new(false);

/// (0.16.24) Lights the icon's fire while my voice is going out. From a thread of its own, with
/// nothing of the window's: it's lit just the same while Pyr's hidden, minimized or busy drawing.
fn watch_voice(engine: Arc<Engine>) {
    // (The window can be opened again, with the icon; this carries on.)
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    let _ = std::thread::Builder::new().name("pyr-tray-fire".into()).spawn(move || {
        let mut fire = crate::tray_fire::Fire::default();
        let mut frames: Option<crate::tray_fire::Frames> = None;
        let mut last = std::time::Instant::now();
        loop {
            // (Burning, twelve pictures a second; in a call, my voice is looked for twenty times; else
            // only whether there's a call.)
            std::thread::sleep(Duration::from_millis(if !fire.out() { 83 } else if engine.in_call() { 50 } else { 400 }));
            let voice = engine.my_voice().filter(|_| SHOWN.load(Ordering::Relaxed));
            let dt = last.elapsed().as_secs_f32();
            last = std::time::Instant::now();
            if fire.out() && voice.is_none() {
                continue;
            }
            // (The frames are cut to the icon's size the first time they're wanted.)
            if frames.is_none() {
                frames = REST.lock().unwrap_or_else(|e| e.into_inner()).take().and_then(|(px, side)| crate::tray_fire::Frames::new(px, side));
            }
            let Some(f) = &frames else { continue };
            fire.step(dt.min(0.083), voice);
            let tray = HWND(TRAY.load(Ordering::Relaxed) as *mut core::ffi::c_void);
            if fire.out() || tray.is_invalid() {
                // Settled: the icon as it was, its sign as it is now.
                fire = Default::default();
                BURNING.store(false, Ordering::Relaxed);
                unsafe {
                    let _ = PostMessageW(Some(tray), WM_PYR_UNREAD, WPARAM(0), LPARAM(0));
                }
                continue;
            }
            BURNING.store(true, Ordering::Relaxed);
            let (mut px, side) = (f.draw(&fire), f.side());
            let sign = UNREAD.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|u| u.sign());
            if let Some((whose, _)) = sign {
                crate::unread::corner_mark(&mut px, side, side, whose);
            }
            unsafe {
                if let Some(icon) = icon_from_pixels(&px, side, side) {
                    let nid = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: tray, uID: ICON_ID, uFlags: NIF_ICON, hIcon: icon, ..Default::default() };
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                    // (Explorer has its own copy by now.)
                    let _ = DestroyIcon(icon);
                }
            }
        }
    });
}

/// Show what's unread on the icon (its sign and tooltip) and on the taskbar button (UI thread).
fn show_unread() {
    let Some(u) = UNREAD.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
    let sign = u.sign();
    let what = if u.pings > 0 {
        format!("{} mention{} or direct message{}", u.pings, if u.pings == 1 { "" } else { "s" }, if u.pings == 1 { "" } else { "s" })
    } else {
        format!("Unread messages: {}", u.places.join(", "))
    };
    // Only GDI in here, which sends no window messages, so the state can stay borrowed.
    let todo = STATE.with(|cell| {
        let mut b = cell.try_borrow_mut().ok()?;
        let s = b.as_mut()?;
        let icon = match sign {
            None => s.icon,
            Some((whose, _)) => *s.signed.entry(whose).or_insert_with(|| unsafe { signed_icon(s.icon, whose) }.unwrap_or(s.icon)),
        };
        s.shown = (icon, u.tooltip(&s.tip));
        let nid = icon_data(s);
        // The taskbar button: the same sign, with how many (9+ past nine) in it: red for mentions and
        // direct messages, the color of embers for other new messages.
        let (cx, cy) = unsafe { (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON)) };
        let dot = sign.map(|(whose, n)| {
            let label = crate::unread::label(n);
            *s.taskbar_signs.entry((whose, label.clone())).or_insert_with(|| unsafe { sign_icon(cx, cy, whose, &label) }.unwrap_or_default())
        });
        let taskbar = s.taskbar.get_or_insert_with(taskbar_list).clone();
        Some((nid, s.main, dot, taskbar))
    });
    let Some((mut nid, main, dot, taskbar)) = todo else { return };
    unsafe {
        if SHOWN.load(Ordering::Relaxed) {
            // (While the icon's fire burns, the next of its pictures has the sign.)
            let icon = if BURNING.load(Ordering::Relaxed) { Default::default() } else { NIF_ICON };
            nid.uFlags = icon | NIF_TIP | NIF_SHOWTIP;
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
        if let Some(t) = taskbar {
            let text = wide(&what);
            let _ = match dot.filter(|d| !d.is_invalid()) {
                Some(d) => t.SetOverlayIcon(main, d, PCWSTR(text.as_ptr())),
                None => t.SetOverlayIcon(main, HICON::default(), PCWSTR::null()),
            };
        }
    }
}

/// The taskbar's interface for putting a dot on our button.
fn taskbar_list() -> Option<ITaskbarList3> {
    unsafe {
        // Usually done already on this thread (by winit); harmless if so.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let t: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| tracing::warn!("no taskbar badge: {e}"))
            .ok()?;
        t.HrInit().map_err(|e| tracing::warn!("no taskbar badge: {e}")).ok()?;
        Some(t)
    }
}

/// An icon's pixels: BGRA with straight alpha, top row first.
unsafe fn icon_pixels(icon: HICON) -> Option<(Vec<u8>, usize, usize)> {
    unsafe {
        let mut ii = ICONINFO::default();
        GetIconInfo(icon, &mut ii).ok()?;
        let read = |bmp: HBITMAP| -> Option<(Vec<u8>, usize, usize)> {
            let mut bm = BITMAP::default();
            if GetObjectW(HGDIOBJ(bmp.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut BITMAP as *mut _)) == 0 {
                return None;
            }
            let (w, h) = (bm.bmWidth, bm.bmHeight);
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut px = vec![0u8; (w * h * 4) as usize];
            let dc = GetDC(None);
            let lines = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr().cast()), &mut bmi, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            (lines == h).then_some((px, w as usize, h as usize))
        };
        let color = if ii.hbmColor.is_invalid() { None } else { read(ii.hbmColor) };
        let mask = read(ii.hbmMask);
        let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
        let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
        let (mut px, w, h) = color?;
        // An icon without alpha says what's see-through in its mask instead.
        if px.chunks(4).all(|p| p[3] == 0) {
            let (m, mw, mh) = mask?;
            if (mw, mh) != (w, h) {
                return None;
            }
            for (p, q) in px.chunks_mut(4).zip(m.chunks(4)) {
                p[3] = if q[0] == 0 { 255 } else { 0 };
            }
        }
        Some((px, w, h))
    }
}

/// An icon from BGRA pixels (straight alpha, top row first).
unsafe fn icon_from_pixels(px: &[u8], w: usize, h: usize) -> Option<HICON> {
    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let dc = GetDC(None);
        let color = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0);
        ReleaseDC(None, dc);
        let color = color.ok()?;
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(color.0));
            return None;
        }
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits.cast::<u8>(), px.len().min(w * h * 4));
        // The colors carry their own alpha; the mask just has to be there.
        let mask_bits = vec![0u8; w.div_ceil(16) * 2 * h];
        let mask = CreateBitmap(w as i32, h as i32, 1, 1, Some(mask_bits.as_ptr().cast()));
        let ii = ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&ii);
        let _ = DeleteObject(HGDIOBJ(color.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        icon.ok()
    }
}

/// The tray icon with the sign that something's waiting over its upper right corner.
unsafe fn signed_icon(icon: HICON, whose: For) -> Option<HICON> {
    unsafe {
        let (mut px, w, h) = icon_pixels(icon)?;
        crate::unread::corner_mark(&mut px, w, h, whose);
        icon_from_pixels(&px, w, h)
    }
}

/// The taskbar button's sign, with how many are waiting in it.
unsafe fn sign_icon(w: i32, h: i32, whose: For, says: &str) -> Option<HICON> {
    let n = w.min(h).max(8) as usize;
    let px = crate::unread::bubble_pixels(n, whose, says);
    unsafe { icon_from_pixels(&px, n, n) }
}

/// Whether the icon is showing (so the close button may hide the window).
pub fn is_active() -> bool {
    SHOWN.load(Ordering::Relaxed)
}

/// There's a tray window (the icon may still need adding, e.g. Explorer was restarting).
pub fn available() -> bool {
    with_state(|_| ()).is_some()
}

/// Makes sure the icon is showing, adding it again if it went missing. True if it's there.
pub fn ensure_icon() -> bool {
    SHOWN.load(Ordering::Relaxed) || add_icon()
}

/// A little notice from the icon (Windows shows it as a toast).
pub fn notify(title: &str, text: &str) {
    notice(title, text, NIIF_INFO, None);
}

/// (`about`: the conversation a click on it goes to; else it's only Pyr's window that comes up.)
fn notice(title: &str, text: &str, how: NOTIFY_ICON_INFOTIP_FLAGS, about: Option<(String, pyr_proto::control::ChannelId)>) {
    *ABOUT.lock().unwrap_or_else(|e| e.into_inner()) = about;
    let Some(mut nid) = with_state(icon_data) else { return };
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = how;
    for (dst, src) in nid.szInfoTitle.iter_mut().zip(title.encode_utf16().take(63)) {
        *dst = src;
    }
    for (dst, src) in nid.szInfo.iter_mut().zip(text.encode_utf16().take(255)) {
        *dst = src;
    }
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

/// Quit Pyr for real (Settings → Quit Pyr): the same as the icon's Quit.
pub fn quit() -> ! {
    quit_now("Settings")
}

/// Take the icon away before the process exits by itself (an update quitting the app).
pub fn prepare_exit() {
    crate::watchdog::quitting();
    remove_icon();
    crate::plugins::programs::close_all_now();
}

/// Hide the window to the tray, once the current frame is done.
pub fn hide_main() {
    if let Some(tray) = with_state(|s| s.tray) {
        unsafe {
            let _ = PostMessageW(Some(tray), WM_PYR_HIDE, WPARAM(0), LPARAM(0));
        }
    }
}

fn hide_main_now() {
    if let Some(main) = with_state(|s| s.main) {
        unsafe {
            let _ = ShowWindow(main, SW_HIDE);
        }
        // Programs open inside Pyr hide with it.
        crate::plugins::programs::hide_all();
    }
}

#[cfg(feature = "shots")]
pub fn shots_hide(hide: bool) {
    if hide {
        hide_main();
    } else {
        choose(CMD_OPEN);
    }
}

fn show_main() {
    let Some((main, ctx)) = with_state(|s| (s.main, s.ctx.clone())) else { return };
    unsafe {
        let _ = ShowWindow(main, if IsIconic(main).as_bool() { SW_RESTORE } else { SW_SHOW });
        let _ = SetForegroundWindow(main);
        refresh_pointer(main);
    }
    ctx.request_repaint();
}

/// The window only hears about the pointer when it lands somewhere new (winit), and ignores
/// clicks until it knows where the pointer is (egui). So after hiding, a click on the very
/// pixel of the last one (the close button, with the window brought back from the keyboard)
/// would do nothing until the mouse moved. Tell the window afresh where the pointer is: first
/// somewhere it can't be, then where it really is.
unsafe fn refresh_pointer(main: HWND) {
    let mut p = POINT::default();
    unsafe {
        if GetCursorPos(&mut p).is_err() || !ScreenToClient(main, &mut p).as_bool() {
            return;
        }
        let at = |x: i32, y: i32| LPARAM((((y as u16 as u32) << 16) | x as u16 as u32) as isize);
        let _ = PostMessageW(Some(main), WM_MOUSEMOVE, WPARAM(0), at(-32000, -32000));
        let _ = PostMessageW(Some(main), WM_MOUSEMOVE, WPARAM(0), at(p.x, p.y));
    }
}

/// Quit without waiting for a frame (there are none while the window is hidden): what closing
/// the window does, then exit.
fn quit_now(from: &str) -> ! {
    tracing::info!("quitting ({from})");
    crate::watchdog::quitting();
    let state = with_state(|s| (s.main, s.engine.clone()));
    remove_icon();
    if let Some((main, engine)) = state {
        unsafe {
            let _ = ShowWindow(main, SW_HIDE);
        }
        // Programs open inside Pyr close with it, and a video of YouTube's.
        crate::plugins::programs::close_all_now();
        crate::webview::close_open();
        crate::studio::last::write_all();
        // Leave voice, save settings and read markers, close server connections.
        engine.shutdown();
        // A moment for those goodbyes to go out before the process ends.
        std::thread::sleep(Duration::from_millis(300));
        crate::webview::settle(Duration::from_millis(800));
    }
    std::process::exit(0);
}

/// The icon's menu: Pyr's own, or if that can't be made, Windows'.
fn show_menu(tray: HWND, x: i32, y: i32) {
    let Some((engine, ctx)) = with_state(|s| (s.engine.clone(), s.ctx.clone())) else { return };
    // (In front from the click on: Windows lets the one that is say which window's next.)
    unsafe {
        let _ = SetForegroundWindow(tray);
    }
    if !crate::tray_menu::open(&ctx, &engine, x, y) {
        show_windows_menu(tray, x, y);
    }
}

/// Something chosen in Pyr's own menu that Windows' has too: done once the current frame is.
pub fn choose(cmd: usize) {
    post(WM_PYR_CHOSEN, cmd);
}

/// Pyr's own menu has somewhere to go, once the current frame is done.
pub fn settle_menu() {
    post(WM_PYR_MENU, 0);
}

fn post(what: u32, with: usize) {
    if let Some(tray) = with_state(|s| s.tray) {
        unsafe {
            let _ = PostMessageW(Some(tray), what, WPARAM(with), LPARAM(0));
        }
    }
}

fn show_windows_menu(tray: HWND, x: i32, y: i32) {
    use crate::update::Status;
    let Some((engine, updater)) = with_state(|s| (s.engine.clone(), s.updater.clone())) else { return };
    // Updating: "Update Pyr to 0.7.3" once there's a newer version (its progress while it
    // downloads), and Check for updates.
    let status = updater.status();
    let update = match &status {
        Status::Available(m) => Some(format!("Update Pyr to {}", m.version)),
        Status::Downloading(done, total) => Some(format!("Downloading the update ({}%)", done * 100 / (*total).max(1))),
        Status::Ready(..) => Some("Installing the update…".to_string()),
        _ => None,
    }
    .map(|l| wide(&l));
    let busy = matches!(status, Status::Downloading(..) | Status::Ready(..));
    let checking = updater.checking();
    let grey = |off: bool| -> MENU_ITEM_FLAGS { if off { MF_GRAYED } else { MENU_ITEM_FLAGS(0) } };
    let (muted, deafened) = engine.voice_prefs();
    let leave = {
        let st = engine.state();
        st.call.as_ref().map(|c| {
            let place = st.call_place(&c.server_key, c.channel_id);
            match (place.is_empty(), st.is_dm_call(&c.server_key, c.channel_id)) {
                (true, _) => "Leave voice".to_string(),
                (false, true) => format!("Hang up ({place})"),
                (false, false) => format!("Leave voice ({place})"),
            }
        })
    };
    let leave = leave.map(|s| wide(&s));
    let sharing = engine.state().call.as_ref().is_some_and(|c| c.screen_on);
    let check = |on: bool| -> MENU_ITEM_FLAGS { if on { MF_CHECKED } else { MF_UNCHECKED } };
    let compact = engine.state().settings.compact;
    // My status, as my status menu in the window has it (Online: idle by itself when I'm away).
    // (`Mine`: `Status` here is the updater's.)
    use pyr_engine::idle::Status as Mine;
    let mine = match engine.status() {
        Mine::Online => CMD_ONLINE,
        Mine::Idle => CMD_IDLE,
        Mine::Dnd => CMD_DND,
        Mine::Invisible => CMD_INVISIBLE,
    };
    let cmd = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN, w!("Open Pyr"));
        let _ = SetMenuDefaultItem(menu, CMD_OPEN as u32, 0);
        let _ = AppendMenuW(menu, MF_STRING | check(compact), CMD_COMPACT, w!("Compact mode"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, CMD_ONLINE, w!("Online"));
        let _ = AppendMenuW(menu, MF_STRING, CMD_IDLE, w!("Idle"));
        let _ = AppendMenuW(menu, MF_STRING, CMD_DND, w!("Do Not Disturb"));
        let _ = AppendMenuW(menu, MF_STRING, CMD_INVISIBLE, w!("Invisible"));
        // (A dot by the one I'm on.)
        let _ = CheckMenuRadioItem(menu, CMD_ONLINE as u32, CMD_INVISIBLE as u32, mine as u32, MF_BYCOMMAND.0);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING | grey(leave.is_none()), CMD_SHARE, if sharing { w!("Stop sharing your screen") } else { w!("Share your screen…") });
        let _ = AppendMenuW(menu, MF_STRING | check(muted), CMD_MUTE, w!("Mute"));
        let _ = AppendMenuW(menu, MF_STRING | check(deafened), CMD_DEAFEN, w!("Deafen"));
        if let Some(label) = &leave {
            let _ = AppendMenuW(menu, MF_STRING, CMD_LEAVE, PCWSTR(label.as_ptr()));
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        if let Some(label) = &update {
            let _ = AppendMenuW(menu, MF_STRING | grey(busy), CMD_UPDATE, PCWSTR(label.as_ptr()));
        }
        if !busy {
            let label = if checking { w!("Checking for updates…") } else { w!("Check for updates") };
            let _ = AppendMenuW(menu, MF_STRING | grey(checking), CMD_CHECK, label);
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, w!("Quit Pyr"));
        // Without this the menu doesn't go away when you click somewhere else.
        let _ = SetForegroundWindow(tray);
        let align = if GetSystemMetrics(SM_MENUDROPALIGNMENT) != 0 { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | align;
        // (Pyr goes on under it, and push to talk's key is nothing to it.)
        let on = crate::goes_on::GoesOn::under_a_menu(tray, &engine);
        let cmd = TrackPopupMenu(menu, flags, x, y, None, tray, None).0 as usize;
        drop(on);
        let _ = PostMessageW(Some(tray), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        cmd
    };
    chosen(cmd);
}

/// What was chosen in the icon's menu, done.
fn chosen(cmd: usize) {
    use crate::update::Status;
    use pyr_engine::idle::Status as Mine;
    let Some((engine, updater)) = with_state(|s| (s.engine.clone(), s.updater.clone())) else { return };
    let (muted, deafened) = engine.voice_prefs();
    match cmd {
        CMD_OPEN => show_main(),
        // (The window folds, or opens out, as it's next drawn.)
        CMD_COMPACT => {
            let settings = engine.state().settings.clone();
            engine.update_settings(pyr_engine::config::Settings { compact: !settings.compact, ..settings });
            show_main();
        }
        CMD_SHARE => {
            if engine.state().call.as_ref().is_some_and(|c| c.screen_on) {
                engine.stop_screen();
            } else {
                crate::tray_menu::want(crate::tray_menu::Wanted::Share);
                show_main();
            }
        }
        CMD_ONLINE => engine.set_status(Mine::Online),
        CMD_IDLE => engine.set_status(Mine::Idle),
        CMD_DND => engine.set_status(Mine::Dnd),
        CMD_INVISIBLE => engine.set_status(Mine::Invisible),
        CMD_MUTE => engine.set_mute(!muted),
        CMD_DEAFEN => engine.set_deafen(!deafened),
        CMD_LEAVE => engine.leave_voice(),
        CMD_QUIT => quit_now("tray icon"),
        // Download it, with the window open so its Update button (in the title strip) shows how
        // it's going (and the window's frames install it once it's here).
        CMD_UPDATE => {
            if let Status::Available(m) = updater.status() {
                updater.download(m);
            }
            show_main();
        }
        CMD_CHECK => {
            // The answer comes back to our window procedure (Windows notices must come from
            // this thread).
            let tray = TRAY.load(Ordering::Relaxed);
            updater.check_now(crate::update::Asker::Tray, move || {
                if tray != 0 {
                    unsafe {
                        let _ = PostMessageW(Some(HWND(tray as *mut core::ffi::c_void)), WM_PYR_UPDATE, WPARAM(0), LPARAM(0));
                    }
                }
            });
        }
        _ => {}
    }
}

/// Tells about a call with a Windows notice (and flashes the taskbar button while someone's
/// calling, until Pyr is brought to the front).
fn tell_call() {
    let Some((title, text, flash)) = CALL_NOTE.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    notify(&title, &text);
    if let (true, Some(main)) = (flash, main_window()) {
        let info = FLASHWINFO { cbSize: std::mem::size_of::<FLASHWINFO>() as u32, hwnd: main, dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG, uCount: 0, dwTimeout: 0 };
        unsafe {
            let _ = FlashWindowEx(&info);
        }
    }
}

/// (0.16.25) A new Pyr is out, and Pyr's window isn't in front: a Windows notice says so, and clicking it
/// brings Pyr up, the Update button at its top. (From the updater's thread: the window procedure shows it.)
pub fn tell_update(version: &str) {
    *UPDATE_NOTE.lock().unwrap_or_else(|e| e.into_inner()) = Some(version.to_string());
    let tray = TRAY.load(Ordering::Relaxed);
    if tray != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(tray as *mut core::ffi::c_void)), WM_PYR_UPDATE, WPARAM(0), LPARAM(0));
        }
    }
}

/// (0.17.1) Somebody's written, and Pyr's window isn't in front: a Windows notice says who, where and what. (From the engine's threads: the window procedure shows it.
/// Several at once are one notice, the last one's: of those that are to me, if there's one of them.)
pub fn tell_note(note: pyr_engine::notes::Note) {
    {
        let mut n = NOTE.lock().unwrap_or_else(|e| e.into_inner());
        // (The window's been told of that one, and hasn't come to it yet.)
        if n.as_ref().is_some_and(|waiting| waiting.to_me && !note.to_me) {
            return;
        }
        *n = Some(note);
    }
    let tray = TRAY.load(Ordering::Relaxed);
    if tray != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(tray as *mut core::ffi::c_void)), WM_PYR_NOTE, WPARAM(0), LPARAM(0));
        }
    }
}

/// The conversation of a notice that's been clicked, once.
pub fn clicked_note() -> Option<(String, pyr_proto::control::ChannelId)> {
    CLICKED.lock().unwrap_or_else(|e| e.into_inner()).take()
}

fn show_note() {
    let Some(n) = NOTE.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    // (They may be back by now.)
    if window_in_front() == Some(true) {
        return;
    }
    // (With no sound of Windows' own: Pyr's has been heard, or they'd have none.)
    notice(&n.title, &n.text, NIIF_INFO | NIIF_NOSOUND, n.channel.map(|c| (n.server.clone(), c)));
    // To me: the taskbar button flashes too, three times, and stays lit.
    if let (true, Some(main)) = (n.to_me, main_window()) {
        let info = FLASHWINFO { cbSize: std::mem::size_of::<FLASHWINFO>() as u32, hwnd: main, dwFlags: FLASHW_TRAY, uCount: 3, dwTimeout: 0 };
        unsafe {
            let _ = FlashWindowEx(&info);
        }
    }
}

/// Says what a check for updates asked for from the menu found, with a Windows notice (the
/// window may well be hidden); and a release that's out by itself.
fn tell_update_answers() {
    use crate::update::Checked;
    if let Some(v) = UPDATE_NOTE.lock().unwrap_or_else(|e| e.into_inner()).take() {
        tracing::info!("telling of Pyr {v} with a Windows notice");
        notify(&format!("Pyr {v} is out"), "Click here, then Update at the top of Pyr's window. Pyr restarts and puts you back where you were.");
    }
    let answers = with_state(|s| s.updater.take_answers(crate::update::Asker::Tray)).unwrap_or_default();
    for answer in answers {
        match answer {
            Checked::UpToDate => {
                notify("Pyr is up to date", &format!("You have the newest version, Pyr {}.", crate::update::current_version()))
            }
            Checked::Found(v) => notify(
                &format!("Pyr {v} is out"),
                &format!("Click Update at the top of Pyr's window, or right-click the Pyr icon by the clock and choose Update Pyr to {v}."),
            ),
            // (Windows has room for a couple of lines: the window says it all.)
            Checked::Held(v) => notify(&format!("Pyr {v} is out, but not for this PC yet"), "Windows won't open it until Microsoft knows it. Your Pyr works as ever, and it keeps checking."),
            Checked::Trying(v) => notify(&format!("Pyr {v} is out"), "Windows is being asked whether it'll open it on this PC. The Update button comes if it will."),
            Checked::Failed(e) => notify("Couldn't check for updates", &e),
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            match (lparam.0 as u32) & 0xffff {
                // The icon, or one of its notices (someone calling, say), clicked.
                NIN_SELECT | NIN_KEYSELECT => show_main(),
                NIN_BALLOONUSERCLICK => {
                    if let Some(about) = ABOUT.lock().unwrap_or_else(|e| e.into_inner()).take() {
                        *CLICKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(about);
                    }
                    show_main();
                }
                WM_CONTEXTMENU => {
                    let x = (wparam.0 & 0xffff) as u16 as i16 as i32;
                    let y = ((wparam.0 >> 16) & 0xffff) as u16 as i16 as i32;
                    show_menu(hwnd, x, y);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_PYR_SHOW => {
            show_main();
            LRESULT(0)
        }
        WM_PYR_HIDE => {
            hide_main_now();
            LRESULT(0)
        }
        WM_PYR_UNREAD => {
            show_unread();
            LRESULT(0)
        }
        WM_PYR_UPDATE => {
            tell_update_answers();
            LRESULT(0)
        }
        WM_PYR_CHOSEN => {
            chosen(wparam.0);
            LRESULT(0)
        }
        WM_PYR_MENU => {
            crate::tray_menu::settle();
            LRESULT(0)
        }
        WM_PYR_CALL => {
            tell_call();
            LRESULT(0)
        }
        WM_PYR_NOTE => {
            show_note();
            LRESULT(0)
        }
        WM_PYR_QUIT => quit_now("asked to by another launch, like the installer"),
        WM_TIMER if crate::goes_on::ticked(msg, wparam) => LRESULT(0),
        WM_ENDSESSION if wparam.0 != 0 => {
            // Windows is signing out or shutting down: save what quitting would save.
            if let Some(engine) = with_state(|s| s.engine.clone()) {
                engine.shutdown();
            }
            remove_icon();
            LRESULT(0)
        }
        _ if msg != 0 && with_state(|s| s.taskbar_created) == Some(msg) => {
            // Explorer restarted (or the taskbar was rebuilt) and dropped every icon: add ours
            // again.
            if SHOWN.load(Ordering::Relaxed) {
                remove_icon();
            }
            add_icon();
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// The icon as it shows now (its dot and tooltip included, so adding it again after Explorer
/// restarts keeps them).
fn icon_data(s: &State) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: s.tray,
        uID: ICON_ID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: WM_TRAY,
        hIcon: s.shown.0,
        ..Default::default()
    };
    for (dst, src) in nid.szTip.iter_mut().zip(s.shown.1.encode_utf16().take(127)) {
        *dst = src;
    }
    nid
}

fn add_icon() -> bool {
    let Some(mut nid) = with_state(icon_data) else { return false };
    let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };
    if ok {
        nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        unsafe {
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &nid);
        }
    }
    SHOWN.store(ok, Ordering::Relaxed);
    ok
}

fn remove_icon() {
    if SHOWN.swap(false, Ordering::Relaxed) {
        if let Some(nid) = with_state(icon_data) {
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
        }
    }
}

/// Our hidden window's title: one per config folder, so per profile.
fn window_name(config_dir: &Path) -> String {
    // FNV-1a, which (unlike std's hasher) is the same in every build, so any version of
    // pyr.exe finds any other.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in config_dir.to_string_lossy().bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("Pyr tray {h:016x}")
}

/// The running copy's hidden window and process id.
fn find_running(config_dir: &Path) -> Option<(HWND, u32)> {
    let name = wide(&window_name(config_dir));
    unsafe {
        let hwnd = FindWindowW(CLASS, PCWSTR(name.as_ptr())).ok()?;
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid as *mut u32));
        (pid != 0 && pid != std::process::id()).then_some((hwnd, pid))
    }
}

/// A later launch (the Start menu, an invite link): bring the running copy's window back, even
/// from the tray. Returns false if no running copy has a tray window (an older version).
pub fn show_running(config_dir: &Path) -> bool {
    let Some((hwnd, pid)) = find_running(config_dir) else { return false };
    unsafe {
        // The person just started us, so we may let the running copy come to the front.
        let _ = AllowSetForegroundWindow(pid);
        PostMessageW(Some(hwnd), WM_PYR_SHOW, WPARAM(0), LPARAM(0)).is_ok()
    }
}

/// `pyr.exe --quit`, which the installer runs before replacing files: ask the running copy
/// to quit, and wait until it has (at most 10 seconds). Returns false if none was found.
pub fn quit_running(config_dir: &Path) -> bool {
    let Some((hwnd, pid)) = find_running(config_dir) else { return false };
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, false, pid).ok();
        let sent = PostMessageW(Some(hwnd), WM_PYR_QUIT, WPARAM(0), LPARAM(0)).is_ok();
        if let Some(p) = process {
            if sent {
                WaitForSingleObject(p, 10_000);
            }
            let _ = CloseHandle(p);
        }
        sent
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Several before Windows has been told of the first: it's one that's to me that's shown, if there is one, and the last of those. (A channel's right after it had a direct message's
    /// place, and there was nothing to see of that.)
    #[test]
    fn one_to_me_isnt_lost_to_one_that_isnt() {
        let note = |title: &str, to_me| pyr_engine::notes::Note { server: "camp".into(), channel: Some(1), title: title.into(), text: "hi".into(), bare: "New message.".into(), to_me };
        let waits = || NOTE.lock().unwrap().as_ref().map(|n| n.title.clone());
        for (title, to_me, then) in [("#clips", false, "#clips"), ("#general", false, "#general"), ("Mara", true, "Mara"), ("#clips", false, "Mara"), ("Theo", true, "Theo")] {
            tell_note(note(title, to_me));
            assert_eq!(waits().as_deref(), Some(then));
        }
        NOTE.lock().unwrap().take();
    }

    #[test]
    fn window_name_is_stable_and_per_folder() {
        let a = window_name(Path::new(r"C:\Users\me\AppData\Roaming\Pyr\config"));
        assert_eq!(a, window_name(Path::new(r"C:\Users\me\AppData\Roaming\Pyr\config")));
        assert_ne!(a, window_name(Path::new(r"C:\Users\me\AppData\Roaming\Pyr\config\profiles\b")));
        assert!(a.starts_with("Pyr tray ") && a.len() == "Pyr tray ".len() + 16);
    }
}
