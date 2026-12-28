//! To the Moon (0.18): land, or fly on.
//!
//! Five reels of three, and twenty lines from the left. The golden rocket goes for anything. One that's in a win lifts off once that's paid, with as much again aboard (never less than the bet), and then
//! it's theirs to say, at every planet: land, and it's paid; on to the next, which is twice as much, one time in two; or straight on to the one after that, five times as much, one time in five. Nothing's taken
//! for flying: each of those is worth exactly what it's flown with. What the reels paid is safe, and only what's aboard can be lost. (The goldfish comes home whatever happens.)
//!
//! A rocket that wins nothing leaves its fuel to the red one on its pad, and that stays from one spin to the next. With the tank full the red one goes up by itself, with a good deal aboard.
//!
//! Three moons are zero gravity: everything lets go, and what floats in stays, each thing with its price on it. Three spins with nothing new end it, and whatever's new makes it three again. A column or a row
//! that's filled is worth twice as much, a golden rocket's worth all the rest together, and at the end there's always a comet. How far out it is, is theirs to say, and every way is worth the same.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::{Stand, Tape};

pub const REELS: usize = 5;
pub const ROWS: usize = 3;
pub const CELLS: usize = REELS * ROWS;

/// What lies where: reel by reel, each from its top.
pub type Grid = [u8; CELLS];
/// Some of its places.
pub type Places = u32;

pub const BOWL: u8 = 0;
pub const HELMET: u8 = 1;
pub const SAUCER: u8 = 2;
pub const STAR: u8 = 3;
pub const ROVER: u8 = 4;
pub const RAYGUN: u8 = 5;
pub const TELESCOPE: u8 = 6;
pub const SATELLITE: u8 = 7;
/// How many of them pay on a line.
pub const KINDS: usize = 8;
/// The golden rocket goes for any of those (never on the first reel).
pub const ROCKET: u8 = 8;
/// The moon with the flag, one to a reel at the most: three are zero gravity.
pub const MOON: u8 = 9;

/// What three, four and five of each pay on a line, in hundredths of the bet.
pub const PAYS: [[u32; 3]; KINDS] = [[200, 1_000, 5_000], [150, 600, 2_500], [100, 400, 1_500], [80, 250, 1_000], [40, 150, 500], [30, 120, 400], [30, 100, 300], [20, 80, 250]];

/// The lines: which row each goes through on each reel.
pub const LINES: [[u8; REELS]; 20] = [
    [1, 1, 1, 1, 1],
    [0, 0, 0, 0, 0],
    [2, 2, 2, 2, 2],
    [0, 1, 2, 1, 0],
    [2, 1, 0, 1, 2],
    [0, 0, 1, 2, 2],
    [2, 2, 1, 0, 0],
    [1, 0, 0, 0, 1],
    [1, 2, 2, 2, 1],
    [0, 1, 1, 1, 0],
    [2, 1, 1, 1, 2],
    [1, 0, 1, 2, 1],
    [1, 2, 1, 0, 1],
    [0, 1, 0, 1, 0],
    [2, 1, 2, 1, 2],
    [1, 1, 0, 1, 1],
    [1, 1, 2, 1, 1],
    [0, 0, 1, 0, 0],
    [2, 2, 1, 2, 2],
    [1, 0, 1, 0, 1],
];

/// A way to fly on: so many stops, for so many times what's aboard, and it comes off one time in so many.
pub struct Leg {
    pub stops: u8,
    pub times: u64,
    pub one_in: u32,
}

/// On to the next, and straight on to the one after it.
pub const LEGS: [Leg; 2] = [Leg { stops: 1, times: 2, one_in: 2 }, Leg { stops: 2, times: 5, one_in: 5 }];

/// Where it comes by (0: where it lifted off).
pub const STOPS: [&str; 9] = ["the pad", "Earth", "Venus", "Mars", "Jupiter", "Saturn", "Neptune", "Planet Nine", "the Sun"];
/// The last of them: it lands there by itself.
pub const SUN: u8 = STOPS.len() as u8 - 1;

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    pub pays: [[u32; 3]; KINDS],
    /// How often each kind comes.
    pub falls: [u32; KINDS],
    /// How often it's a golden rocket, in every 100,000 places: as it's played, and with boosters ([`PLAYS`]).
    pub rockets: [u32; 2],
    /// How often there's a moon on a reel, in every 100,000.
    pub moons: u32,
    /// What four moons pay, and five, in times the bet.
    pub four: [u32; 2],
    /// So much fuel is a full tank.
    pub tank: u32,
    /// What the red one goes up with (hundredths of the bet), and how often.
    pub aboard: &'static [(u32, u32)],
    /// What's aboard where the flight's been bought.
    pub launch: u64,
    /// Every way through zero gravity: how often something floats into an empty place, in every 100,000, as it comes and close to the Sun.
    pub comes: [[u32; 2]; 3],
    /// The prices there, from the least up, and how often.
    pub worth: [&'static [(u32, u32)]; 3],
    /// Out of a thousand things, so many are golden rockets.
    pub golden: u32,
    /// How many times over the comet makes what it hits, and how often.
    pub comet: &'static [(u32, u32)],
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

pub const RULES: Rules = Rules {
    pays: PAYS,
    falls: [4, 6, 8, 11, 15, 17, 19, 20],
    rockets: [2_348, 5_314],
    moons: 8_430,
    four: [5, 25],
    tank: 20,
    aboard: &[(500, 40), (800, 30), (1_500, 20), (3_000, 8), (10_000, 2)],
    launch: 990,
    comes: [[7_660, 8_974], [5_776, 6_871], [4_233, 5_310]],
    worth: [
        &[(100, 38), (200, 30), (300, 18), (500, 9), (800, 4), (2_000, 1)],
        &[(50, 30), (100, 28), (300, 22), (800, 13), (2_000, 6), (7_500, 1)],
        &[(50, 480), (150, 260), (500, 150), (2_000, 85), (8_000, 22), (50_000, 3)],
    ],
    golden: 60,
    comet: &[(2, 50), (3, 30), (5, 15), (10, 5)],
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 5] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Boosters", mark: "", says: "Golden rockets come far more often.", price: 150, spins: true },
    super::Play { name: "Launch", mark: "", says: "A flight right away, with 9.9 times the bet aboard.", price: 1_000, spins: false },
    super::Play { name: "Zero gravity", mark: "", says: "The bonus, right away.", price: 7_500, spins: false },
    super::Play { name: "Close to the Sun", mark: "HOT", says: "The bonus, with everything in it worth twice as much.", price: 20_000, spins: false },
];
#[cfg(test)]
const BOOSTED: usize = 1;
const LAUNCH: usize = 2;
const HOT: usize = 4;

/// So many spins with nothing new end zero gravity.
pub const SPINS: u32 = 3;

/// A line that pays: which, what of, on so many reels, what it pays in hundredths of the bet, and whether there's a golden rocket in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Win {
    pub line: u8,
    pub kind: u8,
    pub reels: u8,
    pub pays: u32,
    pub rocket: bool,
}

impl Win {
    pub fn at(&self) -> Places {
        LINES[self.line as usize].iter().take(self.reels as usize).enumerate().fold(0, |m, (reel, row)| m | 1 << (reel * ROWS + *row as usize))
    }
}

/// Something that floats: what it is (0: nothing), and what it's worth, in hundredths of the bet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thing {
    pub what: u8,
    pub worth: u32,
}

pub type Sky = [Thing; CELLS];

/// The moons that brought it.
pub const A_MOON: u8 = 1;
/// A golden rocket.
pub const GOLD: u8 = 2;
/// The planets, from here on: eight of them, and each way has six ([`Rules::worth`]), the first of them the way's number further on.
pub const PLANET: u8 = 3;

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// The reels stop.
    Reels { grid: Grid },
    /// The lines that pay, and what they pay together.
    Wins { wins: Vec<Win>, paid: u64 },
    /// These rockets won nothing and leave their fuel to the red one: what's in its tank with it (a full one, too).
    Fuel { at: Places, tank: u32 },
    /// The red one goes up, with so much aboard; and what's left in the tank.
    Red { aboard: u64, tank: u32 },
    /// The golden ones that won lift off, with so much aboard.
    Lifts { at: Places, aboard: u64 },
    /// Moons enough, here; and what they pay by themselves.
    Moons { at: Places, pays: u64 },
    /// Where to? That's to be said: with so much aboard, at that stop, and so many of the [`LEGS`] to fly on by.
    Where { stop: u8, cargo: u64, legs: u8 },
    /// It's come to that stop, and that's what's aboard now.
    There { stop: u8, cargo: u64 },
    /// It hasn't: it was on its way to that one, and what was aboard is lost.
    Lost { stop: u8, cargo: u64 },
    /// It lands, and what was aboard is paid. (By itself: it goes no further.)
    Lands { stop: u8, paid: u64, itself: bool },
    /// Everything's about to let go: how far out is to be said.
    Floats { hot: bool, at: Places },
    /// This way, then; and that's what's there.
    Sky { way: u8, hot: bool, sky: Sky },
    /// One of its spins: what's floated in, where, how it all is with that, and how many spins are left.
    Drift { came: Places, sky: Sky, left: u32 },
    /// These are filled, column by column and row by row (a bit for each), and all in them's worth twice as much.
    InLine { reels: u8, rows: u8, sky: Sky },
    /// There's something everywhere, and all of it's worth twice as much again.
    Full { sky: Sky },
    /// The comet hits that one, and makes it worth so many times as much.
    Comet { at: u8, times: u32, sky: Sky },
    /// It's over, and what it's come to.
    Over { won: u64 },
    /// It pays the most there is.
    Most,
}

const COLUMN: Places = (1 << ROWS) - 1;
const ALL: Places = (1 << CELLS) - 1;
/// A row, the topmost.
const ROW: Places = 0b001_001_001_001_001;

/// One of those, by its weight.
fn pick(weights: &[u32], d: &mut impl Draw) -> usize {
    let mut n = d.below(weights.iter().sum());
    for (i, w) in weights.iter().enumerate() {
        if n < *w {
            return i;
        }
        n -= w;
    }
    weights.len() - 1
}

/// Which of those, by how often each comes.
fn one_of(list: &[(u32, u32)], d: &mut impl Draw) -> usize {
    let mut n = d.below(list.iter().map(|x| x.1).sum());
    for (i, x) in list.iter().enumerate() {
        if n < x.1 {
            return i;
        }
        n -= x.1;
    }
    list.len() - 1
}

/// Where this lies.
fn places(grid: &Grid, s: u8) -> Places {
    grid.iter().enumerate().fold(0, |m, (i, g)| m | u32::from(*g == s) << i)
}

fn reels(r: &Rules, rockets: u32, d: &mut impl Draw) -> Grid {
    let mut grid = [0; CELLS];
    for (reel, on) in grid.chunks_mut(ROWS).enumerate() {
        let moon = if d.below(100_000) < r.moons { d.below(ROWS as u32) as usize } else { ROWS };
        for (row, s) in on.iter_mut().enumerate() {
            *s = if row == moon {
                MOON
            } else if reel > 0 && d.below(100_000) < rockets {
                ROCKET
            } else {
                pick(&r.falls, d) as u8
            };
        }
    }
    grid
}

/// The lines that pay, from the left. (There's never a rocket on the first reel: what's there is what the line's of.)
pub fn wins(pays: &[[u32; 3]; KINDS], grid: &Grid) -> ([Win; LINES.len()], usize) {
    let (mut out, mut n) = ([Win::default(); LINES.len()], 0);
    for (i, l) in LINES.iter().enumerate() {
        let on = |reel: usize| grid[reel * ROWS + l[reel] as usize];
        let kind = on(0);
        if kind as usize >= KINDS {
            continue;
        }
        let (mut reels, mut rocket) = (1, false);
        while reels < REELS && (on(reels) == kind || on(reels) == ROCKET) {
            rocket |= on(reels) == ROCKET;
            reels += 1;
        }
        if reels >= 3 {
            out[n] = Win { line: i as u8, kind, reels: reels as u8, pays: pays[kind as usize][reels - 3], rocket };
            n += 1;
        }
    }
    (out, n)
}

/// What a round's in the middle of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trip {
    /// What's aboard, in hundredths of the bet (0: nothing's up).
    pub cargo: u64,
    /// The stop it's at.
    pub stop: u8,
    /// The moons that wait for it to be over (0: none do).
    pub moons: Places,
    /// They're close to the Sun.
    pub hot: bool,
}

impl Trip {
    /// Where a round stands with this still to come.
    fn stands(&self, paid: u64, asks: u8, kept: u64) -> Stand {
        Stand { paid, aboard: self.cargo, asks, with: self.stop as u32 | self.moons << 4 | u32::from(self.hot) << 19, kept, tale: 0 }
    }

    pub fn of(s: &Stand) -> Trip {
        Trip { cargo: s.aboard, stop: (s.with & 0xf) as u8, moons: s.with >> 4 & ALL, hot: s.with >> 19 & 1 == 1 }
    }

    /// How many of the [`LEGS`] it can fly on by: none further than the Sun, nor to more than a round pays.
    fn legs(&self, r: &Rules, paid: u64) -> u8 {
        LEGS.iter().take_while(|l| self.stop + l.stops <= SUN && paid + self.cargo * l.times <= r.most).count() as u8
    }
}

/// What a round that's over is called, but for one with zero gravity in it: by where it landed, or a spin as any other.
pub const TALES: [&str; 9] = ["a spin", "a flight to Earth", "a flight to Venus", "a flight to Mars", "a flight to Jupiter", "a flight to Saturn", "a flight to Neptune", "a flight to Planet Nine", "a flight to the Sun"];
const A_SPIN: u8 = 1;

/// What's to be said next: where to, as long as something's aboard (and it lands by itself where it goes no further); then how far out, if there are moons; or it's over.
fn waits(r: &Rules, paid: u64, mut t: Trip, kept: u64, tale: u8, tape: &mut impl Tape<Beat>) -> Stand {
    let (mut paid, mut tale) = (paid, tale);
    if t.cargo > 0 {
        let legs = t.legs(r, paid);
        if legs > 0 {
            tape.add(|| Beat::Where { stop: t.stop, cargo: t.cargo, legs });
            return t.stands(paid, 1 + legs, kept);
        }
        (paid, tale) = (paid + t.cargo, A_SPIN + t.stop);
        tape.add(|| Beat::Lands { stop: t.stop, paid: t.cargo, itself: true });
        t.cargo = 0;
    }
    if t.moons != 0 {
        tape.add(|| Beat::Floats { hot: t.hot, at: t.moons });
        return t.stands(paid, 3, kept);
    }
    Stand { paid, kept, tale, ..Default::default() }
}

/// How a round begins: a spin, and all that lifts off; or what's been bought.
pub fn starts(r: &Rules, play: usize, kept: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Stand {
    if play == LAUNCH {
        return waits(r, 0, Trip { cargo: r.launch, ..Default::default() }, kept, 0, tape);
    }
    if play > LAUNCH {
        // (Three moons, each on a reel of its own: two of the five have none.)
        let (a, b) = (d.below(5), d.below(4));
        let without = 1 << a | 1 << (b + u32::from(b >= a));
        let moons = (0..REELS).filter(|reel| without & 1 << reel == 0).fold(0, |m, reel| m | 1 << (reel * ROWS + d.below(ROWS as u32) as usize));
        return waits(r, 0, Trip { moons, hot: play == HOT, ..Default::default() }, kept, 0, tape);
    }
    let grid = reels(r, r.rockets[play], d);
    tape.add(|| Beat::Reels { grid });
    let (all, n) = wins(&r.pays, &grid);
    let mut paid = all[..n].iter().map(|w| w.pays as u64).sum::<u64>();
    if n > 0 {
        tape.add(|| Beat::Wins { wins: all[..n].to_vec(), paid });
    }
    let rockets = places(&grid, ROCKET);
    let up = all[..n].iter().filter(|w| w.rocket).fold(0, |m, w| m | w.at()) & rockets;
    let (idle, mut tank, mut cargo) = (rockets & !up, (kept as u32).min(r.tank - 1), 0);
    if idle != 0 {
        tank += idle.count_ones();
        tape.add(|| Beat::Fuel { at: idle, tank });
        if tank >= r.tank {
            tank -= r.tank;
            let aboard = r.aboard[one_of(r.aboard, d)].0 as u64;
            cargo += aboard;
            tape.add(|| Beat::Red { aboard, tank });
        }
    }
    if up != 0 {
        let aboard = all[..n].iter().filter(|w| w.rocket).map(|w| w.pays as u64).sum::<u64>().max(100);
        cargo += aboard;
        tape.add(|| Beat::Lifts { at: up, aboard });
    }
    let mut moons = places(&grid, MOON);
    if moons.count_ones() >= 3 {
        let pays = match moons.count_ones() {
            3 => 0,
            n => r.four[n as usize - 4] as u64 * 100,
        };
        paid += pays;
        tape.add(|| Beat::Moons { at: moons, pays });
    } else {
        moons = 0;
    }
    waits(r, paid, Trip { cargo, stop: 0, moons, hot: false }, tank as u64, A_SPIN, tape)
}

/// And how it goes on, by what's been said.
pub fn goes_on(r: &Rules, s: Stand, way: u8, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Stand {
    let mut t = Trip::of(&s);
    if t.cargo == 0 {
        return Stand { paid: zero_gravity(r, way as usize, t.hot, t.moons, s.paid, d, tape), kept: s.kept, ..Default::default() };
    }
    let (mut paid, mut tale) = (s.paid, A_SPIN);
    match way.checked_sub(1).and_then(|leg| LEGS.get(leg as usize)) {
        None => {
            (paid, tale) = (paid + t.cargo, A_SPIN + t.stop);
            tape.add(|| Beat::Lands { stop: t.stop, paid: t.cargo, itself: false });
            t.cargo = 0;
        }
        Some(leg) => {
            t.stop += leg.stops;
            if d.below(leg.one_in) == 0 {
                t.cargo *= leg.times;
                tape.add(|| Beat::There { stop: t.stop, cargo: t.cargo });
            } else {
                tape.add(|| Beat::Lost { stop: t.stop, cargo: t.cargo });
                t.cargo = 0;
            }
        }
    }
    waits(r, paid, t, s.kept, tale, tape)
}

/// Which columns and which rows are filled, a bit for each.
fn filled(there: Places) -> (u8, u8) {
    let reels = (0..REELS).filter(|x| there >> (x * ROWS) & COLUMN == COLUMN).fold(0, |m, x| m | 1 << x);
    let rows = (0..ROWS).filter(|y| there >> y & ROW == ROW).fold(0, |m, y| m | 1 << y);
    (reels, rows)
}

/// Zero gravity, this `way` of the three, from where the moons are; `paid` is what the round's won before it.
pub fn zero_gravity(r: &Rules, way: usize, hot: bool, moons: Places, paid: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
    let (comes, worth, twice) = (r.comes[way][usize::from(hot)], r.worth[way], 1 + u32::from(hot));
    let mut sky: Sky = [Thing::default(); CELLS];
    let sum = |sky: &Sky| sky.iter().map(|t| t.worth as u64).sum::<u64>();
    for i in (0..CELLS).filter(|i| moons & 1 << i != 0) {
        sky[i] = Thing { what: A_MOON, worth: worth[one_of(worth, d)].0 * twice };
    }
    tape.add(|| Beat::Sky { way: way as u8, hot, sky });
    let (mut there, mut left, mut lines) = (moons, SPINS, (0u8, 0u8));
    loop {
        // (Whatever's been filled since is worth twice as much, once.)
        let now = filled(there);
        let new = (now.0 & !lines.0, now.1 & !lines.1);
        if new != (0, 0) {
            for (i, t) in sky.iter_mut().enumerate() {
                t.worth <<= u32::from(new.0 >> (i / ROWS) & 1 == 1) + u32::from(new.1 >> (i % ROWS) & 1 == 1);
            }
            lines = now;
            tape.add(|| Beat::InLine { reels: new.0, rows: new.1, sky });
        }
        if there == ALL {
            sky.iter_mut().for_each(|t| t.worth *= 2);
            tape.add(|| Beat::Full { sky });
            break;
        }
        if left == 0 {
            break;
        }
        left -= 1;
        let (mut came, mut gold) = (0, 0);
        for i in (0..CELLS).filter(|i| there & 1 << i == 0) {
            if d.below(100_000) < comes {
                came |= 1 << i;
                if d.below(1_000) < r.golden {
                    gold |= 1 << i;
                } else {
                    let n = one_of(worth, d);
                    sky[i] = Thing { what: PLANET + way as u8 + n as u8, worth: worth[n].0 * twice };
                }
            }
        }
        // (With all that's come beside it.)
        for i in (0..CELLS).filter(|i| gold & 1 << i != 0) {
            sky[i] = Thing { what: GOLD, worth: sum(&sky).min(r.most) as u32 };
        }
        there |= came;
        if came != 0 {
            left = SPINS;
        }
        tape.add(|| Beat::Drift { came, sky, left });
    }
    // The comet hits one of them, any of them as likely.
    let mut n = d.below(there.count_ones());
    let at = (0..CELLS).find(|i| there & 1 << i != 0 && { n = n.wrapping_sub(1); n == u32::MAX }).unwrap_or(0);
    let times = r.comet[one_of(r.comet, d)].0;
    sky[at].worth = (sky[at].worth as u64 * times as u64).min(r.most) as u32;
    tape.add(|| Beat::Comet { at: at as u8, times, sky });
    let won = sum(&sky);
    tape.add(|| Beat::Over { won });
    if paid + won >= r.most {
        tape.add(|| Beat::Most);
    }
    (paid + won).min(r.most)
}

pub(super) fn part(b: &super::Bet, next: Option<(Stand, u8)>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Stand {
    match next {
        None => starts(&RULES, b.play as usize, b.kept, d, tape),
        Some((s, way)) => goes_on(&RULES, s, way, d, tape),
    }
}

#[cfg(test)]
mod tests {
    use super::super::Silent;
    use super::super::lab::{self, Over, Proved, Quick, Sum};
    use super::*;

    /// The rules, with what `SET` changes of them.
    fn rules() -> Rules {
        let mut r = RULES;
        for (name, at, v) in lab::set() {
            match name.as_str() {
                "falls" => r.falls = v.try_into().unwrap(),
                "pays" => r.pays[at[0]] = v.try_into().unwrap(),
                "scale" => r.pays.iter_mut().flatten().for_each(|p| *p = (*p * v[0] + 500) / 1_000),
                "rockets" => r.rockets = v.try_into().unwrap(),
                "moons" => r.moons = v[0],
                "four" => r.four = v.try_into().unwrap(),
                "tank" => r.tank = v[0],
                "aboard" => r.aboard = lab::pairs(&v),
                "comes" => r.comes[at[0]] = v.try_into().unwrap(),
                "worth" => r.worth[at[0]] = lab::pairs(&v),
                "golden" => r.golden = v[0],
                "comet" => r.comet = lab::pairs(&v),
                _ => panic!("{name}"),
            }
        }
        r
    }

    /// A whole round. The ways: whatever's up lands at once; it flies on once, to the next; it does to the one after that. (And zero gravity, that way.)
    fn round(r: &Rules, play: usize, way: usize, kept: u64, d: &mut Quick) -> Over {
        let mut s = starts(r, play, kept, d, &mut Silent);
        let (mut flown, mut bonus) = (false, false);
        while s.asks > 0 {
            let say = if s.aboard == 0 {
                bonus = true;
                way as u8
            } else if !flown && way > 0 && s.asks > way as u8 {
                flown = true;
                way as u8
            } else {
                0
            };
            s = goes_on(r, s, say, d, &mut Silent);
        }
        Over { paid: s.paid, kept: s.kept, bonus }
    }

    /// What each part of it is worth (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 2_000_000), lab::env("T", 8));
        #[derive(Default)]
        struct Got {
            lines: Sum,
            gold: Sum,
            red: Sum,
            moons: [u64; 6],
            four: f64,
            hit: u64,
        }
        let r = rules();
        for (play, name) in [(0, "as it's played"), (BOOSTED, "boosters")] {
            let (mut g, rr) = (Got::default(), r.clone());
            lab::many(
                t,
                move |k| {
                    let (r, mut d, mut g, mut kept) = (rr.clone(), Quick(k * 7_919 + 17), Got::default(), 0);
                    for _ in 0..n {
                        let mut tape = Vec::new();
                        kept = starts(&r, play, kept, &mut d, &mut tape).kept;
                        let (mut lines, mut gold, mut red) = (0, 0, 0);
                        for b in &tape {
                            match b {
                                Beat::Wins { paid, .. } => lines = *paid,
                                Beat::Lifts { aboard, .. } => gold = *aboard,
                                Beat::Red { aboard, .. } => red = *aboard,
                                Beat::Moons { at, pays } => {
                                    g.moons[at.count_ones() as usize] += 1;
                                    g.four += *pays as f64 / 100.0;
                                }
                                _ => {}
                            }
                        }
                        g.hit += u64::from(lines + gold + red > 0);
                        g.lines.add(lines);
                        g.gold.add(gold);
                        g.red.add(red);
                    }
                    g
                },
                |a| {
                    g.lines.and(&a.lines);
                    g.gold.and(&a.gold);
                    g.red.and(&a.red);
                    g.moons.iter_mut().zip(a.moons).for_each(|(x, y)| *x += y);
                    (g.four, g.hit) = (g.four + a.four, g.hit + a.hit);
                },
            );
            let all = g.lines.n as f64;
            println!("{name}: something 1 in {:.2}", all / g.hit as f64);
            g.lines.says("lines");
            println!("    under {}", g.lines.low());
            g.gold.says("golden rockets");
            g.red.says("the red one");
            let sky = g.moons[3..].iter().sum::<u64>() as f64 / all;
            println!("  moons 3: 1 in {:.0}, 4: 1 in {:.0}, 5: 1 in {:.0}, which pay {:.4}", all / g.moons[3] as f64, all / g.moons[4] as f64, all / g.moons[5].max(1) as f64, g.four / all);
            let (own, at) = (g.lines.mean() + g.gold.mean() + g.red.mean() + g.four / all, sky * PLAYS[3].price as f64 * 0.0099);
            println!("  zero gravity 1 in {:.1}: at its price that's {at:.4}, and with it {:.4} of {}", 1.0 / sky, (own + at) / PLAYS[play].price as f64 * 100.0, PLAYS[play].price);
        }
        for hot in [false, true] {
            for way in 0..3 {
                #[derive(Default)]
                struct Sk {
                    s: Sum,
                    things: [u64; CELLS + 1],
                    lines: u64,
                    gold: u64,
                    spins: u64,
                }
                let (mut g, rr, m) = (Sk::default(), r.clone(), n / 40);
                lab::many(
                    t,
                    move |k| {
                        let (mut d, mut g) = (Quick(k * 104_729 + 5 + way as u64), Sk::default());
                        for _ in 0..m {
                            let mut tape = Vec::new();
                            let s = starts(&rr, if hot { HOT } else { 3 }, 0, &mut d, &mut Silent);
                            g.s.add(goes_on(&rr, s, way as u8, &mut d, &mut tape).paid);
                            let Some(Beat::Comet { sky, .. }) = tape.iter().rev().find(|b| matches!(b, Beat::Comet { .. })) else { panic!() };
                            g.things[sky.iter().filter(|t| t.what > 0).count()] += 1;
                            g.gold += sky.iter().filter(|t| t.what == GOLD).count() as u64;
                            g.lines += tape.iter().map(|b| if let Beat::InLine { reels, rows, .. } = b { (reels.count_ones() + rows.count_ones()) as u64 } else { 0 }).sum::<u64>();
                            g.spins += tape.iter().filter(|b| matches!(b, Beat::Drift { .. })).count() as u64;
                        }
                        g
                    },
                    |a| {
                        g.s.and(&a.s);
                        g.things.iter_mut().zip(a.things).for_each(|(x, y)| *x += y);
                        (g.lines, g.gold, g.spins) = (g.lines + a.lines, g.gold + a.gold, g.spins + a.spins);
                    },
                );
                let all = g.s.n as f64;
                g.s.says(&format!("way {way} {:?}{}", r.comes[way], if hot { " hot" } else { "" }));
                println!("    under {}", g.s.low());
                println!("    {:.1} spins, {:.1} things (all fifteen 1 in {:.0}), {:.2} lines, {:.2} golden ones", g.spins as f64 / all, g.things.iter().enumerate().map(|(i, n)| i as f64 * *n as f64).sum::<f64>() / all, all / g.things[CELLS].max(1) as f64, g.lines as f64 / all, g.gold as f64 / all);
            }
        }
    }

    /// The numbers it's to have (`N` rounds of each on each of `T` threads), one after another: how often something floats in, each way; and the rockets.
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 200_000), rules());
        for hot in [false, true] {
            for way in 0..3 {
                let was = r.clone();
                let play = if hot { HOT } else { 3 };
                let x = lab::solve(&format!("way {way}, comes{}", if hot { " hot" } else { "" }), PLAYS[play].price as f64 * 0.0099, 2_000.0, 45_000.0, move |x| {
                    let mut r = was.clone();
                    r.comes[way][usize::from(hot)] = x as u32;
                    lab::worth(n, move |d| round(&r, play, way, 0, d).paid)
                });
                r.comes[way][usize::from(hot)] = x.round() as u32;
            }
        }
        for play in [0, BOOSTED] {
            let was = r.clone();
            let x = lab::solve(["rockets", "rockets with boosters"][play], PLAYS[play].price as f64 * 0.0099, 200.0, 16_000.0, move |x| {
                let mut r = was.clone();
                r.rockets[play] = x as u32;
                whole(&r, play, n * 10)
            });
            r.rockets[play] = x.round() as u32;
        }
        println!("rockets {:?}\ncomes {:?}", r.rockets, r.comes);
    }

    /// What a spin of that kind comes to, all of it, by the average of the three ways.
    fn whole(r: &Rules, play: usize, n: u64) -> f64 {
        let (mut sum, r) = (Sum::default(), r.clone());
        lab::many(lab::env("T", 8), move |k| {
            let (mut d, mut s, mut kept) = (Quick(k * 7_919 + 3), Sum::default(), 0);
            for i in 0..n {
                let o = round(&r, play, (i % 3) as usize, kept, &mut d);
                kept = o.kept;
                s.add(o.paid);
            }
            s
        }, |s| sum.and(&s));
        sum.mean()
    }

    #[test]
    #[ignore]
    fn proof() {
        let r = rules();
        lab::proof(&PLAYS, 3, move |play, way, kept, d| round(&r, play, way, kept, d));
    }

    /// Lines count from the left, on three reels or more; a rocket goes for anything, and takes off with what its lines paid.
    #[test]
    fn what_pays() {
        // (Nothing wins but what's put there: the first three reels have nothing in common.)
        let quiet: Grid = std::array::from_fn(|i| [[ROVER, RAYGUN], [STAR, SATELLITE], [TELESCOPE, SAUCER], [ROVER, RAYGUN], [STAR, SATELLITE]][i / ROWS][i % 2]);
        let of = |g: &Grid| {
            let (all, n) = wins(&PAYS, g);
            all[..n].to_vec()
        };
        assert!(of(&quiet).is_empty());
        let mut g = quiet;
        for reel in 0..3 {
            g[reel * ROWS + 1] = BOWL;
        }
        assert_eq!(of(&g), vec![Win { line: 0, kind: BOWL, reels: 3, pays: PAYS[0][0], rocket: false }]);
        assert_eq!(of(&g)[0].at(), 0b010_010_010);
        // (A rocket on the fourth, and one more bowl.)
        (g[10], g[13]) = (ROCKET, BOWL);
        assert_eq!(of(&g)[0], Win { line: 0, kind: BOWL, reels: 5, pays: PAYS[0][2], rocket: true });
        // (A moon's in the way of everything.)
        g[4] = MOON;
        assert!(of(&g).iter().all(|w| w.line != 0));
        assert!(LINES.iter().enumerate().all(|(i, l)| l.iter().all(|r| (*r as usize) < ROWS) && !LINES[..i].contains(l)));
    }

    /// What a round that's over is called.
    fn told(s: &Stand) -> &'static str {
        TALES[s.tale as usize - 1]
    }

    /// Flying on is worth exactly what's flown with, whichever way; it goes no further than the Sun, nor to more than a round pays; and wherever it can't go on it lands.
    #[test]
    fn every_flight_is_fair() {
        assert!(LEGS.iter().all(|l| l.times == l.one_in as u64), "so many times as much, one time in so many");
        assert!(LEGS.windows(2).all(|l| l[0].times < l[1].times && l[0].stops < l[1].stops), "from the least up");
        let r = &RULES;
        assert_eq!(Trip { cargo: 100, stop: 0, ..Default::default() }.legs(r, 0), 2);
        assert_eq!(Trip { cargo: 100, stop: SUN - 1, ..Default::default() }.legs(r, 0), 1);
        assert_eq!(Trip { cargo: 100, stop: SUN, ..Default::default() }.legs(r, 0), 0);
        assert_eq!(Trip { cargo: r.most / 5, stop: 0, ..Default::default() }.legs(r, 0), 2);
        assert_eq!(Trip { cargo: r.most / 5, stop: 0, ..Default::default() }.legs(r, 1), 1);
        assert_eq!(Trip { cargo: r.most / 2, stop: 0, ..Default::default() }.legs(r, 1), 0);
        // (All the way: it's there one time in 256 with 256 times as much.)
        let (mut there, mut all) = (0u64, 0u64);
        for n in 0..200_000u64 {
            let mut d = Quick(n);
            let mut s = starts(r, LAUNCH, 7, &mut d, &mut Silent);
            assert_eq!((s.paid, s.asks, s.kept), (0, 3, 7));
            while s.asks > 0 {
                s = goes_on(r, s, 1, &mut d, &mut Silent);
            }
            assert!(s.paid == 0 && told(&s) == "a spin" || s.paid == 990 << SUN && told(&s) == "a flight to the Sun");
            (there, all) = (there + u64::from(s.paid > 0), all + 1);
        }
        let one_in = all as f64 / there as f64;
        assert!((220.0..295.0).contains(&one_in), "{one_in}");
        // (Landed at once: what was aboard, to the hundredth.)
        let mut d = Quick(1);
        let s = starts(r, LAUNCH, 0, &mut d, &mut Silent);
        let s = goes_on(r, s, 0, &mut d, &mut Silent);
        assert_eq!((s.paid, s.asks, told(&s)), (r.launch, 0, "a spin"));
    }

    /// Where a round stands between two of its parts comes back as it was.
    #[test]
    fn a_trip_is_kept() {
        let mut d = Quick(9);
        for _ in 0..5_000 {
            let t = Trip { cargo: d.below(1_000_001) as u64, stop: d.below(9) as u8, moons: d.below(1 << CELLS), hot: d.below(2) == 1 };
            assert_eq!(Trip::of(&t.stands(5, 3, 7)), t);
        }
        assert_eq!(Trip::of(&Stand::default()), Trip::default());
    }

    /// What's told of a round is all there was: what the lines pay, what lands and what floats is what it paid; the tank's got what was left to it; nothing's lost but what's aboard.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut seen, mut kept) = ([0u32; 9], 0);
        for n in 0..60_000u64 {
            let (mut d, play) = (Quick(n), if n % 20 == 0 { 2 + (n / 20 % 3) as usize } else { (n % 2) as usize });
            let (was, mut tape) = (kept, Vec::new());
            let mut s = starts(&RULES, play, kept, &mut d, &mut tape);
            let mut say = n;
            while s.asks > 0 {
                let before = s.paid;
                // (Every other one flies on for as long as it can.)
                let (t, way) = (Trip::of(&s), if n % 2 == 1 { 1 } else { (say % s.asks as u64) as u8 });
                say /= 3;
                s = goes_on(&RULES, s, way, &mut d, &mut tape);
                assert!(s.paid >= before && (t.cargo == 0 || t.moons == Trip::of(&s).moons || s.asks == 0), "what's been paid stays, and the moons wait");
            }
            let (mut won, mut tank, mut aboard, mut at) = (0u64, was as u32, if play == LAUNCH { RULES.launch } else { 0 }, 0u8);
            let mut last = [Thing::default(); CELLS];
            for b in &tape {
                match b {
                    Beat::Reels { grid } => assert!(grid[..ROWS].iter().all(|s| *s != ROCKET) && grid.chunks(ROWS).all(|c| c.iter().filter(|s| **s == MOON).count() <= 1)),
                    Beat::Wins { wins, paid } => {
                        assert_eq!(wins.iter().map(|w| w.pays as u64).sum::<u64>(), *paid);
                        won += paid;
                        seen[0] += 1;
                    }
                    Beat::Fuel { at, tank: now } => {
                        tank += at.count_ones();
                        assert_eq!(tank, *now);
                    }
                    Beat::Red { aboard: a, tank: now } => {
                        assert_eq!(tank - RULES.tank, *now);
                        (tank, aboard) = (*now, aboard + a);
                        seen[1] += 1;
                    }
                    Beat::Lifts { aboard: a, .. } => {
                        assert!(*a >= 100);
                        aboard += a;
                        seen[2] += 1;
                    }
                    Beat::Moons { at, pays } => {
                        assert!(at.count_ones() >= 3);
                        won += pays;
                    }
                    Beat::Where { stop, cargo, legs } => assert!((*stop, *cargo) == (at, aboard) && *legs > 0),
                    Beat::There { stop, cargo } => {
                        assert!(*stop > at && *stop <= SUN && [aboard * 2, aboard * 5].contains(cargo));
                        (at, aboard) = (*stop, *cargo);
                        seen[3] += 1;
                    }
                    Beat::Lost { cargo, .. } => {
                        assert_eq!(*cargo, aboard);
                        aboard = 0;
                    }
                    Beat::Lands { stop, paid, itself } => {
                        assert_eq!((*stop, *paid), (at, aboard));
                        won += paid;
                        aboard = 0;
                        seen[4] += u32::from(*itself);
                    }
                    Beat::Floats { .. } => assert_eq!(aboard, 0, "whatever's up is down before it"),
                    Beat::Sky { sky, .. } => last = *sky,
                    Beat::Drift { came, sky, left } => {
                        for i in 0..CELLS {
                            assert!(if came & 1 << i != 0 { last[i].what == 0 && sky[i].what >= GOLD && sky[i].worth > 0 } else { sky[i] == last[i] }, "what's there stays");
                        }
                        assert!(*left <= SPINS && (*came == 0 || *left == SPINS));
                        last = *sky;
                        seen[5] += u32::from(sky.iter().any(|t| t.what == GOLD));
                    }
                    Beat::InLine { reels, rows, sky } => {
                        for (i, t) in sky.iter().enumerate() {
                            assert_eq!(t.worth, last[i].worth << (u32::from(reels >> (i / ROWS) & 1 == 1) + u32::from(rows >> (i % ROWS) & 1 == 1)));
                        }
                        last = *sky;
                        seen[6] += 1;
                    }
                    Beat::Full { sky } => {
                        assert!(sky.iter().zip(&last).all(|(a, b)| a.what > 0 && a.worth == b.worth * 2));
                        last = *sky;
                        seen[7] += 1;
                    }
                    Beat::Comet { at, times, sky } => {
                        assert!(sky.iter().zip(&last).enumerate().all(|(i, (a, b))| a.worth as u64 == if i == *at as usize { (b.worth as u64 * *times as u64).min(RULES.most) } else { b.worth as u64 }));
                        assert!(sky[*at as usize].what > 0);
                        last = *sky;
                    }
                    Beat::Over { won: all } => {
                        assert_eq!(last.iter().map(|t| t.worth as u64).sum::<u64>(), *all);
                        won += all;
                        seen[8] += 1;
                    }
                    Beat::Most => assert!(won >= RULES.most),
                }
            }
            assert_eq!((won.min(RULES.most), tank as u64, aboard), (s.paid, s.kept, 0), "{n}: {tape:?}");
            assert!((s.kept as u32) < RULES.tank);
            kept = s.kept;
        }
        assert!(seen.iter().all(|n| *n > 3), "{seen:?}");
    }

    const PROVED: Proved = Proved("fed9ef225c48f323", &[0.99157, 0.99006, 0.99076, 0.99105, 0.98914]);

    #[test]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        let legs: Vec<_> = LEGS.iter().map(|l| (l.stops, l.times, l.one_in)).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {LINES:?} {legs:?} {SPINS} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }
}
