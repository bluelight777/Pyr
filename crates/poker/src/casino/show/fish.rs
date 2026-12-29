//! Fish & Chips (0.18): Gary eats.
//!
//! Five reels of four, and what lies side by side from the left pays, whichever way it goes (1,024 ways). Fish swim in among it with a price on their side, and pay nothing by themselves: they're Gary's.
//! When he comes up he eats every fish there is, wherever it is, and pays what they were worth. And he grows by what he eats, from one spin to the next and from one day to the next (each bet has its own, and each way to spin
//! Gary): the bigger he is, the more times over he pays, till he's had so much that he's to sleep it off.
//!
//! Three parcels of fish and chips, and the tide's out: fish that land lie where they are, and more of them with each spin, till he comes and eats the lot. Down there every meal makes him bigger, and he
//! doesn't sleep. On the last spin he always comes. How long the tide stays out, and what it leaves behind, is theirs to say, and every tide is worth the same.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const COLS: usize = 5;
pub const ROWS: usize = 4;
pub const CELLS: usize = COLS * ROWS;

/// What lies where: column by column, each from its top.
pub type Grid = [u8; CELLS];
/// What each fish is worth, in hundredths of the bet (0: it's no fish).
pub type Worth = [u32; CELLS];
/// Some of its places.
pub type Places = u32;

pub const LOBSTER: u8 = 0;
pub const PEARL: u8 = 1;
pub const CRAB: u8 = 2;
pub const FLOAT: u8 = 3;
pub const CHIPS: u8 = 4;
pub const LEMON: u8 = 5;
pub const KETCHUP: u8 = 6;
pub const PEAS: u8 = 7;
/// How many of them pay side by side.
pub const KINDS: usize = 8;
/// A fish, with its price on it.
pub const FISH: u8 = 8;
/// Gary: he goes for anything, and eats every fish there is.
pub const GARY: u8 = 9;
/// Three are the low tide.
pub const PARCEL: u8 = 10;
const ALL: usize = 11;

/// What three, four and five of each pay for each way they lie, in hundredths of the bet.
pub const PAYS: [[u32; 3]; KINDS] = [[50, 180, 700], [35, 110, 400], [25, 75, 250], [18, 50, 150], [12, 30, 90], [10, 25, 70], [8, 20, 55], [7, 17, 45]];

/// The fish, from the smallest: a sardine, a snapper, a tuna, the golden koi. What each may be worth (hundredths of the bet), and how often (by thousandths of all fish): up here, and at each of the tides.
pub const FISHES: usize = 4;
/// From so much on it's the next bigger one.
const FROM: [u32; FISHES] = [0, 50, 200, 1_000];

/// Which fish has that price on it.
pub fn which(worth: u32) -> usize {
    FROM.iter().rposition(|f| worth >= *f).unwrap_or(0)
}

/// How big Gary gets: having eaten so many, he pays so many times over.
pub const SIZES: [(u32, u32); 4] = [(0, 1), (14, 2), (34, 3), (60, 5)];
/// Down there, by how often he's eaten.
pub const TIDE: [u32; 7] = [1, 2, 3, 4, 6, 8, 10];

/// Which of his sizes he is, having eaten so many.
pub fn size(eaten: u32) -> usize {
    SIZES.iter().rposition(|s| eaten >= s.0).unwrap_or(0)
}

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    pub pays: [[u32; 3]; KINDS],
    /// How often each falls: up here, with extra batter, and at low tide (each tide).
    pub falls: [[u32; ALL]; 5],
    /// The prices of fish, and how often: up here, and at each of the tides.
    pub prices: [&'static [(u32, u32)]; 4],
    /// How many spins each tide has.
    pub spins: [u32; 3],
    /// Down there everything on a fish is worth so many thousandths of it, at each tide; and where it was paid for so that he begins big.
    pub worth: [[u32; 3]; 2],
    /// What four parcels pay, and five, in hundredths of the bet.
    pub parcels: [u32; 2],
    /// Spins more, for three parcels down there.
    pub again: u32,
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

pub const RULES: Rules = Rules {
    pays: PAYS,
    falls: [
        [4_200, 5_200, 6_400, 7_600, 9_800, 10_500, 11_200, 11_800, 9_000, 800, 1_717],
        [4_200, 5_200, 6_400, 7_600, 9_800, 10_500, 11_200, 11_800, 9_000, 800, 2_213],
        [4_200, 5_200, 6_400, 7_600, 9_800, 10_500, 11_200, 11_800, 9_000, 1_515, 2_150],
        [4_200, 5_200, 6_400, 7_600, 9_800, 10_500, 11_200, 11_800, 9_000, 777, 2_350],
        [4_200, 5_200, 6_400, 7_600, 9_800, 10_500, 11_200, 11_800, 9_000, 222, 2_700],
    ],
    prices: [
        &[(10, 430), (20, 290), (30, 130), (50, 80), (100, 42), (200, 18), (500, 7), (1_000, 2), (2_500, 1)],
        &[(20, 360), (50, 330), (100, 190), (200, 90), (500, 30)],
        &[(50, 340), (100, 310), (200, 210), (500, 110), (1_000, 26), (2_500, 4)],
        &[(100, 330), (200, 320), (500, 230), (1_000, 95), (2_500, 22), (10_000, 3)],
    ],
    spins: [12, 9, 6],
    worth: [[1_000, 1_000, 1_000], [1_015, 770, 645]],
    parcels: [500, 5_000],
    again: 3,
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 4] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Extra batter", mark: "", says: "Parcels come more often: the tide goes out nearly twice as often.", price: 125, spins: true },
    super::Play { name: "Low tide", mark: "", says: "The bonus, right away.", price: 5_000, spins: false },
    super::Play { name: "Low tide, hungry", mark: "x4", says: "The bonus, with Gary paying four times over from the start.", price: 12_000, spins: false },
];

/// Something that lies side by side from the left, on so many reels, in so many ways.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Win {
    pub kind: u8,
    pub at: Places,
    pub reels: u32,
    pub ways: u32,
    /// For all of its ways, in hundredths of the bet.
    pub pays: u32,
}

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// The reels stop, and that's what's there; `held`: what lay there already.
    Stops { grid: Grid, worth: Worth, held: Places },
    /// What lies side by side.
    Wins { wins: Vec<Win> },
    /// Gary's here (at those places), so big: he eats all of these, and that's what they come to, times that.
    Eats { from: Places, fish: Places, sum: u32, times: u32 },
    /// He's had so many now; he's bigger; he's asleep, and small again.
    Fed { eaten: u32, grew: bool, sleeps: bool },
    /// The spin's over, and what it's won.
    Over { won: u64 },
    /// Parcels enough, here; and what they pay, if there are more than it takes.
    Parcels { at: Places, pays: u64 },
    /// The tide goes out: which one is to be said. (How many times over he pays as it begins.)
    Tide { times: u32 },
    /// It's out: so many spins, and how often he's eaten already.
    Out { way: u8, spins: u32, meals: u32 },
    /// One of the spins out there begins: which, of how many.
    Spin { n: u32, of: u32 },
    More { spins: u32 },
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

fn price(list: &[(u32, u32)], d: &mut impl Draw) -> u32 {
    let mut n = d.below(1_000);
    for (v, w) in list {
        if n < *w {
            return *v;
        }
        n -= w;
    }
    list[list.len() - 1].0
}

/// What lies side by side from the left: each kind on three reels or more, times every way there is through it. (Gary goes for anything.)
pub fn wins(pays: &[[u32; 3]; KINDS], grid: &Grid) -> Vec<Win> {
    let mut out = Vec::new();
    for kind in 0..KINDS as u8 {
        let (mut at, mut ways, mut reels) = (0, 1, 0);
        for c in 0..COLS {
            let here = (0..ROWS).filter(|r| matches!(grid[c * ROWS + r], s if s == kind || s == GARY)).fold(0u32, |m, r| m | 1 << (c * ROWS + r));
            if here == 0 {
                break;
            }
            at |= here;
            ways *= here.count_ones();
            reels += 1;
        }
        // (Gary by himself is no kind of anything: there's one of it at least.)
        if reels >= 3 && (0..CELLS).any(|i| at & 1 << i != 0 && grid[i] == kind) {
            out.push(Win { kind, at, reels, ways, pays: pays[kind as usize][reels as usize - 3] * ways });
        }
    }
    out
}

/// How a spin came out.
struct Spun {
    won: u64,
    /// Fish that he ate.
    ate: u32,
    parcels: Places,
}

/// One spin. `held`: what lies there already, and stays (at low tide); `times`: how many times over he pays; `worth_`: the thousandths of its worth that everything on a fish pays; `comes`: he comes for sure, if
/// there's a fish.
#[allow(clippy::too_many_arguments)]
fn spin(r: &Rules, half: usize, held: &mut Worth, stays: bool, times: u32, worth_: u32, comes: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Spun {
    let weights = &r.falls[half];
    let all: u32 = weights.iter().sum();
    let prices = r.prices[half.saturating_sub(1)];
    let mut grid = [PEAS; CELLS];
    let mut worth = [0; CELLS];
    let lay = (0..CELLS).filter(|i| held[*i] > 0).fold(0u32, |m, i| m | 1 << i);
    for c in 0..COLS {
        let mut parcel = false;
        for i in c * ROWS..c * ROWS + ROWS {
            if held[i] > 0 {
                (grid[i], worth[i]) = (FISH, held[i]);
                continue;
            }
            let mut s = pick(weights, all, d) as u8;
            // (One parcel a reel.)
            while s == PARCEL && parcel {
                s = pick(weights, all, d) as u8;
            }
            parcel |= s == PARCEL;
            if s == FISH {
                worth[i] = (price(prices, d) as u64 * worth_ as u64).div_ceil(1_000) as u32;
            }
            grid[i] = s;
        }
    }
    let fish = |g: &Grid| (0..CELLS).filter(|i| g[*i] == FISH).fold(0u32, |m, i| m | 1 << i);
    if comes && !grid.contains(&GARY) {
        // (On the last spin he comes, and if there's nothing for him he brings it.)
        let free: Vec<usize> = (0..CELLS).filter(|i| grid[*i] != FISH && grid[*i] != PARCEL).collect();
        if !free.is_empty() {
            let i = free[d.below(free.len() as u32) as usize];
            grid[i] = GARY;
        }
        if fish(&grid) == 0 {
            let free: Vec<usize> = (0..CELLS).filter(|i| grid[*i] < FISH).collect();
            let i = free[d.below(free.len() as u32) as usize];
            (grid[i], worth[i]) = (FISH, (price(prices, d) as u64 * worth_ as u64).div_ceil(1_000) as u32);
        }
    }
    tape.add(|| Beat::Stops { grid, worth, held: lay });
    let mut won = 0u64;
    let w = wins(&r.pays, &grid);
    if !w.is_empty() {
        won += w.iter().map(|w| w.pays as u64).sum::<u64>();
        tape.add(|| Beat::Wins { wins: w });
    }
    let (his, theirs) = ((0..CELLS).filter(|i| grid[*i] == GARY).fold(0u32, |m, i| m | 1 << i), fish(&grid));
    let mut ate = 0;
    if his != 0 && theirs != 0 {
        let sum: u32 = worth.iter().sum();
        won += sum as u64 * times as u64;
        ate = theirs.count_ones();
        tape.add(|| Beat::Eats { from: his, fish: theirs, sum, times });
        *held = [0; CELLS];
    } else if stays {
        *held = worth;
    }
    tape.add(|| Beat::Over { won });
    Spun { won, ate, parcels: (0..CELLS).filter(|i| grid[*i] == PARCEL).fold(0u32, |m, i| m | 1 << i) }
}

/// How a spin of the ordinary game has left things.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct After {
    /// Hundredths of the bet so far.
    pub paid: u64,
    /// So many parcels (fewer than three: the tide's in).
    pub parcels: u32,
    /// What Gary's had.
    pub eaten: u32,
}

pub fn play(r: &Rules, eaten: u32, batter: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> After {
    let was = size(eaten);
    let s = spin(r, usize::from(batter), &mut [0; CELLS], false, SIZES[was].1, 1_000, false, d, tape);
    let (mut paid, mut eaten) = (s.won, eaten);
    if s.ate > 0 {
        eaten += s.ate;
        // (Having eaten at his biggest he's to sleep it off.)
        let sleeps = was == SIZES.len() - 1;
        if sleeps {
            eaten = 0;
        }
        let now = eaten;
        tape.add(|| Beat::Fed { eaten: now, grew: !sleeps && size(now) > was, sleeps });
    }
    let mut parcels = s.parcels.count_ones();
    if parcels >= 3 {
        let pays = if parcels > 3 { r.parcels[parcels as usize - 4] as u64 } else { 0 };
        paid += pays;
        tape.add(|| Beat::Parcels { at: s.parcels, pays });
    }
    if paid >= r.most {
        (paid, parcels) = (r.most, 0);
        tape.add(|| Beat::Most);
    }
    if parcels >= 3 {
        tape.add(|| Beat::Tide { times: TIDE[begins(parcels)] });
    }
    After { paid, parcels, eaten }
}

/// How often he's eaten already as the tide goes out, for so many parcels (or as it was paid for).
pub fn begins(parcels: u32) -> usize {
    if parcels == HUNGRY { 3 } else { 0 }
}

/// At low tide, this one (`way`) of the three; `paid` is what the round's won before it.
pub fn out(r: &Rules, way: usize, parcels: u32, paid: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
    let (mut of, mut meals, mut paid, mut n) = (r.spins[way], begins(parcels), paid, 0);
    let worth = r.worth[usize::from(parcels == HUNGRY)][way];
    tape.add(|| Beat::Out { way: way as u8, spins: of, meals: meals as u32 });
    let mut held = [0; CELLS];
    while n < of {
        n += 1;
        tape.add(|| Beat::Spin { n, of });
        let s = spin(r, 2 + way, &mut held, true, TIDE[meals], worth, n == of, d, tape);
        paid += s.won;
        if s.ate > 0 {
            let was = meals;
            meals = (meals + 1).min(TIDE.len() - 1);
            tape.add(|| Beat::Fed { eaten: meals as u32, grew: meals > was, sleeps: false });
        }
        if s.parcels.count_ones() >= 3 {
            of += r.again;
            tape.add(|| Beat::Parcels { at: s.parcels, pays: 0 });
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

/// Parcels as the tide's been paid for, by how it was.
const BOUGHT: [u32; 2] = [3, HUNGRY];
/// As many as there never are.
const HUNGRY: u32 = 99;

/// A part of a round: the spin (or none, where the tide's been paid for); then the tide, by the one that was said.
pub(super) fn part(b: &super::Bet, next: Option<(super::Stand, u8)>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> super::Stand {
    let r = &RULES;
    match next {
        None if b.play >= 2 => {
            let with = BOUGHT[(b.play as usize - 2).min(1)];
            tape.add(|| Beat::Tide { times: TIDE[begins(with)] });
            super::Stand { paid: 0, asks: 3, with, kept: b.kept, ..Default::default() }
        }
        None => {
            let a = play(r, b.kept as u32, b.play == 1, d, tape);
            super::Stand { paid: a.paid, asks: if a.parcels >= 3 { 3 } else { 0 }, with: a.parcels, kept: a.eaten as u64, ..Default::default() }
        }
        Some((s, way)) => super::Stand { paid: out(r, way as usize, s.with, s.paid, d, tape), asks: 0, with: 0, kept: s.kept, ..Default::default() },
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
                "fall" => r.falls[at[0]][at[1]] = v[0],
                "fish" => r.falls.iter_mut().skip(at.first().copied().unwrap_or(0)).take(if at.is_empty() { 5 } else { 1 }).for_each(|f| f[FISH as usize] = v[0]),
                "scale" => r.pays.iter_mut().flatten().for_each(|p| *p = (*p * v[0] + 500) / 1_000),
                "spins" => r.spins = v.try_into().unwrap(),
                "prices" => r.prices[at[0]] = lab::pairs(&v),
                "worth" => r.worth[at[0]] = v.try_into().unwrap(),
                _ => panic!("{name}"),
            }
        }
        r
    }

    fn round(r: &Rules, play: usize, way: usize, kept: u64, d: &mut Quick) -> Over {
        if play >= 2 {
            return Over { paid: out(r, way, BOUGHT[play - 2], 0, d, &mut Silent), kept, bonus: true };
        }
        let a = super::play(r, kept as u32, play == 1, d, &mut Silent);
        let bonus = a.parcels >= 3;
        Over { paid: if bonus { out(r, way, a.parcels, a.paid, d, &mut Silent) } else { a.paid }, kept: a.eaten as u64, bonus }
    }

    /// What each part of it is worth (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 2_000_000), lab::env("T", 8));
        for batter in [false, true] {
            #[derive(Default)]
            struct Got {
                all: Sum,
                ways: Sum,
                gary: Sum,
                sizes: [u64; 4],
                parcels: [u64; 6],
            }
            let mut g = Got::default();
            lab::many(
                t,
                move |k| {
                    let (r, mut d, mut g, mut eaten) = (rules(), Quick(k * 7_919 + 17), Got::default(), 0);
                    for _ in 0..n {
                        let mut tape = Vec::new();
                        g.sizes[size(eaten)] += 1;
                        let a = super::play(&r, eaten, batter, &mut d, &mut tape);
                        eaten = a.eaten;
                        g.all.add(a.paid);
                        g.parcels[a.parcels.min(5) as usize] += 1;
                        for b in &tape {
                            match b {
                                Beat::Wins { wins } => g.ways.add(wins.iter().map(|w| w.pays as u64).sum()),
                                Beat::Eats { sum, times, .. } => g.gary.add(*sum as u64 * *times as u64),
                                _ => {}
                            }
                        }
                    }
                    g
                },
                |a| {
                    g.all.and(&a.all);
                    g.ways.and(&a.ways);
                    g.gary.and(&a.gary);
                    for (x, y) in g.sizes.iter_mut().zip(a.sizes).chain(g.parcels.iter_mut().zip(a.parcels)) {
                        *x += y;
                    }
                },
            );
            let all = g.all.n as f64;
            g.all.says(if batter { "extra batter" } else { "the ordinary game" });
            println!("  side by side {:.4} (1 in {:.2}); Gary {:.4} (1 in {:.1}, {:.2} each); his sizes {}", g.ways.paid / all, all / g.ways.n.max(1) as f64, g.gary.paid / all, all / g.gary.n.max(1) as f64, g.gary.mean(), g.sizes.map(|s| format!("{:.1}%", s as f64 / all * 100.0)).join(" "));
            let often: Vec<f64> = (3..6).map(|m| g.parcels[m] as f64 / all).collect();
            println!("  the tide 1 in {:.1}", 1.0 / often.iter().sum::<f64>());
            for way in 0..3 {
                let mut worth = g.all.mean();
                for (i, parcels) in [3u32, 4, 5, HUNGRY].into_iter().enumerate() {
                    if batter && parcels == HUNGRY {
                        continue;
                    }
                    let mut s = Sum::default();
                    let m = n / if i == 0 { 20 } else { 100 };
                    lab::many(t, move |k| {
                        let (r, mut d, mut s) = (rules(), Quick(k * 104_729 + 5 + way as u64 + i as u64 * 77), Sum::default());
                        (0..m).for_each(|_| s.add(out(&r, way, parcels, 0, &mut d, &mut Silent)));
                        s
                    }, |a| s.and(&a));
                    worth += often.get(i).filter(|_| parcels != HUNGRY).copied().unwrap_or(0.0) * s.mean();
                    if i == 0 {
                        s.says(&format!("way {way}"));
                        println!("    under {}", s.low());
                    } else {
                        println!("    {parcels} parcels: {:.2} ±{:.2}", s.mean(), s.err());
                    }
                }
                println!("    all of it: {worth:.4}{}", if batter { format!(" for 1.25: {:.4}", worth / 1.25) } else { String::new() });
            }
        }
    }

    /// The numbers it's to have (`N` rounds of each on each of `T` threads), one after another: Gary at each of the tides, the parcels, and what a fish is worth when he's hungry.
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 20_000), rules());
        for way in 0..3 {
            let was = r.clone();
            let x = lab::solve(&format!("tide {way}, Gary"), PLAYS[2].price as f64 * 0.0099, 200.0, 6_000.0, move |x| {
                let mut r = was.clone();
                r.falls[2 + way][GARY as usize] = x as u32;
                lab::worth(n, move |d| out(&r, way, 3, 0, d, &mut Silent))
            });
            r.falls[2 + way][GARY as usize] = x.round() as u32;
        }
        for batter in [false, true] {
            let (was, half) = (r.clone(), usize::from(batter));
            let x = lab::solve(&format!("parcels, batter {batter}"), PLAYS[half].price as f64 * 0.0099, 500.0, 6_000.0, move |x| {
                let mut r = was.clone();
                r.falls[half][PARCEL as usize] = x as u32;
                whole(&r, half, n * 40)
            });
            r.falls[half][PARCEL as usize] = x.round() as u32;
        }
        for way in 0..3 {
            let was = r.clone();
            let x = lab::solve(&format!("tide {way}, hungry"), PLAYS[3].price as f64 * 0.0099, 200.0, 4_000.0, move |x| {
                let mut r = was.clone();
                r.worth[1][way] = x as u32;
                lab::worth(n, move |d| out(&r, way, HUNGRY, 0, d, &mut Silent))
            });
            r.worth[1][way] = x.round() as u32;
        }
        println!("falls {:?}\nworth {:?}", r.falls, r.worth);
    }

    /// What a spin of that kind comes to, the tide and all, by the average of the three.
    fn whole(r: &Rules, play: usize, n: u64) -> f64 {
        let (mut all, r) = (0.0, r.clone());
        let mut sum = Sum::default();
        lab::many(lab::env("T", 8), move |k| {
            let (mut d, mut s, mut kept) = (Quick(k * 7_919 + 3), Sum::default(), 0);
            for i in 0..n {
                let o = round(&r, play, (i % 3) as usize, kept, &mut d);
                kept = o.kept;
                s.add(o.paid);
            }
            s
        }, |s| sum.and(&s));
        all += sum.mean();
        all
    }

    #[test]
    #[ignore]
    fn proof() {
        let r = rules();
        lab::proof(&PLAYS, 3, move |play, way, kept, d| round(&r, play, way, kept, d));
    }

    /// What lies side by side pays for every way through it, from the left; Gary goes for anything, but he's nothing by himself.
    #[test]
    fn side_by_side() {
        // (Nothing of one kind on two reels next to each other.)
        let mut g: Grid = std::array::from_fn(|i| if i / ROWS % 2 == 0 { [LEMON, PEAS, LEMON, PEAS][i % ROWS] } else { [CHIPS, KETCHUP, CHIPS, KETCHUP][i % ROWS] });
        assert!(wins(&PAYS, &g).is_empty());
        for i in [0, 1, ROWS, 2 * ROWS, 2 * ROWS + 1, 2 * ROWS + 2] {
            g[i] = LOBSTER;
        }
        let w = wins(&PAYS, &g);
        assert_eq!((w.len(), w[0].kind, w[0].reels, w[0].ways, w[0].pays), (1, LOBSTER, 3, 6, 6 * PAYS[0][0]));
        g[3 * ROWS + 3] = GARY;
        let w = wins(&PAYS, &g);
        assert_eq!((w[0].reels, w[0].ways, w[0].pays), (4, 6, 6 * PAYS[0][1]));
        assert_eq!(wins(&PAYS, &[GARY; CELLS]).len(), 0);
        g[ROWS] = GARY;
        g[ROWS + 1] = GARY;
        let w = wins(&PAYS, &g);
        assert!(w.iter().any(|w| w.kind == LOBSTER && w.ways == 12) && w.iter().any(|w| w.kind == PEAS && w.reels == 5), "{w:?}");
        assert_eq!([0, 49, 50, 199, 200, 1_000, 10_000].map(which), [0, 0, 1, 1, 2, 3, 3]);
        assert_eq!([0, 13, 14, 33, 34, 59, 60, 900].map(size), [0, 0, 1, 1, 2, 2, 3, 3]);
    }

    /// What's told of a round is all there was: what lies side by side and what he ate come to what was paid; he eats every fish there is, and he's as big as what he's had; at low tide what's left lies there till
    /// he comes, and on the last spin he does.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut eaten, mut seen) = (0u32, [0; 5]);
        for n in 0..6_000u64 {
            let mut d = Quick(n);
            let mut tape = Vec::new();
            let times = SIZES[size(eaten)].1;
            let a = super::play(&RULES, eaten, n % 2 == 1, &mut d, &mut tape);
            let mut paid = a.paid;
            let first = tape.len();
            if n % 20 == 0 {
                paid = out(&RULES, (n / 20 % 3) as usize, [3, 4, 5, HUNGRY][(n / 20 % 4) as usize], a.paid, &mut d, &mut tape);
            }
            let (mut won, mut sum, mut lies, mut last) = (0u64, 0u64, 0u32, (Grid::default(), Worth::default()));
            let (mut over, mut asleep) = (false, false);
            for (i, b) in tape.iter().enumerate() {
                match b {
                    Beat::Stops { grid, worth, held } => {
                        assert_eq!(*held, lies, "{n}: what lay there lies there");
                        assert!((0..CELLS).all(|i| (grid[i] == FISH) == (worth[i] > 0)));
                        assert!((0..COLS).all(|c| grid[c * ROWS..c * ROWS + ROWS].iter().filter(|s| **s == PARCEL).count() < 2));
                        last = (*grid, *worth);
                        if i >= first {
                            lies = (0..CELLS).filter(|i| worth[*i] > 0).fold(0, |m, i| m | 1 << i);
                        }
                    }
                    Beat::Wins { wins: w } => {
                        assert_eq!(*w, wins(&PAYS, &last.0));
                        won += w.iter().map(|w| w.pays as u64).sum::<u64>();
                    }
                    Beat::Eats { from, fish, sum, times: t } => {
                        assert!((0..CELLS).all(|i| (from & 1 << i != 0) == (last.0[i] == GARY) && (fish & 1 << i != 0) == (last.0[i] == FISH)));
                        assert_eq!(*sum, last.1.iter().sum::<u32>());
                        assert!(i >= first || *t == times, "{n}");
                        won += *sum as u64 * *t as u64;
                        lies = 0;
                        seen[0] += 1;
                    }
                    Beat::Fed { grew, sleeps, .. } => {
                        seen[1] += usize::from(*grew);
                        asleep |= *sleeps;
                    }
                    Beat::Over { won: w } => {
                        assert_eq!(*w, won, "{n}");
                        sum += won;
                        won = 0;
                    }
                    Beat::Spin { n: k, of } => over = k == of,
                    Beat::Out { .. } => seen[2] += 1,
                    Beat::More { .. } => seen[3] += 1,
                    Beat::Parcels { at, pays } => {
                        assert_eq!(*pays, if i >= first { 0 } else { [0, 500, 5_000][at.count_ones() as usize - 3] });
                        sum += pays;
                    }
                    _ => {}
                }
            }
            assert_eq!(sum.min(RULES.most), paid, "{n}");
            assert!(tape.len() == first || lies == 0 && over || paid == RULES.most, "{n}: he came on the last one");
            seen[4] += usize::from(asleep);
            assert!(!asleep || a.eaten == 0);
            eaten = a.eaten;
        }
        assert!(seen[0] > 400 && seen[1] > 100 && seen[2] == 300 && seen[3] > 3 && seen[4] > 5, "{seen:?}");
    }

    const PROVED: Proved = Proved("37d9e97fda114903", &[0.99014, 0.99005, 0.99077, 0.98986]);

    #[test]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {SIZES:?} {TIDE:?} {BOUGHT:?} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }
}
