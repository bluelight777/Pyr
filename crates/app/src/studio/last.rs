//! What's still in somebody's hand when Pyr goes all at once: quit from its tray with the window away, or closed for the new one an update has opened. Nothing's drawn
//! any more then, so nobody who has it is asked. Whoever has something to write that isn't written yet leaves the way to here meanwhile.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use parking_lot::Mutex;

type Write = Box<dyn FnOnce() + Send>;

/// By its name: which one it is, and the way to write it.
static IN_HAND: Mutex<BTreeMap<String, (u64, Write)>> = Mutex::new(BTreeMap::new());
static NEXT: AtomicU64 = AtomicU64::new(1);

/// This is to be written yet: it takes the place of what was left under the same name. (Which one it is, for `written`.)
pub fn keep(name: &str, write: impl FnOnce() + Send + 'static) -> u64 {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    IN_HAND.lock().insert(name.to_string(), (n, Box::new(write)));
    n
}

/// There's nothing to write under that name any more, whatever was left.
pub fn done(name: &str) {
    IN_HAND.lock().remove(name);
}

/// That one's on the disk. (What's been left under its name since is still to be.)
pub fn written(name: &str, which: u64) {
    let mut all = IN_HAND.lock();
    if all.get(name).is_some_and(|w| w.0 == which) {
        all.remove(name);
    }
}

/// Writes all there is, once what's being written already is there (a moment's waited for that): what's in hand is newer, and goes last.
pub fn write_all() {
    super::disk::settle(Duration::from_millis(1_500));
    let all = std::mem::take(&mut *IN_HAND.lock());
    all.into_values().for_each(|(_, write)| write());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// What was left last under a name is what's written, what's done isn't written again, and what a thread is at is waited for.
    #[test]
    fn its_all_written_as_pyr_goes() {
        let said: Arc<Mutex<Vec<&str>>> = Arc::default();
        let says = |what: &'static str| {
            let said = said.clone();
            move || said.lock().push(what)
        };
        keep("test-a", says("a, before"));
        keep("test-a", says("a"));
        keep("test-b", says("b"));
        done("test-b");
        // (Typed on while the first of it was being written: that one's written, and the rest isn't yet.)
        let first = keep("test-c", says("c, the first of it"));
        let rest = keep("test-c", says("c"));
        written("test-c", first);
        let over = keep("test-d", says("d"));
        written("test-d", over);
        assert!(rest > first);
        let disk = super::super::disk::Disk::new();
        let slow = says("on the disk");
        disk.does(move || {
            std::thread::sleep(Duration::from_millis(120));
            slow();
        });
        write_all();
        let mut all = said.lock().clone();
        all.sort();
        assert_eq!(all, ["a", "c", "on the disk"]);
    }
}
