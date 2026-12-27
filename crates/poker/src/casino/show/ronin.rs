//! Neon Ronin (0.18): duels.
//!
//! Five reels of five, and nineteen lines from the left. Where fists land, the Ronin and a stranger face each other on that reel, each with a number on his blade, and it's fifty-fifty who's left standing. The
//! whole reel goes wild with the winner's number on it, and what a line pays is paid that many times over (the numbers of all the reels it goes through, added up). They don't draw for nothing: there's only a
//! duel where it makes a line pay. And the Ronin's number is worth once more for every duel he's won in a row, from one spin to the next and from one day to the next (each bet has its own, and each way to spin), till he loses one.
//!
//! Three gates open the dojo. In there the winner holds his reel for three rounds, and now and then somebody dares him: whoever wins that, what's on his blade goes on top, and it's his for three rounds again.
//! Which of the three halls it is, is theirs to say, and every hall is worth the same.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const COLS: usize = 5;
pub const ROWS: usize = 5;
pub const CELLS: usize = COLS * ROWS;

/// What lies where: column by column, each from its top.
pub type Grid = [u8; CELLS];
/// Some of its places.
pub type Places = u32;
/// What's on each reel that somebody has won, wild from top to bottom (0: nobody has).
pub type Stands = [u32; COLS];

pub const KATANA: u8 = 0;
pub const DRAGON: u8 = 1;
pub const ONI: u8 = 2;
pub const STAR: u8 = 3;
pub const COIN: u8 = 4;
pub const FAN: u8 = 5;
pub const SAKE: u8 = 6;
pub const RAMEN: u8 = 7;
pub const LANTERN: u8 = 8;
/// How many of them pay on a line.
pub const KINDS: usize = 9;
/// It goes for any of those.
pub const BLOSSOM: u8 = 9;
/// Here somebody wants to fight.
pub const FISTS: u8 = 10;
/// Three are the dojo.
pub const GATE: u8 = 11;
const ALL: usize = 12;

/// What three, four and five of each pay on a line, in hundredths of the bet.
pub const PAYS: [[u32; 3]; KINDS] = [[60, 250, 1_000], [40, 150, 600], [30, 110, 400], [22, 75, 260], [18, 60, 200], [14, 35, 110], [14, 32, 95], [12, 28, 80], [12, 25, 70]];

/// The lines: which row each goes through on each reel.
pub const LINES: [[u8; COLS]; 19] = [
    [2, 2, 2, 2, 2],
    [1, 1, 1, 1, 1],
    [3, 3, 3, 3, 3],
    [0, 0, 0, 0, 0],
    [4, 4, 4, 4, 4],
    [0, 1, 2, 1, 0],
    [4, 3, 2, 3, 4],
    [1, 2, 3, 2, 1],
    [3, 2, 1, 2, 3],
    [2, 1, 0, 1, 2],
    [2, 3, 4, 3, 2],
    [0, 1, 1, 1, 0],
    [4, 3, 3, 3, 4],
    [1, 0, 0, 0, 1],
    [3, 4, 4, 4, 3],
    [1, 2, 2, 2, 1],
    [3, 2, 2, 2, 3],
    [2, 1, 1, 1, 2],
    [2, 3, 3, 3, 2],
];

/// How many times over the Ronin's number is worth at the most, however many he's won in a row.
pub const STREAK: u32 = 5;

/// How many times over his number's worth, having won so many in a row.
pub fn sharp(run: u32) -> u32 {
    (run + 1).min(STREAK)
}

/// How many rounds a reel's held in the dojo by whoever wins it.
pub const HOLDS: u32 = 3;

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    pub pays: [[u32; 3]; KINDS],
    /// How often each falls: up here, with an eye for gates, in each of the halls, and in each with two reels won already.
    pub falls: [[u32; ALL]; 8],
    /// The numbers on their blades, and how often (by thousandths): up here, and in each of the halls.
    pub blades: [&'static [(u32, u32)]; 4],
    /// How many rounds each hall has.
    pub rounds: [u32; 3],
    /// How often somebody who has a reel in there is dared, each round (by thousandths), in each of the halls.
    pub dares: [u32; 3],
    /// What four gates pay, and five, in hundredths of the bet.
    pub gates: [u32; 2],
    /// Rounds more, for two gates in there.
    pub again: u32,
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

pub const RULES: Rules = Rules {
    pays: PAYS,
    falls: [
        [3_000, 3_800, 4_600, 6_000, 7_600, 15_000, 16_000, 17_000, 18_000, 1_300, 600, 1_682],
        [3_000, 3_800, 4_600, 6_000, 7_600, 15_000, 16_000, 17_000, 18_000, 1_300, 600, 2_043],
        [3_000, 3_800, 4_600, 6_000, 7_600, 15_000, 16_000, 17_000, 18_000, 1_100, 1_068, 1_500],
        [3_000, 3_800, 4_600, 6_000, 7_600, 15_000, 16_000, 17_000, 18_000, 1_100, 1_125, 1_500],
        [3_000, 3_800, 4_600, 6_000, 7_600, 15_000, 16_000, 17_000, 18_000, 1_100, 1_005, 1_500],
        [3_000, 3_800, 4_600, 6_000, 7_600, 15_000, 16_000, 17_000, 18_000, 1_100, 1_172, 1_500],
        [3_000, 3_800, 4_600, 6_000, 7_600, 15_000, 16_000, 17_000, 18_000, 1_100, 1_070, 1_500],
        [3_000, 3_800, 4_600, 6_000, 7_600, 15_000, 16_000, 17_000, 18_000, 1_100, 668, 1_500],
    ],
    blades: [
        &[(2, 600), (3, 225), (5, 110), (8, 30), (10, 18), (15, 8), (25, 5), (50, 3), (100, 1)],
        &[(1, 640), (2, 260), (3, 80), (5, 20)],
        &[(1, 480), (2, 290), (3, 150), (5, 65), (10, 15)],
        &[(2, 500), (3, 270), (5, 150), (10, 60), (25, 20)],
    ],
    rounds: [12, 9, 7],
    dares: [150, 150, 150],
    gates: [1_000, 10_000],
    again: 2,
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 4] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Night shift", mark: "", says: "Gates come more often: the dojo opens nearly twice as often.", price: 125, spins: true },
    super::Play { name: "The dojo", mark: "", says: "The bonus, right away.", price: 7_000, spins: false },
    super::Play { name: "The dojo, two standing", mark: "x2", says: "The bonus, with two reels won already.", price: 20_000, spins: false },
];

/// A line that pays: which, what of, on so many reels, how many times over, and what that comes to (hundredths of the bet, with that in it).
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
    /// The reels stop, and that's what's there (those that somebody has don't spin; and for how many rounds he has it yet, with this one).
    Stops { grid: Grid, stands: Stands, holds: Stands },
    /// There's something to fight for, on these reels (a bit for each).
    Faces { reels: u8 },
    /// They fight on that one. The Ronin's number and how many times over it's worth, the stranger's, who's left, what's on the reel from now on, and how many he's won in a row now.
    Duel { reel: u8, his: u32, sharp: u32, theirs: u32, wins: bool, now: u32, run: u32 },
    /// The lines that pay.
    Wins { wins: Vec<Win> },
    /// The spin's over, and what it's won.
    Over { won: u64 },
    /// Gates enough, here; and what they pay, if there are more than it takes.
    Gates { at: Places, pays: u64 },
    /// The dojo's open: which hall is to be said. (So many reels are won already as it begins.)
    Dojo { stand: u32 },
    /// Their three rounds are over: these reels are nobody's again.
    Bows { reels: u8 },
    /// In they go: so many rounds, and who stands where.
    In { hall: u8, rounds: u32, stands: Stands },
    /// One of its rounds begins: which, of how many.
    Round { n: u32, of: u32 },
    More { rounds: u32 },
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

fn number(list: &[(u32, u32)], d: &mut impl Draw) -> u32 {
    let mut n = d.below(1_000);
    for (v, w) in list {
        if n < *w {
            return *v;
        }
        n -= w;
    }
    list[list.len() - 1].0
}

/// What a line pays, from the left (its kind, on how many reels, how many times over): the reels that are won go for anything, and so does a blossom. (Nothing but those: it's the best there is.)
fn line(pays: &[[u32; 3]; KINDS], grid: &Grid, stands: &Stands, l: &[u8; COLS]) -> Option<(u8, usize, u32)> {
    let (mut kind, mut reels, mut times) = (None, 0, 0);
    for c in 0..COLS {
        let s = grid[c * ROWS + l[c] as usize];
        if stands[c] > 0 {
            times += stands[c];
        } else if s != BLOSSOM {
            if s as usize >= KINDS || kind.is_some_and(|k| k != s) {
                break;
            }
            kind = Some(s);
        }
        reels += 1;
    }
    let kind = kind.unwrap_or(KATANA);
    (reels >= 3 && pays[kind as usize][reels - 3] > 0).then_some((kind, reels, times.max(1)))
}

/// All the lines that pay.
pub fn wins(pays: &[[u32; 3]; KINDS], grid: &Grid, stands: &Stands) -> Vec<Win> {
    LINES.iter().enumerate().filter_map(|(i, l)| line(pays, grid, stands, l).map(|(kind, reels, times)| Win { line: i as u8, kind, reels: reels as u32, times, pays: pays[kind as usize][reels - 3] * times })).collect()
}

/// A duel, fifty-fifty: the Ronin's number, the stranger's, whether he won it, and what the winner's number comes to. (`run`: how many he's won in a row, and how many then.)
fn duel(blades: &[(u32, u32)], run: &mut u32, d: &mut impl Draw) -> (u32, u32, u32, bool, u32) {
    let (his, theirs, over) = (number(blades, d), number(blades, d), sharp(*run));
    let won = d.below(2) == 0;
    *run = if won { *run + 1 } else { 0 };
    (his, over, theirs, won, if won { his * over } else { theirs })
}

/// How a spin came out.
struct Spun {
    won: u64,
    gates: Places,
}

/// One spin. `stands`: the reels that somebody has, and for how many rounds yet; in the dojo (`stays`) whoever wins one holds it, and there's always something to fight for.
#[allow(clippy::too_many_arguments)]
fn spin(r: &Rules, half: usize, stands: &mut Stands, holds: &mut Stands, stays: Option<u32>, run: &mut u32, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Spun {
    let weights = &r.falls[half];
    let all: u32 = weights.iter().sum();
    // (Each hall has its own blades, whoever stands there.)
    let blades = r.blades[if half < 2 { 0 } else { 1 + (half - 2) % 3 }];
    let mut grid = [LANTERN; CELLS];
    for c in 0..COLS {
        if stands[c] > 0 {
            continue;
        }
        let (mut fists, mut gate) = (false, false);
        for i in c * ROWS..c * ROWS + ROWS {
            let mut s = pick(weights, all, d) as u8;
            // (One of each of those a reel.)
            while s == FISTS && fists || s == GATE && gate {
                s = pick(weights, all, d) as u8;
            }
            fists |= s == FISTS;
            gate |= s == GATE;
            grid[i] = s;
        }
    }
    tape.add(|| Beat::Stops { grid, stands: *stands, holds: *holds });
    let here = |c: usize| grid[c * ROWS..c * ROWS + ROWS].contains(&FISTS);
    let mut now = *stands;
    // Where there's something to fight for: with all of those reels won, a line goes through that one and pays.
    let mut fights = 0u8;
    if (0..COLS).any(|c| stands[c] == 0 && here(c)) {
        let mut could = now;
        (0..COLS).filter(|c| now[*c] == 0 && here(*c)).for_each(|c| could[c] = 1);
        let far = if stays.is_some() { COLS } else { LINES.iter().filter_map(|l| line(&r.pays, &grid, &could, l)).map(|(_, reels, _)| reels).max().unwrap_or(0) };
        fights = (0..far).filter(|c| now[*c] == 0 && here(*c)).fold(0, |m, c| m | 1 << c);
    }
    // (And in there somebody dares those who stand.)
    let mut dared = 0u8;
    if let Some(dares) = stays {
        dared = (0..COLS).filter(|c| stands[*c] > 0 && d.below(1_000) < dares).fold(0, |m, c| m | 1 << c);
    }
    if fights | dared != 0 {
        tape.add(|| Beat::Faces { reels: fights | dared });
        for c in (0..COLS).filter(|c| (fights | dared) & 1 << c != 0) {
            let (his, over, theirs, wins, got) = duel(blades, run, d);
            now[c] += got;
            holds[c] = HOLDS;
            let (n, k) = (now[c], *run);
            tape.add(|| Beat::Duel { reel: c as u8, his, sharp: over, theirs, wins, now: n, run: k });
        }
    }
    let w = wins(&r.pays, &grid, &now);
    let won = w.iter().map(|w| w.pays as u64).sum();
    if !w.is_empty() {
        tape.add(|| Beat::Wins { wins: w });
    }
    let gates = (0..CELLS).filter(|i| grid[*i] == GATE && now[*i / ROWS] == 0).fold(0u32, |m, i| m | 1 << i);
    tape.add(|| Beat::Over { won });
    if stays.is_some() {
        *stands = now;
        // (A round less for everybody who stands.)
        let mut over = 0u8;
        for c in (0..COLS).filter(|c| now[*c] > 0) {
            holds[c] -= 1;
            if holds[c] == 0 {
                stands[c] = 0;
                over |= 1 << c;
            }
        }
        if over != 0 {
            tape.add(|| Beat::Bows { reels: over });
        }
    }
    Spun { won, gates }
}

/// How a spin of the ordinary game has left things.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct After {
    /// Hundredths of the bet so far.
    pub paid: u64,
    /// So many gates (fewer than three: the dojo's shut).
    pub gates: u32,
    /// How many he's won in a row.
    pub run: u32,
}

pub fn play(r: &Rules, run: u32, night: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> After {
    let mut run = run;
    let s = spin(r, usize::from(night), &mut [0; COLS], &mut [0; COLS], None, &mut run, d, tape);
    let (mut paid, mut gates) = (s.won, s.gates.count_ones());
    if gates >= 3 {
        let pays = if gates > 3 { r.gates[gates as usize - 4] as u64 } else { 0 };
        paid += pays;
        tape.add(|| Beat::Gates { at: s.gates, pays });
    }
    if paid >= r.most {
        (paid, gates) = (r.most, 0);
        tape.add(|| Beat::Most);
    }
    if gates >= 3 {
        tape.add(|| Beat::Dojo { stand: begins(gates) });
    }
    After { paid, gates, run }
}

/// How many reels are won already as it begins, for so many gates (or as it was paid for).
pub fn begins(gates: u32) -> u32 {
    if gates == STANDING { 2 } else { 0 }
}

/// In the dojo, in this hall (`way`) of the three; `paid` is what the round's won before it.
pub fn inside(r: &Rules, way: usize, gates: u32, paid: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
    let (mut of, mut paid, mut n, mut run) = (r.rounds[way], paid, 0, 0);
    let (mut stands, mut holds) = ([0; COLS], [0; COLS]);
    for _ in 0..begins(gates) {
        let free: Vec<usize> = (0..COLS).filter(|c| stands[*c] == 0).collect();
        let c = free[d.below(free.len() as u32) as usize];
        (stands[c], holds[c]) = (number(r.blades[1 + way], d), HOLDS);
    }
    let half = if gates == STANDING { 5 } else { 2 } + way;
    tape.add(|| Beat::In { hall: way as u8, rounds: of, stands });
    while n < of {
        n += 1;
        tape.add(|| Beat::Round { n, of });
        let s = spin(r, half, &mut stands, &mut holds, Some(r.dares[way]), &mut run, d, tape);
        paid += s.won;
        if paid >= r.most {
            paid = r.most;
            tape.add(|| Beat::Most);
            break;
        }
        if s.gates.count_ones() >= 2 {
            of += r.again;
            tape.add(|| Beat::Gates { at: s.gates, pays: 0 });
            tape.add(|| Beat::More { rounds: r.again });
        }
    }
    paid
}

/// Gates as the dojo's been paid for, by how it was.
const BOUGHT: [u32; 2] = [3, STANDING];
/// As many as there never are.
const STANDING: u32 = 99;

/// A part of a round: the spin (or none, where the dojo's been paid for); then the dojo, by the hall that was said.
pub(super) fn part(b: &super::Bet, next: Option<(super::Stand, u8)>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> super::Stand {
    let r = &RULES;
    match next {
        None if b.play >= 2 => {
            let with = BOUGHT[(b.play as usize - 2).min(1)];
            tape.add(|| Beat::Dojo { stand: begins(with) });
            super::Stand { paid: 0, asks: 3, with, kept: b.kept, ..Default::default() }
        }
        None => {
            let a = play(r, b.kept as u32, b.play == 1, d, tape);
            super::Stand { paid: a.paid, asks: if a.gates >= 3 { 3 } else { 0 }, with: a.gates, kept: (a.run as u64).min(super::KEPT_MOST), ..Default::default() }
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
                "falls" => r.falls[at[0]] = v.try_into().unwrap(),
                "fall" => r.falls[at[0]][at[1]] = v[0],
                "scale" => r.pays.iter_mut().flatten().for_each(|p| *p = (*p * v[0] + 500) / 1_000),
                "rounds" => r.rounds = v.try_into().unwrap(),
                "dares" => r.dares = v.try_into().unwrap(),
                "blades" => r.blades[at[0]] = lab::pairs(&v),
                "fists" => r.falls[at[0]][FISTS as usize] = v[0],
                _ => panic!("{name}"),
            }
        }
        r
    }

    fn round(r: &Rules, play: usize, way: usize, kept: u64, d: &mut Quick) -> Over {
        if play >= 2 {
            return Over { paid: inside(r, way, BOUGHT[play - 2], 0, d, &mut Silent), kept, bonus: true };
        }
        let a = super::play(r, kept as u32, play == 1, d, &mut Silent);
        let bonus = a.gates >= 3;
        Over { paid: if bonus { inside(r, way, a.gates, a.paid, d, &mut Silent) } else { a.paid }, kept: a.run as u64, bonus }
    }

    /// What each part of it is worth (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 2_000_000), lab::env("T", 8));
        for night in [false, true] {
            #[derive(Default)]
            struct Got {
                all: Sum,
                plain: Sum,
                duels: Sum,
                fists: u64,
                fought: u64,
                runs: [u64; 6],
                gates: [u64; 6],
            }
            let mut g = Got::default();
            lab::many(
                t,
                move |k| {
                    let (r, mut d, mut g, mut run) = (rules(), Quick(k * 7_919 + 17), Got::default(), 0);
                    for _ in 0..n {
                        let mut tape = Vec::new();
                        g.runs[run.min(5) as usize] += 1;
                        let a = super::play(&r, run, night, &mut d, &mut tape);
                        run = a.run;
                        g.all.add(a.paid);
                        g.gates[a.gates.min(5) as usize] += 1;
                        let fought = tape.iter().any(|b| matches!(b, Beat::Duel { .. }));
                        if fought { g.duels.add(a.paid) } else { g.plain.add(a.paid) }
                        for b in &tape {
                            match b {
                                Beat::Stops { grid, .. } => g.fists += grid.iter().filter(|s| **s == FISTS).count() as u64,
                                Beat::Duel { .. } => g.fought += 1,
                                _ => {}
                            }
                        }
                    }
                    g
                },
                |a| {
                    g.all.and(&a.all);
                    g.plain.and(&a.plain);
                    g.duels.and(&a.duels);
                    g.fists += a.fists;
                    g.fought += a.fought;
                    for (x, y) in g.runs.iter_mut().zip(a.runs).chain(g.gates.iter_mut().zip(a.gates)) {
                        *x += y;
                    }
                },
            );
            let all = g.all.n as f64;
            g.all.says(if night { "night shift" } else { "the ordinary game" });
            println!("  without a duel {:.4}; with {:.4} (1 in {:.1}, {:.2} each); fists 1 in {:.1}, {:.0}% of them fight; in a row {}", g.plain.paid / all, g.duels.paid / all, all / g.duels.n.max(1) as f64, g.duels.mean(), all / g.fists.max(1) as f64, g.fought as f64 / g.fists.max(1) as f64 * 100.0, g.runs.map(|s| format!("{:.1}%", s as f64 / all * 100.0)).join(" "));
            let often: Vec<f64> = (3..6).map(|m| g.gates[m] as f64 / all).collect();
            println!("  the dojo 1 in {:.1}", 1.0 / often.iter().sum::<f64>());
            for way in 0..3 {
                let mut worth = g.all.mean();
                for (i, gates) in [3u32, 4, 5, STANDING].into_iter().enumerate() {
                    if night && gates == STANDING {
                        continue;
                    }
                    let mut s = Sum::default();
                    let m = n / if i == 0 { 20 } else { 100 };
                    lab::many(t, move |k| {
                        let (r, mut d, mut s) = (rules(), Quick(k * 104_729 + 5 + way as u64 + i as u64 * 77), Sum::default());
                        (0..m).for_each(|_| s.add(inside(&r, way, gates, 0, &mut d, &mut Silent)));
                        s
                    }, |a| s.and(&a));
                    worth += often.get(i).filter(|_| gates != STANDING).copied().unwrap_or(0.0) * s.mean();
                    if i == 0 {
                        s.says(&format!("way {way}"));
                        println!("    under {}", s.low());
                    } else {
                        println!("    {gates} gates: {:.2} ±{:.2}", s.mean(), s.err());
                    }
                }
                println!("    all of it: {worth:.4}{}", if night { format!(" for 1.25: {:.4}", worth / 1.25) } else { String::new() });
            }
        }
    }

    /// The numbers it's to have (`N` rounds of each on each of `T` threads), one after another: the fists in each of the halls, the gates, and the fists where two stand already.
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 20_000), rules());
        let fists = |r: &Rules, half: usize, way: usize, with: u32, price: u64| {
            let was = r.clone();
            lab::solve(&format!("hall {way}, {with} gates, fists"), price as f64 * 0.0099, 20.0, 1_200.0, move |x| {
                let mut r = was.clone();
                r.falls[half][FISTS as usize] = x as u32;
                lab::worth(n, move |d| inside(&r, way, with, 0, d, &mut Silent))
            }).round() as u32
        };
        // (What there is without the dojo: 62 of every 100.)
        let was = r.clone();
        let x = lab::solve("fists", 0.62, 200.0, 1_500.0, move |x| {
            let mut r = was.clone();
            r.falls[0][FISTS as usize] = x as u32;
            alone(&r, n * 40)
        });
        (r.falls[0][FISTS as usize], r.falls[1][FISTS as usize]) = (x.round() as u32, x.round() as u32);
        for way in 0..3 {
            r.falls[2 + way][FISTS as usize] = fists(&r, 2 + way, way, 3, PLAYS[2].price);
        }
        for night in [false, true] {
            let (was, half) = (r.clone(), usize::from(night));
            let x = lab::solve(&format!("gates, night {night}"), PLAYS[half].price as f64 * 0.0099, 500.0, 6_000.0, move |x| {
                let mut r = was.clone();
                r.falls[half][GATE as usize] = x as u32;
                whole(&r, half, n * 40)
            });
            r.falls[half][GATE as usize] = x.round() as u32;
        }
        for way in 0..3 {
            r.falls[5 + way][FISTS as usize] = fists(&r, 5 + way, way, STANDING, PLAYS[3].price);
        }
        println!("falls {:?}", r.falls);
    }

    /// What a spin comes to by itself.
    fn alone(r: &Rules, n: u64) -> f64 {
        let (mut sum, r) = (Sum::default(), r.clone());
        lab::many(lab::env("T", 8), move |k| {
            let (mut d, mut s, mut run) = (Quick(k * 7_919 + 3), Sum::default(), 0);
            for _ in 0..n {
                let a = super::play(&r, run, false, &mut d, &mut Silent);
                run = a.run;
                s.add(a.paid);
            }
            s
        }, |s| sum.and(&s));
        sum.mean()
    }

    /// What a spin of that kind comes to, the dojo and all, by the average of the three.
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

    /// A line pays from the left, as far as it's the same; a blossom goes for anything, and so does a reel that's won, with what's on it.
    #[test]
    fn a_line_from_the_left() {
        // (Nothing of one kind on two reels next to each other.)
        let bare: Grid = std::array::from_fn(|i| if i / ROWS % 2 == 0 { [FAN, SAKE, FAN, SAKE, FAN][i % ROWS] } else { [RAMEN, LANTERN, RAMEN, LANTERN, RAMEN][i % ROWS] });
        let none = [0; COLS];
        assert!(wins(&PAYS, &bare, &none).is_empty());
        let mut g = bare;
        for c in 0..3 {
            g[c * ROWS + 2] = ONI;
        }
        assert_eq!(wins(&PAYS, &g, &none), [Win { line: 0, kind: ONI, reels: 3, times: 1, pays: PAYS[ONI as usize][0] }]);
        g[3 * ROWS + 2] = BLOSSOM;
        assert_eq!(wins(&PAYS, &g, &none)[0].pays, PAYS[ONI as usize][1]);
        // (On the third and the fifth: what's on both goes together.)
        let w = wins(&PAYS, &g, &[0, 0, 4, 0, 6]);
        assert!(w.contains(&Win { line: 0, kind: ONI, reels: 5, times: 10, pays: PAYS[ONI as usize][2] * 10 }), "{w:?}");
        // Nothing but wild ones is the best there is, on all of them.
        assert!(wins(&PAYS, &bare, &[1; COLS]).iter().all(|w| w.kind == KATANA && w.reels == 5 && w.times == 5) && wins(&PAYS, &bare, &[1; COLS]).len() == LINES.len());
        // Fists and gates are nothing on a line.
        let mut g = bare;
        (0..3).for_each(|c| g[c * ROWS] = GATE);
        assert!(wins(&PAYS, &g, &none).is_empty());
        assert!(LINES.iter().all(|l| l.iter().all(|r| (*r as usize) < ROWS)));
        assert_eq!([0, 1, 3, 4, 5, 90].map(sharp), [1, 2, 4, 5, 5, 5]);
    }

    /// What's told of a round is all there was: nobody fights for nothing, the winner's number is on the reel, the Ronin's counts for as many as he's won in a row, and what the lines pay is what was paid.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut run, mut seen) = (0u32, [0; 6]);
        for n in 0..6_000u64 {
            let mut d = Quick(n);
            let mut tape = Vec::new();
            let was = run;
            let a = super::play(&RULES, run, n % 2 == 1, &mut d, &mut tape);
            let mut paid = a.paid;
            let first = tape.len();
            if n % 20 == 0 {
                paid = inside(&RULES, (n / 20 % 3) as usize, [3, 4, 5, STANDING][(n / 20 % 4) as usize], a.paid, &mut d, &mut tape);
            }
            let (mut won, mut sum, mut grid, mut now, mut row, mut due) = (0u64, 0u64, Grid::default(), [0; COLS], was, 0u8);
            let (mut stands, mut holds) = ([0; COLS], [0; COLS]);
            for (i, b) in tape.iter().enumerate() {
                let inside = i >= first;
                match b {
                    Beat::Stops { grid: g, stands: s, holds: h } => {
                        assert_eq!((*s, *h), if inside { (stands, holds) } else { ([0; COLS], [0; COLS]) }, "{n}: who had a reel has it");
                        assert!((0..COLS).all(|c| [FISTS, GATE].iter().all(|k| g[c * ROWS..c * ROWS + ROWS].iter().filter(|s| *s == k).count() < 2)));
                        (grid, now) = (*g, *s);
                    }
                    Beat::Faces { reels } => {
                        due = *reels;
                        assert!(due != 0 && (0..COLS).filter(|c| due & 1 << c != 0).all(|c| now[c] > 0 && inside || grid[c * ROWS..c * ROWS + ROWS].contains(&FISTS)));
                    }
                    Beat::Duel { reel, his, sharp: over, theirs, wins, now: on, run } => {
                        assert!(due & 1 << reel != 0);
                        due &= !(1 << reel);
                        assert_eq!(*over, sharp(row));
                        row = if *wins { row + 1 } else { 0 };
                        assert_eq!(*run, row);
                        now[*reel as usize] += if *wins { his * over } else { *theirs };
                        assert_eq!(*on, now[*reel as usize]);
                        holds[*reel as usize] = HOLDS;
                        seen[usize::from(*wins)] += 1;
                    }
                    Beat::Wins { wins: w } => {
                        assert_eq!(*w, wins(&PAYS, &grid, &now));
                        won += w.iter().map(|w| w.pays as u64).sum::<u64>();
                    }
                    Beat::Over { won: w } => {
                        assert_eq!(*w, won, "{n}");
                        assert_eq!(due, 0, "{n}: everybody who faced somebody fought");
                        // (Nobody fought for nothing.)
                        assert!(inside || won > 0 || now == [0; COLS], "{n}");
                        sum += won;
                        won = 0;
                        if inside {
                            stands = now;
                            (0..COLS).filter(|c| now[*c] > 0).for_each(|c| holds[c] -= 1);
                        } else {
                            holds = [0; COLS];
                        }
                    }
                    Beat::Bows { reels } => {
                        assert!(inside && (0..COLS).all(|c| (reels & 1 << c != 0) == (stands[c] > 0 && holds[c] == 0)), "{n}");
                        (0..COLS).filter(|c| reels & 1 << c != 0).for_each(|c| stands[c] = 0);
                    }
                    Beat::In { stands: s, rounds, hall } => {
                        assert_eq!((*rounds, s.iter().filter(|x| **x > 0).count() as u32), (RULES.rounds[*hall as usize], begins([3, 4, 5, STANDING][(n / 20 % 4) as usize])));
                        (stands, holds, row) = (*s, s.map(|x| if x > 0 { HOLDS } else { 0 }), 0);
                        seen[2] += 1;
                    }
                    Beat::More { .. } => seen[3] += 1,
                    Beat::Gates { at, pays } => {
                        assert_eq!(*pays, if inside { 0 } else { [0, 1_000, 10_000][at.count_ones() as usize - 3] });
                        sum += pays;
                    }
                    Beat::Most => seen[4] += 1,
                    _ => {}
                }
            }
            assert_eq!(sum.min(RULES.most), paid, "{n}");
            seen[5] += usize::from(a.run > 2);
            run = a.run;
        }
        let duels = seen[0] + seen[1];
        assert!(duels > 1_000 && (seen[1] as f64 / duels as f64 - 0.5).abs() < 0.04 && seen[2] == 300 && seen[3] > 10 && seen[5] > 5, "{seen:?}");
    }

    const PROVED: Proved = Proved("", &[0.99, 0.99, 0.99, 0.99]);

    #[test]
    #[ignore = "its numbers are still being turned"]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {LINES:?} {STREAK:?} {HOLDS:?} {BOUGHT:?} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }
}
