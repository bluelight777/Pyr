//! High Note (0.18): every win is sung a note higher.
//!
//! Six reels, each behind a curtain of its own that lets two to five of its places be seen. Three alike on the first three reels pay, or more on more, for every way there is through them. What's won bursts,
//! the rest falls, and then her note goes up by one, the curtains with it: the next win's sung at that note, which is what it's multiplied by, all the way up to the high C.
//!
//! The champagne glasses each have a note engraved. When she gets to it the glass breaks, and it and whatever its shards hit is crystal, which goes for anything: so there's mostly another win, and another
//! note. (Now and then, when nothing's won and a glass still stands there, she sings it its note for the love of it.) Every glass broken lights one of the ten lamps, and those stay lit from one spin to
//! the next; with all ten lit she sings an encore, which always wins.
//!
//! Three roses are the Gala: her note doesn't come down any more from one spin to the next, a rose thrown is one more spin, and in the last one the chandelier comes down in crystal. Which aria it is, is theirs
//! to say: many spins from the bottom of the scale, or few from high up. Every one is worth the same.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::{Stand, Tape};

pub const REELS: usize = 6;
pub const ROWS: usize = 5;
pub const CELLS: usize = REELS * ROWS;

/// What lies where: reel by reel, each from its top. ([`HID`] where the curtain hangs.)
pub type Grid = [u8; CELLS];
/// How many places of each reel are to be seen, from the bottom up.
pub type Open = [u8; REELS];
/// Some of the places.
pub type Places = u64;

pub const TIARA: u8 = 0;
pub const VIOLIN: u8 = 1;
pub const MASK: u8 = 2;
pub const GLASSES: u8 = 3;
pub const FAN: u8 = 4;
pub const PERFUME: u8 = 5;
pub const BOTTLE: u8 = 6;
pub const TICKET: u8 = 7;
/// How many of them pay.
pub const KINDS: usize = 8;
/// Crystal goes for any of those (never on the first reel).
pub const CRYSTAL: u8 = 8;
/// One to a reel at the most: three are the Gala.
pub const ROSE: u8 = 9;
/// A glass, and the note it's engraved with (the first is 1: nothing breaks at the very lowest). Never on the first reel.
pub const GLASS: u8 = 10;
/// Behind the curtain.
pub const HID: u8 = 255;

/// The scale, twice over: what its notes are called. A win's multiplied by the number of its note: Do is the first, the high C the eighth.
pub const NOTES: [&str; 15] = ["Do", "Re", "Mi", "Fa", "So", "La", "Ti", "high C", "high D", "high E", "high F", "high G", "high A", "high B", "top C"];
/// The high C: a spin goes no higher.
pub const HIGH_C: u8 = 7;
/// And the Gala no higher than this.
pub const TOP_C: u8 = NOTES.len() as u8 - 1;

/// What a win sung at that note is multiplied by.
pub fn times(note: u8) -> u64 {
    note as u64 + 1
}

/// What three, four, five and six of each pay for every way through them, in hundredths of the bet.
pub const PAYS: [[u32; 4]; KINDS] = [[12, 16, 24, 40], [9, 12, 16, 25], [8, 10, 13, 20], [7, 9, 11, 16], [6, 7, 9, 13], [5, 6, 8, 12], [5, 6, 7, 10], [5, 6, 7, 10]];

/// A way through the Gala: how many spins, and the note it begins at.
#[derive(Clone, Copy, Debug)]
pub struct Aria {
    pub name: &'static str,
    pub spins: u32,
    pub note: u8,
    /// So many spins more for every rose beyond the third.
    pub each: u32,
}

pub const ARIAS: [Aria; 3] = [
    Aria { name: "The Lullaby", spins: 12, note: 0, each: 3 },
    Aria { name: "The Love Song", spins: 8, note: 2, each: 2 },
    Aria { name: "The Showstopper", spins: 5, note: 5, each: 1 },
];

impl Aria {
    /// How many spins it is with so many roses.
    pub fn with(&self, roses: u32) -> u32 {
        self.spins + self.each * roses.saturating_sub(3)
    }
}

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    pub pays: [[u32; 4]; KINDS],
    /// How often each kind comes.
    pub falls: [u32; KINDS],
    /// How often a curtain's up by two, three, four and five places as the reels stop.
    pub open: [u32; 4],
    /// How often they're all the way up, every one of them: out of 1,000 spins, and out of 1,000 of the Gala's.
    pub house: [u32; 2],
    /// How often it's a glass, in every 100,000 places (but the first reel's): as it's played, and from the front row ([`PLAYS`]).
    pub glasses: [u32; 2],
    /// Which note's on it, from the second of the scale on: how often each.
    pub engraved: [u32; 7],
    /// And so many places its shards hit.
    pub shards: [u32; 7],
    /// How often it's a rose, in every 100,000 places: on the reels, and at the Gala.
    pub roses: [u32; 2],
    /// Out of 1,000 spins that won nothing and have a glass standing there: she sings to it.
    pub mood: u32,
    /// So many lamps.
    pub lamps: u32,
    /// An encore begins at this note.
    pub encore: u8,
    /// How often what falls in it is a glass, in every 100,000 places.
    pub encored: u32,
    /// Every way through the Gala: how often it's a glass, in every 100,000 places, as it comes and on opening night.
    pub gala: [[u32; 2]; 3],
    /// The chandelier: so many are crystal in the last spin, besides one on the second and one on the third reel.
    pub finale: u32,
    /// The Gala's no longer than this.
    pub longest: u32,
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

pub const RULES: Rules = Rules {
    pays: PAYS,
    falls: [8, 9, 10, 11, 13, 15, 17, 17],
    open: [22, 45, 24, 9],
    house: [10, 40],
    glasses: [775, 1_818],
    engraved: [30, 24, 18, 12, 8, 5, 3],
    shards: [1, 1, 1, 2, 2, 2, 3],
    roses: [1_450, 900],
    mood: 120,
    lamps: 10,
    encore: 2,
    encored: 378,
    gala: [[1_314, 2_605], [1_877, 3_315], [2_317, 4_091]],
    finale: 1,
    longest: 40,
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 5] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Front row", mark: "", says: "Champagne glasses come far more often.", price: 150, spins: true },
    super::Play { name: "Encore", mark: "", says: "A spin that begins at Mi, with crystal on the reels. It always wins.", price: 2_000, spins: false },
    super::Play { name: "The Gala", mark: "", says: "The bonus, right away.", price: 6_000, spins: false },
    super::Play { name: "Opening Night", mark: "HOT", says: "The bonus, with her note going up two at a time.", price: 15_000, spins: false },
];
#[cfg(test)]
const FRONT: usize = 1;
const ENCORE: usize = 2;
const HOT: usize = 4;

/// One kind that pays: what, on so many reels, by so many ways, and what that pays in hundredths of the bet before her note.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Win {
    pub kind: u8,
    pub reels: u8,
    pub ways: u32,
    pub pays: u64,
}

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// The reels stop: what's there, and how far the curtains are up.
    Reels { grid: Grid, open: Open },
    /// What wins, sung at that note, and what it pays.
    Wins { wins: Vec<Win>, at: Places, note: u8, paid: u64 },
    /// What won has burst, her note's gone up to this, and the curtains by one: what's there now that the rest has fallen.
    Climbs { note: u8, grid: Grid, open: Open },
    /// Those glasses break at her note, and those are what their shards hit: they're all crystal now. (So many lamps are lit with that: all of them, sometimes.)
    Breaks { at: Places, hit: Places, grid: Grid, lamps: u32 },
    /// Nothing's won, and there's a glass: she sings it its note.
    Mood { at: u8, note: u8 },
    /// All the lamps are lit: an encore. So many are lit after it's begun.
    Encore { lamps: u32, note: u8 },
    /// Roses enough.
    Roses { at: Places },
    /// The Gala's about to begin: which aria is to be said.
    Gala { hot: bool, roses: u32 },
    /// That one, then.
    Aria { way: u8, hot: bool, spins: u32, note: u8 },
    /// One of its spins: how many come after it, and whether the chandelier comes down in it.
    Sings { left: u32, last: bool, grid: Grid, open: Open },
    /// Roses are thrown: a spin more for each.
    Thrown { at: Places, left: u32 },
    /// It's over, and what it's come to.
    Over { won: u64 },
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

/// Where the ones are that it's so of.
pub fn places(grid: &Grid, f: impl Fn(u8) -> bool) -> Places {
    grid.iter().enumerate().fold(0, |m, (i, g)| m | u64::from(f(*g)) << i)
}

fn is_glass(s: u8) -> bool {
    s > GLASS && s != HID
}

/// How many ways there are through the reels.
pub fn ways(open: &Open) -> u32 {
    open.iter().map(|h| *h as u32).product()
}

/// What pays, from the first reel on, and where it lies.
pub fn wins(pays: &[[u32; 4]; KINDS], grid: &Grid) -> ([Win; KINDS], usize, Places) {
    // (How many of each there are on every reel, and how many are crystal.)
    let mut of = [[0u32; KINDS + 1]; REELS];
    for (i, s) in grid.iter().enumerate().filter(|(_, s)| **s <= CRYSTAL) {
        of[i / ROWS][*s as usize] += 1;
    }
    let (mut out, mut n, mut at) = ([Win::default(); KINDS], 0, 0);
    for k in 0..KINDS {
        let (mut reels, mut ways) = (0, 1);
        while reels < REELS {
            let here = of[reels][k] + of[reels][CRYSTAL as usize];
            if here == 0 {
                break;
            }
            (reels, ways) = (reels + 1, ways * here);
        }
        if reels >= 3 {
            out[n] = Win { kind: k as u8, reels: reels as u8, ways, pays: pays[k][reels - 3] as u64 * ways as u64 };
            n += 1;
            at |= grid[..reels * ROWS].iter().enumerate().fold(0, |m, (i, s)| m | u64::from(*s == k as u8 || *s == CRYSTAL) << i);
        }
    }
    (out, n, at)
}

/// The reels as they are in the middle of a spin.
struct Stage<'a> {
    r: &'a Rules,
    grid: Grid,
    open: Open,
    note: u8,
    /// How many notes she goes up at a time, and how high at the most.
    step: u8,
    top: u8,
    /// How often it's a glass, and a rose.
    glasses: u32,
    roses: u32,
    /// How many lamps are lit. (At the Gala none of them count.)
    lamps: Option<u32>,
}

impl Stage<'_> {
    /// What comes to a place of that reel.
    fn comes(&self, reel: usize, rose: &mut bool, d: &mut impl Draw) -> u8 {
        let n = d.below(100_000);
        if n < self.roses {
            if !*rose {
                *rose = true;
                return ROSE;
            }
        } else if reel > 0 && n - self.roses < self.glasses {
            return GLASS + 1 + pick(&self.r.engraved, d) as u8;
        }
        pick(&self.r.falls, d) as u8
    }

    /// How far the curtains are up as the reels stop, and what's there.
    fn spins(&mut self, house: u32, d: &mut impl Draw) {
        let full = d.below(1_000) < house;
        for reel in 0..REELS {
            self.open[reel] = if full { ROWS as u8 } else { 2 + pick(&self.r.open, d) as u8 };
            let mut rose = false;
            for row in 0..ROWS {
                self.grid[reel * ROWS + row] = if row < ROWS - self.open[reel] as usize { HID } else { self.comes(reel, &mut rose, d) };
            }
        }
    }

    /// What's to be crystal by itself: one on the second reel and one on the third, and so many more.
    fn sparkles(&mut self, more: u32, d: &mut impl Draw) {
        for reel in [1, 2] {
            let h = self.open[reel] as u32;
            self.grid[reel * ROWS + ROWS - 1 - d.below(h) as usize] = CRYSTAL;
        }
        self.hits(more, d);
    }

    /// So many places that aren't crystal yet are: any that pay, but on the first reel.
    fn hits(&mut self, n: u32, d: &mut impl Draw) -> Places {
        let mut at: [u8; CELLS] = [0; CELLS];
        let mut all = 0;
        for i in (ROWS..CELLS).filter(|i| (self.grid[*i] as usize) < KINDS) {
            (at[all], all) = (i as u8, all + 1);
        }
        let mut hit = 0;
        for k in 0..(n as usize).min(all) {
            at.swap(k, k + d.below((all - k) as u32) as usize);
            self.grid[at[k] as usize] = CRYSTAL;
            hit |= 1 << at[k];
        }
        hit
    }

    /// Every glass she's got to breaks.
    fn breaks(&mut self, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> bool {
        let at = places(&self.grid, |s| is_glass(s) && s - GLASS <= self.note);
        if at == 0 {
            return false;
        }
        let mut n = 0;
        for i in (0..CELLS).filter(|i| at & 1 << i != 0) {
            n += self.r.shards[(self.grid[i] - GLASS) as usize - 1];
            self.grid[i] = CRYSTAL;
        }
        let hit = self.hits(n, d);
        let lamps = self.lamps.as_mut().map_or(0, |l| {
            *l += at.count_ones();
            *l
        });
        tape.add(|| Beat::Breaks { at, hit, grid: self.grid, lamps });
        true
    }

    /// What's burst is gone, her note's higher, the curtains go up, and all falls.
    fn climbs(&mut self, burst: Places, d: &mut impl Draw, tape: &mut impl Tape<Beat>) {
        self.note = (self.note + self.step).min(self.top);
        for reel in 0..REELS {
            let on = reel * ROWS;
            let (mut to, mut rose) = (ROWS, false);
            for row in (0..ROWS).rev() {
                let s = self.grid[on + row];
                if s != HID && burst & 1 << (on + row) == 0 {
                    to -= 1;
                    self.grid[on + to] = s;
                    rose |= s == ROSE;
                }
            }
            self.open[reel] = (self.open[reel] + 1).min(ROWS as u8);
            for row in (0..to).rev() {
                self.grid[on + row] = if row < ROWS - self.open[reel] as usize { HID } else { self.comes(reel, &mut rose, d) };
            }
        }
        tape.add(|| Beat::Climbs { note: self.note, grid: self.grid, open: self.open });
    }

    /// As long as something wins: it's paid, and what comes of it. How much that is.
    fn sings(&mut self, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
        let mut paid = 0;
        loop {
            self.breaks(d, tape);
            let (all, n, at) = wins(&self.r.pays, &self.grid);
            if n == 0 {
                return paid;
            }
            let pays = all[..n].iter().map(|w| w.pays).sum::<u64>() * times(self.note);
            paid += pays;
            tape.add(|| Beat::Wins { wins: all[..n].to_vec(), at, note: self.note, paid: pays });
            // (It can't go on for ever: what's more than a round pays is paid by now.)
            if paid >= self.r.most {
                return paid;
            }
            self.climbs(at, d, tape);
        }
    }
}

/// An encore: from its note, with crystal where it wins and a glass for each of the next three notes.
fn encore(r: &Rules, lamps: Option<u32>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> (u64, u32) {
    let mut s = Stage { r, grid: [HID; CELLS], open: [0; REELS], note: r.encore, step: 1, top: HIGH_C, glasses: 0, roses: 0, lamps };
    tape.add(|| Beat::Encore { lamps: lamps.unwrap_or(0), note: r.encore });
    s.spins(0, d);
    for reel in 0..REELS {
        // (Nobody's encore is sung to a closed curtain.)
        while s.open[reel] < 3 {
            s.open[reel] += 1;
            s.grid[reel * ROWS + ROWS - s.open[reel] as usize] = pick(&r.falls, d) as u8;
        }
    }
    let first = d.below(3) as usize;
    for k in 0..3 {
        let reel = 3 + (first + k) % 3;
        let h = s.open[reel] as u32;
        s.grid[reel * ROWS + ROWS - 1 - d.below(h) as usize] = GLASS + r.encore + 1 + k as u8;
    }
    s.sparkles(0, d);
    s.glasses = r.encored;
    tape.add(|| Beat::Reels { grid: s.grid, open: s.open });
    let paid = s.sings(d, tape);
    (paid, s.lamps.unwrap_or(0))
}

/// Where a round stands with the Gala still to come.
fn asks(paid: u64, hot: bool, roses: u32, kept: u64, tape: &mut impl Tape<Beat>) -> Stand {
    tape.add(|| Beat::Gala { hot, roses });
    Stand { paid, asks: ARIAS.len() as u8, with: roses | u32::from(hot) << 4, kept, ..Default::default() }
}

/// How a round begins: a spin, and an encore if the lights are lit; or what's been bought.
pub fn starts(r: &Rules, play: usize, kept: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Stand {
    if play == ENCORE {
        let (paid, _) = encore(r, None, d, tape);
        return ends(r, paid, kept, tape);
    }
    if play > ENCORE {
        return asks(0, play == HOT, 3, kept, tape);
    }
    let mut s = Stage { r, grid: [HID; CELLS], open: [0; REELS], note: 0, step: 1, top: HIGH_C, glasses: r.glasses[play], roses: r.roses[0], lamps: Some((kept as u32).min(r.lamps - 1)) };
    s.spins(r.house[0], d);
    tape.add(|| Beat::Reels { grid: s.grid, open: s.open });
    let mut paid = s.sings(d, tape);
    if paid == 0 && d.below(1_000) < r.mood {
        // (The lowest there is.)
        if let Some(i) = (0..CELLS).filter(|i| is_glass(s.grid[*i])).min_by_key(|i| s.grid[*i]) {
            s.note = s.grid[i] - GLASS;
            tape.add(|| Beat::Mood { at: i as u8, note: s.note });
            paid = s.sings(d, tape);
        }
    }
    // (Three of them are told of while they lie there: an encore has a stage of its own.)
    let roses = places(&s.grid, |x| x == ROSE);
    if roses.count_ones() >= 3 && paid < r.most {
        tape.add(|| Beat::Roses { at: roses });
    }
    let mut lamps = s.lamps.unwrap_or(0);
    while lamps >= r.lamps && paid < r.most {
        lamps -= r.lamps;
        let (won, lit) = encore(r, Some(lamps), d, tape);
        (paid, lamps) = (paid + won, lit);
    }
    lamps = lamps.min(r.lamps - 1);
    if roses.count_ones() >= 3 && paid < r.most {
        return asks(paid, false, roses.count_ones(), lamps as u64, tape);
    }
    ends(r, paid, lamps as u64, tape)
}

fn ends(r: &Rules, paid: u64, kept: u64, tape: &mut impl Tape<Beat>) -> Stand {
    if paid >= r.most {
        tape.add(|| Beat::Most);
    }
    Stand { paid: paid.min(r.most), kept, ..Default::default() }
}

/// The Gala, this `way`; `paid` is what the round's won before it.
pub fn gala(r: &Rules, way: usize, hot: bool, roses: u32, paid: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
    let a = ARIAS[way];
    let mut left = a.with(roses);
    let mut s = Stage { r, grid: [HID; CELLS], open: [0; REELS], note: a.note, step: 1 + u8::from(hot), top: TOP_C, glasses: r.gala[way][usize::from(hot)], roses: r.roses[1], lamps: None };
    tape.add(|| Beat::Aria { way: way as u8, hot, spins: left, note: a.note });
    let (mut won, mut sung) = (0, 0);
    while left > 0 && paid + won < r.most {
        (left, sung) = (left - 1, sung + 1);
        let last = left == 0;
        if last {
            s.roses = 0;
        }
        s.spins(r.house[1], d);
        if last {
            s.sparkles(r.finale, d);
        }
        tape.add(|| Beat::Sings { left, last, grid: s.grid, open: s.open });
        won += s.sings(d, tape);
        let thrown = places(&s.grid, |x| x == ROSE);
        let more = thrown.count_ones().min(r.longest.saturating_sub(sung + left));
        if !last && more > 0 {
            left += more;
            tape.add(|| Beat::Thrown { at: thrown, left });
        }
    }
    tape.add(|| Beat::Over { won });
    if paid + won >= r.most {
        tape.add(|| Beat::Most);
    }
    (paid + won).min(r.most)
}

/// And how it goes on, by what's been said.
pub fn goes_on(r: &Rules, s: Stand, way: u8, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Stand {
    Stand { paid: gala(r, way as usize, s.with >> 4 & 1 == 1, s.with & 0xf, s.paid, d, tape), kept: s.kept, ..Default::default() }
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
                "open" => r.open = v.try_into().unwrap(),
                "house" => r.house = v.try_into().unwrap(),
                "glasses" => r.glasses = v.try_into().unwrap(),
                "engraved" => r.engraved = v.try_into().unwrap(),
                "shards" => r.shards = v.try_into().unwrap(),
                "roses" => r.roses = v.try_into().unwrap(),
                "mood" => r.mood = v[0],
                "lamps" => r.lamps = v[0],
                "encore" => r.encore = v[0] as u8,
                "encored" => r.encored = v[0],
                "gala" => r.gala[at[0]] = v.try_into().unwrap(),
                "finale" => r.finale = v[0],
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

    /// What each part of it is worth (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 1_000_000), lab::env("T", 8));
        #[derive(Default, Clone)]
        struct Got {
            spin: Sum,
            encore: Sum,
            mood: Sum,
            /// How far she got, by the spin (0: nothing won).
            high: [u64; 9],
            /// What a win at each note pays before the note, and by how many ways.
            at: [(f64, f64); 8],
            glasses: u64,
            broken: u64,
            moods: u64,
            encores: u64,
            roses: [u64; 7],
            whole: Sum,
        }
        let r = rules();
        for (play, name) in [(0, "as it's played"), (FRONT, "the front row")] {
            let (mut g, rr) = (Got::default(), r.clone());
            lab::many(
                t,
                move |k| {
                    let (r, mut d, mut g, mut kept) = (rr.clone(), Quick(k * 7_919 + 17), Got::default(), 0);
                    for _ in 0..n {
                        let mut tape = Vec::new();
                        let s = starts(&r, play, kept, &mut d, &mut tape);
                        kept = s.kept;
                        let (mut spin, mut enc, mut mood, mut high) = (0, 0, 0, 0);
                        let (mut in_encore, mut in_mood) = (false, false);
                        for b in &tape {
                            match b {
                                Beat::Wins { paid, note, wins, .. } => {
                                    if !in_encore && !in_mood {
                                        let a = &mut g.at[*note as usize];
                                        *a = (a.0 + (*paid / times(*note)) as f64 / 100.0, a.1 + wins.iter().map(|w| w.ways as f64).sum::<f64>());
                                    }
                                    if in_encore {
                                        enc += paid;
                                    } else if in_mood {
                                        mood += paid;
                                    } else {
                                        spin += paid;
                                    }
                                    if !in_encore {
                                        high = high.max(*note as usize + 1);
                                    }
                                }
                                Beat::Breaks { at, .. } if !in_encore => g.broken += at.count_ones() as u64,
                                Beat::Mood { .. } => {
                                    in_mood = true;
                                    g.moods += 1;
                                }
                                Beat::Encore { .. } => {
                                    in_encore = true;
                                    g.encores += 1;
                                }
                                Beat::Roses { at } => g.roses[at.count_ones() as usize] += 1,
                                Beat::Reels { grid, .. } if !in_encore => g.glasses += places(grid, is_glass).count_ones() as u64,
                                _ => {}
                            }
                        }
                        g.high[high] += 1;
                        g.spin.add(spin);
                        g.encore.add(enc);
                        g.mood.add(mood);
                        g.whole.add(spin + enc + mood);
                    }
                    g
                },
                |a| {
                    g.spin.and(&a.spin);
                    g.encore.and(&a.encore);
                    g.mood.and(&a.mood);
                    g.whole.and(&a.whole);
                    g.high.iter_mut().zip(a.high).for_each(|(x, y)| *x += y);
                    g.at.iter_mut().zip(a.at).for_each(|(x, y)| *x = (x.0 + y.0, x.1 + y.1));
                    g.roses.iter_mut().zip(a.roses).for_each(|(x, y)| *x += y);
                    (g.glasses, g.broken, g.moods, g.encores) = (g.glasses + a.glasses, g.broken + a.broken, g.moods + a.moods, g.encores + a.encores);
                },
            );
            let all = g.spin.n as f64;
            println!("{name}:");
            g.whole.says("without the Gala");
            println!("    under {}", g.whole.low());
            g.spin.says("the spin");
            g.mood.says("her mood");
            g.encore.says("the encore");
            println!("  how high: {}", (1..9).map(|i| format!("{} {:.1}", NOTES[i - 1], all / g.high[i..].iter().sum::<u64>().max(1) as f64)).collect::<Vec<_>>().join(", "));
            println!("  each: {}", (0..8).map(|i| { let n = g.high[i + 1..].iter().sum::<u64>().max(1) as f64; format!("{} {:.2} by {:.1} ways", NOTES[i], g.at[i].0 / n, g.at[i].1 / n) }).collect::<Vec<_>>().join(", "));
            println!("  a glass lands 1 in {:.1}, one breaks 1 in {:.1}, a mood 1 in {:.0}, an encore 1 in {:.0} (worth {:.1})", all / g.glasses as f64, all / g.broken as f64, all / g.moods.max(1) as f64, all / g.encores.max(1) as f64, g.encore.paid / g.encores.max(1) as f64);
            let gala = g.roses[3..].iter().sum::<u64>() as f64 / all;
            println!("  roses 3: 1 in {:.0}, 4: 1 in {:.0}, 5: 1 in {:.0}, 6: 1 in {:.0}", all / g.roses[3] as f64, all / g.roses[4] as f64, all / g.roses[5].max(1) as f64, all / g.roses[6].max(1) as f64);
            let at = gala * PLAYS[3].price as f64 * 0.0099;
            println!("  the Gala 1 in {:.1}: at its price that's {at:.4}, and with it {:.4} of {}", 1.0 / gala, (g.whole.mean() + at) / PLAYS[play].price as f64 * 100.0, PLAYS[play].price);
        }
        {
            let (mut s, rr) = (Sum::default(), r.clone());
            lab::many(t, move |k| {
                let (mut d, mut s) = (Quick(k * 31 + 5), Sum::default());
                (0..n / 4).for_each(|_| s.add(starts(&rr, ENCORE, 0, &mut d, &mut Silent).paid));
                s
            }, |a| s.and(&a));
            s.says("an encore bought");
            println!("    under {}", s.low());
        }
        for hot in [false, true] {
            for way in 0..3 {
                #[derive(Default)]
                struct Ga {
                    s: Sum,
                    spins: u64,
                    note: [u64; 15],
                    finale: f64,
                }
                let (mut g, rr, m) = (Ga::default(), r.clone(), n / 40);
                lab::many(
                    t,
                    move |k| {
                        let (mut d, mut g) = (Quick(k * 104_729 + 5 + way as u64), Ga::default());
                        for _ in 0..m {
                            let mut tape = Vec::new();
                            g.s.add(gala(&rr, way, hot, 3, 0, &mut d, &mut tape));
                            let (mut note, mut last) = (0, false);
                            for b in &tape {
                                match b {
                                    Beat::Sings { last: l, .. } => {
                                        g.spins += 1;
                                        last = *l;
                                    }
                                    Beat::Wins { note: at, paid, .. } => {
                                        note = *at as usize;
                                        g.finale += if last { *paid as f64 / 100.0 } else { 0.0 };
                                    }
                                    _ => {}
                                }
                            }
                            g.note[note] += 1;
                        }
                        g
                    },
                    |a| {
                        g.s.and(&a.s);
                        (g.spins, g.finale) = (g.spins + a.spins, g.finale + a.finale);
                        g.note.iter_mut().zip(a.note).for_each(|(x, y)| *x += y);
                    },
                );
                let all = g.s.n as f64;
                g.s.says(&format!("{}{} {}", ARIAS[way].name, if hot { " hot" } else { "" }, r.gala[way][usize::from(hot)]));
                println!("    under {}", g.s.low());
                println!("    {:.1} spins, the finale's {:.0}% of it; as high as {}", g.spins as f64 / all, g.finale / g.s.paid * 100.0, g.note.iter().enumerate().filter(|x| *x.1 > 0).map(|(i, n)| format!("×{} {:.0}%", i + 1, *n as f64 / all * 100.0)).collect::<Vec<_>>().join(" "));
            }
        }
    }

    /// The numbers it's to have (`N` rounds of each on each of `T` threads), one after another: how often a glass comes in an encore, every way through the Gala, and as it's played.
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 100_000), rules());
        let what = std::env::var("WHAT").unwrap_or_else(|_| "encored gala glasses".into());
        if what.contains("encored") {
            let was = r.clone();
            let x = lab::solve("encored", PLAYS[ENCORE].price as f64 * 0.0099, 0.0, 9_000.0, move |x| {
                let mut r = was.clone();
                r.encored = x as u32;
                lab::worth(n, move |d| encore(&r, None, d, &mut Silent).0)
            });
            r.encored = x.round() as u32;
        }
        if what.contains("gala") {
            for hot in [false, true] {
                for way in 0..3 {
                    let was = r.clone();
                    let x = lab::solve(&format!("{}{}", ARIAS[way].name, if hot { " hot" } else { "" }), PLAYS[if hot { HOT } else { 3 }].price as f64 * 0.0099, 0.0, 12_000.0, move |x| {
                        let mut r = was.clone();
                        r.gala[way][usize::from(hot)] = x as u32;
                        lab::worth(n / 2, move |d| gala(&r, way, hot, 3, 0, d, &mut Silent))
                    });
                    r.gala[way][usize::from(hot)] = x.round() as u32;
                }
            }
        }
        if what.contains("glasses") {
            for play in [0, FRONT] {
                let was = r.clone();
                let x = lab::solve(["glasses", "glasses from the front row"][play], PLAYS[play].price as f64 * 0.0099, 100.0, 9_000.0, move |x| {
                    let mut r = was.clone();
                    r.glasses[play] = x as u32;
                    whole(&r, play, n * 10)
                });
                r.glasses[play] = x.round() as u32;
            }
        }
        println!("encored {}\nglasses {:?}\ngala {:?}", r.encored, r.glasses, r.gala);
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

    /// Every way through the reels counts, crystal goes for any of them, a reel without one ends it, and what's behind the curtain is nothing at all.
    #[test]
    fn what_pays() {
        // (Nothing wins but what's put there: the first three reels have nothing in common.)
        let quiet: Grid = std::array::from_fn(|i| [[MASK, FAN], [PERFUME, BOTTLE], [TICKET, VIOLIN], [MASK, FAN], [PERFUME, BOTTLE], [TICKET, VIOLIN]][i / ROWS][i % ROWS % 2]);
        assert_eq!(wins(&PAYS, &quiet).1, 0);
        let mut g = quiet;
        for i in [0, 1, 7, 11, 12, 13] {
            g[i] = TIARA;
        }
        let (w, n, at) = wins(&PAYS, &g);
        assert_eq!((n, w[0], at), (1, Win { kind: TIARA, reels: 3, ways: 6, pays: 6 * PAYS[0][0] as u64 }, 0b01110_00100_00011));
        // (Crystal on the fourth, and one more tiara on the fifth.)
        (g[16], g[24]) = (CRYSTAL, TIARA);
        let (w, n, at) = wins(&PAYS, &g);
        assert_eq!((n, w[0].reels, w[0].ways, w[0].pays, at.count_ones()), (1, 5, 6, 6 * PAYS[0][2] as u64, 8));
        // (Two reels, and then none; or the third's behind the curtain.)
        let mut g = quiet;
        for i in [0, 5, 15] {
            g[i] = TIARA;
        }
        assert_eq!(wins(&PAYS, &g).1, 0);
        g[10] = HID;
        assert_eq!(wins(&PAYS, &g).1, 0);
        // (Crystal on the second and the third: all there is on the first wins, on into the fourth.)
        let mut g = quiet;
        (g[8], g[11]) = (CRYSTAL, CRYSTAL);
        let (w, n, _) = wins(&PAYS, &g);
        assert_eq!((n, w[0], w[1].kind, w[1].ways), (2, Win { kind: MASK, reels: 4, ways: 9, pays: 9 * PAYS[MASK as usize][1] as u64 }, FAN, 4));
        // (Neither a glass nor a rose is anything but itself.)
        let mut g = [ROSE; CELLS];
        assert_eq!(wins(&PAYS, &g).1, 0);
        (0..CELLS).for_each(|i| g[i] = GLASS + 1 + (i % 7) as u8);
        assert_eq!(wins(&PAYS, &g).1, 0);
        // (More of the dear ones pays more, and more reels do.)
        for k in 0..KINDS {
            assert!(PAYS[k].windows(2).all(|p| p[0] < p[1]) && (k == 0 || (0..4).all(|i| PAYS[k][i] <= PAYS[k - 1][i])), "{k}");
        }
    }

    /// What's been seen of a round as it's told: where everything lies, and what it's come to.
    struct Seen {
        grid: Grid,
        open: Open,
        note: u8,
        step: u8,
        top: u8,
        lamps: u32,
        won: u64,
        /// What the encore under way has won, or the spin of the Gala.
        here: u64,
    }

    impl Seen {
        /// There's only what may be where it is: nothing to be seen behind a curtain, crystal and glasses never on the first reel, one rose to a reel.
        fn fits(&self) {
            for reel in 0..REELS {
                let col = &self.grid[reel * ROWS..][..ROWS];
                let hid = ROWS - self.open[reel] as usize;
                assert!((2..=ROWS as u8).contains(&self.open[reel]));
                assert!(col.iter().enumerate().all(|(row, s)| (row < hid) == (*s == HID)), "{col:?} open {}", self.open[reel]);
                assert!(col.iter().filter(|s| **s == ROSE).count() <= 1);
                assert!(reel > 0 || !col.iter().any(|s| *s == CRYSTAL || is_glass(*s)));
                assert!(col.iter().all(|s| *s == HID || (*s as usize) < KINDS || *s == CRYSTAL || *s == ROSE || (GLASS + 1..=GLASS + 7).contains(s)));
            }
        }

        /// One beat more. What's told has to follow from what was there.
        fn sees(&mut self, b: &Beat) {
            match b {
                Beat::Reels { grid, open } | Beat::Sings { grid, open, .. } => {
                    (self.grid, self.open, self.here) = (*grid, *open, 0);
                    self.fits();
                }
                Beat::Wins { wins: w, at, note, paid } => {
                    let (all, n, is) = wins(&PAYS, &self.grid);
                    assert!(n > 0 && (&all[..n], is, self.note) == (&w[..], *at, *note));
                    assert_eq!(*paid, w.iter().map(|w| w.pays).sum::<u64>() * times(*note));
                    (self.won, self.here) = (self.won + paid, self.here + paid);
                }
                Beat::Climbs { note, grid, open } => {
                    let (_, n, burst) = wins(&PAYS, &self.grid);
                    assert!(n > 0, "she climbs when something's won");
                    assert_eq!(*note, (self.note + self.step).min(self.top));
                    for reel in 0..REELS {
                        assert_eq!(open[reel], (self.open[reel] + 1).min(ROWS as u8));
                        // (What didn't burst has fallen, and lies there in the order it did.)
                        let stays: Vec<u8> = (reel * ROWS..(reel + 1) * ROWS).filter(|i| self.grid[*i] != HID && burst & 1 << i == 0).map(|i| self.grid[i]).collect();
                        assert_eq!(&grid[(reel + 1) * ROWS - stays.len()..(reel + 1) * ROWS], &stays[..]);
                    }
                    (self.note, self.grid, self.open) = (*note, *grid, *open);
                    self.fits();
                }
                Beat::Breaks { at, hit, grid, lamps } => {
                    assert_eq!(*at, places(&self.grid, |s| is_glass(s) && s - GLASS <= self.note));
                    let shards: u32 = (0..CELLS).filter(|i| at & 1 << i != 0).map(|i| RULES.shards[(self.grid[i] - GLASS) as usize - 1]).sum();
                    assert!(*at != 0 && at & hit == 0 && hit.count_ones() <= shards);
                    for i in 0..CELLS {
                        let was = self.grid[i];
                        if (at | hit) & 1 << i != 0 {
                            assert!(grid[i] == CRYSTAL && (is_glass(was) || (was as usize) < KINDS));
                        } else {
                            assert_eq!(grid[i], was);
                        }
                    }
                    if self.lamps != u32::MAX {
                        self.lamps += at.count_ones();
                        assert_eq!(self.lamps, *lamps);
                    }
                    self.grid = *grid;
                    self.fits();
                }
                Beat::Mood { at, note } => {
                    assert!(self.here == 0 && wins(&PAYS, &self.grid).1 == 0);
                    assert_eq!(self.grid[*at as usize], GLASS + note);
                    self.note = *note;
                }
                Beat::Encore { lamps, note } => {
                    assert_eq!(wins(&PAYS, &self.grid).1, 0, "the spin's over when an encore begins");
                    if self.lamps != u32::MAX {
                        assert!(self.lamps >= RULES.lamps && *lamps == self.lamps - RULES.lamps);
                        self.lamps = *lamps;
                    }
                    (self.note, self.here) = (*note, 0);
                }
                _ => {}
            }
        }
    }

    /// What's told of a round is all there was: every win by what lies there and the note she's at, every glass at its note, and what it comes to is what it paid. An encore wins something every time.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut seen, mut kept) = ([0u32; 8], 0);
        for n in 0..40_000u64 {
            let (mut d, mut tape, play) = (Quick(n), Vec::new(), (n % 3) as usize);
            let s = starts(&RULES, play, kept, &mut d, &mut tape);
            let mut is = Seen { grid: [HID; CELLS], open: [2; REELS], note: 0, step: 1, top: HIGH_C, lamps: if play == ENCORE { u32::MAX } else { kept as u32 }, won: 0, here: 0 };
            let mut encore = false;
            for (i, b) in tape.iter().enumerate() {
                is.sees(b);
                match b {
                    Beat::Breaks { .. } => seen[0] += 1,
                    Beat::Mood { .. } => seen[1] += 1,
                    Beat::Encore { .. } => (seen[2], encore) = (seen[2] + 1, true),
                    Beat::Climbs { note: HIGH_C, .. } => seen[3] += 1,
                    Beat::Roses { at } => {
                        assert_eq!(*at, places(&is.grid, |s| s == ROSE), "they lie there as they're told of");
                        assert!(at.count_ones() >= 3);
                        seen[4] += 1;
                    }
                    _ => {}
                }
                if encore && !matches!(b, Beat::Encore { .. }) && matches!(tape.get(i + 1), None | Some(Beat::Encore { .. } | Beat::Roses { .. } | Beat::Gala { .. })) && !matches!(b, Beat::Roses { .. } | Beat::Gala { .. } | Beat::Most) {
                    assert!(is.here > 0, "an encore wins: {tape:?}");
                }
            }
            assert_eq!((is.won.min(RULES.most), s.asks > 0), (s.paid, matches!(tape.last(), Some(Beat::Gala { .. }))), "{n}");
            assert!(s.kept < RULES.lamps as u64);
            if play == ENCORE {
                assert_eq!(s.kept, kept, "what's bought leaves the lamps alone");
            } else {
                assert_eq!(is.lamps.min(RULES.lamps - 1) as u64, s.kept);
                kept = s.kept;
            }
        }
        for n in 0..6_000u64 {
            let (mut d, mut tape, way, hot) = (Quick(n + 1_000_000), Vec::new(), (n % 3) as usize, n % 2 == 0);
            let roses = 3 + (n % 4) as u32;
            let paid = gala(&RULES, way, hot, roses, 700, &mut d, &mut tape);
            let Beat::Aria { spins, note, .. } = tape[0] else { panic!("{:?}", tape[0]) };
            assert_eq!((spins, note), (ARIAS[way].with(roses), ARIAS[way].note));
            let mut is = Seen { grid: [HID; CELLS], open: [2; REELS], note, step: 1 + u8::from(hot), top: TOP_C, lamps: u32::MAX, won: 0, here: 0 };
            let (mut left, mut sung, mut last) = (spins, 0, false);
            for b in &tape {
                is.sees(b);
                match b {
                    Beat::Sings { left: l, last: is_last, .. } => {
                        assert!(!last && *l == left - 1 && *is_last == (*l == 0));
                        (left, last, sung) = (*l, *is_last, sung + 1);
                    }
                    Beat::Thrown { at, left: l } => {
                        assert_eq!(*at, places(&is.grid, |s| s == ROSE));
                        assert!(*l > left && *l - left <= at.count_ones());
                        left = *l;
                        seen[5] += 1;
                    }
                    Beat::Over { won } => {
                        assert_eq!(*won, is.won);
                        // (The chandelier's come down: the last spin wins, always. Unless it's paid all there is before.)
                        assert!((last && is.here > 0) || paid == RULES.most, "{tape:?}");
                        seen[6] += u32::from(is.note == TOP_C);
                    }
                    _ => {}
                }
            }
            assert_eq!((is.won + 700).min(RULES.most), paid);
            assert!(sung <= RULES.longest);
            seen[7] = seen[7].max(sung);
        }
        assert!(seen[0] > 5_000 && seen[1] > 50 && seen[2] > 13_000 && seen[3] > 100 && seen[4] > 50 && seen[5] > 1_000 && seen[6] > 100 && seen[7] > 15, "{seen:?}");
    }

    const PROVED: Proved = Proved("a763401041aa7b68", &[0.99001, 0.99011, 0.99013, 0.98995, 0.98985]);

    #[test]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {ARIAS:?} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }
}
