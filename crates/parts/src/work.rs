//! What an update needs, and making it: the files here looked at against the list, what's missing brought,
//! and each new file made in a folder of its own.

use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use pyr_proto::release::{Asset, sha256_hex};
use sha2::{Digest, Sha256};

use crate::list::{File, List};
use crate::patch;

/// Brings a piece: its bytes (the size and SHA-256 the list says, or an error), telling how many come as
/// they come.
pub type Fetch<'a> = dyn Fn(&Asset, &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> + Sync + 'a;

/// How many pieces come at once, and how many files are looked at at once.
const AT_ONCE: usize = 4;

/// What becomes of a file of the list.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step<'a> {
    /// It's the one here.
    Keep,
    /// Made from the one here.
    Patch(&'a Asset),
    Whole(&'a Asset),
}

/// An update to `list` of the Pyr in `home`: what to do with each file.
#[derive(Debug)]
pub struct Plan<'a> {
    home: PathBuf,
    steps: Vec<(&'a File, Step<'a>)>,
}

/// The SHA-256 of a file, read a piece at a time (none: there's no such file).
pub fn hash_file(path: &Path) -> io::Result<Option<String>> {
    let mut f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(Some(hex(h)));
        }
        h.update(&buf[..n]);
    }
}

fn hex(h: Sha256) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Looks at the files in `home` against `list`. An error is why it can't be done this way (the whole setup,
/// then): a file that's none of the versions there are patches of, or one that isn't there and has more to it.
pub fn plan<'a>(list: &'a List, home: &Path) -> Result<Plan<'a>, String> {
    let next = AtomicUsize::new(0);
    let found: Vec<Mutex<Option<io::Result<Option<String>>>>> = list.files.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..AT_ONCE.min(list.files.len()) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(f) = list.files.get(i) else { break };
                    let hash = hash_file(&home.join(&f.path));
                    if let Ok(mut slot) = found[i].lock() {
                        *slot = Some(hash);
                    }
                }
            });
        }
    });
    let mut steps = Vec::with_capacity(list.files.len());
    for (f, here) in list.files.iter().zip(found) {
        let here = here.into_inner().ok().flatten().ok_or_else(|| format!("{} wasn't looked at", f.path))?;
        let here = here.map_err(|e| format!("{} can't be read: {e}", f.path))?;
        let step = match here {
            None if f.optional => continue,
            None if f.setup => return Err(format!("{} isn't here, and the setup sees to that one", f.path)),
            None => f.whole.as_ref().map(Step::Whole).ok_or_else(|| format!("{} isn't here", f.path))?,
            Some(h) if h == f.sha256 => Step::Keep,
            Some(h) => match f.patches.iter().find(|p| p.from == h) {
                Some(p) => Step::Patch(&p.piece),
                None => f.whole.as_ref().map(Step::Whole).ok_or_else(|| format!("{} is none of the versions there's a patch of", f.path))?,
            },
        };
        steps.push((f, step));
    }
    Ok(Plan { home: home.to_path_buf(), steps })
}

impl Plan<'_> {
    /// How much there is to bring.
    pub fn bytes(&self) -> u64 {
        self.pieces().map(|(_, a)| a.size).sum()
    }

    /// The files that change.
    pub fn changed(&self) -> Vec<&str> {
        self.pieces().map(|(f, _)| f.path.as_str()).collect()
    }

    fn pieces(&self) -> impl Iterator<Item = (&File, &Asset)> {
        self.steps.iter().filter_map(|(f, s)| match s {
            Step::Keep => None,
            Step::Patch(a) | Step::Whole(a) => Some((*f, *a)),
        })
    }

    /// Brings what's needed and makes the new files in `into` (a new, empty folder), each of them the list's
    /// to the byte. `all`: the files that stay as they are go in too (for a folder of its own for each version),
    /// linked where the disk can. `progress` is told how much more has come, on this thread.
    pub fn build(&self, into: &Path, all: bool, fetch: &Fetch, mut progress: impl FnMut(u64)) -> Result<(), String> {
        if all {
            for (f, _) in self.steps.iter().filter(|(_, s)| *s == Step::Keep) {
                let (from, to) = (self.home.join(&f.path), into.join(&f.path));
                room_for(&to)?;
                if std::fs::hard_link(&from, &to).is_err() {
                    std::fs::copy(&from, &to).map_err(|e| format!("couldn't keep {}: {e}", f.path))?;
                }
                runnable(&to, f)?;
            }
        }
        // The biggest first: the rest come beside it.
        let mut queue: Vec<_> = self.steps.iter().filter(|(_, s)| *s != Step::Keep).collect();
        queue.sort_by_key(|(_, s)| match s {
            Step::Keep => 0,
            Step::Patch(a) | Step::Whole(a) => a.size,
        });
        let workers = AT_ONCE.min(queue.len());
        let queue = Mutex::new(queue);
        let came = AtomicU64::new(0);
        let finished = AtomicUsize::new(0);
        let failed: Mutex<Option<String>> = Mutex::new(None);
        // (One file's made at a time: a patch needs the whole old file in memory.)
        let making = Mutex::new(());
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| {
                    loop {
                        if failed.lock().map(|f| f.is_some()).unwrap_or(true) {
                            break;
                        }
                        let Some((f, step)) = queue.lock().ok().and_then(|mut q| q.pop()) else { break };
                        let (Step::Patch(piece) | Step::Whole(piece)) = step else { continue };
                        let done = fetch(piece, &mut |n| {
                            came.fetch_add(n, Ordering::Relaxed);
                        })
                        .and_then(|bytes| {
                            // (Whoever brings it checks it too; what's made of it is checked again.)
                            if bytes.len() as u64 != piece.size || sha256_hex(&bytes) != piece.sha256 {
                                return Err(format!("what came for {} isn't what the list says", f.path));
                            }
                            let one = making.lock();
                            let made = self.make(f, step, &bytes, into)?;
                            drop(one);
                            // (On the disk for good before it takes the old one's place, so a power cut can't
                            // leave half a program there. It takes as long as the rest: the next is made meanwhile.)
                            made.sync_all().map_err(|e| format!("couldn't write the new {}: {e}", f.path))?;
                            drop(made);
                            runnable(&into.join(&f.path), f)
                        });
                        if let Err(e) = done {
                            if let Ok(mut first) = failed.lock() {
                                first.get_or_insert(e);
                            }
                            break;
                        }
                    }
                    finished.fetch_add(1, Ordering::Release);
                });
            }
            let mut told = 0;
            loop {
                let all_done = finished.load(Ordering::Acquire) == workers;
                let now = came.load(Ordering::Relaxed);
                if now != told {
                    progress(now - told);
                    told = now;
                }
                if all_done {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        match failed.into_inner() {
            Ok(None) => Ok(()),
            Ok(Some(e)) => Err(e),
            Err(_) => Err("making the new files stopped".into()),
        }
    }

    /// One new file, from what came for it: the list's to the byte.
    fn make(&self, f: &File, step: &Step, came: &[u8], into: &Path) -> Result<std::fs::File, String> {
        let to = into.join(&f.path);
        room_for(&to)?;
        let say = |e: io::Error| format!("couldn't make the new {}: {e}", f.path);
        let file = std::fs::OpenOptions::new().write(true).create_new(true).open(&to).map_err(say)?;
        let mut out = Hashed { to: BufWriter::with_capacity(512 * 1024, file), hash: Sha256::new(), size: 0 };
        match step {
            Step::Patch(_) => {
                let old = std::fs::read(self.home.join(&f.path)).map_err(say)?;
                patch::apply(&old, came, f.size, &mut out).map_err(say)?;
            }
            _ => {
                let mut whole = patch::unpacked(came).map_err(say)?.take(f.size + 1);
                io::copy(&mut whole, &mut out).map_err(say)?;
            }
        }
        out.flush().map_err(say)?;
        let Hashed { to: writer, hash, size } = out;
        let file = writer.into_inner().map_err(|e| say(e.into_error()))?;
        if size != f.size || hex(hash) != f.sha256 {
            return Err(format!("the new {} didn't come out as it should", f.path));
        }
        Ok(file)
    }
}

/// The folder a file goes in.
fn room_for(file: &Path) -> Result<(), String> {
    match file.parent() {
        Some(dir) => std::fs::create_dir_all(dir).map_err(|e| format!("couldn't make {}: {e}", dir.display())),
        None => Ok(()),
    }
}

/// A program may be run, and other files not (on Windows there's no such thing to set).
fn runnable(path: &Path, f: &File) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if f.run { 0o755 } else { 0o644 };
        // (A kept file linked from the version before has it already.)
        if std::fs::metadata(path).map(|m| m.permissions().mode() & 0o777).ok() != Some(mode) {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).map_err(|e| format!("couldn't make {} a program: {e}", f.path))?;
        }
    }
    #[cfg(not(unix))]
    let _ = (path, f);
    Ok(())
}

/// Writes through, taking the SHA-256 of it all.
struct Hashed<W> {
    to: W,
    hash: Sha256,
    size: u64,
}

impl<W: Write> Write for Hashed<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.to.write(b)?;
        self.hash.update(&b[..n]);
        self.size += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.to.flush()
    }
}
