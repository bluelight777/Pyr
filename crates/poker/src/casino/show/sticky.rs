//! Sticky Fingers (0.18): what he grabs sticks, and the rest opens again.
//!
//! A wall of twenty deposit boxes. With every spin some of their doors spring open, and there's something in each. Three alike or more, wherever they are, and he grabs them: they stick to his fingers,
//! while all the other doors shut and open again, for as long as that brings him one more. Then he's paid for how many he has. The raccoon goes for anything, and every one of them makes it all worth once
//! more. And with a bowl of the old lady's soup in one of the boxes he has another go when nothing new has come.
//!
//! All that he's grabbed goes in the sack, and stays there from one spin to the next and from one day to the next (each bet has its own, and each way to spin). When it's full it tears, and he begins with
//! all that pours out of it: so many of a kind, there already.
//!
//! Three keys are the heist. What he's after is theirs to say: the silver, the jewels or the crown. What he grabs stays stuck till morning, and every spin pays for all of it. A wall he's cleaned out is
//! paid, and what's behind the next one is worth more. Whatever he's after, it's worth the same.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const COLS: usize = 5;
pub const ROWS: usize = 4;
pub const BOXES: usize = COLS * ROWS;

/// Which boxes: a bit each, the first column's first.
pub type Places = u32;
/// What's in each of them (0: its door's shut).
pub type Boxes = [u8; BOXES];

/// All of them.
pub const ALL: Places = (1 << BOXES) - 1;

pub const TEAPOT: u8 = 1;
pub const WATCH: u8 = 2;
pub const PEARLS: u8 = 3;
pub const EMERALD: u8 = 4;
pub const RUBY: u8 = 5;
pub const GOLD: u8 = 6;
pub const DIAMOND: u8 = 7;
pub const CROWN: u8 = 8;
/// It goes for anything, and makes all of it worth once more.
pub const RACCOON: u8 = 9;
/// Another go when nothing new has come.
pub const SOUP: u8 = 10;
/// Three of them are the heist.
pub const KEY: u8 = 11;

/// How many kinds of loot there are.
pub const KINDS: usize = 8;
/// He doesn't put his hand out for fewer than this.
pub const LEAST: usize = 3;
/// So many keys.
pub const KEYS: u32 = 3;

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    /// What so many of the cheapest kind pay, from three to twenty, in hundredths of the bet.
    pub by: [u32; BOXES - LEAST + 1],
    /// How much more each kind's worth than that, in tenths.
    pub worth: [u32; KINDS],
    /// How often each kind's behind a door, in every 100,000 (what's left over: the door stays shut).
    pub falls: [u32; KINDS],
    pub raccoon: u32,
    /// And soup, as it's played and with soup first.
    pub soup: [u32; 2],
    pub key: u32,
    /// How much the sack holds before it tears.
    pub sack: u32,
    /// How many are in the boxes then, in thousandths (so many for sure, and one more so often), and how often it's each kind.
    pub tear: u32,
    pub tears: [u32; KINDS],
    /// What he can be after.
    pub ways: [Way; 3],
    /// How often there's soup behind a door at night, and a key (which is a spin more).
    pub night: [u32; 2],
    /// How many of those who are his from the first are raccoons, in a big heist.
    pub gang: u32,
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

/// What he can be after in a heist.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    /// How many spins the night has.
    pub spins: u32,
    pub kind: u8,
    /// How many are his from the first, and how often there's one behind a door, in every 100,000: as it comes, and in a big heist.
    pub first: [u32; 2],
    pub chance: [u32; 2],
    /// How often there's a raccoon.
    pub raccoon: u32,
}

pub const RULES: Rules = Rules {
    by: [10, 12, 15, 18, 22, 28, 35, 50, 70, 100, 150, 220, 350, 550, 900, 1_500, 3_000, 10_000],
    worth: [10, 13, 17, 23, 32, 45, 70, 120],
    falls: [5_610, 5_190, 4_680, 4_170, 3_660, 3_150, 2_640, 2_130],
    raccoon: 900,
    soup: [403, 1_051],
    key: 650,
    sack: 100,
    tear: 13_572,
    tears: [12, 12, 12, 12, 12, 12, 10, 8],
    ways: [
        Way { spins: 10, kind: TEAPOT, first: [4, 6], chance: [7_469, 7_196], raccoon: 100 },
        Way { spins: 8, kind: RUBY, first: [4, 5], chance: [4_030, 4_434], raccoon: 600 },
        Way { spins: 6, kind: CROWN, first: [3, 4], chance: [1_709, 2_146], raccoon: 1_200 },
    ],
    night: [1_000, 400],
    gang: 2,
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 5] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Soup first", mark: "", says: "There's soup in the boxes three times as often.", price: 150, spins: true },
    super::Play { name: "Full sack", mark: "", says: "The sack's full, and it tears right away.", price: 1_000, spins: false },
    super::Play { name: "The heist", mark: "", says: "Everything he grabs stays till morning.", price: 7_500, spins: false },
    super::Play { name: "The big heist", mark: "HOT", says: "A night with two raccoons from the first, and more in the boxes.", price: 20_000, spins: false },
];

const FIRST: usize = 1;
const TORN: usize = 2;
const HEIST: usize = 3;
const BIG: usize = 4;

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// Those doors shut and open again (some stay shut): what's in every box now.
    Opens { at: Places, boxes: Boxes },
    /// He grabs those: what he's after, how many he has with them (raccoons too), how many times over it's worth, and what it comes to as it stands.
    Grabs { kind: u8, at: Places, n: u32, times: u32, pays: u64 },
    /// Nothing new has come. He has that bowl of soup, and another go.
    Soup { at: u8 },
    /// Nothing more comes: what he has is paid.
    Pays { kind: u8, n: u32, times: u32, pays: u64 },
    /// It's all gone in the sack: so much is in there now.
    Sack { holds: u32 },
    /// The sack's full and tears: what's poured out of it, and where it lies.
    Tears { kind: u8, at: Places, boxes: Boxes },
    /// The spin's over, and what it's won.
    Over { paid: u64 },
    /// It's the heist: what he's after is to be said. Where the keys are that brought it (none: it's bought).
    Heist { at: Places, big: bool },
    /// The night begins: what he's after, how many spins there are, and what's his already.
    Night { way: u8, big: bool, kind: u8, spins: u32, at: Places, boxes: Boxes },
    /// A spin of the night: so many are left after it.
    Turn { left: u32 },
    /// Those keys are a spin more, each: so many are left now.
    Keys { at: Places, left: u32 },
    /// There's nothing left in that wall: the next one's worth so many times, and what's his already there.
    Cleaned { walls: u32, at: Places, boxes: Boxes },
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

/// In thousandths: so much for sure, and one more so often.
fn about(thousandths: u32, d: &mut impl Draw) -> u32 {
    thousandths / 1_000 + u32::from(d.below(1_000) < thousandths % 1_000)
}

/// What so many of a kind pay, in hundredths of the bet.
pub fn worth(r: &Rules, kind: u8, n: u32) -> u64 {
    match (n as usize).checked_sub(LEAST) {
        Some(i) => (r.by[i] as u64 * r.worth[kind as usize - 1] as u64 + 5) / 10,
        None => 0,
    }
}

/// What's behind the doors, how often, in every 100,000: up to each of them, in the order of their numbers.
type Odds = [u32; KEY as usize];

fn odds(falls: &[u32; KINDS], raccoon: u32, soup: u32, key: u32) -> Odds {
    let mut up = 0;
    std::array::from_fn(|i| {
        up += match i {
            0..KINDS => falls[i],
            8 => raccoon,
            9 => soup,
            _ => key,
        };
        up
    })
}

/// What's under way.
struct Work<'a> {
    r: &'a Rules,
    boxes: Boxes,
    /// What's stuck to his fingers, where there's a key, and where there's soup.
    stuck: Places,
    keys: Places,
    soup: Places,
    /// What's been paid, in hundredths of the bet.
    paid: u64,
}

impl<'a> Work<'a> {
    fn new(r: &'a Rules, paid: u64) -> Self {
        Work { r, boxes: [0; BOXES], stuck: 0, keys: 0, soup: 0, paid }
    }

    fn places(&self, what: u8) -> Places {
        self.boxes.iter().enumerate().fold(0, |m, (i, b)| m | Places::from(*b == what) << i)
    }

    fn times(&self) -> u32 {
        1 + (self.places(RACCOON) & self.stuck).count_ones()
    }

    /// Every door that isn't held shuts and opens again.
    fn opens<B: Tape<Beat>>(&mut self, odds: &Odds, d: &mut impl Draw, tape: &mut B) {
        let at = ALL & !(self.stuck | self.keys | self.soup);
        let mut m = at;
        while m != 0 {
            let i = m.trailing_zeros() as usize;
            m &= m - 1;
            let n = d.below(100_000);
            let what = odds.iter().position(|up| n < *up).map_or(0, |i| i as u8 + 1);
            self.boxes[i] = what;
            match what {
                SOUP => self.soup |= 1 << i,
                KEY => self.keys |= 1 << i,
                _ => {}
            }
        }
        let boxes = self.boxes;
        tape.add(|| Beat::Opens { at, boxes });
    }

    /// What he goes for of what there is: what's worth the most as it lies there, with the raccoons.
    fn after(&self) -> Option<u8> {
        let mut n = [0u32; KEY as usize + 1];
        self.boxes.iter().for_each(|b| n[*b as usize] += 1);
        let raccoons = n[RACCOON as usize];
        (TEAPOT..=CROWN).filter(|k| n[*k as usize] + raccoons >= LEAST as u32).max_by_key(|k| (worth(self.r, *k, n[*k as usize] + raccoons), *k))
    }

    /// A go at it: he grabs what comes, for as long as anything does (and has his soup when it doesn't). What he's after, if he's found anything.
    fn goes<B: Tape<Beat>>(&mut self, mut kind: Option<u8>, walls: u32, odds: &Odds, d: &mut impl Draw, tape: &mut B) -> Option<u8> {
        while self.stuck != ALL {
            self.opens(odds, d, tape);
            kind = kind.or_else(|| self.after());
            let new = kind.map_or(0, |k| (self.places(k) | self.places(RACCOON)) & !self.stuck);
            if new != 0 {
                self.stuck |= new;
                let (kind, n, times) = (kind.unwrap(), self.stuck.count_ones(), self.times() * walls);
                let pays = worth(self.r, kind, n) * times as u64;
                tape.add(|| Beat::Grabs { kind, at: new, n, times, pays });
            } else if self.soup != 0 {
                let at = self.soup.trailing_zeros() as u8;
                self.soup &= self.soup - 1;
                self.boxes[at as usize] = 0;
                tape.add(|| Beat::Soup { at });
            } else {
                break;
            }
        }
        kind
    }

    /// What he has is paid. How many there are of it.
    fn pays<B: Tape<Beat>>(&mut self, kind: u8, walls: u32, tape: &mut B) -> u32 {
        let (n, times) = (self.stuck.count_ones(), self.times() * walls);
        let pays = (worth(self.r, kind, n) * times as u64).min(self.r.most.saturating_sub(self.paid));
        self.paid += pays;
        tape.add(|| Beat::Pays { kind, n, times, pays });
        n
    }

    /// So many boxes that are free, with that in them, are his.
    fn has(&mut self, n: u32, kind: u8, d: &mut impl Draw) -> Places {
        let mut at = 0;
        for _ in 0..n {
            let i = any(ALL & !(self.stuck | self.keys | self.soup), d);
            self.boxes[i] = kind;
            (self.stuck, at) = (self.stuck | 1 << i, at | 1 << i);
        }
        at
    }

    /// The sack tears, and he begins with what was in it.
    fn torn<B: Tape<Beat>>(&mut self, odds: &Odds, d: &mut impl Draw, tape: &mut B) {
        // (Only the keys stay where they are.)
        (self.stuck, self.soup) = (0, 0);
        (0..BOXES).filter(|i| self.keys >> i & 1 == 0).for_each(|i| self.boxes[i] = 0);
        let (kind, n) = (1 + pick(&self.r.tears, d) as u8, about(self.r.tear, d));
        let at = self.has(n.min(BOXES as u32 - self.keys.count_ones()), kind, d);
        let boxes = self.boxes;
        tape.add(|| Beat::Tears { kind, at, boxes });
        self.goes(Some(kind), 1, odds, d, tape);
        self.pays(kind, 1, tape);
    }
}

/// A spin: what it's paid, what's in the sack after it, and where there are keys.
fn spin<B: Tape<Beat>>(r: &Rules, play: usize, kept: u32, d: &mut impl Draw, tape: &mut B) -> (u64, u32, Places) {
    let mut w = Work::new(r, 0);
    let odds = odds(&r.falls, r.raccoon, r.soup[usize::from(play == FIRST)], r.key);
    let mut holds = kept.min(r.sack - 1);
    if play == TORN {
        w.torn(&odds, d, tape);
        holds = kept;
    } else if let Some(kind) = w.goes(None, 1, &odds, d, tape) {
        holds += w.pays(kind, 1, tape);
        let full = holds >= r.sack;
        tape.add(|| Beat::Sack { holds });
        if full {
            holds = 0;
            w.torn(&odds, d, tape);
        }
    }
    let paid = w.paid;
    tape.add(|| Beat::Over { paid });
    (paid, holds, w.keys)
}

/// The heist, from dusk to dawn: what it's paid.
fn night<B: Tape<Beat>>(r: &Rules, way: usize, big: bool, more: u32, paid: u64, d: &mut impl Draw, tape: &mut B) -> u64 {
    let Way { spins, kind, first, chance, raccoon } = r.ways[way.min(2)];
    let b = usize::from(big);
    let mut falls = [0; KINDS];
    falls[kind as usize - 1] = chance[b];
    let odds = odds(&falls, raccoon, r.night[0], r.night[1]);
    let (mut w, mut walls, mut left) = (Work::new(r, paid), 1, spins + more);
    let mut at = w.has(first[b], kind, d);
    if big {
        at |= w.has(r.gang, RACCOON, d);
    }
    let boxes = w.boxes;
    tape.add(|| Beat::Night { way: way as u8, big, kind, spins: left, at, boxes });
    while left > 0 && w.paid < r.most {
        left -= 1;
        tape.add(|| Beat::Turn { left });
        w.goes(Some(kind), walls, &odds, d, tape);
        if w.keys != 0 {
            let at = w.keys;
            left += at.count_ones();
            (0..BOXES).filter(|i| at >> i & 1 != 0).for_each(|i| w.boxes[i] = 0);
            w.keys = 0;
            tape.add(|| Beat::Keys { at, left });
        }
        let n = w.pays(kind, walls, tape);
        if n == BOXES as u32 && left > 0 {
            walls += 1;
            (w.stuck, w.boxes) = (0, [0; BOXES]);
            let at = w.has(first[b], kind, d);
            let boxes = w.boxes;
            tape.add(|| Beat::Cleaned { walls, at, boxes });
        }
    }
    if w.paid >= r.most {
        tape.add(|| Beat::Most);
    }
    w.paid
}

/// A round as it begins: a spin, a sack that tears, or the heist bought.
pub fn starts<B: Tape<Beat>>(r: &Rules, play: usize, kept: u64, d: &mut impl Draw, tape: &mut B) -> super::Stand {
    if play >= HEIST {
        let big = play == BIG;
        tape.add(|| Beat::Heist { at: 0, big });
        return super::Stand { asks: 3, with: u32::from(big), kept, ..Default::default() };
    }
    let (paid, holds, keys) = spin(r, play, kept as u32, d, tape);
    let more = keys.count_ones().checked_sub(KEYS);
    if more.is_some() {
        tape.add(|| Beat::Heist { at: keys, big: false });
    }
    super::Stand { paid, asks: if more.is_some() { 3 } else { 0 }, with: more.unwrap_or(0) << 1, kept: holds as u64, ..Default::default() }
}

/// And how it goes on. (A key more than three is a spin more.)
pub fn goes_on<B: Tape<Beat>>(r: &Rules, was: super::Stand, way: u8, d: &mut impl Draw, tape: &mut B) -> super::Stand {
    super::Stand { paid: night(r, way as usize, was.with & 1 != 0, was.with >> 1, was.paid, d, tape), asks: 0, with: 0, ..was }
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
    use super::super::Silent;
    use super::super::lab::{self, Over, Proved, Quick, Sum};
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
                "more" => r.falls.iter_mut().for_each(|p| *p = (*p * v[0] + 500) / 1_000),
                "raccoon" => r.raccoon = v[0],
                "soup" => r.soup = v.try_into().unwrap(),
                "key" => r.key = v[0],
                "sack" => r.sack = v[0],
                "tear" => r.tear = v[0],
                "tears" => r.tears = v.try_into().unwrap(),
                "ways" => r.ways[at[0]] = Way { spins: v[0], first: [v[1], v[2]], chance: [v[3], v[4]], raccoon: v[5], ..r.ways[at[0]] },
                "only" => {}
                "night" => r.night = v.try_into().unwrap(),
                "gang" => r.gang = v[0],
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

    /// What each part of it is worth, and how it goes (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 1_000_000), lab::env("T", 8));
        let r = rules();
        for (play, name) in [(0, "as it's played"), (FIRST, "soup first")] {
            #[derive(Default, Clone)]
            struct Got {
                whole: Sum,
                torn: Sum,
                nights: f64,
                more: f64,
                /// How many he had when it was paid, how often he opened them, by whether there was anything in it; what he was after.
                had: [f64; BOXES + 1],
                goes: [f64; 2],
                won: f64,
                kind: [f64; KINDS],
                soup: f64,
                two: f64,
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
                        let (mut torn, mut goes, mut won, mut keys) = (false, 0.0, false, 0);
                        for b in &tape {
                            match b {
                                Beat::Opens { boxes, .. } => {
                                    goes += f64::from(!torn);
                                    keys = boxes.iter().filter(|b| **b == KEY).count();
                                }
                                Beat::Soup { .. } => g.soup += 1.0,
                                Beat::Tears { .. } => torn = true,
                                Beat::Pays { pays, .. } if torn => g.torn.add(*pays),
                                Beat::Pays { kind, n, .. } => {
                                    won = true;
                                    g.had[*n as usize] += 1.0;
                                    g.kind[*kind as usize - 1] += 1.0;
                                }
                                Beat::Heist { .. } => {
                                    g.nights += 1.0;
                                    g.more += (s.with >> 1) as f64;
                                }
                                _ => {}
                            }
                        }
                        g.two += f64::from(keys == 2);
                        g.goes[usize::from(won)] += goes;
                        g.won += f64::from(won);
                        g.whole.add(s.paid);
                    }
                    g
                },
                |a| {
                    g.whole.and(&a.whole);
                    g.torn.and(&a.torn);
                    let add = |x: &mut [f64], y: &[f64]| x.iter_mut().zip(y).for_each(|(x, y)| *x += y);
                    add(&mut g.had, &a.had);
                    add(&mut g.goes, &a.goes);
                    add(&mut g.kind, &a.kind);
                    for (x, y) in [(&mut g.nights, a.nights), (&mut g.more, a.more), (&mut g.won, a.won), (&mut g.soup, a.soup), (&mut g.two, a.two)] {
                        *x += y;
                    }
                },
            );
            let all = g.whole.n as f64;
            println!("{name}:");
            g.whole.says("without the heist");
            println!("    under {}", g.whole.low());
            println!("    he has {} (of 1,000 wins)", (LEAST..=BOXES).map(|i| format!("{i}: {:.1}", g.had[i] / g.won * 1_000.0)).collect::<Vec<_>>().join(", "));
            println!("    after {} (of 100 wins); opened {:.2} times with a win, {:.2} without; soup 1 in {:.1}; two keys 1 in {:.0}", g.kind.map(|k| format!("{:.0}", k / g.won * 100.0)).join(" "), g.goes[1] / g.won, g.goes[0] / (all - g.won), all / g.soup.max(1.0), all / g.two.max(1.0));
            println!("    a torn sack {:.2}, 1 in {:.1}: {:.4}; the heist 1 in {:.0} ({:.2} spins more)", g.torn.mean(), all / g.torn.n.max(1) as f64, g.torn.paid / all, all / g.nights.max(1.0), g.more / g.nights.max(1.0));
            let at = PLAYS[HEIST].price as f64 * 0.0099 * g.nights / all;
            println!("    the heist at its price {at:.4}, and with it {:.4} of {}", (g.whole.mean() + at) / PLAYS[play].price as f64 * 100.0, PLAYS[play].price);
        }
        let rr = r.clone();
        let mut g = Sum::default();
        lab::many(t, move |k| {
            let (mut d, mut g) = (Quick(k * 15_485_863 + 11), Sum::default());
            for _ in 0..n / 5 {
                g.add(spin(&rr, TORN, 0, &mut d, &mut Silent).0);
            }
            g
        }, |a| g.and(&a));
        g.says("a full sack");
        println!("    under {}", g.low());
        for big in [false, true] {
            for way in 0..3 {
                #[derive(Default, Clone)]
                struct Got {
                    whole: Sum,
                    spins: f64,
                    goes: f64,
                    had: f64,
                    walls: f64,
                    times: f64,
                    last: f64,
                }
                let (mut g, rr, m) = (Got::default(), r.clone(), n / 10);
                lab::many(
                    t,
                    move |k| {
                        let (mut d, mut g) = (Quick(k * 104_729 + 5 + way as u64), Got::default());
                        for _ in 0..m {
                            let mut tape = Vec::new();
                            let paid = night(&rr, way, big, 0, 0, &mut d, &mut tape);
                            let mut last = (0, 0, 0);
                            for b in &tape {
                                match b {
                                    Beat::Turn { .. } => g.spins += 1.0,
                                    Beat::Opens { .. } => g.goes += 1.0,
                                    Beat::Cleaned { .. } => g.walls += 1.0,
                                    Beat::Pays { n, times, pays, .. } => last = (*n, *times, *pays),
                                    _ => {}
                                }
                            }
                            g.had += last.0 as f64;
                            g.times += last.1 as f64;
                            g.last += last.2 as f64 / paid.max(1) as f64;
                            g.whole.add(paid);
                        }
                        g
                    },
                    |a| {
                        g.whole.and(&a.whole);
                        for (x, y) in [(&mut g.spins, a.spins), (&mut g.goes, a.goes), (&mut g.had, a.had), (&mut g.walls, a.walls), (&mut g.times, a.times), (&mut g.last, a.last)] {
                            *x += y;
                        }
                    },
                );
                let all = g.whole.n as f64;
                g.whole.says(&format!("way {way}{}", if big { " big" } else { "" }));
                println!("    under {}", g.whole.low());
                println!("    {:.1} spins, opened {:.1} times, {:.1} at the end times {:.1}, a wall cleaned out 1 in {:.1}, the last spin {:.0}% of it", g.spins / all, g.goes / all, g.had / all, g.times / all, all / g.walls.max(1.0), g.last / all * 100.0);
            }
        }
    }

    /// How often there has to be something for all of it to pay back 99 of every 100.
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 100_000), rules());
        // (`only=1`: what a torn sack holds; 2: the nights; 4: the soup; or those together.)
        let what = lab::set().iter().find(|s| s.0 == "only").map_or(7, |s| s.2[0]);
        if what & 1 != 0 {
            let was = r.clone();
            let x = lab::solve("a full sack", PLAYS[TORN].price as f64 * 0.0099, 4_000.0, 14_000.0, move |x| {
                let r = Rules { tear: x as u32, ..was.clone() };
                lab::worth(n * 20, move |d| spin(&r, TORN, 0, d, &mut Silent).0)
            });
            r.tear = x.round() as u32;
        }
        if what & 2 != 0 {
            for big in [false, true] {
                for way in 0..3 {
                    let was = r.clone();
                    let x = lab::solve(&format!("way {way}{}", if big { " big" } else { "" }), PLAYS[if big { BIG } else { HEIST }].price as f64 * 0.0099, 500.0, 18_000.0, move |x| {
                        let mut r = was.clone();
                        r.ways[way].chance[usize::from(big)] = x as u32;
                        lab::worth(n * 4, move |d| night(&r, way, big, 0, 0, d, &mut Silent))
                    });
                    r.ways[way].chance[usize::from(big)] = x.round() as u32;
                }
            }
        }
        if what & 4 != 0 {
            for play in [0, FIRST] {
                let was = r.clone();
                let x = lab::solve(["soup", "soup first"][play], PLAYS[play].price as f64 * 0.0099, 0.0, 15_000.0, move |x| {
                    let mut r = was.clone();
                    r.soup[play] = x as u32;
                    whole(&r, play, n * 20)
                });
                r.soup[play] = x.round() as u32;
            }
        }
        println!("tear {} soup {:?}\nways {:?}", r.tear, r.soup, r.ways);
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

    /// He goes for what's worth the most of what lies there, and never for fewer than three. A raccoon's as good as any of them.
    #[test]
    fn he_goes_for_what_is_worth_most() {
        let after = |all: &[(u8, usize)]| {
            let mut w = Work::new(&RULES, 0);
            let mut i = 0;
            all.iter().for_each(|(what, n)| (0..*n).for_each(|_| (w.boxes[i], i) = (*what, i + 1)));
            w.after()
        };
        assert_eq!(after(&[(TEAPOT, 2), (CROWN, 2), (SOUP, 3), (KEY, 3)]), None);
        assert_eq!(after(&[(TEAPOT, 3), (CROWN, 2)]), Some(TEAPOT));
        assert_eq!(after(&[(TEAPOT, 4), (CROWN, 3)]), Some(CROWN));
        assert_eq!(after(&[(TEAPOT, 2), (CROWN, 1), (RACCOON, 1)]), Some(TEAPOT));
        assert_eq!(after(&[(TEAPOT, 2), (CROWN, 2), (RACCOON, 1)]), Some(CROWN));
        assert_eq!(after(&[(RACCOON, 3)]), Some(CROWN));
        // More of a kind pay more, and so does a dearer kind.
        assert!(RULES.by.windows(2).all(|p| p[0] < p[1]) && RULES.worth.windows(2).all(|p| p[0] < p[1]));
        assert_eq!((worth(&RULES, TEAPOT, 2), worth(&RULES, TEAPOT, 3)), (0, RULES.by[0] as u64));
    }

    /// What's been seen of a round as it's told: what's in the boxes, what's stuck to his fingers, and what it's come to.
    #[derive(Default)]
    struct Seen {
        boxes: Boxes,
        stuck: Places,
        kind: u8,
        walls: u32,
        won: u64,
        holds: u32,
    }

    impl Seen {
        fn places(&self, what: u8) -> Places {
            self.boxes.iter().enumerate().fold(0, |m, (i, b)| m | Places::from(*b == what) << i)
        }

        fn times(&self) -> u32 {
            (1 + (self.places(RACCOON) & self.stuck).count_ones()) * self.walls
        }

        /// One beat more. What's told has to follow from what was there.
        fn sees(&mut self, b: &Beat, seen: &mut [u32; 9]) {
            let r = &RULES;
            match b {
                Beat::Opens { at, boxes } => {
                    let held = self.stuck | self.places(KEY) | self.places(SOUP);
                    assert_eq!(*at, ALL & !held, "all that aren't held, and no others");
                    assert!((0..BOXES).all(|i| at >> i & 1 != 0 || boxes[i] == self.boxes[i]));
                    self.boxes = *boxes;
                    seen[0] += 1;
                }
                Beat::Grabs { kind, at, n, times, pays } => {
                    assert!(self.kind == 0 || self.kind == *kind, "he's after one thing");
                    self.kind = *kind;
                    assert_eq!(*at, (self.places(*kind) | self.places(RACCOON)) & !self.stuck, "all of them");
                    assert!(*at != 0);
                    self.stuck |= at;
                    assert_eq!((*n, *times, *pays), (self.stuck.count_ones(), self.times(), worth(r, *kind, *n) * self.times() as u64));
                    seen[1] += 1;
                }
                Beat::Soup { at } => {
                    assert_eq!((self.boxes[*at as usize], self.stuck >> at & 1), (SOUP, 0));
                    self.boxes[*at as usize] = 0;
                    seen[2] += 1;
                }
                Beat::Pays { kind, n, times, pays } => {
                    assert!(self.stuck == ALL || self.places(SOUP) == 0, "he's had all his soup before he gives up");
                    assert_eq!((*kind, *n, *times), (self.kind, self.stuck.count_ones(), self.times()));
                    assert!(*pays == worth(r, *kind, *n) * *times as u64 || self.won + pays == r.most);
                    self.won += pays;
                    seen[3] += 1;
                }
                Beat::Sack { holds } => {
                    assert_eq!(*holds, self.holds + self.stuck.count_ones());
                    self.holds = *holds;
                }
                Beat::Tears { at, boxes, .. } | Beat::Night { at, boxes, .. } | Beat::Cleaned { at, boxes, .. } => {
                    let kind = kind_of(b, self.kind);
                    let keys = if matches!(b, Beat::Tears { .. }) { self.places(KEY) } else { 0 };
                    assert!((0..BOXES).all(|i| match (at >> i & 1 != 0, keys >> i & 1 != 0) {
                        (true, false) => boxes[i] == kind || boxes[i] == RACCOON,
                        (false, true) => boxes[i] == KEY,
                        (false, false) => boxes[i] == 0,
                        _ => false,
                    }));
                    if let Beat::Cleaned { walls, .. } = b {
                        assert!(self.stuck == ALL && *walls == self.walls + 1);
                        self.walls += 1;
                        seen[5] += 1;
                    }
                    if matches!(b, Beat::Tears { .. }) {
                        assert!(self.holds >= r.sack || self.holds == 0);
                        self.holds = 0;
                        seen[4] += 1;
                    }
                    (self.boxes, self.stuck, self.kind) = (*boxes, *at, kind);
                }
                Beat::Keys { at, .. } => {
                    assert_eq!(*at, self.places(KEY));
                    (0..BOXES).filter(|i| at >> i & 1 != 0).for_each(|i| self.boxes[i] = 0);
                    seen[6] += 1;
                }
                _ => {}
            }
        }
    }

    fn kind_of(b: &Beat, was: u8) -> u8 {
        match b {
            Beat::Tears { kind, .. } | Beat::Night { kind, .. } => *kind,
            _ => was,
        }
    }

    /// What's told of a round is all there was: every door that isn't held opens again, all that he's after is grabbed, and what it comes to is what it paid.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut seen, mut kept) = ([0u32; 9], [0u64; 2]);
        for n in 0..90_000u64 {
            let (mut d, mut tape) = (Quick(n), Vec::new());
            let play = if n % 9 == 8 { TORN } else { (n % 2) as usize };
            let before = kept[play % 2];
            let s = starts(&RULES, play, before, &mut d, &mut tape);
            let mut is = Seen { walls: 1, holds: if play == TORN { 0 } else { before as u32 }, ..Default::default() };
            tape.iter().for_each(|b| is.sees(b, &mut seen));
            let keys = is.places(KEY).count_ones();
            assert_eq!((is.won, s.asks > 0), (s.paid, keys >= KEYS), "{n}");
            assert!(tape.iter().any(|b| *b == Beat::Over { paid: s.paid }));
            if s.asks > 0 {
                assert_eq!((tape.last(), s.with), (Some(&Beat::Heist { at: is.places(KEY), big: false }), (keys - KEYS) * 2));
                seen[7] += 1;
            }
            // (What's bought doesn't touch the sack.)
            assert_eq!(s.kept, if play == TORN { before } else { is.holds as u64 });
            assert!(s.kept < RULES.sack as u64);
            kept[play % 2] = s.kept;
        }
        for n in 0..12_000u64 {
            let (mut d, mut tape, way, big) = (Quick(n + 1_000_000), Vec::new(), (n % 3) as usize, n % 2 == 0);
            let more = (n % 5 / 4) as u32;
            let paid = night(&RULES, way, big, more, 700, &mut d, &mut tape);
            let mut is = Seen { walls: 1, won: 700, ..Default::default() };
            let mut left = RULES.ways[way].spins + more;
            let mut last = 0;
            for (i, b) in tape.iter().enumerate() {
                is.sees(b, &mut seen);
                match b {
                    Beat::Night { spins, kind, .. } => assert!(i == 0 && *spins == left && *kind == RULES.ways[way].kind),
                    Beat::Turn { left: l } => {
                        left -= 1;
                        assert_eq!(*l, left);
                    }
                    Beat::Keys { at, left: l } => {
                        left += at.count_ones();
                        assert_eq!(*l, left);
                    }
                    Beat::Pays { pays, .. } => {
                        // (All of it's paid with every spin, so it never comes to less than the time before, but on a new wall.)
                        assert!(*pays > 0 && (*pays >= last || is.won == RULES.most), "{pays} after {last}");
                        last = *pays;
                    }
                    Beat::Cleaned { .. } => last = 0,
                    _ => {}
                }
            }
            assert_eq!((is.won, left == 0 || paid == RULES.most), (paid, true));
            seen[8] += u32::from(paid >= 100_00);
        }
        println!("{seen:?}");
        assert!(seen.iter().zip([100_000, 50_000, 5_000, 30_000, 2_000, 20, 1_000, 150, 500]).all(|(n, least)| *n > least), "{seen:?}");
    }

    const PROVED: Proved = Proved("a415e47dd60340af", &[0.99036, 0.98871, 0.99032, 0.99107, 0.98971]);

    #[test]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }
}
