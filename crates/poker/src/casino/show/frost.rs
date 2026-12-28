//! Frostbeard (0.18): what freezes stays.
//!
//! Five reels of four and ten lines, from the left. The ice crystal goes for anything, and where one lands it freezes: it stays on its reel for three spins more, whatever goes by, and then it's gone. Every win
//! it's part of makes it bigger, up to three times, and a line through it pays as many times over as it's big (two of them on it are added up). What's frozen is kept from one spin to the next and from one day to the
//! next (each bet has its own, and each way to spin).
//!
//! With one frozen on every reel there's a bridge of ice from one side to the other, and Frostbeard walks over it into the great winter. Nothing thaws there. How long it is, and how big they are as they freeze,
//! is theirs to say, and every winter is worth the same. A bridge there holds: it's longer then, and all of them grow.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const COLS: usize = 5;
pub const ROWS: usize = 4;
pub const CELLS: usize = COLS * ROWS;

/// What lies where: column by column, each from its top.
pub type Grid = [u8; CELLS];
/// Some of its places.
pub type Places = u32;

pub const SHIP: u8 = 0;
pub const AXE: u8 = 1;
pub const RAVEN: u8 = 2;
pub const WOLF: u8 = 3;
pub const HELMET: u8 = 4;
pub const SHIELD: u8 = 5;
pub const HORN: u8 = 6;
pub const MITTENS: u8 = 7;
pub const MEAD: u8 = 8;
/// How many of them pay on a line.
pub const KINDS: usize = 9;
/// It goes for any of those, and it freezes.
pub const CRYSTAL: u8 = 9;
const ALL: usize = 10;

/// What three, four and five of each pay on a line, in hundredths of the bet.
pub const PAYS: [[u32; 3]; KINDS] = [[75, 350, 2_000], [45, 180, 700], [32, 110, 420], [25, 80, 280], [20, 60, 200], [10, 32, 100], [9, 26, 80], [8, 22, 65], [7, 19, 55]];

/// The lines: which row each goes through on each reel.
#[rustfmt::skip]
pub const LINES: [[u8; COLS]; 10] = [
    [1, 1, 1, 1, 1], [2, 2, 2, 2, 2], [0, 0, 0, 0, 0], [3, 3, 3, 3, 3], [0, 1, 2, 1, 0], [3, 2, 1, 2, 3], [1, 2, 3, 2, 1], [2, 1, 0, 1, 2], [0, 0, 1, 2, 3], [3, 3, 2, 1, 0],
];

/// For how many spins more one's frozen, once it's landed.
pub const HOLDS: u8 = 3;
/// How big they get: up here, and in the great winter.
pub const BIGGEST: [u8; 2] = [3, 5];

/// What's frozen on a reel: in which row, how big (a line through it pays so many times over; 0: nothing is), and for how many spins yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ice {
    pub row: u8,
    pub size: u8,
    pub left: u8,
}
pub type Frozen = [Ice; COLS];

/// All of it as one number, for keeping (0: there's none).
pub fn pack(f: &Frozen) -> u64 {
    f.iter().rev().fold(0, |n, i| n << 6 | if i.size > 0 { (i.row as u64) << 4 | (i.left as u64) << 2 | i.size as u64 } else { 0 })
}

/// And back; none, if it never was any.
pub fn unpack(n: u64) -> Option<Frozen> {
    if n >> (6 * COLS) != 0 {
        return None;
    }
    let f: Frozen = std::array::from_fn(|c| {
        let b = (n >> (6 * c) & 63) as u8;
        Ice { row: b >> 4, left: b >> 2 & 3, size: b & 3 }
    });
    f.iter().all(|i| if i.size == 0 { *i == Ice::default() } else { i.left > 0 }).then_some(f)
}

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    pub pays: [[u32; 3]; KINDS],
    /// How often each falls: up here, in a cold snap, in each of the winters, and in each with two frozen already.
    pub falls: [[u32; ALL]; 8],
    /// How many spins each winter has, and how big they are there as they freeze.
    pub spins: [u32; 3],
    pub sizes: [u8; 3],
    /// Spins more, once there's a bridge in it.
    pub again: u32,
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

const LIES: [u32; 9] = [4_000, 5_200, 6_400, 7_600, 8_800, 11_000, 11_800, 12_400, 12_800];
const fn falls(crystal: u32) -> [u32; ALL] {
    let l = LIES;
    [l[0], l[1], l[2], l[3], l[4], l[5], l[6], l[7], l[8], crystal]
}

pub const RULES: Rules = Rules {
    pays: PAYS,
    falls: [falls(3_134), falls(3_545), falls(1_968), falls(2_789), falls(4_598), falls(2_175), falls(3_336), falls(6_160)],
    spins: [12, 9, 6],
    sizes: [1, 2, 3],
    again: 3,
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 4] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Cold snap", mark: "", says: "Crystals freeze more often: he's over the bridge nearly twice as often.", price: 125, spins: true },
    super::Play { name: "The great winter", mark: "", says: "The bonus, right away.", price: 4_000, spins: false },
    super::Play { name: "The great winter, two frozen", mark: "x2", says: "The bonus, with two crystals frozen as it begins.", price: 10_000, spins: false },
];

/// A line that pays: which, what of, on so many reels, how many times over, and what that comes to (hundredths of the bet).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Win {
    pub line: u8,
    pub kind: u8,
    pub reels: u32,
    pub times: u32,
    pub pays: u32,
}

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// The reels stop, and that's what's there; and what was frozen already.
    Stops { grid: Grid, ice: Frozen },
    /// Crystals landed on these reels (a bit for each), and freeze: that's all that's frozen now.
    Freezes { reels: u8, ice: Frozen },
    /// The lines that pay.
    Wins { wins: Vec<Win> },
    /// Those that were part of it grow.
    Grows { reels: u8, ice: Frozen },
    /// The spin's over, and what it's won; and how things stand with what's frozen: those that are gone from these reels, and what there still is.
    Over { won: u64, melts: u8, ice: Frozen },
    /// One on every reel: a bridge.
    Bridge,
    /// He's over it: which winter is to be said. (So many are frozen as it begins.)
    Night { frozen: u32 },
    /// It begins: so many spins, and what's frozen.
    In { way: u8, spins: u32, ice: Frozen },
    /// One of its spins begins: which, of how many.
    Spin { n: u32, of: u32 },
    /// The bridge holds: so many spins more, and all of them that much bigger.
    More { spins: u32, ice: Frozen },
    /// It pays the most there is.
    Most,
}

fn pick(weights: &[u32], all: u32, d: &mut impl Draw) -> usize {
    let mut n = d.below(all);
    for (i, w) in weights.iter().enumerate() {
        if n < *w {
            return i;
        }
        n -= w;
    }
    weights.len() - 1
}

/// What a line comes to: of what, on how many reels, how many times over. (A crystal goes for anything; crystals alone are ships, and pay as such where that's more than what comes after them does.)
fn line(pays: &[[u32; 3]; KINDS], grid: &Grid, ice: &Frozen, l: &[u8; COLS]) -> Option<(u8, usize, u32)> {
    let (mut kind, mut reels, mut times, mut crystals) = (None, 0, 0u32, (0, 0u32));
    for (c, row) in l.iter().enumerate() {
        let s = grid[c * ROWS + *row as usize];
        if s == CRYSTAL {
            times += ice[c].size as u32;
            if kind.is_none() {
                crystals = (c + 1, times);
            }
        } else if *kind.get_or_insert(s) != s {
            break;
        }
        reels = c + 1;
    }
    let worth = |(k, n, t): (u8, usize, u32)| if n >= 3 { pays[k as usize][n - 3] * t.max(1) } else { 0 };
    let (whole, alone) = ((kind.unwrap_or(SHIP), reels, times), (SHIP, crystals.0, crystals.1));
    let best = if worth(alone) > worth(whole) { alone } else { whole };
    (worth(best) > 0).then_some((best.0, best.1, best.2.max(1)))
}

/// All the lines that pay.
pub fn wins(pays: &[[u32; 3]; KINDS], grid: &Grid, ice: &Frozen) -> Vec<Win> {
    LINES.iter().enumerate().filter_map(|(i, l)| line(pays, grid, ice, l).map(|(kind, reels, times)| Win { line: i as u8, kind, reels: reels as u32, times, pays: pays[kind as usize][reels - 3] * times })).collect()
}

/// The reels of what's frozen that's part of any of those (a bit for each).
pub fn touched(wins: &[Win], ice: &Frozen) -> u8 {
    (0..COLS).filter(|c| ice[*c].size > 0 && wins.iter().any(|w| w.reels as usize > *c && LINES[w.line as usize][*c] == ice[*c].row)).fold(0, |a, c| a | 1 << c)
}

/// One spin. `night`: nothing thaws, and they're that big as they freeze. What it's won, and whether there's a bridge.
fn spin(r: &Rules, half: usize, ice: &mut Frozen, night: Option<u8>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> (u64, bool) {
    let weights = &r.falls[half];
    let (all, none) = (weights.iter().sum::<u32>(), weights[..KINDS].iter().sum::<u32>());
    let (was, mut new) = (*ice, 0u8);
    let mut grid = [MEAD; CELLS];
    for c in 0..COLS {
        // (One crystal a reel.)
        let mut has = ice[c].size > 0;
        for row in 0..ROWS {
            let i = c * ROWS + row;
            if was[c].size > 0 && was[c].row as usize == row {
                grid[i] = CRYSTAL;
                continue;
            }
            let s = pick(&weights[..if has { KINDS } else { ALL }], if has { none } else { all }, d) as u8;
            grid[i] = s;
            if s == CRYSTAL {
                has = true;
                ice[c] = Ice { row: row as u8, size: night.unwrap_or(1), left: HOLDS };
                new |= 1 << c;
            }
        }
    }
    tape.add(|| Beat::Stops { grid, ice: was });
    if new != 0 {
        let f = *ice;
        tape.add(|| Beat::Freezes { reels: new, ice: f });
    }
    let w = wins(&r.pays, &grid, ice);
    let won = w.iter().map(|w| w.pays as u64).sum();
    let part = touched(&w, ice);
    if !w.is_empty() {
        tape.add(|| Beat::Wins { wins: w });
    }
    let most = BIGGEST[usize::from(night.is_some())];
    let mut grown = 0u8;
    for (c, i) in ice.iter_mut().enumerate().filter(|(c, i)| part & 1 << c != 0 && i.size < most) {
        i.size += 1;
        grown |= 1 << c;
    }
    if grown != 0 {
        let f = *ice;
        tape.add(|| Beat::Grows { reels: grown, ice: f });
    }
    let bridge = ice.iter().all(|i| i.size > 0);
    let mut melts = 0u8;
    if night.is_none() {
        for (c, i) in ice.iter_mut().enumerate().filter(|(c, i)| i.size > 0 && new & 1 << c == 0) {
            i.left -= 1;
            if i.left == 0 && !bridge {
                *i = Ice::default();
                melts |= 1 << c;
            }
        }
    }
    let f = *ice;
    tape.add(|| Beat::Over { won, melts, ice: f });
    (won, bridge)
}

/// How a spin of the ordinary game has left things.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct After {
    /// Hundredths of the bet so far.
    pub paid: u64,
    /// There's a bridge.
    pub bridge: bool,
    /// What's frozen, as it's kept.
    pub kept: u64,
}

pub fn play(r: &Rules, kept: u64, snap: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> After {
    let mut ice = unpack(kept).unwrap_or_default();
    let (mut paid, mut bridge) = spin(r, usize::from(snap), &mut ice, None, d, tape);
    if paid >= r.most {
        (paid, bridge) = (r.most, false);
        tape.add(|| Beat::Most);
    }
    // (He's walked over it: none of it's left. And a round that pays the most there is leaves nothing either.)
    if bridge || ice.iter().all(|i| i.size > 0) {
        ice = Default::default();
    }
    if bridge {
        tape.add(|| Beat::Bridge);
        tape.add(|| Beat::Night { frozen: 0 });
    }
    After { paid, bridge, kept: pack(&ice) }
}

/// How many are frozen already as the winter begins, by how it came about.
pub fn begins(with: u32) -> u32 {
    if with == TWO { 2 } else { 0 }
}

/// Through the winter, this one (`way`) of the three; `paid` is what the round's won before it.
pub fn inside(r: &Rules, way: usize, with: u32, paid: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
    let (mut of, mut paid, mut n, mut held, size) = (r.spins[way], paid, 0, false, r.sizes[way]);
    let mut ice = Frozen::default();
    for _ in 0..begins(with) {
        let free: Vec<usize> = (0..COLS).filter(|c| ice[*c].size == 0).collect();
        ice[free[d.below(free.len() as u32) as usize]] = Ice { row: d.below(ROWS as u32) as u8, size, left: HOLDS };
    }
    tape.add(|| Beat::In { way: way as u8, spins: of, ice });
    let half = if with == TWO { 5 } else { 2 } + way;
    while n < of {
        n += 1;
        tape.add(|| Beat::Spin { n, of });
        let (won, bridge) = spin(r, half, &mut ice, Some(size), d, tape);
        paid += won;
        if paid >= r.most {
            paid = r.most;
            tape.add(|| Beat::Most);
            break;
        }
        // (Once: from then on it's there.)
        if bridge && !held {
            held = true;
            of += r.again;
            ice.iter_mut().for_each(|i| i.size = (i.size + 1).min(BIGGEST[1]));
            let f = ice;
            tape.add(|| Beat::Bridge);
            tape.add(|| Beat::More { spins: r.again, ice: f });
        }
    }
    paid
}

/// How the winter's been paid for.
const BOUGHT: [u32; 2] = [1, TWO];
/// With two of them frozen.
const TWO: u32 = 99;

/// A part of a round: the spin (or none, where the winter's been paid for); then the one that was said.
pub(super) fn part(b: &super::Bet, next: Option<(super::Stand, u8)>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> super::Stand {
    let r = &RULES;
    match next {
        None if b.play >= 2 => {
            let with = BOUGHT[(b.play as usize - 2).min(1)];
            tape.add(|| Beat::Night { frozen: begins(with) });
            super::Stand { paid: 0, asks: 3, with, kept: b.kept, ..Default::default() }
        }
        None => {
            let a = play(r, b.kept, b.play == 1, d, tape);
            super::Stand { paid: a.paid, asks: if a.bridge { 3 } else { 0 }, with: 1, kept: a.kept, ..Default::default() }
        }
        Some((s, way)) => super::Stand { paid: inside(r, way as usize, s.with, s.paid, d, tape), asks: 0, with: 0, kept: s.kept, ..Default::default() },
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
                "crystal" => r.falls[at[0]][CRYSTAL as usize] = v[0],
                "night" => (2..5).for_each(|n| r.falls[n][CRYSTAL as usize] = v[n - 2]),
                "two" => (5..8).for_each(|n| r.falls[n][CRYSTAL as usize] = v[n - 5]),
                "pay" => r.pays[at[0]] = v.try_into().unwrap(),
                "scale" => r.pays.iter_mut().flatten().for_each(|p| *p = (*p * v[0] + 500) / 1_000),
                "spins" => r.spins = v.try_into().unwrap(),
                "sizes" => r.sizes = [v[0] as u8, v[1] as u8, v[2] as u8],
                "again" => r.again = v[0],
                _ => panic!("{name}"),
            }
        }
        r
    }

    fn round(r: &Rules, play: usize, way: usize, kept: u64, d: &mut Quick) -> Over {
        if play >= 2 {
            return Over { paid: inside(r, way, BOUGHT[play - 2], 0, d, &mut Silent), kept, bonus: true };
        }
        let a = super::play(r, kept, play == 1, d, &mut Silent);
        Over { paid: if a.bridge { inside(r, way, 1, a.paid, d, &mut Silent) } else { a.paid }, kept: a.kept, bonus: a.bridge }
    }

    /// What each part of it is worth (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 2_000_000), lab::env("T", 8));
        for snap in [false, true] {
            #[derive(Default)]
            struct Got {
                all: Sum,
                frozen: [u64; 6],
                bridges: u64,
            }
            let mut g = Got::default();
            lab::many(
                t,
                move |k| {
                    let (r, mut d, mut g, mut kept) = (rules(), Quick(k * 7_919 + 17), Got::default(), 0);
                    for _ in 0..n {
                        g.frozen[unpack(kept).unwrap().iter().filter(|i| i.size > 0).count()] += 1;
                        let a = super::play(&r, kept, snap, &mut d, &mut Silent);
                        kept = a.kept;
                        g.all.add(a.paid);
                        g.bridges += u64::from(a.bridge);
                    }
                    g
                },
                |a| {
                    g.all.and(&a.all);
                    g.bridges += a.bridges;
                    for (x, y) in g.frozen.iter_mut().zip(a.frozen) {
                        *x += y;
                    }
                },
            );
            let all = g.all.n as f64;
            g.all.says(if snap { "cold snap" } else { "the ordinary game" });
            println!("  frozen as it begins {}; the bridge 1 in {:.1}", g.frozen.map(|s| format!("{:.1}%", s as f64 / all * 100.0)).join(" "), all / g.bridges.max(1) as f64);
            for way in 0..3 {
                let mut worth = g.all.mean();
                for (i, with) in BOUGHT.into_iter().enumerate() {
                    let mut s = Sum::default();
                    let m = n / if i == 0 { 20 } else { 100 };
                    lab::many(t, move |k| {
                        let (r, mut d, mut s) = (rules(), Quick(k * 104_729 + 5 + way as u64 + i as u64 * 77), Sum::default());
                        (0..m).for_each(|_| s.add(inside(&r, way, with, 0, &mut d, &mut Silent)));
                        s
                    }, |a| s.and(&a));
                    if i == 0 {
                        worth += g.bridges as f64 / all * s.mean();
                        s.says(&format!("way {way}"));
                        println!("    under {}", s.low());
                    } else {
                        println!("    two frozen: {:.2} ±{:.2}", s.mean(), s.err());
                    }
                }
                println!("    all of it: {worth:.4}{}", if snap { format!(" for 1.25: {:.4}", worth / 1.25) } else { String::new() });
            }
        }
    }

    /// The numbers it's to have (`N` rounds of each on each of `T` threads), one after another: the crystals in each of the winters, how often he's over the bridge, and the crystals where two are frozen already.
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 20_000), rules());
        let crystals = |r: &Rules, half: usize, way: usize, with: u32, price: u64| {
            let was = r.clone();
            lab::solve(&format!("night {way}, {}, crystals", if with == TWO { "two frozen" } else { "none" }), price as f64 * 0.0099, 60.0, 12_000.0, move |x| {
                let mut r = was.clone();
                r.falls[half][CRYSTAL as usize] = x as u32;
                lab::worth(n, move |d| inside(&r, way, with, 0, d, &mut Silent))
            }).round() as u32
        };
        for way in 0..3 {
            r.falls[2 + way][CRYSTAL as usize] = crystals(&r, 2 + way, way, 1, PLAYS[2].price);
        }
        for snap in [false, true] {
            let (was, half) = (r.clone(), usize::from(snap));
            let x = lab::solve(&format!("crystals, snap {snap}"), PLAYS[half].price as f64 * 0.0099, 500.0, 9_000.0, move |x| {
                let mut r = was.clone();
                r.falls[half][CRYSTAL as usize] = x as u32;
                whole(&r, half, n * 40)
            });
            r.falls[half][CRYSTAL as usize] = x.round() as u32;
        }
        for way in 0..3 {
            r.falls[5 + way][CRYSTAL as usize] = crystals(&r, 5 + way, way, TWO, PLAYS[3].price);
        }
        println!("crystals {:?}", r.falls.map(|f| f[CRYSTAL as usize]));
    }

    /// What a spin of that kind comes to, the night and all, by the average of the three.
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

    /// What's frozen is kept and comes back as it was, whatever it is; and what never was any isn't taken for some.
    #[test]
    fn whats_frozen_is_kept() {
        let mut d = Quick(3);
        for _ in 0..2_000 {
            let f: Frozen = std::array::from_fn(|_| if d.below(2) == 0 { Ice::default() } else { Ice { row: d.below(4) as u8, size: 1 + d.below(3) as u8, left: 1 + d.below(3) as u8 } });
            assert_eq!(unpack(pack(&f)), Some(f));
        }
        assert_eq!((pack(&Frozen::default()), unpack(0)), (0, Some(Frozen::default())));
        assert!(unpack(1 << 30).is_none() && unpack(u64::MAX).is_none() && unpack(0b01_00_01).is_none() && unpack(0b01_01_00).is_none());
    }

    /// A line pays for so many of a kind from the left, a crystal goes for anything, and what's frozen on it multiplies it: two of them are added up. Crystals alone are ships.
    #[test]
    fn along_a_line() {
        let bare: Grid = std::array::from_fn(|i| if i / ROWS % 2 == 0 { [MEAD, HORN, MEAD, HORN][i % ROWS] } else { [SHIELD, MITTENS, SHIELD, MITTENS][i % ROWS] });
        let none = Frozen::default();
        assert!(wins(&PAYS, &bare, &none).is_empty());
        // The second row, and three axes on it.
        let mut g = bare;
        (0..3).for_each(|c| g[c * ROWS + 1] = AXE);
        assert_eq!(wins(&PAYS, &g, &none), [Win { line: 0, kind: AXE, reels: 3, times: 1, pays: PAYS[AXE as usize][0] }]);
        // Two of them crystals: one small, one that's big already.
        let mut ice = none;
        (ice[1], ice[3]) = (Ice { row: 1, size: 1, left: 1 }, Ice { row: 1, size: 3, left: 2 });
        (g[ROWS + 1], g[3 * ROWS + 1]) = (CRYSTAL, CRYSTAL);
        let w = wins(&PAYS, &g, &ice);
        assert_eq!(w[0], Win { line: 0, kind: AXE, reels: 4, times: 4, pays: 4 * PAYS[AXE as usize][1] });
        assert_eq!(touched(&w[..1], &ice), 0b01010);
        // A bridge of them, one row: ships from end to end; and with something cheap at its end, four ships are more than five of that.
        let ice: Frozen = [Ice { row: 1, size: 2, left: 1 }; COLS];
        let mut g = bare;
        (0..COLS).for_each(|c| g[c * ROWS + 1] = CRYSTAL);
        assert_eq!(wins(&PAYS, &g, &ice)[0], Win { line: 0, kind: SHIP, reels: 5, times: 10, pays: 10 * PAYS[SHIP as usize][2] });
        let mut four = ice;
        four[4] = Ice::default();
        g[4 * ROWS + 1] = MEAD;
        assert_eq!(wins(&PAYS, &g, &four)[0], Win { line: 0, kind: SHIP, reels: 4, times: 8, pays: 8 * PAYS[SHIP as usize][1] });
        assert!(LINES.iter().enumerate().all(|(i, l)| l.iter().all(|r| (*r as usize) < ROWS) && !LINES[..i].contains(l)));
    }

    /// What's told of a round is all there was: what's frozen stays where it is for three spins more and thaws, what was part of a line that paid grows, five of them are a bridge, and the lines are what was paid.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut kept, mut seen) = (0u64, [0; 6]);
        for n in 0..9_000u64 {
            let mut d = Quick(n);
            let mut tape = Vec::new();
            let was = unpack(kept).unwrap();
            let a = super::play(&RULES, kept, n % 2 == 1, &mut d, &mut tape);
            let mut paid = a.paid;
            let first = tape.len();
            if n % 6 == 0 {
                paid = inside(&RULES, (n / 6 % 3) as usize, BOUGHT[(n / 6 % 2) as usize], a.paid, &mut d, &mut tape);
            }
            let (mut won, mut sum, mut grid, mut ice, mut fresh, mut grows) = (0u64, 0u64, Grid::default(), was, 0u8, 0u8);
            for (i, b) in tape.iter().enumerate() {
                let night = i >= first;
                match b {
                    Beat::Stops { grid: g, ice: f } => {
                        assert_eq!(*f, ice, "{n}: what's frozen is there");
                        assert!((0..COLS).all(|c| g[c * ROWS..c * ROWS + ROWS].iter().filter(|s| **s == CRYSTAL).count() < 2 && (f[c].size == 0 || g[c * ROWS + f[c].row as usize] == CRYSTAL)));
                        (grid, fresh) = (*g, 0);
                    }
                    Beat::Freezes { reels, ice: f } => {
                        for c in 0..COLS {
                            if reels & 1 << c != 0 {
                                assert!(ice[c].size == 0 && grid[c * ROWS + f[c].row as usize] == CRYSTAL && f[c].left == HOLDS);
                            } else {
                                assert_eq!(ice[c], f[c]);
                            }
                        }
                        (ice, fresh) = (*f, *reels);
                        seen[0] += 1;
                    }
                    Beat::Wins { wins: w } => {
                        assert_eq!(*w, wins(&PAYS, &grid, &ice));
                        won += w.iter().map(|w| w.pays as u64).sum::<u64>();
                        grows = (0..COLS).filter(|c| touched(w, &ice) & 1 << c != 0 && ice[*c].size < BIGGEST[usize::from(night)]).fold(0, |a, c| a | 1 << c);
                    }
                    Beat::Grows { reels, ice: f } => {
                        assert_eq!(*reels, std::mem::take(&mut grows), "{n}");
                        assert!(won > 0 && (0..COLS).all(|c| f[c] == Ice { size: ice[c].size + u8::from(reels & 1 << c != 0), ..ice[c] } && f[c].size <= BIGGEST[usize::from(night)]));
                        ice = *f;
                        seen[1] += 1;
                    }
                    Beat::Over { won: w, melts, ice: f } => {
                        assert_eq!((*w, grows), (won, 0), "{n}");
                        assert!(!night || *melts == 0);
                        assert!((0..COLS).all(|c| (melts & 1 << c != 0) == (ice[c].size > 0 && f[c].size == 0)));
                        // (In the night it all stays; up here one that's just landed has three spins to go, and any other one less than it had.)
                        assert!((0..COLS).all(|c| f[c].size == 0 || f[c].left == if night || fresh & 1 << c != 0 { ice[c].left } else { ice[c].left - 1 }), "{n}");
                        sum += won;
                        (won, ice) = (0, *f);
                        seen[2] += melts.count_ones() as usize;
                    }
                    Beat::Bridge => {
                        assert!(ice.iter().all(|i| i.size > 0));
                        seen[3 + usize::from(night)] += 1;
                    }
                    Beat::In { ice: f, spins, way } => {
                        assert_eq!((*spins, f.iter().filter(|i| i.size > 0).count() as u32), (RULES.spins[*way as usize], begins(BOUGHT[(n / 6 % 2) as usize])));
                        ice = *f;
                    }
                    Beat::More { ice: f, .. } => ice = *f,
                    Beat::Most => seen[5] += 1,
                    _ => {}
                }
                if i + 1 == first && !a.bridge {
                    assert_eq!(pack(&ice), a.kept, "{n}: what's left is what's kept");
                }
            }
            assert_eq!(sum.min(RULES.most), paid, "{n}");
            assert!(!a.bridge || a.kept == 0);
            kept = a.kept;
        }
        assert!(seen[0] > 2_000 && seen[1] > 500 && seen[2] > 500 && seen[3] > 5 && seen[4] > 5, "{seen:?}");
    }

    const PROVED: Proved = Proved("", &[0.99, 0.99, 0.99, 0.99]);

    #[test]
    #[ignore = "its numbers are still being turned"]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {HOLDS:?} {BIGGEST:?} {BOUGHT:?} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }
}
