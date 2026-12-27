//! Tries what people draw on my screen (`video::ink_overlay`, Windows, 0.16.22) with no call: a
//! small window of its own is shared the way a share is (`capture::start_screen`, the green frame
//! and the drawings with it), and lines come onto its board as someone watching would send them;
//! another window is brought over part of it, and it's moved; the lines go by themselves. What's
//! on the screen and what the share captured are written as pictures, with a report.
//!
//!   ink_overlay.exe <folder>      (about 12 seconds; its window is 1000x600, at 100,100)
//!
//! The drawings are kept out of captures, so out of the pictures too: `PYR_DEV_INK_CAPTURED=1`
//! leaves them in (the report then says the share caught them, as it should).

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
}

#[cfg(windows)]
fn main() {
    win::run(&std::env::args().nth(1).unwrap_or_else(|| ".".into()));
}

#[cfg(windows)]
mod win {
    use std::io::Write;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use pyr_engine::ink::{self, Ink};
    use pyr_engine::video::border::{Target, shown_rect};
    use pyr_engine::video::ink_overlay::InkOverlay;
    use pyr_engine::video::{FrameSlot, capture};
    use pyr_proto::draw::{DrawPart, Look};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::w;

    unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe {
            match m {
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let dc = BeginPaint(h, &mut ps);
                    let mut r = RECT::default();
                    let _ = GetClientRect(h, &mut r);
                    let bands = 24;
                    for i in 0..bands {
                        let b = CreateSolidBrush(COLORREF((40 + i as u32 * 6) | ((70 + i as u32 * 3) << 8) | (90 << 16)));
                        FillRect(dc, &RECT { left: r.right * i / bands, top: 0, right: r.right * (i + 1) / bands, bottom: r.bottom }, b);
                        let _ = DeleteObject(b.into());
                    }
                    let mut t: Vec<u16> = "Pyr's drawing test: it closes by itself in a few seconds".encode_utf16().collect();
                    SetBkMode(dc, TRANSPARENT);
                    SetTextColor(dc, COLORREF(0x00FF_FFFF));
                    DrawTextW(dc, &mut t, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                    let _ = EndPaint(h, &ps);
                    LRESULT(0)
                }
                _ => DefWindowProcW(h, m, wp, lp),
            }
        }
    }

    fn ppm(path: &std::path::Path, w: usize, h: usize, bgra: &[u8]) {
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        for p in bgra.chunks_exact(4).take(w * h) {
            out.extend_from_slice(&[p[2], p[1], p[0]]);
        }
        std::fs::write(path, out).unwrap();
    }

    /// The screen's part `r` (as it's shown: the green frame too).
    fn snap(r: RECT) -> (usize, usize, Vec<u8>) {
        let (w, h) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
        let mut px = vec![0u8; (w * h * 4) as usize];
        unsafe {
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(mem, bmp.into());
            let _ = BitBlt(mem, 0, 0, w, h, Some(screen), r.left, r.top, SRCCOPY | CAPTUREBLT);
            let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            GetDIBits(mem, bmp, 0, h as u32, Some(px.as_mut_ptr().cast()), &mut bi, DIB_RGB_COLORS);
            SelectObject(mem, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
        }
        (w as usize, h as usize, px)
    }

    /// How many pixels are one of the pens' colours, near enough.
    fn inked(bgra: &[u8]) -> usize {
        bgra.chunks_exact(4)
            .filter(|p| ink::COLORS.iter().any(|(c, _)| (0..3).all(|i| (p[2 - i] as i32 - c[i] as i32).abs() < 14)))
            .count()
    }

    /// The windows showing, top first, by class.
    fn order() -> String {
        let mut out = Vec::new();
        unsafe {
            let mut h = GetTopWindow(None).ok();
            while let Some(w) = h {
                if IsWindowVisible(w).as_bool() {
                    let mut name = [0u16; 64];
                    let n = GetClassNameW(w, &mut name) as usize;
                    out.push(String::from_utf16_lossy(&name[..n]));
                }
                h = GetWindow(w, GW_HWNDNEXT).ok();
            }
        }
        out.into_iter().filter(|c| c.starts_with("Pyr")).collect::<Vec<_>>().join(" > ")
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetProcessDpiAwarenessContext(value: isize) -> i32;
    }

    pub fn run(folder: &str) {
        // (As Pyr's window makes Pyr: every place on the screen in its real pixels. Without it,
        // Windows would stretch this program's windows on a scaled display, the drawings' too.)
        unsafe { SetProcessDpiAwarenessContext(-4) };
        let folder = std::path::PathBuf::from(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut report = std::fs::File::create(folder.join("report.txt")).unwrap();
        let hinst = unsafe { GetModuleHandleW(None).unwrap() };
        let make = |title, x, y, w, h, style| unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("PyrInkTest"), title, style, x, y, w, h, None, None, Some(hinst.into()), None).unwrap()
        };
        let hwnd = unsafe {
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hinst.into(), lpszClassName: w!("PyrInkTest"), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
            RegisterClassW(&wc);
            make(w!("Pyr: drawing on a shared window (a test)"), 100, 100, 1000, 600, WS_OVERLAPPEDWINDOW | WS_VISIBLE)
        };
        let cover = make(w!("Over it"), 760, 380, 420, 260, WS_OVERLAPPEDWINDOW);
        let ink = Arc::new(Ink::default());
        // Shared as a share is: Windows' capture, the green frame, the drawings over it.
        let slot = Arc::new(FrameSlot::default());
        slot.show_ink(ink.clone(), 1);
        let shared = capture::start_screen(&format!("win:{}", hwnd.0 as usize), 30, slot.clone());
        let alone = match &shared {
            Ok(_) => None,
            Err(e) => {
                let _ = writeln!(report, "no capture here ({e}): the drawings alone");
                Some(InkOverlay::show(Target::Window(hwnd.0 as isize), ink.clone(), 1))
            }
        };
        let part = |line: u16, color: u8, width: u8, done: bool, pts: Vec<(f32, f32)>| DrawPart { line, color, width, done, points: pts, ..Default::default() };
        let wave = |i: i32| (0.15 + i as f32 * 0.0035, 0.72 + (i as f32 * 0.09).sin() * 0.1);
        let ring = |i: i32| { let a = i as f32 * 0.063; (0.5 + a.cos() * 0.12, 0.45 + a.sin() * 0.16) };
        let t0 = Instant::now();
        let (mut i, mut step) = (0, 0);
        let mut caught = None;
        while t0.elapsed() < Duration::from_secs(12) {
            let t = t0.elapsed().as_secs_f32();
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            // Three people drawing, a few points every 15 ms.
            if i <= 200 && t > 1.0 {
                let now = Instant::now();
                ink.add(1, 7, &part(1, 0, 1, i == 200, vec![wave(i)]), now);
                if i <= 100 {
                    ink.add(1, 8, &part(1, 1, 2, i == 100, vec![ring(i)]), now);
                }
                ink.add(1, 9, &part(1, 3, 0, i == 200, vec![(0.2 + i as f32 * 0.003, 0.2 + (i as f32 * 0.4).sin() * 0.03)]), now);
                i += 1;
            }
            // Someone pulls an arrow into shape, and types (0.17.3).
            if t > 1.0 && t < 2.4 {
                let (now, k) = (Instant::now(), (t - 1.0) / 1.4);
                let look = |rgb, size| Some(Look { rgb, size });
                let arrow = ink::Shape::Arrow.points((0.88, 0.85), (0.88 - 0.2 * k, 0.85 - 0.35 * k), 1.7, 0.012, false);
                ink.add(1, 10, &DrawPart { look: look([255, 122, 26], 140), anew: true, ..part(5, 0, 1, false, arrow) }, now);
                let said = "Look here, Größe здесь";
                let said: String = said.chars().take(1 + (k * 22.0) as usize).collect();
                ink.add(1, 11, &DrawPart { look: look([16, 16, 20], 150), text: Some(said), anew: true, ..part(6, 0, 1, false, vec![(0.06, 0.05)]) }, now);
            }
            // (The newest picture of the share, as a viewer gets it.)
            if let Some(f) = slot.take_wait(Duration::from_millis(1)) {
                caught = Some(f);
            }
            let here = shown_rect(Target::Window(hwnd.0 as isize)).unwrap_or_default();
            let around = RECT { left: here.left - 20, top: here.top - 20, right: here.right + 110, bottom: here.bottom + 60 };
            let mut picture = |name: &str| {
                let (w, h, px) = snap(around);
                ppm(&folder.join(format!("{name}.ppm")), w, h, &px);
                let mut line = format!("{name}: on the screen {} pixels of ink; order: {}", inked(&px), order());
                if let Some(f) = &caught {
                    let (rw, rh) = (here.right - here.left, here.bottom - here.top);
                    line += &format!("; the share {}x{} (the window {rw}x{rh}), {} pixels of ink in it", f.width, f.height, inked(&f.data));
                    ppm(&folder.join(format!("{name}_shared.ppm")), f.width as usize, f.height as usize, &f.data);
                }
                let _ = writeln!(report, "{line}");
            };
            match step {
                0 if t > 2.6 => { picture("1_drawing"); step = 1; }
                1 if t > 3.0 => {
                    unsafe { let _ = SetWindowPos(cover, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); }
                    step = 2;
                }
                2 if t > 5.0 => { picture("2_covered"); step = 3; }
                3 if t > 5.4 => {
                    unsafe { let _ = SetWindowPos(hwnd, None, 180, 140, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
                    step = 4;
                }
                4 if t > 6.2 => { picture("3_moved"); step = 5; }
                5 if t > 11.4 => { picture("4_gone"); step = 6; }
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        drop((shared, alone));
        unsafe {
            let _ = DestroyWindow(cover);
            let _ = DestroyWindow(hwnd);
        }
        println!("done: {}", folder.display());
    }
}
