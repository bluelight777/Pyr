//! A thread that waits for the disk, so the window never does: while it draws, a call may be going on, and whoever's in it
//! would hear nobody for as long (0.16.28). What's given to it is done in order.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};

type Job = Box<dyn FnOnce() + Send>;

/// How much has been given to any of them and isn't done yet.
static AT_WORK: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// Waits till all that's been given to them is done, `most` at the longest: nothing else will be done after this.
pub fn settle(most: Duration) {
    let till = Instant::now() + most;
    let mut n = AT_WORK.0.lock();
    while *n > 0 && !AT_WORK.1.wait_until(&mut n, till).timed_out() {}
}

/// Something that isn't for one of them, and is to be waited for all the same: till what this gives is let go of.
pub fn at_work() -> Done {
    *AT_WORK.0.lock() += 1;
    Done
}

/// One of them's done, however it ended.
pub struct Done;

impl Drop for Done {
    fn drop(&mut self) {
        *AT_WORK.0.lock() -= 1;
        AT_WORK.1.notify_all();
    }
}

#[derive(Clone)]
pub struct Disk(mpsc::Sender<Job>);

impl Disk {
    pub fn new() -> Disk {
        let (to, from) = mpsc::channel::<Job>();
        let made = std::thread::Builder::new().name("pyr-studio-disk".into()).spawn(move || {
            while let Ok(job) = from.recv() {
                job();
            }
        });
        if let Err(e) = made {
            tracing::warn!("the Studio has no thread for the disk: {e}");
        }
        Disk(to)
    }

    pub fn does(&self, job: impl FnOnce() + Send + 'static) {
        let done = at_work();
        let job = move || {
            let _done = done;
            job();
        };
        // (No thread to do it: here, then, rather than not at all.)
        if let Err(mpsc::SendError(job)) = self.0.send(Box::new(job)) {
            job();
        }
    }
}
