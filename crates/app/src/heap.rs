//! (Development builds only, 0.16.24) What Pyr's own code has of the memory: every so often the log says
//! how much is in use, and in pieces of what size. The rest of what Task Manager shows is Windows', the
//! graphics driver's, or was in use and hasn't gone back.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};

struct Counted;

/// Bytes in use, and pieces, by size: up to 256 bytes, 4 KB, 64 KB, 1 MB, and bigger.
static IN_USE: [(AtomicI64, AtomicI64); 5] = [const { (AtomicI64::new(0), AtomicI64::new(0)) }; 5];

fn count(size: usize, by: i64) {
    let c = &IN_USE[[256, 4 << 10, 64 << 10, 1 << 20].iter().position(|m| size <= *m).unwrap_or(4)];
    c.0.fetch_add(size as i64 * by, Relaxed);
    c.1.fetch_add(by, Relaxed);
}

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count(l.size(), 1);
        unsafe { System.alloc(l) }
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        count(l.size(), 1);
        unsafe { System.alloc_zeroed(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        count(l.size(), -1);
        unsafe { System.dealloc(p, l) }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, to: usize) -> *mut u8 {
        count(l.size(), -1);
        count(to, 1);
        unsafe { System.realloc(p, l, to) }
    }
}

#[global_allocator]
static PYRS: Counted = Counted;

/// Says it in the log every ten seconds.
pub fn say() {
    let _ = std::thread::Builder::new().name("pyr-heap".into()).spawn(|| {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(10));
            let all: Vec<(f64, i64)> = IN_USE.iter().map(|c| (c.0.load(Relaxed) as f64 / 1048576.0, c.1.load(Relaxed))).collect();
            let each: Vec<String> = ["256 B", "4 KB", "64 KB", "1 MB", "more"].iter().zip(&all).map(|(n, (mb, k))| format!("to {n} {mb:.1} MB in {k}")).collect();
            tracing::info!("heap: {:.1} MB in use ({})", all.iter().map(|a| a.0).sum::<f64>(), each.join(", "));
        }
    });
}
