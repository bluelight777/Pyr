//! What a window costs the processor while nobody can see it (0.16.24, see vendor/eframe/PYR.md): one
//! that, like Pyr's, wants to be looked at four times a second, on the screen, minimized and hidden in
//! turn, a few seconds each: how much of a core its thread took, how often it was run, and how soon it was
//! run when another thread had something to say. For a desktop nobody's looking at (it shows a window).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;

#[derive(Default)]
struct Seen {
    runs: AtomicU64,
    /// Something to say, since when, and how long it took the window to hear.
    said: Mutex<Option<Instant>>,
    heard: Mutex<Vec<Duration>>,
}

struct App(Arc<Seen>);

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.0.runs.fetch_add(1, Ordering::Relaxed);
        if let Some(t) = self.0.said.lock().unwrap().take() {
            self.0.heard.lock().unwrap().push(t.elapsed());
        }
        egui::CentralPanel::default().show(ctx, |ui| ui.label("A window nobody sees"));
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

#[cfg(windows)]
fn main() {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::{FILETIME, HWND};
    use windows::Win32::System::Threading::{GetCurrentThreadId, GetThreadTimes, OpenThread, THREAD_QUERY_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, ShowWindow};
    let seen = Arc::new(Seen::default());
    let s = seen.clone();
    let main_thread = unsafe { GetCurrentThreadId() };
    let run = move |cc: &eframe::CreationContext<'_>| -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
        let RawWindowHandle::Win32(h) = cc.window_handle()?.as_raw() else { return Err("not Windows".into()) };
        let (hwnd, ctx, s2) = (h.hwnd.get(), cc.egui_ctx.clone(), s.clone());
        std::thread::spawn(move || {
            let hwnd = HWND(hwnd as *mut _);
            let thread = unsafe { OpenThread(THREAD_QUERY_INFORMATION, false, main_thread) }.unwrap();
            let cpu = || {
                let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
                unsafe { GetThreadTimes(thread, &mut a, &mut b, &mut k, &mut u) }.unwrap();
                let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7;
                t(k) + t(u)
            };
            std::thread::sleep(Duration::from_secs(2));
            for (what, how) in [("on the screen", None), ("minimized", Some((SW_MINIMIZE, SW_RESTORE))), ("hidden (in the tray)", Some((SW_HIDE, SW_SHOW)))] {
                if let Some((go, _)) = how {
                    let _ = unsafe { ShowWindow(hwnd, go) };
                }
                std::thread::sleep(Duration::from_millis(700));
                s2.heard.lock().unwrap().clear();
                let (c, r, t) = (cpu(), s2.runs.load(Ordering::Relaxed), Instant::now());
                // (A message now and then.)
                for _ in 0..8 {
                    std::thread::sleep(Duration::from_millis(500));
                    *s2.said.lock().unwrap() = Some(Instant::now());
                    ctx.request_repaint();
                }
                let secs = t.elapsed().as_secs_f64();
                let (used, runs) = ((cpu() - c) / secs * 100.0, (s2.runs.load(Ordering::Relaxed) - r) as f64 / secs);
                std::thread::sleep(Duration::from_millis(400));
                let mut heard = s2.heard.lock().unwrap().clone();
                heard.sort();
                let late = match heard.as_slice() {
                    [] => "never".to_string(),
                    h => format!("in {} ms, at the most {} ({} of 8)", h[h.len() / 2].as_millis(), h[h.len() - 1].as_millis(), h.len()),
                };
                println!("{what:<22} {used:>5.1}% of a core, run {runs:.1} times a second; heard what's said {late}");
                if let Some((_, back)) = how {
                    let _ = unsafe { ShowWindow(hwnd, back) };
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
            std::process::exit(0);
        });
        Ok(Box::new(App(s)))
    };
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 600.0]), renderer: eframe::Renderer::Wgpu, ..Default::default() };
    eframe::run_native("unseen", options, Box::new(run)).unwrap();
}

#[cfg(not(windows))]
fn main() {
    let _ = App(Default::default());
    println!("Windows only.");
}
