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
//!
//! And after the points, as the flags say (0.17.3: any colour and size, shapes, writing, taking back;
//! an older Pyr reads the points and leaves the rest):
//!
//! ```text
//! LOOK: red | green | blue | size      TEXT: how many bytes | the words (UTF-8)
//! ```
//!
//! A shape's sent as the points of a line, so it shows on every Pyr that has drawing. What's still
//! being pulled into shape, and writing, are sent as version 2: the whole of it each time, in place of
//! what came before. An older Pyr leaves those (it would add each to the last), and gets the shape when
//! it's done.

/// The colours to draw in (each Pyr picks how they look; see `pyr_engine::ink`).
pub const COLORS: usize = 5;
/// The thicknesses of a line.
pub const WIDTHS: usize = 3;
/// Points in one message at the most (a line goes on in the next).
pub const MAX_POINTS: usize = 64;
/// The most a message is, encrypted (the server takes no more).
pub const MAX_SEALED: usize = 1024;
/// The longest a piece of writing is, in bytes.
pub const MAX_TEXT: usize = 240;
const VERSION: u8 = 1;
/// The same, in place of what the line was until now (see [`DrawPart::anew`]).
const ANEW: u8 = 2;
const HEAD: usize = 7;

pub mod flags {
    /// The line's done: the pen went up.
    pub const DONE: u8 = 0b0000_0001;
    /// Its own colour and size come after the points.
    pub const LOOK: u8 = 0b0000_0010;
    /// Words come after those.
    pub const TEXT: u8 = 0b0000_0100;
    /// The line's taken back.
    pub const GONE: u8 = 0b0000_1000;
    /// Everything its drawer drew on this share is.
    pub const CLEAR: u8 = 0b0001_0000;
}

/// How a line looks, past the colours and thicknesses every Pyr has: any colour, and a size from 0 to
/// 255 (how thick that is: `pyr_engine::ink::thick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub rgb: [u8; 3],
    pub size: u8,
}

/// Something taken back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    /// This line.
    Line,
    /// All its drawer drew on the share.
    All,
}

/// A part of one line: its next points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawPart {
    /// The drawer's number for the line (its points come in several messages).
    pub line: u16,
    /// The nearest of the colours and thicknesses every Pyr has.
    pub color: u8,
    pub width: u8,
    pub done: bool,
    /// Each 0 to 1 across the picture, and down it.
    pub points: Vec<(f32, f32)>,
    /// How it really looks (none: from a Pyr before 0.17.3).
    pub look: Option<Look>,
    /// Written, not drawn: the words, their top left corner the first point.
    pub text: Option<String>,
    /// All of the line as it is now, in place of what came before: a shape still being pulled, words
    /// still being typed.
    pub anew: bool,
    pub back: Option<Back>,
}

fn to_wire(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u16
}

/// Words as they're shown: no more than fit in a message, and nothing in them that isn't a letter or a
/// new line.
pub fn words(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().filter(|c| *c == '\n' || !c.is_control()) {
        if out.len() + c.len_utf8() > MAX_TEXT {
            break;
        }
        out.push(c);
    }
    out
}

impl DrawPart {
    /// As it's sent (before encryption). Points past [`MAX_POINTS`] aren't.
    pub fn encode(&self) -> Vec<u8> {
        let n = self.points.len().min(MAX_POINTS);
        let mut b = Vec::with_capacity(HEAD + n * 4);
        b.push(if self.anew { ANEW } else { VERSION });
        b.extend_from_slice(&self.line.to_be_bytes());
        b.push(self.color);
        b.push(self.width);
        let mut f = if self.done { flags::DONE } else { 0 };
        f |= if self.look.is_some() { flags::LOOK } else { 0 };
        f |= if self.text.is_some() { flags::TEXT } else { 0 };
        f |= match self.back {
            Some(Back::Line) => flags::GONE,
            Some(Back::All) => flags::CLEAR,
            None => 0,
        };
        b.push(f);
        b.push(n as u8);
        for &(x, y) in &self.points[..n] {
            b.extend_from_slice(&to_wire(x).to_be_bytes());
            b.extend_from_slice(&to_wire(y).to_be_bytes());
        }
        if let Some(l) = self.look {
            b.extend_from_slice(&[l.rgb[0], l.rgb[1], l.rgb[2], l.size]);
        }
        if let Some(t) = &self.text {
            let t = words(t);
            b.push(t.len() as u8);
            b.extend_from_slice(t.as_bytes());
        }
        b
    }

    /// From what came (after decryption). None for one that isn't a part of a line, or from a
    /// newer Pyr that draws in a way this one doesn't know. A colour or thickness this Pyr
    /// doesn't have is taken as its last one.
    pub fn decode(b: &[u8]) -> Option<DrawPart> {
        if b.len() < HEAD || !matches!(b[0], VERSION | ANEW) {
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
        let mut rest = &b[HEAD + n * 4..];
        let look = if b[5] & flags::LOOK != 0 {
            let l = rest.get(..4)?;
            rest = &rest[4..];
            Some(Look { rgb: [l[0], l[1], l[2]], size: l[3] })
        } else {
            None
        };
        let text = if b[5] & flags::TEXT != 0 {
            let len = *rest.first()? as usize;
            Some(words(std::str::from_utf8(rest.get(1..1 + len)?).ok()?))
        } else {
            None
        };
        let back = match b[5] {
            f if f & flags::CLEAR != 0 => Some(Back::All),
            f if f & flags::GONE != 0 => Some(Back::Line),
            _ => None,
        };
        Some(DrawPart {
            line: u16::from_be_bytes([b[1], b[2]]),
            color: b[3].min(COLORS as u8 - 1),
            width: b[4].min(WIDTHS as u8 - 1),
            done: b[5] & flags::DONE != 0,
            points,
            look,
            text,
            anew: b[0] == ANEW,
            back,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_a_line_reads_back_where_it_was_drawn() {
        let p = DrawPart { line: 513, color: 4, width: 2, done: true, points: vec![(0.0, 0.0), (1.0, 1.0), (0.25, 0.75), (0.123_456, 0.987_654)], ..Default::default() };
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

    /// What 0.17.3 added reads back, fits a message, and is where a Pyr before it doesn't look: that one
    /// reads the same points, in the nearest of its own colours.
    #[test]
    fn looks_words_and_taking_back_read_back() {
        let look = Some(Look { rgb: [1, 200, 77], size: 201 });
        let p = DrawPart { line: 7, color: 2, width: 1, points: vec![(0.0, 1.0); MAX_POINTS], look, done: true, ..Default::default() };
        let b = p.encode();
        assert_eq!(DrawPart::decode(&b).unwrap(), p);
        // (All an older Pyr looks at: the version, its flag, and the points where they always were.)
        let old = DrawPart { look: None, ..p.clone() }.encode();
        assert_eq!((b[0], b[5] & flags::DONE, &b[HEAD..old.len()]), (1, flags::DONE, &old[HEAD..]));
        let said = "Größe: здесь →\n2nd \u{7}line";
        let w = DrawPart { line: 8, points: vec![(0.0, 1.0)], look, text: Some(said.into()), anew: true, ..Default::default() };
        let d = DrawPart::decode(&w.encode()).unwrap();
        assert_eq!(d.text.as_deref(), Some("Größe: здесь →\n2nd line"), "only what can be shown");
        assert!(d.anew && w.encode()[0] != 1, "an older Pyr leaves it");
        let long = DrawPart { text: Some("é".repeat(500)), points: vec![(0.5, 0.5); MAX_POINTS], ..w.clone() }.encode();
        assert!(long.len() + 16 < MAX_SEALED);
        assert_eq!(DrawPart::decode(&long).unwrap().text.unwrap().len(), MAX_TEXT);
        for back in [Back::Line, Back::All] {
            let g = DrawPart { line: 9, done: true, back: Some(back), ..Default::default() };
            assert_eq!(DrawPart::decode(&g.encode()).unwrap().back, Some(back));
        }
        // (Cut short, or not words: let go, never read past its end.)
        let whole = w.encode();
        for n in 0..whole.len() {
            assert_eq!(DrawPart::decode(&whole[..n]), None, "{n}");
        }
        let mut bad = whole.clone();
        *bad.last_mut().unwrap() = 0xff;
        assert_eq!(DrawPart::decode(&bad), None);
    }

    #[test]
    fn what_isnt_a_line_is_let_go() {
        let good = DrawPart { line: 1, color: 0, width: 0, done: false, points: vec![(0.5, 0.5); 3], ..Default::default() }.encode();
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
