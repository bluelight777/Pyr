//! A picture made into somebody who can stand at a table (0.18.1, the control room's "Add a character"). What's behind them is taken away when it's one plain colour or a soft shade of one, as pictures of a
//! character mostly have; one with a place in it keeps it, and fades out at its edges like a portrait. Then it's cut to them, there's a guess at where their face is, and it's made small enough to go round.
//!
//! It goes as one JPEG with their colours on the left and how solid they are on the right: a fifth of what the same picture is with nothing lost, and everybody in the casino gets it as they come in.

use image::{Rgba, RgbaImage};

/// What there was behind them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ground {
    /// Nothing: the picture was clear round them already.
    Clear,
    /// One colour, or a shade of it: gone.
    Plain,
    /// A place, or a pattern: it's still there.
    Place,
}

/// Somebody cut out of a picture.
#[derive(Clone)]
pub struct Cutout {
    pub img: RgbaImage,
    pub ground: Ground,
    /// Where their face is, as `cast_art.rs` has everybody's: the middle of what a seat shows, how wide that is, and how high over the ring they may stand. (A guess: it's moved by hand.)
    pub face: [f32; 4],
    /// Which part of the picture they were cut from: its corner and its size, as shares of it.
    pub part: [f32; 4],
}

/// The tallest somebody's picture is, as everybody else's are; and the biggest one is worked on.
const TALL: u32 = 1_100;
const WORKED: u32 = 1_400;

/// A colour as the eye tells them apart (OKLab, a hundred from black to white).
type Lab = [f32; 3];

fn lab(p: &Rgba<u8>) -> Lab {
    let l = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (l(p.0[0]), l(p.0[1]), l(p.0[2]));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        100.0 * (0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s),
        100.0 * (1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s),
        100.0 * (0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s),
    ]
}

fn off(a: &Lab, b: &Lab) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// A shade that changes slowly over the picture: what's behind somebody in a studio. (Each of the three a slow curve of where it is.)
struct Shade([[f32; 6]; 3]);

impl Shade {
    fn terms(x: f32, y: f32) -> [f32; 6] {
        [1.0, x, y, x * x, y * y, x * y]
    }

    fn at(&self, x: f32, y: f32) -> Lab {
        let t = Self::terms(x, y);
        std::array::from_fn(|c| (0..6).map(|i| self.0[c][i] * t[i]).sum())
    }

    /// The one that goes best through most of these, whatever the rest are (an arm that reaches the edge): and how far off the middle one of them is.
    fn through(seen: &[(f32, f32, Lab)]) -> Option<(Shade, f32)> {
        let mut with: Vec<usize> = (0..seen.len()).collect();
        let mut found = None;
        for round in 0..5 {
            if with.len() < 24 {
                break;
            }
            // (Least squares; a little of each curve's own size is held against it, so a picture that says nothing of it has none.)
            let mut a = [[0f64; 6]; 6];
            let mut b = [[0f64; 3]; 6];
            for i in &with {
                let (x, y, c) = seen[*i];
                let t = Self::terms(x, y);
                for r in 0..6 {
                    for k in 0..6 {
                        a[r][k] += (t[r] * t[k]) as f64;
                    }
                    for k in 0..3 {
                        b[r][k] += (t[r] * c[k]) as f64;
                    }
                }
            }
            for (r, row) in a.iter_mut().enumerate().skip(1) {
                row[r] += with.len() as f64 * 1e-4;
            }
            let shade = Shade(solved(a, b)?);
            let mut away: Vec<(f32, usize)> = seen.iter().enumerate().map(|(i, (x, y, c))| (off(&shade.at(*x, *y), c), i)).collect();
            away.sort_by(|p, q| p.0.total_cmp(&q.0));
            let middle = away[away.len() / 2].0;
            let near = (middle * 2.5).max(if round < 2 { 4.0 } else { 2.0 });
            with = away.iter().filter(|(d, _)| *d <= near).map(|(_, i)| *i).collect();
            found = Some((shade, middle));
        }
        found
    }
}

/// Six equations with three right sides.
fn solved(mut a: [[f64; 6]; 6], mut b: [[f64; 3]; 6]) -> Option<[[f32; 6]; 3]> {
    for i in 0..6 {
        let top = (i..6).max_by(|p, q| a[*p][i].abs().total_cmp(&a[*q][i].abs()))?;
        a.swap(i, top);
        b.swap(i, top);
        if a[i][i].abs() < 1e-9 {
            return None;
        }
        let (ai, bi) = (a[i], b[i]);
        for r in (0..6).filter(|r| *r != i) {
            let k = a[r][i] / ai[i];
            for (v, w) in a[r].iter_mut().zip(ai) {
                *v -= k * w;
            }
            for (v, w) in b[r].iter_mut().zip(bi) {
                *v -= k * w;
            }
        }
    }
    Some(std::array::from_fn(|c| std::array::from_fn(|i| (b[i][c] / a[i][i]) as f32)))
}

/// Somebody, out of a picture of them. `also`: where it was clicked (as shares of the picture): what's to be clear besides, a shadow or a white shut in somewhere; or a hole that's to be filled.
pub fn cut_out(img: RgbaImage, also: &[[f32; 2]]) -> Cutout {
    let img = to_work_on(img);
    let (w, h) = img.dimensions();
    let edge = || (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
    let clear = edge().filter(|(x, y)| img.get_pixel(*x, *y).0[3] < 24).count();
    let mut ground = Ground::Clear;
    let mut gone = vec![false; (w * h) as usize];
    if clear * 8 < edge().count() {
        ground = match behind(&img) {
            Some(what) => {
                gone = what;
                Ground::Plain
            }
            None => Ground::Place,
        };
    }
    for [x, y] in also {
        let (x, y) = (((x * w as f32) as u32).min(w - 1), ((y * h as f32) as u32).min(h - 1));
        // (Where there's nothing of them, a click is on a hole that shouldn't be one.)
        if gone[(y * w + x) as usize] {
            fills(&mut gone, x, y, w, h);
        } else if img.get_pixel(x, y).0[3] >= 24 {
            clears(&img, &mut gone, x, y);
        }
    }
    let mut out = if gone.iter().any(|g| *g) { edged(&img, &gone) } else { img };
    if ground == Ground::Place {
        for (x, y, p) in out.enumerate_pixels_mut() {
            let from = |v: u32, n: u32| ((v as f32 + 0.5).min(n as f32 - v as f32 - 0.5) / (0.09 * n as f32)).clamp(0.0, 1.0);
            let k = soft(from(x, w)) * soft(from(y, h));
            p.0[3] = (p.0[3] as f32 * k).round() as u8;
        }
    }
    // Cut to them.
    let solid = |x: u32, y: u32| out.get_pixel(x, y).0[3] > 12;
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in (0..w).filter(|x| solid(*x, y)) {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    if x1 <= x0 || y1 <= y0 {
        (x0, y0, x1, y1) = (0, 0, w, h);
    }
    // (Where the picture itself cut them off, at the hip mostly, they go out softly.)
    if ground != Ground::Place {
        let along = |n: u32, on: &dyn Fn(u32) -> bool| (0..n).filter(|i| on(*i)).count() as f32;
        let (tw, th) = ((x1 - x0) as f32, (y1 - y0) as f32);
        let foot = y1 == h && along(w, &|x| solid(x, h - 1)) > 0.12 * tw;
        let left = x0 == 0 && along(h, &|y| solid(0, y)) > 0.12 * th;
        let right = x1 == w && along(h, &|y| solid(w - 1, y)) > 0.12 * th;
        if foot || left || right {
            for (x, y, p) in out.enumerate_pixels_mut() {
                let mut k = 1.0;
                if foot {
                    k *= soft((h - y) as f32 / (0.08 * th));
                }
                if left {
                    k *= soft((x + 1) as f32 / (0.07 * tw));
                }
                if right {
                    k *= soft((w - x) as f32 / (0.07 * tw));
                }
                p.0[3] = (p.0[3] as f32 * k).round() as u8;
            }
        }
    }
    let cut = image::imageops::crop_imm(&out, x0, y0, x1 - x0, y1 - y0).to_image();
    let part = [x0 as f32 / w as f32, y0 as f32 / h as f32, (x1 - x0) as f32 / w as f32, (y1 - y0) as f32 / h as f32];
    let img = smaller(cut, TALL, 2 * TALL);
    Cutout { face: face_of(&img, ground), img, ground, part }
}

fn soft(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// As big as a picture's worked on, at most: whoever keeps one to cut them out of again keeps it so.
pub fn to_work_on(img: RgbaImage) -> RgbaImage {
    smaller(img, WORKED, WORKED)
}

/// No taller than `tall`, nor wider than `wide`. (Its colours by how solid they are: what's clear has none to give to what's beside it.)
pub fn smaller(img: RgbaImage, tall: u32, wide: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let k = (tall as f32 / h as f32).min(wide as f32 / w as f32);
    if k >= 1.0 {
        return img;
    }
    let (nw, nh) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
    let mut by = img;
    for p in by.pixels_mut() {
        let a = p.0[3] as u32;
        for c in &mut p.0[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
    let mut by = image::imageops::resize(&by, nw, nh, image::imageops::FilterType::Triangle);
    for p in by.pixels_mut() {
        let a = p.0[3] as u32;
        for c in &mut p.0[..3] {
            *c = if a == 0 { 0 } else { ((*c as u32 * 255 + a / 2) / a).min(255) as u8 };
        }
    }
    by
}

/// The colours a little blurred, five by five: a ground's grain isn't an edge.
fn blurred(labs: &[Lab], w: usize, h: usize) -> Vec<Lab> {
    const K: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
    let mut across = vec![[0f32; 3]; labs.len()];
    for y in 0..h {
        for x in 0..w {
            let o = &mut across[y * w + x];
            for (n, k) in K.iter().enumerate() {
                let q = &labs[y * w + (x + n).saturating_sub(2).min(w - 1)];
                (0..3).for_each(|c| o[c] += k * q[c]);
            }
        }
    }
    let mut out = vec![[0f32; 3]; labs.len()];
    for y in 0..h {
        for (n, k) in K.iter().enumerate() {
            let from = (y + n).saturating_sub(2).min(h - 1) * w;
            for x in 0..w {
                let q = across[from + x];
                (0..3).for_each(|c| out[y * w + x][c] += k * q[c]);
            }
        }
    }
    out
}

/// Whoever's beside a pixel: left, right, over and under it.
fn beside_it(i: u32, w: u32, h: u32) -> impl Iterator<Item = u32> {
    let (x, y) = (i % w, i / w);
    [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)].into_iter().flatten()
}

/// What's behind somebody, where it's plain; nothing where it isn't.
fn behind(img: &RgbaImage) -> Option<Vec<bool>> {
    let (w, h) = img.dimensions();
    let (fw, fh) = (w as f32, h as f32);
    let labs: Vec<Lab> = img.pixels().map(lab).collect();
    let soft = blurred(&labs, w as usize, h as usize);
    // Its edge, but for the foot: that's where they stand.
    let step = ((w + h) / 700).max(1) as usize;
    let mut seen: Vec<(f32, f32, Lab)> = Vec::new();
    for d in [0, (w.min(h) / 100).max(1)].into_iter().filter(|d| 2 * d < w.min(h)) {
        seen.extend((0..w).step_by(step).map(|x| (x, d)).chain((0..h * 9 / 10).step_by(step).flat_map(|y| [(d, y), (w - 1 - d, y)])).map(|(x, y)| (x as f32 / fw, y as f32 / fh, soft[(y * w + x) as usize])));
    }
    // The commonest colour there: an arm or a coat that reaches the edge isn't it. What's about like that is where the shade's looked for first.
    let common = seen.iter().step_by(7).max_by_key(|(_, _, c)| seen.iter().step_by(3).filter(|(_, _, q)| off(c, q) < 7.0).count())?.2;
    let first: Vec<_> = seen.iter().filter(|(_, _, c)| off(c, &common) < 14.0).copied().collect();
    if first.len() * 20 < seen.len() * 9 {
        return None;
    }
    let (mut shade, mut rough) = Shade::through(&first)?;
    let mut gone = Vec::new();
    for _ in 0..3 {
        if rough > 2.2 {
            return None;
        }
        gone = followed(&labs, &soft, &shade, rough, w, h);
        // (And once more by all of it that's in view: from the edge alone there's no telling how light it is in the middle.)
        let step = (gone.len() / 24_000).max(1);
        let all: Vec<_> = (0..gone.len()).step_by(step).filter(|i| gone[*i]).map(|i| ((i as u32 % w) as f32 / fw, (i as u32 / w) as f32 / fh, soft[i])).collect();
        (shade, rough) = Shade::through(&all)?;
    }
    let of_the_edge = seen.iter().filter(|(x, y, _)| gone[((y * fh) as u32).min(h - 1) as usize * w as usize + ((x * fw) as u32).min(w - 1) as usize]).count();
    if of_the_edge * 2 < seen.len() {
        return None;
    }
    gaps(&mut gone, &labs, &soft, &shade, rough, w, h);
    let c = shade.at(0.5, 0.3);
    let colour = c[1].hypot(c[2]);
    if colour > 6.0 {
        shut_in(&mut gone, &soft, w, h, (0.4 * colour).min(6.5) + rough);
    }
    specks(&mut gone, w, h);
    let share = gone.iter().filter(|g| **g).count() as f32 / gone.len() as f32;
    (0.05..0.94).contains(&share).then_some(gone)
}

/// The ground, followed from the picture's edge inwards: first what's just as it's to be there; then what's a little off that, or a shadow on it, as far as it changes slowly, and only where it goes over into the ground
/// round about (a sleeve that's nearly the wall's colour has an edge nearly everywhere, however little of one).
fn followed(labs: &[Lab], soft: &[Lab], shade: &Shade, rough: f32, w: u32, h: u32) -> Vec<bool> {
    let (fw, fh) = (w as f32, h as f32);
    // (On a dark ground a coat's never far from it, and no shadow's seen.)
    let dark = shade.at(0.5, 0.2)[0] < 34.0;
    let step = 1.3 + rough;
    let cap = if dark { 3.0 + 1.5 * rough } else { 4.5 + 2.0 * rough };
    let just = if dark { cap } else { 2.4 + 1.5 * rough };
    // How well each place fits: 0 just so, 1 a little off, 2 it doesn't.
    let mut fits: Vec<u8> = soft
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let g = shade.at((i as u32 % w) as f32 / fw, (i as u32 / w) as f32 / fh);
            let d = off(c, &g);
            let k = c[0] / g[0].max(1.0);
            let shadow = !dark && (0.55..1.0).contains(&k) && (c[1] - g[1] * k).hypot(c[2] - g[2] * k) < 2.6 + rough;
            if d < just { 0 } else { if d < cap || shadow { 1 } else { 2 } }
        })
        .collect();
    strands(labs, soft, &mut fits, 3.2 + 3.5 * rough, w, h);
    let mut gone = vec![false; soft.len()];
    // (What it's like there, a little behind what it is: on a slope that's too steep it falls back too far.)
    let mut like = soft.to_vec();
    let mut on = |next: &mut std::collections::VecDeque<u32>, gone: &mut [bool], most: u8| {
        while let Some(i) = next.pop_front() {
            let was = like[i as usize];
            for j in beside_it(i, w, h) {
                let b = j as usize;
                if !gone[b] && fits[b] <= most && off(&soft[b], &was) < step {
                    gone[b] = true;
                    like[b] = std::array::from_fn(|c| was[c] + 0.2 * (soft[b][c] - was[c]));
                    next.push_back(j);
                }
            }
        }
    };
    let mut next: std::collections::VecDeque<u32> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).filter(|i| fits[*i as usize] == 0).collect();
    next.iter().for_each(|i| gone[*i as usize] = true);
    on(&mut next, &mut gone, 0);
    let first = gone.clone();
    let mut next = (0..gone.len() as u32).filter(|i| first[*i as usize] && beside_it(*i, w, h).any(|j| !first[j as usize])).collect();
    on(&mut next, &mut gone, 1);
    theirs_after_all(&first, &mut gone, w, h);
    // Into somebody it gets through a gap of a few pixels, where they're of its colour: what hangs on the rest of it by no more than that is theirs.
    let mut deep: Vec<u8> = gone.iter().map(|g| if *g { 9 } else { 0 }).collect();
    let mut now: Vec<u32> = (0..gone.len() as u32).filter(|i| !gone[*i as usize]).collect();
    for d in 1..=4u8 {
        let mut then = Vec::new();
        for i in now {
            for j in beside_it(i, w, h).filter(|j| deep[*j as usize] == 9).collect::<Vec<_>>() {
                deep[j as usize] = d;
                then.push(j);
            }
        }
        now = then;
    }
    let mut kept = vec![false; gone.len()];
    let mut next: Vec<u32> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).filter(|i| deep[*i as usize] == 9).collect();
    next.iter().for_each(|i| kept[*i as usize] = true);
    let mut rim = Vec::new();
    while let Some(i) = next.pop() {
        for j in beside_it(i, w, h) {
            if !kept[j as usize] && gone[j as usize] {
                kept[j as usize] = true;
                if deep[j as usize] == 9 { next.push(j) } else { rim.push(j) }
            }
        }
    }
    // (As far as the gaps between somebody's hair.) And right up to them: so near their edge the blur had stopped it.
    let near = (rough * 3.0 + 5.0).min(8.0);
    for n in 0..16 {
        let mut then = Vec::new();
        for i in rim {
            for j in beside_it(i, w, h) {
                let b = j as usize;
                if !kept[b] && (gone[b] && n < 10 || n >= 10 && off(&labs[b], &like[i as usize]) < near) {
                    if !gone[b] {
                        like[b] = like[i as usize];
                    }
                    kept[b] = true;
                    then.push(j);
                }
            }
        }
        rim = then;
        if n == 9 {
            rim = (0..kept.len() as u32).filter(|i| kept[*i as usize] && beside_it(*i, w, h).any(|j| !kept[j as usize])).collect();
        }
    }
    kept
}

/// Hair by the strand, and an edge that's a fine line: the blur has made ground of it. What's off from the ground round about by its own sharp colour, and is more than a grain of it, doesn't fit.
fn strands(labs: &[Lab], soft: &[Lab], fits: &mut [u8], least: f32, w: u32, h: u32) {
    const R: usize = 9;
    const NEAR: usize = 5;
    let (w_, h_) = (w as usize, h as usize);
    // (Sums over all that's up and left of each place: the ground's mean round about it, of what fits.)
    let mut sum = vec![[0f64; 4]; (w_ + 1) * (h_ + 1)];
    for y in 0..h_ {
        let mut row = [0f64; 4];
        for x in 0..w_ {
            let i = y * w_ + x;
            if fits[i] < 2 {
                (0..3).for_each(|c| row[c] += soft[i][c] as f64);
                row[3] += 1.0;
            }
            sum[(y + 1) * (w_ + 1) + x + 1] = std::array::from_fn(|c| sum[y * (w_ + 1) + x + 1][c] + row[c]);
        }
    }
    // (Not right beside what doesn't fit by the blur too: that's an edge's own blur, not a hair.)
    let mut by: Vec<bool> = fits.iter().map(|f| *f == 2).collect();
    let mut now: Vec<u32> = (0..by.len() as u32).filter(|i| by[*i as usize]).collect();
    for _ in 0..NEAR {
        let mut then = Vec::new();
        for i in now {
            for j in beside_it(i, w, h) {
                if !by[j as usize] {
                    by[j as usize] = true;
                    then.push(j);
                }
            }
        }
        now = then;
    }
    let is: Vec<bool> = (0..labs.len())
        .map(|i| {
            if by[i] {
                return false;
            }
            let (x, y) = (i % w_, i / w_);
            let (x0, y0, x1, y1) = (x.saturating_sub(R), y.saturating_sub(R), (x + R + 1).min(w_), (y + R + 1).min(h_));
            let q: [f64; 4] = std::array::from_fn(|c| sum[y1 * (w_ + 1) + x1][c] - sum[y0 * (w_ + 1) + x1][c] - sum[y1 * (w_ + 1) + x0][c] + sum[y0 * (w_ + 1) + x0][c]);
            q[3] > 0.0 && off(&labs[i], &std::array::from_fn(|c| (q[c] / q[3]) as f32)) > least
        })
        .collect();
    let mut seen = vec![false; is.len()];
    for from in 0..is.len() {
        if seen[from] || !is[from] {
            continue;
        }
        seen[from] = true;
        let mut piece = vec![from as u32];
        let mut k = 0;
        while k < piece.len() {
            let (x, y) = ((piece[k] % w) as i32, (piece[k] / w) as i32);
            for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
                let (a, b) = (x + dx, y + dy);
                if a >= 0 && b >= 0 && a < w as i32 && b < h as i32 {
                    let j = (b as u32 * w + a as u32) as usize;
                    if is[j] && !seen[j] {
                        seen[j] = true;
                        piece.push(j as u32);
                    }
                }
            }
            k += 1;
        }
        if piece.len() >= 14 {
            piece.iter().for_each(|i| fits[*i as usize] = 2);
        }
    }
}

/// Of what's a little off the ground (all of `gone` that isn't in `first`), each piece by itself: where most of its rim is an edge with the ground just across it, or hardly any of it goes over into the ground, it's a piece
/// of somebody, and stays.
fn theirs_after_all(first: &[bool], gone: &mut [bool], w: u32, h: u32) {
    // How far the ground is from what's neither, through that: an edge is a few pixels wide.
    let mut over = vec![0u8; gone.len()];
    let mut now: Vec<u32> = (0..gone.len() as u32).filter(|i| !gone[*i as usize] && beside_it(*i, w, h).any(|j| first[j as usize])).collect();
    now.iter().for_each(|i| over[*i as usize] = 1);
    for d in 2..=9u8 {
        let mut then = Vec::new();
        for i in now {
            for j in beside_it(i, w, h) {
                if !gone[j as usize] && over[j as usize] == 0 {
                    over[j as usize] = d;
                    then.push(j);
                }
            }
        }
        now = then;
    }
    let mut seen = first.to_vec();
    for from in 0..gone.len() {
        if seen[from] || !gone[from] {
            continue;
        }
        seen[from] = true;
        let mut piece = vec![from as u32];
        let (mut k, mut into, mut edge, mut rim) = (0, 0usize, 0usize, 0usize);
        while k < piece.len() {
            let (mut a, mut b, mut c) = (false, false, false);
            for j in beside_it(piece[k], w, h).map(|j| j as usize) {
                if first[j] {
                    a = true;
                } else if !gone[j] {
                    c = true;
                    b |= over[j] > 0;
                } else if !seen[j] {
                    seen[j] = true;
                    piece.push(j as u32);
                }
            }
            into += a as usize;
            edge += (b && !a) as usize;
            rim += (a || c) as usize;
            k += 1;
        }
        if into * 2 < edge * 3 || into * 8 < rim {
            piece.iter().for_each(|i| gone[*i as usize] = false);
        }
    }
}

/// The room between an arm and a hip, or between two curls: as plain as what's behind them, just its colour there, and with an edge all round it. That's no shirt: a painted one has light and shade on it, and what's beside
/// a place that happens to be just so is nearly so. (Of the 73 figures here not one had a piece of a white ground's own white in them, and 65 had room to see through.) But somebody who's all flat colours, as a cartoon is,
/// has white and black as plain as the paper: on a ground like that theirs stays, till it's clicked.
fn gaps(gone: &mut [bool], labs: &[Lab], soft: &[Lab], shade: &Shade, rough: f32, w: u32, h: u32) {
    let c = shade.at(0.5, 0.3);
    if !(25.0..94.0).contains(&c[0]) && c[1].hypot(c[2]) < 4.0 && all_flat(gone, labs, w, h) {
        return;
    }
    let (fw, fh) = (w as f32, h as f32);
    let far = |i: usize| shade.at((i as u32 % w) as f32 / fw, (i as u32 / w) as f32 / fh);
    let just = 0.7 + 0.9 * rough;
    // (By what's plainly ground: right beside somebody the blur has some of them in it.)
    let round = About::of(w, h, &|i| gone[i] && off(&soft[i], &far(i)) < just + 1.0, &|i| std::array::from_fn(|c| soft[i][c] - far(i)[c]), true);
    let there = |i: usize| -> Lab {
        let (g, d) = (far(i), round.at(i as u32 % w, i as u32 / w).unwrap_or_default());
        std::array::from_fn(|c| g[c] + d[c])
    };
    // How far each place is from what's to be there. (Behind somebody a shade can't be known as well as beside them: where there is one, a hole may be a little off all over, by the same.)
    let away: Vec<Lab> = (0..gone.len()).map(|i| if gone[i] { [0.0; 3] } else { let g = there(i); std::array::from_fn(|c| soft[i][c] - g[c]) }).collect();
    let (top, foot, side) = (shade.at(0.5, 0.0), shade.at(0.5, 1.0), shade.at(0.0, 0.5));
    let shaded = rough > 0.25 || off(&top, &foot) > 2.0 || off(&side, &c) > 2.0;
    let some = if shaded { just + 2.8 } else { just };
    let black = c[0] < 25.0 && c[1].hypot(c[2]) < 4.0;
    let is = |i: usize, gone: &[bool]| !gone[i] && off(&away[i], &[0.0; 3]) < some;
    let least = ((w * h) as usize / 60_000).max(20);
    let mut seen = vec![false; gone.len()];
    // (Which piece last looked at a place from outside it.)
    let mut by = vec![0u32; gone.len()];
    let mut n = 0;
    for from in 0..gone.len() {
        if seen[from] || !is(from, gone) {
            continue;
        }
        seen[from] = true;
        n += 1;
        by[from] = n;
        let mut piece = vec![from as u32];
        let mut k = 0;
        while k < piece.len() {
            for j in beside_it(piece[k], w, h).map(|j| j as usize).filter(|j| is(*j, gone)) {
                if !seen[j] {
                    seen[j] = true;
                    by[j] = n;
                    piece.push(j as u32);
                }
            }
            k += 1;
        }
        // (A hole in somebody's coat is worse than a scrap of the ground that's left: a small one has to be just so, and black on black has to be big.)
        let big = piece.len() > (w * h) as usize / 1_000;
        if piece.len() < least || black && !big {
            continue;
        }
        // It's all alike, or changes as slowly as what's behind them does.
        let lies = Plane::through(piece.iter().map(|i| ((i % w) as f32, (i / w) as f32, away[*i as usize])));
        let from = |i: u32| off(&away[i as usize], &lies.at((i % w) as f32, (i / w) as f32));
        if shaded && piece.iter().filter(|i| if big { from(**i) < just } else { off(&away[**i as usize], &[0.0; 3]) < just }).count() * 10 < piece.len() * 8 {
            continue;
        }
        // Five pixels off it, past the blur of an edge, or eight, past a string too: is it another thing there?
        let sharp = |rim: &[u32]| {
            let (mut sharp, mut all) = (0usize, 0usize);
            for d in rim.iter().map(|i| from(*i)).filter(|d| *d >= just) {
                all += 1;
                sharp += usize::from(d > just + 3.0);
            }
            sharp * 20 >= all * if big { 14 } else { 18 }
        };
        let mut edge = false;
        let mut rim = piece.clone();
        for d in 1..=8 {
            let mut then = Vec::new();
            for i in rim {
                for j in beside_it(i, w, h) {
                    if by[j as usize] != n && !gone[j as usize] {
                        by[j as usize] = n;
                        then.push(j);
                    }
                }
            }
            rim = then;
            edge |= (d == 5 || d == 8) && sharp(&rim);
        }
        if !edge {
            continue;
        }
        // And right up to them.
        let near = (rough * 3.0 + 5.0).min(8.0);
        piece.iter().for_each(|i| gone[*i as usize] = true);
        for _ in 0..5 {
            let mut then = Vec::new();
            for i in piece {
                for j in beside_it(i, w, h).map(|j| j as usize) {
                    if !gone[j] && off(&{ let (g, d) = (there(j), lies.at((j as u32 % w) as f32, (j as u32 / w) as f32)); std::array::from_fn(|c| g[c] + d[c]) }, &labs[j]) < near {
                        gone[j] = true;
                        then.push(j as u32);
                    }
                }
            }
            piece = then;
        }
    }
}

/// A colour that changes evenly over a piece.
struct Plane {
    mid: (f32, f32, Lab),
    slope: [Lab; 2],
}

impl Plane {
    fn through(all: impl Iterator<Item = (f32, f32, Lab)> + Clone) -> Plane {
        let (mut n, mut mid) = (0f32, (0f32, 0f32, [0f32; 3]));
        for (x, y, c) in all.clone() {
            n += 1.0;
            mid = (mid.0 + x, mid.1 + y, std::array::from_fn(|k| mid.2[k] + c[k]));
        }
        let mid = (mid.0 / n, mid.1 / n, mid.2.map(|v| v / n));
        let (mut xx, mut xy, mut yy, mut xc, mut yc) = (0f32, 0f32, 0f32, [0f32; 3], [0f32; 3]);
        for (x, y, c) in all {
            let (x, y) = (x - mid.0, y - mid.1);
            (xx, xy, yy) = (xx + x * x, xy + x * y, yy + y * y);
            (0..3).for_each(|k| (xc[k], yc[k]) = (xc[k] + x * (c[k] - mid.2[k]), yc[k] + y * (c[k] - mid.2[k])));
        }
        // (A line of a piece says nothing of what's across it.)
        let some = 9.0 * n;
        let whole = (xx + some) * (yy + some) - xy * xy;
        Plane { mid, slope: [std::array::from_fn(|k| (xc[k] * (yy + some) - yc[k] * xy) / whole), std::array::from_fn(|k| (yc[k] * (xx + some) - xc[k] * xy) / whole)] }
    }

    fn at(&self, x: f32, y: f32) -> Lab {
        std::array::from_fn(|k| self.mid.2[k] + self.slope[0][k] * (x - self.mid.0) + self.slope[1][k] * (y - self.mid.1))
    }
}

/// Whether somebody's drawn in flat colours: one cell in seven of them is all one colour. (Of the painted ones here, one in fifty at the most.)
fn all_flat(gone: &[bool], labs: &[Lab], w: u32, h: u32) -> bool {
    const N: u32 = 12;
    let (mut flat, mut all) = (0usize, 0usize);
    for (x, y) in (0..h / N).flat_map(|y| (0..w / N).map(move |x| (x * N, y * N))) {
        let of = || (0..N * N).map(|k| ((y + k / N) * w + x + k % N) as usize);
        if of().any(|i| gone[i]) {
            continue;
        }
        let mean: Lab = std::array::from_fn(|c| of().map(|i| labs[i][c]).sum::<f32>() / (N * N) as f32);
        if mean[0] > 25.0 {
            all += 1;
            flat += usize::from(of().map(|i| off(&labs[i], &mean)).sum::<f32>() < 0.3 * (N * N) as f32);
        }
    }
    flat * 7 > all
}

/// What's shut in, where the ground's of a colour of its own (green, blue): nobody wears exactly that, as it is nearest to them there.
fn shut_in(gone: &mut [bool], soft: &[Lab], w: u32, h: u32, near: f32) {
    let outside = About::of(w, h, &|i| gone[i], &|i| soft[i], true);
    let is: Vec<bool> = (0..gone.len()).map(|i| !gone[i] && outside.at(i as u32 % w, i as u32 / w).is_some_and(|g| off(&g, &soft[i]) < near)).collect();
    let mut seen = vec![false; gone.len()];
    for from in 0..gone.len() {
        if seen[from] || !is[from] {
            continue;
        }
        seen[from] = true;
        let mut piece = vec![from as u32];
        let mut k = 0;
        while k < piece.len() {
            for j in beside_it(piece[k], w, h) {
                if is[j as usize] && !seen[j as usize] {
                    seen[j as usize] = true;
                    piece.push(j);
                }
            }
            k += 1;
        }
        if piece.len() >= 24 {
            piece.iter().for_each(|i| gone[*i as usize] = true);
        }
    }
}

/// Bits of the ground that were left standing by themselves are none of them; nor are pinholes in somebody.
fn specks(gone: &mut [bool], w: u32, h: u32) {
    let small = (w * h) as usize / 900;
    let mut met = vec![false; gone.len()];
    for from in 0..gone.len() {
        if met[from] {
            continue;
        }
        let what = gone[from];
        let mut all = vec![from as u32];
        met[from] = true;
        let mut k = 0;
        while k < all.len() {
            let i = all[k];
            k += 1;
            let (x, y) = (i % w, i / w);
            for j in [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)].into_iter().flatten() {
                if !met[j as usize] && gone[j as usize] == what {
                    met[j as usize] = true;
                    all.push(j);
                }
            }
        }
        if all.len() < if what { 12 } else { small } {
            all.iter().for_each(|i| gone[*i as usize] = !what);
        }
    }
}

/// A hole somebody clicked on is theirs after all (a white shirt that was as plain as the paper). What's all round them isn't a hole.
fn fills(gone: &mut [bool], x: u32, y: u32, w: u32, h: u32) {
    let mut met = vec![false; gone.len()];
    let mut piece = vec![y * w + x];
    met[piece[0] as usize] = true;
    let mut k = 0;
    while k < piece.len() {
        let (x, y) = (piece[k] % w, piece[k] / w);
        if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
            return;
        }
        for j in beside_it(piece[k], w, h) {
            if gone[j as usize] && !met[j as usize] {
                met[j as usize] = true;
                piece.push(j);
            }
        }
        k += 1;
    }
    piece.iter().for_each(|i| gone[*i as usize] = false);
}

/// A place somebody clicked on is none of them: that, and what's of its colour on from there. And where more of just that colour is shut in close by the ground, it goes too: a click between two curls is meant for all of
/// them.
fn clears(img: &RgbaImage, gone: &mut [bool], x: u32, y: u32) {
    let (w, h) = img.dimensions();
    let mut mid = [0f32; 3];
    let mut n = 0.0;
    for (i, j) in (-2..=2).flat_map(|i| (-2..=2).map(move |j| (i, j))) {
        let (a, b) = (x as i32 + i, y as i32 + j);
        if a >= 0 && b >= 0 && a < w as i32 && b < h as i32 {
            let c = lab(img.get_pixel(a as u32, b as u32));
            (0..3).for_each(|k| mid[k] += c[k]);
            n += 1.0;
        }
    }
    let mid = mid.map(|v| v / n);
    let far: Vec<f32> = img.pixels().map(|p| off(&lab(p), &mid)).collect();
    // All that's on from a place and less off than that.
    let from_there = |from: u32, less: f32, met: &mut [bool]| {
        met[from as usize] = true;
        let mut piece = vec![from];
        let mut k = 0;
        while k < piece.len() {
            for j in beside_it(piece[k], w, h) {
                if !met[j as usize] && far[j as usize] < less {
                    met[j as usize] = true;
                    piece.push(j);
                }
            }
            k += 1;
        }
        piece
    };
    let mut met = vec![false; gone.len()];
    from_there(y * w + x, 6.0, &mut met).iter().for_each(|i| gone[*i as usize] = true);
    // (Close by: as far as a curl's wide.)
    let close = (h / 36).max(6);
    let mut by = gone.to_vec();
    let mut now: Vec<u32> = (0..by.len() as u32).filter(|i| by[*i as usize]).collect();
    for _ in 0..close {
        let mut then = Vec::new();
        for i in now {
            for j in beside_it(i, w, h) {
                if !by[j as usize] {
                    by[j as usize] = true;
                    then.push(j);
                }
            }
        }
        now = then;
    }
    let mut met = gone.to_vec();
    for from in 0..gone.len() as u32 {
        if !met[from as usize] && far[from as usize] < 2.5 {
            let piece = from_there(from, 2.5, &mut met);
            if (12..(w * h) as usize / 80).contains(&piece.len()) && piece.iter().any(|i| by[*i as usize]) {
                piece.iter().for_each(|i| gone[*i as usize] = true);
            }
        }
    }
}

/// The picture without what's gone, soft where they meet: a pixel at somebody's edge is part them and part what was behind them, and only what's theirs of it stays (no light rim round them, and no green in
/// their hair).
fn edged(img: &RgbaImage, gone: &[bool]) -> RgbaImage {
    let (w, h) = img.dimensions();
    // How deep in somebody each is, up to five.
    let mut deep: Vec<u8> = gone.iter().map(|g| if *g { 0 } else { 5 }).collect();
    let mut now: Vec<u32> = (0..gone.len() as u32).filter(|i| gone[*i as usize]).collect();
    for d in 1..5u8 {
        let mut next = Vec::new();
        for i in now {
            for j in beside_it(i, w, h) {
                if deep[j as usize] > d {
                    deep[j as usize] = d;
                    next.push(j);
                }
            }
        }
        now = next;
    }
    let rgb = |i: usize| -> [f32; 3] { std::array::from_fn(|k| img.as_raw()[i * 4 + k] as f32) };
    if let Some(out) = off_a_screen(img, gone, &rgb) {
        return out;
    }
    let about = About::of(w, h, &|i| deep[i] >= 5, &rgb, false);
    let mut out = img.clone();
    for (i, p) in out.pixels_mut().enumerate() {
        let d = deep[i];
        if d == 0 {
            p.0 = [0; 4];
        }
        if !(1..=4).contains(&d) {
            continue;
        }
        let (x, y) = ((i as u32 % w) as i32, (i as u32 / w) as i32);
        // What's behind them there, and what they are a little further in; or, of a loose hair, what they are round about; or, of what's thin and by itself, what's least like the ground.
        let (mut b, mut bn) = ([0f32; 3], 0f32);
        let mut inner: Option<(i32, [f32; 3])> = None;
        let mut around: Vec<[f32; 3]> = Vec::new();
        for (dx, dy) in (-5i32..=5).flat_map(|dx| (-5i32..=5).map(move |dy| (dx, dy))) {
            let (a, c) = (x + dx, y + dy);
            if a < 0 || c < 0 || a >= w as i32 || c >= h as i32 {
                continue;
            }
            let j = (c as u32 * w + a as u32) as usize;
            let far = dx * dx + dy * dy;
            if deep[j] == 0 {
                let k = 1.0 / (1.0 + far as f32);
                let q = rgb(j);
                (0..3).for_each(|n| b[n] += q[n] * k);
                bn += k;
            } else {
                if deep[j] >= 5 && inner.is_none_or(|(f, _)| far < f) {
                    inner = Some((far, rgb(j)));
                }
                if far <= 8 {
                    around.push(rgb(j));
                }
            }
        }
        if bn == 0.0 {
            continue;
        }
        let b = b.map(|v| v / bn);
        let apart = |q: &[f32; 3]| (0..3).map(|n| (q[n] - b[n]).powi(2)).sum::<f32>().sqrt();
        let wide = about.at(x as u32, y as u32);
        let f = inner.map(|(_, q)| q).or(wide.filter(|q| apart(q) > 40.0)).or_else(|| around.into_iter().max_by(|p, q| apart(p).total_cmp(&apart(q)))).unwrap_or(b);
        let all = apart(&f);
        let c = rgb(i);
        // (The surer the further they are from the ground: white on white goes by how deep it is.)
        let sure = soft((all - 25.0) / 55.0);
        let least = [0.0, 0.0, 0.45, 0.85, 1.0][d as usize] * (1.0 - sure) + [0.0, 0.0, 0.0, 0.0, 0.45][d as usize] * sure;
        let k = if all < 9.0 { [0.0, 0.4, 0.75, 0.95, 1.0][d as usize] } else { ((apart(&c) - 3.0) / (all - 3.0)).clamp(0.0, 1.0).max(least) };
        let mut own: [f32; 3] = if k < 0.03 { f } else { std::array::from_fn(|n| ((c[n] - (1.0 - k) * b[n]) / k).clamp(0.0, 255.0)) };
        // (What's more of the ground's own colour than they are further in is the ground's light on them.)
        let grey = |q: &[f32; 3]| (q[0] + q[1] + q[2]) / 3.0;
        let of: [f32; 3] = std::array::from_fn(|n| b[n] - grey(&b));
        let long = of.iter().map(|v| v * v).sum::<f32>().sqrt();
        if long > 30.0 {
            let much = |q: &[f32; 3]| (0..3).map(|n| (q[n] - grey(q)) * of[n] / long).sum::<f32>();
            let over = much(&own) - much(&wide.unwrap_or(f)).max(much(&f).min(0.0)).max(0.0) - 5.0;
            if over > 0.0 {
                own = std::array::from_fn(|n| (own[n] - over * of[n] / long).clamp(0.0, 255.0));
            }
        }
        p.0 = [own[0].round() as u8, own[1].round() as u8, own[2].round() as u8, (p.0[3] as f32 * k).round() as u8];
    }
    out
}

/// Off a green or a blue screen: how much of a pixel near their edge is the screen's is read off its colour, against what they are themselves round about, further in. (So fine hair comes off it whole, and the green
/// between two curls goes.) Nothing where the ground isn't one.
fn off_a_screen(img: &RgbaImage, gone: &[bool], rgb: &dyn Fn(usize) -> [f32; 3]) -> Option<RgbaImage> {
    const DEEP: u8 = 16;
    let (w, h) = img.dimensions();
    let (mut g, mut n) = ([0f32; 3], 0f32);
    for i in (0..gone.len()).step_by(7).filter(|i| gone[*i]) {
        let q = rgb(i);
        (0..3).for_each(|c| g[c] += q[c]);
        n += 1.0;
    }
    let g = g.map(|v| v / n.max(1.0));
    let grey = |q: &[f32; 3]| (q[0] + q[1] + q[2]) / 3.0;
    let way: [f32; 3] = std::array::from_fn(|c| g[c] - grey(&g));
    let long = way.iter().map(|v| v * v).sum::<f32>().sqrt();
    if n < 1.0 || long < 90.0 {
        return None;
    }
    let much = |q: &[f32; 3]| (0..3).map(|c| (q[c] - grey(q)) * way[c]).sum::<f32>() / long;
    let mut deep: Vec<u8> = gone.iter().map(|g| if *g { 0 } else { DEEP }).collect();
    let mut now: Vec<u32> = (0..gone.len() as u32).filter(|i| gone[*i as usize]).collect();
    for d in 1..DEEP {
        let mut then = Vec::new();
        for i in now {
            for j in beside_it(i, w, h) {
                if deep[j as usize] > d {
                    deep[j as usize] = d;
                    then.push(j);
                }
            }
        }
        now = then;
    }
    let outside = About::of(w, h, &|i| gone[i], rgb, true);
    // (How much of that colour there is in them by themselves: a green visor's rim is a visor's. The most of it round about.)
    let own = About::of(w, h, &|i| deep[i] >= DEEP, &|i| [much(&rgb(i)), 0.0, 0.0], true);
    let mut out = img.clone();
    for (i, p) in out.pixels_mut().enumerate() {
        let d = deep[i];
        if d == 0 {
            p.0 = [0; 4];
        }
        if !(1..DEEP).contains(&d) {
            continue;
        }
        let (x, y) = (i as u32 % w, i as u32 / w);
        let b = outside.at(x, y).unwrap_or(g);
        let mine = own.most(x, y).unwrap_or(0.0);
        let c = rgb(i);
        let share = ((much(&c) - mine - 3.0) / (much(&b) - mine - 3.0).max(20.0)).clamp(0.0, 1.0) * (1.0 - soft((d as f32 - 9.0) / 7.0));
        let k = 1.0 - share;
        let mut q: [f32; 3] = if k < 0.04 { c } else { std::array::from_fn(|n| ((c[n] - share * b[n]) / k).clamp(0.0, 255.0)) };
        let over = much(&q) - mine.max(0.0) - 3.0;
        if over > 0.0 {
            q = std::array::from_fn(|n| (q[n] - over * way[n] / long).clamp(0.0, 255.0));
        }
        // (An edge that's all theirs by its colour is cut by the pixel: a little softer.)
        let k = if d == 1 { k.min(0.75) } else { k };
        p.0 = [q[0].round() as u8, q[1].round() as u8, q[2].round() as u8, (p.0[3] as f32 * k).round() as u8];
    }
    Some(out)
}

/// What the ones that count are like round about each place: a coarse picture of it, sixteen pixels to one.
struct About {
    of: Vec<Option<[f32; 3]>>,
    w: usize,
}

impl About {
    const EACH: usize = 16;

    /// (`all`: where there are none of them round about, what they're like nearest to it.)
    fn of(w: u32, h: u32, counts: &dyn Fn(usize) -> bool, what: &dyn Fn(usize) -> [f32; 3], all: bool) -> About {
        let (cw, ch) = ((w as usize).div_ceil(Self::EACH), (h as usize).div_ceil(Self::EACH));
        let mut sum = vec![([0f32; 3], 0f32); cw * ch];
        for i in (0..(w * h) as usize).filter(|i| counts(*i)) {
            let c = (i / w as usize) / Self::EACH * cw + (i % w as usize) / Self::EACH;
            let q = what(i);
            (0..3).for_each(|n| sum[c].0[n] += q[n]);
            sum[c].1 += 1.0;
        }
        let beside = |c: usize, r: i32| {
            let (x, y) = ((c % cw) as i32, (c / cw) as i32);
            (-r..=r).flat_map(move |dx| (-r..=r).map(move |dy| (dx, dy))).filter_map(move |(dx, dy)| {
                let (a, b) = (x + dx, y + dy);
                (a >= 0 && b >= 0 && a < cw as i32 && b < ch as i32).then(|| (b as usize * cw + a as usize, 1.0 / (1.0 + (dx * dx + dy * dy) as f32)))
            })
        };
        let mut of: Vec<Option<[f32; 3]>> = (0..cw * ch)
            .map(|c| {
                let (mut q, mut n) = ([0f32; 3], 0f32);
                for (o, k) in beside(c, 2) {
                    (0..3).for_each(|i| q[i] += sum[o].0[i] * k);
                    n += sum[o].1 * k;
                }
                (n > 6.0).then(|| q.map(|v| v / n))
            })
            .collect();
        while all && of.iter().any(Option::is_none) && of.iter().any(Option::is_some) {
            let was = of.clone();
            for c in (0..of.len()).filter(|c| was[*c].is_none()) {
                let (mut q, mut n) = ([0f32; 3], 0f32);
                for (v, k) in beside(c, 1).filter_map(|(o, k)| Some((was[o]?, k))) {
                    (0..3).for_each(|i| q[i] += v[i] * k);
                    n += k;
                }
                of[c] = (n > 0.0).then(|| q.map(|v| v / n));
            }
        }
        About { of, w: cw }
    }

    fn at(&self, x: u32, y: u32) -> Option<[f32; 3]> {
        self.of[y as usize / Self::EACH * self.w + x as usize / Self::EACH]
    }

    /// The most there is of the first of the three in the nine nearest.
    fn most(&self, x: u32, y: u32) -> Option<f32> {
        let (x, y) = ((x as usize / Self::EACH) as i32, (y as usize / Self::EACH) as i32);
        let h = (self.of.len() / self.w) as i32;
        (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy))).filter(|(a, b)| *a >= 0 && *b >= 0 && *a < self.w as i32 && *b < h).filter_map(|(a, b)| self.of[b as usize * self.w + a as usize]).map(|q| q[0]).reduce(f32::max)
    }
}

/// How far down somebody's neck is, where they're seen from head to toe: they're narrowest there, between a head and shoulders that are wider than it. Nothing where it doesn't show.
fn neck_of(img: &RgbaImage) -> Option<f32> {
    let (w, h) = img.dimensions();
    let some = (h / 120).max(1) as usize;
    let across: Vec<f32> = (0..h).map(|y| (0..w).filter(|x| img.get_pixel(*x, y).0[3] > 127).count() as f32).collect();
    let across: Vec<f32> = (0..across.len()).map(|y| across[y.saturating_sub(some)..(y + some + 1).min(across.len())].iter().sum::<f32>() / ((y + some + 1).min(across.len()) - y.saturating_sub(some)) as f32).collect();
    let most = |r: std::ops::Range<usize>| across[r].iter().copied().fold(0.0, f32::max);
    let (deep, at) = (h as usize / 20..h as usize * 3 / 10)
        .map(|y| {
            let (head, shoulders) = (most(0..y), most(y..(y * 11 / 5).min(across.len())));
            (if shoulders < 1.15 * head { 0.0 } else { head / across[y].max(1.0) }, y)
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    (deep > 1.25).then(|| at as f32 / h as f32)
}

/// A guess at where somebody's face is: high up, in the middle of what's there; as wide as it is on somebody who's seen whole, or to the waist, or to the shoulders.
fn face_of(img: &RgbaImage, ground: Ground) -> [f32; 4] {
    let (w, h) = (img.width() as f32, img.height() as f32);
    if ground == Ground::Place {
        // (Nothing of them stands over the ring: what's round them would, too.)
        return [0.5, (0.42 * w / h).clamp(0.25, 0.42), (0.78 * w / h).min(0.78), 1.0];
    }
    let slim = (h / w).clamp(0.8, 2.2);
    let mut wide = 0.36 + (2.2 - slim).max(0.0) / 1.4 * 0.44;
    let mut down = (0.17 + (wide - 0.36) * 0.55).min(0.42);
    // (From head to toe, their head's far smaller than that: their neck says how big.)
    if let Some(neck) = neck_of(img).filter(|n| n * 1.2 < wide * 0.75) {
        (wide, down) = (neck * 1.2, neck * 0.6);
    }
    let to = ((down + wide * 0.25) * h) as u32;
    let (mut sum, mut n) = (0f64, 0f64);
    for y in 0..to.min(img.height()) {
        for x in 0..img.width() {
            let a = img.get_pixel(x, y).0[3] as f64;
            (sum, n) = (sum + a * (x as f64 + 0.5), n + a);
        }
    }
    let across = if n > 0.0 { (sum / n) as f32 / w } else { 0.5 };
    [across.clamp(0.1, 0.9), down, wide, 1.6]
}

/// Somebody's picture as it's sent: small enough for a profile picture (`limit` bytes), whatever's in it.
pub fn packed(img: &RgbaImage, limit: usize) -> Result<Vec<u8>, String> {
    let mut img = img.clone();
    loop {
        for good in [92u8, 86, 78] {
            let two = beside(&img);
            let mut out = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, good).encode_image(&two).map_err(|e| e.to_string())?;
            if out.len() <= limit {
                return Ok(out);
            }
        }
        let tall = img.height() * 4 / 5;
        if tall < 200 {
            return Err("That picture can't be made small enough. Try another one.".into());
        }
        img = smaller(img, tall, 2 * TALL);
    }
}

/// Their colours on the left, how solid they are on the right. (What's clear takes the colour of what's nearest to it: there's no edge for the JPEG to blur into them.)
fn beside(img: &RgbaImage) -> image::RgbImage {
    let (w, h) = img.dimensions();
    let mut c: Vec<[u8; 3]> = img.pixels().map(|p| [p.0[0], p.0[1], p.0[2]]).collect();
    let mut has: Vec<bool> = img.pixels().map(|p| p.0[3] > 40).collect();
    let mut now: Vec<u32> = (0..has.len() as u32).filter(|i| has[*i as usize]).collect();
    while !now.is_empty() {
        let mut next = Vec::new();
        for i in now {
            let (x, y) = (i % w, i / w);
            for j in [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)].into_iter().flatten() {
                if !has[j as usize] {
                    has[j as usize] = true;
                    c[j as usize] = c[i as usize];
                    next.push(j);
                }
            }
        }
        now = next;
    }
    image::RgbImage::from_fn(2 * w, h, |x, y| {
        if x < w {
            image::Rgb(c[(y * w + x) as usize])
        } else {
            image::Rgb([img.get_pixel(x - w, y).0[3]; 3])
        }
    })
}

/// Somebody's picture as it came: one of those, or any picture that has what's clear in it by itself.
pub fn unpacked(bytes: &[u8]) -> Result<RgbaImage, String> {
    let two = crate::images::load_limited(bytes)?;
    let img = if image::guess_format(bytes).is_ok_and(|f| f == image::ImageFormat::Jpeg) {
        let two = two.into_rgb8();
        let w = two.width() / 2;
        if w == 0 {
            return Err("There's nobody in that picture.".into());
        }
        RgbaImage::from_fn(w, two.height(), |x, y| {
            let c = two.get_pixel(x, y).0;
            // (All there and not there at all, whatever the JPEG made of them.)
            let a = ((two.get_pixel(x + w, y).0[1] as f32 - 10.0) / 235.0 * 255.0).clamp(0.0, 255.0) as u8;
            Rgba([c[0], c[1], c[2], a])
        })
    } else {
        two.into_rgba8()
    };
    Ok(smaller(img, TALL, 2 * TALL))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody made of a round head and a long coat, soft at the edge as a drawn thing is, on whatever's behind them.
    fn someone(w: u32, h: u32, behind: impl Fn(u32, u32) -> [f32; 3]) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| {
            let (k, c) = their(w, h, x, y);
            let b = behind(x, y);
            let m = |i: usize| (c[i] * k + b[i] * (1.0 - k)).round() as u8;
            Rgba([m(0), m(1), m(2), 255])
        })
    }

    /// How much of a pixel's theirs, and its colour.
    fn their(w: u32, h: u32, x: u32, y: u32) -> (f32, [f32; 3]) {
        let (u, v) = ((x as f32 + 0.5) / h as f32 - 0.5 * w as f32 / h as f32, (y as f32 + 0.5) / h as f32);
        let head = 0.075 - (u + 0.02).hypot(v - 0.17);
        let coat = (0.10 + 0.10 * (v - 0.25)).min(1.0) - u.abs();
        let coat = coat.min(v - 0.24).min(0.93 - v);
        let k = |d: f32| (d * h as f32 / 2.0 + 0.5).clamp(0.0, 1.0);
        if k(head) >= k(coat) { (k(head), [214.0, 160.0, 120.0]) } else { (k(coat), [70.0, 30.0 + 40.0 * v, 90.0]) }
    }

    fn noise(x: u32, y: u32) -> f32 {
        ((x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177) >> 16 & 255) as f32 / 255.0 - 0.5
    }

    /// Whoever stands before one colour, or a studio's soft light, comes out of it whole, with no rim of it round them; and a clean cut is no wider than the soft edge they had.
    #[test]
    fn whats_behind_them_goes() {
        let (w, h) = (700u32, 900u32);
        let grounds: [(&str, Box<dyn Fn(u32, u32) -> [f32; 3]>); 5] = [
            ("white", Box::new(|_, _| [255.0; 3])),
            ("green", Box::new(|_, _| [0.0, 214.0, 60.0])),
            ("black", Box::new(|_, _| [3.0, 3.0, 5.0])),
            ("a studio", Box::new(move |x, y| {
                let v = 205.0 - 60.0 * ((x as f32 / w as f32 - 0.5).powi(2) + (y as f32 / h as f32 - 0.4).powi(2)) * 2.0 + 5.0 * noise(x, y);
                [v, v * 0.98, v * 0.94]
            })),
            ("a shadow at their feet", Box::new(move |x, y| {
                let d = ((x as f32 / w as f32 - 0.5) / 0.32).hypot((y as f32 / h as f32 - 0.93) / 0.05);
                let v = 236.0 - 34.0 * (1.0 - d).clamp(0.0, 1.0);
                [v; 3]
            })),
        ];
        for (name, behind) in grounds {
            let cut = cut_out(someone(w, h, behind), &[]);
            assert_eq!(cut.ground, Ground::Plain, "{name}");
            let [px, py, pw, ph] = cut.part;
            // From the top of their head to the foot of their coat, and as wide as that.
            let (top, foot) = ((0.17 - 0.075) as f32, 0.93f32);
            assert!((py - top).abs() < 0.006 && (py + ph - foot).abs() < 0.012, "{name}: {:?}", cut.part);
            assert!((px + pw / 2.0 - 0.5).abs() < 0.01, "{name}: {:?}", cut.part);
            let (cw, ch) = cut.img.dimensions();
            let (mut worst, mut wrong, mut mixed) = (0f32, 0, 0);
            for (x, y, p) in cut.img.enumerate_pixels() {
                let (sx, sy) = (((px + pw * (x as f32 + 0.5) / cw as f32) * w as f32) as u32, ((py + ph * (y as f32 + 0.5) / ch as f32) * h as f32) as u32);
                let (k, c) = their(w, h, sx.min(w - 1), sy.min(h - 1));
                let a = p.0[3] as f32 / 255.0;
                worst = worst.max((a - k).abs());
                wrong += usize::from((a - k).abs() > 0.5);
                // (What's left at the edge is their own colour, not a mix with what was behind them; but for a dot or two in the wedge between a chin and a collar.)
                mixed += usize::from(a > 0.35 && (0.05..0.95).contains(&k) && (0..3).any(|i| (p.0[i] as f32 - c[i]).abs() > 70.0));
            }
            assert!(wrong * 2_000 < (cw * ch) as usize, "{name}: {wrong} pixels are wrong, the worst by {worst}");
            assert!(mixed <= 24, "{name}: {mixed} pixels of their edge have the ground's colour in them");
            // Their head's in the ring.
            let [cx, cy, side, up] = cut.face;
            assert!(up > 1.5 && (cx * pw + px - 0.48).abs() < 0.03 && (cy * ph + py - 0.17).abs() < 0.12 * side.max(0.3), "{name}: {:?}", cut.face);
        }
    }

    /// One that's clear round them already is only cut to them; one with a place in it keeps it, soft at its edges, and stays inside the ring.
    #[test]
    fn whats_theirs_stays() {
        let (w, h) = (600u32, 800u32);
        let clear = RgbaImage::from_fn(w, h, |x, y| {
            let (k, c) = their(w, h, x, y);
            Rgba([c[0] as u8, c[1] as u8, c[2] as u8, (k * 255.0) as u8])
        });
        let cut = cut_out(clear, &[]);
        assert_eq!(cut.ground, Ground::Clear);
        let (cw, ch) = cut.img.dimensions();
        assert!(cut.img.get_pixel(cw / 2, ch / 2).0[3] == 255 && cut.img.get_pixel(2, 2).0[3] == 0);
        let street = someone(w, h, |x, y| if (x / 40 + y / 55) % 2 == 0 { [180.0, 90.0, 60.0] } else { [60.0, 80.0, 140.0] });
        let cut = cut_out(street, &[]);
        assert_eq!((cut.ground, cut.face[3]), (Ground::Place, 1.0));
        let (cw, ch) = cut.img.dimensions();
        assert!(cut.img.get_pixel(cw / 2, 0).0[3] < 40 && cut.img.get_pixel(0, ch / 2).0[3] < 40 && cut.img.get_pixel(cw / 2, ch / 2).0[3] == 255);
        // A picture that's all one colour has nobody in it to cut out: it's a portrait of that.
        assert_eq!(cut_out(RgbaImage::from_pixel(300, 300, Rgba([9, 120, 80, 255])), &[]).ground, Ground::Place);
        // And the smallest there is.
        assert!(cut_out(RgbaImage::from_pixel(1, 1, Rgba([9, 120, 80, 255])), &[]).img.width() == 1);
    }

    /// Whoever's painted, with light and shade on them, is seen through where there's room to, on paper and in a studio, with no click: under an arm, and between two curls. What's nearly the ground's colour on them stays, and a hole that
    /// shouldn't be one is filled with a click. (Dec 30: Zeus came in with blue under his arm.)
    #[test]
    fn room_to_see_through_is_seen_through() {
        let (w, h) = (700u32, 900u32);
        // (Under an arm; and two small ones.)
        let hole = |x: u32, y: u32| (330..372).contains(&x) && (480..600).contains(&y) || (x as f32 - 300.0).hypot(y as f32 - 700.0) < 9.0 || (x as f32 - 420.0).hypot(y as f32 - 330.0) < 7.0;
        let grounds: [(&str, Box<dyn Fn(u32, u32) -> [f32; 3]>); 4] = [
            ("paper", Box::new(|_, _| [255.0; 3])),
            ("sky", Box::new(|_, _| [150.0, 190.0, 225.0])),
            ("grey", Box::new(|_, _| [128.0, 128.0, 130.0])),
            ("a studio", Box::new(move |x, y| {
                let v = 206.0 - 90.0 * ((x as f32 / w as f32 - 0.5).powi(2) + (y as f32 / h as f32 - 0.4).powi(2)) + 3.0 * noise(x, y);
                [v, v, v + 5.0]
            })),
        ];
        for (name, behind) in &grounds {
            let paint = |x: u32, y: u32| 13.0 * (x as f32 / 9.0).sin() * (y as f32 / 11.0).cos() + 5.0 * noise(x, y);
            let mut img = someone(w, h, behind);
            for (x, y, p) in img.enumerate_pixels_mut() {
                let (k, _) = their(w, h, x, y);
                if k > 0.99 {
                    // A shirt that's nearly white, lighter towards its middle; and all of them painted.
                    let shirt = (x as f32 - 350.0).hypot(y as f32 - 780.0);
                    let c = if shirt < 40.0 { [253.0 - shirt * 0.8; 3] } else { [0, 1, 2].map(|i| p.0[i] as f32 + paint(x, y)) };
                    let c = if hole(x, y) { behind(x, y) } else { c };
                    *p = Rgba([c[0] as u8, c[1] as u8, c[2] as u8, 255]);
                }
            }
            let there = |cut: &Cutout, x: f32, y: f32| {
                let [px, py, pw, ph] = cut.part;
                let at = |v: f32, from: f32, all: f32, n: u32| (((v - from) / all * n as f32) as u32).min(n - 1);
                cut.img.get_pixel(at(x / w as f32, px, pw, cut.img.width()), at(y / h as f32, py, ph, cut.img.height())).0[3]
            };
            let cut = cut_out(img.clone(), &[]);
            // (In a studio there's no knowing to a hair what it's like behind them: a small one stays there, for a click.)
            for (x, y) in [(350.0, 540.0), (336.0, 486.0), (366.0, 594.0), (300.0, 700.0), (420.0, 330.0)].into_iter().take(if *name == "a studio" { 3 } else { 5 }) {
                assert!(there(&cut, x, y) < 40, "{name}: what's behind them is left at {x}, {y}: {}", there(&cut, x, y));
            }
            // All of the rest of them is whole.
            let (mut whole, mut all) = (0, 0);
            for (x, y) in (0..h).step_by(3).flat_map(|y| (0..w).step_by(3).map(move |x| (x, y))) {
                let beside = (-5i32..=5).step_by(5).flat_map(|a| (-5i32..=5).step_by(5).map(move |b| (a, b))).any(|(a, b)| { let (x, y) = (x.saturating_add_signed(a), y.saturating_add_signed(b)); hole(x, y) || their(w, h, x.min(w - 1), y.min(h - 1)).0 < 0.99 });
                if !beside {
                    all += 1;
                    whole += usize::from(there(&cut, x as f32 + 0.5, y as f32 + 0.5) > 250);
                }
            }
            assert_eq!((name, whole), (name, all), "holes in them");
            // One click, and it's filled; the others stay as they are. One beside them does nothing.
            let filled = cut_out(img, &[[350.0 / w as f32, 540.0 / h as f32], [0.02, 0.02]]);
            assert!(there(&filled, 350.0, 540.0) > 250 && there(&filled, 300.0, 700.0) == there(&cut, 300.0, 700.0) && (filled.part[3] - cut.part[3]).abs() < 0.01, "{name}");
        }
        // On a picture that's clear round them, a click on what's clear takes nothing of whoever's in black.
        let black = RgbaImage::from_fn(300, 300, |x, y| if (x as f32 - 150.0).hypot(y as f32 - 150.0) < 90.0 { Rgba([4, 4, 6, 255]) } else { Rgba([0, 0, 0, 0]) });
        let cut = cut_out(black, &[[0.1, 0.1]]);
        assert!(cut.ground == Ground::Clear && cut.img.get_pixel(cut.img.width() / 2, cut.img.height() / 2).0[3] == 255);
    }

    /// Somebody in flat colours is white where the paper is, too: the room between an arm and a hip might be a shirt, so it stays till it's clicked.
    #[test]
    fn what_is_clicked_goes_too() {
        let (w, h) = (700u32, 900u32);
        let hole = |x: u32, y: u32| (330..370).contains(&x) && (500..620).contains(&y);
        let mut img = someone(w, h, |_, _| [255.0; 3]);
        for (x, y, p) in img.enumerate_pixels_mut() {
            if hole(x, y) {
                *p = Rgba([255; 4]);
            }
        }
        let a = |cut: &Cutout, x: f32, y: f32| {
            let [px, py, pw, ph] = cut.part;
            let at = |v: f32, from: f32, all: f32, n: u32| (((v - from) / all * n as f32) as u32).min(n - 1);
            cut.img.get_pixel(at(x / w as f32, px, pw, cut.img.width()), at(y / h as f32, py, ph, cut.img.height())).0[3]
        };
        let cut = cut_out(img.clone(), &[]);
        assert_eq!((a(&cut, 350.0, 560.0), a(&cut, 350.0, 700.0)), (255, 255));
        let cut = cut_out(img, &[[350.0 / w as f32, 560.0 / h as f32]]);
        assert_eq!((a(&cut, 350.0, 560.0), a(&cut, 335.0, 610.0), a(&cut, 350.0, 700.0), a(&cut, 350.0, 480.0)), (0, 0, 255, 255));
    }

    /// Whoever the picture cut off at the hip, or at both shoulders, goes out softly there.
    #[test]
    fn a_click_between_two_curls_is_meant_for_all_of_them() {
        // Somebody dark on white, with three gaps close to their outline, and a white patch in the middle of them.
        let img = RgbaImage::from_fn(400, 400, |x, y| {
            let (dx, dy) = (x as f32 - 200.0, y as f32 - 200.0);
            let gap = [(200.0, 62.0), (120.0, 90.0), (285.0, 95.0)].iter().any(|(a, b)| (x as f32 - a).hypot(y as f32 - b) < 7.0);
            let patch = (x as f32 - 200.0).hypot(y as f32 - 210.0) < 16.0;
            if dx.hypot(dy) > 150.0 || gap || patch { Rgba([255, 255, 255, 255]) } else { Rgba([60, 40, 34, 255]) }
        });
        let there = |c: &Cutout, x: f32, y: f32| {
            let (u, v) = ((x / 400.0 - c.part[0]) / c.part[2], (y / 400.0 - c.part[1]) / c.part[3]);
            c.img.get_pixel((u * c.img.width() as f32) as u32, (v * c.img.height() as f32) as u32).0[3]
        };
        let was = cut_out(img.clone(), &[]);
        assert!([(200.0, 62.0), (120.0, 90.0), (285.0, 95.0), (200.0, 210.0)].iter().all(|(x, y)| there(&was, *x, *y) > 200), "white that's shut in may be a shirt: it's theirs till somebody says so");
        let now = cut_out(img, &[[0.5, 62.0 / 400.0]]);
        assert!([(200.0, 62.0), (120.0, 90.0), (285.0, 95.0)].iter().all(|(x, y)| there(&now, *x, *y) < 30), "one click, all three");
        assert!(there(&now, 200.0, 210.0) > 200, "the patch in the middle of them is theirs");
        assert!(there(&now, 200.0, 140.0) > 200);
    }

    #[test]
    fn a_picture_that_ends_ends_softly() {
        let (w, h) = (700u32, 420u32);
        let whole = someone(700, 900, |_, _| [240.0; 3]);
        let cut = cut_out(image::imageops::crop_imm(&whole, 0, 0, w, h).to_image(), &[]);
        let (cw, ch) = cut.img.dimensions();
        assert!(cut.img.get_pixel(cw / 2, ch - 1).0[3] < 40 && cut.img.get_pixel(cw / 2, ch - 1 - ch / 8).0[3] == 255);
        assert!(cut.face[2] > 0.5, "seen to the hip, their face takes more of it: {:?}", cut.face);
    }

    /// As it's sent, and as it comes out again: the same to the eye, and small.
    #[test]
    fn it_goes_and_comes_as_it_was() {
        let cut = cut_out(someone(900, 1_200, |x, y| { let v = 230.0 + 6.0 * noise(x, y); [v; 3] }), &[]);
        let sent = packed(&cut.img, 960 << 10).unwrap();
        assert!(sent.len() < 200 << 10, "{} bytes", sent.len());
        let back = unpacked(&sent).unwrap();
        assert_eq!(back.dimensions(), cut.img.dimensions());
        let mut off = 0u32;
        for (p, q) in back.pixels().zip(cut.img.pixels()) {
            assert!(p.0[3].abs_diff(q.0[3]) < 60, "{p:?} {q:?}");
            if q.0[3] == 255 && p.0[3] == 255 {
                off = off.max((0..3).map(|i| p.0[i].abs_diff(q.0[i]) as u32).max().unwrap());
            }
        }
        assert!(off < 40, "a colour's {off} off");
        // Whatever won't go in whole goes in smaller; and what isn't a picture isn't one.
        let wild = RgbaImage::from_fn(900, 1_100, |x, y| { let v = |k: u32| ((noise(x * 3 + k, y * 7 + k) + 0.5) * 255.0) as u8; Rgba([v(1), v(5), v(9), 255]) });
        let small = packed(&wild, 200 << 10).unwrap();
        assert!(small.len() <= 200 << 10 && unpacked(&small).unwrap().height() < 1_100);
        assert!(unpacked(b"nothing of the kind").is_err() && unpacked(&[]).is_err());
        let mut png = Vec::new();
        cut.img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        assert_eq!(unpacked(&png).unwrap().as_raw(), cut.img.as_raw(), "one that has what's clear in it by itself is taken as it is");
    }
}
