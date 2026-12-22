//! Drawing on a screen share (0.16.22): what a part of a line is, as people's Pyrs send it to
//! each other. End-to-end encrypted like the call's sound and pictures (with the drawer's media
//! key, as track [`crate::media::track::DRAW`]): the server passes it on
//! ([`crate::control::Request::Draw`], [`crate::control::Event::Drawn`]) without reading it.
//!
//! Points are where they are on the shared picture, not on anyone's window: (0, 0) its top left
//! corner, (1, 1) its bottom right. So a line lands on the same spot of the sharer's screen
//! however big each of them shows it.
//!
//! ```text
//! 0 version=1 | 1..3 line (the drawer's number for it) | 3 colour | 4 thickness | 5 flags | 6 how many points | points (x u16, y u16)
//! ```

/// The colours to draw in (each Pyr picks how they look; see `pyr_engine::ink`).
pub const COLORS: usize = 5;
/// The thicknesses of a line.
pub const WIDTHS: usize = 3;
/// Points in one message at the most (a line goes on in the next).
pub const MAX_POINTS: usize = 64;
/// The most a message is, encrypted (the server takes no more).
pub const MAX_SEALED: usize = 1024;
const VERSION: u8 = 1;
const HEAD: usize = 7;

pub mod flags {
    /// The line's done: the pen went up.
    pub const DONE: u8 = 0b0000_0001;
}

/// A part of one line: its next points.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawPart {
    /// The drawer's number for the line (its points come in several messages).
    pub line: u16,
    pub color: u8,
    pub width: u8,
    pub done: bool,
    /// Each 0 to 1 across the picture, and down it.
    pub points: Vec<(f32, f32)>,
}

fn to_wire(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u16
}

impl DrawPart {
    /// As it's sent (before encryption). Points past [`MAX_POINTS`] aren't.
    pub fn encode(&self) -> Vec<u8> {
        let n = self.points.len().min(MAX_POINTS);
        let mut b = Vec::with_capacity(HEAD + n * 4);
        b.push(VERSION);
        b.extend_from_slice(&self.line.to_be_bytes());
        b.push(self.color);
        b.push(self.width);
        b.push(if self.done { flags::DONE } else { 0 });
        b.push(n as u8);
        for &(x, y) in &self.points[..n] {
            b.extend_from_slice(&to_wire(x).to_be_bytes());
            b.extend_from_slice(&to_wire(y).to_be_bytes());
        }
        b
    }

    /// From what came (after decryption). None for one that isn't a part of a line, or from a
    /// newer Pyr that draws in a way this one doesn't know. A colour or thickness this Pyr
    /// doesn't have is taken as its last one.
    pub fn decode(b: &[u8]) -> Option<DrawPart> {
        if b.len() < HEAD || b[0] != VERSION {
            return None;
        }
        let n = b[6] as usize;
        if n > MAX_POINTS || b.len() < HEAD + n * 4 {
            return None;
        }
        let points = b[HEAD..HEAD + n * 4]
            .chunks_exact(4)
            .map(|c| (u16::from_be_bytes([c[0], c[1]]) as f32 / 65535.0, u16::from_be_bytes([c[2], c[3]]) as f32 / 65535.0))
            .collect();
        Some(DrawPart {
            line: u16::from_be_bytes([b[1], b[2]]),
            color: b[3].min(COLORS as u8 - 1),
            width: b[4].min(WIDTHS as u8 - 1),
            done: b[5] & flags::DONE != 0,
            points,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_a_line_reads_back_where_it_was_drawn() {
        let p = DrawPart { line: 513, color: 4, width: 2, done: true, points: vec![(0.0, 0.0), (1.0, 1.0), (0.25, 0.75), (0.123_456, 0.987_654)] };
        let b = p.encode();
        assert_eq!(b.len(), HEAD + 16);
        let q = DrawPart::decode(&b).unwrap();
        assert_eq!((q.line, q.color, q.width, q.done), (513, 4, 2, true));
        // (Within a 1/65,535th of the picture: a fraction of a pixel on any screen.)
        for (a, b) in p.points.iter().zip(&q.points) {
            assert!((a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4, "{a:?} came back as {b:?}");
        }
        // (Drawn past the picture's edge: kept on it.)
        let out = DrawPart { points: vec![(-0.5, 2.0)], ..p.clone() };
        assert_eq!(DrawPart::decode(&out.encode()).unwrap().points, vec![(0.0, 1.0)]);
        // (More points than one message holds: only as many as it holds.)
        let long = DrawPart { points: vec![(0.5, 0.5); 200], ..p };
        assert_eq!(DrawPart::decode(&long.encode()).unwrap().points.len(), MAX_POINTS);
        assert!(long.encode().len() + 16 < MAX_SEALED, "a full message fits what the server takes");
    }

    #[test]
    fn what_isnt_a_line_is_let_go() {
        let good = DrawPart { line: 1, color: 0, width: 0, done: false, points: vec![(0.5, 0.5); 3] }.encode();
        assert!(DrawPart::decode(&good).is_some());
        assert_eq!(DrawPart::decode(&[]), None);
        assert_eq!(DrawPart::decode(&good[..good.len() - 1]), None, "a point cut short");
        let mut newer = good.clone();
        newer[0] = 9;
        assert_eq!(DrawPart::decode(&newer), None, "a newer Pyr's way of drawing");
        let mut many = good.clone();
        many[6] = MAX_POINTS as u8 + 1;
        many.resize(HEAD + 65 * 4, 0);
        assert_eq!(DrawPart::decode(&many), None, "more points than a message may hold");
        // (A colour or thickness a newer Pyr added: this one's last.)
        let mut other = good;
        other[3] = 77;
        other[4] = 9;
        let d = DrawPart::decode(&other).unwrap();
        assert_eq!((d.color as usize, d.width as usize), (COLORS - 1, WIDTHS - 1));
    }
}
