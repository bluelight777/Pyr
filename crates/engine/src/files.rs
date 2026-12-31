//! Files from servers (pictures, GIFs, emoji, profile pictures) and from the GIF sites, kept so each
//! is fetched once.
//!
//! (0.16.24) They were kept in memory, up to 300 MB of them, though a picture's file is only wanted
//! for the moment it takes to decode it. Now the ones that came last are, `FRESH` bytes of them, and
//! the rest are put by on the PC's disk till they're wanted: in one temporary file, each encrypted
//! with a key of its own that's only ever in memory. So nobody can read them there (Pyr itself
//! neither, once it's closed), and the file's gone when Pyr closes, however it closes.

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak, mpsc};

use parking_lot::Mutex;
use pyr_proto::sealed;

#[derive(Clone, Debug)]
pub enum FileState {
    Missing,
    Loading,
    Ready(Kept),
    Failed(String),
}

/// About 300 MB of files; the oldest go first.
const LIMIT: usize = 300 << 20;
/// Of those, how much of the newest stays in memory.
const FRESH: usize = 6 << 20;

/// A file that's here: in memory, or put by.
#[derive(Clone)]
pub struct Kept(Arc<Held>);

struct Held {
    len: usize,
    at: Mutex<At>,
}

enum At {
    Memory(Arc<Vec<u8>>),
    Disk {
        store: Arc<Store>,
        from: u64,
        /// Its size there, encrypted, and its key.
        sealed: usize,
        key: [u8; 32],
        /// What was read back last, while anyone still has it.
        lately: Weak<Vec<u8>>,
    },
    /// (0.16.29) A file of its own that stays there (the Library's pictures): only read as it's wanted, and only believed if it's
    /// what it was, where that's known.
    Own { path: PathBuf, sha256: Option<String>, lately: Weak<Vec<u8>> },
}

impl Kept {
    /// A file that's on the disk already and stays there: `len` bytes, whose SHA-256 is this if it's given.
    pub fn on_disk(path: PathBuf, len: usize, sha256: Option<String>) -> Kept {
        Kept(Arc::new(Held { len, at: Mutex::new(At::Own { path, sha256, lately: Weak::new() }) }))
    }

    pub fn len(&self) -> usize {
        self.0.len
    }

    pub fn is_empty(&self) -> bool {
        self.0.len == 0
    }

    /// What's in it. (Read back when it was put by: thousandths of a second. `None`: it can't be.)
    pub fn bytes(&self) -> Option<Arc<Vec<u8>>> {
        match &mut *self.0.at.lock() {
            At::Memory(b) => Some(b.clone()),
            At::Disk { store, from, sealed, key, lately } => {
                if let Some(b) = lately.upgrade() {
                    return Some(b);
                }
                let mut there = vec![0; *sealed];
                if let Err(e) = read_at(&store.file, &mut there, *from) {
                    tracing::warn!("a file put by can't be read back: {e}");
                    return None;
                }
                let b = Arc::new(sealed::open_file(key, &there)?);
                *lately = Arc::downgrade(&b);
                Some(b)
            }
            At::Own { path, sha256, lately } => {
                if let Some(b) = lately.upgrade() {
                    return Some(b);
                }
                let b = std::fs::read(&*path).inspect_err(|e| tracing::warn!("{} can't be read: {e}", path.display())).ok()?;
                if sha256.as_ref().is_some_and(|s| *s != pyr_proto::release::sha256_hex(&b)) {
                    tracing::warn!("{} isn't what it was", path.display());
                    return None;
                }
                let b = Arc::new(b);
                *lately = Arc::downgrade(&b);
                Some(b)
            }
        }
    }

    #[cfg(test)]
    fn in_memory(&self) -> bool {
        matches!(&*self.0.at.lock(), At::Memory(_))
    }

    /// Out of memory and into `store`.
    fn put_by(&self, store: &Arc<Store>) -> std::io::Result<()> {
        // (The lock isn't held while it's written.)
        let b = match &*self.0.at.lock() {
            At::Memory(b) => b.clone(),
            At::Disk { .. } | At::Own { .. } => return Ok(()),
        };
        let (key, there) = sealed::seal_file(&b);
        let from = store.space.lock().take(blocks(there.len()));
        if let Err(e) = write_at(&store.file, &there, from) {
            store.space.lock().give(from, blocks(there.len()));
            return Err(e);
        }
        *self.0.at.lock() = At::Disk { store: store.clone(), from, sealed: there.len(), key, lately: Arc::downgrade(&b) };
        Ok(())
    }
}

impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a file of {} bytes", self.0.len)
    }
}

impl From<Arc<Vec<u8>>> for Kept {
    fn from(b: Arc<Vec<u8>>) -> Kept {
        Kept(Arc::new(Held { len: b.len(), at: Mutex::new(At::Memory(b)) }))
    }
}

impl From<Vec<u8>> for Kept {
    fn from(b: Vec<u8>) -> Kept {
        Arc::new(b).into()
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let At::Disk { store, from, sealed, .. } = self.at.get_mut() {
            store.space.lock().give(*from, blocks(*sealed));
        }
    }
}

/// The temporary file things are put by in.
struct Store {
    file: File,
    space: Mutex<Space>,
}

/// Which stretches of it are free: (from, how long), in order, none touching the next or the end.
#[derive(Default)]
struct Space {
    end: u64,
    free: Vec<(u64, u64)>,
}

/// What `n` bytes take there.
fn blocks(n: usize) -> u64 {
    (n as u64).next_multiple_of(4096)
}

impl Space {
    /// Room for `n`: the tightest stretch it fits in, or at the end.
    fn take(&mut self, n: u64) -> u64 {
        match (0..self.free.len()).filter(|&i| self.free[i].1 >= n).min_by_key(|&i| self.free[i].1) {
            Some(i) => {
                let (from, len) = self.free[i];
                if len == n {
                    self.free.remove(i);
                } else {
                    self.free[i] = (from + n, len - n);
                }
                from
            }
            None => {
                self.end += n;
                self.end - n
            }
        }
    }

    fn give(&mut self, from: u64, n: u64) {
        let i = self.free.partition_point(|f| f.0 < from);
        self.free.insert(i, (from, n));
        if self.free.get(i + 1).is_some_and(|after| from + n == after.0) {
            self.free[i].1 += self.free.remove(i + 1).1;
        }
        if i > 0 && self.free[i - 1].0 + self.free[i - 1].1 == from {
            self.free[i - 1].1 += self.free.remove(i).1;
        }
        if let Some(&(from, len)) = self.free.last().filter(|f| f.0 + f.1 == self.end) {
            self.end -= len;
            debug_assert_eq!(self.end, from);
            self.free.pop();
        }
    }
}

const STORE_NAME: &str = "pyr-kept-";

impl Store {
    fn open(dir: &Path) -> std::io::Result<Store> {
        // (Left behind by a PC that lost power: nothing can read them any more. One another Pyr has
        // open can't be removed.)
        for old in std::fs::read_dir(dir)?.flatten().filter(|f| f.file_name().to_string_lossy().starts_with(STORE_NAME)) {
            let _ = std::fs::remove_file(old.path());
        }
        let mut n = [0u8; 8];
        let _ = getrandom::getrandom(&mut n);
        let path = dir.join(format!("{STORE_NAME}{:016x}.tmp", u64::from_le_bytes(n)));
        let mut open = File::options();
        open.read(true).write(true).create_new(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // A temporary file Windows keeps off the disk while there's room in memory it would
            // otherwise not be using, isn't looked through by its search, and that goes with Pyr.
            const TEMPORARY: u32 = 0x100;
            const NOT_CONTENT_INDEXED: u32 = 0x2000;
            const DELETE_ON_CLOSE: u32 = 0x0400_0000;
            open.attributes(TEMPORARY | NOT_CONTENT_INDEXED).custom_flags(DELETE_ON_CLOSE).share_mode(0);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            open.mode(0o600);
        }
        let file = open.open(&path)?;
        // (No name from the start: it's gone the moment Pyr is.)
        #[cfg(unix)]
        std::fs::remove_file(&path)?;
        Ok(Store { file, space: Default::default() })
    }
}

pub(crate) fn read_at(f: &File, into: &mut [u8], from: u64) -> std::io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::FileExt::read_exact_at(f, into, from);
    #[cfg(windows)]
    {
        let mut done = 0;
        while done < into.len() {
            match std::os::windows::fs::FileExt::seek_read(f, &mut into[done..], from + done as u64)? {
                0 => return Err(std::io::ErrorKind::UnexpectedEof.into()),
                n => done += n,
            }
        }
        Ok(())
    }
}

fn write_at(f: &File, bytes: &[u8], from: u64) -> std::io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::FileExt::write_all_at(f, bytes, from);
    #[cfg(windows)]
    {
        let mut done = 0;
        while done < bytes.len() {
            match std::os::windows::fs::FileExt::seek_write(f, &bytes[done..], from + done as u64)? {
                0 => return Err(std::io::ErrorKind::WriteZero.into()),
                n => done += n,
            }
        }
        Ok(())
    }
}

/// Keeps files: the newest in memory, the rest put by.
#[derive(Clone)]
pub struct Keeper(Arc<Keeping>);

struct Keeping {
    /// Where the temporary file goes.
    dir: PathBuf,
    /// The ones in memory, oldest first, and what they come to.
    fresh: Mutex<(VecDeque<Kept>, usize)>,
    /// To the thread that puts them by (started when there's first something to).
    by: Mutex<Option<mpsc::Sender<Kept>>>,
}

impl Keeper {
    pub fn new(dir: PathBuf) -> Keeper {
        Keeper(Arc::new(Keeping { dir, fresh: Default::default(), by: Mutex::new(None) }))
    }

    pub fn keep(&self, bytes: Arc<Vec<u8>>) -> Kept {
        let k = Kept::from(bytes);
        let mut over = Vec::new();
        {
            let (files, total) = &mut *self.0.fresh.lock();
            *total += k.len();
            files.push_back(k.clone());
            while *total > FRESH && files.len() > 1 {
                let Some(old) = files.pop_front() else { break };
                *total -= old.len();
                over.push(old);
            }
        }
        self.send_by(over);
        k
    }

    /// (0.16.25) The same for a piece of something big (a film's part): put by at once, not kept in memory
    /// for being the newest. Whoever has it open still does.
    pub fn keep_by(&self, bytes: Arc<Vec<u8>>) -> Kept {
        let k = Kept::from(bytes);
        self.send_by(vec![k.clone()]);
        k
    }

    fn send_by(&self, files: Vec<Kept>) {
        if files.is_empty() {
            return;
        }
        let mut by = self.0.by.lock();
        let tx = by.get_or_insert_with(|| putting_by(self.0.dir.clone()));
        for f in files {
            let _ = tx.send(f);
        }
    }
}

/// The thread that puts files by.
fn putting_by(dir: PathBuf) -> mpsc::Sender<Kept> {
    let (tx, rx) = mpsc::channel::<Kept>();
    let _ = std::thread::Builder::new().name("pyr-files".into()).spawn(move || {
        let store = match Store::open(&dir) {
            Ok(s) => Arc::new(s),
            // (They stay in memory, as they did before.)
            Err(e) => return tracing::warn!("no room for files in {}: {e}", dir.display()),
        };
        for k in rx {
            // (Nobody else has it any more: its message was deleted, say.)
            if Arc::strong_count(&k.0) == 1 {
                continue;
            }
            if let Err(e) = k.put_by(&store) {
                tracing::warn!("couldn't put a file by: {e}");
            }
        }
    });
    tx
}

/// Files from servers, by id.
pub struct FileCache {
    files: HashMap<String, FileState>,
    order: VecDeque<String>,
    bytes: usize,
    keeper: Keeper,
}

impl FileCache {
    pub fn new(keeper: Keeper) -> FileCache {
        FileCache { files: HashMap::new(), order: VecDeque::new(), bytes: 0, keeper }
    }

    pub fn get(&self, id: &str) -> FileState {
        self.files.get(id).cloned().unwrap_or(FileState::Missing)
    }

    pub fn set_loading(&mut self, id: &str) {
        self.files.insert(id.to_string(), FileState::Loading);
    }

    /// What didn't come is as if it had never been asked for.
    pub fn forgets_failed(&mut self, id: &str) {
        if matches!(self.files.get(id), Some(FileState::Failed(_))) {
            self.files.remove(id);
        }
    }

    pub fn set_failed(&mut self, id: &str, why: String) {
        self.files.insert(id.to_string(), FileState::Failed(why));
    }

    pub fn insert(&mut self, id: String, bytes: Arc<Vec<u8>>) {
        self.bytes += bytes.len();
        if let Some(FileState::Ready(old)) = self.files.insert(id.clone(), FileState::Ready(self.keeper.keep(bytes))) {
            self.bytes -= old.len();
        } else {
            self.order.push_back(id);
        }
        while self.bytes > LIMIT {
            let Some(old) = self.order.pop_front() else { break };
            if let Some(FileState::Ready(b)) = self.files.remove(&old) {
                self.bytes -= b.len();
            }
        }
    }

    /// Forget a file (its message was deleted).
    pub fn forget(&mut self, id: &str) {
        if let Some(FileState::Ready(b)) = self.files.remove(id) {
            self.bytes -= b.len();
        }
        self.order.retain(|x| x != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pyr-files-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A made-up picture's file: `n` bytes, none like another's.
    fn file(which: u8, n: usize) -> Vec<u8> {
        (0..n).map(|i| (i as u32).wrapping_mul(2_654_435_761).to_le_bytes()[3] ^ which).collect()
    }

    fn until(what: &str, f: impl Fn() -> bool) {
        let start = Instant::now();
        while !f() {
            assert!(start.elapsed() < Duration::from_secs(20), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn ready(c: &FileCache, id: &str) -> Kept {
        let FileState::Ready(k) = c.get(id) else { panic!("{id} isn't here") };
        k
    }

    /// (0.16.24) An evening's pictures: a few megabytes of them in memory, the rest put by, and every
    /// one comes back as it was.
    #[test]
    fn pictures_are_put_by_and_come_back_as_they_were() {
        let dir = folder("back");
        let mut c = FileCache::new(Keeper::new(dir.clone()));
        for i in 0..40u8 {
            c.insert(format!("p{i}"), Arc::new(file(i, 1_000_000 + i as usize * 777)));
        }
        let here = |c: &FileCache| (0..40).filter(|i| ready(c, &format!("p{i}")).in_memory()).map(|i| 1_000_000 + i * 777).sum::<usize>();
        until("they're put by", || here(&c) <= FRESH);
        assert!(here(&c) > FRESH / 2, "the newest are at hand: {}", here(&c));
        assert!(ready(&c, "p39").in_memory());
        for i in 0..40u8 {
            let k = ready(&c, &format!("p{i}"));
            let want = file(i, 1_000_000 + i as usize * 777);
            assert_eq!(k.len(), want.len());
            assert!(*k.bytes().expect("it's read back") == want, "picture {i}");
            // (Asked for twice while someone has it: one copy.)
            let (a, b) = (k.bytes().unwrap(), k.bytes().unwrap());
            assert!(Arc::ptr_eq(&a, &b));
        }
        assert!(here(&c) <= FRESH, "reading one doesn't keep it in memory");
        drop(c);
        std::fs::remove_dir_all(&dir).expect("nothing's left holding the folder");
    }

    /// (0.16.25) A piece of something big is put by at once, and is there as it was; while someone has it
    /// open, that's the one copy of it.
    #[test]
    fn a_big_piece_is_put_by_at_once() {
        let dir = folder("big");
        let keeper = Keeper::new(dir.clone());
        let b = Arc::new(file(7, 8 << 20));
        let k = keeper.keep_by(b.clone());
        until("it's put by", || !k.in_memory());
        assert!(Arc::ptr_eq(&b, &k.bytes().unwrap()));
        drop(b);
        assert!(*k.bytes().unwrap() == file(7, 8 << 20));
        drop((k, keeper));
        until("nothing's left there", || std::fs::remove_dir_all(&dir).is_ok());
    }

    /// What's on the disk is nobody's to read, and nothing's there once Pyr has closed.
    #[test]
    fn nothing_readable_is_on_the_disk() {
        let dir = folder("sealed");
        std::fs::write(dir.join("pyr-kept-0123.tmp"), b"left by a power cut").unwrap();
        let store = Arc::new(Store::open(&dir).unwrap());
        let words = b"only Maanix is to see this picture".repeat(400);
        let k = Kept::from(words.clone());
        k.put_by(&store).unwrap();
        assert!(!k.in_memory());
        let mut there = vec![0; store.space.lock().end as usize];
        let n = there.len();
        read_at(&store.file, &mut there[..words.len() + 16], 0).unwrap();
        assert!(n >= words.len() + 16);
        assert!(!there.windows(12).any(|w| w == b"Maanix is to"), "it's encrypted there");
        assert_eq!(*k.bytes().unwrap(), words);
        // (On Linux and macOS it has no name even now; on Windows it goes when it's closed.)
        let left = || std::fs::read_dir(&dir).unwrap().flatten().map(|f| f.file_name().to_string_lossy().to_string()).collect::<Vec<_>>();
        assert!(!left().iter().any(|n| n == "pyr-kept-0123.tmp"), "what an old one left is cleared away");
        assert_eq!(left().len(), cfg!(windows) as usize, "{:?}", left());
        drop(k);
        drop(store);
        assert!(left().is_empty(), "{:?}", left());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Room left by pictures that went is used again: the file never grows past what's kept.
    #[test]
    fn room_on_the_disk_is_used_again() {
        let mut s = Space::default();
        let at: Vec<u64> = (0..5).map(|_| s.take(4096 * 3)).collect();
        assert_eq!((at.clone(), s.end), (vec![0, 12288, 24576, 36864, 49152], 61440));
        s.give(at[1], 12288);
        s.give(at[3], 12288);
        assert_eq!(s.free, [(12288, 12288), (36864, 12288)]);
        assert_eq!(s.take(4096), 12288, "the first of what's free, the tightest");
        s.give(at[2], 12288);
        assert_eq!(s.free, [(16384, 32768)], "joined to what's on both sides");
        assert_eq!(s.take(32768), 16384);
        s.give(16384, 32768);
        s.give(at[4], 12288);
        assert_eq!((s.free.len(), s.end), (0, 16384), "and at the end it's not there at all");

        // Thousands of pictures through it, a dozen at a time.
        let dir = folder("room");
        let store = Arc::new(Store::open(&dir).unwrap());
        let mut kept = VecDeque::new();
        for i in 0..600usize {
            let k = Kept::from(file(i as u8, 3000 + (i * 7919) % 50_000));
            k.put_by(&store).unwrap();
            kept.push_back((i, k));
            if kept.len() > 12 {
                let (i, k) = kept.remove(i % 12).unwrap();
                assert!(*k.bytes().unwrap() == file(i as u8, 3000 + (i * 7919) % 50_000), "{i}");
            }
        }
        let end = store.space.lock().end;
        assert!(end < 12 * 2 * 53_248, "{end} bytes for a dozen pictures");
        drop(kept);
        let s = store.space.lock();
        assert_eq!((s.end, s.free.len()), (0, 0));
        drop(s);
        drop(store);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Where nothing can be put by, they stay in memory.
    #[test]
    fn with_no_room_on_the_disk_pictures_stay_in_memory() {
        let mut c = FileCache::new(Keeper::new(std::env::temp_dir().join("pyr-no-such-folder").join("nor-this")));
        for i in 0..12u8 {
            c.insert(format!("p{i}"), Arc::new(file(i, 1 << 20)));
        }
        std::thread::sleep(Duration::from_millis(100));
        for i in 0..12u8 {
            assert!(*ready(&c, &format!("p{i}")).bytes().unwrap() == file(i, 1 << 20));
        }
        c.forget("p3");
        assert!(matches!(c.get("p3"), FileState::Missing));
        assert_eq!(c.bytes, 11 << 20);
    }
}
