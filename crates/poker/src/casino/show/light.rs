//! Last Light (0.18; the slot Blue sent, Dec 26: "please add this slot and remake it with your skill on par with the Zeus slot"): the dark helps.
//!
//! Five by five niches in a dark hall, and a candle in each. Five or more of a kind that touch pay, what's over them falls, and more comes in, as long as that pays again. A spin that pays nothing isn't
//! lost: the Lamplighter lights a candle for it, and one that's burning already burns higher. What pays over lit candles pays more times over: once more for a small one, twice for a tall one, three
//! times for one that blazes. And it burns them out. What's lit stays lit from one spin to the next and from one day to the next (each bet has its own, and each way to spin).
//!
//! With all twenty-five lit the long night begins; and the brighter the hall, the likelier it is that wildfire lights all the rest at once. In the long night every niche has a number, by how high its
//! candle burned. What touches pays times the highest number under it, and then every number under it doubles, and none of them ever goes back. How long the night is, and how hot it begins, is theirs to
//! say, and every night is worth the same.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const SIDE: usize = 5;
pub const CELLS: usize = SIDE * SIDE;

/// What lies where: column by column, each from its top.
pub type Grid = [u8; CELLS];
/// Some of its places.
pub type Places = u32;
/// How each niche's candle burns: 0 it doesn't, 1 small, 2 tall, 3 it blazes.
pub type Lights = [u8; CELLS];
/// What each niche is worth in the long night: 1, doubled so many times.
pub type Heat = [u8; CELLS];

pub const SWORD: u8 = 0;
pub const CROWN: u8 = 1;
pub const RAVEN: u8 = 2;
pub const KEY: u8 = 3;
pub const LANTERN: u8 = 4;
pub const CHALICE: u8 = 5;
pub const STONE: u8 = 6;
pub const KINDS: usize = 7;

/// As high as a candle burns.
pub const BLAZES: u8 = 3;
/// As often as a number in the night doubles: ×128.
pub const HOTTEST: u8 = 7;

/// What 5, 6, 7... 12, and 13 or more of each pay where they touch, in hundredths of the bet.
pub const PAYS: [[u32; 9]; KINDS] = [
    [350, 500, 700, 1_000, 1_500, 2_250, 3_500, 7_000, 15_000],
    [175, 275, 350, 500, 700, 900, 1_400, 2_250, 4_500],
    [90, 140, 175, 275, 350, 450, 700, 1_100, 1_750],
    [45, 70, 90, 140, 175, 275, 350, 500, 900],
    [35, 45, 70, 90, 140, 175, 275, 350, 500],
    [20, 35, 45, 70, 90, 140, 175, 275, 350],
    [15, 25, 35, 50, 70, 90, 140, 175, 275],
];

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    pub pays: [[u32; 9]; KINDS],
    /// How often each kind falls.
    pub falls: [u32; KINDS],
    /// Out of ten thousand, how often what falls is the same as what's beside it, or under it: in the hall, there under storm glass, and in each of the three nights, by how one got there (`LIT` and so on: the candles
    /// burn higher under glass and in what's bought hot, and each of the three is to be worth the same as the others).
    pub same: [u32; 14],
    /// Out of a hundred, how often an empty spin lights one candle, two, or three to five of them in a row: the little flame got out.
    pub lit: [u32; 3],
    /// How likely wildfire is on an empty spin with the whole hall lit but for the last, out of a million, without the glass and with it: with less of it lit it's as much less as the cube of that.
    pub wildfire: [u32; 2],
    /// How many spins each night has, and how often every number has doubled as it begins.
    pub ways: [(u32, u8); 3],
    /// How many numbers double for an empty spin in the night.
    pub flares: u32,
    /// Spins more, the first time one gets as high as they go.
    pub again: u32,
    /// What dawn makes of what it falls on, by kind; and how often that's five niches, six, seven...
    pub dawn: ([u32; KINDS], [u32; 4]),
    /// How often a niche's candle is small, tall or blazing where the night was bought, and where it was bought hot.
    pub bought: [[u32; 3]; 2],
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

pub const RULES: Rules = Rules {
    pays: PAYS,
    falls: [4, 6, 11, 15, 18, 22, 24],
    same: [0, 0, 206, 172, 272, 182, 156, 277, 460, 496, 695, 202, 167, 257],
    lit: [86, 12, 2],
    wildfire: [20_002, 30_278],
    ways: [(10, 0), (7, 1), (4, 2)],
    flares: 2,
    again: 3,
    dawn: ([1, 2, 4, 8, 15, 30, 40], [70, 20, 8, 2]),
    bought: [[45, 35, 20], [5, 25, 70]],
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 4] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Storm glass", mark: "", says: "Glass round every candle: a win burns them down one step, not out.", price: 150, spins: true },
    super::Play { name: "The long night", mark: "", says: "The bonus, right away.", price: 5_000, spins: false },
    super::Play { name: "The long night, ablaze", mark: "HOT", says: "The bonus, with most of its candles blazing as it begins.", price: 10_000, spins: false },
];

/// Some that touched and paid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Win {
    pub kind: u8,
    pub at: Places,
    /// What they'd pay in the dark, in hundredths of the bet; and times what (what the candles under them came to; in the night, the highest number).
    pub pays: u32,
    pub times: u32,
}

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// This spin's under storm glass.
    Glass,
    /// A whole new grid comes down.
    Fresh { grid: Grid },
    /// All that touched and paid; and the candles after it: those under it are out.
    Burst { wins: Vec<Win>, lights: Lights },
    /// The same in the night; and the numbers after it: those under it have doubled.
    Burn { wins: Vec<Win>, heat: Heat },
    /// What's left has fallen, and more has come in.
    Fall { grid: Grid },
    /// The spin's over, and what it's won.
    Over { paid: u64 },
    /// It won nothing: these are lit, one after another, and one that was burning (if any) burns higher. `out`: the little flame got out, and ran.
    Lit { cells: Vec<u8>, higher: Option<u8>, out: bool, lights: Lights },
    /// Wildfire: from there on out, all that was dark is lit.
    Wildfire { from: u8, lights: Lights },
    /// All of them are lit.
    AllLit,
    /// The long night: how it's to be is to be said. (How the candles burn as it begins.)
    Night { lights: Lights },
    /// It's been paid for: the same is to be said. (How its candles burn is only known as it begins.)
    Bought { hot: bool },
    /// It begins, like this.
    In { way: u8, spins: u32, heat: Heat },
    /// One of its spins begins: which, of how many.
    Spin { n: u32, of: u32 },
    /// The last of them has come to nothing, and day breaks: what lies here, round the highest number, is all the same now.
    Dawn { at: Places, into: u8 },
    /// An empty spin there: these double all the same.
    Flares { cells: Vec<u8>, heat: Heat },
    /// One's as high as they go: so many spins more.
    More { at: u8, spins: u32 },
    /// It pays the most there is.
    Most,
}

/// What a niche is worth in the night.
pub fn times(heat: u8) -> u32 {
    1 << heat.min(HOTTEST)
}

/// The candles as one number, for keeping (0: it's all dark).
pub fn pack(l: &Lights) -> u64 {
    l.iter().rev().fold(0, |n, x| n << 2 | (*x).min(BLAZES) as u64)
}

/// And back; none, if it never was any (nor with all of them lit: that's the night).
pub fn unpack(n: u64) -> Option<Lights> {
    if n >> (2 * CELLS) != 0 {
        return None;
    }
    let l: Lights = std::array::from_fn(|i| (n >> (2 * i) & 3) as u8);
    (lit(&l) < CELLS as u32).then_some(l)
}

/// How many are lit.
pub fn lit(l: &Lights) -> u32 {
    l.iter().filter(|x| **x > 0).count() as u32
}

/// How a candle burns after a win was over it: it's out; or, under glass, one lower.
pub fn burns_down(light: u8, glass: bool) -> u8 {
    if glass { light.saturating_sub(1) } else { 0 }
}

/// How likely wildfire is with so many lit, out of a million.
pub fn wildfire(r: &Rules, glass: bool, lit: u32) -> u32 {
    let all = CELLS as u64;
    (r.wildfire[usize::from(glass)] as u64 * (lit as u64).pow(3) / all.pow(3)) as u32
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

/// Those that are any of these.
pub fn each(m: Places) -> impl Iterator<Item = usize> {
    let mut m = m;
    std::iter::from_fn(move || {
        (m != 0).then(|| {
            let i = m.trailing_zeros() as usize;
            m &= m - 1;
            i
        })
    })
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

/// One of these, whichever.
fn any(of: Places, d: &mut impl Draw) -> usize {
    let n = d.below(of.count_ones()) as usize;
    each(of).nth(n).unwrap_or(0)
}

/// What falls, and how often.
struct Falls<'a> {
    weights: &'a [u32; KINDS],
    all: u32,
    same: u32,
}

impl Falls<'_> {
    fn of(r: &Rules, half: usize) -> Falls<'_> {
        Falls { weights: &r.falls, all: r.falls.iter().sum(), same: r.same[half] }
    }

    /// A column's empty places, from the lowest up, filled.
    fn fills(&self, grid: &mut Grid, col: usize, empty: usize, d: &mut impl Draw) {
        for row in (0..empty).rev() {
            let i = col * SIDE + row;
            let like = (self.same > 0 && d.below(10_000) < self.same).then(|| {
                let under = (row + 1 < SIDE).then(|| grid[i + 1]);
                let left = (col > 0).then(|| grid[i - SIDE]);
                match (under, left) {
                    (Some(u), Some(l)) => Some(if d.below(2) == 0 { u } else { l }),
                    (u, l) => u.or(l),
                }
            });
            grid[i] = like.flatten().unwrap_or_else(|| pick(self.weights, self.all, d) as u8);
        }
    }
}

/// Every five or more of a kind that touch.
pub fn wins(grid: &Grid) -> ([(u8, Places); SIDE], usize) {
    let (mut out, mut n) = ([(0, 0); SIDE], 0);
    let mut places = [0 as Places; KINDS];
    for (i, s) in grid.iter().enumerate() {
        places[*s as usize] |= 1 << i;
    }
    for (k, at) in places.into_iter().enumerate() {
        let mut left = at;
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

/// What the grid lies on: the hall's candles (with glass round them), or the night's numbers.
enum Under<'a> {
    Hall { lights: &'a mut Lights, glass: bool },
    Night { heat: &'a mut Heat },
}

/// One spin, till nothing more pays: what it's won, and whether day broke. (`last`: the night's last always wins something, see [`dawn`].)
fn spin(r: &Rules, half: usize, last: bool, under: &mut Under, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> (u64, bool) {
    let f = Falls::of(r, half);
    let mut grid = [STONE; CELLS];
    for c in 0..SIDE {
        f.fills(&mut grid, c, SIDE, d);
    }
    tape.add(|| Beat::Fresh { grid });
    let (mut won, mut day) = (0u64, false);
    loop {
        let (mut now, mut n) = wins(&grid);
        if let (0, 0, true, Under::Night { heat }) = (n, won, last, &*under) {
            let (at, into) = dawn(r, heat, d);
            each(at).for_each(|i| grid[i] = into);
            tape.add(|| Beat::Dawn { at, into });
            day = true;
            (now, n) = wins(&grid);
        }
        if n == 0 {
            return (won, day);
        }
        let (mut gone, mut told) = (0, [Win { kind: 0, at: 0, pays: 0, times: 1 }; SIDE]);
        for ((kind, at), t) in now[..n].iter().zip(&mut told) {
            let pays = r.pays[*kind as usize][(at.count_ones() as usize).min(13) - 5];
            let times = match under {
                Under::Hall { lights, .. } => 1 + each(*at).map(|i| lights[i] as u32).sum::<u32>(),
                Under::Night { heat } => times(each(*at).map(|i| heat[i]).max().unwrap_or(0)),
            };
            *t = Win { kind: *kind, at: *at, pays, times };
            won += pays as u64 * times as u64;
            gone |= at;
        }
        match under {
            Under::Hall { lights, glass } => {
                each(gone).for_each(|i| lights[i] = burns_down(lights[i], *glass));
                let lights = **lights;
                tape.add(|| Beat::Burst { wins: told[..n].to_vec(), lights });
            }
            Under::Night { heat } => {
                each(gone).for_each(|i| heat[i] = (heat[i] + 1).min(HOTTEST));
                let heat = **heat;
                tape.add(|| Beat::Burn { wins: told[..n].to_vec(), heat });
            }
        }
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
    }
}

/// The night's last spin has come to nothing, and the first ray of day falls through the window: on the highest number there is, and on four or more niches round it. What lies in them is all the
/// same now, and it pays.
fn dawn(r: &Rules, heat: &Heat, d: &mut impl Draw) -> (Places, u8) {
    let (kinds, many) = &r.dawn;
    let into = pick(kinds, kinds.iter().sum(), d) as u8;
    let many = 5 + pick(many, many.iter().sum(), d) as u32;
    let top = heat.iter().max().copied().unwrap_or(0);
    let mut at: Places = 1 << any((0..CELLS).filter(|i| heat[*i] == top).fold(0, |m, i| m | 1 << i), d);
    while at.count_ones() < many {
        at |= 1 << any(beside(at) & !at, d);
    }
    (at, into)
}

/// How a spin of the ordinary game has left things.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct After {
    /// Hundredths of the bet so far.
    pub paid: u64,
    /// All of them are lit: the night's to be. (The candles, then, are as it finds them.)
    pub night: bool,
    /// The candles.
    pub lights: Lights,
}

pub fn play(r: &Rules, kept: u64, glass: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> After {
    let mut lights = unpack(kept).unwrap_or_default();
    if glass {
        tape.add(|| Beat::Glass);
    }
    let (mut paid, _) = spin(r, usize::from(glass), false, &mut Under::Hall { lights: &mut lights, glass }, d, tape);
    tape.add(|| Beat::Over { paid });
    if paid >= r.most {
        paid = r.most;
        tape.add(|| Beat::Most);
    }
    if paid == 0 {
        goes_round(r, glass, &mut lights, d, tape);
    }
    let night = lit(&lights) == CELLS as u32;
    if night {
        tape.add(|| Beat::AllLit);
        tape.add(|| Beat::Night { lights });
    }
    After { paid, night, lights }
}

/// An empty spin: the Lamplighter goes round.
fn goes_round(r: &Rules, glass: bool, lights: &mut Lights, d: &mut impl Draw, tape: &mut impl Tape<Beat>) {
    let dark = |l: &Lights| (0..CELLS).filter(|i| l[*i] == 0).fold(0, |m: Places, i| m | 1 << i);
    // (One that isn't as high as it gets burns higher.)
    let low = (0..CELLS).filter(|i| (1..BLAZES).contains(&lights[*i])).fold(0, |m: Places, i| m | 1 << i);
    let higher = (low != 0).then(|| any(low, d));
    let how = pick(&r.lit, r.lit.iter().sum(), d);
    let many = if how == 2 { 3 + d.below(3) } else { how as u32 + 1 };
    let (mut cells, mut m, mut last): ([u8; 5], usize, Option<usize>) = ([0; 5], 0, None);
    for _ in 0..many {
        let free = dark(lights);
        if free == 0 {
            break;
        }
        // (The flame runs from one to the next.)
        let near = last.filter(|_| how == 2).map_or(0, |i| beside(1 << i) & free);
        let i = any(if near != 0 { near } else { free }, d);
        (lights[i], last) = (1, Some(i));
        cells[m] = i as u8;
        m += 1;
    }
    if let Some(i) = higher {
        lights[i] += 1;
    }
    let now = *lights;
    tape.add(|| Beat::Lit { cells: cells[..m].to_vec(), higher: higher.map(|i| i as u8), out: how == 2, lights: now });
    let n = lit(lights);
    if n < CELLS as u32 && d.below(1_000_000) < wildfire(r, glass, n) {
        let from = last.unwrap_or(0) as u8;
        lights.iter_mut().filter(|l| **l == 0).for_each(|l| *l = 1);
        let now = *lights;
        tape.add(|| Beat::Wildfire { from, lights: now });
    }
}

/// The numbers a night begins with, this one (`way`) of the three, by how the candles burn.
pub fn begins(r: &Rules, way: usize, lights: &Lights) -> Heat {
    lights.map(|l| l.saturating_sub(1) + r.ways[way].1)
}

/// The candles of a night that was bought.
pub fn bought(r: &Rules, hot: bool, d: &mut impl Draw) -> Lights {
    let w = &r.bought[usize::from(hot)];
    std::array::from_fn(|_| pick(w, w.iter().sum(), d) as u8 + 1)
}

/// Through the night, this one of the three, with the candles as they burn, and `how` it came about. `paid` is what the round's won before it.
pub fn inside(r: &Rules, way: usize, lights: &Lights, how: u32, paid: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
    let (mut of, mut paid, mut n, mut longer) = (r.ways[way].0, paid, 0, false);
    let mut heat = begins(r, way, lights);
    tape.add(|| Beat::In { way: way as u8, spins: of, heat });
    while n < of {
        n += 1;
        tape.add(|| Beat::Spin { n, of });
        let (won, day) = spin(r, 2 + 3 * how as usize + way, n == of, &mut Under::Night { heat: &mut heat }, d, tape);
        paid += won;
        tape.add(|| Beat::Over { paid: won });
        if paid >= r.most {
            paid = r.most;
            tape.add(|| Beat::Most);
            break;
        }
        if won == 0 {
            let (mut cells, mut m, mut free) = ([0u8; 8], 0, (0..CELLS).filter(|i| heat[*i] < HOTTEST).fold(0, |m: Places, i| m | 1 << i));
            while m < (r.flares as usize).min(8) && free != 0 {
                let i = any(free, d);
                free &= !(1 << i);
                heat[i] += 1;
                cells[m] = i as u8;
                m += 1;
            }
            tape.add(|| Beat::Flares { cells: cells[..m].to_vec(), heat });
        }
        // (Once; and not once it's day.)
        if let Some(at) = heat.iter().position(|h| *h == HOTTEST).filter(|_| !longer && !day) {
            longer = true;
            of += r.again;
            tape.add(|| Beat::More { at: at as u8, spins: r.again });
        }
    }
    paid
}

/// How the night came about: the hall was lit, or it was bought, or bought hot, or it was lit under storm glass.
pub const LIT: u32 = 0;
pub const BOUGHT: u32 = 1;
pub const HOT: u32 = 2;
pub const GLASS: u32 = 3;

/// A part of a round: the spin (or none, where the night's been paid for); then the night that was said.
pub(super) fn part(b: &super::Bet, next: Option<(super::Stand, u8)>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> super::Stand {
    let r = &RULES;
    match next {
        // (What's lit in the hall stays as it is; and the candles that are bought are only known as one goes in.)
        None if b.play >= 2 => {
            let hot = b.play == 3;
            tape.add(|| Beat::Bought { hot });
            super::Stand { paid: 0, asks: 3, with: if hot { HOT } else { BOUGHT }, kept: b.kept, ..Default::default() }
        }
        None => {
            let a = play(r, b.kept, b.play == 1, d, tape);
            // (With all of them lit what's kept is how they burn, till the night's had it.)
            super::Stand { paid: a.paid, asks: if a.night { 3 } else { 0 }, with: if a.night && b.play == 1 { GLASS } else { LIT }, kept: pack(&a.lights), ..Default::default() }
        }
        Some((s, way)) => {
            let (lights, kept) = match s.with {
                LIT | GLASS => (std::array::from_fn(|i| (s.kept >> (2 * i) & 3) as u8), 0),
                how => (bought(r, how == HOT, d), s.kept),
            };
            super::Stand { paid: inside(r, way as usize, &lights, s.with, s.paid, d, tape), asks: 0, with: 0, kept, ..Default::default() }
        }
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
                "pay" => r.pays[at[0]] = v.try_into().unwrap(),
                "scale" => r.pays.iter_mut().flatten().for_each(|p| *p = (*p * v[0] + 500) / 1_000),
                "falls" => r.falls = v.try_into().unwrap(),
                "same" => match at.first() {
                    Some(i) => r.same[*i] = v[0],
                    None => r.same = v.try_into().unwrap(),
                },
                "lit" => r.lit = v.try_into().unwrap(),
                "wild" => r.wildfire = v.try_into().unwrap(),
                "ways" => r.ways = [(v[0], v[1] as u8), (v[2], v[3] as u8), (v[4], v[5] as u8)],
                "flares" => r.flares = v[0],
                "again" => r.again = v[0],
                "dawn" => r.dawn.0 = v.try_into().unwrap(),
                "many" => r.dawn.1 = v.try_into().unwrap(),
                "bought" => r.bought[at[0]] = v.try_into().unwrap(),
                _ => panic!("{name}"),
            }
        }
        r
    }

    fn round(r: &Rules, play: usize, way: usize, kept: u64, d: &mut Quick) -> Over {
        if play >= 2 {
            let lights = bought(r, play == 3, d);
            return Over { paid: inside(r, way, &lights, if play == 3 { HOT } else { BOUGHT }, 0, d, &mut Silent), kept, bonus: true };
        }
        let a = super::play(r, kept, play == 1, d, &mut Silent);
        Over { paid: if a.night { inside(r, way, &a.lights, if play == 1 { GLASS } else { LIT }, a.paid, d, &mut Silent) } else { a.paid }, kept: if a.night { 0 } else { pack(&a.lights) }, bonus: a.night }
    }

    /// What each part of it is worth (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 2_000_000), lab::env("T", 8));
        for glass in [false, true] {
            #[derive(Default)]
            struct Got {
                all: Sum,
                lit: [u64; 26],
                high: [u64; 4],
                nights: u64,
                burnt: u64,
                bursts: [u64; 8],
                night: [Sum; 3],
            }
            let mut g = Got::default();
            lab::many(
                t,
                move |k| {
                    let (r, mut d, mut g, mut kept) = (rules(), Quick(k * 7_919 + 17), Got::default(), 0);
                    for i in 0..n {
                        let was = unpack(kept).unwrap();
                        g.lit[lit(&was) as usize] += 1;
                        was.iter().for_each(|l| g.high[*l as usize] += 1);
                        let mut tape = Vec::new();
                        let a = super::play(&r, kept, glass, &mut d, &mut tape);
                        g.bursts[tape.iter().filter(|b| matches!(b, Beat::Burst { .. })).count().min(7)] += 1;
                        g.all.add(a.paid);
                        g.nights += u64::from(a.night);
                        g.burnt += u64::from(a.night && tape.iter().any(|b| matches!(b, Beat::Wildfire { .. })));
                        if a.night {
                            let way = (i % 3) as usize;
                            g.night[way].add(inside(&r, way, &a.lights, if glass { GLASS } else { LIT }, 0, &mut d, &mut Silent));
                        }
                        kept = if a.night { 0 } else { pack(&a.lights) };
                    }
                    g
                },
                |a| {
                    g.all.and(&a.all);
                    g.nights += a.nights;
                    g.burnt += a.burnt;
                    g.night.iter_mut().zip(&a.night).for_each(|(x, y)| x.and(y));
                    for (x, y) in g.lit.iter_mut().zip(a.lit).chain(g.high.iter_mut().zip(a.high)).chain(g.bursts.iter_mut().zip(a.bursts)) {
                        *x += y;
                    }
                },
            );
            let all = g.all.n as f64;
            let part = |v: &[u64], of: f64| v.iter().map(|c| format!("{:.1}%", *c as f64 / of * 100.0)).collect::<Vec<_>>().join(" ");
            g.all.says(if glass { "storm glass" } else { "the ordinary game" });
            println!("  lit as it begins: {:.1} ({}); out, small, tall, blazing {}", g.lit.iter().enumerate().map(|(i, n)| i as f64 * *n as f64).sum::<f64>() / all, part(&g.lit, all), part(&g.high, all * 25.0));
            println!("  bursts {}; the night 1 in {:.1}, {:.0}% of them by wildfire", part(&g.bursts, all), all / g.nights.max(1) as f64, g.burnt as f64 / g.nights.max(1) as f64 * 100.0);
            for (way, s) in g.night.iter().enumerate() {
                let worth = g.all.mean() + g.nights as f64 / all * s.mean();
                s.says(&format!("way {way}"));
                println!("    under {}\n    all of it: {worth:.4}{}", s.low(), if glass { format!(" for 1.5: {:.4}", worth / 1.5) } else { String::new() });
            }
        }
        for hot in [false, true] {
            for way in 0..3 {
                let mut s = Sum::default();
                lab::many(t, move |k| {
                    let (r, mut d, mut s) = (rules(), Quick(k * 104_729 + 5 + way as u64 + u64::from(hot) * 77), Sum::default());
                    (0..n / 40).for_each(|_| s.add(round(&r, 2 + usize::from(hot), way, 0, &mut d).paid));
                    s
                }, |a| s.and(&a));
                s.says(&format!("bought{}, way {way}", if hot { " hot" } else { "" }));
            }
        }
    }

    /// How the candles burn as the whole hall's lit, as it comes about by playing: some of those there have been, one after another.
    fn as_theyre_lit(r: &Rules, glass: bool, n: usize) -> Vec<Lights> {
        let (mut d, mut kept, mut all) = (Quick(91 + u64::from(glass)), 0, Vec::new());
        while all.len() < n {
            let a = super::play(r, kept, glass, &mut d, &mut Silent);
            if a.night {
                all.push(a.lights);
            }
            kept = if a.night { 0 } else { pack(&a.lights) };
        }
        all
    }

    /// The numbers it's to have (`N` rounds of each on each of `T` threads), one after another: how alike what falls is in each of the nights, however one got there, so that each is worth what's asked for one; and how
    /// likely wildfire is. (`ONLY=lit,glass,bought,hot`: the nights of these alone; and wildfire with the first two.)
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r, only) = (lab::env("N", 20_000), rules(), std::env::var("ONLY").unwrap_or_default());
        for (name, how) in [("lit", LIT), ("glass", GLASS), ("bought", BOUGHT), ("hot", HOT)] {
            if !only.is_empty() && !only.split(',').any(|o| o == name) {
                continue;
            }
            let all = if how == LIT || how == GLASS { std::sync::Arc::new(as_theyre_lit(&r, how == GLASS, 40_000)) } else { Default::default() };
            for way in 0..3 {
                let (was, all, at) = (r.clone(), all.clone(), 2 + 3 * how as usize + way);
                // (What's lit by playing is worth what the night that's sold is. Under storm glass the hall's lit more often, and each of its nights is worth a tenth less: with as much in
                // them as that there'd be nothing left for wildfire, and it's 99% whichever way one plays.)
                let to = match how {
                    HOT => PLAYS[3].price as f64,
                    GLASS => PLAYS[2].price as f64 * 0.9,
                    _ => PLAYS[2].price as f64,
                } * 0.0099;
                r.same[at] = lab::solve(&format!("night {way}, {name}, alike"), to, 0.0, 2_000.0, move |x| {
                    let (mut r, all) = (was.clone(), all.clone());
                    r.same[at] = x as u32;
                    lab::worth(n, move |d| match how {
                        LIT | GLASS => inside(&r, way, &all[d.below(all.len() as u32) as usize], how, 0, d, &mut Silent),
                        _ => round(&r, how as usize + 1, way, 0, d).paid,
                    })
                }).round() as u32;
            }
        }
        for glass in [false, true] {
            if !only.is_empty() && !only.split(',').any(|o| o == if glass { "glass" } else { "lit" }) {
                continue;
            }
            let (was, half) = (r.clone(), usize::from(glass));
            let x = lab::solve(&format!("wildfire, glass {glass}"), PLAYS[half].price as f64 * 0.0099, 500.0, 120_000.0, move |x| {
                let mut r = was.clone();
                r.wildfire[half] = x as u32;
                whole(&r, half, n * 40)
            });
            r.wildfire[half] = x.round() as u32;
        }
        println!("same {:?}\nwildfire {:?}", r.same, r.wildfire);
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

    /// What's lit is kept and comes back as it was, whatever it is; and what never was any isn't taken for some.
    #[test]
    fn whats_lit_is_kept() {
        let mut d = Quick(3);
        for _ in 0..2_000 {
            let mut l: Lights = std::array::from_fn(|_| d.below(4) as u8);
            l[d.below(25) as usize] = 0;
            assert_eq!(unpack(pack(&l)), Some(l));
        }
        assert_eq!((pack(&[0; CELLS]), unpack(0)), (0, Some([0; CELLS])));
        assert!(unpack(1 << 50).is_none() && unpack(u64::MAX).is_none() && unpack(pack(&[1; CELLS])).is_none());
    }

    /// What touches, by the corners and edges of the grid: a column's bottom and the next one's top don't.
    #[test]
    fn what_touches() {
        assert_eq!(beside(1), 1 << 1 | 1 << 5);
        assert_eq!(beside(1 << 4), 1 << 3 | 1 << 9);
        assert_eq!(beside(1 << 24), 1 << 23 | 1 << 19);
        assert_eq!(beside(1 << 12), 1 << 11 | 1 << 13 | 1 << 7 | 1 << 17);
        let mut g: Grid = std::array::from_fn(|i| [STONE, CHALICE][(i / SIDE + i % SIDE) % 2]);
        assert_eq!(wins(&g).1, 0);
        [3, 4, 5, 6, 7].into_iter().for_each(|i| g[i] = SWORD);
        assert_eq!(wins(&g).1, 0, "two at the bottom of one column and three at the top of the next");
        g[8] = SWORD;
        assert_eq!(wins(&g).0[0], (SWORD, 0b1_1111_1000));
    }

    /// The brighter the hall, the likelier wildfire is; and in the dark there's none.
    #[test]
    fn wildfire_needs_light() {
        let all: Vec<u32> = (0..=25).map(|n| wildfire(&RULES, false, n)).collect();
        assert!(all[0] == 0 && all.windows(2).all(|w| w[0] <= w[1]) && all[25] == RULES.wildfire[0]);
        assert_eq!([0, 1, 5, HOTTEST].map(times), [1, 2, 32, 128]);
        assert_eq!(begins(&RULES, 2, &std::array::from_fn(|i| [1, 2, 3][i % 3]))[..3], [2, 3, 4]);
    }

    /// What's told of a round is all there was: what paid pays by the candles under it, they're out after it (one lower, under glass), an empty spin lights some, all of them lit are the night, there the numbers double
    /// where something paid, and what the wins come to is what was paid.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut kept, mut seen) = (0u64, [0; 10]);
        for n in 0..30_000u64 {
            let mut d = Quick(n);
            let mut tape = Vec::new();
            let mut lights = unpack(kept).unwrap();
            let glass = n % 2 == 1;
            let a = super::play(&RULES, kept, glass, &mut d, &mut tape);
            let (first, mut paid) = (tape.len(), a.paid);
            if a.night || n % 60 == 0 {
                let l = if a.night { a.lights } else { bought(&RULES, true, &mut d) };
                paid = inside(&RULES, (n % 3) as usize, &l, if !a.night { HOT } else if glass { GLASS } else { LIT }, a.paid, &mut d, &mut tape);
            }
            assert_eq!(tape[0] == Beat::Glass, glass);
            let (mut grid, mut heat, mut sum, mut won, mut of, mut spins, mut longer) = ([STONE; CELLS], [0; CELLS], 0u64, 0u64, 0, 0, false);
            for b in &tape {
                match b {
                    Beat::Glass => assert!(won == 0 && spins == 0),
                    Beat::Bought { .. } => panic!("nobody's paid for it"),
                    Beat::Fresh { grid: g } | Beat::Fall { grid: g } => grid = *g,
                    Beat::Burst { wins: w, lights: after } => {
                        let (all, m) = wins(&grid);
                        assert_eq!(all[..m], w.iter().map(|w| (w.kind, w.at)).collect::<Vec<_>>()[..]);
                        let mut now = lights;
                        for w in w {
                            assert_eq!(w.times, 1 + each(w.at).map(|i| lights[i] as u32).sum::<u32>());
                            assert_eq!(w.pays, PAYS[w.kind as usize][(w.at.count_ones() as usize).min(13) - 5]);
                            won += w.pays as u64 * w.times as u64;
                            each(w.at).for_each(|i| now[i] = if glass { now[i].max(1) - 1 } else { 0 });
                            seen[0] += u32::from(glass && each(w.at).any(|i| now[i] > 0));
                        }
                        lights = now;
                        assert_eq!(lights, *after, "{n}");
                    }
                    Beat::Burn { wins: w, heat: after } => {
                        let mut now = heat;
                        for w in w {
                            assert_eq!(w.times, each(w.at).map(|i| times(heat[i])).max().unwrap());
                            won += w.pays as u64 * w.times as u64;
                            each(w.at).for_each(|i| now[i] = (heat[i] + 1).min(HOTTEST));
                        }
                        heat = now;
                        assert_eq!(heat, *after);
                        seen[1] += 1;
                    }
                    Beat::Over { paid: p } => {
                        assert_eq!((*p, wins(&grid).1), (won, 0), "{n}");
                        sum += won;
                    }
                    Beat::Lit { cells, higher, out, lights: after } => {
                        assert!(won == 0 && !cells.is_empty() && (*out || cells.len() < 3));
                        cells.iter().for_each(|i| assert_eq!(std::mem::replace(&mut lights[*i as usize], 1), 0));
                        if let Some(i) = higher {
                            assert!((1..BLAZES).contains(&lights[*i as usize]) && !cells.contains(i));
                            lights[*i as usize] += 1;
                        }
                        assert_eq!(lights, *after);
                        seen[2 + usize::from(*out)] += 1;
                    }
                    Beat::Wildfire { from, lights: after } => {
                        assert!(lights[*from as usize] > 0 && lit(&lights) < 25 && lit(after) == 25);
                        assert!((0..CELLS).all(|i| after[i] == lights[i].max(1)));
                        lights = *after;
                        seen[4] += 1;
                    }
                    Beat::AllLit => {
                        assert!(lit(&lights) == 25 && a.night);
                        seen[5] += 1;
                    }
                    Beat::In { way, spins: s, heat: h } => {
                        (heat, of) = (*h, *s);
                        assert_eq!(*s, RULES.ways[*way as usize].0);
                        assert!(!a.night || *h == begins(&RULES, *way as usize, &lights));
                    }
                    Beat::Spin { n: k, of: o } => {
                        spins += 1;
                        won = 0;
                        assert_eq!((*k, *o), (spins, of));
                    }
                    Beat::Flares { cells, heat: after } => {
                        assert!(won == 0 && cells.len() == RULES.flares as usize);
                        cells.iter().for_each(|i| heat[*i as usize] += 1);
                        assert_eq!(heat, *after);
                        seen[6] += 1;
                    }
                    Beat::More { at, spins: s } => {
                        assert!(heat[*at as usize] == HOTTEST && !std::mem::replace(&mut longer, true));
                        of += s;
                        seen[7] += 1;
                    }
                    Beat::Most => seen[8] += 1,
                    Beat::Night { lights: l } => assert_eq!(*l, lights),
                    Beat::Dawn { at, into } => {
                        assert!(spins == of && won == 0 && wins(&grid).1 == 0, "only as the last has come to nothing");
                        assert!((5..=8).contains(&at.count_ones()) && each(*at).any(|i| heat[i] == *heat.iter().max().unwrap()));
                        each(*at).for_each(|i| grid[i] = *into);
                        assert!(wins(&grid).0.iter().any(|(k, w)| k == into && w & at == *at), "they touch, all of them");
                        seen[9] += 1;
                    }
                }
            }
            // (There's no night whose last spin comes to nothing.)
            if let Some(Beat::Over { paid }) = tape[first..].iter().rev().find(|b| matches!(b, Beat::Over { .. })) {
                assert!(*paid > 0, "{n}");
            }
            assert_eq!(sum.min(RULES.most), paid, "{n}");
            assert!(tape.len() == first || spins == of || paid == RULES.most);
            assert_eq!(a.night, lit(&a.lights) == 25);
            kept = if a.night { 0 } else { pack(&a.lights) };
        }
        assert!(seen[..8].iter().chain(&seen[9..]).all(|s| *s > 5), "{seen:?}");
    }

    const PROVED: Proved = Proved("dd2cee417d5a48f5", &[0.98873, 0.99005, 0.98837, 0.99029]);

    #[test]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {HOTTEST} {BLAZES} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }
}
