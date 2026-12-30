//! Double Trouble, as it's seen: a witch's kitchen, four jars on the beam over her reels, and a cauldron with her number on it.
//!
//! What it has in common with the other machines is in `kit.rs`; what's here is its own: what's in the jars, how one's poured out, what each potion does, and midnight.

use std::collections::VecDeque;

use egui::epaint::Vertex;
use egui::{Color32, Context, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::double::{BAT, BLUE, Beat, CELLS, GREEN, HAT, JARS, Jars, POT, PURPLE, Places, RED, REELS, ROWS, RULES, SMALL, Win, unpack};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{self, WHOLE, back, cover, goes, ink, light, mix, out, over, pic, pic4, quad, shines, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, glassy, uv};
use crate::kit::{BLINK, Cue, Board, Cell, Doing, Flies, Flight, Kit, Lay, Look, NOTHING, Place, Scene, climb, fits, hash, lets_go, simmers, sixteenth};
use crate::num::commas;
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "plate" => kept("double/plate.webp"),
        "letters" => kept("double/letters.webp"),
        "symbols" => kept("double/symbols.webp"),
        "numbers" => kept("double/numbers.webp"),
        "titles" => kept("double/titles.webp"),
        "signs" => kept("double/signs.webp"),
        "frame" => kept("double/frame.webp"),
        "logo" => kept("double/logo.webp"),
        "ways" => kept("double/ways.webp"),
        "jar" => kept("double/jar.webp"),
        "pot" => kept("double/pot.webp"),
        "back" => kept("double/back.webp"),
        "back2" => kept("double/back2.webp"),
        "him" => kept("double/him.webp"),
        _ => return None,
    })
}

/// Its film.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("double/him.mp4"))
}

include!("../assets/double/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 206, 96);
/// What's in her cauldron.
const SLIME: Color32 = Color32::from_rgb(132, 240, 66);
const VIOLET: Color32 = Color32::from_rgb(178, 104, 255);
const EMBER: Color32 = Color32::from_rgb(255, 138, 52);
const MOONLIGHT: Color32 = Color32::from_rgb(150, 160, 255);
const NIGHT: Color32 = Color32::from_rgb(24, 14, 34);

/// The two lights of each thing on the reels: what it breaks into.
const GLOWS: [[Color32; 2]; 10] = [
    [Color32::from_rgb(120, 92, 150), Color32::from_rgb(255, 200, 72)],
    [Color32::from_rgb(214, 150, 40), Color32::from_rgb(255, 222, 124)],
    [Color32::from_rgb(228, 104, 24), Color32::from_rgb(255, 176, 72)],
    [Color32::from_rgb(196, 182, 150), Color32::from_rgb(246, 236, 208)],
    [Color32::from_rgb(206, 36, 36), Color32::from_rgb(255, 112, 96)],
    [Color32::from_rgb(70, 150, 40), Color32::from_rgb(150, 232, 90)],
    [Color32::from_rgb(52, 110, 220), Color32::from_rgb(130, 196, 255)],
    [Color32::from_rgb(96, 62, 140), Color32::from_rgb(186, 140, 240)],
    [Color32::from_rgb(104, 60, 170), Color32::from_rgb(200, 144, 255)],
    [Color32::from_rgb(70, 96, 60), SLIME],
];

/// Each potion's colours: where it's deep, and where there's light in it.
const POTIONS: [[Color32; 2]; JARS] = [
    [Color32::from_rgb(142, 10, 24), Color32::from_rgb(255, 78, 66)],
    [Color32::from_rgb(14, 104, 30), Color32::from_rgb(104, 238, 88)],
    [Color32::from_rgb(16, 58, 176), Color32::from_rgb(96, 188, 255)],
    [Color32::from_rgb(78, 18, 146), Color32::from_rgb(202, 112, 255)],
];

/// The bottles in the sheet, from red on.
const BOTTLE: usize = 10;
const STARS: usize = 15;

include!("../assets/double/plate.rs");

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 2014.0, y: 1488.0 },
    window: Rect { min: Pos2 { x: 197.0, y: 395.0 }, max: Pos2 { x: 1817.0, y: 1361.0 } },
    cols: REELS,
    rows: ROWS,
    sum: Pos2 { x: 1007.0, y: 1420.0 },
    meter: Rect { min: Pos2 { x: 80.0, y: 1372.0 }, max: Pos2 { x: 590.0, y: 1478.0 } },
    him: Vec2 { x: 720.0, y: 1092.0 },
    top: 173.0,
    ends: 0.85,
    lap: 40.0,
    tall: 0.70,
    left: false,
};

/// The jars on the beam: where the middle of each is, how wide they are, and where their feet are.
const SHELF: [f32; JARS] = [607.0, 877.0, 1137.0, 1407.0];
const JAR: f32 = 226.0;
const FEET: f32 = 322.0;
/// A jar's own picture: how big it is, where the middle of its round is and how far that goes, and where its mouth is.
const GLASS: Vec2 = Vec2 { x: 374.0, y: 492.0 };
const ROUND: Pos2 = Pos2 { x: 187.0, y: 306.0 };
const INSIDE: f32 = 166.0;
const MOUTH: f32 = 26.0;

/// The cauldron's: how big it is, where what's in it is seen, and where her number goes.
const KETTLE: Vec2 = Vec2 { x: 521.0, y: 585.0 };
const BREW: Pos2 = Pos2 { x: 260.0, y: 190.0 };
const BELLY: Pos2 = Pos2 { x: 262.0, y: 396.0 };

/// What she does: she throws, and she laughs.
const SPELL: usize = 0;
const CACKLE: usize = 1;

/// How a potion's poured (in seconds, as it's played: it all goes faster at midnight): it flies over, is tipped, runs out, and flies home; the number doubles; and what she throws gets there.
const OVER: f32 = 0.56;
const TIPPED: f32 = 0.76;
const EMPTY: f32 = 1.16;
const HOME: f32 = 1.90;
const DOUBLES: f32 = 0.98;
const AGAIN: f32 = 1.24;
const THROWN: f32 = 1.70;
const FASTER: f32 = 1.35;

/// The three ways through midnight, as they're said.
const WAYS: [(&str, &str); 3] = [("Stir it slowly", "Long, and the wildest."), ("By the book", "A bit of both."), ("All at once", "Short, and the steadiest.")];

/// One that's being poured out.
struct Pours {
    jar: usize,
    since: f64,
    fast: f32,
    /// How full it was.
    full: f32,
}

/// One of the small things on its way to its jar.
struct Drop {
    jar: usize,
    at: f64,
}

pub struct Double {
    board: Board,
    /// How much is in each jar, as it's said; how full it looks, on its way there; and when something last fell in.
    count: Jars,
    level: [f32; JARS],
    dropped: [f64; JARS],
    drops: Vec<Drop>,
    /// What there is in them once all that's on its way is there.
    to: Jars,
    pours: Vec<Pours>,
    /// Her number: from what, to what, since when, for how long; and what it'll be, then.
    number: (u32, u32, f64, f32),
    soon: Option<(u32, f64)>,
    /// What was last poured into the cauldron, and when: it's that colour for a while.
    brew: (usize, f64),
    /// How hard it boils.
    boils: f32,
    /// What's winning just now, since when.
    wins: (Vec<Win>, f64),
    /// What the machine kept for me, as it was last looked at, and how it's played.
    kept: (u64, u8),
    /// Which spin of midnight it is, of how many, and since when.
    night: Option<(u32, u32)>,
    spun: f64,
    /// It's being asked how it begins: whether it's boiling.
    asked: Option<bool>,
    /// How much of midnight there is, as it's seen.
    deep: f32,
    /// When what's being shown is over, where that hangs on what falls.
    until: f64,
}

/// How much of her picture's width she takes up at midnight, with her arms out: from there, to there; how far down it her hat begins; and how far off the page's foot it is as she floats.
const FLOATS: (f32, f32) = (0.020, 0.935);
const HAT_AT: f32 = 0.02;
const RISES: f32 = 0.055;
/// The least the frame is of what it could be, for her to be there (as in `kit.rs`).
const LEAST: f32 = 0.76;

/// At midnight she wants more room than she has by day, and the frame gives it to her: it's all a bit further off then. (Her skirts hung over the last reel.)
fn by_night(area: Rect, day: &Lay) -> Lay {
    let Some(him) = day.him else { return *day };
    let (w, needs, upto) = (area.width(), FLOATS.1 - FLOATS.0, PLACE.lap + PLACE.window.right());
    let most = (area.height() * 0.99 / PLACE.frame.y).min(w / PLACE.frame.x);
    let wide = (him.width() * 0.95).min((w - most * LEAST * upto) / needs);
    let k = ((w - wide * needs) / upto).min(day.k);
    let x = area.left() + ((w - upto * k - wide * needs) / 2.0).max(0.0);
    let frame = Rect::from_min_size(pos2(x, area.bottom() - PLACE.frame.y * k), PLACE.frame * k);
    let on = |r: Rect| Rect::from_min_max(frame.min + r.min.to_vec2() * k, frame.min + r.max.to_vec2() * k);
    let reels = on(PLACE.window);
    let tall = wide * PLACE.him.y / PLACE.him.x;
    let her = Rect::from_min_size(pos2(reels.right() + PLACE.lap * k - wide * FLOATS.0, area.bottom() - tall * (1.0 + RISES)), vec2(wide, tall));
    Lay { frame, reels, cell: vec2(reels.width() / REELS as f32, reels.height() / ROWS as f32), him: Some(her), k, sum: frame.min + PLACE.sum.to_vec2() * k, meter: on(PLACE.meter), along: [frame.left(), frame.right()], ..*day }
}

/// Between those two.
fn between(a: &Lay, b: &Lay, u: f32) -> Lay {
    let v = |a: Vec2, b: Vec2| a + (b - a) * u;
    let r = |a: Rect, b: Rect| Rect::from_min_max(a.min + (b.min - a.min) * u, a.max + (b.max - a.max) * u);
    Lay { frame: r(a.frame, b.frame), reels: r(a.reels, b.reels), cell: v(a.cell, b.cell), him: a.him.zip(b.him).map(|(a, b)| r(a, b)), k: a.k + (b.k - a.k) * u, sum: a.sum + (b.sum - a.sum) * u, meter: r(a.meter, b.meter), along: [0, 1].map(|i| a.along[i] + (b.along[i] - a.along[i]) * u), ..*a }
}

fn each(at: Places) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |i| at & (1 << i) != 0)
}

/// The middle of these.
fn middle(lay: &Lay, at: Places) -> Pos2 {
    let n = at.count_ones().max(1) as f32;
    (each(at).map(|i| lay.at(i).to_vec2()).fold(Vec2::ZERO, |a, b| a + b) / n).to_pos2()
}

/// A place in the frame's picture, on the page.
fn on(lay: &Lay, x: f32, y: f32) -> Pos2 {
    lay.frame.min + vec2(x, y) * lay.k
}

/// The middle of a jar's round, as it stands on the beam, and how wide the jar is.
fn stands(lay: &Lay, j: usize) -> (Pos2, f32) {
    (on(lay, SHELF[j], FEET - (GLASS.y - ROUND.y) / GLASS.x * JAR), JAR * lay.k)
}

/// Where a jar's mouth is: the middle of its round there, so wide, turned by that.
fn mouth(at: Pos2, wide: f32, turn: f32) -> Pos2 {
    let up = (ROUND.y - MOUTH) / GLASS.x * wide;
    at + vec2(up * turn.sin(), -up * turn.cos())
}

/// How many bubbles the brew has (a good third of them quiet at any time).
const BUBBLES: u64 = 9;

/// One of them, if it's there: it swells where it is, lets go, drifts up and pops. Where it is from the middle of the brew, and how big (in the dots of the cauldron's picture), and how much of it there is.
fn bubble(air: f64, i: u64) -> Option<(Vec2, Vec2, f32)> {
    let (n, u) = simmers(air, i, (7.0, 11.0))?;
    let x = (hash(n, 83) - 0.5) * 290.0;
    let (swells, up, pops) = (smooth(u, 0.0, 0.30), lets_go(u, 0.24), over(u, 0.95, 1.0));
    // (It comes up through the brew: further back or nearer by, but not out of the iron.)
    let y = -6.0 + 34.0 * hash(n, 86) * (1.0 - (x / 165.0).powi(2)).max(0.0);
    let at = vec2(x + 9.0 * up * (air as f32 * 0.8 + i as f32).sin(), y - up * (62.0 + 58.0 * hash(n, 84)));
    let big = (17.0 + 23.0 * hash(n, 85)) * (0.25 + 0.75 * swells) * (1.0 + 0.35 * pops);
    // (Half of it's still in the brew as it swells.)
    Some((at, vec2(big, big * (0.60 + 0.40 * smooth(u, 0.12, 0.36))), over(u, 0.0, 0.10) * (1.0 - pops)))
}

/// The cauldron: before her feet, or (with nobody there) in the frame's corner, where it hides nothing.
fn kettle(lay: &Lay) -> Rect {
    let (x, wide) = if lay.him.is_some() { (2_062.0, 520.0) } else { (1_893.0, 226.0) };
    let size = vec2(wide, wide * KETTLE.y / KETTLE.x) * lay.k;
    let foot = pos2(on(lay, x, 0.0).x, lay.frame.bottom() - 4.0 * lay.k);
    Rect::from_min_size(pos2(foot.x - size.x / 2.0, foot.y - size.y), size)
}

/// A place in the cauldron's picture, on the page.
fn in_kettle(lay: &Lay, at: Pos2) -> Pos2 {
    let r = kettle(lay);
    r.min + at.to_vec2() * (r.width() / KETTLE.x)
}

/// How much of the way a jar's gone to where it's poured from, where that is, and how far it's turned.
fn flies(lay: &Lay, j: usize, u: f32) -> (Pos2, f32, f32) {
    let ((home, wide), big) = (stands(lay, j), if lay.him.is_some() { 1.16 } else { 0.80 });
    // (Further and further over, as there's less and less in it.)
    let tipped = (1.80 * smooth(u, OVER - 0.02, TIPPED) + 0.72 * smooth(u, TIPPED, EMPTY)) * (1.0 - smooth(u, EMPTY, EMPTY + 0.24));
    // (Its mouth is over the brew as it runs out, however wide the page is.)
    let brew = in_kettle(lay, BREW);
    let from = brew + vec2(-34.0, -178.0) * lay.k * big / 1.16;
    let there = from - (mouth(Pos2::ZERO, wide * big, 1.98) - Pos2::ZERO);
    let (go, come) = (smooth(u, 0.0, OVER), smooth(u, EMPTY + 0.10, HOME));
    let k = go * (1.0 - come);
    let arch = (k * std::f32::consts::PI).sin() * 120.0 * lay.k;
    let at = home + (there - home) * k - vec2(0.0, arch);
    // (It leans into the way it goes.)
    let lean = 0.16 * (smooth(u, 0.0, 0.15) * (1.0 - smooth(u, 0.35, OVER)) - smooth(u, EMPTY + 0.2, EMPTY + 0.35) * (1.0 - smooth(u, HOME - 0.25, HOME)));
    (at, wide * (1.0 + (big - 1.0) * k), tipped + lean)
}

/// How high up it stands in a round glass that's so full (from the middle down, in parts of how far that goes).
fn level(full: f32) -> f32 {
    0.97 - 1.74 * full.min(1.0)
}

/// What's in a round glass: so full, its top level whichever way the glass is turned, and never quite still.
fn liquid(p: &Painter, c: Pos2, r: f32, full: f32, [deep, lit]: [Color32; 2], now: f32, wild: f32) {
    if full <= 0.004 {
        return;
    }
    const N: usize = 30;
    let top = c.y + r * level(full);
    // (Its edges go out over a dot of the screen: a mesh by itself ends in steps.)
    let soft = 1.2 / p.ctx().pixels_per_point();
    let tilt = 0.10 * wild * (now * 11.0).sin() + 0.012 * (now * 1.7).sin();
    let mut m = Mesh::default();
    let dot = |m: &mut Mesh, pos: Pos2, color: Color32| m.vertices.push(Vertex { pos, uv: pos2(0.0, 0.0), color });
    for i in 0..=N {
        let x = r * ((i as f32 / N as f32) * std::f32::consts::PI).cos() * -1.0;
        let half = (r * r - x * x).max(0.0).sqrt();
        let foot = c.y + half;
        let head = (top + x * tilt).max(c.y - half).min(foot);
        dot(&mut m, pos2(c.x + x, head), mix(deep, lit, 0.62));
        dot(&mut m, pos2(c.x + x, foot), mix(deep, Color32::BLACK, 0.18));
        let away = vec2(x, half) / r;
        dot(&mut m, pos2(c.x + x, foot) + away * soft, Color32::TRANSPARENT);
        if i > 0 {
            let n = i as u32 * 3;
            m.indices.extend_from_slice(&[n - 3, n - 2, n, n, n - 2, n + 1, n - 2, n - 1, n + 1, n + 1, n - 1, n + 2]);
        }
    }
    // Its top, seen from a little over it.
    let half = (r * r - (top - c.y).powi(2)).max(0.0).sqrt() * 0.985;
    let first = m.vertices.len() as u32;
    dot(&mut m, pos2(c.x, top), mix(lit, Color32::WHITE, 0.30));
    for i in 0..=N {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        let v = vec2(a.cos() * half, a.sin() * half * 0.17);
        let at = pos2(c.x + v.x, top + v.y + v.x * tilt);
        dot(&mut m, at, mix(lit, Color32::WHITE, 0.10 + 0.25 * (a.sin() * -0.5 + 0.5)));
        dot(&mut m, at + vec2(a.cos() * 0.5, a.sin()) * soft, Color32::TRANSPARENT);
        if i > 0 {
            let n = first + 1 + i as u32 * 2;
            m.indices.extend_from_slice(&[first, n - 2, n, n - 2, n - 1, n, n, n - 1, n + 1]);
        }
    }
    p.add(Shape::mesh(m));
}

impl Double {
    /// What a jar holds, as it's played just now.
    fn holds(&self, k: &Kit) -> u32 {
        RULES.jar[if self.night.is_some() { 2 } else { usize::from(k.play == 1) }]
    }

    /// Her number as it's shown.
    fn shows(&self, clock: f64) -> u32 {
        let (a, b, since, long) = self.number;
        let u = ((clock - since) as f32 / long.max(0.001)).clamp(0.0, 1.0);
        if u >= 1.0 { b } else { a + ((b as f64 - a as f64) * u as f64) as u32 }
    }

    /// It goes to that, in so long.
    fn goes(&mut self, clock: f64, to: u32, long: f32) {
        self.number = (self.shows(clock), to, clock, long);
    }

    /// Whatever's still on its way is there.
    fn settles(&mut self, clock: f64) {
        if let Some((n, _)) = self.soon.take() {
            self.goes(clock, n, 0.0);
        }
        self.drops.clear();
        self.count = self.to;
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        pyr_poker::casino::show::double::pack(&self.to)
    }

    /// The jars are as the machine kept them for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = (k.kept, k.play);
        self.to = unpack(k.kept).unwrap_or_default();
        self.settles(k.clock);
    }

    /// What's thrown lights up where it lands.
    fn lands(&self, k: &mut Kit, i: usize, c: [Color32; 2], now: f64, lay: &Lay) {
        let (at, side) = (lay.at(i), lay.side());
        k.fx.add(Bit { at, size: (side * 0.5, side * 1.7), born: now, life: 0.4, cell: bit::RING, c: c[1], a: 0.9, layer: Layer::Board, ..Default::default() });
        k.fx.add(Bit { at, size: (side * 1.9, side * 0.9), born: now, life: 0.35, cell: bit::SOFT, c: c[1], a: 0.7, layer: Layer::Under, ..Default::default() });
        k.fx.sparks(now, at, 9, side * 4.0, side * 0.14, mix(c[1], Color32::WHITE, 0.25), 0.6, Layer::Board);
    }

    // ------------------------------------------------------------------ how it's drawn

    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d) = (lay.area, smooth(self.deep, 0.0, 1.0));
        let (Some(fx), Some(by_day)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let t = now as f32;
        let r = Rect::from_center_size(area.center() + vec2(0.0, area.height() * 0.015 * d), area.size() * (1.03 + 0.045 * d)).translate(hall + vec2((now * 0.11).sin() as f32 * area.width() * 0.006, (now * 0.083).cos() as f32 * area.height() * 0.005));
        let part = cover(vec2(16.0, 9.0), r, (0.5, 0.5));
        // (Where something in the room's picture is, on the page.)
        let at = |x: f32, y: f32| r.min + r.size() * (vec2(x, y) - part.min.to_vec2()) / part.size();
        let tall = r.height() / part.height();
        if d < 1.0 {
            pic(p, by_day.id(), part, r.center(), r.size(), 0.0, Color32::WHITE);
        }
        if let Some(b) = (d > 0.0).then(|| k.art.here("back2", How::AsItIs)).flatten() {
            pic(p, b.id(), part, r.center(), r.size(), 0.0, ink(Color32::WHITE, d));
        }
        // The fire in the grate, and the lanterns.
        let fire = 0.42 + 0.10 * (t * 7.3).sin() + 0.06 * (t * 17.1).sin();
        pic(p, fx.id(), uv(bit::SOFT), at(0.100, 0.755), Vec2::splat(tall * 0.62), 0.0, light(SLIME, fire * 0.75));
        for (i, (x, y)) in [(0.327f32, 0.280f32), (0.816, 0.184)].into_iter().enumerate() {
            let a = 0.34 + 0.08 * (t * (5.0 + i as f32)).sin() + 0.05 * (t * 13.0 + i as f32 * 2.0).sin();
            pic(p, fx.id(), uv(bit::SOFT), at(x, y), Vec2::splat(tall * 0.30), 0.0, light(Color32::from_rgb(255, 186, 92), a));
        }
        // The candles, each in a time of its own: gold ones, and violet at midnight.
        for (i, (x, y)) in [(0.051f32, 0.405f32), (0.155, 0.435), (0.171, 0.462), (0.122, 0.185), (0.198, 0.250), (0.185, 0.752), (0.883, 0.387), (0.821, 0.270), (0.810, 0.592), (0.734, 0.577), (0.848, 0.815), (0.826, 0.838), (0.962, 0.553)].into_iter().enumerate() {
            let a = 0.30 + 0.09 * (t * (6.0 + 1.3 * hash(i as u64, 11)) + i as f32).sin() + 0.05 * (t * 15.0 + i as f32 * 1.7).sin();
            pic(p, fx.id(), uv(bit::SOFT), at(x, y), Vec2::splat(tall * 0.13), 0.0, light(mix(Color32::from_rgb(255, 190, 96), VIOLET, d), a));
        }
        // The moon's light comes in at the window.
        let moon = 0.16 + 0.05 * (t * 0.7).sin() + 0.24 * d;
        pic(p, fx.id(), uv(bit::SOFT), at(0.5, 0.24), Vec2::splat(tall * 0.75), 0.0, light(MOONLIGHT, moon));
        // Dust in the air; at midnight it goes up, and it's violet and green.
        let mut m = Mesh::with_texture(fx.id());
        let air = k.airs.go("dust", now, 1.0 + 1.6 * d as f64);
        for i in 0..(34 + (56.0 * d) as u64) {
            let u = (air * (0.016 + 0.03 * hash(i, 1) as f64) + hash(i, 2) as f64).fract() as f32;
            let x = area.left() + area.width() * (hash(i, 3) + 0.03 * (t * 0.5 + i as f32).sin());
            let y = area.bottom() - area.height() * u * 1.05;
            let a = (0.5 + 0.5 * (t * 1.9 + i as f32 * 2.1).sin()) * (1.0 - u) * (0.45 + 0.5 * d);
            let c = mix(if i % 4 == 0 { SLIME } else { Color32::from_rgb(255, 214, 140) }, if i % 3 == 0 { SLIME } else { VIOLET }, d);
            quad(&mut m, uv(bit::SPARK), pos2(x, y), Vec2::splat(area.height() * (0.007 + 0.013 * hash(i, 4))), 0.0, light(c, a));
        }
        p.add(Shape::mesh(m));
    }

    /// The board behind the reels, and what's on it.
    fn reels(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(white)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        let (r, side, clock, d, t) = (lay.reels, lay.side(), k.clock, smooth(self.deep, 0.0, 1.0), now as f32);
        let ground = r.expand2(vec2(14.0, 12.0) * lay.k);
        let clip = p.with_clip_rect(ground.intersect(p.clip_rect()));
        let flat = Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO);
        let (top, foot) = (mix(Color32::from_rgb(74, 50, 86), Color32::from_rgb(58, 48, 112), d), mix(Color32::from_rgb(44, 29, 56), Color32::from_rgb(30, 22, 66), d));
        pic4(&clip, fx.id(), flat, ground, [top, top, foot, foot]);
        for c in 0..REELS {
            let col = Rect::from_min_size(pos2(r.left() + c as f32 * lay.cell.x, ground.top()), vec2(lay.cell.x, ground.height()));
            if c % 2 == 1 {
                pic4(&clip, fx.id(), flat, col, [ink(Color32::BLACK, 0.12); 4]);
            }
            if c > 0 {
                let c = mix(Color32::from_rgb(178, 132, 190), MOONLIGHT, d);
                let post = Rect::from_center_size(pos2(col.left(), ground.center().y), vec2((3.0 * lay.k).max(1.0), ground.height()));
                pic4(&clip, fx.id(), flat, post, [ink(c, 0.10), ink(c, 0.10), ink(c, 0.30), ink(c, 0.30)]);
            }
        }
        // (A slow light goes round behind it all, and stars come out in it at midnight.)
        pic(&clip, fx.id(), uv(bit::RAYS), r.center(), Vec2::splat(r.width() * 1.25), t * 0.05, light(mix(VIOLET, MOONLIGHT, d), 0.05 + 0.05 * d));
        if d > 0.0 {
            let mut m = Mesh::with_texture(fx.id());
            for i in 0..46u64 {
                let a = (0.35 + 0.65 * (0.5 + 0.5 * (t * (0.8 + 1.4 * hash(i, 21)) + i as f32).sin())) * d * 0.55;
                quad(&mut m, uv(if i % 7 == 0 { bit::GLINT } else { bit::SPARK }), r.min + r.size() * vec2(hash(i, 22), hash(i, 23)), Vec2::splat(side * (0.05 + 0.12 * hash(i, 24))), 0.0, light(MOONLIGHT, a));
            }
            clip.add(Shape::mesh(m));
        }
        let shade = Rect::from_min_size(ground.min, vec2(ground.width(), r.height() * 0.075));
        pic4(&clip, fx.id(), flat, shade, [ink(Color32::BLACK, 0.5), ink(Color32::BLACK, 0.5), Color32::TRANSPARENT, Color32::TRANSPARENT]);
        self.tease(k, &clip, lay, now);
        k.fx.draw(&clip, fx.id(), Layer::Under, now);

        let (lit, dusk) = (self.board.lit(), self.board.dusk(clock));
        // (All that wins goes white at once, just before it bursts. Nothing bursts under the cauldrons.)
        let bursts = if self.wins.0.is_empty() { 0.0 } else { over((clock - self.wins.1) as f32, 0.40, 0.52) };
        let (mut under, mut all, mut whites) = (Mesh::with_texture(fx.id()), Mesh::with_texture(syms.id()), Mesh::with_texture(white.id()));
        for (i, c) in self.board.cells.iter().enumerate() {
            if c.gone {
                continue;
            }
            let (y, squash) = c.off(clock, 1.25);
            if !(-1.3..=ROWS as f32 + 0.3).contains(&(y + (i % ROWS) as f32)) {
                continue;
            }
            let at = lay.at(i) + vec2(0.0, y * lay.cell.y);
            let (sym, wild, pot) = (c.sym as usize, c.sym == HAT, c.sym == POT);
            let mut big = side * if wild || pot { 0.98 } else { 0.90 };
            let (mut turn, mut bright, mut dim) = (0.0f32, 0.0f32, 1.0f32);
            let breath = (t * 2.1 + i as f32 * 0.7).sin();
            let glow = GLOWS[sym.min(9)];
            if c.out.is_none() && y > -0.3 {
                // (Each in a pool of its own light: a black cat's to be seen in the dark.)
                quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.35), 0.0, light(glow[1], 0.17 - 0.12 * dusk));
                quad(&mut under, uv(bit::SOFT), at + vec2(side * 0.02, side * 0.40), vec2(side * 0.86, side * 0.26), 0.0, ink(Color32::BLACK, 0.50));
            }
            if let Some(since) = c.lit {
                let t = (clock - since) as f32;
                big *= 1.0 + 0.15 * back(over(t, 0.0, 0.22)) - 0.05 * over(t, 0.36, 0.48);
                turn = 0.07 * (t * 22.0).sin() * (1.0 - over(t, 0.1, 0.42));
                bright = (0.60 * (1.0 - over(t, 0.0, 0.20))).max(0.75 * bursts);
                quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.75), 0.0, light(glow[1], 0.85 * over(t, 0.0, 0.12)));
                if t < 0.0 {
                    bright = 0.0;
                }
            } else {
                dim = 1.0 - 0.58 * dusk;
            }
            if let Some(since) = c.struck {
                let t = (clock - since) as f32;
                big *= 1.0 + 0.55 * (1.0 - out(over(t, 0.0, 0.26)));
                bright = bright.max(1.0 - over(t, 0.02, 0.34));
            }
            if (wild || pot) && c.out.is_none() {
                quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.7), 0.0, light(glow[1], (0.40 + 0.12 * breath) * dim));
                quad(&mut under, uv(bit::RAYS), at, Vec2::splat(side * 1.7), t * 0.5 + i as f32, light(glow[1], 0.34 * dim));
                turn += 0.040 * (t * 1.7 + i as f32).sin();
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
            goes(&mut all, sixteenth(*sym), *at, Vec2::splat(side * 0.90 * (1.08 + 0.42 * out(u))), 0.0, 1.0 - u);
        }
        clip.add(Shape::mesh(under));
        self.threads(k, &clip, lay, now);
        for m in [all, whites] {
            if !m.is_empty() {
                clip.add(Shape::mesh(m));
            }
        }
        k.fx.draw(&clip, fx.id(), Layer::Board, now);
    }

    /// Threads of light from reel to reel, through all that wins.
    fn threads(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        if !self.board.lit() {
            return;
        }
        let (t, side) = ((k.clock - self.wins.1) as f32, lay.side());
        for w in &self.wins.0 {
            let c = GLOWS[w.kind as usize][1];
            for reel in 0..w.reels as usize - 1 {
                let u = out(over(t, 0.03 + reel as f32 * 0.055, 0.13 + reel as f32 * 0.055));
                if u <= 0.0 {
                    continue;
                }
                let of = |reel: usize| each(w.at).filter(move |i| i / ROWS == reel);
                for a in of(reel) {
                    for b in of(reel + 1) {
                        let shine = 0.88 + 0.12 * (now as f32 * 12.0 + reel as f32).sin();
                        crate::reels::ray(p, fx.id(), &[lay.at(a), lay.at(b)], side * 0.038, c, 0.80 * shine, u, 2.0);
                    }
                }
            }
        }
    }

    /// The reels that could bring the third cauldron: lit while they're on their way.
    fn tease(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let cells = &self.board.cells;
        if cells.iter().filter(|c| c.sym == POT && c.landed && !c.gone && c.out.is_none()).count() < 2 {
            return;
        }
        let Some(col) = (0..REELS).find(|c| (0..ROWS).any(|r| !cells[c * ROWS + r].landed && cells[c * ROWS + r].from > 3.0)) else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let r = Rect::from_min_size(pos2(lay.reels.left() + col as f32 * lay.cell.x, lay.reels.top() - 20.0), vec2(lay.cell.x, lay.reels.height() + 40.0));
        let (t, side) = (now as f32, lay.side());
        let a = 0.78 + 0.22 * (t * 11.0).sin();
        // (It's dark in there, and it boils up from below: light over the violet by itself was grey.)
        let flat = Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO);
        let dark = Color32::from_rgb(12, 30, 10);
        pic4(p, fx.id(), flat, r, [ink(dark, 0.30), ink(dark, 0.30), ink(dark, 0.78), ink(dark, 0.78)]);
        pic4(p, fx.id(), flat, r, [Color32::TRANSPARENT, Color32::TRANSPARENT, light(SLIME, 0.42 * a), light(SLIME, 0.42 * a)]);
        let mut m = Mesh::with_texture(fx.id());
        // Its two sides are lit, and something runs up them.
        for x in [r.left(), r.right()] {
            quad(&mut m, uv(bit::BAND), pos2(x, r.center().y), vec2(r.height(), side * 0.34), std::f32::consts::FRAC_PI_2, light(SLIME, 0.75 * a));
            quad(&mut m, uv(bit::CORE), pos2(x, r.center().y), vec2(r.height(), side * 0.14), std::f32::consts::FRAC_PI_2, light(mix(SLIME, Color32::WHITE, 0.45), 0.70 * a));
            let up = (now * 1.7 + if x > r.left() { 0.5 } else { 0.0 }).fract() as f32;
            quad(&mut m, uv(bit::GLINT), pos2(x, r.bottom() - r.height() * up), Vec2::splat(side * 0.62), t, light(Color32::WHITE, 0.8 * (up * std::f32::consts::PI).sin()));
        }
        // The brew, its steam and its bubbles.
        quad(&mut m, uv(bit::SOFT), pos2(r.center().x, r.bottom()), vec2(r.width() * 2.0, side * 1.5), 0.0, light(SLIME, 0.70 * a));
        for i in 0..7u64 {
            let u = (now * (0.16 + 0.08 * hash(i, 35) as f64) + i as f64 / 7.0).fract() as f32;
            let at = pos2(r.left() + r.width() * (0.2 + 0.6 * hash(i, 36)) + side * 0.10 * (t * 0.9 + i as f32).sin(), r.bottom() - r.height() * 0.95 * u);
            quad(&mut m, uv(bit::SMOKE + (i % 3) as u8), at, Vec2::splat(side * (0.55 + 0.75 * u)), t * 0.6 + i as f32, light(SLIME, 0.36 * (1.0 - u) * over(u, 0.0, 0.15)));
        }
        for i in 0..20u64 {
            let u = (now * (0.14 + 0.10 * hash(i, 31) as f64) + hash(i, 32) as f64).fract() as f32;
            let (at, big) = (pos2(r.left() + r.width() * (0.08 + 0.84 * hash(i, 33)) + side * 0.05 * (t * 1.2 + i as f32).sin(), r.bottom() - r.height() * u), side * (0.07 + 0.12 * hash(i, 34)));
            let a = over(u, 0.0, 0.08) * (1.0 - u);
            brush::bubble(&mut m, glassy(), at, Vec2::splat(big), SLIME, a);
        }
        p.add(Shape::mesh(m));
    }

    /// A jar: where the middle of its round is, how wide it is, how far it's turned, and how full.
    #[allow(clippy::too_many_arguments)]
    fn jar(&self, k: &Kit, p: &Painter, j: usize, (at, wide, turn): (Pos2, f32, f32), full: f32, near: f32, now: f64) {
        let (Some(fx), Some(glass)) = (k.art.here("fx", How::AsItIs), k.art.here("jar", How::AsItIs)) else { return };
        let (c, t, r) = (POTIONS[j], now as f32, INSIDE / GLASS.x * wide);
        let pulse = 0.5 + 0.5 * (t * 7.0).sin();
        pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(wide * (1.55 + 0.25 * near)), 0.0, light(c[1], (0.10 + 0.20 * full + near * (0.34 + 0.22 * pulse)).min(0.9)));
        let wild = (1.0 - over((k.clock - self.dropped[j]) as f32, 0.0, 0.8)).powi(2) * 0.8 + near * 0.35 + if turn.abs() > 0.02 { 0.5 } else { 0.0 };
        liquid(p, at, r, full, c, t + j as f32 * 1.3, wild);
        // (On its way out: from where it stands in the round, along the wall that's lower now, through the neck and over the lip.)
        if turn > 1.2 && full > 0.004 {
            let (lip, w) = (mouth(at, wide, turn), 56.0 / GLASS.x * wide);
            let (go, across) = ((lip - at).normalized(), vec2(turn.cos(), turn.sin()));
            let y = level(full).clamp(-0.95, 0.95);
            let from = (y.asin(), (go * 0.94 + across * 0.33).angle());
            let thick = w * (0.35 + 1.35 * full.min(1.0));
            let mut m = Mesh::default();
            let mut two = |wall: Pos2, inner: Vec2, thick: f32| {
                let n = m.vertices.len() as u32;
                for (pos, color) in [(wall, mix(c[0], Color32::BLACK, 0.1)), (wall + inner * thick, mix(c[0], c[1], 0.75))] {
                    m.vertices.push(Vertex { pos, uv: pos2(0.0, 0.0), color });
                }
                if n > 0 {
                    m.indices.extend_from_slice(&[n - 2, n - 1, n, n, n - 1, n + 1]);
                }
            };
            for i in 0..=5 {
                let a = from.0 + (from.1 - from.0) * i as f32 / 5.0;
                two(at + Vec2::angled(a) * r, -Vec2::angled(a), thick * (0.5 + 0.1 * i as f32));
            }
            two(lip - go * wide * 0.10 + across * w, -across, thick);
            two(lip + across * w, -across, thick * 0.9);
            p.add(Shape::mesh(m));
        }
        let mut m = Mesh::with_texture(fx.id());
        // Bubbles in it, more of them as it's nearly full: they take their time too.
        let top = level(full);
        let air = k.airs.go(["one jar", "two", "three", "four"][j % 4], now, 1.0 + 0.5 * near as f64);
        if full > 0.06 {
            for i in 0..12u64 {
                let there = (6.0 + 6.0 * near - i as f32).clamp(0.0, 1.0);
                let Some((n, u)) = simmers(air, i + 20 * (1 + j as u64), (6.5, 10.5)).filter(|_| there > 0.0) else { continue };
                let y = 0.86 - (0.86 - top) * u;
                let half = (1.0 - y * y).max(0.0).sqrt() * 0.75;
                let x = half * (2.0 * hash(n, 58) - 1.0);
                brush::bubble(&mut m, glassy(), at + vec2(x, y) * r, Vec2::splat(r * (0.10 + 0.12 * hash(n, 62))), c[1], 0.8 * there * over(u, 0.0, 0.10) * (1.0 - u.powi(4)));
            }
        }
        quad(&mut m, uv(bit::SOFT), at + vec2(0.0, r * 0.45), vec2(r * 1.5, r * 0.9), 0.0, light(c[1], 0.30 * full.min(1.0)));
        p.add(Shape::mesh(m));
        let (s, co) = turn.sin_cos();
        let v = vec2(GLASS.x / 2.0 - ROUND.x, GLASS.y / 2.0 - ROUND.y) / GLASS.x * wide;
        pic(p, glass.id(), WHOLE, at + vec2(v.x * co - v.y * s, v.x * s + v.y * co), GLASS / GLASS.x * wide, turn, Color32::WHITE);
    }

    /// The frame, its candles, and the jars on its beam.
    fn frame(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(f)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("frame", How::AsItIs)) else { return };
        let (d, t) = (smooth(self.deep, 0.0, 1.0), now as f32);
        pic(p, f.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, mix(Color32::WHITE, Color32::from_rgb(206, 200, 255), d));
        for (i, (x, y)) in [(347.0f32, 186.0f32), (1_687.0, 210.0)].into_iter().enumerate() {
            let a = 0.50 + 0.13 * (t * 6.0 + i as f32 * 2.0).sin() + 0.06 * (t * 17.0 + i as f32).sin();
            pic(p, fx.id(), uv(bit::SOFT), on(lay, x, y), Vec2::splat(430.0 * lay.k), 0.0, light(mix(Color32::from_rgb(255, 186, 92), VIOLET, d * 0.6), a));
        }
        let holds = self.holds(k);
        for j in 0..JARS {
            let (at, wide) = stands(lay, j);
            let foot = on(lay, SHELF[j], FEET);
            pic(p, fx.id(), uv(bit::SOFT), foot - vec2(0.0, 6.0 * lay.k), vec2(wide * 1.25, wide * 0.26), 0.0, ink(Color32::BLACK, 0.60));
            if !self.pours.iter().any(|x| x.jar == j) {
                let full = self.level[j] / holds as f32;
                // (It can hardly stand still as it's nearly full.)
                let near = over(full, 0.72, 1.0);
                let shake = near * (0.010 + 0.016 * over(full, 0.95, 1.0));
                let hop = (1.0 - over((k.clock - self.dropped[j]) as f32, 0.0, 0.22)) * 0.05;
                self.jar(k, p, j, (at + vec2(0.0, hop * wide * 0.4), wide * (1.0 + hop), shake * (t * 33.0 + j as f32).sin()), full, near, now);
            }
            // What goes in it, and how much there is, on the beam under it.
            let r = Rect::from_center_size(pos2(foot.x, on(lay, 0.0, 356.0).y), vec2(222.0, 72.0) * lay.k);
            if let Some(face) = k.slab(p, r, 1.0) {
                let (said, high) = (format!("{}/{holds}", self.count[j].min(holds)), face.height() * 0.56);
                let icon = r.height() * 0.98;
                let left = face.center().x - (icon + k.wide(&said, high)) / 2.0;
                pic(p, syms.id(), sixteenth(SMALL as usize + j), pos2(left + icon * 0.46, face.center().y - r.height() * 0.05), Vec2::splat(icon), 0.0, Color32::WHITE);
                k.painted(p, &said, Rect::from_min_max(pos2(left + icon, face.top()), pos2(face.right() + face.height() * 0.2, face.bottom())), high, 1.0);
            }
        }
    }

    /// One that's on its way to the cauldron, or runs into it.
    fn poured(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        for x in &self.pours {
            let u = (k.clock - x.since) as f32 * x.fast;
            let (at, wide, turn) = flies(lay, x.jar, u);
            let c = POTIONS[x.jar];
            // The stream, from its mouth down into the brew.
            let (head, tail) = (over(u, TIPPED - 0.05, TIPPED + 0.06), over(u, EMPTY - 0.05, EMPTY + 0.05));
            if head > tail {
                let (from, to) = (mouth(at, wide, turn), in_kettle(lay, BREW));
                let way = |s: f32| pos2(from.x + (to.x - from.x) * (1.0 - (1.0 - s) * (1.0 - s)), from.y + (to.y - from.y) * s);
                for (w, inner, outer) in [(0.155, mix(c[0], c[1], 0.45), c[0]), (0.062, mix(c[1], Color32::WHITE, 0.35), c[1])] {
                    let mut m = Mesh::default();
                    for i in 0..=14u32 {
                        let s = tail + (head - tail) * i as f32 / 14.0;
                        let half = wide * w * (1.0 - 0.30 * s) * (1.0 + 0.10 * (now as f32 * 30.0 - s * 9.0).sin()) * 0.5;
                        for (x, color) in [(-half, outer), (0.0, inner), (half, outer)] {
                            m.vertices.push(Vertex { pos: way(s) + vec2(x, 0.0), uv: pos2(0.0, 0.0), color });
                        }
                        if i > 0 {
                            let n = i * 3;
                            m.indices.extend_from_slice(&[n - 3, n - 2, n, n, n - 2, n + 1, n - 2, n - 1, n + 1, n + 1, n - 1, n + 2]);
                        }
                    }
                    p.add(Shape::mesh(m));
                }
                pic(p, fx.id(), uv(bit::SOFT), to, vec2(wide * 1.7, wide * 0.8), 0.0, light(c[1], 0.9));
            }
            let left = x.full * (1.0 - smooth(u, TIPPED - 0.03, EMPTY));
            let full = if u > EMPTY { self.level[x.jar] / self.holds(k) as f32 } else { left };
            // (It goes through the air on a cloud of its own.)
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(wide * 2.0), 0.0, light(VIOLET, 0.35 * smooth(u, 0.0, 0.2) * (1.0 - smooth(u, HOME - 0.2, HOME))));
            self.jar(k, p, x.jar, (at, wide, turn), full, if u < EMPTY { 0.8 } else { 0.0 }, now);
        }
    }

    /// The cauldron, and her number on it.
    fn cauldron(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(pot)) = (k.art.here("fx", How::AsItIs), k.art.here("pot", How::AsItIs)) else { return };
        let (r, t) = (kettle(lay), now as f32);
        let (s, brew) = (r.width() / KETTLE.x, in_kettle(lay, BREW));
        let new = 1.0 - over((k.clock - self.brew.1) as f32, 0.6, 2.6);
        let c = mix(SLIME, POTIONS[self.brew.0][1], new);
        pic(p, fx.id(), uv(bit::SOFT), pos2(r.center().x, r.bottom() - 22.0 * s), vec2(r.width() * 1.15, 90.0 * s), 0.0, ink(Color32::BLACK, 0.75));
        let glow = 0.42 + 0.06 * (t * 2.3).sin() + 0.45 * self.boils;
        pic(p, fx.id(), uv(bit::SOFT), brew - vec2(0.0, 60.0 * s), Vec2::splat(r.width() * (1.7 + 0.4 * self.boils)), 0.0, light(c, glow));
        // (It rocks as it boils over.)
        let rock = self.boils * 0.018 * (t * 27.0).sin();
        let size = r.size() * vec2(1.0 + 0.015 * self.boils * (t * 31.0).sin(), 1.0 + 0.02 * self.boils * (t * 23.0).cos());
        pic(p, pot.id(), WHOLE, pos2(r.center().x, r.bottom() - size.y / 2.0), size, rock, Color32::WHITE);
        let mut m = Mesh::with_texture(fx.id());
        quad(&mut m, uv(bit::SOFT), brew, vec2(430.0, 150.0) * s, 0.0, light(c, 0.30 + 0.55 * new.max(self.boils)));
        // What it gives off: bubbles that take their time and pop, and steam.
        let air = k.airs.go("the pot", now, 1.0 + 0.6 * self.boils as f64);
        for (at, big, a) in (0..BUBBLES).filter_map(|i| bubble(air, i)) {
            brush::bubble(&mut m, glassy(), brew + at * s, big * s, c, a);
        }
        for i in 0..6u64 {
            let u = (now * 0.21 + i as f64 / 6.0).fract() as f32;
            let at = brew + vec2(26.0 * (t * 0.8 + i as f32 * 2.0).sin() + (hash(i, 86) - 0.5) * 120.0, -20.0 - 250.0 * u) * s;
            quad(&mut m, uv(bit::SMOKE + (i % 3) as u8), at, Vec2::splat((110.0 + 190.0 * u) * s), t * 0.2 + i as f32, light(mix(c, Color32::WHITE, 0.25), 0.16 * (1.0 - u) * over(u, 0.0, 0.2) * (1.0 + self.boils)));
        }
        p.add(Shape::mesh(m));
        // Her number.
        let n = self.shows(k.clock);
        let text = format!("x{}", commas(n as u64));
        let since = (k.clock - self.number.2) as f32 - if self.number.3 > 0.05 { self.number.3 } else { 0.0 };
        let jump = if since >= 0.0 && n > 1 { 0.55 * (1.0 - back(over(since, 0.0, 0.38))) } else { 0.0 };
        let high = (165.0 * s).min(410.0 * s / k.glyphs.wide(&text, 1.0).max(0.1));
        let at = in_kettle(lay, BELLY);
        // (The higher it is, the hotter it glows.)
        let hot = ((n.max(1) as f32).ln() / 5.0).min(1.0);
        pic(p, fx.id(), uv(bit::SOFT), at, vec2(k.glyphs.wide(&text, high) * 1.9, high * 2.5), 0.0, ink(Color32::BLACK, 0.55));
        if hot > 0.0 {
            pic(p, fx.id(), uv(bit::SOFT), at, vec2(k.glyphs.wide(&text, high) * 2.1, high * 2.7), 0.0, light(mix(SLIME, EMBER, hot), hot * (0.50 + 0.10 * (t * 5.0).sin()) + 0.5 * jump.max(0.0)));
        }
        // (As it jumps it keeps to the page: on a narrow one her pot stands at its very edge.)
        let big = high * (1.0 + jump);
        let half = k.glyphs.wide(&text, big) / 2.0 + 1.0;
        let at = pos2(at.x.min(lay.area.right() - half).max(lay.area.left() + half), at.y.min(lay.area.bottom() - big / 2.0 - 1.0));
        k.number(p, &text, at, big, 1.0);
    }

    fn herself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (d, t) = (smooth(self.deep, 0.0, 1.0), now as f32);
        let foot = pos2(r.left() + r.width() * (0.52 - 0.04 * d), lay.area.bottom() - r.height() * 0.028);
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.06), r.size() * vec2(1.45, 1.05), 0.0, light(mix(EMBER, VIOLET, 0.25 + 0.75 * d), 0.22 + 0.04 * (t * 1.3).sin() + 0.14 * d));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.95, r.width() * 0.17), 0.0, ink(Color32::BLACK, 0.70 - 0.35 * d));
        if k.actor.draws(p, r, now, Color32::WHITE) {
            return;
        }
        // (No film here: she stands still, but for her breath.)
        let Some(s) = k.art.here("him", How::AsItIs) else { return };
        let tall = r.height() * (1.0 + 0.006 * (t * 1.8).sin());
        pic(p, s.id(), WHOLE, pos2(r.center().x, r.bottom() - tall / 2.0), vec2(r.width(), tall), 0.0, Color32::WHITE);
    }

    /// The potion's done what it does: what's on the reels is what's there now.
    fn there(&mut self, grid: &[u8]) {
        for (c, s) in self.board.cells.iter_mut().zip(grid) {
            if c.sym != *s || c.gone {
                *c = Cell::of(*s);
            }
        }
    }
}

impl Scene for Double {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/double/numbers.json"),
        titles: include_str!("../assets/double/titles.json"),
        plate: Some(SLAB),
        letters: Some(("letters", include_str!("../assets/double/letters.json"))),
        signs: include_str!("../assets/double/signs.json"),
        signed: &["DOUBLE!", "LAST SPIN", "MIDNIGHT", "+3 SPINS", "TWINS!"],
        gold: GOLD,
        night: NIGHT,
        lights: [SLIME, VIOLET, Color32::from_rgb(96, 188, 255), Color32::from_rgb(255, 92, 190), GOLD],
        sign: 2,
        asks: "How will you stir it? Each way is worth the same.",
        home: "Her cauldron came to",
    };
    const CAST: Cast = Cast {
        film: "him",
        pieces: include_str!("../assets/double/him.json"),
        moods: &[Mood { stands: "stands1", into: &[None, Some("1to2")], sways: 0.0 }, Mood { stands: "stands2", into: &[Some("2to1"), None], sways: 0.0 }],
        acts: &[Act(&["spell1", "spell2"]), Act(&["cackles1", "cackles2"])],
        joy: Some(CACKLE),
    };

    fn new() -> Double {
        // (Something to look at before the first spin.)
        let show: [u8; CELLS] = [2, 0, 5, 4, 1, 7, 6, POT, 3, HAT, 5, 0, 7, 2, 4];
        Double {
            board: Board::new(REELS, ROWS, |i| show[i]),
            count: [0; JARS],
            level: [0.0; JARS],
            dropped: [-10.0; JARS],
            drops: Vec::new(),
            to: [0; JARS],
            pours: Vec::new(),
            number: (1, 1, -10.0, 0.0),
            soon: None,
            brew: (GREEN, -10.0),
            boils: 0.0,
            wins: (Vec::new(), -10.0),
            kept: (0, 0),
            night: None,
            spun: -10.0,
            asked: None,
            deep: 0.0,
            until: 0.0,
        }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Double(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        let day = Lay::of(area, &PLACE);
        let lay = if self.deep > 0.0 { between(&day, &by_night(area, &day), smooth(self.deep, 0.0, 1.0)) } else { day };
        if self.night.is_some() { lay.past_the_meter() } else { lay }
    }

    fn sizes(&self, area: Rect) -> Lay {
        Lay::of(area, &PLACE)
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 1.0 * dots * 4.0) as u32).clamp(256, 2048);
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.06 * dots) as u32;
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.6 * dots) as u32).min(1300)),
            a.pic(ctx, "ways", How::AsItIs, ((area.height() * 1.5 * dots) as u32).min(2280)),
            a.pic(ctx, "jar", How::AsItIs, ((JAR * lay.k * 1.2 * dots) as u32).min(374)),
            a.pic(ctx, "pot", How::AsItIs, ((area.height() * 0.34 * dots) as u32).min(521)),
            a.pic(ctx, "back", How::AsItIs, sky),
        ];
        // (Midnight comes up slowly, over what's sharp already: it needn't be as big. It's there by the time it's seen.)
        if self.asked.is_some() || self.night.is_some() || self.deep > 0.0 {
            a.pic(ctx, "back2", How::AsItIs, sky.min(2_560));
        }
        if k.actor.filmless() {
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.6 * dots) as u32).min(720));
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        if self.night.take().is_some() {
            house.music(Some("kitchen"));
            k.actor.feels(0);
        }
        (self.asked, self.soon) = (None, None);
        self.pours.clear();
        self.remembers(k);
        self.number = (1, 1, k.clock - 9.0, 0.0);
        if spun {
            self.board.leaves(k.clock);
            house.sound(Sound { name: "spin", loud: 0.7, pan: 0.0, cents: 0 });
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        self.board.back(k.clock);
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        if self.night.is_some() {
            self.leaves(k, false, house);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, _next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        match beat {
            Beat::Fresh { grid } => {
                k.fresh();
                self.settles(since);
                let from = if self.board.cells.iter().any(|c| c.out.is_some()) { self.board.left_by().max(since) } else { since };
                // (One more would be midnight: what's left to come takes its time. The grid's the grid, whatever it takes.)
                let pots = |c: usize| grid[..c * ROWS].iter().filter(|s| **s == POT).count();
                let first = (0..REELS).find(|c| pots(*c) >= 2).unwrap_or(REELS);
                let late = [0.0, 1.10, 0.78, 0.60][REELS - first];
                self.board.drops(grid, from, |c| if c >= first { (c + 1 - first) as f64 * late } else { 0.0 }) + (from - since) as f32
            }
            Beat::Burst { wins, .. } => {
                self.settles(since);
                for w in wins {
                    for i in each(w.at) {
                        let at = since + (i / ROWS) as f64 * 0.055;
                        self.board.cells[i].lit = Some(at);
                    }
                }
                self.wins = (wins.clone(), since);
                k.chain += 1;
                house.sound(Sound { name: "win", loud: 0.85, pan: 0.0, cents: climb(k.chain - 1) });
                0.68
            }
            Beat::Fall { grid } => self.board.falls(grid, since),
            Beat::Pour { potion, .. } => {
                self.settles(since);
                let (j, fast) = (*potion as usize, if self.night.is_some() { FASTER } else { 1.0 });
                self.pours.retain(|x| x.jar != j);
                self.pours.push(Pours { jar: j, since, fast, full: (self.level[j] / self.holds(k) as f32).clamp(0.12, 1.0) });
                house.sound(Sound { name: "jarfull", loud: 0.95, pan: -0.5 + 0.3 * j as f32, cents: 0 });
                f32::INFINITY
            }
            Beat::Over { paid } => {
                self.settles(since);
                if *paid >= 500 {
                    // (She likes that.)
                    k.glad(CACKLE, 0.75, now);
                    if *paid < 1_500 {
                        house.sound(Sound { name: "cackle", loud: 0.7, pan: 0.5, cents: 0 });
                    }
                }
                if *paid == 0 {
                    0.10
                } else {
                    k.banks(*paid, 0.2);
                    0.30
                }
            }
            Beat::Pots { at, .. } => 0.70 + at.count_ones() as f32 * 0.26,
            Beat::Midnight { boiling } => {
                self.asked = Some(*boiling);
                house.sound(Sound { name: "midnight", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::Strikes { spins, .. } => {
                (self.night, self.asked, self.spun) = (Some((0, *spins)), None, since);
                house.music(Some("midnight"));
                2.2
            }
            Beat::Spin { n, of } => {
                self.settles(since);
                self.board.leaves(since);
                k.fresh();
                k.counts_from(k.paid);
                (self.night, self.spun) = (Some((*n, *of)), since);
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
                if let Some(n) = &mut self.night {
                    n.1 += spins;
                }
                self.spun = since;
                k.say(&format!("+{spins} SPINS"), lay.reels.center(), 1.15, GOLD);
                k.fx.flash(now, GOLD, 0.22, 0.35);
                house.sound(Sound { name: "more", loud: 1.0, pan: 0.0, cents: 0 });
                1.15
            }
            Beat::Most => {
                k.most(RULES.most);
                0.4
            }
        }
    }

    fn does(&self, _k: &Kit, beat: &Beat) -> Option<Cue> {
        match beat {
            Beat::Pour { .. } => Some(Cue { act: SPELL, after: THROWN / if self.night.is_some() { FASTER } else { 1.0 }, waited: BLINK }),
            Beat::Pots { .. } => Some(Cue { act: CACKLE, after: 0.95, waited: 0.0 }),
            _ => None,
        }
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Fresh { .. } => 0.8,
            Beat::Burst { .. } => 0.68,
            Beat::Fall { .. } => 0.5,
            Beat::Pour { .. } => (THROWN + 0.7) / if self.night.is_some() { FASTER } else { 1.0 },
            Beat::Over { .. } => 0.10,
            Beat::Pots { at, .. } => 0.70 + at.count_ones() as f32 * 0.26,
            Beat::Midnight { .. } => f32::INFINITY,
            Beat::Strikes { .. } => 2.2,
            Beat::Spin { n, of } => if n == of { 1.0 } else { 0.16 },
            Beat::More { .. } => 1.15,
            Beat::Most => 0.4,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Burst { wins, times, number, jars } => {
                if d.step == 0 && t >= 0.52 {
                    d.step = 1;
                    let gone: Places = wins.iter().fold(0, |m, w| m | w.at);
                    let won: u64 = wins.iter().map(|w| w.pays as u64 * *times as u64).sum();
                    let mut mid = middle(lay, gone);
                    self.wins.0.clear();
                    // (What it's worth, and times what: the bigger, the bigger. From the lowest row the two of them stand a little higher: what's under the sum went over the page's foot.)
                    let big = 0.62 + (*times as f32).ln().min(6.0) * 0.045;
                    if *times > 1 {
                        mid.y = mid.y.min(lay.area.bottom() - side * big * (0.95 + 0.66 * 0.60) - 2.0);
                    }
                    k.say(&commas(k.chips(won)), mid, big, GOLD);
                    if *times > 1 {
                        k.say(&format!("x{}", commas(*times as u64)), mid + vec2(0.0, side * big * 0.95), big * 0.66, SLIME);
                    }
                    k.won += won;
                    self.to = *jars;
                    for i in each(gone) {
                        let sym = self.board.cells[i].sym;
                        self.board.cells[i] = NOTHING;
                        poof(k, lay.at(i), side, GLOWS[(sym as usize).min(9)][1], now);
                        k.ghosts.push((lay.at(i), sym as usize, now));
                        // (The small ones go in the jars.)
                        if (SMALL..HAT).contains(&sym) {
                            let j = (sym - SMALL) as usize;
                            let (at, wide) = stands(lay, j);
                            let long = 0.36 + 0.14 * hash(i as u64, 80 + k.chain as u64);
                            k.flights.push(Flight { from: lay.at(i), to: mouth(at, wide, 0.0) + vec2(0.0, wide * 0.10), since: k.clock, long, arch: 0.55, what: Flies::Symbol(sym as usize, 0.40) });
                            self.drops.push(Drop { jar: j, at: k.clock + long as f64 });
                        }
                    }
                    // Her number's told.
                    k.flights.push(Flight { from: mid, to: in_kettle(lay, BREW), since: k.clock, long: 0.34, arch: 0.8, what: Flies::Light(SLIME) });
                    self.soon = Some((*number, k.clock + 0.34));
                    k.counts(k.paid + k.won, 0.35);
                    k.fx.shake(now, 1.5 + k.chain as f32 + (*times as f32).sqrt().min(9.0) * 0.6, 0.22);
                    house.sound(Sound { name: "burst", loud: 0.9, pan: 0.0, cents: climb(k.chain - 1) / 2 });
                    if won >= 1_000 {
                        k.fx.flash(now, GOLD, 0.16, 0.25);
                        house.sound(Sound { name: "slam", loud: 0.7, pan: 0.0, cents: 0 });
                    }
                }
                t >= d.long
            }
            Beat::Pour { potion, number, jars, at, grid } => {
                let (j, fast) = (*potion as usize, if self.night.is_some() { FASTER } else { 1.0 });
                let (u, c, brew) = (t * fast, POTIONS[j], in_kettle(lay, BREW));
                let spots: Vec<usize> = each(*at).collect();
                if d.step == 0 && u >= TIPPED - 0.04 {
                    d.step = 1;
                    house.sound(Sound { name: "pour", loud: 0.95, pan: 0.45, cents: 0 });
                }
                if d.step == 1 && u >= DOUBLES {
                    d.step = 2;
                    // Double. (Red's twice: this is the first of them.)
                    let was = self.shows(k.clock);
                    self.goes(k.clock, if j == RED { (was * 2).min(*number) } else { *number }, 0.0);
                    (self.brew, self.boils) = ((j, k.clock), 1.0);
                    k.say("DOUBLE!", lay.reels.center() - vec2(0.0, lay.reels.height() * if j == RED { 0.20 } else { 0.0 }), 1.1, SLIME);
                    self.erupts(k, brew, c, now, side);
                    house.sound(Sound { name: "double", loud: 0.85, pan: 0.2, cents: 0 });
                }
                if d.step == 2 && u >= if j == RED { AGAIN } else { DOUBLES } {
                    d.step = 3;
                    if j == RED {
                        self.goes(k.clock, *number, 0.0);
                        (self.brew, self.boils) = ((j, k.clock), 1.0);
                        k.say("DOUBLE!", lay.reels.center() + vec2(0.0, lay.reels.height() * 0.20), 1.1, SLIME);
                        self.erupts(k, brew, c, now, side);
                        house.sound(Sound { name: "double", loud: 0.85, pan: 0.2, cents: 400 });
                    }
                }
                if d.step == 3 && u >= EMPTY {
                    d.step = 4;
                    (self.to, self.count) = (*jars, *jars);
                    self.level[j] = jars[j] as f32;
                }
                if d.step == 4 && u >= THROWN - 0.20 {
                    // (Her hand isn't there yet: it all stands still for that moment.)
                    if k.waits_for(0.22 / fast, now) {
                        d.since = k.clock - ((THROWN - 0.20) / fast) as f64;
                        return false;
                    }
                    d.step = 5;
                    // (What comes now is to be seen.)
                    if j != RED {
                        k.hush();
                    }
                    // What she throws: out of her hand, over to the reels. (Or out of the kettle, if she couldn't be there.)
                    let hand = lay.him.filter(|_| k.comes(now)).map_or(brew, |r| pos2(r.left() + r.width() * 0.10, r.top() + r.height() * 0.46));
                    if j != PURPLE {
                        k.flights.push(Flight { from: hand, to: lay.reels.center(), since: k.clock, long: 0.20 / fast, arch: 0.3, what: Flies::Light(c[1]) });
                    }
                }
                if d.step < 5 || u < THROWN {
                    return false;
                }
                let w = u - THROWN;
                let n = d.step as usize - 5;
                match j {
                    RED => {
                        if n == 0 {
                            // All of it's blown off, but the cauldrons.
                            d.step += 1;
                            for i in 0..CELLS {
                                let sym = self.board.cells[i].sym;
                                if sym != POT {
                                    self.board.cells[i] = NOTHING;
                                    poof(k, lay.at(i), side, c[1], now);
                                    k.ghosts.push((lay.at(i), sym as usize, now));
                                }
                            }
                            k.fx.add(Bit { at: lay.reels.center(), size: (side, side * 6.5), born: now, life: 0.55, cell: bit::RING, c: c[1], ..Default::default() });
                            k.fx.flash(now, c[1], 0.30, 0.35);
                            k.fx.shake(now, 12.0, 0.5);
                            house.sound(Sound { name: "blow", loud: 1.0, pan: 0.0, cents: 0 });
                        }
                        if n == 1 && w >= 0.28 {
                            d.step += 1;
                            self.until = k.clock + self.board.falls(grid, k.clock) as f64 + 0.12;
                        }
                        n >= 2 && k.clock >= self.until
                    }
                    GREEN => {
                        let reels: Vec<usize> = (0..REELS).filter(|r| spots.iter().any(|i| i / ROWS == *r)).collect();
                        if n == 0 {
                            // (Between the first two rows: what's become twins is to be seen.)
                            k.say("TWINS!", lay.reels.center() - vec2(0.0, lay.cell.y * 0.5), 0.72, c[1]);
                            house.sound(Sound { name: "twins", loud: 1.0, pan: 0.0, cents: 0 });
                        }
                        while (d.step as usize - 5) < reels.len() && w >= (d.step - 5) as f32 * 0.11 {
                            let reel = reels[d.step as usize - 5];
                            for i in spots.iter().filter(|i| **i / ROWS == reel) {
                                self.board.cells[*i] = Cell { struck: Some(k.clock), ..Cell::of(grid[*i]) };
                                self.lands(k, *i, c, now, lay);
                            }
                            k.fx.shake(now, 4.0, 0.2);
                            d.step += 1;
                        }
                        let over = w >= reels.len() as f32 * 0.11 + 0.62;
                        if over {
                            self.there(grid);
                        }
                        over
                    }
                    BLUE => {
                        if n == 0 {
                            house.sound(Sound { name: "turn", loud: 1.0, pan: 0.0, cents: 0 });
                        }
                        while (d.step as usize - 5) < spots.len() && w >= (d.step - 5) as f32 * 0.09 {
                            let i = spots[d.step as usize - 5];
                            self.board.cells[i] = Cell { struck: Some(k.clock), ..Cell::of(grid[i]) };
                            self.lands(k, i, c, now, lay);
                            d.step += 1;
                        }
                        let over = w >= spots.len() as f32 * 0.09 + 0.48;
                        if over {
                            self.there(grid);
                        }
                        over
                    }
                    _ => {
                        // Bats, out of the cauldron: each comes down on one of them, and leaves a hat.
                        const FLY: f32 = 0.46;
                        if n == 0 {
                            house.sound(Sound { name: "bats", loud: 1.0, pan: 0.2, cents: 0 });
                        }
                        let (m, all) = (d.step as usize - 5, spots.len());
                        if m < all && w >= m as f32 * 0.13 {
                            k.flights.push(Flight { from: brew, to: lay.at(spots[m]), since: k.clock, long: FLY / fast, arch: 1.5 + 0.4 * hash(m as u64, 90), what: Flies::Symbol(BAT as usize, 0.95) });
                            d.step += 1;
                        }
                        for (m, i) in spots.iter().enumerate() {
                            if w >= m as f32 * 0.13 + FLY && self.board.cells[*i].sym != grid[*i] {
                                self.board.cells[*i] = Cell { struck: Some(k.clock), ..Cell::of(grid[*i]) };
                                self.lands(k, *i, c, now, lay);
                                for j in 0..4u64 {
                                    let a = j as f32 * 1.6;
                                    k.fx.add(Bit { at: lay.at(*i), vel: vec2(a.cos(), a.sin()) * side * 0.6, drag: 2.0, size: (side * 0.4, side * 0.9), born: now, life: 0.5, cell: bit::SMOKE + (j % 3) as u8, c: c[1], a: 0.35, layer: Layer::Board, ..Default::default() });
                                }
                                house.sound(Sound { name: "hat", loud: 0.9, pan: 0.0, cents: climb(m) / 2 });
                            }
                        }
                        let over = w >= all as f32 * 0.13 + FLY + 0.34;
                        if over {
                            self.there(grid);
                        }
                        over
                    }
                }
            }
            Beat::Pots { at, pays } => {
                while d.step < at.count_ones() && t >= d.step as f32 * 0.26 {
                    if let Some(i) = each(*at).nth(d.step as usize) {
                        self.board.cells[i].lit = Some(k.clock);
                        k.fx.add(Bit { at: lay.at(i), size: (side * 0.6, side * 2.6), born: now, life: 0.5, cell: bit::RING, c: SLIME, layer: Layer::Board, ..Default::default() });
                        k.fx.sparks(now, lay.at(i), 18, side * 6.0, side * 0.18, SLIME, 0.7, Layer::Board);
                        k.fx.shake(now, 5.0, 0.25);
                        house.sound(Sound { name: "pot", loud: 1.0, pan: 0.0, cents: climb(d.step as usize) });
                    }
                    d.step += 1;
                }
                if d.step == at.count_ones() && t >= at.count_ones() as f32 * 0.26 {
                    d.step += 1;
                    house.sound(Sound { name: "cackle", loud: 0.9, pan: 0.5, cents: 0 });
                    if *pays > 0 {
                        k.say(&commas(k.chips(*pays)), middle(lay, *at), 0.95, GOLD);
                        k.banks(*pays, 0.4);
                    }
                }
                t >= d.long
            }
            Beat::Midnight { .. } => {
                if d.step == 0 && t >= 0.35 {
                    d.step = 1;
                    k.asks();
                }
                // (It's over once it's picked, and what comes of that has come.)
                k.answered() && more
            }
            Beat::Strikes { number, .. } => {
                if d.step == 0 {
                    d.step = 1;
                    k.cards_down();
                    self.board.leaves(k.clock);
                    k.actor.feels(1);
                    // (What it was by day runs out of it; then it goes up and up.)
                    self.goes(k.clock, 1, 0.45);
                    (self.to, self.count) = ([0; JARS], [0; JARS]);
                    self.wins.0.clear();
                    k.fx.flash(now, VIOLET, 0.55, 0.7);
                    k.fx.shake(now, 9.0, 0.8);
                    house.sound(Sound { name: "rises", loud: 0.85, pan: 0.3, cents: 0 });
                }
                if d.step == 1 && t >= 0.72 {
                    d.step = 2;
                    self.number = (1, *number, k.clock, 0.95);
                }
                while d.step >= 2 && d.step < 15 && t >= 0.72 + (d.step - 2) as f32 * 0.073 {
                    self.boils = (0.3 + (d.step - 2) as f32 * 0.06).min(1.0);
                    k.fx.sparks(now, in_kettle(lay, BREW), 6, side * 5.0, side * 0.14, mix(SLIME, VIOLET, 0.4), 0.7, Layer::Over);
                    house.sound(Sound { name: "tick", loud: 0.32, pan: 0.5, cents: (d.step as i32 - 2) * 100 });
                    d.step += 1;
                }
                if d.step == 15 && t >= 1.67 {
                    d.step = 16;
                    self.erupts(k, in_kettle(lay, BREW), [VIOLET, SLIME], now, side);
                    house.sound(Sound { name: "slam", loud: 0.8, pan: 0.4, cents: 0 });
                }
                t >= d.long
            }
            _ => t >= d.long,
        }
    }

    fn steps(&mut self, k: &mut Kit, dt: f32, now: f64, lay: &Lay, house: &mut dyn House) {
        let want = if self.night.is_some() { 1.0 } else { 0.0 };
        self.deep += (want - self.deep) * (1.0 - (-2.2 * dt).exp());
        if (self.deep - want).abs() < 0.003 {
            self.deep = want;
        }
        self.boils *= (-1.6 * dt).exp();
        let (clock, side) = (k.clock, lay.side());
        self.pours.retain(|x| ((clock - x.since) as f32 * x.fast) < HOME);
        // (Another bet, or another way to spin, has jars of its own.)
        let still = k.still && self.night.is_none() && self.asked.is_none() && self.drops.is_empty() && self.pours.is_empty();
        if self.kept != (k.kept, k.play) && still && !self.board.cells.iter().any(|c| !c.landed || c.gone || c.out.is_some()) {
            self.remembers(k);
        }
        // What was on its way is there: in a jar, or in the cauldron.
        let mut plops = 0;
        let holds = self.holds(k);
        let here: Vec<usize> = self.drops.iter().filter(|x| clock >= x.at).map(|x| x.jar).collect();
        self.drops.retain(|x| clock < x.at);
        for j in here {
            // (With a pinch more, what's left to come is made up for as the last one lands.)
            let left = self.drops.iter().filter(|x| x.jar == j).count() as u32;
            self.count[j] = self.to[j] - ((self.to[j] - self.count[j].min(self.to[j])) * left / (left + 1));
            self.dropped[j] = clock;
            let (at, wide) = stands(lay, j);
            k.fx.sparks(now, mouth(at, wide, 0.0), 5, side * 2.2, side * 0.10, POTIONS[j][1], 0.5, Layer::Over);
            if plops < 2 {
                let full = self.count[j] as f32 / holds as f32;
                house.sound(Sound { name: "jar", loud: 0.55, pan: -0.5 + 0.3 * j as f32, cents: (full.min(1.0) * 1_200.0) as i32 });
            }
            plops += 1;
        }
        for (l, n) in self.level.iter_mut().zip(self.count) {
            *l += (n as f32 - *l) * (1.0 - (-9.0 * dt).exp());
        }
        if let Some((n, at)) = self.soon {
            if clock >= at {
                self.soon = None;
                self.goes(clock, n, 0.0);
                self.boils = self.boils.max(0.45);
                k.fx.sparks(now, in_kettle(lay, BREW), 10, side * 3.4, side * 0.13, SLIME, 0.6, Layer::Over);
                house.sound(Sound { name: "tick", loud: 0.45, pan: 0.5, cents: climb(k.chain.saturating_sub(1)) });
            }
        }
        // It splashes as it runs in.
        for x in &self.pours {
            let u = (clock - x.since) as f32 * x.fast;
            if (TIPPED..EMPTY).contains(&u) && k.fx.dice().f() < dt * 45.0 {
                let c = POTIONS[x.jar][1];
                k.fx.sparks(now, in_kettle(lay, BREW), 2, side * 2.6, side * 0.13, c, 0.5, Layer::Over);
            }
        }
        // What's landed is heard, and seen to.
        let l = self.board.lands(clock);
        for c in l.cols {
            house.sound(Sound { name: "land", loud: 0.7, pan: c as f32 / 4.0 * 0.8 - 0.4, cents: c as i32 * 40 });
            let foot = lay.at(c * ROWS + ROWS - 1) + vec2(0.0, side * 0.44);
            for j in 0..3 {
                let x = k.fx.dice().range(-0.45, 0.45);
                k.fx.add(Bit { at: foot + vec2(x * side, 0.0), vel: vec2(x * side * 2.0, -side * 0.22), drag: 2.5, size: (side * 0.20, side * 0.45), turn: j as f32, born: now, life: 0.42, cell: bit::SMOKE + (j % 3) as u8, c: Color32::from_rgb(196, 170, 214), a: 0.14, light: false, layer: Layer::Board, ..Default::default() });
            }
        }
        for i in l.cells.into_iter().filter(|i| self.board.cells[*i].sym == POT) {
            let cells = &self.board.cells;
            let n = cells.iter().filter(|c| c.sym == POT && c.landed && !c.gone && c.out.is_none()).count();
            house.sound(Sound { name: "pot", loud: 0.9, pan: (i / ROWS) as f32 / 4.0 * 0.8 - 0.4, cents: climb(n.saturating_sub(1)) });
            // (Two, and there's more to come.)
            if n == 2 && cells.iter().any(|c| !c.landed && c.from > 3.0) {
                house.sound(Sound { name: "wait", loud: 0.8, pan: 0.0, cents: 0 });
            }
            k.fx.add(Bit { at: lay.at(i), size: (side * 0.5, side * 1.9), born: now, life: 0.45, cell: bit::RING, c: SLIME, a: 0.9, layer: Layer::Board, ..Default::default() });
            k.fx.sparks(now, lay.at(i), 12, side * 4.0, side * 0.16, SLIME, 0.6, Layer::Board);
            k.fx.shake(now, 3.0, 0.2);
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, _house: &mut dyn House) {
        self.backdrop(k, p, lay, hall, now);
        self.reels(k, p, lay, now);
        self.frame(k, p, lay, now);
        // Its name, over her.
        let hat = PLACE.top / PLACE.him.y + 0.008;
        k.logo(p, lay, vec2(1_300.0, 720.0), lay.frame.right() - 350.0 * lay.k, hat + (HAT_AT - hat) * smooth(self.deep, 0.0, 1.0), now);
        self.herself(k, p, lay, now);
        self.cauldron(k, p, lay, now);
        self.poured(k, p, lay, now);
        if let Some((n, of)) = self.night {
            k.gauge(p, lay.meter, &n.max(1).to_string(), self.spun, n as f32 / of.max(1) as f32, &format!("of {of} spins"), [Color32::from_rgb(70, 48, 140), VIOLET], now);
        }
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        if let Some(t) = k.art.here("ways", How::AsItIs) {
            let size = fits(vec2(760.0, 760.0), vec2(r.width() * 0.84, r.height() * 0.50));
            let at = pos2(r.center().x, r.top() + r.height() * 0.335 + 2.0 * (now as f32 * 1.4 + way as f32).sin() * s);
            pic(p, t.id(), Rect::from_min_size(pos2(way as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)), at, size * (1.0 + 0.03 * hot), 0.0, ink(Color32::WHITE, a));
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(226, 214, 240));
        let (spins, begins) = RULES.ways[way];
        let begins = (begins[usize::from(self.asked == Some(true))] + 500) / 1_000;
        k.way(p, r, z, WAYS[way].0, &format!("{spins} spins"), WAYS[way].1, &format!("Her number starts at about x{begins}"), soft, a, house);
        // How wild it is: as many cauldrons of three.
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            for j in 0..3 {
                let at = pos2(r.center().x + (j as f32 - 1.0) * 40.0 * z, r.top() + r.height() * 0.925);
                let on = j <= 2 - way;
                pic(p, t.id(), sixteenth(POT as usize), at, Vec2::splat(36.0 * z), 0.0, ink(if on { Color32::WHITE } else { Color32::from_gray(80) }, a));
            }
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("pot", How::AsItIs) {
            pic(p, t.id(), WHOLE, r.center(), fits(KETTLE, r.size()), 0.03 * (now * 1.7).sin(), ink(Color32::WHITE, a));
        }
    }

    fn seated(&self) -> bool {
        self.night.is_some()
    }

    fn music(&self) -> &'static str {
        if self.night.is_some() { "midnight" } else { "kitchen" }
    }

    fn badge(&self, way: u8) -> usize {
        // (Two of everything; the moon; and a cauldron that boils.)
        match way {
            1 => STARS,
            2 => 1,
            _ => POT as usize,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "Three of a kind, side by side, and they burst.",
            "Every burst adds one to her number.",
            "Toadstools, frogs, crystals, bats: it all goes in a jar.",
            "Every full jar is good for something.",
            "The cat only watches. The cat's the boss.",
            "Three cauldrons, and it's midnight.",
            "The red one doubles it twice.",
            "Stir clockwise. Always clockwise.",
            "That frog volunteered.",
        ]
    }
}

/// One that's burst: a puff of its colour, a few bubbles, and sparks.
fn poof(k: &mut Kit, at: Pos2, side: f32, c: Color32, now: f64) {
    k.fx.add(Bit { at, size: (side * 0.4, side * 1.2), born: now, life: 0.30, cell: bit::RING, c, a: 0.42, layer: Layer::Board, ..Default::default() });
    k.fx.add(Bit { at, size: (side * 1.7, side * 0.9), born: now, life: 0.26, cell: bit::SOFT, c, a: 0.75, layer: Layer::Board, ..Default::default() });
    // (Puffs that go out from its middle and up, each in a time of its own.)
    for j in 0..6u8 {
        let (turn, far, t2, l) = {
            let d = k.fx.dice();
            (j as f32 * 1.047 + d.range(0.0, 0.9), d.range(0.5, 1.15), d.range(0.0, 6.0), d.range(0.42, 0.72))
        };
        let v = Vec2::angled(turn) * side * far;
        k.fx.add(Bit { at: at + v * 0.14, vel: v * 1.9 - vec2(0.0, side * 0.40), drag: 3.2, size: (side * 0.30, side * 0.92), turn: t2, spin: 1.1, born: now, life: l, cell: bit::SMOKE + j % 3, c, a: 0.36, layer: Layer::Board, ..Default::default() });
    }
    // Bubbles.
    for _ in 0..4 {
        let (x, y, up, s, l) = {
            let d = k.fx.dice();
            (d.range(-0.38, 0.38), d.range(-0.34, 0.36), d.range(0.28, 0.60), d.range(0.07, 0.19), d.range(0.70, 1.25))
        };
        let (at, vel) = (at + vec2(x, y) * side, vec2(x * 0.7, -up) * side);
        k.fx.add(Bit { at, vel, drag: 1.2, size: (side * s, side * s * 1.35), born: now, life: l, cell: bit::HOOP, c, layer: Layer::Board, ..Default::default() });
    }
    k.fx.sparks(now, at, 9, side * 3.2, side * 0.13, mix(c, Color32::WHITE, 0.3), 0.55, Layer::Board);
}

impl Double {
    /// The cauldron boils over.
    fn erupts(&self, k: &mut Kit, brew: Pos2, c: [Color32; 2], now: f64, side: f32) {
        k.fx.sparks(now, brew, 46, side * 8.0, side * 0.18, mix(c[1], Color32::WHITE, 0.2), 0.9, Layer::Over);
        k.fx.add(Bit { at: brew, size: (side * 0.8, side * 4.2), born: now, life: 0.5, cell: bit::RING, c: c[1], ..Default::default() });
        k.fx.add(Bit { at: brew, size: (side * 3.4, side * 1.6), born: now, life: 0.45, cell: bit::SOFT, c: c[1], a: 0.9, ..Default::default() });
        for j in 0..7u64 {
            let a = -std::f32::consts::FRAC_PI_2 + (hash(j, 95) - 0.5) * 1.7;
            k.fx.add(Bit { at: brew, vel: vec2(a.cos(), a.sin()) * side * (2.2 + 2.0 * hash(j, 96)), drag: 1.4, fall: -side * 0.8, size: (side * 0.5, side * 1.5), turn: j as f32, spin: 0.8, born: now, life: 0.95, cell: bit::SMOKE + (j % 3) as u8, c: c[1], a: 0.34, ..Default::default() });
        }
        k.fx.shake(now, 8.0, 0.4);
        k.fx.flash(now, c[1], 0.16, 0.3);
    }
}

const _: () = assert!(BOTTLE + JARS < STARS);

#[cfg(test)]
mod tests {
    use super::*;

    /// The brew simmers: however it boils, a bubble drifts up at a pace of its own, none is anywhere else a moment later, and there's quiet between two of them.
    #[test]
    fn the_brew_takes_its_time() {
        let (mut most, mut seen, frames) = (0.0f32, 0, 60 * 90);
        for i in 0..BUBBLES {
            let mut was = None::<Vec2>;
            for f in 0..frames {
                // (At its fastest: as it boils over.)
                let now = bubble(f as f64 / 60.0 * 1.6, i);
                if let (Some(w), Some((at, big, a))) = (was, now) {
                    most = most.max((at - w).length() * 60.0);
                    assert!((0.0..=1.0).contains(&a) && big.x < 60.0 && at.x.abs() < 160.0 && at.y < 34.0, "bubble {i}: {at:?}, {big:?}, {a}");
                }
                (was, seen) = (now.map(|x| x.0), seen + now.is_some() as usize);
            }
        }
        // (The cauldron's picture is 521 dots wide: at rest that's a twelfth of it a second, and it was a third.)
        assert!((20.0..75.0).contains(&most), "{most} dots a second at the most");
        let there = seen as f32 / (frames * BUBBLES as usize) as f32;
        assert!((0.55..0.72).contains(&there), "{there} of the time");
    }
}
