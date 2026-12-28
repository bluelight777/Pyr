//! The plates that a machine's words and its sums stand on: each is a piece of its own frame (marble, driftwood, a wafer), as long as it's needed, and what's written on it is painted there.

use egui::epaint::Vertex;
use egui::{Color32, Mesh, Painter, Rect, Shape, TextureId, Vec2, pos2};

/// One, as its picture ("plate") was packed; all of it in that picture's own dots.
#[derive(Clone, Copy, Debug)]
pub struct Slab {
    pub size: Vec2,
    /// How far in its ends go: they stay as they are, however long it is.
    pub ends: f32,
    /// Its face, which is written on: from how far in, and from where to where down.
    pub inside: f32,
    pub face: [f32; 2],
    /// Whether what's too much of it goes out of the middle of it (else just before its right end, which hides where).
    pub mid: bool,
}

/// How far to either side one part of it goes over into the other.
const SOFT: f32 = 12.0;
/// None is shorter than this, in heights of its own.
const LEAST: f32 = 2.5;

impl Slab {
    /// Its face, when it fills `r`.
    pub fn face(&self, r: Rect) -> Rect {
        let k = r.height() / self.size.y;
        let x = (self.inside * k).min(r.width() * 0.5);
        Rect::from_min_max(pos2(r.left() + x, r.top() + self.face[0] * k), pos2(r.right() - x, r.top() + self.face[1] * k))
    }

    /// How long one so high is with something so wide on its face.
    pub fn around(&self, wide: f32, high: f32) -> f32 {
        (wide + 2.0 * self.inside * high / self.size.y).max(high * LEAST)
    }

    /// Where its picture's cut to be so long (in its own dots): the left part goes to the first, the right one begins at the second. (`None`: it's to be longer than it is.)
    fn cut(&self, long: f32) -> Option<(f32, f32)> {
        let over = self.size.x - long;
        if over < 0.0 {
            return None;
        }
        let (a, b) = if self.mid { ((self.size.x - over) / 2.0, (self.size.x + over) / 2.0) } else { (self.size.x - self.ends - over, self.size.x - self.ends) };
        // (Never into an end of it: then it's too short for its ends, and they're what meets.)
        Some((a.max(SOFT), b.min(self.size.x - SOFT)))
    }

    /// The whole of it in `r`, no part of it pulled out of its shape (but its middle, if it's to be longer than its picture).
    pub fn draw(&self, p: &Painter, t: TextureId, r: Rect, c: Color32) {
        let k = r.height() / self.size.y;
        if k <= 0.0 || r.width() <= 0.0 {
            return;
        }
        let mut m = Mesh::with_texture(t);
        // (From `u.0` to `u.1` of its picture's dots, `x` of the plate's own; and how much of it is there at either end.)
        let mut part = |x: (f32, f32), u: (f32, f32), a: (f32, f32)| {
            let i = m.vertices.len() as u32;
            for (x, u, a) in [(x.0, u.0, a.0), (x.1, u.1, a.1)] {
                for (y, v) in [(r.top(), 0.0), (r.bottom(), 1.0)] {
                    m.vertices.push(Vertex { pos: pos2(r.left() + x * k, y), uv: pos2(u / self.size.x, v), color: c.gamma_multiply(a) });
                }
            }
            m.add_triangle(i, i + 1, i + 2);
            m.add_triangle(i + 1, i + 2, i + 3);
        };
        let long = r.width() / k;
        match self.cut(long) {
            Some((a, b)) if b - a > 0.5 => {
                part((0.0, a + SOFT), (0.0, a + SOFT), (1.0, 1.0));
                part((a - SOFT, a + SOFT), (b - SOFT, b + SOFT), (0.0, 1.0));
                part((a + SOFT, long), (b + SOFT, self.size.x), (1.0, 1.0));
            }
            Some(_) => part((0.0, long), (0.0, self.size.x), (1.0, 1.0)),
            None => {
                part((0.0, self.ends), (0.0, self.ends), (1.0, 1.0));
                part((self.ends, long - self.ends), (self.ends, self.size.x - self.ends), (1.0, 1.0));
                part((long - self.ends, long), (self.size.x - self.ends, self.size.x), (1.0, 1.0));
            }
        }
        p.add(Shape::mesh(m));
    }
}

/// Words as they're painted on one: in capitals, but for the x of "x2".
pub fn caps(text: &str) -> String {
    let all: Vec<char> = text.chars().collect();
    all.iter()
        .enumerate()
        .flat_map(|(i, c)| {
            let times = matches!(c, 'x' | 'X') && all.get(i + 1).is_some_and(char::is_ascii_digit) && !i.checked_sub(1).is_some_and(|b| all[b].is_alphanumeric());
            if times { vec!['x'] } else { c.to_uppercase().collect() }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    const ONE: Slab = Slab { size: vec2(1_000.0, 240.0), ends: 150.0, inside: 100.0, face: [50.0, 190.0], mid: false };

    /// However long it is, it's all there: its two ends as they are, and nothing of its picture drawn wider or narrower than it is.
    #[test]
    fn its_ends_stay_as_they_are() {
        for mid in [false, true] {
            let s = Slab { mid, ..ONE };
            for long in [624.0, 700.0, 845.5, 999.0, 1_000.0] {
                let (a, b) = s.cut(long).unwrap();
                assert!((a + (s.size.x - b) - long).abs() < 0.01, "{long}: {a} and from {b}");
                assert!(a >= s.ends && s.size.x - b >= s.ends - 0.01, "{long}: an end of it is cut ({a}, {b})");
            }
            assert!(s.cut(1_001.0).is_none());
        }
        // What's on it has the room it needs, and one that's got next to nothing on it is still a plate.
        assert!((ONE.face(Rect::from_min_size(pos2(10.0, 20.0), vec2(ONE.around(300.0, 60.0), 60.0))).width() - 300.0).abs() < 0.01);
        assert!((ONE.around(1.0, 60.0) - 60.0 * LEAST).abs() < 0.01);
        assert!(ONE.ends * 2.0 <= LEAST * ONE.size.y);
    }

    #[test]
    fn words_in_capitals_keep_their_times() {
        assert_eq!(caps("14 fish to x2"), "14 FISH TO x2");
        assert_eq!(caps("next meal: x12"), "NEXT MEAL: x12");
        assert_eq!(caps("as big as he gets"), "AS BIG AS HE GETS");
        assert_eq!(caps("box2 and x"), "BOX2 AND X");
    }
}
