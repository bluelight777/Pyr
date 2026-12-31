//! Candy Quake, as it's seen: a mine dug into a chocolate cake, with the ground under the sweets getting hotter, a jar beside it that fills, and a marshmallow with a pickaxe.
//!
//! What it has in common with the other machines is in `kit.rs`; what's here is its own: the ground, the jar, and what happens in each of its beats.

use std::collections::VecDeque;

use egui::{Color32, Context, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::candy::{Beat, CELLS, Ground, HOTTEST, MACHINE, Places, QUAKES, RULES, SIDE, beside, times};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{Sky, WHOLE, back, comes, goes, ink, light, mix, out, over, pic, pic4, quad, shines, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, uv};
use crate::kit::{MOMENT, Board, Cell, Cue, Doing, Flies, Flight, GLAD, Kit, Lay, Look, NOTHING, Place, Scene, climb, fits, hash, sixteenth};
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "plate" => kept("candy/plate.webp"),
        "letters" => kept("candy/letters.webp"),
        "symbols" => kept("candy/symbols.webp"),
        "numbers" => kept("candy/numbers.webp"),
        "titles" => kept("candy/titles.webp"),
        "signs" => kept("candy/signs.webp"),
        "frame" => kept("candy/frame.webp"),
        "logo" => kept("candy/logo.webp"),
        "ways" => kept("candy/ways.webp"),
        "jar" => kept("candy/jar.webp"),
        "back" => kept("candy/back.webp"),
        "back2" => kept("candy/back2.webp"),
        "miner" => kept("candy/miner.webp"),
        _ => return None,
    })
}

/// Its film.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("candy/him.mp4"))
}

include!("../assets/candy/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 200, 92);
const PINK: Color32 = Color32::from_rgb(255, 88, 160);
const MINT: Color32 = Color32::from_rgb(96, 236, 206);
const LAVA: Color32 = Color32::from_rgb(255, 128, 52);
const NIGHT: Color32 = Color32::from_rgb(34, 15, 20);

/// The two lights of each sweet: what it breaks into.
const GLOWS: [[Color32; 2]; 8] = [
    [Color32::from_rgb(214, 24, 40), Color32::from_rgb(255, 92, 92)],
    [Color32::from_rgb(236, 52, 122), Color32::from_rgb(255, 128, 180)],
    [Color32::from_rgb(244, 170, 40), Color32::from_rgb(255, 220, 110)],
    [Color32::from_rgb(56, 160, 48), Color32::from_rgb(134, 240, 104)],
    [Color32::from_rgb(140, 58, 176), Color32::from_rgb(214, 140, 255)],
    [Color32::from_rgb(38, 130, 214), Color32::from_rgb(110, 204, 255)],
    [Color32::from_rgb(240, 120, 28), Color32::from_rgb(255, 180, 92)],
    [Color32::from_rgb(214, 40, 44), GOLD],
];

/// The chocolate tiles in the sheet, from whole to all but molten.
const TILE: usize = 8;
/// What he does when he's glad: up with the pick. And how long after a quake's beginning it hits.
const CHEERS: usize = 1;
const STRIKES: f32 = 0.62;

include!("../assets/candy/plate.rs");

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 1901.0, y: 1718.0 },
    window: Rect { min: Pos2 { x: 337.0, y: 233.0 }, max: Pos2 { x: 1565.0, y: 1497.0 } },
    cols: SIDE,
    rows: SIDE,
    sum: Pos2 { x: 951.0, y: 1606.0 },
    meter: Rect { min: Pos2 { x: 6.0, y: 1128.0 }, max: Pos2 { x: 326.0, y: 1509.0 } },
    him: Vec2 { x: 720.0, y: 1000.0 },
    top: 279.0,
    ends: 0.96,
    lap: 40.0,
    tall: 0.70,
    left: false,
};

/// Where it's written how full the jar is: on its foot, and no wider than there's room for beside it.
fn jars(lay: &Lay) -> Rect {
    let (r, foot) = (lay.meter, pos2(lay.meter.center().x, lay.meter.bottom()));
    let wide = (r.width() * 1.08).min((foot.x - lay.area.left() - 3.0) * 2.0);
    Rect::from_center_size(foot + vec2(0.0, r.height() * 0.10), vec2(wide, r.height() * 0.26))
}

/// The three ways down, as they're said.
const WAYS: [(&str, &str); 3] = [("Take the stairs", "Slow and steady."), ("Take the cart", "Hold on to your hat."), ("Jump!", "What could go wrong?")];

pub struct Candy {
    board: Board,
    /// How hot each tile is; how hot it looks, on its way there; and when it last got hotter.
    ground: Ground,
    heat: [f32; CELLS],
    hotter: [f64; CELLS],
    /// Sweets in the jar as it's shown, on their way to how many there are; and when one last fell in.
    jar: f32,
    jar_to: f32,
    jar_at: f64,
    /// (What was kept as that was looked at last.)
    kept: u64,
    /// It's tipping over, since then.
    tips: Option<f64>,
    /// Which spin it is down there, of how many.
    mine: Option<(u32, u32)>,
    /// How far down we are, as it's seen.
    deep: f32,
    /// How far its own scene has come in behind it all, evenly from 0 to 1.
    scene: f32,
    /// How many tiles are hot as it begins, for each way down.
    hot: [u32; 3],
    /// Where the sweets in the jar lie ([`pile`]).
    pile: Vec<(f32, f32)>,
}

fn each(at: Places) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |i| at & (1 << i) != 0)
}

/// The middle of these.
fn middle(lay: &Lay, at: Places) -> Pos2 {
    let n = at.count_ones().max(1) as f32;
    (each(at).map(|i| lay.at(i).to_vec2()).fold(Vec2::ZERO, |a, b| a + b) / n).to_pos2()
}

impl Candy {
    /// A tile gets as hot as that, with what's to be seen of it.
    fn heats(&mut self, k: &mut Kit, i: usize, to: u8, now: f64, lay: &Lay) {
        if to <= self.ground[i] {
            return;
        }
        self.ground[i] = to;
        self.hotter[i] = k.clock;
        if times(to) > 0 {
            let (at, side) = (lay.at(i), lay.side());
            k.fx.add(Bit { at, size: (side * 0.7, side * 1.5), born: now, life: 0.35, cell: bit::RING, c: LAVA, a: 0.8, layer: Layer::Under, ..Default::default() });
            k.fx.sparks(now, at, 5, side * 3.2, side * 0.12, mix(LAVA, GOLD, 0.4), 0.55, Layer::Under);
        }
    }

    /// One that quakes: a ring that goes over those beside it.
    fn quakes(&mut self, k: &mut Kit, i: usize, now: f64, lay: &Lay, house: &mut dyn House, n: usize) {
        let (at, side) = (lay.at(i), lay.side());
        k.fx.add(Bit { at, size: (side * 0.6, side * 3.4), born: now, life: 0.5, cell: bit::RING, c: LAVA, a: 1.0, layer: Layer::Board, ..Default::default() });
        k.fx.add(Bit { at, size: (side * 2.6, side * 1.2), born: now, life: 0.4, cell: bit::SOFT, c: GOLD, a: 0.8, layer: Layer::Under, ..Default::default() });
        k.fx.sparks(now, at, 22, side * 6.0, side * 0.16, mix(LAVA, PINK, 0.3), 0.8, Layer::Board);
        for j in 0..6u64 {
            let a = j as f32 / 6.0 * std::f32::consts::TAU + hash(i as u64, j);
            k.fx.add(Bit { at, vel: vec2(a.cos(), a.sin() - 0.7) * side * 4.0, fall: side * 16.0, size: (side * 0.22, side * 0.12), spin: 7.0, born: now, life: 0.8, cell: bit::SPLINTER, c: Color32::from_rgb(92, 48, 32), light: false, layer: Layer::Board, ..Default::default() });
        }
        k.fx.shake(now, 7.0 + n as f32 * 2.0, 0.40);
        house.sound(Sound { name: "quake", loud: 0.95, pan: (i / SIDE) as f32 / 6.0 * 0.8 - 0.4, cents: climb(n) / 2 });
    }

    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d, t) = (lay.area, smooth(self.scene, 0.0, 1.0), now as f32);
        let (Some(fx), Some(back)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let below = (d > 0.0).then(|| k.art.here("back2", How::AsItIs)).flatten();
        let b = if below.is_some() { d } else { 0.0 };
        // (On down through the mine, nearer and nearer the lava, to the heart of it: that has a picture of its own.)
        let sways = hall + vec2((now * 0.11).sin() as f32 * area.width() * 0.006, (now * 0.083).cos() as f32 * area.height() * 0.005);
        let mine = Sky::new(Rect::from_center_size(area.center() - vec2(0.0, area.height() * 0.13 * d), area.size() * (1.03 + 0.30 * d)).translate(sways));
        let heart = Sky::new(Rect::from_center_size(area.center(), area.size() * (1.03 + 0.06 * d)).translate(sways));
        if b < 1.0 {
            mine.draws(p, back.id(), Color32::WHITE);
        }
        if let Some(x) = below {
            heart.draws(p, x.id(), ink(Color32::WHITE, b));
        }
        let glow = (0.16 + 0.05 * (t * 1.7).sin() + 0.034 * (t * 4.3).sin()) * (1.0 + 0.4 * b);
        pic(p, fx.id(), uv(bit::SOFT), pos2(area.center().x, area.bottom()), vec2(area.width() * 1.5, area.height() * (0.9 + 0.3 * d)), 0.0, light(mix(PINK, LAVA, 0.65), glow));
        // The lanterns flicker.
        for (i, (sky, x, y, a)) in [(mine, 0.203f32, 0.286f32, 1.0 - b), (mine, 0.305, 0.530, 1.0 - b), (mine, 0.805, 0.280, 1.0 - b), (mine, 0.684, 0.557, 1.0 - b), (heart, 0.194, 0.285, b), (heart, 0.305, 0.530, b), (heart, 0.685, 0.560, b)].into_iter().enumerate() {
            let flame = 0.32 + 0.10 * (t * (5.0 + i as f32)).sin() + 0.06 * (t * 13.0 + i as f32 * 2.0).sin();
            pic(p, fx.id(), uv(bit::SOFT), sky.at(x, y), Vec2::splat(area.height() * 0.30), 0.0, light(Color32::from_rgb(255, 190, 96), a * flame));
        }
        if b > 0.0 {
            let (mut m, tall) = (Mesh::with_texture(fx.id()), heart.tall());
            // The crystals down there breathe; the caramel runs, and spits where it meets the lake; and the lake bubbles.
            for (i, (x, y, big, c)) in [(0.225f32, 0.31f32, 0.34f32, MINT), (0.268, 0.37, 0.26, PINK), (0.755, 0.35, 0.34, PINK), (0.732, 0.40, 0.24, MINT), (0.235, 0.71, 0.17, MINT), (0.665, 0.73, 0.17, MINT)].into_iter().enumerate() {
                let a = 0.17 + 0.09 * (t * (0.9 + 0.17 * i as f32) + i as f32 * 1.7).sin();
                quad(&mut m, uv(bit::SOFT), heart.at(x, y), Vec2::splat(tall * big), 0.0, light(c, a * b));
            }
            for (n, (x, from, to)) in [(0.078f32, 0.43f32, 0.77f32), (0.934, 0.47, 0.88)].into_iter().enumerate() {
                for j in 0..5 {
                    let u = (t * 0.15 + j as f32 * 0.2 + n as f32 * 0.37).fract();
                    quad(&mut m, uv(bit::SOFT), heart.at(x, from + (to - from) * u), vec2(tall * 0.05, tall * 0.12), 0.0, light(Color32::from_rgb(255, 216, 128), 0.42 * b * (u * std::f32::consts::PI).sin()));
                }
                quad(&mut m, uv(bit::SOFT), heart.at(x, to + 0.02), vec2(tall * 0.22, tall * 0.12), 0.0, light(LAVA, b * (0.34 + 0.08 * (t * 6.0 + n as f32 * 3.0).sin())));
            }
            for i in 0..9u64 {
                let u = now * (0.20 + 0.14 * hash(i, 61) as f64) + hash(i, 62) as f64;
                let (n, u) = (u as u64, u.fract() as f32);
                let at = heart.at(0.42 + 0.56 * hash(i * 97 + n, 63), 0.88 + 0.10 * hash(i * 89 + n, 64));
                let big = tall * (0.016 + 0.030 * hash(i, 65)) * smooth(u, 0.0, 0.7);
                quad(&mut m, uv(bit::HOOP), at, vec2(big, big * 0.55), 0.0, light(Color32::from_rgb(255, 226, 170), 0.75 * b * (1.0 - smooth(u, 0.6, 1.0))));
            }
            p.add(Shape::mesh(m));
        }
        // Sugar in the air, going up from the heat.
        let mut m = Mesh::with_texture(fx.id());
        let air = k.airs.go("sugar", now, 1.0 + 0.9 * d as f64);
        for i in 0..(36 + (44.0 * d) as u64) {
            let t = (air * (0.022 + 0.04 * hash(i, 1) as f64) + hash(i, 2) as f64).fract() as f32;
            let x = area.left() + area.width() * (hash(i, 3) + 0.03 * ((now * 0.5) as f32 + i as f32).sin());
            let y = area.bottom() - area.height() * t * 1.05;
            let a = (0.5 + 0.5 * ((now * 1.9) as f32 + i as f32 * 2.1).sin()) * (1.0 - t) * 0.9;
            quad(&mut m, uv(bit::SPARK), pos2(x, y), Vec2::splat(area.height() * (0.008 + 0.014 * hash(i, 4))), 0.0, light(if i % 3 == 0 { PINK } else { GOLD }, a));
        }
        p.add(Shape::mesh(m));
    }

    /// The ground, and the sweets on it.
    fn reels(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(white)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        let (r, side, clock) = (lay.reels, lay.side(), k.clock);
        let ground = r.expand2(vec2(16.0, 14.0) * lay.k);
        p.rect_filled(ground, 0.0, Color32::from_rgb(38, 18, 16));
        let clip = p.with_clip_rect(ground.intersect(p.clip_rect()));
        let (lit, dusk) = (self.board.lit(), self.board.dusk(clock));
        let tile = Color32::from_gray((255.0 - 105.0 * dusk) as u8);
        // The tiles, each as hot as it is.
        let (mut tiles, mut glows) = (Mesh::with_texture(syms.id()), Mesh::with_texture(fx.id()));
        for i in 0..CELLS {
            let (at, h) = (lay.at(i), self.heat[i]);
            let size = lay.cell * 1.055;
            // (Whole, cracked, hot from ×2 on, and all but molten from ×25.)
            let look = match h {
                h if h < 1.0 => h,
                h if h < 2.0 => h,
                h if h < 4.0 => 2.0,
                h => 2.0 + ((h - 4.0) / 2.5).min(1.0),
            };
            let (low, up) = (look.floor(), look.fract());
            quad(&mut tiles, sixteenth(TILE + low as usize), at, size, 0.0, tile);
            if up > 0.01 {
                quad(&mut tiles, sixteenth(TILE + low as usize + 1), at, size, 0.0, ink(tile, up));
            }
            let new = 1.0 - over((clock - self.hotter[i]) as f32, 0.0, 0.7);
            if h > 1.0 || new > 0.0 {
                let breath = 0.75 + 0.25 * (now as f32 * 2.6 + hash(i as u64, 9) * 6.0).sin();
                let a = ((h - 1.0) / (HOTTEST as f32 - 1.0)).clamp(0.0, 1.0).powf(0.7) * 0.62 * breath + 0.8 * new;
                quad(&mut glows, uv(bit::SOFT), at, size * 1.9, 0.0, light(mix(PINK, LAVA, (h / 5.0).min(1.0)), a));
            }
        }
        clip.add(Shape::mesh(tiles));
        clip.add(Shape::mesh(glows));
        // The shade of the beam on them.
        let shade = Rect::from_min_size(ground.min, vec2(ground.width(), r.height() * 0.07));
        pic4(p, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), shade, [ink(Color32::BLACK, 0.5), ink(Color32::BLACK, 0.5), Color32::TRANSPARENT, Color32::TRANSPARENT]);
        self.tease(k, &clip, lay, now);
        k.fx.draw(&clip, fx.id(), Layer::Under, now);

        let (mut under, mut all, mut whites) = (Mesh::with_texture(fx.id()), Mesh::with_texture(syms.id()), Mesh::with_texture(white.id()));
        for (i, c) in self.board.cells.iter().enumerate() {
            if c.gone {
                continue;
            }
            // (Sweets: softer than stone.)
            let (y, squash) = c.off(clock, 1.7);
            if !(-1.4..=SIDE as f32 + 0.4).contains(&(y + (i % SIDE) as f32)) {
                continue;
            }
            let at = lay.at(i) + vec2(0.0, y * lay.cell.y);
            let sym = c.sym as usize;
            let mut big = side * if c.sym == MACHINE { 1.00 } else { 0.90 };
            let (mut turn, mut bright, mut dim) = (0.0f32, 0.0f32, 1.0f32);
            let breath = (now as f32 * 2.1 + i as f32 * 0.7).sin();
            if c.out.is_none() && y > -0.3 {
                quad(&mut under, uv(bit::SOFT), at + vec2(side * 0.03, side * 0.30), vec2(side * 1.0, side * 0.46), 0.0, ink(Color32::BLACK, 0.55));
            }
            if let Some(since) = c.lit {
                let t = (clock - since) as f32;
                big *= 1.0 + 0.16 * back(over(t, 0.0, 0.22)) - 0.05 * over(t, 0.34, 0.44);
                turn = 0.09 * (t * 24.0).sin() * (1.0 - over(t, 0.1, 0.42));
                bright = 0.75 * (1.0 - over(t, 0.0, 0.20)) + 0.9 * over(t, 0.34, 0.45);
                quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.8), 0.0, light(GLOWS[sym.min(7)][1], 0.9 * over(t, 0.0, 0.12)));
            } else {
                dim = 1.0 - 0.55 * dusk;
            }
            if let Some(since) = c.struck {
                let t = (clock - since) as f32;
                big *= 1.0 + 0.6 * (1.0 - out(over(t, 0.0, 0.26)));
                bright = bright.max(1.0 - over(t, 0.02, 0.34));
            }
            if c.sym == MACHINE && c.out.is_none() {
                quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.7), 0.0, light(GOLD, (0.40 + 0.12 * breath) * dim));
                quad(&mut under, uv(bit::RAYS), at, Vec2::splat(side * 1.6), now as f32 * 0.5 + i as f32, light(PINK, 0.35 * dim));
                turn += 0.035 * (now as f32 * 7.0 + i as f32).sin() * (0.5 + 0.5 * (now as f32 * 0.9 + i as f32).sin()).powi(3);
            }
            let size = vec2(big * squash.x, big * squash.y);
            let at = at + vec2(0.0, big * (1.0 - squash.y) * 0.5);
            quad(&mut all, sixteenth(sym), at, size, turn, if dim < 1.0 { Color32::from_gray((255.0 * dim) as u8) } else { Color32::WHITE });
            // Now and then one of them catches the light.
            let gleam = ((now * 0.16 + hash(i as u64, 40) as f64).fract() as f32 - 0.93) / 0.07;
            if gleam > 0.0 && !lit && c.out.is_none() {
                bright = bright.max(0.16 * (gleam * std::f32::consts::PI).sin());
            }
            if bright > 0.0 {
                shines(&mut all, &mut whites, sixteenth(sym), at, size, turn, bright);
            }
        }
        for (at, sym, since) in &k.ghosts {
            let u = over((now - since) as f32, 0.0, 0.17);
            goes(&mut all, sixteenth(*sym), *at, Vec2::splat(side * 0.90 * (1.14 + 0.55 * out(u))), 0.0, 1.0 - u);
        }
        for m in [under, all, whites] {
            if !m.is_empty() {
                clip.add(Shape::mesh(m));
            }
        }
        // What the hot ones are worth, in their corner, over whatever lies there.
        for i in 0..CELLS {
            let n = times(self.ground[i]);
            if n == 0 {
                continue;
            }
            let t = (clock - self.hotter[i]) as f32;
            let pop = 1.0 + 0.9 * (1.0 - back(over(t, 0.0, 0.30)));
            let text = format!("x{n}");
            let high = side * if n >= 100 { 0.27 } else { 0.32 } * pop;
            let at = lay.at(i) + vec2(side * 0.44 - k.glyphs.wide(&text, high) / 2.0, side * 0.33);
            pic(&clip, fx.id(), uv(bit::SOFT), at, vec2(k.glyphs.wide(&text, high) * 1.9, high * 2.3), 0.0, ink(Color32::BLACK, 0.60));
            k.number(&clip, &text, at, high, if self.board.cells[i].lit.is_none() { 1.0 - 0.45 * dusk } else { 1.0 });
        }
        k.fx.draw(&clip, fx.id(), Layer::Board, now);
    }

    /// The columns that could bring the third machine: lit while they're on their way.
    fn tease(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let on = &self.board.cells;
        if on.iter().filter(|c| c.sym == MACHINE && c.landed && !c.gone && c.out.is_none()).count() < 2 {
            return;
        }
        let Some(col) = (0..SIDE).find(|c| (0..SIDE).any(|r| !on[c * SIDE + r].landed && on[c * SIDE + r].from > 3.0)) else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let r = Rect::from_min_size(pos2(lay.reels.left() + col as f32 * lay.cell.x, lay.reels.top() - 20.0), vec2(lay.cell.x, lay.reels.height() + 40.0));
        let a = 0.5 + 0.2 * (now as f32 * 14.0).sin();
        pic4(p, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), r, [light(PINK, a), light(PINK, a), light(LAVA, a * 0.4), light(LAVA, a * 0.4)]);
    }

    /// The jar, and how full it is; down in the mine, which spin it is.
    fn meter(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let r = lay.meter;
        let (w, h) = (r.width(), r.height());
        if let Some((n, of)) = self.mine {
            let c = r.center() + vec2(0.0, h * 0.06);
            pic(p, fx.id(), uv(bit::SOFT), c + vec2(0.0, w * 0.08), Vec2::splat(w * 1.7), 0.0, ink(Color32::BLACK, 0.5));
            pic(p, syms.id(), sixteenth(TILE), c, Vec2::splat(w * 1.04), 0.0, Color32::WHITE);
            let on = |y: f32| Rect::from_center_size(c + vec2(0.0, w * y), vec2(w * 0.74, w * 0.2));
            k.painted(p, "spin", on(-0.26), w * 0.135, 1.0);
            let text = format!("{}", n.max(1));
            k.number(p, &text, c + vec2(0.0, w * 0.02), w * 0.40, 1.0);
            k.painted(p, &format!("of {of}"), on(0.32), w * 0.135, 1.0);
            return;
        }
        let Some(jar) = k.art.here("jar", How::AsItIs) else { return };
        let full = RULES.jar.0 as f32;
        // (It shakes as it's nearly full, and goes over as it is.)
        let near = ((self.jar / full - 0.8) / 0.2).clamp(0.0, 1.0);
        let t = self.tips.map_or(-1.0, |s| (k.clock - s) as f32);
        let over_ = if t >= 0.0 { smooth(t, 0.35, 0.75) * (1.0 - smooth(t, 1.45, 1.9)) } else { 0.0 };
        let turn = 1.75 * over_ + 0.012 * near * (now as f32 * 31.0).sin() + if (0.0..0.4).contains(&t) { 0.05 * (t * 60.0).sin() } else { 0.0 };
        let foot = pos2(r.center().x, r.bottom());
        let c = r.center() - vec2(0.0, h * 0.55 * over_) + vec2(w * 0.35 * over_, 0.0);
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(w * 1.3, w * 0.32), 0.0, ink(Color32::BLACK, 0.55 * (1.0 - over_)));
        if near > 0.0 {
            pic(p, fx.id(), uv(bit::SOFT), c, r.size() * 1.6, 0.0, light(GOLD, near * (0.35 + 0.12 * (now as f32 * 6.0).sin())));
        }
        // What's in it, from the bottom up: each has its place, and it's there as soon as there are enough.
        let (s, co) = turn.sin_cos();
        let at = |x: f32, y: f32| {
            let v = vec2((x - 0.5) * w, (y - 0.5) * h);
            c + vec2(v.x * co - v.y * s, v.x * s + v.y * co)
        };
        let mut m = Mesh::with_texture(syms.id());
        let there = (self.jar / full * self.pile.len() as f32 * (1.0 - smooth(over_, 0.55, 1.0))).ceil() as usize;
        for (n, (x, y)) in self.pile.iter().take(there).enumerate() {
            // (The last one drops in.)
            let new = if n + 1 == there { 1.0 - out(over((k.clock - self.jar_at) as f32, 0.0, 0.22)) } else { 0.0 };
            quad(&mut m, sixteenth((hash(n as u64, 70) * 7.0) as usize), at(*x, *y - 0.35 * new), Vec2::splat(w * 0.215), hash(n as u64, 72) * 6.0 + turn, Color32::WHITE);
        }
        p.add(Shape::mesh(m));
        pic(p, jar.id(), WHOLE, c, r.size(), turn, Color32::WHITE);
        if over_ < 0.05 {
            k.plate(p, jars(lay), &format!("{} of {}", self.jar.round().min(full) as u32, RULES.jar.0));
        }
    }

    fn himself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let foot = pos2(r.left() + r.width() * 0.62, r.bottom() - r.height() * 0.060);
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(r.width() * 0.08, r.height() * 0.12), r.size() * vec2(1.3, 1.0), 0.0, light(mix(GOLD, LAVA, 0.4 + 0.5 * self.deep), 0.26 + 0.04 * (now as f32 * 1.3).sin()));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.95, r.width() * 0.17), 0.0, ink(Color32::BLACK, 0.75));
        if k.actor.draws(p, r, now, Color32::WHITE) {
            return;
        }
        // (No film here: he stands still, but for his breath.)
        let Some(t) = k.art.here("miner", How::AsItIs) else { return };
        let h = r.height() * 0.665;
        let size = vec2(h * 900.0 / 1122.0, h * (1.0 + 0.008 * (now as f32 * 1.8).sin()));
        pic(p, t.id(), WHOLE, pos2(r.left() + r.width() * 0.589, foot.y + r.height() * 0.004 - size.y / 2.0), size, 0.0, Color32::WHITE);
    }
}

/// Where the sweets lie in the jar (parts of its picture), from the first that falls in.
fn pile() -> Vec<(f32, f32)> {
    let mut all: Vec<(f32, f32)> = Vec::new();
    for row in 0..9 {
        // (It's round: so wide is it inside, there.)
        let y = 0.805 - row as f32 * 0.058;
        let half = 0.455 * (1.0 - ((y - 0.57) / 0.346).powi(2)).max(0.0).sqrt() - 0.115;
        let many = ((half * 2.0 / 0.128) as usize).max(2) + usize::from(row % 2 == 0);
        let mut these: Vec<(f32, f32)> = (0..many).map(|j| (0.5 + (j as f32 / (many - 1) as f32 - 0.5) * 2.0 * half, y + 0.018 * (hash(j as u64 + row * 16, 71) - 0.5))).collect();
        these.sort_by(|a, b| hash((a.0 * 1_000.0) as u64, 73).total_cmp(&hash((b.0 * 1_000.0) as u64, 73)));
        all.extend(these);
    }
    all
}

impl Candy {
    /// The jar's as full as it was kept for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = k.kept;
        if self.jar_to != k.kept as f32 {
            (self.jar, self.jar_to) = (k.kept as f32, k.kept as f32);
        }
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        self.jar_to as u64
    }
}

impl Scene for Candy {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/candy/numbers.json"),
        titles: include_str!("../assets/candy/titles.json"),
        plate: Some(SLAB),
        letters: Some(("letters", include_str!("../assets/candy/letters.json"))),
        signs: include_str!("../assets/candy/signs.json"),
        signed: &["QUAKE!", "LAST SPIN", "+5 SPINS", "THE MINE IS OPEN", "THE JAR IS FULL!"],
        gold: GOLD,
        night: NIGHT,
        lights: [GOLD, PINK, MINT, LAVA, Color32::from_rgb(255, 226, 120)],
        sign: 3,
        asks: "How will you go down? Each way is worth the same.",
        home: "Your miner came back up with",
    };
    const CAST: Cast = Cast { film: "him", pieces: include_str!("../assets/candy/him.json"), moods: &[Mood { stands: "stands", into: &[None], sways: 0.0 }], acts: &[Act(&["strikes"]), Act(&["cheers"])], joy: Some(CHEERS) };

    fn new() -> Candy {
        // (Something to look at before the first spin.)
        let show: [u8; CELLS] = std::array::from_fn(|i| if i == 24 { MACHINE } else { ((hash(i as u64, 5) * 7.0) as u8).min(6) });
        Candy {
            board: Board::new(SIDE, SIDE, |i| show[i]),
            ground: [0; CELLS],
            heat: [0.0; CELLS],
            hotter: [-10.0; CELLS],
            jar: 0.0,
            jar_to: 0.0,
            kept: 0,
            jar_at: -10.0,
            tips: None,
            mine: None,
            deep: 0.0,
            scene: 0.0,
            hot: [0; 3],
            pile: pile(),
        }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Candy(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        let lay = Lay::of(area, &PLACE);
        lay.clear_of(jars(&lay))
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 1.1 * dots * 4.0) as u32).clamp(256, 2048);
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.33 * dots) as u32;
        let soon = k.asking() || self.scene > 0.0;
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.6 * dots) as u32).min(1300)),
            a.pic(ctx, "ways", How::AsItIs, ((area.height() * 1.5 * dots) as u32).min(2280)),
            a.pic(ctx, "jar", How::AsItIs, ((lay.meter.width() * dots) as u32).min(703)),
            a.pic(ctx, "back", How::AsItIs, sky),
            a.pic(ctx, "miner", How::AsItIs, ((area.height() * 0.6 * dots) as u32).min(900)),
        ];
        // (The heart of the mine comes up slowly, over what's sharp already: it needn't be as big. It's there by the time it's seen.)
        if soon {
            a.pic(ctx, "back2", How::AsItIs, sky.min(2_560));
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        if self.mine.take().is_some() {
            house.music(Some("top"));
        }
        self.ground = [0; CELLS];
        self.remembers(k);
        if spun {
            self.board.leaves(k.clock);
            house.sound(Sound { name: "spin", loud: 0.7, pan: 0.0, cents: 0 });
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        self.board.back(k.clock);
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        if self.mine.is_some() {
            self.leaves(k, false, house);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, _next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        match beat {
            Beat::Tips { .. } => {
                self.tips = Some(since);
                k.say("THE JAR IS FULL!", lay.reels.center() - vec2(0.0, lay.reels.height() * 0.22), 1.1, GOLD);
                house.sound(Sound { name: "jarfull", loud: 1.0, pan: -0.4, cents: 0 });
                1.95
            }
            Beat::Fresh { grid } => {
                k.fresh();
                let from = if self.board.cells.iter().any(|c| c.out.is_some()) { self.board.left_by().max(since) } else { since };
                // (One more would open the mine: what's left to come takes its time. The grid's the grid, whatever it takes.)
                let machines = |c: usize| grid[..c * SIDE].iter().filter(|s| **s == MACHINE).count();
                let first = (0..SIDE).find(|c| machines(*c) >= 2).unwrap_or(SIDE);
                self.board.drops(grid, from, |c| c.saturating_sub(first.saturating_sub(1)) as f64 * 0.55) + (from - since) as f32
            }
            Beat::Strike { .. } => f32::INFINITY,
            Beat::Burst { wins, .. } => {
                for i in wins.iter().flat_map(|w| each(w.at)) {
                    self.board.cells[i].lit = Some(since);
                }
                k.chain += 1;
                house.sound(Sound { name: "win", loud: 0.85, pan: 0.0, cents: climb(k.chain - 1) });
                0.60
            }
            Beat::Fall { grid } => self.board.falls(grid, since),
            Beat::Over { paid } => {
                if *paid >= GLAD {
                    k.glad(CHEERS, 0.6, now);
                }
                if *paid == 0 {
                    0.10
                } else {
                    k.banks(*paid, 0.2);
                    0.30
                }
            }
            Beat::Jar { now: n } => {
                self.jar_to = *n as f32;
                0.05
            }
            Beat::Machines { at } => {
                k.glad(CHEERS, 0.9, now);
                0.55 + at.count_ones() as f32 * 0.24
            }
            Beat::Mine { hot } => {
                self.hot = *hot;
                house.sound(Sound { name: "mine", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::Down { spins, .. } => {
                self.mine = Some((0, *spins));
                house.music(Some("deep"));
                1.7
            }
            Beat::Spin { n, of } => {
                self.board.leaves(since);
                k.fresh();
                k.counts_from(k.paid);
                self.mine = Some((*n, *of));
                house.sound(Sound { name: "spin", loud: 0.55, pan: 0.0, cents: 0 });
                if n == of {
                    k.say("LAST SPIN", lay.reels.center(), 1.0, GOLD);
                    house.sound(Sound { name: "last", loud: 0.9, pan: 0.0, cents: 0 });
                    1.0
                } else {
                    0.16
                }
            }
            Beat::More { spins } => {
                k.say(&format!("+{spins} SPINS"), lay.reels.center(), 1.15, MINT);
                k.glad(CHEERS, 0.5, now);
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
        matches!(beat, Beat::Strike { .. }).then_some(Cue { act: 0, after: STRIKES, waited: MOMENT })
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Tips { .. } => 1.95,
            Beat::Fresh { .. } => 1.2,
            Beat::Strike { .. } | Beat::Machines { .. } => 1.25,
            Beat::Burst { .. } | Beat::Fall { .. } => 0.6,
            Beat::Down { .. } => 1.7,
            Beat::More { .. } => 1.1,
            Beat::Mine { .. } => f32::INFINITY,
            Beat::Spin { n, of } if n == of => 1.0,
            Beat::Over { paid } if *paid > 0 => 0.30,
            _ => 0.1,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Tips { ground } => {
                // Sweets fly out of it, and where each lands the ground's hot.
                let hot: Vec<usize> = (0..CELLS).filter(|i| ground[*i] > 0).collect();
                while d.step < hot.len() as u32 && t >= 0.70 + d.step as f32 * 0.07 {
                    let i = hot[d.step as usize];
                    k.flights.push(Flight { from: lay.meter.center() + vec2(lay.meter.width() * 0.6, -lay.meter.height() * 0.4), to: lay.at(i), since: k.clock, long: 0.42, arch: 2.2, what: Flies::Symbol(d.step as usize % 7, 0.62) });
                    d.step += 1;
                }
                for (n, i) in hot.iter().enumerate() {
                    if t >= 0.70 + n as f32 * 0.07 + 0.42 && self.ground[*i] == 0 {
                        self.heats(k, *i, ground[*i], now, lay);
                        house.sound(Sound { name: "heat", loud: 0.7, pan: 0.0, cents: climb(n) });
                    }
                }
                if t > 1.0 {
                    let (full, was) = (RULES.jar.0 as f32, k.kept as f32);
                    let left = (was - full).max(0.0);
                    (self.jar, self.jar_to) = (left, left);
                }
                if t >= d.long {
                    self.tips = None;
                }
                t >= d.long
            }
            Beat::Strike { at, into } => {
                if d.step == 0 {
                    if k.waits(now) {
                        return false;
                    }
                    (d.step, d.since) = (1, k.clock);
                    k.say("QUAKE!", lay.reels.center(), 1.15, LAVA);
                    k.fx.shake(now, 20.0, 0.85);
                    k.fx.flash(now, LAVA, 0.30, 0.3);
                    house.sound(Sound { name: "strike", loud: 1.0, pan: 0.5, cents: 0 });
                    if let Some(r) = lay.him {
                        let hit = pos2(r.left() + r.width() * 0.10, r.bottom() - r.height() * 0.075);
                        k.fx.sparks(now, hit, 60, side * 9.0, side * 0.2, GOLD, 0.9, Layer::Over);
                        k.fx.add(Bit { at: hit, size: (side * 1.0, side * 5.0), born: now, life: 0.5, cell: bit::RING, c: LAVA, ..Default::default() });
                    }
                    return false;
                }
                // They hop, one after another from his side, and come down as something else.
                let all: Vec<usize> = each(*at).collect();
                while d.step as usize <= all.len() && t >= 0.22 + d.step as f32 * 0.045 {
                    let i = all[all.len() - d.step as usize];
                    self.board.cells[i] = Cell { struck: Some(k.clock), ..Cell::of(*into) };
                    k.fx.smash(now, lay.at(i), side * 0.4, GLOWS[(*into as usize).min(7)], 5);
                    house.sound(Sound { name: "heat", loud: 0.5, pan: 0.0, cents: d.step as i32 * 80 });
                    d.step += 1;
                }
                t >= 0.22 + all.len() as f32 * 0.045 + 0.45
            }
            Beat::Burst { wins, ground, quakes } => {
                if d.step == 0 && t >= 0.45 {
                    d.step = 1;
                    let mut gone: Places = 0;
                    for w in wins {
                        gone |= w.at;
                        let won = w.pays as u64 * w.times as u64;
                        let over: Vec<Pos2> = each(w.at).map(|i| lay.at(i)).collect();
                        // (What it's worth, and times what: the bigger, the bigger.)
                        let big = 0.72 + (w.times as f32).ln() * 0.06;
                        let sum = k.tells(won, &over, middle(lay, w.at), big, if w.times > 1 { 0.75 } else { 0.0 }, lay);
                        if w.times > 1 {
                            k.say(&format!("x{}", w.times), sum.at + vec2(0.0, sum.high * 0.92), sum.high / side * 0.66, PINK);
                        }
                        k.won += won;
                    }
                    let glad = wins.iter().map(|w| w.times).max().unwrap_or(1);
                    for i in each(gone) {
                        let sym = (self.board.cells[i].sym as usize).min(7);
                        self.board.cells[i] = NOTHING;
                        k.fx.smash(now, lay.at(i), side * 0.5, GLOWS[sym], 7);
                        k.ghosts.push((lay.at(i), sym, now));
                        // (Each drops into the jar: down in the mine there's none.)
                        if self.mine.is_none() && i % 2 == 0 {
                            k.flights.push(Flight { from: lay.at(i), to: lay.meter.center_top() + vec2(0.0, lay.meter.height() * 0.2), since: k.clock, long: 0.36 + 0.10 * hash(i as u64, 80), arch: 1.4, what: Flies::Symbol(sym, 0.36) });
                        }
                    }
                    if self.mine.is_none() {
                        self.jar_to += gone.count_ones() as f32;
                    }
                    // Where they lay it's hotter; what a quake cracks comes after that.
                    for i in each(gone) {
                        let to = ground[i].min(self.ground[i] + 1);
                        self.heats(k, i, to, now, lay);
                    }
                    k.counts(k.paid + k.won, 0.35);
                    k.fx.shake(now, 1.5 + k.chain as f32 + (glad as f32).sqrt(), 0.22);
                    house.sound(Sound { name: "burst", loud: 0.9, pan: 0.0, cents: climb(k.chain - 1) / 2 });
                    if glad >= 10 {
                        k.fx.flash(now, GOLD, 0.18, 0.25);
                        house.sound(Sound { name: "slam", loud: 0.8, pan: 0.0, cents: 0 });
                    }
                }
                // The quakes, one after another, and what each cracks.
                while d.step >= 1 && (d.step as usize) <= quakes.len() && t >= 0.60 + d.step as f32 * 0.17 {
                    let i = quakes[d.step as usize - 1] as usize;
                    self.quakes(k, i, now, lay, house, d.step as usize - 1);
                    for j in each(beside(1 << i)) {
                        let to = ground[j].min(self.ground[j] + 1);
                        self.heats(k, j, to, now, lay);
                    }
                    d.step += 1;
                }
                let long = if quakes.is_empty() { d.long } else { 0.60 + quakes.len() as f32 * 0.17 + 0.35 };
                if t >= long {
                    // (Whatever's still to be shown of it is so now.)
                    for i in 0..CELLS {
                        self.heats(k, i, ground[i], now, lay);
                    }
                }
                t >= long
            }
            Beat::Machines { at } => {
                let n = (t / 0.24) as u32;
                while d.step <= n && d.step < at.count_ones() {
                    if let Some(i) = each(*at).nth(d.step as usize) {
                        self.board.cells[i].lit = Some(k.clock);
                        k.fx.add(Bit { at: lay.at(i), size: (side * 0.6, side * 2.4), born: now, life: 0.5, cell: bit::RING, c: PINK, layer: Layer::Board, ..Default::default() });
                        k.fx.sparks(now, lay.at(i), 18, side * 6.0, side * 0.18, GOLD, 0.7, Layer::Board);
                        house.sound(Sound { name: "machine", loud: 1.0, pan: 0.0, cents: climb(d.step as usize) });
                    }
                    d.step += 1;
                }
                t >= d.long
            }
            Beat::Mine { .. } => {
                if d.step == 0 && t >= 0.35 {
                    d.step = 1;
                    k.asks();
                }
                // (It's over once it's picked, and what comes of that has come.)
                k.answered() && more
            }
            Beat::Down { ground, .. } => {
                if d.step == 0 {
                    d.step = 1;
                    k.cards_down();
                    self.board.leaves(k.clock);
                    self.ground = [0; CELLS];
                    k.fx.flash(now, LAVA, 0.6, 0.6);
                    k.fx.shake(now, 14.0, 0.9);
                    house.sound(Sound { name: "strike", loud: 0.9, pan: 0.0, cents: -300 });
                }
                let hot: Vec<usize> = (0..CELLS).filter(|i| ground[*i] > 0).collect();
                while (d.step as usize) <= hot.len() && t >= 0.75 + d.step as f32 * 0.035 {
                    let i = hot[d.step as usize - 1];
                    self.heats(k, i, ground[i], now, lay);
                    if d.step % 2 == 1 {
                        house.sound(Sound { name: "heat", loud: 0.6, pan: 0.0, cents: climb(d.step as usize / 2) });
                    }
                    d.step += 1;
                }
                t >= d.long
            }
            _ => t >= d.long,
        }
    }

    fn steps(&mut self, k: &mut Kit, dt: f32, now: f64, lay: &Lay, house: &mut dyn House) {
        let want = if self.mine.is_some() { 1.0 } else { 0.0 };
        self.deep += (want - self.deep) * (1.0 - (-2.6 * dt).exp());
        self.scene = comes(self.scene, want, dt * k.pace());
        // (Another bet has a jar of its own: it's there as soon as that's looked at.)
        if k.still && self.kept != k.kept && self.mine.is_none() {
            self.remembers(k);
        }
        for (h, to) in self.heat.iter_mut().zip(self.ground) {
            // (Hotter at once, and cool again by and by.)
            let to = to as f32;
            *h += (to - *h) * (1.0 - (-dt * if to > *h { 14.0 } else { 5.0 }).exp());
        }
        if self.jar < self.jar_to {
            let was = self.jar;
            self.jar = (self.jar + dt * (22.0f32).max((self.jar_to - self.jar) * 5.0)).min(self.jar_to);
            let shown = |n: f32| (n / RULES.jar.0 as f32 * self.pile.len() as f32).ceil() as u32;
            if shown(self.jar) > shown(was) {
                self.jar_at = k.clock;
                house.sound(Sound { name: "jar", loud: 0.45, pan: -0.6, cents: ((self.jar / RULES.jar.0 as f32) * 1_200.0) as i32 });
            }
        }
        // What's landed is heard, and seen to.
        let l = self.board.lands(k.clock);
        let side = lay.side();
        for c in l.cols {
            house.sound(Sound { name: "land", loud: 0.7, pan: c as f32 / 6.0 * 0.8 - 0.4, cents: c as i32 * 40 });
            let foot = lay.at(c * SIDE + SIDE - 1) + vec2(0.0, side * 0.42);
            for j in 0..3 {
                let x = k.fx.dice().range(-0.45, 0.45);
                k.fx.add(Bit { at: foot + vec2(x * side, 0.0), vel: vec2(x * side * 2.2, -side * 0.25), drag: 2.5, size: (side * 0.22, side * 0.5), turn: j as f32, born: now, life: 0.42, cell: bit::SMOKE + (j % 3) as u8, c: Color32::from_rgb(236, 206, 196), a: 0.16, light: false, layer: Layer::Board, ..Default::default() });
            }
        }
        for i in l.cells.into_iter().filter(|i| self.board.cells[*i].sym == MACHINE) {
            let n = self.board.cells.iter().filter(|c| c.sym == MACHINE && c.landed && !c.gone && c.out.is_none()).count();
            house.sound(Sound { name: "machine", loud: 0.9, pan: (i / SIDE) as f32 / 6.0 * 0.8 - 0.4, cents: climb(n.saturating_sub(1)) });
            k.fx.add(Bit { at: lay.at(i), size: (side * 0.5, side * 1.9), born: now, life: 0.45, cell: bit::RING, c: PINK, a: 0.9, layer: Layer::Board, ..Default::default() });
            k.fx.sparks(now, lay.at(i), 10, side * 4.0, side * 0.16, GOLD, 0.6, Layer::Board);
            k.fx.shake(now, 2.5, 0.2);
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, _house: &mut dyn House) {
        self.backdrop(k, p, lay, hall, now);
        self.reels(k, p, lay, now);
        if let Some(f) = k.art.here("frame", How::AsItIs) {
            pic(p, f.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, mix(Color32::WHITE, Color32::from_rgb(255, 214, 200), self.deep));
        }
        // Its lanterns.
        if let Some(fx) = k.art.here("fx", How::AsItIs) {
            for (i, x) in [100.0f32, 1801.0].into_iter().enumerate() {
                let a = 0.55 + 0.14 * (now as f32 * 6.0 + i as f32 * 2.0).sin() + 0.06 * (now as f32 * 17.0).sin();
                pic(p, fx.id(), uv(bit::SOFT), lay.frame.min + vec2(x, 405.0) * lay.k, Vec2::splat(520.0 * lay.k), 0.0, light(Color32::from_rgb(255, 186, 92), a));
            }
        }
        // Its name, over him.
        k.logo(p, lay, vec2(1_300.0, 832.0), lay.frame.right() - 30.0 * lay.k, PLACE.top / PLACE.him.y, now);
        self.meter(k, p, lay, now);
        self.himself(k, p, lay, now);
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        if let Some(t) = k.art.here("ways", How::AsItIs) {
            let size = fits(vec2(760.0, 1000.0), vec2(r.width() * 0.98, r.height() * 0.60));
            let at = pos2(r.center().x, r.top() + r.height() * 0.325 + 2.0 * (now as f32 * 1.4 + way as f32).sin() * s);
            pic(p, t.id(), Rect::from_min_size(pos2(way as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)), at, size * (1.0 + 0.03 * hot), 0.0, ink(Color32::WHITE, a));
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(240, 216, 206));
        let (spins, _, how) = RULES.ways[way];
        let tiles = self.hot[way];
        let ground = match (tiles, times(how)) {
            (0, _) => "The ground is whole".to_string(),
            (n, 0) => format!("{n} tiles are cracked already"),
            (n, x) => format!("{n} tiles are x{x} already"),
        };
        k.way(p, r, z, WAYS[way].0, &format!("{spins} spins"), WAYS[way].1, &ground, soft, a, house);
        // How wild it is: as many hot tiles of three.
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            for j in 0..3 {
                let at = pos2(r.center().x + (j as f32 - 1.0) * 40.0 * z, r.top() + r.height() * 0.925);
                let on = j <= way;
                pic(p, t.id(), sixteenth(TILE + if on { 3 } else { 0 }), at, Vec2::splat(34.0 * z), 0.0, ink(if on { Color32::WHITE } else { Color32::from_gray(110) }, a));
            }
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("ways", How::AsItIs) {
            let size = fits(vec2(760.0, 1000.0), r.size());
            pic(p, t.id(), Rect::from_min_size(pos2(0.0, 0.0), vec2(1.0 / 3.0, 1.0)), r.center(), size, 0.03 * (now * 1.7).sin(), ink(Color32::WHITE, a));
        }
    }

    fn seated(&self) -> bool {
        self.mine.is_some()
    }

    fn music(&self) -> &'static str {
        if self.mine.is_some() { "deep" } else { "top" }
    }

    fn badge(&self, way: u8) -> usize {
        // (A gold tooth, a cart full of sweets, his pickaxe.)
        match way {
            1 => 12,
            2 => 13,
            3 => 14,
            _ => MACHINE as usize,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "Five that touch, and they're gone.",
            "The ground remembers.",
            "Hot tiles are worth more every time.",
            "Three gumball machines open the mine.",
            "His hat has stayed on. So far.",
            "Every sweet goes in the jar.",
            "Mind the cracks.",
        ]
    }
}

const _: () = assert!(QUAKES < HOTTEST);
