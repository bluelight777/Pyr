//! A thread that waits for the disk, so the window never does: while it draws, a call may be going on, and whoever's in it
//! would hear nobody for as long (0.16.28). What's given to it is done in order.

use std::sync::mpsc;

type Job = Box<dyn FnOnce() + Send>;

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
        // (No thread to do it: here, then, rather than not at all.)
        if let Err(mpsc::SendError(job)) = self.0.send(Box::new(job)) {
            job();
        }
    }
}
