//! The graphics card taken away from under a window, again and again (0.16.24, see vendor/eframe/PYR.md):
//! the window has to be the same window afterwards, showing the same picture to the pixel (its letters, a
//! picture, a part put on another, a video's frame), and the program the same program. Each time's a
//! real one with DirectX 12 (Windows' own "device removed", for this program alone); wgpu's word for it
//! elsewhere. For a desktop nobody's looking at (it shows a window).
//!
//!   card_lost [how often]        exits 0 when it's as it was every time

#[path = "../src/graphics.rs"]
#[allow(dead_code)]
mod graphics;
/// Pyr's icons, which are kept on a picture on the card too. (0.16.25's all went with it, and none came back till
/// Pyr was opened again.)
#[path = "../src/icons.rs"]
#[allow(dead_code)]
mod icons;
#[path = "../src/icon_art.rs"]
#[allow(dead_code)]
mod icon_art;
/// The colors they ask for.
#[allow(non_snake_case)]
mod theme {
    use eframe::egui::Color32;
    pub fn LIVE() -> Color32 {
        Color32::from_rgb(0xe5, 0x48, 0x4d)
    }
    pub fn EMBER() -> Color32 {
        Color32::from_rgb(0xff, 0x7a, 0x3d)
    }
    pub fn ONLINE() -> Color32 {
        Color32::from_rgb(0x5f, 0xb9, 0x66)
    }
}

use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{self, Color32, ColorImage, Rect, Sense, TextureHandle, TextureOptions, pos2, vec2};
use eframe::{egui_wgpu, wgpu};

/// A video's frame, as its decoder would make it.
struct Frame {
    y: Vec<u8>,
    u: Vec<u8>,
    v: Vec<u8>,
}

const VIDEO: [u32; 2] = [320, 180];

impl Frame {
    fn new() -> Frame {
        let [w, h] = VIDEO.map(|n| n as usize);
        let plane = |w: usize, h: usize, k: usize| (0..w * h).map(|i| (40 + (i % w * k + i / w * 3) % 170) as u8).collect::<Vec<u8>>();
        Frame { y: plane(w, h, 1), u: plane(w / 2, h / 2, 2), v: plane(w / 2, h / 2, 5) }
    }
}

impl eframe::video::Frame for Frame {
    fn picture(&self) -> eframe::video::Picture<'_> {
        eframe::video::Picture::Planes(eframe::video::Planes { size: VIDEO, y: &self.y, u: &self.u, v: &self.v, colors: Default::default() })
    }

    fn rgba(&self) -> Vec<u8> {
        vec![0; (VIDEO[0] * VIDEO[1] * 4) as usize]
    }
}

#[derive(Default)]
struct App {
    /// Its pictures, made when they're not there: a whole one, and one with a part put on it after.
    pictures: Option<(TextureHandle, TextureHandle, eframe::video::Texture)>,
    fonts: usize,
    frames: usize,
    /// Each time's picture of the window: the first is from before anything happened.
    shots: Vec<Arc<ColorImage>>,
    asked: bool,
    gone: usize,
    back: usize,
    since: Option<Instant>,
    slowest: f32,
    times: usize,
}

impl App {
    fn letters(&mut self, ctx: &egui::Context) {
        // (As Pyr's theme does: other fonts than it has, or egui keeps those.)
        let mut fonts = egui::FontDefinitions::default();
        self.fonts += 1;
        fonts.families.insert(egui::FontFamily::Name(format!("made-{}", self.fonts).into()), vec!["Hack".into()]);
        ctx.set_fonts(fonts);
    }
}

impl eframe::App for App {
    fn card_gone(&mut self, why: &str) {
        self.gone += 1;
        self.since = Some(Instant::now());
        if self.gone == 1 {
            println!("gone: {why}");
        }
    }

    fn card_back(&mut self, ctx: &egui::Context, _: &egui_wgpu::RenderState) {
        self.back += 1;
        self.slowest = self.slowest.max(self.since.take().map_or(0.0, |t| t.elapsed().as_secs_f32()));
        self.pictures = None;
        self.letters(ctx);
        icons::forget(ctx);
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.fonts == 0 {
            self.letters(ctx);
        }
        self.frames += 1;
        let (a, b, v) = self.pictures.get_or_insert_with(|| {
            let wave = |w: usize, h: usize, k: usize| ColorImage::new([w, h], (0..w * h).map(|i| Color32::from_rgb((i % w * k) as u8, (i / w * 3) as u8, (i * k / 7) as u8)).collect());
            let a = ctx.load_texture("a", wave(300, 200, 2), TextureOptions::LINEAR);
            let mut b = ctx.load_texture("b", wave(256, 128, 5), TextureOptions::LINEAR);
            b.set_partial([64, 32], ColorImage::filled([100, 50], Color32::from_rgb(255, 122, 61)), TextureOptions::LINEAR);
            let v = eframe::video::Texture::default();
            v.put(Arc::new(Frame::new()));
            (a, b, v)
        });
        let (a, b, v) = (a.id(), b.id(), v.id());
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x2b, 0x22, 0x1d)).inner_margin(20)).show(ctx, |ui| {
            for size in [11.0f32, 14.0, 20.0, 30.0] {
                ui.label(egui::RichText::new(format!("{size} The fire crackles: 0123456789, Ærø")).size(size).color(Color32::from_rgb(0xf2, 0xe6, 0xdb)));
            }
            let (r, _) = ui.allocate_exact_size(vec2(700.0, 220.0), Sense::hover());
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            type Icon = fn(&egui::Painter, Rect, Color32);
            let some: [Icon; 6] = [icons::gear, icons::people, icons::send, icons::forward, icons::speaker, |p, r, _| icons::flame(p, r)];
            for (i, icon) in some.iter().enumerate() {
                for (k, size) in [18.0f32, 30.0].into_iter().enumerate() {
                    icon(ui.painter(), Rect::from_min_size(r.min + vec2(i as f32 * 60.0 + k as f32 * 24.0, 172.0), vec2(size, size)), Color32::from_rgb(0xf2, 0xe6, 0xdb));
                }
            }
            for (i, t) in [a, b, v].into_iter().enumerate() {
                ui.painter().image(t, Rect::from_min_size(r.min + vec2(i as f32 * 230.0, 0.0), vec2(220.0, 160.0)), whole, Color32::WHITE);
            }
        });
        // A picture of it once it's been as it is for some frames; then the card's taken away.
        if let Some(shot) = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })) {
            self.shots.push(shot);
            (self.frames, self.asked) = (0, false);
            if self.shots.len() > self.times {
                let first = &self.shots[0];
                let off: Vec<usize> = self.shots[1..].iter().map(|s| if s.size == first.size { s.pixels.iter().zip(&first.pixels).filter(|(a, b)| a != b).count() } else { usize::MAX }).collect();
                let ok = off.iter().all(|n| *n == 0) && self.gone == self.times && self.back == self.times;
                println!("gone {} times, back {} times, in {:.0} ms at the most; pixels of {} that were other than before: {off:?}", self.gone, self.back, self.slowest * 1000.0, first.pixels.len());
                std::process::exit(if ok { 0 } else { 1 });
            }
            if let Some(card) = frame.wgpu_render_state() {
                if self.shots.len() == 1 {
                    let is = card.adapter.get_info();
                    println!("{} ({:?})", is.name, is.backend);
                }
                graphics::take_away(card);
            }
        } else if self.frames > 12 && !self.asked {
            self.asked = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        } else if self.frames > 600 {
            println!("the window stopped: gone {} times, back {}, {} pictures of it", self.gone, self.back, self.shots.len());
            std::process::exit(1);
        }
        ctx.request_repaint();
    }
}

fn main() {
    let times = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(5);
    // (What wgpu says as it goes is caught: see `egui_wgpu::winit::painting`.)
    let said = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !egui_wgpu::winit::painting() {
            said(info);
        }
    }));
    let mut options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([760.0, 480.0]), renderer: eframe::Renderer::Wgpu, ..Default::default() };
    let how = if cfg!(windows) { graphics::Draws::Dx12 } else { graphics::Draws::Any };
    how.setup(&mut options.wgpu_options);
    options.wgpu_options.present_mode = wgpu::PresentMode::AutoVsync;
    if let Err(e) = eframe::run_native("card lost", options, Box::new(move |_| Ok(Box::new(App { times, ..Default::default() })))) {
        println!("{e}");
        std::process::exit(2);
    }
}
