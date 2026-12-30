//! How Zeus on Tilt looks at a given moment: back to front, the sky and its weather, the reels in the temple's front, Zeus, and what's won.

use egui::{Align2, Color32, Context, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, TextureHandle, Ui, Vec2, pos2, vec2};
use pyr_poker::casino::show::zeus::{Beat, CELLS, COLS, ORB, RULES, ROWS, THRONE, level};

use super::*;
use crate::art::How;
use crate::brush::{WHOLE, back, cover, goes, ink, light, mix, out, over, pic, pic4, pic_in, quad, shines, smooth};
use crate::fx::{crackle, lightning, uv};
use crate::kit::{leaf, on_card, says_on};
use crate::num::told;
use crate::slab::caps;

include!("../../assets/zeus/plate.rs");

/// The ground the reels are on, by day and in a storm.
const DEEP: [Color32; 2] = [Color32::from_rgb(18, 20, 50), Color32::from_rgb(8, 10, 30)];
/// What a storm does to whatever stands in it.
const GLOOM: Color32 = Color32::from_rgb(138, 152, 208);
const SIGNS: [&str; 5] = ["HE LOST IT!", "LAST SPIN", "+5 SPINS", "YOU'RE IN HIS SEAT", "TANTRUM!"];

/// The clouds that go by: how high up, how wide (of the page), how much of their way they go in a second, and how much there is of them. (Blue, Dec 30: they "need to slow down". They take six
/// minutes and more to go by.)
const CLOUDS: [(f32, f32, f32, f32); 3] = [(0.30, 0.50, 0.0020, 0.50), (0.46, 0.38, 0.0028, 0.55), (0.60, 0.62, 0.0016, 0.60)];
/// Where there's sky in both his backdrops (in parts of the picture; from the top left, round to the right): between the columns, and over the floor. The clouds go by behind what's left.
const OPEN: [&[(f32, f32)]; 8] = [
    &[(0.1730, 0.0), (0.8270, 0.0), (0.8435, 0.181), (0.1565, 0.181)],
    &[(0.1378, 0.181), (0.8628, 0.181), (0.8600, 0.607), (0.1402, 0.607)],
    &[(0.1445, 0.607), (0.8560, 0.607), (0.8500, 0.643), (0.1505, 0.643)],
    &[(0.1592, 0.643), (0.8412, 0.643), (0.8412, 0.657), (0.1592, 0.657)],
    &[(0.0562, 0.181), (0.0955, 0.181), (0.0928, 0.607), (0.0586, 0.607)],
    &[(0.0590, 0.607), (0.0890, 0.607), (0.0840, 0.643), (0.0590, 0.643)],
    &[(0.9040, 0.181), (0.9440, 0.181), (0.9412, 0.607), (0.9073, 0.607)],
    &[(0.9110, 0.607), (0.9410, 0.607), (0.9410, 0.643), (0.9155, 0.643)],
];

/// Where the middle of cloud `i` is, from the page's left to its right, once the wind's carried it for so long.
fn cloud_at(i: usize, area: Rect, blows: f64) -> f32 {
    let (_, wide, speed, _) = CLOUDS[i];
    let (w, go) = (area.width() * wide, (blows * speed as f64 + i as f64 * 0.37 + 0.30).fract() as f32);
    area.left() - w / 2.0 + go * (area.width() + w)
}

/// The three ways to sit, as they're said.
pub const WAYS: [(&str, &str); 3] = [("Sit politely", "He's calm. For now."), ("Feet up", "He's already annoyed."), ("Wear his crown", "He's furious from the start.")];

struct Pics {
    fx: TextureHandle,
    symbols: TextureHandle,
    white: TextureHandle,
    numbers: TextureHandle,
    plate: TextureHandle,
    letters: TextureHandle,
    stone: TextureHandle,
    titles: TextureHandle,
    signs: TextureHandle,
    frame: TextureHandle,
    logo: TextureHandle,
    goats: TextureHandle,
    clouds: TextureHandle,
    back: TextureHandle,
    storm: TextureHandle,
    zeus: TextureHandle,
}

/// A symbol's place in its sheet of sixteen.
pub(super) fn sym_uv(i: usize) -> Rect {
    Rect::from_min_size(pos2((i % 4) as f32 / 4.0, (i / 4) as f32 / 4.0), Vec2::splat(0.25)).shrink(1.0 / 2048.0)
}

/// A number from 0 to 1 that's always the same for the same two.
fn hash(a: u64, b: u64) -> f32 {
    let mut x = a.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ b.wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
    x ^= x >> 31;
    x = x.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    ((x >> 40) & 0xff_ffff) as f32 / 16_777_216.0
}

impl Zeus {
    fn pics(&mut self, ctx: &Context, area: Rect) -> Option<Pics> {
        let dots = ctx.pixels_per_point();
        let lay = Lay::of(area);
        let sheet = ((lay.side() * 1.16 * dots * 4.0) as u32).clamp(256, 2048);
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.05 * dots) as u32;
        let a = &mut self.art;
        let mut get = |name: &'static str, how: How, wide: u32| a.pic(ctx, name, how, wide);
        // (All asked for at once, whichever come first.)
        let fx = get("fx", How::AsItIs, 0);
        let symbols = get("symbols", How::AsItIs, sheet);
        let white = get("symbols", How::White, sheet / 2);
        let numbers = get("numbers", How::AsItIs, 0);
        let plate = get("plate", How::AsItIs, (182.0 * lay.k * SLAB.size.x / SLAB.size.y * dots) as u32);
        let letters = get("letters", How::AsItIs, self.letters.dots(area.height() * 0.050 * 0.76 * dots));
        let stone = get("stone", How::AsItIs, self.stone.dots(lay.tablet().width() * 0.17 * dots));
        let titles = get("titles", How::AsItIs, ((lay.reels.width() * dots) as u32).clamp(500, 1508));
        let signs = get("signs", How::AsItIs, ((lay.reels.width() * dots) as u32).clamp(500, 1508));
        let frame = get("frame", How::AsItIs, (lay.frame.width() * dots) as u32);
        let logo = get("logo", How::AsItIs, ((lay.frame.width() * 0.5 * dots) as u32).min(1400));
        let goats = get("goats", How::AsItIs, ((area.height() * 1.4 * dots) as u32).min(2196));
        let clouds = get("clouds", How::AsItIs, ((area.width() * 0.6 * dots) as u32).min(1536));
        let back = get("back", How::AsItIs, sky);
        let storm = get("storm", How::AsItIs, sky);
        let zeus = get("zeus", How::AsItIs, ((area.height() * 0.7 * dots) as u32).min(1082));
        Some(Pics { fx: fx?, symbols: symbols?, white: white?, numbers: numbers?, plate: plate?, letters: letters?, stone: stone?, titles: titles?, signs: signs?, frame: frame?, logo: logo?, goats: goats?, clouds: clouds?, back: back?, storm: storm?, zeus: zeus? })
    }

    /// Draws it in `area` as it is at `now`, and hears what's clicked. Whether there's something to see yet: its pictures take a moment, the first time.
    pub fn show(&mut self, ui: &mut Ui, area: Rect, now: f64, house: &mut dyn House) -> bool {
        let ctx = ui.ctx().clone();
        let all = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        all.rect_filled(area, 0.0, Color32::from_rgb(10, 11, 26));
        let Some(pics) = self.pics(&ctx, area) else {
            // (He stands still as long as there's nothing to be seen, as all of it does: `steps`.)
            self.last.get_or_insert(now);
            return false;
        };
        let lay = Lay::of(area);
        self.lay = Some(lay);
        self.steps(now, &lay, house);
        self.actor.films(&ctx, now, house);

        let (off, hall) = (self.fx.off(now), self.fx.quakes(now));
        crate::put::note("shakes", Rect::from_min_size(Pos2::ZERO, off.abs()), "");
        self.sky(&all, &pics, &lay, now, hall);
        // (The board shakes, and all that's on it. He goes with the sky: only what's big moves him.)
        let lay = Lay { frame: lay.frame.translate(off), reels: lay.reels.translate(off), him: lay.him.map(|r| r.translate(hall)), ..lay };
        self.reels(&all, &pics, &lay, now);
        self.front(&all, &pics, &lay, now);
        self.himself(&all, &pics, &lay, now);
        self.near(&all, &pics, &lay, now);
        self.fx.draw(&all, pics.fx.id(), Layer::Over, now);
        self.sum(&all, &pics, &lay, now);
        self.words(&all, &pics, &lay, house);
        self.fx.draw_flash(&all, area, now);
        self.ways(ui, &all, &pics, &lay, now, house);
        self.party_shows(ui, &all, &pics, &lay, now);
        true
    }

    // ------------------------------------------------------------------ the sky

    fn sky(&self, p: &Painter, pics: &Pics, lay: &Lay, now: f64, off: Vec2) {
        let area = lay.area;
        let s = self.storm;
        // (A little bigger than the page, and never quite still.)
        let r = area.expand2(area.size() * 0.02).translate(off + vec2((now * 0.11).sin() as f32 * area.width() * 0.008, (now * 0.083).cos() as f32 * area.height() * 0.006));
        let uv_of = cover(vec2(16.0, 9.0), r, (0.5, 0.45));
        if s < 0.995 {
            pic(p, pics.back.id(), uv_of, r.center(), r.size(), 0.0, Color32::WHITE);
        }
        if s > 0.005 {
            pic(p, pics.storm.id(), uv_of, r.center(), r.size(), 0.0, ink(Color32::WHITE, s));
        }
        // The sun's rays, going round so slowly nobody sees them go.
        let sun = pos2(r.left() + r.width() * 0.5, r.top() + r.height() * 0.46);
        if s < 0.9 {
            let big = area.width() * 1.25;
            for (k, a) in [(1.0f32, 0.09f32), (-0.7, 0.06)] {
                pic(p, pics.fx.id(), uv(bit::RAYS), sun, Vec2::splat(big), now as f32 * 0.016 * k + 0.4, light(Color32::from_rgb(255, 214, 150), a * (1.0 - s)));
            }
        }
        // Clouds going by, behind the columns.
        let tint = mix(Color32::WHITE, Color32::from_rgb(78, 86, 128), s);
        let open = OPEN.map(|o| o.iter().map(|(x, y)| r.min + (vec2(*x, *y) - uv_of.min.to_vec2()) / uv_of.size() * r.size()).collect::<Vec<_>>());
        for (i, (y, wide, _, a)) in CLOUDS.into_iter().enumerate() {
            let w = area.width() * wide;
            let at = Rect::from_center_size(pos2(cloud_at(i, area, self.blows), area.top() + area.height() * y) + off, vec2(w, w * 0.25));
            for o in &open {
                pic_in(p, pics.clouds.id(), cloud_uv(i), at, o, ink(tint, a));
            }
        }
        if s < 0.7 {
            // Gold dust in the light.
            let mut m = Mesh::with_texture(pics.fx.id());
            for i in 0..34u64 {
                let t = (now * (0.018 + 0.03 * hash(i, 1) as f64) + hash(i, 2) as f64).fract() as f32;
                let x = area.left() + area.width() * (hash(i, 3) + 0.03 * ((now * 0.4) as f32 + i as f32).sin());
                let y = area.bottom() - area.height() * t * 1.05;
                let a = (0.5 + 0.5 * ((now * 1.7) as f32 + i as f32 * 2.1).sin()) * (1.0 - s / 0.7) * 0.75;
                quad(&mut m, uv(bit::SPARK), pos2(x, y), Vec2::splat(area.height() * (0.008 + 0.012 * hash(i, 4))), 0.0, light(Color32::from_rgb(255, 222, 150), a));
            }
            p.add(Shape::mesh(m));
        }
        if s > 0.25 {
            // Lightning far away: now and then, twice in a row.
            let beat = (now / 1.9) as u64;
            let t = (now % 1.9) as f32;
            if hash(beat, 9) < 0.25 + 0.5 * s {
                let a = s * (over(t, 0.0, 0.03) * (1.0 - over(t, 0.05, 0.16)) + 0.7 * over(t, 0.20, 0.23) * (1.0 - over(t, 0.26, 0.55)));
                if a > 0.0 {
                    let x = area.left() + area.width() * (0.08 + 0.84 * hash(beat, 10));
                    let y = area.top() + area.height() * (0.10 + 0.25 * hash(beat, 11));
                    pic(p, pics.fx.id(), uv(bit::SOFT), pos2(x, y), vec2(area.width() * 0.9, area.height() * 1.1), 0.0, light(Color32::from_rgb(150, 160, 255), 0.42 * a));
                    lightning(p, pics.fx.id(), pos2(x, area.top() - 10.0), pos2(x + area.width() * (0.12 * hash(beat, 12) - 0.06), area.top() + area.height() * (0.35 + 0.25 * hash(beat, 13))), beat * 77 + (t / 0.05) as u64, area.height() * 0.0022, SKY, 0.75 * a, 1.0, 4);
                }
            }
            self.rain(p, pics, area, now, 90, 0.5, 0.34 * (s - 0.25));
        }
    }

    fn rain(&self, p: &Painter, pics: &Pics, area: Rect, now: f64, n: u64, big: f32, a: f32) {
        let mut m = Mesh::with_texture(pics.fx.id());
        for i in 0..n {
            let fast = 1.5 + 0.8 * hash(i, 21);
            let t = (now as f32 * fast + hash(i, 22)).fract();
            let x = area.left() + area.width() * (1.15 * hash(i, 23) + 0.02) - t * area.height() * 0.16;
            let y = area.top() - 30.0 + (area.height() + 60.0) * t;
            let h = area.height() * 0.11 * big * (0.6 + 0.8 * hash(i, 24));
            quad(&mut m, uv(bit::RAIN), pos2(x, y), vec2(h * 0.14, h), 0.16, light(Color32::from_rgb(170, 190, 255), a));
        }
        p.add(Shape::mesh(m));
    }

    // ------------------------------------------------------------------ the reels

    fn reels(&self, p: &Painter, pics: &Pics, lay: &Lay, now: f64) {
        let (r, side, s) = (lay.reels, lay.side(), self.storm);
        // Their ground goes a little under the columns.
        let ground = r.expand2(vec2(26.0 * lay.k, 16.0 * lay.k));
        let (top, foot) = (mix(DEEP[0], Color32::from_rgb(14, 20, 56), s), mix(DEEP[1], Color32::from_rgb(6, 9, 30), s));
        let mut m = Mesh::default();
        for (y, c) in [(ground.top(), ink(top, 0.88)), (ground.bottom(), ink(foot, 0.94))] {
            m.colored_vertex(pos2(ground.left(), y), c);
            m.colored_vertex(pos2(ground.right(), y), c);
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 3, 2);
        p.add(Shape::mesh(m));
        for c in 0..COLS {
            let col = Rect::from_min_size(pos2(r.left() + c as f32 * lay.cell.x, ground.top()), vec2(lay.cell.x, ground.height()));
            if c % 2 == 0 {
                let a = light(Color32::from_rgb(90, 110, 210), 0.10);
                p.rect_filled(col, 0.0, a);
            }
            if c > 0 {
                let x = col.left();
                let g = light(GOLD, 0.16);
                p.line_segment([pos2(x, ground.top()), pos2(x, ground.bottom())], Stroke::new(1.0f32, g));
            }
        }
        // The shade of the temple's own front on them.
        let deep = r.height() * 0.10;
        let shade = Rect::from_min_size(ground.min, vec2(ground.width(), deep));
        pic4(p, pics.fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), shade, [ink(Color32::BLACK, 0.55), ink(Color32::BLACK, 0.55), Color32::TRANSPARENT, Color32::TRANSPARENT]);

        let clip = p.with_clip_rect(ground.intersect(p.clip_rect()));
        self.tease(&clip, pics, lay, now);
        self.fx.draw(&clip, pics.fx.id(), Layer::Under, now);
        let clock = self.clock;
        let lit = self.cells.iter().any(|c| c.lit.is_some() && !c.gone);
        let dusk = self.dusk.now(clock, lit);
        // The shadows and lights behind them, then the symbols: two textures, each drawn once.
        let mut under = Mesh::with_texture(pics.fx.id());
        let mut syms = Mesh::with_texture(pics.symbols.id());
        let mut whites = Mesh::with_texture(pics.white.id());
        for i in 0..CELLS {
            let c = &self.cells[i];
            if c.gone {
                continue;
            }
            let (y, squash) = c.off(clock);
            if !(-1.4..=ROWS as f32 + 0.4).contains(&(y + (i % ROWS) as f32)) {
                continue;
            }
            let at = lay.at(i) + vec2(0.0, y * lay.cell.y);
            let which = if c.sym == ORB { 10 + ball(c.worth) } else { c.sym as usize };
            let mut big = side * match c.sym {
                THRONE => 1.10,
                ORB => 1.09,
                _ => 1.05,
            };
            let (mut turn, mut bright, mut dim) = (0.0f32, 0.0f32, 1.0f32);
            let breath = (now as f32 * 2.1 + i as f32 * 0.7).sin();
            if c.out.is_none() && y > -0.3 {
                quad(&mut under, uv(bit::SOFT), at + vec2(0.0, side * 0.40), vec2(side * 1.0, side * 0.34), 0.0, ink(Color32::BLACK, 0.42));
            }
            if let Some(since) = c.lit {
                let t = (clock - since) as f32;
                big *= 1.0 + 0.15 * back(over(t, 0.0, 0.24)) - 0.05 * over(t, 0.36, 0.46);
                turn = 0.05 * (t * 22.0).sin() * (1.0 - over(t, 0.1, 0.45));
                bright = 0.75 * (1.0 - over(t, 0.0, 0.20)) + 0.85 * over(t, 0.36, 0.47);
                let glow = if c.sym == THRONE { ROYAL } else { GLOWS[(c.sym as usize).min(8)][1] };
                quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * (1.9 + 0.2 * breath)), 0.0, light(glow, 0.85 * over(t, 0.0, 0.12)));
                quad(&mut under, uv(bit::RAYS), at, Vec2::splat(side * 1.9), t * 1.4 + i as f32, light(glow, 0.40 * over(t, 0.0, 0.12)));
            } else {
                dim = 1.0 - 0.58 * dusk;
            }
            if let Some(since) = c.struck {
                let t = (clock - since) as f32;
                big *= 1.0 + 0.75 * (1.0 - out(over(t, 0.0, 0.26)));
                bright = bright.max(1.0 - over(t, 0.02, 0.34));
            }
            if c.sym == THRONE && c.out.is_none() {
                quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.7), 0.0, light(GOLD, (0.34 + 0.10 * breath) * dim));
            }
            if c.sym == ORB {
                // (Its storm's out once what it was worth is in the sum.)
                let on = 1.0 - c.spent.map_or(0.0, |s| over((clock - s) as f32, 0.0, 0.30));
                let b = BALLS[ball(c.worth)];
                quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.85), 0.0, light(b, (0.60 + 0.12 * breath) * on));
                dim *= 0.42 + 0.58 * on;
            }
            let size = vec2(big * squash.x, big * squash.y);
            // (Squashed onto what it stands on, not about its middle.)
            let at = at + vec2(0.0, big * (1.0 - squash.y) * 0.5);
            let ink_of = if dim < 1.0 { Color32::from_gray((255.0 * dim) as u8) } else { Color32::WHITE };
            quad(&mut syms, sym_uv(which), at, size, turn, ink_of);
            // Now and then one of them catches the light.
            let gleam = ((now * 0.16 + hash(i as u64, 40) as f64).fract() as f32 - 0.93) / 0.07;
            if gleam > 0.0 && !lit && c.out.is_none() && c.sym < ORB {
                bright = bright.max(0.16 * (gleam * std::f32::consts::PI).sin());
            }
            if bright > 0.0 {
                shines(&mut syms, &mut whites, sym_uv(which), at, size, turn, bright);
            }
        }
        for (at, sym, since) in &self.ghosts {
            let u = over((now - since) as f32, 0.0, 0.17);
            goes(&mut syms, sym_uv(*sym), *at, Vec2::splat(side * 1.05 * (1.14 + 0.45 * out(u))), 0.0, 1.0 - u);
        }
        for m in [under, syms, whites] {
            if !m.is_empty() {
                clip.add(Shape::mesh(m));
            }
        }
        // What's alive on them: the storm in the balls, and what they're worth; the thrones' own lightning.
        for i in 0..CELLS {
            let c = &self.cells[i];
            if c.gone || c.out.is_some() || c.spent.is_some() || c.sym < THRONE {
                continue;
            }
            let (y, _) = c.off(clock);
            let at = lay.at(i) + vec2(0.0, y * lay.cell.y);
            if c.sym == THRONE {
                crackle(&clip, pics.fx.id(), at, side * 0.42, now, i as u64 * 13 + 5, 2, side * 0.006, SKY, if c.lit.is_none() { 0.8 - 0.6 * dusk } else { 0.8 });
                continue;
            }
            let b = BALLS[ball(c.worth)];
            crackle(&clip, pics.fx.id(), at, side * 0.44, now, i as u64 * 17 + 3, 2 + ball(c.worth), side * 0.008, b, 0.9);
            let t = c.struck.map_or(1.0, |s| (clock - s) as f32);
            self.worth(&clip, pics, c.worth, at, side, 1.0 + 0.7 * (1.0 - back(over(t, 0.05, 0.32))));
        }
        self.fx.draw(&clip, pics.fx.id(), Layer::Board, now);
    }

    /// What a ball's worth, on it.
    fn worth(&self, p: &Painter, pics: &Pics, worth: u32, at: Pos2, side: f32, big: f32) {
        let text = format!("{worth}x");
        let high = side * match text.len() {
            0..=2 => 0.44,
            3 => 0.38,
            4 => 0.32,
            _ => 0.26,
        } * big;
        self.glyphs.draw(p, &pics.numbers, &text, at + vec2(high * 0.05, high * 0.07), high * 1.05, ink(Color32::BLACK, 0.55), |_| (1.0, Vec2::ZERO, 1.0));
        self.glyphs.draw(p, &pics.numbers, &text, at, high, Color32::WHITE, |_| (1.0, Vec2::ZERO, 1.0));
    }

    /// The columns that could bring the last throne: lit from over them while they're on their way.
    fn tease(&self, p: &Painter, pics: &Pics, lay: &Lay, now: f64) {
        let Some(Doing { beat: Beat::Drop { .. }, .. }) = &self.doing else { return };
        let need = if self.seat.is_some() { 2 } else { 3 };
        if self.cells.iter().filter(|c| c.sym == THRONE && c.landed && !c.gone && c.out.is_none()).count() < need {
            return;
        }
        let Some(col) = (0..COLS).find(|c| (0..ROWS).any(|r| !self.cells[c * ROWS + r].landed)) else { return };
        let r = Rect::from_min_size(pos2(lay.reels.left() + col as f32 * lay.cell.x, lay.reels.top() - 20.0), vec2(lay.cell.x, lay.reels.height() + 40.0));
        let a = 0.5 + 0.2 * (now as f32 * 14.0).sin();
        pic4(p, pics.fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), r, [light(ROYAL, a), light(ROYAL, a), light(ROYAL, a * 0.25), light(ROYAL, a * 0.25)]);
        for x in [r.left(), r.right()] {
            lightning(p, pics.fx.id(), pos2(x, r.top()), pos2(x, r.bottom()), (now * 22.0) as u64 * 3 + x as u64, lay.side() * 0.012, ROYAL, 0.8, 1.0, 2);
        }
    }

    // ------------------------------------------------------------------ the temple's front, and what's on it

    fn front(&self, p: &Painter, pics: &Pics, lay: &Lay, now: f64) {
        let tint = mix(Color32::WHITE, GLOOM, self.storm * 0.75);
        pic(p, pics.frame.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, tint);
        // How angry he is: five bolts along the lintel, one more alight at each step.
        let y = lay.frame.top() + 190.0 * lay.k;
        for i in 0..5 {
            let at = pos2(lay.frame.left() + (1301.0 + (i as f32 - 2.0) * 432.0) * lay.k, y);
            let on = i < self.level as usize;
            let big = 158.0 * lay.k;
            // (Something dark behind each, in a rim of the band's own gold.)
            p.circle_filled(at, big * 0.60, mix(Color32::from_rgb(104, 66, 20), Color32::from_rgb(52, 50, 74), self.storm * 0.5));
            p.circle_stroke(at, big * 0.585, Stroke::new((7.0 * lay.k).max(1.5), mix(Color32::from_rgb(236, 190, 92), Color32::from_rgb(150, 142, 150), self.storm * 0.5)));
            p.circle_filled(at, big * 0.525, Color32::from_rgb(20, 20, 48));
            if on {
                let k = 0.85 + 0.15 * (now as f32 * 9.0 + i as f32 * 1.9).sin();
                pic(p, pics.fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 2.5), 0.0, light(SKY, 0.75 * k));
                pic(p, pics.symbols.id(), sym_uv(14), at, Vec2::splat(big * (1.06 + 0.04 * k)), 0.0, Color32::WHITE);
                crackle(p, pics.fx.id(), at, big * 0.52, now, i as u64 * 31 + 7, 2, lay.side() * 0.006, SKY, 0.9);
            } else {
                pic(p, pics.symbols.id(), sym_uv(14), at, Vec2::splat(big), 0.0, Color32::from_rgba_premultiplied(44, 46, 74, 150));
            }
        }
        self.tablet(p, pics, lay, now);
        // Its name, over him.
        if let Some(him) = lay.him {
            let room = Rect::from_min_max(pos2(lay.frame.right() + 6.0, lay.area.top() + 6.0), pos2(lay.area.right() - 8.0, him.top() + him.height() * (HIM_TOP / HIM.y) + 6.0));
            let size = art_fit(vec2(1400.0, 819.0), room.size());
            if size.x > 90.0 {
                let at = pos2(room.center().x, room.top() + size.y / 2.0 + 2.0 * (now as f32 * 0.9).sin());
                crate::put::note("name", Rect::from_center_size(at, size), "");
                pic(p, pics.logo.id(), WHOLE, at, size, 0.0, Color32::WHITE);
            }
        }
    }

    /// On the left column: the thrones he remembers; in his seat, how many spins are left and the pile.
    fn tablet(&self, p: &Painter, pics: &Pics, lay: &Lay, now: f64) {
        let r = lay.tablet();
        crate::put::note("plate", r, "");
        let tint = mix(Color32::WHITE, GLOOM, self.storm * 0.6);
        let w = r.width();
        pic(p, pics.fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, w * 0.10), vec2(w * 1.5, w * 1.8), 0.0, ink(Color32::BLACK, 0.45));
        // (The tablet in its sheet is taller than wide: its piece fills the height of its place.)
        pic(p, pics.symbols.id(), sym_uv(15), r.center(), Vec2::splat(r.height()), 0.0, tint);
        let c = r.center();
        // (Cut into the stone: how far down from its middle, how high, and how wide at most, in widths of the tablet.)
        let cut = |text: &str, y: f32, high: f32, room: f32| self.stone.draw(p, &pics.stone, text, c + vec2(0.0, w * y), self.stone.fits(text, w * high, w * room), 0.0, tint);
        if let Some(s) = &self.seat {
            cut("SPIN", -0.365, 0.088, 0.42);
            cut(&format!("{} OF {}", s.n.max(1), s.of), -0.215, 0.118, 0.56);
            let grew = ((self.clock - s.grew) as f32).clamp(0.0, 1.0);
            let at = c + vec2(0.0, w * 0.32);
            let big = w * (0.86 + 0.16 * if self.clock < s.grew { 0.0 } else { 1.0 - out(grew) });
            let b = ball(s.pile);
            pic(p, pics.fx.id(), uv(bit::SOFT), at, Vec2::splat(big * 1.9), 0.0, light(BALLS[b], 0.55 + 0.12 * (now as f32 * 3.0).sin()));
            pic(p, pics.symbols.id(), sym_uv(10 + b), at, Vec2::splat(big), 0.0, Color32::WHITE);
            crackle(p, pics.fx.id(), at, big * 0.46, now, 991, 3, lay.side() * 0.007, BALLS[b], 0.9);
            self.worth(p, pics, s.pile.max(1), at, big, 1.0);
            return;
        }
        let new = (self.clock - self.grudge_at) as f32;
        let pop = if (0.0..0.5).contains(&new) { 1.0 - out(new / 0.5) } else { 0.0 };
        if pop > 0.0 {
            pic(p, pics.fx.id(), uv(bit::SOFT), c, Vec2::splat(w * 2.0), 0.0, light(ROYAL, 0.8 * pop));
        }
        let at = c - vec2(0.0, w * 0.235);
        pic(p, pics.symbols.id(), sym_uv(THRONE as usize), at, Vec2::splat(w * (0.56 + 0.10 * pop)), 0.0, Color32::WHITE);
        cut(&self.grudge.to_string(), 0.145, 0.165 + 0.035 * pop, 0.56);
        cut(&format!("OF {}", RULES.grudge), 0.305, 0.088, 0.56);
        // How far that is: a groove along its foot, that fills.
        let bar = Rect::from_center_size(c + vec2(0.0, w * 0.425), vec2(w * 0.56, w * 0.062));
        p.rect_filled(bar.translate(vec2(0.0, w * 0.012)), bar.height() / 2.0, Color32::from_white_alpha(150));
        p.rect_filled(bar, bar.height() / 2.0, Color32::from_rgb(58, 48, 82));
        let k = (self.grudge as f32 / RULES.grudge as f32).clamp(0.0, 1.0);
        if k > 0.0 {
            let on = Rect::from_min_size(bar.min, vec2((bar.width() * k).max(bar.height()), bar.height()));
            p.rect_filled(on, bar.height() / 2.0, Color32::from_rgb(150, 70, 226));
            p.rect_filled(Rect::from_min_max(on.min + vec2(on.height() * 0.4, on.height() * 0.18), pos2(on.right() - on.height() * 0.4, on.top() + on.height() * 0.42)), on.height() * 0.12, Color32::from_rgb(206, 152, 255));
        }
    }

    /// Words in his gold letters, their middle at `mid`: their capitals `high`, or less, so that they're no wider than `room`.
    #[allow(clippy::too_many_arguments)]
    fn painted(&self, p: &Painter, pics: &Pics, text: &str, mid: Pos2, high: f32, room: f32, a: f32) {
        let text = caps(text);
        self.letters.draw(p, &pics.letters, &text, mid, self.letters.fits(&text, high, room), 0.0, ink(Color32::WHITE, a));
    }

    // ------------------------------------------------------------------ himself

    fn himself(&self, p: &Painter, pics: &Pics, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        // A light behind him, so he stands out from the sky.
        let c = mix(Color32::from_rgb(255, 214, 150), SKY, self.storm);
        let at = r.center() + vec2(-r.width() * 0.02, r.height() * 0.14);
        pic(p, pics.fx.id(), uv(bit::SOFT), at, r.size() * vec2(1.25, 1.15), 0.0, light(c, 0.34 + 0.05 * (now as f32 * 1.3).sin()));
        if self.actor.draws(p, r, now, Color32::WHITE) {
            return;
        }
        // (No film here: he stands still, but for his breath.)
        let k = 1.0 + 0.006 * (now as f32 * 1.6).sin();
        let h = r.height() * (1.0 - HIM_TOP / HIM.y);
        let size = vec2(h * 1082.0 / 1264.0, h * k);
        pic(p, pics.zeus.id(), WHOLE, pos2(r.center().x + r.width() * 0.05, r.bottom() - size.y / 2.0), size, 0.0, Color32::WHITE);
    }

    /// What's nearer than he is: the clouds he stands in, and the rain.
    fn near(&self, p: &Painter, pics: &Pics, lay: &Lay, now: f64) {
        let tint = mix(Color32::WHITE, Color32::from_rgb(70, 78, 122), self.storm);
        if let Some(him) = lay.him {
            let w = him.width() * 1.30;
            for (i, (x, y, k, a)) in [(0.62f32, -0.010f32, 1.0f32, 0.96f32), (0.30, 0.020, 0.86, 1.0), (0.92, 0.030, 0.9, 1.0)].into_iter().enumerate() {
                let go = (now as f32 * 0.21 + i as f32 * 2.0).sin() * him.width() * 0.03;
                let at = pos2(him.left() + him.width() * x + go, lay.area.bottom() + him.height() * y);
                pic(p, pics.clouds.id(), cloud_uv(3 - i), at, vec2(w * k, w * k * 0.25), 0.0, ink(tint, a));
            }
        }
        if self.storm > 0.45 {
            self.rain(p, pics, lay.area, now + 3.3, 26, 1.7, 0.20 * (self.storm - 0.45));
        }
    }

    // ------------------------------------------------------------------ what's won

    fn sum(&self, p: &Painter, pics: &Pics, lay: &Lay, _now: f64) {
        // Whatever's flying.
        for f in &self.flights {
            let u = over((self.clock - f.since) as f32, 0.0, f.long);
            let e = u * u * (3.0 - 2.0 * u);
            let mid = f.from + (f.to - f.from) * e + vec2(0.0, -lay.side() * 0.9 * (u * std::f32::consts::PI).sin());
            match f.what {
                Flies::Orb(worth) => {
                    let big = lay.side() * (1.05 - 0.35 * u);
                    let b = ball(worth);
                    pic(p, pics.fx.id(), uv(bit::SOFT), mid, Vec2::splat(big * 2.0), 0.0, light(BALLS[b], 0.8));
                    pic(p, pics.symbols.id(), sym_uv(10 + b), mid, Vec2::splat(big), 0.0, Color32::WHITE);
                    self.worth(p, pics, worth, mid, big, 1.0);
                }
                Flies::Light(c) => {
                    pic(p, pics.fx.id(), uv(bit::SPARK), mid, Vec2::splat(lay.side() * 0.7), 0.0, light(c, 1.0));
                    pic(p, pics.fx.id(), uv(bit::SOFT), mid, Vec2::splat(lay.side() * 0.9), 0.0, light(c, 0.7 * (1.0 - u)));
                }
            }
        }
        let shown = self.chips(self.counted());
        if shown == 0 {
            return;
        }
        let at = lay.sum();
        let high = 128.0 * lay.k;
        // (On a slab of his own marble: the steps are white.)
        let text = commas(shown);
        let more = if self.mult > 1 && self.won > 0 { Some(format!("{}x", self.mult)) } else { None };
        let wide = self.glyphs.wide(&text, high) + more.as_ref().map_or(0.0, |m| self.glyphs.wide(m, high * 0.92) + high * 0.5);
        let plate = Rect::from_center_size(at, vec2(SLAB.around(wide + high * 0.45, high * 1.42), high * 1.42));
        pic(p, pics.fx.id(), uv(bit::SOFT), plate.center() + vec2(0.0, plate.height() * 0.14), plate.size() * vec2(1.14, 1.55), 0.0, ink(Color32::BLACK, 0.55));
        crate::put::note("plate", plate, "");
        SLAB.draw(p, pics.plate.id(), plate, Color32::WHITE);
        // It jumps as it grows.
        let t = (self.clock - self.count.2) as f32;
        let jump = if self.count.1 > self.count.0 { 0.16 * (1.0 - over(t, 0.0, 0.28)) } else { 0.0 };
        let x = at.x - more.as_ref().map_or(0.0, |m| (self.glyphs.wide(m, high * 0.92) + high * 0.5) / 2.0);
        self.glyphs.draw(p, &pics.numbers, &text, pos2(x, at.y), high * (1.0 + jump), Color32::WHITE, |_| (1.0, Vec2::ZERO, 1.0));
        if let Some(m) = more {
            let mx = at.x + wide / 2.0 - self.glyphs.wide(&m, high * 0.92) / 2.0;
            self.glyphs.draw(p, &pics.numbers, &m, pos2(mx, at.y), high * 0.92, Color32::from_rgb(214, 196, 255), |_| (1.0, Vec2::ZERO, 1.0));
        }
    }

    /// Words that come up, and go.
    fn words(&self, p: &Painter, pics: &Pics, lay: &Lay, house: &mut dyn House) {
        for s in &self.says {
            let t = (self.clock - s.since) as f32;
            let big = back(over(t, 0.0, 0.22));
            let sign = SIGNS.iter().position(|x| *x == s.text);
            let (stay, long) = if sign.is_some() { (0.85, 1.2) } else { (0.55, 0.95) };
            let a = 1.0 - over(t, stay, long);
            if a <= 0.0 {
                continue;
            }
            if let Some(i) = sign {
                let r = sign_uv(i);
                let size = art_fit(vec2(r.width() * SHEET.x, r.height() * SHEET.y), vec2(lay.reels.width() * 0.80, lay.reels.height() * 0.30)) * big * s.big.min(1.2);
                pic(p, pics.fx.id(), uv(bit::SOFT), s.at, size * vec2(1.5, 2.6), 0.0, ink(Color32::BLACK, 0.55 * a));
                pic(p, pics.signs.id(), r, s.at, size, 0.0, ink(Color32::WHITE, a));
                continue;
            }
            let at = s.at - vec2(0.0, lay.side() * (0.25 * out(over(t, 0.0, 0.3)) + 0.5 * over(t, 0.45, long)));
            let high = lay.side() * s.big * big;
            if s.text.chars().all(|c| c.is_ascii_digit() || c == ',') {
                self.glyphs.draw(p, &pics.numbers, &s.text, at + vec2(high * 0.05, high * 0.07), high, ink(Color32::BLACK, 0.6 * a), |_| (1.0, Vec2::ZERO, 1.0));
                self.glyphs.draw(p, &pics.numbers, &s.text, at, high, ink(Color32::WHITE, a), |_| (1.0, Vec2::ZERO, 1.0));
            } else {
                p.text(at, Align2::CENTER_CENTER, &s.text, house.font(high, true), ink(s.c, a));
            }
        }
    }

    // ------------------------------------------------------------------ how will the goat sit?

    fn ways(&mut self, ui: &mut Ui, p: &Painter, pics: &Pics, lay: &Lay, now: f64, house: &mut dyn House) {
        let Some(since) = self.choice else { return };
        let area = lay.area;
        let t = (self.clock - since) as f32;
        crate::put::note("over", area, "");
        p.rect_filled(area, 0.0, ink(Color32::from_rgb(8, 8, 26), 0.80 * self.dark));
        // The sign, then the three of them one after another.
        let r = sign_uv(3);
        let size = art_fit(vec2(r.width() * SHEET.x, r.height() * SHEET.y), vec2(area.width() * 0.62, area.height() * 0.140)) * back(over(t, 0.0, 0.3));
        pic(p, pics.signs.id(), r, pos2(area.center().x, area.top() + area.height() * 0.105), size, 0.0, Color32::WHITE);
        let k = (area.width() / 1500.0).min(area.height() / 860.0);
        p.text(pos2(area.center().x, area.top() + area.height() * 0.205), Align2::CENTER_CENTER, "How rude is your goat? Each way is worth the same.", house.font(24.0 * k.max(0.55), false), ink(Color32::from_rgb(226, 222, 244), over(t, 0.15, 0.4)));
        let gap = 34.0 * k;
        let card = vec2(((area.width() * 0.90 - 2.0 * gap) / 3.0).min(400.0 * k), area.height() * 0.70);
        let left = area.center().x - (card.x * 3.0 + gap * 2.0) / 2.0;
        let mut pressed = None;
        for i in 0..3 {
            let up = back(over(t, 0.12 + 0.09 * i as f32, 0.46 + 0.09 * i as f32));
            let mid = pos2(left + card.x / 2.0 + i as f32 * (card.x + gap), area.top() + area.height() * 0.605 + (1.0 - up) * area.height() * 0.5);
            let r = Rect::from_center_size(mid, card);
            let resp = ui.interact(r, ui.id().with(("zeus-way", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let hot = ui.ctx().animate_bool_with_time(ui.id().with(("zeus-way-hot", i)), resp.hovered() && self.picked.is_none(), 0.12);
            let (mut big, mut a) = (1.0 + 0.03 * hot, 1.0);
            if let Some((way, at)) = self.picked {
                let u = over((self.clock - at) as f32, 0.0, 0.5);
                if way == i { big = 1.0 + 0.10 * back(u) } else { a = 1.0 - out(u) }
            }
            if a > 0.02 {
                self.way(p, pics, Rect::from_center_size(mid, card * big), i, k, if self.picked.is_some_and(|x| x.0 == i) { 1.0 } else { hot }, a, now, house);
            }
            if resp.clicked() && t > 0.35 {
                pressed = Some(i);
            }
        }
        if let Some(i) = pressed {
            self.sits(i, house);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn way(&self, p: &Painter, pics: &Pics, r: Rect, i: usize, k: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        let glow = [Color32::from_rgb(120, 200, 255), ROYAL, Color32::from_rgb(255, 120, 110)][i];
        leaf(p, pics.fx.id(), r, k, Color32::from_rgb(8, 6, 45), GOLD, glow, hot, a);
        // The goat, in a light of its own.
        let goat = vec2(732.0, 1100.0);
        let size = art_fit(goat, vec2(r.width() * 0.92, r.height() * 0.62));
        let at = pos2(r.center().x, r.top() + r.height() * 0.335 + 2.0 * (now as f32 * 1.4 + i as f32).sin() * k);
        pic(&p.with_clip_rect(r.shrink(4.0 * k).intersect(p.clip_rect())), pics.fx.id(), uv(bit::RAYS), at, Vec2::splat(r.width() * 1.5), now as f32 * 0.12, light(glow, 0.20 * a));
        pic(p, pics.goats.id(), Rect::from_min_size(pos2(i as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)), at, size * (1.0 + 0.03 * hot), 0.0, ink(Color32::WHITE, a));
        let (spins, bursts, ..) = RULES.seats[i];
        // What it's called, on his own plate; what it gives; what the pile starts at; and how it feels, where there's room for that. (As on the other machines' cards: `Kit::way`.)
        let (z, soft) = (k.max(0.55), ink(Color32::from_rgb(214, 210, 236), a));
        let (on, count, lines) = on_card(r, z);
        crate::put::note("plate", on, "");
        SLAB.draw(p, pics.plate.id(), on, ink(Color32::WHITE, a));
        let face = SLAB.face(on);
        let name = caps(WAYS[i].0);
        self.letters.draw(p, &pics.letters, &name, face.center(), self.letters.fits(&name, face.height() * 0.60, face.width() * 0.95), 0.0, ink(Color32::WHITE, a));
        told(p, (&self.glyphs, &pics.numbers), (&self.letters, &pics.letters), &format!("{spins} spins"), pos2(r.center().x, r.top() + r.height() * count), 47.0 * z, r.width() * 0.88, a);
        let how = match (level(&RULES, 1, bursts), self.piles[i]) {
            (_, 0) => "The pile starts empty".to_string(),
            (_, n) => format!("The pile starts at {n}x"),
        };
        says_on(p, r, z, count, &lines, [how.as_str(), WAYS[i].1], soft, house);
        // How wild it is: as many bolts of three.
        for j in 0..3 {
            let at = pos2(r.center().x + (j as f32 - 1.0) * 38.0 * z, r.top() + r.height() * 0.925);
            let c = if j <= i { ink(Color32::WHITE, a) } else { ink(Color32::from_rgb(70, 70, 110), 0.7 * a) };
            pic(p, pics.symbols.id(), sym_uv(14), at, Vec2::splat(40.0 * z), 0.0, c);
        }
    }

    // ------------------------------------------------------------------ a big win

    fn party_shows(&mut self, ui: &mut Ui, p: &Painter, pics: &Pics, lay: &Lay, now: f64) {
        let Some(party) = &self.party else { return };
        let area = lay.area;
        let t = (self.clock - party.since) as f32;
        let u = if party.done.is_some() { 1.0 } else { over(t, 0.0, party.long) };
        // (Slow, then faster and faster, then it settles.)
        let shown = (party.to as f64 * smooth(u.powf(1.35), 0.0, 1.0) as f64) as u64;
        let level = if party.done.is_some() { party.level } else { self.level_of(shown).max(1).min(party.level) };
        let a = self.dark * party.done.map_or(1.0, |d| 1.0 - over((self.clock - d) as f32, 2.0, 2.4));
        p.rect_filled(area, 0.0, ink(Color32::from_rgb(10, 8, 28), 0.74 * a));
        let c = area.center() - vec2(0.0, area.height() * 0.04);
        let tint = [GOLD, GOLD, SKY, ROYAL, Color32::from_rgb(170, 220, 255), Color32::from_rgb(255, 120, 110)][level];
        let cheers = if level > 0 { 1.0 } else { 0.35 };
        for (k, s, b) in [(1.0f32, 1.5f32, 0.50f32 * cheers), (-0.6, 1.1, 0.35 * cheers)] {
            pic(p, pics.fx.id(), uv(bit::RAYS), c, Vec2::splat(area.width().max(area.height()) * s), now as f32 * 0.22 * k, light(tint, b * a));
        }
        pic(p, pics.fx.id(), uv(bit::SOFT), c, area.size() * vec2(1.0, 1.1), 0.0, light(tint, 0.30 * a));
        self.coins(p, pics, area, now, level, t, a);
        // Its name, which comes in anew at each step up.
        let pop = back(over(t, 0.0, 0.35));
        if level > 0 {
            let r = self.titles[level - 1];
            let size = art_fit(vec2(r.width() * 1508.0, r.height() * 1752.0), vec2(area.width() * 0.66, area.height() * 0.32));
            let pulse = 1.0 + 0.015 * (now as f32 * 5.0).sin();
            pic(p, pics.titles.id(), r, c - vec2(0.0, area.height() * 0.15), size * pulse * pop, 0.0, ink(Color32::WHITE, a));
        } else {
            // No more than was paid for the seat: the goat's home, and what it's brought.
            let size = art_fit(vec2(732.0, 1100.0), vec2(area.width() * 0.34, area.height() * 0.44)) * pop;
            let way = self.sat.min(2) as f32;
            pic(p, pics.goats.id(), Rect::from_min_size(pos2(way / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)), c - vec2(0.0, area.height() * 0.20), size, 0.03 * (now as f32 * 1.7).sin(), ink(Color32::WHITE, a));
            let big = (area.height() * 0.050).min(area.width() * 0.045);
            self.painted(p, pics, "Your goat got away with", c + vec2(0.0, area.height() * 0.055), big * 0.76, area.width() * 0.90, a * over(t, 0.1, 0.4));
        }
        let text = commas(self.chips(shown));
        let high = (area.height() * 0.17).min(area.width() * 0.80 / (self.glyphs.wide(&commas(self.chips(party.to)), 1.0)).max(1.0));
        let at = c + vec2(0.0, area.height() * 0.17);
        let up = if party.done.is_some() { 1.0 } else { 1.0 + 0.02 * (now as f32 * 26.0).sin() };
        self.glyphs.draw(p, &pics.numbers, &text, at + vec2(high * 0.04, high * 0.06), high * up, ink(Color32::BLACK, 0.6 * a), |_| (1.0, Vec2::ZERO, 1.0));
        self.glyphs.draw(p, &pics.numbers, &text, at, high * up, ink(Color32::WHITE, a), |_| (1.0, Vec2::ZERO, 1.0));
        let x = format!("{}x", if shown >= 10_000 { commas(shown / 100) } else { format!("{}.{}", shown / 100, shown % 100 / 10) });
        self.glyphs.draw(p, &pics.numbers, &x, at + vec2(0.0, high * 0.92), high * 0.42, ink(Color32::from_rgb(222, 208, 255), a), |_| (1.0, Vec2::ZERO, 1.0));
        if ui.interact(area, ui.id().with("zeus-party"), Sense::click()).clicked() {
            self.hurries();
        }
    }

    /// Coins going up from below, and down again.
    fn coins(&self, p: &Painter, pics: &Pics, area: Rect, now: f64, level: usize, t: f32, a: f32) {
        let mut m = Mesh::with_texture(pics.fx.id());
        let n = [0, 26, 44, 64, 90, 120][level];
        for i in 0..n as u64 {
            let every = 1.7 + 0.9 * hash(i, 60);
            let at = t - hash(i, 61) * every;
            if at < 0.0 {
                continue;
            }
            let round = (at / every) as u64;
            let u = at % every;
            let side = if hash(i, 62) < 0.5 { 0.0 } else { 1.0 };
            let x0 = area.left() + area.width() * side;
            let vx = (0.18 + 0.62 * hash(i, 63 + round)) * area.width() * if side < 0.5 { 1.0 } else { -1.0 } * 0.62;
            let vy = -(1.15 + 0.55 * hash(i, 64 + round)) * area.height();
            let pos = pos2(x0 + vx * u, area.bottom() + 20.0 + vy * u + 0.5 * 1.55 * area.height() * u * u);
            if pos.y > area.bottom() + 40.0 {
                continue;
            }
            let big = area.height() * (0.030 + 0.022 * hash(i, 65));
            // (It turns over as it goes: thin when it's on its edge, and it catches the light flat on.)
            let spin = (now as f32 * (7.0 + 5.0 * hash(i, 66)) + i as f32).cos();
            let size = vec2(big * spin.abs().max(0.14), big);
            let turn = 0.5 * hash(i, 67) - 0.25;
            quad(&mut m, uv(bit::DOT), pos, size * 1.12, turn, ink(Color32::from_rgb(150, 92, 20), a));
            quad(&mut m, uv(bit::DOT), pos, size, turn, ink(mix(Color32::from_rgb(232, 168, 44), Color32::from_rgb(255, 238, 160), (spin.abs() - 0.6).max(0.0) * 2.0), a));
            quad(&mut m, uv(bit::HOOP), pos, size * 0.94, turn, ink(Color32::from_rgb(190, 126, 30), 0.8 * a));
        }
        if !m.is_empty() {
            p.add(Shape::mesh(m));
        }
    }
}

/// As big as fits in `room`, in its own shape.
fn art_fit(size: Vec2, room: Vec2) -> Vec2 {
    size * (room.x / size.x).min(room.y / size.y).max(0.0)
}

/// The four clouds, one over another in their picture.
fn cloud_uv(i: usize) -> Rect {
    let rows = [(0.035, 0.245), (0.270, 0.490), (0.510, 0.730), (0.755, 0.965)];
    let (a, b) = rows[i % 4];
    Rect::from_min_max(pos2(0.04, a), pos2(0.96, b))
}

/// The signs' own picture, and where each is in it.
const SHEET: Vec2 = Vec2 { x: 1508.0, y: 1437.0 };
fn sign_uv(i: usize) -> Rect {
    static ALL: std::sync::OnceLock<Vec<Rect>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let v: serde_json::Value = serde_json::from_str(include_str!("../../assets/zeus/signs.json")).expect("the signs' list");
        let f = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0) as f32;
        let (w, h) = (f(&v["size"][0]), f(&v["size"][1]));
        v["rows"].as_array().expect("the signs").iter().map(|r| Rect::from_min_size(pos2(f(&r[0]) / w, f(&r[1]) / h), vec2(f(&r[2]) / w, f(&r[3]) / h))).collect()
    })[i]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The clouds go by slowly, and as slowly while his storm grows, however long he's been looked at. (They were thrown about by it: where they were was the time times a speed that changed.)
    #[test]
    fn the_clouds_take_their_time() {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(1290.0, 784.0));
        for i in 0..CLOUDS.len() {
            let (mut storm, mut blows, mut was) = (0.0f32, 9_000.0f64, None::<f32>);
            for frame in 0..3_600 {
                let to = if frame < 1_200 { 0.0 } else if frame < 2_400 { 1.0 } else { 0.1 };
                storm += (to - storm) * (1.0 - (-3.2f32 / 60.0).exp());
                blows += ((1.0 + 0.8 * storm) / 60.0) as f64;
                let x = cloud_at(i, area, blows);
                // (It begins again on the left once it's gone by on the right: out of sight both times.)
                let w = area.width() * CLOUDS[i].1;
                if let Some(w0) = was {
                    let gone = x - w0;
                    assert!((0.0..=10.0 / 60.0).contains(&gone) || (gone < 0.0 && w0 > area.right() + w / 2.0 - 1.0 && x < area.left() - w / 2.0 + 1.0), "cloud {i}: {gone} points in a frame");
                }
                was = Some(x);
            }
        }
    }

    /// They're behind the columns and the floor: only where there's sky are they drawn.
    #[test]
    fn the_clouds_go_by_behind_the_columns() {
        let within = |x: f32, y: f32| OPEN.iter().any(|o| (0..o.len()).all(|i| {
            let ((ax, ay), (bx, by)) = (o[i], o[(i + 1) % o.len()]);
            (bx - ax) * (y - ay) - (by - ay) * (x - ax) >= 0.0
        }));
        for (n, o) in OPEN.iter().enumerate() {
            for i in 0..o.len() {
                let (a, b, c) = (o[i], o[(i + 1) % o.len()], o[(i + 2) % o.len()]);
                assert!((b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0) > 0.0, "{n} goes round to the right, with no dent at {i}");
            }
        }
        for y in [0.20, 0.30, 0.40, 0.50, 0.60] {
            for (from, to) in [(0.0, 0.055), (0.097, 0.136), (0.864, 0.903), (0.945, 1.0)] {
                for x in 0..=20 {
                    let x = from + (to - from) * x as f32 / 20.0;
                    assert!(!within(x, y), "a column at {x}, {y}");
                }
            }
            for x in [0.075, 0.2, 0.5, 0.8, 0.925] {
                assert!(within(x, y), "sky at {x}, {y}");
            }
        }
        assert!((0..=50).all(|x| !within(x as f32 / 50.0, 0.66)), "the floor");
    }
}
