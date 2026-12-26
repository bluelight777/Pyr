//! Pictures made at exactly the size they're shown (0.16.29). Blue, Dec 24, of the lobby's pieces: "it looks low resolution?
//! like the die need to be sharper and the 7 there". They were drawn from copies up to four times their size, made smaller by
//! the graphics card as they went on the screen: it looks at the nearest few points alone, and what's between them is lost.
//! Here each is made smaller beforehand, every point of it counted, for the very pixels it's going on.
//!
//! One picture may be on a page at several sizes (a medal in the VIP Club: on its road, on its panel, in the list), each of them made
//! for itself. While a window's being pulled bigger or smaller the nearest there is is stretched, and they're made afresh once it's let go.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, ColorImage, CornerRadius, Painter, Rect, TextureHandle, TextureOptions, pos2, vec2};
use image::RgbaImage;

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

struct Job {
    key: Key,
    data: &'static [u8],
    size: Size,
    focus: (f32, f32),
    ctx: egui::Context,
}

/// What's still to be made: what's looked at now, and what's only got ready for later, which waits for that.
#[derive(Default)]
struct Jobs {
    now: Vec<Job>,
    ahead: Vec<Job>,
    /// The pictures the threads have in hand, read.
    hands: Vec<&'static str>,
}

impl Jobs {
    /// The next of them, for whoever has `hand` read already. That one's pieces first (the medals are ten side by side in one picture, which was read for each
    /// of them), then a picture nobody else has.
    fn next(&mut self, hand: Option<&'static str>) -> Option<Job> {
        let hands = &mut self.hands;
        let from = if self.now.is_empty() { &mut self.ahead } else { &mut self.now };
        let i = from.iter().position(|j| hand == Some(j.key.0)).or_else(|| from.iter().position(|j| !hands.contains(&j.key.0))).unwrap_or(0);
        let job = (!from.is_empty()).then(|| from.remove(i));
        if job.as_ref().map(|j| j.key.0) != hand {
            if let Some(i) = hands.iter().position(|h| Some(*h) == hand) {
                hands.swap_remove(i);
            }
            hands.extend(job.as_ref().map(|j| j.key.0));
        }
        job
    }

    /// One that was only being got ready is looked at now.
    fn hurry(&mut self, key: Key, size: Size) {
        if let Some(i) = self.ahead.iter().position(|j| j.key == key && j.size == size) {
            let job = self.ahead.remove(i);
            self.now.push(job);
        }
    }
}

/// How many threads make them, at the most.
const HANDS: usize = 3;

/// The threads that make them, and what they have to do.
fn makers() -> &'static (Mutex<Jobs>, Condvar) {
    static JOBS: (Mutex<Jobs>, Condvar) = (Mutex::new(Jobs { now: Vec::new(), ahead: Vec::new(), hands: Vec::new() }), Condvar::new());
    static MAKERS: OnceLock<()> = OnceLock::new();
    MAKERS.get_or_init(|| {
        let run = || {
            let mut hand: Option<(&'static str, RgbaImage)> = None;
            loop {
                let job = {
                    let Ok(mut jobs) = JOBS.0.lock() else { return };
                    loop {
                        if let Some(job) = jobs.next(hand.as_ref().map(|h| h.0)) {
                            break job;
                        }
                        // (Nothing to do: what was read last isn't kept.)
                        hand = None;
                        let Ok(woken) = JOBS.1.wait(jobs) else { return };
                        jobs = woken;
                    }
                };
                let Job { key, data, size, focus, ctx } = job;
                #[cfg(debug_assertions)]
                let t = Instant::now();
                if hand.as_ref().is_none_or(|h| h.0 != key.0) {
                    hand = read(data).map(|all| (key.0, all));
                }
                let came = hand.as_ref().map(|(_, all)| make(all, (key.1, key.2), size, focus));
                #[cfg(debug_assertions)]
                crate::dev_times::took(format_args!("{} at {}x{}", key.0, size[0], size[1]), t);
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
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, HANDS) {
            if let Err(e) = std::thread::Builder::new().name("pyr-casino-pictures".into()).spawn(run) {
                tracing::warn!("the casino's pictures can't be made: {e}");
            }
        }
    });
    &JOBS
}

fn read(data: &[u8]) -> Option<RgbaImage> {
    Some(image::load_from_memory_with_format(data, image::ImageFormat::WebP).ok()?.into_rgba8())
}

/// Where the `which`th of `of` side by side in a picture `wide` points across begins, and how wide it is. (They needn't be a whole number of points wide:
/// thirteen ranks in 2,429 are 186.85 each. Taken for 186, each was cut a little further off than the one before it, and the queen's Q had all of
/// the white that's round it on one side: 0.16.31.)
pub fn part(wide: u32, (which, of): (u32, u32)) -> (u32, u32) {
    let edge = |i: u32| (i as f64 * wide as f64 / of.max(1) as f64).round() as u32;
    (edge(which), (edge(which + 1) - edge(which)).max(1))
}

/// A picture's part (`cell`: which of how many side by side) cut to the shape `size` is about `focus`, at that size.
fn make(all: &RgbaImage, cell: (u32, u32), [w, h]: Size, focus: (f32, f32)) -> ColorImage {
    let (left, cw) = part(all.width(), cell);
    let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(w as f32, h as f32));
    let uv = pics::cover_uv([cw as usize, all.height() as usize], r, focus);
    let (x0, y0) = (left as f32 + uv.left() * cw as f32, uv.top() * all.height() as f32);
    let (pw, ph) = ((uv.width() * cw as f32).round().max(1.0) as u32, (uv.height() * all.height() as f32).round().max(1.0) as u32);
    let small = resized(all, [x0.round() as u32, y0.round() as u32], [pw, ph], [w, h]);
    // A picture made a good deal smaller has its edges brought out again a little.
    let k = (((pw as f32 / w as f32) - 1.0) * 0.22).clamp(0.0, 0.34);
    let (wide, high) = (w as usize, h as usize);
    let mut out = ColorImage::filled([wide, high], Color32::TRANSPARENT);
    for (y, to) in out.pixels.chunks_exact_mut(wide).enumerate() {
        let row = |y: usize| &small[y * wide..(y + 1) * wide];
        let (over, on, under) = (row(y.saturating_sub(1)), row(y), row((y + 1).min(high - 1)));
        for (x, to) in to.iter_mut().enumerate() {
            let (c, left, right) = (on[x], on[x.saturating_sub(1)], on[(x + 1).min(wide - 1)]);
            let a = c[3].clamp(0.0, 1.0);
            let v = |i: usize| {
                let mean = (left[i] + right[i] + over[x][i] + under[x][i]) / 4.0;
                ((c[i] + k * (c[i] - mean)).clamp(0.0, a) * 255.0 + 0.5) as u8
            };
            *to = Color32::from_rgba_premultiplied(v(0), v(1), v(2), (a * 255.0 + 0.5) as u8);
        }
    }
    out
}

/// For each of `to` points made from `from`: the first it's made from, and how much of that and of each after it goes in (Lanczos' way, three lobes; a point
/// that's smaller than those it's made from has them all counted).
fn shares(from: u32, to: u32) -> Vec<(usize, Vec<f32>)> {
    let ratio = from as f32 / to as f32;
    let wide = ratio.max(1.0);
    let sinc = |x: f32| if x == 0.0 { 1.0 } else { (x * std::f32::consts::PI).sin() / (x * std::f32::consts::PI) };
    (0..to)
        .map(|i| {
            let middle = (i as f32 + 0.5) * ratio;
            let first = ((middle - 3.0 * wide).floor().max(0.0) as u32).min(from - 1);
            let end = ((middle + 3.0 * wide).ceil().max(0.0) as u32).clamp(first + 1, from);
            let mut all: Vec<f32> = (first..end)
                .map(|j| {
                    let x = (j as f32 + 0.5 - middle) / wide;
                    if x.abs() < 3.0 { sinc(x) * sinc(x / 3.0) } else { 0.0 }
                })
                .collect();
            let sum: f32 = all.iter().sum();
            all.iter_mut().for_each(|s| *s /= sum);
            (first as usize, all)
        })
        .collect()
}

/// The part of a picture that begins at `from`, `size` of its points, made `to` big: each point its red, green and blue, as solid as they are (so nothing dark
/// comes in from round a piece that's cut out), and how solid.
///
/// (The `image` crate's own took 60 to 250 ms for each of the lobby's, and there are eight in sight as it opens. The same shares of the same points here, a row
/// at a time, and no more of the rows kept than the next one needs.)
fn resized(all: &RgbaImage, from: [u32; 2], size: [u32; 2], to: [u32; 2]) -> Vec<[f32; 4]> {
    let (across, down) = (shares(size[0], to[0]), shares(size[1], to[1]));
    let wide = to[0] as usize;
    // As solid as it is, for each of the 256 ways to be: what a colour's multiplied by.
    let solid: [f32; 256] = std::array::from_fn(|a| a as f32 / (255.0 * 255.0));
    let (stride, bytes) = (all.width() as usize * 4, all.as_raw());
    let mut line = vec![[0.0f32; 4]; size[0] as usize];
    let most = down.iter().map(|d| d.1.len()).max().unwrap_or(1);
    let mut kept = vec![[0.0f32; 4]; most * wide];
    let mut done = 0usize;
    let mut out = vec![[0.0f32; 4]; wide * to[1] as usize];
    for (to_row, (first, shares)) in out.chunks_exact_mut(wide).zip(&down) {
        // The rows it's made from, each already as wide as it's to be. (Those are asked for in order: none's needed again once a later one's begun without it.)
        while done < first + shares.len() {
            let y = (from[1] as usize + done).min(all.height() as usize - 1);
            let row = &bytes[y * stride..(y + 1) * stride];
            for (x, to) in line.iter_mut().enumerate() {
                let x = (from[0] as usize + x).min(all.width() as usize - 1) * 4;
                let p = &row[x..x + 4];
                let a = solid[p[3] as usize];
                *to = [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, p[3] as f32 / 255.0];
            }
            let at = done % most * wide;
            for (to, (first, shares)) in kept[at..at + wide].iter_mut().zip(&across) {
                let mut c = [0.0f32; 4];
                for (p, k) in line[*first..first + shares.len()].iter().zip(shares) {
                    for (c, p) in c.iter_mut().zip(p) {
                        *c += p * k;
                    }
                }
                *to = c;
            }
            done += 1;
        }
        for (i, k) in shares.iter().enumerate() {
            let at = (first + i) % most * wide;
            for (to, p) in to_row.iter_mut().zip(&kept[at..at + wide]) {
                for (to, p) in to.iter_mut().zip(p) {
                    *to += p * k;
                }
            }
        }
        // (An edge comes out a little brighter than bright, and darker than dark.)
        to_row.iter_mut().flatten().for_each(|v| *v = v.clamp(0.0, 1.0));
    }
    out
}

/// A whole picture made smaller, `to` big.
pub(super) fn smaller(all: &RgbaImage, to: [u32; 2]) -> ColorImage {
    let mut out = ColorImage::filled([to[0] as usize, to[1] as usize], Color32::TRANSPARENT);
    for (to, c) in out.pixels.iter_mut().zip(resized(all, [0, 0], [all.width(), all.height()], to)) {
        let a = c[3].clamp(0.0, 1.0);
        let v = |i: usize| (c[i].clamp(0.0, a) * 255.0 + 0.5) as u8;
        *to = Color32::from_rgba_premultiplied(v(0), v(1), v(2), (a * 255.0 + 0.5) as u8);
    }
    out
}

/// The texture for a picture's part covering `r`, and where that goes on the screen (on whole pixels). None while the first
/// of it's being made.
pub fn tex(p: &Painter, name: &str, cell: (u32, u32), r: Rect, focus: (f32, f32)) -> Option<(TextureHandle, Rect)> {
    let t = made_for(p, name, cell, r, focus, false);
    if t.is_none() {
        pics::not_yet();
    }
    t
}

/// Has it made, to be there when it's come to: after whatever's looked at now. Whether it is.
pub fn ready(p: &Painter, name: &str, cell: (u32, u32), r: Rect, focus: (f32, f32)) -> bool {
    made_for(p, name, cell, r, focus, true).is_some()
}

fn made_for(p: &Painter, name: &str, cell: (u32, u32), r: Rect, focus: (f32, f32), ahead: bool) -> Option<(TextureHandle, Rect)> {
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
            if it.making == Some(size) {
                if !ahead && let Ok(mut jobs) = makers().0.lock() {
                    jobs.hurry(key, size);
                }
            } else if it.making.is_none() {
                let waited = now.duration_since(since);
                if it.have.is_empty() || waited >= SETTLED {
                    it.making = Some(size);
                    let (jobs, there_are) = makers();
                    if let Ok(mut jobs) = jobs.lock() {
                        let job = Job { key, data, size, focus, ctx: ctx.clone() };
                        if ahead { jobs.ahead.push(job) } else { jobs.now.push(job) }
                        there_are.notify_one();
                    }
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
        return super::look::off(p, r, 500.0) || ready(p, name, cell, r, focus);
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
        let sharp = make(&read(data).unwrap(), (2, 4), [62, 62], (0.5, 0.5));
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

    /// The same picture as the `image` crate makes of it, to a two hundredth of its light: made smaller, bigger, and the size it is, from a part of one too.
    #[test]
    fn as_good_as_the_slow_way() {
        let all = read(pics::bytes("tier-medals").unwrap().1).unwrap();
        for (from, size, to) in [([900u32, 0u32], [448u32, 448u32], [126u32, 126u32]), ([0, 0], [448, 448], [448, 448]), ([1344, 20], [300, 200], [451, 333]), ([4400, 400], [80, 48], [7, 3])] {
            let part = image::ImageBuffer::<image::Rgba<f32>, Vec<f32>>::from_fn(size[0], size[1], |x, y| {
                let p = all.get_pixel(from[0] + x, from[1] + y);
                let a = p[3] as f32 / 255.0;
                image::Rgba([p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a])
            });
            let slow = image::imageops::resize(&part, to[0], to[1], image::imageops::FilterType::Lanczos3);
            let quick = resized(&all, from, size, to);
            assert_eq!(quick.len(), (to[0] * to[1]) as usize);
            let off = quick.iter().zip(slow.pixels()).flat_map(|(a, b)| a.iter().zip(b.0).map(|(a, b)| (a - b).abs())).fold(0.0f32, f32::max);
            assert!(off < 0.005, "{size:?} to {to:?}: {off}");
        }
    }

    /// (Lab: how long some of them take, read and made. `--ignored --nocapture`.)
    #[test]
    #[ignore]
    fn lab_how_quick() {
        for (name, to) in [("table-roulette", [1200u32, 675u32]), ("room-back", [1764, 756]), ("poster-dragon", [353, 470]), ("head-vip", [1044, 447]), ("wheel-bowl", [510, 510]), ("tier-medals", [1260, 126])] {
            let data = pics::bytes(name).unwrap().1;
            let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
            let t = Instant::now();
            let all = read(data).unwrap();
            let was_read = ms(t);
            let t = Instant::now();
            let small = resized(&all, [0, 0], [all.width(), all.height()], to);
            let was_made = ms(t);
            let t = Instant::now();
            let _ = make(&all, (0, 1), to, (0.5, 0.5));
            eprintln!("{name} {}x{} to {}x{}: read in {was_read:.0} ms, made smaller in {was_made:.0}, all of it {:.0} ({})", all.width(), all.height(), to[0], to[1], ms(t), small.len());
        }
    }

    /// What's looked at goes before what's got ready; the pieces of one picture after each other; and each thread keeps to a picture of its own while there is one.
    #[test]
    fn what_is_looked_at_first() {
        let job = |name: &'static str, which: u32| Job { key: (name, which, 10, 0, 0), data: &[], size: [1, 1], focus: (0.0, 0.0), ctx: egui::Context::default() };
        let mut jobs = Jobs { ahead: vec![job("later", 0), job("soon", 0)], now: vec![job("medals", 0), job("door", 0), job("medals", 1)], ..Default::default() };
        jobs.hurry(("soon", 0, 10, 0, 0), [1, 1]);
        let mut next = |hand: Option<&'static str>| jobs.next(hand).map(|j| (j.key.0, j.key.1));
        assert_eq!(next(None), Some(("medals", 0)));
        assert_eq!(next(None), Some(("door", 0)), "another has the medals in hand");
        assert_eq!(next(Some("medals")), Some(("medals", 1)));
        assert_eq!(next(Some("door")), Some(("soon", 0)));
        assert_eq!(next(Some("medals")), Some(("later", 0)));
        assert_eq!((next(Some("soon")), next(Some("later"))), (None, None));
    }

    /// Nothing's brighter than it's solid (a light line round a piece that's cut out), and a picture's the size it was asked.
    #[test]
    fn made_as_it_was_asked() {
        for (name, cell, size, focus) in [("icons", (1, 4), [93, 93], (0.5, 0.5)), ("tier-medals", (9, 10), [174, 174], (0.5, 0.5)), ("poster-dragon", (0, 1), [352, 385], (0.5, 0.37)), ("hero-tables", (0, 1), [123, 99], (0.74, 0.55))] {
            let (_, data) = pics::bytes(name).unwrap();
            let img = make(&read(data).unwrap(), cell, size, focus);
            assert_eq!(img.size, [size[0] as usize, size[1] as usize], "{name}");
            assert!(img.pixels.iter().all(|c| c.r() <= c.a() && c.g() <= c.a() && c.b() <= c.a()), "{name}");
            assert!(img.pixels.iter().filter(|c| c.a() > 200).count() > 1_000, "{name} is empty");
        }
    }
}
