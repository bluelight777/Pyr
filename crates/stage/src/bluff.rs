//! Pyr Sevens, as it's seen (0.18): a slot machine that's somebody. B1-UFF's mouth is its window, with three real drums turning in it; his eyes watch them stop, the plate on his chin says what's been won,
//! his right arm is the lever, and he's wearing the hat because it's his birthday.
//!
//! What it has in common with the other machines is in `kit.rs`. What's here is its own: the drums, and what's printed on them, bent round them, that run to exactly where they're told; the claw that bangs
//! on him for a nudge; the siren that goes off when he was bluffing; the table before him and who comes to it, one for every seven: the other machines' hosts, each with a hat on and a straight face; and
//! the party, where they fold to him one after another, till the last candle's out.

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

use egui::epaint::Vertex;
use egui::{Color32, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureId, Vec2, pos2, vec2};
use pyr_poker::casino::show::Beats;
use pyr_poker::casino::show::bluff::{BAR1, BAR3, BELL, BIG, Beat, GUESTS, HIGH, PHOENIX, REELS, RULES, SEATS, SEVEN, SIREN as CAUGHT, STOPS, on_line, phoenix_wins, picture, unpack};

use crate::actor::{Act, Cast, Mood};
use crate::art::How;
use crate::brush::{WHOLE, back, cover, ink, light, mix, out, over, pic, quad, ribbon, smooth};
use crate::files::kept;
use crate::fx::{Bit, Layer, bit, uv};
use crate::kit::{MOMENT, Cue, Doing, Grip, Kit, Lay, Look, Scene, climb, fits, hash, on_card, says_on, sixteenth};
use crate::num::{Letters, Rolls, commas};
use crate::{House, Sound};

/// The game's files, by name (the pictures; its film and its sounds are the house's to play).
pub fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fx" => kept("fx.webp"),
        "symbols" => kept("bluff/symbols.webp"),
        "blurs" => kept("bluff/blurs.webp"),
        "faces" => kept("bluff/faces.webp"),
        "faceblurs" => kept("bluff/faceblurs.webp"),
        "guests" => kept("bluff/guests.webp"),
        "laughs" => kept("bluff/laughs.webp"),
        "parts" => kept("bluff/parts.webp"),
        "table" => kept("bluff/table.webp"),
        "plate" => kept("bluff/plate.webp"),
        "letters" => kept("bluff/letters.webp"),
        "gilt" => kept("bluff/gilt.webp"),
        // (The same two once more, for where they're bigger: on his chin, and on the cards.)
        "capitals" => kept("bluff/letters.webp"),
        "plaque" => kept("bluff/plate.webp"),
        "numbers" => kept("bluff/numbers.webp"),
        "titles" => kept("bluff/titles.webp"),
        "signs" => kept("bluff/signs.webp"),
        "frame" => kept("bluff/frame.webp"),
        "logo" => kept("bluff/logo.webp"),
        "back" => kept("bluff/back.webp"),
        "night" => kept("bluff/night.webp"),
        "him" => kept("bluff/him.webp"),
        _ => return None,
    })
}

/// Its film: the phoenix on its perch.
pub fn film(name: &str) -> Option<&'static [u8]> {
    (name == "him").then_some(kept("bluff/him.mp4"))
}

include!("../assets/bluff/sounds.rs");
include!("../assets/bluff/pieces.rs");

const GOLD: Color32 = Color32::from_rgb(255, 208, 104);
const NIGHT: Color32 = Color32::from_rgb(26, 12, 22);
const RED: Color32 = Color32::from_rgb(255, 40, 28);
const EMBER: Color32 = Color32::from_rgb(255, 132, 40);
const CREAM: Color32 = Color32::from_rgb(255, 244, 226);
const PAPER: Color32 = Color32::from_rgb(252, 245, 229);
const PRINT: Color32 = Color32::from_rgb(150, 118, 84);
const ENAMEL: Color32 = Color32::from_rgb(74, 16, 16);
const BRASS: Color32 = Color32::from_rgb(214, 168, 84);
const SMOKE: Color32 = Color32::from_rgb(190, 184, 184);

/// What's thrown in the air at a birthday.
const CONFETTI: [Color32; 6] = [
    Color32::from_rgb(226, 52, 52),
    Color32::from_rgb(250, 196, 60),
    Color32::from_rgb(54, 178, 172),
    Color32::from_rgb(110, 84, 206),
    Color32::from_rgb(246, 238, 220),
    Color32::from_rgb(240, 112, 156),
];

/// The page as it was drawn, in points; and how much of that's width there has to be with nothing beside him.
const PAGE: Vec2 = Vec2 { x: 1288.0, y: 905.0 };
const ALONE: f32 = 985.0;

/// His head's picture, in its dots: how big it is, the window in it, the plate on his chin, from where to where it's tin (without his ears), and how far down his chin is.
const HEAD: Vec2 = Vec2 { x: 2304.0, y: 1493.0 };
const WINDOW: Rect = Rect { min: Pos2 { x: 309.0, y: 469.0 }, max: Pos2 { x: 1996.0, y: 1175.0 } };
const PLAQUE: Rect = Rect { min: Pos2 { x: 728.0, y: 1272.0 }, max: Pos2 { x: 1585.0, y: 1412.0 } };
const TIN: (f32, f32) = (102.0, 2196.0);
const CHIN: f32 = 1468.0;
/// Where his eyes are on it, his siren's foot, his hat's, the lever's hub, and the lever's ball from there as it stands; the lamps over the drums; and how wide each of those is.
const EYES: [Pos2; 2] = [Pos2 { x: 712.0, y: 14.0 }, Pos2 { x: 1586.0, y: 14.0 }];
const LAMP: Pos2 = Pos2 { x: 1149.0, y: 92.0 };
const HAT_AT: Pos2 = Pos2 { x: 2060.0, y: 186.0 };
const HUB_AT: Pos2 = Pos2 { x: 2274.0, y: 736.0 };
const BALL_AT: Vec2 = Vec2 { x: 232.0, y: 404.0 };
const HOLDS: f32 = 358.0;
const WIDE: Wide = Wide { eye: 506.0, pupil: 256.0, siren: 330.0, hat: 262.0, hub: 270.0, ball: 156.0, rod: 50.0, claw: 256.0, hose: 100.0, holds: Vec2 { x: 236.0, y: 66.0 } };
struct Wide {
    eye: f32,
    pupil: f32,
    siren: f32,
    hat: f32,
    hub: f32,
    ball: f32,
    rod: f32,
    claw: f32,
    hose: f32,
    holds: Vec2,
}
/// How big a dot of it is on the page as it was drawn, and how much smaller he is at the party (he makes room for his cake).
const DOT: f32 = 0.3486;
const LEANS: f32 = 0.06;

/// His left hand, from the head's upper left corner, in the head's dots: as it hangs there, as it's raised, where it hits him, and how it comes off; and how it's turned (0: up).
const RESTS: (Vec2, f32) = (Vec2 { x: -70.0, y: 1080.0 }, 0.10);
const RAISED: (Vec2, f32) = (Vec2 { x: -110.0, y: -40.0 }, 0.50);
const STRIKES: (Vec2, f32) = (Vec2 { x: 118.0, y: 70.0 }, 1.75);
/// How long after he's begun to he hits himself; and how long before that his hand's on its way up already: as the last drum stands, and it's a near thing.
const HITS: f64 = 0.30;
const RISES: f64 = 0.39;
/// His head's on a spring, and his hat's on one of its own: how hard each of them pulls, and how soon it's still. (He bobs two and a half times a second: a tin head any quicker than that shivers.)
const NODS: (f32, f32) = (240.0, 11.5);
const HATS: (f32, f32) = (150.0, 6.5);

/// The drums: how much of one there is to be seen each way from the line (62 degrees), from one picture on it to the next (46 of them), and how many of those go by in a second.
const ROUND: f32 = 1.0821;
const STEP: f32 = 0.8029;
const SPEED: f64 = 22.0;
/// How long after the lever's been pulled the first one stands, at the earliest, and how long after that the next one does.
const FIRST: f64 = 0.78;
const NEXT: f64 = 0.25;
/// How many pictures there are on one of the party's.
const FACES: usize = 144;

/// What there is in the sheet besides what pays, which comes first by its number: his siren, and what's there when nobody is.
const LAMP_LIT: usize = 9;
#[cfg(test)]
const SOCKS: usize = 10;
const POTATO: usize = 11;
const CAKES: usize = 14;
const BALLOON: usize = 15;

/// The signs, by what they say.
const SIGNS: [&str; 15] = [
    "NUDGE!",
    "HOLD!",
    "BLUFF DETECTED!",
    "THE PARTY!",
    "HIGH ROLLERS!",
    "THE WHOLE TABLE!",
    "DOUBLED!",
    "PHOENIX JACKPOT!",
    "ONCE MORE!",
    "EVERYBODY'S HERE!",
    "I FOLD!",
    "SOCKS AGAIN!",
    "POTATO!",
    "A BRICK!",
    "LIGHTS OUT!",
];

/// What he says himself, and when each syllable of it comes (seconds): his lamp and his jaw go with it.
const SAID: [(&str, &[f32]); 8] = [
    ("bluff", &[0.17, 0.52, 0.71, 0.99]),
    ("nobluff", &[0.12, 0.55, 0.93, 1.12, 1.43]),
    ("birthday", &[0.03, 0.25, 0.56, 0.88, 1.21]),
    ("iwin", &[0.03, 0.39]),
    ("socks", &[0.15, 0.55, 0.68]),
    ("potato", &[0.10, 0.27, 0.52]),
    ("brick", &[0.03, 0.30]),
    ("ow", &[0.03]),
];

/// Who they are, seat by seat: what's cut into the brass before them.
const NAMES: [&str; 18] = [
    "ZEUS", "THOR", "FROSTBEARD", "MINER", "MOLE", "GOLEM", "WITCH", "DIVA", "FREYA", "GARY", "EMBER", "RONIN", "LAMPLIGHTER", "GRINDER", "PHARAOH", "ASTRONAUT", "BANDIT", "LOKI",
];

/// Which of them play at the casino's tables as well, by the key they have there: whoever runs it may take them out (0.18.1).
const KEYS: [&str; NAMES.len()] = ["", "", "viking", "", "", "golem", "witch", "diva", "", "shark", "dragon", "ronin", "lamplighter", "grinder", "pharaoh", "astronaut", "bandit", ""];

/// Who of all eighteen comes to a seat, as the first, the second or the third who may.
type Comes = [[usize; 3]; SEATS];

/// Who comes, with some of them taken out of the casino: whoever always did, while they're in; for one who's out another of those who may sit there; and to a seat whose own are all out somebody from
/// the seat that has the most left, who's here then and not there. So nobody's ever at the table twice.
fn comes(away: &[&str]) -> Comes {
    let first = |seat: usize| GUESTS[..seat].iter().map(|n| *n as usize).sum::<usize>();
    let mut own: [Vec<usize>; SEATS] = std::array::from_fn(|s| (first(s)..first(s) + GUESTS[s] as usize).filter(|n| !away.contains(&KEYS[*n])).collect());
    for seat in 0..SEATS {
        if own[seat].is_empty()
            && let Some(from) = (0..SEATS).filter(|i| own[*i].len() > 1).max_by_key(|i| (own[*i].len(), SEATS - i))
        {
            let who = own[from].pop();
            own[seat].extend(who);
        }
    }
    std::array::from_fn(|s| {
        std::array::from_fn(|i| {
            let me = first(s) + i.min(GUESTS[s] as usize - 1);
            if own[s].is_empty() || own[s].contains(&me) { me } else { own[s][i % own[s].len()] }
        })
    })
}

/// How the drums stand before the first spin: nothing's won, and nobody comes.
const SHOW: [u8; REELS] = [12, 20, 16];

/// Whoever's `who` at that seat (1 is the first who may sit there), of all eighteen.
fn whose(comes: &Comes, seat: usize, who: u8) -> usize {
    comes[seat][(who.max(1) as usize - 1).min(2)]
}

// ---------------------------------------------------------------------- where everything is

/// What's beside him: the logo, the phoenix (all of its picture), and the plate that says what it's worth.
#[derive(Clone, Copy, Debug)]
struct Side {
    logo: Rect,
    bird: Rect,
    plate: Rect,
}

/// Where everything is on a page.
#[derive(Clone, Copy, Debug)]
struct Room {
    /// A point of the page as it was drawn.
    u: f32,
    /// All of his head's picture.
    head: Rect,
    side: Option<Side>,
    /// How far down the table's far edge begins, its felt, and its near edge (that goes on to the page's foot).
    rail: f32,
    felt: f32,
    near: f32,
    /// The first seat's middle, how far on the next one is, and how wide the picture of whoever sits there is.
    first: f32,
    apart: f32,
    wide: f32,
    /// The cake's foot, when there's one, and how wide it is.
    cake: Pos2,
    iced: f32,
}

impl Room {
    fn of(area: Rect, lean: f32, nod: Vec2) -> Room {
        let (w, h) = (area.width(), area.height());
        let beside = w >= h * 1.22;
        let own = if beside { PAGE.x } else { ALONE };
        let u = (w / own).min(h / PAGE.y);
        let at = |x: f32, y: f32| pos2(area.left() + x * u, area.bottom() - (PAGE.y - y) * u);
        let (spare, more) = (w / u - own, h / u - PAGE.y);
        // (A wider page: he stands nearer its middle. A higher one: he's further up.)
        let f = DOT * (1.0 - LEANS * lean);
        let x = 470.0 + 24.0 * lean + spare * if beside { 0.40 } else { 0.5 };
        let head = Rect::from_min_size(at(x - (TIN.0 + TIN.1) / 2.0 * f, 641.0 - more * 0.40 - CHIN * f) + nod * u, HEAD * f * u);
        let side = beside.then(|| {
            let x = 1102.0 + spare * 0.70;
            let logo = Rect::from_center_size(at(x, 128.0 - more * 0.45), vec2(300.0, 228.2) * u);
            // (Whoever has the highest hat on is under the plate, even as they hop about laughing.)
            Side { logo, bird: Rect::from_min_size(at(x - 320.0, 140.0), Vec2::splat(640.0 * u)), plate: Rect::from_center_size(at(x, 591.0), vec2(272.0, 80.0) * u) }
        });
        // The seven of them: from the page's left edge at the most to where the app's button stands up into it, for whoever's the furthest right has a name too.
        let span = (crate::beside_the_button(area) - area.left()) / u;
        let most = if span > 1167.0 { (span - 177.0) / 6.0 } else { span / 7.073 };
        let apart = if beside { 176.0 * (w / u / PAGE.x).clamp(1.0, 1.2) } else { 176.0 }.min(most) * u;
        let small = (apart / (165.0 * u)).min(1.0);
        let first = (area.center().x - 3.0 * apart).min(area.left() + (span - 80.0 * small) * u - 6.0 * apart);
        let near = area.bottom() - (39.0 * u).max(20.0);
        let felt = near - 35.0 * u;
        let cake = pos2((head.left() + TIN.0 * f * u - 74.0 * u).max(area.left() + 74.0 * u), head.top() + 268.0 * u);
        Room { u, head, side, rail: felt - 15.0 * u, felt, near, first, apart, wide: 196.0 * u * small, cake, iced: 140.0 * u }
    }

    /// How big a dot of his head's picture is, and where one is.
    fn f(&self) -> f32 {
        self.head.width() / HEAD.x
    }

    fn on(&self, at: Pos2) -> Pos2 {
        self.head.min + at.to_vec2() * self.f()
    }

    /// The middle of a seat.
    fn seat(&self, i: usize) -> f32 {
        self.first + self.apart * i as f32
    }

    /// Where his lever's ball is, that far down, and how much bigger it looks: it comes nearer on its way.
    fn ball(&self, down: f32) -> (Pos2, f32) {
        let (s, c) = (down * SWINGS).sin_cos();
        (self.on(HUB_AT) + vec2(BALL_AT.x + 30.0 * s, -BALL_AT.y * c) * self.f(), 1.0 + 0.30 * s.max(0.0))
    }

    /// What's cut into brass before that seat.
    fn named(&self, i: usize, foot: f32) -> Rect {
        let high = (foot - self.near) * 0.80;
        Rect::from_center_size(pos2(self.seat(i), self.near + (foot - self.near) * 0.5), vec2((high * 4.6).min(self.apart * 0.94), high))
    }

    /// Where the faces of those who sit there are.
    fn face(&self, i: usize) -> Pos2 {
        pos2(self.seat(i), self.rail - self.wide * 0.52)
    }

    /// The same for the kit: the window's its reels, in three rows of which the middle one is the line.
    fn lay(&self, area: Rect) -> Lay {
        let on = |q: Rect| Rect::from_min_max(self.on(q.min), self.on(q.max));
        let reels = on(WINDOW);
        let sum = on(PLAQUE);
        Lay {
            area,
            frame: self.head,
            reels,
            cell: reels.size() / 3.0,
            rows: 3,
            him: self.side.map(|s| s.bird),
            // (What's won has to fit on the plate on his chin.)
            k: self.f() * 0.74,
            sum: sum.center(),
            meter: self.side.map_or(sum, |s| s.plate),
            // (Between the plate's two screws.)
            along: [sum.left() + 30.0 * self.f(), sum.right() - 30.0 * self.f()],
        }
    }
}

// ---------------------------------------------------------------------- the drums

/// How a drum turns.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Go {
    Stands,
    /// It's been turning since then, from there; which way (1: down, as they should).
    Turns { from: f64, since: f64, way: f64 },
    /// It's to stand still then, and slows down for so long before it.
    Ends { at: f64, slow: f64, way: f64 },
    /// It drops a notch.
    Drops { since: f64 },
}

/// A drum: which of its pictures is to be on the line when it stands (as it turns that's less and less: what's over the line comes down to it), and how it comes there.
#[derive(Clone, Copy, Debug)]
struct Drum {
    stop: f64,
    go: Go,
}

/// How many pictures go by in the last so many seconds before a drum stands still.
fn passes(left: f64, slow: f64) -> f64 {
    const CRAWL: f64 = 3.4;
    let last = left.min(slow);
    let slowly = if slow > 0.0 { CRAWL * last + (SPEED - CRAWL) * last * last / (2.0 * slow) } else { 0.0 };
    slowly + SPEED * (left - last)
}

/// How far past its place it is, so long after it's been stopped: there and back a few times.
fn rocks(t: f64, much: f64) -> f64 {
    much * (-11.0 * t).exp() * (30.0 * t).sin()
}

impl Drum {
    fn at(&self, clock: f64) -> f64 {
        match self.go {
            Go::Stands => self.stop,
            Go::Turns { from, since, way } => {
                // (It gives a little the other way first, as the lever lets go of it.)
                let t = (clock - since).max(0.0);
                let gives = 0.13 * ((t / 0.11).min(1.0) * std::f64::consts::PI).sin();
                let t = (t - 0.05).max(0.0);
                let ran = if t < 0.16 { SPEED * t * t / 0.32 } else { SPEED * (t - 0.08) };
                from + way * (gives - ran)
            }
            Go::Ends { at, slow, way } if clock < at => self.stop + way * passes(at - clock, slow),
            Go::Ends { at, slow, way } => self.stop - way * rocks(clock - at, if slow > 0.0 { 0.06 } else { 0.13 }),
            Go::Drops { since } => {
                let t = (clock - since).max(0.0);
                self.stop + (1.0 - (t / 0.12).min(1.0).powi(2)) - if t > 0.12 { rocks(t - 0.12, 0.10) } else { 0.0 }
            }
        }
    }

    /// How many pictures go by in a second, just now.
    fn fast(&self, clock: f64) -> f32 {
        ((self.at(clock) - self.at(clock - 0.01)) / 0.01).abs() as f32
    }

    fn turns(&mut self, clock: f64, way: f64) {
        self.go = Go::Turns { from: self.at(clock), since: clock, way };
    }

    fn turning(&self, clock: f64) -> bool {
        match self.go {
            Go::Turns { .. } => true,
            Go::Ends { at, .. } => clock < at,
            _ => false,
        }
    }

    /// It's to stand still at that picture, then. What's on it goes on from where it is just now, by as much as can be seen: which picture that is can't, as fast as it turns; how far down it is can. So it
    /// takes a few hundredths longer, by the part of a picture that's left over. When it'll be there.
    fn ends(&mut self, clock: f64, stop: u8, at: f64, slow: f64, way: f64) -> f64 {
        let at = at.max(clock + slow + 0.02);
        let over = (way * (self.at(clock) - stop as f64) - passes(at - clock, slow)).rem_euclid(1.0);
        let at = at + over / SPEED;
        (self.stop, self.go) = (stop as f64, Go::Ends { at, slow, way });
        at
    }

    fn drops(&mut self, clock: f64, stop: u8) {
        (self.stop, self.go) = (stop as f64, Go::Drops { since: clock });
    }
}

/// What's on the drums at the party, all the way round: everybody's face as often as the rules have it, the sirens, and what's there when nobody is. Always the same way.
fn faces() -> Vec<u8> {
    let own = RULES.face[0] as usize;
    let empty = FACES - own * SEATS - RULES.siren as usize;
    let mut all: Vec<u8> = (0..own * SEATS).map(|i| (i / own) as u8).chain((0..RULES.siren).map(|_| CAUGHT)).chain((0..empty).map(|i| CAUGHT + 1 + (i % 3) as u8)).collect();
    for i in (1..all.len()).rev() {
        all.swap(i, ((hash(i as u64, 77) * (i + 1) as f32) as usize).min(i));
    }
    all
}

// ---------------------------------------------------------------------- who and what there is

/// Somebody at the table.
#[derive(Clone, Copy, Debug)]
struct Seat {
    /// Who (none: 0), since when; and since when they're on their way out.
    who: u8,
    came: f64,
    gone: Option<f64>,
    /// They've folded; and they've stopped keeping a straight face, till then.
    folds: Option<f64>,
    laughs: Option<(f64, f64)>,
    /// What they have in front of them, in hundredths of the bet, and since when.
    pile: u64,
    piled: f64,
}

const NOBODY: Seat = Seat { who: 0, came: -10.0, gone: None, folds: None, laughs: None, pile: 0, piled: -10.0 };

/// The party, as it goes.
#[derive(Clone, Copy, Debug)]
struct Party {
    big: u8,
    /// How many candles there are, how many of them burn; since when each does, and since when each is out.
    all: usize,
    burn: usize,
    lit: [f64; 3],
    outs: [f64; 3],
    /// How many pulls there have been.
    pulls: usize,
    /// Everybody's folded at least once.
    whole: bool,
}

/// What comes a little later than what it comes of.
#[derive(Clone, Copy, Debug)]
enum Due {
    /// That drum's told where to stop, and when; for how long it slows down before that, and which way it turns.
    Ends(usize, u8, f64, f64, f64),
    /// It stands.
    Stands(usize),
    /// He's hit himself, and that one drops a notch.
    Drops(usize, u8),
    /// They all go backwards; and they all stand at once.
    Whirls([u8; REELS], f64),
    Slams,
    /// Somebody's come.
    Sits(usize, u8),
    /// What somebody has in front of them.
    Piles(usize, u64),
    /// A candle burns; one's out.
    Lights(usize),
    Blows(usize),
    /// It's called out: which of the signs.
    Calls(usize),
    /// Everybody laughs for so long.
    Laughs(f32),
    /// All of them again, with straight faces.
    Again([u32; SEATS]),
    /// What's been won so far is on his chin.
    Counts,
    /// A seven that's come to stand on the line rings.
    Rings(usize),
    /// Something to be heard: what, how loud, from where, how much higher.
    Plays(&'static str, f32, f32, i32),
    /// He says something: what, how loud, how much higher.
    Says(&'static str, f32, i32),
}

/// A seven on its way to a chair.
#[derive(Clone, Copy, Debug)]
struct Toss {
    drum: usize,
    seat: usize,
    since: f64,
}

/// Somebody's chips on their way to him, and the sum of them.
#[derive(Clone, Debug)]
struct Stack {
    seat: usize,
    since: f64,
    text: String,
    times: u32,
}

/// Paper in the air, that turns over and over as it falls.
#[derive(Clone, Copy, Debug)]
struct Paper {
    at: Pos2,
    vel: Vec2,
    born: f64,
    life: f32,
    big: f32,
    turn: f32,
    spin: f32,
    flips: f32,
    c: Color32,
}

/// How long a seven's in the air, and somebody's chips.
const TOSS: f32 = 0.44;
const PAYS: f32 = 0.62;

pub struct Bluff {
    cut: Letters,
    drums: [Drum; REELS],
    /// How they stand, as the rules have it; and at the party, whose face is on the line of each.
    stops: [u8; REELS],
    shown: [u8; REELS],
    /// The party's drums are on, and what's on them.
    faced: bool,
    faces: Vec<u8>,
    /// When the lever was last pulled; whether something hangs on the drum that still turns, since when, and how much that would be.
    pulled: f64,
    /// Since when he's pulling it himself, and how it goes if he isn't.
    levered: f64,
    arm: Arm,
    waits: Option<(f64, f32)>,
    /// What pays, since when: a bit for each drum.
    lit: Option<(u8, f64)>,
    held: [Option<f64>; REELS],
    /// He hits himself, since then; and his siren's on, since then.
    bangs: f64,
    /// (How often he's banged on himself.)
    bonks: u32,
    siren: Option<f64>,
    /// What he's saying, since when, and how much of a syllable there is of it just now.
    said: Option<(f64, &'static [f32])>,
    speaks: f32,
    seats: [Seat; SEATS],
    /// Who comes to each of them, by who's in the casino's cast just now.
    comes: Comes,
    kept: (u64, u8),
    /// How many have come in this spin.
    arrived: usize,
    tosses: Vec<Toss>,
    stacks: Vec<Stack>,
    folds: Vec<(usize, f64)>,
    party: Option<Party>,
    /// How it begins is being asked: how big it is.
    asked: Option<u8>,
    /// The phoenix is what was won, since then.
    risen: Option<f64>,
    /// How dark it goes for a moment, since then.
    dips: f64,
    /// How much of a night it is, how far he's leaned over for the cake, and how much there is of the balloons (everybody brings a friend).
    deep: f32,
    lean: f32,
    tied: f32,
    /// How far he's off his place, and how fast he's moving; the same of his hat, turned.
    nod: Vec2,
    nods: Vec2,
    hat: f32,
    hats: f32,
    /// Where he looks (-1 to 1 each way), what he looks at till then, and how far his lids are: from above, from below.
    gaze: Vec2,
    look: Option<(Pos2, f64)>,
    lids: [f32; 2],
    blink: f64,
    glad: f64,
    sad: f64,
    /// Till when there are sevens in his eyes.
    dazzled: f64,
    /// His left hand: where, and how it's turned; and how fast that goes.
    hand: (Vec2, f32),
    hands: (Vec2, f32),
    /// What the phoenix is worth, as it's shown, and for which bet.
    pool: (Rolls, u64),
    /// Where the pointer is, and since when it's been there.
    mouse: Option<(Pos2, f64)>,
    papers: Vec<Paper>,
    strewn: f64,
    due: VecDeque<(f64, Due)>,
}

/// How his lever goes: he pulls it himself, somebody's got hold of it and it's that far down (0 to 1), or it's been let go of since then, from there.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Arm {
    Own,
    Held(f32),
    Goes(f32, f64),
}

/// How far round it goes, and how far down it has to be for him to take it for a pull.
const SWINGS: f32 = 2.05;
const TAKEN: f32 = 0.45;

/// How far down it is with its ball that much lower than where it stands (in parts of how high it stands over its hub).
fn reaches(low: f32) -> f32 {
    (1.0 - low.max(0.0)).clamp(SWINGS.cos(), 1.0).acos() / SWINGS
}

/// A step on the way there: it sets off gently and comes to rest gently, and never goes past it.
fn glides(at: &mut f32, speed: &mut f32, to: f32, fast: f32, dt: f32) {
    let (off, fades) = (*at - to, (-fast * dt).exp());
    let on = (*speed + fast * off) * dt;
    *at = to + (off + on) * fades;
    *speed = (*speed - fast * on) * fades;
}

/// From 0 to 1, how much of the light there is on a drum that far round from its line.
fn shade(turn: f32) -> f32 {
    0.18 + 0.82 * (turn * 1.20).cos().max(0.0)
}

/// Where a piece is in their picture, and how big it is if it's so wide.
fn piece_uv(q: [f32; 4]) -> Rect {
    Rect::from_min_size(pos2(q[0] / PARTS.0, q[1] / PARTS.1), vec2(q[2] / PARTS.0, q[3] / PARTS.1))
}
fn sized(q: [f32; 4], wide: f32) -> Vec2 {
    vec2(wide, wide * q[3] / q[2])
}
fn piece(m: &mut Mesh, q: [f32; 4], at: Pos2, wide: f32, turn: f32, c: Color32) {
    quad(m, piece_uv(q), at, sized(q, wide), turn, c);
}

/// One of the eighteen in a sheet of them.
fn guest_uv(i: usize) -> Rect {
    Rect::from_min_size(pos2((i % 6) as f32 / 6.0, (i / 6) as f32 / 3.0), vec2(1.0 / 6.0, 1.0 / 3.0)).shrink(0.0004)
}

/// A thing turned about somewhere that isn't its middle: where its middle is, if that's so far from there.
fn turned(about: Pos2, by: Vec2, turn: f32) -> Pos2 {
    let (s, c) = turn.sin_cos();
    about + vec2(by.x * c - by.y * s, by.x * s + by.y * c)
}

/// From one colour at the top to another at the bottom.
fn fade(p: &Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = Mesh::default();
    for (at, c) in [(r.left_top(), top), (r.right_top(), top), (r.right_bottom(), bottom), (r.left_bottom(), bottom)] {
        m.colored_vertex(at, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

/// What a candle has on it: broad and blue at its foot, white-hot in its middle, and never still.
fn flame(p: &Painter, fx: TextureId, foot: Pos2, high: f32, t: f32, own: f32, a: f32) {
    let lick = 1.0 + 0.08 * (t * 13.0 + own).sin() + 0.06 * (t * 21.0 + own * 2.0).sin();
    let sway = 0.13 * (t * 2.7 + own * 1.7).sin() + 0.06 * (t * 7.9 + own).sin();
    let high = high * lick;
    pic(p, fx, uv(bit::SOFT), foot - vec2(0.0, high * 0.45), Vec2::splat(high * 4.4), 0.0, light(EMBER, 0.36 * a * lick));
    let mut m = Mesh::default();
    const ROWS: usize = 12;
    for j in 0..=ROWS {
        let s = j as f32 / ROWS as f32;
        let wide = high * 0.27 * (PI * s.powf(0.60)).sin().max(0.0).powf(0.85);
        let mid = foot + vec2(sway * high * s * s, -high * s);
        let (rim, heart) = (mix(EMBER, Color32::from_rgb(255, 92, 22), s), mix(Color32::from_rgb(255, 214, 120), Color32::from_rgb(255, 248, 214), over(s, 0.10, 0.45)));
        for (x, c) in [(-1.0, ink(rim, 0.0)), (-0.72, ink(rim, 0.92 * a)), (0.0, ink(heart, a)), (0.72, ink(rim, 0.92 * a)), (1.0, ink(rim, 0.0))] {
            m.colored_vertex(mid + vec2(x * wide, 0.0), c);
        }
        if j > 0 {
            for i in 0..4 {
                let q = ((j - 1) * 5 + i) as u32;
                m.add_triangle(q, q + 1, q + 5);
                m.add_triangle(q + 1, q + 6, q + 5);
            }
        }
    }
    p.add(Shape::mesh(m));
}

/// Two that are alike on the first two drums, and what a third of them would be worth waiting for: how long the third one takes longer, and how long it slows down.
fn worth_waiting(l: [u8; REELS]) -> Option<(f64, f64, f32)> {
    let kind = match (l[0], l[1]) {
        (a, b) if a == b => a,
        (PHOENIX, b) if b != SEVEN => b,
        (a, PHOENIX) if a != SEVEN => a,
        (a, b) if (BAR3..=BAR1).contains(&a) && (BAR3..=BAR1).contains(&b) => return Some((0.24, 0.20, 0.25)),
        _ => return None,
    };
    match kind {
        SEVEN => Some((1.10, 0.90, 0.9)),
        PHOENIX => Some((1.60, 1.20, 1.0)),
        BELL..=BAR1 => Some((0.42, 0.36, 0.4)),
        _ => None,
    }
}

/// How long his siren goes, how long it takes a guest to come up behind the table and to go again, and how long two red cards are in the air.
const SIRENS: f64 = 2.3;
const COMES: f32 = 0.50;
const GOES: f32 = 0.42;
const THROWN: f32 = 0.34;

/// Where a bulb burns in each of the two pictures behind him, and where the mirror ball is in the second (in parts of their width and height).
const BULBS: [&[(f32, f32)]; 2] = [
    &[
        (0.4526, 0.1998),
        (0.1668, 0.1905),
        (0.4046, 0.1812),
        (0.5484, 0.1991),
        (0.4997, 0.2042),
        (0.7581, 0.2069),
        (0.3607, 0.1486),
        (0.2809, 0.1905),
        (0.2430, 0.2076),
        (0.8337, 0.1882),
        (0.6406, 0.1488),
        (0.5958, 0.1801),
        (0.2047, 0.2046),
        (0.1327, 0.1562),
        (0.8681, 0.1560),
        (0.7177, 0.1914),
        (0.7970, 0.2056),
        (0.3202, 0.1588),
        (0.4668, 0.2718),
        (0.4331, 0.2588),
        (0.6799, 0.1597),
        (0.5681, 0.2593),
        (0.5984, 0.2389),
        (0.5344, 0.2718),
        (0.4017, 0.2382),
    ],
    &[
        (0.4689, 0.1720),
        (0.7272, 0.1662),
        (0.8888, 0.0419),
        (0.1074, 0.0366),
        (0.6779, 0.1852),
        (0.4353, 0.1773),
        (0.6359, 0.1905),
        (0.2171, 0.1347),
        (0.2694, 0.1632),
        (0.3178, 0.1806),
        (0.5973, 0.1870),
        (0.5626, 0.1769),
        (0.1628, 0.0919),
        (0.4000, 0.1852),
        (0.5322, 0.1627),
        (0.3616, 0.1877),
        (0.7786, 0.1375),
        (0.8328, 0.1016),
        (0.4193, 0.2562),
        (0.4444, 0.2238),
        (0.5620, 0.2269),
        (0.3932, 0.2833),
        (0.6793, 0.3262),
        (0.3685, 0.3037),
        (0.5875, 0.2586),
        (0.3247, 0.3259),
        (0.6361, 0.3049),
        (0.6116, 0.2845),
    ],
];
const MIRRORS: (f32, f32) = (0.5, 0.281);

/// How much wider than its cell what's printed on a drum is (a single bar's a low one).
const PRINTS: [f32; 13] = [1.0, 1.0, 1.0, 1.10, 1.34, 1.0, 1.0, 1.0, 1.06, 0.98, 0.94, 0.94, 0.98];

/// What's cut into the plate on his chin while there's no sum on it.
const SAYS: [&str; 7] = ["IT'S MY BIRTHDAY", "MAKE A WISH", "STRAIGHT FACE", "YOU GOT ME!", "HOLD ON", "STEADY", "WHO FOLDS?"];

/// Where a drum's middle is on the page, and from where a sound of it comes; and of a seat.
fn drum_at(reels: Rect, i: usize) -> Pos2 {
    pos2(reels.left() + reels.width() * (i as f32 + 0.5) / REELS as f32, reels.center().y)
}
fn pan(i: usize) -> f32 {
    i as f32 * 0.25 - 0.25
}
fn seat_pan(i: usize) -> f32 {
    i as f32 * 0.2 - 0.6
}

/// What this spin's won is worth to it, before what comes next.
fn banked(k: &mut Kit) {
    if k.won > 0 {
        let won = k.won;
        k.banks(won, 0.2);
    }
}

/// What each guest has in front of them, on the average, in hundredths of the bet: with that many candles, at that kind of party.
fn mean(big: usize, way: usize) -> u64 {
    let all: u64 = RULES.often.iter().map(|w| *w as u64).sum();
    let sum: u64 = RULES.stacks.iter().zip(RULES.often).map(|(s, w)| *s as u64 * w as u64).sum();
    sum * RULES.scale[big.min(2)][way.min(2)] as u64 / all / 10_000
}

/// Somewhere on the page, all of it shaken: the frame as the kit has it, what's before him by as much, what's beside him as the hall is.
impl Room {
    fn shaken(mut self, frame: Rect, off: Vec2, hall: Vec2) -> Room {
        self.head = frame;
        self.cake += off;
        (self.rail, self.felt, self.near) = (self.rail + off.y, self.felt + off.y, self.near + off.y);
        self.first += off.x;
        self.side = self.side.map(|s| Side { logo: s.logo, bird: s.bird.translate(hall), plate: s.plate.translate(hall) });
        self
    }
}

/// A brass plate with a screw at each end, as long as it has to be.
fn brass(p: &Painter, tex: TextureId, r: Rect, c: Color32) {
    let ends = (r.height() * 0.675).min(r.width() * 0.4);
    let mut m = Mesh::with_texture(tex);
    for (x0, x1, u0, u1) in [(r.left(), r.left() + ends, 0.0, 0.108), (r.left() + ends, r.right() - ends, 0.108, 0.892), (r.right() - ends, r.right(), 0.892, 1.0)] {
        let own = Rect::from_min_max(pos2(x0, r.top()), pos2(x1, r.bottom()));
        quad(&mut m, Rect::from_min_max(pos2(u0, 0.0), pos2(u1, 1.0)), own.center(), own.size(), 0.0, c);
    }
    p.add(Shape::mesh(m));
}

/// A round piece out of a picture: `half` as far each way from its middle there, `r` here.
fn round(m: &mut Mesh, uv: Rect, at: Pos2, r: Vec2, c: Color32) {
    const N: u32 = 36;
    let first = m.vertices.len() as u32;
    m.vertices.push(Vertex { pos: at, uv: uv.center(), color: c });
    for i in 0..=N {
        let (s, k) = (i as f32 / N as f32 * TAU).sin_cos();
        m.vertices.push(Vertex { pos: at + vec2(k, s) * r, uv: uv.center() + vec2(k, s) * uv.size() / 2.0, color: c });
        if i > 0 {
            m.indices.extend_from_slice(&[first, first + i, first + i + 1]);
        }
    }
}

/// A piece of what's printed round a drum: how far round its middle is, how much of the drum it goes round, how wide it is, and where the drum is (its middle, and how far round it goes from there).
fn bent(m: &mut Mesh, uv: Rect, mid: f32, arc: f32, wide: f32, at: Pos2, r: f32, c: impl Fn(f32) -> Color32) {
    const FAR: f32 = 1.42;
    if mid.abs() - arc / 2.0 > FAR {
        return;
    }
    let n = (arc / 0.10).ceil().max(2.0) as u32;
    let first = m.vertices.len() as u32;
    for j in 0..=n {
        let s = j as f32 / n as f32;
        let turn = (mid + (s - 0.5) * arc).clamp(-FAR, FAR);
        let (half, y) = (wide / 2.0 * (0.93 + 0.07 * turn.cos()), at.y + r * turn.sin());
        for (x, u) in [(at.x - half, uv.left()), (at.x + half, uv.right())] {
            m.vertices.push(Vertex { pos: pos2(x, y), uv: pos2(u, uv.top() + uv.height() * s), color: c(turn) });
        }
        if j > 0 {
            let k = first + 2 * (j - 1);
            m.indices.extend_from_slice(&[k, k + 1, k + 3, k, k + 3, k + 2]);
        }
    }
}

/// A hose from one place to another, through two that pull at it, with its ribs as big as they are however long it is; the part of it from there to there.
fn hose(m: &mut Mesh, way: [Pos2; 4], wide: f32, part: (f32, f32), c: impl Fn(f32) -> Color32) {
    const N: usize = 56;
    let at = |t: f32| {
        let s = 1.0 - t;
        (way[0].to_vec2() * (s * s * s) + way[1].to_vec2() * (3.0 * s * s * t) + way[2].to_vec2() * (3.0 * s * t * t) + way[3].to_vec2() * (t * t * t)).to_pos2()
    };
    let all: Vec<Pos2> = (0..=N).map(|i| at(i as f32 / N as f32)).collect();
    let mut far = vec![0.0f32];
    for w in all.windows(2) {
        far.push(far[far.len() - 1] + (w[1] - w[0]).length());
    }
    let long = far[N].max(1.0);
    let there = |s: f32| {
        let s = s.clamp(0.0, long);
        let i = far.partition_point(|f| *f < s).clamp(1, N);
        all[i - 1] + (all[i] - all[i - 1]) * ((s - far[i - 1]) / (far[i] - far[i - 1]).max(1e-4)).clamp(0.0, 1.0)
    };
    let uv = piece_uv(HOSE);
    let ribs = (long / (wide * HOSE[3] / HOSE[2])).round().max(1.0) as usize;
    const EACH: usize = 3;
    let whole = (ribs * EACH) as f32;
    for i in 0..ribs * EACH {
        let mid = (i as f32 + 0.5) / whole;
        if mid < part.0 || mid > part.1 {
            continue;
        }
        let first = m.vertices.len() as u32;
        for (j, v) in [(i, i % EACH), (i + 1, i % EACH + 1)] {
            let s = long * j as f32 / whole;
            let along = (there(s + 2.0) - there(s - 2.0)).normalized();
            let aside = vec2(-along.y, along.x) * wide / 2.0;
            for (pos, u) in [(there(s) - aside, uv.left()), (there(s) + aside, uv.right())] {
                m.vertices.push(Vertex { pos, uv: pos2(u, uv.top() + uv.height() * v as f32 / EACH as f32), color: c(j as f32 / whole) });
            }
        }
        m.indices.extend_from_slice(&[first, first + 1, first + 3, first, first + 3, first + 2]);
    }
}

/// A cake on its stand, and the candles on it: how much each of them burns, and since when it's been out.
#[allow(clippy::too_many_arguments)]
fn cake(p: &Painter, parts: TextureId, fx: TextureId, foot: Pos2, wide: f32, candles: &[(f32, f32)], t: f32, a: f32) {
    let size = sized(CAKE, wide);
    let mut m = Mesh::with_texture(parts);
    piece(&mut m, CAKE, foot - vec2(0.0, size.y / 2.0), wide, 0.0, ink(Color32::WHITE, a));
    for i in 0..candles.len() {
        let at = wick(foot, wide, candles.len(), i);
        let own = sized(CANDLE, wide * 0.115);
        piece(&mut m, CANDLE, at + vec2(0.0, own.y * 0.48), own.x, 0.0, ink(Color32::WHITE, a));
    }
    p.add(Shape::mesh(m));
    for (i, (burns, _)) in candles.iter().enumerate().filter(|(_, c)| c.0 > 0.01) {
        flame(p, fx, wick(foot, wide, candles.len(), i) + vec2(0.0, wide * 0.010), wide * 0.20 * burns, t, i as f32 * 2.1, a * burns.min(1.0));
    }
}

/// Where the wick of one of its candles is, of so many.
fn wick(foot: Pos2, wide: f32, of: usize, i: usize) -> Pos2 {
    let off = i as f32 - (of as f32 - 1.0) / 2.0;
    // (The one in the middle stands a little nearer.)
    let near = if of == 3 && i == 1 { 0.022 } else { 0.0 };
    foot + vec2(off * 0.185, -0.908 - 0.325 + near) * wide
}

impl Bluff {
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

    /// Where everything is, as he stands just now.
    fn room(&self, area: Rect) -> Room {
        Room::of(area, self.lean, self.nod)
    }

    #[cfg(test)]
    pub(crate) fn seen(&self) -> u64 {
        pyr_poker::casino::show::bluff::pack(self.seats.map(|s| if s.gone.is_none() { s.who } else { 0 }))
    }

    /// Who's at the table, as it's kept for me. (Those who aren't there yet come in, one after another.)
    fn remembers(&mut self, k: &Kit) {
        self.kept = (k.kept, k.play);
        for (i, who) in unpack(k.kept).into_iter().enumerate() {
            let s = &mut self.seats[i];
            if s.who == who && s.gone.is_none() {
                *s = Seat { who, came: s.came, ..NOBODY };
            } else if who > 0 {
                *s = Seat { who, came: k.clock + 0.07 * i as f64, ..NOBODY };
            } else if s.who > 0 && s.gone.is_none() {
                s.gone = Some(k.clock + 0.05 * i as f64);
            }
        }
    }

    /// The lever's pulled, and his drums turn.
    fn pulls(&mut self, clock: f64, house: &mut dyn House) {
        self.pulled = clock;
        for d in &mut self.drums {
            d.turns(clock + 0.08, 1.0);
        }
        self.nods += vec2(22.0, 25.0);
        house.sound(Sound { name: "runs", loud: 0.85, pan: 0.0, cents: 0 });
        // (Somebody's just done it for him, or has hold of it: it only springs back.)
        match self.arm {
            Arm::Goes(from, since) if from >= TAKEN && clock - since < 0.4 => {}
            Arm::Held(from) => self.arm = Arm::Goes(from, clock),
            _ => {
                (self.arm, self.levered) = (Arm::Own, clock);
                house.sound(Sound { name: "pull", loud: 0.95, pan: 0.25, cents: 0 });
            }
        }
    }

    /// How far down his lever is.
    fn down(&self, clock: f64) -> f32 {
        let t = (clock - self.levered) as f32;
        let own = smooth(t, 0.0, 0.22) * (1.0 - back(over(t, 0.34, 0.86)));
        let hand = match self.arm {
            Arm::Own => 0.0,
            Arm::Held(much) => much,
            Arm::Goes(from, since) => from * (1.0 - back(over((clock - since) as f32, 0.0, 0.44))),
        };
        if own.abs() > hand.abs() { own } else { hand }
    }

    /// Whether whoever that is on a drum folds, or it's his siren. (Somebody who's folded already is nobody.)
    fn counts(&self, v: u8) -> bool {
        v == CAUGHT || v < CAUGHT && self.seats[v as usize].folds.is_none()
    }

    /// The party's over: they go home, and he has his own drums again.
    fn goes_home(&mut self, k: &mut Kit, house: &mut dyn House) {
        let clock = k.clock;
        house.music(Some("day"));
        (self.party, self.lit, self.waits, self.kept) = (None, None, None, (u64::MAX, 0));
        for (i, s) in self.seats.iter_mut().enumerate().filter(|(_, s)| s.who > 0 && s.gone.is_none()) {
            s.gone = Some(clock + 0.05 * i as f64);
        }
        if std::mem::take(&mut self.faced) {
            self.stops = SHOW;
            for (i, stop) in SHOW.into_iter().enumerate() {
                self.drums[i].turns(clock, 1.0);
                self.drums[i].ends(clock, stop, clock + 0.62 + 0.10 * i as f64, 0.16, 1.0);
            }
        }
    }

    /// It's called out over the line, where none of the pictures are that count.
    fn calls(&self, k: &mut Kit, i: usize, big: f32, lay: &Lay) {
        k.hush();
        k.say(SIGNS[i], pos2(lay.reels.center().x, lay.reels.top() + lay.reels.height() * 0.17), big, GOLD);
    }

    /// Where that is on one of the party's drums, this time.
    fn finds(&self, what: u8, reel: usize) -> u8 {
        let all: Vec<usize> = (0..self.faces.len()).filter(|i| self.faces[*i] == what).collect();
        let n = self.party.map_or(0, |p| p.pulls);
        all[(hash(n as u64 * 7 + 3, reel as u64 + what as u64 * 5) * all.len() as f32) as usize % all.len()] as u8
    }

    /// How many are at the table.
    fn there(&self) -> usize {
        self.seats.iter().filter(|s| s.who > 0 && s.gone.is_none()).count()
    }

    fn strews(&mut self, k: &mut Kit, now: f64, at: Pos2, many: usize, u: f32, far: f32) {
        for i in 0..many {
            let d = k.fx.dice();
            let vel = vec2(d.range(-1.0, 1.0) * 250.0, -d.range(0.35, 1.0) * 470.0) * u * far;
            let c = CONFETTI[(i + d.below(CONFETTI.len())) % CONFETTI.len()];
            self.papers.push(Paper { at, vel, born: now, life: d.range(1.5, 2.6), big: d.range(8.0, 13.0) * u, turn: d.range(0.0, TAU), spin: d.range(-4.0, 4.0), flips: d.range(7.0, 15.0), c });
        }
    }

    /// A seven has come to stand on the line: it rings, once for each of them.
    fn rings(&self, k: &mut Kit, i: usize, now: f64, lay: &Lay, house: &mut dyn House) {
        let (at, side) = (drum_at(lay.reels, i), lay.side());
        let before = on_line(self.stops)[..=i].iter().filter(|s| **s == SEVEN).count();
        house.sound(Sound { name: "bell", loud: 1.0, pan: pan(i), cents: [0, 400, 700][before.clamp(1, 3) - 1] });
        k.fx.add(Bit { at, size: (side * 0.6, side * 2.9), born: now, life: 0.5, cell: bit::RING, c: GOLD, a: 0.95, layer: Layer::Board, ..Default::default() });
        k.fx.sparks(now, at, 18, side * 4.6, side * 0.16, GOLD, 0.6, Layer::Board);
        k.fx.shake(now, 3.0, 0.16);
    }

    /// The wick of one of his candles, if there's a party.
    fn wick(&self, room: &Room, j: usize) -> Option<Pos2> {
        self.party.map(|p| wick(room.cake, room.iced, p.all, j))
    }

    fn happens(&mut self, k: &mut Kit, what: Due, now: f64, lay: &Lay, house: &mut dyn House) {
        let (clock, side) = (k.clock, lay.side());
        let room = self.room(lay.area);
        let u = room.u;
        match what {
            Due::Ends(i, stop, at, slow, way) => {
                let at = self.drums[i].ends(clock, stop, at, slow, way);
                if way > 0.0 {
                    self.later(at, Due::Stands(i));
                }
            }
            Due::Stands(i) => {
                let at = drum_at(lay.reels, i);
                house.sound(Sound { name: "stop", loud: 0.85, pan: pan(i), cents: 100 * i as i32 });
                self.nods += vec2((i as f32 - 1.0) * 9.0, 22.0);
                self.waits = None;
                if self.faced {
                    let v = self.shown[i];
                    let before = self.shown[..=i].iter().filter(|v| self.counts(**v)).count();
                    if self.counts(v) {
                        let c = if v == CAUGHT { RED } else { GOLD };
                        if v == CAUGHT {
                            house.sound(Sound { name: "alarm", loud: 0.9, pan: pan(i), cents: 0 });
                        } else {
                            house.sound(Sound { name: "there", loud: 0.9, pan: pan(i), cents: climb(before - 1) });
                        }
                        k.fx.add(Bit { at, size: (side * 0.6, side * 2.7), born: now, life: 0.45, cell: bit::RING, c, a: 0.9, layer: Layer::Board, ..Default::default() });
                        k.fx.sparks(now, at, 14, side * 4.4, side * 0.15, c, 0.55, Layer::Board);
                        if v < CAUGHT {
                            self.look = Some((room.face(v as usize), clock + 0.4));
                        }
                    } else {
                        house.sound(Sound { name: "dud", loud: 0.7, pan: pan(i), cents: -100 * i as i32 });
                    }
                    // (The last candle, and nobody yet: it hangs on the last drum.)
                    if i == 1 && before == 0 && self.party.is_some_and(|p| p.burn == 1) && self.drums[2].turning(clock) {
                        self.waits = Some((clock, 0.9));
                        house.sound(Sound { name: "wait", loud: 0.9, pan: 0.25, cents: 0 });
                    }
                    return;
                }
                let l = on_line(self.stops);
                match l[i] {
                    SEVEN => self.rings(k, i, now, lay, house),
                    PHOENIX => {
                        house.sound(Sound { name: "ember", loud: 0.9, pan: pan(i), cents: 200 * i as i32 });
                        k.fx.sparks(now, at, 24, side * 4.0, side * 0.18, EMBER, 0.8, Layer::Board);
                        k.fx.add(Bit { at, size: (side * 0.8, side * 3.0), born: now, life: 0.5, cell: bit::RING, c: EMBER, a: 0.9, layer: Layer::Board, ..Default::default() });
                    }
                    _ => {}
                }
                if i == 1 && self.drums[2].turning(clock) {
                    if let Some((long, _, much)) = worth_waiting(l) {
                        self.waits = Some((clock, much));
                        if long > 0.4 {
                            // (As long as it takes: a short one, one for a seven, one for the third of the phoenixes.)
                            let cents = if long > 1.5 { 300 } else if long > 1.0 { 100 } else { 200 };
                            house.sound(Sound { name: "wait", loud: 0.9, pan: 0.25, cents });
                        }
                    }
                }
            }
            Due::Rings(i) => self.rings(k, i, now, lay, house),
            Due::Drops(i, stop) => {
                self.drums[i].drops(clock, stop);
                self.calls(k, 0, 0.80, lay);
                k.fx.shake(now, 8.0, 0.32);
                let hit = room.head.min + (STRIKES.0 + vec2(46.0, 24.0)) * room.f();
                k.fx.sparks(now, hit, 22, 460.0 * u, 13.0 * u, CREAM, 0.5, Layer::Over);
                k.fx.add(Bit { at: hit, size: (24.0 * u, 170.0 * u), born: now, life: 0.35, cell: bit::RING, c: CREAM, a: 0.8, layer: Layer::Over, ..Default::default() });
                self.nods += vec2(124.0, 80.0);
                (self.blink, self.look) = (clock, Some((drum_at(lay.reels, i), clock + 0.8)));
                house.sound(Sound { name: "nudge", loud: 1.0, pan: -0.30, cents: 0 });
                self.later(clock + 0.12, Due::Plays("stop", 0.95, pan(i), -200));
                // (He only mentions it now and then.)
                if self.bonks % 3 == 0 {
                    self.later(clock + 0.30, Due::Says("ow", 0.9, 0));
                }
                self.bonks += 1;
                if picture(i, stop, 0) == SEVEN {
                    self.later(clock + 0.13, Due::Rings(i));
                }
            }
            Due::Whirls(stops, at) => {
                for (i, stop) in stops.into_iter().enumerate() {
                    self.drums[i].turns(clock, -1.0);
                    self.later(clock + 0.30, Due::Ends(i, stop, at, 0.0, -1.0));
                }
                self.later(at + 0.04, Due::Slams);
                house.sound(Sound { name: "whirl", loud: 0.9, pan: 0.0, cents: 0 });
            }
            Due::Slams => {
                house.sound(Sound { name: "slam", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.shake(now, 9.0, 0.36);
                k.fx.flash(now, GOLD, 0.16, 0.3);
                self.nods += vec2(0.0, 110.0);
                for i in 0..REELS {
                    k.fx.sparks(now, drum_at(lay.reels, i), 12, side * 5.0, side * 0.16, GOLD, 0.5, Layer::Board);
                    if on_line(self.stops)[i] == SEVEN {
                        self.rings(k, i, now, lay, house);
                    }
                }
            }
            Due::Sits(i, who) => {
                self.seats[i] = Seat { who, came: clock, ..NOBODY };
                let n = self.there();
                house.sound(Sound { name: "ding", loud: 1.0, pan: seat_pan(i), cents: climb(n - 1) });
                self.strews(k, now, room.face(i) - vec2(0.0, room.wide * 0.10), 16, u, 0.75);
                k.fx.add(Bit { at: room.face(i), size: (40.0 * u, 230.0 * u), born: now, life: 0.45, cell: bit::RING, c: GOLD, a: 0.75, layer: Layer::Over, ..Default::default() });
                self.look = Some((room.face(i), clock + 0.8));
            }
            Due::Piles(i, x100) => {
                (self.seats[i].pile, self.seats[i].piled) = (x100, clock);
                house.sound(Sound { name: "chips", loud: 0.75, pan: seat_pan(i), cents: 60 * i as i32 });
            }
            Due::Lights(j) => {
                if let Some(p) = &mut self.party {
                    (p.lit[j], p.burn) = (clock, p.burn.max(j + 1));
                }
                house.sound(Sound { name: "match", loud: 0.8, pan: -0.5, cents: 200 * j as i32 });
                if let Some(at) = self.wick(&room, j) {
                    k.fx.sparks(now, at, 12, 190.0 * u, 11.0 * u, EMBER, 0.5, Layer::Over);
                }
            }
            Due::Blows(left) => {
                let Some(p) = &mut self.party else { return };
                let gone = left.min(p.burn)..p.burn;
                p.burn = gone.start;
                for j in gone {
                    self.party.iter_mut().for_each(|p| p.outs[j] = clock);
                    house.sound(Sound { name: "blow", loud: 0.9, pan: -0.5, cents: -100 * j as i32 });
                    if let Some(at) = self.wick(&room, j) {
                        for i in 0..7 {
                            let (x, s, turn) = (k.fx.dice().range(-1.0, 1.0), k.fx.dice().range(0.7, 1.3), k.fx.dice().range(0.0, TAU));
                            let size = (12.0 * u * s, 46.0 * u * s);
                            k.fx.add(Bit { at, vel: vec2(x * 14.0, -44.0 * s) * u, drag: 0.5, size, turn, spin: x, born: now + 0.05 * i as f64, life: 1.1, cell: bit::SMOKE + (i % 3) as u8, c: SMOKE, a: 0.40, light: false, layer: Layer::Over, ..Default::default() });
                        }
                    }
                }
                (self.sad, self.look) = (clock + 1.0, Some((room.cake - vec2(0.0, room.iced), clock + 0.9)));
            }
            Due::Calls(i) => self.calls(k, i, 0.86, lay),
            Due::Laughs(long) => {
                for s in self.seats.iter_mut().filter(|s| s.who > 0) {
                    s.laughs = Some((clock, clock + long as f64));
                }
            }
            Due::Again(stacks) => {
                for (i, x100) in stacks.into_iter().enumerate() {
                    self.seats[i].folds = None;
                    self.later(clock + 0.05 + 0.05 * i as f64, Due::Piles(i, x100 as u64));
                }
            }
            Due::Counts => k.counts(k.paid + k.won, 0.30),
            Due::Plays(name, loud, pan, cents) => house.sound(Sound { name, loud, pan, cents }),
            Due::Says(name, loud, cents) => {
                house.sound(Sound { name, loud, pan: 0.0, cents });
                self.said = SAID.iter().find(|w| w.0 == name).map(|w| (now, w.1));
            }
        }
    }
}

// ---------------------------------------------------------------------- how it's drawn

impl Bluff {
    fn backdrop(&self, k: &Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64) {
        let (area, d) = (lay.area, smooth(self.deep, 0.0, 1.0));
        let (Some(fx), Some(day)) = (k.art.here("fx", How::AsItIs), k.art.here("back", How::AsItIs)) else { return };
        let t = now as f32;
        let r = Rect::from_center_size(area.center(), area.size() * 1.03).translate(hall + vec2((now * 0.11).sin() as f32 * area.width() * 0.006, (now * 0.083).cos() as f32 * area.height() * 0.005));
        let part = cover(vec2(16.0, 9.0), r, (0.5, 0.5));
        if d < 1.0 {
            pic(p, day.id(), part, r.center(), r.size(), 0.0, Color32::WHITE);
        }
        if let Some(b) = (d > 0.0).then(|| k.art.here("night", How::AsItIs)).flatten() {
            pic(p, b.id(), part, r.center(), r.size(), 0.0, ink(Color32::WHITE, d));
        }
        let at = |x: f32, y: f32| r.min + (pos2(x, y) - part.min) / part.size() * r.size();
        // The bulbs, each in its own time.
        let mut m = Mesh::with_texture(fx.id());
        for (n, a) in [1.0 - d, d].into_iter().enumerate().filter(|(_, a)| *a > 0.0) {
            for (i, q) in BULBS[n].iter().enumerate() {
                let burns = 0.60 + 0.40 * (t * (1.2 + 1.1 * hash(i as u64, 5)) + TAU * hash(i as u64, 6)).sin();
                quad(&mut m, uv(bit::SOFT), at(q.0, q.1), Vec2::splat(r.height() * [0.085, 0.120][n]), 0.0, light(Color32::from_rgb(255, 190, 104), 0.36 * burns * a));
            }
        }
        // What the mirror ball throws about, all of it going the same way round.
        if d > 0.0 {
            for i in 0..54u64 {
                let (x, y, own) = ((hash(i, 31) + t * 0.016 * (0.7 + 0.5 * hash(i, 32))).fract(), hash(i, 33), hash(i, 34));
                let c = [Color32::from_rgb(255, 214, 140), Color32::from_rgb(255, 150, 196), Color32::from_rgb(150, 190, 255), Color32::from_rgb(196, 156, 255)][(i % 4) as usize];
                let a = (x * 8.0).min(1.0).min((1.0 - x) * 8.0) * (0.55 + 0.45 * (t * (0.8 + own) + 9.0 * own).sin());
                let big = area.height() * (0.022 + 0.020 * own);
                quad(&mut m, uv(bit::SOFT), pos2(area.left() + area.width() * x, area.top() + area.height() * 0.80 * y), vec2(big * (1.5 + 1.2 * (x - 0.5).abs()), big), 0.0, light(c, 0.52 * a * d));
            }
            let ball = at(MIRRORS.0, MIRRORS.1);
            for i in 0..5u64 {
                let (x, y) = (hash(i, 41) - 0.5, hash(i, 42) - 0.5);
                let a = (t * (1.7 + hash(i, 43)) + TAU * hash(i, 44)).sin().max(0.0).powi(3);
                quad(&mut m, uv(bit::GLINT), ball + vec2(x, y) * r.height() * 0.11, Vec2::splat(r.height() * 0.09), t * 0.3, light(CREAM, a * d));
            }
        }
        p.add(Shape::mesh(m));
        // (It gets dark for a moment when the last candle's out.)
        let dip = {
            let t = (k.clock - self.dips) as f32;
            over(t, 0.0, 0.10) * (1.0 - smooth(t, 0.95, 1.35))
        };
        if dip > 0.0 {
            p.rect_filled(area, 0.0, ink(NIGHT, 0.62 * dip));
        }
    }

    /// His neck, and as much of his left arm as is behind him.
    fn body(&self, k: &Kit, p: &Painter, room: &Room) {
        let (Some(fx), Some(parts)) = (k.art.here("fx", How::AsItIs), k.art.here("parts", How::AsItIs)) else { return };
        let u = room.u;
        let top = room.on(pos2((TIN.0 + TIN.1) / 2.0, CHIN)) - vec2(0.0, 24.0 * u);
        pic(p, fx.id(), uv(bit::SOFT), pos2(top.x, room.rail - 6.0 * u), vec2(room.head.width() * 0.95, 96.0 * u), 0.0, ink(Color32::BLACK, 0.55));
        let mut m = Mesh::with_texture(parts.id());
        hose(&mut m, self.arm(room), WIDE.hose * room.f(), (0.0, 0.56), |s| ink(Color32::from_gray((120.0 + 135.0 * smooth(s, 0.06, 0.34)) as u8), 1.0));
        let size = sized(NECK, 210.0 * u);
        piece(&mut m, NECK, top + vec2(0.0, size.y / 2.0), size.x, 0.0, Color32::from_gray(212));
        p.add(Shape::mesh(m));
        // (It's dark under his chin.)
        fade(p, Rect::from_min_size(pos2(top.x - size.x / 2.0, top.y + 20.0 * u), vec2(size.x, 58.0 * u)), ink(Color32::BLACK, 0.62), ink(Color32::BLACK, 0.0));
    }

    /// His left arm: from his neck to his hand, and what pulls at it on the way.
    fn arm(&self, room: &Room) -> [Pos2; 4] {
        let (at, turn) = (room.head.min + self.hand.0 * room.f(), self.hand.1);
        let u = room.u;
        let high = sized(CLAW, WIDE.claw * room.f()).y;
        let from = pos2(room.on(pos2((TIN.0 + TIN.1) / 2.0, CHIN)).x - 78.0 * u, room.on(pos2(0.0, CHIN)).y + 74.0 * u);
        [from, from + vec2(-250.0, 34.0) * u, turned(at, vec2(0.0, high * 0.5 + 170.0 * u), turn), turned(at, vec2(0.0, high * 0.40), turn)]
    }

    /// What's beside him: the phoenix, what it's worth, and the game's name.
    fn beside(&self, k: &Kit, p: &Painter, room: &Room, now: f64) {
        let (Some(side), Some(fx)) = (room.side, k.art.here("fx", How::AsItIs)) else { return };
        let u = room.u;
        let bird = side.bird;
        let heart = bird.min + bird.size() * vec2(0.52, 0.36);
        if let Some(since) = self.risen {
            let a = smooth((k.clock - since) as f32, 0.0, 0.7);
            pic(p, fx.id(), uv(bit::RAYS), heart, Vec2::splat(900.0 * u), now as f32 * 0.25, light(EMBER, 0.55 * a));
            pic(p, fx.id(), uv(bit::SOFT), heart, Vec2::splat(760.0 * u), 0.0, light(EMBER, 0.60 * a));
        }
        let glows = 0.20 + 0.05 * (now as f32 * 1.3).sin();
        pic(p, fx.id(), uv(bit::SOFT), heart, vec2(330.0, 420.0) * u, 0.0, light(EMBER, glows));
        pic(p, fx.id(), uv(bit::SOFT), pos2(bird.center().x, room.rail - 76.0 * u), vec2(230.0, 44.0) * u, 0.0, ink(Color32::BLACK, 0.55));
        if !k.actor.draws(p, bird, now, Color32::WHITE) {
            if let Some(him) = k.art.here("him", How::AsItIs) {
                pic(p, him.id(), WHOLE, bird.center(), bird.size(), 0.0, Color32::WHITE);
            }
        }
        self.jackpot(k, p, side.plate, now);
        if let Some(l) = k.art.here("logo", How::AsItIs) {
            let at = side.logo.center() + vec2(0.0, 2.0 * u * (now as f32 * 0.9).sin());
            crate::put::note("name", Rect::from_center_size(at, side.logo.size()), "");
            pic(p, l.id(), WHOLE, at, side.logo.size(), 0.0, ink(Color32::WHITE, 1.0 - k.dark));
        }
    }

    /// What three of the phoenix are worth just now.
    fn jackpot(&self, k: &Kit, p: &Painter, r: Rect, now: f64) {
        let (Some(fx), Some(plate), Some(letters)) = (k.art.here("fx", How::AsItIs), k.art.here("plate", How::AsItIs), k.art.here("letters", How::AsItIs)) else { return };
        let u = r.width() / 272.0;
        let corner = |d: f32| CornerRadius::same(((13.0 - d) * u).max(1.0) as u8);
        let lit = self.risen.map_or(0.0, |s| smooth((k.clock - s) as f32, 0.0, 0.5));
        pic(p, fx.id(), uv(bit::SOFT), r.center() + vec2(0.0, 6.0 * u), r.size() * vec2(1.25, 1.7), 0.0, ink(Color32::BLACK, 0.60));
        p.rect_filled(r, corner(0.0), mix(BRASS, Color32::BLACK, 0.45));
        p.rect_filled(r.shrink(1.0 * u), corner(1.0), mix(BRASS, CREAM, 0.30 * lit));
        p.rect_filled(r.shrink(3.4 * u), corner(3.4), mix(ENAMEL, Color32::BLACK, 0.55));
        let own = r.shrink(4.4 * u);
        p.rect_filled(own, corner(4.4), ENAMEL);
        pic(&p.with_clip_rect(own.intersect(p.clip_rect())), fx.id(), uv(bit::SOFT), own.center() + vec2(0.0, 10.0 * u), own.size() * vec2(1.0, 1.5), 0.0, light(EMBER, 0.26 + 0.06 * (now as f32 * 1.7).sin() + 0.5 * lit));
        // What it's called, on a strip of brass over the edge of it.
        let strip = Rect::from_center_size(pos2(r.center().x, r.top() + 3.0 * u), vec2(228.0, 32.0) * u);
        brass(p, plate.id(), strip, Color32::WHITE);
        self.cut.draw(p, &letters, "PHOENIX JACKPOT", strip.center(), self.cut.fits("PHOENIX JACKPOT", 18.5 * u, strip.width() * 0.80), 0.0, Color32::WHITE);
        let mid = pos2(r.center().x, r.top() + r.height() * 0.62);
        if self.pool.0.most() > 0 {
            k.rolls(p, &self.pool.0, now, (mid, 41.0 * u, own.width() * 0.90), 1.0);
        } else if let Some(s) = k.art.here("symbols", How::AsItIs) {
            // (A house that doesn't say how much it is: three of what it takes.)
            for i in 0..REELS {
                pic(p, s.id(), sixteenth(PHOENIX as usize), mid + vec2((i as f32 - 1.0) * 54.0 * u, 0.0), Vec2::splat(46.0 * u), 0.0, Color32::WHITE);
            }
        }
    }

    /// His mouth: the drums that turn in it.
    fn mouth(&self, k: &Kit, p: &Painter, win: Rect, room: &Room, now: f64) {
        let (Some(fx), Some(syms), Some(blurs)) = (k.art.here("fx", How::AsItIs), k.art.here("symbols", How::AsItIs), k.art.here("blurs", How::AsItIs)) else { return };
        let white = k.art.here("symbols", How::White);
        let (faces, smears) = (k.art.here("faces", How::AsItIs), k.art.here("faceblurs", How::AsItIs));
        let (clock, u) = (k.clock, room.u);
        let p = &p.with_clip_rect(win.intersect(p.clip_rect()));
        p.rect_filled(win, 0.0, Color32::from_rgb(20, 14, 14));
        let gap = win.width() * 0.012;
        let wide = (win.width() - gap * (REELS - 1) as f32) / REELS as f32;
        let r = win.height() / 2.0 / ROUND.sin();
        let cell = r * STEP;
        let (bits, lit) = self.lit.map_or((0, 0.0), |(b, since)| (b, smooth((clock - since) as f32, 0.0, 0.14)));
        // (White paper right behind a celebration's rays is a bright square in the middle of them.)
        let quiet = 1.0 - 0.66 * k.dark;
        for i in 0..REELS {
            let own = Rect::from_min_size(pos2(win.left() + (wide + gap) * i as f32, win.top()), vec2(wide, win.height()));
            let at = own.center();
            let (stands, fast) = (self.drums[i].at(clock), self.drums[i].fast(clock));
            let smear = smooth(fast, 5.0, 14.0);
            // The paper round it.
            let mut m = Mesh::default();
            const ROWS: u32 = 52;
            let pays = bits >> i & 1 != 0;
            for j in 0..=ROWS {
                let turn = ROUND * (j as f32 / ROWS as f32 * 2.0 - 1.0);
                let bright = if pays { 1.0 - smooth(turn.abs(), STEP * 0.46, STEP * 0.54) } else { 0.0 };
                let (y, b) = (at.y + r * turn.sin(), shade(turn) * (1.0 - 0.56 * lit * (1.0 - bright)) * quiet);
                for (x, k) in [(own.left(), 0.74), (own.left() + wide * 0.07, 1.0), (own.right() - wide * 0.07, 1.0), (own.right(), 0.74)] {
                    m.colored_vertex(pos2(x, y), mix(Color32::BLACK, PAPER, b * k));
                }
                if j > 0 {
                    for q in 0..3 {
                        let v = (j - 1) * 4 + q;
                        m.add_triangle(v, v + 1, v + 5);
                        m.add_triangle(v, v + 5, v + 4);
                    }
                }
            }
            p.add(Shape::mesh(m));
            let first = stands.floor() as i64;
            // What's printed on it: a fine line between one picture and the next, and the pictures.
            if smear < 1.0 {
                for n in first - 2..=first + 3 {
                    let turn = (n as f64 - stands) as f32 * STEP - STEP / 2.0;
                    if turn.abs() < ROUND {
                        let y = at.y + r * turn.sin();
                        p.hline(own.shrink2(vec2(wide * 0.09, 0.0)).x_range(), y, Stroke::new((1.0 * u).max(0.6), ink(PRINT, 0.30 * shade(turn) * (1.0 - smear))));
                    }
                }
            }
            let on = bits >> i & 1 != 0;
            let mut sharp = Mesh::with_texture(syms.id());
            let mut soft = Mesh::with_texture(blurs.id());
            let mut heads = faces.as_ref().map(|f| Mesh::with_texture(f.id()));
            let mut hazes = smears.as_ref().map(|f| Mesh::with_texture(f.id()));
            let mut struck = white.as_ref().map(|f| Mesh::with_texture(f.id()));
            for n in first - 2..=first + 3 {
                let turn = (n as f64 - stands) as f32 * STEP;
                let line = turn.abs() < STEP / 2.0;
                // (What pays is as bright as it is, and a little bigger; the rest steps back.)
                let keeps = if on && line { 1.0 } else { 1.0 - 0.56 * lit } * quiet;
                let pulse = if on && line { 1.0 + lit * (0.045 + 0.030 * (now as f32 * 7.0).sin()) } else { 1.0 };
                let what = if self.faced { self.faces[n.rem_euclid(FACES as i64) as usize] } else { picture(i, n.rem_euclid(STOPS as i64) as u8, 0) };
                let face = (self.faced && what < CAUGHT).then(|| (what as usize, whose(&self.comes, what as usize, self.seats[what as usize].who)));
                let folded = face.is_some_and(|(s, _)| self.seats[s].folds.is_some_and(|f| clock - f > 0.6));
                let c = |a: f32| move |turn: f32| ink(Color32::from_gray((255.0 * shade(turn) * keeps * if folded && !(on && line) { 0.45 } else { 1.0 }) as u8), a);
                match face {
                    Some((_, who)) => {
                        let size = cell * 1.02 * pulse;
                        if let (Some(m), true) = (&mut heads, smear < 1.0) {
                            bent(m, guest_uv(who), turn, size / r, size, at, r, c(1.0 - smear));
                        }
                        if let (Some(m), true) = (&mut hazes, smear > 0.0) {
                            bent(m, Rect::from_min_size(pos2((who % 9) as f32 / 9.0, (who / 9) as f32 / 2.0), vec2(1.0 / 9.0, 0.5)).shrink(0.0004), turn, 2.0 * cell / r, cell, at, r, c(smear));
                        }
                    }
                    None => {
                        let i = if self.faced { LAMP_LIT + (what - CAUGHT) as usize } else { what as usize };
                        let size = cell * PRINTS[i] * 0.96 * pulse;
                        if smear < 1.0 {
                            bent(&mut sharp, sixteenth(i), turn, size / r, size, at, r, c(1.0 - smear));
                            if let (Some(m), true) = (&mut struck, on && line) {
                                let since = self.lit.map_or(1.0, |l| (clock - l.1) as f32);
                                let c = light(if i == PHOENIX as usize { EMBER } else { GOLD }, 0.55 * (1.0 - over(since, 0.04, 0.34)));
                                bent(m, sixteenth(i), turn, size / r, size, at, r, move |_| c);
                            }
                        }
                        if smear > 0.0 {
                            let q = Rect::from_min_size(pos2((i % 8) as f32 / 8.0, (i / 8) as f32 / 2.0), vec2(1.0 / 8.0, 0.5)).shrink(0.0004);
                            bent(&mut soft, q, turn, 2.0 * cell / r, cell * PRINTS[i] * 0.96, at, r, c(smear));
                        }
                    }
                }
            }
            for m in [Some(soft), hazes, Some(sharp), heads, struck].into_iter().flatten() {
                p.add(Shape::mesh(m));
            }
            // The one that everything hangs on.
            if let (Some((since, much)), true) = (self.waits, self.drums[i].turning(clock)) {
                let a = smooth((clock - since) as f32, 0.0, 0.25) * much;
                let beat = 0.62 + 0.38 * ((clock - since) as f32 * 11.0).sin();
                for x in [own.left(), own.right()] {
                    pic(p, fx.id(), uv(bit::SOFT), pos2(x, at.y), vec2(wide * 0.55, win.height() * 1.5), 0.0, light(if self.faced { RED } else { EMBER }, 0.50 * a * beat));
                }
            }
            if on && lit > 0.0 {
                self.frames(p, fx.id(), Rect::from_center_size(at, vec2(wide - 7.0 * u, 2.0 * r * (STEP / 2.0).sin() + 5.0 * u)), u, lit, now);
            }
        }
        // It's behind glass, and the light's from above.
        for (r, c) in [(Rect::from_min_size(win.min, vec2(win.width(), win.height() * 0.11)), 0.62), (Rect::from_min_size(pos2(win.left(), win.bottom()), vec2(win.width(), -win.height() * 0.06)), 0.45)] {
            fade(p, r, ink(Color32::BLACK, c), ink(Color32::BLACK, 0.0));
        }
        let x = win.left() + win.width() * (0.20 + 0.012 * self.nod.x);
        let mut m = Mesh::default();
        for (from, wide) in [(0.0, 0.16), (0.19, 0.035)] {
            let (a, b, lean) = (x + win.width() * from, win.width() * wide, win.height() * 0.42);
            let first = m.vertices.len() as u32;
            for at in [pos2(a + lean, win.top()), pos2(a + b + lean, win.top()), pos2(a + b, win.bottom()), pos2(a, win.bottom())] {
                m.colored_vertex(at, light(Color32::WHITE, if at.y < win.center().y { 0.075 } else { 0.022 }));
            }
            m.add_triangle(first, first + 1, first + 2);
            m.add_triangle(first, first + 2, first + 3);
        }
        p.add(Shape::mesh(m));
    }

    /// A golden frame round what pays, with a light that runs round it.
    fn frames(&self, p: &Painter, fx: TextureId, r: Rect, u: f32, a: f32, now: f64) {
        let corner = CornerRadius::same((9.0 * u) as u8);
        let beat = 0.80 + 0.20 * (now as f32 * 7.0).sin();
        p.rect_stroke(r, corner, Stroke::new((5.0 * u).max(2.0), ink(mix(GOLD, Color32::BLACK, 0.55), 0.8 * a)), StrokeKind::Middle);
        p.rect_stroke(r, corner, Stroke::new((2.6 * u).max(1.2), ink(mix(GOLD, CREAM, 0.35 * beat), a)), StrokeKind::Middle);
        let whole = 2.0 * (r.width() + r.height());
        let mut m = Mesh::with_texture(fx);
        for q in 0..2 {
            let s = (now as f32 * 0.45 + 0.5 * q as f32).fract() * whole;
            let at = if s < r.width() {
                r.left_top() + vec2(s, 0.0)
            } else if s < r.width() + r.height() {
                r.right_top() + vec2(0.0, s - r.width())
            } else if s < 2.0 * r.width() + r.height() {
                r.right_bottom() - vec2(s - r.width() - r.height(), 0.0)
            } else {
                r.left_bottom() - vec2(0.0, s - 2.0 * r.width() - r.height())
            };
            quad(&mut m, uv(bit::GLINT), at, Vec2::splat(44.0 * u), 0.0, light(CREAM, a));
            quad(&mut m, uv(bit::SOFT), at, Vec2::splat(52.0 * u), 0.0, light(GOLD, 0.6 * a));
        }
        p.add(Shape::mesh(m));
    }

    /// His face: all that's tin, and what's on it.
    fn face(&self, k: &Kit, p: &Painter, lay: &Lay, room: &Room, now: f64) {
        let (Some(fx), Some(parts), Some(frame), Some(plate), Some(letters)) =
            (k.art.here("fx", How::AsItIs), k.art.here("parts", How::AsItIs), k.art.here("frame", How::AsItIs), k.art.here("plate", How::AsItIs), k.art.here("letters", How::AsItIs))
        else {
            return;
        };
        let (clock, u, f, t) = (k.clock, room.u, room.f(), now as f32);
        pic(p, frame.id(), WHOLE, room.head.center(), room.head.size(), 0.0, Color32::WHITE);
        // The line's between two brass arrows.
        let lit = self.lit.map_or(0.0, |l| smooth((clock - l.1) as f32, 0.0, 0.14));
        let y = lay.reels.center().y;
        for (x, way) in [(lay.reels.left() - 6.0 * u, 1.0), (lay.reels.right() + 6.0 * u, -1.0)] {
            let (a, b) = (11.0 * u * way, 9.0 * u);
            for (d, c) in [(1.4 * u, mix(BRASS, Color32::BLACK, 0.72)), (0.0, mix(BRASS, CREAM, 0.15 + 0.6 * lit))] {
                p.add(Shape::convex_polygon(vec![pos2(x - a * 0.35 - d * way, y - b - d), pos2(x + a + d * 1.5 * way, y), pos2(x - a * 0.35 - d * way, y + b + d)], c, Stroke::NONE));
            }
            if lit > 0.0 {
                pic(p, fx.id(), uv(bit::SOFT), pos2(x, y), Vec2::splat(60.0 * u), 0.0, light(GOLD, 0.7 * lit));
            }
        }
        // Three lamps over the drums, that burn while he holds one.
        for i in 0..REELS {
            let own = Rect::from_center_size(pos2(drum_at(lay.reels, i).x, room.on(pos2(0.0, HOLDS)).y), WIDE.holds * f);
            let on = self.held[i].map_or(0.0, |s| smooth((clock - s) as f32, 0.0, 0.08));
            brass(p, plate.id(), own, mix(Color32::from_gray(206), Color32::WHITE, on));
            self.cut.draw(p, &letters, "HOLD", own.center(), own.height() * 0.50, 0.0, Color32::WHITE);
            if on > 0.0 {
                let beat = 0.8 + 0.2 * (t * 14.0).sin();
                pic(p, fx.id(), uv(bit::SOFT), own.center(), own.size() * vec2(1.7, 3.4), 0.0, light(EMBER, 0.80 * on * beat));
                pic(p, fx.id(), uv(bit::SOFT), own.center(), own.size() * vec2(1.0, 1.4), 0.0, light(GOLD, 0.55 * on * beat));
            }
        }
        // What his chin says while there's no sum on it.
        if k.summed(lay).is_none() {
            let says = SAYS[match (self.asked, self.siren) {
                (Some(_), _) => 1,
                (_, Some(_)) => 3,
                _ if self.held.iter().any(Option::is_some) => 4,
                _ if self.waits.is_some_and(|w| w.1 >= 0.4) => 5,
                _ if self.party.is_some() => 6,
                _ if clock < self.sad => 2,
                _ => 0,
            }];
            let own = Rect::from_min_max(room.on(PLAQUE.min), room.on(PLAQUE.max));
            if let Some(big) = k.art.here("capitals", How::AsItIs) {
                self.cut.draw(p, &big, says, own.center(), self.cut.fits(says, own.height() * 0.54, own.width() * 0.76), 0.0, Color32::WHITE);
            }
        }
        // His siren, and his hat.
        let red = self.siren.map_or(0.0, |s| self.wails((clock - s) as f32));
        let on = self.siren.map_or(0.0, |s| smooth((clock - s) as f32, 0.0, 0.05));
        let lamp = room.on(LAMP);
        let size = sized(SIREN, WIDE.siren * f);
        let mut m = Mesh::with_texture(parts.id());
        piece(&mut m, SIREN, lamp - vec2(0.0, size.y / 2.0), size.x, 0.0, Color32::WHITE);
        let lit = (on * (0.35 + 0.65 * red)).max(0.80 * self.speaks);
        if lit > 0.0 {
            piece(&mut m, SIREN_ON, lamp - vec2(0.0, size.y / 2.0), size.x, 0.0, ink(Color32::WHITE, lit));
        }
        let (foot, turn) = (room.on(HAT_AT), 0.244 + self.hat);
        let own = sized(HAT, WIDE.hat * f);
        piece(&mut m, HAT, turned(foot, vec2(0.0, -own.y / 2.0), turn), own.x, turn, Color32::WHITE);
        p.add(Shape::mesh(m));
        if self.speaks > 0.0 {
            pic(p, fx.id(), uv(bit::SOFT), lamp - vec2(0.0, size.y * 0.55), Vec2::splat(size.x * 2.1), 0.0, light(RED, 0.42 * self.speaks));
        }
        for j in 0..2 {
            self.eye(k, p, room, j, red, frame.id(), parts.id(), fx.id());
        }
        self.lever(p, room, parts.id(), fx.id(), clock, k.grip);
    }

    /// How bright his siren is, so long after it's begun: it goes round.
    fn wails(&self, t: f32) -> f32 {
        (0.5 + 0.5 * (t * TAU * 2.1).cos()) * (1.0 - smooth(t, SIRENS as f32 - 0.4, SIRENS as f32))
    }

    #[allow(clippy::too_many_arguments)]
    fn eye(&self, k: &Kit, p: &Painter, room: &Room, j: usize, red: f32, frame: TextureId, parts: TextureId, fx: TextureId) {
        let (f, u, clock) = (room.f(), room.u, k.clock);
        let at = room.on(EYES[j]);
        let wide = WIDE.eye * f;
        pic(p, fx, uv(bit::SOFT), at + vec2(0.0, wide * 0.05), Vec2::splat(wide * 1.42), 0.0, ink(Color32::BLACK, 0.62));
        let own = sized(EYE, wide);
        // (The white of it isn't quite in the middle of its picture.)
        let mid = at + vec2(0.0025, 0.001) * wide;
        let pupil = mid + self.gaze * vec2(0.100, 0.092) * wide;
        let mut m = Mesh::with_texture(parts);
        piece(&mut m, EYE, at, own.x, 0.0, Color32::WHITE);
        piece(&mut m, PUPIL, pupil, WIDE.pupil * f, 0.0, Color32::WHITE);
        p.add(Shape::mesh(m));
        if clock < self.dazzled {
            if let Some(s) = k.art.here("symbols", How::AsItIs) {
                let a = smooth((self.dazzled - clock) as f32, 0.0, 0.25);
                pic(p, fx, uv(bit::SOFT), pupil, Vec2::splat(wide * 0.60), 0.0, light(GOLD, 0.5 * a));
                pic(p, s.id(), sixteenth(SEVEN as usize), pupil, Vec2::splat(wide * (0.46 + 0.03 * (clock as f32 * 9.0).sin())), 0.0, ink(Color32::WHITE, a));
            }
        }
        if red > 0.0 {
            pic(p, fx, uv(bit::SOFT), mid, Vec2::splat(wide * 0.95), 0.0, light(RED, 0.42 * red));
        }
        // His lids are of the same tin as he is.
        let b = (clock - self.blink) as f32;
        let blinks = over(b, 0.0, 0.07) * (1.0 - over(b, 0.10, 0.21));
        let r = wide * 0.386;
        for (n, way) in [(0, -1.0f32), (1, 1.0)] {
            let shut = self.lids[n].max(blinks * [0.62, 0.40][n]);
            if shut < 0.01 {
                continue;
            }
            let mut m = Mesh::with_texture(frame);
            const N: usize = 26;
            let mut edge = Vec::with_capacity(N + 1);
            for i in 0..=N {
                let x = -(i as f32 / N as f32 * PI).cos();
                let rim = (1.0 - x * x).max(0.0).sqrt();
                // (From the rim to the lid's edge, which hangs a little lower in the middle.)
                let to = (1.0 - 2.0 * shut - 0.20 * (shut * 5.0).min(1.0) * (1.0 - x * x)).clamp(-rim, rim);
                for (y, c) in [(rim, 150), (to, 236)] {
                    let q = vec2(x, y * way);
                    m.vertices.push(Vertex { pos: mid + q * r, uv: pos2((EYES[j].x + q.x * 176.0) / HEAD.x, (226.0 + q.y * 176.0) / HEAD.y), color: Color32::from_gray(if way < 0.0 { c } else { c - 34 }) });
                }
                edge.push(mid + vec2(x, to * way) * r);
                if i > 0 {
                    let q = 2 * (i as u32 - 1);
                    m.indices.extend_from_slice(&[q, q + 1, q + 3, q, q + 3, q + 2]);
                }
            }
            p.add(Shape::mesh(m));
            let inside = &edge[2..N - 1];
            p.line(inside.iter().map(|q| *q - vec2(0.0, 2.0 * u * way)).collect(), Stroke::new((3.0 * u).max(1.0), ink(Color32::BLACK, 0.40)));
            p.line(inside.to_vec(), Stroke::new((2.0 * u).max(0.8), Color32::from_rgb(20, 44, 44)));
            p.line(inside.iter().map(|q| *q + vec2(0.0, 1.8 * u * way)).collect(), Stroke::new((1.2 * u).max(0.6), ink(Color32::from_rgb(168, 226, 220), 0.75)));
        }
    }

    /// His right arm: the lever.
    fn lever(&self, p: &Painter, room: &Room, parts: TextureId, fx: TextureId, clock: f64, hot: f32) {
        let f = room.f();
        let (hub, down) = (room.on(HUB_AT), self.down(clock));
        let joint = hub + vec2(96.0, 0.0) * f;
        let s = (down * SWINGS).sin();
        let (ball, big) = room.ball(down);
        let way = ball - joint;
        let mut m = Mesh::with_texture(parts);
        piece(&mut m, HUB, hub, WIDE.hub * f, 0.0, Color32::WHITE);
        // (What holds the rod: the same steel, a smaller piece of it.)
        let grip = Rect::from_center_size(piece_uv(HUB).center(), piece_uv(HUB).size() * 0.36);
        quad(&mut m, piece_uv(ROD), joint + way * 0.5, vec2(WIDE.rod * f * (1.0 + 0.12 * s.max(0.0)), way.length()), way.x.atan2(-way.y), Color32::WHITE);
        round(&mut m, grip, joint, Vec2::splat(WIDE.rod * f * 0.84), Color32::from_gray(226));
        p.add(Shape::mesh(m));
        pic(p, fx, uv(bit::SOFT), ball + vec2(0.0, 6.0 * room.u), Vec2::splat(WIDE.ball * f * big * 1.5), 0.0, ink(Color32::BLACK, 0.34));
        pic(p, parts, piece_uv(BALL), ball, sized(BALL, WIDE.ball * f * big), 0.0, Color32::WHITE);
        if hot > 0.0 {
            pic(p, fx, uv(bit::SOFT), ball, Vec2::splat(WIDE.ball * f * big * 1.9), 0.0, light(EMBER, 0.45 * hot));
        }
    }

    /// His left hand, with what it holds.
    fn hand(&self, k: &Kit, p: &Painter, room: &Room, now: f64) {
        let (Some(fx), Some(parts)) = (k.art.here("fx", How::AsItIs), k.art.here("parts", How::AsItIs)) else { return };
        let (clock, f) = (k.clock, room.f());
        let a = smooth(self.lean, 0.35, 0.80);
        let mut m = Mesh::with_texture(parts.id());
        hose(&mut m, self.arm(room), WIDE.hose * f, (0.56, 1.0), |_| Color32::WHITE);
        p.add(Shape::mesh(m));
        if let (Some(party), true) = (self.party, a > 0.0) {
            let burns: Vec<(f32, f32)> = (0..party.all).map(|j| if j < party.burn { (back(over((clock - party.lit[j]) as f32, 0.0, 0.30)), 0.0) } else { (1.0 - over((clock - party.outs[j]) as f32, 0.0, 0.10), 1.0) }).collect();
            // (Its light's on his cheek.)
            let warm = burns.iter().map(|b| b.0).sum::<f32>() / 3.0;
            pic(p, fx.id(), uv(bit::SOFT), room.cake - vec2(0.0, room.iced * 1.1), Vec2::splat(room.iced * 3.0), 0.0, light(EMBER, 0.34 * warm * a));
            cake(p, parts.id(), fx.id(), room.cake, room.iced, &burns, now as f32, a);
        }
        let (at, turn) = (room.head.min + self.hand.0 * f, self.hand.1);
        let mut m = Mesh::with_texture(parts.id());
        let wide = WIDE.claw * f;
        if a < 1.0 {
            piece(&mut m, CLAW, at, wide, turn, ink(Color32::WHITE, 1.0 - a));
        }
        if a > 0.0 {
            piece(&mut m, GRIP, at, wide * GRIP[2] / CLAW[2], turn, ink(Color32::WHITE, a));
        }
        p.add(Shape::mesh(m));
        // (Everybody brings a friend: there are balloons on it.)
        if self.tied > 0.0 {
            let (foot, sway) = (room.on(pos2(200.0, 96.0)), 0.05 * (now as f32 * 1.1).sin() - 0.10);
            let size = sized(BALLOONS, 104.0 * room.u * back(self.tied));
            pic(p, parts.id(), piece_uv(BALLOONS), turned(foot, vec2(0.0, -size.y / 2.0), sway), size, sway, ink(Color32::WHITE, self.tied));
        }
    }

    /// Everybody at the table, and an empty chair for whoever isn't.
    fn guests(&self, k: &Kit, p: &Painter, room: &Room, now: f64) {
        let (Some(parts), Some(plain)) = (k.art.here("parts", How::AsItIs), k.art.here("guests", How::AsItIs)) else { return };
        let merry = k.art.here("laughs", How::AsItIs);
        let (clock, wide, u) = (k.clock, room.wide, room.u);
        let mut m = Mesh::with_texture(parts.id());
        for i in 0..SEATS {
            let size = sized(CHAIR, wide * 0.60);
            piece(&mut m, CHAIR, pos2(room.seat(i), room.rail + 12.0 * u - size.y / 2.0), size.x, 0.0, Color32::from_gray(if self.party.is_some() { 150 } else { 190 }));
        }
        p.add(Shape::mesh(m));
        for (i, s) in self.seats.iter().enumerate().filter(|(_, s)| s.who > 0) {
            let up = back(over((clock - s.came) as f32, 0.0, COMES)) - s.gone.map_or(0.0, |g| over((clock - g) as f32, 0.0, GOES).powi(2));
            if up <= 0.0 {
                continue;
            }
            let laughs = s.laughs.map_or(0.0, |(a, b)| smooth((clock - a) as f32, 0.0, 0.20) * (1.0 - smooth((clock - b) as f32, -0.32, 0.0)));
            let folded = s.folds.map_or(0.0, |f| smooth((clock - f) as f32, 0.55, 1.05));
            let t = now as f32 + i as f32 * 1.7;
            // They breathe; they shake as they laugh; and whoever's out of it leans back.
            let (hop, squash) = ((0.5 - 0.5 * (t * 14.8).cos()) * laughs, 1.0 + 0.007 * (t * 1.5).sin());
            let foot = pos2(room.seat(i) + 1.6 * u * (t * 0.55).sin(), room.rail + (10.0 + 12.0 * folded - 8.0 * hop) * u + (1.0 - up) * wide);
            let size = vec2(wide / squash.sqrt(), wide * squash);
            let mid = foot - vec2(0.0, size.y * (438.0 / 448.0 - 0.5));
            let own = Color32::from_gray((255.0 - 135.0 * folded) as u8);
            let q = guest_uv(whose(&self.comes, i, s.who));
            if laughs < 1.0 || merry.is_none() {
                pic(p, plain.id(), q, mid, size, 0.0, own);
            }
            if let (Some(l), true) = (&merry, laughs > 0.0) {
                pic(p, l.id(), q, mid, size, 0.0, ink(own, laughs));
            }
        }
    }

    /// The table, what's on it, and who's who.
    fn table(&self, k: &Kit, p: &Painter, room: &Room, now: f64) {
        let (Some(fx), Some(parts), Some(table), Some(plate), Some(letters)) =
            (k.art.here("fx", How::AsItIs), k.art.here("parts", How::AsItIs), k.art.here("table", How::AsItIs), k.art.here("plate", How::AsItIs), k.art.here("letters", How::AsItIs))
        else {
            return;
        };
        let (clock, u) = (k.clock, room.u);
        let area = p.clip_rect();
        let (x0, x1, foot) = (area.left() - 6.0 * u, area.right() + 6.0 * u, area.bottom());
        let mut m = Mesh::with_texture(table.id());
        for (y0, y1, v0, v1) in [(room.rail - 1.0 * u, room.felt, 10.0, 63.0), (room.felt, room.near, 63.0, 191.0), (room.near, foot + 6.0 * u, 191.0, 308.0)] {
            let own = Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
            quad(&mut m, Rect::from_min_max(pos2(0.0, v0 / 401.0), pos2(1.0, v1 / 401.0)), own.center(), own.size(), 0.0, Color32::WHITE);
        }
        p.add(Shape::mesh(m));
        let red = self.siren.map_or(0.0, |s| self.wails((clock - s) as f32));
        if red > 0.0 {
            pic(p, fx.id(), uv(bit::SOFT), pos2(room.head.center().x, room.felt), vec2(area.width() * 0.9, 120.0 * u), 0.0, light(RED, 0.30 * red));
        }
        // What they have in front of them, by how much that is among them; and the cards they've thrown away.
        let all: Vec<u64> = self.seats.iter().map(|s| s.pile).filter(|n| *n > 0).collect();
        let mean = all.iter().sum::<u64>() as f32 / all.len().max(1) as f32;
        for (i, s) in self.seats.iter().enumerate() {
            let x = room.seat(i);
            if s.pile > 0 && s.folds.is_none_or(|f| clock - f < 0.16) {
                let q = match s.pile as f32 / mean.max(1.0) {
                    r if r < 0.55 => CHIPS1,
                    r if r < 1.10 => CHIPS2,
                    r if r < 2.40 => CHIPS3,
                    _ => CHIPS4,
                };
                let size = vec2(q[2], q[3]) * 0.38 * u * (room.wide / (196.0 * u));
                let up = back(over((clock - s.piled) as f32, 0.0, 0.24));
                let at = pos2(x + room.wide * 0.27, room.felt + 29.0 * u);
                pic(p, fx.id(), uv(bit::SOFT), at, vec2(size.x * 1.35, 15.0 * u), 0.0, ink(Color32::BLACK, 0.55 * up));
                pic(p, parts.id(), piece_uv(q), at - vec2(0.0, size.y * 0.5 * up), size * vec2(1.0, up.max(0.05)), 0.0, Color32::WHITE);
            }
            if let Some(f) = s.folds {
                let e = out(over((clock - f) as f32, 0.10, 0.10 + THROWN));
                for (n, turn) in [(0.0f32, -0.34f32), (1.0, 0.22)] {
                    let from = pos2(x, room.rail - room.wide * 0.16);
                    let to = pos2(x + (n - 0.5) * 30.0 * u, room.felt + (15.0 + 5.0 * n) * u);
                    let at = from + (to - from) * e - vec2(0.0, 44.0 * u * (e * PI).sin());
                    card(p, at, 27.0 * u, turn + (1.0 - e) * (5.0 + n), 1.0 - 0.52 * e, smooth((clock - f) as f32, 0.04, 0.10));
                }
            }
        }
        // Who sits there; or what they have, or that they're out of it.
        for (i, s) in self.seats.iter().enumerate() {
            let own = room.named(i, foot);
            let there = s.who > 0 && s.gone.is_none();
            let words = match (self.party.is_some(), there) {
                (true, true) if s.folds.is_some() => "FOLDED".to_owned(),
                (true, true) if s.pile > 0 => commas(k.chips(s.pile)),
                (_, true) => NAMES[whose(&self.comes, i, s.who)].to_owned(),
                _ => "RESERVED".to_owned(),
            };
            let dim = !there || self.party.is_some() && s.folds.is_some();
            brass(p, plate.id(), own, if dim { Color32::from_gray(178) } else { Color32::WHITE });
            self.cut.draw(p, &letters, &words, own.center(), self.cut.fits(&words, own.height() * 0.60, own.width() * 0.78), 0.0, if dim { ink(Color32::WHITE, 0.90) } else { Color32::WHITE });
            let came = (clock - s.came) as f32;
            if there && came < 0.8 {
                pic(p, fx.id(), uv(bit::SOFT), own.center(), own.size() * vec2(1.3, 2.4), 0.0, light(GOLD, 0.7 * (1.0 - over(came, 0.0, 0.8))));
            }
        }
        let _ = now;
    }

    /// Whatever's in the air: sevens on their way to a chair, chips on their way to him, and what whoever's folded says.
    fn flies(&self, k: &Kit, p: &Painter, lay: &Lay, room: &Room) {
        let (Some(fx), Some(parts), Some(syms)) = (k.art.here("fx", How::AsItIs), k.art.here("parts", How::AsItIs), k.art.here("symbols", How::AsItIs)) else { return };
        let (clock, u) = (k.clock, room.u);
        for c in &self.tosses {
            let way = |s: f32| {
                let (from, to) = (drum_at(lay.reels, c.drum), room.face(c.seat));
                let e = s * s * (3.0 - 2.0 * s);
                from + (to - from) * e - vec2(0.0, 90.0 * u * (s * PI).sin())
            };
            let s = over((clock - c.since) as f32, 0.0, TOSS);
            let mut m = Mesh::with_texture(fx.id());
            let tail: Vec<(Pos2, f32, Color32)> = (0..10).map(|j| (way((s - 0.030 * j as f32).max(0.0)), 17.0 * u * (1.0 - j as f32 / 10.0), light(GOLD, 0.8 * (1.0 - j as f32 / 10.0)))).collect();
            ribbon(&mut m, uv(bit::BAND), &tail);
            quad(&mut m, uv(bit::SOFT), way(s), Vec2::splat(120.0 * u), 0.0, light(GOLD, 0.65));
            p.add(Shape::mesh(m));
            pic(p, syms.id(), sixteenth(SEVEN as usize), way(s), Vec2::splat(u * (92.0 - 34.0 * s)), s * TAU, Color32::WHITE);
        }
        for c in self.stacks.iter().filter(|c| clock >= c.since) {
            let s = over((clock - c.since) as f32, 0.0, PAYS);
            let from = pos2(room.seat(c.seat) + room.wide * 0.27, room.felt + 8.0 * u);
            let e = smooth(s, 0.0, 0.94);
            let at = from + (lay.sum - from) * e - vec2(0.0, 74.0 * u * (s * PI).sin());
            let a = 1.0 - over(s, 0.88, 1.0);
            pic(p, fx.id(), uv(bit::SOFT), at, Vec2::splat(120.0 * u), 0.0, light(GOLD, 0.55 * a));
            pic(p, parts.id(), piece_uv(CHIPS2), at + vec2(0.0, 6.0 * u), sized(CHIPS2, 48.0 * u), 0.0, ink(Color32::WHITE, a));
            let text = if c.times > 1 { format!("{}x{}", c.times, c.text) } else { c.text.clone() };
            let half = k.glyphs.wide(&text, 36.0 * u) / 2.0 + 6.0 * u;
            let x = at.x.clamp(lay.area.left() + half, (lay.area.right() - half).max(lay.area.left() + half));
            k.number(p, &text, pos2(x, at.y - 32.0 * u), 36.0 * u, a * smooth(s, 0.14, 0.28));
        }
        for (i, since) in &self.folds {
            let t = (clock - since) as f32;
            let a = 1.0 - over(t, 0.70, 0.95);
            if a > 0.0 {
                k.sign(p, 10, pos2(room.seat(*i), room.rail - 7.0 * u), vec2(room.apart * 0.90, 50.0 * u), back(over(t, 0.0, 0.20)), a);
            }
        }
    }

    /// The red light that goes round, over all of it.
    fn beams(&self, k: &Kit, p: &Painter, room: &Room) {
        let (Some(since), Some(fx)) = (self.siren, k.art.here("fx", How::AsItIs)) else { return };
        let t = (k.clock - since) as f32;
        let a = smooth(t, 0.0, 0.08) * (1.0 - smooth(t, SIRENS as f32 - 0.4, SIRENS as f32));
        let at = room.on(LAMP) - vec2(0.0, WIDE.siren * room.f() * 0.52);
        let red = self.wails(t);
        // (Darker first: red light on what's teal is only grey.)
        p.rect_filled(p.clip_rect(), 0.0, ink(Color32::from_rgb(24, 0, 4), 0.36 * a));
        p.rect_filled(p.clip_rect(), 0.0, light(Color32::from_rgb(160, 8, 0), 0.24 * a * (0.30 + 0.70 * red)));
        let mut m = Mesh::with_texture(fx.id());
        for q in 0..2 {
            let turn = t * TAU * 1.05 + q as f32 * PI;
            let (s, c) = turn.sin_cos();
            let near = 0.55 + 0.45 * c;
            let to = at + vec2(s * 820.0, 90.0 * c) * room.u;
            let way: Vec<(Pos2, f32, Color32)> = (0..8).map(|j| j as f32 / 7.0).map(|e| (at + (to - at) * e, (16.0 + 150.0 * e) * room.u, light(RED, 0.62 * a * near * (1.0 - e)))).collect();
            ribbon(&mut m, uv(bit::BAND), &way);
        }
        quad(&mut m, uv(bit::SOFT), at, Vec2::splat(330.0 * room.u), 0.0, light(RED, 0.75 * a * (0.4 + 0.6 * red)));
        p.add(Shape::mesh(m));
    }

    fn strewn(&self, p: &Painter, now: f64) {
        let mut m = Mesh::default();
        for c in &self.papers {
            let t = (now - c.born) as f32;
            let a = over(t, 0.0, 0.05) * (1.0 - over(t, c.life - 0.35, c.life));
            let flat = (t * c.flips + c.turn * 3.0).cos();
            let (s, k) = c.turn.sin_cos();
            let (x, y) = (vec2(k, s) * c.big * 0.5, vec2(-s, k) * c.big * 0.36 * flat);
            let own = ink(mix(c.c, if flat > 0.0 { Color32::WHITE } else { Color32::BLACK }, 0.22 * flat.abs()), a);
            let first = m.vertices.len() as u32;
            for at in [c.at - x - y, c.at + x - y, c.at + x + y, c.at - x + y] {
                m.colored_vertex(at, own);
            }
            m.add_triangle(first, first + 1, first + 2);
            m.add_triangle(first, first + 2, first + 3);
        }
        p.add(Shape::mesh(m));
    }
}

/// A playing card, its back up: so high, turned, and as flat as it lies.
fn card(p: &Painter, at: Pos2, high: f32, turn: f32, flat: f32, a: f32) {
    let own = |k: f32| {
        let half = vec2(high * 0.36, high * 0.5) - Vec2::splat(high * k);
        let (s, c) = turn.sin_cos();
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
            let q = vec2(half.x * x, half.y * y);
            at + vec2(q.x * c - q.y * s, (q.x * s + q.y * c) * flat)
        })
    };
    p.add(Shape::convex_polygon(own(0.0).to_vec(), ink(Color32::from_rgb(250, 246, 238), a), Stroke::new(0.8_f32, ink(Color32::BLACK, 0.45 * a))));
    p.add(Shape::convex_polygon(own(0.075).to_vec(), ink(Color32::from_rgb(196, 32, 38), a), Stroke::NONE));
    p.add(Shape::convex_polygon(own(0.20).to_vec(), ink(Color32::from_rgb(232, 92, 84), a), Stroke::NONE));
}

/// What the phoenix does: it spreads its wings.
const SPREADS: usize = 0;

impl Scene for Bluff {
    type Beat = Beat;
    const LOOK: Look = Look {
        file,
        numbers: include_str!("../assets/bluff/numbers.json"),
        titles: include_str!("../assets/bluff/titles.json"),
        plate: None,
        letters: Some(("gilt", include_str!("../assets/bluff/gilt.json"))),
        signs: include_str!("../assets/bluff/signs.json"),
        signed: &SIGNS,
        gold: GOLD,
        night: NIGHT,
        lights: [GOLD, EMBER, Color32::from_rgb(240, 86, 110), Color32::from_rgb(170, 120, 255), RED],
        sign: 3,
        asks: "How many candles? Each way is worth the same.",
        home: "You unwrapped",
    };
    const CAST: Cast = Cast { film: "him", pieces: include_str!("../assets/bluff/him.json"), moods: &[Mood { stands: "stands1", into: &[None], sways: 0.0 }], acts: &[Act(&["spreads"])], joy: Some(SPREADS) };

    fn new() -> Bluff {
        Bluff {
            cut: Letters::read(include_str!("../assets/bluff/letters.json")),
            drums: SHOW.map(|stop| Drum { stop: stop as f64, go: Go::Stands }),
            stops: SHOW,
            shown: [CAUGHT + 1; REELS],
            faced: false,
            faces: faces(),
            pulled: -10.0,
            levered: -10.0,
            arm: Arm::Own,
            waits: None,
            lit: None,
            held: [None; REELS],
            bangs: -10.0,
            bonks: 0,
            siren: None,
            said: None,
            speaks: 0.0,
            seats: [NOBODY; SEATS],
            comes: comes(&[]),
            kept: (0, 0),
            arrived: 0,
            tosses: Vec::new(),
            stacks: Vec::new(),
            folds: Vec::new(),
            party: None,
            asked: None,
            risen: None,
            dips: -10.0,
            deep: 0.0,
            lean: 0.0,
            tied: 0.0,
            nod: Vec2::ZERO,
            nods: Vec2::ZERO,
            hat: 0.0,
            hats: 0.0,
            gaze: Vec2::ZERO,
            look: None,
            lids: [0.16, 0.0],
            blink: -10.0,
            glad: -10.0,
            sad: -10.0,
            dazzled: -10.0,
            hand: RESTS,
            hands: (Vec2::ZERO, 0.0),
            pool: (Rolls::stands(0), 0),
            mouse: None,
            papers: Vec::new(),
            strewn: 0.0,
            due: VecDeque::new(),
        }
    }

    fn beats(b: Beats) -> Vec<Beat> {
        if let Beats::Bluff(b) = b { b } else { Vec::new() }
    }

    fn lays(&self, area: Rect) -> Lay {
        self.room(area).lay(area)
    }

    fn sizes(&self, area: Rect) -> Lay {
        Room::of(area, 0.0, Vec2::ZERO).lay(area)
    }

    fn pics(&mut self, k: &mut Kit, ctx: &Context, lay: &Lay) -> bool {
        let dots = ctx.pixels_per_point();
        let area = lay.area;
        let room = Room::of(area, 0.0, Vec2::ZERO);
        let u = room.u * dots;
        let cell = lay.reels.height() / 2.0 / ROUND.sin() * STEP * dots;
        let sky = (area.width().max(area.height() * 16.0 / 9.0) * 1.04 * dots) as u32;
        // (What's cut into brass is small; the plates on the cards and on his chin are not: those have pictures of their own.)
        let words = |high: f32| ((2048.0 * high * dots / 96.0) as u32).clamp(512, 2048);
        let a = &mut k.art;
        let all = [
            a.pic(ctx, "symbols", How::AsItIs, ((cell * 4.0 * 1.30) as u32).clamp(256, 1536)),
            a.pic(ctx, "symbols", How::White, ((cell * 2.0) as u32).clamp(256, 768)),
            a.pic(ctx, "blurs", How::AsItIs, ((cell * 8.0) as u32).clamp(512, 2048)),
            a.pic(ctx, "parts", How::AsItIs, ((1536.0 * u / 2.2) as u32).clamp(384, 1536)),
            a.pic(ctx, "guests", How::AsItIs, ((room.wide * dots * 6.0) as u32).clamp(512, 2688)),
            a.pic(ctx, "table", How::AsItIs, ((area.width() * 1.02 * dots) as u32).min(2720)),
            a.pic(ctx, "plate", How::AsItIs, ((room.named(0, area.bottom()).width() * dots) as u32).clamp(192, 1000)),
            a.pic(ctx, "letters", How::AsItIs, words(room.named(0, area.bottom()).height() * 0.60)),
            a.pic(ctx, "capitals", How::AsItIs, words(PLAQUE.height() * room.f() * 0.54)),
            a.pic(ctx, "frame", How::AsItIs, (lay.frame.width() * dots) as u32),
            a.pic(ctx, "logo", How::AsItIs, ((300.0 * u) as u32).min(1300)),
            a.pic(ctx, "back", How::AsItIs, sky),
        ];
        // (The party's there by the time it's seen: from when one more would do.)
        if self.asked.is_some() || self.party.is_some() || self.there() + 2 >= SEATS || self.arrived > 0 || self.deep > 0.0 {
            a.pic(ctx, "laughs", How::AsItIs, ((room.wide * dots * 6.0) as u32).clamp(512, 2688));
        }
        if self.asked.is_some() || self.party.is_some() || self.there() + 1 >= SEATS || self.deep > 0.0 {
            a.pic(ctx, "faces", How::AsItIs, ((cell * 6.0) as u32).clamp(512, 1728));
            a.pic(ctx, "faceblurs", How::AsItIs, ((cell * 9.0) as u32).clamp(512, 2304));
            a.pic(ctx, "night", How::AsItIs, sky);
            a.pic(ctx, "plaque", How::AsItIs, ((area.width().min(area.height() * 1.7) * 0.24 * dots) as u32).clamp(256, 1000));
        }
        if k.actor.filmless() {
            a.pic(ctx, "him", How::AsItIs, ((640.0 * u) as u32).min(960));
        }
        all.iter().all(Option::is_some)
    }

    fn leaves(&mut self, k: &mut Kit, spun: bool, house: &mut dyn House) {
        self.due.clear();
        (self.lit, self.waits, self.held, self.asked, self.arrived, self.siren) = (None, None, [None; REELS], None, 0, None);
        self.risen = None;
        self.tosses.clear();
        self.stacks.clear();
        self.folds.clear();
        if self.party.is_some() {
            self.goes_home(k, house);
        }
        self.remembers(k);
        if spun {
            self.pulls(k.clock, house);
        }
    }

    fn stays(&mut self, k: &mut Kit) {
        // (They run back to where they were.)
        for (i, d) in self.drums.iter_mut().enumerate().filter(|(_, d)| d.turning(k.clock)) {
            d.ends(k.clock, self.stops[i], k.clock + 0.30 + 0.10 * i as f64, 0.16, 1.0);
        }
    }

    fn homes(&mut self, k: &mut Kit, house: &mut dyn House) {
        if self.party.is_some() {
            self.goes_home(k, house);
            self.remembers(k);
        } else if (k.kept, k.play) != self.kept && self.due.is_empty() {
            self.remembers(k);
        }
    }

    fn begins(&mut self, k: &mut Kit, beat: &Beat, next: &VecDeque<Beat>, now: f64, lay: &Lay, house: &mut dyn House) -> f32 {
        let since = k.clock;
        self.settles(k, now, lay, house);
        let room = self.room(lay.area);
        let (side, u) = (lay.side(), room.u);
        let pace = k.pace() as f64;
        match beat {
            Beat::Reels { stops } => {
                (self.arrived, self.lit, self.held) = (0, None, [None; REELS]);
                if !self.drums.iter().any(|d| d.turning(since)) {
                    self.pulls(since, house);
                }
                // (They've all come to turn as fast as they do before the first of them is told where to stop.)
                let told = (self.pulled + 0.34).max(since);
                let first = (self.pulled + FIRST).max(told + 0.30);
                let wait = worth_waiting(on_line(*stops));
                let mut last = first;
                for (i, stop) in stops.iter().enumerate() {
                    let (more, slow) = wait.filter(|_| i == REELS - 1).map_or((0.0, 0.10), |w| (w.0, w.1));
                    last = first + NEXT * i as f64 + more;
                    self.later(told, Due::Ends(i, *stop, last, slow, 1.0));
                }
                self.stops = *stops;
                let after = if matches!(next.front(), Some(Beat::Nudge { .. } | Beat::Hold { .. } | Beat::Bluff { .. })) { RISES } else { 0.19 };
                // (A blow takes longer to raise than to land.)
                if matches!(next.front(), Some(Beat::Nudge { .. })) {
                    self.bangs = last + after;
                }
                (last + after - since) as f32
            }
            Beat::Nudge { reel, stops } => {
                (self.bangs, self.stops, self.held) = (since, *stops, [None; REELS]);
                self.later(since + HITS, Due::Drops(*reel as usize, stops[*reel as usize]));
                house.sound(Sound { name: "winds", loud: 0.8, pan: -0.3, cents: 0 });
                HITS as f32 + 0.44
            }
            Beat::Hold { reel, stops } => {
                let r = *reel as usize;
                let again = self.held.iter().any(Option::is_some);
                self.stops = *stops;
                self.held = std::array::from_fn(|i| (i != r).then_some(since));
                self.calls(k, if again { 8 } else { 1 }, 0.80, lay);
                house.sound(Sound { name: "hold", loud: 1.0, pan: -pan(r), cents: if again { 200 } else { 0 } });
                self.nods += vec2(0.0, 44.0);
                self.drums[r].turns(since + 0.16, 1.0);
                self.look = Some((drum_at(lay.reels, r), since + 1.3));
                self.later(since + 0.46, Due::Ends(r, stops[r], since + 1.14, 0.44, 1.0));
                self.later(since + 0.40, Due::Plays("wait", 0.8, pan(r), 200));
                (self.waits, self.lit) = (Some((since + 0.30, 0.6)), None);
                1.14 + 0.05 + 0.16
            }
            Beat::Bluff { stops } => {
                (self.siren, self.lit, self.stops, self.held) = (Some(since), None, *stops, [None; REELS]);
                k.hush();
                k.say(SIGNS[2], lay.reels.center(), 1.2, RED);
                house.sound(Sound { name: "siren", loud: 1.0, pan: 0.0, cents: 0 });
                k.fx.flash(now, RED, 0.10, 0.4);
                k.fx.shake(now, 5.0, 0.6);
                self.nods += vec2(44.0, -88.0);
                self.later(since + 0.08, Due::Says("bluff", 1.0, 0));
                self.later(since + 0.34, Due::Whirls(*stops, since + 1.30));
                1.30 + 0.22
            }
            Beat::Pays { line, .. } => {
                let top = line.kind == PHOENIX;
                // (The phoenix: what the pool's worth at this bet, on top of what it pays.)
                let won = line.pays + if top { phoenix_wins(k.pots[0]) } else { 0 };
                self.lit = Some((line.on, since));
                self.waits = None;
                self.glad = since + 1.6;
                k.won += won;
                k.chain += 1;
                k.counts(k.paid + k.won, 0.35);
                let on: Vec<usize> = (0..REELS).filter(|i| line.on >> i & 1 != 0).collect();
                let below = vec2(0.0, lay.reels.height() * 0.36);
                let over: Vec<Pos2> = on.iter().map(|i| drum_at(lay.reels, *i) + below).collect();
                let mid = pos2(over.iter().map(|q| q.x).sum::<f32>() / over.len().max(1) as f32, lay.reels.center().y + below.y);
                for (j, i) in on.iter().enumerate() {
                    let at = drum_at(lay.reels, *i);
                    self.later(since + 0.07 * j as f64, Due::Plays("win", 0.62, pan(*i), climb(j + if line.times > 1 { 3 } else { 0 })));
                    k.fx.sparks(now, at, 10, side * 4.2, side * 0.13, GOLD, 0.55, Layer::Board);
                }
                if top {
                    self.risen = Some(since);
                    self.dazzled = since + 6.0;
                    k.crowned = Some((7, 5));
                    k.hush();
                    k.say(SIGNS[7], lay.reels.center(), 1.2, GOLD);
                    k.fx.flash(now, EMBER, 0.28, 0.9);
                    k.fx.shake(now, 12.0, 1.0);
                    house.sound(Sound { name: "phoenix", loud: 1.0, pan: 0.4, cents: 0 });
                    self.later(since + 1.45, Due::Says("nobluff", 1.0, 0));
                    if let Some(s) = room.side {
                        let from = s.bird.min + s.bird.size() * vec2(0.52, 0.36);
                        k.fx.sparks(now + 0.55 / pace, from, 60, 620.0 * u, 26.0 * u, EMBER, 1.4, Layer::Over);
                    }
                    return 3.2;
                }
                k.tells(won, &over, mid, 0.74, 0.0, lay);
                let worth = won as f32 / 100.0;
                if worth >= 4.0 {
                    k.fx.flash(now, GOLD, 0.14, 0.28);
                    k.fx.shake(now, 3.0 + worth.sqrt().min(7.0), 0.30);
                    house.sound(Sound { name: "coins", loud: 0.9, pan: 0.0, cents: 0 });
                    self.nods += vec2(0.0, 58.0);
                }
                if line.kind == SEVEN {
                    self.dazzled = since + 2.6;
                    house.sound(Sound { name: "sevens", loud: 1.0, pan: 0.0, cents: 0 });
                    for x in [lay.reels.left(), lay.reels.right()] {
                        self.strews(k, now, pos2(x, lay.reels.bottom()), 34, u, 1.5);
                    }
                    return 1.45;
                }
                if worth >= 8.0 { 1.15 } else { 0.85 }
            }
            Beat::Comes { seat, who } => {
                let i = *seat as usize;
                let sevens: Vec<usize> = on_line(self.stops).iter().enumerate().filter(|(_, s)| **s == SEVEN).map(|(i, _)| i).collect();
                let drum = sevens.get(self.arrived % sevens.len().max(1)).copied().unwrap_or(1);
                self.arrived += 1;
                self.tosses.push(Toss { drum, seat: i, since });
                self.look = Some((room.face(i), since + 0.9));
                house.sound(Sound { name: "toss", loud: 0.75, pan: seat_pan(i), cents: 100 * i as i32 });
                self.later(since + TOSS as f64, Due::Sits(i, *who));
                let more = next.iter().filter(|b| matches!(b, Beat::Comes { .. })).count();
                match more {
                    0 => TOSS + 0.55,
                    n if n + self.arrived > 4 => 0.17,
                    _ => 0.28,
                }
            }
            Beat::Over { .. } => {
                // (Nothing, and nobody: he takes it as it is.)
                if k.won == 0 && self.arrived == 0 {
                    self.sad = since + 1.1;
                }
                banked(k);
                self.held = [None; REELS];
                0.05
            }
            Beat::Party { big } => {
                banked(k);
                (self.asked, self.lit) = (Some(*big), None);
                self.glad = since + 4.0;
                k.hush();
                k.say(SIGNS[self.sign(k)], lay.reels.center(), 1.2, GOLD);
                house.sound(Sound { name: "party", loud: 1.0, pan: 0.0, cents: 0 });
                self.later(since + 1.40, Due::Says("birthday", 1.0, 0));
                self.happens(k, Due::Laughs(1.3), now, lay, house);
                k.fx.flash(now, GOLD, 0.15, 0.6);
                k.fx.shake(now, 6.0, 0.7);
                for x in [0.02, 0.98] {
                    self.strews(k, now, pos2(lay.area.left() + lay.area.width() * x, room.rail), 46, u, 2.0);
                }
                f32::INFINITY
            }
            Beat::Begins { candles, big, table, stacks } => {
                k.cards_down();
                (self.asked, self.lit, self.faced, self.siren) = (None, None, true, None);
                self.party = Some(Party { big: *big, all: (*candles as usize).clamp(1, 3), burn: 0, lit: [-10.0; 3], outs: [-10.0; 3], pulls: 0, whole: false });
                house.music(Some(if *big == HIGH { "night" } else { "party" }));
                // (His drums have their faces on by the time there's somebody to be seen on them; what lies there first is what's there when nobody is.)
                self.shown = [CAUGHT + 1, CAUGHT + 2, CAUGHT + 3];
                for (i, what) in self.shown.into_iter().enumerate() {
                    self.drums[i].turns(since - 0.3, 1.0);
                    let stop = self.finds(what, i);
                    self.drums[i].ends(since, stop, since + 0.72 + 0.10 * i as f64, 0.20, 1.0);
                }
                for (i, who) in table.iter().enumerate() {
                    let s = &mut self.seats[i];
                    if s.who != *who || s.gone.is_some() {
                        *s = Seat { who: *who, came: since + 0.10 + 0.06 * i as f64, ..NOBODY };
                    }
                    (s.pile, s.folds, s.laughs) = (0, None, None);
                    self.later(since + 0.50 + 0.07 * i as f64, Due::Piles(i, stacks[i] as u64));
                }
                for j in 0..*candles as usize {
                    self.later(since + 1.00 + 0.15 * j as f64, Due::Lights(j));
                }
                k.fx.flash(now, EMBER, 0.14, 0.5);
                1.85
            }
            Beat::Pull { drums, candles } => {
                if let Some(p) = &mut self.party {
                    p.pulls += 1;
                }
                (self.lit, self.shown, k.chain) = (None, *drums, 0);
                self.pulls(since, house);
                let nobody = !drums.iter().any(|v| self.counts(*v));
                // (With the last candle, and nobody on the first two, the last one takes its time.)
                let hangs = !drums[..2].iter().any(|v| self.counts(*v)) && self.party.is_some_and(|p| p.burn == 1);
                let mut last = since;
                for (i, what) in drums.iter().enumerate() {
                    let (more, slow) = if hangs && i == REELS - 1 { (0.90, 0.80) } else { (0.0, 0.10) };
                    last = since + 0.72 + 0.20 * i as f64 + more;
                    let stop = self.finds(*what, i);
                    self.later(since + 0.34, Due::Ends(i, stop, last, slow, 1.0));
                }
                let long = (last - since) as f32 + 0.05;
                if nobody {
                    // (What there was instead, if it wasn't only those who've folded.)
                    if let Some(v) = [1, 0, 2].map(|i| drums[i]).into_iter().find(|v| *v > CAUGHT) {
                        let i = (v - CAUGHT - 1).min(2) as usize;
                        self.later(last + 0.12, Due::Calls(11 + i));
                        self.later(last + 0.14, [Due::Says("socks", 0.95, 0), Due::Says("potato", 0.95, 0), Due::Says("brick", 0.95, 0)].into_iter().nth(i).unwrap());
                    }
                    self.later(last + 0.30, Due::Blows(*candles as usize));
                    return long + 1.0;
                }
                // (Somebody's there: the candles that had gone out are lit again.)
                let burn = self.party.map_or(0, |p| p.burn);
                for (n, j) in (burn..*candles as usize).enumerate() {
                    self.later(last + 0.10 + 0.08 * n as f64, Due::Lights(j));
                }
                long + 0.16
            }
            Beat::Folds { seat, times, caught, pays } => {
                let i = *seat as usize;
                let on = (0..REELS).filter(|r| self.shown[*r] == if *caught { CAUGHT } else { *seat }).fold(0, |b, r| b | 1 << r);
                self.lit = Some((on, since));
                if *caught {
                    self.siren = Some(since);
                    self.calls(k, 2, 0.95, lay);
                    house.sound(Sound { name: "siren", loud: 0.9, pan: 0.0, cents: 200 });
                    self.later(since + 0.08, Due::Says("bluff", 1.0, 200));
                }
                let s = &mut self.seats[i];
                (s.folds, s.laughs) = (Some(since), Some((since + 0.05, since + 1.15)));
                self.folds.push((i, since));
                self.stacks.push(Stack { seat: i, since: since + 0.16, text: commas(k.chips(*pays)), times: *times });
                self.look = Some((room.face(i), since + 0.7));
                k.won += *pays;
                k.chain += 1;
                house.sound(Sound { name: "fold", loud: 0.95, pan: seat_pan(i), cents: 0 });
                house.sound(Sound { name: "win", loud: 0.70, pan: seat_pan(i), cents: climb(k.chain - 1 + self.seats.iter().filter(|s| s.folds.is_some()).count()) });
                self.later(since + 0.16 + PAYS as f64 * 0.92, Due::Counts);
                self.later(since + 0.16 + PAYS as f64 * 0.92, Due::Plays("coins", 0.55, 0.0, 0));
                self.strews(k, now, room.face(i) - vec2(0.0, room.wide * 0.2), 10, u, 0.8);
                self.nods += vec2(0.0, -34.0);
                self.glad = since + 1.0;
                let long = if matches!(next.front(), Some(Beat::Folds { .. })) { 0.62 } else { 0.98 };
                if *caught { long + 0.45 } else { long }
            }
            Beat::Whole { pays, stacks } => {
                if let Some(p) = &mut self.party {
                    p.whole = true;
                }
                k.won += *pays;
                k.hush();
                k.say(SIGNS[5], lay.reels.center(), 1.2, GOLD);
                house.sound(Sound { name: "whole", loud: 1.0, pan: 0.0, cents: 0 });
                self.happens(k, Due::Laughs(2.0), now, lay, house);
                self.later(since + 1.05, Due::Calls(6));
                self.later(since + 1.05, Due::Counts);
                self.later(since + 1.05, Due::Plays("slam", 0.9, 0.0, 200));
                // (He'd never won a hand.)
                self.later(since + 1.95, Due::Says("iwin", 1.0, 0));
                self.later(since + 2.05, Due::Again(*stacks));
                (self.glad, self.dazzled) = (since + 2.6, since + 2.2);
                if k.crowned.is_none() {
                    k.crowned = Some((5, 2));
                }
                k.fx.flash(now, GOLD, 0.20, 0.7);
                k.fx.shake(now, 9.0, 0.8);
                for x in [0.10, 0.36, 0.64, 0.90] {
                    self.strews(k, now, pos2(lay.area.left() + lay.area.width() * x, room.rail), 30, u, 1.8);
                }
                2.05 + 0.50
            }
            Beat::Again { candles } => {
                k.hush();
                k.say(SIGNS[8], lay.reels.center(), 1.1, GOLD);
                house.sound(Sound { name: "phoenix", loud: 1.0, pan: 0.4, cents: 0 });
                // It sends its embers over to them.
                if let Some(s) = room.side {
                    let from = s.bird.min + s.bird.size() * vec2(0.50, 0.34);
                    let to = room.cake - vec2(0.0, room.iced * 1.2);
                    for i in 0..26 {
                        let (x, y, l) = (k.fx.dice().range(-1.0, 1.0), k.fx.dice().range(-1.0, 1.0), k.fx.dice().range(0.62, 0.95));
                        let vel = (to - from) / l + vec2(x * 60.0, y * 60.0 - 210.0) * u;
                        k.fx.add(Bit { at: from + vec2(x, y) * 26.0 * u, vel, fall: 420.0 * u, size: (30.0 * u, 15.0 * u), born: now + (0.60 + 0.012 * i as f64) / pace, life: l, cell: bit::SPARK, c: EMBER, a: 1.0, long: 2.2, layer: Layer::Over, ..Default::default() });
                    }
                }
                for j in 0..*candles as usize {
                    self.later(since + 1.42 + 0.14 * j as f64, Due::Lights(j));
                }
                self.glad = since + 2.4;
                2.35
            }
            Beat::Out => {
                self.dips = since;
                k.hush();
                k.say(SIGNS[14], lay.reels.center(), 1.1, GOLD);
                house.sound(Sound { name: "out", loud: 1.0, pan: 0.0, cents: 0 });
                self.sad = since + 0.9;
                self.later(since + 1.05, Due::Laughs(3.0));
                self.later(since + 1.05, Due::Plays("cheer", 1.0, 0.0, 0));
                1.95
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
        let spreads = |after, waited| Some(Cue { act: SPREADS, after, waited });
        match beat {
            Beat::Pays { line, .. } if line.kind == PHOENIX => spreads(0.55, MOMENT),
            Beat::Party { .. } => spreads(0.70, MOMENT),
            Beat::Again { .. } => spreads(0.62, 0.0),
            _ => None,
        }
    }

    fn held(&self, beat: &Beat) -> bool {
        matches!(beat, Beat::Pays { .. })
    }

    fn takes(&self, _k: &Kit, beat: &Beat) -> f32 {
        match beat {
            Beat::Reels { .. } => 1.2,
            Beat::Nudge { .. } => HITS as f32 + 0.44,
            Beat::Hold { .. } => 1.35,
            Beat::Bluff { .. } => 1.52,
            Beat::Pays { .. } => 0.85,
            Beat::Comes { .. } => 0.28,
            Beat::Over { .. } => 0.05,
            Beat::Party { .. } => f32::INFINITY,
            Beat::Begins { .. } => 1.85,
            Beat::Pull { .. } => 1.3,
            Beat::Folds { .. } => 0.62,
            Beat::Whole { .. } => 2.55,
            Beat::Again { .. } => 2.35,
            Beat::Out => 1.95,
            Beat::Most => 0.4,
        }
    }

    fn goes_on(&mut self, k: &mut Kit, d: &mut Doing<Beat>, more: bool, now: f64, _lay: &Lay, _house: &mut dyn House) -> bool {
        let t = (k.clock - d.since) as f32;
        match &d.beat {
            Beat::Party { .. } => {
                if d.step == 0 && k.called_out(t, 1.35, now) {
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
            let Some((_, what)) = self.due.pop_front() else { break };
            self.happens(k, what, now, lay, house);
        }
        self.tosses.retain(|c| clock - c.since < TOSS as f64);
        self.stacks.retain(|c| clock - c.since < PAYS as f64);
        self.folds.retain(|c| clock - c.1 < 1.0);
        for s in &mut self.seats {
            if s.gone.is_some_and(|g| clock - g > GOES as f64) {
                *s = NOBODY;
            }
            if s.laughs.is_some_and(|l| clock > l.1) {
                s.laughs = None;
            }
        }
        if self.siren.is_some_and(|s| clock - s > SIRENS) {
            self.siren = None;
        }
        if let Arm::Held(from) = self.arm {
            if !k.still || self.party.is_some() || self.asked.is_some() {
                self.arm = Arm::Goes(from, clock);
            }
        }

        // The party's over, and what it came to has been seen.
        if k.still && self.due.is_empty() {
            self.risen = None;
            if self.party.is_some() {
                self.goes_home(k, house);
            }
        }
        let quiet = self.party.is_none() && self.asked.is_none() && self.tosses.is_empty() && self.seats.iter().all(|s| s.gone.is_none());
        if (k.kept, k.play) != self.kept && quiet && self.due.is_empty() && k.still {
            self.remembers(k);
        }

        let dt = dt.min(0.05);
        let eases = |at: &mut f32, to: f32, fast: f32| {
            *at += (to - *at) * (1.0 - (-fast * dt).exp());
            if (to - *at).abs() < 0.002 {
                *at = to;
            }
        };
        let on = self.party.is_some();
        eases(&mut self.deep, f32::from(on || self.asked.is_some()), 2.6);
        eases(&mut self.lean, f32::from(on), 4.2);
        eases(&mut self.tied, f32::from(k.play == 1 && !on && self.asked.is_none()), 7.0);
        let worth = k.stake(k.pots[0] / 1000);
        if self.pool.1 != k.bet || self.pool.0.most() == 0 {
            self.pool = (Rolls::stands(worth), k.bet);
        } else {
            self.pool.0.goes(worth, now);
        }

        // While he says something, his lamp and his jaw go with every syllable of it.
        let was = self.speaks;
        self.speaks = self.said.map_or(0.0, |(since, at)| at.iter().map(|s| (now - since) as f32 - s).map(|t| smooth(t, -0.02, 0.03) * (1.0 - smooth(t, 0.06, 0.21))).fold(0.0, f32::max));
        if self.speaks > 0.5 && was <= 0.5 {
            self.nods += vec2(0.0, 42.0);
        }

        // His head's on a spring; what's on it is on one of its own.
        let trembles = self.waits.map_or(0.0, |w| w.1) * 620.0 + if self.siren.is_some() { 700.0 } else { 0.0 };
        for _ in 0..2 {
            let h = dt / 2.0;
            let pull = self.nod * -NODS.0 - self.nods * NODS.1 + vec2((clock * 61.0).sin() as f32, (clock * 47.0).cos() as f32) * trembles;
            self.nods += pull * h;
            self.nod += self.nods * h;
            self.hats += (-self.hat * HATS.0 - self.hats * HATS.1 - pull.x * 0.013 - pull.y * 0.005) * h;
            self.hat = (self.hat + self.hats * h).clamp(-0.5, 0.5);
        }

        // What he looks at: whoever comes or folds, the drum that's still to stop, the pointer, or this and that.
        let room = self.room(lay.area);
        let eyes = room.on(pos2(1149.0, 14.0));
        let idle = |s: &Bluff| {
            let n = (now / 2.7) as u64;
            match (hash(n, 71) * 6.0) as usize {
                0 => s.seats.iter().position(|s| s.who > 0).map(|i| room.face(i)),
                1 => room.side.map(|s| s.bird.min + s.bird.size() * vec2(0.45, 0.25)),
                2 => Some(eyes + vec2(-380.0, -60.0) * room.u),
                3 => Some(eyes + vec2(60.0, -260.0) * room.u),
                _ => None,
            }
        };
        let at = match self.look.filter(|l| clock < l.1) {
            Some((at, _)) => Some(at),
            None => match (0..REELS).find(|i| self.drums[*i].turning(clock)) {
                Some(i) => Some(drum_at(lay.reels, i)),
                None if self.lit.is_some() && !k.still => Some(lay.reels.center()),
                None => self.mouse.filter(|m| now - m.1 < 2.5).map(|m| m.0).or_else(|| idle(self)),
            },
        };
        let to = at.map_or(Vec2::ZERO, |at| {
            let d = (at - eyes) / (vec2(380.0, 330.0) * room.u);
            d / d.length().max(1.0)
        });
        self.gaze += (to - self.gaze) * (1.0 - (-11.0 * dt).exp());

        // His lids: he keeps a straight face, as far as he can.
        let (up, down) = match () {
            _ if self.siren.is_some() || self.waits.is_some_and(|w| w.1 >= 0.4) || matches!(self.arm, Arm::Held(_)) => (0.0, 0.0),
            _ if clock < self.sad => (0.46, 0.0),
            _ if clock < self.glad => (0.06, 0.33),
            _ if self.drums.iter().any(|d| d.turning(clock)) => (0.07, 0.0),
            _ => (0.20, 0.0),
        };
        eases(&mut self.lids[0], up, 15.0);
        eases(&mut self.lids[1], down, 15.0);
        if clock - self.blink > 2.4 + 3.4 * hash((self.blink * 10.0).max(0.0) as u64, 72) as f64 {
            self.blink = clock;
        }

        // His left hand: it hangs there, or it bangs on him, or it holds his cake.
        let (own, t) = (room.f(), clock - self.bangs);
        let holds = ((room.cake + vec2(0.0, 27.0 * room.u) - room.head.min) / own, 0.0);
        let sways = (RESTS.0 + vec2((now * 0.9).sin() as f32 * 12.0, (now * 0.7).cos() as f32 * 9.0), RESTS.1 + 0.05 * (now * 0.8).sin() as f32);
        let (to, fast) = match t {
            t if (-RISES..HITS - 0.11).contains(&t) => (RAISED, 9.0),
            t if (0.0..HITS + 0.05).contains(&t) => (STRIKES, 45.0),
            t if (0.0..HITS + 0.34).contains(&t) => (RAISED, 10.0),
            _ if on => (holds, 13.0),
            _ if clock < self.dazzled => ((RAISED.0 + vec2(-60.0, 90.0 + 60.0 * (clock * 6.3).sin() as f32), -0.25 + 0.30 * (clock * 6.3).cos() as f32), 8.0),
            _ => (sways, 5.5),
        };
        // (By the game's own clock: a blow lands when it's to at any pace.)
        let step = dt * k.pace();
        glides(&mut self.hand.0.x, &mut self.hands.0.x, to.0.x, fast, step);
        glides(&mut self.hand.0.y, &mut self.hands.0.y, to.0.y, fast, step);
        glides(&mut self.hand.1, &mut self.hands.1, to.1, fast, step);

        // Paper comes down, for as long as there's a party.
        for c in &mut self.papers {
            c.vel.y += 560.0 * room.u * dt;
            c.vel *= (1.0 - 2.0 * dt).max(0.0);
            c.at += (c.vel + vec2(((now - c.born) as f32 * 3.0 + c.flips).sin() * 26.0 * room.u, 0.0)) * dt;
            c.turn += c.spin * dt;
        }
        self.papers.retain(|c| now - c.born < c.life as f64);
        if on && now - self.strewn > 0.16 {
            self.strewn = now;
            let d = k.fx.dice();
            let (x, big) = (d.f(), d.range(8.0, 12.0));
            let (turn, spin, flips, c) = (d.range(0.0, TAU), d.range(-3.0, 3.0), d.range(6.0, 12.0), CONFETTI[d.below(CONFETTI.len())]);
            self.papers.push(Paper { at: pos2(lay.area.left() + lay.area.width() * x, lay.area.top() - 8.0), vel: vec2(0.0, 120.0 * room.u), born: now, life: 4.2, big: big * room.u, turn, spin, flips, c });
        }
        let many = self.papers.len();
        if many > 320 {
            self.papers.drain(..many - 320);
        }
    }

    fn draws(&mut self, k: &mut Kit, p: &Painter, lay: &Lay, hall: Vec2, now: f64, _house: &mut dyn House) {
        let at = p.ctx().input(|i| i.pointer.hover_pos()).filter(|q| lay.area.contains(*q));
        if at != self.mouse.map(|m| m.0) {
            self.mouse = at.map(|q| (q, now));
        }
        let room = self.room(lay.area).shaken(lay.frame, k.fx.off(now), hall);
        self.backdrop(k, p, lay, hall, now);
        if let Some(fx) = k.art.here("fx", How::AsItIs) {
            k.fx.draw(p, fx.id(), Layer::Under, now);
        }
        self.beside(k, p, &room, now);
        self.body(k, p, &room);
        self.mouth(k, p, lay.reels, &room, now);
        self.face(k, p, lay, &room, now);
        self.hand(k, p, &room, now);
        if let Some(fx) = k.art.here("fx", How::AsItIs) {
            k.fx.draw(p, fx.id(), Layer::Board, now);
        }
        // (What's called out over the drums is to be read: they step back for it.)
        if self.asked.is_some() {
            p.rect_filled(lay.reels, 0.0, ink(NIGHT, 0.50));
        }
        self.guests(k, p, &room, now);
        self.table(k, p, &room, now);
        self.beams(k, p, &room);
        self.flies(k, p, lay, &room);
        self.strewn(p, now);
    }

    fn card(&self, k: &Kit, p: &Painter, r: Rect, way: usize, s: f32, hot: f32, a: f32, now: f64, house: &mut dyn House) {
        let big = self.asked.unwrap_or(0) as usize;
        let (z, t, way) = (s.max(0.55), now as f32, way.min(2));
        let (on, count, lines) = on_card(r, z);
        let (Some(fx), Some(parts)) = (k.art.here("fx", How::AsItIs), k.art.here("parts", How::AsItIs)) else { return };
        // The cake, with as many candles as that.
        let wide = (r.width() * 0.62).min(r.height() * 0.40);
        let foot = pos2(r.center().x, r.top() + r.height() * 0.590);
        pic(p, fx.id(), uv(bit::SOFT), foot - vec2(0.0, wide * 0.80), Vec2::splat(r.width() * 1.05), 0.0, light(EMBER, (0.26 + 0.22 * hot) * a));
        pic(p, fx.id(), uv(bit::SOFT), foot, vec2(wide * 0.80, wide * 0.16), 0.0, ink(Color32::BLACK, 0.60 * a));
        cake(p, parts.id(), fx.id(), foot, wide, &vec![(1.0 + 0.12 * hot, 0.0); way + 1], t + way as f32 * 1.3, a);
        // What it's called, on brass.
        let name = ["ONE CANDLE", "TWO CANDLES", "THREE CANDLES"][way];
        if let (Some(plate), Some(letters)) = (k.art.here("plaque", How::AsItIs), k.art.here("capitals", How::AsItIs)) {
            let own = Rect::from_center_size(on.center(), vec2(r.width() * 0.88, 54.0 * z));
            brass(p, plate.id(), own, ink(Color32::WHITE, a));
            self.cut.draw(p, &letters, name, own.center(), self.cut.fits(name, own.height() * 0.56, own.width() * 0.76), 0.0, ink(Color32::WHITE, a));
        }
        k.gives(p, &format!("{} chips each", commas(k.chips(mean(big, way)))), pos2(r.center().x, r.top() + r.height() * count), 45.0 * z, r.width() * 0.88, a);
        let ends = ["Lasts till one empty pull", "Lasts till two empty in a row", "Lasts till three empty in a row"][way];
        says_on(p, r, z, count, &lines, [ends, "is what they have, on average"], ink(CREAM, a), house);
        // How wild it is: as many sevens of three.
        if let Some(syms) = k.art.here("symbols", How::AsItIs) {
            for j in 0..3 {
                let at = pos2(r.center().x + (j as f32 - 1.0) * 42.0 * z, r.top() + r.height() * 0.930);
                pic(p, syms.id(), sixteenth(SEVEN as usize), at, Vec2::splat(33.0 * z), 0.0, ink(if j < 3 - way { Color32::WHITE } else { Color32::from_gray(64) }, a));
            }
        }
    }

    fn home(&self, k: &Kit, p: &Painter, r: Rect, now: f32, a: f32) {
        if let Some(t) = k.art.here("symbols", How::AsItIs) {
            pic(p, t.id(), sixteenth(POTATO), r.center(), fits(vec2(384.0, 384.0), r.size()), 0.05 * (now * 1.3).sin(), ink(Color32::WHITE, a));
        }
    }

    fn sign(&self, _k: &Kit) -> usize {
        match self.asked {
            Some(BIG) => 9,
            Some(HIGH) => 4,
            _ => 3,
        }
    }

    /// (What's won is on the plate that's on his chin.)
    fn plaque(&self, _k: &Kit, _p: &Painter, _r: Rect) -> bool {
        true
    }

    /// His lever's there to be pulled.
    fn grips(&self, k: &Kit, lay: &Lay) -> Option<Rect> {
        if !k.still || self.party.is_some() || self.asked.is_some() {
            return None;
        }
        let room = Room::of(lay.area, self.lean, Vec2::ZERO);
        let ball = room.ball(self.down(k.clock)).0;
        let hub = room.on(HUB_AT) + vec2(96.0, 0.0) * room.f();
        Some(Rect::from_center_size(ball, Vec2::splat((WIDE.ball * room.f() * 1.25).max(36.0))).union(Rect::from_center_size(ball + (hub - ball) * 0.45, Vec2::splat(20.0 * room.u))))
    }

    fn gripped(&mut self, k: &mut Kit, how: Grip, _now: f64, lay: &Lay, house: &mut dyn House) {
        let room = Room::of(lay.area, self.lean, Vec2::ZERO);
        match how {
            Grip::Held(by) => {
                // (It's a ratchet: a tooth at a time, both ways.)
                let (was, to) = (self.down(k.clock), reaches(by.y / (BALL_AT.y * room.f())));
                let teeth = |d: f32| (d * 7.0) as i32;
                if teeth(was) != teeth(to) {
                    house.sound(Sound { name: "tooth", loud: 0.65, pan: 0.3, cents: 70 * teeth(to) });
                }
                self.nods += vec2(0.0, 190.0 * (to - was));
                self.arm = Arm::Held(to);
                self.look = Some((room.ball(to).0, k.clock + 0.2));
            }
            Grip::Goes => {
                let from = self.down(k.clock);
                self.arm = Arm::Goes(from, k.clock);
                k.pulled = from >= TAKEN;
                house.sound(Sound { name: "springs", loud: 0.5 + 0.4 * from, pan: 0.3, cents: 0 });
            }
            Grip::Tapped => {
                self.arm = Arm::Own;
                k.pulled = true;
            }
        }
    }

    fn seated(&self) -> bool {
        self.party.is_some()
    }

    fn music(&self) -> &'static str {
        match &self.party {
            Some(p) if p.big == HIGH => "night",
            Some(_) => "party",
            None => "day",
        }
    }

    fn badge(&self, way: u8) -> usize {
        match way {
            0 => SEVEN as usize,
            1 => BALLOON,
            2 => LAMP_LIT,
            3 => CAKES,
            _ => PHOENIX as usize,
        }
    }

    fn without(&mut self, away: &[&'static str]) {
        self.comes = comes(away);
    }

    fn quips(&self) -> &'static [&'static str] {
        &[
            "It's my birthday. It's on the hat.",
            "When I bluff, the siren goes off.",
            "I have a lemon. I had to tell you.",
            "Seven chairs. I counted them twice.",
            "They all folded. I'd like to know why.",
            "The phoenix is priceless. I asked.",
            "That was a nudge. I apologized to me.",
            "Socks are a gift. I looked it up.",
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGES: [Vec2; 9] =
        [vec2(1288.0, 905.0), vec2(1288.0, 813.0), vec2(1100.0, 620.0), vec2(866.0, 506.0), vec2(1900.0, 900.0), vec2(2560.0, 1300.0), vec2(1200.0, 900.0), vec2(640.0, 700.0), vec2(500.0, 400.0)];

    fn page(size: Vec2) -> Rect {
        Rect::from_min_size(pos2(30.0, 20.0), size)
    }

    fn sheet(name: &str) -> image::RgbaImage {
        image::load_from_memory(file(name).unwrap()).unwrap().into_rgba8()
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

    /// All of him is on the page, whatever its size, as he stands and as he's leaned over for his cake; nothing's over his mouth or over what he's won; nobody's hat is; and what's beside him is there whole.
    #[test]
    fn everything_stands_on_its_page() {
        let (plain, merry) = (sheet("guests"), sheet("laughs"));
        let people: Vec<Rect> = (0..NAMES.len()).map(|n| seen(&plain, guest_uv(n)).union(seen(&merry, guest_uv(n)))).collect();
        for size in PAGES {
            let area = page(size);
            for lean in [0.0, 1.0] {
                let r = Room::of(area, lean, Vec2::ZERO);
                let (u, f) = (r.u, r.f());
                let on = |q: Rect| Rect::from_min_max(r.on(q.min), r.on(q.max));
                let (win, sum) = (on(WINDOW), on(PLAQUE));
                let top = r.on(EYES[0]).y - WIDE.eye * f / 2.0;
                let hat = r.on(HAT_AT).y - WIDE.hat * f * HAT[3] / HAT[2];
                let ball = r.on(HUB_AT) + (vec2(BALL_AT.x, -BALL_AT.y) + vec2(WIDE.ball, -WIDE.ball) / 2.0) * f;
                assert!(r.on(pos2(TIN.0, 0.0)).x > area.left() && ball.x < area.right() && top > area.top() && hat > area.top() - 2.0 * u && ball.y > area.top(), "{size:?}, {lean}: he isn't all there");
                // (Whoever has the highest hat on is as high as their picture.)
                let hats = r.rail + 10.0 * u - r.wide * 438.0 / 448.0;
                assert!(hats > win.bottom() + 20.0 * u && hats > sum.bottom() - 6.0 * u, "{size:?}, {lean}: a hat at {hats}, his mouth's to {}, his chin to {}", win.bottom(), sum.bottom());
                assert!(r.seat(0) - r.wide * 0.485 > area.left() && r.seat(SEATS - 1) + r.wide * 0.485 < area.right() + 1.0, "{size:?}: the table's too long");
                // (The app's button is over the page's lower right corner: nobody's name is under it, nor on the next one's.)
                let names: Vec<Rect> = (0..SEATS).map(|i| r.named(i, area.bottom())).collect();
                assert!(names[0].left() > area.left() && names[SEATS - 1].right() < crate::beside_the_button(area), "{size:?}: {names:?}, and there's room to {}", crate::beside_the_button(area));
                assert!(names.windows(2).all(|n| n[0].right() < n[1].left()), "{size:?}: {names:?}");
                assert!(r.near < area.bottom() && r.named(0, area.bottom()).height() >= 13.0, "{size:?}: {:?}", r.named(0, area.bottom()));
                assert!(r.cake.x - r.iced / 2.0 >= area.left() - 0.5 && r.cake.x + r.iced / 2.0 < win.left(), "{size:?}, {lean}: the cake's at {:?}", r.cake);
                assert!(wick(r.cake, r.iced, 3, 0).y - r.iced * 0.2 > area.top(), "{size:?}: the candles");
                let Some(s) = r.side else {
                    assert!(size.x < size.y * 1.23, "{size:?}: nobody's beside him");
                    continue;
                };
                for (what, q) in [("logo", s.logo), ("plate", s.plate)] {
                    assert!(area.contains_rect(q.shrink(1.0)), "{size:?}: the {what}'s at {q:?}");
                }
                // (What there is to be seen of the phoenix, as it sits there.)
                let bird = Rect::from_min_size(s.bird.min + s.bird.size() * vec2(0.383, 0.175), s.bird.size() * vec2(0.244, 0.763));
                assert!(bird.left() > ball.x && bird.top() > s.logo.bottom() - 14.0 * u && bird.right() < area.right(), "{size:?}: the phoenix's at {bird:?}, the logo's to {}", s.logo.bottom());
                assert!(s.logo.left() > r.on(HAT_AT).x + WIDE.hat * f * 0.5, "{size:?}: the logo's on his hat");
                // Nobody's hat is over the jackpot, not even while they hop about laughing.
                // (Nor that of anybody who's there in the place of somebody who's been taken out.)
                for (i, whole) in ever_there().into_iter().map(|(i, who)| (i, people[who])) {
                    let own = Rect::from_center_size(pos2(r.seat(i), 0.0), Vec2::splat(r.wide));
                    if own.left() + own.width() * whole.right() < s.plate.left() || own.left() + own.width() * whole.left() > s.plate.right() {
                        continue;
                    }
                    let top = r.rail + (10.0 - 9.0) * u - r.wide * 1.007 * (438.0 / 448.0 - whole.top());
                    assert!(top > s.plate.bottom(), "{size:?}: a hat at seat {i} is up to {top}, and the jackpot's to {}", s.plate.bottom());
                }
            }
        }
    }

    /// What's printed on the drums is whole, in the very middle of its place, and no wider than its drum.
    #[test]
    fn whats_printed_lies_whole_in_its_place() {
        let syms = sheet("symbols");
        let win = WINDOW.size();
        let (wide, cell) = (win.x / REELS as f32 * 0.985, win.y / 2.0 / ROUND.sin() * STEP);
        for (i, print) in PRINTS.iter().enumerate() {
            let own = seen(&syms, sixteenth(i));
            assert!((own.center() - pos2(0.5, 0.5)).abs().max_elem() < 0.03, "picture {i}: {own:?}");
            let size = own.size() * cell * *print * 0.96;
            assert!(size.x < wide * 0.86 && size.y < cell * 1.03, "picture {i} is {size:?}, and there's {wide} by {cell}");
            assert!((size.x / cell).max(size.y / cell) > 0.80, "picture {i} is too small to be told at a glance: {size:?}");
        }
    }

    /// A drum stands exactly where it's told to, when it says; and on the way there it never jumps by more than it turns from one frame to the next.
    #[test]
    fn a_drum_stands_where_its_told() {
        for (stop, slow, long, way) in [(5u8, 0.10, 0.44, 1.0), (31, 0.90, 1.5, 1.0), (0, 1.2, 2.0, 1.0), (12, 0.0, 0.8, -1.0), (17, 0.44, 0.7, 1.0)] {
            let mut d = Drum { stop: 9.0, go: Go::Stands };
            d.turns(1.0, way);
            let frame = 1.0 / 120.0;
            let mut was = d.at(1.0);
            let mut clock = 1.0;
            while clock < 1.30 {
                clock += frame;
                let at = d.at(clock);
                assert!((at - was).abs() < SPEED * frame * 1.05 + 0.02, "{was} to {at}");
                was = at;
            }
            let by = d.ends(clock, stop, clock + long, slow, way);
            assert!(by >= clock + long - 1e-9 && by < clock + long + 1.0 / SPEED + 0.001, "{by}");
            // (Which picture it is that goes by can't be seen: how far down it is can.)
            let jump = (d.at(clock) - was).rem_euclid(1.0);
            assert!(jump.min(1.0 - jump) < 0.02, "it jumps by {jump} as it's told");
            was = d.at(clock);
            while clock < by + 0.8 {
                clock += frame;
                let at = d.at(clock);
                assert!((at - was).abs() < SPEED * frame * 1.05 + 0.05, "{was} to {at} at {clock}, and it's to stand at {by}");
                was = at;
            }
            assert!((was - stop as f64).abs() < 0.001 && !d.turning(clock), "it stands at {was}, not at {stop}");
            assert_eq!(was.round() as u8, stop);
        }
        // (A notch: what was over the line is on it.)
        let mut d = Drum { stop: 9.0, go: Go::Stands };
        d.drops(2.0, 8);
        assert!((d.at(2.0) - 9.0).abs() < 1e-6 && (d.at(3.5) - 8.0).abs() < 0.001);
    }

    /// On the party's drums everybody's as often as the rules have them there, and so are the sirens.
    #[test]
    fn everybodys_on_the_drums_as_often_as_they_are() {
        let all = faces();
        assert_eq!(all.len(), FACES);
        for seat in 0..SEATS as u8 {
            assert_eq!(all.iter().filter(|v| **v == seat).count(), RULES.face[0] as usize, "seat {seat}");
        }
        assert_eq!(all.iter().filter(|v| **v == CAUGHT).count(), RULES.siren as usize);
        assert!(all.iter().all(|v| (*v as usize) < LAMP_LIT + 4) && [SOCKS, POTATO].iter().all(|i| all.contains(&(CAUGHT + (*i - LAMP_LIT) as u8))));
        let b = Bluff::new();
        for what in 0..CAUGHT + 4 {
            for reel in 0..REELS {
                assert_eq!(all[b.finds(what, reel) as usize], what);
            }
        }
        assert_eq!(whose(&comes(&[]), SEATS - 1, 2), NAMES.len() - 1);
    }

    /// Everybody who may ever be at a seat, whoever's been taken out of the casino: at which, and which of all eighteen.
    fn ever_there() -> std::collections::BTreeSet<(usize, usize)> {
        use pyr_poker::roster;
        (0..1u32 << roster::GUESTS.len())
            .flat_map(|out| {
                let away: Vec<&str> = roster::GUESTS.iter().enumerate().filter(|(i, _)| out >> i & 1 != 0).map(|(_, k)| *k).collect();
                // (With all of them out there's no party: the slot's closed.)
                let c = if away.len() == roster::GUESTS.len() { comes(&[]) } else { comes(&away) };
                (0..SEATS).flat_map(move |s| c[s][..GUESTS[s] as usize].to_vec().into_iter().map(move |who| (s, who)))
            })
            .collect()
    }

    /// (Dec 30) Whoever's been taken out of the casino's cast doesn't come: somebody else sits there, whoever's in stays where they always were, and nobody's ever at the table twice. Whichever of the
    /// twelve are out, and whoever the round has sit where.
    #[test]
    fn whoevers_out_doesnt_come() {
        use pyr_poker::roster;
        let mut theirs: Vec<&str> = KEYS.iter().copied().filter(|k| !k.is_empty()).collect();
        assert!(theirs.iter().all(|k| roster::Roster::default().playable(k).is_some()));
        theirs.sort();
        let mut guests = roster::GUESTS;
        guests.sort();
        assert_eq!(theirs, guests, "who may come here and who the casino says may");
        let usual = comes(&[]);
        assert_eq!((usual[0], usual[4], usual[6]), ([0, 1, 2], [12, 13, 13], [16, 17, 17]));
        for out in 0..(1u32 << guests.len()) - 1 {
            let away: Vec<&str> = guests.iter().enumerate().filter(|(i, _)| out >> i & 1 != 0).map(|(_, k)| *k).collect();
            let c = comes(&away);
            let mut at: Vec<(usize, usize)> = Vec::new();
            for s in 0..SEATS {
                for w in 0..GUESTS[s] as usize {
                    let who = c[s][w];
                    assert!(!away.contains(&KEYS[who]), "{} is out, and sits at seat {s} with {away:?} out", NAMES[who]);
                    at.push((who, s));
                }
            }
            at.sort();
            at.dedup();
            assert!(at.windows(2).all(|x| x[0].0 != x[1].0), "somebody has two chairs, with {away:?} out");
            // (Nobody's moved but to a chair that's empty without them.)
            let moved = at.iter().filter(|(who, s)| !usual[*s].contains(who)).count();
            assert_eq!(moved, (0..SEATS).filter(|s| usual[*s].iter().all(|n| away.contains(&KEYS[*n]))).count(), "with {away:?} out");
        }
        // On the stage too: by name, on their plates and on the drums.
        let mut b = Bluff::new();
        let away = ["shark", "dragon", "ronin"];
        assert!((1..=3).all(|who| away.contains(&KEYS[whose(&b.comes, 3, who)])));
        b.without(&away);
        assert!((1..=3).all(|who| !away.contains(&KEYS[whose(&b.comes, 3, who)])));
        b.without(&[]);
        assert_eq!(b.comes, usual);
    }

    /// All that's written can be cut into its plate, and can be read there.
    #[test]
    fn its_words_can_be_written() {
        let b = Bluff::new();
        for size in PAGES {
            let area = page(size);
            let r = Room::of(area, 0.0, Vec2::ZERO);
            let own = r.named(0, area.bottom());
            for w in NAMES.iter().copied().chain(["RESERVED", "FOLDED", "1,000", "240,000", "12,500,000"]) {
                assert!(b.cut.has(w), "{w:?} can't be cut");
                let high = b.cut.fits(w, own.height() * 0.58, own.width() * 0.78);
                assert!(high >= 6.5 && high >= own.height() * 0.40, "{size:?}: {w:?} is {high} high on a plate of {own:?}");
            }
            let chin = PLAQUE.size() * r.f();
            for w in SAYS {
                assert!(b.cut.has(w), "{w:?} can't be cut");
                assert!(b.cut.fits(w, chin.y * 0.54, chin.x * 0.76) >= chin.y * 0.40, "{size:?}: {w:?}");
            }
        }
        for w in ["HOLD", "PHOENIX JACKPOT", "ONE CANDLE", "TWO CANDLES", "THREE CANDLES"] {
            assert!(b.cut.has(w), "{w:?} can't be cut");
        }
        let signs: serde_json::Value = serde_json::from_str(Bluff::LOOK.signs).unwrap();
        assert_eq!(signs["rows"].as_array().unwrap().len(), SIGNS.len(), "a sign for each thing that's called out");
    }

    /// As it's opened, nothing's been won on it, nobody's on their way, and it isn't one notch off a win either.
    #[test]
    fn it_begins_with_nothing() {
        use pyr_poker::casino::show::bluff::{a_notch_off, line, the_odd_one};
        let l = on_line(SHOW);
        assert!(line(&RULES, l).is_none() && !l.contains(&SEVEN), "{l:?}");
        assert!(a_notch_off(&RULES, SHOW).is_none() && the_odd_one(l).is_none(), "{l:?}");
    }

    /// His lever's there to be pulled: a press of it is a pull, and so is taking hold of it and pulling it down. Not so far, and it only springs back; and wherever it's let go of, it stands again at the end.
    #[test]
    fn his_lever_can_be_pulled() {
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
        use crate::Game;
        let (ctx, area) = (Context::default(), Rect::from_min_size(Pos2::ZERO, vec2(1288.0, 813.0)));
        let mut show = crate::kit::Show::<Bluff>::new();
        let mut time = 0.0;
        let mut frame = |show: &mut crate::kit::Show<Bluff>, events: Vec<egui::Event>| {
            time += 1.0 / 60.0;
            let mut ready = false;
            let input = egui::RawInput { screen_rect: Some(area), time: Some(time), events, ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().frame(egui::Frame::new()).show(ctx, |ui| ready = show.show(ui, area, time, &mut Nobody));
            });
            ready
        };
        let by = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !frame(&mut show, Vec::new()) {
            assert!(std::time::Instant::now() < by, "its pictures never come");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let ball = Room::of(area, 0.0, Vec2::ZERO).ball(0.0).0;
        let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        // How far it's pulled down, and whether that's a pull.
        for (by, pulls) in [(0.0, true), (4.0, true), (40.0, false), (150.0, true), (400.0, true), (-60.0, false)] {
            frame(&mut show, vec![egui::Event::PointerMoved(ball)]);
            frame(&mut show, vec![button(ball, true)]);
            for i in 1..=8 {
                frame(&mut show, vec![egui::Event::PointerMoved(ball + vec2(0.0, by * i as f32 / 8.0))]);
            }
            let down = show.scene.down(show.kit.clock);
            assert!(!show.pulled(), "{by}: it's still held");
            assert_eq!(down > TAKEN, by > 100.0, "{by}: it's {down} of the way down");
            frame(&mut show, vec![button(ball + vec2(0.0, by), false)]);
            assert_eq!(show.pulled(), pulls, "{by}: {down} of the way down");
            assert!(!show.pulled(), "{by}: once");
            for _ in 0..90 {
                frame(&mut show, vec![egui::Event::PointerMoved(pos2(20.0, 700.0))]);
            }
            assert!(show.scene.down(show.kit.clock).abs() < 0.01, "{by}: it doesn't stand again");
        }
        // Where there's nothing to take hold of, nothing happens.
        frame(&mut show, vec![egui::Event::PointerMoved(area.center())]);
        frame(&mut show, vec![button(area.center(), true)]);
        frame(&mut show, vec![button(area.center(), false)]);
        assert!(!show.pulled());
    }

    /// Whoever's in a place comes and goes as it's kept, and nobody who's there already comes a second time.
    #[test]
    fn whos_there_is_who_is_kept() {
        use pyr_poker::casino::show::bluff::pack;
        let mut k = Kit::new(const { &Bluff::LOOK }, const { &Bluff::CAST });
        let mut b = Bluff::new();
        k.clock = 5.0;
        k.kept = pack([1, 0, 2, 0, 0, 1, 0]);
        b.remembers(&k);
        assert_eq!(b.seats.map(|s| s.who), [1, 0, 2, 0, 0, 1, 0]);
        let came = b.seats[2].came;
        k.clock = 9.0;
        k.kept = pack([1, 0, 2, 3, 0, 0, 0]);
        b.remembers(&k);
        assert_eq!((b.seats[2].came, b.seats[3].who), (came, 3));
        assert!(b.seats[5].gone.is_some() && b.seats[0].gone.is_none());
    }
}
