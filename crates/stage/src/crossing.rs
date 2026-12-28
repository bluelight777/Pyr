//! The golden bridge of Fortune of Asgard (0.18), once its fifteen stones are set: slabs over the clouds, one after another into the sun, the three jackpots' gates on the first, the seventh and the last of
//! them, and three shields in every gap. What's in hand is taken, or a shield's stepped on.
//!
//! It's drawn as it is, in depth: x to the right, y up, z on along the bridge, one of these about as long as whoever crosses it is tall. The camera stands on a slab, walks over the shield that held, or falls.

use egui::epaint::Vertex;
use egui::{Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureId, Vec2, pos2, vec2};
use pyr_poker::casino::show::Since;
use pyr_poker::casino::show::asgard::{FALL, GATES, STEPS, grown, in_hand, jackpot};

use crate::art::{Art, How};
use crate::asgard::{Asgard, BEAM, CHEERS, GOLD, NIGHT, PLACE, PURSE, SIGNS, SNOW, SUN, meter_room, on, plaque};
use crate::brush::{WHOLE, back, ink, light, mix, out, over, pic, quad, smooth};
use crate::fx::{Bit, Layer, bit, lightning, uv};
use crate::kit::{Flies, Flight, Kit, Lay, climb, hash};
use crate::moon::face;
use crate::num::commas;
use crate::{House, Sound};

/// How far one slab is from the next; where one begins and ends, seen from where somebody stands on it; how wide it is from its middle, and how thick.
const APART: f32 = 3.6;
const SLAB: (f32, f32) = (0.7, 2.95);
const HALF: f32 = 1.9;
const THICK: f32 = 0.26;
/// The shields in a gap: how far ahead, how far beside each other, and how big from the middle.
const AHEAD: f32 = 3.6;
const ASIDE: f32 = 0.75;
const SHIELD: f32 = 0.345;
/// How high the rails are, and the posts at their ends, and where; and how high a gate is.
const RAIL: f32 = 0.42;
const POST: f32 = 0.66;
const EDGE: f32 = 1.93;
const GATE: f32 = 3.5;
/// How far away the picture is that all this is seen on, in heights of the page; and how far up that is what's straight ahead.
const FAR: f32 = 1.07;
const LEVEL: f32 = 0.518;

/// When what I step on has held or hasn't, when I walk on, and when I'm there.
const TELLS: f32 = 0.62;
const WALKS: (f32, f32) = (0.76, 1.84);
/// When it's all white, on the way down.
const WHITE: f32 = 0.96;

const FIRE: Color32 = Color32::from_rgb(255, 146, 58);
const HAZE: Color32 = Color32::from_rgb(238, 206, 146);
/// The clouds somebody falls through.
const CLOUD: Color32 = Color32::from_rgb(142, 160, 198);
const STORM: Color32 = Color32::from_rgb(150, 184, 255);
/// Copper, silver, gold.
const METALS: [[Color32; 2]; 3] = [
    [Color32::from_rgb(236, 150, 98), Color32::from_rgb(140, 70, 38)],
    [Color32::from_rgb(232, 238, 248), Color32::from_rgb(124, 134, 154)],
    [Color32::from_rgb(255, 224, 130), Color32::from_rgb(190, 126, 40)],
];
const NAMES: [&str; 3] = ["MINI", "MAJOR", "GRAND"];

/// Where things are on the page.
#[derive(Clone, Copy, Debug)]
struct Page {
    /// How high it counts for: as high as it is, or less if it's narrow.
    u: f32,
    /// Down the middle of what's free, between the ladder and whoever stands there; and the page's foot.
    cx: f32,
    foot: f32,
    /// All that can be won on it, one over the other.
    ladder: Rect,
    /// Where the frame's picture would be, whose top is the lintel.
    lintel: Rect,
    /// What's pressed to take what's in hand.
    plate: Rect,
}

fn page(lay: &Lay) -> Page {
    let a = lay.area;
    let edge = (a.height() * 0.018).max(4.0);
    let wide = (a.height() * 0.262).min(a.width() * 0.255);
    let left = a.left() + edge * 2.0 + wide;
    let right = lay.him.map_or(a.right() - edge, |r| r.left() + r.width() * 0.13);
    let free = (right - left).max(1.0);
    let u = a.height().min(free / 0.70);
    let cx = (left + right) / 2.0;
    let tall = a.height() * 0.90;
    let ladder = Rect::from_min_size(pos2(a.left() + edge, a.center().y - tall / 2.0), vec2(wide, tall));
    let w = (free * 1.0).min(a.height() * 0.92);
    let lintel = Rect::from_min_size(pos2(cx - w / 2.0, a.top() - w * 0.004), vec2(w, w * PLACE.frame.y / PLACE.frame.x));
    let plate = Rect::from_center_size(pos2(cx, a.bottom() - 0.068 * u), vec2(0.52 * u, 0.106 * u));
    Page { u, cx, foot: a.bottom(), ladder, lintel, plate }
}

/// One rung of the ladder: the gates' are taller.
fn rung(l: Rect, step: usize) -> Rect {
    let high = |s: usize| if GATES.contains(&s) { 1.62 } else { 1.0 };
    let unit = l.height() / (0..=STEPS).map(high).sum::<f32>();
    let bottom = l.bottom() - (0..step).map(high).sum::<f32>() * unit;
    Rect::from_min_max(pos2(l.left(), bottom - high(step) * unit), pos2(l.right(), bottom)).shrink2(vec2(0.0, unit * 0.07))
}

/// Where I am, and how that's put on the page.
#[derive(Clone, Copy, Debug)]
struct View {
    cx: f32,
    hy: f32,
    f: f32,
    x: f32,
    y: f32,
    z: f32,
}

impl View {
    fn on(&self, x: f32, y: f32, z: f32) -> Pos2 {
        let d = (z - self.z).max(0.2);
        pos2(self.cx + self.f * (x - self.x) / d, self.hy + self.f * (self.y - y) / d)
    }

    /// How big one is there.
    fn scale(&self, z: f32) -> f32 {
        self.f / (z - self.z).max(0.2)
    }
}

/// How somebody sees it who stands on one of its slabs.
fn standing(g: &Page, step: usize) -> View {
    View { cx: g.cx, hy: g.foot - LEVEL * g.u, f: FAR * g.u, x: 0.0, y: 1.0, z: step as f32 * APART }
}

/// What there is to press: the plate that takes it, and the three shields ahead.
fn spots(lay: &Lay) -> [Rect; 4] {
    let g = page(lay);
    let v = standing(&g, 0);
    let r = SHIELD * v.scale(AHEAD);
    std::array::from_fn(|i| if i == 0 { g.plate } else { Rect::from_center_size(v.on((i as f32 - 2.0) * ASIDE, 0.0, AHEAD), vec2(2.08 * r, 1.44 * r)) })
}

/// How much of the haze there is so far off.
fn deep(d: f32) -> f32 {
    over(d, 4.2, 47.0).powf(0.60)
}

/// A mesh of so many by so many, each corner as `f` has it.
fn sheet(m: &mut Mesh, cols: usize, rows: usize, f: impl Fn(f32, f32) -> (Pos2, Pos2, Color32)) {
    let from = m.vertices.len() as u32;
    for r in 0..=rows {
        for c in 0..=cols {
            let (pos, uv, color) = f(c as f32 / cols as f32, r as f32 / rows as f32);
            m.vertices.push(Vertex { pos, uv, color });
        }
    }
    let wide = cols as u32 + 1;
    for r in 0..rows as u32 {
        for c in 0..cols as u32 {
            let i = from + r * wide + c;
            m.indices.extend([i, i + 1, i + wide, i + 1, i + wide + 1, i + wide]);
        }
    }
}

/// A fire in a bowl, so wide.
fn flame(m: &mut Mesh, at: Pos2, big: f32, now: f64, seed: u64, a: f32) {
    let t = now as f32;
    let beat = 0.92 + 0.06 * (t * 9.0 + seed as f32).sin() + 0.04 * (t * 23.0 + seed as f32 * 2.3).sin();
    quad(m, uv(bit::SOFT), at - vec2(0.0, big * 0.4), Vec2::splat(big * 4.4 * beat), 0.0, light(FIRE, 0.44 * a));
    for j in 0..8u64 {
        let u = (now * (1.15 + 0.6 * hash(j, seed + 5) as f64) + hash(j, seed) as f64).fract() as f32;
        let x = (hash(j, seed + 9) - 0.5) * big * 0.60 * (1.0 - u) + (t * 7.0 + j as f32 * 2.1 + seed as f32).sin() * big * 0.08 * u;
        let size = vec2(big * (1.05 - 0.66 * u), big * (1.45 - 0.60 * u));
        let c = mix(Color32::from_rgb(255, 230, 146), Color32::from_rgb(255, 92, 26), (u * 1.5).min(1.0));
        quad(m, uv(bit::SOFT), at + vec2(x, -big * (0.10 + 1.25 * u)), size, 0.0, light(c, a * (1.0 - u) * over(u, 0.0, 0.08) * 0.95));
    }
}

/// What's going on on it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    /// The machine goes down into the clouds, and it rises out of them.
    Rises,
    /// Somebody stands there, and is asked.
    Stands,
    /// On to a shield; and over it, if it holds.
    Treads { on: usize, broke: usize },
    Falls,
    /// A jackpot's taken, for that much and what it's grown by.
    Takes { jackpot: usize, paid: u64 },
    /// Home again, in so many seconds.
    Home { long: f32 },
}

pub struct Crossing {
    what: What,
    since: f64,
    /// How many steps are behind us.
    step: usize,
    /// How much of the page is the bridge's.
    there: f32,
    /// When the shields ahead came up, and when the ladder was last climbed.
    fresh: f64,
    climbed: f64,
    /// How much of what's going on has been seen to.
    did: u32,
    /// What the jackpot that was taken had grown by, or what a fall pays; and since when there's nothing more to celebrate.
    extra: u64,
    pays: u64,
    over: Option<f64>,
    /// How far the jackpots had grown when one was taken: what's written here stays as it was then, though their meters begin again.
    was: Option<Since>,
}

impl Crossing {
    pub fn new(clock: f64) -> Crossing {
        Crossing { what: What::Rises, since: clock, step: 0, there: 0.0, fresh: clock + 2.2, climbed: -10.0, did: 0, extra: 0, pays: 0, over: None, was: None }
    }

    /// Its pictures.
    pub fn pics(a: &mut Art, ctx: &Context, area: Rect) {
        let dots = ctx.pixels_per_point();
        a.pic(ctx, "sky", How::AsItIs, ((area.width().max(area.height() * 16.0 / 9.0) * 1.25 * dots) as u32).min(3840));
        let high = area.height() * dots;
        for (name, wide, most) in [("road", 1.0, 1024), ("rail", 0.75, 1330), ("gates", 1.6, 2100), ("shields", 1.02, 1920), ("letters", 0.80, 2048), ("plate", 0.21, 500)] {
            a.pic(ctx, name, How::AsItIs, ((high * wide) as u32).clamp(512.min(most), most));
        }
    }

    pub fn there(&self) -> f32 {
        self.there
    }

    /// How long it's been rising, or nothing at all.
    pub fn rising(&self, clock: f64) -> f32 {
        if self.what == What::Rises { (clock - self.since) as f32 } else { 0.0 }
    }

    /// Whether there's anything to press on it.
    pub fn open(&self) -> bool {
        !matches!(self.what, What::Falls | What::Home { .. })
    }

    /// What a jackpot that was taken had grown by: that's on top of the most there is.
    pub fn extra(&self) -> u64 {
        self.extra
    }

    /// What's in hand after so many steps, in chips.
    fn worth(&self, k: &Kit, step: usize) -> u64 {
        in_hand(k.bet, step, self.was.unwrap_or(k.pots))
    }

    /// What's written on the plate at our feet. (At a gate it's that jackpot; between two of them it's been more than the last one for a while.)
    fn plate_says(&self) -> String {
        match (GATES.iter().position(|g| *g == self.step), matches!(self.what, What::Takes { .. })) {
            (Some(j), false) => format!("TAKE THE {}", NAMES[j]),
            (None, false) => "TAKE IT HOME".to_string(),
            (Some(j), true) => format!("THE {} IS YOURS", NAMES[j]),
            (None, true) => "IT'S YOURS".to_string(),
        }
    }

    fn is(&mut self, what: What, clock: f64) {
        (self.what, self.since, self.did) = (what, clock, 0);
    }

    // ---------------------------------------------------------------------- what happens on it

    /// It stands: how long that takes.
    pub fn stands(&mut self, k: &mut Kit, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        k.hush();
        k.say(SIGNS[4], lay.reels.center(), 1.2, GOLD);
        k.fx.flash(now, SUN, 0.35, 0.7);
        k.fx.shake(now, 9.0, 1.2);
        house.sound(Sound { name: "bridge", loud: 1.0, pan: 0.0, cents: 0 });
        house.music(Some("walk"));
        2.70
    }

    /// Onto that shield; that one would have broken (or has).
    #[allow(clippy::too_many_arguments)]
    pub fn treads(&mut self, k: &mut Kit, on: usize, broke: usize, step: usize, _now: f64, _lay: &Lay, house: &mut dyn House) -> f32 {
        k.cards_down();
        self.step = if on == broke { step } else { step - 1 };
        self.there = 1.0;
        self.is(What::Treads { on, broke }, k.clock);
        house.sound(Sound { name: "breath", loud: 1.0, pan: (on as f32 - 1.0) * 0.3, cents: 0 });
        if on == broke { TELLS + 0.04 } else { WALKS.1 + 0.06 }
    }

    /// It didn't hold.
    pub fn falls(&mut self, k: &mut Kit, from: usize, paid: u64, now: f64, _lay: &Lay, house: &mut dyn House) -> f32 {
        k.cards_down();
        self.step = from;
        self.is(What::Falls, k.clock);
        self.pays = paid;
        k.fx.shake(now, 14.0, 0.7);
        house.sound(Sound { name: "falls", loud: 1.0, pan: 0.0, cents: 0 });
        2.05
    }

    /// It's taken.
    #[allow(clippy::too_many_arguments)]
    pub fn takes(&mut self, k: &mut Kit, step: usize, jackpot: usize, paid: u64, now: f64, _lay: &Lay, house: &mut dyn House) -> f32 {
        k.cards_down();
        (self.step, self.there) = (step, 1.0);
        self.was = Some(k.pots);
        // (As it's paid: to the nearest chip by itself.)
        self.extra = k.chips(grown(k.pots)[jackpot]) * 100 / k.bet.max(1);
        self.is(What::Takes { jackpot, paid }, k.clock);
        k.crowned = Some((1 + jackpot, [2, 4, 5][jackpot]));
        k.actor.does(CHEERS, now + 0.8 / k.pace() as f64);
        k.fx.flash(now, GOLD, 0.40, 0.7);
        k.fx.shake(now, 7.0, 0.6);
        house.sound(Sound { name: "takes", loud: 1.0, pan: 0.0, cents: jackpot as i32 * 200 });
        1.45
    }

    /// Another spin's been asked for: home, quickly.
    pub fn goes(&mut self, clock: f64) {
        if self.open() {
            self.is(What::Home { long: 0.35 }, clock);
        }
    }

    /// Goes on with it, `t` after that began. Whether it's over.
    #[allow(clippy::too_many_arguments)]
    pub fn goes_on(&mut self, k: &mut Kit, long: f32, t: f32, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let g = page(lay);
        match self.what {
            What::Rises => {
                while (self.did as usize) <= STEPS && t >= 1.10 + 0.075 * self.did as f32 {
                    // (The farther off, the softer.)
                    let m = self.did as usize;
                    house.sound(Sound { name: "slab", loud: 0.95 - 0.055 * m as f32, pan: if m % 2 == 0 { -0.25 } else { 0.25 }, cents: m as i32 * 100 });
                    if m == 0 {
                        k.fx.shake(now, 5.0, 0.4);
                    }
                    self.did += 1;
                }
                if t >= 2.62 {
                    self.is(What::Stands, k.clock);
                    self.climbed = k.clock;
                }
            }
            What::Treads { on, broke } => self.walks(k, on, broke, t, now, lay, house),
            What::Falls => {
                if self.did == 0 && t >= WHITE {
                    self.did = 1;
                    house.music(Some("day"));
                    // (And down onto the ledge comes what a fall pays.)
                    let to = Lay::of(lay.area, &PLACE).sum;
                    k.flights.push(Flight { from: to - vec2(0.0, lay.area.height() * 0.62), to, since: k.clock + 0.15, long: 0.42, arch: 0.0, what: Flies::Symbol(PURSE, 1.5) });
                }
                if self.did == 1 && t >= WHITE + 0.56 {
                    self.did = 2;
                    let to = Lay::of(lay.area, &PLACE).sum;
                    k.banks(self.pays, 0.35);
                    k.fx.sparks(now, to, 26, lay.area.height() * 0.5, lay.area.height() * 0.018, GOLD, 0.7, Layer::Over);
                    house.sound(Sound { name: "purse", loud: 0.95, pan: 0.0, cents: 0 });
                }
                return t >= long;
            }
            What::Takes { jackpot, paid } => {
                // Out of its meter it all comes down to me.
                while self.did < 16 && t >= 0.10 + 0.042 * self.did as f32 {
                    let r = meter_room(&self.lintel(lay, &g), jackpot);
                    let (x, y) = (hash(self.did as u64, 21) - 0.5, hash(self.did as u64, 22) - 0.5);
                    let to = g.plate.center() + vec2(x * g.plate.width() * 0.7, 0.0);
                    k.flights.push(Flight { from: r.center() + vec2(x * r.width() * 0.8, y * r.height() * 0.5), to, since: k.clock, long: 0.46, arch: 0.4 * x, what: Flies::Light(GOLD) });
                    self.did += 1;
                }
                if self.did == 16 && t >= 0.80 {
                    self.did = 17;
                    k.banks(paid + self.extra, 0.5);
                    let (at, big) = (g.plate.center(), g.u * 0.10);
                    k.fx.strike(now, at, big, GOLD);
                    k.fx.sparks(now, at, 60, g.u * 1.1, g.u * 0.022, GOLD, 1.1, Layer::Over);
                    k.fx.flash(now, SUN, 0.45, 0.6);
                    house.sound(Sound { name: "gold", loud: 1.0, pan: 0.0, cents: 0 });
                }
                return t >= long;
            }
            _ => {}
        }
        if t < long {
            return false;
        }
        if !k.asking() {
            // (What comes of it is here already: it broke, or it was the last. If not, it's asked how it goes on.)
            if more {
                return true;
            }
            k.asks();
            return false;
        }
        k.answered() && more
    }

    /// On a shield: whether it holds, and on over it.
    #[allow(clippy::too_many_arguments)]
    fn walks(&mut self, k: &mut Kit, on: usize, broke: usize, t: f32, now: f64, lay: &Lay, house: &mut dyn House) {
        let (g, holds) = (page(lay), on != broke);
        let pan = (on as f32 - 1.0) * 0.3;
        if self.did == 0 && t >= TELLS {
            self.did = 1;
            let (at, r) = self.shield(&self.view(k, lay, Vec2::ZERO, now), on);
            if holds {
                k.fx.flash(now, GOLD, 0.20, 0.45);
                k.fx.add(Bit { at, size: (r * 1.2, r * 5.0), born: now, life: 0.5, cell: bit::RING, c: GOLD, a: 0.9, layer: Layer::Board, ..Default::default() });
                k.fx.sparks(now, at, 30, r * 9.0, r * 0.22, SUN, 0.7, Layer::Board);
                house.sound(Sound { name: "holds", loud: 1.0, pan, cents: climb(self.step) });
            } else {
                k.fx.smash(now, at, r * 1.25, [Color32::from_rgb(120, 132, 150), GOLD], 42);
                k.fx.flash(now, SNOW, 0.35, 0.35);
                k.fx.shake(now, 16.0, 0.6);
                house.sound(Sound { name: "breaks", loud: 1.0, pan, cents: 0 });
            }
        }
        if !holds {
            return;
        }
        if self.did == 1 && t >= TELLS + 0.18 {
            // The one that would have broken does.
            self.did = 2;
            let (at, r) = self.shield(&self.view(k, lay, Vec2::ZERO, now), broke);
            k.fx.smash(now, at, r * 0.8, [Color32::from_rgb(120, 132, 150), Color32::from_rgb(214, 170, 90)], 20);
            house.sound(Sound { name: "cracks", loud: 0.7, pan: (broke as f32 - 1.0) * 0.6, cents: 0 });
        }
        for (n, at) in [(2, 0.98f32), (3, 1.32), (4, 1.62)] {
            if self.did == n && t >= at {
                self.did = n + 1;
                house.sound(Sound { name: "tread", loud: 0.75, pan: if n % 2 == 0 { -0.12 } else { 0.12 }, cents: -(n as i32 % 2) * 100 });
            }
        }
        if self.did == 5 && t >= WALKS.1 {
            self.step = (self.step + 1).min(STEPS);
            self.is(What::Stands, k.clock);
            (self.fresh, self.climbed) = (k.clock, k.clock);
            house.sound(Sound { name: "drum", loud: 1.0, pan: 0.0, cents: climb(self.step - 1) });
            let r = rung(g.ladder, self.step);
            k.fx.sparks(now, r.center(), 16, g.u * 0.45, g.u * 0.014, GOLD, 0.6, Layer::Over);
            if GATES.contains(&self.step) {
                // (Through the Major's gate, or the Grand's.)
                k.fx.flash(now, METALS[jackpot(self.step)][0], 0.45, 0.8);
                k.fx.shake(now, 6.0, 0.5);
                k.actor.does(CHEERS, now + 0.5);
                house.sound(Sound { name: "gate", loud: 1.0, pan: 0.0, cents: 0 });
            }
        }
    }

    /// What goes by itself. Whether it's all over, and we're home.
    pub fn steps(&mut self, k: &mut Kit) -> bool {
        // (A jackpot's been celebrated: a last look at the bridge, and home.)
        if matches!(self.what, What::Takes { .. }) && k.still {
            let since = *self.over.get_or_insert(k.clock);
            if k.clock - since > 0.45 {
                self.is(What::Home { long: 0.95 }, k.clock);
            }
        }
        let t = (k.clock - self.since) as f32;
        self.there = match self.what {
            What::Rises => smooth(t, 0.80, 1.80),
            What::Falls => f32::from(t < WHITE),
            What::Home { long } => 1.0 - smooth(t, 0.0, long),
            _ => 1.0,
        };
        match self.what {
            What::Falls => t > 2.10,
            What::Home { long } => t >= long,
            _ => false,
        }
    }

    pub fn choices(&self, lay: &Lay) -> Vec<Rect> {
        spots(lay).to_vec()
    }

    // ---------------------------------------------------------------------- how that's drawn

    /// Where we are just now.
    fn view(&self, k: &Kit, lay: &Lay, hall: Vec2, now: f64) -> View {
        let (t, n) = ((k.clock - self.since) as f32, now as f32);
        let mut v = standing(&page(lay), self.step);
        (v.cx, v.hy) = (v.cx + hall.x, v.hy + hall.y);
        // (Whoever stands there breathes.)
        (v.x, v.y) = (0.010 * (n * 0.61).sin(), 1.0 + 0.008 * (n * 0.93).sin());
        match self.what {
            What::Rises => v.z -= 3.4 * (1.0 - smooth(t, 1.20, 2.62)),
            What::Treads { on, broke } => {
                let lean = 0.30 * smooth(t, 0.0, 0.50);
                v.z += lean;
                if on != broke {
                    let u = smooth(t, WALKS.0, WALKS.1);
                    v.z += (APART - lean) * u;
                    v.x += (on as f32 - 1.0) * ASIDE * 0.80 * (std::f32::consts::PI * u).sin();
                    v.y += 0.045 * (std::f32::consts::PI * 3.0 * u).sin().abs();
                }
            }
            What::Falls => {
                v.z += 0.30 + 0.75 * t.min(WHITE);
                v.y -= 8.0 * t.min(WHITE).powi(2);
            }
            What::Home { .. } | What::Stands | What::Takes { .. } => {}
        }
        v
    }

    /// Where one of the shields ahead is, and how big from its middle.
    fn shield(&self, v: &View, i: usize) -> (Pos2, f32) {
        let z = self.step as f32 * APART + AHEAD;
        (v.on((i as f32 - 1.0) * ASIDE, 0.0, z), SHIELD * v.scale(z))
    }

    /// The frame's picture as the lintel has it: only what's over its beam is there to be seen. It's the machine's own crest: it goes up there as the rest of that goes down, and comes back to it.
    fn lintel(&self, lay: &Lay, g: &Page) -> Lay {
        let (from, e) = (Lay::of(lay.area, &PLACE).frame, self.there);
        let frame = Rect::from_min_size(from.min + (g.lintel.min - from.min) * e, from.size() + (g.lintel.size() - from.size()) * e);
        Lay { frame, k: frame.width() / PLACE.frame.x, ..*lay }
    }

    /// What the next step's worth, on a plate that hangs from the lintel. `asks`: how much it's come down from behind it.
    #[allow(clippy::too_many_arguments)]
    fn hangs(&self, a: &Asgard, k: &Kit, p: &Painter, g: &Page, beam: f32, gilded: &egui::TextureHandle, now: f64, asks: f32) {
        let (Some(plate), Some(fx)) = (k.art.here("plate", How::AsItIs), k.art.here("fx", How::AsItIs)) else { return };
        let gate = GATES.iter().position(|g| *g == self.step + 1);
        let head = gate.map_or("IF IT HOLDS".to_string(), |j| format!("THE {}, IF IT HOLDS", NAMES[j]));
        let text = commas(self.worth(k, self.step + 1));
        let tall = 0.142 * g.u;
        let (high, small) = ((0.066 * g.u).min(0.60 * g.u / k.glyphs.wide(&text, 1.0).max(0.1)), a.gilt.fits(&head, 0.0240 * g.u, 0.56 * g.u));
        let wide = (k.glyphs.wide(&text, high).max(a.gilt.wide(&head, small)) + 0.10 * g.u).max(0.34 * g.u);
        let gap = 0.012 * g.u;
        let r = Rect::from_min_size(pos2(g.cx - wide / 2.0, beam + gap - (1.0 - asks) * (tall + gap) * 1.05), vec2(wide, tall));
        // Two chains; the shadow it throws; and it.
        for x in [r.left() + wide * 0.16, r.right() - wide * 0.16] {
            let w = (0.0065 * g.u).max(1.5);
            p.rect_filled(Rect::from_min_max(pos2(x - w, beam - gap), pos2(x + w, r.top() + w)), 0.0, Color32::from_rgb(52, 30, 14));
            p.rect_filled(Rect::from_min_max(pos2(x - w * 0.55, beam - gap), pos2(x + w * 0.45, r.top() + w)), 0.0, Color32::from_rgb(236, 184, 88));
        }
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, tall * 0.10), r.size() * vec2(1.30, 1.75), 0.0, ink(NIGHT, 0.70));
        plaque(p, plate.id(), r, tall * 0.095, Color32::WHITE);
        a.gilt.draw(p, gilded, &head, pos2(r.center().x, r.top() + tall * 0.250), small, 0.0, Color32::WHITE);
        k.number(p, &text, pos2(r.center().x, r.top() + tall * 0.615), high * (1.0 + 0.012 * (now as f32 * 3.0).sin()), 1.0);
    }

    /// The sky, and the bridge that leads into it.
    pub fn behind(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let a = self.there;
        let art = ["fx", "sky", "road", "rail", "gates", "shields"].map(|n| k.art.here(n, How::AsItIs));
        let [Some(fx), Some(sky), Some(road), Some(rail), Some(gates), Some(shields)] = art else { return };
        if a <= 0.0 {
            return;
        }
        let (v, area, t) = (self.view(k, lay, hall, now), lay.area, now as f32);
        // As big as it takes for the sun to be where the bridge goes. (A little bigger yet, for when it all shakes.)
        let sun = vec2(0.499, 0.482);
        let wide = ((v.cx - area.left()) / sun.x).max((area.right() - v.cx) / (1.0 - sun.x)).max(((v.hy - area.top()) / sun.y).max((area.bottom() - v.hy) / (1.0 - sun.y)) * 16.0 / 9.0) * 1.035;
        let r = Rect::from_min_size(pos2(v.cx, v.hy) - vec2(wide * sun.x, wide * 9.0 / 16.0 * sun.y), vec2(wide, wide * 9.0 / 16.0));
        let at = |x: f32, y: f32| r.min + r.size() * vec2(x, y);
        pic(p, sky.id(), WHOLE, r.center(), r.size(), 0.0, ink(Color32::WHITE, a));
        // The nearer the Grand is, the more there is of its light.
        let near = self.step as f32 / STEPS as f32;
        let mid = pos2(v.cx, v.hy);
        pic(p, fx.id(), uv(bit::RAYS), mid, Vec2::splat(r.height() * (0.95 + 0.35 * near)), t * 0.05, light(SUN, (0.16 + 0.24 * near) * a));
        pic(p, fx.id(), uv(bit::SOFT), mid, vec2(r.width() * 0.62, r.height() * 0.62), 0.0, light(SUN, (0.26 + 0.24 * near + 0.03 * (t * 0.8).sin()) * a));
        // Now and then there's lightning, far off on one side or the other: all of it lights up for a moment.
        let (n, every) = ((now / 5.2).floor(), 5.2);
        let u = (now - n * every - hash(n as u64, 91) as f64 * 3.0) as f32;
        let bolt = if u > 0.0 && u < 0.55 { (1.0 - u / 0.55) * if (u / 0.05) as u32 % 4 == 2 { 0.45 } else { 1.0 } } else { 0.0 };
        if bolt > 0.0 {
            let x = if hash(n as u64, 92) < 0.5 { 0.10 + 0.10 * hash(n as u64, 93) } else { 0.80 + 0.10 * hash(n as u64, 93) };
            pic(p, fx.id(), uv(bit::SOFT), at(x, 0.26), vec2(r.width() * 0.40, r.height() * 0.80), 0.0, light(STORM, 0.55 * bolt * a));
            lightning(p, fx.id(), at(x - 0.03, 0.02), at(x + 0.03 * hash(n as u64, 94), 0.47), n as u64 * 31 + (u / 0.05) as u64, r.height() * 0.0055, STORM, bolt * a, 1.0, 4);
        }
        // From the farthest slab to the one we're on.
        for m in (0..=STEPS).rev() {
            let own = m as f32 * APART;
            if own + AHEAD + 1.4 < v.z {
                continue;
            }
            self.clouds(p, fx.id(), &v, m, now, a);
            if m == self.step && m < STEPS {
                self.shields(k, p, [fx.id(), shields.id()], &v, now, a);
            }
            self.slab(k, p, [fx.id(), road.id(), rail.id(), gates.id()], &v, m, now, bolt, a);
        }
        k.fx.draw(p, fx.id(), Layer::Under, now);
        k.fx.draw(p, fx.id(), Layer::Board, now);
        // The clouds rush up past whoever falls.
        if self.what == What::Falls {
            let s = (k.clock - self.since) as f32;
            let mut m = Mesh::with_texture(fx.id());
            for j in 0..34u64 {
                let u = (s * (1.2 + 1.1 * hash(j, 61)) + hash(j, 62)).fract();
                let at = pos2(area.left() + area.width() * hash(j, 63), area.bottom() + area.height() * (0.35 - 1.7 * u));
                let big = area.height() * (0.35 + 0.45 * hash(j, 64));
                quad(&mut m, uv(bit::SMOKE + (j % 3) as u8), at, vec2(big, big * 1.6), 0.0, ink(mix(SNOW, HAZE, 0.3 * hash(j, 65)), 0.55 * over(s, 0.12, 0.55)));
            }
            for j in 0..22u64 {
                let u = (s * (2.2 + 1.6 * hash(j, 66)) + hash(j, 67)).fract();
                quad(&mut m, uv(bit::RAIN), pos2(area.left() + area.width() * hash(j, 68), area.bottom() + area.height() * (0.3 - 1.6 * u)), vec2(area.height() * 0.02, area.height() * 0.45), 0.0, light(SNOW, 0.45 * over(s, 0.05, 0.4)));
            }
            p.add(Shape::mesh(m));
        }
    }

    /// The clouds that lie in the gap after a slab, lower than it.
    fn clouds(&self, p: &Painter, fx: TextureId, v: &View, m: usize, now: f64, a: f32) {
        let mut mesh = Mesh::with_texture(fx);
        for j in 0..7u64 {
            let n = m as u64 * 17 + j;
            let z = m as f32 * APART + 2.7 + 1.9 * hash(n, 81);
            let d = z - v.z;
            if d < 0.9 {
                continue;
            }
            let x = (if j % 2 == 0 { -1.0 } else { 1.0 }) * (0.3 + 5.2 * hash(n, 82)) + 0.35 * (now as f32 * (0.10 + 0.12 * hash(n, 84)) + n as f32).sin();
            let y = -1.30 - 0.60 * hash(n, 83);
            let size = vec2(2.9 + 1.6 * hash(n, 85), 1.5 + 0.7 * hash(n, 86)) * v.scale(z);
            let c = mix(Color32::from_rgb(98, 116, 152), HAZE, deep(d));
            quad(&mut mesh, uv(bit::SMOKE + (j % 3) as u8), v.on(x, y, z), size, 0.0, ink(c, 0.50 * a * over(d, 0.9, 1.9)));
        }
        p.add(Shape::mesh(mesh));
    }

    /// One slab, with its rails, its fires, and its gate if it has one.
    #[allow(clippy::too_many_arguments)]
    fn slab(&self, k: &Kit, p: &Painter, [fx, road, rail, gates]: [TextureId; 4], v: &View, m: usize, now: f64, bolt: f32, a: f32) {
        // (They come up out of the clouds one after another.)
        let rise = if self.what == What::Rises { back(over((k.clock - self.since) as f32, 1.10 + 0.075 * m as f32, 1.62 + 0.075 * m as f32)) } else { 1.0 };
        if rise <= 0.0 {
            return;
        }
        let y = -2.4 * (1.0 - rise);
        let own = m as f32 * APART;
        let (z0, z1) = (own + SLAB.0, own + SLAB.1);
        // How bright what's so far off is; and what the haze puts over it.
        let shade = |d: f32| mix(Color32::from_rgb(226, 212, 204), Color32::from_rgb(196, 176, 158), deep(d));
        // (Evenly far from each other on the page, not along the bridge: so nothing bends in what's near.)
        let along = |near: f32, u: f32| v.z + 1.0 / ((1.0 - u) / (near - v.z) + u / (z1 - v.z));
        let near = z0.max(v.z + 1.3);
        if near < z1 - 0.02 {
            for side in 0..2 {
                let mut top = Mesh::with_texture(road);
                sheet(&mut top, 5, 10, |s, u| {
                    let z = along(near, u);
                    let x = -HALF + HALF * (side as f32 + s);
                    (v.on(x, y, z), pos2(s, 1.0 - (z - z0) / (z1 - z0)), ink(shade(z - v.z), a))
                });
                p.add(Shape::mesh(top));
            }
            // What the haze does to it, the sun's own path down its middle, and what the lightning adds.
            let mut lit = Mesh::default();
            sheet(&mut lit, 10, 6, |s, u| {
                let z = along(near, u);
                let x = 2.0 * s - 1.0;
                (v.on(x * HALF, y, z), Pos2::ZERO, ink(HAZE, 0.50 * deep(z - v.z) * a))
            });
            sheet(&mut lit, 10, 6, |s, u| {
                let z = along(near, u);
                let x = 2.0 * s - 1.0;
                (v.on(x * HALF, y, z), Pos2::ZERO, mix(light(SUN, 0.26 * (1.0 - x.abs()).powi(2) * a), light(STORM, 0.55 * a), 0.45 * bolt))
            });
            p.add(Shape::mesh(lit));
        }
        // Its near side, over the gap.
        let d0 = z0 - v.z;
        if d0 > 0.9 {
            let mut m = Mesh::default();
            let (hi, lo) = (mix(Color32::from_rgb(168, 116, 48), HAZE, 0.6 * deep(d0)), mix(Color32::from_rgb(54, 32, 30), HAZE, 0.45 * deep(d0)));
            sheet(&mut m, 1, 1, |s, u| (v.on((2.0 * s - 1.0) * HALF, y - THICK * u, z0), Pos2::ZERO, ink(if u < 0.5 { hi } else { lo }, a)));
            p.add(Shape::mesh(m));
            p.line_segment([v.on(-HALF, y, z0), v.on(HALF, y, z0)], Stroke::new((v.scale(z0) * 0.022).max(1.0), ink(mix(Color32::from_rgb(255, 230, 150), HAZE, 0.5 * deep(d0)), a)));
        }
        // The rails, and the posts at both ends of them with their fires.
        let sprite = |tex: TextureId, part: Rect, at: Pos2, size: Vec2, d: f32, a: f32| {
            pic(p, tex, part, at, size, 0.0, ink(shade(d), a));
            pic(p, tex, part, at, size, 0.0, light(mix(HAZE, STORM, bolt), (0.50 * deep(d) + 0.5 * bolt) * a));
        };
        let near = (z0 + 0.1).max(v.z + 0.85);
        for side in [-1.0f32, 1.0] {
            if near < z1 - 0.15 {
                let mut m = Mesh::with_texture(rail);
                for c in 0..2 {
                    sheet(&mut m, 14, 1, |s, u| {
                        let z = along(near, s);
                        let c = if c == 0 { ink(shade(z - v.z), a) } else { light(mix(HAZE, STORM, bolt), (0.45 * deep(z - v.z) + 0.4 * bolt) * a) };
                        (v.on(side * EDGE, y + RAIL * (1.0 - u), z), pos2((z - z0) / (z1 - z0) * 1024.0 / 1330.0, 0.002 + u * 402.0 / 640.0), c)
                    });
                }
                p.add(Shape::mesh(m));
            }
            for (j, z) in [z1 - 0.08, z0 + 0.10].into_iter().enumerate() {
                let d = z - v.z;
                if d < 0.75 {
                    continue;
                }
                let size = vec2(POST * 298.0 / 640.0, POST) * v.scale(z);
                let foot = v.on(side * EDGE, y, z);
                let a = a * over(d, 0.75, 1.1);
                sprite(rail, Rect::from_min_max(pos2(1032.0 / 1330.0, 0.0), pos2(1.0, 1.0)), foot - vec2(0.0, size.y / 2.0), size, d, a);
                let mut m = Mesh::with_texture(fx);
                // (And what it throws on the slab.)
                quad(&mut m, uv(bit::SOFT), v.on(side * (EDGE - 0.35), y, z), vec2(1.5, 0.42) * v.scale(z), 0.0, light(FIRE, 0.32 * a));
                flame(&mut m, foot - vec2(0.0, size.y * 0.94), size.x * 0.62, now, own as u64 * 8 + j as u64 * 2 + u64::from(side > 0.0), a);
                p.add(Shape::mesh(m));
            }
        }
        // A jackpot's gate, with its light in it.
        if let Some(j) = GATES.iter().position(|g| *g == m) {
            let z = z0 + 0.05;
            let d = z - v.z;
            let a = a * over(d, 0.85, 1.7);
            if a > 0.0 {
                let s = GATE / 1172.0 * v.scale(z);
                let size = vec2(700.0, 1180.0) * s;
                let foot = v.on(0.0, y, z);
                let next = m == self.step + 1 || (m > self.step && j == jackpot(self.step) + 1);
                let beat = if next { 0.5 + 0.12 * (now as f32 * 2.2).sin() } else { 0.30 };
                pic(p, fx, uv(bit::SOFT), foot - vec2(0.0, size.y * 0.42), size * vec2(1.5, 1.15), 0.0, light(METALS[j][0], beat * a));
                let uv = Rect::from_min_size(pos2(j as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)).shrink2(vec2(1.0 / 2100.0, 0.0));
                sprite(gates, uv, foot - vec2(0.0, size.y * (0.5 - 4.0 / 1180.0)), size, d, a);
            }
        }
    }

    /// The three shields in the gap ahead.
    fn shields(&self, k: &Kit, p: &Painter, [fx, shields]: [TextureId; 2], v: &View, now: f64, a: f32) {
        let (t, n) = ((k.clock - self.since) as f32, now as f32);
        let z = self.step as f32 * APART + AHEAD;
        let a = a * over(z - v.z, 0.35, 0.95);
        // (Taken: they aren't needed any more.)
        let a = if matches!(self.what, What::Takes { .. }) { a * (1.0 - over(t, 0.0, 0.4)) } else { a };
        if a <= 0.0 {
            return;
        }
        let cell = |i: usize| Rect::from_min_size(pos2(i as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)).shrink(1.0 / 1920.0);
        let s = v.scale(z);
        for i in 0..3 {
            let up = back(over((k.clock - self.fresh) as f32 - 0.10 * i as f32, 0.0, 0.42));
            if up <= 0.0 {
                continue;
            }
            let hot = if k.asking() { k.hot[1 + i] } else { 0.0 };
            // How far it's to the side and up, how flat it lies, which of the three pictures it is, and how much it shines.
            let (mut x, mut y, mut flat, mut which, mut shine, mut a) = ((i as f32 - 1.0) * ASIDE, -1.3 * (1.0 - up) + 0.018 * (n * 1.5 + i as f32 * 1.9).sin() + 0.085 * hot, 0.62 + 0.16 * hot, 0, 0.42 * hot, a * up.min(1.0));
            match self.what {
                What::Treads { on, broke } => {
                    let told = over(t, TELLS, TELLS + 0.10);
                    if i == on {
                        // It takes the weight, and trembles: nobody knows yet.
                        let holds = over(t, 0.0, 0.18) * (1.0 - told);
                        (x, y) = (x + 0.016 * holds * (t * 71.0).sin(), y - 0.05 * over(t, 0.10, 0.30) + 0.012 * holds * (t * 93.0).sin());
                        shine = 0.35 * holds;
                        if i == broke {
                            which = if told > 0.0 { 2 } else { 0 };
                        } else {
                            shine = shine.max(told);
                            flat += 0.05 * told;
                        }
                    } else if i == broke {
                        let u = (t - TELLS - 0.18).max(0.0);
                        if u > 0.0 {
                            (which, y, a) = (2, y - 5.0 * u * u, a * (1.0 - over(u, 0.25, 0.70)));
                        }
                    } else if on != broke {
                        // (This one would have held, too.)
                        shine = 0.75 * over(t, TELLS + 0.18, TELLS + 0.40);
                    }
                }
                What::Falls => a *= 1.0 - over(t, 0.0, 0.25),
                _ => {}
            }
            let at = v.on(x, y, z);
            let big = SHIELD * s * 640.0 / 210.0;
            // What's under it, where it's to be stepped on; and the light it's given.
            pic(p, fx, uv(bit::SOFT), at + vec2(0.0, big * 0.10), vec2(big * 0.92, big * 0.42), 0.0, ink(Color32::from_rgb(10, 16, 34), 0.55 * a));
            pic(p, fx, uv(bit::SOFT), at, vec2(big * 1.15, big * 0.80), 0.0, light(mix(STORM, GOLD, (hot + shine).min(1.0)), (0.20 + 0.06 * (n * 2.0 + i as f32).sin() + 0.42 * hot + 0.55 * shine) * a));
            pic(p, shields, cell(which), at, vec2(big, big * flat), 0.0, ink(Color32::WHITE, a));
            if shine > 0.0 {
                pic(p, shields, cell(1), at, vec2(big, big * flat), 0.0, ink(Color32::WHITE, shine * a));
            }
        }
    }

    /// What's written over all that: the lintel with its three meters, the ladder, what the next step's worth, and the plate that takes it.
    pub fn over(&self, a: &Asgard, k: &Kit, p: &Painter, lay: &Lay, now: f64, house: &dyn House) {
        let (g, t) = (page(lay), (k.clock - self.since) as f32);
        let art = ["fx", "frame", "gilded", "letters"].map(|n| k.art.here(n, How::AsItIs));
        let [Some(fx), Some(frame), Some(gilded), Some(letters)] = art else { return };
        if self.there > 0.0 {
            let e = out(self.there);
            // What the next one's worth, while it's asked; and the lintel it hangs from.
            let l = self.lintel(lay, &g);
            let size = vec2(l.frame.width(), BEAM * l.k);
            let asks = if k.asking() && self.step < STEPS { back(over(k.asked_for(), 0.05, 0.40)) * (1.0 - k.picked().map_or(0.0, |(_, t)| over(t, 0.0, 0.2))) } else { 0.0 };
            if asks > 0.0 {
                self.hangs(a, k, p, &g, l.frame.top() + size.y, &gilded, now, asks);
            }
            pic(p, fx.id(), uv(bit::SOFT), pos2(l.frame.center().x, l.frame.top() + size.y * 0.72), size * vec2(1.25, 1.35), 0.0, ink(NIGHT, 0.62 * e));
            pic(p, frame.id(), Rect::from_min_max(Pos2::ZERO, pos2(1.0, BEAM / PLACE.frame.y)), pos2(l.frame.center().x, l.frame.top() + size.y / 2.0), size, 0.0, Color32::WHITE);
            a.meters(k, p, &l, now, 1.0);
            let words = if self.step == 0 { "THE GOLDEN BRIDGE".to_string() } else { format!("STEP {} OF {STEPS}", self.step) };
            a.gilt.draw(p, &gilded, &words, on(&l, 1152.0, 474.0), a.gilt.fits(&words, 47.0 * l.k, 1000.0 * l.k), 0.0, ink(Color32::WHITE, over(self.there, 0.30, 0.80)));
            self.ladder(a, k, p, &g, [&gilded, &letters], fx.id(), now, e);
            // How it goes, over the three shields.
            let asks = asks.min(1.0);
            if asks > 0.0 {
                let odds = format!("Two of the three hold. A fall pays {}.", commas(k.chips(FALL)));
                let size = (0.0235 * g.u).max(9.5);
                let words = p.layout_no_wrap(odds, house.font(size, true), SNOW);
                let r = Rect::from_center_size(pos2(g.cx, g.foot - 0.348 * g.u), words.size() + vec2(size * 1.3, size * 0.55));
                p.rect_filled(r, CornerRadius::same((r.height() / 2.0) as u8), ink(NIGHT, 0.80 * asks));
                p.galley_with_override_text_color(r.center() - words.size() / 2.0, words, ink(SNOW, asks));
            }
            // And what takes it.
            let shows = match self.what {
                What::Stands => back(over(t, 0.0, 0.32)),
                What::Treads { .. } => 1.0 - over(t, 0.0, 0.16),
                What::Takes { .. } => 1.0,
                _ => 0.0,
            };
            if shows > 0.0 {
                self.plate(a, k, p, &g, fx.id(), &letters, now, shows);
            }
        }
        if self.what == What::Falls {
            let w = smooth(t, 0.60, WHITE - 0.03) * (1.0 - smooth(t, WHITE + 0.08, WHITE + 0.75));
            // (Through the clouds, as they are at night.)
            p.rect_filled(lay.area, 0.0, ink(CLOUD, w));
            let (mut m, area) = (Mesh::with_texture(fx.id()), lay.area);
            for j in 0..16u64 {
                let u = (hash(j, 71) + t * (0.85 + 0.5 * hash(j, 72))).fract();
                let big = area.width() * (0.34 + 0.26 * hash(j, 73));
                let at = pos2(area.left() + area.width() * (hash(j, 74) * 1.1 - 0.05), area.bottom() + big * 0.5 - (area.height() + big) * u);
                let c = if j % 3 == 0 { mix(CLOUD, NIGHT, 0.35) } else { mix(CLOUD, SNOW, 0.75) };
                quad(&mut m, uv(bit::SMOKE + (j % 3) as u8), at, vec2(big, big * 1.25), 0.0, ink(c, w * if j % 3 == 0 { 0.34 } else { 0.42 }));
            }
            p.with_clip_rect(area.intersect(p.clip_rect())).add(m);
        }
    }

    /// All there is to win on it, from its foot up.
    #[allow(clippy::too_many_arguments)]
    fn ladder(&self, a: &Asgard, k: &Kit, p: &Painter, g: &Page, [gilded, letters]: [&egui::TextureHandle; 2], fx: TextureId, now: f64, e: f32) {
        let now_ = now as f32;
        for s in 0..=STEPS {
            let gate = GATES.iter().position(|g| *g == s);
            // (They come in from the side, from below up.)
            let r = rung(g.ladder, s).translate(vec2(-(1.0 - over(e, 0.03 * s as f32, 0.62 + 0.03 * s as f32)) * g.ladder.width() * 1.2, 0.0));
            let (mine, past) = (s == self.step, s < self.step);
            let jump = if mine { 1.0 + 0.10 * (1.0 - out(over((k.clock - self.climbed) as f32, 0.0, 0.35))) } else { 1.0 };
            let r = Rect::from_center_size(r.center(), r.size() * jump);
            let round = r.height() * 0.24;
            let metal = METALS[gate.unwrap_or(2)];
            let a_ = if past { 0.50 } else { 1.0 };
            let text = commas(self.worth(k, s));
            if mine {
                pic(p, fx, uv(bit::SOFT), r.center(), r.size() * vec2(1.25, 2.1), 0.0, light(GOLD, 0.50 + 0.10 * (now_ * 3.0).sin()));
                face(p, r, round, Color32::from_rgb(255, 226, 138), Color32::from_rgb(206, 142, 50), Color32::from_rgb(112, 64, 16), (r.height() * 0.05).max(1.0));
            } else {
                let next = s == self.step + 1 && k.asking();
                face(p, r, round, ink(mix(NIGHT, Color32::WHITE, 0.10), 0.88 * a_), ink(NIGHT, 0.88 * a_), ink(if gate.is_some() { metal[0] } else { GOLD }, a_ * if gate.is_some() { 0.95 } else if next { 0.65 + 0.30 * (now_ * 4.0).sin() } else { 0.30 }), (r.height() * if gate.is_some() { 0.050 } else { 0.035 }).max(1.0));
            }
            // (Cut into the gold where we are, raised on the dark elsewhere.)
            let (set, tex) = if mine { (&a.brass, letters) } else { (&a.gilt, gilded) };
            let room = r.width() * 0.88;
            match gate {
                Some(j) => {
                    set.draw(p, tex, NAMES[j], pos2(r.center().x, r.top() + r.height() * 0.30), r.height() * 0.24, 0.0, ink(Color32::WHITE, a_));
                    set.draw(p, tex, &text, pos2(r.center().x, r.top() + r.height() * 0.68), set.fits(&text, r.height() * 0.34, room), 0.0, ink(Color32::WHITE, a_));
                }
                None => set.draw(p, tex, &text, r.center(), set.fits(&text, r.height() * 0.44, room), 0.0, ink(Color32::WHITE, a_)),
            }
        }
    }

    /// The golden plate at our feet: what's in hand, to be taken.
    #[allow(clippy::too_many_arguments)]
    fn plate(&self, a: &Asgard, k: &Kit, p: &Painter, g: &Page, fx: TextureId, letters: &egui::TextureHandle, now: f64, shows: f32) {
        let hot = if k.asking() { k.hot[0] } else { 0.0 };
        let picked = k.picked().is_some_and(|(way, _)| way == 0) || matches!(self.what, What::Takes { .. });
        let live = if k.asking() || picked { 1.0 } else { 0.0 };
        let r = Rect::from_center_size(g.plate.center(), g.plate.size() * (0.86 + 0.14 * shows) * (1.0 + 0.030 * hot));
        let (h, round) = (r.height(), r.height() * 0.22);
        let fade = shows.min(1.0);
        let shine = if picked { 1.0 } else { 0.35 * live + 0.45 * hot };
        pic(p, fx, uv(bit::SOFT), r.center() + vec2(0.0, h * 0.18), r.size() * vec2(1.25, 1.9), 0.0, ink(Color32::BLACK, 0.55 * fade));
        pic(p, fx, uv(bit::SOFT), r.center(), r.size() * vec2(1.35, 2.3), 0.0, light(GOLD, (0.16 + 0.05 * (now as f32 * 2.4).sin() + 0.45 * shine) * fade));
        // Its edge, and its face in it, lit from over it.
        face(p, r, round, ink(Color32::from_rgb(255, 238, 178), fade), ink(Color32::from_rgb(126, 74, 22), fade), ink(Color32::from_rgb(70, 38, 10), fade), (h * 0.022).max(1.0));
        let inner = r.shrink(h * 0.075);
        let lift = 0.30 * hot + 0.35 * f32::from(picked);
        face(p, inner, round * 0.76, ink(mix(Color32::from_rgb(244, 198, 100), Color32::WHITE, lift), fade), ink(mix(Color32::from_rgb(206, 144, 54), Color32::from_rgb(255, 224, 140), lift), fade), ink(Color32::from_rgb(140, 84, 24), fade), (h * 0.018).max(1.0));
        // A rivet at each corner.
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let at = inner.center() + (inner.size() / 2.0 - Vec2::splat(h * 0.115)) * vec2(sx, sy);
            p.circle_filled(at + vec2(0.0, h * 0.010), h * 0.036, ink(Color32::from_rgb(96, 54, 14), fade));
            p.circle_filled(at, h * 0.032, ink(Color32::from_rgb(255, 232, 160), fade));
        }
        let (head, text) = (self.plate_says(), commas(self.worth(k, self.step)));
        let room = inner.width() * 0.84;
        a.brass.draw(p, letters, &head, pos2(r.center().x, r.top() + h * 0.315), a.brass.fits(&head, h * 0.215, room), 0.0, ink(Color32::WHITE, fade));
        a.brass.draw(p, letters, &text, pos2(r.center().x, r.top() + h * 0.665), a.brass.fits(&text, h * 0.33, room), 0.0, ink(Color32::WHITE, fade));
        // (A gleam goes over it now and then.)
        let u = (now as f32 * 0.32).fract() * 3.4;
        if u < 1.0 && live > 0.0 {
            let own = p.with_clip_rect(inner.intersect(p.clip_rect()));
            pic(&own, fx, uv(bit::SOFT), pos2(inner.left() + inner.width() * (1.3 * u - 0.15), inner.center().y), vec2(h * 0.9, h * 2.6), 0.35, light(Color32::WHITE, 0.55 * fade));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGES: [Vec2; 9] = [vec2(1288.0, 813.0), vec2(1269.0, 768.0), vec2(866.0, 506.0), vec2(1100.0, 620.0), vec2(1900.0, 900.0), vec2(2560.0, 1300.0), vec2(1200.0, 900.0), vec2(640.0, 700.0), vec2(500.0, 400.0)];

    /// Whatever page it's on: the plate and the three shields are all there to be pressed, big enough for that, and nothing lies on anything else.
    #[test]
    fn every_step_can_be_pressed() {
        for size in PAGES {
            let area = Rect::from_min_size(pos2(30.0, 20.0), size);
            let lay = Lay::of(area, &PLACE);
            let (g, at) = (page(&lay), spots(&lay));
            let beam = Rect::from_min_size(g.lintel.min, vec2(g.lintel.width(), g.lintel.width() * BEAM / PLACE.frame.x));
            assert!(area.expand(1.0).contains_rect(g.ladder), "{size:?}: the ladder {:?} isn't on the page", g.ladder);
            assert!(area.contains(beam.right_bottom()) && area.contains(beam.left_bottom()), "{size:?}: the lintel {beam:?} isn't on the page");
            assert!(!beam.intersects(g.ladder), "{size:?}: the lintel lies on the ladder");
            for (i, r) in at.iter().enumerate() {
                assert!(area.contains_rect(*r), "{size:?}: {i} at {r:?} isn't on the page");
                assert!(r.width() > 40.0 && r.height() > 26.0, "{size:?}: {i} is only {:?}", r.size());
                assert!(!r.intersects(g.ladder) && !r.intersects(beam), "{size:?}: {i} lies on the ladder or the lintel");
                for (j, o) in at.iter().enumerate().skip(i + 1) {
                    assert!(!r.intersects(*o), "{size:?}: {i} lies on {j}");
                }
                if let Some(him) = lay.him {
                    let body = Rect::from_min_max(pos2(him.left() + him.width() * 0.165, him.top()), him.max);
                    assert!(!r.intersects(body), "{size:?}: {i} is behind whoever stands there");
                }
            }
        }
    }

    /// The rungs lie one over another, all of them on their ladder.
    #[test]
    fn the_ladder_has_a_rung_for_every_step() {
        let l = Rect::from_min_size(pos2(10.0, 40.0), vec2(210.0, 700.0));
        for s in 0..=STEPS {
            assert!(l.expand(0.01).contains_rect(rung(l, s)), "{s}");
            assert!(s == 0 || rung(l, s).bottom() < rung(l, s - 1).top(), "{s}");
        }
    }

    /// Once it's taken the plate says it's theirs, and all that's written there stays what it was, though the jackpots have begun again.
    #[test]
    fn whats_taken_is_theirs() {
        use crate::kit::Scene;
        let mut k = Kit::new(const { &Asgard::LOOK }, const { &Asgard::CAST });
        (k.bet, k.pots) = (100, [251, 5_611, 33_011]);
        for (step, asks, says, is) in [(0, "TAKE THE MINI", "THE MINI IS YOURS", 1_502), (4, "TAKE IT HOME", "IT'S YOURS", 4_752), (6, "TAKE THE MAJOR", "THE MAJOR IS YOURS", 12_620), (12, "TAKE THE GRAND", "THE GRAND IS YOURS", 123_810)] {
            let mut c = Crossing::new(0.0);
            c.step = step;
            c.is(What::Stands, 1.0);
            assert_eq!((c.plate_says().as_str(), c.worth(&k, step)), (asks, is));
            c.was = Some(k.pots);
            c.is(What::Takes { jackpot: jackpot(step), paid: 0 }, 2.0);
            let was = std::mem::replace(&mut k.pots, [0; 3]);
            assert_eq!((c.plate_says().as_str(), c.worth(&k, step)), (says, is));
            assert!(Asgard::new().brass.has(says), "{says}");
            k.pots = was;
        }
    }

    /// What's on the page before anybody's there: the slabs come nearer as they're walked, and the gates stand on theirs.
    #[test]
    fn it_leads_on() {
        let lay = Lay::of(Rect::from_min_size(Pos2::ZERO, vec2(1288.0, 813.0)), &PLACE);
        let v = standing(&page(&lay), 3);
        let z = 4.0 * APART + SLAB.0;
        assert!(v.on(0.0, 0.0, z).y > v.on(0.0, 0.0, z + 2.0).y, "what's farther off is higher on the page");
        assert!(v.scale(z) > v.scale(z + APART));
        assert_eq!(v.on(0.0, 1.0, z).y, v.hy, "what's as high as my eyes is straight ahead");
    }
}
