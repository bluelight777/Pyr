//! A film's bytes: from a file on the disk, or from the parts of one sent in a conversation, as they come.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};

use super::{Bytes, Trouble};
use crate::files::{Keeper, Kept};

/// A file on the disk.
pub struct Disk {
    file: File,
    len: u64,
}

impl Disk {
    pub fn open(path: &Path) -> std::io::Result<Disk> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Ok(Disk { file, len })
    }
}

impl Bytes for Disk {
    fn len(&self) -> u64 {
        self.len
    }

    fn read(&self, at: u64, n: usize) -> Result<Vec<u8>, Trouble> {
        let mut b = vec![0; n];
        crate::files::read_at(&self.file, &mut b, at).map_err(|e| Trouble::Gone(format!("It couldn't be read: {e}")))?;
        Ok(b)
    }
}

/// Parts kept of one film, at most (half a gigabyte, encrypted, on the disk): then the ones furthest behind
/// where it's being read go, to be fetched again if they're wanted again.
const MOST: usize = 64;

/// A file sent in parts, each fetched when it's wanted.
pub struct Parts {
    len: u64,
    part: u64,
    keeper: Keeper,
    /// Asks for a part (`Parts::came` or `Parts::failed` says what became of it).
    ask: Box<dyn Fn(u64) + Send + Sync>,
    st: Mutex<Here>,
    changed: Condvar,
    /// Nobody wants it any more: whoever's waiting stops.
    over: AtomicBool,
}

#[derive(Default)]
struct Here {
    parts: HashMap<u64, Kept>,
    asked: HashSet<u64>,
    failed: Option<String>,
    /// The part read last, open: pieces are read one after another out of the same one.
    open: Option<(u64, Arc<Vec<u8>>)>,
    /// And the one before it, and when it was last read: the picture's pieces and the sound's can be in
    /// two. It's let go of once nothing's been in it for `LATELY`.
    before: Option<(u64, Arc<Vec<u8>>, Instant)>,
}

const LATELY: Duration = Duration::from_millis(1500);

impl Parts {
    /// A file of `len` bytes in parts of `part`; `ask` has one fetched (and returns at once).
    pub fn new(len: u64, part: u64, keeper: Keeper, ask: impl Fn(u64) + Send + Sync + 'static) -> Parts {
        Parts { len, part: part.max(1), keeper, ask: Box::new(ask), st: Default::default(), changed: Condvar::new(), over: AtomicBool::new(false) }
    }

    /// How many bytes part `i` should be.
    pub fn size_of(&self, i: u64) -> u64 {
        self.part.min(self.len.saturating_sub(i * self.part))
    }

    /// Part `i` is here.
    pub fn came(&self, i: u64, bytes: Vec<u8>) {
        if bytes.len() as u64 != self.size_of(i) {
            return self.failed("A part of it came out a different size than was sent.".into());
        }
        let kept = self.keeper.keep_by(Arc::new(bytes));
        let mut st = self.st.lock();
        st.asked.remove(&i);
        st.parts.insert(i, kept);
        if st.parts.len() > MOST {
            // (Its index can be in the last one, and it starts in the first: those stay.)
            let last = self.len.saturating_sub(1) / self.part;
            let far = st.parts.keys().copied().filter(|p| *p != 0 && *p != last && *p != i).max_by_key(|p| p.abs_diff(i) + if *p < i { 1 << 32 } else { 0 });
            if let Some(p) = far {
                st.parts.remove(&p);
            }
        }
        self.changed.notify_all();
    }

    /// It can't be had.
    pub fn failed(&self, why: String) {
        let mut st = self.st.lock();
        st.failed = Some(why);
        st.asked.clear();
        self.changed.notify_all();
    }

    /// Tried again after it failed.
    pub fn again(&self) {
        self.st.lock().failed = None;
    }

    /// Nobody wants it any more.
    pub fn stop(&self) {
        self.over.store(true, Ordering::Relaxed);
        let _st = self.st.lock();
        self.changed.notify_all();
    }

    pub fn stopped(&self) -> bool {
        self.over.load(Ordering::Relaxed)
    }

    /// Has all of it come, a part after another, and waits for it: for each of them, `each` at the most.
    pub fn all(&self, each: Duration) -> Result<(), Trouble> {
        (0..self.len.div_ceil(self.part)).try_for_each(|i| {
            let began = Instant::now();
            match self.part(i, &|| began.elapsed() < each) {
                Err(Trouble::Stopped) if !self.stopped() => Err(Trouble::Gone("It isn't coming. Is its server there?".into())),
                got => got.map(drop),
            }
        })
    }

    /// How much of it has come, of all of it (0 to 1).
    pub fn done(&self) -> f32 {
        let st = self.st.lock();
        let n = self.len.div_ceil(self.part).max(1);
        st.parts.len() as f32 / n as f32
    }

    /// Has part `i` fetched, if it isn't here or on its way.
    fn want(&self, st: &mut Here, i: u64) -> bool {
        i * self.part < self.len && st.failed.is_none() && !st.parts.contains_key(&i) && st.asked.insert(i)
    }

    /// Part `i`, open (waiting for it, while `go` says to).
    fn part(&self, i: u64, go: &dyn Fn() -> bool) -> Result<Arc<Vec<u8>>, Trouble> {
        let mut st = self.st.lock();
        loop {
            if self.stopped() || !go() {
                return Err(Trouble::Stopped);
            }
            if let Some(b) = st.open.as_ref().filter(|(n, _)| *n == i).map(|(_, b)| b.clone()) {
                if st.before.as_ref().is_some_and(|(_, _, read)| read.elapsed() > LATELY) {
                    st.before = None;
                }
                return Ok(b);
            }
            if let Some((_, b, read)) = st.before.as_mut().filter(|(n, ..)| *n == i) {
                *read = Instant::now();
                return Ok(b.clone());
            }
            if let Some(kept) = st.parts.get(&i).cloned() {
                drop(st);
                let b = kept.bytes().ok_or_else(|| Trouble::Gone("It couldn't be read back.".into()))?;
                let mut st = self.st.lock();
                st.before = st.open.take().map(|(n, b)| (n, b, Instant::now()));
                st.open = Some((i, b.clone()));
                return Ok(b);
            }
            if let Some(why) = &st.failed {
                return Err(Trouble::Gone(why.clone()));
            }
            if self.want(&mut st, i) {
                parking_lot::MutexGuard::unlocked(&mut st, || (self.ask)(i));
                continue;
            }
            self.changed.wait_for(&mut st, Duration::from_millis(100));
        }
    }

    /// What's open is let go of (it's still kept): nobody's playing it.
    pub fn rest(&self) {
        let mut st = self.st.lock();
        (st.open, st.before) = (None, None);
    }
}

impl Bytes for Parts {
    fn len(&self) -> u64 {
        self.len
    }

    fn rest(&self) {
        Parts::rest(self);
    }

    fn read(&self, at: u64, n: usize) -> Result<Vec<u8>, Trouble> {
        self.read_while(at, n, &|| true)
    }

    fn read_while(&self, at: u64, n: usize, go: &dyn Fn() -> bool) -> Result<Vec<u8>, Trouble> {
        let end = at.checked_add(n as u64).filter(|e| *e <= self.len).ok_or_else(|| Trouble::Broken("it's cut short".into()))?;
        let mut out = Vec::with_capacity(n);
        let mut at = at;
        while at < end {
            let i = at / self.part;
            let b = self.part(i, go)?;
            let from = (at - i * self.part) as usize;
            let take = ((end - at) as usize).min(b.len() - from);
            out.extend_from_slice(&b[from..from + take]);
            at += take as u64;
        }
        Ok(out)
    }

    fn here(&self, at: u64, n: usize) -> bool {
        let st = self.st.lock();
        let last = (at + n.max(1) as u64 - 1).min(self.len.saturating_sub(1)) / self.part;
        (at / self.part..=last).all(|i| st.parts.contains_key(&i))
    }

    fn soon(&self, at: u64, n: usize) {
        let last = (at + n.max(1) as u64 - 1).min(self.len.saturating_sub(1)) / self.part;
        let mut st = self.st.lock();
        // (A couple at a time: the rest of the PC wants its connection too.)
        let wanted: Vec<u64> = (at / self.part..=last).filter(|i| st.asked.len() < 2 && self.want(&mut st, *i)).collect();
        drop(st);
        for i in wanted {
            (self.ask)(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// Twenty-five bytes in parts of ten: read across them, each fetched once, and waited for.
    #[test]
    fn parts_are_read_as_one_file() {
        let whole: Vec<u8> = (0..25).collect();
        let asked = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = std::sync::mpsc::channel::<u64>();
        let n = asked.clone();
        let p = Arc::new(Parts::new(25, 10, Keeper::new(std::env::temp_dir()), move |i| {
            n.fetch_add(1, Ordering::Relaxed);
            tx.send(i).unwrap();
        }));
        let (p2, w) = (p.clone(), whole.clone());
        let t = std::thread::spawn(move || {
            for i in rx {
                std::thread::sleep(Duration::from_millis(5));
                let at = i as usize * 10;
                p2.came(i, w[at..(at + 10).min(25)].to_vec());
                if i == 2 {
                    break;
                }
            }
        });
        assert!(!p.here(0, 1));
        assert_eq!(p.read(5, 10).unwrap(), &whole[5..15]);
        assert!(p.here(0, 20) && !p.here(15, 10));
        assert_eq!(p.read(18, 7).unwrap(), &whole[18..]);
        t.join().unwrap();
        assert_eq!(p.read(0, 25).unwrap(), whole);
        assert_eq!(asked.load(Ordering::Relaxed), 3);
        assert!(matches!(p.read(20, 6), Err(Trouble::Broken(_))));
        assert!((p.done() - 1.0).abs() < 1e-6);
    }

    /// One that can't be fetched says so to whoever waits, and one nobody wants any more lets them go.
    #[test]
    fn whoever_waits_hears_why_not() {
        let p = Arc::new(Parts::new(25, 10, Keeper::new(std::env::temp_dir()), |_| {}));
        let q = p.clone();
        let t = std::thread::spawn(move || q.read(0, 5));
        std::thread::sleep(Duration::from_millis(30));
        p.failed("It's gone.".into());
        assert_eq!(t.join().unwrap(), Err(Trouble::Gone("It's gone.".into())));
        p.again();
        let q = p.clone();
        let t = std::thread::spawn(move || q.read(0, 5));
        std::thread::sleep(Duration::from_millis(30));
        p.stop();
        assert_eq!(t.join().unwrap(), Err(Trouble::Stopped));
        // One that never comes isn't waited for for ever.
        let p = Parts::new(25, 10, Keeper::new(std::env::temp_dir()), |_| {});
        p.came(0, vec![1; 10]);
        let began = Instant::now();
        assert!(matches!(p.all(Duration::from_millis(150)), Err(Trouble::Gone(_))) && began.elapsed() < Duration::from_secs(5));
        // A part that isn't the size it was sent isn't it.
        let p = Parts::new(25, 10, Keeper::new(std::env::temp_dir()), |_| {});
        p.came(0, vec![1; 9]);
        assert!(matches!(p.read(0, 1), Err(Trouble::Gone(_))));
    }
}
