//! Keys on Windows, asked about one at a time (0.16.24).
//!
//! Push to talk and the shortcuts that work anywhere look at the keyboard eighty to a hundred and
//! twenty times a second. They asked Windows about all 256 keys each time (device_query's way), some
//! 30,000 questions a second for the two or three keys that matter: 3% of a processor core, all day.

use std::cell::RefCell;
use std::str::FromStr;
use std::time::{Duration, Instant};

use device_query::Keycode;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Security::{GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDBLCLK, WM_XBUTTONDOWN, WM_XBUTTONUP, XBUTTON1, XBUTTON2};
use windows::core::{PCWSTR, PWSTR};

/// Windows' number for a key (device_query's names; `None`: one it never says is held).
pub fn number(k: &Keycode) -> Option<i32> {
    use Keycode::*;
    let vk = match k {
        F1 => VK_F1,
        F2 => VK_F2,
        F3 => VK_F3,
        F4 => VK_F4,
        F5 => VK_F5,
        F6 => VK_F6,
        F7 => VK_F7,
        F8 => VK_F8,
        F9 => VK_F9,
        F10 => VK_F10,
        F11 => VK_F11,
        F12 => VK_F12,
        F13 => VK_F13,
        F14 => VK_F14,
        F15 => VK_F15,
        F16 => VK_F16,
        F17 => VK_F17,
        F18 => VK_F18,
        F19 => VK_F19,
        F20 => VK_F20,
        Numpad0 => VK_NUMPAD0,
        Numpad1 => VK_NUMPAD1,
        Numpad2 => VK_NUMPAD2,
        Numpad3 => VK_NUMPAD3,
        Numpad4 => VK_NUMPAD4,
        Numpad5 => VK_NUMPAD5,
        Numpad6 => VK_NUMPAD6,
        Numpad7 => VK_NUMPAD7,
        Numpad8 => VK_NUMPAD8,
        Numpad9 => VK_NUMPAD9,
        NumpadAdd => VK_ADD,
        NumpadSubtract => VK_SUBTRACT,
        NumpadDivide => VK_DIVIDE,
        NumpadMultiply => VK_MULTIPLY,
        NumpadEquals => VK_OEM_NEC_EQUAL,
        NumpadDecimal => VK_DECIMAL,
        Space => VK_SPACE,
        LControl => VK_LCONTROL,
        RControl => VK_RCONTROL,
        LShift => VK_LSHIFT,
        RShift => VK_RSHIFT,
        LAlt => VK_LMENU,
        RAlt => VK_RMENU,
        LMeta => VK_LWIN,
        RMeta => VK_RWIN,
        Enter => VK_RETURN,
        Escape => VK_ESCAPE,
        Up => VK_UP,
        Down => VK_DOWN,
        Left => VK_LEFT,
        Right => VK_RIGHT,
        Backspace => VK_BACK,
        CapsLock => VK_CAPITAL,
        Tab => VK_TAB,
        Home => VK_HOME,
        End => VK_END,
        PageUp => VK_PRIOR,
        PageDown => VK_NEXT,
        Insert => VK_INSERT,
        Delete => VK_DELETE,
        Grave => VK_OEM_3,
        Minus => VK_OEM_MINUS,
        Equal => VK_OEM_PLUS,
        LeftBracket => VK_OEM_4,
        RightBracket => VK_OEM_6,
        BackSlash => VK_OEM_5,
        Semicolon => VK_OEM_1,
        Apostrophe => VK_OEM_7,
        Comma => VK_OEM_COMMA,
        Dot => VK_OEM_PERIOD,
        Slash => VK_OEM_2,
        // (A digit or a letter is its own number: "Key7", "G".)
        other => {
            let name = other.to_string();
            let c = name.strip_prefix("Key").unwrap_or(&name);
            return match c.as_bytes() {
                [b @ (b'0'..=b'9' | b'A'..=b'Z')] => Some(*b as i32),
                _ => None,
            };
        }
    };
    Some(vk.0 as i32)
}

/// Whether a key's held now, whatever program's in front.
pub fn held(number: i32) -> bool {
    // SAFETY: takes a key's number, and says how it is.
    unsafe { GetAsyncKeyState(number) as u16 & 0x8000 != 0 }
}

/// Whether a key's held now, by what it's called.
pub fn pressed(k: &Keycode) -> bool {
    number(k).is_some_and(held)
}

/// Whether push to talk's key is held now, wherever the language that's typed in has it.
///
/// (0.17.2) Windows numbers the keys with signs on them by what the language makes of them, and each program has a language of its own: with another one on in the program in front (Alt + Shift
/// or Win + Space, pressed by mistake) the ` key is another number there, and push to talk was on a key nobody has. It's the only one of push to talk's keys that goes by the language, and
/// it's left of 1 on any keyboard: so whatever the language calls the key there is asked about too. (Too: British and German keyboards have its number on another key, which has been push to
/// talk's for whoever has it on that, and stays so.)
pub fn talks(k: &Keycode) -> bool {
    number(k).is_some_and(|n| held(n) || n == VK_OEM_3.0 as i32 && left_of_1().is_some_and(held))
}

/// The place on the keyboard of the key left of 1, whatever's printed on it.
const LEFT_OF_1: u32 = 0x29;

/// What the key left of 1 is called in the program that's in front now. (None: that one's language isn't told.)
fn left_of_1() -> Option<i32> {
    /// It's looked at this often.
    const LOOKS: Duration = Duration::from_millis(100);
    thread_local!(static THERE: RefCell<Option<(Instant, Option<i32>)>> = const { RefCell::new(None) });
    THERE.with(|t| {
        let mut t = t.borrow_mut();
        match *t {
            Some((at, n)) if at.elapsed() < LOOKS => n,
            _ => {
                // SAFETY: these take a window's handle as Windows gave it, or none, and say what they know.
                let language = unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) };
                let n = called(LEFT_OF_1, language);
                *t = Some((Instant::now(), n));
                n
            }
        }
    })
}

/// What a language calls the key at that place on the keyboard. (Some programs' languages aren't told: 0.)
fn called(place: u32, language: HKL) -> Option<i32> {
    // SAFETY: a language's handle as Windows gave it.
    (!language.0.is_null()).then(|| unsafe { MapVirtualKeyExW(place, MAPVK_VSC_TO_VK_EX, Some(language)) } as i32).filter(|n| *n != 0)
}

/// The thread that looks at the keys goes before the rest of the PC's work (0.17.2): with every processor busy, a game's threads before all others say, it was let in seconds later, and
/// a word was over by then. (It asks Windows a thing or two, and sleeps.)
pub fn goes_first() {
    // SAFETY: this thread's own.
    unsafe {
        if let Err(e) = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) {
            tracing::info!("the keys: the thread that looks at them goes by the rest's turn ({e})");
        }
    }
}

/// How much a program may do, as Windows has it ("integrity": 0x2000 is a program somebody's opened, 0x3000 one that runs as administrator).
fn rights(process: HANDLE) -> windows::core::Result<u32> {
    // SAFETY: a process that's open; its token's closed again; what's asked for has room, and is read as what Windows says it is.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token)?;
        let (mut buf, mut n) = ([0u64; 16], 0u32);
        let got = GetTokenInformation(token, TokenIntegrityLevel, Some(buf.as_mut_ptr().cast()), std::mem::size_of_val(&buf) as u32, &mut n);
        let _ = CloseHandle(token);
        got?;
        let sid = (*(buf.as_ptr() as *const TOKEN_MANDATORY_LABEL)).Label.Sid;
        let last = (*GetSidSubAuthorityCount(sid)).max(1) as u32 - 1;
        Ok(*GetSidSubAuthority(sid, last))
    }
}

/// Whether that program runs with more rights than Pyr, and what it's called then (`window`: its own that's in front, to go by its title). (None: it doesn't, or there's no telling.)
fn above_me(pid: u32, window: HWND) -> Option<String> {
    let denied = |e: &windows::core::Error| e.code() == windows::Win32::Foundation::ERROR_ACCESS_DENIED.to_hresult();
    // SAFETY: a process that's opened to be asked about, and closed again.
    unsafe {
        let p = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(p) => p,
            // (Nothing of it is Pyr's to ask: it was started with somebody else's password, an administrator's as a rule, on an account that's none.)
            Err(e) => return denied(&e).then(|| title_of(window)),
        };
        let above = match rights(p) {
            Ok(its) => rights(GetCurrentProcess()).is_ok_and(|mine| its > mine),
            // (What it may do isn't Pyr's to ask: that's one with more rights too.)
            Err(e) => denied(&e),
        };
        let name = above.then(|| name_of(p));
        let _ = CloseHandle(p);
        name
    }
}

/// What there's to call one by that says nothing of itself.
const NO_NAME: &str = "a program";

/// What's written on a window.
fn title_of(window: HWND) -> String {
    let mut text = [0u16; 128];
    // SAFETY: a window as Windows gave it, or none, and room for as much as is said.
    let n = unsafe { GetWindowTextW(window, &mut text) }.max(0) as usize;
    let title: String = String::from_utf16_lossy(&text[..n.min(text.len())]).trim().chars().take(40).collect();
    if title.is_empty() { NO_NAME.into() } else { title }
}

/// What a program calls itself ("Task Manager"), or its file's name.
fn name_of(process: HANDLE) -> String {
    let mut path = [0u16; 1024];
    let mut n = path.len() as u32;
    // SAFETY: the process is open, and there's as much room as is said.
    if unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut n) }.is_err() {
        return NO_NAME.into();
    }
    let file = String::from_utf16_lossy(&path[..n as usize]);
    described(&file).unwrap_or_else(|| std::path::Path::new(&file).file_stem().map_or_else(|| NO_NAME.into(), |s| s.to_string_lossy().into_owned()))
}

/// What a program's file says it is.
fn described(file: &str) -> Option<String> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let path = wide(file);
    // SAFETY: strings that end with a 0; as much room as Windows says it needs, kept while what's in it is read, and read no further than Windows says it goes.
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(path.as_ptr()), None, size, data.as_mut_ptr().cast()).ok()?;
        let ask = |what: &str| {
            let (what, mut at, mut len) = (wide(what), std::ptr::null_mut(), 0u32);
            (VerQueryValueW(data.as_ptr().cast(), PCWSTR(what.as_ptr()), &mut at, &mut len).as_bool() && !at.is_null() && len > 0).then_some((at, len as usize))
        };
        let (langs, bytes) = ask("\\VarFileInfo\\Translation")?;
        let lang = std::slice::from_raw_parts(langs as *const u16, (bytes / 2).min(2));
        let [l, page] = *lang else { return None };
        let (text, len) = ask(&format!("\\StringFileInfo\\{l:04x}{page:04x}\\FileDescription"))?;
        let said = String::from_utf16_lossy(std::slice::from_raw_parts(text as *const u16, len));
        let said = said.trim_end_matches('\0').trim();
        (!said.is_empty()).then(|| said.chars().take(60).collect())
    }
}

/// (0.17.2) Who has the keys, when Windows keeps them from Pyr. Blue, Dec 26: "Prog's push to talk didn't work for a moment there, it seems to be working now. can you find any
/// complication that is preventing him from being able to successfully use push to talk every time?"
///
/// With a program in front that runs as administrator (Task Manager, an installer, a game or a terminal that's been opened so), Windows says no key's held, whatever is: no program without
/// those rights can hear one there, and Discord says the same of itself. It's nothing Pyr can get round, so it's said, and of which program.
#[derive(Default)]
pub struct Keeper {
    /// The program in front, and its name if it keeps the keys.
    front: u32,
    name: Option<String>,
}

impl Keeper {
    /// Looks at who's in front now. (`heard`: a key's been heard just now, so nobody keeps them.)
    pub fn look(&mut self, heard: bool) -> Option<&str> {
        let mut pid = 0u32;
        // SAFETY: the window in front, or none; and room for a number.
        let window = unsafe {
            let w = GetForegroundWindow();
            GetWindowThreadProcessId(w, Some(&mut pid));
            w
        };
        if pid != self.front {
            (self.front, self.name) = (pid, if pid == 0 || pid == std::process::id() { None } else { above_me(pid, window) });
        }
        if heard {
            self.name = None;
        }
        self.name.as_deref()
    }
}

/// Whether what Windows tells a window, or a menu, is of the key or the mouse's button that's called `name` ("Grave", "LAlt", "Mouse4"): that it's gone down, is still held, or is let go.
pub fn is_of(name: &str, message: u32, wparam: usize, lparam: isize) -> bool {
    match message {
        WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP => {
            let Some(n) = Keycode::from_str(name).ok().and_then(|k| number(&k)) else { return false };
            let (place, right) = ((lparam >> 16) as u32 & 0xff, (lparam >> 24) & 1 != 0);
            // (Both Shifts are one number here, and both Ctrls, and both Alts: where they are on the keyboard tells which it is.)
            let which = |l: VIRTUAL_KEY, r: VIRTUAL_KEY, right: bool| if right { r } else { l };
            let it = match VIRTUAL_KEY(wparam as u16) {
                VK_SHIFT => which(VK_LSHIFT, VK_RSHIFT, place == 0x36),
                VK_CONTROL => which(VK_LCONTROL, VK_RCONTROL, right),
                VK_MENU => which(VK_LMENU, VK_RMENU, right),
                other => other,
            };
            it.0 as i32 == n || n == VK_OEM_3.0 as i32 && place == LEFT_OF_1 && !right
        }
        WM_XBUTTONDOWN | WM_XBUTTONUP | WM_XBUTTONDBLCLK => {
            let button = (wparam >> 16) as u16;
            name == "Mouse4" && button == XBUTTON1 || name == "Mouse5" && button == XBUTTON2
        }
        _ => false,
    }
}

/// The mouse's side buttons.
pub fn side_button(forward: bool) -> bool {
    held(if forward { VK_XBUTTON2 } else { VK_XBUTTON1 }.0 as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key device_query knows by a number Windows has, by that number: what it says is held is
    /// what's asked about.
    #[test]
    fn a_keys_number_is_windows_own() {
        for (name, vk) in [("Grave", 0xc0), ("V", 0x56), ("Key1", 0x31), ("Key0", 0x30), ("LControl", 0xa2), ("RAlt", 0xa5), ("F13", 0x7c), ("Numpad5", 0x65), ("Space", 0x20), ("CapsLock", 0x14), ("Delete", 0x2e), ("Slash", 0xbf), ("LMeta", 0x5b)] {
            assert_eq!(number(&Keycode::from_str(name).unwrap()), Some(vk), "{name}");
        }
        for name in super::super::KEY_CHOICES.iter().filter(|n| !n.starts_with("Mouse")) {
            assert!(Keycode::from_str(name).is_ok_and(|k| number(&k).is_some()), "{name} can be picked, and wouldn't be heard");
        }
        // The Mac's own keys: never held here.
        assert_eq!(number(&Keycode::Command), None);
    }

    /// The ` key's asked about by its place, too: that's where every language this PC has says it has one, and on an American keyboard it's the ` key itself. It's the only one that can be
    /// picked for push to talk whose number goes by the language (another with a sign on it would need as much).
    #[test]
    fn its_the_key_itself_that_is_heard() {
        let mut all = [HKL::default(); 16];
        // SAFETY: room for as many as is said. (They're only read: a language that's put on for a test would be on for whoever's at the PC.)
        let n = unsafe { GetKeyboardLayoutList(Some(&mut all)) }.clamp(0, 16) as usize;
        for l in &all[..n] {
            let there = called(LEFT_OF_1, *l);
            assert!(there.is_some(), "{l:?}");
            if l.0 as usize as u32 == 0x0409_0409 {
                assert_eq!(there, Some(0xc0));
            }
        }
        assert_eq!(called(LEFT_OF_1, HKL::default()), None, "one that isn't told");
        let signs: Vec<_> = super::super::KEY_CHOICES.iter().filter(|k| Keycode::from_str(k).ok().and_then(|k| number(&k)).is_some_and(|n| (0xba..=0xc0).contains(&n) || (0xdb..=0xdf).contains(&n) || n == 0xe2)).collect();
        assert_eq!(signs, [&"Grave"]);
    }

    /// A key's message is known for that key's, and no other's: each that can be picked for push to talk, as Windows says it (both Alts by one number, the ` key by its place).
    #[test]
    fn a_message_is_of_one_key() {
        let at = |place: u32, right: bool| (place as isize) << 16 | (right as isize) << 24 | 1;
        // (What Windows says of each, on an American keyboard: its number in a message, and where it is.)
        let said = [
            ("Grave", 0xc0, at(0x29, false)),
            ("CapsLock", 0x14, at(0x3a, false)),
            ("LControl", 0x11, at(0x1d, false)),
            ("RControl", 0x11, at(0x1d, true)),
            ("LAlt", 0x12, at(0x38, false)),
            ("RAlt", 0x12, at(0x38, true)),
            ("LShift", 0x10, at(0x2a, false)),
            ("RShift", 0x10, at(0x36, false)),
            ("Space", 0x20, at(0x39, false)),
            ("Tab", 0x09, at(0x0f, false)),
            ("V", 0x56, at(0x2f, false)),
            ("B", 0x42, at(0x30, false)),
            ("T", 0x54, at(0x14, false)),
            ("F13", 0x7c, at(0x64, false)),
            ("F14", 0x7d, at(0x65, false)),
            ("F15", 0x7e, at(0x66, false)),
            ("F8", 0x77, at(0x42, false)),
            ("F9", 0x78, at(0x43, false)),
            ("F10", 0x79, at(0x44, false)),
        ];
        let keys: Vec<_> = super::super::KEY_CHOICES.iter().filter(|k| !k.starts_with("Mouse")).collect();
        assert!(keys.iter().all(|k| said.iter().any(|s| s.0 == **k)) && keys.len() == said.len(), "{keys:?}");
        for (name, n, l) in said {
            for message in [WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP] {
                let whose: Vec<_> = super::super::KEY_CHOICES.iter().filter(|k| is_of(k, message, n, l)).collect();
                assert_eq!(whose, [&name]);
            }
        }
        // The ` key where the language calls it something else (German: ^).
        assert!(is_of("Grave", WM_KEYDOWN, 0xdc, at(0x29, false)));
        for (button, name) in [(1usize, "Mouse4"), (2, "Mouse5")] {
            let whose: Vec<_> = super::super::KEY_CHOICES.iter().filter(|k| is_of(k, WM_XBUTTONDOWN, button << 16, 0)).collect();
            assert_eq!(whose, [&name]);
        }
        // Nothing else is: an arrow, a letter that's typed, the pointer going about, a click.
        for (message, w) in [(WM_KEYDOWN, 0x28), (0x0102, 0x56), (0x0200, 0), (0x0201, 1)] {
            assert!(super::super::KEY_CHOICES.iter().all(|k| !is_of(k, message, w, at(0x50, true))), "{message:x}");
        }
        assert!(!is_of("no such key", WM_KEYDOWN, 0x56, 0));
    }

    /// Who keeps the keys from Pyr: not Pyr itself, nor what's opened as it is; what runs with more rights does, and it's called what it calls itself.
    #[test]
    fn a_program_with_more_rights_keeps_the_keys() {
        use std::os::windows::process::CommandExt;
        let run = |program: &str, args: &[&str]| {
            let mut c = std::process::Command::new(program);
            // (No window of its own.)
            c.args(args).creation_flags(0x0800_0000).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped());
            c
        };
        let none = HWND::default();
        assert_eq!(above_me(std::process::id(), none), None);
        // Windows' own, that's nobody's to ask about: it's called something all the same.
        assert!(above_me(4, none).is_some_and(|n| !n.is_empty()));
        assert_eq!(title_of(none), NO_NAME);
        let mut other = run("ping.exe", &["-n", "20", "127.0.0.1"]).spawn().unwrap();
        assert_eq!(above_me(other.id(), none), None, "one that's opened by me is as I am");
        let _ = other.kill();
        let _ = other.wait();
        // One that Windows runs with an administrator's rights for whoever's at the PC, on every Windows since 10.
        let list = run("tasklist.exe", &["/fo", "csv", "/nh", "/fi", "imagename eq ctfmon.exe"]).output().unwrap();
        let list = String::from_utf8_lossy(&list.stdout).to_string();
        let pid = list.split("\",\"").nth(1).and_then(|p| p.parse::<u32>().ok());
        let mine = rights(unsafe { GetCurrentProcess() }).unwrap();
        println!("my rights {mine:#x}; ctfmon is {pid:?}: {:?}", pid.and_then(|p| above_me(p, none)));
        if let Some(pid) = pid.filter(|_| mine < 0x3000) {
            assert_eq!(above_me(pid, none).as_deref(), Some("CTF Loader"));
        }
        assert_eq!(described("C:\\Windows\\System32\\Taskmgr.exe").as_deref(), Some("Task Manager"));
        assert_eq!(described("C:\\nothing\\here.exe"), None);
        let mut k = Keeper::default();
        assert_eq!(k.look(true), None);
    }

    /// With every processor it may have busy with others' work that goes first, the thread that looks at the keys is let in all the same. (Two of the PC's processors, for eight seconds:
    /// `--ignored`.)
    #[test]
    #[ignore = "keeps two processors busy for eight seconds"]
    fn a_busy_pc_doesnt_hold_the_key_up() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use windows::Win32::System::Threading::{SetProcessAffinityMask, THREAD_PRIORITY_ABOVE_NORMAL};
        unsafe { SetProcessAffinityMask(GetCurrentProcess(), 0b11 << 4) }.unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let busy: Vec<_> = (0..6)
            .map(|_| {
                let stop = stop.clone();
                std::thread::spawn(move || {
                    unsafe { _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
                    while !stop.load(Ordering::Relaxed) {
                        std::hint::spin_loop();
                    }
                })
            })
            .collect();
        let looks = |first: bool| {
            std::thread::spawn(move || {
                if first {
                    goes_first();
                }
                let (began, mut last, mut most, mut n) = (Instant::now(), Instant::now(), Duration::ZERO, 0);
                while began.elapsed() < Duration::from_secs(4) {
                    std::thread::sleep(Duration::from_millis(8));
                    most = most.max(last.elapsed());
                    last = Instant::now();
                    n += 1;
                }
                (most, n)
            })
            .join()
            .unwrap()
        };
        let (before, now) = (looks(false), looks(true));
        stop.store(true, Ordering::Relaxed);
        busy.into_iter().for_each(|b| b.join().unwrap());
        println!("as it was: {} looks in 4 s, the longest wait {:?}; now: {} looks, the longest {:?}", before.1, before.0, now.1, now.0);
        assert!(now.0 < Duration::from_millis(60) && now.1 > 150, "{now:?}");
    }
}
