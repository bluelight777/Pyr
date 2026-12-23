//! The mouse's pointer as Windows' desktop duplication describes it (0.16.24, see `dupl`): made into
//! pictures the graphics card can draw.

/// How a pointer's bytes are to be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A bit a pixel, twice: what to keep of the screen, then what to turn over in it.
    Bits,
    /// A color and an opacity for each pixel.
    Color,
    /// A color for each pixel, that takes its place or is turned over with what's there.
    Masked,
}

/// A pointer, `w` by `h`: BGRA pictures, row right after row.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub w: u32,
    pub h: u32,
    /// Laid over the screen, by its opacity.
    pub over: Vec<u8>,
    /// What's under it is turned to its opposite, as far as this is white (the I-beam in a text box).
    pub turns: Option<Vec<u8>>,
}

/// The pointer whose bytes, `pitch` to a row, are `bytes`. (`h`: its rows, for `Kind::Bits` both times.)
pub fn shape(kind: Kind, w: u32, h: u32, pitch: u32, bytes: &[u8]) -> Option<Shape> {
    let h = if kind == Kind::Bits { h / 2 } else { h };
    // (Windows' biggest is 256 across; this is what someone else's program could say.)
    if w == 0 || h == 0 || w > 1024 || h > 1024 {
        return None;
    }
    let (wide, rows, pitch) = (w as usize, h as usize, pitch as usize);
    let (need, all) = if kind == Kind::Bits { (wide.div_ceil(8), rows * 2) } else { (wide * 4, rows) };
    if pitch < need || bytes.len() < pitch * (all - 1) + need {
        return None;
    }
    let (mut over, mut turns, mut any) = (vec![0u8; wide * rows * 4], vec![0u8; wide * rows * 4], false);
    for y in 0..rows {
        for x in 0..wide {
            let o = (y * wide + x) * 4;
            let turn = match kind {
                Kind::Color => {
                    over[o..o + 4].copy_from_slice(&bytes[y * pitch + x * 4..][..4]);
                    None
                }
                Kind::Masked => {
                    let p = &bytes[y * pitch + x * 4..][..4];
                    if p[3] == 0 {
                        over[o..o + 4].copy_from_slice(&[p[0], p[1], p[2], 255]);
                        None
                    } else {
                        Some([p[0], p[1], p[2]])
                    }
                }
                Kind::Bits => {
                    let bit = |row: usize| bytes[row * pitch + x / 8] >> (7 - x % 8) & 1 == 1;
                    match (bit(y), bit(y + rows)) {
                        (false, lit) => {
                            let c = if lit { 255 } else { 0 };
                            over[o..o + 4].copy_from_slice(&[c, c, c, 255]);
                            None
                        }
                        (true, false) => None,
                        (true, true) => Some([255; 3]),
                    }
                }
            };
            if let Some(c) = turn.filter(|c| *c != [0; 3]) {
                turns[o..o + 3].copy_from_slice(&c);
                turns[o + 3] = 255;
                any = true;
            }
        }
    }
    Some(Shape { w, h, over, turns: any.then_some(turns) })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The screen's pixel `under` with the pointer's at `i` drawn on it, as the card draws it.
    fn on(s: &Shape, i: usize, under: [u8; 3]) -> [u8; 3] {
        let o = &s.over[i * 4..][..4];
        let a = o[3] as f32 / 255.0;
        let mut c = std::array::from_fn(|k| (o[k] as f32 * a + under[k] as f32 * (1.0 - a)).round() as u8);
        if let Some(t) = &s.turns {
            let t = &t[i * 4..][..3];
            c = std::array::from_fn(|k| {
                let (s, d) = (t[k] as f32 / 255.0, c[k] as f32 / 255.0);
                ((s * (1.0 - d) + d * (1.0 - s)) * 255.0).round() as u8
            });
        }
        c
    }

    #[test]
    fn the_three_kinds_of_pointer_are_drawn_as_windows_draws_them() {
        // Two rows of nine pixels in bits (so a second byte), the rows two bytes apart.
        let bits = [
            0b0011_0011, 0b1000_0000, 0b0000_0000, 0b0000_0000, // kept: ..11..11 1 / all covered
            0b0101_0101, 0b1000_0000, 0b1111_0000, 0b0000_0000, // turned over or white
        ];
        let s = shape(Kind::Bits, 9, 4, 2, &bits).unwrap();
        assert_eq!((s.w, s.h), (9, 2));
        let under = [10, 200, 30];
        let row: Vec<_> = (0..9).map(|i| on(&s, i, under)).collect();
        let (black, white, opposite) = ([0; 3], [255; 3], [245, 55, 225]);
        assert_eq!(row, [black, white, under, opposite, black, white, under, opposite, opposite]);
        assert_eq!((on(&s, 9, under), on(&s, 13, under)), (white, black));

        // In color: half see-through, whole, not there.
        let color = [255, 0, 0, 128, 1, 2, 3, 255, 9, 9, 9, 0, 0, 0, 0, 0];
        let s = shape(Kind::Color, 3, 1, 16, &color).unwrap();
        assert_eq!((on(&s, 0, [0, 100, 0]), on(&s, 1, under), on(&s, 2, under)), ([128, 50, 0], [1, 2, 3], under));
        assert!(s.turns.is_none());

        // With a mask: in place, turned over, left alone.
        let masked = [7, 8, 9, 0, 255, 255, 255, 255, 0, 0, 0, 255];
        let s = shape(Kind::Masked, 3, 1, 12, &masked).unwrap();
        assert_eq!((on(&s, 0, under), on(&s, 1, under), on(&s, 2, under)), ([7, 8, 9], opposite, under));
    }

    #[test]
    fn a_pointer_that_isnt_all_there_is_none() {
        assert!(shape(Kind::Color, 32, 32, 128, &[0; 4095]).is_none());
        assert!(shape(Kind::Color, 32, 32, 128, &[0; 4096]).is_some());
        assert!(shape(Kind::Color, 32, 32, 64, &[0; 4096]).is_none(), "rows shorter than it's wide");
        assert!(shape(Kind::Bits, 32, 64, 4, &[0; 255]).is_none());
        assert!(shape(Kind::Color, 0, 32, 128, &[0; 4096]).is_none());
        assert!(shape(Kind::Color, 100_000, 2, 400_000, &[0; 4096]).is_none());
    }
}
