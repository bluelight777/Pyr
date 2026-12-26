//! Poker's MMR at a glance: each tier's color and emblem (a cut gem in a hexagon, in the
//! tier's colors, crowned at the top two). The ladder and my own climb are drawn by `casino::pages`.

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, vec2};
use pyr_poker::rating::Tier;

pub fn color(t: Tier) -> Color32 {
    match t {
        Tier::Bronze => Color32::from_rgb(0xc0, 0x7a, 0x48),
        Tier::Silver => Color32::from_rgb(0xc4, 0xcc, 0xd8),
        Tier::Gold => Color32::from_rgb(0xf5, 0xc4, 0x51),
        Tier::Platinum => Color32::from_rgb(0x5f, 0xd8, 0xc8),
        Tier::Diamond => Color32::from_rgb(0x6a, 0xa8, 0xff),
        Tier::Master => Color32::from_rgb(0xc2, 0x7a, 0xff),
        Tier::Grandmaster => Color32::from_rgb(0xff, 0x5a, 0x5a),
    }
}

fn mix(a: Color32, b: Color32, k: f32) -> Color32 {
    crate::casino::mix(a, b, k)
}

/// A tier's emblem, `r` across from its middle to a corner.
pub fn emblem(p: &egui::Painter, c: Pos2, r: f32, t: Tier) {
    let base = color(t);
    let hex = |rad: f32| -> Vec<Pos2> {
        (0..6)
            .map(|k| {
                let a = (k as f32 * 60.0 - 90.0).to_radians();
                c + vec2(a.cos(), a.sin()) * rad
            })
            .collect()
    };
    p.add(Shape::convex_polygon(hex(r + 1.6), Color32::from_black_alpha(170), Stroke::NONE));
    p.add(Shape::convex_polygon(hex(r), mix(base, Color32::BLACK, 0.45), Stroke::new((r * 0.09).max(1.0), mix(base, Color32::WHITE, 0.3))));
    // The gem: a lit top, a shadowed bottom.
    let g = hex(r * 0.62);
    p.add(Shape::convex_polygon(g.clone(), base, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![g[5], g[0], g[1], c], mix(base, Color32::WHITE, 0.45), Stroke::NONE));
    p.add(Shape::convex_polygon(vec![g[2], g[3], g[4], c], mix(base, Color32::BLACK, 0.25), Stroke::NONE));
    if t >= Tier::Master {
        // A crown over it.
        crate::icons::crown(p, Rect::from_center_size(c - vec2(0.0, r * 1.18), vec2(r * 1.1, r * 0.7)), Color32::from_rgb(0xff, 0xd7, 0x6a));
    }
}

/// A bot's way of playing, in a word or two.
pub fn kind_name(k: pyr_poker::bots::persona::Kind) -> &'static str {
    use pyr_poker::bots::persona::Kind;
    match k {
        Kind::Pro => "a pro",
        Kind::Maniac => "a maniac",
        Kind::Lag => "loose and aggressive",
        Kind::Nit => "a nit",
        Kind::Rock => "a rock",
        Kind::Trapper => "a trapper",
        Kind::Station => "a calling station",
        Kind::Gambler => "a gambler",
        Kind::Grinder => "a grinder",
        Kind::Bully => "a bully",
        Kind::Wildcard => "a wildcard",
    }
}
