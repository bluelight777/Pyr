//! High Note, as it's seen: the stage of an opera house. Every reel has a velvet curtain of its own; over them hangs the scale she climbs, with what each note's worth under it; and on the pillars there are ten
//! lamps, one for every glass she breaks.
//!
//! What it has in common with the other machines is in `kit.rs`; what's here is its own: the curtains, the scale, the glasses and where their shards fly, the lamps, and the Gala by moonlight.

use std::collections::VecDeque;

use egui::epaint::Vertex;
use egui::{Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::high::{ARIAS, Beat, CELLS, CRYSTAL, GLASS, Grid, HID, HIGH_C, NOTES, Open, Places, REELS, ROSE, ROWS, RULES, times, ways};

use crate::actor::{ASIDE, Act, Cast, Mood};
use crate::art::How;
use crate::brush::{WHOLE, back, cover, goes, ink, light, mix, out, over, pic, pic4, quad, shines, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, uv};
use crate::kit::{BLINK, MOMENT, Cue, Board, Cell, Doing, Flies, Flight, Kit, Lay, Look, NOTHING, Place, Scene, climb, fits, hash, sixteenth};
use crate::num::{Letters, commas};
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "plate" => kept("high/plate.webp"),
        "letters" => kept("high/letters.webp"),
        // (Those on her staff, in red on cream.)
        "wine" => kept("high/wine.webp"),
        "symbols" => kept("high/symbols.webp"),
        "bits" => kept("high/bits.webp"),
        "numbers" => kept("high/numbers.webp"),
        "titles" => kept("high/titles.webp"),
        "signs" => kept("high/signs.webp"),
        "frame" => kept("high/frame.webp"),
        "curtain" => kept("high/curtain.webp"),
        "curtain2" => kept("high/curtain2.webp"),
        "chandelier" => kept("high/chandelier.webp"),
        "logo" => kept("high/logo.webp"),
        "ways" => kept("high/ways.webp"),
        "back" => kept("high/back.webp"),
        "night" => kept("high/night.webp"),
        "him" => kept("high/him.webp"),
        _ => return None,
    })
}

/// Its film.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("high/him.mp4"))
}

include!("../assets/high/sounds.rs");

const GOLD: Color32 = Color32::from_rgb(255, 208, 104);
const RED: Color32 = Color32::from_rgb(232, 34, 58);
const ICE: Color32 = Color32::from_rgb(176, 226, 255);
const MOONLIGHT: Color32 = Color32::from_rgb(136, 168, 255);
const CANDLE: Color32 = Color32::from_rgb(255, 196, 110);
const NIGHT: Color32 = Color32::from_rgb(34, 10, 20);
const CREAM: Color32 = Color32::from_rgb(255, 242, 220);

/// The two lights of each thing in the sheet: what it breaks into.
const GLOWS: [[Color32; 2]; 11] = [
    [Color32::from_rgb(214, 150, 40), Color32::from_rgb(255, 222, 124)],
    [Color32::from_rgb(206, 98, 30), Color32::from_rgb(255, 170, 84)],
    [Color32::from_rgb(40, 84, 200), Color32::from_rgb(122, 178, 255)],
    [Color32::from_rgb(20, 140, 140), Color32::from_rgb(110, 232, 220)],
    [Color32::from_rgb(224, 52, 120), Color32::from_rgb(255, 140, 188)],
    [Color32::from_rgb(132, 64, 190), Color32::from_rgb(206, 146, 255)],
    [Color32::from_rgb(38, 140, 60), Color32::from_rgb(150, 236, 140)],
    [Color32::from_rgb(214, 170, 70), Color32::from_rgb(255, 232, 150)],
    [Color32::from_rgb(120, 190, 255), Color32::from_rgb(230, 246, 255)],
    [Color32::from_rgb(206, 20, 44), Color32::from_rgb(255, 104, 122)],
    [Color32::from_rgb(240, 200, 110), Color32::from_rgb(255, 240, 190)],
];

/// Each note's own colour, from Do to the high C: it's on the medal of the glass that breaks there, too.
const TONES: [Color32; 8] = [
    Color32::from_rgb(196, 34, 44),
    Color32::from_rgb(214, 96, 20),
    Color32::from_rgb(176, 126, 0),
    Color32::from_rgb(44, 136, 54),
    Color32::from_rgb(0, 128, 140),
    Color32::from_rgb(40, 88, 204),
    Color32::from_rgb(126, 58, 190),
    Color32::from_rgb(202, 32, 124),
];

/// How far each note of the scale is over Do, in hundredths of a half tone.
const SCALE: [i32; 15] = [0, 200, 400, 500, 700, 900, 1100, 1200, 1400, 1600, 1700, 1900, 2100, 2300, 2400];

/// How they're called where there's little room.
const SHORT: [&str; 15] = ["Do", "Re", "Mi", "Fa", "So", "La", "Ti", "C", "D", "E", "F", "G", "A", "B", "C"];

/// What there is in the sheet besides what's on the reels (a glass is the tenth, cracked it's the one after).
const FLUTE: usize = 10;
const CRACKED: usize = 11;
const SHELL: usize = 12;
const PROGRAMME: usize = 13;
const STAR: usize = 15;

/// The small pieces, by their places in their own sheet.
const NOTE: usize = 0;
const BRONZE: usize = 1;
const CLEF: usize = 2;
const SHARDS: [usize; 3] = [3, 7, 8];
const PETALS: [usize; 3] = [4, 5, 6];
const DARK: usize = 9;
const LIT: usize = 10;
const ROSEBUD: usize = 11;

/// Where the band is on a curtain, how high it and its fringe are for its width, and how little of a row it hides when it's all the way up.
const BAND: f32 = 1297.0 / 1534.0;
const HEM: f32 = 237.0 / 550.0;
const REST: f32 = 0.045;

/// How many lamps there are, where the lowest are, and how far apart.
const LAMPS: usize = RULES.lamps as usize;
const PILLARS: [f32; 2] = [150.0, 2055.0];

/// What she does.
const SINGS: usize = 0;
const CHEERS: usize = 1;
/// Where her mouth is, in her picture.
const MOUTH: Vec2 = Vec2 { x: 0.437, y: 0.292 };

include!("../assets/high/plate.rs");

/// Where things are in the frame's picture.
pub(crate) const PLACE: Place = Place {
    frame: Vec2 { x: 2204.0, y: 1896.0 },
    window: Rect { min: Pos2 { x: 244.0, y: 486.0 }, max: Pos2 { x: 1977.0, y: 1719.0 } },
    cols: REELS,
    rows: ROWS,
    sum: Pos2 { x: 1110.0, y: 1803.0 },
    meter: Rect { min: Pos2 { x: 176.0, y: 1730.0 }, max: Pos2 { x: 712.0, y: 1882.0 } },
    him: Vec2 { x: 720.0, y: 1092.0 },
    top: 174.0,
    ends: 0.84,
    // (Clear of the pillar: there are lamps on it that count.)
    lap: 150.0,
    tall: 0.70,
    left: false,
};
/// The plaque on the beam, and the plate that says how many ways there are.
const PLAQUE: Rect = Rect { min: Pos2 { x: 406.0, y: 329.0 }, max: Pos2 { x: 1808.0, y: 457.0 } };
const WAYS_AT: Rect = Rect { min: Pos2 { x: 1508.0, y: 1730.0 }, max: Pos2 { x: 2044.0, y: 1882.0 } };

/// What's said of each aria.
const SAYS: [&str; 3] = ["Soft and slow.", "Straight from the heart.", "Cover your glasses."];

/// One reel's curtain: it hides so many rows from the top, and it's on its way from there to there.
#[derive(Clone, Copy, Debug)]
struct Drape {
    from: f32,
    to: f32,
    at: f64,
    long: f32,
    /// How far its foot's swung to the side (parts of its width), and how fast it's swinging.
    swing: f32,
    swings: f32,
}

impl Drape {
    fn hid(&self, clock: f64) -> f32 {
        let u = over((clock - self.at) as f32, 0.0, self.long.max(0.001));
        let v = if self.to > self.from {
            // (Let go of: it falls, and comes up a little from the boards.)
            if u < TOUCHES { (u / TOUCHES).powi(2) } else { 1.0 - 0.045 * ((u - TOUCHES) / (1.0 - TOUCHES) * std::f32::consts::PI).sin() }
        } else {
            1.0 - (1.0 - u).powi(3) + 0.05 * (u * std::f32::consts::PI).sin() * u
        };
        self.from + (self.to - self.from) * v
    }
}

/// How far into its fall a curtain touches the boards.
const TOUCHES: f32 = 0.74;

/// What comes a little later than what it comes of.
#[derive(Clone, Debug)]
enum Due {
    /// That's what lies behind the curtains now.
    Puts(Box<Grid>),
    /// A curtain goes to where it hides so many rows, in so long.
    Goes(usize, f32, f32),
    /// So many rows of a reel are to be seen now.
    Seen(usize, u8),
    /// A glass breaks, and its shards fly to those places. (Whether it lights a lamp.)
    Shatters(usize, Vec<usize>, bool),
    /// That place is crystal now.
    Crystal(usize),
    /// One lamp more is lit; or it's so many.
    Lamp,
    Lamps(u32),
    /// She's at that note.
    Note(u8),
    /// One song more.
    Song,
    /// A rose lands on the boards.
    Rose,
}

/// A small piece of something in the air: on its way to a place, or anywhere.
#[derive(Clone, Copy, Debug)]
struct Fly {
    cell: usize,
    at: Pos2,
    /// Where it's going, and how high it goes over the straight way there.
    to: Option<(Pos2, f32)>,
    vel: Vec2,
    fall: f32,
    since: f64,
    long: f32,
    size: f32,
    turn: f32,
    spin: f32,
}

/// The Gala as it's being sung.
#[derive(Clone, Copy, Debug)]
struct Gala {
    left: u32,
    of: u32,
    last: bool,
}

/// What the light's on.
#[derive(Clone, Copy, Debug)]
enum On {
    Reel(usize),
    Place(usize),
}

pub struct High {
    /// The letters on her staff.
    wine: Letters,
    board: Board,
    /// How many places of each reel are to be seen, from the bottom up; and its curtains.
    open: Open,
    drapes: [Drape; REELS],
    /// How many reels are open yet, and how many ways there are through those; and when that last changed.
    ways: (u32, f64),
    /// The note she's at, how far she's on the way there, and when she set out.
    note: u8,
    sung: f32,
    climbed: f64,
    /// She's got to the high C, this time.
    high: bool,
    /// How many lamps are lit, when each was, and when they all blazed.
    lamps: u32,
    lit: [f64; LAMPS],
    blaze: f64,
    /// (What was kept as that was looked up.)
    kept: (u64, u8),
    encore: bool,
    /// Which aria is being asked for: hot or not, and with how many roses.
    asked: Option<(bool, u32)>,
    gala: Option<Gala>,
    /// When the songs that are left last changed.
    counted: f64,
    /// How far we are from the hall into the moonlight.
    deep: f32,
    /// She's sung in this spin already; what's behind the curtains will want her breath; and she's had her high C, and nobody's cheered yet.
    sang: bool,
    breath: bool,
    proud: bool,
    /// What wins, and when.
    wins: Places,
    /// The glasses that are about to break, since then.
    trembles: (Places, f64),
    /// The light that's on something, from then to then.
    spots: Vec<(On, f64, f64)>,
    chandelier: Option<f64>,
    flies: Vec<Fly>,
    due: VecDeque<(f64, Due)>,
    /// How many crystals have rung in a row.
    chimes: usize,
    /// What's won bursts then.
    bursts: f64,
}

fn each(at: Places) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |i| at & (1 << i) != 0)
}

/// The middle of these.
fn middle(lay: &Lay, at: Places) -> Pos2 {
    let n = at.count_ones().max(1) as f32;
    (each(at).map(|i| lay.at(i).to_vec2()).fold(Vec2::ZERO, |a, b| a + b) / n).to_pos2()
}

fn is_glass(s: u8) -> bool {
    s > GLASS && s != HID
}

/// Which picture of the sheet that is.
fn cell_of(s: u8) -> usize {
    if is_glass(s) { FLUTE } else { (s as usize).min(FLUTE) }
}

fn tone(note: usize) -> Color32 {
    TONES[if note < TONES.len() { note } else { note % 7 }]
}

/// A place in the frame's picture, on the page.
fn on(lay: &Lay, x: f32, y: f32) -> Pos2 {
    lay.frame.min + vec2(x, y) * lay.k
}

fn part(lay: &Lay, r: Rect) -> Rect {
    Rect::from_min_max(on(lay, r.min.x, r.min.y), on(lay, r.max.x, r.max.y))
}

fn lerp(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

/// One of the lamps: they're lit from the bottom up, left and right in turn.
fn lamp(lay: &Lay, i: usize) -> Pos2 {
    on(lay, PILLARS[i % 2], 1598.0 - (i / 2) as f32 * 166.0)
}

fn mouth(lay: &Lay) -> Pos2 {
    lay.him.map_or(lay.frame.right_center(), |r| r.min + r.size() * MOUTH)
}

/// What this round's won so far is the round's.
fn banked(k: &mut Kit) {
    if k.won > 0 {
        let won = k.won;
        k.banks(won, 0.2);
    }
}

/// A sheet of so many columns and rows, each corner of it where `f` says: where that is, where in the picture, and its colour.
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

impl High {
    fn later(&mut self, at: f64, what: Due) {
        let i = self.due.partition_point(|d| d.0 <= at);
        self.due.insert(i, (at, what));
    }

    /// All that was still to come of what's been is so now.
    fn settles(&mut self, k: &mut Kit, now: f64, lay: &Lay, house: &mut dyn House) {
        while let Some((at, what)) = self.due.pop_front() {
            self.happens(k, at, what, now, lay, house);
        }
        (self.trembles, self.wins) = ((0, -10.0), 0);
    }

    fn goes_to(&mut self, note: u8, clock: f64) {
        if note != self.note {
            (self.note, self.climbed) = (note, clock);
        }
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        self.lamps as u64
    }

    /// The machine as it was kept for me.
    fn remembers(&mut self, k: &Kit) {
        self.kept = (k.kept, k.play);
        self.lamps = (k.kept as u32).min(RULES.lamps);
    }

    /// The curtains come down, those that aren't down yet. When the last of them touches the boards.
    fn shuts(&mut self, clock: f64, house: &mut dyn House) -> f64 {
        let (mut by, mut falls) = (clock, false);
        for (reel, d) in self.drapes.iter_mut().enumerate() {
            if d.to < ROWS as f32 {
                *d = Drape { from: d.hid(clock), to: ROWS as f32, at: clock + reel as f64 * 0.026, long: 0.32, ..*d };
                falls = true;
            }
            by = by.max(d.at + (d.long * TOUCHES) as f64);
        }
        if falls {
            house.sound(Sound { name: "down", loud: 0.75, pan: 0.0, cents: 0 });
        }
        by
    }

    /// The curtains go up on that, one reel after another from then on. (`asks`: three roses would be something. The one that could bring the third takes its time, and so do the last when all before them went
    /// all the way up: whatever's behind them is there already.) When the last of them is up.
    fn opens(&mut self, grid: &Grid, open: &Open, from: f64, asks: bool) -> f64 {
        self.open = *open;
        self.ways = (0, from);
        let (mut at, mut by) = (from, from);
        for reel in 0..REELS {
            let roses = grid[..reel * ROWS].iter().filter(|s| **s == ROSE).count();
            let house = reel >= 4 && open[..reel].iter().all(|h| *h as usize == ROWS);
            let slow = asks && roses == 2 || house;
            let long = if slow { 1.0 } else { 0.30 + 0.035 * open[reel] as f32 };
            if slow {
                at += 0.18;
                self.spots.push((On::Reel(reel), at - 0.15, at + 0.85));
            }
            self.later(at, Due::Goes(reel, (ROWS - open[reel] as usize) as f32, long));
            self.later(at + long as f64 * if slow { 0.70 } else { 0.50 }, Due::Seen(reel, open[reel]));
            by = by.max(at + long as f64 * 0.92);
            at += if slow { 0.82 } else { 0.115 };
        }
        by
    }

    /// She sings it: rings go out from her, and notes to where they're wanted.
    fn sings(&mut self, k: &mut Kit, note: u8, to: Places, now: f64, lay: &Lay, house: &mut dyn House) {
        let (at, side) = (mouth(lay), lay.side());
        house.sound(Sound { name: "sing", loud: 0.95, pan: 0.45, cents: SCALE[(note as usize).min(14)] });
        k.fx.add(Bit { at, size: (side * 0.4, side * 6.5), born: now, life: 0.62, cell: bit::RING, c: mix(tone(note as usize), GOLD, 0.70), a: 0.75, ..Default::default() });
        k.fx.add(Bit { at, size: (side * 0.2, side * 3.4), born: now, life: 0.45, cell: bit::RING, c: CREAM, a: 0.55, ..Default::default() });
        let places: Vec<usize> = each(to).collect();
        for j in 0..places.len().min(6) {
            let i = places[(j * places.len() / places.len().min(6) + (hash(note as u64, j as u64) * 3.0) as usize) % places.len()];
            let (at, size) = (at + vec2(-side * 0.15, (hash(j as u64, 41) - 0.5) * side * 0.3), side * lerp(0.42, 0.60, hash(j as u64, 42)));
            self.flies.push(Fly { cell: NOTE, at, to: Some((lay.at(i), lerp(0.2, 1.3, hash(j as u64, 43)))), vel: Vec2::ZERO, fall: 0.0, since: k.clock + j as f64 * 0.028, long: 0.36, size, turn: 0.0, spin: lerp(-0.8, 0.8, hash(j as u64, 44)) });
        }
        self.sang = true;
    }

    /// Pieces of glass, anywhere.
    fn scatters(&mut self, k: &mut Kit, at: Pos2, side: f32, many: usize) {
        for _ in 0..many {
            let d = k.fx.dice();
            let (a, fast, cell, size, turn, spin) = (d.range(0.0, std::f32::consts::TAU), d.range(1.6, 5.4), SHARDS[d.below(3)], d.range(0.13, 0.30), d.range(0.0, 6.0), d.range(-11.0, 11.0));
            let vel = vec2(a.cos(), a.sin() - 0.75) * side * fast;
            self.flies.push(Fly { cell, at, to: None, vel, fall: side * 17.0, since: k.clock, long: d.range(0.5, 0.95), size: side * size, turn, spin });
        }
    }

    /// Petals, thrown up from there.
    fn petals(&mut self, k: &mut Kit, at: Pos2, side: f32, many: usize, up: f32) {
        for _ in 0..many {
            let d = k.fx.dice();
            let (x, y, cell, size, turn, spin, long) = (d.range(-1.0, 1.0), d.range(0.35, 1.0), PETALS[d.below(3)], d.range(0.16, 0.34), d.range(0.0, 6.0), d.range(-4.0, 4.0), d.range(0.9, 1.7));
            self.flies.push(Fly { cell, at, to: None, vel: vec2(x * 2.6, -y * up) * side, fall: side * 5.5, since: k.clock, long, size: side * size, turn, spin });
        }
    }

    /// What was to come has come.
    fn happens(&mut self, k: &mut Kit, at: f64, what: Due, now: f64, lay: &Lay, house: &mut dyn House) {
        let side = lay.side();
        match what {
            Due::Puts(grid) => {
                for (c, s) in self.board.cells.iter_mut().zip(grid.iter()) {
                    *c = if *s == HID { NOTHING } else { Cell::of(*s) };
                }
            }
            Due::Goes(reel, to, long) => {
                let d = &mut self.drapes[reel];
                *d = Drape { from: d.hid(at), to, at, long, ..*d };
                house.sound(Sound { name: if long > 0.8 { "wait" } else { "up" }, loud: if long > 0.8 { 0.9 } else { 0.55 }, pan: reel as f32 / 5.0 * 0.8 - 0.4, cents: if long > 0.8 { 0 } else { reel as i32 * 60 } });
            }
            Due::Seen(reel, rows) => {
                self.ways = (self.ways.0.max(1) * rows as u32, k.clock);
                house.sound(Sound { name: "knock", loud: 0.7, pan: reel as f32 / 5.0 * 0.8 - 0.4, cents: climb(reel) });
                for i in reel * ROWS + ROWS - rows as usize..(reel + 1) * ROWS {
                    let s = self.board.cells[i].sym;
                    if self.board.cells[i].gone {
                        continue;
                    }
                    // (They were hung there: each sinks into its place.)
                    let c = &mut self.board.cells[i];
                    (c.from, c.at) = (0.16, k.clock + (i % ROWS) as f64 * 0.012);
                    if s == ROSE {
                        let n = self.board.cells[..(reel + 1) * ROWS].iter().filter(|c| c.sym == ROSE && !c.gone).count();
                        house.sound(Sound { name: "rose", loud: 0.95, pan: reel as f32 / 5.0 * 0.8 - 0.4, cents: climb(n.saturating_sub(1)) });
                        self.board.cells[i].struck = Some(k.clock);
                        k.fx.add(Bit { at: lay.at(i), size: (side * 0.5, side * 2.1), born: now, life: 0.5, cell: bit::RING, c: RED, a: 0.95, layer: Layer::Board, ..Default::default() });
                        k.fx.sparks(now, lay.at(i), 14, side * 4.0, side * 0.16, GOLD, 0.6, Layer::Board);
                        self.petals(k, lay.at(i), side, 6, 1.8);
                    } else if is_glass(s) {
                        house.sound(Sound { name: "clink", loud: 0.7, pan: reel as f32 / 5.0 * 0.8 - 0.4, cents: SCALE[(s - GLASS) as usize] });
                        self.board.cells[i].struck = Some(k.clock);
                        k.fx.add(Bit { at: lay.at(i), size: (side * 0.4, side * 1.5), born: now, life: 0.4, cell: bit::RING, c: CREAM, a: 0.6, layer: Layer::Board, ..Default::default() });
                    } else if s == CRYSTAL {
                        self.board.cells[i].struck = Some(k.clock);
                        house.sound(Sound { name: "crystal", loud: 0.7, pan: reel as f32 / 5.0 * 0.8 - 0.4, cents: climb(self.chimes) });
                        self.chimes += 1;
                        k.fx.sparks(now, lay.at(i), 12, side * 4.0, side * 0.15, ICE, 0.6, Layer::Board);
                    }
                }
            }
            Due::Shatters(i, hits, lights) => {
                let from = lay.at(i);
                self.board.cells[i] = Cell { struck: Some(k.clock), ..Cell::of(CRYSTAL) };
                house.sound(Sound { name: "shatter", loud: 1.0, pan: (i / ROWS) as f32 / 5.0 * 0.8 - 0.4, cents: 0 });
                k.fx.smash(now, from, side * 0.6, GLOWS[8], 8);
                k.fx.add(Bit { at: from, size: (side * 0.5, side * 3.0), born: now, life: 0.45, cell: bit::RING, c: ICE, a: 1.0, layer: Layer::Over, ..Default::default() });
                k.fx.add(Bit { at: from, size: (side * 2.4, side * 1.2), born: now, life: 0.30, cell: bit::SOFT, c: ICE, a: 0.9, layer: Layer::Over, ..Default::default() });
                k.fx.sparks(now, from, 26, side * 6.5, side * 0.16, CREAM, 0.7, Layer::Over);
                k.fx.shake(now, 5.0, 0.28);
                self.scatters(k, from, side, 12);
                for (j, h) in hits.into_iter().enumerate() {
                    let d = k.fx.dice();
                    let (turn, spin) = (d.range(0.0, 6.0), d.range(-9.0, 9.0));
                    self.flies.push(Fly { cell: SHARDS[j % 3], at: from, to: Some((lay.at(h), 0.9)), vel: Vec2::ZERO, fall: 0.0, since: k.clock, long: 0.27, size: side * 0.44, turn, spin });
                    self.later(at + 0.27, Due::Crystal(h));
                }
                if lights {
                    let n = (self.lamps as usize + self.flies.iter().filter(|f| f.cell == LIT).count()).min(LAMPS - 1);
                    self.flies.push(Fly { cell: LIT, at: from, to: Some((lamp(lay, n), 1.1)), vel: Vec2::ZERO, fall: 0.0, since: k.clock, long: 0.42, size: side * 0.40, turn: 0.0, spin: 0.0 });
                    self.later(at + 0.42, Due::Lamp);
                }
            }
            Due::Crystal(i) => {
                self.board.cells[i] = Cell { struck: Some(k.clock), ..Cell::of(CRYSTAL) };
                k.fx.add(Bit { at: lay.at(i), size: (side * 0.4, side * 1.8), born: now, life: 0.4, cell: bit::RING, c: ICE, a: 0.9, layer: Layer::Board, ..Default::default() });
                k.fx.sparks(now, lay.at(i), 12, side * 4.0, side * 0.15, ICE, 0.6, Layer::Board);
                house.sound(Sound { name: "crystal", loud: 0.85, pan: (i / ROWS) as f32 / 5.0 * 0.8 - 0.4, cents: climb(self.chimes) });
                self.chimes += 1;
            }
            Due::Lamp => {
                let n = (self.lamps as usize).min(LAMPS - 1);
                self.lit[n] = k.clock;
                self.lamps = (self.lamps + 1).min(RULES.lamps);
                self.flies.retain(|f| f.cell != LIT || f.since + (f.long as f64) > k.clock);
                k.fx.sparks(now, lamp(lay, n), 16, side * 3.6, side * 0.15, GOLD, 0.6, Layer::Over);
                house.sound(Sound { name: "lamp", loud: 0.95, pan: if n.is_multiple_of(2) { -0.6 } else { 0.4 }, cents: SCALE[n.min(9)] });
            }
            Due::Lamps(n) => self.lamps = n.min(RULES.lamps),
            Due::Note(n) => {
                self.goes_to(n, k.clock);
                house.sound(Sound { name: "note", loud: 0.7, pan: 0.0, cents: SCALE[(n as usize).min(14)] });
            }
            Due::Song => {
                if let Some(g) = &mut self.gala {
                    (g.left, g.of) = (g.left + 1, g.of.max(g.left + 1));
                }
                self.counted = k.clock;
                k.fx.sparks(now, lay.meter.center(), 18, side * 4.0, side * 0.16, GOLD, 0.6, Layer::Over);
                house.sound(Sound { name: "more", loud: 0.9, pan: -0.4, cents: 0 });
            }
            Due::Rose => {
                let d = k.fx.dice();
                let (x, long) = (d.range(0.05, 0.95), d.range(0.8, 1.2));
                let from = pos2(lerp(lay.area.left(), lay.area.right(), if x < 0.5 { x * 0.4 } else { 1.0 - (1.0 - x) * 0.4 }), lay.area.bottom() + side * 0.4);
                let to = pos2(lerp(lay.reels.left(), lay.reels.right(), x), lay.reels.bottom() - side * lerp(0.1, 1.2, hash((x * 1e4) as u64, 1)));
                self.flies.push(Fly { cell: ROSEBUD, at: from, to: Some((to, 2.6)), vel: Vec2::ZERO, fall: 0.0, since: k.clock, long, size: side * 0.62, turn: 0.0, spin: 5.0 });
            }
        }
    }

    // ------------------------------------------------------------------ how it's drawn

    /// The hall, with its candles; and the stage by moonlight, where it's snowing petals.
    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d) = (lay.area, smooth(self.deep, 0.0, 1.0));
        let (Some(fx), Some(by_day)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let t = now as f32;
        let r = Rect::from_center_size(area.center(), area.size() * (1.03 + 0.03 * d)).translate(hall + vec2((now * 0.11).sin() as f32 * area.width() * 0.006, (now * 0.083).cos() as f32 * area.height() * 0.005));
        let part = cover(vec2(16.0, 9.0), r, (0.5, 0.5));
        let at = |x: f32, y: f32| r.min + r.size() * (vec2(x, y) - part.min.to_vec2()) / part.size();
        let tall = r.height() / part.height();
        if d < 1.0 {
            pic(p, by_day.id(), part, r.center(), r.size(), 0.0, Color32::WHITE);
            // The candles, each in a time of its own.
            for (i, (x, y)) in [(0.074f32, 0.708f32), (0.155, 0.712), (0.222, 0.295), (0.284, 0.374), (0.219, 0.468), (0.281, 0.518), (0.218, 0.662), (0.281, 0.671)].into_iter().flat_map(|(x, y)| [(x, y), (0.9985 - x, y)]).enumerate() {
                let a = 0.34 + 0.09 * (t * (6.0 + 1.3 * hash(i as u64, 11)) + i as f32).sin() + 0.05 * (t * 15.0 + i as f32 * 1.7).sin();
                pic(p, fx.id(), uv(bit::SOFT), at(x, y), Vec2::splat(tall * 0.15), 0.0, light(CANDLE, a * (1.0 - d)));
            }
            // Two lights from up there, and the dust in them.
            for (i, x) in [0.30f32, 0.70].into_iter().enumerate() {
                let sway = (t * 0.31 + i as f32 * 2.0).sin() * 0.03;
                beam(p, &at(x, -0.06), &at(0.5 + (x - 0.5) * 0.55 + sway, 0.92), tall * 0.035, tall * 0.26, CANDLE, 0.085 * (1.0 - d));
            }
        }
        if let Some(b) = (d > 0.0).then(|| k.art.here("night", How::AsItIs)).flatten() {
            pic(p, b.id(), part, r.center(), r.size(), 0.0, ink(Color32::WHITE, d));
            pic(p, fx.id(), uv(bit::SOFT), at(0.267, 0.18), Vec2::splat(tall * 0.62), 0.0, light(MOONLIGHT, (0.30 + 0.05 * (t * 0.7).sin()) * d));
            for (i, (x, y)) in [(0.170f32, 0.238f32), (0.366, 0.150), (0.407, 0.253), (0.643, 0.162), (0.738, 0.258), (0.804, 0.372)].into_iter().enumerate() {
                let a = 0.5 + 0.5 * (t * (1.1 + 0.4 * i as f32) + i as f32 * 1.9).sin();
                pic(p, fx.id(), uv(bit::SPARK), at(x, y), Vec2::splat(tall * (0.05 + 0.05 * a)), 0.0, light(Color32::WHITE, (0.25 + 0.6 * a) * d));
            }
        }
        // Dust; and by moonlight, petals.
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..40u64 {
            let u = (now * (0.012 + 0.022 * hash(i, 1) as f64) + hash(i, 2) as f64).fract() as f32;
            let x = area.left() + area.width() * (hash(i, 3) + 0.03 * (t * 0.5 + i as f32).sin());
            let a = (0.5 + 0.5 * (t * 1.9 + i as f32 * 2.1).sin()) * (1.0 - u) * 0.45;
            quad(&mut m, uv(bit::SPARK), pos2(x, area.bottom() - area.height() * u * 1.05), Vec2::splat(area.height() * (0.006 + 0.012 * hash(i, 4))), 0.0, light(mix(CANDLE, ICE, d), a));
        }
        p.add(Shape::mesh(m));
        self.snows(k, p, area, now, 0..26, d);
    }

    /// Petals, coming down slowly.
    fn snows(&self, k: &Kit, p: &Painter, area: Rect, now: f64, which: std::ops::Range<u64>, d: f32) {
        let Some(bits) = (d > 0.0).then(|| k.art.here("bits", How::AsItIs)).flatten() else { return };
        let t = now as f32;
        let mut m = Mesh::with_texture(bits.id());
        for i in which {
            let u = (now * (0.045 + 0.05 * hash(i, 21) as f64) + hash(i, 22) as f64).fract() as f32;
            let x = area.left() + area.width() * (hash(i, 23) + 0.045 * (t * (0.6 + 0.5 * hash(i, 24)) + i as f32).sin());
            let size = area.height() * (0.018 + 0.020 * hash(i, 25));
            // (It turns over as it comes down.)
            let flat = 0.35 + 0.65 * (t * (1.0 + hash(i, 26)) + i as f32).sin().abs();
            quad(&mut m, sixteenth(PETALS[(i % 3) as usize]), pos2(x, area.top() + area.height() * (u * 1.1 - 0.05)), vec2(size, size * flat), t * (0.3 + 0.5 * hash(i, 27)) + i as f32, ink(Color32::WHITE, d * (1.0 - smooth(u, 0.90, 1.0)) * smooth(u, 0.0, 0.05)));
        }
        p.add(Shape::mesh(m));
    }

    /// Whether what lies there is to be seen, and how much its curtain has to do with it.
    fn in_sight(&self, i: usize, clock: f64) -> bool {
        (i % ROWS) as f32 + 0.45 > self.drapes[i / ROWS].hid(clock)
    }

    /// The boards, what's on them, and the curtains in front of it.
    fn reels(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(syms), Some(white)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("symbols", How::White)) else { return };
        let (r, side, clock, t, d) = (lay.reels, lay.side(), k.clock, now as f32, smooth(self.deep, 0.0, 1.0));
        let ground = r.expand2(vec2(14.0, 12.0) * lay.k);
        let flat = Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO);
        let (up, down) = (mix(Color32::from_rgb(74, 18, 34), Color32::from_rgb(26, 38, 96), d), mix(Color32::from_rgb(26, 6, 14), Color32::from_rgb(8, 10, 38), d));
        pic4(p, fx.id(), flat, ground, [up, up, down, down]);
        let clip = p.with_clip_rect(ground.intersect(p.clip_rect()));
        let glow = mix(Color32::from_rgb(255, 150, 110), MOONLIGHT, d);
        pic(&clip, fx.id(), uv(bit::SOFT), pos2(r.center().x, r.top() + r.height() * 0.42), r.size() * vec2(1.25, 1.25), 0.0, light(glow, 0.20 + 0.03 * (t * 0.8).sin()));
        // Thin gold between the reels.
        for c in 1..REELS {
            let x = r.left() + c as f32 * lay.cell.x;
            let w = (2.4 * lay.k).max(1.0);
            pic4(&clip, fx.id(), flat, Rect::from_min_max(pos2(x - w / 2.0, r.top()), pos2(x + w / 2.0, r.bottom())), [ink(GOLD, 0.10), ink(GOLD, 0.10), ink(GOLD, 0.42), ink(GOLD, 0.42)]);
        }
        k.fx.draw(&clip, fx.id(), Layer::Under, now);

        let (lit, dusk) = (self.board.lit(), self.board.dusk(clock));
        // What they light up in: the lamps' gold, or the moon's silver.
        // (Three that burst are white; twenty would be a sheet of it, with what they pay lost in it.)
        let white_ = (5.0 / self.board.cells.iter().filter(|c| c.lit.is_some()).count().max(1) as f32).sqrt().clamp(0.40, 1.0);
        let (mut under, mut all, mut whites) = (Mesh::with_texture(fx.id()), Mesh::with_texture(syms.id()), Mesh::with_texture(white.id()));
        let mut medals: Vec<(Pos2, f32, usize, f32)> = Vec::new();
        for (i, c) in self.board.cells.iter().enumerate() {
            if c.gone {
                continue;
            }
            let (y, squash) = c.off(clock, 1.0);
            let row = (i % ROWS) as f32 + y;
            // (All of it behind the curtain, or not on the boards yet.)
            if row + 1.0 < self.drapes[i / ROWS].hid(clock) - 0.1 || row < -1.3 {
                continue;
            }
            let at = lay.at(i) + vec2(0.0, y * lay.cell.y);
            let sym = cell_of(c.sym);
            let special = c.sym >= CRYSTAL;
            let mut big = side * if special { 0.97 } else { 0.91 };
            let (mut turn, mut bright, mut dim) = (0.0f32, 0.0f32, 1.0f32);
            let breath = (t * 2.1 + i as f32 * 0.7).sin();
            quad(&mut under, uv(bit::SOFT), at + vec2(side * 0.03, side * 0.34), vec2(side * 0.95, side * 0.36), 0.0, ink(Color32::BLACK, 0.50));
            if let Some(since) = c.lit {
                let u = (clock - since) as f32;
                let soon = over((clock - self.bursts) as f32, -0.20, -0.05);
                big *= 1.0 + 0.14 * back(over(u, 0.0, 0.20)) - 0.05 * soon;
                turn = 0.07 * (u * 24.0).sin() * (1.0 - over(u, 0.1, 0.42));
                // (Roses are lit, but they don't burst: they're thrown, and they stay.)
                bright = 0.52 * (1.0 - over(u, 0.0, 0.20)) + if c.sym == ROSE { 0.0 } else { 0.72 * soon };
                bright *= white_;
                quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.8), 0.0, light(GLOWS[sym][1], 0.85 * white_ * over(u, 0.0, 0.12)));
            } else {
                dim = 1.0 - 0.58 * dusk;
            }
            if let Some(since) = c.struck {
                let u = (clock - since) as f32;
                big *= 1.0 + 0.45 * (1.0 - out(over(u, 0.0, 0.26)));
                bright = bright.max(1.0 - over(u, 0.02, 0.34));
            }
            let mut look = sym;
            if self.trembles.0 & (1 << i) != 0 {
                let u = (clock - self.trembles.1) as f32;
                if u >= 0.0 {
                    turn += 0.05 * over(u, 0.0, 0.3) * (u * 95.0).sin();
                    big *= 1.0 + 0.10 * over(u, 0.0, 0.35);
                    look = if u > 0.20 { CRACKED } else { sym };
                    dim = 1.0;
                    quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 2.0), 0.0, light(CREAM, 0.75 * over(u, 0.0, 0.3)));
                    quad(&mut under, uv(bit::RAYS), at, Vec2::splat(side * 2.0), t * 0.9, light(ICE, 0.7 * over(u, 0.1, 0.35)));
                }
            }
            match c.sym {
                CRYSTAL => {
                    quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.6), 0.0, light(ICE, (0.34 + 0.10 * breath) * dim));
                    quad(&mut under, uv(bit::RAYS), at, Vec2::splat(side * 1.55), t * 0.35 + i as f32, light(ICE, 0.32 * dim));
                    turn += 0.030 * (t * 1.7 + i as f32).sin();
                }
                ROSE => {
                    quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.75), 0.0, light(RED, (0.50 + 0.12 * breath) * dim));
                    quad(&mut under, uv(bit::RAYS), at, Vec2::splat(side * 1.6), t * 0.4 + i as f32, light(GLOWS[9][1], 0.30 * dim));
                }
                s if is_glass(s) => quad(&mut under, uv(bit::SOFT), at, Vec2::splat(side * 1.4), 0.0, light(GLOWS[10][0], (0.30 + 0.08 * breath) * dim)),
                _ => {}
            }
            let size = vec2(big * squash.x, big * squash.y);
            let at = at + vec2(0.0, big * (1.0 - squash.y) * 0.5);
            quad(&mut all, sixteenth(look), at, size, turn, if dim < 1.0 { Color32::from_gray((255.0 * dim) as u8) } else { Color32::WHITE });
            if is_glass(c.sym) {
                medals.push((at + Vec2::angled(turn - std::f32::consts::FRAC_PI_2) * size.y * 0.086, big * 0.128, (c.sym - GLASS) as usize, dim));
            }
            // Now and then one of them catches the light; crystal always has it somewhere.
            let gleam = ((now * 0.16 + hash(i as u64, 40) as f64).fract() as f32 - 0.93) / 0.07;
            if gleam > 0.0 && !lit {
                bright = bright.max(0.16 * (gleam * std::f32::consts::PI).sin());
            }
            if c.sym == CRYSTAL {
                let j = (t * 0.7 + hash(i as u64, 45) * 9.0).floor();
                let u = (t * 0.7 + hash(i as u64, 45) * 9.0).fract();
                let on = at + vec2(hash(j as u64, i as u64) - 0.5, hash(i as u64, j as u64 + 7) - 0.4) * side * 0.42;
                k_spark(&mut under, on, side * 0.42 * (u * std::f32::consts::PI).sin(), t, dim);
            }
            if bright > 0.0 {
                shines(&mut all, &mut whites, sixteenth(look), at, size, turn, bright);
            }
        }
        let ghosts_ = (4.0 / k.ghosts.len().max(1) as f32).sqrt().clamp(0.30, 1.0);
        for (at, sym, since) in &k.ghosts {
            let u = over((now - since) as f32, 0.0, 0.17);
            goes(&mut all, sixteenth(*sym), *at, Vec2::splat(side * 0.90 * (1.14 + 0.55 * out(u))), 0.0, ghosts_ * (1.0 - u));
        }
        for m in [under, all, whites] {
            if !m.is_empty() {
                clip.add(Shape::mesh(m));
            }
        }
        // The note each glass breaks at, on its medal, in that note's colour.
        for (at, r, n, dim) in medals {
            clip.circle_filled(at, r, mix(Color32::BLACK, tone(n), 0.35 + 0.65 * dim));
            clip.circle_stroke(at, r, Stroke::new((side * 0.018).max(1.0), mix(Color32::BLACK, GOLD, dim)));
            self.writes(k, &clip, SHORT[n], at, r * if n == 7 { 1.10 } else { 0.86 }, Some(mix(Color32::BLACK, Color32::WHITE, 0.4 + 0.6 * dim)), 1.0);
        }
        self.spot(k, &clip, lay, now);
        k.fx.draw(&clip, fx.id(), Layer::Board, now);
        self.curtains(k, &clip, lay, now);
        // The beam's shade on it all.
        let shade = Rect::from_min_size(ground.min, vec2(ground.width(), r.height() * 0.055));
        pic4(p, fx.id(), flat, shade, [ink(Color32::BLACK, 0.55), ink(Color32::BLACK, 0.55), Color32::TRANSPARENT, Color32::TRANSPARENT]);
    }

    /// The light that's on something, and how dark it is round it.
    fn spot(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        for (on, from, to) in &self.spots {
            let a = smooth((k.clock - from) as f32, 0.0, 0.18) * (1.0 - smooth((k.clock - to) as f32, 0.0, 0.22));
            if a <= 0.0 {
                continue;
            }
            let (x, foot, wide) = match on {
                On::Reel(c) => (lay.reels.left() + (*c as f32 + 0.5) * lay.cell.x, lay.reels.bottom(), lay.cell.x * 0.62),
                On::Place(i) => (lay.at(*i).x, lay.at(*i).y + lay.cell.y * 0.45, lay.cell.x * 0.55),
            };
            for (from, to) in [(lay.reels.left() - 20.0, x - lay.cell.x * 0.5), (x + lay.cell.x * 0.5, lay.reels.right() + 20.0)] {
                if to > from {
                    p.rect_filled(Rect::from_min_max(pos2(from, lay.reels.top() - 20.0), pos2(to, lay.reels.bottom() + 20.0)), 0.0, ink(NIGHT, 0.45 * a));
                }
            }
            let c = mix(CREAM, GOLD, 0.35);
            beam(p, &pos2(lay.reels.center().x + (x - lay.reels.center().x) * 0.7, lay.reels.top() - lay.cell.y), &pos2(x, foot), wide * 0.35, wide, c, (0.24 + 0.03 * (now as f32 * 9.0).sin()) * a);
            pic(p, fx.id(), uv(bit::SOFT), pos2(x, foot - lay.cell.y * 0.05), vec2(wide * 2.6, lay.cell.y * 0.7), 0.0, light(c, 0.38 * a));
        }
    }

    /// The curtains, each as far down as it is.
    fn curtains(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(red)) = (k.art.here("fx", How::AsItIs), k.art.here("curtain", How::AsItIs)) else { return };
        let (r, t, d) = (lay.reels, now as f32, smooth(self.deep, 0.0, 1.0));
        let blue = (d > 0.0).then(|| k.art.here("curtain2", How::AsItIs)).flatten();
        let flat = Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO);
        // (What hangs there throws a shadow on what's under it.)
        let feet: [f32; REELS] = std::array::from_fn(|c| r.top() + self.drapes[c].hid(k.clock).max(REST) * lay.cell.y);
        for (c, foot) in feet.iter().enumerate() {
            let x = r.left() + c as f32 * lay.cell.x;
            let shade = Rect::from_min_max(pos2(x, *foot - lay.cell.y * 0.10), pos2(x + lay.cell.x, *foot + lay.cell.y * 0.20));
            pic4(p, fx.id(), flat, shade, [ink(Color32::BLACK, 0.55), ink(Color32::BLACK, 0.55), Color32::TRANSPARENT, Color32::TRANSPARENT]);
        }
        let one = |tex: &egui::TextureHandle, a: f32| {
            let mut m = Mesh::with_texture(tex.id());
            for (c, foot) in feet.iter().enumerate() {
                let dr = &self.drapes[c];
                let wide = lay.cell.x * 1.05;
                let mid = r.left() + (c as f32 + 0.5) * lay.cell.x;
                let hem = wide * HEM;
                let long = r.height() + lay.cell.y * 0.5;
                let from = 0.5 * (c % 2) as f32 + 0.002;
                let place = |u: f32, y: f32, v: f32| {
                    // (The further from what it hangs on, the further it swings; and its foot's never quite still.)
                    let far = ((y - r.top()) / r.height()).clamp(0.0, 1.0);
                    let x = mid + (u - 0.5) * wide * (1.0 + 0.012 * far) + (dr.swing * far.powf(1.3) + 0.006 * far * (t * 1.1 + c as f32 * 1.7 + u * 2.0).sin()) * wide;
                    let y = y + wide * 0.010 * (u * 3.4 + t * 1.3 + c as f32 * 2.1).sin() * (y >= *foot - hem * 1.02) as u8 as f32 + dr.swings.abs().min(1.0) * wide * 0.02 * (u * 9.0 + t * 9.0).sin();
                    // (Darker up there, under the beam; and no two hang alike in the light.)
                    let g = lerp(0.62, 1.0, over((y - r.top()) / lay.cell.y, 0.0, 1.6)) * (0.95 + 0.05 * (c as f32 * 2.4).sin());
                    (pos2(x, y), pos2(from + u * 0.496, v), ink(Color32::from_gray((255.0 * g) as u8), a))
                };
                sheet(&mut m, 6, 8, |u, v| place(u, *foot - hem - long * (1.0 - v), v * BAND));
                sheet(&mut m, 6, 2, |u, v| place(u, *foot - hem * (1.0 - v), BAND + v * (1.0 - BAND) * 0.998));
            }
            p.add(Shape::mesh(m));
        };
        if d < 1.0 || blue.is_none() {
            one(&red, 1.0);
        }
        if let Some(b) = &blue {
            one(b, d);
        }
    }

    /// How far the scale's grown to twice its length.
    fn wide(&self) -> f32 {
        smooth(self.deep, 0.15, 0.85)
    }

    /// How far along the plaque a note is, in the frame's own dots. (Fifteen of them have to keep clear of its ends.)
    fn along(&self, i: f32) -> f32 {
        let (w, edge) = (self.wide(), 26.0);
        PLAQUE.left() + edge * w + (i + 0.5) * self.step(w, edge)
    }

    fn step(&self, w: f32, edge: f32) -> f32 {
        (PLAQUE.width() - 2.0 * edge * w) / lerp(8.0, 15.0, w)
    }

    /// What a note's worth as it's written on the plaque, and how high. (Fifteen of them would run into each other, each with its x: at the Gala only the one that counts has it. They go and come back between the two.)
    fn worth(&self, i: usize) -> (String, f32) {
        let (w, n) = (self.wide(), times(i as u8));
        (if w < 0.5 { format!("x{n}") } else { n.to_string() }, lerp(49.0, 42.0, w))
    }

    /// Where a note is, in the frame's own dots: the middle of its head.
    fn hangs(&self, i: f32, t: f32) -> Pos2 {
        let (w, x) = (self.wide(), self.along(i));
        pos2(x, lerp(250.0, 243.0, w) - i * lerp(18.0, 11.0, w) + wave(x, t))
    }

    /// The scale, and what each of its notes is worth.
    fn scale(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(bits), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("bits", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (t, w) = (now as f32, self.wide());
        let many = if w > 0.0 { 15 } else { 8 };
        let half = lerp(18.0, 11.0, w);
        let foot = lerp(250.0, 243.0, w);
        // (Something dark behind it: it hangs in front of all that gold.)
        pic(p, fx.id(), uv(bit::SOFT), on(lay, 1100.0, 150.0), vec2(2300.0, 470.0) * lay.k, 0.0, ink(NIGHT, 0.72));
        for l in 0..5 {
            let y = foot - (2.0 + 2.0 * l as f32) * half;
            let points: Vec<Pos2> = (0..=42).map(|j| 236.0 + j as f32 * 40.0).map(|x| on(lay, x, y + wave(x, t))).collect();
            p.add(Shape::line(points, Stroke::new((3.4 * lay.k).max(1.0), ink(GOLD, 0.80))));
        }
        let clef = lerp(262.0, 172.0, w);
        pic(p, bits.id(), sixteenth(CLEF), on(lay, 312.0, foot - 6.0 * half + wave(312.0, t)), Vec2::splat(clef * lay.k), 0.03 * (t * 0.9).sin(), Color32::WHITE);

        let mut m = Mesh::with_texture(bits.id());
        let size = lerp(148.0, 104.0, w) * lay.k;
        let since = (k.clock - self.climbed) as f32;
        for i in 0..many {
            let there = if i < 8 { 1.0 } else { over(w, 0.3 + 0.045 * (i - 8) as f32, 0.6 + 0.045 * (i - 8) as f32) };
            if there <= 0.0 {
                continue;
            }
            let head = self.hangs(i as f32, t);
            let is = i == self.note as usize;
            let sung = i <= self.note as usize;
            let pop = if is { 1.22 + 0.5 * (1.0 - back(over(since, 0.0, 0.32))) } else { 1.0 };
            // (A line of its own, for those that are off the five.)
            if i == 0 || (i >= 12 && i % 2 == 0) {
                let y = head.y;
                p.line_segment([on(lay, head.x - 34.0, y), on(lay, head.x + 34.0, y)], Stroke::new((3.4 * lay.k).max(1.0), ink(GOLD, 0.80 * there)));
            }
            if is {
                let at = on(lay, head.x + 6.0, head.y - size / lay.k * 0.22);
                pic(p, fx.id(), uv(bit::RAYS), at, Vec2::splat(size * 2.2), t * 0.5, light(GOLD, 0.65 + 0.35 * (1.0 - over(since, 0.0, 0.6))));
                pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(size * 1.9), 0.0, light(GOLD, 0.55 + 0.45 * (1.0 - over(since, 0.0, 0.6))));
            }
            let s = size * pop * there;
            // (Its head stays where it is, however big it's drawn.)
            let mid = on(lay, head.x, head.y) + vec2(0.17, -0.30) * s;
            quad(&mut m, sixteenth(if sung { NOTE } else { BRONZE }), mid, Vec2::splat(s), 0.0, ink(Color32::WHITE, there * if sung { 1.0 } else { 0.92 }));
        }
        p.add(Shape::mesh(m));

        // The glasses that wait for one of them stand under it, on the beam.
        let mut waits = [false; 8];
        for (i, c) in self.board.cells.iter().enumerate() {
            if !c.gone && is_glass(c.sym) && self.in_sight(i, k.clock) {
                waits[(c.sym - GLASS) as usize] = true;
            }
        }
        for (n, _) in waits.iter().enumerate().filter(|(_, w)| **w) {
            let x = self.hangs(n as f32, t).x + lerp(60.0, 36.0, w);
            let s = lerp(104.0, 78.0, w);
            let near = if n == self.note as usize + 1 { 0.5 + 0.5 * (t * 6.0).sin() } else { 0.0 };
            let at = on(lay, x, 290.0 - s * 0.5);
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(s * 1.5 * lay.k), 0.0, light(CREAM, 0.30 + 0.45 * near));
            pic(p, syms.id(), sixteenth(FLUTE), at, Vec2::splat(s * lay.k), 0.05 * near * (t * 40.0).sin(), Color32::WHITE);
            p.circle_filled(at - vec2(0.0, s * 0.086 * lay.k), s * 0.12 * lay.k, tone(n));
        }

        // What each is worth, on the plaque.
        for i in 0..many {
            let there = if i < 8 { 1.0 } else { over(w, 0.5, 0.9) };
            let x = self.along(i as f32);
            if there <= 0.0 || x > PLAQUE.right() {
                continue;
            }
            let sung = i < self.note as usize;
            if w < 0.5 {
                self.writes(k, p, SHORT[i], on(lay, x, 353.0), 26.0 * lay.k, Some(tone(i)), 1.0 - w * 2.0);
            }
            let (text, high) = self.worth(i);
            self.writes(k, p, &text, on(lay, x, lerp(410.0, 394.0, w)), high * lay.k, sung.then_some(Color32::from_rgb(196, 150, 104)), there * (2.0 * w - 1.0).abs());
        }
        // And the one that counts.
        let x = self.along(self.sung);
        let jump = 1.0 + 0.32 * (1.0 - back(over(since, 0.0, 0.34)));
        let mid = on(lay, x, 393.0);
        let r = Rect::from_center_size(mid, vec2(lerp(166.0, 116.0, w), 152.0) * lay.k * jump);
        let round = CornerRadius::same((22.0 * lay.k * jump).clamp(2.0, 80.0) as u8);
        pic(p, fx.id(), uv(bit::SOFT), mid + vec2(0.0, 10.0 * lay.k), r.size() * vec2(1.7, 1.6), 0.0, ink(Color32::BLACK, 0.55));
        p.rect_filled(r, round, mix(Color32::from_rgb(150, 14, 36), Color32::from_rgb(30, 44, 128), smooth(self.deep, 0.0, 1.0)));
        pic4(p, fx.id(), Rect::from_center_size(uv(bit::DOT).center(), Vec2::ZERO), Rect::from_min_max(r.min + r.size() * vec2(0.06, 0.06), pos2(r.right() - r.width() * 0.06, r.center().y)), [light(Color32::WHITE, 0.20), light(Color32::WHITE, 0.20), Color32::TRANSPARENT, Color32::TRANSPARENT]);
        p.rect_stroke(r, round, Stroke::new((6.0 * lay.k * jump).max(1.5), GOLD), StrokeKind::Inside);
        let text = format!("x{}", times(self.note));
        let high = (100.0 * lay.k * jump).min(r.width() * 0.80 / k.glyphs.wide(&text, 1.0));
        k.number(p, &text, mid, high, 1.0);
    }

    /// Something on her staff, or on a glass: as it's printed there, or in a colour of its own.
    #[allow(clippy::too_many_arguments)]
    fn writes(&self, k: &Kit, p: &Painter, text: &str, at: Pos2, high: f32, c: Option<Color32>, a: f32) {
        if let Some(t) = k.art.here("wine", if c.is_some() { How::White } else { How::AsItIs }) {
            self.wine.draw(p, &t, &text.to_uppercase().replace('X', "x"), at, high, 0.0, c.unwrap_or(Color32::WHITE).gamma_multiply(a));
        }
    }

    /// The lamps on the pillars.
    fn lights(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(fx), Some(bits)) = (k.art.here("fx", How::AsItIs), k.art.here("bits", How::AsItIs)) else { return };
        let (t, s) = (now as f32, 140.0 * lay.k);
        let blaze = (k.clock - self.blaze) as f32;
        let blazes = (0.0..2.3).contains(&blaze);
        let mut m = Mesh::with_texture(bits.id());
        let mut glows = Mesh::with_texture(fx.id());
        for i in 0..LAMPS {
            let at = lamp(lay, i);
            let lit = i < self.lamps as usize || blazes;
            let new = 1.0 - over((k.clock - self.lit[i]) as f32, 0.0, 0.7);
            let runs = if blazes { 0.5 + 0.5 * (blaze * 13.0 - (i / 2) as f32 * 1.2).sin() } else { 0.0 };
            quad(&mut glows, uv(bit::SOFT), at + vec2(0.0, s * 0.06), Vec2::splat(s * 1.25), 0.0, ink(Color32::BLACK, 0.45));
            if lit {
                let a = 0.52 + 0.05 * (t * (3.0 + hash(i as u64, 31)) + i as f32).sin() + 0.6 * new + 0.5 * runs;
                quad(&mut glows, uv(bit::SOFT), at, Vec2::splat(s * (2.3 + 0.9 * new + 0.6 * runs)), 0.0, light(CANDLE, a));
            }
            quad(&mut m, sixteenth(if lit { LIT } else { DARK }), at, Vec2::splat(s * (1.0 + 0.5 * new.powi(2) + 0.08 * runs)), 0.0, Color32::WHITE);
        }
        p.add(Shape::mesh(glows));
        p.add(Shape::mesh(m));
    }

    /// What's on the boards in front: the lamps or the songs, and how many ways there are.
    fn lip(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        if let Some(g) = &self.gala {
            let words = if g.last { "the last song" } else if g.left == 1 { "song left" } else { "songs left" };
            k.gauge(p, lay.meter, &if g.last { "1".to_string() } else { g.left.to_string() }, self.counted, if g.last { 1.0 } else { g.left as f32 / g.of.max(1) as f32 }, words, [Color32::from_rgb(38, 52, 140), Color32::from_rgb(104, 88, 214)], now);
        } else {
            let last = self.lit[(self.lamps as usize).saturating_sub(1).min(LAMPS - 1)];
            k.gauge(p, lay.meter, &self.lamps.to_string(), last, self.lamps as f32 / RULES.lamps as f32, &format!("of {LAMPS} to an encore"), [Color32::from_rgb(126, 24, 40), Color32::from_rgb(214, 128, 40)], now);
        }
        let (r, n) = (part(lay, WAYS_AT), self.ways.0);
        if n == 0 {
            // (Nobody knows yet: the curtains are down.)
            k.plate(p, r, "how many ways?");
        } else if let Some(on) = k.slab(p, r, 1.0) {
            let new = 1.0 - over((k.clock - self.ways.1) as f32, 0.0, 0.25);
            let (text, word, tall, gap) = (commas(n as u64), if n == 1 { "way" } else { "ways" }, on.height() * 0.44, on.height() * 0.20);
            let words = k.wide(word, tall);
            let high = (r.height() * 0.80).min((on.width() - on.height() * 0.3 - gap - words) / k.glyphs.wide(&text, 1.0).max(0.1));
            let wide = k.glyphs.wide(&text, high);
            let left = on.center().x - (wide + gap + words) / 2.0;
            k.number(p, &text, pos2(left + wide / 2.0, on.center().y), high * (1.0 + 0.16 * new), 1.0);
            k.painted(p, word, Rect::from_min_size(pos2(left + wide + gap, on.top()), vec2(words + 1.0, on.height())), tall, 1.0);
        }
    }

    /// What's in the air.
    fn in_the_air(&self, k: &Kit, p: &Painter) {
        let (Some(fx), Some(bits)) = (k.art.here("fx", How::AsItIs), k.art.here("bits", How::AsItIs)) else { return };
        let (mut m, mut glows) = (Mesh::with_texture(bits.id()), Mesh::with_texture(fx.id()));
        for f in &self.flies {
            let t = (k.clock - f.since) as f32;
            if t < 0.0 {
                continue;
            }
            let u = over(t, 0.0, f.long);
            let (at, a, big) = match f.to {
                Some((to, arch)) => {
                    let e = u * u * (3.0 - 2.0 * u);
                    let at = f.at + (to - f.at) * e - vec2(0.0, f.size * 2.2 * arch * (u * std::f32::consts::PI).sin());
                    let stays = f.cell == ROSEBUD;
                    (at, if stays { 1.0 - over(t, f.long * 0.92, f.long) } else { 1.0 - over(u, 0.90, 1.0) * 0.6 }, if f.cell == NOTE { 0.5 + 0.5 * over(u, 0.0, 0.25) } else { 1.0 })
                }
                None => (f.at + f.vel * t + vec2(0.0, 0.5 * f.fall * t * t), 1.0 - over(u, 0.65, 1.0), 1.0),
            };
            match f.cell {
                LIT => {
                    quad(&mut glows, uv(bit::SOFT), at, Vec2::splat(f.size * 2.4), 0.0, light(CANDLE, 0.9));
                    quad(&mut glows, uv(bit::SPARK), at, Vec2::splat(f.size * 2.0), t * 4.0, light(CREAM, 1.0));
                    continue;
                }
                NOTE => quad(&mut glows, uv(bit::SOFT), at, Vec2::splat(f.size * 1.7), 0.0, light(GOLD, 0.55 * a)),
                _ => {}
            }
            // (Glass turns over as it flies, and it's bright where it's flat on.)
            let flat = if f.to.is_none() && f.cell != ROSEBUD { 0.45 + 0.55 * (t * f.spin.abs() * 0.9 + f.turn).cos().abs() } else { 1.0 };
            quad(&mut m, sixteenth(f.cell), at, vec2(f.size, f.size * flat) * big, f.turn + f.spin * t, ink(Color32::WHITE, a));
        }
        for m in [glows, m] {
            if !m.is_empty() {
                p.add(Shape::mesh(m));
            }
        }
    }

    /// The chandelier, in the last song: down it comes, all its crystals lit, and up again.
    fn comes_down(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let (Some(since), Some(c), Some(fx)) = (self.chandelier, k.art.here("chandelier", How::AsItIs), k.art.here("fx", How::AsItIs)) else { return };
        let u = (k.clock - since) as f32;
        let down = back(over(u, 0.0, 0.70)) * (1.0 - smooth(u, 1.15, 1.70));
        if u > 1.75 || down <= 0.0 {
            return;
        }
        let clip = p.with_clip_rect(lay.reels.expand(12.0 * lay.k).intersect(p.clip_rect()));
        let tall = lay.reels.height() * 0.80;
        let size = vec2(tall * 1000.0 / 1470.0, tall);
        let mid = pos2(lay.reels.center().x, lay.reels.top() - tall * 0.62 + tall * 1.02 * down);
        let sway = 0.05 * (u * 5.0).sin() * (-2.0 * u).exp();
        let a = over(u, 0.55, 0.85);
        pic(&clip, fx.id(), uv(bit::RAYS), mid + vec2(0.0, tall * 0.10), Vec2::splat(tall * 2.1), now as f32 * 0.25, light(mix(ICE, CREAM, 0.5), 0.75 * a));
        pic(&clip, fx.id(), uv(bit::SOFT), mid + vec2(0.0, tall * 0.10), Vec2::splat(tall * 1.9), 0.0, light(ICE, 0.35 + 0.55 * a));
        pic(&clip, c.id(), WHOLE, mid, size, sway, Color32::WHITE);
        let mut m = Mesh::with_texture(fx.id());
        for i in 0..22u64 {
            let b = (0.5 + 0.5 * (now as f32 * (5.0 + 4.0 * hash(i, 51)) + i as f32 * 2.0).sin()) * (0.35 + 0.65 * a);
            let at = mid + vec2((hash(i, 52) - 0.5) * size.x * 0.82, (hash(i, 53) * 0.62 - 0.12) * size.y);
            quad(&mut m, uv(bit::SPARK), at, Vec2::splat(tall * (0.05 + 0.09 * hash(i, 54)) * b), 0.0, light(Color32::WHITE, b));
        }
        clip.add(Shape::mesh(m));
    }

    fn herself(&self, k: &Kit, p: &Painter, lay: &Lay, now: f64) {
        let Some(r) = lay.him else { return };
        let Some(fx) = k.art.here("fx", How::AsItIs) else { return };
        let (d, t) = (smooth(self.deep, 0.0, 1.0), now as f32);
        let foot = pos2(r.left() + r.width() * 0.47, r.bottom() - r.height() * 0.060);
        // (She stands in a light of her own.)
        beam(p, &pos2(foot.x + r.width() * 0.30, lay.area.top() - r.height() * 0.1), &foot, r.width() * 0.10, r.width() * 0.52, mix(CANDLE, MOONLIGHT, d), 0.16 + 0.02 * (t * 1.3).sin());
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(-r.width() * 0.03, r.height() * 0.04), r.size() * vec2(1.35, 1.05), 0.0, light(mix(CANDLE, MOONLIGHT, d), 0.24 + 0.03 * (t * 1.3).sin()));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(r.width() * 0.98, r.width() * 0.17), 0.0, ink(Color32::BLACK, 0.70));
        if k.actor.draws(p, r, now, Color32::WHITE) {
            return;
        }
        // (No film here: she stands still, but for her breath.)
        let Some(s) = k.art.here("him", How::AsItIs) else { return };
        let tall = r.height() * (1.0 + 0.006 * (t * 1.8).sin());
        pic(p, s.id(), WHOLE, pos2(r.center().x, r.bottom() - tall / 2.0), vec2(r.width(), tall), 0.0, Color32::WHITE);
    }
}

/// How the five lines wave.
fn wave(x: f32, t: f32) -> f32 {
    4.0 * (x * 0.0045 + t * 0.9).sin() + 2.0 * (x * 0.011 - t * 1.4).sin()
}

/// A small star on something that glitters.
fn k_spark(m: &mut Mesh, at: Pos2, size: f32, t: f32, a: f32) {
    if size > 1.0 {
        quad(m, uv(bit::SPARK), at, Vec2::splat(size), t * 0.3, light(Color32::WHITE, 0.9 * a));
    }
}

/// Light from up there: from half so wide to half so wide, soft at its sides.
fn beam(p: &Painter, from: &Pos2, to: &Pos2, narrow: f32, wide: f32, c: Color32, a: f32) {
    if a <= 0.0 {
        return;
    }
    let mut m = Mesh::default();
    let side = (*to - *from).normalized().rot90();
    for (at, half, a) in [(from, narrow, a), (to, wide, a * 0.35)] {
        for (x, a) in [(-1.0f32, 0.0f32), (-0.55, a * 0.75), (0.0, a), (0.55, a * 0.75), (1.0, 0.0)] {
            m.colored_vertex(*at + side * half * x, light(c, a));
        }
    }
    for i in 0..4u32 {
        m.add_triangle(i, i + 1, i + 5);
        m.add_triangle(i + 1, i + 6, i + 5);
    }
    p.add(Shape::mesh(m));
}

impl Scene for High {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/high/numbers.json"),
        titles: include_str!("../assets/high/titles.json"),
        plate: Some(SLAB),
        letters: Some(("letters", include_str!("../assets/high/letters.json"))),
        signs: include_str!("../assets/high/signs.json"),
        signed: &["HIGH C!", "LAST SONG", "THE GALA", "ENCORE!", "FULL HOUSE!"],
        gold: GOLD,
        night: NIGHT,
        lights: [GOLD, RED, Color32::from_rgb(255, 116, 178), MOONLIGHT, Color32::from_rgb(255, 232, 150)],
        sign: 2,
        asks: "Which aria will she sing? Each is worth the same.",
        home: "The Gala came to",
    };
    const CAST: Cast = Cast {
        film: "him",
        pieces: include_str!("../assets/high/him.json"),
        moods: &[Mood { stands: "stands1", into: &[None, Some("1to2")], sways: 0.0 }, Mood { stands: "stands2", into: &[Some("2to1"), None], sways: 0.0 }],
        acts: &[Act(&["sings1", "sings2"]), Act(&["cheers1", "cheers2"])],
        joy: Some(CHEERS),
    };

    fn new() -> High {
        // (Something to look at before the first spin: the curtains at all heights.)
        let open: Open = [2, 3, 4, 5, 4, 3];
        let show: Grid = std::array::from_fn(|i| match i {
            i if i % ROWS < ROWS - open[i / ROWS] as usize => HID,
            13 => CRYSTAL,
            22 => GLASS + 3,
            16 => ROSE,
            i => ((hash(i as u64, 6) * 8.0) as u8).min(7),
        });
        let mut board = Board::new(REELS, ROWS, |i| show[i]);
        board.cells.iter_mut().filter(|c| c.sym == HID).for_each(|c| *c = NOTHING);
        High {
            wine: Letters::read(include_str!("../assets/high/wine.json")),
            board,
            open,
            drapes: std::array::from_fn(|c| Drape { from: ROWS as f32, to: (ROWS - open[c] as usize) as f32, at: -10.0, long: 0.1, swing: 0.0, swings: 0.0 }),
            ways: (ways(&open), -10.0),
            note: 0,
            sung: 0.0,
            climbed: -10.0,
            high: false,
            lamps: 0,
            lit: [-10.0; LAMPS],
            blaze: -10.0,
            kept: (0, 0),
            encore: false,
            asked: None,
            gala: None,
            counted: -10.0,
            deep: 0.0,
            sang: false,
            breath: false,
            proud: false,
            wins: 0,
            trembles: (0, -10.0),
            spots: Vec::new(),
            chandelier: None,
            flies: Vec::new(),
            due: VecDeque::new(),
            chimes: 0,
            bursts: -10.0,
        }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::High(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        let lay = Lay::of(area, &PLACE);
        // (Between its other two boards.)
        Lay { along: [lay.meter.right(), part(&lay, WAYS_AT).left()], ..lay }
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let sheet = ((lay.side() * 1.15 * dots * 4.0) as u32).clamp(256, 2048);
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.06 * dots) as u32;
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, sheet),
            a.pic(ctx, "symbols", How::White, sheet / 2),
            a.pic(ctx, "bits", How::AsItIs, ((lay.side() * 0.72 * dots * 4.0) as u32).clamp(256, 1024)),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "curtain", How::AsItIs, ((lay.cell.x * 2.1 * dots) as u32).min(1100)),
            a.pic(ctx, "wine", How::AsItIs, ((49.0 / 64.0 * 1_024.0 * lay.k * dots) as u32).clamp(256, 1_024)),
            a.pic(ctx, "wine", How::White, ((49.0 / 64.0 * 1_024.0 * lay.k * dots) as u32).clamp(256, 1_024)),
            a.pic(ctx, "logo", How::AsItIs, ((lay.frame.width() * 0.6 * dots) as u32).min(1300)),
            a.pic(ctx, "ways", How::AsItIs, ((area.height() * 1.5 * dots) as u32).min(2280)),
            a.pic(ctx, "back", How::AsItIs, sky),
        ];
        // (The Gala's are there by the time they're seen.)
        if self.asked.is_some() || self.gala.is_some() || self.deep > 0.0 {
            a.pic(ctx, "night", How::AsItIs, sky.min(2_560));
            a.pic(ctx, "curtain2", How::AsItIs, ((lay.cell.x * 2.1 * dots) as u32).min(1100));
            a.pic(ctx, "chandelier", How::AsItIs, ((lay.reels.height() * 0.56 * dots) as u32).min(1000));
        }
        if k.actor.filmless() {
            a.pic(ctx, "him", How::AsItIs, ((area.height() * 0.6 * dots) as u32).min(720));
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, _spun: bool, house: &mut dyn House) {
        if self.gala.take().is_some() {
            house.music(Some("hall"));
            k.actor.feels(0);
        }
        self.due.clear();
        self.spots.clear();
        (self.asked, self.encore, self.high, self.chandelier, self.chimes) = (None, false, false, None, 0);
        (self.trembles, self.wins) = ((0, -10.0), 0);
        self.remembers(k);
        self.goes_to(0, k.clock);
        self.shuts(k.clock, house);
    }

    fn stays(&mut self, k: &mut Kit) {
        for c in 0..REELS {
            self.later(k.clock + c as f64 * 0.05, Due::Goes(c, (ROWS - self.open[c] as usize) as f32, 0.4));
        }
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        // (The curtains stay up, on what was sung last.)
        if self.gala.take().is_some() {
            house.music(Some("hall"));
            k.actor.feels(0);
            self.spots.clear();
            (self.asked, self.encore, self.high) = (None, false, false);
            self.remembers(k);
            self.goes_to(0, k.clock);
        } else if (k.kept, k.play) != self.kept {
            self.remembers(k);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        self.settles(k, now, lay, house);
        let side = lay.side();
        // (She draws breath as the last of the curtains goes up on something.)
        let sung = matches!(next.front(), Some(Beat::Wins { .. } | Beat::Breaks { .. }));
        match beat {
            Beat::Reels { grid, open } => {
                banked(k);
                k.fresh();
                k.counts_from(k.paid);
                if !self.encore {
                    self.goes_to(0, since);
                }
                self.chimes = 0;
                let shut = self.shuts(since, house);
                self.later(shut, Due::Puts(Box::new(*grid)));
                let by = self.opens(grid, open, shut + 0.05, !self.encore);
                (self.sang, self.breath) = (false, sung);
                (by - since) as f32 + if self.whole() { 0.85 } else { 0.05 }
            }
            Beat::Sings { left, last, grid, open } => {
                banked(k);
                k.fresh();
                k.counts_from(k.paid);
                self.chimes = 0;
                if let Some(g) = &mut self.gala {
                    (g.left, g.last) = (*left, *last);
                }
                self.counted = since;
                let shut = self.shuts(since, house);
                self.later(shut, Due::Puts(Box::new(*grid)));
                let mut from = shut + 0.05;
                if *last {
                    k.say("LAST SONG", lay.reels.center() + vec2(0.0, lay.reels.height() * 0.30), 0.95, GOLD);
                    house.sound(Sound { name: "last", loud: 1.0, pan: 0.0, cents: 0 });
                    self.chandelier = Some(shut);
                    from = shut + 1.20;
                }
                let by = self.opens(grid, open, from, false);
                (self.sang, self.breath) = (false, sung);
                (by - since) as f32 + if self.whole() { 0.85 } else { 0.05 }
            }
            Beat::Wins { at, note, .. } => {
                self.wins = *at;
                let first = *note >= HIGH_C && !self.high;
                let long = if first { 1.25 } else { 0.60 };
                self.bursts = since + long as f64;
                for i in each(*at) {
                    self.board.cells[i].lit = Some(since + (i / ROWS) as f64 * 0.022);
                }
                k.chain += 1;
                house.sound(Sound { name: "win", loud: 0.62, pan: 0.0, cents: climb(k.chain - 1) });
                self.sings(k, *note, *at, now, lay, house);
                if first {
                    self.high = true;
                    k.say("HIGH C!", lay.reels.center(), 1.15, GOLD);
                    k.fx.flash(now, CREAM, 0.35, 0.4);
                    k.fx.shake(now, 9.0, 0.7);
                    self.proud = true;
                    house.sound(Sound { name: "highc", loud: 1.0, pan: 0.0, cents: 0 });
                    self.petals(k, on(lay, 300.0, 1719.0), side, 12, 7.0);
                    self.petals(k, on(lay, 1920.0, 1719.0), side, 12, 7.0);
                }
                long
            }
            Beat::Climbs { note, grid, open } => {
                self.goes_to(*note, since);
                let more = (0..REELS).filter(|c| open[*c] > self.open[*c]).collect::<Vec<_>>();
                for c in &more {
                    let d = &mut self.drapes[*c];
                    *d = Drape { from: d.hid(since), to: (ROWS - open[*c] as usize) as f32, at: since + *c as f64 * 0.018, long: 0.34, ..*d };
                }
                if !more.is_empty() {
                    house.sound(Sound { name: "up", loud: 0.7, pan: 0.0, cents: 200 });
                }
                self.open = *open;
                self.ways = (ways(open), since);
                let long = self.board.falls(grid, since + 0.05);
                for (c, s) in self.board.cells.iter_mut().zip(grid) {
                    if *s == HID {
                        *c = NOTHING;
                    }
                }
                if !sung {
                    // (That's all of it. After her high C she'd like to hear them, once she's sung it to its end.)
                    if std::mem::take(&mut self.proud) {
                        k.actor.would(ASIDE, CHEERS, now + 1.0, 3.0, now);
                    }
                    return long + 0.12;
                }
                long
            }
            Beat::Breaks { at, hit, lamps, .. } => {
                self.trembles = (*at, since);
                let note = each(*at).map(|i| self.board.cells[i].sym.saturating_sub(GLASS)).max().unwrap_or(self.note);
                self.sings(k, note.max(self.note), *at, now, lay, house);
                house.sound(Sound { name: "ring", loud: 0.8, pan: 0.0, cents: SCALE[(note as usize).min(14)] });
                let (glasses, hits) = (each(*at).collect::<Vec<_>>(), each(*hit).collect::<Vec<_>>());
                for (j, g) in glasses.iter().enumerate() {
                    let its = hits.iter().skip(j).step_by(glasses.len()).copied().collect();
                    self.later(since + 0.42 + j as f64 * 0.12, Due::Shatters(*g, its, *lamps > 0));
                }
                0.42 + (glasses.len() - 1) as f32 * 0.12 + if *lamps > 0 { 0.50 } else { 0.38 }
            }
            Beat::Mood { at, note } => {
                // A light on it, and she goes up to its note.
                self.spots.push((On::Place(*at as usize), since, since + 0.95));
                house.sound(Sound { name: "hush", loud: 0.7, pan: 0.0, cents: 0 });
                for n in 1..=*note {
                    self.later(since + 0.22 + 0.62 * n as f64 / *note as f64, Due::Note(n));
                }
                self.breath = sung && !self.sang;
                0.98
            }
            Beat::Encore { lamps, note } => {
                banked(k);
                k.fresh();
                k.counts_from(k.paid);
                (self.encore, self.high, self.blaze) = (true, false, since);
                self.shuts(since, house);
                self.goes_to(0, since);
                k.say("ENCORE!", lay.reels.center(), 1.2, GOLD);
                house.sound(Sound { name: "encore", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.flash(now, CANDLE, 0.35, 0.5);
                k.fx.shake(now, 6.0, 0.6);
                for j in 0..9 {
                    self.later(since + 0.25 + j as f64 * 0.13, Due::Rose);
                }
                for n in 1..=*note {
                    self.later(since + 1.15 + 0.17 * n as f64, Due::Note(n));
                }
                self.later(since + 1.75, Due::Lamps(if k.cost > 0 { self.lamps } else { *lamps }));
                1.85
            }
            Beat::Roses { at } => {
                banked(k);
                0.45 + at.count_ones() as f32 * 0.26
            }
            Beat::Gala { hot, roses } => {
                banked(k);
                self.asked = Some((*hot, *roses));
                k.say("THE GALA", lay.reels.center(), 1.2, GOLD);
                house.sound(Sound { name: "gala", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.flash(now, RED, 0.30, 0.5);
                f32::INFINITY
            }
            Beat::Aria { spins, note, .. } => {
                self.shuts(since, house);
                (self.gala, self.counted, self.high) = (Some(Gala { left: *spins, of: *spins, last: false }), since, false);
                self.asked = None;
                k.cards_down();
                k.actor.feels(1);
                house.music(Some("gala"));
                house.sound(Sound { name: "moonrise", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.flash(now, MOONLIGHT, 0.45, 0.7);
                self.goes_to(0, since);
                for n in 1..=*note {
                    self.later(since + 0.95 + 0.12 * n as f64, Due::Note(n));
                }
                1.75
            }
            Beat::Thrown { at, .. } => {
                for (j, i) in each(*at).enumerate() {
                    let since = since + 0.10 + j as f64 * 0.16;
                    self.board.cells[i].struck = Some(since);
                    k.flights.push(Flight { from: lay.at(i), to: lay.meter.center(), since, long: 0.55, arch: 1.6, what: Flies::Symbol(ROSE as usize, 0.8) });
                    self.later(since + 0.55, Due::Song);
                    self.petals(k, lay.at(i), side, 7, 2.6);
                }
                house.sound(Sound { name: "thrown", loud: 0.9, pan: 0.0, cents: 0 });
                k.say(&format!("+{}", at.count_ones()), lay.meter.center() - vec2(0.0, lay.cell.y * 0.9), 0.75, GOLD);
                0.72 + at.count_ones() as f32 * 0.16
            }
            Beat::Over { won } => {
                banked(k);
                self.chandelier = None;
                if *won > 0 {
                    k.bows(CHEERS, 0.6, now);
                    house.sound(Sound { name: "bravo", loud: 0.9, pan: 0.0, cents: 0 });
                    for j in 0..7 {
                        self.later(since + 0.05 + j as f64 * 0.09, Due::Rose);
                    }
                }
                0.85
            }
            Beat::Most => {
                banked(k);
                k.paid = k.paid.min(RULES.most);
                k.counts(k.paid, 0.1);
                0.4
            }
        }
    }

    fn does(&self, _k: &Kit, beat: &Beat) -> Option<Cue> {
        match beat {
            // (The first of them waits for her breath. From then on it's one long note, or as many as she has the time for.)
            Beat::Wins { .. } | Beat::Breaks { .. } => Some(Cue { act: SINGS, after: 0.20, waited: if self.sang { 0.0 } else { BLINK } }),
            Beat::Encore { .. } => Some(Cue { act: CHEERS, after: 0.70, waited: MOMENT }),
            Beat::Gala { .. } => Some(Cue { act: CHEERS, after: 0.75, waited: MOMENT }),
            _ => None,
        }
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Reels { .. } | Beat::Sings { .. } => 1.2,
            Beat::Wins { .. } => 0.60,
            Beat::Climbs { .. } => 0.45,
            Beat::Breaks { .. } => 0.80,
            Beat::Mood { .. } => 0.98,
            Beat::Encore { .. } => 1.85,
            Beat::Roses { at } => 0.45 + at.count_ones() as f32 * 0.26,
            Beat::Gala { .. } => f32::INFINITY,
            Beat::Aria { .. } => 1.75,
            Beat::Thrown { at, .. } => 0.72 + at.count_ones() as f32 * 0.16,
            Beat::Over { .. } => 0.85,
            Beat::Most => 0.4,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, lay: &Lay, house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        let side = lay.side();
        match &d.beat {
            Beat::Reels { .. } | Beat::Sings { .. } => {
                // (Every curtain's all the way up.)
                if d.step == 0 && self.whole() && t >= d.long - 0.85 {
                    d.step = 1;
                    k.say("FULL HOUSE!", lay.reels.center(), 1.1, GOLD);
                    k.fx.flash(now, GOLD, 0.25, 0.4);
                    k.fx.shake(now, 6.0, 0.5);
                    house.sound(Sound { name: "house", loud: 1.0, pan: 0.0, cents: 0 });
                }
                // (She has her breath before the first note of it: that comes so much after what's next has begun.)
                t >= d.long && !(self.breath && k.next_waits(0.20, now))
            }
            Beat::Mood { .. } => t >= d.long && !(self.breath && k.next_waits(0.20, now)),
            Beat::Wins { wins, at, note, paid } => {
                let mid = middle(lay, *at);
                // What her note makes of it comes down from the plaque.
                if d.step == 0 && t >= 0.12 {
                    d.step = 1;
                    if *note > 0 {
                        k.flights.push(Flight { from: on(lay, self.along(*note as f32), 393.0), to: mid, since: k.clock, long: d.long - 0.34, arch: 0.2, what: Flies::Times(times(*note) as u32) });
                    }
                }
                if d.step == 1 && t >= d.long - 0.17 {
                    d.step = 2;
                    k.won += *paid;
                    let worth = *paid as f32 / 100.0;
                    k.say(&commas(k.chips(*paid)), mid, (0.78 + 0.07 * worth.max(1.0).ln()).min(1.25), GOLD);
                    k.counts(k.paid + k.won, 0.35);
                    for i in each(*at) {
                        let sym = cell_of(self.board.cells[i].sym);
                        self.board.cells[i] = NOTHING;
                        k.fx.smash(now, lay.at(i), side * 0.5, GLOWS[sym], 6);
                        k.ghosts.push((lay.at(i), sym, now));
                    }
                    let reels = wins.iter().map(|w| w.reels).max().unwrap_or(3);
                    k.fx.shake(now, 1.5 + *note as f32 * 0.8 + worth.sqrt().min(8.0) * 0.5, 0.24);
                    house.sound(Sound { name: "burst", loud: 0.85, pan: 0.0, cents: climb(k.chain - 1) / 2 });
                    if worth >= 5.0 || reels == 6 {
                        k.fx.flash(now, GOLD, 0.14, 0.25);
                        house.sound(Sound { name: "slam", loud: 0.7, pan: 0.0, cents: 0 });
                    }
                }
                t >= d.long
            }
            Beat::Roses { at } => {
                let n = (t / 0.26) as u32;
                while d.step <= n && d.step < at.count_ones() {
                    if let Some(i) = each(*at).nth(d.step as usize) {
                        self.board.cells[i].lit = Some(k.clock);
                        k.fx.add(Bit { at: lay.at(i), size: (side * 0.6, side * 2.6), born: now, life: 0.5, cell: bit::RING, c: RED, layer: Layer::Over, ..Default::default() });
                        k.fx.sparks(now, lay.at(i), 18, side * 6.0, side * 0.18, GOLD, 0.7, Layer::Over);
                        self.petals(k, lay.at(i), side, 9, 3.2);
                        house.sound(Sound { name: "rose", loud: 1.0, pan: 0.0, cents: climb(d.step as usize + 1) });
                    }
                    d.step += 1;
                }
                t >= d.long
            }
            Beat::Encore { .. } => k.called_out(t, d.long, now),
            Beat::Gala { .. } => {
                if d.step == 0 && k.called_out(t, 0.95, now) {
                    d.step = 1;
                    k.asks();
                }
                // (It's over once it's picked, and what comes of that has come.)
                k.answered() && more
            }
            _ => t >= d.long,
        }
    }

    fn steps(&mut self, k: &mut Kit, dt: f32, now: f64, lay: &Lay, house: &mut dyn House) {
        let clock = k.clock;
        while self.due.front().is_some_and(|d| d.0 <= clock) {
            let Some((at, what)) = self.due.pop_front() else { break };
            self.happens(k, at, what, now, lay, house);
        }
        if k.still && (k.kept, k.play) != self.kept && self.gala.is_none() && self.asked.is_none() && self.due.is_empty() {
            self.remembers(k);
        }
        let want = if self.gala.is_some() { 1.0 } else { 0.0 };
        self.deep += (want - self.deep) * (1.0 - (-2.6 * dt).exp());
        if (want - self.deep).abs() < 0.002 {
            self.deep = want;
        }
        self.sung += (self.note as f32 - self.sung) * (1.0 - (-13.0 * dt).exp());
        // Every curtain swings by how fast it goes, each to a side of its own.
        for (c, d) in self.drapes.iter_mut().enumerate() {
            let fast = ((d.hid(clock) - d.hid(clock - 0.016)) / 0.016).clamp(-26.0, 26.0) * if c % 2 == 0 { 1.0 } else { -1.0 };
            for _ in 0..2 {
                let dt = (dt * 0.5).min(0.02);
                d.swings += (-120.0 * d.swing - 6.5 * d.swings + fast * 0.42) * dt;
                d.swing += d.swings * dt;
            }
        }
        self.flies.retain(|f| ((clock - f.since) as f32) < f.long);
        self.spots.retain(|s| clock < s.2 + 0.25);
        if self.chandelier.is_some_and(|c| clock - c > 1.8) {
            self.chandelier = None;
        }
        // What's landed is heard, and seen to.
        let l = self.board.lands(clock);
        let side = lay.side();
        let mut heard = 0;
        for i in l.cells {
            let (s, pan) = (self.board.cells[i].sym, (i / ROWS) as f32 / 5.0 * 0.8 - 0.4);
            if heard < 2 {
                house.sound(Sound { name: "land", loud: 0.42, pan, cents: (i / ROWS) as i32 * 50 });
                heard += 1;
            }
            if s == ROSE {
                let n = self.board.cells.iter().filter(|c| c.sym == ROSE && c.landed && !c.gone).count();
                house.sound(Sound { name: "rose", loud: 0.95, pan, cents: climb(n.saturating_sub(1)) });
                k.fx.add(Bit { at: lay.at(i), size: (side * 0.5, side * 2.1), born: now, life: 0.5, cell: bit::RING, c: RED, a: 0.95, layer: Layer::Board, ..Default::default() });
                k.fx.sparks(now, lay.at(i), 14, side * 4.0, side * 0.16, GOLD, 0.6, Layer::Board);
                self.petals(k, lay.at(i), side, 6, 1.8);
            } else if is_glass(s) {
                house.sound(Sound { name: "clink", loud: 0.7, pan, cents: SCALE[(s - GLASS) as usize] });
                k.fx.add(Bit { at: lay.at(i), size: (side * 0.4, side * 1.5), born: now, life: 0.4, cell: bit::RING, c: CREAM, a: 0.6, layer: Layer::Board, ..Default::default() });
            }
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, _house: &mut dyn House) {
        self.backdrop(k, p, lay, hall, now);
        self.reels(k, p, lay, now);
        self.comes_down(k, p, lay, now);
        if let Some(f) = k.art.here("frame", How::AsItIs) {
            pic(p, f.id(), WHOLE, lay.frame.center(), lay.frame.size(), 0.0, mix(Color32::WHITE, Color32::from_rgb(196, 206, 255), smooth(self.deep, 0.0, 1.0)));
        }
        self.lights(k, p, lay, now);
        self.scale(k, p, lay, now);
        // Its name, over her.
        k.logo(p, lay, vec2(1_300.0, 921.0), lay.frame.right() - 60.0 * lay.k, PLACE.top / PLACE.him.y + 0.016, now);
        self.herself(k, p, lay, now);
        self.lip(k, p, lay, now);
        self.in_the_air(k, p);
        self.snows(k, p, lay.area, now, 30..38, smooth(self.deep, 0.0, 1.0));
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        if let Some(t) = k.art.here("ways", How::AsItIs) {
            let size = fits(vec2(760.0, 760.0), vec2(r.width() * 0.90, r.height() * 0.54));
            let at = pos2(r.center().x, r.top() + r.height() * 0.325 + 2.0 * (now as f32 * 1.4 + way as f32).sin() * s);
            pic(p, t.id(), Rect::from_min_size(pos2(way as f32 / 3.0, 0.0), vec2(1.0 / 3.0, 1.0)), at, size * (1.0 + 0.03 * hot), 0.0, ink(Color32::WHITE, a));
        }
        let (z, soft) = (s.max(0.55), Color32::from_rgb(244, 222, 214));
        let (twice, roses) = self.asked.unwrap_or((false, 3));
        let aria = ARIAS[way];
        let from = format!("From {} on, so ×{} and up", NOTES[aria.note as usize], times(aria.note));
        k.way(p, r, z, aria.name, &format!("{} songs", aria.with(roses)), if twice { "Two notes up at every win" } else { SAYS[way] }, &from, soft, a, house);
        // How wild it is: as many stars of three.
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            for j in 0..3 {
                let at = pos2(r.center().x + (j as f32 - 1.0) * 40.0 * z, r.top() + r.height() * 0.925);
                let on = j <= way;
                pic(p, t.id(), sixteenth(ROSE as usize), at, Vec2::splat(36.0 * z), 0.0, ink(if on { Color32::WHITE } else { Color32::from_gray(80) }, a));
            }
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            pic(p, t.id(), sixteenth(14), r.center(), fits(vec2(512.0, 512.0), r.size()), 0.03 * (now * 1.7).sin(), ink(Color32::WHITE, a));
        }
    }

    fn seated(&self) -> bool {
        self.gala.is_some()
    }

    fn music(&self) -> &'static str {
        if self.gala.is_some() { "gala" } else { "hall" }
    }

    fn badge(&self, way: u8) -> usize {
        // (A glass; the encore's lamp; the Gala's programme; and a star for opening night.)
        match way {
            1 => FLUTE,
            2 => SHELL,
            3 => PROGRAMME,
            4 => STAR,
            _ => 0,
        }
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "Every win takes her a note higher.",
            "Her note multiplies the next win.",
            "A glass breaks at its own note.",
            "Ten glasses broken, and she sings an encore.",
            "An encore always wins.",
            "Three roses, and it's the Gala.",
            "The higher the curtains, the more ways.",
            "She has paid for every glass.",
            "Somebody keeps that old piano in tune.",
        ]
    }
}

impl High {
    /// Every curtain's all the way up.
    fn whole(&self) -> bool {
        self.open.iter().all(|h| *h as usize == ROWS)
    }
}

const _: () = assert!(GLASS as usize == FLUTE && RULES.lamps as usize == LAMPS);

#[cfg(test)]
mod tests {
    use super::*;

    /// What each note is worth keeps clear of what the next one is, and of the plaque's ends: every evening, and at the Gala. (There the last six of them were one long word.)
    #[test]
    fn the_scale_can_be_read() {
        let mut s = High::new();
        for (deep, many) in [(0.0, 8), (1.0, 15)] {
            s.deep = deep;
            let ends: Vec<(f32, f32)> = (0..many)
                .map(|i| {
                    let ((text, high), x) = (s.worth(i), s.along(i as f32));
                    let half = s.wine.wide(&text, high) / 2.0;
                    (x - half, x + half)
                })
                .collect();
            assert!(ends[0].0 > PLAQUE.left() + 20.0 && ends[many - 1].1 < PLAQUE.right() - 20.0, "{ends:?}");
            assert!(ends.windows(2).all(|e| e[1].0 - e[0].1 > 16.0), "{ends:?}");
        }
    }
}
