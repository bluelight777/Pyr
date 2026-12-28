//! Numbers and words drawn out of a game's own picture of them.

use std::collections::HashMap;

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, Vec2, pos2, vec2};

use crate::brush::{ink, quad};
use crate::slab::caps;

/// Where each of them is in the picture, and how tall a line of them is there.
pub struct Glyphs {
    size: Vec2,
    line: f32,
    all: HashMap<char, Rect>,
}

impl Glyphs {
    /// From the packer's own list of them (`{"size": [w, h], "line": h, "glyphs": {"0": [x, y, w, h], …}}`).
    pub fn read(json: &str) -> Glyphs {
        let v: serde_json::Value = serde_json::from_str(json).expect("the numbers' list");
        let n = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0) as f32;
        let mut all = HashMap::new();
        for (k, r) in v["glyphs"].as_object().expect("the numbers") {
            all.insert(k.chars().next().unwrap(), Rect::from_min_size(pos2(n(&r[0]), n(&r[1])), vec2(n(&r[2]), n(&r[3]))));
        }
        Glyphs { size: vec2(n(&v["size"][0]), n(&v["size"][1])), line: n(&v["line"]), all }
    }

    /// How close they stand: a bit over each other, as the painter's own words do.
    fn step(&self, r: &Rect, k: f32) -> f32 {
        (r.width() - self.line * 0.045) * k
    }

    /// How wide a line of them `high` is.
    pub fn wide(&self, text: &str, high: f32) -> f32 {
        let k = high / self.line;
        text.chars().map(|c| if c == ' ' { high * 0.30 } else { self.all.get(&c).map_or(0.0, |r| self.step(r, k)) }).sum()
    }

    /// `text` about `at`, `high` tall. `each` says of each how it stands: how much bigger, how far off its place, how it's coloured.
    pub fn draw(&self, p: &Painter, tex: &TextureHandle, text: &str, at: Pos2, high: f32, c: Color32, each: impl Fn(usize) -> (f32, Vec2, f32)) {
        let k = high / self.line;
        let mut x = at.x - self.wide(text, high) / 2.0;
        let mut m = Mesh::with_texture(tex.id());
        for (i, ch) in text.chars().enumerate() {
            let Some(r) = self.all.get(&ch) else {
                x += high * 0.30;
                continue;
            };
            let (big, off, a) = each(i);
            let uv = Rect::from_min_max((r.min.to_vec2() / self.size).to_pos2(), (r.max.to_vec2() / self.size).to_pos2());
            let size = r.size() * k * big;
            // (They stand on one line: what's taller than it hangs under it.)
            let mid = pos2(x + r.width() * k / 2.0, at.y - high / 2.0 + r.height() * k / 2.0) + off;
            let c = if a < 1.0 { c.gamma_multiply(a) } else { c };
            quad(&mut m, uv, mid, size, 0.0, c);
            x += self.step(r, k);
        }
        p.add(Shape::mesh(m));
    }
}

/// Lettering cut into metal: capitals, digits and the marks a plate needs, out of a picture of them (`art/letters.py` makes it).
pub struct Letters {
    size: Vec2,
    /// How high a capital is there, and how far down its cell it begins.
    cap: f32,
    top: f32,
    /// Where each is; how far left of its place its cell begins; how far on the next one stands.
    all: HashMap<char, (Rect, f32, f32)>,
    kern: HashMap<(char, char), f32>,
}

impl Letters {
    pub fn read(json: &str) -> Letters {
        let v: serde_json::Value = serde_json::from_str(json).expect("the letters' list");
        let n = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0) as f32;
        let all = v["glyphs"].as_object().expect("the letters").iter().map(|(k, r)| {
            let cell = Rect::from_min_size(pos2(n(&r[0]), n(&r[1])), vec2(n(&r[2]), n(&r[3])));
            (k.chars().next().unwrap(), (cell, n(&r[4]), n(&r[5])))
        });
        let kern = v["kern"].as_object().into_iter().flatten().filter_map(|(k, d)| {
            let mut c = k.chars();
            Some(((c.next()?, c.next()?), n(d)))
        });
        Letters { size: vec2(n(&v["size"][0]), n(&v["size"][1])), cap: n(&v["cap"]), top: n(&v["top"]), all: all.collect(), kern: kern.collect() }
    }

    /// How wide its picture's to be for capitals of so many dots, and no wider than it is.
    pub fn dots(&self, high: f32) -> u32 {
        ((self.size.x * high / self.cap) as u32).clamp((self.size.x / 2.0) as u32, self.size.x as u32)
    }

    /// Whether all of it can be written.
    pub fn has(&self, text: &str) -> bool {
        text.chars().all(|c| c == ' ' || self.all.contains_key(&c))
    }

    /// Where each of its letters begins, and how wide the whole is; its capitals `high`.
    fn set(&self, text: &str, high: f32) -> (Vec<f32>, f32) {
        let k = high / self.cap;
        let (mut x, mut before, mut at) = (0.0, None, Vec::new());
        for c in text.chars() {
            x += before.and_then(|b| self.kern.get(&(b, c))).copied().unwrap_or(0.0) * k;
            at.push(x);
            x += self.all.get(&c).map_or(high * 0.42, |g| g.2 * k);
            before = Some(c);
        }
        (at, x)
    }

    pub fn wide(&self, text: &str, high: f32) -> f32 {
        self.set(text, high).1
    }

    /// How high its capitals can be: `high`, or less, so that it's no wider than `room`.
    pub fn fits(&self, text: &str, high: f32, room: f32) -> f32 {
        let w = self.wide(text, high);
        if w > room { high * room / w } else { high }
    }

    /// Where each letter stands: its cell in the picture, the middle of where that's drawn, how big, and how far it leans. On a bow whose middle is so far under the line's (0: it's straight).
    pub fn stands(&self, text: &str, mid: Pos2, high: f32, bow: f32) -> Vec<(Rect, Pos2, Vec2, f32)> {
        let k = high / self.cap;
        let (at, whole) = self.set(text, high);
        let each = text.chars().zip(at).filter_map(|(c, x)| {
            let (cell, left, _) = self.all.get(&c)?;
            let size = cell.size() * k;
            let off = vec2(x - whole / 2.0 + left * k + size.x / 2.0, (-self.top - self.cap / 2.0) * k + size.y / 2.0);
            if bow <= 0.0 {
                return Some((*cell, mid + off, size, 0.0));
            }
            let (t, r) = (off.x / bow, bow - off.y);
            Some((*cell, pos2(mid.x + r * t.sin(), mid.y + bow - r * t.cos()), size, t))
        });
        each.collect()
    }

    pub fn draw(&self, p: &Painter, tex: &TextureHandle, text: &str, mid: Pos2, high: f32, bow: f32, c: Color32) {
        crate::put::note(if self.has(text) { "words" } else { "lacks" }, Rect::from_center_size(mid, vec2(self.wide(text, high), high)), text);
        let mut m = Mesh::with_texture(tex.id());
        for (cell, at, size, turn) in self.stands(text, mid, high, bow) {
            let uv = Rect::from_min_max((cell.min.to_vec2() / self.size).to_pos2(), (cell.max.to_vec2() / self.size).to_pos2());
            quad(&mut m, uv, at, size, turn, c);
        }
        p.add(Shape::mesh(m));
    }
}

/// A number as short as it can be said: 9,950, 12.5K, 340K, 1.2M.
pub fn short(n: u64) -> String {
    let one = |unit: u64, letter: char| if n < 100 * unit && n % unit >= unit / 10 { format!("{}.{}{letter}", n / unit, n % unit / (unit / 10)) } else { format!("{}{letter}", n / unit) };
    match n {
        0..10_000 => commas(n),
        10_000..1_000_000 => one(1_000, 'K'),
        _ => one(1_000_000, 'M'),
    }
}

/// 12345678 as "12,345,678".
pub fn commas(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Numbers in a machine's own numerals and the words between them in its letters, side by side about `at`, no wider than `room`: "12 spins", "5x to 100x".
#[allow(clippy::too_many_arguments)]
pub fn told(p: &Painter, (glyphs, numbers): (&Glyphs, &TextureHandle), (letters, sheet): (&Letters, &TextureHandle), text: &str, at: Pos2, high: f32, room: f32, a: f32) {
    // (How high capitals are beside a number, and how far apart two of them stand.)
    const CAPS: f32 = 0.60;
    const APART: f32 = 0.26;
    let counts = |w: &str| w.starts_with(|c: char| c.is_ascii_digit());
    let wide = |w: &str, high: f32| if counts(w) { glyphs.wide(w, high) } else { letters.wide(w, high * CAPS) };
    // (Words side by side are one.)
    let mut parts = Vec::<String>::new();
    for w in text.split(' ') {
        let w = if counts(w) { w.to_string() } else { caps(w) };
        match parts.last_mut() {
            Some(l) if !counts(l) && !counts(&w) => *l = format!("{l} {w}"),
            _ => parts.push(w),
        }
    }
    let all = |high: f32| parts.iter().map(|w| wide(w, high)).sum::<f32>() + high * APART * (parts.len() - 1) as f32;
    let high = high * (room / all(high).max(1.0)).min(1.0);
    let mut x = at.x - all(high) / 2.0;
    for w in &parts {
        let own = wide(w, high);
        let mid = pos2(x + own / 2.0, at.y);
        if counts(w) {
            glyphs.draw(p, numbers, w, mid + vec2(high * 0.05, high * 0.07), high * 1.03, ink(Color32::BLACK, 0.55 * a), |_| (1.0, Vec2::ZERO, 1.0));
            glyphs.draw(p, numbers, w, mid, high, ink(Color32::WHITE, a), |_| (1.0, Vec2::ZERO, 1.0));
        } else if letters.has(w) {
            letters.draw(p, sheet, w, mid + vec2(0.0, high * 0.09), high * CAPS, 0.0, ink(Color32::WHITE, a));
        } else {
            crate::put::note("lacks", Rect::from_center_size(mid, vec2(own, high)), w);
        }
        x += own + high * APART;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_number_as_its_written() {
        for (n, s) in [(0, "0"), (999, "999"), (1_000, "1,000"), (12_345_678, "12,345,678"), (100_000, "100,000")] {
            assert_eq!(super::commas(n), s);
        }
    }

    #[test]
    fn as_short_as_it_can_be_said() {
        for (n, s) in [(0, "0"), (950, "950"), (9_999, "9,999"), (10_000, "10K"), (12_549, "12.5K"), (99_999, "99.9K"), (340_900, "340K"), (1_000_000, "1M"), (1_250_000, "1.2M")] {
            assert_eq!(super::short(n), s);
        }
    }
}
