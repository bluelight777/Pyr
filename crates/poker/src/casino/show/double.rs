//! Double Trouble (0.18): what bursts goes in her jars.
//!
//! Five reels of three. Three or more of a kind on reels side by side, from the left, pay for every way there is through them. They burst, what's over them falls, more comes in, and it goes on for as
//! long as that wins again. All of it's multiplied by the witch's number, and every burst adds one to that.
//!
//! The toadstools, frogs, crystals and bats that burst drop into a jar each, and stay there from one spin to the next. A full jar's a potion: once nothing wins any more she pours it in, the number
//! doubles, and something always comes of it. Red doubles it twice, and has everything blown off the reels and come down anew. Green makes twins of the reels, three of them or more, from the left.
//! Blue turns some of her small things into one and the same better one. Purple lets bats out, and what they land on is wild.
//!
//! Three cauldrons are midnight, where the jars are smaller and the number's never set back. How one begins it is up to them, and every way is worth the same.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const REELS: usize = 5;
pub const ROWS: usize = 3;
pub const CELLS: usize = REELS * ROWS;

/// What lies where: reel by reel, each from its top.
pub type Grid = [u8; CELLS];
/// Some of its places.
pub type Places = u32;

pub const CAT: u8 = 0;
pub const MOON: u8 = 1;
pub const PUMPKIN: u8 = 2;
pub const BONES: u8 = 3;
/// The four that go in the jars, from here on.
pub const SMALL: u8 = 4;
pub const TOADSTOOL: u8 = 4;
pub const FROG: u8 = 5;
pub const CRYSTALS: u8 = 6;
pub const BAT: u8 = 7;
/// How many of them pay.
pub const KINDS: usize = 8;
/// The hat goes for any of them (never on the first reel).
pub const HAT: u8 = 8;
/// The cauldron, one to a reel at the most: three are midnight.
pub const POT: u8 = 9;

/// Her potions, by the jar they're in.
pub const RED: usize = 0;
pub const GREEN: usize = 1;
pub const BLUE: usize = 2;
pub const PURPLE: usize = 3;
pub const JARS: usize = 4;

/// What three, four and five reels of each pay for every way through them, in hundredths of the bet.
pub const PAYS: [[u32; 3]; KINDS] = [[14, 24, 48], [11, 18, 36], [9, 15, 30], [7, 12, 24], [5, 7, 13], [5, 7, 13], [5, 7, 13], [5, 7, 13]];

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    pub pays: [[u32; 3]; KINDS],
    /// How often each kind falls, and a hat, last.
    pub falls: [u32; KINDS + 1],
    /// Out of a hundred, how often what falls is the same as what's under it.
    pub same: u32,
    /// How often a cauldron falls, in every 100,000: as it's played, with more in the pot ([`PLAYS`]), and at midnight.
    pub pots: [u32; 3],
    /// What a jar holds: as it's played, with more in the pot, and at midnight.
    pub jar: [u32; 3],
    /// How often green makes three, four or five of the reels the same.
    pub twins: [u32; 3],
    /// How often blue turns them into each of the better four; and how often that's three of them, four or five.
    pub into: [u32; 4],
    pub turns: [u32; 3],
    /// How often purple lets two, three or four bats out.
    pub bats: [u32; 3],
    /// Every way through midnight: the spins; and the number it begins with, in thousandths (so much for sure, and one more so often): as it comes, and boiling.
    pub ways: [(u32, [u32; 2]); 3],
    /// Spins more for three cauldrons there.
    pub again: u32,
    /// What four cauldrons pay, and five, in times the bet.
    pub four: [u32; 2],
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

pub const RULES: Rules = Rules {
    pays: PAYS,
    falls: [8, 10, 12, 13, 17, 17, 17, 17, 2],
    same: 0,
    pots: [2_454, 2_429, 2_600],
    jar: [18, 26, 12],
    twins: [85, 13, 2],
    into: [1, 2, 3, 4],
    turns: [60, 30, 10],
    bats: [75, 22, 3],
    ways: [(10, [23_428, 72_652]), (7, [38_723, 109_835]), (4, [55_233, 151_021])],
    again: 3,
    four: [5, 25],
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 4] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "A pinch more", mark: "", says: "All that goes in the jars counts twice.", price: 150, spins: true },
    super::Play { name: "Midnight", mark: "", says: "The bonus, right away.", price: 7_500, spins: false },
    super::Play { name: "Midnight, boiling", mark: "HOT", says: "The bonus, with her number far up already as it begins.", price: 20_000, spins: false },
];

/// The number's never more than this.
pub const NUMBER_MOST: u32 = 99_999;

/// Some of a kind, on reels side by side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Win {
    pub kind: u8,
    pub at: Places,
    /// On so many reels, and so many ways through them.
    pub reels: u8,
    pub ways: u32,
    /// What all those ways pay together, in hundredths of the bet, before her number.
    pub pays: u32,
}

/// What's in the jars.
pub type Jars = [u32; JARS];

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// A whole new grid comes down.
    Fresh { grid: Grid },
    /// All that won and burst, times this number; and the number and the jars after it.
    Burst { wins: Vec<Win>, times: u32, number: u32, jars: Jars },
    /// What's left has fallen, and more has come in.
    Fall { grid: Grid },
    /// She's poured one in: which, the number and the jars after it, where it did something, and how the reels are now.
    Pour { potion: u8, number: u32, jars: Jars, at: Places, grid: Grid },
    /// The spin's over, and what it's won.
    Over { paid: u64 },
    /// Cauldrons enough, here; and what they pay by themselves, in hundredths of the bet.
    Pots { at: Places, pays: u64 },
    /// It's nearly midnight: how one begins it is to be said.
    Midnight { boiling: bool },
    /// It strikes twelve: this way, with so many spins and that number. (The jars are small ones, and empty.)
    Strikes { way: u8, spins: u32, number: u32 },
    /// One of its spins begins: which, of how many.
    Spin { n: u32, of: u32 },
    /// More spins, for cauldrons.
    More { spins: u32 },
    /// It pays the most there is.
    Most,
}

/// What it keeps: how full the jars are, six bits each.
pub fn pack(jars: &Jars) -> u64 {
    jars.iter().enumerate().map(|(i, n)| (*n.min(&63) as u64) << (6 * i)).sum()
}

pub fn unpack(n: u64) -> Option<Jars> {
    (n >> (6 * JARS) == 0).then(|| std::array::from_fn(|i| (n >> (6 * i) & 63) as u32))
}

const REEL: Places = (1 << ROWS) - 1;
const ALL: Places = (1 << CELLS) - 1;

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

/// One of the places in there, any of them as likely.
fn any(m: Places, d: &mut impl Draw) -> Places {
    let (mut m, mut k) = (m, d.below(m.count_ones()));
    while k > 0 {
        m &= m - 1;
        k -= 1;
    }
    m & m.wrapping_neg()
}

/// Where this lies.
fn places(grid: &Grid, s: u8) -> Places {
    grid.iter().enumerate().fold(0, |m, (i, g)| m | u32::from(*g == s) << i)
}

/// All there is on reels side by side, from the left: three of them, or more.
fn wins(r: &Rules, grid: &Grid) -> ([Win; KINDS], usize) {
    let mut all = [0 as Places; POT as usize + 1];
    for (i, s) in grid.iter().enumerate() {
        all[*s as usize] |= 1 << i;
    }
    let (mut out, mut n) = ([Win::default(); KINDS], 0);
    for kind in 0..KINDS {
        let at = all[kind] | all[HAT as usize];
        let (mut reels, mut ways) = (0, 1);
        while reels < REELS && at >> (reels * ROWS) & REEL != 0 {
            ways *= (at >> (reels * ROWS) & REEL).count_ones();
            reels += 1;
        }
        // (The hat's never on the first reel: there's one of the kind itself in all of them.)
        if reels >= 3 && all[kind] & REEL != 0 {
            out[n] = Win { kind: kind as u8, at: at & ((1 << (reels * ROWS)) - 1), reels: reels as u8, ways, pays: ways * r.pays[kind][reels - 3] };
            n += 1;
        }
    }
    (out, n)
}

/// What falls into a reel's empty places, from the lowest up.
fn fills(r: &Rules, grid: &mut Grid, reel: usize, empty: usize, pots: u32, d: &mut impl Draw) {
    let mut pot = grid[reel * ROWS + empty..(reel + 1) * ROWS].contains(&POT);
    for row in (0..empty).rev() {
        let i = reel * ROWS + row;
        grid[i] = if !pot && d.below(100_000) < pots {
            pot = true;
            POT
        } else if row + 1 < ROWS && (grid[i + 1] as usize) < KINDS && d.below(100) < r.same {
            grid[i + 1]
        } else {
            pick(&r.falls[..KINDS + usize::from(reel > 0)], d) as u8
        };
    }
}

/// Those are gone: what's over them falls, and more comes in.
fn falls(r: &Rules, grid: &mut Grid, gone: Places, pots: u32, d: &mut impl Draw) {
    for reel in 0..REELS {
        let mut low = ROWS;
        for row in (0..ROWS).rev() {
            let i = reel * ROWS + row;
            if gone & 1 << i == 0 {
                low -= 1;
                grid[reel * ROWS + low] = grid[i];
            }
        }
        fills(r, grid, reel, low, pots, d);
    }
}

/// One of these on each of the first three reels, if nothing wins as it is. (What she pours in always comes to something.)
fn sees_to_it(r: &Rules, grid: &mut Grid, kind: u8, d: &mut impl Draw) -> Places {
    let mut at = 0;
    if wins(r, grid).1 == 0 {
        for reel in 0..3 {
            let on = REEL << (reel * ROWS);
            if (places(grid, kind) | places(grid, HAT) & !REEL) & on == 0 {
                let i = any(on & !places(grid, POT), d);
                grid[i.trailing_zeros() as usize] = kind;
                at |= i;
            }
        }
    }
    at
}

/// She pours a potion over the reels: where it did something.
fn pours(r: &Rules, potion: usize, grid: &mut Grid, pots: u32, d: &mut impl Draw) -> Places {
    let pot = places(grid, POT);
    match potion {
        RED => {
            falls(r, grid, ALL & !pot, pots, d);
            sees_to_it(r, grid, pick(&r.falls[..KINDS], d) as u8, d);
            ALL & !places(grid, POT)
        }
        GREEN => {
            let reels = 3 + pick(&r.twins, d);
            // (The most mixed of them has twins: any of those as likely.)
            let kinds = |reel: usize| (0..KINDS as u8).filter(|k| grid[reel * ROWS..(reel + 1) * ROWS].contains(k)).count();
            let most = (0..reels).map(kinds).max().unwrap();
            let like = any((0..reels).filter(|x| kinds(*x) == most).fold(0, |m, x| m | 1 << x), d).trailing_zeros() as usize;
            // (Neither a cauldron nor a hat has a twin.)
            let of: [u8; ROWS] = std::array::from_fn(|row| grid[like * ROWS + row]);
            let mut at = REEL << (like * ROWS);
            for reel in (0..reels).filter(|x| *x != like) {
                for (row, s) in of.iter().enumerate() {
                    let i = reel * ROWS + row;
                    if (*s as usize) < KINDS && grid[i] != POT {
                        grid[i] = *s;
                        at |= 1 << i;
                    }
                }
            }
            let of = of.into_iter().find(|s| (*s as usize) < KINDS).unwrap_or(CAT);
            at | sees_to_it(r, grid, of, d)
        }
        BLUE => {
            let into = pick(&r.into, d) as u8;
            let small = (SMALL..HAT).fold(0, |m, s| m | places(grid, s));
            let mut at = 0;
            // (One on each of the first three reels, and more wherever.)
            for n in 0..3 + pick(&r.turns, d) {
                let free = if n < 3 { REEL << (n * ROWS) } else { ALL } & small & !at;
                if free != 0 {
                    at |= any(free, d);
                }
            }
            (0..CELLS).filter(|i| at & 1 << i != 0).for_each(|i| grid[i] = into);
            at | sees_to_it(r, grid, into, d)
        }
        _ => {
            // (One on the second reel and one on the third for sure: with those, all there is on the first wins.)
            let mut at = 0;
            for n in 0..2 + pick(&r.bats, d) {
                let free = match n {
                    0 => REEL << ROWS,
                    1 => REEL << (2 * ROWS),
                    _ => ALL & !REEL,
                } & !pot & !at;
                if free != 0 {
                    at |= any(free, d);
                }
            }
            (0..CELLS).filter(|i| at & 1 << i != 0).for_each(|i| grid[i] = HAT);
            at
        }
    }
}

/// How a spin came out.
struct Spun {
    won: u64,
    pots: Places,
}

/// How it's played ([`Rules::pots`]).
const PLAY: usize = 0;
const PINCH: usize = 1;
const NIGHT: usize = 2;

/// One spin, till nothing more wins and no jar's full. `last`: the last one at midnight always ends in a potion, from the fullest jar, whatever's in it.
fn spin(r: &Rules, how: usize, jars: &mut Jars, number: &mut u32, last: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Spun {
    let (size, pots, twice) = (r.jar[how], r.pots[how], 1 + u32::from(how == PINCH));
    let mut grid = [HAT; CELLS];
    (0..REELS).for_each(|reel| fills(r, &mut grid, reel, ROWS, pots, d));
    tape.add(|| Beat::Fresh { grid });
    let (mut won, mut last) = (0u64, last);
    loop {
        let (now, n) = wins(r, &grid);
        if n > 0 {
            let (mut gone, times) = (0, *number);
            for w in &now[..n] {
                won += w.pays as u64 * times as u64;
                gone |= w.at;
            }
            for (i, s) in grid.iter().enumerate() {
                if gone & 1 << i != 0 && (SMALL..HAT).contains(s) {
                    jars[(*s - SMALL) as usize] += twice;
                }
            }
            *number = (*number + 1).min(NUMBER_MOST);
            tape.add(|| Beat::Burst { wins: now[..n].to_vec(), times, number: *number, jars: *jars });
            falls(r, &mut grid, gone, pots, d);
            tape.add(|| Beat::Fall { grid });
            continue;
        }
        let full = (0..JARS).find(|i| jars[*i] >= size);
        let Some(potion) = full.or_else(|| last.then(|| (0..JARS).rev().max_by_key(|i| jars[*i]).unwrap())) else { break };
        last &= full.is_some();
        jars[potion] = jars[potion].saturating_sub(size);
        *number = (*number * if potion == RED { 4 } else { 2 }).min(NUMBER_MOST);
        let at = pours(r, potion, &mut grid, pots, d);
        tape.add(|| Beat::Pour { potion: potion as u8, number: *number, jars: *jars, at, grid });
    }
    Spun { won, pots: places(&grid, POT) }
}

/// A spin of the ordinary game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct After {
    /// Hundredths of the bet so far.
    pub paid: u64,
    /// So many cauldrons (fewer than three: it isn't midnight).
    pub pots: u32,
    pub jars: Jars,
}

pub fn play(r: &Rules, kept: u64, pinch: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> After {
    let (mut jars, mut number) = (unpack(kept).unwrap_or_default(), 1);
    let s = spin(r, if pinch { PINCH } else { PLAY }, &mut jars, &mut number, false, d, tape);
    let (mut paid, mut pots) = (s.won, s.pots.count_ones());
    tape.add(|| Beat::Over { paid });
    if pots >= 3 {
        let pays = pays_for(r, pots);
        paid += pays;
        tape.add(|| Beat::Pots { at: s.pots, pays });
    }
    if paid >= r.most {
        (paid, pots) = (r.most, 0);
        tape.add(|| Beat::Most);
    }
    if pots >= 3 {
        tape.add(|| Beat::Midnight { boiling: false });
    }
    After { paid, pots, jars }
}

/// What so many cauldrons pay by themselves, in hundredths of the bet.
fn pays_for(r: &Rules, pots: u32) -> u64 {
    match pots {
        0..=3 => 0,
        4 => r.four[0] as u64 * 100,
        _ => r.four[1] as u64 * 100,
    }
}

/// Midnight, this `way` of the three; `paid` is what the round's won before it, and `boiling`: with the number far up.
pub fn midnight(r: &Rules, way: usize, boiling: bool, paid: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
    let (mut of, begins) = r.ways[way];
    let begins = begins[usize::from(boiling)];
    let mut number = (begins / 1_000 + u32::from(d.below(1_000) < begins % 1_000)).max(1);
    let (mut jars, mut paid) = ([0; JARS], paid);
    tape.add(|| Beat::Strikes { way: way as u8, spins: of, number });
    let mut n = 0;
    while n < of {
        n += 1;
        tape.add(|| Beat::Spin { n, of });
        let s = spin(r, NIGHT, &mut jars, &mut number, n == of, d, tape);
        paid += s.won;
        tape.add(|| Beat::Over { paid: s.won });
        let pots = s.pots.count_ones();
        if pots >= 3 {
            let pays = pays_for(r, pots);
            (paid, of) = (paid + pays, of + r.again);
            tape.add(|| Beat::Pots { at: s.pots, pays });
            tape.add(|| Beat::More { spins: r.again });
        }
        if paid >= r.most {
            paid = r.most;
            tape.add(|| Beat::Most);
            break;
        }
    }
    paid
}

/// What the night begins with, besides the way: as it comes, or bought boiling.
const COMES: u32 = 0;
const BOILS: u32 = 1;

/// A part of a round: the spin (or none, where midnight's been bought); then midnight, by the way that was said.
pub(super) fn part(b: &super::Bet, next: Option<(super::Stand, u8)>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> super::Stand {
    let r = &RULES;
    match next {
        None if b.play >= 2 => {
            let boiling = b.play == 3;
            tape.add(|| Beat::Midnight { boiling });
            super::Stand { paid: 0, asks: 3, with: if boiling { BOILS } else { COMES }, kept: b.kept, ..Default::default() }
        }
        None => {
            let a = play(r, b.kept, b.play == 1, d, tape);
            super::Stand { paid: a.paid, asks: if a.pots >= 3 { 3 } else { 0 }, with: COMES, kept: pack(&a.jars), ..Default::default() }
        }
        Some((s, way)) => super::Stand { paid: midnight(r, way as usize, s.with == BOILS, s.paid, d, tape), asks: 0, with: 0, kept: s.kept, ..Default::default() },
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
                "hat" => r.falls[KINDS] = v[0],
                "same" => r.same = v[0],
                "pots" => r.pots = v.try_into().unwrap(),
                "pot" => r.pots[at[0]] = v[0],
                "jar" => r.jar = v.try_into().unwrap(),
                "twins" => r.twins = v.try_into().unwrap(),
                "into" => r.into = v.try_into().unwrap(),
                "turns" => r.turns = v.try_into().unwrap(),
                "pays" => r.pays[at[0]] = v.try_into().unwrap(),
                "bats" => r.bats = v.try_into().unwrap(),
                "scale" => r.pays.iter_mut().flatten().for_each(|p| *p = (*p * v[0] + 500) / 1_000),
                "way" => r.ways[at[0]] = (v[0], [v[1], v[2]]),
                "again" => r.again = v[0],
                "four" => r.four = v.try_into().unwrap(),
                _ => panic!("{name}"),
            }
        }
        r
    }

    fn round(r: &Rules, play: usize, way: usize, kept: u64, d: &mut Quick) -> Over {
        if play >= 2 {
            return Over { paid: midnight(r, way, play == 3, 0, d, &mut Silent), kept, bonus: true };
        }
        let a = super::play(r, kept, play == 1, d, &mut Silent);
        let bonus = a.pots >= 3;
        Over { paid: if bonus { midnight(r, way, false, a.paid, d, &mut Silent) } else { a.paid }, kept: pack(&a.jars), bonus }
    }

    /// What each part of it is worth (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 2_000_000), lab::env("T", 8));
        #[derive(Default)]
        struct Got {
            all: Sum,
            bursts: [u64; 12],
            pots: [u64; 6],
            poured: [u64; 4],
            by: [f64; 4],
            most: [u64; 8],
        }
        let r = rules();
        for (half, name) in [(PLAY, "as it's played"), (PINCH, "a pinch more")] {
            let mut g = Got::default();
            let rr = r.clone();
            lab::many(
                t,
                move |k| {
                    let (r, mut d, mut g, mut kept) = (rr.clone(), Quick(k * 7_919 + 17), Got::default(), 0);
                    for _ in 0..n {
                        let mut tape = Vec::new();
                        let a = super::play(&r, kept, half == PINCH, &mut d, &mut tape);
                        kept = pack(&a.jars);
                        g.all.add(a.paid);
                        g.pots[a.pots as usize] += 1;
                        g.bursts[tape.iter().filter(|b| matches!(b, Beat::Burst { .. })).count().min(11)] += 1;
                        let (mut number, mut by) = (1, None);
                        for b in &tape {
                            match b {
                                Beat::Pour { potion, number: now, .. } => {
                                    g.poured[*potion as usize] += 1;
                                    (by, number) = (Some(*potion as usize), *now);
                                }
                                Beat::Burst { wins, times, number: now, .. } => {
                                    number = *now;
                                    if let Some(p) = by.take() {
                                        g.by[p] += wins.iter().map(|w| w.pays as f64).sum::<f64>() * *times as f64 / 100.0;
                                    }
                                }
                                _ => {}
                            }
                        }
                        g.most[[2, 3, 5, 10, 20, 50, 100].iter().position(|x| number < *x).unwrap_or(7)] += 1;
                    }
                    g
                },
                |a| {
                    g.all.and(&a.all);
                    for (x, y) in g.bursts.iter_mut().zip(a.bursts).chain(g.pots.iter_mut().zip(a.pots)).chain(g.poured.iter_mut().zip(a.poured)).chain(g.most.iter_mut().zip(a.most)) {
                        *x += y;
                    }
                    g.by.iter_mut().zip(a.by).for_each(|(x, y)| *x += y);
                },
            );
            let all = g.all.n as f64;
            let part = |v: &[u64]| v.iter().map(|c| format!("{:.3}%", *c as f64 / all * 100.0)).collect::<Vec<_>>().join(" ");
            g.all.says(name);
            println!("  bursts {}\n  cauldrons {}\n  her number at the end, under 2 3 5 10 20 50 100: {}", part(&g.bursts), part(&g.pots), part(&g.most));
            println!("  a potion 1 in {:.1}: {}", all / g.poured.iter().sum::<u64>() as f64, (0..4).map(|p| format!("{} 1 in {:.0}, {:.2} each", ["red", "green", "blue", "purple"][p], all / g.poured[p] as f64, g.by[p] / g.poured[p].max(1) as f64)).collect::<Vec<_>>().join("; "));
            let night = g.pots[3..].iter().sum::<u64>() as f64 / all;
            println!("  midnight 1 in {:.1}: at its price that's {:.4}, and with it {:.4} of {}", 1.0 / night, night * PLAYS[2].price as f64 * 0.0099, (g.all.mean() + night * PLAYS[2].price as f64 * 0.0099) / PLAYS[half].price as f64 * 100.0, PLAYS[half].price);
        }
        for boiling in [false, true] {
            for way in 0..3 {
                let (mut s, rr) = (Sum::default(), r.clone());
                let m = n / 100;
                lab::many(t, move |k| {
                    let (mut d, mut s) = (Quick(k * 104_729 + 5 + way as u64), Sum::default());
                    (0..m).for_each(|_| s.add(midnight(&rr, way, boiling, 0, &mut d, &mut Silent)));
                    s
                }, |a| s.and(&a));
                s.says(&format!("way {way} {:?}{}", r.ways[way], if boiling { " boiling" } else { "" }));
                println!("    under {}", s.low());
            }
        }
    }

    /// The numbers it's to have (`N` rounds of each on each of `T` threads), one after another: the number each way through midnight begins with, and the cauldrons.
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 20_000), rules());
        for boiling in [false, true] {
            for way in 0..3 {
                let was = r.clone();
                let x = lab::solve(&format!("way {way}, begins{}", if boiling { " boiling" } else { "" }), PLAYS[2 + usize::from(boiling)].price as f64 * 0.0099, 1_000.0, 400_000.0, move |x| {
                    let mut r = was.clone();
                    r.ways[way].1[usize::from(boiling)] = x as u32;
                    lab::worth(n, move |d| midnight(&r, way, boiling, 0, d, &mut Silent))
                });
                r.ways[way].1[usize::from(boiling)] = x.round() as u32;
            }
        }
        for how in [PLAY, PINCH] {
            let was = r.clone();
            let x = lab::solve(["cauldrons", "cauldrons with a pinch more"][how], PLAYS[how].price as f64 * 0.0099, 500.0, 5_000.0, move |x| {
                let mut r = was.clone();
                r.pots[how] = x as u32;
                whole(&r, how, n * 40)
            });
            r.pots[how] = x.round() as u32;
        }
        println!("ways {:?}\npots {:?}", r.ways, r.pots);
    }

    /// What a spin of that kind comes to, midnight and all, by the average of the three.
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

    /// Every way through what's side by side from the left counts, the hat goes for any of them, and a reel without one ends it.
    #[test]
    fn what_pays() {
        // (Nothing wins but what's put there: the first three reels have nothing in common.)
        let quiet: Grid = std::array::from_fn(|i| [[MOON, BONES], [FROG, BAT], [PUMPKIN, TOADSTOOL], [MOON, BONES], [FROG, BAT]][i / ROWS][i % 2]);
        assert_eq!(wins(&RULES, &quiet).1, 0);
        let mut g = quiet;
        for i in [0, 1, 3, 6, 7, 8] {
            g[i] = CAT;
        }
        let (w, n) = wins(&RULES, &g);
        assert_eq!((n, w[0]), (1, Win { kind: CAT, at: 0b111_001_011, reels: 3, ways: 6, pays: 6 * PAYS[0][0] }));
        // (A hat on the fourth, and one more cat on the last: five reels.)
        (g[10], g[14]) = (HAT, CAT);
        let (w, n) = wins(&RULES, &g);
        assert_eq!((n, w[0].reels, w[0].ways, w[0].pays), (1, 5, 6, 6 * PAYS[0][2]));
        assert_eq!(w[0].at.count_ones(), 8);
        // (Two reels, and then none.)
        let mut g = quiet;
        for i in [0, 3, 9, 12] {
            g[i] = CAT;
        }
        assert_eq!(wins(&RULES, &g).1, 0);
        // (Hats on the second and the third: all there is on the first wins.)
        let mut g = quiet;
        (g[4], g[7]) = (HAT, HAT);
        let (w, n) = wins(&RULES, &g);
        assert_eq!((n, w[0].kind, w[1].kind), (2, MOON, BONES));
    }

    /// Whatever's poured in, and over whatever: it always wins, it leaves the cauldrons where they were (but for the red one, which has them fall), and no reel gets a second.
    #[test]
    fn every_potion_comes_to_something() {
        let mut most = [0u32; 4];
        for n in 0..40_000u64 {
            let (mut d, potion) = (Quick(n), (n % 4) as usize);
            let mut g = [HAT; CELLS];
            let pots = if n % 3 == 0 { 30_000 } else { 2_000 };
            (0..REELS).for_each(|reel| fills(&RULES, &mut g, reel, ROWS, pots, &mut d));
            let before = g;
            let at = pours(&RULES, potion, &mut g, pots, &mut d);
            assert!(wins(&RULES, &g).1 > 0, "{potion} over {before:?}: {g:?}");
            assert!(places(&g, HAT) & REEL == 0 && (0..REELS).all(|x| (places(&g, POT) >> (x * ROWS) & REEL).count_ones() <= 1));
            if potion == RED {
                assert!(places(&g, POT).count_ones() >= places(&before, POT).count_ones());
            } else {
                assert_eq!(places(&g, POT), places(&before, POT));
                let changed = (0..CELLS).filter(|i| g[*i] != before[*i]).fold(0, |m, i| m | 1 << i);
                assert_eq!(changed & !at, 0, "{potion}: something changed where it's said nothing did");
            }
            most[potion] = most[potion].max(wins(&RULES, &g).0.iter().map(|w| w.ways).max().unwrap());
        }
        assert!(most.iter().all(|m| *m >= 12), "{most:?}");
    }

    /// The jars are kept and come back as they were; and what never was any isn't taken for some.
    #[test]
    fn the_jars_are_kept() {
        let mut d = Quick(3);
        for _ in 0..2_000 {
            let j: Jars = std::array::from_fn(|_| d.below(64));
            assert_eq!(unpack(pack(&j)), Some(j));
        }
        assert_eq!((pack(&[0; JARS]), unpack(0)), (0, Some([0; JARS])));
        assert!(unpack(1 << 24).is_none() && unpack(u64::MAX).is_none());
        assert!(RULES.jar.iter().all(|n| (4..=63).contains(n)));
    }

    /// What's told of a round is all there was: what the wins come to, by her number, is what it paid; the jars have what burst and lose what's poured; no jar's left full, and nothing's left that wins.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut seen, mut kept) = ([0; 4], 0);
        for n in 0..12_000u64 {
            let mut d = Quick(n);
            let mut tape = Vec::new();
            let was = unpack(kept).unwrap();
            let a = super::play(&RULES, kept, n % 2 == 1, &mut d, &mut tape);
            let told = |tape: &[Beat], mut jars: Jars, mut number: u32, size: u32, twice: u32, seen: &mut [i32; 4]| {
                let (mut won, mut last, mut hold) = (0u64, [HAT; CELLS], false);
                for b in tape {
                    match b {
                        Beat::Fresh { grid } => {
                            last = *grid;
                            hold = false;
                        }
                        Beat::Fall { grid } => last = *grid,
                        Beat::Burst { wins: w, times, number: now, jars: then } => {
                            let (all, k) = wins(&RULES, &last);
                            assert_eq!(&all[..k], &w[..]);
                            assert_eq!(*times, number);
                            number = *now;
                            won += w.iter().map(|w| w.pays as u64 * *times as u64).sum::<u64>();
                            let gone = w.iter().fold(0, |m, w| m | w.at);
                            for i in (0..CELLS).filter(|i| gone & 1 << i != 0 && (SMALL..HAT).contains(&last[*i])) {
                                jars[(last[i] - SMALL) as usize] += twice;
                            }
                            assert_eq!(&jars, then);
                            seen[0] += 1;
                        }
                        Beat::Pour { potion, number: now, jars: then, grid, .. } => {
                            assert_eq!(wins(&RULES, &last).1, 0, "she waits till nothing wins");
                            let p = *potion as usize;
                            hold |= jars[p] < size;
                            jars[p] = jars[p].saturating_sub(size);
                            assert_eq!((&jars, *now), (then, (number * if p == RED { 4 } else { 2 }).min(NUMBER_MOST)));
                            (number, last) = (*now, *grid);
                            seen[1] += 1;
                        }
                        Beat::Over { .. } => assert!(wins(&RULES, &last).1 == 0 && jars.iter().all(|j| *j < size)),
                        Beat::Pots { pays, .. } => won += pays,
                        _ => {}
                    }
                }
                (won, jars, hold)
            };
            let (won, jars, held) = told(&tape, was, 1, RULES.jar[(n % 2) as usize], 1 + (n % 2) as u32, &mut seen);
            assert_eq!((won.min(RULES.most), jars, held), (a.paid, a.jars, false), "{n}");
            kept = pack(&a.jars);
            if n % 9 == 0 {
                let mut tape = Vec::new();
                let boiling = n % 2 == 0;
                let paid = midnight(&RULES, (n % 3) as usize, boiling, 700, &mut d, &mut tape);
                let Beat::Strikes { number, .. } = tape[0] else { panic!("{:?}", tape[0]) };
                let (won, _, held) = told(&tape, [0; JARS], number, RULES.jar[NIGHT], 1, &mut seen);
                assert_eq!((won + 700).min(RULES.most), paid);
                seen[2] += i32::from(held);
                seen[3] += i32::from(tape.iter().any(|b| matches!(b, Beat::More { .. })));
            }
        }
        assert!(seen[0] > 5_000 && seen[1] > 1_000 && seen[2] > 500 && seen[3] > 20, "{seen:?}");
    }

    const PROVED: Proved = Proved("3624362cc342148e", &[0.99017, 0.99079, 0.99032, 0.98985]);

    #[test]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {NUMBER_MOST} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }
}
