//! Nine Lives, as it's seen: a tomb with the sun coming in, and the Pharaoh beside the reels with his cat on his shoulder.
//!
//! What it has in common with the other machines is in `kit.rs`, and its reels in `reels.rs`. Its own are the nine cats that sit on the lintel, one for each of her lives (one that's lost goes up in smoke, with a
//! halo), the stone paw that comes down on the reels once they're all gone, and the book that chooses.

use std::collections::VecDeque;

use egui::{Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::lives::{BLACK, BOOK, Beat, CAT, CELLS, COLS, KINDS, LINES, LIVES, Places, ROWS, RULES, SUN};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{Sky, WHOLE, along, back, comes, flares, ink, light, mix, out, over, pic, pic4, quad, ribbon, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, uv};
use crate::kit::{MOMENT, Cell, Cue, Doing, GLAD, Kit, Lay, Look, Place, Scene, climb, fits, hash, sixteenth};
use crate::num::commas;
use crate::reels::{LEAP, Pays, Reels, Way, joins};
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "plate" => kept("lives/plate.webp"),
        "letters" => kept("lives/letters.webp"),
        "symbols" => kept("lives/symbols.webp"),
        "numbers" => kept("lives/numbers.webp"),
        "titles" => kept("lives/titles.webp"),
        "signs" => kept("lives/signs.webp"),
        "frame" => kept("lives/frame.webp"),
        "logo" => kept("lives/logo.webp"),
        "back" => kept("lives/back.webp"),
        "back2" => kept("lives/back2.webp"),
        "him" => kept("lives/him.webp"),
        _ => return None,
    })
}

/// Its film.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("lives/him.mp4"))
}

include!("../assets/lives/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 208, 98);
const TURQUOISE: Color32 = Color32::from_rgb(64, 224, 208);
const LAPIS: Color32 = Color32::from_rgb(72, 110, 240);
const JADE: Color32 = Color32::from_rgb(74, 255, 150);
/// The fires of the tomb, the two bowls first: where in its picture, and how far their light goes.
const FIRES: [(f32, f32, f32); 6] = [(0.058, 0.610, 0.34), (0.942, 0.610, 0.34), (0.131, 0.430, 0.22), (0.866, 0.430, 0.22), (0.275, 0.505, 0.17), (0.725, 0.505, 0.17)];
/// The green winds round the pillars of the tomb once it's woken, as they're painted: which way they go.
const WINDS: [&[(f32, f32)]; 4] = [
    &[(0.023, 0.485), (0.028, 0.403), (0.057, 0.346), (0.107, 0.321), (0.142, 0.277), (0.132, 0.232)],
    &[(0.226, 0.560), (0.213, 0.515), (0.237, 0.467), (0.270, 0.445), (0.283, 0.418)],
    &[(0.904, 0.504), (0.922, 0.460), (0.954, 0.434), (0.975, 0.384), (0.957, 0.327)],
    &[(0.911, 0.321), (0.883, 0.314), (0.854, 0.283), (0.854, 0.232)],
];
const EMBER: Color32 = Color32::from_rgb(255, 150, 66);
const SAND: Color32 = Color32::from_rgb(222, 190, 140);
const NIGHT: Color32 = Color32::from_rgb(22, 13, 20);

/// In the sheet: her paw in gold, a bowl of milk, and a paw of stone.
const PAW: usize = 10;
const MILK: usize = 11;
const STONE: usize = 12;

include!("../assets/lives/plate.rs");

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 2281.0, y: 1630.0 },
    window: Rect { min: Pos2 { x: 244.0, y: 412.0 }, max: Pos2 { x: 2037.0, y: 1504.0 } },
    cols: COLS,
    rows: ROWS,
    sum: Pos2 { x: 1140.0, y: 1556.0 },
    meter: Rect { min: Pos2 { x: 236.0, y: 1500.0 }, max: Pos2 { x: 752.0, y: 1628.0 } },
    him: Vec2 { x: 720.0, y: 1094.0 },
    top: 127.0,
    ends: 0.82,
    lap: 170.0,
    tall: 0.78,
    left: false,
};

/// Where it's written which spin it is, in the tomb: at the frame's right foot.
fn counter(lay: &Lay) -> Rect {
    Rect::from_min_max(lay.frame.min + vec2(1_528.0, 1_500.0) * lay.k, lay.frame.min + vec2(2_044.0, 1_628.0) * lay.k)
}

/// The three ways to go in, as they're said; and what goes with each.
const WAYS: [(&str, &str, usize); 3] = [("A bowl of milk", "Something small is chosen.", MILK), ("A nap in the sun", "It could be anything.", SUN as usize), ("The best chair", "One of the best is chosen.", CAT as usize)];

/// How long till she strikes, once she's had enough; and from then on, till the first paw's down, and from one to the next (seconds).
const STRIKES: f32 = 1.0;
const PAWS: (f32, f32) = (0.42, 0.26);
/// How many claws she has out.
const CLAWS: usize = 4;
/// What he does when he's glad: he dances, the cat on his shoulder.
const DANCES: usize = 1;

/// What runs past in the reels, about as often as it falls.
fn strip(n: u64) -> (u8, u32) {
    const MANY: [u8; 40] = [0, 1, 2, 2, 3, 3, 4, 4, 4, 5, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6, 7, 7, 7, 7, 7, 7, 7, 8, 8, 8, 8, 8, 8, 8, 9, 1, 3, 5, 7];
    (MANY[(n % 40) as usize], 0)
}

fn each(at: Places) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |i| at & (1 << i) != 0)
}

/// The colour that goes with each of them.
const SHINES: [Color32; KINDS] = [GOLD, GOLD, Color32::from_rgb(190, 160, 255), LAPIS, GOLD, Color32::from_rgb(90, 230, 130), Color32::from_rgb(200, 120, 255), Color32::from_rgb(255, 130, 90), TURQUOISE];

pub struct Lives {
    reels: Reels,
    /// How many she has left (as it's seen), and how many there were as they last came back, and since when.
    left: u32,
    came: (u32, f64),
    /// (What was kept as that was looked at last.)
    kept: u64,
    /// Those on their way up: which place, and since when.
    ghosts: Vec<(usize, f64)>,
    /// What's chosen in there; and what's being chosen, since when.
    chosen: Vec<u8>,
    choosing: Option<(u8, f64)>,
    /// Her paws: what they leave, on which reels (from the left), since when the first comes down.
    paws: Option<(u8, Vec<usize>, f64)>,
    /// Her claws have gone over the reels: since when.
    clawed: Option<f64>,
    /// Reels that fill from what lies there already: which of them, what with, since when.
    fills: Vec<(usize, u8, f64)>,
    /// Lines that pay: which, how far along it, since when, what colour.
    lines: Vec<Pays>,
    /// They're in the tomb; which spin it is; and how far in it is, as it's seen.
    tomb: bool,
    spin: u32,
    inside: f32,
    /// How far its own scene has come in behind it all, evenly from 0 to 1.
    scene: f32,
    /// As it's asked how: so many things will be chosen.
    begins: u32,
}

impl Lives {
    /// Where one of the nine sits, on the lintel, and how high they are.
    fn seat(lay: &Lay, i: usize) -> (Pos2, f32) {
        let high = 206.0 * lay.k;
        (lay.frame.min + vec2(340.0 + 200.0 * i as f32, 262.0 - 100.0) * lay.k, high)
    }

    /// Where what's chosen hangs: on the lintel, from the middle outwards.
    fn hangs(lay: &Lay, n: usize) -> (Pos2, f32) {
        let x = [560.0, 1_720.0, 400.0, 1_880.0, 250.0, 2_030.0][n.min(5)];
        (lay.frame.min + vec2(x, 336.0) * lay.k, 150.0 * lay.k)
    }

    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d) = (lay.area, smooth(self.scene, 0.0, 1.0));
        let (Some(fx), Some(back)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let within = (d > 0.0).then(|| k.art.here("back2", How::AsItIs)).flatten();
        let b = if within.is_some() { d } else { 0.0 };
        let t = now as f32;
        // (The tomb wakes where it stands: its fires gutter and flare up green, it's night over the hole in the roof, and last the two black cats open their eyes. That's a picture of its own, line on line with the everyday one.)
        let sways = hall + vec2((now * 0.09).sin() as f32 * area.width() * 0.005, 0.0);
        let tomb = Sky::new(Rect::from_center_size(area.center(), area.size() * (1.03 + 0.06 * d)).translate(sways));
        let tall = tomb.tall();
        if b < 1.0 {
            tomb.draws(p, back.id(), Color32::WHITE);
        }
        if let Some(x) = within {
            if b >= 1.0 {
                tomb.draws(p, x.id(), Color32::WHITE);
            } else {
                // (It goes out from the fires.)
                let come = |at: Pos2| smooth(1.35 * b - FIRES.iter().map(|(x, y, _)| vec2((at.x - x) * 16.0 / 9.0, at.y - y).length()).fold(9.0, f32::min), 0.0, 0.34);
                tomb.net(p, x.id(), None, |at, _| ink(Color32::WHITE, come(at)));
                tomb.net(p, fx.id(), Some(uv(bit::DOT).center()), |at, _| light(JADE, 1.5 * come(at) * (1.0 - come(at))));
            }
        }
        // Fire, and the sun through the hole in the roof; the moon, when it's woken.
        let mut m = Mesh::with_texture(fx.id());
        let (day, night, flare) = ((1.0 - 3.0 * b).max(0.0), over(b, 0.05, 0.5), (over(b, 0.05, 0.3) * (1.0 - over(b, 0.3, 0.9))).powi(2));
        for (i, (x, y, big)) in FIRES.into_iter().enumerate() {
            let u = t * (5.0 + i as f32 * 0.7) + i as f32 * 2.1;
            let burns = 0.05 * u.sin() + 0.04 * (u * 2.3).sin();
            quad(&mut m, uv(bit::SOFT), tomb.at(x, y), Vec2::splat(tall * big), 0.0, light(EMBER, (0.30 + burns) * day));
            quad(&mut m, uv(bit::SOFT), tomb.at(x, y), Vec2::splat(tall * big * (1.15 + 1.1 * flare)), 0.0, light(JADE, (0.26 + burns) * night + 0.55 * flare));
        }
        let shaft = 0.12 + 0.03 * (t * 0.5).sin();
        quad(&mut m, uv(bit::SOFT), tomb.at(0.60, 0.26), vec2(tall * 0.62, tall * 1.15), 0.42, light(mix(Color32::from_rgb(255, 226, 170), Color32::from_rgb(150, 206, 255), b), shaft));
        if b > 0.0 {
            // (Its eyes, mist along the floor, the gold that catches the light, and sparks that go along the green winds round the pillars.)
            let eyes = over(b, 0.72, 1.0);
            for (x, y) in [(0.1966f32, 0.351f32), (0.8037, 0.353)] {
                let u = 0.5 + 0.5 * (t * 0.9).sin();
                quad(&mut m, uv(bit::SOFT), tomb.at(x, y), Vec2::splat(tall * (0.12 + 0.05 * u) * (1.0 + 1.4 * eyes * (1.0 - eyes) * 4.0)), 0.0, light(JADE, (0.40 + 0.35 * u) * eyes));
            }
            for i in 0..8u64 {
                let u = (t * (0.012 + 0.016 * hash(i, 51)) + hash(i, 52)).fract();
                quad(&mut m, uv(bit::SOFT), tomb.at(1.3 * u - 0.15, 0.80 + 0.17 * hash(i, 53)), vec2(tall * 0.55, tall * 0.075), 0.0, light(JADE, 0.11 * b * (u * std::f32::consts::PI).sin()));
            }
            for i in 0..18u64 {
                let a = (0.5 + 0.5 * (t * (1.1 + hash(i, 54)) + 6.3 * hash(i, 55)).sin()).powi(7);
                let x = if i % 2 == 0 { 0.02 + 0.27 * hash(i, 56) } else { 0.72 + 0.26 * hash(i, 56) };
                quad(&mut m, uv(bit::GLINT), tomb.at(x, 0.755 + 0.21 * hash(i, 57)), Vec2::splat(tall * (0.016 + 0.020 * hash(i, 58))), 0.3 * t, light(if i % 3 == 0 { JADE } else { GOLD }, a * b));
            }
            for i in 0..WINDS.len() * 5 {
                let u = (t * 0.11 + i as f32 * 0.2 + 0.07 * hash(i as u64, 59)).fract();
                let (x, y) = along(WINDS[i % WINDS.len()], u);
                let at = tomb.at(x, y) + vec2((t * 1.7 + i as f32 * 2.4).sin(), (t * 1.3 + i as f32 * 1.9).cos()) * tall * 0.006;
                let a = b * (u * std::f32::consts::PI).sin();
                quad(&mut m, uv(bit::SOFT), at, Vec2::splat(tall * 0.050), 0.0, light(JADE, 0.42 * a));
                quad(&mut m, uv(bit::GLINT), at, Vec2::splat(tall * 0.020), 0.6 * t + i as f32, light(Color32::from_rgb(214, 255, 232), 0.9 * a));
            }
        }
        p.add(Shape::mesh(m));
        // Dust in the light, and embers over the bowls.
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..46u64 {
            let t = (now * (0.018 + 0.03 * hash(i, 5) as f64) + hash(i, 6) as f64).fract() as f32;
            let sway = (now as f32 * (0.4 + hash(i, 7)) + i as f32).sin();
            let at = pos2(area.left() + area.width() * (0.25 + 0.55 * hash(i, 8) + 0.015 * sway), area.top() + area.height() * (0.9 * t));
            quad(&mut m, uv(bit::SOFT), at, Vec2::splat(area.height() * (0.006 + 0.007 * hash(i, 9))), 0.0, light(mix(Color32::from_rgb(255, 232, 180), Color32::from_rgb(176, 255, 214), b), 0.55 * (t * std::f32::consts::PI).sin()));
        }
        for i in 0..22u64 {
            let t = (now * (0.22 + 0.2 * hash(i, 15) as f64) + hash(i, 16) as f64).fract() as f32;
            let from = tomb.at(if i % 2 == 0 { 0.058 } else { 0.942 }, 0.60);
            let at = from + vec2((hash(i, 17) - 0.5) * 0.06 * area.width() + 8.0 * (t * 9.0 + i as f32).sin(), -t * 0.22 * area.height());
            quad(&mut m, uv(bit::SPARK), at, Vec2::splat(area.height() * 0.012 * (1.0 - t)), 0.0, light(mix(EMBER, JADE, b), 0.9 * (1.0 - t)));
        }
        p.add(Shape::mesh(m));
    }

    fn window(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (r, d) = (lay.reels, smooth(self.inside, 0.0, 1.0));
        let in_it = r.expand2(vec2(12.0, 8.0) * lay.k);
        let clip = p.with_clip_rect(in_it.intersect(p.clip_rect()));
        let (hi, lo) = (mix(Color32::from_rgb(58, 38, 40), Color32::from_rgb(46, 30, 92), d), mix(Color32::from_rgb(24, 14, 20), Color32::from_rgb(16, 9, 40), d));
        pic4(&clip, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), in_it, [hi, hi, lo, lo]);
        let mut m = Mesh::with_texture(fx.id());
        quad(&mut m, uv(bit::SOFT), pos2(r.center().x, r.top()), vec2(r.width() * 1.3, r.height() * 0.8), 0.0, light(mix(EMBER, TURQUOISE, d), 0.14 + 0.02 * (now as f32 * 1.3).sin()));
        clip.add(Shape::mesh(m));
        for c in 1..COLS {
            let x = r.left() + c as f32 * lay.cell.x;
            clip.rect_filled(Rect::from_min_max(pos2(x - 1.0, in_it.top()), pos2(x + 1.0, in_it.bottom())), 0.0, Color32::from_rgba_unmultiplied(255, 220, 150, 22));
        }
        // The reel that might bring the third book.
        let two = self.reels.cells.iter().enumerate().filter(|(i, c)| c.sym == BOOK && self.reels.stands(i / ROWS)).count() >= 2;
        if two && let Some(c) = (0..COLS).find(|c| !self.reels.stands(*c)) {
            let q = Rect::from_min_size(pos2(r.left() + c as f32 * lay.cell.x, in_it.top()), vec2(lay.cell.x, in_it.height()));
            let a = 0.42 + 0.16 * (now as f32 * 14.0).sin();
            pic4(&clip, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), q, [light(GOLD, a), light(GOLD, a), light(TURQUOISE, a * 0.5), light(TURQUOISE, a * 0.5)]);
        }
        k.fx.draw(&clip, fx.id(), Layer::Under, now);
        self.reels.draw_joined(
            k,
            &clip,
            lay,
            now,
            |s| {
                let mut w = Way { big: if s.sym == SUN { 0.98 } else { 0.90 }, ..Way::default() };
                // (Where a reel's filled, it's what fills it.)
                w.hide = s.i.is_some_and(|i| self.fills.iter().any(|(c, ..)| *c == i / ROWS));
                match s.sym {
                    BOOK => (w.big, w.glow, w.rays, w.turn) = (1.02, Some((GOLD, 2.0)), Some(GOLD.gamma_multiply(0.6)), 0.04 * (now as f32 * 1.9).sin()),
                    CAT => w.glow = Some((GOLD.gamma_multiply(0.45), 1.6)),
                    x if self.chosen.contains(&x) => (w.glow, w.rays) = (Some((SHINES[x as usize], 1.8)), Some(SHINES[x as usize].gamma_multiply(0.45))),
                    _ => {}
                }
                w
            },
            |p, fx| joins(p, fx, lay, &self.lines, k.clock, |l, x| lay.at(x * ROWS + LINES[l][x] as usize)),
        );
        for (c, kind, since) in &self.fills {
            self.slab(k, &clip, lay, *c, *kind, (k.clock - since) as f32, now);
        }
        k.fx.draw(&clip, fx.id(), Layer::Board, now);
        self.scratches(k, &clip, lay);
        self.stone(k, &clip, lay, now);
    }

    /// A reel that's full of it, from the middle up and down.
    #[allow(clippy::too_many_arguments)]
    fn slab(&self, k: &Kit, p: &Painter, lay: &Lay, c: usize, kind: u8, t: f32, now: f64) {
        let (Some(fx), Some(syms), Some(white)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        if t < 0.0 {
            return;
        }
        let shine = SHINES[kind as usize];
        let whole = Rect::from_min_size(pos2(lay.reels.left() + c as f32 * lay.cell.x, lay.reels.top()), vec2(lay.cell.x, lay.reels.height())).shrink2(vec2(4.0, 3.0) * lay.k);
        let u = back(over(t, 0.0, 0.34)).max(0.0);
        let r = Rect::from_center_size(whole.center(), vec2(whole.width(), whole.height() * u.min(1.0)));
        let q = p.with_clip_rect(r.intersect(p.clip_rect()));
        let (hi, lo) = (mix(shine, Color32::from_rgb(70, 40, 20), 0.55), mix(shine, Color32::from_rgb(16, 8, 14), 0.86));
        pic4(&q, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), whole, [hi, hi, lo, lo]);
        pic(&q, fx.id(), uv(bit::RAYS), whole.center(), Vec2::splat(whole.height() * 1.3), now as f32 * 0.3 + c as f32, light(shine, 0.34));
        let side = lay.side();
        for row in 0..ROWS {
            let at = lay.at(c * ROWS + row);
            let pop = 1.0 + 0.18 * (1.0 - back(over(t, 0.10 + 0.05 * row as f32, 0.45 + 0.05 * row as f32))) + 0.03 * (now as f32 * 7.0 + row as f32).sin();
            pic(&q, fx.id(), uv(bit::SOFT), at, Vec2::splat(side * 1.5), 0.0, light(shine, 0.45));
            pic(&q, syms.id(), sixteenth(kind as usize), at, Vec2::splat(side * 0.94 * pop), 0.0, Color32::WHITE);
            let b = 1.0 - over(t, 0.05, 0.40);
            if b > 0.0 {
                flares(&q, syms.id(), white.id(), sixteenth(kind as usize), at, Vec2::splat(side * 0.94 * pop), 0.0, b);
            }
        }
        p.rect_stroke(r, CornerRadius::same((8.0 * lay.k) as u8), Stroke::new((6.0 * lay.k).max(1.5), mix(GOLD, Color32::WHITE, 0.4 * (1.0 - over(t, 0.0, 0.5)))), StrokeKind::Inside);
    }

    /// Where one of her claws goes in, and where it comes out.
    fn claw(lay: &Lay, j: usize) -> (Pos2, Pos2) {
        let (r, x) = (lay.reels, j as f32);
        (pos2(r.left() + r.width() * (0.97 - 0.05 * x), r.top() + r.height() * (0.02 + 0.19 * x)), pos2(r.left() + r.width() * (0.13 - 0.03 * x), r.top() + r.height() * (0.40 + 0.18 * x)))
    }

    /// What they leave: four furrows, one after another, with the tomb's own fire in them, and it goes out. (They were four white lights over one another, and made one white hole of the reels.)
    fn scratches(&self, k: &Kit, p: &Painter, lay: &Lay) {
        let (Some(since), Some(fx)) = (self.clawed, k.art.here("fx", How::AsItIs)) else { return };
        let t = (k.clock - since) as f32;
        if !(0.0..0.95).contains(&t) {
            return;
        }
        const N: usize = 20;
        let (band, side) = (uv(bit::BAND), lay.side());
        let (mut glow, mut dark, mut fire) = (Mesh::with_texture(fx.id()), Mesh::with_texture(fx.id()), Mesh::with_texture(fx.id()));
        let (there, hot) = (1.0 - smooth(t, 0.45, 0.95), 1.0 - smooth(t, 0.12, 0.70));
        for j in 0..CLAWS {
            let (from, to) = Self::claw(lay, j);
            let bend = (to - from).normalized().rot90() * -0.34 * side;
            let far = out(over(t, 0.02 * j as f32, 0.02 * j as f32 + 0.15));
            let way = |wide: f32, c: Color32| {
                (0..=N).map(|i| {
                    let u = i as f32 / N as f32;
                    // (Thin where they go in, and to a point where they are.)
                    let w = (1.0 - (2.0 * u - 0.9).abs().min(1.0).powi(2)).max(0.0) * [0.085, 0.115, 0.115, 0.085][j];
                    let f = u * far;
                    (from + (to - from) * f + bend * (std::f32::consts::PI * f).sin(), side * w * wide, c)
                })
                .collect::<Vec<_>>()
            };
            ribbon(&mut glow, band, &way(3.4, light(EMBER, 0.55 * hot)));
            ribbon(&mut dark, band, &way(1.7, ink(Color32::from_rgb(26, 10, 6), 0.96 * there)));
            ribbon(&mut dark, band, &way(1.2, ink(Color32::from_rgb(12, 4, 3), 0.96 * there)));
            ribbon(&mut fire, band, &way(0.55, light(mix(GOLD, EMBER, over(t, 0.05, 0.45)), 0.95 * hot)));
        }
        for m in [glow, dark, fire] {
            p.add(Shape::mesh(m));
        }
    }

    /// Her paws, coming down.
    fn stone(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some((_, reels, since)) = &self.paws else { return };
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        for (n, c) in reels.iter().enumerate() {
            let t = (k.clock - since) as f32 - PAWS.1 * n as f32;
            // (Down in a sixth of a second, there for a moment, and up again.)
            if !(-0.30..0.62).contains(&t) {
                continue;
            }
            let x = lay.reels.left() + (*c as f32 + 0.5) * lay.cell.x;
            let high = lay.reels.height() * 1.55;
            let foot = lay.reels.bottom() - lay.reels.height() * 0.06;
            let up = if t < 0.0 { over(-t, 0.0, 0.17).powi(2) } else { smooth(t, 0.20, 0.62) } * lay.reels.height() * 1.6;
            let squash = if t > 0.0 { 1.0 - 0.10 * (1.0 - over(t, 0.0, 0.16)) } else { 1.0 };
            pic(p, fx.id(), uv(bit::SOFT), pos2(x, foot), vec2(lay.cell.x * 1.8, lay.cell.y * 0.7), 0.0, ink(Color32::BLACK, 0.75 * (1.0 - up / (lay.reels.height() * 1.6))));
            // (The sheet's leans over: here it comes straight down.)
            pic(p, syms.id(), sixteenth(STONE), pos2(x + lay.cell.x * 0.02, foot - high * 0.33 * squash - up), vec2(high * 0.94, high * squash), -0.42 + 0.02 * (now as f32 * 9.0).sin(), Color32::WHITE);
        }
    }

    /// Her nine lives, on the lintel; those that are gone; and those that have just gone, on their way up.
    fn cats(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(white)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        let t = (k.clock - self.came.1) as f32;
        for i in 0..LIVES as usize {
            let (at, high) = Self::seat(lay, i);
            let foot = at + vec2(0.0, high * 0.46);
            // (They go from the right: the first is the last to.)
            let there = (i as u32) < self.left;
            let in_ = if (i as u32) < self.came.0 { back(over(t, 0.06 * i as f32, 0.06 * i as f32 + 0.30)).max(0.0) } else { 1.0 };
            pic(p, fx.id(), uv(bit::SOFT), foot, vec2(high * 0.85, high * 0.20), 0.0, ink(Color32::BLACK, 0.55));
            pic(p, syms.id(), sixteenth(BLACK as usize), at, Vec2::splat(high), 0.0, Color32::from_rgba_unmultiplied(44, 34, 40, 205));
            if there && in_ > 0.0 {
                // (The last of them's not at all at ease.)
                let last = self.left == 1;
                let shake = if last { 2.4 * lay.k * (now as f32 * 34.0).sin() } else { 0.0 };
                let breath = 1.0 + 0.012 * (now as f32 * 2.0 + i as f32 * 0.8).sin();
                let hop = (std::f32::consts::PI * in_.min(1.0)).sin() * high * 0.30 * if in_ < 1.0 { 1.0 } else { 0.0 };
                pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(high * 1.35), 0.0, light(if last { EMBER } else { GOLD }, if last { 0.55 + 0.25 * (now as f32 * 9.0).sin() } else { 0.26 }));
                pic(p, syms.id(), sixteenth(CAT as usize), at + vec2(shake, -hop), vec2(high, high * breath) * in_.min(1.15), 0.0, Color32::WHITE);
            }
        }
        for (i, since) in &self.ghosts {
            let t = (k.clock - since) as f32;
            let u = over(t, 0.0, 1.0);
            if u >= 1.0 {
                continue;
            }
            let (at, high) = Self::seat(lay, *i);
            let q = at - vec2(-8.0 * lay.k * (t * 7.0).sin(), out(u) * high * 0.95);
            let a = 0.85 * (1.0 - u * u);
            pic(p, fx.id(), uv(bit::SOFT), q, Vec2::splat(high * 1.5), 0.0, light(Color32::from_rgb(200, 220, 255), 0.45 * a));
            // (A ghost of her: her own face and stripes, in moonlight.)
            let (size, turn) = (vec2(high * (1.0 - 0.25 * u), high * (1.0 + 0.10 * u)), 0.10 * (t * 7.0).sin());
            pic(p, white.id(), sixteenth(CAT as usize), q, size, turn, ink(Color32::from_rgb(120, 146, 206), 0.62 * a));
            pic(p, syms.id(), sixteenth(CAT as usize), q, size, turn, light(Color32::from_rgb(176, 206, 255), a));
            pic(p, fx.id(), uv(bit::HOOP), q - vec2(0.0, high * 0.60), vec2(high * 0.52, high * 0.17), 0.0, light(GOLD, a));
        }
        if self.left > LIVES {
            let (at, high) = Self::seat(lay, 8);
            k.number(p, &format!("+{}", self.left - LIVES), at + vec2(high * 0.62, high * 0.10), high * 0.42, 1.0);
        }
    }

    /// The book opens, and one of them it is.
    fn book(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let side = lay.side();
        // What's chosen already, on the lintel.
        for (n, kind) in self.chosen.iter().enumerate() {
            if self.choosing.is_some_and(|(x, since)| x == *kind && k.clock - since < 1.95) {
                continue;
            }
            let (at, big) = Self::hangs(lay, n);
            let shine = SHINES[*kind as usize];
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 2.0), 0.0, light(shine, 0.55 + 0.12 * (now as f32 * 3.0 + n as f32).sin()));
            p.circle_filled(at, big * 0.52, ink(NIGHT, 0.90));
            p.circle_stroke(at, big * 0.52, Stroke::new((5.0 * lay.k).max(1.2), GOLD));
            pic(p, syms.id(), sixteenth(*kind as usize), at, Vec2::splat(big * 0.88), 0.0, Color32::WHITE);
        }
        let Some((kind, since)) = self.choosing else { return };
        let t = (k.clock - since) as f32;
        let here = back(over(t, 0.0, 0.30)).max(0.0) * (1.0 - smooth(t, 1.55, 1.95) * 0.9);
        let mid = lay.reels.center();
        let to = Self::hangs(lay, self.chosen.iter().position(|x| *x == kind).unwrap_or(0));
        let u = smooth(t, 1.50, 1.95);
        p.rect_filled(lay.reels.expand2(vec2(12.0, 8.0) * lay.k), 0.0, ink(NIGHT, 0.62 * over(t, 0.0, 0.2) * (1.0 - u)));
        let shine = SHINES[kind as usize];
        pic(p, fx.id(), uv(bit::RAYS), mid, Vec2::splat(side * 5.4 * here), now as f32 * 0.5, light(if t > 0.95 { shine } else { GOLD }, 0.55 * (1.0 - u)));
        pic(p, syms.id(), sixteenth(BOOK as usize), mid + vec2(0.0, side * 0.42), Vec2::splat(side * 1.9 * here), 0.0, ink(Color32::WHITE, 1.0 - u));
        // (They go by, slower and slower.)
        let settled = t >= 0.95;
        let shown = if settled { kind } else { (hash((14.0 * (1.0 - (1.0 - over(t, 0.0, 0.95)).powf(1.9))) as u64, since.to_bits() % 7_919) * KINDS as f32) as u8 % KINDS as u8 };
        let at = mid - vec2(0.0, side * 0.42) + (to.0 - (mid - vec2(0.0, side * 0.42))) * u;
        let big = side * 1.55 * back(over(t, 0.10, 0.36)).max(0.0) * if settled { 1.0 + 0.40 * (1.0 - back(over(t, 0.95, 1.25))) } else { 0.86 } * (1.0 - u) + to.1 * 0.88 * u;
        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 1.8), 0.0, light(if settled { shine } else { GOLD }, 0.8));
        pic(p, syms.id(), sixteenth(shown as usize), at, Vec2::splat(big), 0.0, Color32::WHITE);
    }

    /// How many she has, in words, where there's no room for him to say so. (And in the tomb which spin it is.)
    fn himself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let foot = pos2(r.center().x, r.bottom() - r.height() * 0.034);
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.05), r.size() * vec2(1.3, 1.0), 0.0, light(mix(EMBER, LAPIS, self.inside), 0.24 + 0.03 * (now as f32 * 1.3).sin()));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.75, r.width() * 0.14), 0.0, ink(Color32::BLACK, 0.8));
        if k.actor.draws(p, r, now, Color32::WHITE) {
            return;
        }
        let Some(t) = k.art.here("him", How::AsItIs) else { return };
        let h = r.height() * 0.80;
        pic(p, t.id(), WHOLE, pos2(r.center().x, foot.y - h / 2.0), vec2(h * 900.0 / 1_696.0, h * (1.0 + 0.006 * (now as f32 * 1.8).sin())), 0.0, Color32::WHITE);
    }

    /// Those reels are full of it from now on: what lay there is no more.
    fn fill(&mut self, k: &Kit, c: usize, kind: u8) {
        for r in 0..ROWS {
            self.reels.cells[c * ROWS + r] = Cell::of(kind);
        }
        self.fills.retain(|f| f.0 != c);
        self.fills.push((c, kind, k.clock));
    }
}

impl Lives {
    /// She has the lives that were kept for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = k.kept;
        self.left = LIVES - (k.kept as u32).min(LIVES - 1);
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        (LIVES - self.left) as u64
    }
}

impl Scene for Lives {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/lives/numbers.json"),
        titles: include_str!("../assets/lives/titles.json"),
        plate: Some(SLAB),
        letters: Some(("letters", include_str!("../assets/lives/letters.json"))),
        signs: include_str!("../assets/lives/signs.json"),
        signed: &["MEOW!", "LAST LIFE", "THE TOMB IS OPEN", "9 MORE LIVES", "CHOSEN!"],
        gold: GOLD,
        night: NIGHT,
        lights: [TURQUOISE, GOLD, LAPIS, Color32::from_rgb(255, 240, 210), Color32::from_rgb(255, 180, 80)],
        sign: 2,
        asks: "What do you bring her? Each is worth the same.",
        home: "She lets you off with a purr",
    };
    const CAST: Cast = Cast { film: "him", pieces: include_str!("../assets/lives/him.json"), moods: &[Mood { stands: "stands", into: &[None], sways: 0.0 }], acts: &[Act(&["strikes"]), Act(&["dances"])], joy: Some(DANCES) };

    fn new() -> Lives {
        // (Something to look at before the first spin.)
        const FIRST: [u8; CELLS] = [5, 1, 8, 7, 3, 6, 0, 9, 4, 8, 2, 5, 6, 3, 7];
        Lives {
            reels: Reels::new(COLS, ROWS, strip, |i| (FIRST[i], 0)),
            left: LIVES,
            came: (0, -10.0),
            kept: 0,
            ghosts: Vec::new(),
            chosen: Vec::new(),
            choosing: None,
            paws: None,
            clawed: None,
            fills: Vec::new(),
            lines: Vec::new(),
            tomb: false,
            spin: 0,
            inside: 0.0,
            scene: 0.0,
            begins: 1,
        }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Lives(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        let lay = Lay::of(area, &PLACE).past_the_meter();
        if self.tomb && self.spin > 0 { lay.clear_of(counter(&lay)) } else { lay }
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 1.15 * dots * 4.0) as u32).clamp(256, 2_048);
        let soon = k.asking() || self.scene > 0.0;
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.2 * dots) as u32;
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.45 * dots) as u32).min(1_300)),
            a.pic(ctx, "back", How::AsItIs, sky),
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.5 * dots) as u32).min(900)),
        ];
        // (The innermost chamber. It comes up slowly, over what's sharp already: it needn't be as big, and it's there by the time it's seen.)
        if soon {
            a.pic(ctx, "back2", How::AsItIs, sky.min(2_560));
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        self.lines.clear();
        self.fills.clear();
        self.chosen.clear();
        self.ghosts.clear();
        (self.choosing, self.paws, self.clawed) = (None, None, None);
        if std::mem::take(&mut self.tomb) {
            house.music(Some("temple"));
        }
        self.remembers(k);
        if spun {
            self.reels.spins(k.clock, 0);
            house.sound(Sound { name: "spin", loud: 0.7, pan: 0.0, cents: 0 });
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        self.reels.back(k.clock);
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        if self.tomb {
            self.leaves(k, false, house);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        match beat {
            Beat::Stops { grid } => {
                k.fresh();
                self.lines.clear();
                self.fills.clear();
                // (Two books already: what's left to come takes its time.)
                let books = |c: usize| grid[..c * ROWS].iter().filter(|s| **s == BOOK).count();
                let first = (0..COLS).find(|c| books(*c) >= 2).unwrap_or(COLS);
                self.reels.stops(grid, None, since, |c| 0.14 + c as f64 * 0.18 + c.saturating_sub(first.saturating_sub(1)) as f64 * 0.75)
            }
            Beat::Wins { wins } => {
                k.chain += 1;
                let most = wins.iter().map(|w| w.reels).max().unwrap_or(3) as usize;
                house.sound(Sound { name: "win", loud: 0.85, pan: 0.0, cents: climb((most - 3) * 2 + (wins.len() - 1).min(4)) });
                0.90 + 0.04 * (most - 1) as f32 + 0.11 * (wins.len() - 1) as f32
            }
            Beat::Spreads { .. } => {
                house.sound(Sound { name: "spreads", loud: 1.0, pan: 0.0, cents: 0 });
                self.lines.clear();
                f32::INFINITY
            }
            Beat::Loses { left } => {
                let was = self.left;
                self.left = *left;
                if (*left as usize) < LIVES as usize {
                    self.ghosts.push((*left as usize, since));
                    let (at, high) = Self::seat(lay, *left as usize);
                    for j in 0..6u64 {
                        k.fx.add(Bit { at, vel: vec2(hash(j, 3) - 0.5, -0.4 - 0.5 * hash(j, 4)) * high * 1.4, drag: 1.2, size: (high * 0.35, high * 0.8), turn: j as f32, spin: 0.6, born: now, life: 0.75, cell: bit::SMOKE + (j % 3) as u8, c: Color32::from_rgb(200, 205, 225), a: 0.30, light: false, layer: Layer::Over, ..Default::default() });
                    }
                }
                house.sound(Sound { name: "loses", loud: 0.7, pan: 0.0, cents: -((LIVES.saturating_sub(*left)) as i32) * 60 });
                if *left == 1 && was == 2 {
                    k.say("LAST LIFE", lay.reels.center(), 0.9, EMBER);
                    house.sound(Sound { name: "last", loud: 0.75, pan: 0.0, cents: 0 });
                    0.60
                } else if *left == 0 {
                    0.35
                } else {
                    0.22
                }
            }
            Beat::Wakes { .. } => {
                house.sound(Sound { name: "growl", loud: 1.0, pan: 0.4, cents: 0 });
                f32::INFINITY
            }
            Beat::Over { won } => {
                self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                self.lines.clear();
                (self.paws, self.clawed) = (None, None);
                // (She has all nine again.)
                if !self.tomb && self.left == 0 {
                    (self.left, self.came) = (LIVES, (LIVES, since));
                    house.sound(Sound { name: "lives", loud: 0.8, pan: 0.0, cents: 0 });
                }
                if *won >= GLAD {
                    k.glad(DANCES, 0.6, now);
                }
                if *won == 0 {
                    0.06
                } else {
                    k.banks(*won, 0.25);
                    0.30
                }
            }
            Beat::Books { at, pays } => {
                if *pays > 0 {
                    k.say(&commas(k.chips(*pays)), lay.reels.center(), 1.0, GOLD);
                    k.banks(*pays, 0.5);
                }
                k.glad(DANCES, 0.9, now);
                0.55 + at.count_ones() as f32 * 0.24
            }
            Beat::Tomb { chosen } => {
                self.begins = *chosen;
                house.sound(Sound { name: "tomb", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::In { lives, .. } => {
                k.cards_down();
                (self.tomb, self.spin, self.left, self.came) = (true, 0, *lives, (*lives, since + 0.5));
                self.ghosts.clear();
                self.fills.clear();
                k.fx.flash(now, GOLD, 0.5, 0.7);
                house.sound(Sound { name: "in", loud: 1.0, pan: 0.0, cents: 0 });
                house.music(Some("tomb"));
                1.6
            }
            Beat::Chosen { kind } => {
                if !self.chosen.contains(kind) {
                    self.chosen.push(*kind);
                }
                self.choosing = Some((*kind, since));
                house.sound(Sound { name: "chosen", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::Spin { n, left } => {
                k.fresh();
                k.counts_from(k.paid);
                (self.spin, self.left) = (*n, *left);
                self.lines.clear();
                self.fills.clear();
                self.reels.spins(since, 0);
                house.sound(Sound { name: "spin", loud: 0.55, pan: 0.0, cents: 0 });
                if *left == 1 && !next.is_empty() { 0.40 } else { 0.22 }
            }
            Beat::More { lives } => {
                k.say(&format!("{lives} MORE LIVES"), lay.reels.center(), 1.1, GOLD);
                k.glad(DANCES, 0.5, now);
                self.left += lives;
                self.came = (self.left.min(LIVES), since);
                house.sound(Sound { name: "more", loud: 1.0, pan: 0.0, cents: 0 });
                1.1
            }
            Beat::Most => {
                k.most(RULES.most);
                0.4
            }
        }
    }

    fn does(&self, _k: &Kit, beat: &Beat) -> Option<Cue> {
        matches!(beat, Beat::Wakes { .. }).then_some(Cue { act: 0, after: STRIKES, waited: MOMENT })
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Stops { .. } => 1.0,
            Beat::Wins { .. } => 0.95,
            Beat::Spreads { .. } => 1.6,
            Beat::Loses { .. } | Beat::Spin { .. } => 0.22,
            Beat::Wakes { .. } => 3.7,
            Beat::Books { .. } => 1.0,
            Beat::Tomb { .. } => f32::INFINITY,
            Beat::In { .. } => 1.6,
            Beat::Chosen { .. } => 2.0,
            Beat::More { .. } => 1.1,
            _ => 0.06,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Wins { wins } => {
                while (d.step as usize) < wins.len() && t >= 0.11 * d.step as f32 {
                    let w = &wins[d.step as usize];
                    let c = Self::LOOK.lights[d.step as usize % 5];
                    self.lines.push((w.line as usize, w.reels as usize, k.clock, c));
                    for x in 0..w.reels as usize {
                        let i = x * ROWS + LINES[w.line as usize][x] as usize;
                        if self.reels.cells[i].lit.is_none() {
                            // (As the light comes by.)
                            let then = x as f64 * LEAP;
                            self.reels.cells[i].lit = Some(k.clock + then);
                            k.fx.sparks(now + then / k.pace() as f64, lay.at(i), 5, side * 3.2, side * 0.13, c, 0.6, Layer::Board);
                        }
                    }
                    k.won += w.pays as u64;
                    k.counts(k.paid + k.won, 0.3);
                    if wins.len() <= 3 {
                        let over: Vec<Pos2> = (0..w.reels as usize).map(|x| lay.at(x * ROWS + LINES[w.line as usize][x] as usize)).collect();
                        k.tells(w.pays as u64, &over, over[(over.len() - 1) / 2], 0.42, 0.0, lay);
                        k.later((w.reels - 1) as f64 * LEAP);
                    }
                    if d.step > 0 {
                        house.sound(Sound { name: "line", loud: 0.5, pan: 0.0, cents: climb(d.step as usize) });
                    }
                    d.step += 1;
                }
                if d.step as usize == wins.len() && wins.len() > 3 {
                    d.step += 1;
                    k.say(&commas(k.chips(k.won)), lay.reels.center(), 0.8, GOLD);
                }
                if t >= d.long {
                    self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                }
                t >= d.long
            }
            Beat::Spreads { kind, reels, pays } => {
                let all: Vec<usize> = (0..COLS).filter(|c| reels & 1 << c != 0).collect();
                while (d.step as usize) < all.len() && t >= 0.10 + 0.14 * d.step as f32 {
                    let c = all[d.step as usize];
                    self.fill(k, c, *kind);
                    let mid = lay.at(c * ROWS + 1);
                    k.fx.shake(now, 3.0, 0.2);
                    k.fx.sparks(now, mid, 18, side * 6.0, side * 0.16, SHINES[*kind as usize], 0.7, Layer::Board);
                    house.sound(Sound { name: "slab", loud: 0.9, pan: c as f32 * 0.2 - 0.4, cents: climb(d.step as usize) });
                    d.step += 1;
                }
                let done = 0.10 + 0.14 * all.len() as f32 + 0.22;
                if d.step as usize == all.len() && t >= done {
                    d.step += 1;
                    self.pays_all(k, *pays, all.len(), now, lay, house);
                }
                t >= done + 1.05
            }
            Beat::Wakes { kind, reels, pays } => {
                let all: Vec<usize> = (0..COLS).filter(|c| reels & 1 << c != 0).collect();
                if d.step == 0 {
                    if k.waits(now) || t < STRIKES {
                        return false;
                    }
                    // Now.
                    (d.step, d.since) = (1, k.clock);
                    self.paws = Some((*kind, all, k.clock + PAWS.0 as f64));
                    k.say("MEOW!", lay.reels.center() - vec2(0.0, side * 0.2), 1.1, GOLD);
                    k.fx.shake(now, 9.0, 0.4);
                    house.sound(Sound { name: "meow", loud: 1.0, pan: 0.3, cents: 0 });
                    // (Four claws across the reels, and what flies where they've been.)
                    self.clawed = Some(k.clock);
                    for j in 0..CLAWS {
                        let (from, to) = Self::claw(lay, j);
                        for f in [0.25, 0.5, 0.75, 1.0] {
                            let at = from + (to - from) * f;
                            for n in 0..3u64 {
                                let i = 40 * j as u64 + (f * 8.0) as u64 * 3 + n;
                                let vel = (to - from).normalized() * side * (1.5 + 3.5 * hash(i, 31)) + vec2(hash(i, 32) - 0.5, hash(i, 33) - 0.7) * side * 3.0;
                                k.fx.add(Bit { at, vel, fall: side * 9.0, drag: 0.8, size: (side * 0.16, 0.0), turn: vel.angle(), born: now + (0.02 * j as f32 + 0.13 * f) as f64, life: 0.45 + 0.35 * hash(i, 34), c: GOLD, long: 2.2, layer: Layer::Over, ..Default::default() });
                            }
                        }
                    }
                    return false;
                }
                let n = d.step as usize - 1;
                if n < all.len() && t >= PAWS.0 + PAWS.1 * n as f32 {
                    let c = all[n];
                    self.fill(k, c, *kind);
                    let foot = pos2(lay.at(c * ROWS).x, lay.reels.bottom() - side * 0.2);
                    k.fx.shake(now, 11.0, 0.30);
                    k.fx.add(Bit { at: foot, size: (side * 0.6, side * 3.0), born: now, life: 0.40, cell: bit::RING, c: SAND, layer: Layer::Board, ..Default::default() });
                    for j in 0..9u64 {
                        let v = vec2(hash(j, 21) - 0.5, -0.15 - 0.35 * hash(j, 22)) * side * 5.0;
                        k.fx.add(Bit { at: foot, vel: v, drag: 2.0, size: (side * 0.5, side * 1.2), turn: j as f32, spin: 0.7, born: now, life: 0.8, cell: bit::SMOKE + (j % 3) as u8, c: SAND, a: 0.42, light: false, layer: Layer::Board, ..Default::default() });
                        k.fx.add(Bit { at: foot, vel: v * 1.7, fall: side * 14.0, size: (side * 0.14, side * 0.06), turn: j as f32, spin: 7.0, born: now, life: 0.7, cell: bit::SPLINTER, c: Color32::from_rgb(190, 160, 120), light: false, layer: Layer::Board, ..Default::default() });
                    }
                    house.sound(Sound { name: "paw", loud: 1.0, pan: c as f32 * 0.2 - 0.4, cents: 0 });
                    d.step += 1;
                    return false;
                }
                let done = PAWS.0 + PAWS.1 * all.len() as f32 + 0.42;
                if n == all.len() && t >= done {
                    d.step += 1;
                    self.pays_all(k, *pays, all.len(), now, lay, house);
                }
                t >= done + 1.10
            }
            Beat::Chosen { kind } => {
                if d.step == 0 && t >= 0.95 {
                    d.step = 1;
                    k.say("CHOSEN!", lay.reels.center() + vec2(0.0, lay.reels.height() * 0.36), 0.75, GOLD);
                    k.fx.sparks(now, lay.reels.center() - vec2(0.0, side * 0.42), 40, side * 8.0, side * 0.18, SHINES[*kind as usize], 0.8, Layer::Over);
                    k.fx.shake(now, 5.0, 0.3);
                    house.sound(Sound { name: "set", loud: 1.0, pan: 0.0, cents: 0 });
                }
                if t >= 2.0 {
                    self.choosing = None;
                }
                t >= 2.0
            }
            Beat::Books { at, .. } => {
                let n = (t / 0.24) as u32;
                while d.step <= n && d.step < at.count_ones() {
                    if let Some(i) = each(*at).nth(d.step as usize) {
                        self.reels.cells[i].lit = Some(k.clock);
                        self.fills.retain(|f| f.0 != i / ROWS);
                        k.fx.add(Bit { at: lay.at(i), size: (side * 0.6, side * 2.4), born: now, life: 0.5, cell: bit::RING, c: GOLD, layer: Layer::Board, ..Default::default() });
                        k.fx.sparks(now, lay.at(i), 20, side * 5.0, side * 0.16, GOLD, 0.7, Layer::Board);
                        house.sound(Sound { name: "book", loud: 1.0, pan: 0.0, cents: climb(d.step as usize) });
                    }
                    d.step += 1;
                }
                if t >= d.long {
                    self.reels.cells.iter_mut().for_each(|c| c.lit = None);
                }
                t >= d.long
            }
            Beat::Tomb { .. } => {
                if d.step == 0 && t >= 0.35 {
                    d.step = 1;
                    k.asks();
                }
                k.answered() && more
            }
            _ => t >= d.long,
        }
    }

    fn steps(&mut self, k: &mut Kit, dt: f32, now: f64, lay: &Lay, house: &mut dyn House) {
        let want = if self.tomb { 1.0 } else { 0.0 };
        self.inside += (want - self.inside) * (1.0 - (-1.8 * dt).exp());
        self.scene = comes(self.scene, want, dt * k.pace());
        // (Another bet has a cat of its own: she's there as soon as that's looked at.)
        if k.still && self.kept != k.kept && !self.tomb {
            self.remembers(k);
        }
        let clock = k.clock;
        self.ghosts.retain(|g| clock - g.1 < 1.1);
        let side = lay.side();
        for c in self.reels.lands(k.clock) {
            let pan = c as f32 / 4.0 * 0.8 - 0.4;
            house.sound(Sound { name: "land", loud: 0.7, pan, cents: c as i32 * 45 });
            for r in 0..ROWS {
                let i = c * ROWS + r;
                let sym = self.reels.cells[i].sym;
                if sym == BOOK {
                    let n = self.reels.cells.iter().enumerate().filter(|(i, c)| c.sym == BOOK && self.reels.stands(i / ROWS)).count();
                    house.sound(Sound { name: "book", loud: 0.9, pan, cents: climb(n.saturating_sub(1)) });
                    k.fx.add(Bit { at: lay.at(i), size: (side * 0.5, side * 1.9), born: now, life: 0.45, cell: bit::RING, c: GOLD, a: 0.9, layer: Layer::Board, ..Default::default() });
                } else if self.chosen.contains(&sym) {
                    k.fx.sparks(now, lay.at(i), 8, side * 3.4, side * 0.14, SHINES[sym as usize], 0.6, Layer::Board);
                    house.sound(Sound { name: "line", loud: 0.45, pan, cents: climb(c) });
                }
            }
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, _house: &mut dyn House) {
        self.backdrop(k, p, lay, hall, now);
        self.window(k, p, lay, now);
        if let Some(f) = k.art.here("frame", How::AsItIs) {
            pic(p, f.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, Color32::WHITE);
        }
        if let Some(fx) = k.art.here("fx", How::AsItIs) {
            // The sun over the reels catches the light.
            let at = lay.frame.min + vec2(1_140.0, 312.0) * lay.k;
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(430.0 * lay.k), 0.0, light(mix(GOLD, TURQUOISE, self.inside), 0.36 + 0.08 * (now as f32 * 1.6).sin()));
            pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(520.0 * lay.k), now as f32 * 0.2, light(GOLD, 0.16 + 0.24 * self.inside));
        }
        self.cats(k, p, lay, now);
        // Its name, over his head.
        k.logo(p, lay, vec2(1_300.0, 1_040.0), lay.frame.right() - 150.0 * lay.k, PLACE.top / PLACE.him.y, now);
        self.himself(k, p, lay, now);
        self.book(k, p, lay, now);
        // How many she has, in words.
        let words = match (self.left, self.tomb) {
            (0, false) => "She's awake!".to_string(),
            (0, true) => "All lives spent".to_string(),
            (1, _) => "Her last life".to_string(),
            (n, _) => format!("{n} lives left"),
        };
        k.plate(p, lay.meter, &words);
        if self.tomb && self.spin > 0 {
            k.plate(p, counter(lay), &format!("Spin {}", self.spin));
        }
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        let (Some(syms), Some(fx)) = (k.art.here("symbols", How::AsItIs), k.art.here("fx", How::AsItIs)) else { return };
        let mid = pos2(r.center().x, r.top() + r.height() * 0.27);
        pic(p, fx.id(), uv(bit::SOFT), mid, vec2(r.width() * 1.3, r.height() * 0.55), 0.0, light([Color32::from_rgb(255, 244, 220), GOLD, EMBER][way], (0.24 + 0.12 * hot) * a));
        pic(p, syms.id(), sixteenth(WAYS[way].2), mid, Vec2::splat(r.width() * (0.74 + 0.05 * hot)), 0.03 * (now as f32 * 1.6 + way as f32).sin(), ink(Color32::WHITE, a));
        // What there is to be chosen.
        let all: Vec<usize> = (0..KINDS).filter(|i| RULES.chosen[way][*i] > 0).collect();
        let big = (r.width() * 0.88 / all.len() as f32).min(r.width() * 0.17);
        for (n, i) in all.iter().enumerate() {
            let x = r.center().x + (n as f32 - (all.len() as f32 - 1.0) / 2.0) * big;
            pic(p, syms.id(), sixteenth(*i), pos2(x, r.top() + r.height() * 0.555), Vec2::splat(big * 1.04), 0.0, ink(Color32::WHITE, a));
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(238, 224, 204));
        k.way(p, r, z, WAYS[way].0, &format!("{} lives", RULES.lives[usize::from(self.begins >= 3)][way]), WAYS[way].1, "Every win keeps them all", soft, a, house);
        if self.begins > 1 {
            k.too(p, r, z, "Three things are chosen", a);
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("him", How::AsItIs) {
            let size = fits(vec2(900.0, 1_696.0), r.size());
            pic(p, t.id(), WHOLE, r.center(), size, 0.02 * (now * 1.3).sin(), ink(Color32::WHITE, a));
        }
    }

    fn seated(&self) -> bool {
        self.tomb
    }

    fn music(&self) -> &'static str {
        if self.tomb { "tomb" } else { "temple" }
    }

    fn badge(&self, way: u8) -> usize {
        // (The book, the milk, and her paw in gold.)
        match way {
            1 => BOOK as usize,
            2 => MILK,
            3 => PAW,
            _ => CAT as usize,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "A quiet spin costs her a life. After nine, she's had enough.",
            "Her lives keep till tomorrow. So does her temper.",
            "Three books open the tomb.",
            "In the tomb you spin for as long as she has lives.",
            "What's chosen fills its reels, and pays on every line.",
            "He rules the Nile. She rules him.",
            "She was worshipped once. She remembers.",
        ]
    }
}

impl Lives {
    /// Full reels pay on every line there is: all of them at once.
    fn pays_all(&mut self, k: &mut Kit, pays: u64, reels: usize, now: f64, lay: &Lay, house: &mut dyn House) {
        k.won += pays;
        k.counts(k.paid + k.won, 0.5);
        k.chain += 1;
        k.say(&commas(k.chips(pays)), lay.reels.center(), 1.0 + 0.08 * reels as f32, GOLD);
        k.fx.shake(now, 7.0, 0.35);
        k.fx.sparks(now, lay.reels.center(), 40, lay.side() * 9.0, lay.side() * 0.18, GOLD, 0.8, Layer::Over);
        if pays >= 1_000 {
            k.fx.flash(now, GOLD, 0.16, 0.3);
            house.sound(Sound { name: "slam", loud: 0.8, pan: 0.0, cents: 0 });
        }
        house.sound(Sound { name: "win", loud: 1.0, pan: 0.0, cents: climb(2 + (reels - 3) * 2) });
    }
}
