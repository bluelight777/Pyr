//! What's written on a screen share (0.17.3; see `ink`): how big it is, and its letters painted for the
//! sharer's own screen. The app writes the same words with the same letters ([`LETTERS`], then
//! [`MORE`] for what that hasn't), so they're the same size and in the same place for everyone, whatever
//! font each one's skin has.

use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, Glyph, PxScale, point};

/// Heavy letters, to read over anything: Archivo Black.
pub static LETTERS: &[u8] = include_bytes!("../../app/assets/fonts/display/ArchivoBlack-Regular.ttf");
/// For letters it hasn't (Greek, Cyrillic): Inter SemiBold.
pub static MORE: &[u8] = include_bytes!("../../app/assets/fonts/Inter-SemiBold.otf");

fn fonts() -> &'static [FontRef<'static>; 2] {
    static F: OnceLock<[FontRef<'static>; 2]> = OnceLock::new();
    F.get_or_init(|| [LETTERS, MORE].map(|f| FontRef::try_from_slice(f).expect("a font of Pyr's own")))
}

/// Where each letter goes, from the words' top left corner, `px` pixels an em; and how wide and high they
/// all are.
fn lay_out(text: &str, px: f32) -> (Vec<(usize, Glyph)>, (f32, f32)) {
    let fonts = fonts();
    // (For each font: pixels a unit, its letters' height above the line, and a row's height.)
    let sizes = fonts.each_ref().map(|f| {
        let k = px / f.units_per_em().unwrap_or(1000.0);
        (k, f.ascent_unscaled() * k, (f.height_unscaled() + f.line_gap_unscaled()) * k)
    });
    let row = sizes[0].2;
    let (mut out, mut wide, mut rows) = (Vec::new(), 0.0f32, 0);
    for line in text.split('\n') {
        let (mut x, mut last) = (0.0, None);
        for c in line.chars() {
            let Some(n) = (0..fonts.len()).find(|&n| fonts[n].glyph_id(c).0 != 0) else { continue };
            let (f, (k, up, high)) = (&fonts[n], sizes[n]);
            let id = f.glyph_id(c);
            if let Some((m, before)) = last {
                if m == n {
                    x += f.kern_unscaled(before, id) * k;
                }
            }
            let y = rows as f32 * row + (row - high) / 2.0 + up;
            out.push((n, id.with_scale_and_position(PxScale::from(f.height_unscaled() * k), point(x, y))));
            x += f.h_advance_unscaled(id) * k;
            last = Some((n, id));
        }
        wide = wide.max(x);
        rows += 1;
    }
    (out, (wide, rows as f32 * row))
}

/// `text` with only what can be written: a picture (an emoji) isn't a letter.
pub fn writable(text: &str) -> String {
    text.chars().filter(|c| *c == '\n' || fonts().iter().any(|f| f.glyph_id(*c).0 != 0)).collect()
}

/// How wide and high `text` is, `px` pixels an em.
pub fn size(text: &str, px: f32) -> (f32, f32) {
    lay_out(text, px).1
}

/// The letters of `text`, its top left corner at `at`, into a mask `w` by `h` pixels (how much of each
/// pixel they cover, 0 to 255: the most of that and what's there).
pub fn cover(text: &str, px: f32, at: (f32, f32), w: usize, h: usize, mask: &mut [u8]) {
    for (n, mut g) in lay_out(text, px).0 {
        g.position.x += at.0;
        g.position.y += at.1;
        let Some(o) = fonts()[n].outline_glyph(g) else { continue };
        let b = o.px_bounds();
        let (l, t) = (b.min.x as i32, b.min.y as i32);
        o.draw(|x, y, c| {
            let (x, y) = (l + x as i32, t + y as i32);
            if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                let m = &mut mask[y as usize * w + x as usize];
                *m = (*m).max((c.clamp(0.0, 1.0) * 255.0) as u8);
            }
        });
    }
}

/// Which way the letters' edge goes round them: they're painted this many times about where they are, in
/// the edge's colour, then once in their own.
pub const ROUND: [(f32, f32); 12] = [
    (1.0, 0.0), (0.866, 0.5), (0.5, 0.866), (0.0, 1.0), (-0.5, 0.866), (-0.866, 0.5),
    (-1.0, 0.0), (-0.866, -0.5), (-0.5, -0.866), (0.0, -1.0), (0.5, -0.866), (0.866, -0.5),
];

/// `mask` spread `by` pixels every way: its edge.
pub fn spread(mask: &[u8], w: usize, h: usize, by: f32) -> Vec<u8> {
    let mut out = mask.to_vec();
    for (dx, dy) in ROUND.map(|(x, y)| ((x * by).round() as i32, (y * by).round() as i32)) {
        for y in dy.max(0)..(h as i32 + dy).min(h as i32) {
            let from = &mask[(y - dy) as usize * w..][..w];
            let to = &mut out[y as usize * w..][..w];
            let (a, b) = (dx.max(0) as usize, (-dx).max(0) as usize);
            for (t, f) in to[a.min(w)..].iter_mut().zip(&from[b.min(w)..]) {
                *t = (*t).max(*f);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_as_big_as_they_say_and_painted_there() {
        let (w1, h1) = size("Look", 40.0);
        let (w2, h2) = size("Look\nhere now", 40.0);
        assert!(w1 > 60.0 && w1 < 140.0 && h1 > 38.0 && h1 < 60.0, "{w1} by {h1}");
        assert!((h2 - h1 * 2.0).abs() < 0.01 && w2 > w1 * 1.5);
        assert!(size("здесь", 40.0).0 > 60.0, "letters the first font hasn't");
        assert_eq!(size("\u{1F525}", 40.0).0, 0.0, "a picture isn't a letter: left out");
        assert_eq!(writable("a\u{1F525}б\nc"), "aб\nc");
        let (w, h) = (200, 80);
        let mut m = vec![0u8; w * h];
        cover("Look", 40.0, (20.0, 10.0), w, h, &mut m);
        let on: Vec<(usize, usize)> = (0..w * h).filter(|i| m[*i] > 128).map(|i| (i % w, i / w)).collect();
        assert!(on.len() > 400);
        assert!(on.iter().all(|&(x, y)| x >= 19 && (x as f32) < 21.0 + w1 && y >= 10 && (y as f32) < 10.0 + h1));
        // (Off the picture's edge: only what's on it, and no harm done.)
        cover("Look", 40.0, (-30.0, 60.0), w, h, &mut m);
        let wide = spread(&m, w, h, 3.0);
        assert!(wide.iter().zip(&m).all(|(a, b)| a >= b) && wide.iter().filter(|v| **v > 128).count() > on.len());
    }
}
