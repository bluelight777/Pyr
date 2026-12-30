//! Zeus on Tilt, as it's seen: the reels in the front of a temple, Zeus beside them, and the weather that goes with his temper.
//!
//! This half is what happens when: a round's beats one after another, each with its own time, and everything that moves for it. How it all looks is in `draw.rs`.

mod draw;

use std::collections::VecDeque;

use egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::zeus::{Beat, CELLS, COLS, Grid, ORB, Places, ROWS, RULES, THRONE};

use crate::actor::{Act, Actor, BRISK, Cast, Mood};
use crate::art::Art;
use crate::brush::out;
use crate::files::kept;
use crate::fx::{Bit, Fx, Layer, bit};
use crate::kit::{AHEAD, BLINK, Cue, HURRIES, MOMENT, QUICK, Told};
use crate::num::{Glyphs, Letters, commas};
use crate::{House, Is, Sound};

/// The game's files, by name (the pictures; its films and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "symbols" => kept("zeus/symbols.webp"),
        "numbers" => kept("zeus/numbers.webp"),
        "plate" => kept("zeus/plate.webp"),
        "letters" => kept("zeus/letters.webp"),
        "stone" => kept("zeus/stone.webp"),
        "titles" => kept("zeus/titles.webp"),
        "signs" => kept("zeus/signs.webp"),
        "frame" => kept("zeus/frame.webp"),
        "logo" => kept("zeus/logo.webp"),
        "goats" => kept("zeus/goats.webp"),
        "clouds" => kept("zeus/clouds.webp"),
        "back" => kept("zeus/back.webp"),
        "storm" => kept("zeus/storm.webp"),
        "zeus" => kept("zeus/zeus.webp"),
        _ => return None,
    })
}

/// Its films.
pub fn film(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "him" => kept("zeus/him.mp4"),
        _ => return None,
    })
}

/// Its sounds and its music: by name, and by how much higher each is than the first of that name (hundredths of a halftone).
#[rustfmt::skip]
pub const SOUNDS: &[(&str, i32, &str)] = &[
    ("big1", 0, "zeus/sound/big1.opus"),
    ("big2", 0, "zeus/sound/big2.opus"),
    ("big3", 0, "zeus/sound/big3.opus"),
    ("big4", 0, "zeus/sound/big4.opus"),
    ("big5", 0, "zeus/sound/big5.opus"),
    ("burst", 0, "zeus/sound/burst.opus"),
    ("gather", 0, "zeus/sound/gather.0.opus"),
    ("gather", 1200, "zeus/sound/gather.1200.opus"),
    ("gather", 1400, "zeus/sound/gather.1400.opus"),
    ("gather", 1600, "zeus/sound/gather.1600.opus"),
    ("gather", 1900, "zeus/sound/gather.1900.opus"),
    ("gather", 200, "zeus/sound/gather.200.opus"),
    ("gather", 2100, "zeus/sound/gather.2100.opus"),
    ("gather", 400, "zeus/sound/gather.400.opus"),
    ("gather", 700, "zeus/sound/gather.700.opus"),
    ("gather", 900, "zeus/sound/gather.900.opus"),
    ("goat", 0, "zeus/sound/goat.opus"),
    ("land", 0, "zeus/sound/land.opus"),
    ("last", 0, "zeus/sound/last.opus"),
    ("more", 0, "zeus/sound/more.opus"),
    ("music-calm", 0, "zeus/sound/music-calm.opus"),
    ("music-storm", 0, "zeus/sound/music-storm.opus"),
    ("orb0", 0, "zeus/sound/orb0.opus"),
    ("orb1", 0, "zeus/sound/orb1.opus"),
    ("orb2", 0, "zeus/sound/orb2.opus"),
    ("orb3", 0, "zeus/sound/orb3.opus"),
    ("pick", 0, "zeus/sound/pick.opus"),
    ("roar", 0, "zeus/sound/roar.opus"),
    ("seat", 0, "zeus/sound/seat.opus"),
    ("slam", 0, "zeus/sound/slam.opus"),
    ("spin", 0, "zeus/sound/spin.opus"),
    ("storm", 0, "zeus/sound/storm.opus"),
    ("tease", 0, "zeus/sound/tease.opus"),
    ("throne", 0, "zeus/sound/throne.0.opus"),
    ("throne", 1200, "zeus/sound/throne.1200.opus"),
    ("throne", 200, "zeus/sound/throne.200.opus"),
    ("throne", 400, "zeus/sound/throne.400.opus"),
    ("throne", 700, "zeus/sound/throne.700.opus"),
    ("throne", 900, "zeus/sound/throne.900.opus"),
    ("thunder", 0, "zeus/sound/thunder.opus"),
    ("tick", 0, "zeus/sound/tick.opus"),
    ("win", 0, "zeus/sound/win.0.opus"),
    ("win", 1200, "zeus/sound/win.1200.opus"),
    ("win", 1400, "zeus/sound/win.1400.opus"),
    ("win", 1600, "zeus/sound/win.1600.opus"),
    ("win", 1900, "zeus/sound/win.1900.opus"),
    ("win", 200, "zeus/sound/win.200.opus"),
    ("win", 2100, "zeus/sound/win.2100.opus"),
    ("win", 400, "zeus/sound/win.400.opus"),
    ("win", 700, "zeus/sound/win.700.opus"),
    ("win", 900, "zeus/sound/win.900.opus"),
    ("zap", 0, "zeus/sound/zap.opus"),
];

/// The frame's picture: how big it is, and the window in it.
const FRAME: Vec2 = Vec2 { x: 2600.0, y: 1929.0 };
const WINDOW: Rect = Rect { min: Pos2 { x: 296.0, y: 292.0 }, max: Pos2 { x: 2304.0, y: 1690.0 } };
/// His pictures, in the films: how big the whole of one is.
const HIM: Vec2 = Vec2 { x: 1080.0, y: 1440.0 };
/// How much of that he takes up standing still: from here down.
const HIM_TOP: f32 = 420.0;
/// How much of its width there has to be beside the temple for his face to be whole.
const FACE: f32 = 0.50;

/// The two lights of each symbol: what it breaks into.
const GLOWS: [[Color32; 2]; 9] = [
    [Color32::from_rgb(236, 178, 52), Color32::from_rgb(255, 214, 110)],
    [Color32::from_rgb(196, 206, 220), Color32::from_rgb(120, 200, 255)],
    [Color32::from_rgb(182, 116, 62), Color32::from_rgb(70, 220, 200)],
    [Color32::from_rgb(226, 138, 128), Color32::from_rgb(255, 110, 170)],
    [Color32::from_rgb(244, 196, 44), Color32::from_rgb(255, 226, 110)],
    [Color32::from_rgb(206, 92, 48), Color32::from_rgb(255, 130, 90)],
    [Color32::from_rgb(120, 62, 158), Color32::from_rgb(196, 120, 255)],
    [Color32::from_rgb(60, 132, 52), Color32::from_rgb(90, 240, 130)],
    [Color32::from_rgb(36, 74, 196), Color32::from_rgb(90, 170, 255)],
];
const SKY: Color32 = Color32::from_rgb(120, 190, 255);
const GOLD: Color32 = Color32::from_rgb(255, 206, 96);
const ROYAL: Color32 = Color32::from_rgb(178, 108, 255);

/// What a multiplier's worth decides which ball it's in.
fn ball(worth: u32) -> usize {
    match worth {
        0..=5 => 0,
        6..=20 => 1,
        21..=100 => 2,
        _ => 3,
    }
}
const BALLS: [Color32; 4] = [Color32::from_rgb(100, 180, 255), Color32::from_rgb(180, 110, 255), Color32::from_rgb(255, 80, 120), Color32::from_rgb(255, 210, 110)];

/// How fast things fall: rows a second, a second.
const PULL: f32 = 62.0;

/// How long each part of a beat takes, in seconds.
mod takes {
    pub const LEAVE: f32 = 0.26;
    /// A win is lit, and then it bursts.
    pub const LIT: f32 = 0.46;
    pub const BURST: f32 = 0.60;
    /// A column that could bring the last throne, over what the one before it took.
    pub const TEASE: f32 = 0.95;
    /// One multiplier after another goes to the sum.
    pub const ORB: f32 = 0.24;
    /// The bolts, one after another.
    pub const BOLT: f32 = 0.17;
}

#[derive(Clone, Copy, Debug)]
struct Cell {
    sym: u8,
    worth: u32,
    /// It falls from so many rows over its place, from then on (the game's clock); and whether it's been heard to land.
    from: f32,
    at: f64,
    landed: bool,
    /// It's winning, since then; it was struck, then; it's falling out, since then; it isn't there.
    lit: Option<f64>,
    struck: Option<f64>,
    out: Option<f64>,
    /// A ball's worth has gone to the sum (or on the pile), since then: it stays where it is, with its storm out.
    spent: Option<f64>,
    gone: bool,
}

const NOTHING: Cell = Cell { sym: 0, worth: 0, from: 0.0, at: 0.0, landed: true, lit: None, struck: None, out: None, spent: None, gone: true };

impl Cell {
    fn lands(&self) -> f64 {
        self.at + (2.0 * self.from / PULL).sqrt() as f64
    }

    /// How far off its place it is, in rows, and how it's stretched by falling and squashed by landing.
    fn off(&self, clock: f64) -> (f32, Vec2) {
        if let Some(o) = self.out {
            let t = (clock - o).max(0.0) as f32;
            return (0.5 * PULL * t * t, vec2(1.0, 1.0));
        }
        let t = (clock - self.at) as f32;
        let whole = (2.0 * self.from / PULL).sqrt();
        if t <= 0.0 {
            return (-self.from, Vec2::splat(1.0));
        }
        if t < whole {
            let v = PULL * t;
            return (-(self.from - 0.5 * PULL * t * t), vec2(1.0 - 0.0025 * v, 1.0 + 0.0035 * v));
        }
        let u = t - whole;
        let hard = (self.from / 5.0).clamp(0.25, 1.0);
        let k = (-10.0 * u).exp() * hard;
        let s = 0.13 * k * (17.0 * u).cos();
        (-0.10 * k * (15.0 * u).sin().abs(), vec2(1.0 + s, 1.0 - s))
    }
}

/// One beat being shown.
struct Doing {
    beat: Beat,
    since: f64,
    long: f32,
    /// How far through what happens in it we are.
    step: u32,
}

/// Which of his moods he's in, by how angry he is.
fn mood_of(level: u8) -> usize {
    match level {
        0..=1 => 0,
        2..=3 => 1,
        _ => 2,
    }
}
const FURIOUS: usize = 2;

/// All he does: he stands there, calm, annoyed and furious; he throws; and he goes over from the one into the other.
static CAST: Cast = Cast {
    film: "him",
    pieces: include_str!("../assets/zeus/him.json"),
    moods: &[
        Mood { stands: "stands1", into: &[None, Some("1to2"), None], sways: 0.0 },
        Mood { stands: "stands2", into: &[Some("2to1"), None, Some("2to3")], sways: 0.0 },
        Mood { stands: "stands3", into: &[Some("3to1"), None, None], sways: 0.0 },
    ],
    acts: &[Act(&["throws1", "throws2", "throws3"])],
    joy: None,
};
const THROWS: usize = 0;

/// Where his hand is as he lets go, in each mood (a fraction of the picture); and for about how long it's up there.
const UP: f64 = 1.0;
const HANDS: [Vec2; 3] = [Vec2 { x: 0.35, y: 0.32 }, Vec2 { x: 0.12, y: 0.59 }, Vec2 { x: 0.15, y: 0.53 }];

/// How the bonus stands.
#[derive(Clone, Copy, Debug, Default)]
struct Seat {
    n: u32,
    of: u32,
    pile: u32,
    /// When the pile last grew.
    grew: f64,
}

/// A win that's celebrated.
struct Party {
    /// Hundredths of the bet it goes up to.
    to: u64,
    since: f64,
    long: f32,
    /// It was cut short, or it's all counted: since then.
    done: Option<f64>,
    level: usize,
}

/// Something that flies from one place to another: a multiplier to the sum, a throne's light to the tablet.
struct Flight {
    from: Pos2,
    to: Pos2,
    since: f64,
    long: f32,
    what: Flies,
}

#[derive(Clone, Copy)]
enum Flies {
    Orb(u32),
    Light(Color32),
}

/// Words that come up over the reels, and go.
struct Says {
    text: String,
    at: Pos2,
    since: f64,
    big: f32,
    c: Color32,
}

/// Where everything is.
#[derive(Clone, Copy, Debug)]
struct Lay {
    area: Rect,
    frame: Rect,
    reels: Rect,
    cell: Vec2,
    /// Where his pictures go, if there's room for him.
    him: Option<Rect>,
    /// How big a dot of the frame's picture is.
    k: f32,
}

impl Lay {
    fn of(area: Rect) -> Lay {
        let (w, h) = (area.width(), area.height());
        // As tall as there's room for, and no wider. What's left at the side is his; where there's more than he needs, the lot goes to the middle.
        let most = (h * 0.99 / FRAME.y).min(w / FRAME.x);
        // (He's cut by the bottom of the page; his film has more over his head than he needs.)
        let tall = h * 0.80 * HIM.y / (HIM.y - HIM_TOP);
        let wide = tall * HIM.x / HIM.y;
        // (He's who it's all about: the temple gives way a little, if that's what it takes for all of his face to be there.)
        let whole = (w - wide * FACE) / FRAME.x;
        let k = if whole >= most * 0.86 { most.min(whole) } else { most };
        let frame = FRAME * k;
        let room = w - frame.x;
        let him = room > wide * 0.24;
        let whole = if him { frame.x + (wide * 0.78).min(room) } else { frame.x };
        let left = area.left() + ((w - whole) / 2.0).max(0.0);
        let frame = Rect::from_min_size(pos2(left, area.bottom() - frame.y), frame);
        let reels = Rect::from_min_max(frame.min + WINDOW.min.to_vec2() * k, frame.min + WINDOW.max.to_vec2() * k);
        // (His elbow over the column's edge, and no further.)
        let him = him.then(|| Rect::from_min_size(pos2(reels.right() + 60.0 * k - wide * 0.165, area.bottom() - tall), vec2(wide, tall)));
        Lay { area, frame, reels, cell: vec2(reels.width() / COLS as f32, reels.height() / ROWS as f32), him, k }
    }

    fn at(&self, i: usize) -> Pos2 {
        self.reels.min + vec2((i / ROWS) as f32 + 0.5, (i % ROWS) as f32 + 0.5) * self.cell
    }

    fn side(&self) -> f32 {
        self.cell.y.min(self.cell.x)
    }

    /// Where what's been won is said: on the temple's steps.
    fn sum(&self) -> Pos2 {
        pos2(self.reels.center().x, self.frame.bottom() - 122.0 * self.k)
    }

    /// The tablet on the left column.
    fn tablet(&self) -> Rect {
        let w = 300.0 * self.k;
        Rect::from_center_size(pos2(self.frame.left() + 172.0 * self.k, self.reels.center().y + 40.0 * self.k), vec2(w, w * 1.40))
    }
}

pub struct Zeus {
    art: Art,
    fx: Fx,
    glyphs: Glyphs,
    /// The letters on his plate, and those cut into the tablet.
    letters: Letters,
    stone: Letters,
    titles: Vec<Rect>,
    pub(crate) actor: Actor,
    cells: [Cell; CELLS],
    beats: VecDeque<Beat>,
    /// What he's been told of already; and what's his in the beat that's on, and when that is by the clock.
    cues: Told,
    cue: Option<(Cue, f64)>,
    /// When he threw the first of the bolts that are coming, and when the last of them came.
    threw: (f64, f64),
    doing: Option<Doing>,
    /// Asked for a round, and it hasn't come.
    asked: bool,
    /// The game's own clock (it goes faster when that's wanted), and the time it was last looked at.
    clock: f64,
    last: Option<f64>,
    /// Every spin's quick.
    pub quick: bool,
    hurry: bool,
    /// What he's heard of that, and of whether every spin's quick.
    heard: (bool, bool),
    /// Chips a spin.
    pub bet: u64,
    /// What the round on the stage is played for: its sums stay what they are, whatever I set for the next one while they stand there.
    at: u64,
    level: u8,
    storm: f32,
    storm_to: f32,
    /// How far the wind has carried the clouds: seconds, and more of them in a second the wilder it blows.
    blows: f64,
    /// Bursts in a row, for the sounds that climb.
    chain: i32,
    /// What this spin's won by itself, and its multipliers so far; and what the whole round's paid (hundredths of the bet).
    won: u64,
    mult: u32,
    pub paid: u64,
    /// The sum as it's shown: from what, to what, since when, for how long.
    count: (u64, u64, f64, f32),
    seat: Option<Seat>,
    /// The three ways to sit are up, since then; and the one that was picked, then.
    choice: Option<f64>,
    picked: Option<(usize, f64)>,
    /// What's on the pile as it begins, for each of them.
    piles: [u32; 3],
    /// What was picked, till the page has heard of it.
    told: Option<u8>,
    /// Thrones he remembers, and when the last came.
    pub grudge: u32,
    grudge_at: f64,
    party: Option<Party>,
    /// What was paid for his seat this time, in hundredths of the bet (0: it came by itself, or it's a spin).
    cost: u64,
    /// How the goat sat, the last time it did.
    sat: usize,
    /// Whether what this round comes to has been celebrated.
    partied: bool,
    flights: Vec<Flight>,
    says: Vec<Says>,
    /// What's just burst: its light, a moment longer than it (where, which, since when).
    ghosts: Vec<(Pos2, usize, f64)>,
    dusk: crate::kit::Dusk,
    lay: Option<Lay>,
    dark: f32,
}

impl Default for Zeus {
    fn default() -> Self {
        Self::new()
    }
}

fn places(at: Places) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |i| at & (1 << i) != 0)
}

/// Column after column, whether it comes later than the one before it: one more throne in it would do it, of so many it takes.
fn teases(grid: &Grid, needs: u32) -> impl Iterator<Item = bool> {
    let mut seen = 0;
    (0..COLS).map(move |c| {
        let teased = seen + 1 == needs;
        seen += (0..ROWS).filter(|r| grid[c * ROWS + r] == THRONE).count() as u32;
        teased
    })
}

/// How long it takes for the holes these leave to be filled: as [`Zeus::falls`] has it.
fn settles(gone: Places) -> f32 {
    let mut long = 0.0f32;
    for c in 0..COLS {
        let low = (0..ROWS).filter(|r| gone & (1 << (c * ROWS + r)) != 0).count();
        for r in 0..low {
            let up = (low - 1 - r) as f32;
            long = long.max(0.05 + c as f32 * 0.018 + up * 0.012 + (2.0 * (low as f32 + 0.35 + up * 0.22) / PULL).sqrt());
        }
    }
    long + 0.07
}

/// Which celebration a win of so many times the bet has (hundredths): 0 for none.
pub fn party_level(x100: u64) -> usize {
    match x100 {
        0..=1_499 => 0,
        1_500..=3_999 => 1,
        4_000..=9_999 => 2,
        10_000..=49_999 => 3,
        50_000..=999_999 => 4,
        _ => 5,
    }
}

/// How long it's counted, by its level.
const COUNTS: [f32; 6] = [1.1, 3.6, 5.2, 7.0, 9.5, 13.0];

impl Zeus {
    pub fn new() -> Zeus {
        let titles: serde_json::Value = serde_json::from_str(include_str!("../assets/zeus/titles.json")).expect("the titles' list");
        let f = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0) as f32;
        let (w, h) = (f(&titles["size"][0]), f(&titles["size"][1]));
        let titles = titles["rows"].as_array().expect("the titles").iter().map(|r| Rect::from_min_size(pos2(f(&r[0]) / w, f(&r[1]) / h), vec2(f(&r[2]) / w, f(&r[3]) / h))).collect();
        let mut z = Zeus {
            art: Art::new(file),
            fx: Fx::default(),
            glyphs: Glyphs::read(include_str!("../assets/zeus/numbers.json")),
            letters: Letters::read(include_str!("../assets/zeus/letters.json")),
            stone: Letters::read(include_str!("../assets/zeus/stone.json")),
            titles,
            actor: Actor::new(&CAST),
            cells: [NOTHING; CELLS],
            beats: VecDeque::new(),
            cues: Told::default(),
            cue: None,
            threw: (-9.0, -9.0),
            doing: None,
            asked: false,
            clock: 0.0,
            last: None,
            quick: false,
            hurry: false,
            heard: (false, false),
            bet: 100,
            at: 100,
            level: 0,
            storm: 0.0,
            storm_to: 0.0,
            blows: 0.0,
            chain: 0,
            won: 0,
            mult: 0,
            paid: 0,
            count: (0, 0, 0.0, 0.1),
            seat: None,
            choice: None,
            picked: None,
            piles: [0; 3],
            told: None,
            grudge: 0,
            grudge_at: -10.0,
            party: None,
            cost: 0,
            sat: 0,
            partied: true,
            flights: Vec::new(),
            says: Vec::new(),
            ghosts: Vec::new(),
            dusk: Default::default(),
            lay: None,
            dark: 0.0,
        };
        // (Something to look at before the first spin.)
        let show: Grid = [6, 5, 8, 7, 4, 4, 6, 0, 6, 8, 8, 9, 6, 4, 5, 6, 8, 5, 8, 6, 2, 6, 7, 5, 1, 7, 4, 6, 3, 8];
        for (c, s) in z.cells.iter_mut().zip(show) {
            *c = Cell { sym: s, gone: false, ..NOTHING };
        }
        z
    }

    pub fn is(&self) -> Is {
        if self.choice.is_some() && self.picked.is_none() {
            Is::Asks
        } else if self.asked || self.doing.is_some() || !self.beats.is_empty() || self.party.is_some() || !self.partied {
            Is::Going
        } else {
            Is::Still
        }
    }

    /// The bonus is on.
    pub fn seated(&self) -> bool {
        self.seat.is_some()
    }

    /// A spin's been asked for: what's on the reels falls out at once.
    pub fn spins(&mut self, house: &mut dyn House) {
        self.begin_round(house);
        self.leave();
        self.calms(0);
        house.sound(Sound { name: "spin", loud: 0.7, pan: 0.0, cents: 0 });
    }

    /// The bonus has been bought: there's no spin before it.
    pub fn buys(&mut self, cost: u64, house: &mut dyn House) {
        self.begin_round(house);
        self.cost = cost;
    }

    fn begin_round(&mut self, house: &mut dyn House) {
        if self.seat.take().is_some() {
            house.music(Some("calm"));
        }
        (self.asked, self.at) = (true, self.bet);
        self.fresh();
        (self.paid, self.cost, self.count, self.party, self.partied) = (0, 0, (0, 0, self.clock, 0.01), None, true);
        (self.choice, self.picked, self.told) = (None, None, None);
    }

    /// The house said no: things are as they were.
    pub fn refused(&mut self) {
        self.asked = false;
        for c in &mut self.cells {
            if c.out.take().is_some() {
                (c.from, c.at, c.landed) = (6.0, self.clock, false);
            }
        }
    }

    /// What came of it, or of what was picked.
    pub fn comes(&mut self, beats: impl IntoIterator<Item = Beat>) {
        // (Out of nowhere, as the lab has them.)
        if Zeus::is(self) == Is::Still {
            self.at = self.bet;
        }
        self.asked = false;
        self.partied = false;
        self.beats.extend(beats);
    }

    /// How the goat's to sit.
    pub fn sits(&mut self, way: usize, house: &mut dyn House) {
        if self.is() == Is::Asks {
            self.picked = Some((way, self.clock));
            self.told = Some(way as u8);
            self.asked = true;
            house.sound(Sound { name: "pick", loud: 1.0, pan: 0.0, cents: way as i32 * 200 });
        }
    }

    /// It's all to go faster till this beat's over; a celebration's count is over, and then the celebration.
    pub fn hurries(&mut self) {
        match &mut self.party {
            Some(p) if p.done.is_none() => p.done = Some(self.clock),
            Some(_) => self.party = None,
            None => self.hurry = true,
        }
    }

    fn fresh(&mut self) {
        (self.won, self.mult, self.chain) = (0, 0, 0);
        self.says.clear();
        self.flights.clear();
    }

    fn leave(&mut self) {
        let t = self.clock;
        for (i, c) in self.cells.iter_mut().enumerate() {
            if !c.gone && c.out.is_none() {
                c.out = Some(t + (i / ROWS) as f64 * 0.026 + (ROWS - 1 - i % ROWS) as f64 * 0.012);
                c.lit = None;
            }
        }
    }

    fn calms(&mut self, level: u8) {
        self.level = level;
        self.storm_to = [0.0, 0.10, 0.28, 0.52, 0.80, 1.0][level.min(5) as usize];
        if self.seat.is_some() {
            self.storm_to = 0.62 + 0.38 * self.storm_to;
        }
    }

    /// How many thrones have it: in his seat it takes one less.
    fn needs(&self) -> u32 {
        if self.seat.is_some() { 3 } else { 4 }
    }

    /// Puts a whole new grid over its places, column after column. How long till it all lies there.
    fn drops(&mut self, grid: &Grid, since: f64) -> f32 {
        let mut late = 0.0f64;
        for (c, teased) in teases(grid, self.needs()).enumerate() {
            // (What's left to come takes its time. The grid's the grid, whatever it takes.)
            if teased {
                late += takes::TEASE as f64;
            }
            for r in 0..ROWS {
                let i = c * ROWS + r;
                let up = (ROWS - 1 - r) as f32;
                self.cells[i] = Cell { sym: grid[i], from: 5.3 + up * 0.32, at: since + late + c as f64 * 0.062 + up as f64 * 0.010, landed: false, gone: false, ..NOTHING };
            }
        }
        (self.cells.iter().map(|c| c.lands()).fold(0.0, f64::max) - since) as f32 + 0.09
    }

    /// What's left falls into the holes, and more comes in over it.
    fn falls(&mut self, grid: &Grid, since: f64) -> f32 {
        let was = self.cells;
        for c in 0..COLS {
            let mut low = ROWS;
            for r in (0..ROWS).rev() {
                let i = c * ROWS + r;
                if !was[i].gone {
                    low -= 1;
                    let to = c * ROWS + low;
                    self.cells[to] = Cell { sym: grid[to], from: (low - r) as f32, at: since + (ROWS - 1 - low) as f64 * 0.014, landed: low == r, lit: None, out: None, ..was[i] };
                }
            }
            for r in 0..low {
                let i = c * ROWS + r;
                let up = (low - 1 - r) as f32;
                self.cells[i] = Cell { sym: grid[i], from: low as f32 + 0.35 + up * 0.22, at: since + 0.05 + c as f64 * 0.018 + up as f64 * 0.012, landed: false, gone: false, ..NOTHING };
            }
        }
        (self.cells.iter().map(|c| c.lands()).fold(0.0, f64::max) - since).max(0.0) as f32 + 0.07
    }

    fn pace(&self) -> f32 {
        if self.hurry { HURRIES } else { self.strides() }
    }

    /// The pace where nobody's pressing it on.
    fn strides(&self) -> f32 {
        if self.quick { QUICK } else { 1.0 }
    }

    fn say(&mut self, text: &str, at: Pos2, big: f32, c: Color32) {
        self.says.push(Says { text: text.into(), at, since: self.clock, big, c });
    }

    /// So many hundredths of the bet, in chips: of what the round on the stage is played for.
    pub fn chips(&self, x100: u64) -> u64 {
        pyr_poker::casino::show::chips(self.at, x100)
    }

    fn orbs(&self) -> usize {
        self.cells.iter().filter(|c| c.sym == ORB && !c.gone && c.spent.is_none()).count()
    }

    /// How long after its beginning he throws in that beat, if he does. (It waits for his hand.)
    fn throws(beat: &Beat) -> Option<f32> {
        match beat {
            Beat::Fit { .. } => Some(0.75),
            Beat::Storm { .. } => Some(0.95),
            // (Just as it all lies there: a moment sooner, and he'd thrown at nothing.)
            Beat::Bolts { .. } => Some(0.02),
            _ => None,
        }
    }

    /// About how long that beat takes, for that (`before`: the one it comes after): rather less than more.
    fn lasts(&self, beat: &Beat, before: &Beat) -> f32 {
        match beat {
            Beat::Drop { grid } => 0.9 + teases(grid, self.needs()).filter(|t| *t).count() as f32 * takes::TEASE,
            Beat::Fit { at, .. } => 1.1 + at.count_ones() as f32 * 0.055,
            Beat::Burst { .. } => takes::BURST,
            Beat::Fall { .. } => if let Beat::Burst { at, .. } = before { settles(*at) } else { 0.45 },
            Beat::Bolts { hits } => hits.len() as f32 * takes::BOLT + 0.42,
            Beat::Storm { .. } => 1.8,
            Beat::Over { won: 0, .. } => 0.10,
            Beat::Over { mult, .. } => if *mult <= 1 { 0.32 } else { 1.15 },
            Beat::Thrones { at, pays } => if *pays > 0 { 0.6 + at.count_ones() as f32 * 0.24 } else { 0.26 },
            Beat::Grudge { .. } => 0.02,
            Beat::Seat { .. } => f32::INFINITY,
            Beat::Sits { .. } => 1.6,
            Beat::Spin { n, of } => if n == of { 1.0 } else { 0.16 },
            Beat::Pile { .. } => 0.5 + takes::ORB,
            Beat::More { .. } => 1.1,
            Beat::Most => 0.4,
        }
    }

    /// He's told of the next thing he throws, if it's near: it's so `long` till this beat's over. (He needs a second or two to wind up.)
    fn calls(&mut self, beat: &Beat, long: f32, now: f64) {
        // (By the clock; and in seconds. It's only pressed on till this beat's over.)
        let (mut before, mut t, mut secs, strides) = (beat, long, long / self.pace(), self.strides());
        for (i, beat) in self.beats.iter().enumerate() {
            let nth = self.cues.nth + 1 + i as u64;
            if t > AHEAD && !self.cues.knows(nth) {
                return;
            }
            if let Some(cue) = Self::cue_of(beat) {
                return self.cues.of(nth, cue, now + (secs + cue.after / strides) as f64, now, &mut self.actor);
            }
            let lasts = self.lasts(beat, before);
            (t, secs) = (t + lasts, secs + lasts / strides);
            before = beat;
        }
    }

    /// He's told once more of what's to come, in the middle of a beat, as it is by now.
    fn again(&mut self, now: f64) {
        let Some(d) = self.doing.take() else { return };
        let (clock, nth) = (self.clock, self.cues.nth);
        if let Some((cue, at)) = self.cue.filter(|c| clock < c.1 && !self.cues.knows(nth + 1)) {
            self.cues.of(nth, cue, now + (at - clock) / self.pace() as f64, now, &mut self.actor);
        }
        let long = if d.long.is_finite() { d.long } else { self.lasts(&d.beat, &d.beat) };
        self.calls(&d.beat, (d.since + long as f64 - clock).max(0.0) as f32, now);
        self.doing = Some(d);
    }

    /// For how long what he throws in that beat is waited for: his fits for a moment; and the bolts for a blink. (One after another they'd have the reels stand still for him again and again: he throws those he
    /// can be in time for, and the others come from the sky by themselves.)
    fn holds(beat: &Beat) -> f32 {
        if matches!(beat, Beat::Bolts { .. }) { BLINK } else { MOMENT }
    }

    /// What's his in that beat.
    fn cue_of(beat: &Beat) -> Option<Cue> {
        Self::throws(beat).map(|after| Cue { act: THROWS, after, waited: Self::holds(beat) })
    }

    /// What he's in the mood for, as angry as that. (He can feel it coming, if he's about to lose it.)
    fn mood(&self, level: u8) -> usize {
        if self.beats.iter().take(6).any(|b| matches!(b, Beat::Storm { .. })) { FURIOUS } else { mood_of(level) }
    }

    /// What's shown still waits for his hand.
    fn waits(&mut self, now: f64) -> bool {
        self.actor.waited(self.cues.nth, 0.0, self.hurry, false, now)
    }

    /// The next beat begins.
    fn begins(&mut self, beat: Beat, now: f64, lay: &Lay, house: &mut dyn House) {
        let since = self.clock;
        let cue = Self::cue_of(&beat);
        self.cue = cue.map(|c| (c, since + c.after as f64));
        self.cues.on();
        #[cfg(test)]
        self.actor.asked(cue, self.cues.nth, &beat);
        if let Some(cue) = cue {
            self.cues.of(self.cues.nth, cue, now + (cue.after / self.pace()) as f64, now, &mut self.actor);
        }
        let mut step = 0;
        let long = match &beat {
            Beat::Drop { grid } => {
                self.fresh();
                // (What was there has to be out of the way.)
                let left = self.cells.iter().filter_map(|c| c.out).fold(0.0f64, f64::max);
                let from = if left > 0.0 { (left + takes::LEAVE as f64 - 0.12).max(since) } else { since };
                self.drops(grid, from) + (from - since) as f32
            }
            Beat::Fit { .. } | Beat::Bolts { .. } => f32::INFINITY,
            Beat::Burst { at, .. } => {
                for i in places(*at) {
                    self.cells[i].lit = Some(since);
                }
                self.chain += 1;
                house.sound(Sound { name: "win", loud: 0.85, pan: 0.0, cents: CLIMB[(self.chain as usize - 1).min(CLIMB.len() - 1)] });
                takes::BURST
            }
            Beat::Storm { .. } => {
                self.actor.feels(FURIOUS);
                house.sound(Sound { name: "roar", loud: 1.0, pan: 0.4, cents: 0 });
                f32::INFINITY
            }
            Beat::Fall { grid } => self.falls(grid, since),
            Beat::Over { won, mult, .. } => {
                if *won == 0 {
                    0.10
                } else if *mult <= 1 {
                    0.32
                } else if self.seat.is_some() {
                    1.15
                } else {
                    0.15 + self.orbs() as f32 * takes::ORB + 1.25
                }
            }
            Beat::Thrones { at, pays } => {
                if *pays > 0 {
                    0.6 + at.count_ones() as f32 * 0.24
                } else {
                    0.26
                }
            }
            Beat::Grudge { .. } => 0.02,
            Beat::Seat { piles } => {
                self.piles = *piles;
                house.sound(Sound { name: "seat", loud: 1.0, pan: 0.0, cents: 0 });
                f32::INFINITY
            }
            Beat::Sits { way, spins, level, pile } => {
                self.sat = *way as usize;
                self.seat = Some(Seat { n: 0, of: *spins, pile: *pile, grew: since });
                self.calms(*level);
                self.actor.feels(self.mood(*level));
                house.music(Some("storm"));
                1.6
            }
            Beat::Spin { n, of } => {
                self.leave();
                self.fresh();
                self.count = (self.paid, self.paid, since, 0.01);
                if let Some(s) = &mut self.seat {
                    (s.n, s.of) = (*n, *of);
                }
                house.sound(Sound { name: "spin", loud: 0.55, pan: 0.0, cents: 0 });
                if n == of {
                    self.say("LAST SPIN", lay.reels.center(), 1.0, GOLD);
                    house.sound(Sound { name: "last", loud: 0.9, pan: 0.0, cents: 0 });
                    1.0
                } else {
                    0.16
                }
            }
            Beat::Pile { .. } => 0.15 + self.orbs() as f32 * takes::ORB + 0.35,
            Beat::More { spins } => {
                self.say(&format!("+{spins} SPINS"), lay.reels.center(), 1.15, GOLD);
                house.sound(Sound { name: "more", loud: 1.0, pan: 0.0, cents: 0 });
                1.1
            }
            Beat::Most => {
                // (That's all it pays, so it's all that's shown.)
                self.paid = (self.paid + std::mem::take(&mut self.won)).min(RULES.most);
                self.counts(self.paid, 0.1);
                step = 1;
                0.4
            }
        };
        self.calls(&beat, if long.is_finite() { long } else { self.lasts(&beat, &beat) }, now);
        self.doing = Some(Doing { beat, since, long, step });
    }

    /// Goes on with what's being shown. Whether it's over.
    fn goes_on(&mut self, d: &mut Doing, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (self.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Burst { wins, at, level } => {
                if d.step == 0 && t >= takes::LIT {
                    d.step = 1;
                    self.calms(*level);
                    self.actor.feels(self.mood(*level));
                    let mut mid = [(Vec2::ZERO, 0.0f32); 9];
                    for i in places(*at) {
                        let sym = (self.cells[i].sym as usize).min(8);
                        (self.cells[i].gone, self.cells[i].lit) = (true, None);
                        self.fx.smash(now, lay.at(i), side * 0.5, GLOWS[sym], 9);
                        self.ghosts.push((lay.at(i), sym, now));
                        mid[sym].0 += lay.at(i).to_vec2();
                        mid[sym].1 += 1.0;
                    }
                    for (k, _, pays) in wins {
                        let (sum, many) = mid[*k as usize];
                        // (Several kinds at once, all over the page: each sum on one of its own, clear of the others.)
                        let over: Vec<Pos2> = places(*at).filter(|i| self.cells[*i].sym == *k).map(|i| lay.at(i)).collect();
                        let text = commas(self.chips(*pays as u64));
                        // (No wider than the reels.)
                        let big = 0.62f32.min(lay.reels.width() * 0.98 / side / self.glyphs.wide(&text, 1.0).max(0.1));
                        let half = |text: &str, big: f32| vec2(self.glyphs.wide(text, big), big) * side * 0.5;
                        let there: Vec<(Pos2, Vec2)> = self.says.iter().filter(|s| self.clock - s.since < crate::kit::SAID).map(|s| (s.at, half(&s.text, s.big))).collect();
                        let on = crate::kit::clear_of(&there, &over, (sum / many.max(1.0)).to_pos2(), half(&text, big), lay.cell.y, crate::kit::over_the(lay.reels, half(&text, big), side));
                        self.say(&text, on, big, GOLD);
                        self.won += *pays as u64;
                    }
                    self.counts(self.paid + self.won, 0.35);
                    self.fx.shake(now, 1.5 + self.chain as f32, 0.22);
                    house.sound(Sound { name: "burst", loud: 0.9, pan: 0.0, cents: CLIMB[(self.chain as usize - 1).min(CLIMB.len() - 1)] / 2 });
                }
                t >= d.long
            }
            Beat::Fit { at, into } => {
                if d.step == 0 {
                    if self.waits(now) {
                        return false;
                    }
                    (d.step, d.since) = (1, self.clock);
                    self.say("TANTRUM!", lay.reels.center(), 1.1, SKY);
                    house.sound(Sound { name: "thunder", loud: 0.9, pan: 0.3, cents: 200 });
                    self.fx.flash(now, SKY, 0.30, 0.25);
                    self.fx.shake(now, 7.0, 0.4);
                    return false;
                }
                let n = at.count_ones();
                let k = (t / 0.055) as u32;
                while d.step <= k.min(n) {
                    if let Some(i) = places(*at).nth(d.step as usize - 1) {
                        self.hits(i, now, 1.6, SKY, 0.30, lay);
                        self.cells[i] = Cell { sym: *into, gone: false, struck: Some(self.clock), ..NOTHING };
                        house.sound(Sound { name: "zap", loud: 0.5, pan: 0.0, cents: d.step as i32 * 60 });
                    }
                    d.step += 1;
                }
                t >= 0.055 * n as f32 + 0.35
            }
            Beat::Bolts { hits } => {
                if d.step == 0 {
                    if self.waits(now) {
                        return false;
                    }
                    (d.step, d.since) = (1, self.clock);
                    return false;
                }
                let k = (t / takes::BOLT) as u32;
                while d.step <= (k + 1).min(hits.len() as u32) {
                    let (i, v) = hits[d.step as usize - 1];
                    let b = ball(v);
                    self.hits(i as usize, now, 2.4 + b as f32, BALLS[b], 0.42, lay);
                    self.cells[i as usize] = Cell { sym: ORB, worth: v, gone: false, struck: Some(self.clock), ..NOTHING };
                    self.fx.flash(now, BALLS[b], 0.16 + 0.10 * b as f32, 0.22);
                    self.fx.shake(now, 6.0 + 4.0 * b as f32, 0.42);
                    house.sound(Sound { name: "thunder", loud: 0.8, pan: 0.2, cents: -150 * b as i32 });
                    house.sound(Sound { name: ["orb0", "orb1", "orb2", "orb3"][b], loud: 0.9, pan: 0.0, cents: 0 });
                    d.step += 1;
                }
                t >= takes::BOLT * hits.len() as f32 + 0.42
            }
            Beat::Storm { at } => {
                if d.step == 0 {
                    if self.waits(now) {
                        return false;
                    }
                    (d.step, d.since) = (1, self.clock);
                    self.say("HE LOST IT!", lay.reels.center(), 1.25, SKY);
                    self.fx.flash(now, Color32::WHITE, 0.75, 0.55);
                    self.fx.shake(now, 20.0, 0.95);
                    house.sound(Sound { name: "storm", loud: 1.0, pan: 0.0, cents: 0 });
                    return false;
                }
                // Column after column, from his side.
                let all: Vec<usize> = places(*at).collect();
                while (d.step as usize) <= all.len() {
                    let i = all[all.len() - d.step as usize];
                    if t < (COLS - 1 - i / ROWS) as f32 * 0.055 {
                        break;
                    }
                    if i % 3 == 0 {
                        self.hits(i, now, 2.6, SKY, 0.34, lay);
                    }
                    let sym = (self.cells[i].sym as usize).min(8);
                    self.cells[i].gone = true;
                    self.fx.smash(now, lay.at(i), side * 0.5, GLOWS[sym], 7);
                    self.ghosts.push((lay.at(i), sym, now));
                    d.step += 1;
                }
                t >= 0.85
            }
            Beat::Pile { now: pile } => {
                self.gathers(&mut d.step, t, now, lay, house, true);
                if t >= d.long
                    && let Some(s) = &mut self.seat
                {
                    (s.pile, s.grew) = (*pile, self.clock);
                }
                t >= d.long
            }
            Beat::Over { won, mult, paid } => {
                if *won == 0 {
                    return t >= d.long;
                }
                if *mult <= 1 {
                    if d.step == 0 {
                        d.step = 1;
                        self.paid += paid;
                        self.won = 0;
                        self.counts(self.paid, 0.2);
                    }
                    return t >= d.long;
                }
                let slam = if self.seat.is_some() {
                    // The pile, on it.
                    if d.step == 0 {
                        d.step = 1000;
                        self.flights.push(Flight { from: lay.tablet().center(), to: lay.sum(), since: self.clock, long: 0.34, what: Flies::Orb(*mult) });
                        house.sound(Sound { name: "gather", loud: 0.8, pan: -0.2, cents: 0 });
                    }
                    0.36
                } else {
                    self.gathers(&mut d.step, t, now, lay, house, false);
                    d.long - 1.05
                };
                if d.step < 2000 && t >= slam {
                    d.step = 2000;
                    self.paid += paid;
                    (self.won, self.mult) = (0, *mult);
                    self.counts(self.paid, 0.55);
                    self.fx.shake(now, 7.0 + (*mult as f32).sqrt().min(12.0), 0.45);
                    self.fx.flash(now, GOLD, 0.20, 0.3);
                    let at = lay.sum();
                    self.fx.add(Bit { at, size: (side, side * 7.0), born: now, life: 0.6, cell: bit::RAYS, c: GOLD, a: 0.55, spin: 0.7, ..Default::default() });
                    self.fx.sparks(now, at, 46, side * 7.0, side * 0.13, GOLD, 0.9, Layer::Over);
                    house.sound(Sound { name: "slam", loud: 1.0, pan: 0.0, cents: 0 });
                }
                if t >= d.long {
                    self.mult = 0;
                }
                t >= d.long
            }
            Beat::Thrones { at, pays } => {
                if *pays > 0 {
                    let k = (t / 0.24) as u32;
                    while d.step <= k && d.step < at.count_ones() {
                        if let Some(i) = places(*at).nth(d.step as usize) {
                            self.cells[i].lit = Some(self.clock);
                            self.fx.add(Bit { at: lay.at(i), size: (side * 0.6, side * 2.2), born: now, life: 0.5, cell: bit::RING, c: ROYAL, layer: Layer::Board, ..Default::default() });
                            self.fx.sparks(now, lay.at(i), 16, side * 5.0, side * 0.14, GOLD, 0.7, Layer::Board);
                            house.sound(Sound { name: "throne", loud: 1.0, pan: 0.0, cents: CLIMB[d.step as usize % CLIMB.len()] });
                        }
                        d.step += 1;
                    }
                    if t >= d.long {
                        self.paid += *pays as u64;
                        self.counts(self.paid, 0.4);
                    }
                } else if d.step == 0 {
                    d.step = 1;
                    for i in places(*at) {
                        self.flights.push(Flight { from: lay.at(i), to: lay.tablet().center(), since: self.clock, long: 0.55, what: Flies::Light(ROYAL) });
                    }
                }
                t >= d.long
            }
            Beat::Grudge { now: n } => {
                self.grudge = *n;
                self.grudge_at = self.clock + 0.35;
                true
            }
            Beat::Seat { .. } => {
                if d.step == 0 {
                    d.step = 1;
                    self.storm_to = 0.75;
                    self.actor.feels(1);
                }
                if d.step == 1 && t >= 0.6 {
                    d.step = 2;
                    // (Unless it's known already: it was said on another page, or it was heard as my connection went.)
                    // (And a press was for what came before it.)
                    if self.beats.is_empty() {
                        (self.choice, self.hurry) = (Some(self.clock), false);
                        house.sound(Sound { name: "goat", loud: 1.0, pan: 0.0, cents: 0 });
                    }
                }
                // (It's over once it's picked and that's had its moment, and what comes of it has come.)
                d.step == 2 && !self.beats.is_empty() && self.picked.is_none_or(|(_, at)| self.clock - at > 0.55)
            }
            Beat::Sits { .. } => {
                if d.step == 0 {
                    d.step = 1;
                    (self.choice, self.picked) = (None, None);
                    self.fx.flash(now, SKY, 0.6, 0.6);
                    self.fx.shake(now, 12.0, 0.7);
                    house.sound(Sound { name: "thunder", loud: 1.0, pan: 0.0, cents: -300 });
                }
                t >= d.long
            }
            _ => t >= d.long,
        }
    }

    /// Its multipliers go to the sum one by one (or to the pile).
    fn gathers(&mut self, step: &mut u32, t: f32, now: f64, lay: &Lay, house: &mut dyn House, pile: bool) {
        if t < 0.12 + *step as f32 * takes::ORB {
            return;
        }
        let Some(i) = (0..CELLS).find(|i| self.cells[*i].sym == ORB && !self.cells[*i].gone && self.cells[*i].spent.is_none()) else { return };
        let to = if pile { lay.tablet().center() } else { lay.sum() + vec2(lay.reels.width() * 0.16, 0.0) };
        let worth = self.cells[i].worth;
        self.cells[i].spent = Some(self.clock);
        self.flights.push(Flight { from: lay.at(i), to, since: self.clock, long: 0.30, what: Flies::Orb(worth) });
        self.fx.add(Bit { at: lay.at(i), size: (lay.side() * 0.8, lay.side() * 1.8), born: now, life: 0.3, cell: bit::RING, c: BALLS[ball(worth)], a: 0.8, layer: Layer::Board, ..Default::default() });
        house.sound(Sound { name: "gather", loud: 0.8, pan: 0.0, cents: CLIMB[*step as usize % CLIMB.len()] });
        if !pile {
            self.mult += worth;
        }
        *step += 1;
    }

    /// Lightning from his hand to a place.
    fn hits(&mut self, i: usize, now: f64, wide: f32, c: Color32, life: f32, lay: &Lay) {
        let to = lay.at(i);
        if now - self.threw.1 > 0.5 {
            self.threw.0 = now;
        }
        self.threw.1 = now;
        let from = match lay.him {
            // (Calm as he is he points at the sky, once, and his arm's down again: what else there is comes from up there. And so does whatever comes while his hand isn't up.)
            Some(_) if self.actor.came_ago(now) > UP || self.actor.mood == 0 && now - self.threw.0 > 0.10 => pos2(to.x + lay.side() * (crate::kit::hash(i as u64, 97) - 0.5) * 3.0, lay.area.top() - 12.0),
            Some(r) => r.min + HANDS[self.actor.mood] * r.size(),
            None => pos2(lay.reels.right() + 40.0, lay.reels.top() - 30.0),
        };
        self.fx.bolt(now, from, to, wide * lay.side() / 60.0, c, life);
        self.fx.strike(now, to, lay.side() * 0.55, c);
    }

    /// (For the tests: a step of it, on a page as big as that, with nobody to see it.)
    #[cfg(test)]
    pub(crate) fn goes(&mut self, area: Rect, now: f64, house: &mut dyn House) {
        self.steps(now, &Lay::of(area), house);
    }

    fn counts(&mut self, to: u64, long: f32) {
        self.count = (self.counted(), to, self.clock, long);
    }

    /// What the sum says just now.
    pub(crate) fn counted(&self) -> u64 {
        let (a, b, since, long) = self.count;
        let u = out(((self.clock - since) as f32 / long).clamp(0.0, 1.0));
        if u >= 1.0 { b } else { (a as f64 + (b as f64 - a as f64) * u as f64) as u64 }
    }

    /// Goes on to `now`: the beats, and all that's moving.
    fn steps(&mut self, now: f64, lay: &Lay, house: &mut dyn House) {
        let gone = (now - self.last.unwrap_or(now)).max(0.0);
        let dt = gone.min(crate::kit::LOOKS) as f32;
        // (Nobody's looked for a while, and the clock stood still: so did he.)
        if gone > dt as f64 {
            self.actor.sleeps(gone - dt as f64);
        }
        (self.actor.brisk, self.actor.rush) = (if self.quick { BRISK } else { 1.0 }, (self.pace() / self.strides()) as f64);
        self.actor.there = lay.him.is_some() && !self.actor.filmless();
        // (It's pressed on, or it's quick from here on, or neither any more: he hears of it, and goes with it.)
        let paced = (self.hurry, self.quick);
        if std::mem::replace(&mut self.heard, paced) != paced {
            self.actor.repaced(now);
            self.again(now);
        }
        let next = self.actor.next();
        self.actor.steps(now);
        self.last = Some(now);
        self.clock += (dt * self.pace()) as f64;
        self.fx.step(now);
        // The weather follows his temper, sooner up than down.
        let k = if self.storm_to > self.storm { 3.2 } else { 1.1 };
        self.storm += (self.storm_to - self.storm) * (1.0 - (-k * dt).exp());
        self.blows += (dt * (1.0 + 0.8 * self.storm)) as f64;
        let want = if self.choice.is_some() || self.party.is_some() { 1.0 } else { 0.0 };
        self.dark += (want - self.dark) * (1.0 - (-7.0 * dt).exp());
        self.lands(now, lay, house);
        // (Several may be over between one frame and the next.)
        for _ in 0..8 {
            if let Some(mut d) = self.doing.take() {
                if !self.goes_on(&mut d, now, lay, house) {
                    self.doing = Some(d);
                    break;
                }
                (self.hurry, self.heard.0) = (false, false);
            }
            let Some(beat) = self.beats.pop_front() else { break };
            self.begins(beat, now, lay, house);
        }
        // (He's begun with what was next, or that's off: he has ears for what comes after it.)
        if next.is_some_and(|b| self.cues.is_off(b, &self.actor)) {
            self.again(now);
        }
        if self.doing.is_none() && self.beats.is_empty() && !self.asked && !self.partied {
            self.partied = true;
            self.party_of(self.paid, house);
        }
        if let Some(p) = &mut self.party {
            let t = (self.clock - p.since) as f32;
            if p.done.is_none() && t >= p.long {
                p.done = Some(self.clock);
            }
            if p.done.is_some_and(|d| self.clock - d > 2.4) {
                self.party = None;
            }
        }
        // (As the last card goes, so does his storm: by itself, and not only once the next spin's asked for.)
        let goes = self.party.as_ref().is_none_or(|p| p.done.is_some_and(|d| self.clock - d > crate::kit::HOMES));
        if goes && self.seat.is_some() && self.partied && self.doing.is_none() && self.beats.is_empty() && !self.asked && self.choice.is_none() {
            self.seat = None;
            self.calms(0);
            self.actor.feels(mood_of(0));
            house.music(Some("calm"));
        }
        self.says.retain(|s| self.clock - s.since < 1.4);
        self.ghosts.retain(|g| now - g.2 < 0.17);
        self.flights.retain(|f| ((self.clock - f.since) as f32) < f.long);
    }

    /// How big a win that is. Where his seat was paid for, that's by what's left with its price off it: BIG WIN over three and a half thousand that had cost five was no win at all.
    fn level_of(&self, paid: u64) -> usize {
        match self.cost {
            0 => party_level(paid),
            cost if paid <= cost => 0,
            cost => party_level(paid - cost).max(1),
        }
    }

    /// A round that's come to so much is celebrated, if it's worth it. (What a seat that was paid for came to is said, whatever it was, and only that where it's no more than the seat.)
    fn party_of(&mut self, paid: u64, house: &mut dyn House) {
        let level = self.level_of(paid);
        if level > 0 || (self.cost > 0 && paid > 0) {
            self.party = Some(Party { to: paid, since: self.clock, long: COUNTS[level], done: None, level });
            house.sound(Sound { name: ["gather", "big1", "big2", "big3", "big4", "big5"][level], loud: 1.0, pan: 0.0, cents: 0 });
        }
    }

    /// What's just landed is heard, and seen to.
    fn lands(&mut self, now: f64, lay: &Lay, house: &mut dyn House) {
        let side = lay.side();
        let mut cols = 0u32;
        let mut thrones = self.cells.iter().filter(|c| c.sym == THRONE && c.landed && !c.gone && c.out.is_none()).count() as i32;
        for i in 0..CELLS {
            let c = self.cells[i];
            if c.landed || c.gone || c.out.is_some() || self.clock < c.lands() {
                continue;
            }
            self.cells[i].landed = true;
            if i % ROWS == ROWS - 1 && c.from > 3.0 {
                cols |= 1 << (i / ROWS);
                for k in 0..4 {
                    let x = self.fx.dice().range(-0.45, 0.45);
                    let v = vec2(x * side * 2.2, -side * 0.25);
                    self.fx.add(Bit { at: lay.at(i) + vec2(x * side, side * 0.46), vel: v, drag: 2.5, size: (side * 0.22, side * 0.5), turn: k as f32, born: now, life: 0.42, cell: bit::SMOKE + (k % 3) as u8, c: Color32::from_rgb(214, 206, 226), a: 0.20, light: false, layer: Layer::Board, ..Default::default() });
                }
            }
            if c.sym == THRONE {
                house.sound(Sound { name: "throne", loud: 0.9, pan: (i / ROWS) as f32 / 5.0 * 0.8 - 0.4, cents: CLIMB[(thrones as usize).min(CLIMB.len() - 1)] });
                thrones += 1;
                self.fx.add(Bit { at: lay.at(i), size: (side * 0.5, side * 1.9), born: now, life: 0.45, cell: bit::RING, c: ROYAL, a: 0.9, layer: Layer::Board, ..Default::default() });
                self.fx.sparks(now, lay.at(i), 10, side * 4.0, side * 0.13, GOLD, 0.6, Layer::Board);
                self.fx.shake(now, 2.5, 0.2);
            }
        }
        for c in 0..COLS {
            if cols & (1 << c) != 0 {
                house.sound(Sound { name: "land", loud: 0.75, pan: c as f32 / 5.0 * 0.8 - 0.4, cents: c as i32 * 40 });
            }
        }
    }
}

impl crate::Game for Zeus {
    fn is(&self) -> Is {
        Zeus::is(self)
    }
    fn spins(&mut self, house: &mut dyn House) {
        Zeus::spins(self, house);
    }
    fn buys(&mut self, cost: u64, house: &mut dyn House) {
        Zeus::buys(self, cost, house);
    }
    fn refused(&mut self) {
        // (What I said hasn't been heard: it's asked again.)
        if self.picked.take().is_some() {
            self.told = None;
        }
        Zeus::refused(self);
    }
    fn comes(&mut self, beats: Beats) {
        let Beats::Zeus(b) = beats else { return };
        Zeus::comes(self, b);
    }
    fn picks(&mut self, way: usize, house: &mut dyn House) {
        self.sits(way, house);
    }

    fn said(&mut self) -> Option<u8> {
        self.told.take()
    }
    fn hurries(&mut self) {
        Zeus::hurries(self);
    }
    fn sets(&mut self, bet: u64, kept: u64, _play: u8, quick: bool) {
        (self.bet, self.quick) = (bet, quick);
        if Zeus::is(self) == Is::Still {
            self.grudge = kept as u32;
        }
    }
    fn paid(&self) -> u64 {
        self.paid + self.won
    }
    fn seated(&self) -> bool {
        Zeus::seated(self)
    }
    fn show(&mut self, ui: &mut egui::Ui, area: Rect, now: f64, house: &mut dyn House) -> bool {
        Zeus::show(self, ui, area, now, house)
    }
    fn forgets(&mut self) {
        self.art.forgets();
        self.actor.forgets();
    }
    fn music(&self) -> &'static str {
        if self.seat.is_some() { "storm" } else { "calm" }
    }
    fn accent(&self) -> Color32 {
        SKY
    }
    fn badge(&mut self, ctx: &egui::Context, way: u8, dots: u32) -> Option<(egui::TextureId, Rect)> {
        // (His lightning, his throne, and the brightest of what he throws.)
        let cell = match way {
            1 => 14,
            3 => 13,
            _ => THRONE as usize,
        };
        crate::Game::symbol(self, ctx, cell, dots)
    }
    fn symbol(&mut self, ctx: &egui::Context, cell: usize, dots: u32) -> Option<(egui::TextureId, Rect)> {
        // (As the reels have it, if they do.)
        let t = self.art.any(ctx, "symbols", crate::art::How::AsItIs, (dots * 4).clamp(256, 2048))?;
        Some((t.id(), draw::sym_uv(cell)))
    }
    fn quip(&self, now: f64) -> &'static str {
        const CALM: [&str; 7] = [
            "He's calm. Enjoy it.",
            "Eight of a kind, anywhere.",
            "Every win makes him angrier.",
            "The angrier he is, the more he throws.",
            "Four thrones, and you're in his seat.",
            "The goat has opinions.",
            "He remembers every throne.",
        ];
        match self.grudge {
            250.. => "He's counting every throne now.",
            _ => CALM[(now / 6.0) as usize % CALM.len()],
        }
    }
}

/// The steps a chain's sounds climb by: a scale of five notes, so each goes with whatever's playing.
const CLIMB: [i32; 10] = [0, 200, 400, 700, 900, 1_200, 1_400, 1_600, 1_900, 2_100];

#[cfg(test)]
mod tests {
    use super::*;

    /// How long it takes for the holes to be filled is what it's said to take, whichever they are: he lets go by that.
    #[test]
    fn what_falls_settles_when_its_said_to() {
        let mut d = crate::brush::Dice(3);
        for _ in 0..500 {
            let mut z = Zeus::new();
            let mut gone: Places = 0;
            for _ in 0..8 + d.below(8) {
                gone |= 1 << d.below(CELLS);
            }
            places(gone).for_each(|i| z.cells[i].gone = true);
            let long = z.falls(&[4; CELLS], 100.0);
            assert!((long - settles(gone)).abs() < 0.12 && settles(gone) >= long - 0.001, "{long} and {}", settles(gone));
        }
    }
}
