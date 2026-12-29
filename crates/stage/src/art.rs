//! A game's pictures: read on threads of their own, made as big as they're drawn, and let go of with the game.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use egui::{ColorImage, Context, TextureHandle, TextureOptions, Vec2, vec2};

use crate::files::kept;

/// One, as it's read: how big it was made, and what it is.
type Made = Arc<Mutex<Option<Result<ColorImage, String>>>>;

enum Pic {
    /// It's being read; and the same in the size it was wanted in before, which does till then.
    Reading(Made, Option<TextureHandle>),
    Here(TextureHandle),
    Broken,
}

/// What a picture's to be made into as it's read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum How {
    AsItIs,
    /// Only how much of it is there, in white: for light in its shape.
    White,
}

pub struct Art {
    bytes: fn(&str) -> Option<&'static [u8]>,
    pics: HashMap<(&'static str, How), (u32, Pic)>,
}

/// What every machine has.
fn shared(name: &str) -> Option<&'static [u8]> {
    match name {
        // (A coin, struck with Pyr's fire, turning half round: eight pictures across and five down.)
        "coins" => Some(kept("coins.webp")),
        _ => None,
    }
}

impl Art {
    /// `bytes`: the game's files, by name.
    pub fn new(bytes: fn(&str) -> Option<&'static [u8]>) -> Art {
        Art { bytes, pics: HashMap::new() }
    }

    /// A picture, no wider than `wide` of the screen's own dots (0: as it is). `None` while it's being read, the first time; wanted in another size than it's here in, it's that one till the other's made.
    /// (Everything on the stage was gone for a moment, every time the window was made wider or a list beside it was opened.)
    pub fn pic(&mut self, ctx: &Context, name: &'static str, how: How, wide: u32) -> Option<TextureHandle> {
        // (In steps: a window that's being pulled bigger doesn't make another at every size it comes by.)
        let wide = if wide == 0 { 0 } else { wide.div_ceil(256) * 256 };
        let key = (name, how);
        if let Some((w, p)) = self.pics.get_mut(&key) {
            let done = if let Pic::Reading(made, _) = p { made.lock().unwrap().take() } else { None };
            if let Some(done) = done {
                *p = match done {
                    Ok(img) => Pic::Here(ctx.load_texture(name, img, TextureOptions::LINEAR)),
                    Err(_) => Pic::Broken,
                };
            }
            match p {
                Pic::Here(t) if *w == wide => return Some(t.clone()),
                Pic::Broken => return None,
                Pic::Reading(_, was) => return was.clone(),
                // (Another size is wanted.)
                Pic::Here(_) => {}
            }
        }
        let was = if let Some((_, Pic::Here(t))) = self.pics.remove(&key) { Some(t) } else { None };
        let made: Made = Default::default();
        let (to, ctx2, file) = (made.clone(), ctx.clone(), (self.bytes)(name).or_else(|| shared(name)));
        std::thread::spawn(move || {
            let read = file.ok_or("an unknown picture".to_string()).and_then(|b| read(b, how, wide));
            *to.lock().unwrap() = Some(read);
            ctx2.request_repaint();
        });
        self.pics.insert(key, (wide, Pic::Reading(made, was.clone())));
        was
    }

    /// The same in whatever size it's here or being read; `wide` if nobody's asked for it yet. (There's one of each. Asked for in two sizes, it would be read over and over, and be there for neither.)
    pub fn any(&mut self, ctx: &Context, name: &'static str, how: How, wide: u32) -> Option<TextureHandle> {
        let wide = self.pics.get(&(name, how)).map_or(wide, |(w, _)| *w);
        self.pic(ctx, name, how, wide)
    }

    /// The same picture as big as it happens to be here, if it is.
    pub fn here(&self, name: &'static str, how: How) -> Option<TextureHandle> {
        self.pics.get(&(name, how)).and_then(|(_, p)| match p {
            Pic::Here(t) => Some(t.clone()),
            Pic::Reading(_, was) => was.clone(),
            Pic::Broken => None,
        })
    }

    /// Whether all that were asked for are here.
    pub fn ready(&self) -> bool {
        self.pics.values().all(|(_, p)| !matches!(p, Pic::Reading(..)))
    }
}

fn read(b: &[u8], how: How, wide: u32) -> Result<ColorImage, String> {
    let im = image::load_from_memory_with_format(b, image::ImageFormat::WebP).map_err(|e| e.to_string())?.into_rgba8();
    let (w, h) = im.dimensions();
    let mut px: Vec<[f32; 4]> = Vec::with_capacity((w * h) as usize);
    for p in im.pixels() {
        let a = p.0[3] as f32 / 255.0;
        px.push(match how {
            How::AsItIs => [p.0[0] as f32 * a, p.0[1] as f32 * a, p.0[2] as f32 * a, p.0[3] as f32],
            How::White => [p.0[3] as f32; 4],
        });
    }
    let (mut w, mut h) = (w as usize, h as usize);
    if wide > 0 && (wide as usize) < w {
        let to = (wide as usize, ((h * wide as usize) as f32 / w as f32).round().max(1.0) as usize);
        px = smaller(&px, (w, h), to);
        (w, h) = to;
    }
    let pixels = px.iter().map(|p| egui::Color32::from_rgba_premultiplied(p[0].round().clamp(0.0, 255.0) as u8, p[1].round().clamp(0.0, 255.0) as u8, p[2].round().clamp(0.0, 255.0) as u8, p[3].round().clamp(0.0, 255.0) as u8)).collect();
    Ok(ColorImage { size: [w, h], source_size: vec2(w as f32, h as f32), pixels })
}

/// Made smaller, each dot out of all it covers and a little of what's round that: it stays sharp, and nothing shimmers.
pub fn smaller(px: &[[f32; 4]], (w, h): (usize, usize), (tw, th): (usize, usize)) -> Vec<[f32; 4]> {
    // (Each way by itself: Lanczos, two lobes.)
    fn shares(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
        let k = from as f32 / to as f32;
        let wide = 2.0 * k.max(1.0);
        (0..to)
            .map(|i| {
                let c = (i as f32 + 0.5) * k - 0.5;
                let (a, b) = (((c - wide).ceil().max(0.0)) as usize, ((c + wide).floor().min(from as f32 - 1.0)) as usize);
                let mut ws: Vec<f32> = (a..=b)
                    .map(|j| {
                        let x = (j as f32 - c) / k.max(1.0) * std::f32::consts::PI;
                        if x.abs() < 1e-4 { 1.0 } else if x.abs() >= 2.0 * std::f32::consts::PI { 0.0 } else { (x.sin() / x) * ((x / 2.0).sin() / (x / 2.0)) }
                    })
                    .collect();
                let all: f32 = ws.iter().sum();
                ws.iter_mut().for_each(|w| *w /= all);
                (a, ws)
            })
            .collect()
    }
    let across = shares(w, tw);
    let mut mid = vec![[0.0f32; 4]; tw * h];
    for y in 0..h {
        let row = &px[y * w..(y + 1) * w];
        for (x, (a, ws)) in across.iter().enumerate() {
            let mut s = [0.0; 4];
            for (p, k) in row[*a..].iter().zip(ws) {
                for c in 0..4 {
                    s[c] += p[c] * k;
                }
            }
            mid[y * tw + x] = s;
        }
    }
    let down = shares(h, th);
    let mut out = vec![[0.0f32; 4]; tw * th];
    for (y, (a, ws)) in down.iter().enumerate() {
        let to = &mut out[y * tw..(y + 1) * tw];
        for (j, k) in ws.iter().enumerate() {
            for (o, p) in to.iter_mut().zip(&mid[(a + j) * tw..(a + j + 1) * tw]) {
                for c in 0..4 {
                    o[c] += p[c] * k;
                }
            }
        }
        // (Never more colour than there's of it.)
        for o in to {
            o[3] = o[3].clamp(0.0, 255.0);
            for c in 0..3 {
                o[c] = o[c].clamp(0.0, o[3]);
            }
        }
    }
    out
}

/// How big a texture is.
pub fn size(t: &TextureHandle) -> Vec2 {
    t.size_vec2()
}
