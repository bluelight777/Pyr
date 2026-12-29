//! Candy Quake (0.18): the ground remembers.
//!
//! Seven by seven. Five or more of a kind that touch burst, what's over them falls, and more comes in, as long as that wins again. Where something's burst the tile under it cracks; where
//! something bursts on a cracked one it's worth ×2 from then on, then ×3, ×5, ×10, up to ×100. What bursts pays times all there is under it, put together. And a tile that gets
//! to ×5 quakes: the four beside it crack too, so the hot ground spreads by itself.
//!
//! In the ordinary game the ground's whole again with each spin. Every sweet that bursts drops into the jar beside it, and stays there: once it's full it tips over, and the next spin begins on hot
//! ground. Three gumball machines are the way down into the mine, where the ground stays as it is from the first spin to the last. How one goes down is up to them, and every way is worth
//! the same.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const SIDE: usize = 7;
pub const CELLS: usize = SIDE * SIDE;

/// What lies where: column by column, each from its top.
pub type Grid = [u8; CELLS];
/// Some of its places.
pub type Places = u64;
/// How often something's burst on each tile (as far as that counts): 0 it's whole, 1 it's cracked, 2 it's ×2, 3 ×3... ([`times`]).
pub type Ground = [u8; CELLS];

pub const RUBY: u8 = 0;
pub const HEART: u8 = 1;
pub const STAR: u8 = 2;
pub const BEAR: u8 = 3;
pub const SWIRL: u8 = 4;
pub const BEAN: u8 = 5;
pub const SLICE: u8 = 6;
/// How many of them pay where they touch.
pub const KINDS: usize = 7;
/// The gumball machine: three are the way down.
pub const MACHINE: u8 = 7;

/// What a tile's worth, by how hot it is.
pub const LADDER: [u32; 9] = [0, 0, 2, 3, 5, 10, 25, 50, 100];
/// As hot as a tile gets.
pub const HOTTEST: u8 = 8;
/// Where it quakes, and cracks those beside it: ×5.
pub const QUAKES: u8 = 4;

/// What 5, 6, 7... 14, and 15 or more of each pay where they touch, in hundredths of the bet.
pub const PAYS: [[u32; 11]; KINDS] = [
    [140, 210, 280, 380, 560, 1_000, 1_700, 3_000, 5_500, 10_500, 20_000],
    [100, 140, 200, 270, 400, 640, 1_100, 2_100, 4_000, 7_000, 14_000],
    [70, 100, 140, 200, 280, 450, 800, 1_400, 2_700, 5_000, 10_000],
    [55, 80, 105, 150, 210, 340, 560, 1_000, 1_800, 3_500, 7_000],
    [40, 55, 75, 105, 155, 240, 400, 700, 1_250, 2_400, 5_000],
    [35, 45, 65, 85, 120, 180, 300, 520, 950, 1_800, 3_600],
    [30, 35, 50, 65, 95, 150, 240, 420, 750, 1_400, 2_800],
];

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    pub pays: [[u32; 11]; KINDS],
    /// How often each kind falls (and a machine, last): in the ordinary game, and down in the mine.
    pub falls: [[u32; KINDS + 1]; 2],
    /// How much more often a machine falls for a sweet tooth, in thousandths.
    pub tooth: u32,
    /// Out of a hundred, how often what falls is the same as what's beside it, or under it.
    pub same: [u32; 2],
    /// One spin in so many, of those that win nothing as they fall, the miner strikes the ground: in the ordinary game, and down there.
    pub strike: [u32; 2],
    /// The sweets that fill the jar, and as it tips over: how many tiles are hot, and how hot.
    pub jar: (u32, u32, u8),
    /// Every way down: how many spins; and as it begins, how many tiles are hot (in thousandths: so many for sure, and one more so often), and how hot.
    pub ways: [(u32, u32, u8); 3],
    /// And how many more of them there are for four machines, five, and six or more, and where the way down was bought hot ([`HOT`]), for each way (in thousandths): worth the same, whichever it is.
    pub more: [[u32; 4]; 3],
    /// Spins more for three machines down there.
    pub again: u32,
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

pub const RULES: Rules = Rules {
    pays: PAYS,
    falls: [[9_600, 11_200, 12_800, 14_200, 15_600, 17_000, 18_600, 751], [9_600, 11_200, 12_800, 14_200, 15_600, 17_000, 18_600, 600]],
    tooth: 1_206,
    same: [7, 2],
    strike: [38, 9],
    jar: (150, 8, 2),
    ways: [(12, 2_370, 1), (8, 11_425, 2), (5, 11_654, 3)],
    more: [[3_000, 7_000, 10_500, 25_824], [1_500, 3_000, 4_500, 12_303], [1_000, 2_000, 3_000, 7_795]],
    again: 5,
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 4] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Sweet tooth", mark: "", says: "Gumball machines fall more often: the mine opens nearly twice as often.", price: 125, spins: true },
    super::Play { name: "Down the mine", mark: "", says: "The bonus, right away.", price: 6_000, spins: false },
    super::Play { name: "Down the mine, hot", mark: "HOT", says: "The bonus, with much of its ground hot already.", price: 15_000, spins: false },
];

/// Some that touched and burst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Win {
    pub kind: u8,
    pub at: Places,
    /// What they'd pay on whole ground, in hundredths of the bet; and times what (what the ground under them came to: 1, if there was nothing).
    pub pays: u32,
    pub times: u32,
}

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// The jar's tipped over: that's the ground now.
    Tips { ground: Ground },
    /// A whole new grid comes down.
    Fresh { grid: Grid },
    /// The miner's struck the ground: these are `into` now.
    Strike { at: Places, into: u8 },
    /// All that touched and burst; the ground after it, and the tiles that quaked, one after another.
    Burst { wins: Vec<Win>, ground: Ground, quakes: Vec<u8> },
    /// What's left has fallen, and more has come in.
    Fall { grid: Grid },
    /// The spin's over, and what it's won.
    Over { paid: u64 },
    /// So many sweets are in the jar now.
    Jar { now: u32 },
    /// Machines enough, here.
    Machines { at: Places },
    /// The mine's open: how one goes down is to be said. (How many tiles are hot as it begins, for each way.)
    Mine { hot: [u32; 3] },
    /// They're on their way down, like this.
    Down { way: u8, spins: u32, ground: Ground },
    /// One of the spins down there begins: which, of how many.
    Spin { n: u32, of: u32 },
    /// More spins, for machines.
    More { spins: u32 },
    /// It pays the most there is.
    Most,
}

/// What a tile's worth, by how hot it is (0: nothing yet).
pub fn times(hot: u8) -> u32 {
    LADDER[hot.min(HOTTEST) as usize]
}

const ALL: Places = (1 << CELLS) - 1;
/// The top of every column, and its bottom.
const TOP: Places = {
    let (mut m, mut c) = (0, 0);
    while c < SIDE {
        m |= 1 << (c * SIDE);
        c += 1;
    }
    m
};
const BOTTOM: Places = TOP << (SIDE - 1);

/// Those beside them (and none of the corners).
pub fn beside(m: Places) -> Places {
    ((m & !BOTTOM) << 1 | (m & !TOP) >> 1 | m << SIDE | m >> SIDE) & ALL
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

/// What falls, and how often.
struct Falls {
    weights: [u32; KINDS + 1],
    all: u32,
    same: u32,
}

impl Falls {
    fn of(r: &Rules, half: usize, tooth: bool) -> Falls {
        let mut weights = r.falls[half];
        if tooth {
            weights[..KINDS].iter_mut().for_each(|f| *f *= 1000);
            weights[KINDS] *= r.tooth;
        }
        Falls { weights, all: weights.iter().sum(), same: r.same[half] }
    }

    /// A column's empty places, from the lowest up, filled.
    fn fills(&self, grid: &mut Grid, col: usize, empty: usize, d: &mut impl Draw) {
        for row in (0..empty).rev() {
            let i = col * SIDE + row;
            grid[i] = if d.below(100) < self.same {
                let under = (row + 1 < SIDE).then(|| grid[i + 1]);
                let left = (col > 0).then(|| grid[i - SIDE]);
                let like = match (under, left) {
                    (Some(u), Some(l)) => if d.below(2) == 0 { u } else { l },
                    (u, l) => u.or(l).unwrap_or(MACHINE),
                };
                if like == MACHINE { pick(&self.weights, self.all, d) as u8 } else { like }
            } else {
                pick(&self.weights, self.all, d) as u8
            };
        }
    }
}

/// Where each kind lies.
fn places(grid: &Grid) -> [Places; KINDS + 1] {
    let mut all = [0; KINDS + 1];
    for (i, s) in grid.iter().enumerate() {
        all[*s as usize] |= 1 << i;
    }
    all
}

/// Every five or more of a kind that touch.
fn wins(grid: &Grid) -> ([(u8, Places); CELLS / 5], usize) {
    let (mut out, mut n) = ([(0, 0); CELLS / 5], 0);
    for (k, at) in places(grid)[..KINDS].iter().enumerate() {
        let mut left = *at;
        while left.count_ones() >= 5 {
            let mut one = left & left.wrapping_neg();
            loop {
                let more = (one | beside(one)) & left;
                if more == one {
                    break;
                }
                one = more;
            }
            left &= !one;
            if one.count_ones() >= 5 {
                out[n] = (k as u8, one);
                n += 1;
            }
        }
    }
    (out, n)
}

/// Something's burst on all of these: each is hotter by one, and those that get to where they quake crack what's beside them, which may quake in its turn. Which did, in order.
fn heats(ground: &mut Ground, at: Places, quakes: &mut Vec<u8>) {
    let hotter = |ground: &mut Ground, i: usize, quakes: &mut Vec<u8>| {
        if ground[i] < HOTTEST {
            ground[i] += 1;
            if ground[i] == QUAKES {
                quakes.push(i as u8);
            }
        }
    };
    let mut seen = quakes.len();
    let mut m = at;
    while m != 0 {
        hotter(ground, m.trailing_zeros() as usize, quakes);
        m &= m - 1;
    }
    while seen < quakes.len() {
        let mut m = beside(1 << quakes[seen]);
        seen += 1;
        while m != 0 {
            hotter(ground, m.trailing_zeros() as usize, quakes);
            m &= m - 1;
        }
    }
}

/// So many tiles of the ground (in thousandths), wherever, made this hot.
fn hot(ground: &mut Ground, thousandths: u32, how: u8, d: &mut impl Draw) {
    let rest = thousandths % 1_000;
    let n = thousandths / 1_000 + u32::from(rest > 0 && d.below(1_000) < rest);
    let mut free: [u8; CELLS] = std::array::from_fn(|i| i as u8);
    let mut left = CELLS as u32;
    for _ in 0..n.min(CELLS as u32) {
        let i = d.below(left) as usize;
        let at = free[i] as usize;
        free[i] = free[left as usize - 1];
        left -= 1;
        ground[at] = ground[at].max(how);
    }
}

/// Which of the game's two halves.
const PLAY: usize = 0;
const MINE: usize = 1;

/// How a spin came out.
struct Spun {
    won: u64,
    /// Sweets that burst.
    burst: u32,
    machines: Places,
}

/// One spin, till nothing more wins. `last`: the last one down there always wins: the miner strikes, if it doesn't by itself.
fn spin(r: &Rules, f: &Falls, half: usize, ground: &mut Ground, last: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Spun {
    let mut grid = [MACHINE; CELLS];
    for c in 0..SIDE {
        f.fills(&mut grid, c, SIDE, d);
    }
    tape.add(|| Beat::Fresh { grid });
    let (mut now, mut n) = wins(&grid);
    if n == 0 && (last || d.below(r.strike[half]) == 0) {
        // (Five to nine that touch, from somewhere on out, all of one kind now.)
        let into = pick(&[3, 5, 8, 12, 16, 18, 18], 80, d) as u8;
        let many = 5 + pick(&[46, 26, 14, 9, 5], 100, d) as u32;
        let free = ALL & !places(&grid)[MACHINE as usize];
        let nth = |m: Places, mut k: u32| {
            let mut m = m;
            while k > 0 {
                m &= m - 1;
                k -= 1;
            }
            m & m.wrapping_neg()
        };
        let mut at = nth(free, d.below(free.count_ones()));
        while at.count_ones() < many {
            let edge = beside(at) & free & !at;
            if edge == 0 {
                break;
            }
            at |= nth(edge, d.below(edge.count_ones()));
        }
        for (i, s) in grid.iter_mut().enumerate() {
            if at & 1 << i != 0 {
                *s = into;
            }
        }
        tape.add(|| Beat::Strike { at, into });
        (now, n) = wins(&grid);
    }
    let (mut won, mut burst) = (0u64, 0u32);
    let mut quakes = Vec::new();
    while n > 0 {
        let mut gone = 0;
        let mut told = Vec::new();
        for (kind, at) in &now[..n] {
            let pays = r.pays[*kind as usize][(at.count_ones() as usize).min(15) - 5];
            let mut under = 0;
            let mut m = *at;
            while m != 0 {
                under += times(ground[m.trailing_zeros() as usize]);
                m &= m - 1;
            }
            let win = Win { kind: *kind, at: *at, pays, times: under.max(1) };
            won += win.pays as u64 * win.times as u64;
            gone |= at;
            told.push(win);
        }
        burst += gone.count_ones();
        quakes.clear();
        heats(ground, gone, &mut quakes);
        tape.add(|| Beat::Burst { wins: told, ground: *ground, quakes: quakes.clone() });
        for c in 0..SIDE {
            let mut low = SIDE;
            for row in (0..SIDE).rev() {
                let i = c * SIDE + row;
                if gone & 1 << i == 0 {
                    low -= 1;
                    grid[c * SIDE + low] = grid[i];
                }
            }
            f.fills(&mut grid, c, low, d);
        }
        tape.add(|| Beat::Fall { grid });
        (now, n) = wins(&grid);
    }
    Spun { won, burst, machines: places(&grid)[MACHINE as usize] }
}

/// A spin of the ordinary game, with so many sweets in the jar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct After {
    /// Hundredths of the bet so far.
    pub paid: u64,
    /// So many machines (fewer than three: the mine's shut).
    pub machines: u32,
    /// Sweets in the jar.
    pub jar: u32,
}

pub fn play(r: &Rules, jar: u32, tooth: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> After {
    let (full, tiles, how) = r.jar;
    let (mut ground, mut jar) = ([0; CELLS], jar);
    if jar >= full {
        jar = (jar - full).min(full - 1);
        hot(&mut ground, tiles * 1_000, how, d);
        tape.add(|| Beat::Tips { ground });
    }
    let s = spin(r, &Falls::of(r, PLAY, tooth), PLAY, &mut ground, false, d, tape);
    let mut paid = s.won;
    tape.add(|| Beat::Over { paid });
    jar += s.burst;
    tape.add(|| Beat::Jar { now: jar });
    let mut machines = s.machines.count_ones();
    if paid >= r.most {
        (paid, machines) = (r.most, 0);
        tape.add(|| Beat::Most);
    }
    if machines >= 3 {
        tape.add(|| Beat::Machines { at: s.machines });
        tape.add(|| Beat::Mine { hot: tiles_hot(r, machines) });
    }
    After { paid, machines, jar }
}

/// How many tiles are hot as one goes down, for each way, with so many machines.
pub fn tiles_hot(r: &Rules, machines: u32) -> [u32; 3] {
    [0, 1, 2].map(|w| begins_hot(r, w, machines) / 1_000)
}

fn begins_hot(r: &Rules, way: usize, machines: u32) -> u32 {
    r.ways[way].1 + match machines {
        0..=3 => 0,
        HOT => r.more[way][3],
        n => r.more[way][(n as usize - 4).min(2)],
    }
}

/// Down in the mine, this `way` of the three, for so many `machines`; `paid` is what the round's won before it.
pub fn down(r: &Rules, way: usize, machines: u32, paid: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
    let (mut of, _, how) = r.ways[way];
    let (mut ground, mut paid) = ([0; CELLS], paid);
    hot(&mut ground, begins_hot(r, way, machines), how, d);
    tape.add(|| Beat::Down { way: way as u8, spins: of, ground });
    let f = Falls::of(r, MINE, false);
    let mut n = 0;
    while n < of {
        n += 1;
        tape.add(|| Beat::Spin { n, of });
        let s = spin(r, &f, MINE, &mut ground, n == of, d, tape);
        paid += s.won;
        tape.add(|| Beat::Over { paid: s.won });
        if s.machines.count_ones() >= 3 {
            of += r.again;
            tape.add(|| Beat::Machines { at: s.machines });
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

/// Machines as the way down's been bought, by how it was.
const BOUGHT: [u32; 2] = [3, HOT];
/// As many as there never are: it was bought with its ground hot.
const HOT: u32 = 99;

/// A part of a round: the spin (or none, where the way down's been bought); then the mine, by the way that was said.
pub(super) fn part(b: &super::Bet, next: Option<(super::Stand, u8)>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> super::Stand {
    let r = &RULES;
    match next {
        None if b.play >= 2 => {
            let with = BOUGHT[(b.play as usize - 2).min(1)];
            tape.add(|| Beat::Mine { hot: tiles_hot(r, with) });
            super::Stand { paid: 0, asks: 3, with, kept: b.kept, ..Default::default() }
        }
        None => {
            let a = play(r, b.kept as u32, b.play == 1, d, tape);
            super::Stand { paid: a.paid, asks: if a.machines >= 3 { 3 } else { 0 }, with: a.machines, kept: a.jar as u64, ..Default::default() }
        }
        Some((s, way)) => super::Stand { paid: down(r, way as usize, s.with, s.paid, d, tape), asks: 0, with: 0, kept: s.kept, ..Default::default() },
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
                "falls" => r.falls[at[0]] = v.try_into().unwrap(),
                "machine" => r.falls[at[0]][KINDS] = v[0],
                "tooth" => r.tooth = v[0],
                "same" => r.same = v.try_into().unwrap(),
                "strike" => r.strike = v.try_into().unwrap(),
                "scale" => r.pays.iter_mut().flatten().for_each(|p| *p = (*p * v[0] + 500) / 1_000),
                "jar" => r.jar = (v[0], v[1], v[2] as u8),
                "ways" => r.ways[at[0]] = (v[0], v[1], v[2] as u8),
                "more" => r.more[at[0]] = v.try_into().unwrap(),
                "again" => r.again = v[0],
                "only" => {}
                _ => panic!("{name}"),
            }
        }
        r
    }

    fn round(r: &Rules, play: usize, way: usize, jar: u64, d: &mut Quick) -> Over {
        if play >= 2 {
            return Over { paid: down(r, way, BOUGHT[play - 2], 0, d, &mut Silent), kept: jar, bonus: true };
        }
        let a = super::play(r, jar as u32, play == 1, d, &mut Silent);
        let bonus = a.machines >= 3;
        Over { paid: if bonus { down(r, way, a.machines, a.paid, d, &mut Silent) } else { a.paid }, kept: a.jar as u64, bonus }
    }

    /// What each part of it is worth (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 2_000_000), lab::env("T", 8));
        #[derive(Default)]
        struct Got {
            all: Sum,
            struck: Sum,
            tipped: Sum,
            chain: [u64; 12],
            machines: [u64; 8],
            hottest: [u64; 9],
            sweets: u64,
        }
        let mut g = Got::default();
        lab::many(
            t,
            move |k| {
                let (r, mut d, mut g, mut jar) = (rules(), Quick(k * 7_919 + 17), Got::default(), 0);
                for _ in 0..n {
                    let mut tape = Vec::new();
                    let a = super::play(&r, jar, false, &mut d, &mut tape);
                    jar = a.jar;
                    g.all.add(a.paid);
                    g.machines[a.machines.min(7) as usize] += 1;
                    g.chain[tape.iter().filter(|b| matches!(b, Beat::Burst { .. })).count().min(11)] += 1;
                    if tape.iter().any(|b| matches!(b, Beat::Strike { .. })) {
                        g.struck.add(a.paid);
                    }
                    if tape.iter().any(|b| matches!(b, Beat::Tips { .. })) {
                        g.tipped.add(a.paid);
                    }
                    let mut most = 0;
                    for b in &tape {
                        if let Beat::Burst { wins, ground, .. } = b {
                            g.sweets += wins.iter().map(|w| w.at.count_ones() as u64).sum::<u64>();
                            most = most.max(*ground.iter().max().unwrap());
                        }
                    }
                    g.hottest[most as usize] += 1;
                }
                g
            },
            |a| {
                g.all.and(&a.all);
                g.struck.and(&a.struck);
                g.tipped.and(&a.tipped);
                g.sweets += a.sweets;
                for (x, y) in g.chain.iter_mut().zip(a.chain).chain(g.machines.iter_mut().zip(a.machines)).chain(g.hottest.iter_mut().zip(a.hottest)) {
                    *x += y;
                }
            },
        );
        let all = g.all.n as f64;
        let part = |v: &[u64]| v.iter().map(|c| format!("{:.3}%", *c as f64 / all * 100.0)).collect::<Vec<_>>().join(" ");
        g.all.says("the ordinary game");
        println!("  struck 1 in {:.0}, worth {:.2} each ({:.4}); the jar 1 in {:.1}, {:.2} each ({:.4}); {:.2} sweets a spin", all / g.struck.n.max(1) as f64, g.struck.mean(), g.struck.paid / all, all / g.tipped.n.max(1) as f64, g.tipped.mean(), g.tipped.paid / all, g.sweets as f64 / all);
        println!("  bursts {}\n  hottest {}\n  machines {}", part(&g.chain), part(&g.hottest), part(&g.machines));
        let often: Vec<f64> = (3..8).map(|m| g.machines[m] as f64 / all).collect();
        println!("  the mine 1 in {:.1}", 1.0 / often.iter().sum::<f64>());
        let mut total = 0.0;
        for way in 0..3 {
            let mut worth = g.all.mean();
            for (i, machines) in [3u32, 4, 5, 6, HOT].into_iter().enumerate() {
                let mut s = Sum::default();
                let m = n / if i == 0 { 40 } else { 200 };
                lab::many(t, move |k| {
                    let (r, mut d, mut s) = (rules(), Quick(k * 104_729 + 5 + way as u64 + i as u64 * 77), Sum::default());
                    (0..m).for_each(|_| s.add(down(&r, way, machines, 0, &mut d, &mut Silent)));
                    s
                }, |a| s.and(&a));
                worth += often.get(i).filter(|_| machines != HOT).copied().unwrap_or(0.0) * s.mean();
                if i == 0 {
                    s.says(&format!("way {way} {:?}", rules().ways[way]));
                    println!("    under {}", s.low());
                } else {
                    println!("    {machines} machines: {:.2} ±{:.2}", s.mean(), s.err());
                }
            }
            println!("    all of it: {worth:.4}");
            total += worth / 3.0;
        }
        println!("altogether {total:.4}");
    }

    /// The numbers it's to have (`N` rounds of each on each of `T` threads), one after another: the hot ground each way down begins with, the machines, a sweet tooth's, and the ground where it was bought hot.
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 20_000), rules());
        for way in 0..3 {
            let was = r.clone();
            let x = lab::solve(&format!("way {way}, hot tiles"), PLAYS[2].price as f64 * 0.0099, 500.0, 20_000.0, move |x| {
                let mut r = was.clone();
                r.ways[way].1 = x as u32;
                lab::worth(n, move |d| down(&r, way, 3, 0, d, &mut Silent))
            });
            r.ways[way].1 = x.round() as u32;
        }
        for sweet in [false, true] {
            let (was, play) = (r.clone(), usize::from(sweet));
            let (name, lo, hi) = if sweet { ("tooth", 1_000.0, 2_500.0) } else { ("machines", 500.0, 1_200.0) };
            let x = lab::solve(name, PLAYS[play].price as f64 * 0.0099, lo, hi, move |x| {
                let mut r = was.clone();
                if sweet { r.tooth = x as u32 } else { r.falls[0][KINDS] = x as u32 }
                whole(&r, play, n * 40)
            });
            if sweet { r.tooth = x.round() as u32 } else { r.falls[0][KINDS] = x.round() as u32 }
        }
        for way in 0..3 {
            let was = r.clone();
            let x = lab::solve(&format!("way {way}, bought hot"), PLAYS[3].price as f64 * 0.0099, 1_000.0, 49_000.0, move |x| {
                let mut r = was.clone();
                r.more[way][3] = x as u32;
                lab::worth(n, move |d| down(&r, way, HOT, 0, d, &mut Silent))
            });
            r.more[way][3] = x.round() as u32;
        }
        println!("ways {:?}\nmachines {} tooth {}\nmore {:?}", r.ways, r.falls[0][KINDS], r.tooth, r.more);
    }

    /// The same once they're nearly right ([`lab::near`]), so that each way down is worth what the others are: as it's bought (`SET=only=1`), bought hot (2), and
    /// how often the mine opens (4), each spun a few times in a row, with the mine worth what it's sold for.
    #[test]
    #[ignore]
    fn turns() {
        let (n, mut r) = (lab::env("N", 100_000), rules());
        let what = lab::set().iter().find(|s| s.0 == "only").map_or(7, |s| s.2[0]);
        let price = |play: usize| PLAYS[play].price as f64 * 0.0099;
        for way in (0..3).filter(|_| what & 1 != 0) {
            let (was, x) = (r.clone(), r.ways[way].1 as f64);
            let x = lab::near(&format!("way {way}, hot tiles"), price(2), x, x * 0.10, n, move |x, d| {
                let mut r = was.clone();
                r.ways[way].1 = x as u32;
                down(&r, way, BOUGHT[0], 0, d, &mut Silent)
            });
            r.ways[way].1 = x.round() as u32;
        }
        for way in (0..3).filter(|_| what & 2 != 0) {
            let (was, x) = (r.clone(), r.more[way][3] as f64);
            let x = lab::near(&format!("way {way}, bought hot"), price(3), x, x * 0.10, n, move |x, d| {
                let mut r = was.clone();
                r.more[way][3] = x as u32;
                down(&r, way, HOT, 0, d, &mut Silent)
            });
            r.more[way][3] = x.round() as u32;
        }
        for play in (0..2).filter(|_| what & 4 != 0) {
            let (was, x) = (r.clone(), if play == 1 { r.tooth } else { r.falls[0][KINDS] } as f64);
            let x = lab::near(PLAYS[play].name, price(play), x, x * 0.06, n * 20, move |x, d| {
                let mut r = was.clone();
                if play == 1 { r.tooth = x as u32 } else { r.falls[0][KINDS] = x as u32 }
                let (mut jar, mut all) = (d.below(RULES.jar.0), 0);
                for _ in 0..8 {
                    let a = super::play(&r, jar, play == 1, d, &mut Silent);
                    all += a.paid + if a.machines >= 3 { (PLAYS[2].price as u64 * 99 + 50) / 100 } else { 0 };
                    jar = a.jar;
                }
                all / 8
            });
            if play == 1 { r.tooth = x.round() as u32 } else { r.falls[0][KINDS] = x.round() as u32 }
        }
        println!("ways {:?}\nmachines {} tooth {}\nmore {:?}", r.ways, r.falls[0][KINDS], r.tooth, r.more);
    }

    /// What a spin of that kind comes to, the mine and all, by the average of the three.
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
        lab::proof(&PLAYS, 3, move |play, way, jar, d| round(&r, play, way, jar, d));
    }

    /// What touches, by the corners and edges of the grid: a column's bottom and the next one's top don't.
    #[test]
    fn what_touches() {
        assert_eq!(beside(1), 1 << 1 | 1 << 7);
        assert_eq!(beside(1 << 6), 1 << 5 | 1 << 13);
        assert_eq!(beside(1 << 48), 1 << 47 | 1 << 41);
        assert_eq!(beside(1 << 24), 1 << 23 | 1 << 25 | 1 << 17 | 1 << 31);
        // (None of one kind touch but where they're put.)
        let mut g: Grid = std::array::from_fn(|i| [SLICE, BEAN][(i / SIDE + i % SIDE) % 2]);
        assert_eq!(wins(&g).1, 0);
        for i in [5, 6, 7, 8, 9] {
            g[i] = RUBY;
        }
        assert_eq!(wins(&g).1, 0, "two at the bottom of one column and three at the top of the next");
        for i in [12, 13] {
            g[i] = RUBY;
        }
        let (w, n) = wins(&g);
        assert_eq!((n, w[0].1.count_ones()), (0, 0), "still only fours");
        for i in [10, 11] {
            g[i] = RUBY;
        }
        assert_eq!((wins(&g).1, wins(&g).0[0]), (1, (RUBY, 0b1111111 << 7 | 0b11 << 5)));
    }

    /// The ground gets hotter where something bursts, up to where it gets no hotter; and one that quakes cracks what's beside it, which may quake too.
    #[test]
    fn the_ground_quakes() {
        let mut g = [0; CELLS];
        let mut q = Vec::new();
        for (i, want) in [1u8, 2, 3].into_iter().enumerate() {
            heats(&mut g, 1 << 24, &mut q);
            assert!(g[24] == want && q.is_empty(), "{i}");
        }
        g[25] = 3;
        heats(&mut g, 1 << 24, &mut q);
        // (It got to ×5, and the one under it, which was at ×3, by that; and that one cracked those beside it, and it a little more.)
        assert_eq!(q, [24, 25]);
        assert_eq!((g[24], g[25], g[23], g[17], g[31], g[26], g[18], g[32]), (5, 4, 1, 1, 1, 1, 1, 1));
        assert_eq!([0, 1, 2, 3, 4, 8].map(times), [0, 0, 2, 3, 5, 100]);
        g[0] = HOTTEST;
        heats(&mut g, 1, &mut Vec::new());
        assert_eq!(g[0], HOTTEST);
    }

    /// What's told of a round is all there was: what the wins come to is what it paid, the ground's as it was left, and nothing's left that touches.
    #[test]
    fn whats_told_is_what_was_paid() {
        let mut seen = [0; 4];
        for n in 0..4_000u64 {
            let mut d = Quick(n);
            let mut tape = Vec::new();
            let jar = (n % 160) as u32;
            let a = super::play(&RULES, jar, n % 2 == 1, &mut d, &mut tape);
            assert_eq!(matches!(tape[0], Beat::Tips { .. }), jar >= RULES.jar.0);
            let before = if jar >= RULES.jar.0 { jar - RULES.jar.0 } else { jar };
            let burst: u32 = tape.iter().map(|b| if let Beat::Burst { wins, .. } = b { wins.iter().map(|w| w.at.count_ones()).sum() } else { 0 }).sum();
            assert_eq!(a.jar, before + burst);
            let mut paid = a.paid;
            if n % 7 == 0 {
                paid = down(&RULES, (n % 3) as usize, [3, 4, 5, 6, 7, HOT][(n / 7 % 6) as usize], a.paid, &mut d, &mut tape);
            }
            let won: u64 = tape.iter().map(|b| if let Beat::Burst { wins, .. } = b { wins.iter().map(|w| w.pays as u64 * w.times as u64).sum() } else { 0 }).sum();
            assert_eq!(won.min(RULES.most), paid, "{n}");
            let mut last: Option<Grid> = None;
            for b in &tape {
                match b {
                    Beat::Fresh { grid } | Beat::Fall { grid } => last = Some(*grid),
                    Beat::Over { .. } => assert_eq!(wins(&last.unwrap()).1, usize::from(false)),
                    Beat::Strike { at, .. } => {
                        seen[0] += 1;
                        assert!((5..=9).contains(&at.count_ones()));
                    }
                    Beat::Burst { quakes, .. } => seen[1] += usize::from(!quakes.is_empty()),
                    Beat::More { .. } => seen[2] += 1,
                    Beat::Down { .. } => seen[3] += 1,
                    _ => {}
                }
            }
        }
        assert!(seen[0] > 20 && seen[1] > 100 && seen[2] > 5 && seen[3] > 500, "{seen:?}");
    }

    /// How close it really is, played by the hundred million ([`lab::Proved`]). (Out of 320 million rounds of each way for the two that are spun, and 8 million for each of the others.)
    const PROVED: Proved = Proved("d6169c80a1f2f6bc", &[0.98886, 0.98912, 0.99037, 0.98902]);

    #[test]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {LADDER:?} {QUAKES} {HOTTEST} {BOUGHT:?} {prices:?}"), &PROVED, |play, way, jar, d| round(&RULES, play, way, jar, d));
    }
}
