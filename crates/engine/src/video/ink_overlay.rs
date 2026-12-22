//! Windows: what people draw on my screen share, on my screen itself (0.16.22, Blue: "Allow people
//! to draw on someone's screen in Pyr").
//!
//! A see-through window over what's shared (a whole screen, or just above the shared window),
//! that clicks and keys pass straight through, kept out of the capture: everyone watching draws
//! the lines over the picture themselves, and in it too they'd see them twice, a moment late. It's
//! as big as what's drawn, and gone while nothing is. (The share's green frame, `border`, is made
//! the same way.)

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use pyr_proto::control::SessionId;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
    HGDIOBJ, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use super::border::{Target, target_rect};
use crate::ink::{self, Ink, Stroke};

const CLASS: windows::core::PCWSTR = w!("PyrInkOverlay");

/// The drawings on my screen; dropping it takes them off.
pub struct InkOverlay {
    ink: Arc<Ink>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl InkOverlay {
    /// `share`: whose board is shown (my own session's).
    pub fn show(target: Target, ink: Arc<Ink>, share: SessionId) -> InkOverlay {
        let stop = Arc::new(AtomicBool::new(false));
        let (i, s) = (ink.clone(), stop.clone());
        let thread = std::thread::Builder::new()
            .name("pyr-ink".into())
            .spawn(move || {
                if let Err(e) = unsafe { run(target, &i, share, &s) } {
                    tracing::warn!("what people draw can't show on the screen: {e}");
                }
            })
            .ok();
        InkOverlay { ink, stop, thread }
    }
}

impl Drop for InkOverlay {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.ink.ring();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCHITTEST => LRESULT(-1), // HTTRANSPARENT
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

/// A picture in memory Windows puts on the window: 32 bits a pixel, its alpha per pixel.
struct Layer {
    dc: HDC,
    bmp: HBITMAP,
    first: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}

impl Layer {
    unsafe fn new() -> Layer {
        let dc = unsafe { CreateCompatibleDC(None) };
        Layer { dc, bmp: HBITMAP::default(), first: HGDIOBJ::default(), bits: std::ptr::null_mut(), w: 0, h: 0 }
    }

    /// Big enough for `w` by `h` pixels (made anew, a little bigger, when it isn't).
    unsafe fn fit(&mut self, w: i32, h: i32) -> windows::core::Result<()> {
        if w <= self.w && h <= self.h {
            return Ok(());
        }
        let (nw, nh) = ((w.max(self.w) + 255) / 256 * 256, (h.max(self.h) + 255) / 256 * 256);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: nw,
                // (Its top row first.)
                biHeight: -nh,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: a bitmap of our own; `bits` points at its pixels until it's deleted (below, or
        // when this is dropped), and nothing else has them.
        unsafe {
            let bmp = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let old = SelectObject(self.dc, bmp.into());
            if self.first.is_invalid() {
                self.first = old;
            }
            if !self.bmp.is_invalid() {
                let _ = DeleteObject(self.bmp.into());
            }
            self.bmp = bmp;
        }
        self.bits = bits.cast();
        (self.w, self.h) = (nw, nh);
        Ok(())
    }

    /// Puts `px` (`w` by `h`, BGRA, premultiplied) in its top left corner.
    unsafe fn put(&mut self, px: &[u8], w: i32, h: i32) {
        let row = w as usize * 4;
        for (y, line) in px.chunks_exact(row).take(h as usize).enumerate() {
            // SAFETY: inside the bitmap (`fit` made it at least this big), rows of `self.w` pixels.
            unsafe { std::ptr::copy_nonoverlapping(line.as_ptr(), self.bits.add(y * self.w as usize * 4), row) };
        }
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        // SAFETY: our own device context and bitmap; the bitmap out of the context first.
        unsafe {
            if !self.first.is_invalid() {
                SelectObject(self.dc, self.first);
            }
            if !self.bmp.is_invalid() {
                let _ = DeleteObject(self.bmp.into());
            }
            let _ = DeleteDC(self.dc);
        }
    }
}

/// The lines everyone's done with, painted once (kept while they don't change): a busy screen
/// then only paints the line being drawn.
#[derive(Default)]
struct Settled {
    key: u64,
    px: Vec<u8>,
    /// Its box on the target, in pixels.
    at: (i32, i32, i32, i32),
}

/// `b` in whole pixels, kept on the target (`w` by `h`): left, top, right, bottom.
fn whole(b: (f32, f32, f32, f32), w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (l, t) = ((b.0.floor() as i32).clamp(0, w), (b.1.floor() as i32).clamp(0, h));
    (l, t, (b.2.ceil() as i32).clamp(l, w), (b.3.ceil() as i32).clamp(t, h))
}

fn hash(x: &impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

unsafe fn run(target: Target, ink: &Ink, share: SessionId, stop: &AtomicBool) -> windows::core::Result<()> {
    let hwnd = unsafe {
        let hinst = GetModuleHandleW(None)?;
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst.into(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&wc); // fails harmlessly if already registered
        let mut ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        if matches!(target, Target::Monitor(_)) {
            ex |= WS_EX_TOPMOST;
        }
        CreateWindowExW(ex, CLASS, w!("Drawings on your screen"), WS_POPUP, 0, 0, 1, 1, None, None, Some(hinst.into()), None)?
    };
    // (Windows before 10 2004 can't keep it out: there it's in the picture too, under the lines
    // everyone draws over it, in the same place.)
    // (Development: PYR_DEV_INK_CAPTURED=1 leaves it in captures, for pictures of it.)
    if std::env::var_os("PYR_DEV_INK_CAPTURED").is_none() {
        if let Err(e) = unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) } {
            tracing::info!("the drawings on the screen can't be kept out of the capture: {e}");
        }
    }
    let mut layer = unsafe { Layer::new() };
    let mut settled = Settled::default();
    let (mut buf, mut shown, mut last) = (Vec::new(), false, 0u64);
    let mut lifted: Option<Instant> = None;
    let hide = |shown: &mut bool| {
        if std::mem::take(shown) {
            // SAFETY: our own window.
            unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
        }
    };
    while !stop.load(Ordering::Relaxed) {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let seen = ink.changes();
        let Some(r) = target_rect(target) else {
            // (Minimized, or on its way: nothing to draw on.)
            hide(&mut shown);
            last = 0;
            ink.wait(seen, Duration::from_millis(250));
            continue;
        };
        let (tw, th) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
        let (mut done, mut live): (Vec<Stroke>, Vec<Stroke>) = (Vec::new(), Vec::new());
        let (mut done_key, mut live_key) = (Vec::new(), Vec::new());
        let mut fading = false;
        let any = ink.board.lock().each(share, Instant::now(), |l, k| {
            let s = ink::stroke(l, k, tw as f32, th as f32);
            let id = (l.from, l.id, l.points.len(), l.done, k.to_bits());
            if l.done && k == 1.0 {
                done.push(s);
                done_key.push(id);
            } else {
                fading |= k < 1.0;
                live.push(s);
                live_key.push(id);
            }
        });
        if !any {
            hide(&mut shown);
            last = 0;
            ink.wait(seen, Duration::from_secs(1));
            continue;
        }
        let place = (r.left, r.top, r.right, r.bottom);
        let done_key = hash(&(place, done_key));
        let key = hash(&(done_key, live_key));
        if key != last {
            // (The settled lines painted once, over their own box.)
            if settled.key != done_key {
                settled.key = done_key;
                settled.at = ink::bounds(&done).map(|b| whole(b, tw, th)).unwrap_or((0, 0, 0, 0));
                let (l, t, rr, b) = settled.at;
                ink::paint(&done, l as f32, t as f32, (rr - l) as usize, (b - t) as usize, &mut settled.px);
            }
            // The box of everything, and in it the settled lines, then the ones on the move.
            let mut b = settled.at;
            if let Some(lb) = ink::bounds(&live).map(|x| whole(x, tw, th)) {
                b = if b.2 > b.0 && b.3 > b.1 { (b.0.min(lb.0), b.1.min(lb.1), b.2.max(lb.2), b.3.max(lb.3)) } else { lb };
            }
            let (w, h) = (b.2 - b.0, b.3 - b.1);
            if w > 0 && h > 0 {
                buf.clear();
                buf.resize(w as usize * h as usize * 4, 0u8);
                let (sx, sy, sr, sb) = settled.at;
                let sw = (sr - sx) as usize * 4;
                for y in 0..(sb - sy).max(0) as usize {
                    let from = &settled.px[y * sw..][..sw];
                    let at = ((sy - b.1) as usize + y) * w as usize * 4 + (sx - b.0) as usize * 4;
                    buf[at..at + sw].copy_from_slice(from);
                }
                ink::paint_over(&live, b.0 as f32, b.1 as f32, w as usize, h as usize, &mut buf);
                // SAFETY: our own window, context and bitmap, the bitmap at least `w` by `h`.
                unsafe {
                    layer.fit(w, h)?;
                    layer.put(&buf, w, h);
                    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                    let (at, size, from) = (POINT { x: r.left + b.0, y: r.top + b.1 }, SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
                    UpdateLayeredWindow(hwnd, None, Some(&at), Some(&size), Some(layer.dc), Some(&from), COLORREF(0), Some(&blend), ULW_ALPHA)?;
                }
            }
            last = key;
        }
        // On top of the screen, or just above the shared window (not over the windows that
        // cover it), as it's shown and now and then after.
        if !shown || lifted.is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
            // SAFETY: our own window, and one the share was started on.
            unsafe {
                if !shown {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    shown = true;
                }
                lift(hwnd, target);
            }
            lifted = Some(Instant::now());
        }
        // (Going: a smooth thinning. Else: as soon as something's drawn, and ten times a second
        // to follow the window about.)
        ink.wait(seen, Duration::from_millis(if fading { 16 } else { 100 }));
    }
    drop(layer);
    // SAFETY: our own window, on its own thread.
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    Ok(())
}

/// Puts the drawings' window over the target: on top of everything on a shared screen, or just
/// above a shared window (its green frame under them or over them, whichever it is).
unsafe fn lift(hwnd: HWND, target: Target) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: as the caller says.
    unsafe {
        match target {
            Target::Monitor(_) => {
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            }
            Target::Window(t) => {
                let mut above = GetWindow(HWND(t as *mut _), GW_HWNDPREV).ok();
                while let Some(h) = above {
                    if h == hwnd {
                        return;
                    }
                    if !pyrs_own(h) {
                        break;
                    }
                    above = GetWindow(h, GW_HWNDPREV).ok();
                }
                let _ = SetWindowPos(hwnd, Some(above.unwrap_or(HWND_TOP)), 0, 0, 0, 0, flags);
            }
        }
    }
}

/// One of Pyr's own windows over a share (its green frame).
unsafe fn pyrs_own(h: HWND) -> bool {
    let mut name = [0u16; 32];
    // SAFETY: any window; one that's gone has no name.
    let n = unsafe { GetClassNameW(h, &mut name) } as usize;
    let name = String::from_utf16_lossy(&name[..n.min(32)]);
    name == "PyrShareBorder" || name == "PyrInkOverlay"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_is_in_whole_pixels_and_on_the_target() {
        assert_eq!(whole((10.2, 20.9, 30.1, 40.0), 100, 100), (10, 20, 31, 40));
        assert_eq!(whole((-5.0, -5.0, 500.0, 50.0), 100, 100), (0, 0, 100, 50));
        assert_eq!(whole((200.0, 200.0, 300.0, 300.0), 100, 100), (100, 100, 100, 100), "off the target: nothing");
    }
}
