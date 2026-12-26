//! A new Pyr that Windows won't open yet (0.16.29).
//!
//! Blue, Dec 24, 2026: "Alpha tried to update his Pyr and got this", and a picture of an update that went all the way in, couldn't be opened
//! ("An Application Control policy has blocked this file. (os error 4551)") and was taken out again. That's Smart App Control, which some
//! Windows 11 PCs have on: a program opens if Microsoft's cloud is sure of it, or else if it's signed. Pyr isn't signed, and a release that's
//! just out is a stranger to the cloud; there's no letting one program in by hand.
//!
//! So Windows is asked before anything's replaced ([`will_open`]). If it won't have it, Pyr stays as it is and says so once, in plain words.
//! From then on that PC is known for one of those: a release isn't offered there until it's been tried quietly, and Windows has let it.

use std::path::Path;

use serde::{Deserialize, Serialize};

const FILE: &str = "update-held.json";
/// A release that wasn't let in is tried again after this long. (Windows may show a notice of its own each time.)
const AGAIN: i64 = 24 * 60 * 60;

/// What's said where the new Pyr can't be opened for this.
pub const REFUSED: &str = "Windows won't open the new Pyr yet: it's brand new, and Smart App Control only lets in programs Microsoft already knows";

/// The last release that was tried on this PC, once its Windows has turned one away, and when that was (seconds since 1970).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Held {
    pub version: String,
    pub tried: i64,
    /// Windows lets it in. (It's still a PC to ask first, for the release after it.)
    #[serde(default)]
    pub let_in: bool,
}

impl Held {
    /// `version` was tried now, and Windows did or didn't let it in.
    pub fn now(version: &str, now: i64, let_in: bool) -> Held {
        Held { version: version.to_string(), tried: now, let_in }
    }

    pub fn read(dir: &Path) -> Option<Held> {
        serde_json::from_slice(&std::fs::read(dir.join(FILE)).ok()?).ok()
    }

    pub fn keep(&self, dir: &Path) {
        if let Ok(b) = serde_json::to_vec(self) {
            let _ = std::fs::write(dir.join(FILE), b);
        }
    }
}

/// What to do about a release that's been found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Offer it, as ever.
    Offer,
    /// This PC's Windows has turned a release away before: see whether it'd open this one, and say nothing meanwhile.
    TryFirst,
    /// It was tried not long ago.
    Wait,
}

/// `asked`: somebody pressed Check for updates, and would like to know how it is now.
pub fn found(held: Option<&Held>, version: &str, now: i64, asked: bool) -> Found {
    match held {
        None => Found::Offer,
        Some(h) if h.version == version && h.let_in => Found::Offer,
        // (Another release than the one that was turned away, or a clock that's been put back.)
        Some(h) if h.version != version || asked || now - h.tried >= AGAIN || now < h.tried => Found::TryFirst,
        Some(_) => Found::Wait,
    }
}

/// Whether a program not opening is Windows' doing: ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION (Smart App Control, or a policy of an
/// office's), or ERROR_ACCESS_DISABLED_BY_POLICY.
pub fn refuses(e: &std::io::Error) -> bool {
    cfg!(windows) && refused(e.raw_os_error())
}

fn refused(code: Option<i32>) -> bool {
    matches!(code, Some(4551 | 1260))
}

/// Whether Windows would open `program`: it's begun held still, and ended before any of it has run.
#[cfg(windows)]
pub fn will_open(program: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_SUSPENDED: u32 = 0x4;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let begun = Command::new(program).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW).spawn();
    match begun {
        Ok(mut it) => {
            let _ = it.kill();
            let _ = it.wait();
            true
        }
        Err(e) if refuses(&e) => {
            tracing::info!("Windows won't open {}: {e}", program.display());
            false
        }
        // (Anything else isn't this, and it comes out where it always did.)
        Err(e) => {
            tracing::debug!("trying {}: {e}", program.display());
            true
        }
    }
}

#[cfg(not(windows))]
pub fn will_open(_program: &Path) -> bool {
    true
}

/// What's said of it, once.
pub fn words(version: &str) -> String {
    format!(
        "Pyr {version} is out, but Windows won't open it on this PC yet: Smart App Control only lets in programs Microsoft already knows, and this one is brand new. \
         Your Pyr stays as it is and works with everyone. It keeps checking, and the Update button is back as soon as Windows lets it in."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pc_that_turned_one_away_is_asked_first() {
        let day = 24 * 60 * 60;
        let held = Held::now("0.16.30", 1_000_000, false);
        assert_eq!(found(None, "0.16.30", 0, false), Found::Offer);
        assert_eq!(found(Some(&held), "0.16.30", 1_000_000 + day - 1, false), Found::Wait);
        assert_eq!(found(Some(&held), "0.16.30", 1_000_000 + day, false), Found::TryFirst);
        assert_eq!(found(Some(&held), "0.16.30", 1_000_010, true), Found::TryFirst, "they asked");
        assert_eq!(found(Some(&held), "0.16.31", 1_000_010, false), Found::TryFirst, "another release");
        assert_eq!(found(Some(&held), "0.16.30", 5, false), Found::TryFirst, "the clock was put back");
        // Let in in the end: offered. The one after it's tried first again: the PC's the same.
        let let_in = Held::now("0.16.30", 1_000_000, true);
        assert_eq!(found(Some(&let_in), "0.16.30", 1_000_010, false), Found::Offer);
        assert_eq!(found(Some(&let_in), "0.16.31", 1_000_010, false), Found::TryFirst);
    }

    #[test]
    fn it_is_remembered() {
        let dir = std::env::temp_dir().join(format!("pyr-held-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(Held::read(&dir), None);
        let held = Held::now("0.16.30", 77, true);
        held.keep(&dir);
        assert_eq!(Held::read(&dir), Some(held));
        std::fs::write(dir.join(FILE), b"not that").unwrap();
        assert_eq!(Held::read(&dir), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Alpha's own error is one of those; a file that's missing, busy or not a program isn't.
    #[test]
    fn whose_doing_it_is() {
        assert!(refused(Some(4551)) && refused(Some(1260)));
        for other in [None, Some(2), Some(5), Some(32), Some(193), Some(740), Some(225)] {
            assert!(!refused(other), "{other:?}");
        }
        assert_eq!(refuses(&std::io::Error::from_raw_os_error(4551)), cfg!(windows));
        let said = words("0.16.30");
        assert!(said.contains("0.16.30") && !said.contains("4551") && !said.contains("policy"));
        assert!(!REFUSED.ends_with('.'), "it's put in a sentence");
    }

    /// This very program would open here, and trying it runs none of it (these tests would all start again inside themselves).
    #[test]
    fn trying_a_program_runs_none_of_it() {
        let started = std::time::Instant::now();
        assert!(will_open(&std::env::current_exe().unwrap()));
        assert!(will_open(Path::new("there is no such program")), "that's not Windows' doing");
        assert!(started.elapsed() < std::time::Duration::from_secs(20));
    }
}
