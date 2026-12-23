//! The new files in the old ones' places, all of them or none; and back again.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long something may hold on to a file (a virus scanner looking a new program over) before it's given up.
const HELD: Duration = Duration::from_secs(15);

/// New files put in place, and where the ones before them are.
#[derive(Debug)]
pub struct Placed {
    home: PathBuf,
    old: PathBuf,
    /// Each file, in the order they went, and whether there was one before.
    done: Vec<(String, bool)>,
}

/// Puts `files` of `new` (a folder made by `Plan::build`) in their places in `home`, in that order. The ones
/// there go to `old` first (a folder of the same disk, made for it): Windows won't replace the file of a
/// program that's running, but lets it be moved. If any can't be put in place, the ones that were are taken
/// out and everything's as it was.
pub fn place(new: &Path, home: &Path, old: &Path, files: &[&str]) -> Result<Placed, String> {
    let mut placed = Placed { home: home.to_path_buf(), old: old.to_path_buf(), done: Vec::new() };
    for f in files {
        let done = one(new, home, old, f);
        match done {
            Ok(before) => placed.done.push((f.to_string(), before)),
            Err(e) => {
                let why = format!("couldn't put the new {f} in place: {e}");
                return Err(match placed.undo() {
                    Ok(()) => why,
                    Err(worse) => format!("{why}; {worse}"),
                });
            }
        }
    }
    Ok(placed)
}

/// One file: the one there moved aside (whether there was one), the new one in its place.
fn one(new: &Path, home: &Path, old: &Path, f: &str) -> io::Result<bool> {
    let (from, to, aside) = (new.join(f), home.join(f), old.join(f));
    for dir in [to.parent(), aside.parent()].into_iter().flatten() {
        std::fs::create_dir_all(dir)?;
    }
    // (Not here: the one in place stays where it is.)
    std::fs::metadata(&from)?;
    // Whoever's looking the new one over is waited for first, while the old one's still in its place (it can be
    // moved: by another name beside itself): so it goes in the moment the old one's out, and there's never a
    // while with neither. Fifteen seconds with no pyr.exe is long enough for the power to go.
    let ready = new.join(format!("{f}.ready"));
    held(|| std::fs::rename(&from, &ready))?;
    let from = ready;
    let before = match held(|| std::fs::rename(&to, &aside)) {
        Ok(()) => true,
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(e),
    };
    if let Err(e) = held(|| std::fs::rename(&from, &to)) {
        if before {
            held(|| std::fs::rename(&aside, &to)).map_err(|worse| io::Error::other(format!("{e}, and the one before couldn't be put back: {worse}")))?;
        }
        return Err(e);
    }
    Ok(before)
}

/// Does it, trying again for a while if something's holding on to the file.
fn held(mut go: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let start = Instant::now();
    loop {
        match go() {
            // (Windows: "access denied", "in use by another program", and a part of it locked.)
            Err(e) if cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33)) && start.elapsed() < HELD => std::thread::sleep(Duration::from_millis(100)),
            done => return done,
        }
    }
}

impl Placed {
    /// Everything back as it was: the last one put in place first.
    pub fn undo(self) -> Result<(), String> {
        let mut wrong = Vec::new();
        for (f, before) in self.done.iter().rev() {
            let (to, aside) = (self.home.join(f), self.old.join(f));
            // (The new one may be running: moved aside too, where the old one was going. Or gone: a virus scanner
            // that took it away is why there's a way back. The old one goes in its place whatever came of it.)
            let out = self.old.join(format!("{f}.new"));
            let moved = match held(|| std::fs::rename(&to, &out)) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                done => done,
            };
            let back = if *before { held(|| std::fs::rename(&aside, &to)) } else { moved };
            if let Err(e) = back {
                wrong.push(format!("{f} couldn't be put back: {e}"));
            }
        }
        if wrong.is_empty() { Ok(()) } else { Err(wrong.join("; ")) }
    }
}

/// What earlier updates left in `work` (the folder they're made in) more than `age` ago: old versions' files,
/// and what one that stopped half way had made. (Real folders and files, never what a link points at.)
pub fn leftovers(work: &Path, age: Duration) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(work) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| std::fs::symlink_metadata(e.path()).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a >= age))
        .map(|e| e.path())
        .collect()
}

/// Takes them away, and the folder they were in once it's empty. False while something's still in use (a
/// program goes on running from its old file): what's left of it is for another time.
pub fn clear(left: &[PathBuf]) -> bool {
    for p in left {
        let _ = match std::fs::symlink_metadata(p) {
            Ok(m) if m.is_dir() => std::fs::remove_dir_all(p),
            Ok(_) => std::fs::remove_file(p),
            Err(_) => continue,
        };
    }
    for work in left.iter().filter_map(|p| p.parent()) {
        let _ = std::fs::remove_dir(work);
    }
    left.iter().all(|p| std::fs::symlink_metadata(p).is_err())
}
