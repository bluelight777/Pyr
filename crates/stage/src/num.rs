//! Numbers and words drawn out of a game's own picture of them.

use std::collections::HashMap;

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, Vec2, pos2, vec2};

use crate::brush::quad;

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

#[cfg(test)]
mod tests {
    #[test]
    fn a_number_as_its_written() {
        for (n, s) in [(0, "0"), (999, "999"), (1_000, "1,000"), (12_345_678, "12,345,678"), (100_000, "100,000")] {
            assert_eq!(super::commas(n), s);
        }
    }
}
