//! Don't Anger Zeus (0.18; Blue, Dec 26: "I want you to make a Zeus type slot as well", "make it super fun and addictive").
//!
//! Six columns of five. Eight or more of a kind pay wherever they are; they burst, what's over them falls, and more comes in, as long as that wins again. Every
//! burst makes Zeus angrier, and the angrier he is, the more lightning he throws, and the bigger: what a bolt hits becomes a multiplier, and all of them together
//! multiply everything the spin won. At his angriest he loses it: the whole grid is blasted empty but for thrones and multipliers.
//!
//! Four thrones: you're in his seat. How you sit there is up to you: more spins with him calm to begin with, or fewer with him boiling. He never cools down between
//! them, and the multipliers go on one pile that stays. Every way of sitting is worth the same. Thrones that weren't enough aren't lost either: he remembers every one, and once
//! there are enough of those, the seat's yours.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat: the server plays with one that keeps nothing, the app with
//! one that keeps it all, to show it.

use super::super::remaster::Draw;
use super::Tape;

pub const COLS: usize = 6;
pub const ROWS: usize = 5;
pub const CELLS: usize = COLS * ROWS;

/// What lies where: column by column, each from its top.
pub type Grid = [u8; CELLS];
/// Some of its places.
pub type Places = u32;

pub const CROWN: u8 = 0;
pub const HELM: u8 = 1;
pub const SHIELD: u8 = 2;
pub const LYRE: u8 = 3;
pub const APPLE: u8 = 4;
pub const WINE: u8 = 5;
pub const GRAPES: u8 = 6;
pub const WREATH: u8 = 7;
pub const EYE: u8 = 8;
/// How many of them pay by eights.
pub const KINDS: usize = 9;
/// His throne: four are the bonus.
pub const THRONE: u8 = 9;
/// What a bolt left: a multiplier.
pub const ORB: u8 = 10;

/// What eight, ten and twelve of each pay, in hundredths of the bet.
pub const PAYS: [[u32; 3]; KINDS] = [
    [800, 2_000, 5_000],
    [300, 800, 2_000],
    [200, 500, 1_200],
    [120, 250, 1_000],
    [80, 160, 800],
    [60, 120, 600],
    [40, 100, 400],
    [30, 75, 300],
    [20, 60, 200],
];

/// Four, five and six thrones (or more) pay this besides.
pub const THRONES_PAY: [u32; 3] = [300, 500, 10_000];

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    /// How often each kind falls (and a throne, last), by thousandths: in the ordinary game, and in his seat.
    pub falls: [[u32; KINDS + 1]; 2],
    /// How much more often a throne falls when he's been poked, in thousandths.
    pub poked: u32,
    /// Out of a hundred, how often what falls is the same as what fell under it.
    pub same: u32,
    /// How many bursts bring him to each of his five levels: in the ordinary game, and in his seat.
    pub steps: [[u32; 5]; 2],
    /// At each level, the bolts he throws after a burst: so many for sure, and one more so many times in a thousand. In the ordinary game, and in his seat.
    pub bolts: [[(u32, u32); 6]; 2],
    /// What a bolt's worth, by how angry he is; and in his seat, where it's there to stay.
    pub worth: [[u32; 16]; 6],
    pub worth_seat: [u32; 16],
    /// One spin in so many he throws a fit over nothing: of those that win nothing as they fall.
    pub fit: u32,
    /// Every way to sit: how many spins, how many bursts he's had already, what's on the pile; and how often he throws there, in thousandths of what `bolts` says (what
    /// makes all three worth the same).
    pub seats: [(u32, u32, u32, u32); 3],
    /// What more there is on the pile for four thrones, five and six, for each way to sit: worth the same, whichever it is.
    pub more: [[u32; 3]; 3],
    /// Thrones he remembers before the seat's yours.
    pub grudge: u32,
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

/// What a multiplier can be.
pub const VALUES: [u32; 16] = [2, 3, 4, 5, 6, 8, 10, 12, 15, 20, 25, 50, 100, 250, 500, 1000];

pub const RULES: Rules = Rules {
    falls: [
        [46, 60, 72, 86, 128, 134, 140, 146, 152, 20],
        [46, 60, 72, 86, 128, 134, 140, 146, 152, 14],
    ],
    poked: 1_213,
    same: 6,
    steps: [[1, 2, 3, 4, 5], [2, 4, 7, 10, 14]],
    bolts: [
        [(0, 0), (0, 90), (0, 146), (0, 222), (0, 330), (0, 900)],
        [(0, 150), (0, 250), (0, 350), (0, 500), (0, 700), (0, 1000)],
    ],
    worth: [
        [5600, 2600, 800, 400, 220, 130, 100, 50, 35, 25, 16, 12, 5, 2, 1, 1],
        [5600, 2600, 800, 400, 220, 130, 100, 50, 35, 25, 16, 12, 5, 2, 1, 1],
        [5300, 2600, 900, 480, 260, 160, 120, 62, 42, 30, 20, 15, 6, 2, 1, 1],
        [4700, 2600, 1080, 680, 350, 210, 155, 85, 56, 38, 25, 19, 8, 3, 2, 1],
        [4000, 2500, 1250, 870, 500, 320, 230, 130, 85, 60, 40, 30, 12, 6, 4, 3],
        [3300, 2400, 1400, 1040, 660, 460, 340, 195, 130, 92, 60, 46, 18, 10, 7, 6],
    ],
    worth_seat: [4850, 2890, 1160, 450, 220, 140, 110, 60, 45, 30, 20, 14, 6, 3, 1, 1],
    fit: 60,
    seats: [(15, 0, 0, 997), (10, 7, 2, 786), (6, 14, 3, 1_000)],
    more: [[0, 5, 25], [0, 7, 34], [0, 10, 48]],
    grudge: 300,
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 4] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Poke him", mark: "", says: "Thrones fall more often: the bonus comes nearly twice as often.", price: 125, spins: true },
    super::Play { name: "Take his seat", mark: "", says: "The bonus, right away.", price: 5_000, spins: false },
    super::Play { name: "Take his seat, loudly", mark: "25×+", says: "The bonus, with 25× to 48× on the pile already.", price: 20_000, spins: false },
];

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// A whole new grid comes down. (`worth`: what the multipliers among it are worth.)
    Drop { grid: Grid },
    /// He throws a fit over nothing: these become `into`.
    Fit { at: Places, into: u8 },
    /// Eight or more of a kind (kind, how many, what they pay in hundredths of the bet), all of them bursting; how angry he is after it.
    Burst { wins: Vec<(u8, u8, u32)>, at: Places, level: u8 },
    /// He's lost it: everything here goes, and pays nothing.
    Storm { at: Places },
    /// What's left has fallen, and more has come in.
    Fall { grid: Grid },
    /// Bolts: what they hit is a multiplier now.
    Bolts { hits: Vec<(u8, u32)> },
    /// The spin's over: what it won by itself, what its multipliers come to, and what it's all worth (hundredths of the bet).
    Over { won: u64, mult: u32, paid: u64 },
    /// So many thrones, here, and what they pay.
    Thrones { at: Places, pays: u32 },
    /// He remembers so many now.
    Grudge { now: u32 },
    /// The seat's to be had: how one sits there is to be said. (What's on the pile as it begins, for each way.)
    Seat { piles: [u32; 3] },
    /// It's sat in, this way.
    Sits { way: u8, spins: u32, level: u8, pile: u32 },
    /// One of those spins begins: which, of how many.
    Spin { n: u32, of: u32 },
    /// Its multipliers go on the pile.
    Pile { now: u32 },
    /// More spins, for thrones.
    More { spins: u32 },
    /// It pays the most there is: he's had enough.
    Most,
}

/// How a spin of the ordinary game leaves things.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct After {
    /// Hundredths of the bet so far.
    pub paid: u64,
    /// The seat's to be had, and for how many thrones (0: he remembered enough).
    pub seat: bool,
    pub thrones: u32,
    /// Thrones he remembers.
    pub grudge: u32,
}

/// A part of a round: the spin (or none, where the seat's been bought); then his seat, sat in the way that was said.
pub(super) fn part(b: &super::Bet, next: Option<(super::Stand, u8)>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> super::Stand {
    let r = &RULES;
    match next {
        None if b.play >= 2 => {
            let with = if b.play == 2 { 4 } else { 6 };
            tape.add(|| Beat::Seat { piles: piles(r, with) });
            super::Stand { paid: 0, asks: 3, with, kept: b.kept, ..Default::default() }
        }
        None => {
            let a = play(r, b.kept as u32, b.play == 1, d, tape);
            super::Stand { paid: a.paid, asks: if a.seat { 3 } else { 0 }, with: a.thrones, kept: a.grudge as u64, ..Default::default() }
        }
        Some((s, way)) => super::Stand { paid: sit(r, way as usize, s.with, s.paid, d, tape), asks: 0, with: 0, kept: s.kept, ..Default::default() },
    }
}

/// Which of the game's two halves.
const PLAY: usize = 0;
const SEAT: usize = 1;

fn pick(weights: &[u32], d: &mut impl Draw) -> usize {
    let all: u32 = weights.iter().sum();
    let mut n = d.below(all);
    for (i, w) in weights.iter().enumerate() {
        if n < *w {
            return i;
        }
        n -= w;
    }
    weights.len() - 1
}

/// A column's empty places, from the lowest up, filled.
fn fill(r: &Rules, half: usize, grid: &mut Grid, col: usize, empty: usize, ante: bool, d: &mut impl Draw) {
    let mut falls = r.falls[half];
    if ante {
        falls[..KINDS].iter_mut().for_each(|f| *f *= 1000);
        falls[KINDS] *= r.poked;
    }
    let mut under = None;
    for row in (0..empty).rev() {
        let sym = match under {
            Some(u) if u != THRONE && d.below(100) < r.same => u,
            _ => pick(&falls, d) as u8,
        };
        under = Some(sym);
        grid[col * ROWS + row] = sym;
    }
}

fn whole(r: &Rules, half: usize, ante: bool, d: &mut impl Draw) -> Grid {
    let mut g = [0; CELLS];
    for c in 0..COLS {
        fill(r, half, &mut g, c, ROWS, ante, d);
    }
    g
}

/// Every kind there are eight or more of.
fn wins(grid: &Grid) -> (Vec<(u8, u8, u32)>, Places) {
    let mut n = [0u8; ORB as usize + 1];
    for s in grid {
        n[*s as usize] += 1;
    }
    let mut out = Vec::new();
    let mut at = 0;
    for k in 0..KINDS {
        if n[k] >= 8 {
            let pays = PAYS[k][match n[k] {
                8..=9 => 0,
                10..=11 => 1,
                _ => 2,
            }];
            out.push((k as u8, n[k], pays));
            for (i, s) in grid.iter().enumerate() {
                if *s == k as u8 {
                    at |= 1 << i;
                }
            }
        }
    }
    (out, at)
}

/// Those places empty: what's over them falls, and more comes in.
fn falls(r: &Rules, half: usize, grid: &mut Grid, worth: &mut [u32; CELLS], gone: Places, ante: bool, d: &mut impl Draw) {
    for c in 0..COLS {
        let mut low = ROWS;
        for row in (0..ROWS).rev() {
            let i = c * ROWS + row;
            if gone & (1 << i) == 0 {
                low -= 1;
                let to = c * ROWS + low;
                grid[to] = grid[i];
                worth[to] = worth[i];
            }
        }
        for row in 0..low {
            worth[c * ROWS + row] = 0;
        }
        fill(r, half, grid, c, low, ante, d);
    }
}

fn thrones(grid: &Grid) -> (u32, Places) {
    grid.iter().enumerate().filter(|(_, s)| **s == THRONE).fold((0, 0), |(n, at), (i, _)| (n + 1, at | 1 << i))
}

/// How angry so many bursts make him.
pub fn level(r: &Rules, half: usize, bursts: u32) -> usize {
    r.steps[half].iter().filter(|s| bursts >= **s).count()
}

/// How a spin came out.
struct Spun {
    won: u64,
    mult: u32,
    thrones: u32,
    at: Places,
}

/// How things stand between him and the goat.
struct Him {
    /// Bursts he's had.
    bursts: u32,
    /// What's on the pile.
    pile: u32,
    /// How often he throws, in thousandths of the usual.
    arm: u32,
}

/// One spin, till nothing more wins. `last`: the last in his seat always wins: he throws a fit, if it doesn't by itself.
fn spin(r: &Rules, half: usize, him: &mut Him, ante: bool, last: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Spun {
    let mut grid = whole(r, half, ante, d);
    let mut worth = [0u32; CELLS];
    tape.add(|| Beat::Drop { grid });
    let (mut now, mut at) = wins(&grid);
    if now.is_empty() && (last || half == PLAY && d.below(r.fit) == 0) {
        // (What he makes them all into is there already, more of the dear kinds than fall by themselves; and there are just enough of them, or a few more.)
        let into = pick(&[3, 5, 8, 12, 16, 18, 18, 14, 6], d) as u8;
        let have = grid.iter().filter(|s| **s == into).count() as u32;
        let want = 8 + pick(&[60, 20, 10, 5, 3, 2], d) as u32;
        let mut hit = 0;
        let mut left = want.saturating_sub(have);
        while left > 0 {
            let i = d.below(CELLS as u32) as usize;
            if grid[i] != into && grid[i] != THRONE {
                grid[i] = into;
                hit |= 1 << i;
                left -= 1;
            }
        }
        tape.add(|| Beat::Fit { at: hit, into });
        (now, at) = wins(&grid);
    }
    let mut won = 0u64;
    let mut stormed = false;
    while !now.is_empty() {
        won += now.iter().map(|w| w.2 as u64).sum::<u64>();
        let before = level(r, half, him.bursts);
        him.bursts += 1;
        let lvl = level(r, half, him.bursts);
        tape.add(|| Beat::Burst { wins: now.clone(), at, level: lvl as u8 });
        falls(r, half, &mut grid, &mut worth, at, ante, d);
        // At his angriest, the moment he gets there: everything goes but thrones and multipliers.
        if lvl == 5 && (before < 5 || half == SEAT && (him.bursts - r.steps[SEAT][4]) % 6 == 0) && !stormed {
            stormed = true;
            tape.add(|| Beat::Fall { grid });
            let mut all = 0;
            for (i, s) in grid.iter().enumerate() {
                if *s < THRONE {
                    all |= 1 << i;
                }
            }
            tape.add(|| Beat::Storm { at: all });
            falls(r, half, &mut grid, &mut worth, all, ante, d);
        }
        tape.add(|| Beat::Fall { grid });
        (now, at) = wins(&grid);
        // What he throws hits nothing that's winning, and no throne.
        let (sure, maybe) = r.bolts[half][lvl];
        let maybe = maybe * him.arm;
        let n = sure + u32::from(maybe > 0 && d.below(1_000_000) < maybe);
        let mut hits = Vec::new();
        for _ in 0..n {
            let mut free = [0u8; CELLS];
            let mut many = 0;
            for (i, s) in grid.iter().enumerate() {
                if *s < THRONE && at & (1 << i) == 0 {
                    free[many] = i as u8;
                    many += 1;
                }
            }
            if many == 0 {
                break;
            }
            let i = free[d.below(many as u32) as usize];
            let v = VALUES[pick(if half == SEAT { &r.worth_seat } else { &r.worth[lvl] }, d)];
            grid[i as usize] = ORB;
            worth[i as usize] = v;
            hits.push((i, v));
        }
        if !hits.is_empty() {
            tape.add(|| Beat::Bolts { hits });
        }
    }
    let mult: u32 = worth.iter().sum();
    let (n, places) = thrones(&grid);
    Spun { won, mult, thrones: n, at: places }
}

fn thrones_pay(n: u32) -> u32 {
    match n {
        0..=3 => 0,
        4 => THRONES_PAY[0],
        5 => THRONES_PAY[1],
        _ => THRONES_PAY[2],
    }
}

/// A spin of the ordinary game. Whether the seat's to be had after it is in how it stands.
pub fn play(r: &Rules, grudge: u32, ante: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> After {
    let mut him = Him { bursts: 0, pile: 0, arm: 1_000 };
    let s = spin(r, PLAY, &mut him, ante, false, d, tape);
    let mut paid = s.won * if s.mult > 0 { s.mult as u64 } else { 1 };
    tape.add(|| Beat::Over { won: s.won, mult: s.mult, paid });
    let mut grudge = grudge;
    let mut seat = false;
    if s.thrones > 0 {
        let pays = thrones_pay(s.thrones);
        paid += pays as u64;
        seat = s.thrones >= 4;
        tape.add(|| Beat::Thrones { at: s.at, pays });
        // (Ones that brought the seat aren't remembered as well.)
        if !seat {
            grudge += s.thrones;
            tape.add(|| Beat::Grudge { now: grudge.min(r.grudge) });
            if grudge >= r.grudge {
                grudge = 0;
                seat = true;
            }
        }
    }
    if paid >= r.most {
        paid = r.most;
        seat = false;
        tape.add(|| Beat::Most);
    }
    let thrones = if s.thrones >= 4 { s.thrones } else { 0 };
    if seat {
        tape.add(|| Beat::Seat { piles: piles(r, thrones) });
    }
    After { paid, seat, thrones, grudge }
}

/// What's on the pile as one sits down, for each way, with so many `thrones` (none: he remembered enough).
pub fn piles(r: &Rules, thrones: u32) -> [u32; 3] {
    [0, 1, 2].map(|w| r.seats[w].2 + r.more[w][(thrones.clamp(4, 6) - 4) as usize])
}

/// His seat, sat in this `way` of the three, for so many `thrones` (five or six begin with something on the pile; none: he remembered enough); `paid` is what the
/// round's won before it.
pub fn sit(r: &Rules, way: usize, thrones: u32, paid: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
    let (mut of, bursts, _, arm) = r.seats[way];
    let mut him = Him { bursts, pile: piles(r, thrones)[way], arm };
    let mut paid = paid;
    tape.add(|| Beat::Sits { way: way as u8, spins: of, level: level(r, SEAT, bursts) as u8, pile: him.pile });
    let mut n = 0;
    while n < of {
        n += 1;
        tape.add(|| Beat::Spin { n, of });
        let s = spin(r, SEAT, &mut him, false, n == of, d, tape);
        let mut this = s.won;
        // (Every win of his seat's is multiplied by the whole pile, whether or not this spin added to it.)
        if s.won > 0 {
            if s.mult > 0 {
                him.pile += s.mult;
                tape.add(|| Beat::Pile { now: him.pile });
            }
            this = s.won * him.pile.max(1) as u64;
        }
        tape.add(|| Beat::Over { won: s.won, mult: if s.won > 0 { him.pile } else { 0 }, paid: this });
        if s.thrones >= 3 {
            let pays = thrones_pay(s.thrones);
            this += pays as u64;
            of += 5;
            tape.add(|| Beat::Thrones { at: s.at, pays });
            tape.add(|| Beat::More { spins: 5 });
        }
        paid += this;
        if paid >= r.most {
            paid = r.most;
            tape.add(|| Beat::Most);
            break;
        }
    }
    paid
}

#[cfg(test)]
#[path = "zeus_lab.rs"]
mod lab;
