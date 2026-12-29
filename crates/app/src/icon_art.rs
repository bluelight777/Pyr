//! What Pyr's icons look like: each one a few shapes on a 24 by 24 grid, drawn once at the exact
//! size it's shown at (tiny-skia: round corners, smooth edges, real holes). `icons.rs` puts them on
//! the screen. Nothing here knows about the window, so a sheet of them can be drawn on its own.

use tiny_skia::{
    BlendMode, Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point, Rect, SpreadMode, Stroke, Transform,
};

/// The grid every icon is drawn on.
pub const GRID: f32 = 24.0;

pub struct Art {
    pub px: Pixmap,
    k: f32,
    at: Transform,
}

/// A path as SVG writes one, in absolute M L H V C Q Z only, and two of our own: `O cx cy r` (a
/// circle) and `R x y w h r` (a rounded rectangle).
fn path(d: &str) -> Path {
    let mut b = PathBuilder::new();
    let mut words = Vec::new();
    let mut cur = String::new();
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() || ch == ' ' || ch == ',' {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            if ch.is_ascii_alphabetic() {
                words.push(ch.to_string());
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    let (mut i, mut op, mut x, mut y) = (0, 'M', 0.0f32, 0.0f32);
    while i < words.len() {
        if let Some(c) = words[i].chars().next().filter(|c| c.is_ascii_alphabetic()) {
            op = c;
            i += 1;
        }
        let n = match op {
            'M' | 'L' => 2,
            'H' | 'V' => 1,
            'C' => 6,
            'Q' => 4,
            'O' => 3,
            'R' => 5,
            _ => 0,
        };
        let v: Vec<f32> = words.iter().skip(i).take(n).map(|w| w.parse().unwrap_or(0.0)).collect();
        i += n;
        if v.len() < n {
            break;
        }
        match op {
            'M' => b.move_to(v[0], v[1]),
            'L' => b.line_to(v[0], v[1]),
            'H' => b.line_to(v[0], y),
            'V' => b.line_to(x, v[0]),
            'C' => b.cubic_to(v[0], v[1], v[2], v[3], v[4], v[5]),
            'Q' => b.quad_to(v[0], v[1], v[2], v[3]),
            'O' => b.push_circle(v[0], v[1], v[2]),
            'R' => {
                let (l, t, r, m, c) = (v[0], v[1], v[0] + v[2], v[1] + v[3], v[4].min(v[2] / 2.0).min(v[3] / 2.0));
                let q = c * 0.4477;
                b.move_to(l + c, t);
                b.line_to(r - c, t);
                b.cubic_to(r - q, t, r, t + q, r, t + c);
                b.line_to(r, m - c);
                b.cubic_to(r, m - q, r - q, m, r - c, m);
                b.line_to(l + c, m);
                b.cubic_to(l + q, m, l, m - q, l, m - c);
                b.line_to(l, t + c);
                b.cubic_to(l, t + q, l + q, t, l + c, t);
                b.close();
            }
            _ => b.close(),
        }
        match op {
            'H' => x = v[0],
            'V' => y = v[0],
            'O' | 'R' | 'Z' => {}
            _ => (x, y) = (v[n - 2], v[n - 1]),
        }
    }
    b.finish().unwrap_or_else(|| PathBuilder::from_rect(Rect::from_xywh(0.0, 0.0, 0.01, 0.01).unwrap()))
}

fn ink(cut: bool) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::WHITE);
    p.anti_alias = true;
    if cut {
        p.blend_mode = BlendMode::DestinationOut;
    }
    p
}

fn round(width: f32) -> Stroke {
    Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }
}

impl Art {
    /// An empty one, `w` by `h` pixels, `k` pixels to a grid unit.
    pub fn new(w: u32, h: u32, k: f32) -> Self {
        Self { px: Pixmap::new(w.max(1), h.max(1)).expect("a size"), k, at: Transform::from_scale(k, k) }
    }

    /// Turned `deg` about the grid's middle from here on (0: straight again).
    fn turn(&mut self, deg: f32) {
        self.at = Transform::from_rotate_at(deg, 12.0, 12.0).post_scale(self.k, self.k);
    }

    fn fill(&mut self, d: &str) {
        self.px.fill_path(&path(d), &ink(false), FillRule::Winding, self.at, None);
    }

    /// Filled, its corners rounded by `w` / 2 (and that much bigger all round).
    fn soft(&mut self, d: &str, w: f32) {
        self.fill(d);
        self.stroke(d, w, false);
    }

    fn cut(&mut self, d: &str) {
        self.px.fill_path(&path(d), &ink(true), FillRule::Winding, self.at, None);
    }

    fn stroke(&mut self, d: &str, w: f32, cut: bool) {
        self.px.stroke_path(&path(d), &ink(cut), &round(w), self.at, None);
    }

    /// A line, never thinner than reads on the screen.
    fn line(&mut self, d: &str, w: f32) {
        self.stroke(d, w.max(1.25 / self.k), false);
    }

    /// A line taken out, never thinner than shows.
    fn gap(&mut self, d: &str, w: f32) {
        self.stroke(d, w.max(1.1 / self.k), true);
    }

    fn paint(&mut self, d: &str, c: [u8; 4]) {
        let mut p = ink(false);
        p.set_color_rgba8(c[0], c[1], c[2], c[3]);
        self.px.fill_path(&path(d), &p, FillRule::Winding, self.at, None);
    }

    /// Filled from `y0`'s colour down to `y1`'s.
    fn fade(&mut self, d: &str, y0: f32, y1: f32, stops: &[(f32, [u8; 3])]) {
        let stops = stops.iter().map(|&(t, c)| GradientStop::new(t, Color::from_rgba8(c[0], c[1], c[2], 255))).collect();
        let mut p = ink(false);
        if let Some(s) = LinearGradient::new(Point::from_xy(0.0, y0), Point::from_xy(0.0, y1), stops, SpreadMode::Pad, Transform::identity()) {
            p.shader = s;
        }
        self.px.fill_path(&path(d), &p, FillRule::Winding, self.at, None);
    }
}

/// The line through what's off, and the gap it leaves in the icon under it.
const SLASH: &str = "M3.4 3.4 L20.6 20.6";

/// A handset laid down, both ends at the bottom.
const HANDSET: &str = "M12 6.9 C16.6 6.9 20.4 8.3 22.2 11.1 C23 12.4 23 14.2 22.4 15.6 C22 16.5 21.2 16.9 20.3 16.7 L17.4 16.1 C16.5 15.9 15.9 15.3 15.9 14.4 L15.8 12.4 C14.6 11.9 13.3 11.7 12 11.7 C10.7 11.7 9.4 11.9 8.2 12.4 L8.1 14.4 C8.1 15.3 7.5 15.9 6.6 16.1 L3.7 16.7 C2.8 16.9 2 16.5 1.6 15.6 C1 14.2 1 12.4 1.8 11.1 C3.6 8.3 7.4 6.9 12 6.9 Z";

const SPEAKER: &str = "M3.6 9.6 H6.9 L11.3 5.7 V18.3 L6.9 14.4 H3.6 Z";
const FACE: &str = "M12 2.2 C6.4 2.2 1.8 6.6 1.8 12 C1.8 17.4 6.4 21.8 12 21.8 C13.7 21.8 14.9 20.7 14.9 19.2 C14.9 18.4 14.6 17.8 14.2 17.2 C13.8 16.7 13.6 16.3 13.6 15.7 C13.6 14.4 14.7 13.4 16 13.4 H18.2 C20.6 13.4 22.2 11.8 22.2 9.6 C22.2 5.4 17.6 2.2 12 2.2 Z";
const DABS: [&str; 4] = ["O 6.4 12.6 1.75", "O 8.3 7.8 1.75", "O 13.1 6.1 1.75", "O 17.6 8.6 1.75"];

fn cog() -> String {
    let mut d = String::new();
    // Eight teeth, each narrowing outward.
    for i in 0..8 {
        let mid = i as f32 * 45.0;
        for (off, r) in [(-14.5f32, 7.3f32), (-9.0, 9.7), (9.0, 9.7), (14.5, 7.3)] {
            let a = (mid + off).to_radians();
            d += &format!("{}{:.3} {:.3} ", if d.is_empty() { 'M' } else { 'L' }, 12.0 + r * a.sin(), 12.0 - r * a.cos());
        }
    }
    d + "Z"
}

fn star(outer: f32, inner: f32) -> String {
    let mut d = String::new();
    for i in 0..10 {
        let a = (i as f32 * 36.0).to_radians();
        let r = if i % 2 == 0 { outer } else { inner };
        d += &format!("{}{:.3} {:.3} ", if d.is_empty() { 'M' } else { 'L' }, 12.0 + r * a.sin(), 12.9 - r * a.cos());
    }
    d + "Z"
}

/// Part of a circle about `cx, cy`, from `a0` to `a1` in degrees (0 to the right, on clockwise).
fn arc(cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> String {
    let mut d = String::new();
    for i in 0..=24 {
        let a = (a0 + (a1 - a0) * i as f32 / 24.0).to_radians();
        d += &format!("{}{:.3} {:.3} ", if d.is_empty() { 'M' } else { 'L' }, cx + r * a.cos(), cy + r * a.sin());
    }
    d
}

/// Every icon's shapes by name (some are two: what's in another colour is by itself), to look over.
#[cfg(any(test, feature = "shots"))]
pub const NAMES: &[&str] = &[
    "mic", "mic-off", "headphones", "headphones-off", "camera", "camera-off", "slash", "screen", "gear", "hangup", "phone", "speaker", "speaker-off", "speaker-body",
    "wave-1", "wave-2", "wave-3", "hash", "plus", "close", "lock", "chat", "people", "person", "bell", "info", "search", "add-person", "signal", "reply", "forward", "pencil",
    "pen", "scribble", "chevron", "trash", "smile", "crown", "cloud", "server", "server-lamp", "link", "send", "refresh", "arrow-down", "tray", "leave", "alert",
    "puzzle", "tick", "disc", "disc-tick", "disc-cross", "fullscreen", "fullscreen-exit", "star", "star-line", "palette", "dab-0", "dab-1", "dab-2", "dab-3",
    "stop", "soundboard", "mixer", "clock", "gif", "eye", "monitor", "window", "play", "shield", "shield-tick", "shield-line", "shield-warn", "page", "page-line",
    "copy", "paste", "cut", "select", "more", "block", "pop-out", "pop-in", "compact", "expand", "pin", "keyboard", "book", "globe", "remove-person", "image", "waveform",
    "trophy", "gift", "glass", "chest", "moon", "dice", "calendar",
    "tool-line", "tool-arrow", "tool-box", "tool-ring", "tool-text", "undo",
    "tool-hand", "tool-rubber", "whiteboard", "redo", "unlock",
];

/// `name`'s shapes, in white. `w`: how thick its line is, for the few that are asked for one.
pub fn draw(a: &mut Art, name: &str, w: f32) {
    let off = name.strip_suffix("-off");
    match off.unwrap_or(name) {
        "mic" => {
            a.fill("R 8 1.8 8 13 4");
            a.line("M4.9 11.2 C4.9 15.3 8 18.2 12 18.2 C16 18.2 19.1 15.3 19.1 11.2", 2.1);
            a.line("M12 18.4 V21.4 M8.6 21.6 H15.4", 2.1);
        }
        "headphones" => {
            a.line("M3.5 15.4 V12.6 C3.5 7.6 7.1 3.7 12 3.7 C16.9 3.7 20.5 7.6 20.5 12.6 V15.4", 2.3);
            a.fill("R 2.35 13 5.9 8.4 2.5 R 15.75 13 5.9 8.4 2.5");
        }
        "camera" => {
            a.fill("R 1.4 5.2 14.6 13.6 3.6");
            a.soft("M18.3 10.6 L21.7 8.2 V15.8 L18.3 13.4 Z", 1.7);
        }
        "slash" => a.line(SLASH, 2.3),
        "screen" => {
            a.line("R 2.2 3.6 19.6 13.8 3", 2.0);
            a.line("M8.2 20.9 H15.8", 2.0);
            a.line("M12 13.8 V7.6 M9.1 10.1 L12 7.2 L14.9 10.1", 2.0);
        }
        "gear" => {
            a.soft(&cog(), 1.9);
            a.cut("O 12 12 3.5");
        }
        "hangup" => a.fill(HANDSET),
        "phone" => {
            a.turn(-135.0);
            a.fill(HANDSET);
        }
        "speaker" => {
            a.soft(SPEAKER, 2.0);
            a.line(&arc(11.2, 12.0, 4.7, -42.0, 42.0), 2.0);
            a.line(&arc(11.2, 12.0, 8.9, -44.0, 44.0), 2.0);
        }
        // (The soundboard's volume: a smaller one, three waves lit one at a time.)
        "speaker-body" => a.soft("M2 10 H4.6 L8.6 6.6 V17.4 L4.6 14 H2 Z", 1.8),
        "wave-1" => a.line(&arc(8.4, 12.0, 4.4, -40.0, 40.0), 1.9),
        "wave-2" => a.line(&arc(8.4, 12.0, 8.1, -43.0, 43.0), 1.9),
        "wave-3" => a.line(&arc(8.4, 12.0, 11.8, -45.0, 45.0), 1.9),
        "hash" => a.line("M9.7 3.6 L7.3 20.4 M16.7 3.6 L14.3 20.4 M4.3 8.7 H20.6 M3.4 15.3 H19.7", 2.1),
        "plus" => a.line("M12 4.6 V19.4 M4.6 12 H19.4", w),
        "close" => a.line("M6 6 L18 18 M18 6 L6 18", 2.5),
        "lock" => {
            a.line("M7.6 11.5 V7.7 C7.6 5.1 9.5 3.2 12 3.2 C14.5 3.2 16.4 5.1 16.4 7.7 V11.5", 2.3);
            a.fill("R 4.2 10.2 15.6 11.6 3");
            a.cut("O 12 15 1.6");
            a.gap("M12 15.4 V17.8", 1.5);
        }
        "chat" => {
            a.fill("R 1.9 2.8 20.2 15 4.8");
            a.soft("M7 16.6 V21 L12.2 16.6 Z", 1.5);
            a.cut("O 7.3 10.3 1.35 O 12 10.3 1.35 O 16.7 10.3 1.35");
        }
        "people" => {
            a.fill("O 16.4 8.1 3.3");
            a.fill("M12.5 21 V14.2 C13.6 13.4 15 13.1 16.4 13.1 C20 13.1 22.7 15.6 22.7 19.4 C22.7 20.4 22.1 21 21.1 21 Z");
            let front = "O 8.6 7.3 4 M1.2 19.6 C1.2 15.5 4.5 12.9 8.6 12.9 C12.7 12.9 16 15.5 16 19.6 C16 20.5 15.4 21 14.5 21 H2.7 C1.8 21 1.2 20.5 1.2 19.6 Z";
            a.cut(front);
            a.gap(front, 2.8);
            a.fill(front);
        }
        "person" => a.fill("O 12 7.2 4.7 M3.4 20 C3.4 16 7 13.4 12 13.4 C17 13.4 20.6 16 20.6 20 C20.6 21.1 19.9 21.8 18.8 21.8 H5.2 C4.1 21.8 3.4 21.1 3.4 20 Z"),
        "add-person" => {
            a.fill("O 9.4 7.4 4.3 M1.4 19.9 C1.4 16 4.8 13.3 9.4 13.3 C14 13.3 17.4 16 17.4 19.9 C17.4 20.9 16.7 21.5 15.7 21.5 H3.1 C2.1 21.5 1.4 20.9 1.4 19.9 Z");
            a.line("M19.3 5.4 V12 M16 8.7 H22.6", 2.2);
        }
        "bell" => {
            a.fill("M12 1.8 C8.1 1.8 5.3 4.7 5.3 8.6 V12 L3.3 15.4 C2.6 16.7 3.4 18 4.8 18 H19.2 C20.6 18 21.4 16.7 20.7 15.4 L18.7 12 V8.6 C18.7 4.7 15.9 1.8 12 1.8 Z");
            a.fill("M8.8 19.8 H15.2 C14.9 21.4 13.6 22.4 12 22.4 C10.4 22.4 9.1 21.4 8.8 19.8 Z");
        }
        "info" => {
            a.line("O 12 12 9.4", 2.0);
            a.fill("O 12 7.8 1.4");
            a.line("M12 11.5 V16.4", 2.3);
        }
        "alert" => {
            a.line("O 12 12 9.4", 2.1);
            a.line("M12 7.4 V12.6", 2.4);
            a.fill("O 12 16.3 1.45");
        }
        "search" => {
            a.line("O 10.3 10.3 6.9", 2.4);
            a.line("M15.7 15.7 L20.8 20.8", 2.9);
        }
        "signal" => a.fill("R 2.2 14.6 5 7.6 1.6 R 9.5 9 5 13.2 1.6 R 16.8 3.2 5 19 1.6"),
        "reply" => {
            a.line("M9.4 5 L3.7 10.6 L9.4 16.2", 2.4);
            a.line("M4.2 10.6 H13.6 C17.7 10.6 20.4 13.4 20.4 17.4 V18.8", 2.4);
        }
        // (Reply's, the other way round.)
        "forward" => {
            a.line("M14.6 5 L20.3 10.6 L14.6 16.2", 2.4);
            a.line("M19.8 10.6 H10.4 C6.3 10.6 3.6 13.4 3.6 17.4 V18.8", 2.4);
        }
        "pencil" => {
            a.soft("M3.6 20.4 L4.6 16.2 L13.6 7.2 L16.8 10.4 L7.8 19.4 Z", 1.5);
            a.soft("M16.1 4.7 L17.2 3.6 C17.8 3 18.6 3 19.2 3.6 L20.4 4.8 C21 5.4 21 6.2 20.4 6.8 L19.3 7.9 Z", 1.5);
        }
        // (The pen for drawing on a share: higher, with room under it for its line.)
        "pen" => {
            a.soft("M6.3 16.2 L7.1 12.8 L14.4 5.5 L17.1 8.2 L9.8 15.5 Z", 1.4);
            a.soft("M16.6 3.4 L17.4 2.6 C17.9 2.1 18.6 2.1 19.1 2.6 L20 3.5 C20.5 4 20.5 4.7 20 5.2 L19.2 6 Z", 1.4);
        }
        "tool-line" => a.line("M4.6 19.4 L19.4 4.6", 2.6),
        "tool-arrow" => a.line("M4.4 19.6 L19 5 M9.6 4.6 H19.4 V14.4", 2.6),
        "tool-box" => a.line("R 3.4 4.6 17.2 14.8 1.6", 2.5),
        "tool-ring" => a.line("O 12 12 8.7", 2.5),
        "tool-text" => a.line("M4.8 7.4 V4.6 H19.2 V7.4 M12 4.6 V19.6 M9 19.6 H15", 2.6),
        "undo" => {
            a.line("M8.6 4.4 L4 9 L8.6 13.6", 2.4);
            a.line("M4.4 9 H14.2 C17.6 9 20.2 11.3 20.2 14.4 C20.2 17.5 17.6 19.8 14.2 19.8 H9.4", 2.4);
        }
        // (Undo's, the other way round.)
        "redo" => {
            a.line("M15.4 4.4 L20 9 L15.4 13.6", 2.4);
            a.line("M19.6 9 H9.8 C6.4 9 3.8 11.3 3.8 14.4 C3.8 17.5 6.4 19.8 9.8 19.8 H14.6", 2.4);
        }
        "tool-hand" => a.soft("M5.2 3.6 L18.6 11 L12.6 12.7 L9.6 18.6 Z", 2.2),
        "tool-rubber" => {
            a.soft("M9.2 18.6 L3.9 13.3 L13.6 3.9 L20.1 10.3 L11.8 18.6 Z", 1.8);
            a.gap("M8.4 8.9 L15.2 15.6", 1.8);
            a.line("M9.2 20.2 H20.4", 2.2);
        }
        "whiteboard" => {
            a.line("R 2.6 3.4 18.8 12.6 2", 2.1);
            a.line("M6.8 12 C8.2 7.4 10 7.2 11 9.6 C12 12 13.8 11.8 17.2 7.4", 2.1);
            a.line("M8.6 16.6 L6.6 21.2 M15.4 16.6 L17.4 21.2", 2.1);
        }
        "unlock" => {
            a.line("M7.6 11.5 V7.2 C7.6 4.6 9.4 2.8 11.8 2.8 C13.8 2.8 15.3 3.9 15.9 5.6", 2.3);
            a.fill("R 4.2 10.2 15.6 11.6 3");
            a.cut("O 12 15 1.6");
            a.gap("M12 15.4 V17.8", 1.5);
        }
        "scribble" => a.line("M2.8 21 C5 18.8 6.8 18.8 8.4 20.4 C10 22 11.8 22 13.4 20.4 C14.8 19 16.4 19 17.8 20.2", 2.0),
        "chevron" => a.line("M3.6 7.6 L12 16 L20.4 7.6", 3.6),
        "trash" => {
            a.fill("R 2.9 4.3 18.2 2.7 1.35");
            a.line("M8.7 4.6 C8.7 3.3 9.5 2.6 10.7 2.6 H13.3 C14.5 2.6 15.3 3.3 15.3 4.6", 1.9);
            a.fill("M4.8 8.6 H19.2 L18.4 19.2 C18.2 20.9 17.1 22 15.4 22 H8.6 C6.9 22 5.8 20.9 5.6 19.2 Z");
            a.gap("M9.8 12 L10 18.2 M14.2 12 L14 18.2", 1.6);
        }
        "smile" => {
            a.line("O 12 12 9.3", 2.0);
            a.fill("O 8.7 9.7 1.45 O 15.3 9.7 1.45");
            a.line("M7.6 13.9 C9.4 17.2 14.6 17.2 16.4 13.9", 2.0);
        }
        "crown" => {
            a.soft("M3.2 7.6 L7.9 11.2 L12 5 L16.1 11.2 L20.8 7.6 L19.2 16 H4.8 Z", 1.7);
            a.fill("R 3.9 18.4 16.2 2.9 1.2");
        }
        "cloud" => a.fill("M6.6 19.2 C3.7 19.2 1.6 17.2 1.6 14.6 C1.6 12.2 3.3 10.4 5.7 10 C6.4 6.9 9.1 4.8 12.3 4.8 C16 4.8 18.8 7.3 19.2 10.7 C21.2 11.1 22.6 12.8 22.6 14.9 C22.6 17.4 20.7 19.2 18.1 19.2 Z"),
        "server" => {
            a.fill("R 2.4 3.2 19.2 8 2.6 R 2.4 12.8 19.2 8 2.6");
            a.gap("M6.4 7.2 H11 M6.4 16.8 H11", 1.7);
            a.cut("O 17.4 7.2 1.9 O 17.4 16.8 1.4");
        }
        "server-lamp" => a.fill("O 17.4 7.2 1.5"),
        "link" => {
            a.turn(-45.0);
            a.line("M10 7.4 H6 C3.4 7.4 1.4 9.4 1.4 12 C1.4 14.6 3.4 16.6 6 16.6 H10", 2.4);
            a.line("M14 7.4 H18 C20.6 7.4 22.6 9.4 22.6 12 C22.6 14.6 20.6 16.6 18 16.6 H14", 2.4);
            a.line("M8 12 H16", 2.4);
        }
        "send" => {
            a.soft("M3.4 3.8 L21 12 L3.4 20.2 L5.4 12 Z", 1.9);
            a.gap("M5.4 12 H13.2", 1.7);
        }
        "refresh" => {
            for half in [0.0, 180.0] {
                a.line(&arc(12.0, 12.0, 7.9, half + 22.0, half + 142.0), 2.3);
                let at = |deg: f32, r: f32| {
                    let t = (half + deg).to_radians();
                    format!("{:.3} {:.3}", 12.0 + r * t.cos(), 12.0 + r * t.sin())
                };
                a.soft(&format!("M{} L{} L{} Z", at(172.0, 8.2), at(141.0, 11.0), at(141.0, 4.9)), 1.1);
            }
        }
        "arrow-down" => a.line("M12 2.8 V14.4 M6.9 9.6 L12 14.7 L17.1 9.6", 2.7),
        "tray" => a.line("M3 15.6 V17.6 C3 19.6 4.4 21 6.4 21 H17.6 C19.6 21 21 19.6 21 17.6 V15.6", 2.7),
        "leave" => {
            a.line("M12.8 3.2 H6.4 C4.5 3.2 3.2 4.5 3.2 6.4 V17.6 C3.2 19.5 4.5 20.8 6.4 20.8 H12.8", 2.3);
            a.line("M9.6 12 H20.6 M16.4 7.5 L20.9 12 L16.4 16.5", 2.3);
        }
        "puzzle" => {
            a.fill("R 2.2 7.2 14.8 14.8 2.8");
            a.fill("O 9.6 5 3.2 R 8 5 3.2 4 0.1");
            a.fill("O 19.2 14.6 3.2 R 15 13 4 3.2 0.1");
            a.cut("O 3.6 14.6 2.5 O 9.6 20.8 2.5");
        }
        "tick" => a.line("M5 12.8 L9.8 17.4 L19 7", 3.3),
        "calendar" => {
            a.line("R 3 4.6 18 16.4 3.8", 2.1);
            a.line("M3.4 10 H20.6 M8 2.4 V6.6 M16 2.4 V6.6", 2.1);
        }
        "moon" => a.soft("M20.4 14.9 C19.3 15.4 18.1 15.6 16.9 15.6 C12.1 15.6 8.4 11.9 8.4 7.1 C8.4 5.9 8.6 4.7 9.1 3.6 C5.4 5 3 8.4 3 12.3 C3 17.2 6.8 21 11.7 21 C15.6 21 19 18.6 20.4 14.9 Z", 1.2),
        "dice" => {
            a.line("R 3 3 18 18 4.4", 2.1);
            for (x, y) in [(8.2, 8.2), (15.8, 8.2), (12.0, 12.0), (8.2, 15.8), (15.8, 15.8)] {
                a.fill(&format!("O {x} {y} 1.6"));
            }
        }
        "disc" => a.fill("O 12 12 10.8"),
        "disc-tick" => a.line("M7.2 12.4 L10.6 15.7 L16.9 8.7", 2.6),
        "disc-cross" => a.line("M8.2 8.2 L15.8 15.8 M15.8 8.2 L8.2 15.8", 2.5),
        "fullscreen" => {
            for q in 0..4 {
                a.turn(90.0 * q as f32);
                a.line("M1.3 7.8 V4.4 C1.3 2.5 2.5 1.3 4.4 1.3 H7.8", w);
            }
        }
        "fullscreen-exit" => {
            for q in 0..4 {
                a.turn(90.0 * q as f32);
                a.line("M7.8 1.3 V4.7 C7.8 6.6 6.6 7.8 4.7 7.8 H1.3", w);
            }
        }
        "star" => a.soft(&star(10.2, 5.2), 2.2),
        "star-line" => a.line(&star(10.2, 5.0), 2.0),
        "palette" => {
            a.fill(FACE);
            for d in DABS {
                a.cut(d);
            }
        }
        "dab-0" | "dab-1" | "dab-2" | "dab-3" => a.fill(DABS[(name.as_bytes()[4] - b'0') as usize]),
        "stop" => a.fill("R 4.4 4.4 15.2 15.2 3.6"),
        // (The casino's news, 0.16.29.)
        "trophy" => {
            a.line("M7 4.6 H3.4 C3.4 8.6 4.8 10.6 8 11 M17 4.6 H20.6 C20.6 8.6 19.2 10.6 16 11", 1.9);
            a.soft("M7.4 3.4 H16.6 V8.4 C16.6 11.8 14.8 13.8 12 13.8 C9.2 13.8 7.4 11.8 7.4 8.4 Z", 1.4);
            a.line("M12 14 V18.4", 2.6);
            a.fill("R 7 18.2 10 3.2 1.3");
        }
        "gift" => {
            a.line("M12 7.6 C8.4 7.6 6.2 6.4 6.9 4.2 C7.6 2.2 11 3 12 7.4 C13 3 16.4 2.2 17.1 4.2 C17.8 6.4 15.6 7.6 12 7.6", 1.9);
            a.fill("R 2.8 7.8 18.4 4.8 1.5 R 4.4 11.6 15.2 9.8 1.9");
            a.gap("M4 12.9 H20", 1.0);
            a.gap("M12 7.8 V21.6", 2.0);
        }
        "glass" => {
            a.line("M3.8 4 H20.2 L12 13.2 Z", 2.1);
            a.fill("M7 7.4 H17 L12 13 Z");
            a.line("M12 13.4 V20 M7.6 20.6 H16.4", 2.1);
        }
        "chest" => {
            a.fill("M2.4 10.4 V9.4 C2.4 6 4.8 3.8 8 3.8 H16 C19.2 3.8 21.6 6 21.6 9.4 V10.4 Z");
            a.fill("R 2.4 12 19.2 8.6 1.8");
            a.gap("O 12 12.4 3.4", 1.6);
            a.fill("O 12 12.4 2.7");
            a.cut("O 12 12.1 0.95 R 11.5 12.2 1 2 0.4");
        }
        "soundboard" => {
            a.fill("R 1.8 1.8 9 9 2.4 R 1.8 13.2 9 9 2.4 R 13.2 13.2 9 9 2.4");
            a.fill("O 14.6 9.4 1.6");
            a.line(&arc(14.2, 9.8, 4.0, -86.0, -4.0), 1.9);
            a.line(&arc(14.2, 9.8, 7.1, -88.0, -2.0), 1.9);
        }
        "mixer" => {
            for (x, y) in [(4.6, 15.4), (12.0, 7.6), (19.4, 12.6)] {
                a.line(&format!("M{x} 2.8 V21.2"), 2.0);
                a.gap(&format!("M{} {y} H{}", x - 1.6, x + 1.6), 6.6);
                a.fill(&format!("R {} {} 6.4 4.4 1.7", x - 3.2, y - 2.2));
            }
        }
        "clock" => {
            a.line("O 12 12 9.6", 2.2);
            a.line("M12 6.7 V12.2 L15.6 14.4", 2.2);
        }
        "gif" => {
            a.line("R 1.2 4 21.6 16 4", 1.9);
            a.line("M9.4 9.7 C8.8 9 8 8.7 7.2 8.7 C5.6 8.7 4.6 10.1 4.6 12 C4.6 13.9 5.6 15.3 7.2 15.3 C8.6 15.3 9.5 14.3 9.5 12.6 H7.7", 1.7);
            a.line("M12.5 8.7 V15.3 M19 8.7 H15.6 V15.3 M15.6 12.2 H18.4", 1.7);
        }
        "eye" => {
            a.line("M1.5 12 C4.2 7.3 7.8 4.9 12 4.9 C16.2 4.9 19.8 7.3 22.5 12 C19.8 16.7 16.2 19.1 12 19.1 C7.8 19.1 4.2 16.7 1.5 12 Z", 2.1);
            a.fill("O 12 12 3.5");
        }
        "monitor" => {
            a.line("R 2 3.4 20 13.4 2.8", 2.1);
            a.line("M12 17 V20.6 M7.4 20.7 H16.6", 2.1);
        }
        "window" => {
            a.line("R 2 3.8 20 16.4 3.2", 2.1);
            a.line("M2.4 9 H21.6", 1.8);
            a.fill("O 5.7 6.5 1 O 8.8 6.5 1 O 11.9 6.5 1");
        }
        "play" => a.soft("M8 5.4 V18.6 L18.8 12 Z", 3.2),
        "shield" => a.fill(SHIELD),
        "shield-line" => a.line("M12 2.6 L19.6 5.2 C20.1 5.4 20.4 5.8 20.4 6.4 V11.4 C20.4 16.2 17.2 19.6 12 21.4 C6.8 19.6 3.6 16.2 3.6 11.4 V6.4 C3.6 5.8 3.9 5.4 4.4 5.2 Z", 2.1),
        "shield-tick" => a.line("M7.9 12 L10.9 14.9 L16.2 8.9", 2.6),
        "shield-warn" => {
            a.line("M12 7 V12.4", 2.7);
            a.fill("O 12 16.4 1.6");
        }
        "page" => a.fill(PAGE),
        "page-line" => {
            a.line(PAGE, 1.6);
            a.line("M14.4 1.8 V5.6 C14.4 6.9 15.1 7.6 16.4 7.6 H20.2", 1.6);
        }
        "copy" => {
            a.fill("R 8.4 8.4 13.2 13.2 3.2");
            a.line("M5.4 15.4 C3.6 15.4 2.6 14.3 2.6 12.6 V5.6 C2.6 3.8 3.8 2.6 5.6 2.6 H12.6 C14.3 2.6 15.4 3.6 15.4 5.4", 2.1);
        }
        "paste" => {
            a.line("R 3.8 4.2 16.4 17.2 3.2", 2.1);
            a.fill("R 7.8 1.8 8.4 5 1.8");
            a.line("M8.2 12 H15.8 M8.2 16.2 H13", 1.9);
        }
        "cut" => {
            a.line("O 5.6 6.4 2.9 O 5.6 17.6 2.9", 2.1);
            a.line("M8.2 8 L20.6 17.8 M8.2 16 L20.6 6.2", 2.2);
        }
        "select" => {
            for q in 0..4 {
                a.turn(90.0 * q as f32);
                a.line("M2.6 7.8 V5.6 C2.6 3.8 3.8 2.6 5.6 2.6 H7.8", 2.1);
            }
            a.turn(0.0);
            a.fill("R 7 7 10 10 2.2");
        }
        "more" => a.fill("O 4.6 12 2.2 O 12 12 2.2 O 19.4 12 2.2"),
        "block" => {
            a.line("O 12 12 9.2", 2.4);
            a.line("M5.7 5.7 L18.3 18.3", 2.4);
        }
        "pop-out" => {
            a.line("M11 4 H6.4 C4.5 4 3.2 5.3 3.2 7.2 V17.6 C3.2 19.5 4.5 20.8 6.4 20.8 H16.8 C18.7 20.8 20 19.5 20 17.6 V13", 2.2);
            a.line("M14.6 3.2 H20.8 V9.4 M20.4 3.6 L11.6 12.4", 2.3);
        }
        // (And back in again: the arrow the other way.)
        "pop-in" => {
            a.line("M11 4 H6.4 C4.5 4 3.2 5.3 3.2 7.2 V17.6 C3.2 19.5 4.5 20.8 6.4 20.8 H16.8 C18.7 20.8 20 19.5 20 17.6 V13", 2.2);
            a.line("M12 5.8 V12 H18.2 M12.4 11.6 L20.8 3.2", 2.3);
        }
        // (A window, and the slim one it folds to in its corner.)
        "compact" => {
            a.line("R 2 4 20 16 3", 2.1);
            a.cut("R 11.2 1 14 22 2");
            a.fill("R 13.2 3 8.8 18 2.4");
        }
        "expand" => {
            a.line("M14 3.4 H20.6 V10 M20.2 3.8 L13.6 10.4", 2.4);
            a.line("M10 20.6 H3.4 V14 M3.8 20.2 L10.4 13.6", 2.4);
        }
        "pin" => {
            a.soft("M8.6 3.2 H15.4 L14.6 10 L17.8 14 H6.2 L9.4 10 Z", 1.7);
            a.line("M12 15 V21.6", 2.1);
        }
        "keyboard" => {
            a.line("R 1.8 5 20.4 14 3", 2.0);
            a.fill("O 6.4 9.8 1.2 O 10.1 9.8 1.2 O 13.9 9.8 1.2 O 17.6 9.8 1.2");
            a.line("M8 14.6 H16", 2.0);
        }
        "book" => a.line("M12 6.4 C10 4.6 6.6 4 2.6 4.4 V18.6 C6.6 18.2 10 18.8 12 20.4 C14 18.8 17.4 18.2 21.4 18.6 V4.4 C17.4 4 14 4.6 12 6.4 Z M12 6.4 V20", 2.1),
        "globe" => {
            a.line("O 12 12 9.3", 2.1);
            a.line("M2.9 12 H21.1 M12 2.7 C8.2 6.4 8.2 17.6 12 21.3 C15.8 17.6 15.8 6.4 12 2.7 Z", 1.8);
        }
        "remove-person" => {
            a.fill("O 9.4 7.4 4.3 M1.4 19.9 C1.4 16 4.8 13.3 9.4 13.3 C14 13.3 17.4 16 17.4 19.9 C17.4 20.9 16.7 21.5 15.7 21.5 H3.1 C2.1 21.5 1.4 20.9 1.4 19.9 Z");
            a.line("M16 8.7 H22.6", 2.2);
        }
        "image" => {
            a.line("R 2 3.6 20 16.8 3.2", 2.1);
            a.fill("O 7.8 8.9 1.9");
            a.soft("M5.6 16.8 L10 12.4 L12.4 14.8 L15.6 11 L18.6 16.8 Z", 1.2);
        }
        "waveform" => a.line("M3 10.4 V13.6 M7.5 7 V17 M12 3.6 V20.4 M16.5 8 V16 M21 10.4 V13.6", 2.4),
        _ => {}
    }
    a.turn(0.0);
    if off.is_some() {
        a.gap(SLASH, 5.9);
    }
}

const SHIELD: &str = "M12.7 1.5 L20.3 4.1 C21.1 4.4 21.6 5.1 21.6 5.9 V11.4 C21.6 16.8 18 20.7 12.5 22.6 C12.2 22.7 11.8 22.7 11.5 22.6 C6 20.7 2.4 16.8 2.4 11.4 V5.9 C2.4 5.1 2.9 4.4 3.7 4.1 L11.3 1.5 C11.8 1.3 12.2 1.3 12.7 1.5 Z";
const PAGE: &str = "M6.6 1.8 H13.4 C14.1 1.8 14.7 2 15.2 2.5 L19.5 6.8 C20 7.3 20.2 7.9 20.2 8.6 V19.4 C20.2 21.1 19.1 22.2 17.4 22.2 H6.6 C4.9 22.2 3.8 21.1 3.8 19.4 V4.6 C3.8 2.9 4.9 1.8 6.6 1.8 Z";

/// The crown's own size, in its units (at 1: the member list's).
pub const CROWN: (f32, f32) = (18.9, 12.8);

/// The Owner's crown, in colour: three points sweeping up to a bead each, lit from the top, on a
/// band with a ruby between two sapphires.
pub fn crown(a: &mut Art) {
    const DEEP: [u8; 4] = [0x9a, 0x55, 0x0c, 255];
    // The points: a darker edge all round, then the gold.
    let body = "M2.9 9.4 L1.9 3.6 C3.2 5.5 4.5 6.3 5.7 5.9 C7.3 5.4 8.6 3.8 9.45 1.9 C10.3 3.8 11.6 5.4 13.2 5.9 C14.4 6.3 15.7 5.5 17 3.6 L16 9.4 Z";
    let mut p = ink(false);
    p.set_color_rgba8(DEEP[0], DEEP[1], DEEP[2], 255);
    a.px.stroke_path(&path(body), &p, &round(1.1), a.at, None);
    a.fade(body, 2.4, 9.4, &[(0.0, [0xff, 0xec, 0x9c]), (0.45, [0xff, 0xcc, 0x45]), (1.0, [0xf0, 0x9a, 0x1e])]);
    // A glint down the middle one.
    a.paint("M9.2 3.6 C8.6 5 7.8 6.1 6.8 6.7 C7.6 6.9 8.6 6.2 9.2 5 Z", [255, 255, 255, 150]);
    // The beads.
    for (x, y, r) in [(1.75, 3.1, 1.45), (9.45, 1.6, 1.6), (17.15, 3.1, 1.45)] {
        a.paint(&format!("O {x} {y} {r}"), DEEP);
        a.fade(&format!("O {x} {y} {}", r - 0.42), y - r, y + r, &[(0.0, [0xff, 0xf6, 0xc8]), (1.0, [0xff, 0xc2, 0x3a])]);
    }
    // The band, and its stones.
    a.paint("R 2.1 8.7 14.7 4 1.25", DEEP);
    a.fade("R 2.6 9.2 13.7 3 0.85", 9.2, 12.2, &[(0.0, [0xff, 0xe0, 0x7a]), (1.0, [0xf5, 0xa8, 0x28])]);
    for (x, r, c, lit) in [(5.4, 0.95, [0x2f, 0x7d, 0xf6, 255], [0xbf, 0xdc, 0xff, 255]), (13.5, 0.95, [0x2f, 0x7d, 0xf6, 255], [0xbf, 0xdc, 0xff, 255]), (9.45, 1.3, [0xe6, 0x26, 0x4c, 255], [0xff, 0xc4, 0xce, 255])] {
        a.paint(&format!("O {x} 10.7 {r}"), c);
        a.paint(&format!("O {} {} {}", x - r * 0.3, 10.7 - r * 0.35, r * 0.32), lit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every icon draws something, and none of it runs off its square.
    #[test]
    fn each_icon_fits_its_square() {
        for name in NAMES {
            let n = 96;
            let mut a = Art::new(n, n, n as f32 / GRID);
            draw(&mut a, name, 2.4);
            let at = |x: u32, y: u32| a.px.pixel(x, y).map_or(0, |p| p.alpha());
            assert!((0..n).any(|x| (0..n).any(|y| at(x, y) > 200)), "{name} is empty");
            assert!((0..n).all(|i| at(i, 0).max(at(i, n - 1)).max(at(0, i)).max(at(n - 1, i)) < 200), "{name} runs off its square");
        }
        let mut a = Art::new(19, 13, 1.0);
        crown(&mut a);
        assert!(a.px.pixel(9, 6).is_some_and(|p| p.alpha() == 255));
    }
}
