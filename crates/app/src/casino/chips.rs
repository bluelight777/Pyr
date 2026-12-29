//! The casino's chips and the dealer's button (0.16.29). Blue, Dec 24, of the casino: "this looks cheap, please improve the graphics on Pyr
//! Casino", and "I want an Emphasis on Poker". They were flat circles and ovals with dots on them. These are pictures of real ones, from a
//! model (`rebuild/tools/release-0.16.29/chips.py`): each value's, in each of the three sets there are to unlock, twice round so a stack isn't
//! one chip over and over, all seen from a little above, so that what's stacked stands up off the felt.

use std::sync::Mutex;

use eframe::egui::{self, Color32, Mesh, Painter, Pos2, Rect, Shape, pos2, vec2};

use super::sharp;

/// What there's a chip for.
pub const VALUES: [u64; 12] = [1, 5, 25, 100, 500, 1_000, 5_000, 25_000, 100_000, 500_000, 1_000_000, 5_000_000];
/// How much higher each chip of a stack is than the one under it, in chips' radii: as thick as one is, from up there.
pub const STEP: f32 = 0.2093;
/// How far down a chip's foot is from the middle of its face, in radii.
pub const FOOT: f32 = 0.788 + STEP;
/// How big a chip's picture is, and how far over its middle the chip's face is, in radii.
const PICTURE: f32 = 2.4;
const FACE: f32 = STEP / 2.0;
/// A set's picture holds them all side by side: each value, twice round.
const ACROSS: u32 = 24;

/// The set that's mine (a look's id; empty: the first one). Mine are what I see at every table, as the felt is.
static MINE: Mutex<String> = Mutex::new(String::new());

pub fn set_mine(set: &str) {
    if let Ok(mut m) = MINE.lock()
        && *m != set
    {
        *m = set.to_string();
    }
}

fn picture(set: &str) -> &'static str {
    match set {
        "chips_neon" => "chips-neon",
        "chips_gold" => "chips-gold",
        "chips_onyx" => "chips-onyx",
        "chips_glass" => "chips-glass",
        _ => "chips-classic",
    }
}

/// Which of them says `value`, or the most there is under it.
fn which(value: u64) -> u32 {
    VALUES.iter().rposition(|v| *v <= value).unwrap_or(0) as u32
}

/// A soft shadow on the felt round `c`, `a` across the half and `b` down it.
pub(super) fn shade(p: &Painter, c: Pos2, a: f32, b: f32, dark: u8) {
    const N: u32 = 28;
    let mut m = Mesh::default();
    m.colored_vertex(c, Color32::from_black_alpha(dark));
    for (k, alpha) in [(0.62, dark), (1.0, 0)] {
        for i in 0..N {
            let (s, x) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            m.colored_vertex(c + vec2(x * a * k, s * b * k), Color32::from_black_alpha(alpha));
        }
    }
    for i in 0..N {
        let j = (i + 1) % N;
        m.add_triangle(0, 1 + i, 1 + j);
        m.add_triangle(1 + i, 1 + N + i, 1 + N + j);
        m.add_triangle(1 + i, 1 + N + j, 1 + j);
    }
    p.add(Shape::mesh(m));
}

/// `chips` one on another, `r` across the half, the middle of the lowest's face at `c`, each `step` radii over the last; in `set` (empty: mine).
pub fn stack(p: &Painter, c: Pos2, r: f32, chips: &[u64], step: f32, set: &str) {
    if chips.is_empty() || r <= 0.5 {
        return;
    }
    shade(p, c + vec2(r * 0.12, r * (FOOT - 0.62)), r * 1.30, r * 1.02, 120);
    draw(p, c, r, chips, step, set, 1.0);
}

/// One chip by itself (in the rack, on its way somewhere), `lift` for one that's off the felt: its shadow's further from it.
pub fn one(p: &Painter, c: Pos2, r: f32, value: u64, lift: bool) {
    let (down, dark) = if lift { (0.52, 90) } else { (0.34, 110) };
    shade(p, c + vec2(r * 0.12, r * down), r * 1.25, r * 1.0, dark);
    draw(p, c, r, &[value], STEP, "", 1.0);
}

/// A chip coming down onto a stack of `on` of them (the middle of the lowest's face at `c`), `k` of the way.
pub fn landing(p: &Painter, c: Pos2, r: f32, value: u64, on: usize, k: f32) {
    draw(p, c - vec2(0.0, (on as f32 * STEP + 1.1 * (1.0 - k)) * r), r, &[value], STEP, "", k);
}

fn draw(p: &Painter, c: Pos2, r: f32, chips: &[u64], step: f32, set: &str, solid: f32) {
    /// (`sharp::tex` makes nothing wider.)
    const WIDEST: f32 = 4096.0;
    let mine;
    let set = if set.is_empty() {
        mine = MINE.lock().map(|m| m.clone()).unwrap_or_default();
        picture(&mine)
    } else {
        picture(set)
    };
    let ppp = p.ctx().pixels_per_point();
    let side = (PICTURE * r * ppp).round().max(6.0) / ppp;
    let which_of = |i: usize, v: u64| which(v) * 2 + (i as u32 + v as u32 % 3) % 2;
    let at = |i: usize| {
        let at = c - vec2(side / 2.0, side / 2.0 + (i as f32 * step - FACE) * r);
        pos2((at.x * ppp).round() / ppp, (at.y * ppp).round() / ppp)
    };
    // (All of them in one picture, side by side. That's as wide as a graphics card is sure to take; bigger than that, each has its own.)
    if side * ppp * ACROSS as f32 > WIDEST {
        for (i, v) in chips.iter().enumerate() {
            let on = Rect::from_min_size(at(i), vec2(side, side));
            if !sharp::draw(p, set, (which_of(i, *v), ACROSS), on, (0.5, 0.5), 0.0, Color32::WHITE.gamma_multiply(solid)) {
                p.add(egui::epaint::EllipseShape::filled(on.center() - vec2(0.0, FACE * r), vec2(r, r * 0.788), super::chip_colors(*v).0));
            }
        }
        return;
    }
    let strip = Rect::from_min_size(Pos2::ZERO, vec2(side * ACROSS as f32, side));
    let Some((tex, _)) = sharp::tex(p, set, (0, 1), strip, (0.5, 0.5)) else {
        // (Till its picture's made: what's bet is never out of sight.)
        for (i, v) in chips.iter().enumerate() {
            let at = c - vec2(0.0, i as f32 * step * r);
            p.add(egui::epaint::EllipseShape::filled(at, vec2(r, r * 0.788), super::chip_colors(*v).0));
        }
        return;
    };
    let mut m = Mesh::with_texture(tex.id());
    for (i, v) in chips.iter().enumerate() {
        let k = which_of(i, *v) as f32;
        let uv = Rect::from_min_max(pos2(k / ACROSS as f32, 0.0), pos2((k + 1.0) / ACROSS as f32, 1.0));
        m.add_rect_with_uv(Rect::from_min_size(at(i), vec2(side, side)), uv, Color32::WHITE.gamma_multiply(solid));
    }
    p.add(Shape::mesh(m));
}

/// The dealer's button, lying on the felt at `c`.
pub fn button(p: &Painter, c: Pos2, r: f32) {
    shade(p, c + vec2(r * 0.12, r * 0.36), r * 1.3, r * 1.05, 120);
    let side = PICTURE * r;
    if !sharp::draw(p, "dealer-button", (0, 1), Rect::from_center_size(c + vec2(0.0, FACE * r), vec2(side, side)), (0.5, 0.5), 0.0, Color32::WHITE) {
        p.circle_filled(c, r * 0.9, Color32::from_rgb(0xf6, 0xf3, 0xec));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every value there's a chip for has its own, whatever's asked; and the rack's are all among them.
    #[test]
    fn every_value_has_its_chip() {
        for (i, v) in VALUES.iter().enumerate() {
            assert_eq!(which(*v) as usize, i);
            assert_eq!(which(*v + *v / 5) as usize, i, "a bit over it");
        }
        assert_eq!((which(0), which(u64::MAX)), (0, 11));
        assert!(super::super::CHIPS.iter().all(|v| VALUES.contains(v)));
    }

    /// Each set's picture holds twelve values twice round, each in a square of its own with room round it; no two values look alike, and neither
    /// do the sets.
    #[test]
    fn the_pictures_hold_them_all() {
        let mut faces: Vec<Vec<u8>> = Vec::new();
        for set in ["", "chips_neon", "chips_gold", "chips_onyx", "chips_glass"] {
            let (_, data) = super::super::pics::bytes(picture(set)).expect("its picture");
            let img = image::load_from_memory(data).unwrap().to_rgba8();
            let s = img.height();
            assert_eq!(img.width(), s * ACROSS, "{set}");
            for k in 0..ACROSS {
                let at = |x: f32, y: f32| *img.get_pixel(k * s + (x * s as f32) as u32, (y * s as f32) as u32);
                assert!([(0.02, 0.5), (0.98, 0.5), (0.5, 0.03), (0.5, 0.97)].iter().all(|(x, y)| at(*x, *y)[3] == 0), "{set} {k} runs into the next");
                // (Where its face's edge is, to the left, between two of its spots or on one; and its middle's solid.)
                assert_eq!(at(0.5, 0.45)[3], 255, "{set} {k}");
                let ring: Vec<u8> = (0..48).flat_map(|i| { let (sin, cos) = (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos(); let c = at(0.5 + cos * 0.86 / PICTURE, 0.5 - FACE / PICTURE + sin * 0.86 * 0.788 / PICTURE); [c[0], c[1], c[2]] }).collect();
                faces.push(ring);
            }
        }
        let far = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as u32).sum::<u32>() / a.len() as u32;
        let n = ACROSS as usize;
        for i in 0..faces.len() {
            for j in (0..i).filter(|j| *j / n == i / n && *j / 2 != i / 2) {
                assert!(far(&faces[i], &faces[j]) > 7, "{i} and {j} look alike: {}", far(&faces[i], &faces[j]));
            }
        }
        // (A hundred, whose spots are the set's own. From 25,000 up they're gold in the first set too.)
        assert!([(6, n + 6), (6, 2 * n + 6), (n + 6, 2 * n + 6)].iter().all(|(a, b)| far(&faces[*a], &faces[*b]) > 7), "the sets look alike");
    }

    /// However big they're drawn, a chip's the chip it says it is: past the size where all of them side by side are too wide for one picture, each is
    /// drawn from its own part of it.
    #[test]
    fn a_big_chip_is_the_right_one() {
        for ppp in [1.0f32, 2.0] {
            for r in [20.0, 70.0, 120.0] {
                let ctx = egui::Context::default();
                let side = (PICTURE * r * ppp).round() / ppp;
                let mut seen: Vec<(Rect, Rect)> = Vec::new();
                for _ in 0..600 {
                    let raw = egui::RawInput { viewports: [(egui::ViewportId::ROOT, egui::ViewportInfo { native_pixels_per_point: Some(ppp), ..Default::default() })].into_iter().collect(), ..Default::default() };
                    let out = ctx.run(raw, |ctx| stack(&ctx.layer_painter(egui::LayerId::background()), pos2(400.0, 400.0), r, &[1_000], STEP, "chips_gold"));
                    // (Its picture's place, and which part of the picture: the shadow under it has none.)
                    seen = out
                        .shapes
                        .iter()
                        .filter_map(|s| match &s.shape {
                            Shape::Mesh(m) if m.texture_id != egui::TextureId::default() => Some((m.calc_bounds(), Rect::from_points(&m.vertices.iter().map(|v| v.uv).collect::<Vec<_>>()))),
                            Shape::Rect(q) => q.brush.as_ref().map(|b| (q.rect, b.uv)),
                            _ => None,
                        })
                        .collect();
                    if !seen.is_empty() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                let (at, uv) = *seen.first().unwrap_or_else(|| panic!("nothing drawn at {r}, {ppp}"));
                assert!((at.width() - side).abs() < 1.0, "{at:?} for {side}");
                // One of all of them side by side, while they're no wider than a picture may be; past that, all of one of its own.
                let part = if side * ppp * ACROSS as f32 > 4096.0 { 1.0 } else { 1.0 / ACROSS as f32 };
                assert!((uv.width() - part).abs() < 0.001, "{uv:?} of its picture at {r}, {ppp}");
            }
        }
    }

    /// A stack stands on its foot: the lowest chip where it's put, the rest over it, all in one go.
    #[test]
    fn a_stack_is_one_drawing() {
        let ctx = egui::Context::default();
        let mut meshes: Vec<Mesh> = Vec::new();
        for _ in 0..400 {
            let out = ctx.run(Default::default(), |ctx| stack(&ctx.layer_painter(egui::LayerId::background()), pos2(100.0, 100.0), 10.0, &[1_000, 1_000, 25], STEP, "chips_gold"));
            meshes = out.shapes.into_iter().filter_map(|s| if let Shape::Mesh(m) = s.shape { Some((*m).clone()) } else { None }).collect();
            if meshes.len() == 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let [_, m] = &meshes[..] else { panic!("{} drawings", meshes.len()) };
        assert_eq!(m.vertices.len(), 12, "three chips");
        let b = m.calc_bounds();
        assert!((b.bottom() - (100.0 + 12.0 + FACE * 10.0)).abs() < 1.1 && (b.top() - (100.0 - 12.0 + FACE * 10.0 - 2.0 * STEP * 10.0)).abs() < 1.1, "{b:?}");
    }
}
