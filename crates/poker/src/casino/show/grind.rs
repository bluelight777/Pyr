//! The Daily Grind (0.18): cups of a kind that touch become one, a size up, and what's on the desk stays on it.
//!
//! A desk with room for sixteen. Every spin brings one to four cups more, each to a place that was empty (an empty desk gets five at once). Cups of a kind that touch, side by side or one over the
//! other, become one, a size up. What's made pays (twice for three of them at once, three times for four), and goes on if it touches one of its new kind.
//!
//! What's left stays there from one spin to the next, and from one day to the next. Once there's no room left it's a day's work done: every cup on the desk pays, and it's cleared. Five of those are a
//! week, and Friday night's overtime.
//!
//! A thermos fills up all the cups it touches, a size each (but the biggest of them: that takes another like it). And now and then his mother calls. She thinks he works in an office, so he tidies the desk first: whatever's of a kind stands together then.
//!
//! Overtime's paid by the hour: the hour on the clock is what everything's multiplied by. Every spin's half an hour, and it goes on for as long as there's room on the desk, so whatever's made keeps
//! him going. When it's full his mother calls: he tidies up, everything that comes of it pays by the hour, and so does all that's left on the desk. How much coffee he has first is up to them, and
//! every way is worth the same.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const SIDE: usize = 4;
pub const CELLS: usize = SIDE * SIDE;

/// What stands where: column by column, each from its top. (0: nothing.)
pub type Desk = [u8; CELLS];
/// Some of its places.
pub type Places = u16;

pub const ESPRESSO: u8 = 1;
pub const TO_GO: u8 = 2;
pub const MUG: u8 = 3;
pub const LATTE: u8 = 4;
pub const ICED: u8 = 5;
pub const MOKA: u8 = 6;
pub const CARAFE: u8 = 7;
pub const MACHINE: u8 = 8;
/// A little coffee truck: no thermos fills that. It takes another one.
pub const TRUCK: u8 = 9;
/// The biggest there is: a golden mug for the world's best son. It isn't for the desk: it goes home to her.
pub const GOLDEN: u8 = 10;
/// It fills up what it touches, and is gone.
pub const THERMOS: u8 = 11;

/// How many desks full are a week.
pub const WEEK: u8 = 5;

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    /// What making each size of two pays, from the second on, in hundredths of the bet. (Of three it's twice that, of four three times. The first is just a bigger cup.)
    pub made: [u32; 9],
    /// What each cup pays when a day's done, from the first size on.
    pub stands: [u32; 9],
    /// How often one, two, three or four cups come.
    pub cups: [u32; 4],
    /// How many come to an empty desk.
    pub first: u32,
    /// How often each size comes, from the first on: as it's played, in overtime, and in a night that's hot.
    pub falls: [[u32; 7]; 3],
    /// How often one of the cups is a thermos, in every 10,000 spins: as it's played, with a double shot, and in overtime.
    pub thermos: [u32; 3],
    /// How often his mother calls after a spin where there's something to tidy, in every 10,000.
    pub calls: u32,
    /// Every way through overtime: how many cups come first, how many at a time after that, and how late it is when it begins, in thousandths of half an hour (so many for sure, and one more so
    /// often): as it comes, and hot.
    pub ways: [(u32, u32, [u32; 2]); 3],
    /// How many half hours a spin takes: as it comes, and hot.
    pub runs: [u32; 2],
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

pub const RULES: Rules = Rules {
    made: [0, 5, 10, 15, 30, 70, 200, 1_000, 3_000],
    stands: [5, 6, 8, 12, 18, 30, 70, 160, 400],
    cups: [20, 40, 28, 12],
    first: 5,
    falls: [[34, 27, 19, 11, 6, 3, 0], [30, 25, 19, 13, 8, 5, 0], [10, 16, 18, 20, 18, 12, 6]],
    thermos: [1_608, 4_659, 600],
    calls: 900,
    ways: [(9, 3, [2_214, 3_010]), (11, 5, [5_355, 7_509]), (14, 8, [6_289, 9_376])],
    runs: [1, 2],
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 4] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Double shot", mark: "", says: "The thermos comes three times as often.", price: 150, spins: true },
    super::Play { name: "Overtime", mark: "", says: "Friday night, right away.", price: 6_000, spins: false },
    super::Play { name: "All-nighter", mark: "HOT", says: "Friday night, with bigger cups, and the clock runs twice as fast.", price: 20_000, spins: false },
];

const DOUBLE: usize = 1;
#[cfg(test)]
const OVERTIME: usize = 2;
const HOT: usize = 3;

/// It never gets later than this, in half hours.
pub const LATEST: u32 = 1_999;

/// What the hour multiplies by, so late (in half hours).
pub fn hour(late: u32) -> u32 {
    (late / 2).max(1)
}

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// Cups come, to those places, and maybe a thermos: the desk with them on it, and how late it is, in half hours (0: it's day, and everything pays once).
    Serves { at: Places, desk: Desk, late: u32 },
    /// The thermos there fills up those that touch it, and is gone: the desk after it.
    Pours { from: u8, at: Places, desk: Desk },
    /// Those have become one, there, of that size, and what it's paid, by the hour.
    Makes { at: Places, to: u8, size: u8, times: u32, pays: u64 },
    /// The golden mug goes home to her, and what it's paid, by the hour.
    Golden { at: u8, times: u32, pays: u64 },
    /// His mother calls: he tidies the desk. Where everything's come from (255: nothing stands there), and the desk after it.
    Calls { from: [u8; CELLS], desk: Desk },
    /// There's no room left: every cup's paid, by the hour, and they're all gone. Which day's done (from 1; 0: it's overtime).
    Payday { pays: u64, times: u32, day: u8 },
    /// The spin's over, and what it's won.
    Over { paid: u64 },
    /// It's Friday night: how he goes on is to be said.
    Friday { hot: bool },
    /// Overtime begins: this way, with so many cups at a time, and at that time (in half hours).
    Night { way: u8, hot: bool, cups: u32, late: u32 },
    /// It pays the most there is.
    Most,
}

/// What it keeps: the desk, three bits a place, and how many days of the week are done.
pub fn pack(desk: &Desk, days: u8) -> u64 {
    desk.iter().rev().fold(days.min(WEEK - 1) as u64, |n, c| n * GOLDEN as u64 + (*c).min(GOLDEN - 1) as u64)
}

pub fn unpack(n: u64) -> Option<(Desk, u8)> {
    let mut left = n;
    let desk = std::array::from_fn(|_| {
        let c = left % GOLDEN as u64;
        left /= GOLDEN as u64;
        c as u8
    });
    (left < WEEK as u64).then_some((desk, left as u8))
}

/// The places that touch each.
const TOUCH: [Places; CELLS] = {
    let mut t = [0; CELLS];
    let mut i = 0;
    while i < CELLS {
        let (x, y) = (i / SIDE, i % SIDE);
        if x > 0 {
            t[i] |= 1 << (i - SIDE);
        }
        if x + 1 < SIDE {
            t[i] |= 1 << (i + SIDE);
        }
        if y > 0 {
            t[i] |= 1 << (i - 1);
        }
        if y + 1 < SIDE {
            t[i] |= 1 << (i + 1);
        }
        i += 1;
    }
    t
};

/// All that touch any of those.
fn beside(mut m: Places) -> Places {
    let mut all = 0;
    while m != 0 {
        all |= TOUCH[m.trailing_zeros() as usize];
        m &= m - 1;
    }
    all
}

/// Where a cup of that size stands.
fn places(desk: &Desk, size: u8) -> Places {
    desk.iter().enumerate().fold(0, |m, (i, c)| m | Places::from(*c == size) << i)
}

/// The smallest that touch one of their kind, all of them together: where they are.
fn touching(desk: &Desk) -> Option<(Places, u8)> {
    for size in ESPRESSO..GOLDEN {
        let mut all = places(desk, size);
        while all != 0 {
            let mut one = all & all.wrapping_neg();
            loop {
                let more = (one | beside(one)) & all;
                if more == one {
                    break;
                }
                one = more;
            }
            if one.count_ones() > 1 {
                return Some((one, size));
            }
            all &= !one;
        }
    }
    None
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

/// The way he sets them out for her: to and fro, a row at a time, the smallest first.
const TIDY: [u8; CELLS] = {
    let mut t = [0; CELLS];
    let mut n = 0;
    while n < CELLS {
        let (y, along) = (n / SIDE, n % SIDE);
        let x = if y % 2 == 0 { along } else { SIDE - 1 - along };
        t[n] = (x * SIDE + y) as u8;
        n += 1;
    }
    t
};

/// What's under way: the desk, and how late it is.
struct Work<'a> {
    r: &'a Rules,
    desk: Desk,
    late: u32,
    /// What's been paid, in hundredths of the bet.
    paid: u64,
}

impl Work<'_> {
    fn pays(&mut self, hundredths: u32) -> u64 {
        let pays = (hundredths as u64 * hour(self.late) as u64).min(self.r.most.saturating_sub(self.paid));
        self.paid += pays;
        pays
    }

    /// Cups come. `thermos`: how often one's among them, in 10,000.
    fn serves<B: Tape<Beat>>(&mut self, n: u32, falls: usize, thermos: u32, d: &mut impl Draw, tape: &mut B) {
        let mut room = places(&self.desk, 0);
        let was = !room;
        let mut at: Places = 0;
        // (A thermos comes where it touches a cup that was there: it's never for nothing.)
        let by = room & beside(was);
        let pours = d.below(10_000) < thermos && by != 0;
        if pours {
            let i = any(by, d);
            self.desk[i] = THERMOS;
            at |= 1 << i;
            room &= !(1 << i);
        }
        for _ in u32::from(pours)..n.min(at.count_ones() + room.count_ones()) {
            let i = any(room, d);
            self.desk[i] = 1 + pick(&self.r.falls[falls], d) as u8;
            at |= 1 << i;
            room &= !(1 << i);
        }
        let (desk, late) = (self.desk, self.late);
        tape.add(|| Beat::Serves { at, desk, late });
        if let Some(from) = self.desk.iter().position(|c| *c == THERMOS) {
            self.desk[from] = 0;
            let mut full = 0;
            for i in 0..CELLS {
                if TOUCH[from] >> i & 1 != 0 && (ESPRESSO..TRUCK).contains(&self.desk[i]) {
                    self.desk[i] += 1;
                    full |= 1 << i;
                }
            }
            let desk = self.desk;
            tape.add(|| Beat::Pours { from: from as u8, at: full, desk });
        }
        self.settles(at, tape);
    }

    /// Whatever's of a kind and touches becomes one, the smallest first, for as long as there's any. `new`: what's just come (it goes to what was there).
    fn settles<B: Tape<Beat>>(&mut self, mut new: Places, tape: &mut B) {
        loop {
            if let Some(at) = self.desk.iter().position(|c| *c == GOLDEN) {
                let times = hour(self.late);
                let pays = self.pays(self.r.made[8]);
                self.desk[at] = 0;
                tape.add(|| Beat::Golden { at: at as u8, times, pays });
                continue;
            }
            let Some((at, was)) = touching(&self.desk) else { break };
            let size = was + 1;
            // (Beside one of its new kind, if it can be: then it goes on from there.)
            let on = at & beside(places(&self.desk, size) & !at);
            let from = if on != 0 { on } else { at };
            let old = from & !new;
            let to = if old != 0 { old } else { from }.trailing_zeros() as u8;
            for i in 0..CELLS {
                if at >> i & 1 != 0 {
                    self.desk[i] = 0;
                }
            }
            self.desk[to as usize] = size;
            new |= 1 << to;
            let times = hour(self.late);
            // (The golden mug's paid as it goes home.)
            let pays = if size == GOLDEN { 0 } else { self.pays(self.r.made[size as usize - 2] * (at.count_ones() - 1)) };
            tape.add(|| Beat::Makes { at, to, size, times, pays });
        }
    }

    /// Whether there's something to tidy: twins that don't touch, so many pairs of them at least.
    fn untidy(&self, pairs: u32) -> bool {
        let mut n = [0u32; GOLDEN as usize + 1];
        self.desk.iter().for_each(|c| n[*c as usize] += 1);
        n[1..].iter().map(|k| k.saturating_sub(1)).sum::<u32>() >= pairs
    }

    /// His mother calls.
    fn calls<B: Tape<Beat>>(&mut self, tape: &mut B) {
        let mut cups: Vec<(u8, u8)> = self.desk.iter().enumerate().filter(|c| *c.1 != 0).map(|(i, c)| (*c, i as u8)).collect();
        cups.sort();
        let (mut desk, mut from) = ([0; CELLS], [255; CELLS]);
        for ((c, i), to) in cups.into_iter().zip(TIDY) {
            (desk[to as usize], from[to as usize]) = (c, i);
        }
        self.desk = desk;
        tape.add(|| Beat::Calls { from, desk });
        self.settles(0, tape);
    }

    /// What's on the desk pays, by the number.
    fn clears(&mut self) -> u64 {
        let all: u64 = self.desk.iter().filter(|c| **c != 0).map(|c| self.r.stands[*c as usize - 1] as u64).sum();
        let pays = (all * hour(self.late) as u64).min(self.r.most.saturating_sub(self.paid));
        self.paid += pays;
        self.desk = [0; CELLS];
        pays
    }

    fn full(&self) -> bool {
        self.desk.iter().all(|c| *c != 0)
    }
}

/// A spin: what it's paid, the desk after it, and how many days are done (all of them: it's Friday night).
fn spin<B: Tape<Beat>>(r: &Rules, play: usize, desk: Desk, days: u8, d: &mut impl Draw, tape: &mut B) -> (u64, Desk, u8) {
    let mut w = Work { r, desk, late: 0, paid: 0 };
    let mut days = days;
    let n = if desk == [0; CELLS] { r.first } else { 1 + pick(&r.cups, d) as u32 };
    w.serves(n, 0, r.thermos[usize::from(play == DOUBLE)], d, tape);
    if w.untidy(2) && d.below(10_000) < r.calls {
        w.calls(tape);
    }
    if w.full() {
        let pays = w.clears();
        days += 1;
        tape.add(|| Beat::Payday { pays, times: 1, day: days });
    }
    let paid = w.paid;
    tape.add(|| Beat::Over { paid });
    (paid, w.desk, days)
}

/// Overtime, from beginning to end: what it's paid.
fn night<B: Tape<Beat>>(r: &Rules, way: usize, hot: bool, paid: u64, d: &mut impl Draw, tape: &mut B) -> u64 {
    let (first, cups, begins) = r.ways[way.min(2)];
    let hot = usize::from(hot);
    let mut w = Work { r, desk: [0; CELLS], late: about(begins[hot], d).max(2), paid };
    let late = w.late;
    tape.add(|| Beat::Night { way: way as u8, hot: hot > 0, cups, late });
    loop {
        let n = if w.desk == [0; CELLS] { first } else { cups };
        w.serves(n, 1 + hot, r.thermos[2], d, tape);
        if w.full() || w.paid >= r.most {
            break;
        }
        w.late = (w.late + r.runs[hot]).min(LATEST);
    }
    // The desk's full: she calls, and that's the end of it.
    if w.untidy(1) {
        w.calls(tape);
    }
    let times = hour(w.late);
    let pays = w.clears();
    tape.add(|| Beat::Payday { pays, times, day: 0 });
    if w.paid >= r.most {
        tape.add(|| Beat::Most);
    }
    w.paid
}

/// A round as it begins: a spin, or Friday night bought.
pub fn starts<B: Tape<Beat>>(r: &Rules, play: usize, kept: u64, d: &mut impl Draw, tape: &mut B) -> super::Stand {
    if !PLAYS[play].spins {
        let hot = play == HOT;
        tape.add(|| Beat::Friday { hot });
        return super::Stand { asks: 3, with: u32::from(hot), kept, ..Default::default() };
    }
    let (desk, days) = unpack(kept).unwrap_or(([0; CELLS], 0));
    let (paid, desk, days) = spin(r, play, desk, days, d, tape);
    let week = days >= WEEK;
    if week {
        tape.add(|| Beat::Friday { hot: false });
    }
    super::Stand { paid, asks: if week { 3 } else { 0 }, kept: pack(&desk, if week { 0 } else { days }), ..Default::default() }
}

/// And how it goes on.
pub fn goes_on<B: Tape<Beat>>(r: &Rules, was: super::Stand, way: u8, d: &mut impl Draw, tape: &mut B) -> super::Stand {
    super::Stand { paid: night(r, way as usize, was.with & 1 != 0, was.paid, d, tape), asks: 0, with: 0, ..was }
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
                "made" => r.made = v.try_into().unwrap(),
                "stands" => r.stands = v.try_into().unwrap(),
                "scale" => r.made.iter_mut().chain(r.stands.iter_mut()).for_each(|p| *p = (*p * v[0] + 500) / 1_000),
                "cups" => r.cups = v.try_into().unwrap(),
                "first" => r.first = v[0],
                "falls" => r.falls[at[0]] = v.try_into().unwrap(),
                "thermos" => r.thermos = v.try_into().unwrap(),
                "calls" => r.calls = v[0],
                "ways" => r.ways[at[0]] = (v[0], v[1], [v[2], v[3]]),
                "runs" => r.runs = v.try_into().unwrap(),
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

    /// How often each size is made and at what number, a spin and a night (`N` spins on each of `T` threads): what it's worth is that by the numbers in [`RULES`], a sum.
    #[test]
    #[ignore]
    fn how_it_goes() {
        let (n, t) = (lab::env("N", 1_000_000), lab::env("T", 8));
        #[derive(Default, Clone)]
        struct Got {
            all: f64,
            /// The numbers each size was made at, and those each stood at on a payday.
            made: [f64; 11],
            stood: [f64; 11],
            days: f64,
            things: f64,
            calls: f64,
            called: f64,
            pours: f64,
            weeks: f64,
            /// Spins where something of that size or a bigger one is made.
            over: [f64; 11],
            number: f64,
            spins: f64,
            many: [f64; 7],
        }
        impl Got {
            fn hears(&mut self, tape: &[Beat], before: &Desk) {
                let (mut desk, mut most, mut k, mut on) = (*before, 0, 0, false);
                for b in tape {
                    match b {
                        Beat::Serves { desk: d, .. } | Beat::Pours { desk: d, .. } | Beat::Calls { desk: d, .. } => {
                            desk = *d;
                            self.spins += f64::from(matches!(b, Beat::Serves { .. }));
                            self.pours += f64::from(matches!(b, Beat::Pours { .. }));
                            if matches!(b, Beat::Calls { .. }) {
                                self.calls += 1.0;
                                on = true;
                            }
                        }
                        Beat::Makes { at, to, size, times, .. } => {
                            (0..CELLS).filter(|i| at >> i & 1 != 0).for_each(|i| desk[i] = 0);
                            desk[*to as usize] = *size;
                            self.things += 1.0;
                            self.called += f64::from(on);
                            k += 1;
                            most = most.max(*size as usize);
                            if *size < GOLDEN {
                                self.made[*size as usize] += (*times * (at.count_ones() - 1)) as f64;
                            }
                        }
                        Beat::Golden { at, times, .. } => {
                            desk[*at as usize] = 0;
                            most = most.max(GOLDEN as usize);
                            self.made[10] += *times as f64;
                        }
                        Beat::Payday { times, .. } => {
                            self.days += 1.0;
                            self.number = *times as f64;
                            desk.iter().for_each(|c| self.stood[*c as usize] += *times as f64);
                        }
                        Beat::Friday { .. } => self.weeks += 1.0,
                        _ => {}
                    }
                }
                self.all += 1.0;
                (0..=most).for_each(|i| self.over[i] += 1.0);
                self.many[k.min(6)] += 1.0;
            }
            fn and(&mut self, a: &Got) {
                let add = |x: &mut [f64], y: &[f64]| x.iter_mut().zip(y).for_each(|(x, y)| *x += y);
                add(&mut self.made, &a.made);
                add(&mut self.stood, &a.stood);
                add(&mut self.over, &a.over);
                add(&mut self.many, &a.many);
                for (x, y) in [(&mut self.all, a.all), (&mut self.days, a.days), (&mut self.things, a.things), (&mut self.calls, a.calls), (&mut self.called, a.called), (&mut self.pours, a.pours), (&mut self.weeks, a.weeks), (&mut self.number, a.number), (&mut self.spins, a.spins)] {
                    *x += y;
                }
            }
        }
        let list = |x: &[f64], by: f64| x.iter().map(|v| format!("{:.6}", v / by)).collect::<Vec<_>>().join(" ");
        let r = rules();
        for play in [0, DOUBLE] {
            let (mut g, rr) = (Got::default(), r.clone());
            lab::many(
                t,
                move |k| {
                    let (mut d, mut g, mut kept) = (Quick(k * 7_919 + 17), Got::default(), 0);
                    for _ in 0..n {
                        let mut tape = Vec::new();
                        let desk = unpack(kept).unwrap().0;
                        kept = starts(&rr, play, kept, &mut d, &mut tape).kept;
                        g.hears(&tape, &desk);
                        g.number = 0.0;
                    }
                    g
                },
                |a| g.and(&a),
            );
            println!("play {play} made {} stood {}", list(&g.made[2..], g.all), list(&g.stood[1..10], g.all));
            println!("say {play} a day {:.1} spins, a week {:.1}, {:.2} made a spin ({}), calls 1 in {:.0} ({:.1} made), thermos 1 in {:.1}, over size 1 in {}", g.all / g.days.max(1.0), g.all / g.weeks.max(1.0), g.things / g.all, g.many.iter().map(|v| format!("{:.0}%", v / g.all * 100.0)).collect::<Vec<_>>().join(" "), g.all / g.calls.max(1.0), g.called / g.calls.max(1.0), g.all / g.pours.max(1.0), (2..11).map(|i| format!("{i}:{:.1}", g.all / g.over[i].max(1.0))).collect::<Vec<_>>().join(" "));
        }
        for hot in [false, true] {
            for way in 0..3 {
                let (mut g, rr, m) = (Got::default(), r.clone(), n / 20);
                lab::many(
                    t,
                    move |k| {
                        let (mut d, mut g, mut number) = (Quick(k * 104_729 + 5 + way as u64), Got::default(), 0.0);
                        for _ in 0..m {
                            let mut tape = Vec::new();
                            night(&rr, way, hot, 0, &mut d, &mut tape);
                            g.number = 0.0;
                            g.hears(&tape, &[0; CELLS]);
                            number += g.number;
                        }
                        g.number = number;
                        g
                    },
                    |a| g.and(&a),
                );
                println!("night {way} {} made {} stood {}", u8::from(hot), list(&g.made[2..], g.all), list(&g.stood[1..10], g.all));
                println!("say night {way}{} {:.1} spins, {:.1} made ({:.1} as she calls), the number x{:.1} at the end", if hot { " hot" } else { "" }, g.spins / g.all, g.things / g.all, g.called / g.all, g.number / g.all);
            }
        }
    }

    /// What each part of it is worth (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 1_000_000), lab::env("T", 8));
        let r = rules();
        for (play, name) in [(0, "as it's played"), (DOUBLE, "a double shot")] {
            #[derive(Default, Clone)]
            struct Got {
                whole: Sum,
                golden: Sum,
                payday: Sum,
                weeks: f64,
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
                        for b in &tape {
                            match b {
                                Beat::Golden { pays, .. } => g.golden.add(*pays),
                                Beat::Payday { pays, .. } => g.payday.add(*pays),
                                Beat::Friday { .. } => g.weeks += 1.0,
                                _ => {}
                            }
                        }
                        g.whole.add(s.paid);
                    }
                    g
                },
                |a| {
                    g.whole.and(&a.whole);
                    g.payday.and(&a.payday);
                    g.golden.and(&a.golden);
                    g.weeks += a.weeks;
                },
            );
            let all = g.whole.n as f64;
            println!("{name}:");
            g.whole.says("without overtime");
            println!("    under {}", g.whole.low());
            println!("    golden mugs {:.4} (1 in {:.0}), paydays {:.4} ({:.2} each, 1 in {:.1}), a week {:.1} spins", g.golden.paid / all, all / g.golden.n.max(1) as f64, g.payday.paid / all, g.payday.mean(), all / g.payday.n.max(1) as f64, all / g.weeks.max(1.0));
            let at = PLAYS[OVERTIME].price as f64 * 0.0099 * g.weeks / all;
            println!("    overtime at its price {at:.4}, and with it {:.4} of {}", (g.whole.mean() + at) / PLAYS[play].price as f64 * 100.0, PLAYS[play].price);
        }
        for hot in [false, true] {
            for way in 0..3 {
                let (mut g, rr, m) = (Sum::default(), r.clone(), n / 10);
                lab::many(
                    t,
                    move |k| {
                        let (mut d, mut g) = (Quick(k * 104_729 + 5 + way as u64), Sum::default());
                        for _ in 0..m {
                            g.add(night(&rr, way, hot, 0, &mut d, &mut Silent));
                        }
                        g
                    },
                    |a| g.and(&a),
                );
                g.says(&format!("way {way}{}", if hot { " hot" } else { "" }));
                println!("    under {}", g.low());
            }
        }
    }

    /// How late every night has to begin, and how often a thermos has to come, for all of it to pay back 99 of every 100.
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 100_000), rules());
        let what = std::env::var("WHAT").unwrap_or_else(|_| "nights thermos".into());
        if what.contains("nights") {
            for hot in [false, true] {
                for way in 0..3 {
                    let was = r.clone();
                    let x = lab::solve(&format!("way {way}{}", if hot { " hot" } else { "" }), PLAYS[if hot { HOT } else { OVERTIME }].price as f64 * 0.0099, 2_000.0, 24_000.0, move |x| {
                        let mut r = was.clone();
                        r.ways[way].2[usize::from(hot)] = x as u32;
                        lab::worth(n, move |d| night(&r, way, hot, 0, d, &mut Silent))
                    });
                    r.ways[way].2[usize::from(hot)] = x.round() as u32;
                }
            }
        }
        if what.contains("thermos") {
            for play in [0, DOUBLE] {
                let was = r.clone();
                let x = lab::solve(["a thermos", "a thermos, with a double shot"][play], PLAYS[play].price as f64 * 0.0099, 500.0, 9_000.0, move |x| {
                    let mut r = was.clone();
                    r.thermos[play] = x as u32;
                    whole(&r, play, n * 20)
                });
                r.thermos[play] = x.round() as u32;
            }
        }
        println!("thermos {:?}\nways {:?}", r.thermos, r.ways);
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

    /// Nobody's better off for beginning on an empty desk: what so many spins from there come to, altogether, is never more than they do on the average. (There's a desk for every bet, so whoever
    /// liked could go from one to the next.)
    #[test]
    fn an_empty_desk_is_no_gain() {
        const SPINS: usize = 200;
        let n = lab::env("N", 6_000);
        for play in [0, DOUBLE] {
            let mut all = [0u64; SPINS];
            lab::many(4, move |k| {
                let (mut d, mut all) = (Quick(k * 15_485_863 + 5), [0u64; SPINS]);
                for i in 0..n {
                    let (mut kept, mut paid) = (0, 0);
                    for spins in &mut all {
                        let o = round(&RULES, play, (i % 3) as usize, kept, &mut d);
                        (kept, paid) = (o.kept, paid + o.paid);
                        *spins += paid;
                    }
                }
                all
            }, |a| all.iter_mut().zip(a).for_each(|(x, y)| *x += y));
            let back = |spins: usize| all[spins - 1] as f64 / (4 * n * spins as u64 * PLAYS[play].price) as f64;
            println!("{}: {}", PLAYS[play].name, [1, 2, 3, 5, 10, 20, 30, 40, 60, 100, 150, 200].map(|s| format!("{s}: {:.3}", back(s))).join(", "));
            assert!((1..=SPINS).all(|s| back(s) < 0.995), "{}", PLAYS[play].name);
        }
    }

    fn work(r: &Rules, desk: Desk) -> Work<'_> {
        Work { r, desk, late: 0, paid: 0 }
    }

    /// Those that touch become one, a size up and where one of its new kind stands if it can be, and it goes on from there. The ones that don't touch stay where they are.
    #[test]
    fn what_touches_becomes_one() {
        #[rustfmt::skip]
        let desk = [
            1, 1, 0, 5,
            0, 2, 0, 5,
            0, 3, 4, 6,
            2, 0, 0, 1,
        ];
        let (mut w, mut tape) = (work(&RULES, desk), Vec::new());
        w.settles(0, &mut tape);
        // (The two small ones, and that one and the next, and so on: where one's stood before, or beside the next of its new kind. The fives go down to the six.)
        let m = &RULES.made;
        assert_eq!(
            tape,
            [
                Beat::Makes { at: 0b11, to: 1, size: 2, times: 1, pays: m[0] as u64 },
                Beat::Makes { at: 0b10_0010, to: 5, size: 3, times: 1, pays: m[1] as u64 },
                Beat::Makes { at: 0b10_0010_0000, to: 9, size: 4, times: 1, pays: m[2] as u64 },
                Beat::Makes { at: 0b110_0000_0000, to: 10, size: 5, times: 1, pays: m[3] as u64 },
                Beat::Makes { at: 0b1000_1000, to: 7, size: 6, times: 1, pays: m[4] as u64 },
                Beat::Makes { at: 0b1000_1000_0000, to: 11, size: 7, times: 1, pays: m[5] as u64 },
            ]
        );
        assert_eq!(w.paid, m[..6].iter().map(|p| *p as u64).sum::<u64>());
        assert_eq!(w.desk, [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 7, 2, 0, 0, 1]);
        // Three at once pay twice, by the hour; and two trucks are the golden mug, which stands there no longer than it takes to be paid.
        let mut desk = [0; CELLS];
        for i in [0, 4, 8, 14, 15] {
            desk[i] = if i < 9 { MUG } else { TRUCK };
        }
        let (mut w, mut tape) = (work(&RULES, desk), Vec::new());
        w.late = 9;
        w.settles(1 << 0, &mut tape);
        assert_eq!(tape[0], Beat::Makes { at: 0b1_0001_0001, to: 4, size: LATTE, times: 4, pays: 4 * 2 * m[2] as u64 });
        assert_eq!(tape[1..], [Beat::Makes { at: 0b11 << 14, to: 14, size: GOLDEN, times: 4, pays: 0 }, Beat::Golden { at: 14, times: 4, pays: 4 * m[8] as u64 }]);
        assert_eq!((w.desk.iter().filter(|c| **c != 0).count(), w.desk[4]), (1, LATTE));
        // What's dearer to make pays more, and so does what's dearer to have there.
        assert!(m.windows(2).all(|p| p[0] < p[1]) && RULES.stands.windows(2).all(|p| p[0] < p[1]));
    }

    /// The desk is kept in a number, whatever's on it.
    #[test]
    fn a_desk_is_a_number() {
        let mut d = Quick(5);
        for n in 0..5_000 {
            let desk: Desk = std::array::from_fn(|_| if n % 7 == 0 { TRUCK } else { d.below(GOLDEN as u32) as u8 });
            let days = (n % WEEK as u32) as u8;
            assert_eq!(unpack(pack(&desk, days)), Some((desk, days)));
        }
        assert_eq!(pack(&[0; CELLS], 0), 0);
        assert_eq!(unpack(pack(&[TRUCK; CELLS], WEEK - 1) + 1), None);
    }

    /// What's been seen of a round as it's told: what stands on the desk, how late it is, and what it's come to.
    struct Seen {
        desk: Desk,
        late: u32,
        won: u64,
        days: u8,
    }

    impl Seen {
        /// One beat more. What's told has to follow from what was there.
        fn sees(&mut self, b: &Beat, seen: &mut [u32; 9]) {
            let r = &RULES;
            let times = hour(self.late);
            match b {
                Beat::Serves { at, desk, late } => {
                    assert_eq!(places(&self.desk, 0) & at, *at, "to empty places");
                    assert!((0..CELLS).all(|i| if at >> i & 1 != 0 { desk[i] != 0 } else { desk[i] == self.desk[i] }));
                    let pours = places(desk, THERMOS);
                    assert!(pours.count_ones() <= 1 && pours & !at == 0 && (pours == 0 || beside(pours) & !places(&self.desk, 0) != 0), "a thermos is never for nothing");
                    assert!(*late >= self.late && at.count_ones() >= 1);
                    (self.desk, self.late) = (*desk, *late);
                    seen[0] += 1;
                }
                Beat::Pours { from, at, desk } => {
                    assert_eq!(self.desk[*from as usize], THERMOS);
                    self.desk[*from as usize] = 0;
                    let full = TOUCH[*from as usize] & !places(&self.desk, 0) & !places(&self.desk, TRUCK);
                    assert_eq!(*at, full);
                    (0..CELLS).filter(|i| full >> i & 1 != 0).for_each(|i| self.desk[i] += 1);
                    assert_eq!(self.desk, *desk);
                    seen[1] += 1;
                }
                Beat::Makes { at, to, size, times: t, pays } => {
                    let of = size - 1;
                    // (All of them that touch, none left out, and it's the smallest there is.)
                    assert!(at.count_ones() > 1 && at >> to & 1 != 0 && at & !places(&self.desk, of) == 0 && beside(*at) & places(&self.desk, of) & !at == 0);
                    assert_eq!(touching(&self.desk).map(|t| t.1), Some(of));
                    let mut one = 1 << to;
                    (0..CELLS).for_each(|_| one |= beside(one) & at);
                    assert_eq!(one, *at);
                    let worth = if *size == GOLDEN { 0 } else { (r.made[of as usize - 1] * (at.count_ones() - 1) * times) as u64 };
                    assert_eq!((*t, *pays), (times, worth));
                    (0..CELLS).filter(|i| at >> i & 1 != 0).for_each(|i| self.desk[i] = 0);
                    self.desk[*to as usize] = *size;
                    self.won += pays;
                    seen[2] += 1;
                }
                Beat::Golden { at, times: t, pays } => {
                    assert_eq!((self.desk[*at as usize], *t, *pays), (GOLDEN, times, (r.made[8] * times) as u64));
                    (self.desk[*at as usize], self.won) = (0, self.won + pays);
                    seen[3] += 1;
                }
                Beat::Calls { from, desk } => {
                    assert_eq!(touching(&self.desk), None);
                    let mut left = self.desk;
                    for i in 0..CELLS {
                        match from[i] {
                            255 => assert_eq!(desk[i], 0),
                            f => {
                                assert!(desk[i] != 0 && desk[i] == left[f as usize]);
                                left[f as usize] = 0;
                            }
                        }
                    }
                    assert_eq!(left, [0; CELLS], "nothing's lost");
                    self.desk = *desk;
                    seen[4] += 1;
                }
                Beat::Payday { pays, times: t, day } => {
                    assert_eq!(touching(&self.desk), None);
                    let all: u32 = self.desk.iter().filter(|c| **c != 0).map(|c| r.stands[*c as usize - 1]).sum();
                    assert_eq!((*t, *pays), (times, (all * times) as u64));
                    if self.late == 0 {
                        assert!(places(&self.desk, 0) == 0 && *day == self.days + 1, "a day's done when the desk's full");
                        self.days += 1;
                        seen[5] += 1;
                    } else {
                        assert_eq!(*day, 0);
                    }
                    self.won += pays;
                    self.desk = [0; CELLS];
                }
                _ => {}
            }
        }
    }

    /// What's told of a round is all there was: every cup from where it stood, everything made of all that touched, and what it comes to is what it paid. Once he's tidied up there are no two of a
    /// kind left, and a night always ends with a payday.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut seen, mut kept) = ([0u32; 9], [0u64; 2]);
        for n in 0..60_000u64 {
            let (mut d, mut tape, play) = (Quick(n), Vec::new(), (n % 2) as usize);
            let (desk, days) = unpack(kept[play]).unwrap();
            let s = starts(&RULES, play, kept[play], &mut d, &mut tape);
            let mut is = Seen { desk, late: 0, won: 0, days };
            for (i, b) in tape.iter().enumerate() {
                is.sees(b, &mut seen);
                if matches!(b, Beat::Calls { .. }) {
                    let mut then = Seen { ..is };
                    tape[i + 1..].iter().take_while(|b| matches!(b, Beat::Makes { .. } | Beat::Golden { .. })).for_each(|b| then.sees(b, &mut [0; 9]));
                    assert!((ESPRESSO..GOLDEN).all(|c| places(&then.desk, c).count_ones() < 2), "{:?}", then.desk);
                }
                if let Beat::Over { paid } = b {
                    assert_eq!((*paid, touching(&is.desk)), (is.won, None));
                }
            }
            assert_eq!((is.won, s.asks > 0), (s.paid, matches!(tape.last(), Some(Beat::Friday { hot: false }))), "{n}");
            seen[6] += u32::from(s.asks > 0);
            assert_eq!(unpack(s.kept), Some((is.desk, if s.asks > 0 { 0 } else { is.days })));
            kept[play] = s.kept;
        }
        for n in 0..6_000u64 {
            let (mut d, mut tape, way, hot) = (Quick(n + 1_000_000), Vec::new(), (n % 3) as usize, n % 2 == 0);
            let paid = night(&RULES, way, hot, 700, &mut d, &mut tape);
            let mut is = Seen { desk: [0; CELLS], late: 0, won: 700, days: 0 };
            let (mut hours, mut called) = (0, false);
            for (i, b) in tape.iter().enumerate() {
                is.sees(b, &mut [0; 9]);
                match b {
                    Beat::Night { late, cups, .. } => {
                        assert!(i == 0 && *cups == RULES.ways[way].1 && *late >= 2);
                        is.late = *late;
                    }
                    Beat::Serves { late, .. } => {
                        assert!(!called);
                        hours = *late;
                    }
                    Beat::Calls { .. } => called = true,
                    Beat::Payday { pays, .. } => {
                        // (Nothing's left to pay only if it's all become the golden mug.)
                        assert!((*pays > 0 || matches!(tape[i - 1], Beat::Golden { .. })) && called && i + 1 == tape.len(), "a night ends with a call, and a payday");
                    }
                    _ => {}
                }
            }
            assert_eq!(is.won, paid);
            seen[7] = seen[7].max(hours);
            seen[8] += u32::from(paid >= 100_00);
        }
        println!("{seen:?}");
        assert!(seen[1] > 5_000 && seen[3] > 100 && seen[4] > 2_000 && seen[5] > 1_000 && seen[6] > 200 && seen[7] > 24 && seen[8] > 500, "{seen:?}");
    }

    const PROVED: Proved = Proved("e1d6405057a22f3b", &[0.98970, 0.98998, 0.98903, 0.99081]);

    #[test]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }
}
