//! Opening Pyr when Windows starts (like Discord): a value in the current user's Run key
//! that starts Pyr hidden in the tray (`--autostart`). Kept in step with the setting each
//! time Pyr starts, so it follows Pyr if it's reinstalled somewhere else. Windows' own
//! switch for it (Task Manager → Startup apps) is left to Windows and still wins.
//!
//! Only the Pyr that's installed does any of this, never one that's being tried on somebody's PC. (Dec 28: one had put
//! itself there when a setting was changed in it, and after a restart Windows opened that in place of the real one.)

use std::path::Path;

/// What's to be done about that value.
#[derive(Debug, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum Does {
    Nothing,
    Goes,
    Is(String),
}

/// `on`: the setting; `now`: what's there; `exe`: the program that asks. `tried`: that's one that's being tried, with a folder of its own
/// (`PYR_HOME`) or a development build, which leaves it alone whatever's set in it.
#[cfg_attr(not(windows), allow(dead_code))]
fn does(on: bool, now: Option<&str>, exe: &Path, tried: bool) -> Does {
    let want = format!("\"{}\" --autostart", exe.display());
    match now {
        _ if tried => Does::Nothing,
        None if !on => Does::Nothing,
        Some(_) if !on => Does::Goes,
        Some(now) if now == want => Does::Nothing,
        _ => Does::Is(want),
    }
}

/// Whether this is one that's being tried (see [`does`]).
#[cfg_attr(not(windows), allow(dead_code))]
fn tried() -> bool {
    cfg!(debug_assertions) || pyr_proto::env_set("HOME")
}

#[cfg(windows)]
pub fn apply(on: bool) {
    if tried() {
        return;
    }
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW};
    use windows::core::w;
    let run = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = w!("Pyr");
    let current = unsafe {
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let r = RegGetValueW(HKEY_CURRENT_USER, run, name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len));
        (r == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
    };
    // The value from before the rename (`legacy::APP_NAME`): it starts the old program, so it
    // goes, whichever way the setting is (Pyr's value below takes its place).
    let old_name = windows::core::HSTRING::from(pyr_proto::legacy::APP_NAME);
    let old = windows::core::PCWSTR(old_name.as_ptr());
    let had_old = unsafe { RegGetValueW(HKEY_CURRENT_USER, run, old, RRF_RT_REG_SZ, None, None, None) } == ERROR_SUCCESS;
    if had_old {
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, run, old) };
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let want = match does(on, current.as_deref(), &exe, tried()) {
        Does::Nothing => return,
        Does::Goes => {
            let r = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, run, name) };
            if r != ERROR_SUCCESS {
                tracing::warn!("couldn't stop Pyr opening with Windows: {r:?}");
                pyr_engine::errors::report("Couldn't turn off opening Pyr when Windows starts.");
            }
            return;
        }
        Does::Is(want) => want,
    };
    let data: Vec<u16> = want.encode_utf16().chain(std::iter::once(0)).collect();
    let r = unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, run, name, REG_SZ.0, Some(data.as_ptr() as *const _), (data.len() * 2) as u32)
    };
    if r == ERROR_SUCCESS {
        tracing::info!("Pyr opens when Windows starts");
    } else {
        tracing::warn!("couldn't set Pyr to open with Windows: {r:?}");
        pyr_engine::errors::report("Couldn't set Pyr to open when Windows starts.");
    }
}

#[cfg(not(windows))]
pub fn apply(_on: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one that's installed is what Windows opens, and follows its setting. One that's being tried changes nothing there, whatever's set in it.
    #[test]
    fn only_the_installed_one_opens_with_windows() {
        let (his, other) = (Path::new("/his/pyr.exe"), Path::new("/a trial/pyr.exe"));
        let to = |p: &Path| format!("\"{}\" --autostart", p.display());
        for now in [None, Some(to(his)), Some(to(other))] {
            for on in [true, false] {
                assert_eq!(does(on, now.as_deref(), other, true), Does::Nothing, "{now:?} {on}");
            }
        }
        assert_eq!(does(true, None, his, false), Does::Is(to(his)));
        assert_eq!(does(true, Some(&to(his)), his, false), Does::Nothing);
        assert_eq!(does(true, Some(&to(other)), his, false), Does::Is(to(his)));
        assert_eq!(does(false, Some(&to(his)), his, false), Does::Goes);
        assert_eq!(does(false, None, his, false), Does::Nothing);
        // (Every build these tests are of is one that's being tried; a release isn't.)
        assert!(tried() || !cfg!(debug_assertions));
    }
}
