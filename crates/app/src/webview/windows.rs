//! WebView2 with no window: a page's pictures, its sounds, and the mouse for it (see the module above).
//!
//! Everything about it is on a thread of its own, which waits for Windows' messages as WebView2 asks. What it
//! draws goes on a visual that's on no screen, and Windows.Graphics.Capture takes its pictures off that.

use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, OnceLock, mpsc};
use std::time::{Duration, Instant};

use eframe::egui::CursorIcon;
use parking_lot::Mutex;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    BrowserProcessExitedEventHandler, ContainsFullScreenElementChangedEventHandler, CoreWebView2EnvironmentOptions, CreateCoreWebView2CompositionControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, CursorChangedEventHandler, DownloadStartingEventHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler, ProcessFailedEventHandler, WebMessageReceivedEventHandler, WebResourceRequestedEventHandler, take_pwstr,
};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::UI::Composition::{Compositor, ContainerVisual, Visual};
use windows::Win32::Foundation::{CloseHandle, E_FAIL, E_POINTER, HANDLE, HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_TIMEOUT, WPARAM};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::Threading::{GetCurrentThreadId, OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Error, HRESULT, HSTRING, Interface, PCWSTR, PWSTR, Ref, Result, s, w};
use windows_numerics::Vector2;

use super::{Do, Going, Key, Mouse, NOT_THESE, PAGE_AT, Page, Said, Shared, Size, folder, turned};

/// Where an app's page is: its files are answered for from here, and there's nothing else at that address.
const APP_AT: &str = "https://app.pyr.gg/";

/// `tell(...)` in the page.
pub const TELL: &str = "(t) => chrome.webview.postMessage(String(t))";
/// How many rows are put before an app's page here, but for the bridge's.
pub const ROWS: usize = 0;
/// The longest any of its steps may take to start.
const LONGEST: Duration = Duration::from_secs(25);
/// How long its thread goes on with messages before it hears what the page's told (0.16.29; see `messages`).
const TURN: Duration = Duration::from_millis(4);
/// How long its browser has to end once it's closed. After that it's ended.
const GRACE: Duration = Duration::from_millis(2500);
/// How long it has to be silent. (Its own thread sees to that first of all; one that's held up in the browser can't.)
const HUSH: Duration = Duration::from_millis(400);

/// Windows' own loader of it, which ships beside Pyr's program. (It isn't linked: Pyr has to start without it
/// too.) `None` when it isn't there.
fn loader() -> Option<HMODULE> {
    static LOADER: OnceLock<Option<usize>> = OnceLock::new();
    let found = LOADER.get_or_init(|| {
        let file = std::env::current_exe().ok()?.with_file_name("WebView2Loader.dll");
        if !file.is_file() {
            return None;
        }
        // SAFETY: a file of Pyr's own folder, by its whole path; it's never let go of.
        let got = unsafe { LoadLibraryExW(&HSTRING::from(file.as_os_str()), None, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32) };
        got.inspect_err(|e| tracing::info!("web view: its loader didn't load: {e}")).ok().map(|m| m.0 as usize)
    });
    found.map(|m| HMODULE(m as *mut c_void))
}

/// Whether the loader's there, and WebView2 on this PC.
pub fn can() -> bool {
    type Version = unsafe extern "system" fn(PCWSTR, *mut PWSTR) -> HRESULT;
    let Some(l) = loader() else { return false };
    // SAFETY: the loader's own call, as WebView2's documentation has it.
    let there = unsafe {
        let Some(f) = GetProcAddress(l, s!("GetAvailableCoreWebView2BrowserVersionString")) else { return false };
        let version: Version = std::mem::transmute(f);
        let mut v = PWSTR::null();
        (version(PCWSTR::null(), &mut v).is_ok() && !v.is_null()).then(|| take_pwstr(v))
    };
    tracing::info!("web view: {}", there.as_deref().map_or("none on this PC".into(), |v| format!("WebView2 {v}")));
    there.is_some()
}

/// A page that's open, from the window's side.
pub struct Own {
    to: mpsc::Sender<Do>,
    thread: u32,
    closing: Arc<AtomicBool>,
    browser: Arc<Browser>,
}

/// Its browser: a program of its own, which is to be gone once the page is closed. (0.16.29, Blue: "I can hear the video playing
/// after I stop it.")
struct Browser {
    /// Windows' hold on it (none: there's none yet), so that what's ended is that very program.
    hold: AtomicIsize,
    /// It has ended, or never began.
    gone: AtomicBool,
    /// It's closed as far as anyone can hear.
    silent: AtomicBool,
}

impl Browser {
    fn new() -> Self {
        Self { hold: AtomicIsize::new(0), gone: AtomicBool::new(true), silent: AtomicBool::new(false) }
    }

    /// Whether it has ended. (Asked of Windows too: WebView2 only says so to whoever still holds what it was opened with.)
    fn over(&self) -> bool {
        let hold = HANDLE(self.hold.load(Ordering::Acquire) as *mut c_void);
        // SAFETY: a program Pyr started, held since; it's only asked whether it's over.
        if !self.gone.load(Ordering::Acquire) && !hold.0.is_null() && unsafe { WaitForSingleObject(hold, 0) } != WAIT_TIMEOUT {
            self.gone.store(true, Ordering::Release);
        }
        self.gone.load(Ordering::Acquire)
    }

    /// It has begun: that program there.
    fn is(&self, pid: u32) {
        // SAFETY: only takes hold of it; let go of when this goes.
        if let Ok(h) = unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) } {
            self.hold.store(h.0 as isize, Ordering::Release);
        }
    }

    /// Gives it `most` to end by itself (and `HUSH` to be silent), and ends it if it hasn't: whatever's the matter, a page that's closed is heard no
    /// more. Whether it had to be.
    fn ends(&self, most: Duration) -> bool {
        let t = Instant::now();
        while !self.over() {
            let hold = HANDLE(self.hold.load(Ordering::Acquire) as *mut c_void);
            if t.elapsed() >= if self.silent.load(Ordering::Acquire) { most } else { most.min(HUSH) } {
                if hold.0.is_null() {
                    return false;
                }
                // SAFETY: a program Pyr started, held since; if it's over already, nothing happens.
                let did = unsafe { WaitForSingleObject(hold, 0) == WAIT_TIMEOUT && TerminateProcess(hold, 1).is_ok() };
                if did {
                    tracing::warn!("web view: its browser didn't end when it was closed, so it was ended");
                }
                self.gone.store(true, Ordering::Release);
                return did;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let h = HANDLE(self.hold.load(Ordering::Acquire) as *mut c_void);
        if !h.0.is_null() {
            // SAFETY: held by nobody else.
            let _ = unsafe { CloseHandle(h) };
        }
    }
}

impl Own {
    pub fn open(page: Page, size: Size, shared: Arc<Shared>) -> Self {
        let page = Arc::new(page);
        let (to, from) = mpsc::channel();
        let (id_to, id) = mpsc::channel();
        let closing = Arc::new(AtomicBool::new(false));
        let browser = Arc::new(Browser::new());
        let (stop, told, its) = (closing.clone(), shared.clone(), browser.clone());
        let going = Going::new();
        let made = std::thread::Builder::new().name("pyr-web".into()).spawn(move || {
            let _going = going;
            let mut m = MSG::default();
            // SAFETY: this thread's own queue: made here, so nothing that's posted to it is lost.
            unsafe {
                let _ = PeekMessageW(&mut m, None, WM_USER, WM_USER, PM_NOREMOVE);
                let _ = id_to.send(GetCurrentThreadId());
            }
            let folder = match folder() {
                Ok(f) => f,
                Err(e) => {
                    tracing::warn!("web view: no folder for it: {e}");
                    shared.say(Said::Over("there's no room for it".into()));
                    return;
                }
            };
            match run(&page, size, &folder, &from, &stop, &shared, &its) {
                Ok(()) => {}
                Err(e) if stop.load(Ordering::Acquire) => tracing::debug!("web view: closed as it opened ({e})"),
                Err(e) => {
                    tracing::warn!("web view: {e}");
                    shared.say(Said::Over(e.message()));
                }
            }
            tidy(&folder);
        });
        if let Err(e) = made {
            tracing::warn!("web view: no thread for it: {e}");
            told.say(Said::Over("there's no room for it".into()));
        }
        let thread = id.recv().unwrap_or(0);
        OPEN_ONES.lock().push((thread, closing.clone()));
        Self { to, thread, closing, browser }
    }

    pub fn does(&self, what: Do) {
        if self.to.send(what).is_ok() {
            self.wake();
        }
    }

    fn wake(&self) {
        wake(self.thread);
    }
}

/// Those that are open: the thread of each, and what tells it to close.
static OPEN_ONES: Mutex<Vec<(u32, Arc<AtomicBool>)>> = Mutex::new(Vec::new());

/// Pyr quits from the tray, with no window to close them from: `settle` waits for them then.
pub fn close_open() {
    for (thread, closing) in OPEN_ONES.lock().drain(..) {
        closing.store(true, Ordering::Release);
        wake(thread);
    }
}

fn wake(thread: u32) {
    // SAFETY: only wakes that thread; if it's over, nothing happens.
    let _ = unsafe { PostThreadMessageW(thread, WM_APP, WPARAM(0), LPARAM(0)) };
}

impl Drop for Own {
    fn drop(&mut self) {
        self.closing.store(true, Ordering::Release);
        OPEN_ONES.lock().retain(|(_, c)| !Arc::ptr_eq(c, &self.closing));
        self.wake();
        // (Its thread closes it. If that can't, for whatever reason, its browser is ended from here.)
        let its = self.browser.clone();
        #[cfg(not(test))]
        let grace = GRACE;
        #[cfg(test)]
        let grace = std::env::var("PYR_WEB_GRACE").ok().and_then(|ms| ms.parse().ok()).map_or(GRACE, Duration::from_millis);
        let _ = std::thread::Builder::new().name("pyr-web-end".into()).spawn(move || its.ends(grace));
    }
}

/// Whether a program's still running.
pub fn running(pid: u32) -> bool {
    if pid == std::process::id() {
        return true;
    }
    // SAFETY: only asks whether it's there; what's opened is closed.
    unsafe {
        OpenProcess(PROCESS_SYNCHRONIZE, false, pid).is_ok_and(|p| {
            let there = WaitForSingleObject(p, 0) == WAIT_TIMEOUT;
            let _ = CloseHandle(p);
            there
        })
    }
}

/// Takes its folder away, once the browser has let go of it.
fn tidy(folder: &Path) {
    for _ in 0..20 {
        if !folder.exists() || std::fs::remove_dir_all(folder).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    tracing::debug!("web view: its folder is still held; it goes next time");
}

fn nothing() -> Error {
    Error::from(E_POINTER)
}

/// Runs this thread's messages till `rx` has something. (An error when it's being closed, or takes too long.)
fn wait<T>(rx: &mpsc::Receiver<Result<T>>, closing: &AtomicBool) -> Result<T> {
    let t = Instant::now();
    loop {
        if let Ok(got) = rx.try_recv() {
            return got;
        }
        if closing.load(Ordering::Acquire) {
            return Err(Error::new(E_FAIL, "it was closed"));
        }
        if t.elapsed() > LONGEST {
            return Err(Error::new(E_FAIL, "Windows took too long to open it"));
        }
        messages(Duration::from_millis(100));
    }
}

/// Runs the messages there are, waiting up to `most` for one, and going on with them for `TURN` at the most: while a video plays there
/// may be a next one every time, and what the page's told (a click, its size, that it's closed) is heard between two of these.
/// (Till 0.16.29 it went on till there were none: the clicks waited, and a video that was closed played on.) False once the thread's
/// told to end.
fn messages(most: Duration) -> bool {
    let mut m = MSG::default();
    // SAFETY: this thread's own messages.
    unsafe {
        MsgWaitForMultipleObjectsEx(None, most.as_millis() as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        let t = Instant::now();
        // (A test can have it as it was, till there are none: to see what that did.)
        let turn = if cfg!(test) && std::env::var_os("PYR_WEB_OLD_PUMP").is_some() { Duration::MAX } else { TURN };
        while t.elapsed() < turn && PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            if m.message == WM_QUIT {
                return false;
            }
            #[cfg(test)]
            {
                *COUNTED.lock().entry((m.hwnd.0 as usize, m.message)).or_default() += 1u64;
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    true
}

#[cfg(test)]
static COUNTED: Mutex<std::collections::BTreeMap<(usize, u32), u64>> = Mutex::new(std::collections::BTreeMap::new());

/// What's said of a COM call that gives a text.
fn text(get: impl FnOnce(&mut PWSTR) -> Result<()>) -> Result<String> {
    let mut p = PWSTR::null();
    get(&mut p)?;
    Ok(take_pwstr(p))
}

/// A window for it to belong to, which nobody ever sees.
fn window() -> Result<HWND> {
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        // SAFETY: as Windows calls it.
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    // SAFETY: a class and a window of Pyr's own.
    unsafe {
        let here = GetModuleHandleW(None)?;
        let class = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: here.into(), lpszClassName: w!("PyrWeb"), ..Default::default() };
        RegisterClassW(&class);
        CreateWindowExW(WINDOW_EX_STYLE(0), w!("PyrWeb"), w!(""), WS_POPUP, 0, 0, 16, 16, Some(HWND_MESSAGE), None, Some(here.into()), None)
    }
}

/// Opens it, and does what it's told till it's closed.
fn run(page: &Arc<Page>, size: Size, folder: &Path, from: &mpsc::Receiver<Do>, closing: &AtomicBool, shared: &Arc<Shared>, browser: &Arc<Browser>) -> Result<()> {
    // SAFETY: this thread is COM's from here to its end, and everything of COM's goes before that.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;
        let hwnd = window()?;
        let went = (|| {
            let mut v = View::open(page, size, folder, hwnd, closing, shared, browser)?;
            loop {
                while let Ok(what) = from.try_recv() {
                    if let Err(e) = v.does(what) {
                        tracing::debug!("web view: {e}");
                    }
                }
                if closing.load(Ordering::Acquire) || v.over.load(Ordering::Acquire) || !messages(Duration::from_secs(5)) {
                    break;
                }
            }
            v.close(browser);
            Ok(())
        })();
        // (Its browser ends by itself now, and says so: its folder can go then. Closed while it was still opening
        // too: what was made of it is let go of here. One that couldn't be opened is said at once: its browser may
        // never end.)
        let t = Instant::now();
        while (went.is_ok() || closing.load(Ordering::Acquire)) && !browser.over() && t.elapsed() < Duration::from_secs(4) {
            messages(Duration::from_millis(50));
        }
        let _ = DestroyWindow(hwnd);
        let _ = queue.ShutdownQueueAsync();
        messages(Duration::from_millis(20));
        drop(queue);
        CoUninitialize();
        went
    }
}

struct View {
    ctl: ICoreWebView2Controller,
    comp: ICoreWebView2CompositionController,
    view: ICoreWebView2,
    root: ContainerVisual,
    on: ContainerVisual,
    pictures: Pictures,
    size: Size,
    /// Its browser ended by itself.
    over: Arc<AtomicBool>,
}

impl View {
    fn open(page: &Arc<Page>, size: Size, folder: &Path, hwnd: HWND, closing: &AtomicBool, shared: &Arc<Shared>, browser: &Arc<Browser>) -> Result<Self> {
        type Create = unsafe extern "system" fn(PCWSTR, PCWSTR, *mut c_void, *mut c_void) -> HRESULT;
        let t = Instant::now();
        // SAFETY: WebView2's own calls, on its thread, as its documentation has them.
        unsafe {
            let l = loader().ok_or_else(nothing)?;
            let create: Create = std::mem::transmute(GetProcAddress(l, s!("CreateCoreWebView2EnvironmentWithOptions")).ok_or_else(nothing)?);
            let options = CoreWebView2EnvironmentOptions::default();
            // (Play was pressed in Pyr: the page needn't ask for a click of its own.)
            let mut words = "--autoplay-policy=no-user-gesture-required --disable-features=CalculateNativeWinOcclusion".to_string();
            if let Page::App(a) = page.as_ref() {
                words.push(' ');
                words.push_str(&a.lock().flags().join(" "));
            }
            #[cfg(any(debug_assertions, test))]
            if cfg!(test) || pyr_proto::env_var("DEV_VOICE").is_some() {
                // (A test Pyr makes no sound.)
                words.push_str(" --mute-audio");
            }
            options.set_additional_browser_arguments(std::mem::take(&mut words));
            let options: ICoreWebView2EnvironmentOptions = options.into();
            let (tx, rx) = mpsc::channel();
            let done = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |e, env| {
                let _ = tx.send(e.and_then(|()| env.ok_or_else(nothing)));
                Ok(())
            }));
            create(PCWSTR::null(), PCWSTR(HSTRING::from(folder.as_os_str()).as_ptr()), options.as_raw(), done.as_raw()).ok()?;
            let env = wait(&rx, closing)?;
            let mut token = 0i64;
            browser.gone.store(false, Ordering::Release);
            let g = browser.clone();
            env.cast::<ICoreWebView2Environment5>()?.add_BrowserProcessExited(
                &BrowserProcessExitedEventHandler::create(Box::new(move |_, _| {
                    g.gone.store(true, Ordering::Release);
                    Ok(())
                })),
                &mut token,
            )?;

            // Private browsing: nothing it does is kept.
            let env10: ICoreWebView2Environment10 = env.cast()?;
            let how = env10.CreateCoreWebView2ControllerOptions()?;
            how.SetIsInPrivateModeEnabled(true)?;
            let (tx, rx) = mpsc::channel();
            let done = CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(move |e, c| {
                let _ = tx.send(e.and_then(|()| c.ok_or_else(nothing)));
                Ok(())
            }));
            env10.CreateCoreWebView2CompositionControllerWithOptions(hwnd, &how, &done)?;
            let comp = wait(&rx, closing)?;
            let ctl: ICoreWebView2Controller = comp.cast()?;

            let compositor = Compositor::new()?;
            let (root, on) = (compositor.CreateContainerVisual()?, compositor.CreateContainerVisual()?);
            root.Children()?.InsertAtTop(&on)?;
            comp.SetRootVisualTarget(&on)?;
            let ctl3: ICoreWebView2Controller3 = ctl.cast()?;
            ctl3.SetBoundsMode(COREWEBVIEW2_BOUNDS_MODE_USE_RAW_PIXELS)?;
            ctl3.SetShouldDetectMonitorScaleChanges(false)?;
            ctl3.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 0, G: 0, B: 0 })?;
            ctl.SetIsVisible(true)?;
            let view = ctl.CoreWebView2()?;
            let mut pid = 0u32;
            view.BrowserProcessId(&mut pid)?;
            browser.is(pid);
            let over = Arc::new(AtomicBool::new(false));
            settings(&view)?;
            listen(&env, &view, &comp, page, shared, &over)?;
            let at = match page.as_ref() {
                Page::Own(_) => PAGE_AT,
                Page::App(_) => {
                    // (Pyr's window has the keyboard, never this one: the page is to take it for its own all the same.)
                    view.CallDevToolsProtocolMethod(w!("Emulation.setFocusEmulationEnabled"), w!(r#"{"enabled":true}"#), None)?;
                    APP_AT
                }
            };
            let v = View { pictures: Pictures::of(&root, size, shared)?, ctl, comp, view, root, on, size, over };
            v.sized()?;
            v.view.Navigate(&HSTRING::from(at))?;
            tracing::info!("web view: open in {} ms", t.elapsed().as_millis());
            Ok(v)
        }
    }

    /// Puts its size in place.
    fn sized(&self) -> Result<()> {
        let Size { w, h, scale } = self.size;
        let v = Vector2 { X: w as f32, Y: h as f32 };
        self.root.SetSize(v)?;
        self.on.SetSize(v)?;
        // SAFETY: WebView2's own calls, on its thread.
        unsafe {
            self.ctl.cast::<ICoreWebView2Controller3>()?.SetRasterizationScale(f64::from(scale))?;
            self.ctl.SetBounds(RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 })
        }
    }

    fn does(&mut self, what: Do) -> Result<()> {
        // SAFETY: WebView2's own calls, on its thread.
        unsafe {
            match what {
                Do::Size(s) if s != self.size => {
                    self.size = s;
                    self.sized()?;
                    self.pictures.size(s)
                }
                Do::Size(_) => Ok(()),
                Do::Mouse(what, x, y, held) => {
                    let kind = match what {
                        Mouse::Move => COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE,
                        Mouse::Down => COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN,
                        Mouse::Twice => COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOUBLE_CLICK,
                        Mouse::Up => COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP,
                        Mouse::Leave => COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
                    };
                    let keys = if held { COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_LEFT_BUTTON } else { COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE };
                    // (Leaving has no place, and has to say so.)
                    let at = if what == Mouse::Leave { POINT::default() } else { POINT { x, y } };
                    self.comp.SendMouseInput(kind, keys, 0, at)
                }
                Do::Right(down, x, y) => {
                    let (kind, keys) = if down { (COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOWN, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_RIGHT_BUTTON) } else { (COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_UP, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE) };
                    self.comp.SendMouseInput(kind, keys, 0, POINT { x, y })
                }
                Do::Wheel(across, down, x, y) => {
                    // (Windows counts a notch as 120, up as more, and right as more.)
                    for (by, kind) in [(down, COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL), (across, COREWEBVIEW2_MOUSE_EVENT_KIND_HORIZONTAL_WHEEL)] {
                        let n = (by * 120.0).round() as i32;
                        if n != 0 {
                            self.comp.SendMouseInput(kind, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE, n as u32, POINT { x, y })?;
                        }
                    }
                    Ok(())
                }
                Do::Key(k) => self.view.CallDevToolsProtocolMethod(w!("Input.dispatchKeyEvent"), &HSTRING::from(pressed(&k)), None),
                Do::Type(text) => self.view.CallDevToolsProtocolMethod(w!("Input.insertText"), &HSTRING::from(serde_json::json!({ "text": text }).to_string()), None),
                Do::Again => self.view.Navigate(&HSTRING::from(APP_AT)),
                Do::Run(line) => self.view.ExecuteScript(&HSTRING::from(line), None),
                Do::White => self.ctl.cast::<ICoreWebView2Controller3>()?.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 255, G: 255, B: 255 }),
                Do::Watched(on) => {
                    self.pictures.wanted.store(on, Ordering::Release);
                    // (What it's come to since, while nobody looked: a page where nothing moves makes no other.)
                    if on { self.pictures.last() } else { Ok(()) }
                }
                #[cfg(test)]
                Do::Stuck(so_long) => {
                    std::thread::sleep(so_long);
                    Ok(())
                }
            }
        }
    }

    fn close(self, browser: &Browser) {
        // (Silent first, whatever the rest of it takes; then closed; and only then its pictures. Its browser ends once this is all
        // let go of.)
        // SAFETY: WebView2's own calls, on its thread.
        unsafe {
            if let Ok(v) = self.view.cast::<ICoreWebView2_8>()
                && v.SetIsMuted(true).is_ok()
            {
                browser.silent.store(true, Ordering::Release);
            }
            if let Err(e) = self.ctl.Close() {
                tracing::warn!("web view: it wouldn't close: {e}");
            }
        }
        self.pictures.close();
    }
}

/// A key, as the browser's own tools say one.
fn pressed(k: &Key) -> String {
    let writes = k.down && !k.writes.is_empty();
    let kind = match (k.down, writes) {
        (true, true) => "keyDown",
        (true, false) => "rawKeyDown",
        (false, _) => "keyUp",
    };
    let mut v = serde_json::json!({ "type": kind, "key": k.key, "code": k.code, "windowsVirtualKeyCode": k.number, "modifiers": k.with, "autoRepeat": k.again });
    if writes {
        v["text"] = k.writes.as_str().into();
        v["unmodifiedText"] = k.writes.as_str().into();
    }
    v.to_string()
}

/// What it may do: play, and nothing else a browser does.
fn settings(view: &ICoreWebView2) -> Result<()> {
    // SAFETY: WebView2's own calls, on its thread.
    unsafe {
        let s = view.Settings()?;
        s.SetAreDevToolsEnabled(false)?;
        s.SetAreDefaultContextMenusEnabled(false)?;
        s.SetAreDefaultScriptDialogsEnabled(false)?;
        s.SetAreHostObjectsAllowed(false)?;
        s.SetIsStatusBarEnabled(false)?;
        s.SetIsZoomControlEnabled(false)?;
        // (These came later: a PC whose WebView2 hasn't them does without.)
        if let Ok(s) = s.cast::<ICoreWebView2Settings3>() {
            s.SetAreBrowserAcceleratorKeysEnabled(false)?;
        }
        if let Ok(s) = s.cast::<ICoreWebView2Settings4>() {
            s.SetIsPasswordAutosaveEnabled(false)?;
            s.SetIsGeneralAutofillEnabled(false)?;
        }
        if let Ok(s) = s.cast::<ICoreWebView2Settings5>() {
            s.SetIsPinchZoomEnabled(false)?;
        }
        if let Ok(s) = s.cast::<ICoreWebView2Settings6>() {
            s.SetIsSwipeNavigationEnabled(false)?;
        }
        if let Ok(s) = s.cast::<ICoreWebView2Settings8>() {
            // (Where it goes is Pyr's to say, so Microsoft needn't be asked about it.)
            s.SetIsReputationCheckingRequired(false)?;
        }
        Ok(())
    }
}

/// Hears what it says, and answers what it asks.
fn listen(env: &ICoreWebView2Environment, view: &ICoreWebView2, comp: &ICoreWebView2CompositionController, page: &Arc<Page>, shared: &Arc<Shared>, over: &Arc<AtomicBool>) -> Result<()> {
    let mut token = 0i64;
    let token = &mut token;
    // (An app may go from one of its pages to another; Pyr's own page has nowhere to go.)
    let app = matches!(page.as_ref(), Page::App(_));
    let its = move |to: &str| if app { to.starts_with(APP_AT) } else { to == PAGE_AT };
    // SAFETY: WebView2's own calls, on its thread; it holds what's given here till it's closed.
    unsafe {
        // Pyr's page, from here; there's nothing else at that address.
        view.AddWebResourceRequestedFilter(if app { w!("https://app.pyr.gg/*") } else { w!("https://pyr.gg/*") }, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        let (e, page) = (env.clone(), page.clone());
        view.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                let r = a.Request()?;
                let asked = text(|p| r.Uri(p))?;
                let (found, more) = match page.as_ref() {
                    Page::Own(p) => ((asked == PAGE_AT).then(|| ("text/html; charset=utf-8", p.clone().into_bytes())), String::new()),
                    Page::App(app) => {
                        let app = app.lock();
                        let policy = app.policy(APP_AT.trim_end_matches('/'));
                        (asked.strip_prefix(APP_AT).and_then(|p| app.file(p, "", None)), format!("\r\nContent-Security-Policy: {policy}\r\n{NOT_THESE}\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer"))
                    }
                };
                let (code, word) = if found.is_some() { (200, w!("OK")) } else { (404, w!("Not Found")) };
                let (mime, bytes) = found.unwrap_or(("text/plain", Vec::new()));
                let body = SHCreateMemStream(Some(&bytes));
                a.SetResponse(&e.CreateWebResourceResponse(body.as_ref(), code, word, &HSTRING::from(format!("Content-Type: {mime}\r\nCache-Control: no-store{more}")))?)
            })),
            token,
        )?;
        // It stays on that page. A link opens in the browser.
        let s = shared.clone();
        view.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                let to = text(|p| a.Uri(p))?;
                if !its(&to) {
                    a.SetCancel(true)?;
                    s.say(Said::Link(to));
                }
                Ok(())
            })),
            token,
        )?;
        let s = shared.clone();
        view.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                a.SetHandled(true)?;
                let mut pressed = BOOL(0);
                a.IsUserInitiated(&mut pressed)?;
                if pressed.as_bool() {
                    s.say(Said::Link(text(|p| a.Uri(p))?));
                }
                Ok(())
            })),
            token,
        )?;
        let (s, o) = (shared.clone(), over.clone());
        view.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                let (mut ok, mut why) = (BOOL(0), COREWEBVIEW2_WEB_ERROR_STATUS::default());
                a.IsSuccess(&mut ok)?;
                a.WebErrorStatus(&mut why)?;
                if !ok.as_bool() && why != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                    s.say(Said::Over(format!("the page didn't open ({})", why.0)));
                    o.store(true, Ordering::Release);
                }
                Ok(())
            })),
            token,
        )?;
        let s = shared.clone();
        view.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                if its(&text(|p| a.Source(p))?) {
                    s.say(Said::Words(text(|p| a.TryGetWebMessageAsString(p))?));
                }
                Ok(())
            })),
            token,
        )?;
        let s = shared.clone();
        view.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |v, _| {
                let mut on = BOOL(0);
                if let Some(v) = v {
                    v.ContainsFullScreenElement(&mut on)?;
                }
                s.say(Said::Full(on.as_bool()));
                Ok(())
            })),
            token,
        )?;
        // It may use nothing of the PC's, and nothing's downloaded.
        view.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(move |_, a| match a {
                Some(a) => a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY),
                None => Ok(()),
            })),
            token,
        )?;
        view.cast::<ICoreWebView2_4>()?.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(move |_, a| match a {
                Some(a) => a.SetCancel(true).and_then(|()| a.SetHandled(true)),
                None => Ok(()),
            })),
            token,
        )?;
        let (s, o) = (shared.clone(), over.clone());
        view.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, a| {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                if let Some(a) = a {
                    a.ProcessFailedKind(&mut kind)?;
                }
                tracing::warn!("web view: a part of its browser ended ({})", kind.0);
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                    s.say(Said::Over("its browser ended".into()));
                    o.store(true, Ordering::Release);
                }
                Ok(())
            })),
            token,
        )?;
        let s = shared.clone();
        comp.add_CursorChanged(
            &CursorChangedEventHandler::create(Box::new(move |c, _| {
                let Some(c) = c else { return Ok(()) };
                let (mut id, mut there) = (0u32, HCURSOR::default());
                c.SystemCursorId(&mut id)?;
                c.Cursor(&mut there)?;
                s.cursor(cursor(id, there.is_invalid()));
                Ok(())
            })),
            token,
        )?;
    }
    Ok(())
}

/// Windows' cursor as egui has it. (`hidden`: there's none.)
fn cursor(id: u32, hidden: bool) -> CursorIcon {
    match PCWSTR(id as usize as *const u16) {
        _ if hidden => CursorIcon::None,
        i if i == IDC_HAND => CursorIcon::PointingHand,
        i if i == IDC_IBEAM => CursorIcon::Text,
        i if i == IDC_SIZEWE => CursorIcon::ResizeHorizontal,
        i if i == IDC_SIZENS => CursorIcon::ResizeVertical,
        i if i == IDC_NO => CursorIcon::NotAllowed,
        i if i == IDC_WAIT => CursorIcon::Wait,
        _ => CursorIcon::Default,
    }
}

/// Takes its pictures.
struct Pictures {
    device: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    wanted: Arc<AtomicBool>,
    /// (The device's one hand: only one thread at a time takes a picture.)
    hand: Arc<Mutex<Hand>>,
    shared: Arc<Shared>,
}

/// Takes a picture off the graphics card.
struct Hand {
    device: ID3D11Device,
    does: ID3D11DeviceContext,
    /// A copy of the last that the processor can read, and its size.
    copy: Option<([u32; 2], ID3D11Texture2D)>,
    /// It hasn't been read: nobody was looking.
    unread: bool,
    /// The last that came while nobody looked, as it came: it's copied once somebody does. (Each was, some eight megabytes, sixty times a second beside a game.)
    held: Option<Direct3D11CaptureFrame>,
}

impl Hand {
    /// Lets go of what's held, so there's room for the next.
    fn drop_held(&mut self) {
        if let Some(f) = self.held.take() {
            let _ = f.Close();
        }
    }

    /// Copies a frame, on the graphics card yet.
    fn take(&mut self, frame: &Direct3D11CaptureFrame) -> Result<()> {
        // SAFETY: the frame's own texture, copied to one of ours.
        unsafe {
            let from: ID3D11Texture2D = frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            let mut is = D3D11_TEXTURE2D_DESC::default();
            from.GetDesc(&mut is);
            let size = [is.Width, is.Height];
            if self.copy.as_ref().is_none_or(|c| c.0 != size) {
                let ours = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0, ..is };
                let mut made = None;
                self.device.CreateTexture2D(&ours, None, Some(&mut made))?;
                self.copy = made.map(|m| (size, m));
            }
            if let Some((_, copy)) = &self.copy {
                self.does.CopyResource(copy, &from);
                self.unread = true;
            }
        }
        Ok(())
    }

    /// Reads it, if it hasn't been.
    fn read(&mut self, shared: &Shared) -> Result<()> {
        let Some((size, copy)) = self.copy.as_ref().filter(|_| self.unread) else { return Ok(()) };
        self.unread = false;
        // SAFETY: a texture of ours that can be read, read within its rows.
        unsafe {
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.does.Map(copy, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let (w, h, pitch) = (size[0] as usize, size[1] as usize, m.RowPitch as usize);
            let pixels = turned(std::slice::from_raw_parts(m.pData.cast::<u8>(), pitch * (h - 1) + w * 4), w, h, pitch);
            self.does.Unmap(copy, 0);
            shared.picture(size[0], size[1], pixels);
        }
        Ok(())
    }
}

impl Pictures {
    fn of(what: &ContainerVisual, size: Size, shared: &Arc<Shared>) -> Result<Self> {
        let (d, c) = device()?;
        let device: IDirect3DDevice = {
            let dxgi: IDXGIDevice = d.cast()?;
            // SAFETY: a device of Pyr's own.
            unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi)? }.cast()?
        };
        let item = GraphicsCaptureItem::CreateFromVisual(&what.cast::<Visual>()?)?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, SizeInt32 { Width: size.w as i32, Height: size.h as i32 })?;
        let session = pool.CreateCaptureSession(&item)?;
        let wanted = Arc::new(AtomicBool::new(true));
        let hand = Arc::new(Mutex::new(Hand { device: d, does: c, copy: None, unread: false, held: None }));
        let (s, on, its) = (shared.clone(), wanted.clone(), hand.clone());
        pool.FrameArrived(&TypedEventHandler::new(move |p: Ref<Direct3D11CaptureFramePool>, _| {
            let Some(p) = p.as_ref() else { return Ok(()) };
            let frame = p.TryGetNextFrame()?;
            let mut hand = its.lock();
            hand.drop_held();
            if on.load(Ordering::Acquire) {
                hand.take(&frame)?;
                hand.read(&s)?;
            } else {
                // (Nobody's looking: the last there is is kept as it is, for when somebody does.)
                hand.held = Some(frame);
            }
            Ok(())
        }))?;
        session.StartCapture()?;
        Ok(Self { device, pool, session, wanted, hand, shared: shared.clone() })
    }

    /// The last that came while nobody looked.
    fn last(&self) -> Result<()> {
        let mut hand = self.hand.lock();
        if let Some(f) = hand.held.take() {
            let took = hand.take(&f);
            let _ = f.Close();
            took?;
        }
        hand.read(&self.shared)
    }

    fn size(&self, s: Size) -> Result<()> {
        self.hand.lock().drop_held();
        self.pool.Recreate(&self.device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, SizeInt32 { Width: s.w as i32, Height: s.h as i32 })
    }

    fn close(&self) {
        let _ = self.session.Close();
        self.hand.lock().drop_held();
        let _ = self.pool.Close();
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Do, Mouse, Said, Size, Web};
    use std::time::{Duration, Instant};

    /// (Lab: PYR_WEB_LAB=<seconds>[:<YouTube video id>] and the numbers of a real player are printed: how busy its thread is, and with what.)
    #[test]
    fn lab_how_busy_it_is() {
        let Ok(how) = std::env::var("PYR_WEB_LAB") else { return };
        let (secs, id) = how.split_once(':').unwrap_or((&how, "niWIfPySYMI"));
        let secs: u64 = secs.parse().unwrap();
        let v = crate::youtube::Video { id: id.into(), url: format!("https://www.youtube.com/shorts/{id}") };
        let web = Web::open(&eframe::egui::Context::default(), crate::tube::page(&v, 0.0).replace("autoplay=1", "autoplay=1&mute=1"), Size { w: 606, h: 341, scale: 1.0 });
        let t = Instant::now();
        let mut n = 0u64;
        while t.elapsed() < Duration::from_secs(secs) {
            std::thread::sleep(Duration::from_millis(500));
            for s in web.said() {
                eprintln!("{:6.2} s: {s:?}", t.elapsed().as_secs_f32());
            }
            let pictures = web.shared.now.lock().pictures;
            let what = std::mem::take(&mut *super::COUNTED.lock());
            let mut top: Vec<_> = what.into_iter().collect();
            top.sort_by_key(|x| std::cmp::Reverse(x.1));
            eprintln!("{:6.2} s: {} pictures; messages {:?}", t.elapsed().as_secs_f32(), pictures - n, top.iter().take(6).collect::<Vec<_>>());
            n = pictures;
        }
        let (t, browser) = (Instant::now(), web.own.browser.clone());
        drop(web);
        while !browser.over() && t.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(5));
        }
        eprintln!("its browser ended {} ms after it was let go of", t.elapsed().as_millis());
        while super::super::OPEN.load(std::sync::atomic::Ordering::Acquire) > 0 && t.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(5));
        }
        eprintln!("gone {} ms after it was let go of", t.elapsed().as_millis());
    }

    /// (0.16.29, Blue: "I can hear the video playing after I stop it. Sometimes it's hard to click the video") Its thread flooded, so
    /// there's a next message whenever one's done with, as there was on his PC: a click on it is heard as soon as ever, and closed it's
    /// gone at once, its browser with it. (Before, what it was told waited till there were none.) There are never more than a few thousand
    /// waiting: Windows holds 10,000 for a thread, and past that WebView2's own would be thrown away, which leaves it deaf for good. And
    /// it has drawn first: a browser throws away what's pressed on a page before there's anything of it to see.
    #[test]
    fn its_told_things_however_busy_it_is() {
        if !super::can() {
            return;
        }
        let page = "<!doctype html><body style='margin:0;background:#123'><script>const tell = {tell}; requestAnimationFrame(() => requestAnimationFrame(() => tell('hello'))); addEventListener('mousedown', () => tell('pressed'));</script>";
        let web = Web::open(&eframe::egui::Context::default(), page.into(), Size { w: 320, h: 180, scale: 1.0 });
        let mut heard = Vec::new();
        wait("its word", || {
            heard.extend(web.said());
            heard.contains(&Said::Words("hello".into()))
        });
        let (thread, browser, going) = (web.own.thread, web.own.browser.clone(), std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)));
        let its = || super::COUNTED.lock().get(&(0, super::WM_APP)).copied().unwrap_or(0);
        let (before, sent) = (its(), std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)));
        let flood: Vec<_> = (0..3)
            .map(|_| {
                let (going, sent) = (going.clone(), sent.clone());
                std::thread::spawn(move || {
                    while going.load(std::sync::atomic::Ordering::Acquire) {
                        if sent.load(std::sync::atomic::Ordering::Acquire).saturating_sub(its() - before) > 3000 {
                            std::thread::yield_now();
                            continue;
                        }
                        for _ in 0..50 {
                            super::wake(thread);
                        }
                        sent.fetch_add(50, std::sync::atomic::Ordering::AcqRel);
                    }
                })
            })
            .collect();
        // (Till it's a flood, however slow the PC is with whatever else it has to do.)
        std::thread::sleep(Duration::from_millis(300));
        wait("a flood", || sent.load(std::sync::atomic::Ordering::Acquire) > 20_000);
        let t = Instant::now();
        web.does(Do::Mouse(Mouse::Move, 100, 50, false));
        web.does(Do::Mouse(Mouse::Down, 100, 50, true));
        let mut pressed = false;
        while !pressed && t.elapsed() < Duration::from_secs(10) {
            pressed = web.said().contains(&Said::Words("pressed".into()));
            std::thread::sleep(Duration::from_millis(2));
        }
        let clicked = t.elapsed();
        let t = Instant::now();
        drop(web);
        while !browser.over() && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let closed = t.elapsed();
        going.store(false, std::sync::atomic::Ordering::Release);
        for f in flood {
            f.join().unwrap();
        }
        let (sent, heard) = (sent.load(std::sync::atomic::Ordering::Acquire), its() - before);
        eprintln!("of {sent} messages {heard} were seen to; the click was heard after {} ms; closed, its browser was gone after {} ms", clicked.as_millis(), closed.as_millis());
        assert!(sent > 20_000, "that's no flood: {sent}");
        assert!(pressed && clicked < Duration::from_millis(1500), "the click: {clicked:?}");
        assert!(closed < super::GRACE, "its browser had to be ended: {closed:?}");
    }

    /// Closed while its thread's held up in the browser, where nothing it's told is heard: it's gone at once all the same, and so is its sound.
    #[test]
    fn one_whose_thread_is_held_up_is_silenced() {
        if !super::can() {
            return;
        }
        let web = Web::open(&eframe::egui::Context::default(), "<!doctype html><script>const tell = {tell}; tell('hello');</script>".into(), Size { w: 320, h: 180, scale: 1.0 });
        let mut heard = Vec::new();
        wait("its word", || {
            heard.extend(web.said());
            heard.contains(&Said::Words("hello".into()))
        });
        let browser = web.own.browser.clone();
        web.does(Do::Stuck(Duration::from_secs(5)));
        std::thread::sleep(Duration::from_millis(200));
        let t = Instant::now();
        drop(web);
        while !browser.over() && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(t.elapsed() < super::HUSH + Duration::from_millis(500), "it was heard for {:?}", t.elapsed());
    }

    /// A browser that won't go is ended.
    #[test]
    fn one_that_wont_go_is_ended() {
        let mut it = std::process::Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let b = super::Browser::new();
        b.gone.store(false, std::sync::atomic::Ordering::Release);
        b.is(it.id());
        let t = Instant::now();
        assert!(b.ends(Duration::from_millis(300)) && t.elapsed() >= Duration::from_millis(300));
        assert_eq!(it.wait().unwrap().code(), Some(1));
        // (One that has gone by itself, or never was, is left alone.)
        let b = super::Browser::new();
        assert!(!b.ends(Duration::from_millis(100)));
        b.gone.store(false, std::sync::atomic::Ordering::Release);
        assert!(!b.ends(Duration::from_millis(100)));
    }

    /// Closed while it's still opening, it leaves nothing behind either.
    #[test]
    fn a_page_closed_at_once_is_gone() {
        if !super::can() {
            return;
        }
        let _one = super::super::ONE.lock().unwrap_or_else(|e| e.into_inner());
        for after in [0u64, 30, 120, 300] {
            let web = Web::open(&eframe::egui::Context::default(), "<!doctype html><p>hello".into(), Size { w: 64, h: 64, scale: 1.0 });
            std::thread::sleep(Duration::from_millis(after));
            drop(web);
        }
        // (Each has a thread of its own, which is over once its browser is, and its folder with it.)
        let mine = format!("{}{}-", super::super::FOLDER, std::process::id());
        let left = || std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with(&mine)).count();
        std::thread::sleep(Duration::from_millis(500));
        wait("their folders to go", || left() == 0);
    }

    fn wait(what: &str, mut got: impl FnMut() -> bool) {
        let t = Instant::now();
        while !got() {
            assert!(t.elapsed() < Duration::from_secs(30), "not in 30 s: {what}");
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    /// A page of our own, with nothing asked of the internet: its colors come out of it, it's heard, it's
    /// clicked, it's made bigger, it goes nowhere else, and closed it leaves nothing behind. (On a Windows with
    /// WebView2, and its loader beside this program: `PYR_WEB_TEST=must` where there has to be.)
    #[test]
    fn a_page_is_seen_heard_and_clicked() {
        if !super::can() {
            assert!(std::env::var_os("PYR_WEB_TEST").is_none(), "there's no web view here, and there should be");
            eprintln!("no web view here: not tried");
            return;
        }
        let mine = || {
            let here = format!("{}{}-", super::super::FOLDER, std::process::id());
            std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with(&here)).count()
        };
        let page = "<!doctype html><body style='margin:0;background:rgb(200,30,40)'><script>const tell = {tell}; tell('hello'); \
            addEventListener('click', (e) => { document.body.style.background = 'rgb(10,200,60)'; tell('clicked ' + e.clientX + ',' + e.clientY); });</script>";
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
        wait("its color", || middle().is_some_and(|m| m == ([320, 180], [200, 30, 40])));
        wait("its word", || {
            heard.extend(web.said());
            heard.contains(&Said::Words("hello".into()))
        });
        for what in [Mouse::Move, Mouse::Down, Mouse::Up] {
            web.does(Do::Mouse(what, 100, 50, what == Mouse::Down));
        }
        wait("the click, where it was", || {
            heard.extend(web.said());
            heard.contains(&Said::Words("clicked 100,50".into()))
        });
        wait("what the click did", || middle().is_some_and(|m| m.1 == [10, 200, 60]));
        // Twice as big, in half as many of its own pixels to one of these.
        web.does(Do::Size(Size { w: 640, h: 360, scale: 2.0 }));
        wait("its new size", || middle().is_some_and(|m| m == ([640, 360], [10, 200, 60])));
        web.does(Do::Run("tell(innerWidth + ' by ' + innerHeight)".into()));
        wait("its new size, as it has it", || {
            heard.extend(web.said());
            heard.contains(&Said::Words("320 by 180".into()))
        });
        // It stays where it is: a link opens elsewhere.
        web.does(Do::Run("location.href = 'https://example.com/'".into()));
        wait("the link", || {
            heard.extend(web.said());
            heard.contains(&Said::Link("https://example.com/".into()))
        });
        assert!(!heard.iter().any(|s| matches!(s, Said::Over(_))), "{heard:?}");
        let there = mine();
        assert!(there >= 1);
        drop(web);
        wait("its folder to go", || mine() < there);
    }
}

/// A graphics card to copy pictures with, or the processor in its place.
fn device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let make = |kind| {
        let (mut d, mut c) = (None, None);
        // SAFETY: as Direct3D's documentation has it.
        unsafe { D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))? };
        let (d, c): (ID3D11Device, ID3D11DeviceContext) = (d.ok_or_else(nothing)?, c.ok_or_else(nothing)?);
        // (Windows' own threads use it as well.)
        // SAFETY: a call of its own.
        let _ = unsafe { c.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true) };
        Ok((d, c))
    };
    make(D3D_DRIVER_TYPE_HARDWARE).or_else(|_: Error| make(D3D_DRIVER_TYPE_WARP))
}
