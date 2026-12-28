//! Rock Garden (0.18): an old stone wakes and walks home, and daisies come up wherever it's been.
//!
//! Five reels of three. Anything that grows on three reels side by side pays, whichever of them it begins on, and the more there is of it the more it pays. A daisy is one of anything.
//!
//! Now and then there's an old stone on a reel, as good as three of anything, and it wakes. With every stamp of the golem's foot it takes a step to the left and leaves daisies behind, which stay; all the
//! rest grows anew for nothing, till it's home in the old wall. So every step of it pays. And now and then he waters, and daisies come up side by side.
//!
//! The wall keeps its stones from one spin to the next and from one day to the next (each bet has its own, and each way to spin). When all twelve are home it's spring: the stones walk to and fro and
//! don't go home, and where they've been there's one daisy more every time. Who comes out of the wall is theirs to say: an old one by itself for many spins, two friends, or three in a row for a few.
//! Whoever it is, it's worth the same. And a golden stone that gets home fills the wall by itself, however many are missing.
//!
//! If nothing's left in the garden but flowers, that pays by itself, and twice as much every time it does so again before the round's over.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const REELS: usize = 5;
pub const ROWS: usize = 3;
pub const CELLS: usize = REELS * ROWS;

/// What's in each place, the first reel's first.
pub type Grid = [u8; CELLS];
/// Which places: a bit each.
pub type Places = u32;
/// Which stone fills each reel (0: none).
pub type Stones = [u8; REELS];

pub const HEDGEHOG: u8 = 0;
pub const ROBIN: u8 = 1;
pub const BEE: u8 = 2;
pub const SNAIL: u8 = 3;
pub const ACORN: u8 = 4;
pub const TOADSTOOL: u8 = 5;
pub const CLOVER: u8 = 6;
pub const BLUEBERRIES: u8 = 7;
/// How many kinds there are that pay.
pub const KINDS: usize = 8;
/// One of anything.
pub const DAISY: u8 = 8;
/// Two of anything.
pub const DOUBLE: u8 = 9;
/// A spin more, in spring.
pub const SUN: u8 = 13;
/// A stone's place (three of them on a reel are one stone, and each is one of anything).
pub const STONE: u8 = 16;
/// There's nothing that stays there.
pub const NONE: u8 = u8::MAX;

pub const GREY: u8 = 1;
pub const MOSSY: u8 = 2;
pub const GOLDEN: u8 = 3;

/// It has to be on so many reels side by side.
pub const LEAST: usize = 3;
/// So many of a kind, or more, pay the most it does.
pub const MOST_OF: usize = 26;
/// What a garden of nothing but flowers pays has grown as far as it does when it's so many times what it was at first.
pub const FULLEST: u64 = 128;
/// So many stones are the wall.
pub const WALL: u64 = 12;

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    /// What so many of the cheapest kind pay, from three to twenty-six, in hundredths of the bet.
    pub by: [u32; MOST_OF - LEAST + 1],
    /// How much more each kind's worth than that, in tenths.
    pub worth: [u32; KINDS],
    /// How often each kind grows somewhere, of all of them together.
    pub falls: [u32; KINDS],
    /// How often what's under something is the same again, in a thousand.
    pub clump: u32,
    /// How often there's a stone, in every 100,000 spins: as it's played, and after the rain.
    pub stone: [u32; 2],
    /// On which reel, from the second on.
    pub lands: [u32; REELS - 1],
    /// What kind it is: as it comes, and when one's woken.
    pub kinds: [[u32; 3]; 2],
    /// How often another comes down while one's walking, in every 100,000 steps.
    pub joins: u32,
    /// How often he waters, in every 100,000 spins that have no stone: as it's played, and after the rain; and on how many reels (three, four, five).
    pub waters: [u32; 2],
    pub beds: [u32; 3],
    /// How many daisies are up before every spin after the rain, in thousandths: so many for sure, and one more so often.
    pub rain: u32,
    /// Who can come out of the wall in spring.
    pub ways: [Way; 3],
    /// What a garden pays that has nothing in it but flowers, the first time it does, in hundredths of the bet (twice that when every daisy's a double one).
    pub bloom: u64,
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

/// Who comes out of the wall in spring.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    /// For how many spins: as it comes, and when every daisy's a double one.
    pub spins: [u32; 2],
    /// How many of them, side by side.
    pub stones: usize,
    /// How often there's a sun somewhere, in every 100,000 places: as it comes, and when every daisy's a double one.
    pub suns: [u32; 2],
    /// How often he waters, in every 100,000 spins: as it comes, and when every daisy's a double one.
    pub waters: [u32; 2],
}

pub const RULES: Rules = Rules {
    by: [21, 25, 29, 34, 40, 48, 58, 70, 85, 105, 130, 160, 205, 260, 330, 430, 560, 730, 970, 1_300, 1_750, 2_400, 3_200, 4_400],
    worth: [40, 32, 26, 21, 17, 14, 12, 10],
    falls: [7, 8, 10, 12, 14, 15, 16, 18],
    clump: 300,
    stone: [3_939, 3_923],
    lands: [42, 30, 18, 10],
    kinds: [[780, 210, 10], [895, 100, 5]],
    joins: 3_000,
    waters: [2_200, 2_200],
    beds: [60, 30, 10],
    rain: 1_190,
    ways: [
        Way { spins: [10, 9], stones: 1, suns: [800, 800], waters: [7_783, 4_474] },
        Way { spins: [9, 9], stones: 2, suns: [1_000, 1_000], waters: [6_726, 4_526] },
        Way { spins: [8, 8], stones: 3, suns: [1_500, 3_000], waters: [8_373, 9_885] },
    ],
    bloom: 1_500,
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 5] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "After the rain", mark: "", says: "A daisy or two are up before every spin.", price: 150, spins: true },
    super::Play { name: "Wake a stone", mark: "", says: "An old stone wakes on the last reel, and walks all the way home.", price: 2_500, spins: false },
    super::Play { name: "Spring", mark: "", says: "The stones walk to and fro, and daisies come up wherever they've been.", price: 7_500, spins: false },
    super::Play { name: "Full bloom", mark: "HOT", says: "Spring, with every daisy a double one.", price: 20_000, spins: false },
];

const RAIN: usize = 1;
const WOKEN: usize = 2;
const SPRING: usize = 3;
const BLOOM: usize = 4;

/// Something that pays: what it is ([`DAISY`]: there's nothing there but flowers), how many of it with the daisies and the stones, from which reel to which, and what for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Win {
    pub kind: u8,
    pub n: u32,
    pub from: u8,
    pub to: u8,
    pub pays: u64,
}

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// It has rained: those daisies are up already.
    Rain { at: Places },
    /// The reels stop like that: what's in every place, and which reels have a stone.
    Reels { grid: Grid, stones: Stones },
    /// He waters: daisies come up there (or one that's there doubles), and that's what's in every place then.
    Waters { at: Places, grid: Grid },
    /// What pays in there, and what it's all come to.
    Wins { wins: Vec<Win>, paid: u64 },
    /// He stamps, and the stones take a step: how they stand now. Daisies come up there, where they stood, and those stay (all that do, [`NONE`] where there's none). Who's gone home off the left edge
    /// (0: nobody), and how many stones the wall has now.
    Stamps { right: bool, stones: Stones, at: Places, stay: Grid, home: u8, wall: u64 },
    /// The spin's over, and what it's won.
    Over { paid: u64 },
    /// It's spring: the wall's whole, or it's bought (`rich`: with every daisy a double one). Who comes out is to be said.
    Spring { rich: bool },
    /// They come out of the wall, for so many spins.
    Begins { way: u8, rich: bool, stones: Stones, spins: u32 },
    /// A spin of it: so many are left after it.
    Turn { left: u32 },
    /// Those suns are a spin more, each: so many are left now.
    Suns { at: Places, left: u32 },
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

/// A chance, in every 100,000.
fn so_often(n: u32, d: &mut impl Draw) -> bool {
    d.below(100_000) < n
}

/// What so many of a kind pay, in hundredths of the bet.
pub fn worth(r: &Rules, kind: u8, n: u32) -> u64 {
    match (n as usize).checked_sub(LEAST) {
        Some(i) => (r.by[i.min(MOST_OF - LEAST)] as u64 * r.worth[kind as usize] as u64 + 5) / 10,
        None => 0,
    }
}

/// Every kind that pays in there is told to `f`: which, how many with the daisies and the stones, and its first reel and last. Whether there's nothing there but flowers (and stones, and suns).
fn beds(grid: &Grid, mut f: impl FnMut(u8, u32, usize, usize)) -> bool {
    let (mut has, mut wild, mut grows) = ([[0u32; REELS]; KINDS], [0u32; REELS], 0u32);
    for (i, what) in grid.iter().enumerate() {
        match *what {
            k if (k as usize) < KINDS => {
                has[k as usize][i / ROWS] += 1;
                grows |= 1 << k;
            }
            DAISY | STONE => wild[i / ROWS] += 1,
            DOUBLE => wild[i / ROWS] += 2,
            _ => {}
        }
    }
    let mut m = grows;
    while m != 0 {
        let k = m.trailing_zeros() as usize;
        m &= m - 1;
        let (mut from, mut n, mut own) = (0, 0, 0);
        for reel in 0..=REELS {
            let here = if reel < REELS { has[k][reel] + wild[reel] } else { 0 };
            if here > 0 {
                n += here;
                own += has[k][reel];
                continue;
            }
            if reel - from >= LEAST && own > 0 {
                f(k as u8, n, from, reel - 1);
            }
            (from, n, own) = (reel + 1, 0, 0);
        }
    }
    grows == 0
}

/// What pays in there, the dearest last (`bloom`: what a garden with nothing but flowers does).
pub fn wins(r: &Rules, grid: &Grid, bloom: u64) -> Vec<Win> {
    let mut all = Vec::new();
    if beds(grid, |kind, n, from, to| all.push(Win { kind, n, from: from as u8, to: to as u8, pays: worth(r, kind, n) })) {
        all.push(Win { kind: DAISY, n: CELLS as u32, from: 0, to: REELS as u8 - 1, pays: bloom });
    }
    all.sort_by_key(|w| (w.pays, std::cmp::Reverse(w.kind)));
    all
}

/// What's under way.
struct Work<'a> {
    r: &'a Rules,
    grid: Grid,
    /// The daisies that stay, where there are any.
    stay: Grid,
    stones: Stones,
    /// Every daisy's a double one.
    rich: bool,
    /// What it pays when there's nothing there but flowers.
    bloom: u64,
    /// What's been paid, in hundredths of the bet.
    paid: u64,
}

impl<'a> Work<'a> {
    fn new(r: &'a Rules, paid: u64, rich: bool) -> Self {
        Work { r, grid: [NONE; CELLS], stay: [NONE; CELLS], stones: [0; REELS], rich, bloom: r.bloom << u32::from(rich), paid }
    }

    /// So many daisies more come up on a reel: where there's none yet, and where it's all in flower one of them doubles. Where.
    fn blooms(&mut self, reel: usize, n: u32, d: &mut impl Draw) -> Places {
        let mut at = 0;
        for _ in 0..n {
            let on = |what: u8| (reel * ROWS..(reel + 1) * ROWS).filter(|i| self.stay[*i] == what).fold(0, |m, i| m | 1 << i);
            let (m, what) = match (on(NONE), on(DAISY)) {
                (0, 0) => break,
                (0, m) => (m, DOUBLE),
                (m, _) => (m, if self.rich { DOUBLE } else { DAISY }),
            };
            let i = any(m, d);
            self.stay[i] = what;
            at |= 1 << i;
        }
        at
    }

    /// Everything grows anew, but for the daisies that stay and the stones.
    fn grows<B: Tape<Beat>>(&mut self, suns: u32, d: &mut impl Draw, tape: &mut B) {
        for reel in 0..REELS {
            let mut above = NONE;
            for i in reel * ROWS..(reel + 1) * ROWS {
                self.grid[i] = match (self.stones[reel], self.stay[i]) {
                    (0, NONE) => {
                        above = if above != NONE && d.below(1_000) < self.r.clump {
                            above
                        } else if suns > 0 && so_often(suns, d) {
                            SUN
                        } else {
                            pick(&self.r.falls, d) as u8
                        };
                        if above == SUN {
                            above = NONE;
                            SUN
                        } else {
                            above
                        }
                    }
                    (0, daisy) => daisy,
                    _ => STONE,
                };
            }
        }
        let (grid, stones) = (self.grid, self.stones);
        tape.add(|| Beat::Reels { grid, stones });
    }

    /// What's there is paid.
    fn pays<B: Tape<Beat>>(&mut self, tape: &mut B) {
        let (mut won, bloom) = (0, self.bloom);
        if beds(&self.grid, |kind, n, _, _| won += worth(self.r, kind, n)) {
            won += bloom;
            self.bloom = (bloom * 2).min((self.r.bloom << u32::from(self.rich)) * FULLEST);
        }
        self.paid += won.min(self.r.most.saturating_sub(self.paid));
        if won > 0 {
            let paid = self.paid;
            tape.add(|| Beat::Wins { wins: wins(self.r, &self.grid, bloom), paid });
        }
    }

    /// He waters those reels: a daisy more on each that hasn't a stone.
    fn waters<B: Tape<Beat>>(&mut self, reels: std::ops::Range<usize>, d: &mut impl Draw, tape: &mut B) {
        let mut at = 0;
        for reel in reels {
            if self.stones[reel] == 0 {
                at |= self.blooms(reel, 1, d);
            }
        }
        (0..CELLS).filter(|i| at >> i & 1 != 0).for_each(|i| self.grid[i] = self.stay[i]);
        if at != 0 {
            let grid = self.grid;
            tape.add(|| Beat::Waters { at, grid });
        }
    }

    /// He stamps, and every stone takes a step. Where daisies come up, and who's gone home.
    fn steps(&mut self, right: bool, d: &mut impl Draw) -> (Places, u8) {
        let (was, mut at, mut home) = (self.stones, 0, 0);
        self.stones = [0; REELS];
        for reel in 0..REELS {
            let kind = was[reel];
            match (kind, right) {
                (0, _) => {}
                (_, true) => self.stones[reel + 1] = kind,
                (_, false) if reel == 0 => home = kind,
                (_, false) => self.stones[reel - 1] = kind,
            }
        }
        // (Side by side they step into each other's place: what comes up there is seen when nobody stands on it any more, and all of it is.)
        for reel in 0..REELS {
            if was[reel] != 0 {
                self.blooms(reel, was[reel] as u32, d);
                if self.stones[reel] == 0 {
                    at |= (reel * ROWS..(reel + 1) * ROWS).filter(|i| self.stay[*i] != NONE).fold(0, |m, i| m | 1 << i);
                }
            }
        }
        (at, home)
    }
}

/// A spin: what it's paid, what the wall has after it, and whether that's made it spring.
fn spin<B: Tape<Beat>>(r: &Rules, play: usize, kept: u64, d: &mut impl Draw, tape: &mut B) -> (u64, u64, bool) {
    let (mut w, rain, woken) = (Work::new(r, 0, false), usize::from(play == RAIN), play == WOKEN);
    if play == RAIN {
        let (mut at, mut bare) = (0, (1 << REELS) - 1);
        for _ in 0..r.rain / 1_000 + u32::from(d.below(1_000) < r.rain % 1_000) {
            let reel = any(bare, d);
            bare &= !(1 << reel);
            at |= w.blooms(reel, 1, d);
        }
        tape.add(|| Beat::Rain { at });
    }
    let stone = woken || so_often(r.stone[rain], d);
    if stone {
        let reel = if woken { REELS - 1 } else { 1 + pick(&r.lands, d) };
        w.stones[reel] = 1 + pick(&r.kinds[usize::from(woken)], d) as u8;
    }
    w.grows(0, d, tape);
    if !stone && so_often(r.waters[rain], d) {
        let n = LEAST + pick(&r.beds, d);
        let from = d.below((REELS - n + 1) as u32) as usize;
        w.waters(from..from + n, d, tape);
    }
    w.pays(tape);
    let mut wall = kept;
    while w.stones != [0; REELS] {
        let (at, home) = w.steps(false, d);
        if !woken {
            // (A golden one is as good as all that are missing.)
            wall = if home == GOLDEN { wall.max(WALL) } else { wall + u64::from(home != 0) };
        }
        let (stones, stay) = (w.stones, w.stay);
        tape.add(|| Beat::Stamps { right: false, stones, at, stay, home, wall });
        let bare = (1..REELS).filter(|reel| w.stones[*reel] == 0).fold(0, |m, reel| m | 1 << reel);
        if so_often(r.joins, d) && bare != 0 {
            w.stones[any(bare, d)] = 1 + pick(&r.kinds[0], d) as u8;
        }
        w.grows(0, d, tape);
        w.pays(tape);
    }
    let (paid, spring) = (w.paid, wall >= WALL);
    tape.add(|| Beat::Over { paid });
    (paid, if spring { wall - WALL } else { wall }, spring)
}

/// Spring, from its first morning to its last spin: what it's all paid.
fn spring<B: Tape<Beat>>(r: &Rules, way: usize, rich: bool, paid: u64, d: &mut impl Draw, tape: &mut B) -> u64 {
    let Way { spins, stones, suns, waters } = r.ways[way.min(2)];
    let (mut w, big) = (Work::new(r, paid, rich), usize::from(rich));
    w.stones[..stones].fill(GREY);
    let (mut left, mut at, mut right, out) = (spins[big], 0, true, w.stones);
    tape.add(|| Beat::Begins { way: way as u8, rich, stones: out, spins: left });
    let mut first = true;
    while left > 0 && w.paid < r.most {
        left -= 1;
        tape.add(|| Beat::Turn { left });
        if !std::mem::take(&mut first) {
            right = if right { at + stones < REELS } else { at == 0 };
            at = if right { at + 1 } else { at - 1 };
            let (new, _) = w.steps(right, d);
            let (stones, stay) = (w.stones, w.stay);
            tape.add(|| Beat::Stamps { right, stones, at: new, stay, home: 0, wall: 0 });
        }
        w.grows(suns[big], d, tape);
        let more = w.grid.iter().enumerate().fold(0, |m: Places, (i, what)| m | Places::from(*what == SUN) << i);
        if more != 0 {
            left += more.count_ones();
            tape.add(|| Beat::Suns { at: more, left });
        }
        if so_often(waters[big], d) {
            w.waters(0..REELS, d, tape);
        }
        w.pays(tape);
    }
    if w.paid >= r.most {
        tape.add(|| Beat::Most);
    }
    w.paid
}

/// A round as it begins: a spin, a stone that's woken, or spring bought.
pub fn starts<B: Tape<Beat>>(r: &Rules, play: usize, kept: u64, d: &mut impl Draw, tape: &mut B) -> super::Stand {
    if play >= SPRING {
        let rich = play == BLOOM;
        tape.add(|| Beat::Spring { rich });
        return super::Stand { asks: 3, with: u32::from(rich), kept, ..Default::default() };
    }
    let (paid, wall, spring) = spin(r, play, kept, d, tape);
    if spring {
        tape.add(|| Beat::Spring { rich: false });
    }
    super::Stand { paid, asks: if spring { 3 } else { 0 }, kept: wall, ..Default::default() }
}

/// And how it goes on.
pub fn goes_on<B: Tape<Beat>>(r: &Rules, was: super::Stand, way: u8, d: &mut impl Draw, tape: &mut B) -> super::Stand {
    super::Stand { paid: spring(r, way as usize, was.with & 1 != 0, was.paid, d, tape), asks: 0, with: 0, ..was }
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
                "falls" => r.falls = v.try_into().unwrap(),
                "clump" => r.clump = v[0],
                "stone" => r.stone = v.try_into().unwrap(),
                "lands" => r.lands = v.try_into().unwrap(),
                "kinds" => r.kinds[at[0]] = v.try_into().unwrap(),
                "joins" => r.joins = v[0],
                "waters" => r.waters = v.try_into().unwrap(),
                "beds" => r.beds = v.try_into().unwrap(),
                "rain" => r.rain = v[0],
                "ways" => r.ways[at[0]] = Way { spins: [v[0], v[1]], suns: [v[2], v[3]], waters: [v[4], v[5]], ..r.ways[at[0]] },
                "bloom" => r.bloom = v[0] as u64,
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

    /// What a round of that comes to, all of it: a spin's with the spring it may bring, the ways out of the wall one as often as another.
    fn whole(r: &Rules, play: usize, n: u64) -> f64 {
        let (mut sum, r) = (Sum::default(), r.clone());
        lab::many(
            lab::env("T", 8),
            move |k| {
                let (mut d, mut s, mut kept) = (Quick(k * 7_919 + 3), Sum::default(), 0);
                for i in 0..n {
                    let o = round(&r, play, (i % 3) as usize, kept, &mut d);
                    kept = o.kept;
                    s.add(o.paid);
                }
                s
            },
            |s| sum.and(&s),
        );
        sum.mean()
    }

    /// The numbers that make everything worth the same (`only=1`: how often he waters in spring; 2: what an old stone that's woken can be; 4: how often a stone lands, and how much it has rained).
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 100_000), rules());
        let what = lab::set().iter().find(|s| s.0 == "only").map_or(7, |s| s.2[0]);
        if what & 1 != 0 {
            for big in [false, true] {
                for way in 0..3 {
                    let was = r.clone();
                    let x = lab::solve(&format!("way {way}{}", if big { " in full bloom" } else { "" }), PLAYS[if big { BLOOM } else { SPRING }].price as f64 * 0.0099, 0.0, 30_000.0, move |x| {
                        let mut r = was.clone();
                        r.ways[way].waters[usize::from(big)] = x as u32;
                        lab::worth(n * 4, move |d| spring(&r, way, big, 0, d, &mut Silent))
                    });
                    r.ways[way].waters[usize::from(big)] = x.round() as u32;
                }
            }
        }
        if what & 2 != 0 {
            let was = r.clone();
            let mossy = |x: u32| [1_000 - x - x / 20, x, x / 20];
            let x = lab::solve("woken", PLAYS[WOKEN].price as f64 * 0.0099, 0.0, 700.0, move |x| {
                let mut r = was.clone();
                r.kinds[1] = mossy(x as u32);
                whole(&r, WOKEN, n * 4)
            });
            r.kinds[1] = mossy(x.round() as u32);
        }
        if what & 4 != 0 {
            let was = r.clone();
            let x = lab::solve("a stone", PLAYS[0].price as f64 * 0.0099, 2_500.0, 6_000.0, move |x| {
                let mut r = was.clone();
                r.stone = [x as u32; 2];
                whole(&r, 0, n * 20)
            });
            r.stone = [x.round() as u32; 2];
            let was = r.clone();
            let x = lab::solve("the rain", PLAYS[RAIN].price as f64 * 0.0099, 600.0, 2_400.0, move |x| {
                let mut r = was.clone();
                r.rain = x as u32;
                whole(&r, RAIN, n * 20)
            });
            r.rain = x.round() as u32;
        }
        println!("stone {:?} rain {} kinds {:?}\nways {:?}", r.stone, r.rain, r.kinds, r.ways);
    }

    #[test]
    #[ignore]
    fn proof() {
        let r = rules();
        lab::proof(&PLAYS, 3, move |play, way, kept, d| round(&r, play, way, kept, d));
    }

    /// How many of a kind there are in what pays, by the part of the game it's in: what everything's worth is a sum over that, so a table of pays can be fitted to it without another run. For each part: how
    /// often it comes, what a hundredth in each step of `by` is worth to it, and one in `bloom`.
    #[test]
    #[ignore]
    fn how_many() {
        const PARTS: usize = 16;
        const STEPS: usize = MOST_OF - LEAST + 1;
        #[derive(Clone, Copy)]
        struct Got {
            all: [f64; PARTS],
            of: [[f64; STEPS]; PARTS],
            blooms: [f64; PARTS],
            springs: [f64; 2],
        }
        let (n, r) = (lab::env("N", 1_000_000), rules());
        let none = Got { all: [0.0; PARTS], of: [[0.0; STEPS]; PARTS], blooms: [0.0; PARTS], springs: [0.0; 2] };
        let mut g = none;
        lab::many(
            lab::env("T", 8),
            move |k| {
                let (mut d, mut g) = (Quick(k * 65_537 + 11), none);
                let mut sees = |g: &mut Got, tape: &[Beat], part: usize| {
                    let mut blooms = 0;
                    for b in tape {
                        let Beat::Wins { wins, .. } = b else { continue };
                        for w in wins {
                            if w.kind == DAISY {
                                blooms += 1;
                            } else {
                                g.of[part][(w.n as usize).min(MOST_OF) - LEAST] += f64::from(r.worth[w.kind as usize]) / 10.0;
                            }
                        }
                    }
                    g.all[part] += 1.0;
                    g.blooms[part] += (0..blooms).map(|i| 2f64.powi(i).min(FULLEST as f64)).sum::<f64>() * if part >= 7 && part % 2 == 0 { 2.0 } else { 1.0 };
                };
                for play in [0, RAIN, WOKEN] {
                    let mut kept = 0;
                    for _ in 0..if play == WOKEN { n / 10 } else { n } {
                        let mut tape = Vec::new();
                        let s = starts(&r, play, kept, &mut d, &mut tape);
                        kept = s.kept;
                        let walk = tape.iter().any(|b| matches!(b, Beat::Stamps { .. }));
                        let water = tape.iter().any(|b| matches!(b, Beat::Waters { .. }));
                        let part = if play == WOKEN { 6 } else { play * 3 + if walk { 2 } else { usize::from(water) } };
                        sees(&mut g, &tape, part);
                        if play < WOKEN {
                            g.springs[play] += f64::from(u8::from(s.asks > 0));
                        }
                    }
                }
                for way in 0..3 {
                    for rich in [false, true] {
                        for _ in 0..n / 10 {
                            let mut tape = Vec::new();
                            spring(&r, way, rich, 0, &mut d, &mut tape);
                            sees(&mut g, &tape, 7 + way * 2 + usize::from(rich));
                        }
                    }
                }
                g
            },
            |a| {
                for p in 0..PARTS {
                    g.all[p] += a.all[p];
                    g.blooms[p] += a.blooms[p];
                    (0..STEPS).for_each(|i| g.of[p][i] += a.of[p][i]);
                }
                (0..2).for_each(|i| g.springs[i] += a.springs[i]);
            },
        );
        let names = ["plain", "watered", "walks", "rain", "rain watered", "rain walks", "woken", "spring 0", "bloom 0", "spring 1", "bloom 1", "spring 2", "bloom 2"];
        for (p, name) in names.iter().enumerate() {
            let whole = if p < 3 { g.all[..3].iter().sum::<f64>() } else if p < 6 { g.all[3..6].iter().sum() } else { g.all[p] };
            let all = g.all[p].max(1.0);
            println!("H {name}|{:.6}|{:.6}|{}", all / whole, g.blooms[p] / all, g.of[p].map(|x| format!("{:.6}", x / all)).join(" "));
        }
        for i in 0..2 {
            println!("S {i}|{:.8}", g.springs[i] / g.all[i * 3..i * 3 + 3].iter().sum::<f64>());
        }
    }

    /// What each part of it is worth, and how it goes (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 1_000_000), lab::env("T", 8));
        let r = rules();
        for (play, name) in [(0, "as it's played"), (RAIN, "after the rain"), (WOKEN, "a stone that's woken")] {
            #[derive(Default, Clone)]
            struct Got {
                whole: Sum,
                plain: Sum,
                watered: Sum,
                walks: Sum,
                /// How many steps, how many got home, how many springs of each kind, how many kinds paid in how many results, how many there were of what paid.
                steps: f64,
                home: f64,
                springs: f64,
                results: [f64; 2],
                kinds: [f64; 2],
                n: [f64; 2],
                blooms: f64,
                by: [f64; KINDS + 1],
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
                        let (mut walk, mut water) = (false, false);
                        for b in &tape {
                            match b {
                                Beat::Reels { stones, .. } => {
                                    walk |= *stones != [0; REELS];
                                    g.results[usize::from(walk)] += 1.0;
                                }
                                Beat::Waters { .. } => water = true,
                                Beat::Stamps { home, .. } => {
                                    g.steps += 1.0;
                                    g.home += f64::from(*home != 0);
                                }
                                Beat::Wins { wins, .. } => {
                                    for w in wins {
                                        g.kinds[usize::from(walk)] += 1.0;
                                        g.n[usize::from(walk)] += f64::from(w.n);
                                        g.blooms += f64::from(w.kind == DAISY);
                                        g.by[w.kind as usize] += w.pays as f64 / 100.0;
                                    }
                                }
                                Beat::Spring { .. } => g.springs += 1.0,
                                _ => {}
                            }
                        }
                        g.whole.add(s.paid);
                        if walk { g.walks.add(s.paid) } else if water { g.watered.add(s.paid) } else { g.plain.add(s.paid) }
                    }
                    g
                },
                |a| {
                    for (x, y) in [(&mut g.whole, &a.whole), (&mut g.plain, &a.plain), (&mut g.watered, &a.watered), (&mut g.walks, &a.walks)] {
                        x.and(y);
                    }
                    let add = |x: &mut [f64], y: &[f64]| x.iter_mut().zip(y).for_each(|(x, y)| *x += y);
                    add(&mut g.results, &a.results);
                    add(&mut g.kinds, &a.kinds);
                    add(&mut g.n, &a.n);
                    add(&mut g.by, &a.by);
                    for (x, y) in [(&mut g.steps, a.steps), (&mut g.home, a.home), (&mut g.blooms, a.blooms), (&mut g.springs, a.springs)] {
                        *x += y;
                    }
                },
            );
            let all = g.whole.n as f64;
            println!("{name}:");
            g.whole.says("without spring");
            println!("    under {}", g.whole.low());
            for (s, what) in [(&g.plain, "nothing special"), (&g.watered, "he waters"), (&g.walks, "a stone walks")] {
                println!("    {what:<16} 1 in {:.1}, {:.3} each (hit 1 in {:.2}): {:.4} of it; under {}", all / s.n.max(1) as f64, s.mean(), s.hit(), s.paid / all, s.low());
            }
            println!("    kinds a result {:.3} / {:.3} in a walk, of {:.2} / {:.2}; steps a walk {:.2}; home 1 in {:.1}; flowers only 1 in {:.0}", g.kinds[0] / g.results[0], g.kinds[1] / g.results[1], g.n[0] / g.kinds[0], g.n[1] / g.kinds[1], g.steps / g.walks.n.max(1) as f64, all / g.home, all / g.blooms);
            println!("    by kind {}", g.by.map(|x| format!("{:.4}", x / all)).join(" "));
            let more = g.springs / all * PLAYS[SPRING].price as f64 * 0.0099;
            println!("    spring 1 in {:.0}: {more:.4} at its price, and with it {:.4} of {}", all / g.springs, (g.whole.mean() + more) / PLAYS[play].price as f64 * 100.0, PLAYS[play].price);
        }
        for big in [false, true] {
            for way in 0..3 {
                #[derive(Default, Clone)]
                struct Got {
                    whole: Sum,
                    spins: f64,
                    blooms: f64,
                    any: f64,
                    waters: f64,
                    last: f64,
                    each: [f64; 16],
                    dry: f64,
                }
                let (mut g, rr, m) = (Got::default(), r.clone(), n / 10);
                lab::many(
                    t,
                    move |k| {
                        let (mut d, mut g) = (Quick(k * 104_729 + 5 + way as u64), Got::default());
                        for _ in 0..m {
                            let mut tape = Vec::new();
                            let paid = spring(&rr, way, big, 0, &mut d, &mut tape);
                            let (mut i, mut was, mut won, mut any) = (0usize, 0, 0, false);
                            for b in &tape {
                                match b {
                                    Beat::Turn { .. } => {
                                        i += 1;
                                        g.spins += 1.0;
                                        g.dry += f64::from(i > 1 && won == 0);
                                        won = 0;
                                    }
                                    Beat::Waters { .. } => g.waters += 1.0,
                                    Beat::Wins { wins, paid } => {
                                        won = paid - was;
                                        was = *paid;
                                        g.each[i.min(16) - 1] += won as f64 / 100.0;
                                        let bare = wins.iter().any(|w| w.kind == DAISY);
                                        any |= bare;
                                        g.blooms += f64::from(bare);
                                    }
                                    _ => {}
                                }
                            }
                            g.any += f64::from(any);
                            g.last += won as f64 / paid.max(1) as f64;
                            g.whole.add(paid);
                        }
                        g
                    },
                    |a| {
                        g.whole.and(&a.whole);
                        g.each.iter_mut().zip(a.each).for_each(|(x, y)| *x += y);
                        for (x, y) in [(&mut g.spins, a.spins), (&mut g.blooms, a.blooms), (&mut g.any, a.any), (&mut g.waters, a.waters), (&mut g.last, a.last), (&mut g.dry, a.dry)] {
                            *x += y;
                        }
                    },
                );
                let all = g.whole.n as f64;
                g.whole.says(&format!("way {way}{}", if big { " in full bloom" } else { "" }));
                println!("    under {}", g.whole.low());
                println!("    {:.1} spins ({:.2} that pay nothing), watered {:.2} times; flowers only {:.3} spins, in 1 of {:.1}; the last spin {:.0}% of it", g.spins / all, g.dry / all, g.waters / all, g.blooms / all, all / g.any, g.last / all * 100.0);
                println!("    spin by spin {}", g.each.map(|x| format!("{:.1}", x / all)).join(" "));
            }
        }
    }

    /// One round as it's told: what's in the garden after each beat, and what that's to have paid.
    struct Seen {
        stones: Stones,
        stay: Grid,
        grid: Grid,
        wall: u64,
        paid: u64,
        bloom: u64,
        rich: bool,
        /// Who gets home is in the wall then.
        counts: bool,
        /// What's there has been told, and what it pays hasn't.
        owed: bool,
        /// A stone has taken a step already.
        walks: bool,
    }

    impl Seen {
        fn new(wall: u64, paid: u64, rich: bool, counts: bool) -> Seen {
            Seen { stones: [0; REELS], stay: [NONE; CELLS], grid: [NONE; CELLS], wall, paid, bloom: RULES.bloom << u32::from(rich), rich, counts, owed: false, walks: false }
        }

        /// (What a result pays is told right after it, if it pays anything.)
        fn settled(&mut self) {
            if std::mem::take(&mut self.owed) {
                assert!(wins(&RULES, &self.grid, self.bloom).is_empty() || self.paid >= RULES.most, "it pays, and nobody says so: {:?}", self.grid);
                assert!(!self.walks || self.paid >= RULES.most, "a step that pays nothing: {:?}", self.grid);
            }
        }

        fn sees(&mut self, b: &Beat, n: &mut [u32; 12]) {
            match b {
                Beat::Rain { at } => {
                    (0..CELLS).filter(|i| at >> i & 1 != 0).for_each(|i| self.stay[i] = DAISY);
                    assert!((1..=3).contains(&at.count_ones()));
                    n[0] += 1;
                }
                Beat::Reels { grid, stones } => {
                    self.settled();
                    for reel in 0..REELS {
                        // (A stone may come down that wasn't there; none goes but by walking.)
                        assert!(self.stones[reel] == 0 || self.stones[reel] == stones[reel]);
                        n[1] += u32::from(self.stones[reel] == 0 && stones[reel] != 0);
                        for i in reel * ROWS..(reel + 1) * ROWS {
                            match (stones[reel], self.stay[i]) {
                                (0, NONE) => assert!((grid[i] as usize) < KINDS || grid[i] == SUN),
                                (0, daisy) => assert_eq!(grid[i], daisy, "a daisy that stays"),
                                _ => assert_eq!(grid[i], STONE),
                            }
                        }
                    }
                    (self.grid, self.stones, self.owed) = (*grid, *stones, true);
                }
                Beat::Waters { at, grid } => {
                    for i in 0..CELLS {
                        let was = self.stay[i];
                        if at >> i & 1 != 0 {
                            assert!(self.stones[i / ROWS] == 0 && was != DOUBLE);
                            self.stay[i] = if was == DAISY || self.rich { DOUBLE } else { DAISY };
                            assert_eq!(grid[i], self.stay[i]);
                        } else {
                            assert_eq!(grid[i], self.grid[i]);
                        }
                    }
                    (self.grid, self.owed) = (*grid, true);
                    n[2] += 1;
                }
                Beat::Wins { wins: all, paid } => {
                    assert!(self.owed && *all == wins(&RULES, &self.grid, self.bloom) && !all.is_empty());
                    let won: u64 = all.iter().map(|w| w.pays).sum();
                    self.paid = (self.paid + won).min(RULES.most);
                    assert_eq!(*paid, self.paid);
                    if all.iter().any(|w| w.kind == DAISY) {
                        assert_eq!(all.len(), 1);
                        self.bloom = (self.bloom * 2).min((RULES.bloom << u32::from(self.rich)) * FULLEST);
                        n[3] += 1;
                    }
                    self.owed = false;
                }
                Beat::Stamps { right, stones, at, stay, home, wall } => {
                    self.settled();
                    self.walks = true;
                    let mut to = [0; REELS];
                    let mut gone = 0;
                    for reel in 0..REELS {
                        match (self.stones[reel], *right) {
                            (0, _) => {}
                            (kind, true) => to[reel + 1] = kind,
                            (kind, false) if reel == 0 => gone = kind,
                            (kind, false) => to[reel - 1] = kind,
                        }
                    }
                    assert_eq!((to, gone), (*stones, *home));
                    for i in 0..CELLS {
                        let (was, is) = (self.stay[i], stay[i]);
                        assert!(is == was || (self.stones[i / ROWS] != 0 && was != DOUBLE), "a daisy where nobody stood");
                        assert!(is != NONE || was == NONE, "a daisy that's gone");
                        assert_eq!(at >> i & 1 != 0, is != NONE && self.stones[i / ROWS] != 0 && stones[i / ROWS] == 0, "what's seen of it when nobody stands there any more");
                    }
                    if self.counts {
                        self.wall = if gone == GOLDEN { self.wall.max(WALL) } else { self.wall + u64::from(gone != 0) };
                        assert_eq!(*wall, self.wall);
                    }
                    n[4] += u32::from(gone != 0);
                    n[5] += u32::from(gone == GOLDEN);
                    (self.stones, self.stay) = (*stones, *stay);
                }
                Beat::Over { paid } => {
                    self.settled();
                    assert!(*paid == self.paid && self.stones == [0; REELS]);
                }
                _ => {}
            }
        }
    }

    /// What's said is what was paid: every step of a stone's walk pays, every daisy that comes up stays, and what's in the wall is who has got home.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut n, mut kept) = ([0u32; 12], [0u64; 2]);
        for i in 0..150_000u64 {
            let (mut d, mut tape) = (Quick(i), Vec::new());
            let play = if i % 11 == 10 { WOKEN } else { (i % 2) as usize };
            let before = kept[play % 2];
            let s = starts(&RULES, play, before, &mut d, &mut tape);
            let mut is = Seen::new(before, 0, false, play != WOKEN);
            tape.iter().for_each(|b| is.sees(b, &mut n));
            assert_eq!((is.paid, s.asks), (s.paid, if play != WOKEN && is.wall >= WALL { 3 } else { 0 }), "{i}");
            assert!(tape.iter().any(|b| *b == Beat::Over { paid: s.paid }));
            assert_eq!(s.asks > 0, tape.last() == Some(&Beat::Spring { rich: false }));
            // (One that's woken for a price goes home to its own hill: the wall stays as it was.)
            assert_eq!(s.kept, if play == WOKEN { before } else if s.asks > 0 { is.wall - WALL } else { is.wall }, "{i}");
            assert!(s.kept < WALL);
            assert!(play != WOKEN || is.walks);
            n[6] += u32::from(s.asks > 0);
            kept[play % 2] = s.kept;
        }
        for i in 0..18_000u64 {
            let (mut d, mut tape, way, rich) = (Quick(i + 1_000_000), Vec::new(), (i % 3) as usize, i % 2 == 0);
            let paid = spring(&RULES, way, rich, 700, &mut d, &mut tape);
            let mut is = Seen::new(0, 700, rich, false);
            let mut left = RULES.ways[way].spins[usize::from(rich)];
            for (j, b) in tape.iter().enumerate() {
                match b {
                    Beat::Begins { spins, stones, .. } => {
                        assert!(j == 0 && *spins == left && stones.iter().filter(|k| **k != 0).count() == RULES.ways[way].stones);
                        is.stones = *stones;
                        continue;
                    }
                    Beat::Turn { left: l } => {
                        left -= 1;
                        assert_eq!(*l, left);
                        // (All of a spin's told before the next.)
                        is.settled();
                        continue;
                    }
                    Beat::Suns { at, left: l } => {
                        left += at.count_ones();
                        assert!(*l == left && (0..CELLS).all(|i| (at >> i & 1 != 0) == (is.grid[i] == SUN)));
                        n[7] += 1;
                        continue;
                    }
                    _ => is.sees(b, &mut n),
                }
                // (In spring nobody goes home.)
                assert_eq!(is.stones.iter().filter(|k| **k != 0).count(), RULES.ways[way].stones);
            }
            is.settled();
            assert_eq!((is.paid, left == 0 || paid == RULES.most), (paid, true));
            n[8] += u32::from(paid >= 200_00);
            n[9] += u32::from(paid >= 1_000_00);
        }
        println!("{n:?}");
        assert!(n[..10].iter().zip([60_000, 6_000, 2_500, 1_000, 5_000, 30, 400, 3_000, 2_000, 5]).all(|(n, least)| *n > least), "{n:?}");
    }

    /// (Out of 320 million rounds each for the two that are spun, and eight million for each of the others.)
    const PROVED: Proved = Proved("1f0a3cb370af3701", &[0.98979, 0.99041, 0.99011, 0.99052, 0.98953]);

    #[test]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }

    /// How what's there is counted: on three reels side by side or more, from whichever it begins; a daisy's one of anything, a double one's two, and a stone's three.
    #[test]
    fn what_there_is_of_it_counts() {
        let is = |rows: [&str; ROWS]| -> Vec<(u8, u32, u8, u8)> {
            let mut grid = [NONE; CELLS];
            for (y, row) in rows.iter().enumerate() {
                for (x, c) in row.chars().enumerate() {
                    grid[x * ROWS + y] = match c {
                        '*' => DAISY,
                        '@' => DOUBLE,
                        '#' => STONE,
                        'o' => SUN,
                        c => c as u8 - b'a',
                    };
                }
            }
            wins(&RULES, &grid, RULES.bloom).iter().map(|w| (w.kind, w.n, w.from, w.to)).collect()
        };
        assert_eq!(is(["abcde", "fghab", "cdefg"]), vec![]);
        // From the second reel on, too; and only as far as it goes on.
        assert_eq!(is(["bacda", "cadeb", "daafg"]), vec![]);
        assert_eq!(is(["bacaa", "caaeb", "dedfg"]), vec![(0, 5, 1, 4)]);
        // A daisy's one of each, and a double one two: for all that go through its reel.
        assert_eq!(is(["ab*cd", "bacef", "cdbgh"]), vec![(1, 4, 0, 2), (0, 3, 0, 2)]);
        assert_eq!(is(["ab@cd", "bacef", "cdbgh"]), vec![(1, 5, 0, 2), (0, 4, 0, 2)]);
        // A stone's three of whatever goes by it.
        assert_eq!(is(["a#bcd", "e#afg", "h#hbc"]), vec![(7, 5, 0, 2), (1, 5, 1, 3), (0, 5, 0, 2)]);
        // Nothing there but flowers (and who walks among them, and the sun).
        assert_eq!(is(["*#*@*", "@#***", "*#o**"]), vec![(DAISY, 15, 0, 4)]);
    }
}
