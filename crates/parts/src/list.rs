//! What a version of Pyr is made of, file by file.

use pyr_proto::release::Asset;
use serde::{Deserialize, Serialize};

/// The files of one version's folder, on one system. (Its own SHA-256 is in the signed release file.)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct List {
    pub version: String,
    pub files: Vec<File>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct File {
    /// Where it goes in Pyr's folder: "pyr.exe", "vps/pyr-server-linux-x86_64".
    pub path: String,
    /// The file itself: its SHA-256 (lowercase hex) and its size.
    pub sha256: String,
    pub size: u64,
    /// A program (on Linux, a file that may be run).
    #[serde(default, skip_serializing_if = "is_false")]
    pub run: bool,
    /// Only where there's one already: what the setup lets you leave out (Pyr Server, the test bot).
    #[serde(default, skip_serializing_if = "is_false")]
    pub optional: bool,
    /// Where there's none, there's more to do than put it there, and the setup does it (the icon, whose name
    /// is in the shortcuts).
    #[serde(default, skip_serializing_if = "is_false")]
    pub setup: bool,
    /// The whole of it, packed (small files only: a big one that no patch makes comes with the setup).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole: Option<Asset>,
    /// What makes it out of an earlier version's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patches: Vec<Patch>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Patch {
    /// The SHA-256 of the file it's a patch of.
    pub from: String,
    #[serde(flatten)]
    pub piece: Asset,
}

fn is_false(b: &bool) -> bool {
    !b
}

/// Far more than Pyr has, and few enough to look through.
const MOST_FILES: usize = 1_000;
/// No file of Pyr's is near this.
const MOST_BYTES: u64 = 1_500_000_000;

impl List {
    /// Reads a list, and looks it over ([`List::check`]).
    pub fn read(text: &[u8], version: &str) -> Result<List, String> {
        let list: List = serde_json::from_slice(text).map_err(|e| format!("the list of files can't be read: {e}"))?;
        list.check(version)?;
        Ok(list)
    }

    /// It's the version it should be, and every file has a plain name in Pyr's own folder, once.
    pub fn check(&self, version: &str) -> Result<(), String> {
        if self.version != version {
            return Err(format!("the list of files is for {}, not {version}", self.version));
        }
        if self.files.is_empty() || self.files.len() > MOST_FILES {
            return Err(format!("the list has {} files", self.files.len()));
        }
        let mut seen = std::collections::HashSet::new();
        let mut total = 0u64;
        for f in &self.files {
            if !valid_path(&f.path) {
                return Err(format!("the list has a file where none can go ({:?})", f.path));
            }
            // (Windows takes "Pyr.exe" and "pyr.exe" for the same file.)
            if !seen.insert(f.path.to_lowercase()) {
                return Err(format!("the list has {} twice", f.path));
            }
            if !is_hash(&f.sha256) || f.patches.iter().any(|p| !is_hash(&p.from) || !is_hash(&p.piece.sha256)) || f.whole.as_ref().is_some_and(|w| !is_hash(&w.sha256)) {
                return Err(format!("the list has a SHA-256 of {} that isn't one", f.path));
            }
            total = total.saturating_add(f.size);
        }
        if total > MOST_BYTES {
            return Err(format!("the list's files are {} MB, far more than Pyr", total / 1_000_000));
        }
        Ok(())
    }
}

fn is_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The folder an update works in, inside Pyr's own (on Windows): never a file's place.
pub const WORK: &str = "update";

/// A place inside Pyr's folder: one to four plain names (letters, digits, spaces, `.`, `_`, `-` and `+`), so
/// never `..`, a drive, another folder or a name Windows keeps for itself; and not where updates are made.
pub fn valid_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    (1..=4).contains(&parts.len())
        && path.len() <= 200
        && !parts[0].eq_ignore_ascii_case(WORK)
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.len() <= 100
                && !p.starts_with(['.', ' '])
                && !p.ends_with(['.', ' '])
                && p.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+' | b' '))
                && !kept_by_windows(p)
        })
}

/// CON, NUL, COM1 and the like, with any ending: Windows opens a device, not a file.
fn kept_by_windows(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> File {
        File { path: path.into(), sha256: "ab".repeat(32), size: 5, ..Default::default() }
    }

    #[test]
    fn only_plain_places_in_pyrs_folder() {
        for good in ["pyr.exe", "Uninstall Pyr.exe", "Inter font license.txt", "vps/pyr-server-linux-x86_64", "icons/pyr-0a1b2c3d4e5f.ico", "pyr-home.json", "updates.txt"] {
            assert!(valid_path(good), "{good}");
        }
        for bad in [
            "", "/pyr.exe", "../pyr.exe", "vps/../../x", "C:/x", "c:x", "a\\b", "vps//x", "vps/", ".hidden", "a/b/c/d/e", "nul", "NUL.txt", "com1.exe", "x.", "x ", " x", "pyr.exe:ads", "update/x", "Update/x",
            "update", "caf\u{e9}", "a\nb",
        ] {
            assert!(!valid_path(bad), "{bad:?}");
        }
    }

    #[test]
    fn a_list_thats_off_is_refused() {
        let good = List { version: "9.9.9".into(), files: vec![file("pyr.exe"), file("vps/x")] };
        assert_eq!(good.check("9.9.9"), Ok(()));
        let text = serde_json::to_vec(&good).unwrap();
        assert_eq!(List::read(&text, "9.9.9").unwrap(), good);
        assert!(List::read(&text, "9.9.8").unwrap_err().contains("9.9.9"), "another version's");
        assert!(List::read(b"{", "9.9.9").is_err());
        let with = |f: &dyn Fn(&mut List)| {
            let mut l = good.clone();
            f(&mut l);
            l.check("9.9.9")
        };
        assert!(with(&|l| l.files.clear()).is_err());
        assert!(with(&|l| l.files.push(file("PYR.exe"))).unwrap_err().contains("twice"));
        assert!(with(&|l| l.files.push(file("../../x"))).is_err());
        assert!(with(&|l| l.files[0].sha256 = "AB".repeat(32)).is_err());
        assert!(with(&|l| l.files[0].size = u64::MAX).is_err());
        let a = Asset { url: "u".into(), sha256: "short".into(), size: 1 };
        assert!(with(&|l| l.files[0].whole = Some(a.clone())).is_err());
        assert!(with(&|l| l.files[0].patches = vec![Patch { from: "ab".repeat(32), piece: a.clone() }]).is_err());
    }

    /// What isn't so of a file isn't written of it (the list stays short), and a later version's additions
    /// don't stop this one reading it.
    #[test]
    fn the_list_is_short_and_can_grow() {
        let text = serde_json::to_string(&List { version: "1.0.0".into(), files: vec![file("a")] }).unwrap();
        assert!(!text.contains("optional") && !text.contains("whole") && !text.contains("patches") && !text.contains("setup") && !text.contains("run"), "{text}");
        let more = text.replace("\"size\":5", "\"size\":5,\"colour\":\"red\"").replacen('{', "{\"since\":\"1.0.0\",", 1);
        assert_eq!(List::read(more.as_bytes(), "1.0.0").unwrap().files, vec![file("a")]);
    }
}
