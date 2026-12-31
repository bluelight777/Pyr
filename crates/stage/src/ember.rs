//! Ember Dragon, as it's seen: a fireplace late in the evening, and a very young dragon beside it who's learning to count.
//!
//! What it has in common with the other machines is in `kit.rs`. What's here is its own: what falls down the chimney, row over row on iron bars; the embers that stay where they are while all the rest falls
//! again around them; the chips with a number on them, and the nine sockets in the mantelpiece where those he's found lie, from one spin to the next; his breath, and what comes out of it; and feeding time,
//! when he climbs into the hearth himself, hops from one number to the next, and grows with each.

use std::collections::VecDeque;

use egui::epaint::RectShape;
use egui::{Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::ember::{BELL, BELLS, BIG, Beat, CELLS, CHIP, EMBER, NINE, Places, REELS, ROWS, RULES, Win, over as around, sits};

use crate::actor::{ASIDE, Act, Actor, Cast, LATE, Mood};
use crate::art::How;
use crate::brush::{FLASH, WHOLE, back, cover, ink, light, mix, out, over, pic, pic4, quad, ribbon, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, uv};
use crate::kit::{BLINK, MOMENT, Cue, Cell, Doing, Flies, Flight, Kit, Lay, Look, NOTHING, Place, Scene, Sum, climb, fits, hash, on_card, says_on, sixteenth};
use crate::num::Letters;
use crate::{House, Sound};

/// The game's files, by name (the pictures; its films and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "symbols" => kept("ember/symbols.webp"),
        "coals" => kept("ember/coals.webp"),
        "chips" => kept("ember/chips.webp"),
        "wall" => kept("ember/wall.webp"),
        "hearth" => kept("ember/hearth.webp"),
        "slate" => kept("ember/slate.webp"),
        "chalk" => kept("ember/chalk.webp"),
        "letters" => kept("ember/letters.webp"),
        "numbers" => kept("ember/numbers.webp"),
        "titles" => kept("ember/titles.webp"),
        "signs" => kept("ember/signs.webp"),
        "frame" => kept("ember/frame.webp"),
        "logo" => kept("ember/logo.webp"),
        "back" => kept("ember/back.webp"),
        "night" => kept("ember/night.webp"),
        "him" => kept("ember/him.webp"),
        "sits" => kept("ember/sits.webp"),
        _ => return None,
    })
}

/// Its films: him beside the fireplace, with an armful of chips; and him in it, with a bellyful.
pub fn film(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "him" => kept("ember/him.mp4"),
        "baby" => kept("ember/baby.mp4"),
        _ => return None,
    })
}

include!("../assets/ember/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 206, 96);
const NIGHT: Color32 = Color32::from_rgb(22, 15, 18);
const FIRE: Color32 = Color32::from_rgb(255, 138, 40);
const HOT: Color32 = Color32::from_rgb(255, 228, 156);
const DEEP: Color32 = Color32::from_rgb(206, 62, 14);
const MOON: Color32 = Color32::from_rgb(150, 186, 255);
const CREAM: Color32 = Color32::from_rgb(255, 244, 226);
const COPPER: Color32 = Color32::from_rgb(214, 128, 78);
const SOOT: Color32 = Color32::from_rgb(18, 14, 15);
const IRON: Color32 = Color32::from_rgb(64, 58, 60);
const SMOKE: Color32 = Color32::from_rgb(150, 142, 142);

/// The two lights of each thing that falls, by its number: deep and bright.
const GLOWS: [[Color32; 2]; 9] = [
    [Color32::from_rgb(206, 52, 40), Color32::from_rgb(255, 168, 132)],
    [Color32::from_rgb(214, 112, 40), Color32::from_rgb(255, 206, 140)],
    [Color32::from_rgb(44, 146, 76), Color32::from_rgb(156, 240, 168)],
    [Color32::from_rgb(206, 104, 62), Color32::from_rgb(255, 196, 156)],
    [Color32::from_rgb(48, 124, 214), Color32::from_rgb(150, 204, 255)],
    [Color32::from_rgb(140, 72, 188), Color32::from_rgb(220, 172, 255)],
    [Color32::from_rgb(216, 150, 72), Color32::from_rgb(255, 230, 188)],
    [FIRE, HOT],
    [Color32::from_rgb(232, 172, 48), Color32::from_rgb(255, 236, 160)],
];

/// What there is in the sheet besides what pays (that comes first, by its number).
const CINDER: usize = 7;
const BLANK: usize = 10;
const FLAMES: usize = 12;
const WHITE: usize = 15;

/// What he does beside the fireplace, and in it.
const BLOWS: usize = 0;
const CHEERS: usize = 1;
const ROARS: usize = 2;
const YAWNS: usize = 3;
const SNAPS: usize = 0;
const JOYS: usize = 1;

/// The signs, by what they say. (The ninth and those after it: how far he's counted.)
const SIGNS: [&str; 14] = [
    "FEEDING TIME!",
    "MIDNIGHT SNACK!",
    "ONE MORE SPIN!",
    "TWICE AS HOT!",
    "ALL ABLAZE!",
    "ONE!",
    "TWO!",
    "THREE!",
    "FOUR!",
    "FIVE!",
    "SIX!",
    "SEVEN!",
    "EIGHT!",
    "NINE!",
];

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 2304.0, y: 1815.0 },
    window: Rect { min: Pos2 { x: 405.0, y: 420.0 }, max: Pos2 { x: 1898.0, y: 1593.0 } },
    cols: REELS,
    rows: ROWS,
    sum: Pos2 { x: 1151.5, y: 1695.0 },
    // (The mantelpiece: its plain oak.)
    meter: Rect { min: Pos2 { x: 62.0, y: 213.0 }, max: Pos2 { x: 2242.0, y: 347.0 } },
    him: Vec2 { x: 704.0, y: 960.0 },
    top: 179.0,
    ends: 0.858,
    lap: 40.0,
    tall: 0.52,
    left: false,
};
/// The nine sockets in the mantelpiece: where the first one's middle is, how far on the next one, and how far each goes from its middle.
const SOCKETS: (Pos2, f32, f32) = (Pos2 { x: 332.0, y: 280.0 }, 205.0, 57.0);
/// The hearthstone's front, where there's something chalked on it: how far down its middle is, how high the letters are, and what room there is, on the left and on the right (from where he covers it).
const FRONT: (f32, f32) = (1736.0, 58.0);
const CHALKED: [(f32, f32); 2] = [(372.0, 610.0), (1728.0, 470.0)];
/// What's black of the slate, in dots of its picture, and how big that is.
const SLATE: Vec2 = Vec2 { x: 655.0, y: 1100.0 };
const BLACK: Rect = Rect { min: Pos2 { x: 52.0, y: 49.0 }, max: Pos2 { x: 597.0, y: 694.0 } };
/// What's chalked on it, line by line: how far down that is (in parts of what's black), how high, and how much of its width there is for it.
const CHALKS: [(f32, f32, f32); 3] = [(0.205, 118.0, 0.88), (0.530, 100.0, 0.88), (0.840, 78.0, 0.90)];
/// How big that chip is that's on it.
const DRAWN: f32 = 168.0;

/// Where his fire is as he blows, and where his mouth is as he roars; and his arms, with the chips in them: in parts of his picture.
const MOUTH: Vec2 = Vec2 { x: 0.335, y: 0.455 };
const ROAR: Vec2 = Vec2 { x: 0.50, y: 0.24 };
const ARMS: Vec2 = Vec2 { x: 0.50, y: 0.56 };
/// Where there's anything of him in the picture of him sitting.
const BODY: Rect = Rect { min: Pos2 { x: 0.178, y: 0.129 }, max: Pos2 { x: 0.8215, y: 0.918 } };

/// Something to look at before the first spin, and when feeding time's over.
const SHOW: [u8; CELLS] = [6, 1, 4, 5, 3, 3, 5, 0, 6, 2, 4, 2, 6, 1, 5, 0, 6, 3, 4, 1, 5, 4, 2, 0, 6, 1, 3, 5, 2, 4];
/// How big what falls is, in parts of its place; and a chip; and an ember, that fills all of it.
const OWN: f32 = 0.89;
const ROUND: f32 = 0.88;
const COAL: f32 = 1.02;

/// How long it takes from one reel to the next as it falls, and while two bells lie there: the first time, and when all falls again.
const APART: f64 = 0.062;
const WAITS: (f64, f64) = (0.42, 0.16);
/// How long what's won is shown; how long a chip's on its way up to the others; how long an ember's in the air, and how long after one the next one is.
const WINS: f32 = 0.80;
const TOSS: f32 = 0.46;
const FLIES: f32 = 0.34;
const EACH: f64 = 0.085;
/// How long he's in the air: into the hearth and out of it, and from one number to the next; how long it takes him to grow; and when he's small again after he's filled it all.
const CLIMB: f32 = 0.62;
const HOP: f32 = 0.40;
/// And how long he's down there before he's off again.
const DOWN: f32 = 0.62;
/// How much later than he gets there the young one may still bite, and is waited for; how far off a hop may be for him to be told of it (he may be looking about him, or have his arms up for what's been won: he needs
/// about two seconds to be through with that); and the number of his first bite.
const BITES: f64 = 0.75;
const SIGHT: f32 = 2.6;
const BITE: u64 = crate::actor::OWN;
/// How long all of the hearth has been burning as the young one has his arms up for that.
const ABLAZE: f32 = 0.40;
const GROW: f32 = 0.28;
const FILLS: f32 = 1.20;

/// A place for him in the hearth: its first one, and how many each way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seat {
    at: usize,
    big: usize,
}

/// Where he is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Beside,
    In(Seat),
}

/// Where the sum of a win may stand, whose places those are: on the longer of its two ends that he doesn't sit on (he's in most of what pays at dinner, and it stood on his face), or anywhere on it where he's
/// all there is.
fn clear_of_him(own: Places, his: Places) -> Vec<usize> {
    let all: Vec<usize> = (0..CELLS).filter(|i| own >> i & 1 != 0).collect();
    let (from, to) = (0..CELLS).filter(|i| (own & his) >> i & 1 != 0).fold((REELS, 0), |(a, b), i| (a.min(i / ROWS), b.max(i / ROWS)));
    let before: Vec<usize> = all.iter().copied().filter(|i| i / ROWS < from).collect();
    let after: Vec<usize> = all.iter().copied().filter(|i| i / ROWS > to).collect();
    match (own & his == 0, before.len() > after.len()) {
        (true, _) => all,
        (_, true) => before,
        _ if after.is_empty() => all,
        _ => after,
    }
}

/// Feeding time, as it goes.
#[derive(Clone, Copy, Debug)]
struct Meal {
    night: bool,
    since: f64,
    /// The spins that are left, and that this is the last one.
    left: u32,
    last: bool,
    /// How many times over everything pays, and from the next spin on.
    times: u64,
    then: u64,
    /// Where he sits; from where he's on his way there, since when, for how long; how he sat before, and since when he's growing into this; when he came down there; and since when he fills it all.
    on: Seat,
    hop: Option<(Spot, f64, f32)>,
    grows: Option<(Seat, f64)>,
    down: f64,
    fills: Option<f64>,
    /// How many he's eaten.
    eaten: u32,
}

/// What comes a little later than what it comes of.
#[derive(Clone, Copy, Debug)]
enum Due {
    /// An ember comes down there, the how manieth it is: what lay there burns.
    Burns(usize, usize),
    /// The chip with that number lies in its socket.
    Lies(u8),
    /// He takes all nine of them back.
    Pours,
    /// There are so many spins left.
    Left(u32),
    /// He's come down in the hearth: for the first time.
    Thumps,
    /// He's as small as ever, there.
    Shrinks(usize),
    /// Something to be heard: what, how loud, from where, how much higher.
    Plays(&'static str, f32, f32, i32),
    /// He draws breath, if he's at it.
    Draws,
}

/// An ember on its way.
#[derive(Clone, Copy, Debug)]
struct Comet {
    from: Pos2,
    to: usize,
    since: f64,
    long: f32,
    /// How high it goes over the straight way, in parts of a place.
    arch: f32,
}

/// A chip on its way to its socket.
#[derive(Clone, Copy, Debug)]
struct Toss {
    n: u8,
    from: Pos2,
    since: f64,
}

/// A row that pays burns along its bar: which, from which reel to which, since when.
#[derive(Clone, Copy, Debug)]
struct Fuse {
    row: usize,
    from: usize,
    to: usize,
    since: f64,
}

pub struct Ember {
    /// What lies in each place, or falls to it; and what's still on its way out from there.
    cells: [Cell; CELLS],
    falling: Vec<(usize, Cell)>,
    /// Since when there's an ember there; and since when one's going out.
    burns: [Option<f64>; CELLS],
    dies: [Option<f64>; CELLS],
    /// What an ember has come down on, as it burns.
    ashes: Vec<(usize, u8, f64)>,
    /// When a bell last rang there.
    rang: [f64; CELLS],
    /// How far he's counted: how many chips lie in their sockets, and when each came to lie there; since when he's taking them back; and what was kept as that was last looked up.
    counted: u8,
    lies: [f64; NINE as usize],
    pours: Option<f64>,
    kept: (u64, u8),
    /// How often it's all fallen in this spin.
    fell: usize,
    comets: Vec<Comet>,
    tosses: Vec<Toss>,
    fuses: Vec<Fuse>,
    /// The nine that are bought: how many spins are left that they burn for.
    thrown: Option<u32>,
    meal: Option<Meal>,
    /// He's on his way out of the hearth, from there.
    outs: Option<(Seat, f64)>,
    /// How he begins is being asked: in the middle of the night or not, and how many spins there are more than there'd be.
    asked: Option<(bool, u32)>,
    /// When the number of spins last changed.
    ticked: f64,
    /// How big he is, how much of a night it is, and how much of a fire's in the hearth.
    grown: f32,
    deep: f32,
    fire: f32,
    baby: Actor,
    /// He's been heard drawing breath for the next number; and after this hop there's another.
    draws: bool,
    /// How long from when he's down till the next hop begins, if that's in sight; and how many he's bitten.
    hops: Option<f32>,
    bites: u64,
    /// When he comes down on the next one, once he's been told of it: at which time by the game's clock the beat that's on is over, and how much longer it is from there.
    lands: Option<(f64, f32)>,
    /// Since when nothing's gone on.
    idle: f64,
    sums: Vec<String>,
    due: VecDeque<(f64, Due)>,
    chalk: Letters,
    glows: Letters,
}

/// The dragon in the hearth.
const BABY: Cast = Cast {
    film: "baby",
    pieces: include_str!("../assets/ember/baby.json"),
    moods: &[Mood { stands: "sits", into: &[None], sways: 0.0 }],
    acts: &[Act(&["snaps"]), Act(&["joys"])],
    joy: None,
};

fn on(lay: &Lay, x: f32, y: f32) -> Pos2 {
    lay.frame.min + vec2(x, y) * lay.k
}

fn socket(lay: &Lay, j: usize) -> Pos2 {
    on(lay, SOCKETS.0.x + SOCKETS.1 * j as f32, SOCKETS.0.y)
}

fn pan(i: usize) -> f32 {
    (i / ROWS) as f32 / 5.0 * 0.8 - 0.4
}

/// A chip's place in their sheet, and one of the embers' (the fourth is white-hot).
fn chip_uv(n: u8) -> Rect {
    let i = (n.clamp(1, NINE) - 1) as usize;
    Rect::from_min_size(pos2((i % 3) as f32 / 3.0, (i / 3) as f32 / 3.0), Vec2::splat(1.0 / 3.0)).shrink(1.0 / 1152.0)
}
fn coal_uv(i: usize) -> Rect {
    Rect::from_min_size(pos2(i.min(3) as f32 * 0.25, 0.0), vec2(0.25, 1.0)).shrink2(vec2(1.0 / 1536.0, 1.0 / 384.0))
}
/// Which of the three an ember is that's there.
fn coal(i: usize) -> usize {
    (hash(i as u64, 7) * 3.0) as usize % 3
}

/// How a fire flickers: about 1, now a little more and now a little less.
fn flickers(t: f32, own: f32) -> f32 {
    1.0 + 0.10 * (t * 11.3 + own).sin() + 0.07 * (t * 17.9 + own * 2.3).sin() * (t * 3.1).cos() + 0.06 * (t * 5.7 + own * 1.7).sin()
}

/// Little flames on top of something that glows: where that's highest, how high they are, and which ones they are.
fn flames(m: &mut Mesh, foot: Pos2, high: f32, t: f32, own: u64, a: f32) {
    for j in 0..2u64 {
        let s = hash(own, j + 3);
        let n = t * (3.1 + 1.6 * s) + s * 7.0;
        let (i, f) = (n.floor() as usize, smooth(n.fract(), 0.25, 1.0));
        let h = high * (0.80 + 0.26 * (t * (4.6 + 3.0 * s) + s * 9.0).sin()) * if j == 0 { 1.0 } else { 0.74 };
        let x = foot.x + high * if j == 0 { -0.42 + 0.30 * s } else { 0.30 + 0.36 * s };
        let lean = 0.10 * (t * (3.7 + s) + s * 5.0).sin();
        for (cell, b) in [(i % 3, 1.0 - f), ((i + 1) % 3, f)] {
            if b > 0.01 {
                quad(m, sixteenth(FLAMES + cell), pos2(x, foot.y - h * 0.44), vec2(h * 0.86, h), lean, ink(Color32::WHITE, a * b));
            }
        }
    }
}

/// Smoke that comes up from there.
fn puffs(k: &mut Kit, now: f64, at: Pos2, wide: f32, many: usize, a: f32, layer: Layer) {
    for _ in 0..many {
        let (x, y, s, l, t, cell) = {
            let d = k.fx.dice();
            (d.range(-0.5, 0.5), d.range(-0.4, 0.3), d.range(0.6, 1.2), d.range(0.7, 1.1), d.range(0.0, 6.0), bit::SMOKE + d.below(3) as u8)
        };
        let vel = vec2(x * wide * 0.9, -wide * (0.5 + 0.5 * s));
        k.fx.add(Bit { at: at + vec2(x, y) * wide, vel, drag: 1.7, size: (wide * 0.36 * s, wide * 0.95 * s), turn: t, spin: x, born: now, life: 0.85 * l, cell, c: SMOKE, a, light: false, layer, ..Default::default() });
    }
}

/// How long after all's come down he's to breathe out: the next number's there, and maybe there's something to be paid first.
fn breathes_next(next: &VecDeque<Beat>) -> Option<f32> {
    match next.front() {
        Some(Beat::Counts { .. }) => Some(0.0),
        Some(Beat::Wins { .. }) if matches!(next.get(1), Some(Beat::Counts { .. })) => Some(WINS + 0.10),
        _ => None,
    }
}

/// What this spin's won is worth to it, before the next one.
fn banked(k: &mut Kit) {
    if k.won > 0 {
        let won = k.won;
        k.banks(won, 0.2);
    }
}

fn spins(left: u32) -> String {
    match left {
        0 => "LAST SPIN".into(),
        1 => "1 SPIN".into(),
        n => format!("{n} SPINS"),
    }
}

impl Seat {
    fn place(self, lay: &Lay) -> Rect {
        Rect::from_min_size(lay.reels.min + vec2((self.at / ROWS) as f32, (self.at % ROWS) as f32) * lay.cell, lay.cell * self.big as f32)
    }

    /// How he sits there: where his feet are, and how tall he is.
    fn sits(self, lay: &Lay) -> (Pos2, f32) {
        let r = self.place(lay);
        let foot = pos2(r.center().x, r.bottom() - lay.cell.y * 0.012);
        // (With one place for himself he's a bit over it, by as much as his egg: but never up the chimney.)
        (foot, if self.big == 1 { (lay.cell.y * 1.12).min(foot.y - lay.reels.top() - 1.0) } else { r.height() * 0.975 })
    }
}

impl Meal {
    /// How far he's in what's under way, and where: his feet, how tall he is, how much he's squashed, how far he leans.
    fn is(&self, e: &Ember, lay: &Lay, clock: f64) -> (Pos2, f32, f32, f32) {
        use std::f32::consts::PI;
        if let Some((from, since, long)) = self.hop {
            let t = (clock - since) as f32;
            let ((a, was), (b, tall)) = (e.spot(lay, from), self.on.sits(lay));
            if t < 0.0 {
                return (a, was, 0.10 * over(t, -0.12, 0.0), 0.0);
            }
            let u = over(t, 0.0, long);
            let high = (lay.cell.y * 0.50 + (b - a).length() * 0.12).min(lay.cell.y * 1.5);
            return (a + (b - a) * u - vec2(0.0, high * 4.0 * u * (1.0 - u)), was + (tall - was) * u, -0.09 * (u * PI).sin(), (b.x - a.x).clamp(-lay.cell.x, lay.cell.x) / lay.cell.x * 0.16 * (u * PI).sin());
        }
        let (mut foot, mut tall) = self.on.sits(lay);
        if let Some((was, since)) = self.grows {
            let u = over((clock - since) as f32, 0.0, GROW);
            let (a, small) = was.sits(lay);
            (foot, tall) = (a + (foot - a) * out(u), small + (tall - small) * back(u));
        }
        if let Some(since) = self.fills {
            // All of it, from the hearth's floor to its top.
            let u = back(over((clock - since) as f32, 0.0, 0.34));
            (foot, tall) = (foot + (lay.reels.center_bottom() - vec2(0.0, lay.cell.y * 0.01) - foot) * u.min(1.0), tall + (lay.reels.height() * 0.985 - tall) * u.min(1.02));
        }
        let t = (clock - self.down) as f32;
        (foot, tall, if (0.0..1.0).contains(&t) { 0.15 * (-6.5 * t).exp() * (16.0 * t).cos() } else { 0.0 }, 0.0)
    }
}

/// All of his picture, for him to sit there so tall, and squashed so much.
fn canvas(foot: Pos2, tall: f32, squash: f32) -> Rect {
    let side = tall / BODY.height();
    let size = vec2(side * (1.0 + 0.6 * squash), side * (1.0 - squash));
    Rect::from_min_size(pos2(foot.x - size.x * BODY.center().x, foot.y - size.y * BODY.max.y), size)
}

impl Ember {
    /// The young one hears how fast it all goes just now, and when he comes down by that. (What's pressed on is over the sooner, and that's the beat that's on: what comes after it takes its time again.)
    fn hears(&mut self, k: &Kit, now: f64) {
        (self.baby.brisk, self.baby.rush) = (k.actor.brisk, (k.pace() / k.strides()) as f64);
        if let Some(when) = self.down_at(k, now) {
            self.baby.wanted(BITE + self.bites, when);
        }
    }

    /// When he comes down on the next number, if he's been told of it.
    fn down_at(&self, k: &Kit, now: f64) -> Option<f64> {
        self.lands.map(|(ends, more)| now + (ends - k.clock).max(0.0) / k.pace() as f64 + (more / k.strides()) as f64)
    }

    /// A beat begins: how long it is.
    fn sets_about(&mut self, k: &mut Kit, beat: &Beat, next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        self.settles(k, now, lay, house);
        let side = lay.side();
        self.hears(k, now);
        // (So long from now, by the clock on the wall.)
        let pace = k.pace() as f64;
        let real = |long: f32| now + long as f64 / pace;
        match beat {
            Beat::Laid { at } => {
                // A bell's there before all the rest.
                let i = *at as usize;
                if !self.cells[i].gone {
                    self.falling.push((i, self.cells[i]));
                }
                self.cells[i] = Cell { sym: BELL, from: ROWS as f32 + 0.3, at: since, landed: false, gone: false, ..NOTHING };
                (self.cells[i].lands() - since) as f32 + 0.06
            }
            Beat::Reels { grid } => {
                for s in self.sums.drain(..) {
                    k.unsay(&s);
                }
                let again = self.fell > 0;
                self.fell += 1;
                // Whatever's to stay does (embers, and the bells that lie there); all the rest makes room.
                let holds: Vec<bool> = (0..CELLS).map(|i| grid[i] == EMBER || grid[i] == BELL && self.cells[i].sym == BELL && !self.cells[i].gone && self.cells[i].out.is_none()).collect();
                for i in (0..CELLS).filter(|i| !holds[*i]) {
                    let c = &mut self.cells[i];
                    if !c.gone {
                        (c.out, c.lit) = (c.out.or(Some(since + (i / ROWS) as f64 * 0.020 + (ROWS - 1 - i % ROWS) as f64 * 0.010)), None);
                        self.falling.push((i, *c));
                    }
                    c.gone = true;
                }
                for c in &mut self.cells {
                    c.lit = None;
                }
                let first = if again || self.meal.is_some() { 0.14 } else { 0.02 };
                let (mut lying, mut late) = ((0..CELLS).filter(|i| holds[*i] && grid[*i] == BELL).count(), 0.0);
                for c in 0..REELS {
                    let new: Vec<usize> = (c * ROWS..(c + 1) * ROWS).filter(|i| !holds[*i]).collect();
                    // (With two bells there each reel that's still to come takes its time. The clock on the mantelpiece can be heard.)
                    if lying == 2 && self.meal.is_none() && !new.is_empty() {
                        self.later(since + first + late + c as f64 * APART + 0.10, Due::Plays("tick", 0.9, pan(c * ROWS), if c % 2 == 0 { 0 } else { -300 }));
                        late += if again { WAITS.1 } else { WAITS.0 };
                    }
                    for i in new {
                        let up = (ROWS - 1 - i % ROWS) as f32;
                        self.cells[i] = Cell { sym: grid[i], from: ROWS as f32 + 0.3 + up * 0.32, at: since + first + late + c as f64 * APART + up as f64 * 0.010, landed: false, gone: false, ..NOTHING };
                        lying += usize::from(grid[i] == BELL);
                    }
                }
                let long = (self.cells.iter().filter(|c| !c.gone).map(|c| c.lands()).fold(since, f64::max) - since) as f32 + 0.09;
                // His number's among them: he can smell it already, and draws breath.
                self.draws = false;
                if let Some(more) = breathes_next(next) {
                    self.draws = true;
                    self.later(since + (long + more - 0.50).max(0.0) as f64, Due::Draws);
                }
                long
            }
            Beat::Counts { .. } => {
                for c in &mut self.cells {
                    c.lit = None;
                }
                // (He hasn't drawn breath for this one yet. Two of them go in one, if the second's there as well.)
                if k.left(now) > 0.10 && !std::mem::take(&mut self.draws) {
                    house.sound(Sound { name: "draws", loud: 0.85, pan: 0.45, cents: 0 });
                }
                f32::INFINITY
            }
            Beat::Nine { .. } => {
                self.has(0, since);
                self.thrown = Some(RULES.burns[0]);
                f32::INFINITY
            }
            Beat::Wins { wins, times, paid } => {
                let won = paid.saturating_sub(k.paid + k.won);
                if self.meal.is_some() {
                    k.hush();
                }
                self.fuses.clear();
                let mut reels = 0;
                for w in wins {
                    let (from, row, n) = (w.at as usize / ROWS, w.at as usize % ROWS, if w.kind == EMBER { REELS } else { w.n as usize });
                    reels = reels.max(n);
                    for i in (0..CELLS).filter(|i| w.places() >> i & 1 != 0) {
                        self.cells[i].lit = Some(since + (i / ROWS - from) as f64 * 0.05);
                    }
                    for row in if w.kind == EMBER { 0..ROWS } else { row..row + 1 } {
                        self.fuses.push(Fuse { row, from, to: from + n - 1, since });
                    }
                }
                k.won += won;
                k.chain += 1;
                self.tells(k, wins, *times, lay);
                k.counts(k.paid + k.won, 0.35);
                house.sound(Sound { name: "fuse", loud: 0.6, pan: 0.0, cents: 0 });
                for j in 0..reels {
                    self.later(since + j as f64 * 0.055, Due::Plays("win", 0.50, j as f32 / 5.0 * 0.6 - 0.3, climb(j + (self.fell.max(1) - 1).min(5))));
                }
                let worth = won as f32 / 100.0;
                if worth >= 5.0 || reels == REELS {
                    k.fx.flash(now, GOLD, 0.12, 0.25);
                    k.fx.shake(now, 2.5 + worth.sqrt().min(6.0) * 0.5, 0.26);
                    house.sound(Sound { name: "slam", loud: 0.7, pan: 0.0, cents: 0 });
                }
                if worth >= 8.0 && breathes_next(next).is_none() && self.meal.is_none() && !matches!(next.front(), Some(Beat::Counts { .. })) {
                    k.glad(CHEERS, 0.50, now);
                }
                if self.meal.is_some() && !matches!(next.front(), Some(Beat::Hops { .. })) {
                    self.baby.glad(JOYS, real(0.40), now);
                }
                // (Nothing but embers in all of the hearth, with him beside it: there's nothing more a spin can do.)
                if self.meal.is_none() && wins.iter().any(|w| w.kind == EMBER) {
                    self.calls(k, 4, 1.15, lay);
                    k.fx.flash(now, HOT, 0.36, 0.7);
                    k.fx.shake(now, 12.0, 0.9);
                    k.fx.add(Bit { at: lay.reels.center(), size: (side * 2.0, side * 12.0), born: now, life: 0.7, cell: bit::RING, c: FIRE, a: 0.95, layer: Layer::Over, ..Default::default() });
                    house.sound(Sound { name: "fills", loud: 1.0, pan: 0.0, cents: 0 });
                    return WINS + 0.90;
                }
                WINS + 0.10
            }
            Beat::Over { paid } => {
                let counted = k.won > 0 && self.fell > 1;
                banked(k);
                if counted && *paid >= 5_00 && !matches!(next.front(), Some(Beat::Bells { .. })) {
                    k.glad(CHEERS, 0.50, now);
                    house.sound(Sound { name: "over", loud: 0.95, pan: 0.0, cents: 0 });
                    return 0.55;
                }
                if counted { 0.35 } else { 0.05 }
            }
            Beat::Bells { night, more } => {
                banked(k);
                self.asked = Some((*night, *more));
                for (i, c) in self.cells.iter_mut().enumerate() {
                    c.lit = None;
                    if c.sym == BELL && !c.gone {
                        (c.lit, self.rang[i]) = (Some(since), since);
                    }
                }
                k.hush();
                k.say(SIGNS[usize::from(*night)], lay.reels.center(), 1.2, GOLD);
                house.sound(if *night { Sound { name: "snack", loud: 1.0, pan: 0.0, cents: 0 } } else { Sound { name: "feeding", loud: 1.0, pan: 0.0, cents: 0 } });
                k.fx.flash(now, if *night { MOON } else { GOLD }, 0.28, 0.6);
                k.fx.shake(now, 6.0, 0.7);
                f32::INFINITY
            }
            Beat::Begins { night, spins, counted, at, .. } => {
                k.cards_down();
                self.asked = None;
                self.clears(since, |_| false);
                self.fell = 0;
                let seat = Seat { at: *at as usize, big: BIG[*counted as usize % BIG.len()] };
                self.meal = Some(Meal { night: *night, since, left: *spins, last: false, times: 1, then: 1, on: seat, hop: Some((Spot::Beside, since + 0.22, CLIMB)), grows: None, down: -10.0, fills: None, eaten: 0 });
                self.ticked = since;
                // (What he's counted already lies there, one after the other.)
                self.has(0, since);
                for n in 1..=*counted {
                    self.later(since + 0.30 + n as f64 * 0.10, Due::Lies(n));
                }
                house.music(Some(if *night { "night" } else { "feast" }));
                house.sound(Sound { name: "hop", loud: 1.0, pan: 0.45, cents: -200 });
                k.fx.flash(now, FIRE, 0.16, 0.5);
                if let Some(r) = self.stands(lay) {
                    puffs(k, now, r.center_bottom() - vec2(0.0, r.height() * 0.2), r.width() * 0.55, 10, 0.55, Layer::Over);
                }
                self.later(since + 0.22 + CLIMB as f64, Due::Thumps);
                0.22 + CLIMB + 0.50
            }
            Beat::Turn { left } => {
                banked(k);
                k.fresh();
                k.counts_from(k.paid);
                (self.sums, self.fell) = (Vec::new(), 0);
                self.fuses.clear();
                self.ticked = since;
                if let Some(m) = &mut self.meal {
                    (m.left, m.last) = (*left, *left == 0);
                    let seat = sits(m.on.at, m.on.big);
                    let hotter = m.then > m.times;
                    m.times = m.then;
                    self.clears(since, |i| seat >> i & 1 != 0);
                    if hotter {
                        self.calls(k, 3, 1.0, lay);
                        k.fx.flash(now, FIRE, 0.22, 0.4);
                        house.sound(Sound { name: "double", loud: 1.0, pan: 0.0, cents: 0 });
                    }
                } else {
                    self.thrown = Some(*left);
                    self.clears(since, |_| true);
                }
                house.sound(Sound { name: "spin", loud: 0.66, pan: 0.0, cents: 0 });
                if *left == 0 {
                    house.sound(Sound { name: "last", loud: 1.0, pan: 0.0, cents: 0 });
                    k.fx.flash(now, GOLD, 0.14, 0.35);
                }
                0.16
            }
            Beat::Hops { .. } => {
                self.hops = self.hops_in(k, DOWN, next);
                self.bites_in(k, HOP + 0.06, 0.0, now);
                // (From here on he's waited for, till he's nearly there.)
                self.lands = None;
                f32::INFINITY
            }
            Beat::Fills { times, at, left } => {
                let mid = lay.reels.center();
                if let Some(m) = &mut self.meal {
                    (m.fills, m.then, m.hop, m.grows) = (Some(since), *times, None, None);
                }
                // (He's heard of it as he bit; and if he couldn't be in time then, he may be now.)
                self.baby.bows(JOYS, real(ABLAZE), now);
                self.later(since + 0.10, Due::Pours);
                // From him the fire goes over all of it.
                for i in 0..CELLS {
                    let far = (lay.at(i) - mid).length() / lay.reels.width();
                    if self.burns[i].is_none() {
                        self.later(since + 0.36 + far as f64 * 0.75, Due::Burns(i, 9));
                    }
                }
                self.calls(k, 4, 1.15, lay);
                k.fx.flash(now, HOT, 0.36, 0.7);
                k.fx.shake(now, 12.0, 0.9);
                k.fx.add(Bit { at: mid, size: (side * 2.0, side * 12.0), born: now, life: 0.7, cell: bit::RING, c: FIRE, a: 0.95, layer: Layer::Over, ..Default::default() });
                house.sound(Sound { name: "fills", loud: 1.0, pan: 0.0, cents: 0 });
                self.later(since + FILLS as f64, Due::Shrinks(*at as usize));
                let _ = left;
                FILLS + 0.40
            }
            Beat::Most => {
                banked(k);
                k.paid = k.paid.min(RULES.most);
                k.counts(k.paid, 0.1);
                0.4
            }
        }
    }

    /// How long till he hops to the next number, if that's in sight and what comes next begins in so long.
    fn hops_in(&self, k: &Kit, mut till: f32, next: &VecDeque<Beat>) -> Option<f32> {
        // (So many seconds, however quick the spins are.)
        let sight = SIGHT * k.strides();
        for b in next {
            if till > sight || matches!(b, Beat::Hops { .. }) {
                return Some(till).filter(|t| *t <= sight);
            }
            till += self.takes(k, b);
        }
        None
    }

    /// The beat that's on is over in so long, and so much later he comes down on the next number: he's to shut his mouth on it just then. (If he's begun with that already, it's then that he does.)
    fn bites_in(&mut self, k: &Kit, long: f32, more: f32, now: f64) {
        self.lands = Some((k.clock + long as f64, more));
        let (nth, when) = (BITE + self.bites, self.down_at(k, now).unwrap_or(now));
        if self.baby.began(nth) {
            self.baby.moves(nth, when, BITES);
        } else if !self.baby.both(SNAPS, when + BITES, now) {
            // (Not while he's just about to be glad of something and there's time for both: he hears of it again as he's at that.)
            self.baby.does(nth, SNAPS, when, BITES, now);
        }
    }

    fn later(&mut self, at: f64, what: Due) {
        let i = self.due.partition_point(|d| d.0 <= at);
        self.due.insert(i, (at, what));
    }

    /// All that was still to come of what's been is so now.
    fn settles(&mut self, k: &mut Kit, now: f64, lay: &Lay, house: &mut dyn House) {
        while let Some((_, what)) = self.due.pop_front() {
            self.happens(k, what, now, lay, house);
        }
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        self.counted as u64
    }

    /// How far he's counted, as it's kept for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = (k.kept, k.play);
        self.has(k.kept.min(NINE as u64 - 1) as u8, k.clock - 10.0);
    }

    /// So many chips lie in their sockets: those that didn't yet, since then.
    fn has(&mut self, n: u8, since: f64) {
        for j in self.counted..n.max(self.counted) {
            self.lies[j as usize] = since;
        }
        self.counted = n;
    }

    /// Him beside the fireplace, as big as he is now: all of his picture.
    fn stands(&self, lay: &Lay) -> Option<Rect> {
        let r = lay.him?;
        let foot = pos2(r.center().x, r.top() + r.height() * 0.988);
        let k = 0.68 + 0.32 * self.grown;
        Some(Rect::from_min_max(foot + (r.min - foot) * k, foot + (r.max - foot) * k))
    }

    /// Where his feet are, and how tall he is there.
    fn spot(&self, lay: &Lay, s: Spot) -> (Pos2, f32) {
        match (s, self.stands(lay)) {
            (Spot::In(s), _) => s.sits(lay),
            (_, Some(r)) => (pos2(r.center().x, r.top() + r.height() * 0.985), r.height() * 0.80),
            // (There's no room for him beside it: he comes down the chimney.)
            _ => (lay.reels.center_top() - vec2(0.0, lay.cell.y * 0.3), lay.cell.y * 1.1),
        }
    }

    /// Where the number of spins is written: on the slate, or on the hearthstone.
    fn written(&self, lay: &Lay) -> Pos2 {
        match lay.him {
            Some(r) => {
                let s = slate(r);
                s.min + s.size() * (BLACK.min.to_vec2() + vec2(0.5, CHALKS[0].0) * BLACK.size()) / SLATE
            }
            None => on(lay, CHALKED[1].0, FRONT.0),
        }
    }

    /// There's no room for that many signs: what's called out stands where he isn't.
    fn calls(&self, k: &mut Kit, i: usize, big: f32, lay: &Lay) {
        let high = self.meal.is_some_and(|m| m.on.place(lay).center().y < lay.reels.center().y);
        let at = if high { lay.reels.center_bottom() - vec2(0.0, lay.cell.y * 0.56) } else { lay.reels.center_top() + vec2(0.0, lay.cell.y * 0.56) };
        k.hush();
        k.say(SIGNS[i], at, big, GOLD);
    }

    /// All that lies there falls out (but for those places), and the embers that aren't to stay go out.
    fn clears(&mut self, clock: f64, stay: impl Fn(usize) -> bool) -> usize {
        let mut gone = 0;
        for i in 0..CELLS {
            let c = &mut self.cells[i];
            if self.burns[i].is_some() && !stay(i) {
                (self.burns[i], self.dies[i]) = (None, Some(clock + (i / ROWS) as f64 * 0.02));
                gone += 1;
            }
            if !c.gone && c.out.is_none() {
                (c.out, c.lit) = (Some(clock + (i / ROWS) as f64 * 0.026 + (ROWS - 1 - i % ROWS) as f64 * 0.012), None);
            }
        }
        gone
    }

    fn happens(&mut self, k: &mut Kit, what: Due, now: f64, lay: &Lay, house: &mut dyn House) {
        let (clock, side) = (k.clock, lay.side());
        match what {
            Due::Burns(i, j) => {
                let c = &mut self.cells[i];
                if !c.gone && c.sym < CHIP {
                    self.ashes.push((i, c.sym, clock));
                    c.gone = true;
                }
                (self.burns[i], self.dies[i]) = (Some(clock), None);
                let at = lay.at(i);
                k.fx.add(Bit { at, size: (side * 2.2, side * 1.3), born: now, life: 0.30, cell: bit::SOFT, c: FIRE, a: 0.95, layer: Layer::Board, ..Default::default() });
                k.fx.add(Bit { at, size: (side * 0.5, side * 2.0), born: now, life: 0.36, cell: bit::RING, c: HOT, a: 0.75, layer: Layer::Board, ..Default::default() });
                k.fx.sparks(now, at, 10, side * 4.6, side * 0.11, HOT, 0.55, Layer::Over);
                k.fx.shake(now, 2.0, 0.12);
                house.sound(Sound { name: "ember", loud: 0.85, pan: pan(i), cents: climb(j) });
            }
            Due::Lies(n) => {
                let j = (n.clamp(1, NINE) - 1) as usize;
                self.has(n.min(NINE), clock);
                self.lies[j] = clock;
                let at = socket(lay, j);
                let r = SOCKETS.2 * lay.k;
                k.fx.add(Bit { at, size: (r * 1.2, r * 5.0), born: now, life: 0.45, cell: bit::RING, c: GOLD, a: 0.9, layer: Layer::Over, ..Default::default() });
                k.fx.sparks(now, at, 14, r * 7.0, r * 0.26, GOLD, 0.55, Layer::Over);
                house.sound(Sound { name: "clink", loud: 0.9, pan: j as f32 * 0.1 - 0.4, cents: climb(j) });
                if n == NINE {
                    k.fx.flash(now, GOLD, 0.22, 0.45);
                    house.sound(Sound { name: "nine", loud: 1.0, pan: 0.0, cents: 0 });
                }
            }
            Due::Pours => {
                (self.pours, self.counted) = (Some(clock), 0);
                house.sound(Sound { name: "pours", loud: 1.0, pan: 0.3, cents: 0 });
            }
            Due::Left(n) => {
                if let Some(m) = &mut self.meal {
                    (m.left, m.last) = (n, false);
                }
                self.ticked = clock;
                let at = self.written(lay);
                k.fx.sparks(now, at, 16, side * 3.0, side * 0.14, GOLD, 0.6, Layer::Over);
                house.sound(Sound { name: "more", loud: 0.9, pan: 0.5, cents: 0 });
            }
            Due::Thumps => {
                if let Some(m) = &mut self.meal {
                    (m.hop, m.down) = (None, clock);
                    let seat = m.on;
                    let (foot, tall) = seat.sits(lay);
                    puffs(k, now, foot, tall * 0.7, 7, 0.50, Layer::Over);
                    k.fx.sparks(now, foot, 26, side * 6.0, side * 0.15, HOT, 0.8, Layer::Over);
                    for i in 0..CELLS {
                        if sits(seat.at, seat.big) >> i & 1 != 0 {
                            self.burns[i] = Some(clock);
                        }
                    }
                }
                k.fx.shake(now, 9.0, 0.38);
                house.sound(Sound { name: "thump", loud: 1.0, pan: 0.0, cents: 0 });
            }
            Due::Shrinks(at) => {
                let Some(m) = &mut self.meal else { return };
                let mid = lay.reels.center_bottom() - vec2(0.0, lay.reels.height() * 0.40);
                (m.on, m.fills, m.grows, m.down) = (Seat { at, big: 1 }, None, None, clock);
                puffs(k, now, mid, side * 2.4, 16, 0.70, Layer::Over);
                house.sound(Sound { name: "puff", loud: 0.9, pan: 0.0, cents: 0 });
            }
            Due::Plays(name, loud, pan, cents) => house.sound(Sound { name, loud, pan, cents }),
            Due::Draws => if k.actor.busy() {
                house.sound(Sound { name: "draws", loud: 0.85, pan: 0.45, cents: 0 });
            },
        }
    }

    /// He breathes out: the chip he's found flies up to the others, and as many embers as it says come out of his mouth, one after the other. (Two of them go in one breath. And where he couldn't be in time they
    /// come down the chimney.) How long that takes.
    fn breathes(&mut self, k: &mut Kit, n: u8, embers: &[u8], now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let clock = k.clock;
        let at = embers.first().map_or(0, |i| *i as usize);
        self.tosses.push(Toss { n, from: lay.at(at), since: clock });
        self.cells[at].gone = true;
        self.later(clock + TOSS as f64, Due::Lies(n));
        self.calls(k, 4 + n as usize, 0.80, lay);
        house.sound(Sound { name: "count", loud: 1.0, pan: 0.0, cents: climb(n as usize - 1) });
        let mouth = self.stands(lay).filter(|_| k.did(1.20, now)).map(|r| r.min + r.size() * MOUTH);
        if mouth.is_some() {
            house.sound(Sound { name: "blows", loud: 1.0, pan: 0.45, cents: 0 });
        }
        self.throws(embers, mouth, clock, lay);
        let long = FLIES + (embers.len().max(1) - 1) as f32 * EACH as f32 + 0.14;
        if n < NINE {
            return long.max(TOSS + 0.06);
        }
        // (That's as far as he can get. They're all his again, and he begins with one.)
        self.later(clock + (long + 0.30) as f64, Due::Pours);
        long + 1.05
    }

    /// Embers on their way to those places, from there; or down the chimney.
    fn throws(&mut self, embers: &[u8], from: Option<Pos2>, since: f64, lay: &Lay) {
        for (j, i) in embers.iter().map(|i| *i as usize).enumerate() {
            let since = since + j as f64 * EACH;
            let to = lay.at(i);
            let (from, arch) = match from {
                Some(p) => (p, 0.75 + 0.5 * hash(i as u64, 21)),
                None => (pos2(to.x + (hash(i as u64, 22) - 0.5) * lay.cell.x * 1.6, lay.reels.top() - lay.cell.y * 1.4), 0.0),
            };
            self.comets.push(Comet { from, to: i, since, long: FLIES, arch });
            self.later(since + FLIES as f64, Due::Burns(i, j));
        }
    }

    /// Everything that's been won together comes up over the places it's won on; where he's one of them, beside him.
    fn tells(&mut self, k: &mut Kit, wins: &[Win], times: u64, lay: &Lay) {
        let his = self.meal.map_or(0, |m| sits(m.on.at, m.on.big));
        for s in self.sums.drain(..) {
            k.unsay(&s);
        }
        // (The best of them has the best place.)
        let mut all: Vec<&Win> = wins.iter().collect();
        all.sort_by_key(|w| std::cmp::Reverse(w.pays));
        let sum = |w: &&Win| {
            let over: Vec<Pos2> = clear_of_him(w.places(), his).into_iter().map(|i| lay.at(i)).collect();
            let mid = (over.iter().fold(Vec2::ZERO, |a, b| a + b.to_vec2()) / over.len().max(1) as f32).to_pos2();
            let x100 = w.pays * times;
            let worth = x100 as f32 / 100.0;
            Sum { x100, over, mid, big: if all.len() == 1 { 0.62 } else { 0.48 } + (0.06 * worth.max(1.0).ln()).min(0.34) }
        };
        let sums: Vec<Sum> = all.iter().map(sum).collect();
        self.sums = k.tells_all(&sums, |_, _| Vec2::ZERO, lay).into_iter().map(|s| s.text).collect();
    }

    // ---------------------------------------------------------------------- how that's drawn

    /// The study he hatched in: late in the evening with the lamps lit, or in the middle of the night with the moon in it.
    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d) = (lay.area, smooth(self.deep, 0.0, 1.0));
        let (Some(fx), Some(day)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let t = now as f32;
        let r = Rect::from_center_size(area.center(), area.size() * 1.03).translate(hall + vec2((now * 0.11).sin() as f32 * area.width() * 0.006, (now * 0.083).cos() as f32 * area.height() * 0.005));
        // (As far to the left as it goes: the desk lamp stood right behind him, and he had a green plume on his egg.)
        let part = cover(vec2(16.0, 9.0), r, (0.92, 0.5));
        if d < 1.0 {
            pic(p, day.id(), part, r.center(), r.size(), 0.0, Color32::WHITE);
        }
        if let Some(b) = (d > 0.0).then(|| k.art.here("night", How::AsItIs)).flatten() {
            pic(p, b.id(), part, r.center(), r.size(), 0.0, ink(Color32::WHITE, d));
        }
        // The fire's light on the floor and the walls about it.
        let f = flickers(t, 0.0);
        pic(p, fx.id(), uv(bit::SOFT), pos2(lay.frame.center().x, lay.frame.bottom()), vec2(lay.frame.width() * 1.7, lay.frame.height() * 0.95), 0.0, light(FIRE, (0.20 + 0.10 * self.fire) * f));
        // Dust hangs in it; at night it's the moon's.
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..34u64 {
            let far = hash(i, 4);
            let u = (now * (0.010 + 0.014 * far as f64) + hash(i, 2) as f64).fract() as f32;
            let x = area.left() + area.width() * (hash(i, 3) + 0.05 * (t * 0.13 + i as f32).sin()).fract();
            let a = (u * 6.0).min(1.0).min((1.0 - u) * 6.0) * (0.35 + 0.35 * (t * (0.6 + far) + i as f32).sin());
            quad(&mut m, uv(bit::SPARK), pos2(x, area.bottom() - area.height() * u), Vec2::splat(area.height() * (0.006 + 0.008 * far)), 0.0, light(mix(HOT, MOON, d), a.max(0.0)));
        }
        p.add(Shape::mesh(m));
    }

    /// The hearth: sooty bricks with a glow under them, or a fire that's lit.
    fn hearth(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(wall)) = (k.art.here("fx", How::AsItIs), k.art.here("wall", How::AsItIs)) else { return };
        let (r, d, t) = (lay.reels.expand(5.0 * lay.k), smooth(self.fire, 0.0, 1.0), now as f32);
        let own = &p.with_clip_rect(r.intersect(p.clip_rect()));
        let lit = (d > 0.0).then(|| k.art.here("hearth", How::AsItIs)).flatten();
        if d < 1.0 || lit.is_none() {
            pic(own, wall.id(), WHOLE, r.center(), r.size(), 0.0, Color32::from_gray(214));
        }
        if let Some(h) = lit {
            pic(own, h.id(), cover(vec2(16.0, 9.0), r, (0.5, 0.55)), r.center(), r.size(), 0.0, ink(Color32::from_gray(150), d));
        }
        let f = flickers(t, 1.0);
        pic(own, fx.id(), uv(bit::SOFT), pos2(r.center().x, r.bottom()), vec2(r.width() * 1.5, r.height() * (0.80 + 0.30 * d) * f), 0.0, light(FIRE, (0.26 + 0.14 * d) * f));
        // What's left of the last fire goes up the chimney.
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..(16 + (18.0 * d) as u64) {
            let far = hash(i, 14);
            let u = (now * (0.16 + 0.16 * far as f64) + hash(i, 12) as f64).fract() as f32;
            let n = (now * (0.16 + 0.16 * far as f64) + hash(i, 12) as f64).floor() as u64;
            let x = r.left() + r.width() * (hash(n, 13 + i) + 0.030 * (t * (1.4 + far) + i as f32).sin());
            quad(&mut m, uv(bit::SPARK), pos2(x, r.bottom() - r.height() * u), Vec2::splat(lay.cell.y * (0.05 + 0.05 * far) * (1.0 - 0.6 * u)), 0.0, light(mix(HOT, DEEP, u), 0.85 * (1.0 - u)));
        }
        own.add(Shape::mesh(m));
        // It lies deeper than its frame: darker along its edges, and most at the top, where the chimney is.
        let soft = uv(bit::DOT).shrink2(uv(bit::DOT).size() * vec2(0.48, 0.48));
        let (a, b) = (ink(Color32::BLACK, 0.62), Color32::TRANSPARENT);
        let w = 60.0 * lay.k;
        pic4(own, fx.id(), soft, Rect::from_min_size(r.min, vec2(r.width(), w * 2.2)), [a, a, b, b]);
        pic4(own, fx.id(), soft, Rect::from_min_size(r.min, vec2(w, r.height())), [a, b, b, a]);
        pic4(own, fx.id(), soft, Rect::from_min_max(pos2(r.right() - w, r.top()), r.max), [b, a, a, b]);
    }

    /// The iron bars, one under each row: and what burns along them.
    fn bars(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let w = (8.0 * lay.k).max(1.5);
        let mut m = Mesh::with_texture(fx.id());
        for r in 0..ROWS {
            let y = lay.reels.top() + (r + 1) as f32 * lay.cell.y - w * if r + 1 == ROWS { 0.6 } else { 0.0 };
            let bar = Rect::from_min_max(pos2(lay.reels.left() - w, y - w / 2.0), pos2(lay.reels.right() + w, y + w / 2.0));
            p.rect_filled(bar.translate(vec2(0.0, w * 0.55)), 0.0, ink(Color32::BLACK, 0.42));
            p.rect_filled(bar, 0.0, SOOT);
            p.rect_filled(Rect::from_min_max(bar.min, pos2(bar.right(), y - w * 0.12)), 0.0, IRON);
            p.rect_filled(Rect::from_min_max(bar.min, pos2(bar.right(), bar.top() + (w * 0.16).max(0.7))), 0.0, mix(IRON, COPPER, 0.42));
            for f in self.fuses.iter().filter(|f| f.row == r) {
                let t = (k.clock - f.since) as f32;
                let (from, to) = (lay.reels.left() + f.from as f32 * lay.cell.x, lay.reels.left() + (f.to + 1) as f32 * lay.cell.x);
                let (x, a) = (from + (to - from) * over(t, 0.0, 0.30), 1.0 - over(t, 0.85, 1.35));
                if a <= 0.0 || x <= from {
                    continue;
                }
                // (White where it burns, red where it's burnt.)
                let glow = Rect::from_min_max(pos2(from, y - w * 2.6), pos2(x, y + w * 2.6));
                let c = light(FIRE, 0.95 * a * flickers(now as f32, r as f32));
                let band = Rect::from_min_max(pos2(uv(bit::BAND).center().x, uv(bit::BAND).top()), pos2(uv(bit::BAND).center().x, uv(bit::BAND).bottom()));
                pic4(p, fx.id(), band, glow, [c; 4]);
                p.rect_filled(Rect::from_min_max(pos2(from, y - w * 0.42), pos2(x, y + w * 0.42)), 0.0, ink(mix(DEEP, HOT, 0.62), a));
                if t < 0.42 {
                    let b = 1.0 - over(t, 0.30, 0.42);
                    quad(&mut m, uv(bit::SOFT), pos2(x, y), Vec2::splat(lay.cell.y * 0.72), 0.0, light(HOT, 0.95 * b));
                    quad(&mut m, uv(bit::GLINT), pos2(x, y), Vec2::splat(lay.cell.y * 0.86), t * 9.0, light(Color32::WHITE, b));
                }
            }
        }
        if !m.is_empty() {
            p.add(Shape::mesh(m));
        }
    }

    /// What lies there, what falls, and what glows.
    fn board(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(white)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        let (Some(coals), Some(chips)) = (k.art.here("coals", How::AsItIs), k.art.here("chips", How::AsItIs)) else { return };
        let (side, clock, t) = (lay.side(), k.clock, now as f32);
        let any = self.cells.iter().any(|c| c.lit.is_some());
        // (Once that's been seen it all comes back, but for a little.)
        let back_again = over(self.cells.iter().filter_map(|c| c.lit).fold(None, |a: Option<f64>, x| Some(a.map_or(x, |a| a.max(x)))).map_or(0.0, |x| (clock - x) as f32), 1.3, 1.9);
        let night = self.meal.is_some_and(|m| m.night);
        let bells = self.bells();
        let (mut under, mut all, mut whites, mut round) = (Mesh::with_texture(fx.id()), Mesh::with_texture(syms.id()), Mesh::with_texture(white.id()), Mesh::with_texture(chips.id()));
        let (mut coal_m, mut hot_m, mut fires) = (Mesh::with_texture(coals.id()), Mesh::with_texture(fx.id()), Mesh::with_texture(syms.id()));
        let (mut above, mut over_it) = (Mesh::with_texture(fx.id()), Mesh::with_texture(chips.id()));

        // Two bells lie there, and there's more to come: the reel that's next.
        if bells == 2 && self.meal.is_none() && self.asked.is_none() && let Some(c) = (0..REELS).find(|c| (0..ROWS).any(|r| !self.cells[c * ROWS + r].gone && !self.cells[c * ROWS + r].landed)) {
            let r = Rect::from_min_size(pos2(lay.reels.left() + c as f32 * lay.cell.x, lay.reels.top()), vec2(lay.cell.x, lay.reels.height()));
            quad(&mut under, uv(bit::SOFT), r.center(), r.size() * vec2(1.9, 1.35), 0.0, light(GOLD, 0.46 + 0.14 * (t * 12.0).sin()));
        }

        let mut thing = |i: usize, c: &Cell| {
            let (off, stretch) = c.off(clock, 1.0);
            if !(-(ROWS as f32) - 2.0..=ROWS as f32 + 1.0).contains(&off) {
                return;
            }
            let at = lay.at(i) + vec2(0.0, off * lay.cell.y);
            let rests = c.landed && c.out.is_none();
            let (mut turn, mut bright, mut dim, mut grown) = (0.0f32, 0.0f32, 1.0f32, 1.0f32);
            let glow = GLOWS[(c.sym as usize).min(8)];
            if let Some(since) = c.lit {
                let u = (clock - since) as f32;
                grown = 1.0 + 0.10 * back(over(u, 0.0, 0.24)) + 0.030 * (u * 9.0).sin() * over(u, 0.24, 0.4);
                turn = 0.055 * (u * 9.0).sin() * over(u, 0.0, 0.3);
                bright = 0.50 * (1.0 - over(u, 0.0, 0.25));
                quad(&mut under, uv(bit::SOFT), at, lay.cell * vec2(1.45, 1.40), 0.0, light(glow[1], 0.50 * over(u, 0.0, 0.2)));
            } else if any {
                dim = 0.40 + 0.35 * back_again;
            }
            if rests {
                quad(&mut under, uv(bit::SOFT), pos2(at.x, lay.at(i).y + lay.cell.y * 0.40), vec2(side * 0.84, side * 0.22), 0.0, ink(Color32::BLACK, 0.62 * dim));
            }
            if c.sym > CHIP {
                // The one he's looking for is the one to look at.
                let n = c.sym - CHIP;
                let next = night || n == self.counted + 1;
                let mut size = side * ROUND;
                if next && c.out.is_none() {
                    let a = 0.5 + 0.5 * (t * 6.0).sin();
                    // (Behind it: over it, it was a white dish with no number on it.)
                    quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 2.0), 0.0, light(FIRE, 0.80 + 0.20 * a));
                    quad(&mut under, uv(bit::RAYS), at, Vec2::splat(side * 2.1), t * 0.6, light(GOLD, 0.90));
                    quad(&mut above, uv(bit::HOOP), at, Vec2::splat(side * (1.16 + 0.10 * a)), 0.0, light(GOLD, 0.45 + 0.45 * a));
                    if rests {
                        size *= 1.0 + 0.045 * a;
                    }
                    dim = dim.max(0.85);
                } else {
                    dim *= 0.78;
                }
                let m = if self.burns[i].is_some() { &mut over_it } else { &mut round };
                quad(m, chip_uv(n), at, stretch * size, turn, Color32::from_gray((255.0 * dim) as u8));
                return;
            }
            if c.sym == BELL {
                // (It rings as it comes down; and with another one there they don't hang still any more.)
                let u = (clock - self.rang[i]) as f32;
                turn += 0.30 * (-2.6 * u.max(0.0)).exp() * (u * 21.0).sin() + if bells >= 2 && rests { 0.10 * (t * 13.0 + i as f32).sin() } else { 0.0 };
                quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.5), 0.0, light(GOLD, 0.40 + if bells >= 2 { 0.20 * (t * 6.5).sin().abs() } else { 0.0 }));
                quad(&mut under, uv(bit::RAYS), at, Vec2::splat(side * 1.6), -t * 0.3, light(GOLD, 0.34));
                dim = dim.max(0.8);
            }
            let size = stretch * side * OWN * grown;
            quad(&mut all, sixteenth(c.sym as usize), at, size, turn, Color32::from_gray((255.0 * dim) as u8));
            if bright > 0.0 {
                quad(&mut whites, sixteenth(c.sym as usize), at, size, turn, light(glow[0], bright.min(FLASH)));
            }
        };
        for (i, c) in &self.falling {
            thing(*i, c);
        }
        for (i, c) in self.cells.iter().enumerate().filter(|(_, c)| !c.gone) {
            thing(i, c);
        }

        for (i, sym, since) in &self.ashes {
            let u = over((clock - since) as f32, 0.0, 0.24);
            quad(&mut all, sixteenth(*sym as usize), lay.at(*i), Vec2::splat(side * OWN * (1.0 - 0.35 * u)), 0.3 * u, ink(mix(Color32::WHITE, Color32::from_rgb(60, 20, 8), u), 1.0 - u));
        }

        // The embers: each breathes, white where it's just been lit, or where it's part of what pays.
        for i in 0..CELLS {
            let at = lay.at(i);
            if let Some(since) = self.dies[i] {
                let u = over((clock - since) as f32, 0.0, 0.50);
                if u < 1.0 {
                    quad(&mut coal_m, coal_uv(coal(i)), at, lay.cell * COAL * (1.0 - 0.30 * u), 0.0, ink(mix(Color32::WHITE, Color32::from_gray(38), (u * 1.6).min(1.0)), 1.0 - over(u, 0.45, 1.0)));
                }
            }
            let Some(since) = self.burns[i] else { continue };
            let u = (clock - since) as f32;
            if u < 0.0 {
                continue;
            }
            let own = i as u64;
            let won = self.cells[i].lit.map(|s| (clock - s) as f32);
            let dim = if any && won.is_none() { 0.62 + 0.30 * back_again } else { 1.0 };
            let (up, f) = (back(over(u, 0.0, 0.20)).max(0.2), flickers(t, i as f32 * 1.7));
            quad(&mut hot_m, uv(bit::SOFT), at, lay.cell * 2.1, 0.0, light(FIRE, 0.34 * f * dim));
            quad(&mut coal_m, coal_uv(coal(i)), at, lay.cell * COAL * up, 0.0, Color32::from_gray((255.0 * dim) as u8));
            let white = (1.0 - over(u, 0.10, 0.75)).max(won.map_or(0.0, |w| 0.62 * over(w, 0.0, 0.15) * (0.80 + 0.20 * (w * 10.0).sin()))).max(0.10 + 0.09 * (t * (1.6 + hash(own, 5)) + i as f32).sin());
            // (It's light on it: painted over it, it was beige as it went.)
            let white = white.clamp(0.0, 1.0);
            quad(&mut coal_m, coal_uv(3), at, lay.cell * COAL * up, 0.0, light(mix(FIRE, CREAM, white * white), white));
            // It burns where there's air over it.
            if i % ROWS == 0 || self.burns[i - 1].is_none() {
                flames(&mut fires, pos2(at.x, at.y - lay.cell.y * 0.40 * up), lay.cell.y * 0.40 * up * (1.0 + 0.8 * (1.0 - over(u, 0.0, 0.5))), t, own, dim);
            }
        }
        for m in [under, all, whites, round, hot_m, coal_m, fires, above, over_it] {
            if !m.is_empty() {
                p.add(Shape::mesh(m));
            }
        }
    }

    /// How many bells lie there.
    fn bells(&self) -> usize {
        self.cells.iter().filter(|c| !c.gone && c.out.is_none() && c.landed && c.sym == BELL).count()
    }

    /// The nine sockets in the mantelpiece, and the chips he's found in theirs.
    fn mantel(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(chips)) = (k.art.here("fx", How::AsItIs), k.art.here("chips", How::AsItIs)) else { return };
        let (r, t, clock) = (SOCKETS.2 * lay.k, now as f32, k.clock);
        let mut m = Mesh::with_texture(chips.id());
        for j in 0..NINE as usize {
            let at = socket(lay, j);
            let next = j == self.counted as usize;
            let a = 0.5 + 0.5 * (t * 3.4).sin();
            pic(p, fx.id(), uv(bit::SOFT), at + vec2(0.0, r * 0.10), Vec2::splat(r * 2.9), 0.0, ink(Color32::BLACK, 0.55));
            p.circle_filled(at, r * 1.10, mix(COPPER, SOOT, 0.55));
            p.circle_filled(at, r * 0.99, SOOT);
            p.circle_stroke(at, r * 1.04, Stroke::new((r * 0.13).max(1.0), COPPER));
            p.circle_stroke(at - vec2(r, r) * 0.025, r * 1.07, Stroke::new((r * 0.035).max(0.6), mix(COPPER, Color32::WHITE, 0.55)));
            if j < self.counted as usize {
                let u = (clock - self.lies[j]) as f32;
                let jump = 1.0 + 0.34 * (1.0 - out(over(u, 0.0, 0.32)));
                quad(&mut m, chip_uv(j as u8 + 1), at, Vec2::splat(r * 1.86 * jump), 0.0, Color32::WHITE);
            } else {
                // (It can be made out which one's to come there.)
                quad(&mut m, chip_uv(j as u8 + 1), at, Vec2::splat(r * 1.70), 0.0, if next { ink(Color32::from_gray(150), 0.46 + 0.20 * a) } else { ink(Color32::from_gray(96), 0.34) });
                if next {
                    pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(r * 3.4), 0.0, light(FIRE, 0.34 + 0.34 * a));
                }
            }
        }
        p.add(Shape::mesh(m));
        if self.pours.is_none() {
            pic(p, fx.id(), uv(bit::RING), socket(lay, self.counted.min(NINE - 1) as usize), Vec2::splat(r * (2.75 + 0.12 * (t * 3.4).sin())), 0.0, light(GOLD, 0.75 + 0.25 * (t * 3.4).sin()));
        }
    }

    /// What's chalked on the hearthstone: on the left what he's looking for and what comes of it, on the right how long it goes on (nothing: how many bells there are till dinner).
    fn chalked(&self) -> (String, Option<String>) {
        let n = self.counted + 1;
        match (&self.meal, self.thrown) {
            (Some(m), _) => (if m.night { "ANY CHIP: 1 MORE SPIN".into() } else { format!("FIND {n}: 1 MORE SPIN") }, Some(if m.last { spins(0) } else { spins(m.left.max(1)) })),
            (None, left) => (if n > NINE { "ALL NINE!".into() } else { format!("FIND {n}: {n} EMBER{}", if n == 1 { "" } else { "S" }) }, left.map(spins)),
        }
    }

    fn stone(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(chalk), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("chalk", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (left, right) = self.chalked();
        let y = FRONT.0;
        // (A sum of a great many numbers takes the room of what's written beside it.)
        let plate = k.summed(lay).map(|s| s.plate);
        let beside = |from: f32, to: f32| plate.map_or(1.0, |r| smooth((from - r.right()).max(r.left() - to), -10.0 * lay.k, 8.0 * lay.k));
        let (x, room) = CHALKED[0];
        let high = self.chalk.fits(&left, FRONT.1 * lay.k, room * lay.k);
        let (mid, half) = (on(lay, x, y), self.chalk.wide(&left, high) / 2.0);
        self.chalk.draw(p, &chalk, &left, mid, high, 0.0, ink(Color32::WHITE, beside(mid.x - half, mid.x + half)));
        let (x, room) = CHALKED[1];
        // (On the slate it's said already.)
        if self.meal.is_some() && lay.him.is_some() {
            return;
        }
        if let Some(words) = right {
            let jump = 1.0 + 0.24 * (1.0 - out(over((k.clock - self.ticked) as f32, 0.0, 0.4)));
            let high = self.chalk.fits(&words, FRONT.1 * lay.k, room * lay.k);
            let (mid, half) = (on(lay, x, y), self.chalk.wide(&words, high) / 2.0);
            self.chalk.draw(p, &chalk, &words, mid, high * jump, 0.0, ink(Color32::WHITE, beside(mid.x - half, mid.x + half)));
            return;
        }
        // DINNER, and a bell for each that's wanted.
        let (words, own) = ("DINNER", 74.0 * lay.k);
        let high = self.chalk.fits(words, FRONT.1 * lay.k, (room - 3.3 * 74.0) * lay.k);
        let wide = self.chalk.wide(words, high) + own * (BELLS as f32 + 0.25);
        let from = on(lay, x, y).x - wide / 2.0;
        let seen = beside(from, from + wide);
        self.chalk.draw(p, &chalk, words, pos2(from + self.chalk.wide(words, high) / 2.0, on(lay, x, y).y), high, 0.0, ink(Color32::WHITE, seen));
        let there = self.bells();
        for j in 0..BELLS as usize {
            let at = pos2(from + wide - own * (BELLS as f32 - j as f32 - 0.5), on(lay, x, y).y);
            let is = j < there;
            if is {
                pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(own * 1.9), 0.0, light(GOLD, 0.62 * seen));
            }
            pic(p, syms.id(), sixteenth(BELL as usize), at, Vec2::splat(own * if is { 1.12 } else { 0.96 }), if is { 0.14 * (now as f32 * 12.0 + j as f32).sin() } else { 0.0 }, if is { ink(Color32::WHITE, seen) } else { ink(Color32::from_gray(176), 0.62 * seen) });
        }
    }

    /// The dragon beside the fireplace; or, while he's in it, the slate that says how it goes.
    fn himself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(whole), Some(r)) = (lay.him, self.stands(lay)) else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        if self.meal.is_some() || self.outs.is_some() {
            return self.easel(k, p, whole, now);
        }
        let t = now as f32;
        let foot = pos2(r.center().x, r.top() + r.height() * 0.975);
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.08), r.size() * vec2(1.35, 1.05), 0.0, light(FIRE, 0.17 * flickers(t, 2.0)));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.86, r.width() * 0.17), 0.0, ink(Color32::BLACK, 0.78));
        if !k.actor.draws(p, r, now, Color32::WHITE) {
            // (No film here: he stands still, but for his breath.)
            if let Some(s) = k.art.here("him", How::AsItIs) {
                let tall = r.height() * (1.0 + 0.006 * (t * 1.9).sin());
                pic(p, s.id(), WHOLE, pos2(r.center().x, r.bottom() - tall / 2.0), vec2(r.width(), tall), 0.0, Color32::WHITE);
            }
        }
    }

    /// How many spins there are, what he's looking for, and what comes of nine.
    fn slated(&self, m: &Meal) -> [String; 3] {
        [if m.last { spins(0) } else { spins(m.left.max(1)) }, if m.night { "ANY".into() } else { "NEXT".into() }, if m.then > 1 { format!("ALL PAYS X{}", m.then) } else { "NINE: X2".into() }]
    }

    fn easel(&self, k: &Kit, p: &Painter, him: Rect, now: f64) {
        let (Some(fx), Some(board), Some(chalk), Some(chips)) = (k.art.here("fx", How::AsItIs), k.art.here("slate", How::AsItIs), k.art.here("chalk", How::AsItIs), k.art.here("chips", How::AsItIs)) else { return };
        let up = match (&self.meal, self.outs) {
            (Some(m), _) => back(over((k.clock - m.since) as f32, 0.30, 0.66)),
            (_, Some((_, since))) => 1.0 - over((k.clock - since) as f32, 0.0, 0.26),
            _ => return,
        };
        if up <= 0.02 {
            return;
        }
        let r = slate(him);
        let r = Rect::from_min_max(pos2(r.left(), r.bottom() - r.height() * up), r.max);
        pic(p, fx.id(), uv(bit::SOFT), r.center(), r.size() * vec2(1.6, 1.2), 0.0, light(FIRE, 0.16 * flickers(now as f32, 3.0)));
        pic(p, fx.id(), uv(bit::SOFT), r.center_bottom() - vec2(0.0, r.width() * 0.04), vec2(r.width() * 1.10, r.width() * 0.20), 0.0, ink(Color32::BLACK, 0.75));
        pic(p, board.id(), WHOLE, r.center(), r.size(), 0.0, Color32::WHITE);
        let Some(m) = self.meal.filter(|_| up > 0.9) else { return };
        let (z, black) = (r.width() / SLATE.x, Rect::from_min_max(r.min + BLACK.min.to_vec2() * r.size() / SLATE, r.min + BLACK.max.to_vec2() * r.size() / SLATE));
        let jump = 1.0 - out(over((k.clock - self.ticked) as f32, 0.0, 0.42));
        for (i, (words, (y, high, room))) in self.slated(&m).iter().zip(CHALKS).enumerate() {
            let at = pos2(black.center().x, black.top() + y * black.height());
            // (The chip he's after is drawn behind the word.)
            let own = if i == 1 { DRAWN * z } else { 0.0 };
            let gap = own * 0.20;
            let high = self.chalk.fits(words, high * z, room * black.width() - own - gap) * if i == 0 { 1.0 + 0.20 * jump } else { 1.0 };
            let c = if i == 2 && m.then > 1 { mix(HOT, Color32::WHITE, 0.3) } else { Color32::WHITE };
            self.chalk.draw(p, &chalk, words, at - vec2((own + gap) / 2.0, 0.0), high, 0.0, c);
            if own > 0.0 {
                let at = at + vec2((self.chalk.wide(words, high) + gap) / 2.0, 0.0);
                pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(own * 1.7), 0.0, light(FIRE, 0.30 + 0.16 * (now as f32 * 3.4).sin()));
                if m.night && let Some(s) = k.art.here("symbols", How::AsItIs) {
                    pic(p, s.id(), sixteenth(BLANK), at, Vec2::splat(own), 0.0, Color32::WHITE);
                } else {
                    pic(p, chips.id(), chip_uv(self.counted + 1), at, Vec2::splat(own), 0.0, Color32::WHITE);
                }
            }
        }
    }

    /// The dragon in the hearth, or on his way into it or out.
    fn within(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (foot, tall, squash, lean, flies) = match (&self.meal, self.outs) {
            (Some(m), _) => {
                let (foot, tall, squash, lean) = m.is(self, lay, k.clock);
                (foot, tall, squash, lean, m.hop.is_some_and(|h| h.0 == Spot::Beside))
            }
            (_, Some((seat, since))) => {
                let u = over((k.clock - since) as f32, 0.0, CLIMB);
                let ((a, was), (b, tall)) = (seat.sits(lay), self.spot(lay, Spot::Beside));
                (a + (b - a) * u - vec2(0.0, lay.cell.y * 1.3 * 4.0 * u * (1.0 - u)), was + (tall - was) * u, -0.08 * (u * std::f32::consts::PI).sin(), 0.14 * (u * std::f32::consts::PI).sin(), true)
            }
            _ => return,
        };
        // (In there he's behind the frame; on his way he's before it.)
        let own = if flies { p.clone() } else { p.with_clip_rect(lay.reels.expand(4.0 * lay.k).intersect(p.clip_rect())) };
        let r = canvas(foot, tall, squash);
        let won = self.cells.iter().any(|c| c.lit.is_some());
        pic(&own, fx.id(), uv(bit::SOFT), foot - vec2(0.0, tall * 0.42), Vec2::splat(tall * 1.75), 0.0, light(FIRE, (0.34 + if won { 0.22 } else { 0.0 }) * flickers(now as f32, 4.0)));
        pic(&own, fx.id(), uv(bit::SOFT), foot, vec2(tall * 0.95, tall * 0.20), 0.0, ink(Color32::BLACK, 0.80));
        if self.baby.draws(&own, r, now, Color32::WHITE) {
            return;
        }
        if let Some(s) = k.art.here("sits", How::AsItIs) {
            pic(&own, s.id(), WHOLE, r.center(), r.size(), lean, Color32::WHITE);
        }
    }

    /// Its name, under the mantelpiece's end and over his head.
    fn logo(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(him), Some(l)) = (lay.him, k.art.here("logo", How::AsItIs)) else { return };
        let edge = lay.area.right() - 8.0;
        let head = him.top() + him.height() * (PLACE.top / PLACE.him.y - 0.012);
        let rooms = [Rect::from_min_max(pos2(lay.reels.right() + 58.0 * lay.k, on(lay, 0.0, 356.0).y), pos2(edge, head)), Rect::from_min_max(pos2(lay.frame.right() + 6.0 * lay.k, lay.area.top() + 8.0), pos2(edge, head))];
        let Some((room, size)) = rooms.into_iter().filter(|r| r.is_positive()).map(|r| (r, fits(vec2(1300.0, 678.0), r.size()))).max_by(|a, b| a.1.x.total_cmp(&b.1.x)) else { return };
        if size.x > 90.0 {
            let at = pos2(room.center().x.min(room.right() - size.x / 2.0), room.top() + size.y / 2.0 + 2.0 * (now as f32 * 0.9).sin());
            crate::put::note("name", Rect::from_center_size(at, size), "");
            pic(p, l.id(), WHOLE, at, size, 0.0, ink(Color32::WHITE, 1.0 - k.dark));
        }
    }

    /// Whatever's in the air: embers with their tails, and chips.
    fn flies(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(coals), Some(chips)) = (k.art.here("fx", How::AsItIs), k.art.here("coals", How::AsItIs), k.art.here("chips", How::AsItIs)) else { return };
        let (side, clock) = (lay.side(), k.clock);
        let (mut tails, mut heads, mut rounds) = (Mesh::with_texture(fx.id()), Mesh::with_texture(coals.id()), Mesh::with_texture(chips.id()));
        for c in &self.comets {
            let t = (clock - c.since) as f32;
            if !(0.0..=c.long).contains(&t) {
                continue;
            }
            let to = lay.at(c.to);
            let at = |u: f32| c.from + (to - c.from) * u - vec2(0.0, c.arch * lay.cell.y * 4.0 * u * (1.0 - u));
            let u = t / c.long;
            // (Its tail's as long as the way it's come in a tenth of a second.)
            let way: Vec<(Pos2, f32, Color32)> = (0..=9).map(|j| (j as f32 / 9.0, (u - j as f32 * 0.036).max(0.0))).map(|(j, u)| (at(u), side * 0.24 * (1.0 - 0.85 * j), light(mix(HOT, DEEP, j * 1.3), 0.95 * (1.0 - j)))).collect();
            ribbon(&mut tails, uv(bit::BAND), &way);
            quad(&mut tails, uv(bit::SOFT), at(u), Vec2::splat(side * 1.15), 0.0, light(FIRE, 0.90));
            quad(&mut tails, uv(bit::SOFT), at(u), Vec2::splat(side * 0.55), 0.0, light(HOT, 0.90));
            let big = side * (0.12 + 0.72 * smooth(u, 0.0, 0.75));
            quad(&mut heads, coal_uv(3), at(u), Vec2::splat(big), t * 11.0, Color32::WHITE);
        }
        let r = SOCKETS.2 * lay.k;
        for c in &self.tosses {
            let u = over((clock - c.since) as f32, 0.0, TOSS);
            let (to, e) = (socket(lay, (c.n.clamp(1, NINE) - 1) as usize), u * u * (3.0 - 2.0 * u));
            let at = c.from + (to - c.from) * e - vec2(0.0, lay.cell.y * 0.7 * (u * std::f32::consts::PI).sin());
            let big = side * ROUND * (1.0 + 0.35 * (u * std::f32::consts::PI).sin()) * (1.0 - e) + r * 1.86 * e;
            quad(&mut tails, uv(bit::SOFT), at, Vec2::splat(big * 1.9), 0.0, light(GOLD, 0.60));
            // (It turns over on its way.)
            let turns = (u * std::f32::consts::TAU).cos().abs().max(0.12);
            quad(&mut rounds, chip_uv(c.n), at, vec2(big * turns, big), 0.0, Color32::WHITE);
        }
        if let Some(since) = self.pours {
            let to = match (&self.meal, self.stands(lay)) {
                (None, Some(r)) => r.min + r.size() * ARMS,
                (Some(m), _) => { let (foot, tall, ..) = m.is(self, lay, clock); foot - vec2(0.0, tall * 0.40) }
                _ => lay.reels.center(),
            };
            for j in 0..NINE as usize {
                let u = over((clock - since) as f32 - 0.055 * (NINE as usize - 1 - j) as f32, 0.0, 0.46);
                if u >= 1.0 {
                    continue;
                }
                let from = socket(lay, j);
                let e = u * u;
                let at = from + (to - from) * e - vec2(0.0, lay.cell.y * 0.9 * (u * std::f32::consts::PI).sin());
                quad(&mut tails, uv(bit::SOFT), at, Vec2::splat(r * 3.6), 0.0, light(GOLD, 0.50));
                quad(&mut rounds, chip_uv(j as u8 + 1), at, Vec2::splat(r * 1.86 * (1.0 + 0.5 * (u * std::f32::consts::PI).sin())), u * 7.0, Color32::WHITE);
            }
        }
        for m in [tails, heads, rounds] {
            if !m.is_empty() {
                p.add(Shape::mesh(m));
            }
        }
        let _ = now;
    }

    /// The fireplace, all of it but whoever stands beside it.
    fn machine(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        self.hearth(k, p, lay, now);
        let own = &p.with_clip_rect(lay.reels.expand(4.0 * lay.k).intersect(p.clip_rect()));
        self.board(k, own, lay, now);
        self.bars(k, own, lay, now);
        let outside = self.outs.is_some() || self.meal.is_some_and(|m| m.hop.is_some_and(|h| h.0 == Spot::Beside));
        if !outside {
            self.within(k, p, lay, now);
        }
        if let Some(fx) = k.art.here("fx", How::AsItIs) {
            k.fx.draw(own, fx.id(), Layer::Board, now);
        }
        if let Some(f) = k.art.here("frame", How::AsItIs) {
            pic(p, f.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, mix(Color32::WHITE, Color32::from_rgb(186, 196, 232), smooth(self.deep, 0.0, 1.0)));
        }
        self.mantel(k, p, lay, now);
        self.stone(k, p, lay, now);
    }
}

/// Where the slate stands, for somebody who'd be there himself otherwise.
fn slate(him: Rect) -> Rect {
    let tall = him.height() * 0.73;
    let foot = pos2(him.center().x, him.top() + him.height() * 0.990);
    Rect::from_min_max(foot - vec2(tall * SLATE.x / SLATE.y / 2.0, tall), foot + vec2(tall * SLATE.x / SLATE.y / 2.0, 0.0))
}

impl Scene for Ember {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/ember/numbers.json"),
        titles: include_str!("../assets/ember/titles.json"),
        plate: None,
        letters: Some(("letters", include_str!("../assets/ember/letters.json"))),
        signs: include_str!("../assets/ember/signs.json"),
        signed: &SIGNS,
        gold: GOLD,
        night: NIGHT,
        lights: [GOLD, HOT, FIRE, MOON, Color32::from_rgb(255, 96, 40)],
        sign: 0,
        asks: "How far has he counted today? Each way is worth the same.",
        home: "The hearth gave",
    };
    const CAST: Cast = Cast {
        film: "him",
        pieces: include_str!("../assets/ember/him.json"),
        moods: &[Mood { stands: "stands1", into: &[None], sways: 0.0 }],
        acts: &[Act(&["blows"]), Act(&["cheers"]), Act(&["roars"]), Act(&["yawns"])],
        joy: Some(CHEERS),
    };

    fn new() -> Ember {
        Ember {
            cells: SHOW.map(Cell::of),
            falling: Vec::new(),
            burns: [None; CELLS],
            dies: [None; CELLS],
            ashes: Vec::new(),
            rang: [-10.0; CELLS],
            counted: 0,
            lies: [-10.0; NINE as usize],
            pours: None,
            kept: (0, 0),
            fell: 0,
            comets: Vec::new(),
            tosses: Vec::new(),
            fuses: Vec::new(),
            thrown: None,
            meal: None,
            outs: None,
            asked: None,
            ticked: -10.0,
            grown: 0.0,
            deep: 0.0,
            fire: 0.0,
            baby: Actor::new(const { &BABY }),
            draws: false,
            hops: None,
            bites: 0,
            lands: None,
            idle: 0.0,
            sums: Vec::new(),
            due: VecDeque::new(),
            chalk: Letters::read(include_str!("../assets/ember/chalk.json")),
            glows: Letters::read(include_str!("../assets/ember/letters.json")),
        }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Ember(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        Lay::of(area, &PLACE)
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 1.02 * dots * 4.0) as u32).clamp(256, 2048);
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.04 * dots) as u32;
        let words = |high: f32| ((2048.0 * high * dots / 112.0) as u32).clamp(512, 2048);
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "coals", How::AsItIs, ((lay.cell.x * COAL * 4.0 * dots) as u32).clamp(256, 1536)),
            a.pic(ctx, "chips", How::AsItIs, ((lay.side() * 0.95 * 3.0 * dots) as u32).clamp(192, 1152)),
            a.pic(ctx, "wall", How::AsItIs, ((lay.reels.width() * dots) as u32).min(1493)),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "chalk", How::AsItIs, words(100.0 * lay.k)),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.5 * dots) as u32).min(1300)),
            a.pic(ctx, "back", How::AsItIs, sky),
        ];
        // (Feeding time's there by the time it's seen: from when two bells lie there.)
        if self.asked.is_some() || self.meal.is_some() || self.outs.is_some() || self.fire > 0.0 || self.bells() >= 2 {
            a.pic(ctx, "hearth", How::AsItIs, ((lay.reels.width() * 1.4 * dots) as u32).min(3840));
            a.pic(ctx, "slate", How::AsItIs, ((area.height() * 0.30 * dots) as u32).clamp(128, 655));
            a.pic(ctx, "letters", How::AsItIs, words(33.0));
            a.pic(ctx, "sits", How::AsItIs, ((area.height() * 0.45 * dots) as u32).clamp(128, 960));
            if self.asked.is_some_and(|q| q.0) || self.meal.is_some_and(|m| m.night) || self.deep > 0.0 {
                a.pic(ctx, "night", How::AsItIs, sky);
            }
        }
        if k.actor.filmless() {
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.5 * dots) as u32).min(704));
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        let clock = k.clock;
        if self.meal.take().is_some() {
            house.music(Some("day"));
        }
        self.due.clear();
        for s in self.sums.drain(..) {
            k.unsay(&s);
        }
        (self.asked, self.thrown, self.outs, self.pours, self.fell) = (None, None, None, None, 0);
        self.comets.clear();
        self.tosses.clear();
        self.fuses.clear();
        if self.clears(clock, |_| false) > 0 {
            house.sound(Sound { name: "out", loud: 0.7, pan: 0.0, cents: 0 });
        }
        self.remembers(k);
        if spun {
            house.sound(Sound { name: "spin", loud: 0.80, pan: 0.0, cents: 0 });
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        // (What's gone comes down again as it was; an ember's out for good.)
        for (i, c) in self.cells.iter_mut().enumerate() {
            let up = (ROWS - 1 - i % ROWS) as f32;
            let sym = if c.gone { SHOW[i] } else { c.sym };
            *c = Cell { sym, from: ROWS as f32 + 0.3 + up * 0.32, at: k.clock + (i / ROWS) as f64 * 0.04, landed: true, gone: false, ..NOTHING };
        }
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        // (What lies there stays: it's day behind it again.)
        if self.meal.take().is_some() {
            house.music(Some("day"));
            self.asked = None;
            self.remembers(k);
        } else if (k.kept, k.play) != self.kept && self.due.is_empty() {
            self.remembers(k);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let long = self.sets_about(k, beat, next, now, lay, house);
        if self.meal.is_some() && !matches!(beat, Beat::Hops { .. }) {
            if let Some(till) = self.hops_in(k, long, next) {
                self.bites_in(k, long, till - long + HOP + 0.06, now);
            }
        }
        long
    }

    fn does(&self, _k: &Kit, beat: &Beat) -> Option<Cue> {
        match beat {
            // (He can smell it already as it comes down, and draws breath.)
            Beat::Counts { .. } => Some(Cue { act: BLOWS, after: 0.10, waited: BLINK }),
            Beat::Nine { .. } => Some(Cue { act: ROARS, after: 0.20, waited: MOMENT }),
            Beat::Wins { wins, .. } if self.meal.is_none() && wins.iter().any(|w| w.kind == EMBER) => Some(Cue { act: ROARS, after: 0.45, waited: 0.0 }),
            Beat::Bells { .. } => Some(Cue { act: CHEERS, after: 0.75, waited: MOMENT }),
            _ => None,
        }
    }

    fn same(&self, before: &Beat, beat: &Beat) -> bool {
        matches!((before, beat), (Beat::Counts { .. }, Beat::Counts { .. }))
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Laid { .. } => 0.5,
            Beat::Reels { .. } | Beat::Counts { .. } => 0.9,
            Beat::Nine { .. } => 2.0,
            Beat::Wins { .. } => WINS + 0.10,
            Beat::Over { .. } => 0.05,
            Beat::Bells { .. } => f32::INFINITY,
            Beat::Begins { .. } => 0.22 + CLIMB + 0.50,
            Beat::Turn { .. } => 0.16,
            Beat::Hops { .. } => 1.0,
            Beat::Fills { .. } => FILLS + 0.40,
            Beat::Most => 0.4,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        match &d.beat {
            // They come as he breathes out.
            Beat::Counts { n, embers } => {
                if d.step == 0 && t >= 0.10 && !k.waits(now) {
                    d.step = 1;
                    d.long = t + self.breathes(k, *n, embers, now, lay, house);
                }
                t >= d.long
            }
            Beat::Nine { embers, .. } => {
                if d.step == 0 && t >= 0.20 && !k.waits(now) {
                    d.step = 1;
                    house.sound(Sound { name: "roar", loud: 1.0, pan: 0.4, cents: 0 });
                    k.fx.shake(now, 10.0, 0.8);
                    k.fx.flash(now, FIRE, 0.26, 0.5);
                    self.calls(k, 13, 1.0, lay);
                    // Up they go, out of sight; and down the chimney they come.
                    if let Some(r) = self.stands(lay) {
                        let from = r.min + r.size() * ROAR;
                        for j in 0..NINE as u64 {
                            let up = vec2((hash(j, 41) - 0.62) * r.width() * 0.9, -lay.area.height() * (1.7 + 0.5 * hash(j, 42)));
                            k.fx.add(Bit { at: from, vel: up, drag: 0.2, size: (r.width() * 0.16, r.width() * 0.10), born: now + 0.035 * j as f64, life: 0.55, cell: bit::SPARK, c: HOT, a: 1.0, light: true, long: 4.0, layer: Layer::Over, ..Default::default() });
                        }
                    }
                    self.throws(embers, None, k.clock + 0.34, lay);
                    d.long = t + 0.34 + FLIES + (embers.len().max(1) - 1) as f32 * EACH as f32 + 0.34;
                }
                t >= d.long
            }
            Beat::Bells { .. } => {
                if d.step == 0 && k.called_out(t, 1.05, now) {
                    d.step = 1;
                    k.asks();
                }
                // (It's over once it's picked, and what comes of that has come.)
                k.answered() && more
            }
            Beat::Hops { n, chip, at, left } => {
                let Some(m) = &mut self.meal else { return true };
                let clock = k.clock;
                // He's off, so that he comes down with his mouth open.
                if d.step == 0 && self.baby.left(BITE + self.bites, now) <= HOP / k.pace() {
                    d.step = 1;
                    let was = m.on;
                    let on = Seat { at: around(*chip as usize, was.big), big: was.big };
                    self.lands = Some((clock + HOP as f64, 0.0));
                    (m.on, m.hop, m.grows) = (on, Some((Spot::In(was), clock, HOP)), None);
                    // (It's still warm where he sat.)
                    for i in (0..CELLS).filter(|i| sits(was.at, was.big) >> i & 1 != 0) {
                        if self.cells[i].sym < CHIP {
                            self.cells[i].gone = true;
                        }
                        self.burns[i] = Some(clock - 0.35);
                    }
                    house.sound(Sound { name: "hop", loud: 0.95, pan: pan(*chip as usize), cents: 60 * *n as i32 });
                    d.long = t + HOP;
                    return false;
                }
                if d.step == 1 && t >= d.long {
                    d.step = 2;
                    // Down, and it's gone.
                    let i = *chip as usize;
                    (m.hop, m.down) = (None, clock);
                    m.eaten += 1;
                    let (first, was) = (m.eaten == 1, m.on);
                    self.cells[i].gone = true;
                    let big = if *n < NINE { BIG[*n as usize] } else { was.big };
                    if *n < NINE {
                        let seat = Seat { at: *at as usize, big };
                        if seat != was {
                            (m.on, m.grows) = (seat, Some((was, clock + 0.10)));
                        }
                    }
                    let seat = m.on;
                    for i in (0..CELLS).filter(|i| (sits(seat.at, seat.big) | sits(was.at, was.big)) >> i & 1 != 0) {
                        if self.cells[i].sym < CHIP {
                            self.cells[i].gone = true;
                        }
                        self.burns[i].get_or_insert(clock);
                    }
                    let (foot, tall) = was.sits(lay);
                    let mouth = foot - vec2(0.0, tall * 0.52);
                    k.fx.shake(now, 4.0 + 1.6 * big as f32, 0.26);
                    k.fx.sparks(now, mouth, 22, lay.side() * 5.5, lay.side() * 0.15, HOT, 0.7, Layer::Over);
                    k.fx.add(Bit { at: mouth, size: (lay.side() * 0.6, lay.side() * (2.0 + big as f32)), born: now, life: 0.42, cell: bit::RING, c: GOLD, a: 0.9, layer: Layer::Over, ..Default::default() });
                    house.sound(Sound { name: "chomp", loud: 1.0, pan: pan(i), cents: -120 * (big as i32 - 1) });
                    house.sound(Sound { name: "count", loud: 0.9, pan: 0.0, cents: climb(*n as usize - 1) });
                    if big > was.big {
                        house.sound(Sound { name: "grows", loud: 0.8, pan: pan(i), cents: -100 * big as i32 });
                    }
                    // (The first time it's said what comes of it; from then on how far he's got.)
                    self.calls(k, if first { 2 } else { 4 + *n as usize }, 0.80, lay);
                    self.tosses.push(Toss { n: *n, from: mouth, since: clock + 0.10 });
                    self.later(clock + 0.10 + TOSS as f64, Due::Lies(*n));
                    k.flights.push(Flight { from: mouth, to: self.written(lay), since: clock + 0.12, long: 0.46, arch: 0.9, what: Flies::Light(GOLD) });
                    self.later(clock + 0.58, Due::Left(*left));
                    d.long = t + if *n == NINE { DOWN + 0.08 } else { DOWN };
                    // (And there's another one: he's his mouth open for that before he's off.)
                    (self.bites, self.lands) = (self.bites + 1, None);
                    // (Or that was the ninth, and all of the hearth burns in a moment: up go his arms. He hears of it while he's still chewing, or he'd be long too late for it.)
                    if *n == NINE {
                        self.baby.does(ASIDE, JOYS, now + ((DOWN + 0.08) / k.pace() + ABLAZE / k.strides()) as f64, LATE, now);
                    }
                    if let Some(till) = self.hops {
                        self.bites_in(k, DOWN, till - DOWN + HOP + 0.06, now);
                    }
                }
                d.step == 2 && t >= d.long
            }
            _ => t >= d.long,
        }
    }

    fn steps(&mut self, k: &mut Kit, dt: f32, now: f64, lay: &Lay, house: &mut dyn House) {
        let (clock, side) = (k.clock, lay.side());
        while self.due.front().is_some_and(|d| d.0 <= clock) {
            let Some((_, what)) = self.due.pop_front() else { break };
            self.happens(k, what, now, lay, house);
        }
        self.falling.retain(|(_, c)| c.out.is_none_or(|o| clock - o < 0.7));
        self.comets.retain(|c| clock - c.since < c.long as f64);
        self.tosses.retain(|c| clock - c.since < TOSS as f64);
        self.ashes.retain(|a| clock - a.2 < 0.3);
        self.fuses.retain(|f| clock - f.since < 1.4);
        if self.pours.is_some_and(|p| clock - p > 1.0) {
            self.pours = None;
        }
        for c in &mut self.cells {
            if !c.gone && c.out.is_some_and(|o| clock - o > 0.7) {
                c.gone = true;
            }
        }

        // What feeding time came to has been seen: he climbs out again, and it's as it was.
        if k.still && self.due.is_empty() {
            if let Some(m) = self.meal.take() {
                house.music(Some("day"));
                house.sound(Sound { name: "hop", loud: 0.9, pan: 0.2, cents: -200 });
                self.outs = Some((m.on, clock));
                self.clears(clock, |_| false);
                for (i, sym) in SHOW.into_iter().enumerate() {
                    if !self.cells[i].gone {
                        self.falling.push((i, self.cells[i]));
                    }
                    let up = (ROWS - 1 - i % ROWS) as f32;
                    self.cells[i] = Cell { sym, from: ROWS as f32 + 0.3 + up * 0.32, at: clock + 0.45 + (i / ROWS) as f64 * APART + up as f64 * 0.010, landed: false, gone: false, ..NOTHING };
                }
                self.remembers(k);
            }
            if self.thrown.take().is_some() {
                self.remembers(k);
            }
        }
        if let Some((_, since)) = self.outs && clock - since >= CLIMB as f64 {
            self.outs = None;
            if let Some(r) = self.stands(lay) {
                puffs(k, now, r.center_bottom() - vec2(0.0, r.height() * 0.12), r.width() * 0.50, 7, 0.45, Layer::Over);
            }
            house.sound(Sound { name: "thump", loud: 0.7, pan: 0.45, cents: 300 });
        }
        let quiet = self.meal.is_none() && self.asked.is_none() && self.thrown.is_none();
        if (k.kept, k.play) != self.kept && quiet && self.due.is_empty() && k.still {
            self.remembers(k);
        }
        // Nothing goes on, and nothing goes on: he yawns.
        if !k.still {
            self.idle = now;
        } else if now - self.idle > 24.0 {
            self.idle = now;
            k.glad(YAWNS, 1.7, now);
        }

        let eases = |at: &mut f32, to: f32, fast: f32| {
            *at += (to - *at) * (1.0 - (-fast * dt).exp());
            if (to - *at).abs() < 0.002 {
                *at = to;
            }
        };
        eases(&mut self.grown, self.counted as f32 / 8.0, 4.0);
        eases(&mut self.deep, f32::from(self.meal.is_some_and(|m| m.night) || self.asked.is_some_and(|q| q.0)), 2.4);
        eases(&mut self.fire, f32::from(self.meal.is_some()), 3.0);
        if k.slept > 0.0 {
            self.baby.sleeps(k.slept);
        }
        // (With no film of him it's a still that hops: that needn't open its mouth first.)
        self.baby.there = !self.baby.filmless();
        self.hears(k, now);
        if self.asked.is_some() || self.meal.is_some() || self.outs.is_some() {
            self.baby.steps(now);
        }

        // What's come down is heard, and what's on it is seen.
        let mut heard = [false; REELS];
        for i in 0..CELLS {
            let c = &mut self.cells[i];
            if c.gone || c.landed || c.out.is_some() || clock < c.lands() {
                continue;
            }
            c.landed = true;
            heard[i / ROWS] = true;
            let (sym, at) = (c.sym, lay.at(i));
            if sym == BELL {
                self.rang[i] = clock;
                let n = self.bells();
                house.sound(Sound { name: "bell", loud: 1.0, pan: pan(i), cents: [0, 400, 700, 1200][(n.max(1) - 1).min(3)] });
                k.fx.add(Bit { at, size: (side * 0.5, side * 2.4), born: now, life: 0.5, cell: bit::RING, c: GOLD, a: 0.95, layer: Layer::Board, ..Default::default() });
                k.fx.sparks(now, at, 14, side * 4.2, side * 0.15, GOLD, 0.6, Layer::Board);
                k.fx.shake(now, 3.0, 0.16);
            } else if sym > CHIP {
                let next = self.meal.is_some_and(|m| m.night) || sym == CHIP + self.counted + 1;
                if next {
                    house.sound(Sound { name: "next", loud: 1.0, pan: pan(i), cents: climb(self.counted as usize) });
                    k.fx.add(Bit { at, size: (side * 0.5, side * 2.3), born: now, life: 0.5, cell: bit::RING, c: GOLD, a: 0.95, layer: Layer::Over, ..Default::default() });
                    k.fx.sparks(now, at, 16, side * 4.4, side * 0.14, GOLD, 0.6, Layer::Over);
                } else {
                    house.sound(Sound { name: "chip", loud: 0.6, pan: pan(i), cents: 100 * (sym - CHIP) as i32 });
                }
            }
        }
        for c in (0..REELS).filter(|c| heard[*c]) {
            if self.cells[c * ROWS..(c + 1) * ROWS].iter().all(|x| x.gone || x.landed) {
                house.sound(Sound { name: "land", loud: 0.55, pan: pan(c * ROWS), cents: c as i32 * 100 });
            }
        }
        // Where it burns along a bar, it spits.
        for j in 0..self.fuses.len() {
            let f = self.fuses[j];
            let u = (clock - f.since) as f32 / 0.30;
            if (0.0..1.0).contains(&u) {
                let x = lay.reels.left() + (f.from as f32 + (f.to + 1 - f.from) as f32 * u) * lay.cell.x;
                k.fx.sparks(now, pos2(x, lay.reels.top() + (f.row + 1) as f32 * lay.cell.y), 1, side * 3.0, side * 0.10, HOT, 0.4, Layer::Board);
            }
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, house: &mut dyn House) {
        // (His second film's only looked at while he's to be seen in it: from when it's asked how he begins.)
        if self.asked.is_some() || self.meal.is_some() || self.outs.is_some() || self.bells() >= 2 {
            self.baby.films(p.ctx(), now, house);
        }
        self.backdrop(k, p, lay, hall, now);
        self.machine(k, p, lay, now);
        // (What's called out over the reels is to be read: they step back for it.)
        if self.asked.is_some() {
            p.rect_filled(lay.reels.expand(4.0 * lay.k), 0.0, ink(NIGHT, 0.50));
        }
        self.himself(k, p, lay, now);
        self.logo(k, p, lay, now);
        if self.outs.is_some() || self.meal.is_some_and(|m| m.hop.is_some_and(|h| h.0 == Spot::Beside)) {
            self.within(k, p, lay, now);
        }
        self.flies(k, p, lay, now);
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        let (night, more) = self.asked.unwrap_or((false, 0));
        let (z, t) = (s.max(0.55), now as f32);
        let (on, count, lines) = on_card(r, z);
        let own = &RULES.ways[way.min(2)];
        let (Some(fx), Some(coals), Some(chips)) = (k.art.here("fx", How::AsItIs), k.art.here("coals", How::AsItIs), k.art.here("chips", How::AsItIs)) else { return };
        // A bit of a fire, and him in it: as big as he'd be.
        let wide = r.width() * 0.80;
        let one = wide / 3.0;
        let floor = r.top() + r.height() * 0.575;
        pic(p, fx.id(), uv(bit::SOFT), pos2(r.center().x, floor - one * 0.8), vec2(r.width() * 1.05, r.height() * 0.62), 0.0, light(if night { MOON } else { FIRE }, (0.30 + 0.20 * hot) * a));
        let mut m = Mesh::with_texture(coals.id());
        for j in 0..3 {
            let at = pos2(r.center().x + (j as f32 - 1.0) * one, floor - one * 0.18);
            quad(&mut m, coal_uv(j), at, vec2(one * 1.02, one * 0.72), 0.0, ink(Color32::WHITE, a));
            quad(&mut m, coal_uv(3), at, vec2(one * 1.02, one * 0.72), 0.0, ink(Color32::WHITE, a * (0.14 + 0.36 * hot) * flickers(t, j as f32)));
        }
        p.add(Shape::mesh(m));
        if let Some(him) = k.art.here("sits", How::AsItIs) {
            let tall = r.height() * [0.215, 0.300, 0.385][way.min(2)] * (1.0 + 0.012 * (t * 2.1 + way as f32).sin());
            let foot = pos2(r.center().x, floor - one * 0.30);
            pic(p, fx.id(), uv(bit::SOFT), foot, vec2(tall * 1.0, tall * 0.18), 0.0, ink(Color32::BLACK, 0.70 * a));
            let own = canvas(foot, tall, 0.03 * hot * (t * 9.0).sin());
            pic(p, him.id(), WHOLE, own.center(), own.size(), 0.0, ink(Color32::WHITE, a));
        }
        // What he's got already.
        for n in 1..=own.counted {
            let at = pos2(r.center().x + (n as f32 - (own.counted as f32 + 1.0) / 2.0) * 50.0 * z, floor - one * 0.02);
            pic(p, fx.id(), uv(bit::SOFT), at + vec2(0.0, 4.0 * z), Vec2::splat(62.0 * z), 0.0, ink(Color32::BLACK, 0.7 * a));
            pic(p, chips.id(), chip_uv(n), at, Vec2::splat(46.0 * z), 0.0, ink(Color32::WHITE, a));
        }
        let name = ["HATCHLING", "TODDLER", "SCHOOLBOY"][way.min(2)];
        if let Some(g) = k.art.here("letters", How::AsItIs) {
            let own = Rect::from_center_size(on.center(), vec2(r.width() * 0.84, 54.0 * z));
            self.glows.draw(p, &g, name, own.center(), self.glows.fits(name, 40.0 * z, own.width() * 0.92), 0.0, ink(Color32::WHITE, a));
        }
        k.gives(p, &format!("{} spins", own.spins[usize::from(night)] + more), pos2(r.center().x, r.top() + r.height() * count), 47.0 * z, r.width() * 0.88, a);
        let feels = ["He begins with one", "He's counted to two", "He's counted to four"][way.min(2)];
        says_on(p, r, z, count, &lines, [if night { "Any chip will do: a spin more" } else { "Each number's a spin more" }, feels], ink(CREAM, a), house);
        // How wild it is: as many embers of three.
        for j in 0..3 {
            let at = pos2(r.center().x + (j as f32 - 1.0) * 42.0 * z, r.top() + r.height() * 0.930);
            pic(p, coals.id(), coal_uv(j), at, Vec2::splat(34.0 * z), 0.0, ink(if j <= way { Color32::WHITE } else { Color32::from_gray(64) }, a));
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            pic(p, t.id(), sixteenth(CINDER), r.center(), fits(vec2(512.0, 512.0), r.size()), 0.05 * (now * 1.3).sin(), ink(Color32::WHITE, a));
        }
    }

    fn sign(&self, _k: &Kit) -> usize {
        usize::from(self.asked.is_some_and(|q| q.0))
    }

    fn plaque(&self, k: &Kit, p: &Painter, r: Rect) -> bool {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return false };
        // A piece of slate with a copper rim.
        let round = |d: f32| CornerRadius::same((r.height() * 0.20 - d).clamp(1.0, 120.0) as u8);
        let rim = r.height() * 0.055;
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, r.height() * 0.12), r.size() * vec2(1.20, 1.60), 0.0, ink(Color32::BLACK, 0.62));
        p.rect_filled(r, round(0.0), mix(COPPER, SOOT, 0.55));
        p.rect_filled(r.shrink(rim * 0.24), round(rim * 0.24), COPPER);
        p.rect_filled(Rect::from_min_max(r.min + Vec2::splat(rim * 0.24), pos2(r.right() - rim * 0.24, r.top() + rim * 0.62)), round(rim * 0.24), mix(COPPER, Color32::WHITE, 0.42));
        p.rect_filled(r.shrink(rim), round(rim), Color32::from_rgb(30, 34, 42));
        p.add(RectShape::filled(r.shrink(rim * 1.25), round(rim * 1.25), Color32::from_rgb(38, 43, 52)));
        pic(&p.with_clip_rect(r.shrink(rim * 1.25).intersect(p.clip_rect())), fx.id(), uv(bit::SOFT), r.center(), vec2(r.width() * 0.95, r.height() * 1.2), 0.0, light(FIRE, 0.16));
        true
    }

    fn forgets(&mut self) {
        self.baby.forgets();
    }

    fn seated(&self) -> bool {
        self.meal.is_some()
    }

    fn music(&self) -> &'static str {
        match &self.meal {
            Some(m) if m.night => "night",
            Some(_) => "feast",
            None => "day",
        }
    }

    fn badge(&self, way: u8) -> usize {
        match way {
            0 => EMBER as usize,
            1 => BELL as usize,
            2 => WHITE,
            3 => FLAMES,
            _ => FLAMES + 2,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "One, two, three... what comes after three?",
            "Nine. I can get to nine.",
            "My mother does the books.",
            "Three bells means dinner.",
            "If I sit on them, they'll all be there tomorrow.",
            "The egg is a hat now.",
            "She's written it all down.",
            "Find me the next number, and stand back.",
        ]
    }

    // (The Salamander, who sees to the casino's books and to him.)
    fn tells_of(&self) -> &'static [(&'static str, &'static str)] {
        &[("My mother does the books.", "salamander"), ("She's written it all down.", "salamander")]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_poker::casino::show::ember::KINDS;

    const PAGES: [Vec2; 6] = [vec2(1288.0, 905.0), vec2(1100.0, 620.0), vec2(1900.0, 900.0), vec2(1200.0, 900.0), vec2(640.0, 480.0), vec2(420.0, 700.0)];

    fn lay(size: Vec2) -> Lay {
        Lay::of(Rect::from_min_size(pos2(30.0, 20.0), size), &PLACE)
    }

    /// (Dec 29) The house hasn't heard which way I've picked: it's asked again, and what lies there stays as it lies. (The whole board came down anew under the cards.)
    #[test]
    fn a_word_that_isnt_heard_leaves_the_board_alone() {
        use crate::Game;
        use pyr_poker::casino::show::{Bet, Open, machine, part_seed, round, to_hex};
        struct Nobody;
        impl House for Nobody {
            fn film(&mut self, _name: &'static str) -> Option<Box<dyn crate::Film>> {
                None
            }
            fn sound(&mut self, _s: Sound) {}
            fn music(&mut self, _name: Option<&'static str>) {}
            fn font(&self, size: f32, _bold: bool) -> egui::FontId {
                egui::FontId::proportional(size)
            }
        }
        // (Feeding time is the last there is to buy, and it asks before anything else; the spin before it that's bought hardly ever asks.)
        let (play, way) = machine(crate::EMBER).unwrap().plays.iter().enumerate().filter(|p| !p.1.spins).last().unwrap();
        let seed = [7; 32];
        let bet = Bet { machine: crate::EMBER, bet: 100, play: play as u8, kept: 0 };
        assert!(round(&bet, &seed, &[]).unwrap().asks > 0);
        let open = Open { bet, nonce: 0, commit: [0; 32], client_seed: [0; 32], seeds: vec![to_hex(&part_seed(&seed, 0))], said: Vec::new(), since: None };
        let (mut g, lay, mut now) = (crate::kit::Show::<Ember>::new(), lay(PAGES[0]), 0.0);
        g.sets(100, 0, 0, false);
        g.buys(way.price, &mut Nobody);
        open.told().unwrap().0.into_iter().for_each(|p| g.comes(p));
        while g.is() != crate::Is::Asks || g.kit.asked_for() < 2.0 {
            now += 1.0 / 60.0;
            g.steps(now, &lay, &mut Nobody);
            assert!(now < 400.0, "it never asks");
        }
        let lies = |g: &crate::kit::Show<Ember>| g.scene.cells.iter().map(|c| (c.sym, c.from, c.at)).collect::<Vec<_>>();
        let was = lies(&g);
        Game::picks(&mut g, 1, &mut Nobody);
        assert_eq!((g.said(), g.is()), (Some(1), crate::Is::Going));
        g.refused();
        assert_eq!((g.said(), g.is()), (None, crate::Is::Asks));
        assert_eq!(lies(&g), was);
    }

    /// Whoever hears what's played.
    #[derive(Default)]
    struct Ears(Vec<&'static str>);
    impl House for Ears {
        fn film(&mut self, _name: &'static str) -> Option<Box<dyn crate::Film>> {
            None
        }
        fn sound(&mut self, s: Sound) {
            self.0.push(s.name);
        }
        fn music(&mut self, _name: Option<&'static str>) {}
        fn font(&self, size: f32, _bold: bool) -> egui::FontId {
            egui::FontId::proportional(size)
        }
    }

    /// What's bought for the `i`-th time, and answered one way or the other: what it costs, and all that comes of it.
    fn dinner(i: u8) -> (u64, Vec<Beats>) {
        use pyr_poker::casino::show::{Bet, Open, machine, part_seed, round, to_hex};
        let bought: Vec<(usize, u64)> = machine(crate::EMBER).unwrap().plays.iter().enumerate().filter(|p| !p.1.spins).map(|(i, p)| (i, p.price)).collect();
        let (play, price) = bought[i as usize % bought.len()];
        let bet = Bet { machine: crate::EMBER, bet: 100, play: play as u8, kept: 0 };
        let (seed, mut said) = ([i ^ 0x21; 32], Vec::new());
        while round(&bet, &seed, &said).unwrap().asks > 0 {
            said.push(i % 2);
        }
        let seeds = (0..=said.len() as u32).map(|k| to_hex(&part_seed(&seed, k))).collect();
        (price, Open { bet, nonce: 0, commit: [0; 32], client_seed: [0; 32], seeds, said, since: None }.told().unwrap().0)
    }

    /// (Dec 29) He's had the ninth, and all of the hearth burns: up go his arms as it does. (He only heard of it as that began, with his mouth still full: he'd have been a second too late for it every time, so he let it be.)
    #[test]
    fn hes_glad_as_all_of_the_hearth_burns() {
        use crate::{Game, Is, actor::HITS};
        for (quick, every) in [(false, 0), (true, 0), (false, 40)] {
            let (mut fires, mut off, mut dice) = (0, Vec::new(), 0x2545_f491_4f6c_dd1du64);
            for i in 0..=255u8 {
                let (price, parts) = dinner(i);
                if !parts.iter().cloned().flat_map(<Ember as Scene>::beats).any(|b| matches!(b, Beat::Fills { .. })) {
                    continue;
                }
                let (mut g, mut ears, lay, mut now) = (crate::kit::Show::<Ember>::new(), Ears::default(), lay(PAGES[0]), i as f64 * 1_000.0);
                g.sets(100, 0, 0, quick);
                g.buys(price, &mut ears);
                parts.into_iter().for_each(|p| g.comes(p));
                HITS.take();
                let (mut burns, mut arms) = (Vec::new(), Vec::new());
                while g.is() != Is::Still {
                    dice ^= dice << 13;
                    dice ^= dice >> 7;
                    dice ^= dice << 17;
                    if every > 0 && dice % every == 0 {
                        g.hurries();
                    }
                    now += 1.0 / 60.0;
                    g.steps(now, &lay, &mut ears);
                    if ears.0.drain(..).any(|s| s == "fills") {
                        burns.push(now);
                    }
                    arms.extend(HITS.take().iter().filter(|h| h.0 == ASIDE && h.2 == "joys").map(|_| now));
                }
                fires += burns.len();
                off.extend(burns.iter().filter_map(|b| arms.iter().map(|a| a - b).find(|o| (-0.2..FILLS as f64 + 0.40).contains(o))));
            }
            let (least, most) = off.iter().fold((9.0f64, -9.0f64), |(a, b), o| (a.min(*o), b.max(*o)));
            let what = format!("quick {quick}, pressed on one frame in {every}: his arms are up {} of {fires} times, from {least:+.2} to {most:+.2} s after it's begun", off.len());
            println!("{what}");
            // (Where every spin's quick and the next number lies there already, he hasn't the time for both.)
            assert!(fires >= 8 && off.len() as f64 >= if quick { 0.6 } else { 0.95 } * fires as f64, "{what}");
        }
    }

    /// (Dec 29) The young one shuts his mouth as he comes down on it: whether every spin's quick or not, and wherever somebody presses on. (Who'd pressed while it all fell, and had done with that as it lay there,
    /// saw him bite a quarter of a second before he was there.)
    #[test]
    fn he_bites_what_he_lands_on() {
        use crate::{Game, Is, actor::{HITS, TOLD}};
        for (quick, every) in [(false, 0), (true, 0), (false, 25), (true, 25), (false, 70)] {
            // (How much later than he came down he shut it, each time; and how often he never did.)
            let (mut off, mut missing, mut dice) = (Vec::new(), 0, 0x2545_f491_4f6c_dd1du64);
            for i in 0..16u8 {
                let (price, parts) = dinner(i);
                let (mut g, mut ears, lay, from) = (crate::kit::Show::<Ember>::new(), Ears::default(), lay(PAGES[0]), i as f64 * 1_000.0);
                g.sets(100, 0, 0, quick);
                g.buys(price, &mut ears);
                parts.into_iter().for_each(|p| g.comes(p));
                let (mut now, mut downs, mut bites) = (from, Vec::new(), std::collections::HashMap::new());
                HITS.take();
                TOLD.take();
                while g.is() != Is::Still {
                    dice ^= dice << 13;
                    dice ^= dice >> 7;
                    dice ^= dice << 17;
                    if every > 0 && dice % every == 0 {
                        g.hurries();
                    }
                    now += 1.0 / 60.0;
                    g.steps(now, &lay, &mut ears);
                    assert!(now < from + 900.0, "it's never over");
                    if ears.0.drain(..).any(|s| s == "chomp") {
                        downs.push(now);
                    }
                    bites.extend(HITS.take().iter().filter(|h| h.0 >= BITE).map(|h| (h.0, now)));
                }
                for (nth, ahead, needs, at) in TOLD.take().into_iter().filter(|t| t.0 >= BITE && !bites.contains_key(&t.0)) {
                    println!("    quick {quick}, one in {every}, dinner {i}: bite {} is missing: told {ahead:.2} s before, needing {needs:.2}, {at}", nth - BITE + 1);
                }
                for (down, nth) in downs.iter().zip(BITE..) {
                    match bites.get(&nth) {
                        Some(bite) => off.push(bite - down),
                        None => missing += 1,
                    }
                }
            }
            let (least, most) = off.iter().fold((9.0f64, -9.0f64), |(a, b), o| (a.min(*o), b.max(*o)));
            let what = format!("quick {quick}, pressed on one frame in {every}: he bites {} times, from {least:+.2} to {most:+.2} s after he's come down on it, and {missing} times he doesn't", off.len());
            println!("{what}");
            assert!(off.len() > 30 && least > -0.10 && most < 0.20, "{what}");
            // (Who presses on all the time is quicker than he can be, now and then.)
            assert!(missing as f64 <= if every > 0 { 0.25 } else { 0.0 } * off.len() as f64, "{what}");
        }
    }

    /// What there is to be seen of a piece of one of its pictures: from where to where, in parts of it.
    fn seen(sheet: &image::RgbaImage, uv: Rect) -> Rect {
        let (w, h) = (sheet.width() as f32, sheet.height() as f32);
        let (x0, y0, x1, y1) = ((uv.left() * w).round() as u32, (uv.top() * h).round() as u32, (uv.right() * w).round() as u32, (uv.bottom() * h).round() as u32);
        let mut r = Rect::NOTHING;
        for (x, y) in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))) {
            if sheet.get_pixel(x, y).0[3] > 60 {
                r = r.union(Rect::from_min_max(pos2((x - x0) as f32, (y - y0) as f32), pos2((x - x0 + 1) as f32, (y - y0 + 1) as f32)));
            }
        }
        let size = vec2((x1 - x0) as f32, (y1 - y0) as f32);
        Rect::from_min_max((r.min.to_vec2() / size).to_pos2(), (r.max.to_vec2() / size).to_pos2())
    }

    fn sheet(name: &str) -> image::RgbaImage {
        image::load_from_memory(file(name).unwrap()).unwrap().into_rgba8()
    }

    /// Whatever falls lies whole in its place, in the very middle of it, and big enough to be told at a glance; and an ember fills all of it.
    #[test]
    fn it_lies_whole_in_its_place() {
        let (syms, chips, coals) = (sheet("symbols"), sheet("chips"), sheet("coals"));
        let mut all: Vec<(String, Rect, f32)> = (0..KINDS).chain([BELL as usize]).map(|i| (format!("symbol {i}"), seen(&syms, sixteenth(i)), OWN)).collect();
        all.extend((1..=NINE).map(|n| (format!("chip {n}"), seen(&chips, chip_uv(n)), ROUND * 1.045)));
        for size in PAGES {
            let lay = lay(size);
            let hole = Rect::from_center_size(lay.at(7), lay.cell);
            for (what, own, big) in &all {
                let r = Rect::from_center_size(hole.center(), Vec2::splat(lay.side() * big));
                let it = Rect::from_min_max(r.min + own.min.to_vec2() * r.size(), r.min + own.max.to_vec2() * r.size());
                assert!((it.center() - hole.center()).abs().max_elem() < lay.side() * 0.022, "{size:?}: {what} isn't in the middle of its place: {it:?} in {hole:?}");
                assert!(hole.contains_rect(it), "{size:?}: {what} is bigger than its place");
                assert!((it.width() / hole.width()).max(it.height() / hole.height()) > 0.74, "{size:?}: {what} is too small to be told at a glance");
            }
            for i in 0..4 {
                let own = seen(&coals, coal_uv(i));
                assert!(own.width() > 0.95 && own.height() > 0.95, "ember {i} doesn't fill its place: {own:?}");
            }
        }
    }

    /// Wherever he sits in the hearth, and however big he is, he's all in it, in the middle of the places he sits on, and on none but those (but for his egg, while he's as small as one of them).
    #[test]
    fn he_sits_whole_in_the_hearth() {
        let own = seen(&sheet("sits"), WHOLE);
        assert!((own.min - BODY.min).abs().max_elem() < 0.012 && (own.max - BODY.max).abs().max_elem() < 0.012, "he's {own:?} in his picture");
        for size in PAGES {
            let lay = lay(size);
            for big in 1..=5 {
                for at in (0..CELLS).filter(|at| at / ROWS + big <= REELS && at % ROWS + big <= ROWS) {
                    let seat = Seat { at, big };
                    let (foot, tall) = seat.sits(&lay);
                    let r = canvas(foot, tall, 0.0);
                    let it = Rect::from_min_max(r.min + BODY.min.to_vec2() * r.size(), r.min + BODY.max.to_vec2() * r.size());
                    let place = seat.place(&lay);
                    assert!(lay.reels.expand(0.5).contains_rect(it), "{size:?}: {seat:?}: he's out of the hearth: {it:?}");
                    assert!((it.center().x - place.center().x).abs() < lay.cell.x * 0.03, "{size:?}: {seat:?}: he isn't in the middle");
                    assert!(it.left() >= place.left() - 0.5 && it.right() <= place.right() + 0.5 && it.bottom() <= place.bottom() + 0.5, "{size:?}: {seat:?}: he sits on more than that");
                    assert!(it.top() >= place.top() - lay.cell.y * if big == 1 { 0.14 } else { 0.01 }, "{size:?}: {seat:?}: he's taller than that");
                }
            }
        }
    }

    /// Beside it he's never bigger than there's room for, and he's grown by the time he's counted to eight.
    #[test]
    fn he_grows_with_every_number() {
        let mut e = Ember::new();
        for size in PAGES {
            let lay = lay(size);
            let Some(whole) = lay.him else { continue };
            let mut last = 0.0;
            for n in 0..=8 {
                e.grown = n as f32 / 8.0;
                let r = e.stands(&lay).unwrap();
                assert!(whole.expand(0.5).contains_rect(r) && r.height() > last, "{size:?}: {n}: {r:?} in {whole:?}");
                last = r.height();
            }
            assert!((last - whole.height()).abs() < 0.5);
            let r = slate(whole);
            assert!(whole.contains_rect(r), "{size:?}: the slate's bigger than he is");
        }
    }

    /// The nine sockets are in the mantelpiece, none on another.
    #[test]
    fn the_mantelpiece_has_room_for_nine() {
        let lay = lay(PAGES[0]);
        let oak = Rect::from_min_max(on(&lay, PLACE.meter.left(), PLACE.meter.top()), on(&lay, PLACE.meter.right(), PLACE.meter.bottom()));
        for j in 0..NINE as usize {
            let r = Rect::from_center_size(socket(&lay, j), Vec2::splat(SOCKETS.2 * 2.0 * 1.10 * lay.k));
            assert!(oak.contains_rect(r), "socket {j} runs off the mantelpiece: {r:?} in {oak:?}");
            assert!(j == 0 || (socket(&lay, j).x - socket(&lay, j - 1).x) > r.width() * 1.2);
        }
    }

    /// All that's written can be, is on what it's written on, and can be read.
    #[test]
    fn its_words_can_be_written() {
        let mut e = Ember::new();
        let meal = |night, left, last, then| Meal { night, since: 0.0, left, last, times: 1, then, on: Seat { at: 0, big: 1 }, hop: None, grows: None, down: 0.0, fills: None, eaten: 0 };
        let mut stones = Vec::new();
        for counted in 0..NINE {
            e.counted = counted;
            for (thrown, m) in [(None, None), (Some(2), None), (Some(1), None), (Some(0), None), (None, Some(meal(false, 12, false, 1))), (None, Some(meal(true, 28, false, 1))), (None, Some(meal(false, 0, true, 1)))] {
                (e.thrown, e.meal) = (thrown, m);
                stones.push(e.chalked());
            }
        }
        for (left, right) in &stones {
            for (words, (_, room)) in [Some(left), right.as_ref()].into_iter().zip(CHALKED).filter_map(|(w, r)| w.map(|w| (w, r))) {
                assert!(e.chalk.has(words), "not all of {words:?} can be chalked");
                let high = e.chalk.fits(words, FRONT.1, room);
                assert!(high >= 42.0, "{words:?} is too small on the hearthstone: {high}");
            }
        }
        // (And they don't lie under the sum, however long that is: a million of anything.)
        for (night, left, last, then) in [(false, 12, false, 1), (true, 9, false, 2), (false, 0, true, 16), (false, 1, false, 128)] {
            for (i, (words, (y, high, room))) in e.slated(&meal(night, left, last, then)).iter().zip(CHALKS).enumerate() {
                assert!(e.chalk.has(words), "not all of {words:?} can be chalked");
                let own = if i == 1 { DRAWN * 1.12 } else { 0.0 };
                let high = e.chalk.fits(words, high, room * BLACK.width() - own);
                assert!(high >= 54.0, "{words:?} is too small on the slate: {high}");
                let half = high.max(if i == 1 { DRAWN } else { 0.0 }) / 2.0;
                assert!(y * BLACK.height() - half > 8.0 && y * BLACK.height() + half < BLACK.height() - 8.0, "{words:?} runs off the slate");
            }
        }
        for w in ["HATCHLING", "TODDLER", "SCHOOLBOY"] {
            assert!(e.glows.has(w), "not all of {w:?} glows");
        }
        let signs: serde_json::Value = serde_json::from_str(Ember::LOOK.signs).unwrap();
        assert_eq!(signs["rows"].as_array().unwrap().len(), SIGNS.len(), "a sign for each thing that's called out");
    }

    /// What lies there before the first spin, and when feeding time's over, looks like nothing's been won: no three alike are side by side in a row, and there's neither a chip nor a bell nor an ember.
    #[test]
    fn it_begins_with_nothing() {
        for row in 0..ROWS {
            let line: Vec<u8> = (0..REELS).map(|c| SHOW[c * ROWS + row]).collect();
            assert!(!line.windows(3).any(|w| w[0] == w[1] && w[1] == w[2]), "row {row}: {line:?}");
        }
        assert!(SHOW.iter().all(|s| (*s as usize) < KINDS));
    }

    /// The sum of a win stands beside him wherever the win has a place that isn't his, and all on one side of him. (At dinner he's in most of what pays, and "38" and "65" stood on his face.)
    #[test]
    fn a_sum_stands_beside_him() {
        for big in 1..=5 {
            for at in (0..CELLS).filter(|i| i / ROWS + big <= REELS && i % ROWS + big <= ROWS) {
                let his = sits(at, big);
                for (row, from) in (0..ROWS).flat_map(|r| (0..REELS - 2).map(move |c| (r, c))) {
                    for n in 3..=REELS - from {
                        let own = (from..from + n).fold(0, |m: Places, c| m | 1 << (c * ROWS + row));
                        let on = clear_of_him(own, his);
                        assert!(!on.is_empty() && on.iter().all(|i| own >> i & 1 != 0));
                        assert!(on.windows(2).all(|w| w[1] == w[0] + ROWS), "{on:?}: he's between them");
                        assert!(own & !his == 0 || on.iter().all(|i| his >> i & 1 == 0), "{on:?} is where he sits, {big} big from {at}");
                    }
                }
            }
        }
    }

    /// He gets from any place to any other without a jump, and from beside the fireplace into it.
    #[test]
    fn he_hops_without_a_jump() {
        let e = Ember::new();
        for size in PAGES {
            let lay = lay(size);
            for (from, to) in [(Spot::Beside, Seat { at: 12, big: 1 }), (Spot::In(Seat { at: 0, big: 1 }), Seat { at: 29, big: 1 }), (Spot::In(Seat { at: 0, big: 3 }), Seat { at: 17, big: 3 }), (Spot::In(Seat { at: 5, big: 5 }), Seat { at: 5, big: 5 })] {
                let long = if from == Spot::Beside { CLIMB } else { HOP };
                let mut m = Meal { night: false, since: 0.0, left: 3, last: false, times: 1, then: 1, on: to, hop: Some((from, 1.0, long)), grows: None, down: -10.0, fills: None, eaten: 0 };
                let start = e.spot(&lay, from);
                let first = m.is(&e, &lay, 1.0);
                assert!((first.0 - start.0).length() < 0.5 && (first.1 - start.1).abs() < 0.5, "{from:?}: {first:?} for {start:?}");
                let mut last = first.0;
                for j in 0..=(long * 60.0) as usize {
                    let is = m.is(&e, &lay, 1.0 + j as f64 / 60.0);
                    assert!((is.0 - last).length() < lay.reels.width() * 0.13, "{size:?}: {from:?} to {to:?} jumps by {}", (is.0 - last).length());
                    last = is.0;
                }
                m.hop = None;
                let end = m.is(&e, &lay, 1.0 + long as f64);
                assert!((end.0 - last).length() < lay.reels.width() * 0.13);
            }
        }
    }
}
