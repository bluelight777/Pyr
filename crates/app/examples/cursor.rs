//! Whether Windows takes the app's own mouse pointer (0.16.28, see vendor/eframe/PYR.md), without the
//! mouse: a window that says the pointer's over it, and what the system says its pointer is then: a
//! picture, its size and where it clicks. Then with the pictures taken away again: the system's own.
//! (It shows a small window, off the screen and without the focus.)

#[cfg(windows)]
mod windows_only {
    use std::time::Duration;

    use eframe::cursors::{self, Pointer};
    use eframe::egui::{self, CursorIcon};
    use windows::Win32::Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW};
    use windows::Win32::UI::WindowsAndMessaging::{GetCursor, GetIconInfo, HCURSOR, HICON, ICONINFO, IDC_ARROW, IDC_HAND, LoadCursorW};

    /// The picture's size and where it clicks.
    fn now() -> (HCURSOR, i32, i32, u32, u32) {
        unsafe {
            let c = GetCursor();
            let mut i = ICONINFO::default();
            GetIconInfo(HICON(c.0), &mut i).expect("a pointer");
            let mut b = BITMAP::default();
            let of = if i.hbmColor.is_invalid() { i.hbmMask } else { i.hbmColor };
            GetObjectW(of.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _));
            let _ = DeleteObject(i.hbmColor.into());
            let _ = DeleteObject(i.hbmMask.into());
            (c, b.bmWidth, b.bmHeight, i.xHotspot, i.yHotspot)
        }
    }

    #[derive(Default)]
    pub struct App {
        frame: u32,
    }

    impl eframe::App for App {
        fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
            raw.events.push(egui::Event::PointerMoved(egui::pos2(150.0, 60.0)));
        }

        fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
            // (The pointer is away from the words, which have one of their own.)
            // (Each frame looks at what the one before it left.)
            let dot = |icons, side: u16, at| Pointer { icons, rgba: [255, 90, 40, 255].repeat(side as usize * side as usize), size: [side, side], at };
            let plain = |id| unsafe { LoadCursorW(None, id) }.unwrap();
            match self.frame {
                3 => cursors::set(vec![dot(&[CursorIcon::Default], 40, [3, 5]), dot(&[CursorIcon::PointingHand], 28, [9, 1])]),
                6 => {
                    let (_, w, h, x, y) = now();
                    assert_eq!((w, h, x, y), (40, 40, 3, 5), "the normal one");
                    println!("normal: the app's, {w}x{h}, clicks at {x},{y}");
                }
                9 => {
                    let (_, w, h, x, y) = now();
                    assert_eq!((w, h, x, y), (28, 28, 9, 1), "over what's clicked");
                    println!("pointing: the app's, {w}x{h}, clicks at {x},{y}");
                    cursors::set(Vec::new());
                }
                12 => {
                    assert_eq!(now().0, plain(IDC_HAND), "taken away with the pointer where it was");
                    println!("taken away: the system's hand");
                    cursors::set(vec![dot(&[CursorIcon::Default], 32, [0, 0])]);
                }
                15 => {
                    assert_eq!(now().1, 32);
                    cursors::set(Vec::new());
                }
                18 => {
                    assert_eq!(now().0, plain(IDC_ARROW));
                    println!("taken away: the system's arrow");
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
            ctx.set_cursor_icon(if (6..12).contains(&self.frame) { CursorIcon::PointingHand } else { CursorIcon::Default });
            self.frame += 1;
            egui::CentralPanel::default().show(ctx, |ui| ui.label("A pointer of its own"));
            ctx.request_repaint_after(Duration::from_millis(20));
        }
    }
}

fn main() {
    #[cfg(windows)]
    {
        use eframe::egui;
        let viewport = egui::ViewportBuilder::default().with_inner_size([200.0, 80.0]).with_position([-1200.0, -600.0]).with_active(false).with_taskbar(false);
        let options = eframe::NativeOptions { viewport, ..Default::default() };
        eframe::run_native("Pyr's pointer", options, Box::new(|_| Ok(Box::new(windows_only::App::default())))).unwrap();
    }
}
