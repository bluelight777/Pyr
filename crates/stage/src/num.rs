//! Numbers and words drawn out of a game's own picture of them.

use std::collections::HashMap;

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, Vec2, pos2, vec2};

use crate::brush::{ink, quad, smooth};
use crate::slab::caps;

/// Where each of them is in the picture, and how tall a line of them is there.
pub struct Glyphs {
    size: Vec2,
    line: f32,
    all: HashMap<char, Rect>,
    /// How wide a figure's place is where each has one of its own, in parts of a line's height.
    place: f32,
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
        // (As wide as they are by and large: a one has some room about it, a nought a hair less than among its own.)
        let mut g = Glyphs { size: vec2(n(&v["size"][0]), n(&v["size"][1])), line: n(&v["line"]), all, place: 0.0 };
        g.place = "023456789".chars().filter_map(|c| g.all.get(&c)).map(|r| g.step(r, 1.0)).sum::<f32>() / 9.0 / g.line;
        g
    }

    /// How wide `c`'s place is, in parts of a line's height.
    fn its_place(&self, c: char) -> f32 {
        if c.is_ascii_digit() { self.place } else { self.all.get(&c).map_or(0.0, |r| self.step(r, 1.0) / self.line) }
    }

    /// How wide `text` is where every figure has a place of its own, for a line that's 1 high.
    pub fn even(&self, text: &str) -> f32 {
        text.chars().map(|c| self.its_place(c)).sum()
    }

    /// A number that rolls over ([`Rolls`]) about `at`: as high as `most` where there's room for it.
    pub fn rolled(&self, p: &Painter, tex: &TextureHandle, n: &Rolls, now: f64, (at, most, room): (Pos2, f32, f32), c: Color32) {
        let mut m = Mesh::with_texture(tex.id());
        for f in n.figures(self, now, (at, most, room)) {
            let Some(r) = self.all.get(&f.what) else { continue };
            let uv = Rect::from_min_max((r.min.to_vec2() / self.size).to_pos2(), (r.max.to_vec2() / self.size).to_pos2());
            let k = f.high / self.line;
            // (They stand on one line, as in [`Glyphs::draw`]; what's rolling over is seen from above or from below, and has less light on it.)
            let mid = f.at + vec2(self.line * 0.0225 * k, (r.height() - self.line) * k / 2.0 * f.tall);
            quad(&mut m, uv, mid, r.size() * k * vec2(1.0, f.tall), 0.0, c.gamma_multiply(f.tall.powf(0.8)));
        }
        p.add(Shape::mesh(m));
    }

    /// How close they stand: a bit over each other, as the painter's own words do.
    fn step(&self, r: &Rect, k: f32) -> f32 {
        (r.width() - self.line * 0.045) * k
    }

    /// Whether all of it can be written.
    pub fn has(&self, text: &str) -> bool {
        text.chars().all(|c| c == ' ' || self.all.contains_key(&c))
    }

    /// How wide a line of them `high` is.
    pub fn wide(&self, text: &str, high: f32) -> f32 {
        let k = high / self.line;
        text.chars().map(|c| if c == ' ' { high * 0.30 } else { self.all.get(&c).map_or(0.0, |r| self.step(r, k)) }).sum()
    }

    /// `text` about `at`, `high` tall. `each` says of each how it stands: how much bigger, how far off its place, how it's coloured.
    pub fn draw(&self, p: &Painter, tex: &TextureHandle, text: &str, at: Pos2, high: f32, c: Color32, each: impl Fn(usize) -> (f32, Vec2, f32)) {
        let k = high / self.line;
        if !self.has(text) {
            crate::put::note("lacks", Rect::from_center_size(at, Vec2::splat(high)), text);
        }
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

/// A number that goes up by and by, and is there to be read while it does: a jackpot's. Every figure has a place of its own, as wide as any other's; those that are to be others roll over to them, once each and
/// the last of them first; and then all of it stands still for a while. (It ran through every number between, each as wide as its own figures were, so that all of it shook with every spin. Blue, Dec 30: "I
/// don't like the jittery numbers, make them smoother".)
#[derive(Clone, Copy, Debug)]
pub struct Rolls {
    was: u64,
    is: u64,
    since: f64,
}

/// How long a figure takes to roll over; how much later the next one to the left of it sets out; and how long all of it stands still before it rolls over again, at the least.
const ROLL: f32 = 0.80;
const AFTER: f32 = 0.07;
const RESTS: f32 = 1.5;

/// One of the figures of a number that rolls over: where the middle of it is, how high the line is, and how tall it's seen (1: from straight ahead).
#[derive(Clone, Copy, Debug)]
pub struct Figure {
    pub what: char,
    pub at: Pos2,
    pub high: f32,
    pub tall: f32,
}

impl Rolls {
    /// So much there is, and it stands.
    pub fn stands(n: u64) -> Rolls {
        Rolls { was: n, is: n, since: f64::NEG_INFINITY }
    }

    /// The more of the two it's between.
    pub fn most(&self) -> u64 {
        self.was.max(self.is)
    }

    /// How long it's on its way, till the last of them has come to stand.
    fn lasts(&self) -> f32 {
        let (a, b) = (self.was.to_string(), self.is.to_string());
        let many = a.len().max(b.len());
        let same = if a.len() == b.len() { a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count() } else { 0 };
        ROLL + AFTER * (many - same).saturating_sub(1) as f32
    }

    /// There's so much now: it rolls over to that once it has stood for a while (or as soon as it stands, when it's less: somebody's taken it). Whether it has just set out, and to more.
    pub fn goes(&mut self, to: u64, now: f64) -> bool {
        let rests = if to > self.is { RESTS } else { 0.0 };
        if to == self.is || now - self.since < (self.lasts() + rests) as f64 {
            return false;
        }
        let more = to > self.is;
        *self = Rolls { was: self.is, is: to, since: now };
        more
    }

    /// Where every figure of it is just now, the last of them first.
    pub fn figures(&self, g: &Glyphs, now: f64, (at, most, room): (Pos2, f32, f32)) -> Vec<Figure> {
        let gone = (now - self.since).min(100.0) as f32;
        let texts = [commas(self.was), commas(self.is)];
        // How far over all of it is, as far as how wide it is goes; and how far the figure that has so many to the right of it.
        let whole = smooth(gone, 0.0, self.lasts());
        let over = |right: usize| smooth(gone - AFTER * right as f32, 0.0, ROLL);
        let [was, is] = texts.each_ref().map(|t| {
            let wide = g.even(t);
            let first = t.chars().next().unwrap_or('0');
            // (What's seen of it is in the middle: a one at its front has more room before it than the others.)
            let slack = g.all.get(&first).map_or(0.0, |r| g.place - g.step(r, 1.0) / g.line);
            (wide, most.min(room / wide.max(0.1)), slack / 4.0)
        });
        let [wide, high, slack] = [(was.0, is.0), (was.1, is.1), (was.2, is.2)].map(|(a, b)| a + (b - a) * whole);
        let (a, b): (Vec<char>, Vec<char>) = (texts[0].chars().rev().collect(), texts[1].chars().rev().collect());
        let up = if self.is >= self.was { -1.0 } else { 1.0 };
        let mut x = at.x + (wide / 2.0 - slack) * high;
        let (mut right, mut all) = (0, Vec::with_capacity(b.len() + 4));
        for i in 0..a.len().max(b.len()) {
            let (old, new) = (a.get(i).copied(), b.get(i).copied());
            let Some(some) = new.or(old) else { break };
            let mid = pos2(x - g.its_place(some) / 2.0 * high, at.y);
            x -= g.its_place(some) * high;
            let u = if old == new { 1.0 } else { over(right) };
            // (A cube that's rolled over by one side: what was goes over its edge, and what's to be comes up after it.)
            let turn = u * std::f32::consts::FRAC_PI_2;
            for (what, turned, way) in [(old, turn, up), (new, std::f32::consts::FRAC_PI_2 - turn, -up)] {
                let tall = turned.cos();
                if let Some(what) = what.filter(|_| tall > 0.01) {
                    all.push(Figure { what, at: mid + vec2(0.0, way * turned.sin() * high / 2.0), high, tall });
                }
            }
            right += usize::from(some.is_ascii_digit());
        }
        all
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

/// A number as short as it can be said: 9,950, 12.5K, 340K, 1.2M, 4.9B, 1,250B.
pub fn short(n: u64) -> String {
    let one = |unit: u64, letter: char| if n < 100 * unit && n % unit >= unit / 10 { format!("{}.{}{letter}", n / unit, n % unit / (unit / 10)) } else { format!("{}{letter}", commas(n / unit)) };
    match n {
        0..10_000 => commas(n),
        10_000..1_000_000 => one(1_000, 'K'),
        1_000_000..1_000_000_000 => one(1_000_000, 'M'),
        _ => one(1_000_000_000, 'B'),
    }
}

/// The same where it says all of it, and is a good deal shorter: 116M, 1.25M, 12,345K; else as it's written out.
pub fn brief(n: u64) -> String {
    let whole = commas(n);
    let some = [(1_000_000_000, 'B'), (1_000_000, 'M'), (1_000, 'K')].into_iter().find(|(unit, _)| n >= *unit && n % (unit / 100) == 0).map(|(unit, letter)| {
        let part = format!("{:02}", n % unit / (unit / 100));
        let part = part.trim_end_matches('0');
        format!("{}{}{part}{letter}", commas(n / unit), if part.is_empty() { "" } else { "." })
    });
    some.filter(|s| s.len() + 1 < whole.len()).unwrap_or(whole)
}

/// So where that takes no more than `most` letters, or else as short as it can be said: for a price tag, or a line cut in brass, that have only so much room.
pub fn close(n: u64, most: usize) -> String {
    Some(brief(n)).filter(|t| t.len() <= most).unwrap_or_else(|| short(n))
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
    use super::*;

    /// A jackpot's number as it's shown on the first of the machines that has one.
    fn figures() -> Glyphs {
        Glyphs::read(include_str!("../assets/asgard/numbers.json"))
    }

    /// The jackpots don't shake: as they grow, no figure ever leaves its place to either side, each that's another rolls over once, evenly, and all of them stand still for a good while in between. (Blue, Dec 30:
    /// "I don't like the jittery numbers, make them smoother and less like they are".)
    #[test]
    fn a_growing_number_stands_still_but_for_what_rolls() {
        let g = figures();
        let place = (pos2(500.0, 200.0), 100.0, 700.0);
        let mut n = Rolls::stands(104_419_212);
        let at = |n: &Rolls, now: f64| {
            let mut x: Vec<f32> = n.figures(&g, now, place).iter().map(|f| f.at.x).collect();
            x.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
            x
        };
        let (still, mut now, mut set_out, mut moving, mut was) = (at(&n, 0.0), 1.0, Vec::new(), 0, Vec::<Figure>::new());
        for frame in 0..60 * 40 {
            // (Somebody spins five times a second, at five hundred chips to it each.)
            let to = 104_419_212 + frame / 12 * 517;
            if n.goes(to, now) {
                set_out.push(now);
            }
            assert_eq!(at(&n, now), still, "at {now}: not one of them goes to the side");
            let all = n.figures(&g, now, place);
            let rolls = all.iter().filter(|f| f.tall < 0.999).count();
            moving += usize::from(rolls > 0);
            for f in &all {
                // (A figure that's seen now and was a frame ago has gone a little way at the most, up.)
                if let Some(b) = was.iter().filter(|b| b.what == f.what && (b.at.x - f.at.x).abs() < 1e-3).min_by(|a, b| (a.at.y - f.at.y).abs().total_cmp(&(b.at.y - f.at.y).abs())) {
                    assert!((-0.06 * f.high..=0.001).contains(&(f.at.y - b.at.y)), "{} went {} in a frame", f.what, f.at.y - b.at.y);
                }
                assert!((f.at.y - place.0.y).abs() + f.high * f.tall / 2.0 < f.high * 0.72, "it stays in its room");
            }
            was = all;
            now += 1.0 / 60.0;
        }
        assert!(set_out.windows(2).all(|w| w[1] - w[0] > 2.3) && set_out.len() > 12, "one roll, then a rest: {set_out:?}");
        assert!(moving < 60 * 40 / 2, "it stands more than it moves: {moving}");
    }

    /// It comes to stand on just the number it was to go to, one more figure or one fewer and taken or not; and what it says is in the middle.
    #[test]
    fn a_number_that_rolls_ends_where_it_should() {
        let g = figures();
        for (from, to) in [(9_999_999, 10_000_250), (1_000, 999), (104_419_212, 100_000_000), (0, 5), (88, 88_888_888_888)] {
            let mut n = Rolls::stands(from);
            n.goes(to, 50.0);
            let all = n.figures(&g, 60.0, (pos2(0.0, 0.0), 100.0, 700.0));
            let said: String = all.iter().rev().map(|f| f.what).collect();
            assert_eq!(said, commas(to));
            let (last, first) = (all.first().unwrap(), all.last().unwrap());
            let edge = |f: &Figure| g.step(&g.all[&f.what], 1.0) / g.line * f.high / 2.0;
            let mid = (first.at.x - edge(first) + last.at.x + edge(last)) / 2.0;
            assert!(mid.abs() < 100.0 * 0.075, "{said}: {mid} off the middle");
            assert!(all.iter().all(|f| f.tall > 0.999 && f.at.y.abs() < 0.01));
        }
    }

    #[test]
    fn a_number_as_its_written() {
        for (n, s) in [(0, "0"), (999, "999"), (1_000, "1,000"), (12_345_678, "12,345,678"), (100_000, "100,000")] {
            assert_eq!(super::commas(n), s);
        }
    }

    /// Short where that says all of it, and only where it's worth it.
    #[test]
    fn short_and_all_of_it() {
        for (n, s) in [(0, "0"), (950, "950"), (1_000, "1K"), (1_250, "1,250"), (35_000, "35K"), (35_500, "35,500"), (116_000, "116K"), (1_160_000, "1.16M"), (11_600_000, "11.6M"), (12_345_000, "12,345K")] {
            assert_eq!(super::brief(n), s);
        }
        for (n, s) in [(116_000_000, "116M"), (116_500_000, "116.5M"), (1_000_000_000, "1B"), (104_003_000_000, "104,003M"), (12_345_678, "12,345,678"), (2_500_000_000_000, "2,500B")] {
            assert_eq!(super::brief(n), s);
        }
    }

    /// A price tag says all of it, wherever there's room for that.
    #[test]
    fn close_to_it() {
        for (n, most, s) in [(1_164_000, 6, "1,164K"), (1_020_000, 6, "1.02M"), (80_650_000, 6, "80.65M"), (8_065_000, 6, "8,065K"), (950, 6, "950"), (12_345, 6, "12,345"), (123_456, 6, "123K"), (322_500, 7, "322,500"), (1_164_250, 6, "1.1M"), (117_500_000, 7, "117.5M"), (6_172_500_000, 7, "6.1B"), (0, 6, "0")] {
            assert_eq!(super::close(n, most), s, "{n}");
        }
        // (Every price there is on a fish, at every stake: all of it.)
        use pyr_poker::casino::show::{BETS, fish::RULES};
        let mut cut = Vec::new();
        for bet in BETS {
            for worth in RULES.prices.iter().flat_map(|p| p.iter().map(|p| p.0 as u64)).flat_map(|p| RULES.worth.into_iter().flatten().map(move |k| (p * k as u64).div_ceil(1_000))) {
                let n = bet * worth / 100;
                if super::close(n, 7) != super::brief(n) {
                    cut.push(n);
                }
            }
        }
        assert!(cut.is_empty(), "these aren't said whole: {cut:?}");
    }

    #[test]
    fn as_short_as_it_can_be_said() {
        for (n, s) in [(0, "0"), (950, "950"), (9_999, "9,999"), (10_000, "10K"), (12_549, "12.5K"), (99_999, "99.9K"), (340_900, "340K"), (1_000_000, "1M"), (1_250_000, "1.2M"), (999_999_999, "999M"), (1_000_000_000, "1B"), (4_950_000_000, "4.9B"), (1_250_000_000_000, "1,250B")] {
            assert_eq!(super::short(n), s);
        }
    }
}
