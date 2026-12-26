//! What's still in somebody's hand when Pyr goes all at once: quit from its tray with the window away, or closed for the new one an update has opened. Nothing's drawn
//! any more then, so nobody who has it is asked. Whoever has something to write that isn't written yet leaves the way to here meanwhile.

use std::collections::BTreeMap;
use std::time::Duration;

use parking_lot::Mutex;

type Write = Box<dyn FnOnce() + Send>;

static IN_HAND: Mutex<BTreeMap<String, Write>> = Mutex::new(BTreeMap::new());

/// This is to be written yet: it takes the place of what was left under the same name.
pub fn keep(name: &str, write: impl FnOnce() + Send + 'static) {
    IN_HAND.lock().insert(name.to_string(), Box::new(write));
}

/// It's been written, or handed to the thread for the disk.
pub fn done(name: &str) {
    IN_HAND.lock().remove(name);
}

/// Writes all there is, and waits a moment for what's being written already.
pub fn write_all() {
    let all = std::mem::take(&mut *IN_HAND.lock());
    all.into_values().for_each(|write| write());
    super::disk::settle(Duration::from_millis(1_500));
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
        let disk = super::super::disk::Disk::new();
        let slow = says("on the disk");
        disk.does(move || {
            std::thread::sleep(Duration::from_millis(120));
            slow();
        });
        write_all();
        let mut all = said.lock().clone();
        all.sort();
        assert_eq!(all, ["a", "on the disk"]);
    }
}
