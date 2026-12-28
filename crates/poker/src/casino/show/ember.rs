//! Ember Dragon (0.18): he's learning to count, and every number he finds is that many embers.
//!
//! Six reels of five. Three alike or more side by side in a row pay, wherever they begin. Now and then there's a chip among them with a number on it, from one to nine. He looks for the next one: when
//! it's there he counts it and spits that many embers, the first where the chip lay and the others anywhere. Embers go for anything. All the rest falls again around them, for nothing, and maybe the
//! number after that is there.
//!
//! How far he's counted stays, from one spin to the next and from one day to the next (each bet has its own, and each way to spin), and he's bigger with each of them. He can get to nine. Then he begins
//! again with one.
//!
//! Three bells are feeding time: he climbs into the reels himself. He's as wild as his embers, he hops to the next number wherever it is, and it's still warm where he sat. Each one makes him bigger and is
//! a spin more, and at nine he fills the whole hearth, and everything pays twice as much from then on. How far he's counted already as he begins is theirs to say: not at all, and he has the most spins, or
//! a good way, and he has the fewest. Whichever it is, it's worth the same. And in the middle of the night he takes any chip he finds, whatever's on it.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const REELS: usize = 6;
pub const ROWS: usize = 5;
pub const CELLS: usize = REELS * ROWS;

/// What's in each place, the first reel's first.
pub type Grid = [u8; CELLS];
/// Which places: a bit each.
pub type Places = u32;

pub const BELLOWS: u8 = 0;
pub const ABACUS: u8 = 1;
pub const LEDGER: u8 = 2;
pub const KETTLE: u8 = 3;
pub const TEACUP: u8 = 4;
pub const SOCK: u8 = 5;
pub const MARSHMALLOW: u8 = 6;
/// How many kinds there are that pay.
pub const KINDS: usize = 7;
/// Three of them are feeding time.
pub const BELL: u8 = 8;
/// It goes for anything that pays.
pub const EMBER: u8 = 9;
/// A chip has its number on top of this (from one to nine).
pub const CHIP: u8 = 10;
/// There's nothing there yet.
pub const NONE: u8 = u8::MAX;

/// He can get to nine.
pub const NINE: u8 = 9;
/// So many side by side pay.
pub const LEAST: usize = 3;
/// So many bells.
pub const BELLS: u32 = 3;
/// How big he is in the reels, so many places each way, when he's counted so far (from none to eight).
pub const BIG: [usize; NINE as usize] = [1, 1, 2, 2, 3, 3, 4, 4, 5];
/// Where he begins when nobody's told him where: in the middle of the hearth.
pub const MIDDLE: (usize, usize) = (2, 2);

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    /// What three, four, five and six of the cheapest kind side by side pay, in hundredths of the bet.
    pub by: [u32; REELS - LEAST + 1],
    /// How much more each kind's worth than that, in tenths.
    pub worth: [u32; KINDS],
    /// What nothing but embers pays.
    pub full: u32,
    /// How often each kind falls somewhere, of all of them together.
    pub falls: [u32; KINDS],
    /// How often there's a chip somewhere, in every 100,000 places (each number as often as another).
    pub chips: u32,
    /// How often there's a bell somewhere, in every 100,000 places: as it's played, and with the table laid.
    pub bells: [u32; 2],
    /// How he can begin at feeding time.
    pub ways: [Way; 3],
    /// For how many spins the nine embers burn that are bought, and how often there's a chip somewhere then, in every 100,000 places.
    pub burns: [u32; 2],
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

/// How he begins at feeding time.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    /// How far he's counted already.
    pub counted: u8,
    /// For how many spins: at feeding time, and in the middle of the night.
    pub spins: [u32; 2],
    /// How often there's a chip somewhere, in every 100,000 places: at feeding time, and in the middle of the night.
    pub chips: [u32; 2],
}

pub const RULES: Rules = Rules {
    by: [27, 54, 113, 235],
    worth: [40, 30, 24, 18, 14, 12, 10],
    full: 10_000,
    falls: [8, 11, 13, 15, 17, 18, 18],
    chips: 5_500,
    bells: [898, 483],
    ways: [
        Way { counted: 0, spins: [7, 6], chips: [12_783, 2_755] },
        Way { counted: 2, spins: [5, 5], chips: [13_862, 2_916] },
        Way { counted: 4, spins: [4, 4], chips: [14_295, 3_162] },
    ],
    burns: [3, 7_060],
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 5] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Table's laid", mark: "", says: "One of the three bells is there before every spin.", price: 150, spins: true },
    super::Play { name: "Nine!", mark: "", says: "Nine embers right away, and they burn for three spins.", price: 1_200, spins: false },
    super::Play { name: "Feeding time", mark: "", says: "He climbs into the reels, and grows with every number he finds.", price: 7_500, spins: false },
    super::Play { name: "Midnight snack", mark: "HOT", says: "Feeding time, and he eats every chip there is, whatever's on it.", price: 20_000, spins: false },
];

const LAID: usize = 1;
const THROWN: usize = 2;
const FEEDING: usize = 3;
const NIGHT: usize = 4;

/// Something that pays: what it is, where, how many of it, and what for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Win {
    pub kind: u8,
    /// Its first place (the others lie to the right of it).
    pub at: u8,
    pub n: u8,
    pub pays: u64,
}

impl Win {
    /// Where it lies.
    pub fn places(&self) -> Places {
        if self.kind == EMBER { (1 << CELLS) - 1 } else { (0..self.n as usize).fold(0, |m, i| m | 1 << (self.at as usize + i * ROWS)) }
    }
}

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// The table's laid: a bell is there already.
    Laid { at: u8 },
    /// It all falls: what's in every place now. (Embers and bells that were there stay.)
    Reels { grid: Grid },
    /// He's found the next number and counts it: that many embers, there, one after the other (the first where the chip lay).
    Counts { n: u8, embers: Vec<u8> },
    /// Nine of them for nothing found (they've been paid for), one after the other: where they come down. They burn for so many spins.
    Nine { embers: Vec<u8>, spins: u32 },
    /// What pays in there (each `times` over), and what it's all come to.
    Wins { wins: Vec<Win>, times: u64, paid: u64 },
    /// The spin's over, and what it's won.
    Over { paid: u64 },
    /// It's feeding time (or the middle of the night). How he begins is to be said.
    Bells { night: bool, more: u32 },
    /// He climbs in, for so many spins, and sits there: how far he's counted, his first place (up and to the left).
    Begins { way: u8, night: bool, spins: u32, counted: u8, at: u8 },
    /// A spin of feeding time, or one that those nine burn for: so many are left after it.
    Turn { left: u32 },
    /// He hops to that number, and sits there now (he's as big as [`BIG`] says); so many spins are left.
    Hops { n: u8, chip: u8, at: u8, left: u32 },
    /// That was nine: he fills the whole hearth, and after this spin he's as small as ever, sits there, and everything pays so many times over.
    Fills { times: u64, at: u8, left: u32 },
    /// It pays the most there is.
    Most,
}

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
fn any(m: Places, d: &mut impl Draw) -> usize {
    let (mut m, mut k) = (m, d.below(m.count_ones()));
    while k > 0 {
        m &= m - 1;
        k -= 1;
    }
    m.trailing_zeros() as usize
}

/// What so many of a kind side by side pay, in hundredths of the bet.
pub fn worth(r: &Rules, kind: u8, n: usize) -> u64 {
    match n.checked_sub(LEAST) {
        Some(i) => (r.by[i.min(REELS - LEAST)] as u64 * r.worth[kind as usize] as u64 + 5) / 10,
        None => 0,
    }
}

/// What pays along a row: each kind that lies there three times or more side by side, embers with it, is told to `f` (which, from the how manieth, how many). Embers by themselves, with nothing beside
/// them that pays, are as good as the dearest.
fn line(at: impl Fn(usize) -> u8, mut f: impl FnMut(u8, usize, usize)) {
    let (n, mut i) = (REELS, 0);
    while i < n {
        // From here on, as far as there's one kind and embers.
        let (mut kind, mut j, mut embers) = (NONE, i, 0);
        while j < n {
            match at(j) {
                EMBER => embers += 1,
                k if (k as usize) < KINDS && (kind == NONE || kind == k) => {
                    kind = k;
                    embers = 0;
                }
                _ => break,
            }
            j += 1;
        }
        if j - i >= LEAST {
            if kind != NONE {
                f(kind, i, j - i);
            } else if i == 0 || (at(i - 1) as usize) >= KINDS {
                f(BELLOWS, i, j - i);
            }
        }
        // (The embers it ends with are the next one's too: but then only with something of its own behind them.)
        i = if j == n {
            n
        } else if (at(j) as usize) < KINDS && kind != NONE {
            j - embers
        } else {
            j + 1
        };
    }
}

/// What pays in there, the dearest last. (Nothing but embers is one thing by itself.)
pub fn wins(r: &Rules, grid: &Grid) -> Vec<Win> {
    let mut all = Vec::new();
    if grid.iter().all(|what| *what == EMBER) {
        return vec![Win { kind: EMBER, at: 0, n: CELLS as u8, pays: r.full as u64 }];
    }
    runs(grid, |kind, at, n| all.push(Win { kind, at: at as u8, n: n as u8, pays: worth(r, kind, n) }));
    all.sort_by_key(|w| (w.pays, std::cmp::Reverse(w.kind)));
    all
}

/// Everything that pays in there: which, its first place, how many.
fn runs(grid: &Grid, mut f: impl FnMut(u8, usize, usize)) {
    for row in 0..ROWS {
        line(|i| grid[i * ROWS + row], |k, i, n| f(k, i * ROWS + row, n));
    }
}

/// The places he sits on, as big as that, from there.
pub fn sits(at: usize, big: usize) -> Places {
    let (reel, row) = (at / ROWS, at % ROWS);
    (0..big * big).fold(0, |m, i| m | 1 << ((reel + i / big) * ROWS + row + i % big))
}

/// Where he sits, as big as that, with that place in his middle: as far as the hearth's walls let him.
pub fn over(place: usize, big: usize) -> usize {
    let (reel, row) = (place / ROWS, place % ROWS);
    reel.saturating_sub((big - 1) / 2).min(REELS - big) * ROWS + row.saturating_sub((big - 1) / 2).min(ROWS - big)
}

/// What's under way.
struct Work<'a> {
    r: &'a Rules,
    grid: Grid,
    /// How far he's counted: from none to eight.
    counted: u8,
    /// How many times over everything pays.
    times: u64,
    /// What's been paid, in hundredths of the bet.
    paid: u64,
}

impl<'a> Work<'a> {
    fn new(r: &'a Rules, counted: u8, paid: u64) -> Self {
        Work { r, grid: [NONE; CELLS], counted, times: 1, paid }
    }

    /// All that's neither an ember nor a bell falls anew.
    fn falls<B: Tape<Beat>>(&mut self, chips: u32, bells: u32, d: &mut impl Draw, tape: &mut B) {
        for what in self.grid.iter_mut().filter(|what| **what != EMBER && **what != BELL) {
            let n = d.below(100_000);
            *what = if n < chips {
                CHIP + 1 + d.below(NINE as u32) as u8
            } else if n < chips + bells {
                BELL
            } else {
                pick(&self.r.falls, d) as u8
            };
        }
        let grid = self.grid;
        tape.add(|| Beat::Reels { grid });
    }

    /// So many embers more, anywhere there's none yet, nor a chip or a bell: where they come down, one after the other.
    fn spits(&mut self, n: u8, d: &mut impl Draw) -> Vec<u8> {
        let mut bare = (0..CELLS).filter(|i| (self.grid[*i] as usize) < KINDS || self.grid[*i] == NONE).fold(0, |m: Places, i| m | 1 << i);
        let mut at = Vec::with_capacity(NINE as usize);
        for _ in 0..n.min(bare.count_ones() as u8) {
            let i = any(bare, d);
            bare &= !(1 << i);
            self.grid[i] = EMBER;
            at.push(i as u8);
        }
        at
    }

    /// He counts on, for as long as the next number's there. Whether he's found any.
    fn counts<B: Tape<Beat>>(&mut self, d: &mut impl Draw, tape: &mut B) -> bool {
        let mut any = false;
        while let Some(at) = self.grid.iter().position(|what| *what == CHIP + self.counted + 1) {
            any = true;
            let n = self.counted + 1;
            self.counted = n % NINE;
            self.grid[at] = EMBER;
            let mut embers = self.spits(n - 1, d);
            embers.insert(0, at as u8);
            tape.add(|| Beat::Counts { n, embers });
        }
        any
    }

    /// Those places are embers.
    fn glows(&mut self, m: Places) {
        (0..CELLS).filter(|i| m >> i & 1 != 0).for_each(|i| self.grid[i] = EMBER);
    }

    /// What's there is paid.
    fn pays<B: Tape<Beat>>(&mut self, tape: &mut B) {
        let mut won = 0;
        if self.grid.iter().all(|what| *what == EMBER) {
            won = self.r.full as u64;
        } else {
            runs(&self.grid, |kind, _, n| won += worth(self.r, kind, n));
        }
        if won > 0 {
            self.paid += (won * self.times).min(self.r.most.saturating_sub(self.paid));
            let (times, paid) = (self.times, self.paid);
            tape.add(|| Beat::Wins { wins: wins(self.r, &self.grid), times, paid });
        }
    }
}

/// A spin: what it's paid, how far he's counted after it, and how many bells there are.
fn spin<B: Tape<Beat>>(r: &Rules, play: usize, kept: u64, d: &mut impl Draw, tape: &mut B) -> (u64, u64, u32) {
    // (Nine embers for a price are reels of their own: he begins again with one there, and how far he's counted where it's spun stays as it is.)
    let mut w = Work::new(r, if play == THROWN { 0 } else { kept.min(NINE as u64 - 1) as u8 }, 0);
    if play == LAID {
        let at = d.below(CELLS as u32) as u8;
        w.grid[at as usize] = BELL;
        tape.add(|| Beat::Laid { at });
    }
    // How many spins there are after this one.
    let mut left = 0;
    if play == THROWN {
        let (embers, spins) = (w.spits(NINE, d), r.burns[0]);
        tape.add(|| Beat::Nine { embers, spins });
        left = spins - 1;
        tape.add(|| Beat::Turn { left });
    }
    let (chips, bells) = if play == THROWN { (r.burns[1], 0) } else { (r.chips, r.bells[usize::from(play == LAID)]) };
    loop {
        // (What's there pays before he counts on: his embers pay when all the rest has fallen around them.)
        w.falls(chips, bells, d, tape);
        w.pays(tape);
        if w.paid >= r.most {
            break;
        }
        if !w.counts(d, tape) {
            if left == 0 {
                break;
            }
            left -= 1;
            tape.add(|| Beat::Turn { left });
        }
    }
    let paid = w.paid;
    tape.add(|| Beat::Over { paid });
    (paid, if play == THROWN { kept } else { w.counted as u64 }, w.grid.iter().filter(|what| **what == BELL).count() as u32)
}

/// Feeding time, from his climbing in to its last spin: what it's all paid.
fn feeding<B: Tape<Beat>>(r: &Rules, way: usize, night: bool, more: u32, paid: u64, d: &mut impl Draw, tape: &mut B) -> u64 {
    let (way, big) = (way.min(2), usize::from(night));
    let Way { counted, spins, chips } = r.ways[way];
    let mut w = Work::new(r, counted, paid);
    let mut left = spins[big] + more;
    let mut at = over(MIDDLE.0 * ROWS + MIDDLE.1, BIG[counted as usize]);
    tape.add(|| Beat::Begins { way: way as u8, night, spins: left, counted, at: at as u8 });
    while left > 0 && w.paid < r.most {
        left -= 1;
        tape.add(|| Beat::Turn { left });
        w.grid = [NONE; CELLS];
        let mut warm = sits(at, BIG[w.counted as usize]);
        w.glows(warm);
        w.falls(chips[big], 0, d, tape);
        // (What's on the chips he can still see with his belly over them.)
        let board = w.grid;
        let (mut eaten, mut times) = (0 as Places, w.times);
        loop {
            let next = w.counted + 1;
            let Some(chip) = (0..CELLS).find(|i| eaten >> i & 1 == 0 && board[*i] > CHIP && (night || board[*i] == CHIP + next)) else { break };
            eaten |= 1 << chip;
            left += 1;
            w.counted = next;
            if next == NINE {
                w.counted = 0;
                warm = (1 << CELLS) - 1;
                times *= 2;
                at = over(MIDDLE.0 * ROWS + MIDDLE.1, 1);
                tape.add(|| Beat::Hops { n: next, chip: chip as u8, at: at as u8, left });
                tape.add(|| Beat::Fills { times, at: at as u8, left });
            } else {
                at = over(chip, BIG[next as usize]);
                warm |= sits(at, BIG[next as usize]);
                tape.add(|| Beat::Hops { n: next, chip: chip as u8, at: at as u8, left });
            }
        }
        w.glows(warm);
        w.pays(tape);
        w.times = times;
    }
    if w.paid >= r.most {
        tape.add(|| Beat::Most);
    }
    w.paid
}

/// A round as it begins: a spin, nine embers at once, or feeding time bought.
pub fn starts<B: Tape<Beat>>(r: &Rules, play: usize, kept: u64, d: &mut impl Draw, tape: &mut B) -> super::Stand {
    if play >= FEEDING {
        let night = play == NIGHT;
        tape.add(|| Beat::Bells { night, more: 0 });
        return super::Stand { asks: 3, with: u32::from(night), kept, ..Default::default() };
    }
    let (paid, kept, bells) = spin(r, play, kept, d, tape);
    let more = bells.saturating_sub(BELLS);
    if bells >= BELLS {
        tape.add(|| Beat::Bells { night: false, more });
    }
    super::Stand { paid, asks: if bells >= BELLS { 3 } else { 0 }, with: more << 1, kept, ..Default::default() }
}

/// And how it goes on.
pub fn goes_on<B: Tape<Beat>>(r: &Rules, was: super::Stand, way: u8, d: &mut impl Draw, tape: &mut B) -> super::Stand {
    super::Stand { paid: feeding(r, way as usize, was.with & 1 != 0, was.with >> 1, was.paid, d, tape), asks: 0, with: 0, ..was }
}

/// Its part of a round ([`super::part`]).
pub fn part<B: Tape<Beat>>(b: &super::Bet, next: Option<(super::Stand, u8)>, d: &mut impl Draw, tape: &mut B) -> super::Stand {
    match next {
        None => starts(&RULES, b.play as usize, b.kept, d, tape),
        Some((was, way)) => goes_on(&RULES, was, way, d, tape),
    }
}

#[cfg(test)]
mod tests {
    use super::super::lab::{self, Over, Proved, Quick, Sum};
    use super::super::Silent;
    use super::*;

    /// The rules, with what `SET` changes of them.
    fn rules() -> Rules {
        let mut r = RULES;
        for (name, at, v) in lab::set() {
            match name.as_str() {
                "by" => r.by = v.try_into().unwrap(),
                "scale" => r.by.iter_mut().for_each(|p| *p = (*p * v[0] + 500) / 1_000),
                "worth" => r.worth = v.try_into().unwrap(),
                "full" => r.full = v[0],
                "falls" => r.falls = v.try_into().unwrap(),
                "chips" => r.chips = v[0],
                "bells" => r.bells = v.try_into().unwrap(),
                "ways" => r.ways[at[0]] = Way { counted: v[0] as u8, spins: [v[1], v[2]], chips: [v[3], v[4]] },
                "burns" => r.burns = v.try_into().unwrap(),
                "only" => {}
                _ => panic!("{name}"),
            }
        }
        r
    }

    fn round(r: &Rules, play: usize, way: usize, kept: u64, d: &mut Quick) -> Over {
        let mut s = starts(r, play, kept, d, &mut Silent);
        let bonus = s.asks > 0;
        if bonus {
            s = goes_on(r, s, way as u8, d, &mut Silent);
        }
        Over { paid: s.paid, kept: s.kept, bonus }
    }

    /// What each way is to have in it, so that it's worth its price (`only`: 1 feeding time and the middle of the night, 2 the nine embers, 4 what's spun).
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 100_000), rules());
        let what = lab::set().iter().find(|s| s.0 == "only").map_or(7, |s| s.2[0]);
        let price = |play: usize| PLAYS[play].price as f64 * 0.0099;
        if what & 1 != 0 {
            for big in [false, true] {
                for way in 0..3 {
                    let (was, x) = (r.clone(), r.ways[way].chips[usize::from(big)] as f64);
                    let x = lab::near(&format!("way {way}{}", if big { " at midnight" } else { "" }), price(if big { NIGHT } else { FEEDING }), x, x * 0.04, n * 4, move |x, d| {
                        let mut r = was.clone();
                        r.ways[way].chips[usize::from(big)] = x as u32;
                        feeding(&r, way, big, 0, 0, d, &mut Silent)
                    });
                    r.ways[way].chips[usize::from(big)] = x.round() as u32;
                }
            }
        }
        if what & 2 != 0 {
            let (was, x) = (r.clone(), r.burns[1] as f64);
            let x = lab::near("nine embers", price(THROWN), x, x * 0.10, n * 10, move |x, d| {
                let mut r = was.clone();
                r.burns[1] = x as u32;
                starts(&r, THROWN, 0, d, &mut Silent).paid
            });
            r.burns[1] = x.round() as u32;
        }
        if what & 4 != 0 {
            // (Both bells: how often feeding time comes, as each is spun. What it's worth then is what it's sold for.)
            for play in [0, LAID] {
                let (was, x) = (r.clone(), r.bells[play] as f64);
                let x = lab::near(PLAYS[play].name, price(play), x, x * 0.10, n * 40, move |x, d| {
                    let mut r = was.clone();
                    r.bells[play] = x as u32;
                    // (A few spins, one after another, as he's counted then.)
                    let (mut kept, mut all) = (d.below(NINE as u32) as u64, 0);
                    for _ in 0..8 {
                        let (paid, on, bells) = spin(&r, play, kept, d, &mut Silent);
                        all += paid + if bells >= BELLS { (PLAYS[FEEDING].price as u64 * 99 + 50) / 100 } else { 0 };
                        kept = on;
                    }
                    all / 8
                });
                r.bells[play] = x.round() as u32;
            }
        }
        println!("bells {:?} burns {:?}\nways {:?}", r.bells, r.burns, r.ways);
    }

    /// (Out of 320 million rounds each for the two that are spun, and eight million for each of the others.)
    const PROVED: Proved = Proved("c3b596424b17231f", &[0.98989, 0.98857, 0.98987, 0.99063, 0.98944]);

    #[test]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }

    #[test]
    #[ignore]
    fn proof() {
        let r = rules();
        lab::proof(&PLAYS, 3, move |play, way, kept, d| round(&r, play, way, kept, d));
    }

    /// What each part of it is worth, and how it goes (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 1_000_000), lab::env("T", 8));
        let r = rules();
        for (play, name) in [(0, "as it's played"), (LAID, "with the table laid"), (THROWN, "nine thrown")] {
            #[derive(Default, Clone)]
            struct Got {
                whole: Sum,
                /// No number found; so many found and no nine; nine among them.
                plain: Sum,
                counts: Sum,
                nine: Sum,
                /// How many numbers, how many nines, how many results, how many with bells (1, 2, 3 and more).
                n: f64,
                nines: f64,
                goes: f64,
                bells: [f64; 4],
                burnt: f64,
                /// What each result of a round pays, by which it is.
                each: [f64; 8],
                long: [f64; 8],
            }
            let (mut g, rr) = (Got::default(), r.clone());
            lab::many(
                t,
                move |k| {
                    let (mut d, mut g, mut kept) = (Quick(k * 7_919 + 17), Got::default(), 0);
                    for _ in 0..n {
                        let mut tape = Vec::new();
                        let s = starts(&rr, play, kept, &mut d, &mut tape);
                        kept = s.kept;
                        let (mut counts, mut nine, mut go, mut was, mut bells) = (0, false, 0usize, 0, 0);
                        for b in &tape {
                            match b {
                                Beat::Reels { grid } => {
                                    go += 1;
                                    g.goes += 1.0;
                                    bells = grid.iter().filter(|w| **w == BELL).count();
                                }
                                Beat::Counts { n, embers } => {
                                    counts += 1;
                                    g.n += 1.0;
                                    g.burnt += embers.len() as f64;
                                    if *n == NINE {
                                        nine = true;
                                        g.nines += 1.0;
                                    }
                                }
                                Beat::Wins { paid, .. } => {
                                    g.each[go.min(8) - 1] += (paid - was) as f64 / 100.0;
                                    was = *paid;
                                }
                                _ => {}
                            }
                        }
                        g.long[go.min(8) - 1] += 1.0;
                        g.bells[bells.min(3)] += 1.0;
                        g.whole.add(s.paid);
                        if nine { g.nine.add(s.paid) } else if counts > 0 { g.counts.add(s.paid) } else { g.plain.add(s.paid) }
                    }
                    g
                },
                |a| {
                    for (x, y) in [(&mut g.whole, &a.whole), (&mut g.plain, &a.plain), (&mut g.counts, &a.counts), (&mut g.nine, &a.nine)] {
                        x.and(y);
                    }
                    let add = |x: &mut [f64], y: &[f64]| x.iter_mut().zip(y).for_each(|(x, y)| *x += y);
                    add(&mut g.each, &a.each);
                    add(&mut g.long, &a.long);
                    add(&mut g.bells, &a.bells);
                    for (x, y) in [(&mut g.n, a.n), (&mut g.nines, a.nines), (&mut g.goes, a.goes), (&mut g.burnt, a.burnt)] {
                        *x += y;
                    }
                },
            );
            let all = g.whole.n as f64;
            println!("{name}:");
            g.whole.says("without feeding time");
            println!("    under {}", g.whole.low());
            for (s, what) in [(&g.plain, "no number"), (&g.counts, "he counts"), (&g.nine, "nine")] {
                println!("    {what:<16} 1 in {:.1}, {:.3} each (hit 1 in {:.2}): {:.4} of it; under {}", all / s.n.max(1) as f64, s.mean(), s.hit(), s.paid / all, s.low());
            }
            println!("    {:.3} numbers a spin, {:.2} embers each; nine 1 in {:.1}; {:.3} falls; so many falls: {}", g.n / all, g.burnt / g.n.max(1.0), all / g.nines.max(1.0), g.goes / all, g.long.map(|x| format!("{:.4}", x / all)).join(" "));
            println!("    fall by fall {}", g.each.map(|x| format!("{:.4}", x / all)).join(" "));
            let more = g.bells[3] / all * PLAYS[FEEDING].price as f64 * 0.0099;
            println!("    bells {}; feeding time 1 in {:.0}: {more:.4} at its price, and with it {:.4} of {}", g.bells.map(|x| format!("{:.4}", x / all)).join(" "), all / g.bells[3].max(1.0), (g.whole.mean() + more) / PLAYS[play].price as f64 * 100.0, PLAYS[play].price);
        }
        for night in [false, true] {
            for way in 0..3 {
                #[derive(Default, Clone)]
                struct Got {
                    whole: Sum,
                    spins: f64,
                    n: f64,
                    nines: [f64; 4],
                    dry: f64,
                    last: f64,
                    ends: [f64; 9],
                    each: [f64; 16],
                }
                let (mut g, rr, m) = (Got::default(), r.clone(), n / 10);
                lab::many(
                    t,
                    move |k| {
                        let (mut d, mut g) = (Quick(k * 104_729 + 5 + way as u64), Got::default());
                        for _ in 0..m {
                            let mut tape = Vec::new();
                            let paid = feeding(&rr, way, night, 0, 0, &mut d, &mut tape);
                            let (mut i, mut was, mut won, mut nines, mut counted) = (0usize, 0, 0, 0usize, rr.ways[way].counted);
                            for b in &tape {
                                match b {
                                    Beat::Turn { .. } => {
                                        i += 1;
                                        g.spins += 1.0;
                                        g.dry += f64::from(i > 1 && won == 0);
                                        won = 0;
                                    }
                                    Beat::Hops { n, .. } => {
                                        g.n += 1.0;
                                        counted = n % NINE;
                                    }
                                    Beat::Fills { .. } => nines += 1,
                                    Beat::Wins { paid, .. } => {
                                        won = paid - was;
                                        was = *paid;
                                        g.each[i.min(16) - 1] += won as f64 / 100.0;
                                    }
                                    _ => {}
                                }
                            }
                            g.nines[nines.min(3)] += 1.0;
                            g.ends[counted as usize] += 1.0;
                            g.last += won as f64 / paid.max(1) as f64;
                            g.whole.add(paid);
                        }
                        g
                    },
                    |a| {
                        g.whole.and(&a.whole);
                        let add = |x: &mut [f64], y: &[f64]| x.iter_mut().zip(y).for_each(|(x, y)| *x += y);
                        add(&mut g.each, &a.each);
                        add(&mut g.nines, &a.nines);
                        add(&mut g.ends, &a.ends);
                        for (x, y) in [(&mut g.spins, a.spins), (&mut g.n, a.n), (&mut g.dry, a.dry), (&mut g.last, a.last)] {
                            *x += y;
                        }
                    },
                );
                let all = g.whole.n as f64;
                g.whole.says(&format!("way {way}{}", if night { " at midnight" } else { "" }));
                println!("    under {}", g.whole.low());
                println!(
                    "    {:.1} spins ({:.2} that pay nothing), {:.2} numbers; nines 0/1/2/3+ {}; ends at {}; the last spin {:.0}% of it",
                    g.spins / all, g.dry / all, g.n / all, g.nines.map(|x| format!("{:.4}", x / all)).join(" "), g.ends.map(|x| format!("{:.2}", x / all)).join(" "), g.last / all * 100.0
                );
                println!("    spin by spin {}", g.each.map(|x| format!("{:.1}", x / all)).join(" "));
            }
        }
    }

    /// What lies side by side in a row counts, with the embers there are; what they lie between is each one's; and embers by themselves are as good as the dearest.
    #[test]
    fn what_lies_side_by_side_counts() {
        let is = |rows: [&str; ROWS]| -> Vec<(char, u8, u8)> {
            let mut grid = [NONE; CELLS];
            for (y, row) in rows.iter().enumerate() {
                for (x, c) in row.chars().enumerate() {
                    grid[x * ROWS + y] = match c {
                        '*' => EMBER,
                        '!' => BELL,
                        c @ '1'..='9' => CHIP + (c as u8 - b'0'),
                        c => c as u8 - b'a',
                    };
                }
            }
            let mut all: Vec<_> = wins(&RULES, &grid).iter().map(|w| ((b'a' + w.kind) as char, w.at, w.n)).collect();
            all.sort();
            all
        };
        let rest = |row: &'static str| [row, "bcdefg", "cdefga", "defgab", "efgabc"];
        assert_eq!(is(rest("abcdef")), vec![]);
        // Three in a row, wherever they begin; three under each other don't count.
        assert_eq!(is(["aaabcd", "bcdeee", "cdefga", "defgab", "efgabc"]), vec![('a', 0, 3), ('e', 16, 3)]);
        assert_eq!(is(["abcdef", "acdefg", "adefga", "befgab", "efgabc"]), vec![]);
        // Embers go with what's on either side of them.
        assert_eq!(is(rest("ab**cd")), vec![('b', 5, 3), ('c', 10, 3)]);
        assert_eq!(is(rest("b**b*c")), vec![('b', 0, 5)]);
        assert_eq!(is(rest("b*c*c*")), vec![('c', 5, 5)]);
        // By themselves they're as good as the dearest, but only by themselves.
        assert_eq!(is(rest("!***3d")), vec![('a', 5, 3)]);
        assert_eq!(is(rest("g***3d")), vec![('g', 0, 4)]);
        assert_eq!(is(rest("3***gd")), vec![('g', 5, 4)]);
        assert_eq!(is(["******", "******", "******", "******", "a*****"]), (0..ROWS as u8).map(|y| ('a', y, REELS as u8)).collect::<Vec<_>>());
        // And nothing but embers is one thing by itself.
        assert_eq!(wins(&RULES, &[EMBER; CELLS]), vec![Win { kind: EMBER, at: 0, n: CELLS as u8, pays: RULES.full as u64 }]);
    }

    /// Somebody who only knows what's told, and works out for themselves what that comes to.
    struct Seen {
        grid: Grid,
        counted: u8,
        paid: u64,
        /// There's something new to be seen, and nobody's said yet what it pays.
        owed: bool,
        /// At feeding time: so many times over it pays; he's in there, by night or not; where he sits; what he's sat on in this spin, and the chips he's found.
        times: u64,
        feeds: bool,
        night: bool,
        at: usize,
        warm: Places,
        found: Places,
        left: u32,
    }

    impl Seen {
        fn new(counted: u8, paid: u64) -> Seen {
            Seen { grid: [NONE; CELLS], counted, paid, owed: false, times: 1, feeds: false, night: false, at: 0, warm: 0, found: 0, left: 0 }
        }

        /// What's there now, him too.
        fn now(&self) -> Grid {
            std::array::from_fn(|i| if self.warm >> i & 1 != 0 { EMBER } else { self.grid[i] })
        }

        fn settled(&mut self) {
            if std::mem::take(&mut self.owed) {
                assert!(wins(&RULES, &self.now()).is_empty() || self.paid >= RULES.most, "it pays, and nobody says so: {:?}", self.now());
            }
        }

        fn sees(&mut self, b: &Beat, n: &mut [u32; 12]) {
            match b {
                Beat::Laid { at } => self.grid[*at as usize] = BELL,
                Beat::Nine { embers, spins } => {
                    assert!(embers.len() == NINE as usize && *spins == RULES.burns[0]);
                    embers.iter().for_each(|i| assert_ne!(std::mem::replace(&mut self.grid[*i as usize], EMBER), EMBER));
                    self.left = *spins;
                }
                Beat::Reels { grid } => {
                    self.settled();
                    for (i, (is, was)) in grid.iter().zip(self.now()).enumerate() {
                        assert!(*is == was || (was != EMBER && was != BELL), "{i} was to stay: {was} is {is}");
                        assert!((*is as usize) < KINDS || *is == BELL || (CHIP + 1..=CHIP + NINE).contains(is) || (*is == EMBER && was == EMBER), "{i}: {is}");
                        assert!(!self.feeds || *is != BELL);
                    }
                    (self.grid, self.owed) = (*grid, true);
                }
                Beat::Counts { n: number, embers } => {
                    self.settled();
                    assert_eq!((*number, self.grid[embers[0] as usize]), (self.counted + 1, CHIP + number), "the number after the last, where it lies");
                    let room = self.grid.iter().filter(|w| (**w as usize) < KINDS).count();
                    assert_eq!(embers.len(), (*number as usize).min(room + 1), "as many embers as the number says");
                    for (j, i) in embers.iter().enumerate() {
                        let was = std::mem::replace(&mut self.grid[*i as usize], EMBER);
                        assert!(j == 0 || (was as usize) < KINDS);
                    }
                    self.counted = number % NINE;
                    n[0] += 1;
                    n[1] += u32::from(*number == NINE);
                }
                Beat::Wins { wins: all, times, paid } => {
                    assert!(self.owed && !all.is_empty() && *all == wins(&RULES, &self.now()) && *times == self.times);
                    // (Each of them lies where it's said to.)
                    let grid = self.now();
                    assert!(all.iter().all(|w| (0..CELLS).filter(|i| w.places() >> i & 1 != 0).all(|i| grid[i] == w.kind || grid[i] == EMBER)));
                    self.paid = (self.paid + all.iter().map(|w| w.pays).sum::<u64>() * times).min(RULES.most);
                    assert_eq!(*paid, self.paid);
                    n[2] += u32::from(all[0].kind == EMBER);
                    self.owed = false;
                }
                Beat::Turn { left } => {
                    self.settled();
                    assert_eq!(*left + 1, self.left);
                    self.left = *left;
                    if self.feeds {
                        (self.grid, self.warm, self.found) = ([NONE; CELLS], sits(self.at, BIG[self.counted as usize]), 0);
                    }
                }
                Beat::Over { paid } => {
                    self.settled();
                    assert_eq!((*paid, self.left), (self.paid, 0));
                }
                Beat::Begins { night, spins, counted, at, .. } => {
                    (self.feeds, self.night, self.left, self.counted, self.at) = (true, *night, *spins, *counted, *at as usize);
                }
                Beat::Hops { n: number, chip, at, left } => {
                    let there = self.grid[*chip as usize];
                    assert!(*number == self.counted + 1 && self.found >> chip & 1 == 0 && there > CHIP && (self.night || there == CHIP + number), "{number} on {there}");
                    self.found |= 1 << chip;
                    assert_eq!(*left, self.left + 1, "a spin more");
                    (self.left, self.counted, self.at) = (*left, number % NINE, *at as usize);
                    self.warm |= if *number == NINE { (1 << CELLS) - 1 } else { sits(self.at, BIG[*number as usize]) };
                    assert!(self.warm >> chip & 1 != 0, "he sits on it");
                    n[3] += 1;
                }
                Beat::Fills { times, at, left } => {
                    assert!(self.counted == 0 && *at as usize == self.at && *left == self.left && self.warm == (1 << CELLS) - 1);
                    // (What's been filled pays as it was; from the next spin on it's twice that.)
                    let full = Win { kind: EMBER, at: 0, n: CELLS as u8, pays: RULES.full as u64 };
                    assert_eq!(wins(&RULES, &self.now()), vec![full]);
                    assert!(times.is_power_of_two() && *times > self.times);
                    n[4] += 1;
                }
                Beat::Bells { .. } | Beat::Most => {}
            }
        }
    }

    /// What's said is what was paid: every number he finds is as many embers as it says, all that's to stay stays, and every spin of feeding time is told.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut n, mut kept) = ([0u32; 12], [0u64; 2]);
        for i in 0..120_000u64 {
            let (mut d, mut tape) = (Quick(i), Vec::new());
            let play = if i % 7 == 6 { THROWN } else { (i % 2) as usize };
            let before = kept[play % 2];
            let s = starts(&RULES, play, before, &mut d, &mut tape);
            let mut is = Seen::new(if play == THROWN { 0 } else { before as u8 }, 0);
            tape.iter().for_each(|b| is.sees(b, &mut n));
            assert_eq!(is.paid, s.paid, "{i}");
            let bells = is.grid.iter().filter(|w| **w == BELL).count() as u32;
            assert_eq!((s.asks, s.with >> 1), (if bells >= BELLS { 3 } else { 0 }, bells.saturating_sub(BELLS)), "{i}: {bells} bells");
            assert_eq!(matches!(tape.last(), Some(Beat::Bells { night: false, .. })), s.asks > 0);
            // (The nine that are bought are reels of their own: how far he's counted stays as it was.)
            assert_eq!(s.kept, if play == THROWN { before } else { is.counted as u64 }, "{i}");
            assert!(s.kept < NINE as u64 && (play != THROWN || bells == 0));
            n[5] += u32::from(s.asks > 0);
            n[6] += u32::from(s.asks > 0 && bells > BELLS);
            kept[play % 2] = s.kept;
        }
        for i in 0..12_000u64 {
            let (mut d, mut tape, way, night) = (Quick(i + 1_000_000), Vec::new(), (i % 3) as usize, i % 2 == 0);
            let more = (i % 5 == 0) as u32;
            let paid = feeding(&RULES, way, night, more, 700, &mut d, &mut tape);
            let mut is = Seen::new(0, 700);
            let Way { counted, spins, .. } = RULES.ways[way];
            assert!(matches!(&tape[0], Beat::Begins { spins: s, counted: c, .. } if *s == spins[usize::from(night)] + more && *c == counted));
            let mut fills = None;
            for b in &tape {
                // (What's twice as much is so from the next spin on.)
                if let (Beat::Turn { .. }, Some(times)) = (b, fills) {
                    (is.times, fills) = (times, None);
                }
                is.sees(b, &mut n);
                if let Beat::Fills { times, .. } = b {
                    fills = Some(*times);
                }
            }
            is.settled();
            assert_eq!((is.paid, is.left == 0 || paid == RULES.most), (paid, true), "{i}");
            n[7] += u32::from(paid >= 200_00);
            n[8] += u32::from(paid >= 1_000_00);
            n[9] += u32::from(paid == RULES.most);
        }
        println!("{n:?}");
        assert!(n[..9].iter().zip([20_000, 1_500, 500, 20_000, 500, 500, 10, 1_000, 50]).all(|(n, least)| *n > least), "{n:?}");
    }

    /// He sits where there's room for him, and on the chip he's hopped to.
    #[test]
    fn he_sits_in_the_hearth() {
        for big in 1..=5 {
            for chip in 0..CELLS {
                let at = over(chip, big);
                let m = sits(at, big);
                assert!(m.count_ones() as usize == big * big && m < 1 << CELLS && m >> chip & 1 != 0, "{big} at {chip}: {at}");
                assert!(at / ROWS + big <= REELS && at % ROWS + big <= ROWS);
            }
        }
    }
}
