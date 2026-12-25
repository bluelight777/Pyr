//! Pictures made at exactly the size they're shown (0.16.29). Blue, Dec 24, of the lobby's pieces: "it looks low resolution?
//! like the die need to be sharper and the 7 there". They were drawn from copies up to four times their size, made smaller by
//! the graphics card as they went on the screen: it looks at the nearest few points alone, and what's between them is lost.
//! Here each is made smaller beforehand, every point of it counted, for the very pixels it's going on.
//!
//! One picture may be on a page at several sizes (a medal in the VIP Club: on its road, on its panel, in the list), each of them made
//! for itself. While a window's being pulled bigger or smaller the nearest there is is stretched, and they're made afresh once it's let go.

use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, ColorImage, CornerRadius, Painter, Rect, TextureHandle, TextureOptions, pos2, vec2};
use image::{ImageBuffer, Rgba};

use super::pics;

/// Which picture; which of how many side by side in it; and what of that is cut away to fit, in thousandths.
type Key = (&'static str, u32, u32, u16, u16);
/// In the screen's own pixels.
type Size = [u32; 2];

#[derive(Default)]
struct Made {
    /// The ones there are, how big, and when each was last drawn.
    have: Vec<(TextureHandle, Size, Instant)>,
    /// The sizes it's wanted at besides: since when, and when it was last asked for.
    want: Vec<(Size, Instant, Instant)>,
    /// One that's being made.
    making: Option<Size>,
    came: Option<(ColorImage, Size)>,
}

/// A size is settled once it's been the same this long.
const SETTLED: Duration = Duration::from_millis(160);
/// Not drawn for this long, a picture's let go.
const UNUSED: Duration = Duration::from_secs(60);
/// And one size of it, while others are being drawn.
const SPARE: Duration = Duration::from_secs(3);
/// Not asked for again in this long, a size isn't wanted any more (the window was being pulled through it).
const PASSED: Duration = Duration::from_millis(400);

fn made() -> &'static Mutex<HashMap<Key, Made>> {
    static MADE: OnceLock<Mutex<HashMap<Key, Made>>> = OnceLock::new();
    MADE.get_or_init(Default::default)
}

/// Lets go of them all: they're read again (the graphics card's been opened anew).
pub fn forget() {
    if let Ok(mut m) = made().lock() {
        m.clear();
    }
}

/// One nobody's drawn for a while, and nobody's waiting for.
fn unused(i: &Made, now: Instant) -> bool {
    i.making.is_none() && i.have.iter().all(|h| now.duration_since(h.2) > UNUSED) && i.want.iter().all(|w| now.duration_since(w.2) > UNUSED)
}

/// Lets go of those (told now and then while the casino's not on the screen: nobody asks for a picture then).
pub fn rest() {
    if let Ok(mut m) = made().lock() {
        let now = Instant::now();
        m.retain(|_, i| !unused(i, now));
    }
}

type Job = (Key, &'static [u8], Size, (f32, f32), egui::Context);

/// The thread that makes them, one after another.
fn maker() -> &'static Sender<Job> {
    static MAKER: OnceLock<Sender<Job>> = OnceLock::new();
    MAKER.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        let run = move || {
            while let Ok((key, data, size, focus, ctx)) = rx.recv() {
                let came = make(data, (key.1, key.2), size, focus);
                if let Ok(mut m) = made().lock() {
                    let it = m.entry(key).or_default();
                    match came {
                        Some(img) => it.came = Some((img, size)),
                        None => tracing::warn!("the casino's {} couldn't be made", key.0),
                    }
                }
                ctx.request_repaint();
            }
        };
        if let Err(e) = std::thread::Builder::new().name("pyr-casino-pictures".into()).spawn(run) {
            tracing::warn!("the casino's pictures can't be made: {e}");
        }
        tx
    })
}

/// A picture's part (`cell`: which of how many side by side) cut to the shape `size` is about `focus`, at that size.
fn make(data: &[u8], (which, of): (u32, u32), [w, h]: Size, focus: (f32, f32)) -> Option<ColorImage> {
    let all = image::load_from_memory_with_format(data, image::ImageFormat::WebP).ok()?.into_rgba8();
    let cw = all.width() / of.max(1);
    let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(w as f32, h as f32));
    let uv = pics::cover_uv([cw as usize, all.height() as usize], r, focus);
    let (x0, y0) = (which as f32 * cw as f32 + uv.left() * cw as f32, uv.top() * all.height() as f32);
    let (pw, ph) = ((uv.width() * cw as f32).round().max(1.0) as u32, (uv.height() * all.height() as f32).round().max(1.0) as u32);
    // (Its colours as solid as they are, so nothing dark comes in from round a piece that's cut out.)
    let part: ImageBuffer<Rgba<f32>, Vec<f32>> = ImageBuffer::from_fn(pw, ph, |x, y| {
        let p = all.get_pixel((x0.round() as u32 + x).min(all.width() - 1), (y0.round() as u32 + y).min(all.height() - 1));
        let a = p[3] as f32 / 255.0;
        Rgba([p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a])
    });
    drop(all);
    let small = if (pw, ph) == (w, h) { part } else { image::imageops::resize(&part, w, h, image::imageops::FilterType::Lanczos3) };
    // A picture made a good deal smaller has its edges brought out again a little.
    let k = (((pw as f32 / w as f32) - 1.0) * 0.22).clamp(0.0, 0.34);
    let at = |x: i64, y: i64| *small.get_pixel(x.clamp(0, w as i64 - 1) as u32, y.clamp(0, h as i64 - 1) as u32);
    let mut out = ColorImage::filled([w as usize, h as usize], Color32::TRANSPARENT);
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let c = at(x, y);
            let round = [at(x - 1, y), at(x + 1, y), at(x, y - 1), at(x, y + 1)];
            let a = c[3].clamp(0.0, 1.0);
            let v = |i: usize| {
                let mean = round.iter().map(|n| n[i]).sum::<f32>() / 4.0;
                ((c[i] + k * (c[i] - mean)).clamp(0.0, a) * 255.0).round() as u8
            };
            out.pixels[(y * w as i64 + x) as usize] = Color32::from_rgba_premultiplied(v(0), v(1), v(2), (a * 255.0).round() as u8);
        }
    }
    Some(out)
}

/// The texture for a picture's part covering `r`, and where that goes on the screen (on whole pixels). None while the first
/// of it's being made.
pub fn tex(p: &Painter, name: &str, cell: (u32, u32), r: Rect, focus: (f32, f32)) -> Option<(TextureHandle, Rect)> {
    let (name, data) = pics::bytes(name)?;
    let ctx = p.ctx();
    let ppp = ctx.pixels_per_point();
    let size = [(r.width() * ppp).round().clamp(1.0, 4096.0) as u32, (r.height() * ppp).round().clamp(1.0, 4096.0) as u32];
    let key: Key = (name, cell.0, cell.1, (focus.0 * 1000.0) as u16, (focus.1 * 1000.0) as u16);
    let mut m = made().lock().ok()?;
    let now = Instant::now();
    if m.len() > 8 && m.values().any(|i| unused(i, now)) {
        m.retain(|_, i| !unused(i, now));
    }
    let it = m.entry(key).or_default();
    if let Some((img, size)) = it.came.take() {
        it.have.push((ctx.load_texture(format!("casino-sharp-{name}-{}", cell.0), img, TextureOptions::LINEAR), size, now));
        it.want.retain(|w| w.0 != size);
        it.making = None;
    }
    let t = match it.have.iter_mut().find(|h| h.1 == size) {
        Some(h) => {
            h.2 = now;
            h.0.clone()
        }
        None => {
            it.want.retain(|w| w.0 == size || now.duration_since(w.2) <= PASSED);
            let since = match it.want.iter_mut().find(|w| w.0 == size) {
                Some(w) => {
                    w.2 = now;
                    w.1
                }
                None => {
                    it.want.push((size, now, now));
                    now
                }
            };
            if it.making.is_none() {
                let waited = now.duration_since(since);
                if it.have.is_empty() || waited >= SETTLED {
                    it.making = Some(size);
                    let _ = maker().send((key, data, size, focus, ctx.clone()));
                } else {
                    ctx.request_repaint_after(SETTLED - waited);
                }
            }
            // (Meanwhile, the one that's nearest it.)
            let far = |h: &Size| (h[0] as f32 / size[0] as f32).ln().abs() + (h[1] as f32 / size[1] as f32).ln().abs();
            let near = it.have.iter_mut().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)))?;
            near.2 = now;
            near.0.clone()
        }
    };
    if it.have.len() > 1 {
        it.have.retain(|h| now.duration_since(h.2) <= SPARE);
    }
    let min = pos2((r.left() * ppp).round() / ppp, (r.top() * ppp).round() / ppp);
    Some((t, Rect::from_min_size(min, vec2(size[0] as f32, size[1] as f32) / ppp)))
}

/// Draws a picture's part covering `r`, its corners rounded. Whether it's there yet.
#[allow(clippy::too_many_arguments)]
pub fn draw(p: &Painter, name: &str, cell: (u32, u32), r: Rect, focus: (f32, f32), round: f32, tint: Color32) -> bool {
    // (Off the page, there's nothing to draw it for; a little way off, it's got ready.)
    if super::look::off(p, r, 0.0) {
        return super::look::off(p, r, 500.0) || tex(p, name, cell, r, focus).is_some();
    }
    let Some((t, at)) = tex(p, name, cell, r, focus) else { return false };
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    p.add(egui::epaint::RectShape::filled(at, CornerRadius::same(round as u8), tint).with_texture(t.id(), whole));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A piece made at the size it's shown keeps its edges: the seven's gold is told from its red by as much as it is in the
    /// picture it's from, where the old way (the graphics card's, from a copy up to twice its size) lost a good part of that.
    #[test]
    fn small_pieces_keep_their_edges() {
        let (_, data) = pics::bytes("icons").unwrap();
        let sharp = make(data, (2, 4), [62, 62], (0.5, 0.5)).unwrap();
        // The old way: the sheet at 512 across, looked at in between its points.
        let all = image::load_from_memory(data).unwrap().resize(512, 512, image::imageops::FilterType::Lanczos3).into_rgba8();
        let old = |x: usize, y: usize| {
            let (u, v) = (256.0 + (x as f32 + 0.5) / 62.0 * 128.0 - 0.5, (y as f32 + 0.5) / 62.0 * 128.0 - 0.5);
            let (i, j, fx, fy) = (u.floor() as i64, v.floor() as i64, u.fract(), v.fract());
            let px = |i: i64, j: i64| { let p = all.get_pixel(i.clamp(0, 511) as u32, j.clamp(0, 127) as u32); [0, 1, 2].map(|c| p[c] as f32 * p[3] as f32 / 255.0) };
            let (a, b, c, d) = (px(i, j), px(i + 1, j), px(i, j + 1), px(i + 1, j + 1));
            [0, 1, 2].map(|k| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy)
        };
        // How much one point differs from the next, all over.
        let steps = |at: &dyn Fn(usize, usize) -> [f32; 3]| (0..62).flat_map(|y| (0..61).map(move |x| (x, y))).map(|(x, y)| { let (a, b) = (at(x, y), at(x + 1, y)); (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f32>() }).sum::<f32>();
        let new = |x: usize, y: usize| { let c = sharp.pixels[y * 62 + x]; [c.r() as f32, c.g() as f32, c.b() as f32] };
        let (new, old) = (steps(&new), steps(&old));
        assert!(new > 1.12 * old, "no sharper: {new} against {old}");
    }

    /// One picture on a page at three sizes: each comes to be drawn from one made for it, and stays; and one that isn't drawn any more is let go.
    #[test]
    fn one_picture_at_several_sizes() {
        let ctx = egui::Context::default();
        let sizes = [120.0f32, 84.0, 42.0];
        let drawn = |sizes: &[f32]| {
            let mut out = Vec::new();
            let _ = ctx.run(Default::default(), |ctx| {
                let p = ctx.layer_painter(egui::LayerId::background());
                out = sizes.iter().map(|s| tex(&p, "tier-medals", (3, 10), Rect::from_min_size(pos2(5.0, 5.0), vec2(*s, *s)), (0.5, 0.25)).map(|(t, _)| t.size()[0] as f32)).collect();
            });
            out
        };
        let started = Instant::now();
        while drawn(&sizes) != sizes.map(Some) {
            assert!(started.elapsed() < Duration::from_secs(60), "{:?}", drawn(&sizes));
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!((0..20).all(|_| drawn(&sizes) == sizes.map(Some)), "they don't take each other's place");
        // Another size: the nearest there is until its own is made.
        assert_eq!(drawn(&[90.0]), [Some(84.0)]);
        std::thread::sleep(SPARE + Duration::from_millis(100));
        drawn(&sizes[..1]);
        assert_eq!(drawn(&[50.0]), [Some(120.0)], "the others were let go");
    }

    /// Nothing's brighter than it's solid (a light line round a piece that's cut out), and a picture's the size it was asked.
    #[test]
    fn made_as_it_was_asked() {
        for (name, cell, size, focus) in [("icons", (1, 4), [93, 93], (0.5, 0.5)), ("tier-medals", (9, 10), [174, 174], (0.5, 0.5)), ("poster-dragon", (0, 1), [352, 385], (0.5, 0.37)), ("hero-tables", (0, 1), [123, 99], (0.74, 0.55))] {
            let (_, data) = pics::bytes(name).unwrap();
            let img = make(data, cell, size, focus).unwrap();
            assert_eq!(img.size, [size[0] as usize, size[1] as usize], "{name}");
            assert!(img.pixels.iter().all(|c| c.r() <= c.a() && c.g() <= c.a() && c.b() <= c.a()), "{name}");
            assert!(img.pixels.iter().filter(|c| c.a() > 200).count() > 1_000, "{name} is empty");
        }
    }
}
